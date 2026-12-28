// Seek's helper on every https page and frame: saved passwords and cards.
// - A page with a sign-in form asks Seek for the logins of the site really
//   showing (Seek reads the address itself, never what the page says). One
//   login is filled straight away; with several, a small list opens on the
//   field. A form that a site's own script empties again right after (React
//   and co. while the page starts) is filled again.
// - Two-step sign-ins (name first, password on the next screen): the name is
//   filled on the first step and remembered by Seek for the second.
// - After a sign-in is sent (form, button, Enter, or the form just going away
//   after a script signed you in), Seek is told, so it can offer to save it.
//   Where the "button" is a link or a plain box, it could be anything ("show
//   password"), so Seek is told once the page or the form then goes.
// - Sign-in forms inside a frame work too, when the frame belongs to the same
//   site as the tab. Another site's frame gets nothing.
// - Only logins of this very host arrive here; ones saved for another host of
//   the site are picked from Seek's key button.
// - A page with card fields tells Seek; the card itself only arrives when you
//   pick it in Seek's own interface, never because a page asked.
// Messages go as JSON text: Tauri's page script only passes strings.
(function () {
  if (!window.chrome || !chrome.webview || window.__seekFill) return;
  // Checked before marking the window: a popup's first blank page and the
  // page window.open then loads share one window object (and WebView2 runs
  // this script only on the blank one there; Seek adds it later).
  if (location.protocol !== "https:" && location.hostname !== "localhost") return;
  Object.defineProperty(window, "__seekFill", { value: true });
  const isTop = window.top === window;
  const wv = chrome.webview;
  // WebView2 loses chrome.webview messages from the first page of a popup
  // window (the one window.open loads). So messages also wait in an outbox
  // that Seek empties itself (webview2.rs popup_passwords), and Seek answers
  // through __seekRecv. Each has an id so Seek uses it once.
  const outbox = [];
  // Put in by Seek after loading (a popup's first page): a message sent while
  // the page is left would be lost there. So Seek is told which fields hold
  // the sign-in, and reads the values from the form the popup really sends.
  const late = document.readyState !== "loading";
  let draft = null;
  const post = (m) => {
    const s = JSON.stringify(Object.assign({ id: Math.random().toString(36).slice(2) }, m));
    if (isTop) { outbox.push(s); if (outbox.length > 20) outbox.shift(); }
    wv.postMessage(s);
  };
  let logins = null, auto = true, hint = "", asked = false, list = null, cardsTold = false, lastSent = "", lastUser = "";
  let typed = null; // the sign-in form's values as last typed: { user, pass }

  // Web components keep their fields in shadow roots, which querySelector doesn't
  // look into. Looking for those means going through the whole page, so that
  // happens a few times as it loads (lookInside), and when you use such a field.
  // (Closed ones can't be seen by anyone but the component.)
  const roots = new Set();
  function lookInside(root, depth = 0) {
    for (const e of root.querySelectorAll("*")) {
      if (!e.shadowRoot) continue;
      if (roots.size < 2000) roots.add(e.shadowRoot);
      if (depth < 8) lookInside(e.shadowRoot, depth + 1);
    }
  }
  /** What an event is really about, also inside a component. */
  function within(e) {
    const path = e.composedPath();
    for (const n of path) if (n instanceof ShadowRoot) roots.add(n);
    return path[0];
  }
  const parent = (n) => n.parentNode || n.host || null;
  function holds(box, el) {
    for (let n = el; n; n = parent(n)) if (n === box) return true;
    return false;
  }
  // The components around a field, from the outside in, and the field itself.
  function chain(el) {
    const out = [el];
    for (let r = el.getRootNode(); r instanceof ShadowRoot; r = r.host.getRootNode()) out.unshift(r.host);
    return out;
  }
  function order(a, b) {
    const x = chain(a), y = chain(b);
    let i = 0;
    while (x[i] === y[i] && i < x.length - 1 && i < y.length - 1) i++;
    return x[i].compareDocumentPosition(y[i]) & Node.DOCUMENT_POSITION_FOLLOWING ? -1 : 1;
  }
  /** Everything on the page that fits, inside components too, in the page's order. */
  function all(sel) {
    const out = [...document.querySelectorAll(sel)], light = out.length;
    for (const r of roots) {
      if (r.isConnected) out.push(...r.querySelectorAll(sel));
      else roots.delete(r);
    }
    return out.length > light ? out.sort(order) : out;
  }

  // Shown on screen. (offsetParent is null for fixed-position fields too.)
  const visible = (el) => !el.disabled && el.type !== "hidden" && el.getClientRects().length > 0
    && getComputedStyle(el).visibility !== "hidden";
  // "Show password" turns the field into a text one: it's still the password.
  // (Unless the page now uses the same box for something else.)
  const wasPass = new WeakMap(); // field -> its names when it was a password field
  const names = (i) => [i.name, i.id, i.autocomplete].join(" ");
  function isPass(i) {
    if (i.type === "password") { wasPass.set(i, names(i)); return true; }
    return i.type === "text" && (wasPass.get(i) === names(i) || /(current|new)-password/.test(i.autocomplete));
  }
  function passFields() {
    const inputs = all("input"), out = inputs.filter((i) => isPass(i) && visible(i));
    if (out.length) return out;
    // "Show password" can also swap in a second, readable box with the same text.
    const hidden = new Set(inputs.filter((i) => i.type === "password" && i.value).map((i) => i.value));
    return hidden.size ? inputs.filter((i) => i.type === "text" && hidden.has(i.value) && visible(i)) : out;
  }
  // A text box the page shows as dots is a password too, unless it's for a code.
  function noteMasked(i) {
    if (i.type === "text" && !wasPass.has(i) && !/one-time|\bcc-|otp|code|cvc|cvv|\bpin\b/i.test(names(i))
      && !/^(none)?$/.test(getComputedStyle(i).webkitTextSecurity || "")) wasPass.set(i, names(i));
  }
  const isUserish = (i) => /^(text|email|tel)?$/.test(i.type) && visible(i);
  const USERISH = /user|mail|login|name|phone|id|account|konto|benutzer|identifiant/i;
  const attrs = (i) => (i.name || "") + " " + (i.id || "") + " " + (i.autocomplete || "") + " " + i.type;
  function userFieldFor(pass) {
    const inputs = (pass && pass.form ? [...pass.form.querySelectorAll("input")] : all("input")).filter(visible);
    const before = pass ? inputs.slice(0, inputs.indexOf(pass)).reverse() : inputs;
    return before.find((i) => isUserish(i) && /username/.test(i.autocomplete))
      || before.find((i) => isUserish(i) && USERISH.test(attrs(i)))
      || before.find(isUserish) || null;
  }
  // A name field on a page with no password field: the first step of a
  // two-step sign-in. Only fields that say so, not any e-mail box.
  const FIRST_STEP = /^(identifier|username|user_?name|login|loginfmt|userid|login_?id|signin|ap_email|account_?name\w*)$/i;
  function firstStepField() {
    if (passFields().length) return null;
    return all("input").find((i) => /^(text|email|tel)?$/.test(i.type)
      && (/\busername\b/.test(i.autocomplete) || FIRST_STEP.test(i.name) || FIRST_STEP.test(i.id)) && visible(i)) || null;
  }
  // The name that goes with a password: the field before it, or a hidden one
  // the site keeps for password managers, or the first step's.
  function userValueFor(pass) {
    const f = userFieldFor(pass);
    if (f && f.value.trim()) return f.value.trim();
    const h = (pass && (pass.form || pass.getRootNode()) || document).querySelector("input[autocomplete~=username], input[name=username], input[name=email]");
    return (h && h.value.trim()) || lastUser || "";
  }
  function set(el, value) {
    if (!el || value == null || el.readOnly) return;
    el.focus();
    const proto = Object.getOwnPropertyDescriptor(el.tagName === "SELECT" ? HTMLSelectElement.prototype : HTMLInputElement.prototype, "value");
    proto.set.call(el, String(value));
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  }

  // What Seek filled, to fill it again if the site's script empties it before
  // you touched it (it happens while a page starts up).
  const filled = new WeakMap(); // field -> { value, tries }
  const touched = new WeakSet();
  addEventListener("keydown", (e) => { const t = within(e); if (e.isTrusted && t && t.tagName === "INPUT") touched.add(t); }, true);
  function setRemembered(el, value) {
    if (!el || value == null) return;
    set(el, value);
    filled.set(el, { value: String(value), tries: (filled.get(el) || { tries: 0 }).tries });
  }
  function refillEmptied() {
    for (const el of all("input[data-seek-fill]")) {
      const f = filled.get(el);
      if (!f || el.value || touched.has(el) || f.tries >= 3 || !visible(el)) continue;
      f.tries++;
      set(el, f.value);
    }
  }
  const later = () => [400, 1200, 3000].forEach((ms) => setTimeout(refillEmptied, ms));

  // `chosen`: you picked it (list, key button), so it may replace a name you typed.
  function fill(login, pass, chosen) {
    pass = pass || passFields()[0];
    const user = pass ? userFieldFor(pass) : (firstStepField() || userFieldFor(null));
    if (login.user && user && user.value !== login.user && (chosen || !user.value || !touched.has(user))) {
      user.dataset.seekFill = "1";
      setRemembered(user, login.user);
    }
    if (pass) { pass.dataset.seekFill = "1"; setRemembered(pass, login.pass); }
    if (login.user) lastUser = login.user;
    closeList();
    later();
  }
  function closeList() { if (list) { list.remove(); list = null; } }
  function openList(field, pass) {
    closeList();
    if (!logins || !logins.length) return;
    const r = field.getBoundingClientRect();
    const host = document.createElement("div");
    const root = host.attachShadow({ mode: "closed" });
    host.style.cssText = `position:fixed;z-index:2147483647;left:${r.left}px;top:${r.bottom + 4}px`;
    // Made piece by piece: strict sites allow neither innerHTML nor a <style>.
    const sheet = new CSSStyleSheet();
    sheet.replaceSync(`
      .l{font:13px system-ui,sans-serif;background:#fff;color:#222;border-radius:8px;box-shadow:0 6px 24px rgba(0,0,0,.18),0 0 0 1px rgba(0,0,0,.08);padding:4px;min-width:${Math.max(200, r.width)}px}
      .h{font-size:11px;color:#888;padding:4px 8px}
      button{all:unset;display:block;width:100%;box-sizing:border-box;padding:7px 8px;border-radius:6px;cursor:default}
      button:hover{background:#eef0ff}`);
    root.adoptedStyleSheets = [sheet];
    const box = document.createElement("div"), head = document.createElement("div");
    box.className = "l";
    head.className = "h";
    head.textContent = "Saved in Seek";
    box.append(head);
    root.append(box);
    logins.forEach((l) => {
      const b = document.createElement("button");
      b.textContent = l.user || "(no username)";
      b.addEventListener("mousedown", (e) => { e.preventDefault(); fill(l, pass, true); });
      box.appendChild(b);
    });
    document.documentElement.appendChild(host);
    list = host;
  }
  // Which login goes in by itself: the only one, or the one whose name was
  // typed on the step before. In another site's frame: none (pick from the list).
  function pick() {
    if (!auto || !logins) return null;
    if (logins.length === 1) return logins[0];
    const name = lastUser || hint;
    return (name && logins.find((l) => l.user.toLowerCase() === name.toLowerCase())) || null;
  }
  function watch(field, pass) {
    if (!field || field.dataset.seekWatch) return;
    field.dataset.seekWatch = "1";
    // Several logins, or one that isn't filled by itself: a list to pick from.
    const ask = () => logins && (logins.length > 1 || !pick());
    field.addEventListener("focus", () => ask() && openList(field, pass));
    field.addEventListener("blur", () => setTimeout(closeList, 150));
    // A field that already had the cursor when the logins came.
    if (field.getRootNode().activeElement === field && ask() && !field.value) openList(field, pass);
  }
  function offer() {
    if (!logins || !logins.length) return;
    const fields = passFields();
    if (!fields.length) {
      // First step of a two-step sign-in: the name only.
      const u = firstStepField();
      if (!u) return;
      watch(u, null);
      const one = pick();
      if (one && one.user && !u.value && !u.dataset.seekFill) { u.dataset.seekFill = "1"; setRemembered(u, one.user); later(); }
      return;
    }
    const one = pick();
    fields.forEach((pass) => {
      const user = userFieldFor(pass);
      watch(pass, pass);
      watch(user, pass);
      if (pass.dataset.seekFill) return;
      pass.dataset.seekFill = "1";
      // A sign-up or change form (new password): never fill the old one in.
      if (/new-password/.test(pass.autocomplete)) return;
      if (one && !pass.value) fill(one, pass);
    });
    refillEmptied();
  }

  // ---- after signing in: offer to save
  function send(user, pass) {
    if (!pass) return;
    pressed = 0;
    const key = user + "\n" + pass;
    if (key === lastSent) return;
    lastSent = key;
    post({ seek: "pwsave", user, pass });
  }
  /** Tells Seek what the sign-in form holds. False: no password in it. */
  function captureLogin(scope) {
    const fields = passFields().filter((p) => p.value && (!scope || holds(scope, p)));
    if (!fields.length) {
      // First step of a two-step sign-in: Seek remembers the name.
      const u = firstStepField();
      if (u && u.value.trim() && (!scope || holds(scope, u))) {
        lastUser = u.value.trim();
        post({ seek: "pwuser", user: lastUser });
      }
      return false;
    }
    // A sign-up or change form has two password fields; the last is the new one.
    send(userValueFor(fields[0]), fields[fields.length - 1].value);
    return true;
  }
  // Something was pressed that may have sent the sign-in: if the page is left
  // or the form goes soon after, it did.
  let pressed = 0; // when
  const justPressed = () => pressed && Date.now() - pressed < 30000;
  const leaving = () => { if (typed && justPressed()) send(typed.user, typed.pass); };
  function maybeSent() {
    const now = values();
    if (now) typed = now;
    if (!typed) return;
    pressed = Date.now();
    // Windows needs the first: at pagehide the next page may be there, and Seek
    // only hears the one showing. The Mac's WebKit only has the second.
    addEventListener("beforeunload", leaving);
    addEventListener("pagehide", leaving);
    // Changes in frames, in components and of styles aren't watched.
    [700, 2000, 6000].forEach((ms) => setTimeout(formGone, ms));
  }
  function values() {
    const fields = passFields().filter((p) => p.value);
    return fields.length ? { user: userValueFor(fields[0]), pass: fields[fields.length - 1].value } : null;
  }
  /** Looks like a button, but isn't one. A link to another page is just that. */
  function pressable(path) {
    const e = path[0];
    if (!e || !e.matches || e.matches("input, select, textarea, label, label *")) return false;
    const a = path.find((n) => n.matches && n.matches("a[href]"));
    if (a) return /^(#|javascript:|$)/i.test(a.getAttribute("href").trim());
    return path.some((n) => n.matches && n.matches("[onclick]")) || getComputedStyle(e).cursor === "pointer";
  }
  // Keep the form's values as you type, so a sign-in that a script sends
  // (and then takes the form away) can still be saved.
  addEventListener("input", (e) => {
    const t = within(e);
    if (!t || t.tagName !== "INPUT") return;
    noteMasked(t);
    typed = values();
    if (late && isTop) {
      const fields = passFields().filter((p) => p.value);
      const p = fields[fields.length - 1], u = p && userFieldFor(p);
      draft = JSON.stringify({ seek: "pwdraft", pname: p && p.value ? p.name : "", uname: (u && u.name) || "", user: typed ? typed.user : "" });
    }
  }, true);
  addEventListener("submit", (e) => captureLogin(e.target), true);
  addEventListener("click", (e) => {
    within(e);
    const b = e.composedPath().find((n) => n.matches && n.matches("button, input[type=submit], input[type=button], [role=button], [type=submit]"));
    // A button can also belong to another form than the password's.
    if (b ? !captureLogin(b.form || null) : pressable(e.composedPath())) maybeSent();
  }, true);
  addEventListener("keydown", (e) => {
    const t = e.key === "Enter" && within(e);
    if (t && t.tagName === "INPUT" && !captureLogin(t.form || null)) maybeSent();
  }, true);
  // The password field went away with a password in it: the script signed you in.
  // (Not when "show password" just turned it into a text field. One that is only
  // hidden counts if you pressed something: it could be a closed dialog.)
  function formGone() {
    if (!typed || passFields().some((p) => p.value)) return;
    const left = all("input").filter((i) => i.value === typed.pass);
    if (left.some(visible) || (left.length && !justPressed())) return;
    send(typed.user, typed.pass);
    typed = null;
  }

  // ---- cards
  const text = (i) => (i.name || "") + " " + (i.id || "") + " " + (i.placeholder || "") + " " + (i.getAttribute("aria-label") || "");
  const CARD = {
    number: (i) => /cc-number/.test(i.autocomplete) || /card.?num|cc.?num|cardnumber|kartennummer|numero.?carte/i.test(text(i)),
    name: (i) => /cc-name/.test(i.autocomplete) || /card.?holder|name.?on.?card|cc.?name|karteninhaber/i.test(text(i)),
    month: (i) => /cc-exp-month/.test(i.autocomplete) || /exp\w*.?(month|mm)\b|cc.?month/i.test(text(i)),
    year: (i) => /cc-exp-year/.test(i.autocomplete) || /exp\w*.?(year|yy)\b|cc.?year/i.test(text(i)),
    exp: (i) => /^cc-exp$/.test(i.autocomplete) || /expir|exp.?date|mm.?\/.?yy|ablauf/i.test(text(i)),
  };
  const formFields = () => all("input, select").filter((i) => visible(i) && i.type !== "hidden");
  // Card boxes a payment company shows in a frame (same list as webview2.rs).
  const PAY = ["stripe.com", "braintreegateway.com", "braintree-api.com", "adyen.com", "checkout.com", "squareup.com",
    "squarecdn.com", "paypal.com", "recurly.com", "mollie.com", "worldpay.com", "authorize.net",
    "cybersource.com", "chargebee.com", "paddle.com", "klarna.com", "shopifycs.com", "shopify.com"];
  const payFrame = (f) => {
    try {
      const h = new URL(f.src, location.href).hostname;
      return f.offsetParent !== null && PAY.some((d) => h === d || h.endsWith("." + d)) && f.getBoundingClientRect().height > 20;
    } catch (e) { return false; }
  };
  function checkCards() {
    if (cardsTold) return;
    if (formFields().some(CARD.number) || [...document.querySelectorAll("iframe[src]")].some(payFrame)) {
      cardsTold = true;
      post({ seek: "cardfields" });
    }
  }
  function fillCard(c) {
    const all = formFields();
    const find = (test) => all.find(test);
    set(find(CARD.number), c.number);
    set(find(CARD.name), c.name);
    const mm = String(c.month).padStart(2, "0"), yyyy = String(c.year), yy = yyyy.slice(-2);
    const month = find(CARD.month), year = find(CARD.year);
    if (month) set(month, month.tagName === "SELECT" && ![...month.options].some((o) => o.value === mm) ? String(c.month) : mm);
    if (year) set(year, year.tagName === "SELECT" ? ([...year.options].some((o) => o.value === yyyy) ? yyyy : yy) : (year.maxLength === 2 ? yy : yyyy));
    if (!month && !year) set(find((i) => CARD.exp(i) && !CARD.number(i)), `${mm}/${yy}`);
  }

  function fromSeek(d) {
    if (!d) return;
    if (Array.isArray(d.seekPw)) {
      logins = d.seekPw;
      auto = d.auto !== false;
      hint = d.user || "";
      if (!lastUser && hint) lastUser = hint;
      offer();
    } else if (d.seekFill) fill(d.seekFill, null, true);
    else if (d.seekCard && isTop) fillCard(d.seekCard);
  }
  wv.addEventListener("message", (e) => fromSeek(e.data));
  if (isTop) {
    Object.defineProperty(window, "__seekDrain", { value: () => {
      const out = outbox.splice(0);
      if (draft) { out.push(draft); draft = null; }
      return out;
    } });
    Object.defineProperty(window, "__seekRecv", { value: fromSeek });
  }
  function check() {
    if (isTop) checkCards();
    formGone();
    if (!passFields().length && !firstStepField()) return;
    if (!asked) { asked = true; post({ seek: "pw" }); } else offer();
  }
  const look = () => { lookInside(document); check(); };
  addEventListener("DOMContentLoaded", look);
  // Components draw themselves a little after the page is there.
  addEventListener("load", () => { look(); if (isTop) [1000, 3000].forEach((ms) => setTimeout(look, ms)); });
  // Put in after the page loaded (a popup's first page, see webview2.rs).
  if (document.readyState !== "loading") look();
  // A field drawn later inside a component: noticed when you click in it.
  addEventListener("focusin", (e) => {
    const el = within(e);
    if (el && el !== e.target && el.tagName === "INPUT") check();
  }, true);
  if (isTop) {
    let t = 0;
    new MutationObserver(() => { clearTimeout(t); t = setTimeout(check, 300); })
      .observe(document, { childList: true, subtree: true });
  } else {
    // Frames (often ads) don't watch every change: only when the page has
    // loaded and when you click into a field.
    addEventListener("focusin", (e) => { if (e.target && e.target.tagName === "INPUT") check(); }, true);
  }
})();
