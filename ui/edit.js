// Edit mode: drag any part of Seek somewhere else, pull its edges to resize
// it, put it away, or put everything back. It only writes settings (`arrange`
// and a few others); arrange.js turns them into what you see. Every step is
// saved at once and can be undone; Cancel puts back what was there before.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc } = Seek;
  const A = window.SeekArrange;
  const $ = (s) => document.querySelector(s);
  const root = document.documentElement;
  const S = () => Seek.settings;
  // What edit mode may change, so what undo and Cancel put back.
  const KEYS = ["arrange", "hiddenParts", "columnWidth", "columnRight", "barHeight", "newTabButton", "minimalist", "islandTop"];
  const NAME = { w: "Width", h: "Height", r: "Roundness", s: "Size" };
  const STRETCHY = ["address", "newtab", "spacename", "pins", "spaces", "nowplaying", "tabs"];

  let ui = null; // what's on screen while editing, or null
  let undo = [], redo = [], first = null, picked = null, busy = false, layer = null, shownTab = null, peeked = false;

  const copy = (o) => JSON.parse(JSON.stringify(o ?? null));
  const shot = () => Object.fromEntries(KEYS.map((k) => [k, copy(S()[k])]));
  const same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
  const lay = () => S().layout || "side";
  const model = () => copy(A.clean(S().arrange, lay(), S()) || A.own(S(), lay()));
  const still = () => root.classList.contains("battery") || matchMedia("(prefers-reduced-motion: reduce)").matches;
  const isStart = (n) => n.startsWith("start:");
  const bare = (n) => n.replace("start:", "");
  const label = (n) => (isStart(n) ? A.START[bare(n)] : A.PARTS[n])[0];
  const clamp = (v, [a, b]) => Math.min(b, Math.max(a, v));

  // ------------------------------------------------------------ changing things
  const nodeFor = (n) => {
    if (isStart(n)) return $(A.START[bare(n)][1]);
    return [A.nodes[n].col, A.nodes[n].bar].find((x) => x && x.classList.contains("here")) || null;
  };
  const zoneOf = (n) => (A.nodes[n].bar && A.nodes[n].bar.classList.contains("here") && A.nodes[n].bar.closest("#topbar") ? "bar" : "col");
  const isHidden = (n) => (isStart(n) || A.SHARED.includes(n) ? (S().hiddenParts || []).includes(bare(n)) : model().hide.includes(n));
  const canHide = (n) => isStart(n) || !A.NEEDED.includes(n);
  const startNames = () => Object.keys(A.START).map((n) => "start:" + n);
  const names = () => [...(A.is() ? A.namesFor(lay()) : []), ...startNames()];

  // On screen at once, without saving (a pull or a slider still moving).
  function show(patch) {
    Object.assign(Seek.settings, patch);
    A.apply(S());
    refresh();
  }
  // Saved. `before`: how things were when this step began.
  function save(patch, before = shot()) {
    const from = places();
    Object.assign(Seek.settings, patch);
    if (same(before, shot())) return refresh();
    undo.push(before);
    redo = [];
    write(from);
  }
  function write(from) {
    invoke("set_settings", { patch: shot() });
    Seek.draw(); // refreshes the outlines too
    glide(from);
  }
  function step(back, forward) {
    if (!back.length) return;
    const from = places();
    forward.push(shot());
    Object.assign(Seek.settings, back.pop());
    localStage(from.settings);
    write(from);
  }
  // Parts slide from where they were to where they are now.
  function places() {
    const m = new Map(names().map((n) => [n, nodeFor(n)]).filter(([, x]) => x && x.offsetWidth).map(([n, x]) => [n, x.getBoundingClientRect()]));
    m.settings = shot();
    return m;
  }
  function glide(from) {
    if (still()) return;
    for (const n of names()) {
      const x = nodeFor(n), was = from.get(n);
      if (!x || !x.offsetWidth) continue;
      if (!was) { x.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 160 }); continue; }
      const r = x.getBoundingClientRect(), dx = was.left - r.left, dy = was.top - r.top;
      if (Math.abs(dx) + Math.abs(dy) > 1) x.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: 200, easing: "cubic-bezier(.2,.7,.2,1)" });
    }
  }
  // Seek lays the page out again once a width is saved; until then, or while
  // it's being pulled, the page's place is worked out here.
  function localStage(was) {
    const s = S(), [x, y, w, h] = Seek.area;
    const dw = A.hasColumn(lay()) ? s.columnWidth - was.columnWidth : 0, dh = A.hasBar(lay()) ? s.barHeight - was.barHeight : 0;
    const nw = w - dw;
    let nx = was.columnRight ? x : x + dw;
    if (!!s.columnRight !== !!was.columnRight) nx = innerWidth - nx - nw;
    if (dw || dh || nx !== x) placeStage([nx, y + dh, nw, h - dh]);
    root.style.setProperty("--column", s.columnWidth + "px");
    root.style.setProperty("--bar-h", s.barHeight + "px");
    root.classList.toggle("right", !!s.columnRight);
  }

  const withModel = (m) => ({ arrange: { ...S().arrange, [lay()]: m } });
  const hiddenWith = (n, off) => {
    const list = (S().hiddenParts || []).filter((x) => x !== bare(n));
    return { hiddenParts: off ? [...list, bare(n)] : list };
  };
  function drop(m, name) {
    for (const l of m.col) l.i = l.i.filter((n) => n !== name);
    m.bar = m.bar.filter((n) => n !== name);
  }
  // to: { zone: "bar", before } or { zone: "col", line, before } or
  // { zone: "col", line, side: "above" | "below" }, all by the model as it is now.
  function place(name, to) {
    const m = model(), was = m.bar.includes(name) ? "bar" : "col";
    const line = to.zone === "col" ? m.col[to.line] : null;
    drop(m, name);
    if (to.zone === "bar") m.bar.splice(to.before ? m.bar.indexOf(to.before) : m.bar.length, 0, name);
    else if (to.side || !line) {
      const at = line ? m.col.indexOf(line) + (to.side === "below" ? 1 : 0) : m.col.length;
      m.col.splice(at, 0, { i: [name], a: "" });
    } else line.i.splice(to.before ? line.i.indexOf(to.before) : line.i.length, 0, name);
    m.col = m.col.filter((l) => l.i.length);
    if (was !== to.zone && !["btn", "win", "face"].includes(A.PARTS[name][1])) delete m.size[name]; // a share of a line isn't pixels
    m.hide = m.hide.filter((n) => n !== name);
    save({ ...withModel(m), ...(A.SHARED.includes(name) ? hiddenWith(name, false) : {}), ...(name === "newtab" && S().newTabButton === "hidden" ? { newTabButton: "default" } : {}) });
  }
  function setHidden(name, off) {
    if (off && !canHide(name)) return;
    if (off && picked === name) picked = null;
    if (isStart(name) || A.SHARED.includes(name)) return save(hiddenWith(name, off));
    const m = model();
    m.hide = m.hide.filter((n) => n !== name);
    if (off) m.hide.push(name);
    save({ ...withModel(m), ...(name === "newtab" && !off && S().newTabButton === "hidden" ? { newTabButton: "default" } : {}) });
  }

  // ------------------------------------------------------------ sizes
  const limitsOf = (n) => {
    if (isStart(n)) return A.START[bare(n)][2] === "box" ? { w: A.LIMITS.start.w, h: A.LIMITS.start.h, r: A.LIMITS.start.r } : { s: A.LIMITS.start.s, ...(n === "start:tiles" ? { w: A.LIMITS.start.w } : {}) };
    const kind = A.PARTS[n][1], inBar = zoneOf(n) === "bar", l = A.LIMITS[inBar && kind === "row" ? "btn" : kind];
    const { bw, ...rest } = l;
    if (inBar && bw) rest.w = bw;
    // A tab's height in the bar, a button's, a dot's: never more than the bar.
    if (inBar && rest.h) rest.h = [rest.h[0], Math.min(rest.h[1], Math.max(rest.h[0], (S().barHeight || 46) - (lay() === "arc" ? 12 : 4)))];
    return rest;
  };
  const share = (n) => !isStart(n) && zoneOf(n) === "col" && STRETCHY.includes(n);
  const sizeOf = (n) => (isStart(n) ? (A.cleanStart(S().arrange) || {})[bare(n)] : model().size[n]) || {};
  // What it measures now, in the unit its size is kept in.
  function measured(n, k) {
    const set = sizeOf(n)[k];
    if (set != null) return set;
    const x = nodeFor(n), sub = { win: ".ib", tabs: ".row", pins: ".pin", spaces: ".dot" }[n];
    const y = (sub && k !== (n === "win" ? "" : "w") && x.querySelector(sub)) || x;
    if (k === "s") return isStart(n) ? 1 : x.offsetWidth;
    if (k === "h") return y.offsetHeight || 34;
    if (k === "r") return Math.min(parseFloat(getComputedStyle(y).borderTopLeftRadius) || 0, (y.offsetHeight || 34) / 2);
    return share(n) ? Math.min(100, (100 * x.offsetWidth) / (x.parentElement.clientWidth || 1)) : y.offsetWidth;
  }
  function sized(n, change) {
    const limits = limitsOf(n);
    const apply = (o) => {
      for (const [k, v] of Object.entries(change)) {
        if (v == null) delete o[k];
        else if (limits[k]) o[k] = k === "s" && isStart(n) ? Math.round(clamp(v, limits[k]) * 100) / 100 : Math.round(clamp(v, limits[k]));
      }
      if (share(n) && o.w >= 98) delete o.w; // the whole line: Seek's own way
      return o;
    };
    if (isStart(n)) { const start = startPlaces(); apply(start[bare(n)]); return { arrange: { ...S().arrange, start } }; }
    const m = model();
    m.size[n] = apply({ ...m.size[n] });
    if (!Object.keys(m.size[n]).length) delete m.size[n];
    return withModel(m);
  }

  // The new tab's parts get places of their own the first time one is touched.
  function startPlaces() {
    const has = A.cleanStart(S().arrange);
    if (has) return has;
    const box = $("#empty").getBoundingClientRect(), out = {};
    for (const n of Object.keys(A.START)) {
      const r = $(A.START[n][1]).getBoundingClientRect();
      if (r.width) out[n] = { ax: "c", x: Math.round(r.left + r.width / 2 - box.left - box.width / 2), ay: "c", y: Math.round(r.top + r.height / 2 - box.top - box.height / 2) };
    }
    return A.cleanStart({ start: out });
  }
  // From the middle, or from an edge when it's near one, so it stays there in
  // a window of another size.
  function anchor(p, cx, cy, box) {
    const axis = (v, size, a, b) => (v < size * 0.25 ? [a, v] : v > size * 0.75 ? [b, size - v] : ["c", v - size / 2]);
    const [ax, x] = axis(cx, box.width, "l", "r"), [ay, y] = axis(cy, box.height, "t", "b");
    return { ...p, ax, x: Math.round(x), ay, y: Math.round(y) };
  }

  // As far in as its size needs: never cut off by the screen's edge.
  const keepIn = (v, half, size) => (half * 2 >= size ? size / 2 : clamp(v, [half + 4, size - half - 4]));
  // `patch` is on screen: if the part now sticks out, it moves in.
  function settled(n, patch) {
    const x = isStart(n) && nodeFor(n);
    if (!x) return patch;
    const box = $("#empty").getBoundingClientRect(), q = x.getBoundingClientRect(), cx = q.left + q.width / 2 - box.left, cy = q.top + q.height / 2 - box.top;
    const nx = keepIn(cx, q.width / 2, box.width), ny = keepIn(cy, q.height / 2, box.height);
    if (Math.abs(nx - cx) + Math.abs(ny - cy) < 1) return patch;
    const start = patch.arrange.start;
    const next = { arrange: { ...patch.arrange, start: { ...start, [bare(n)]: anchor(start[bare(n)], nx, ny, box) } } };
    show(next);
    return next;
  }

  // ------------------------------------------------------------ where a drop goes
  const inside = (r, x, y, pad = 0) => x >= r.left - pad && x <= r.right + pad && y >= r.top - pad && y <= r.bottom + pad;
  const nameAt = (node, zone) => Object.keys(A.nodes).find((n) => A.nodes[n][zone] === node);
  // The part to go before, among `list`, by the pointer's place; null: the end.
  function beforeAt(list, x, name) {
    for (const n of list) {
      if (n === name) continue;
      const r = nodeFor(n)?.getBoundingClientRect();
      if (r && r.width && x < r.left + r.width / 2) return n;
    }
    return null;
  }
  function target(name, x, y) {
    if (inside(ui.panel.getBoundingClientRect(), x, y)) return canHide(name) ? { away: true } : null;
    const m = model(), bar = $("#topbar"), col = $("#column");
    if (bar.offsetWidth && inside(bar.getBoundingClientRect(), x, y, 6) && A.allowed(name, "bar", lay())) {
      const seen = m.bar.filter((n) => A.nodes[n].bar.offsetWidth && A.nodes[n].bar.classList.contains("here"));
      const before = beforeAt(seen, x, name);
      const r = bar.getBoundingClientRect(), last = seen.filter((n) => n !== name).at(-1);
      const at = before ? nodeFor(before).getBoundingClientRect().left - 3 : last ? nodeFor(last).getBoundingClientRect().right + 1 : r.left + 6;
      return { zone: "bar", before, mark: { left: at, top: r.top + 5, width: 3, height: r.height - 10 } };
    }
    if (!col.offsetWidth || !A.allowed(name, "col", lay())) return null;
    const c = col.getBoundingClientRect();
    if (!inside(c, x, y, 6)) return null;
    const lines = [...col.querySelectorAll(".ar-line")].filter((l) => l.offsetHeight).map((l) => ({ n: Number(l.dataset.line), r: l.getBoundingClientRect() }));
    const hit = lines.reduce((best, l) => {
      const away = y < l.r.top ? l.r.top - y : y > l.r.bottom ? y - l.r.bottom : 0;
      return !best || away < best.away ? { ...l, away } : best;
    }, null);
    if (!hit) return null;
    const line = m.col[hit.n], others = line.i.filter((n) => n !== name);
    const edge = line.i.includes("tabs") ? 30 : Math.min(11, hit.r.height * 0.3);
    const flat = (side) => ({ zone: "col", line: hit.n, side, mark: { left: c.left + 8, width: c.width - 16, top: (side === "above" ? hit.r.top : hit.r.bottom) - 1.5, height: 3 } });
    if (y < hit.r.top + edge) return flat("above");
    if (y > hit.r.bottom - edge || !A.fits([...others, name])) return flat("below");
    if (!others.length) return { zone: "col", line: hit.n, before: null, mark: hit.r };
    const shown = others.filter((n) => nodeFor(n)?.offsetWidth), before = beforeAt(shown, x, name), last = shown.at(-1);
    const at = before ? nodeFor(before).getBoundingClientRect().left - 2 : last ? nodeFor(last).getBoundingClientRect().right : hit.r.left;
    return { zone: "col", line: hit.n, before, mark: { left: clamp(at, [c.left + 4, c.right - 6]), top: hit.r.top + 2, width: 3, height: Math.min(hit.r.height, 60) - 4 } };
  }
  function mark(r, cls = "") {
    ui.mark.hidden = !r;
    ui.mark.className = "ed-mark " + cls;
    if (r) Object.assign(ui.mark.style, { left: r.left + "px", top: r.top + "px", width: r.width + "px", height: r.height + "px" });
  }

  // Follows a press until it's let go. move(dx, dy, event), end(moved, event);
  // Esc or a lost pointer ends it with moved = null.
  function follow(e, node, move, end) {
    e.preventDefault();
    e.stopPropagation();
    if (e.button !== 0 || busy) return;
    let far = false, frame = 0, now = e;
    busy = true;
    node.setPointerCapture(e.pointerId);
    const onMove = (ev) => {
      now = ev;
      if (!far && Math.hypot(ev.clientX - e.clientX, ev.clientY - e.clientY) < 4) return;
      far = true;
      frame ||= requestAnimationFrame(() => { frame = 0; move(now.clientX - e.clientX, now.clientY - e.clientY, now); });
    };
    const stop = (ev) => {
      if (!busy) return;
      cancelAnimationFrame(frame);
      ui && (ui.stop = null);
      node.removeEventListener("pointermove", onMove);
      node.removeEventListener("pointerup", stop);
      node.removeEventListener("pointercancel", lost);
      const ok = ev && ev.type === "pointerup";
      if (ok && far) move(ev.clientX - e.clientX, ev.clientY - e.clientY, ev);
      busy = false;
      end(ok ? far : null, ev);
    };
    const lost = () => stop(null);
    ui.stop = lost;
    node.addEventListener("pointermove", onMove);
    node.addEventListener("pointerup", stop);
    node.addEventListener("pointercancel", lost);
  }

  function dragPart(e, name, node) {
    let to = null;
    const ghost = el("div", "ed-ghost", esc(label(name)));
    follow(e, node, (dx, dy, ev) => {
      if (!ghost.isConnected) { ui.box.append(ghost); ui.box.classList.add("dragging"); nodeFor(name)?.classList.add("ed-lifted"); }
      ghost.style.translate = `${ev.clientX + 12}px ${ev.clientY + 10}px`;
      to = target(name, ev.clientX, ev.clientY);
      mark(to && to.mark);
      ui.panel.classList.toggle("over", !!(to && to.away));
      ghost.classList.toggle("no", !to);
    }, (moved) => {
      ghost.remove();
      ui.box.classList.remove("dragging");
      ui.panel.classList.remove("over");
      document.querySelectorAll(".ed-lifted").forEach((x) => x.classList.remove("ed-lifted"));
      mark(null);
      if (moved && to) { if (to.away) setHidden(name, true); else { picked = name; place(name, to); } }
      else if (moved === false && isHidden(name)) { picked = name; setHidden(name, false); }
      else refresh();
    });
  }

  // On the new tab screen things go exactly where you let go; they catch on
  // the middle and on each other's middles.
  function dragStart(e, name, node) {
    const before = shot(), x = nodeFor(name), box = $("#empty").getBoundingClientRect(), r = x.getBoundingClientRect();
    const start = startPlaces(), cx = r.left + r.width / 2 - box.left, cy = r.top + r.height / 2 - box.top;
    const others = startNames().filter((n) => n !== name && !isHidden(n)).map((n) => nodeFor(n).getBoundingClientRect()).filter((q) => q.width);
    const xs = [box.width / 2, ...others.map((q) => q.left + q.width / 2 - box.left)], ys = [box.height / 2, ...others.map((q) => q.top + q.height / 2 - box.top)];
    follow(e, node, (dx, dy, ev) => {
      let nx = keepIn(cx + dx, r.width / 2, box.width), ny = keepIn(cy + dy, r.height / 2, box.height);
      const sx = ev.shiftKey ? null : xs.find((v) => Math.abs(v - nx) < 7), sy = ev.shiftKey ? null : ys.find((v) => Math.abs(v - ny) < 7);
      if (sx != null) nx = sx;
      if (sy != null) ny = sy;
      show({ arrange: { ...S().arrange, start: { ...start, [bare(name)]: anchor(start[bare(name)], nx, ny, box) } } });
      ui.lines[0].hidden = sx == null;
      ui.lines[1].hidden = sy == null;
      Object.assign(ui.lines[0].style, { left: box.left + nx + "px", top: box.top + "px", height: box.height + "px" });
      Object.assign(ui.lines[1].style, { top: box.top + ny + "px", left: box.left + "px", width: box.width + "px" });
      const p = ui.panel.getBoundingClientRect();
      ui.panel.classList.toggle("over", inside(p, ev.clientX, ev.clientY));
    }, (moved, ev) => {
      ui.lines.forEach((l) => (l.hidden = true));
      ui.panel.classList.remove("over");
      const away = moved && inside(ui.panel.getBoundingClientRect(), ev.clientX, ev.clientY);
      const now = shot();
      Object.assign(Seek.settings, before);
      if (away) return setHidden(name, true);
      if (moved) save(now, before);
      else show({});
    });
  }

  // Pulling an edge or a corner. `hx`, `hy`: which way it grows (-1, 0, 1).
  function pull(e, name, node, hx, hy) {
    const before = shot(), limits = limitsOf(name), x = nodeFor(name), r = x.getBoundingClientRect();
    const w0 = measured(name, "w"), h0 = limits.h && measured(name, "h"), s0 = limits.s && measured(name, "s");
    const line = share(name) ? x.parentElement.clientWidth : 0;
    const count = name === "win" ? 3 : 1, twice = isStart(name) ? 2 : 1; // it grows from its middle
    let last = null;
    follow(e, node, (dx, dy) => {
      const change = {};
      if (limits.s && !limits.h) {
        const by = hx && hy ? Math.max(dx * hx, dy * hy) : hx ? dx * hx : dy * hy;
        if (isStart(name)) change.s = s0 * Math.max(0.1, (Math.max(r.width, 40) + by * 2) / Math.max(r.width, 40));
        else change.s = s0 + by;
      } else {
        if (hx && limits.w) change.w = line ? w0 + (100 * dx * hx) / line : w0 + (dx * hx * twice) / count;
        if (hy && limits.h) change.h = h0 + dy * hy * twice;
      }
      Object.assign(Seek.settings, copy(before));
      last = sized(name, change);
      show(last);
      last = settled(name, last);
    }, (moved) => {
      Object.assign(Seek.settings, before);
      if (moved && last) save(last, copy(before));
      else show({});
    });
  }

  // The column's inner edge: its width; past the middle of the window it
  // changes sides. The bar's lower edge: its height.
  function pullFrame(e, node, which) {
    const before = shot(), area = [...Seek.area], col = $("#column").offsetWidth;
    follow(e, node, (dx, dy, ev) => {
      const s = S();
      Object.assign(s, copy(before));
      placeStage(area);
      if (which === "column") {
        const other = before.columnRight ? ev.clientX < innerWidth * 0.4 : ev.clientX > innerWidth * 0.6;
        s.columnRight = other ? !before.columnRight : before.columnRight;
        let w = Math.round(clamp(col + dx * (before.columnRight ? -1 : 1), [180, 420]));
        if (w === 260 && s.density === "compact") w = 261; // 260 means "the usual", narrower there
        s.columnWidth = other ? before.columnWidth : w;
        localStage({ ...before, columnWidth: other ? before.columnWidth : col });
      } else {
        s.barHeight = Math.round(clamp(before.barHeight + dy, [40, 64]));
        localStage(before);
      }
      refresh();
    }, (moved) => {
      const now = shot();
      Object.assign(Seek.settings, copy(before));
      if (moved) return save(now, before);
      placeStage(area);
      Seek.draw();
    });
  }

  // ------------------------------------------------------------ what you see
  const HANDLES = [["e", 1, 0], ["s", 0, 1], ["se", 1, 1], ["w", -1, 0], ["n", 0, -1], ["nw", -1, -1], ["ne", 1, -1], ["sw", -1, 1]];
  function handlesFor(name, r) {
    // A small button has room for one: its corner.
    if (r.width < 48 && r.height < 48) return HANDLES.filter(([id]) => id === "se");
    const l = limitsOf(name), tall = name === "tabs" || name === "pins" || name === "spaces";
    const wide = !!(l.w || l.s), high = !!((l.h && !tall) || l.s);
    // Beside a neighbour in a line, up and down only pull downwards.
    return HANDLES.filter(([id, hx, hy]) => (!hx || wide) && (!hy || high) && (isStart(name) || !id.includes("n")) && !(hx && hy && !(wide && high)) && !(!hy && r.height < 40 && high) && !(!hx && r.width < 60));
  }
  function refresh() {
    if (!ui) return;
    // Another tab came to the front: its page goes behind too.
    const t = Seek.activeTab(), id = t ? t.id : null;
    if (id !== shownTab) { shownTab = id; if (t) layer.cover(); }
    const all = new Map();
    for (const n of names()) {
      if (isHidden(n)) continue;
      const x = nodeFor(n);
      if (!x || !x.offsetWidth) continue;
      all.set(n, x);
    }
    if (picked && !all.has(picked)) picked = null;
    for (const [n, b] of ui.boxes) if (!all.has(n)) { b.remove(); ui.boxes.delete(n); }
    for (const [n, x] of all) {
      let b = ui.boxes.get(n);
      if (!b) {
        b = el("button", "ed-box", `<span class="ed-tag">${esc(label(n))}</span>`);
        b.setAttribute("aria-label", `${label(n)}. Arrow keys move it.`);
        b.dataset.part = n;
        b.addEventListener("pointerdown", (e) => { if (e.button === 0) pick(n); (isStart(n) ? dragStart : dragPart)(e, n, b); });
        b.addEventListener("focus", () => { if (picked !== n && !busy) pick(n); });
        ui.boxes.set(n, b);
        ui.box.insertBefore(b, ui.panel);
      }
      // The place it ends up in, not where it is mid-slide.
      const going = x.getAnimations().filter((a) => a.playState === "running" && !(a instanceof CSSTransition));
      going.forEach((a) => (a.currentTime = a.effect.getComputedTiming().endTime));
      const r = x.getBoundingClientRect(), pad = isStart(n) ? 6 : 0;
      Object.assign(b.style, { left: r.left - pad + "px", top: r.top - pad + "px", width: r.width + 2 * pad + "px", height: r.height + 2 * pad + "px", borderRadius: getComputedStyle(x).borderTopLeftRadius });
      b.classList.toggle("low", r.top < 30);
      const on = n === picked;
      if (on !== b.classList.contains("on") || (on && b.dataset.zone !== (isStart(n) ? "" : zoneOf(n)))) {
        b.classList.toggle("on", on);
        b.querySelectorAll(".ed-h").forEach((h) => h.remove());
        b.dataset.zone = isStart(n) ? "" : zoneOf(n);
        if (on) for (const [id, hx, hy] of handlesFor(n, r)) {
          const h = el("i", "ed-h h-" + id);
          h.addEventListener("pointerdown", (e) => pull(e, n, h, hx, hy));
          b.append(h);
        }
      }
    }
    // The edges of the column and the bar.
    const c = $("#column").getBoundingClientRect(), t2 = $("#topbar").getBoundingClientRect();
    ui.colEdge.hidden = !c.width;
    ui.barEdge.hidden = !t2.width;
    Object.assign(ui.colEdge.style, { left: (S().columnRight ? c.left : c.right) - 5 + "px", top: c.top + "px", height: c.height + "px" });
    Object.assign(ui.barEdge.style, { left: t2.left + "px", top: t2.bottom - 5 + "px", width: t2.width + "px" });
    placePanel();
    if (!busy) drawPanel();
  }
  function pick(n) { picked = n; refresh(); }

  function placePanel() {
    const [x, y, w, h] = Seek.area, p = ui.panel;
    p.style.maxWidth = Math.max(300, w - 24) + "px";
    let at = ui.at || [x + (w - p.offsetWidth) / 2, y + h - p.offsetHeight - 14];
    // Not over what's being worked on: at the top then.
    const b = !ui.at && !busy && picked && nodeFor(picked)?.getBoundingClientRect();
    if (!busy) ui.up = !!(b && b.width && b.bottom > at[1] - 8 && b.right > at[0] && b.left < at[0] + p.offsetWidth && b.top > y + p.offsetHeight + 30);
    if (ui.up && !ui.at) at = [at[0], y + 14];
    p.style.left = clamp(at[0], [6, Math.max(6, innerWidth - p.offsetWidth - 6)]) + "px";
    p.style.top = clamp(at[1], [6, Math.max(6, innerHeight - p.offsetHeight - 6)]) + "px";
  }

  function drawPanel() {
    const key = JSON.stringify([picked, shot(), undo.length, redo.length, lay(), A.is()]);
    if (key === ui.key) return;
    ui.key = key;
    const btn = (text, cls, run, off) => {
      const b = el("button", "btn small " + cls, esc(text));
      b.disabled = !!off;
      b.addEventListener("click", run);
      return b;
    };
    ui.undo.disabled = !undo.length;
    ui.redo.disabled = !redo.length;
    ui.reset.disabled = !A.moved(S()) && !(S().hiddenParts || []).length;
    const body = [];
    if (picked) {
      const n = picked, limits = limitsOf(n), head = el("div", "ed-row", `<b>${esc(label(n))}</b>`);
      const set = sizeOf(n);
      if (["w", "h", "r", "s"].some((k) => set[k] != null)) head.append(btn("Its usual size", "ghost", () => save(sized(n, { w: null, h: null, r: null, s: null }))));
      if (canHide(n)) head.append(btn("Put away", "ghost", () => setHidden(n, true)));
      body.push(head);
      const sliders = el("div", "ed-sliders");
      for (const k of ["s", "w", "h", "r"]) {
        if (!limits[k]) continue;
        const scale = k === "s" && isStart(n), pc = scale || (k === "w" && share(n));
        const now = clamp(measured(n, k), limits[k]), f = scale ? 100 : 1;
        let before = null;
        const row = el("label", "", `<span>${n === "tabs" && k === "h" ? "Tab height" : NAME[k]}</span>`);
        const slide = Seek.range(Math.round(now * f), limits[k][0] * f, limits[k][1] * f, 1, (v) => Math.round(v) + (pc ? " %" : " px"),
          (v) => { before ||= shot(); busy = true; const p = sized(n, { [k]: v / f }); show(p); settled(n, p); },
          (v) => { const b = before || shot(); before = null; busy = false; let p = sized(n, { [k]: v / f }); show(p); p = settled(n, p); Object.assign(Seek.settings, copy(b)); ui.key = ""; save(p, b); });
        slide.querySelector("input").setAttribute("aria-label", `${label(n)}: ${NAME[k]}`);
        row.append(slide);
        sliders.append(row);
      }
      body.push(sliders);
      if (!isStart(n) && zoneOf(n) === "col") {
        const m = model(), line = m.col.find((l) => l.i.includes(n));
        // Something that fills the line leaves nothing to line up.
        if (line && !line.i.some((i) => STRETCHY.includes(i) && !isHidden(i) && !(m.size[i] || {}).w)) {
          const seg = el("div", "seg");
          for (const [v, text] of [["", "Left"], ["center", "Middle"], ["end", "Right"], ["spread", "Spread"]]) {
            const b = el("button", line.a === v ? "on" : "", text);
            b.addEventListener("click", () => { line.a = v; save(withModel(m)); });
            seg.append(b);
          }
          const row = el("div", "ed-row", "<span>This line</span>");
          row.append(seg);
          body.push(row);
        }
      }
    } else {
      body.push(el("div", "ed-hint", lay() === "island"
        ? "Drag what's on the new tab screen and pull the corners. The floating toolbar is a window of its own: only its edge can be chosen."
        : "Drag anything to move it. Click it, then pull its corners to resize. Drop it here to put it away."));
      if (lay() === "island") {
        const seg = el("div", "seg");
        for (const [v, text] of [[true, "Top"], [false, "Bottom"]]) {
          const b = el("button", !!S().islandTop === v ? "on" : "", text);
          b.addEventListener("click", () => save({ islandTop: v }));
          seg.append(b);
        }
        const row = el("div", "ed-row", "<span>Floating toolbar</span>");
        row.append(seg);
        body.push(row);
      }
    }
    const away = names().filter(isHidden);
    if (away.length) {
      const tray = el("div", "ed-tray", "<span>Put away</span>");
      for (const n of away) {
        const c = el("button", "cz-chip", esc(label(n)));
        c.title = isStart(n) ? "Click to bring it back" : "Drag it where you want it, or click to bring it back";
        const back = () => { picked = n; setHidden(n, false); };
        if (isStart(n)) c.addEventListener("click", back);
        else {
          c.addEventListener("pointerdown", (e) => dragPart(e, n, c));
          c.addEventListener("click", (e) => { if (!e.detail) back(); }); // Enter or Space
        }
        tray.append(c);
      }
      body.push(tray);
    }
    ui.body.replaceChildren(...body);
    placePanel();
  }

  // ------------------------------------------------------------ keys
  function nudge(name, dx, dy, fine) {
    if (isStart(name)) {
      const start = startPlaces(), box = $("#empty").getBoundingClientRect(), r = nodeFor(name).getBoundingClientRect(), by = fine ? 1 : 10;
      const cx = keepIn(r.left + r.width / 2 - box.left + dx * by, r.width / 2, box.width), cy = keepIn(r.top + r.height / 2 - box.top + dy * by, r.height / 2, box.height);
      return save({ arrange: { ...S().arrange, start: { ...start, [bare(name)]: anchor(start[bare(name)], cx, cy, box) } } });
    }
    const m = model(), vis = (l) => l.filter((n) => !isHidden(n));
    if (zoneOf(name) === "bar") {
      const l = vis(m.bar), i = l.indexOf(name);
      if (dy > 0 && A.allowed(name, "col", lay())) return place(name, { zone: "col", line: 0, side: "above" });
      if (dx < 0 && i > 0) place(name, { zone: "bar", before: l[i - 1] });
      if (dx > 0 && i < l.length - 1) place(name, { zone: "bar", before: l[i + 2] || null });
      return;
    }
    const at = m.col.findIndex((l) => l.i.includes(name)), l = vis(m.col[at].i), i = l.indexOf(name);
    if (dx < 0 && i > 0) return place(name, { zone: "col", line: at, before: l[i - 1] });
    if (dx > 0 && i < l.length - 1) return place(name, { zone: "col", line: at, before: l[i + 2] || null });
    if (!dy) return;
    if (l.length > 1) return place(name, { zone: "col", line: at, side: dy < 0 ? "above" : "below" });
    let to = at + dy; // past lines with nothing to see
    while (m.col[to] && !vis(m.col[to].i).length) to += dy;
    if (m.col[to]) place(name, { zone: "col", line: to, side: dy < 0 ? "above" : "below" });
    else if (dy < 0 && A.allowed(name, "bar", lay())) place(name, { zone: "bar", before: null });
  }
  function onKey(e) {
    if (!ui || document.querySelector("dialog[open]")) return;
    const typing = e.target.matches && e.target.matches("input");
    const k = e.key, arrow = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] }[k];
    // Tab goes round what's here (dismiss.js); nothing else reaches Seek's shortcuts.
    if (k === "Tab") return;
    e.stopImmediatePropagation();
    if (k === "Escape") {
      e.preventDefault();
      if (ui.stop) ui.stop();
      else if (picked) { document.activeElement?.blur(); pick(null); }
      else cancel();
    } else if ((e.ctrlKey || e.metaKey) && !e.altKey && (k.toLowerCase() === "z" || k.toLowerCase() === "y")) {
      e.preventDefault();
      if (!busy) k.toLowerCase() === "y" || e.shiftKey ? step(redo, undo) : step(undo, redo);
    } else if (typing || busy) return;
    else if (arrow && picked) { e.preventDefault(); nudge(picked, ...arrow, e.shiftKey); ui.boxes.get(picked)?.focus(); }
    else if ((k === "Delete" || k === "Backspace") && picked) { e.preventDefault(); setHidden(picked, true); }
    else if (k !== "Enter" && k !== " ") e.preventDefault();
  }

  // ------------------------------------------------------------ in and out
  function start() {
    if (ui || Seek.windowed) return;
    Seek.closeMenu();
    Seek.closeOverlay(false);
    first = shot();
    undo = [];
    redo = [];
    picked = null;
    shownTab = null;
    const box = el("div");
    box.id = "edit";
    const panel = el("div", "ed-panel");
    const bar = el("div", "ed-bar", `<span class="ed-grip" title="Drag to move this">${icon("edit", 14)}<b>Edit mode</b></span>`);
    const tool = (name, title, run) => {
      const b = el("button", "ib", icon("reload", 15));
      if (name === "undo") b.firstChild.style.transform = "scaleX(-1)"; // the round arrow, turned back
      b.title = title;
      b.addEventListener("click", run);
      return b;
    };
    const text = (t, cls, run) => { const b = el("button", "btn small " + cls, esc(t)); b.addEventListener("click", run); return b; };
    ui = { box, panel, boxes: new Map(), key: "", at: null, stop: null, body: el("div", "ed-body"), mark: el("div", "ed-mark"), lines: [el("i", "ed-line v"), el("i", "ed-line h")] };
    ui.undo = tool("undo", "Undo (Ctrl+Z)", () => step(undo, redo));
    ui.redo = tool("redo", "Redo (Ctrl+Y)", () => step(redo, undo));
    ui.reset = text("Reset all", "ghost", resetAll);
    bar.append(ui.undo, ui.redo, ui.reset, text("Cancel", "", cancel), text("Done", "primary", () => finish("toggle")));
    panel.append(bar, ui.body);
    ui.colEdge = el("div", "ed-edge col", "<i></i>");
    ui.colEdge.title = "Sidebar: drag for its width, or across to the other side";
    ui.barEdge = el("div", "ed-edge bar", "<i></i>");
    ui.barEdge.title = "Toolbar: drag for its height";
    ui.colEdge.addEventListener("pointerdown", (e) => pullFrame(e, ui.colEdge, "column"));
    ui.barEdge.addEventListener("pointerdown", (e) => pullFrame(e, ui.barEdge, "bar"));
    bar.querySelector(".ed-grip").addEventListener("pointerdown", (e) => {
      const r = panel.getBoundingClientRect();
      follow(e, e.currentTarget, (dx, dy) => { ui.at = [r.left + dx, r.top + dy]; placePanel(); }, () => {});
    });
    box.addEventListener("pointerdown", (e) => { if (e.target === box) pick(null); });
    box.addEventListener("contextmenu", (e) => e.preventDefault());
    ui.mark.hidden = ui.lines[0].hidden = ui.lines[1].hidden = true;
    box.append(...ui.lines, ui.colEdge, ui.barEdge, ui.mark, panel);
    document.body.append(box);

    Seek.editing = { refresh };
    Seek.overlayOpen = "edit";
    root.classList.add("editing");
    // A column or a bar that hides itself stays out meanwhile.
    peeked = root.classList.contains("folded") || root.classList.contains("bar-tucks");
    if (peeked) { root.classList.add("peek"); invoke("peek", { on: true }); }
    layer = Seek.layers.open({ id: "edit", node: () => box, modal: true, dismiss: cancel });
    if (S().minimalist) Seek.settings.minimalist = false; // it would hide what you're arranging
    addEventListener("keydown", onKey, true);
    addEventListener("resize", refresh);
    Seek.draw();
    requestAnimationFrame(() => refresh());
  }
  function finish(why = "code") {
    if (!ui) return;
    if (ui.stop) ui.stop();
    // Only looked: minimalist, switched off for the look, comes back.
    if (same({ ...shot(), minimalist: 0 }, { ...first, minimalist: 0 }) && first.minimalist) { Seek.settings.minimalist = true; if (undo.length) invoke("set_settings", { patch: first }); }
    const { box } = ui;
    ui = null;
    Seek.editing = null;
    Seek.overlayOpen = null;
    root.classList.remove("editing");
    removeEventListener("keydown", onKey, true);
    removeEventListener("resize", refresh);
    if ((peeked || Seek.full) && !Seek.barWanted) { root.classList.remove("peek"); invoke("peek", { on: false }); }
    Seek.layers.end(layer, { node: box, why, hide: () => box.remove() });
    Seek.draw();
  }
  async function cancel() {
    if (!ui) return;
    if (ui.stop) ui.stop();
    const changed = !same({ ...shot(), minimalist: 0 }, { ...first, minimalist: 0 });
    if (changed) {
      if (!(await Seek.layers.ask({ title: "Undo your changes?", text: "Everything goes back to how it was before you opened edit mode.", yes: "Undo them", no: "Keep editing", danger: true }))) return;
      if (!ui) return;
      const was = shot();
      Object.assign(Seek.settings, copy(first));
      localStage(was);
      invoke("set_settings", { patch: first });
    }
    finish("esc");
  }
  // Seek's own places and sizes, in every layout, with everything showing.
  const FRESH = { arrange: {}, hiddenParts: [], columnWidth: 260, barHeight: 46 };
  function resetAll() {
    const before = shot();
    picked = null;
    Object.assign(Seek.settings, copy(FRESH));
    localStage(before);
    const now = shot();
    Object.assign(Seek.settings, copy(before));
    save(now, before);
  }
  function putBack() {
    if (!A.moved(S())) return Seek.toast("Nothing was moved or resized");
    Seek.ui.set({ arrange: {} }).then(() => Seek.toast("Everything is back in its place"));
  }

  // A right-click on an empty bit of Seek's own frame, or of the new tab.
  document.addEventListener("contextmenu", (e) => {
    if (e.defaultPrevented || Seek.windowed || ui || !(e.target instanceof Element) || !e.target.closest("#column, #topbar, #empty") || e.target.closest("input, textarea")) return;
    e.preventDefault();
    Seek.openMenu([
      { label: "Edit mode", sub: "Move and resize everything", icon: "edit", run: start },
      ...(Seek.holiday && Seek.holiday.label() ? [{ label: Seek.holiday.label(), icon: "sparkle", run: Seek.holiday.toggle }] : []),
      { label: "Customise in Settings", icon: "settings", run: () => Seek.openPanel("settings", "layout") },
    ], e.clientX, e.clientY);
  });

  Seek.edit = { start, putBack };
})();
