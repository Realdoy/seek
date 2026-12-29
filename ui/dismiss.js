// One place for how temporary things close: Settings and the other panels, the
// command bar, menus, the downloads card, "Up next" and small dialogs. Each
// opens a "layer" here; the only click-outside, Esc and blur listeners are
// below. Rules:
//  - a press and release outside the top layer closes it, and only it;
//  - a press on the page's area only closes; on Seek's own column or bar it
//    closes and still does its job;
//  - Esc closes the top layer;
//  - a form with unsaved changes (class "guarded", with form._unsaved()) asks
//    first, and that press does nothing else.
// The app's page is a view of its own, hidden ("covered") while something is
// over it, and shown again only after the closing fade.
(function () {
  const { invoke } = window.__TAURI__.core;
  const root = document.documentElement;
  const FADE = 120; // ms, as .closing in theme.css
  const stack = []; // open layers, the top one last
  const leaving = new Map(); // node fading out -> finish it now
  const watchers = [];
  let keyAt = 0; // when a key was last pressed, with no click since
  let press = null; // { layer, id }: a press that may close `layer`
  let swallow = false; // that press must reach nothing else
  let picker = null; // a <select> or colour input whose popup may be open
  let asking = null; // the question showing, as a promise

  const still = () => root.classList.contains("battery") || matchMedia("(prefers-reduced-motion: reduce)").matches;
  const top = () => stack[stack.length - 1] || null;
  const get = (id) => stack.find((l) => l.id === id) || null;
  const covering = () => stack.some((l) => l.covered);

  // o: id, node(), dismiss(why), and optionally toggles (a selector of the
  // buttons that open and close it), modal (default: whether it covers the
  // page), blur (closes when Seek loses the keyboard), block (any press
  // outside only dismisses it).
  function open(o) {
    const old = get(o.id);
    if (old) stack.splice(stack.indexOf(old), 1);
    const a = document.activeElement;
    // Opened from the keyboard: closing puts the keyboard back where it was.
    const from = old ? old.from : Date.now() - keyAt < 1000 && a && a !== document.body ? a : null;
    const layer = {
      ...o, from, covered: false,
      cover() { layer.covered = true; invoke("cover", { on: true }); },
    };
    stack.push(layer);
    queueMicrotask(() => watchers.forEach((f) => f(layer)));
    return layer;
  }

  // Takes a layer away: fades `node`, then `hide()`s it, then lets the page
  // come back (unless `uncover` is false: something else is taking over, or a
  // tab was just picked, which shows its own page).
  function end(layer, { node, hide, why = "code", now = why === "code", uncover = true }) {
    const i = stack.indexOf(layer);
    if (i >= 0) stack.splice(i, 1);
    const back = why === "esc" || why === "toggle";
    const from = back && layer.from && layer.from.isConnected && layer.from.offsetParent ? layer.from : null;
    if (from) from.focus();
    let timer = 0;
    const finish = () => {
      clearTimeout(timer);
      leaving.delete(node);
      node.classList.remove("closing");
      hide();
      if (!uncover) return;
      // After whatever replaces it has had its say.
      queueMicrotask(() => {
        // The keyboard goes to the page only if nothing opened meanwhile: a
        // menu item's own question would see it leave, and close at once.
        if (layer.covered && !covering()) invoke("cover", { on: false, focus: !from && !stack.length });
        else if (back && !from && !layer.covered && !stack.length) invoke("focus_page");
      });
    };
    flush(node);
    if (now || still() || !node.isConnected) return finish();
    node.classList.add("closing");
    leaving.set(node, finish);
    timer = setTimeout(finish, FADE);
  }
  // Something is about to reuse `node`: end its fade at once.
  function flush(node) {
    const f = leaving.get(node);
    if (f) f();
  }

  // ------------------------------------------------------------ unsaved changes
  const unsaved = (where) => (where ? [where, ...where.querySelectorAll(".guarded")] : [])
    .filter((n) => n._unsaved && n._unsaved());
  function discard(forms) {
    return ask({ title: "Discard changes?", text: "What you changed here isn't saved yet.", yes: "Discard", no: "Keep editing", danger: true })
      .then((yes) => {
        if (yes) forms.forEach((f) => { f._unsaved = null; f.classList.remove("guarded"); });
        return yes;
      });
  }
  // May whatever is open be left behind? Asks when a form has unsaved changes.
  function leave(where = document) {
    const forms = unsaved(where);
    return forms.length ? discard(forms) : Promise.resolve(true);
  }

  // ------------------------------------------------------------ a question
  // Resolves true for `yes`; Esc, Cancel and a click outside are `no`. undefined:
  // taken away unanswered (drop). `no` null: only one button.
  // `fields`: [{ label, value, type }], `tick`: a box to tick; what is in them is
  // put in `got` ({ values, tick }). `cover`: over a page. `first`: "yes" has the
  // keyboard at once. `slow`: no answer in its first moment, so that a page can't
  // make it pop up under a click or key meant for something else.
  let dropAsk = null;
  function ask({ title, text, yes, no = "Cancel", danger, head, more, fields = [], tick, got = {}, cover, first, slow, cls = "" }) {
    if (asking) return asking;
    asking = new Promise((resolve) => {
      const d = document.createElement("dialog");
      d.className = "pf-dialog " + cls;
      const born = performance.now(), early = () => slow && performance.now() - born < 500;
      const h = Object.assign(document.createElement("h4"), { textContent: title });
      const p = Object.assign(document.createElement("p"), { textContent: text });
      const acts = Object.assign(document.createElement("div"), { className: "pf-dialog-acts" });
      let layer;
      const done = (value, why = "outside") => {
        if (!asking) return;
        asking = dropAsk = null;
        got.values = inputs.map((i) => i.value);
        got.tick = !!(box && box.checked);
        end(layer, { node: d, why, now: false, uncover: why !== "left", hide: () => d.remove() });
        resolve(value);
      };
      dropAsk = (why) => done(undefined, why);
      const button = (label, cls, value) => {
        const b = Object.assign(document.createElement("button"), { type: "button", className: cls, textContent: label });
        b.addEventListener("click", () => early() || done(value));
        acts.append(b);
        return b;
      };
      const cancel = no === null ? null : button(no, "btn", false);
      const go = button(yes, "btn" + (danger ? " pf-danger" : " primary"), true);
      const inputs = fields.map((f) => Object.assign(document.createElement("input"), { className: "text-in", type: f.type || "text", value: f.value || "", spellcheck: false, autocomplete: "off" }));
      inputs.forEach((i, n) => {
        if (fields[n].label) i.placeholder = i.ariaLabel = fields[n].label;
        i.addEventListener("keydown", (e) => { if (e.key === "Enter" && !e.isComposing) { e.preventDefault(); inputs[n + 1] ? inputs[n + 1].focus() : go.click(); } });
      });
      (inputs[0] || (first || !cancel ? go : cancel)).autofocus = true;
      let box = null, line = null;
      if (tick) {
        line = Object.assign(document.createElement("label"), { className: "check small" });
        box = Object.assign(document.createElement("input"), { type: "checkbox" });
        line.append(box, Object.assign(document.createElement("span"), { textContent: tick }));
      }
      if (head) d.append(head);
      d.append(h, ...(text ? [p] : []), ...(more ? [more] : []), ...inputs, ...(line ? [line] : []), acts);
      d.addEventListener("cancel", (e) => e.preventDefault()); // Esc comes through here instead
      // Keys stay with the question: no shortcuts behind it.
      d.addEventListener("keydown", (e) => { if (e.key !== "Escape" && e.key !== "Tab") e.stopPropagation(); });
      document.body.append(d);
      layer = open({ id: "ask", node: () => d, modal: true, block: true, dismiss: (why) => early() || done(false, why) });
      if (cover) layer.cover();
      d.showModal();
      if (inputs[0]) inputs[0].select();
    });
    return asking;
  }

  // ------------------------------------------------------------ pointer
  function inside(layer, e) {
    const n = layer.node(), t = e.target;
    if (!n || !(t instanceof Element)) return false;
    // The right-click menu of a text box (scripts/pagemenu.js) lies beside <body>.
    if (t.parentNode === root && t !== document.body) return true;
    if (layer.toggles && t.closest(layer.toggles)) return true;
    // A dialog's backdrop is the dialog itself as far as the event goes.
    if (n.tagName === "DIALOG" && t === n) {
      const r = n.getBoundingClientRect();
      return e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom;
    }
    return n.contains(t);
  }
  const winButtonAt = (e) => [...document.querySelectorAll("[data-win]")].find((b) => {
    const r = b.getBoundingClientRect();
    return r.width && e.clientX >= r.left && e.clientX <= r.right && e.clientY >= r.top && e.clientY <= r.bottom;
  });
  // On the page's part of the window, not on Seek's own column or bar.
  function onPage(e) {
    if (e.target.closest && e.target.closest("#column, #topbar")) return false;
    const [x, y, w, h] = (window.Seek && window.Seek.area) || [0, 0, 0, 0];
    return e.clientX >= x && e.clientX < x + w && e.clientY >= y && e.clientY < y + h;
  }
  const isOpen = (n) => { try { return n.matches(":open"); } catch { return false; } };
  const stop = (e) => { e.preventDefault(); e.stopImmediatePropagation(); };

  addEventListener("pointerdown", (e) => {
    keyAt = 0;
    press = null;
    swallow = false;
    if (!(e.target instanceof Element)) return;
    const pick = e.target.closest('select, input[type="color"]');
    const popup = !pick && picker && picker.isConnected; // this press closes its popup
    picker = pick;
    const layer = top();
    if (!layer || inside(layer, e)) return;
    if (popup) { swallow = true; return stop(e); }
    // The window buttons always work, and never close anything.
    if (e.target.closest("[data-win]")) return;
    const lower = stack.slice(0, -1).some((l) => inside(l, e));
    const modal = layer.modal ?? layer.covered;
    const blocked = !!layer.block || unsaved(layer.node()).length > 0 || (!lower && modal && onPage(e));
    press = { layer, id: e.pointerId };
    if (blocked) { swallow = true; stop(e); }
  }, true);

  addEventListener("pointerup", (e) => {
    const p = press;
    press = null;
    // The click that follows is this task's; then presses are ordinary again.
    if (swallow) { stop(e); setTimeout(() => (swallow = false), 0); }
    if (!p || p.id !== e.pointerId || top() !== p.layer || inside(p.layer, e)) return;
    // Under a dialog's backdrop the window buttons can't be hit: press for them.
    const win = p.layer.block && winButtonAt(e);
    if (win) invoke("window_action", { action: win.dataset.win });
    const node = p.layer.node();
    const forms = p.layer.block ? [] : unsaved(node);
    if (forms.length) return void discard(forms).then((yes) => yes && p.layer.dismiss("outside"));
    // A field being typed in saves itself (change) before it goes.
    if (node.contains(document.activeElement)) document.activeElement.blur();
    p.layer.dismiss("outside");
  }, true);
  addEventListener("pointercancel", () => { press = null; swallow = false; }, true);
  for (const type of ["mousedown", "mouseup", "click", "auxclick", "dblclick", "contextmenu"]) {
    addEventListener(type, (e) => { if (swallow) stop(e); }, true);
  }
  addEventListener("pointermove", () => { if (picker && !isOpen(picker)) picker = null; }, true);
  addEventListener("change", () => (picker = null), true);

  // ------------------------------------------------------------ keys
  addEventListener("keydown", () => { keyAt = Date.now(); picker = null; }, true);
  // On document, and added before the others: a field that wants Esc for
  // itself stops it first; everyone after sees it was used.
  document.addEventListener("keydown", (e) => {
    const layer = top();
    if (!layer || e.defaultPrevented || e.isComposing) return;
    if (e.key === "Escape") {
      e.preventDefault();
      const forms = layer.block ? [] : unsaved(layer.node());
      if (forms.length) discard(forms).then((yes) => yes && layer.dismiss("esc"));
      else layer.dismiss("esc");
    } else if (e.key === "Tab" && (layer.modal ?? layer.covered)) {
      // Tab stays inside what's in front.
      const node = layer.node();
      const can = [...node.querySelectorAll('button, input, select, textarea, [tabindex]:not([tabindex="-1"])')]
        .filter((n) => !n.disabled && n.offsetParent);
      if (!can.length) return;
      const first = can[0], last = can[can.length - 1], at = document.activeElement;
      if (!node.contains(at) || at === (e.shiftKey ? first : last)) {
        e.preventDefault();
        (e.shiftKey ? last : first).focus();
      }
    }
  });

  // Another window or app took the keyboard.
  addEventListener("blur", () => {
    keyAt = 0;
    picker = null;
    press = null;
    for (const layer of [...stack].reverse()) if (layer.blur && !unsaved(layer.node()).length) layer.dismiss("blur");
  });

  window.SeekLayers = {
    open, end, flush, get, top, covering, ask, leave, unsaved,
    asking: () => asking,
    dropAsk: (why = "code") => dropAsk && dropAsk(why),
    onOpen: (f) => watchers.push(f),
  };
})();
