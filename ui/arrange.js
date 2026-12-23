// Where every part of the interface sits and how big it is, once you've moved
// things yourself in edit mode (edit.js). Kept in one setting, `arrange`:
//   { side: { col: [{ i: ["address"], a: "" }, ...], bar: ["back", ...],
//             size: { address: { w, h, r } }, hide: ["music"] },   one per layout
//     start: { clock: { ax, x, ay, y, s, w, h, r }, ... } }        the new tab
// Nothing in it is trusted (a skin or another PC may have written it): names
// come from the lists below and numbers stay within LIMITS. With nothing in it
// for a layout, that layout is exactly Seek's own (toolbar.js).
(function () {
  const root = document.documentElement;
  const $ = (s) => document.querySelector(s);
  const column = $("#column"), bar = $("#topbar");

  // name: [label, kind, element in the column, element in the bar]
  const PARTS = {
    back: ["Back", "btn", "#back", "#back"], forward: ["Forward", "btn", "#forward", "#forward"], reload: ["Reload", "btn", "#reload", "#reload"],
    win: ["Window buttons", "win", "#column .win", "#topbar .win"],
    address: ["Address field", "field", "#address", "#t-address"],
    pins: ["Pinned tabs", "pins", "#pins", null],
    spacename: ["Space name", "title", ".space-title", null],
    profile: ["Profile picture", "face", "#profile", "#t-profile"],
    newtab: ["New tab button", "row", "#new-tab", "#t-new"],
    tabs: ["Tabs", "tabs", "#tabs", "#strip-tabs"],
    nowplaying: ["Now playing", "card", "#nowplaying", null],
    settings: ["Settings", "btn", "#open-settings", "#open-settings"], claude: ["AI chat", "btn", "#claude", "#claude"],
    music: ["Music", "btn", "#music", "#music"], downloads: ["Downloads", "btn", "#dl", "#dl"], extensions: ["Extensions", "btn", "#exts", "#exts"],
    spaces: ["Space dots", "dots", "#spaces", "#t-spaces"], newspace: ["New space", "btn", "#add-space", "#add-space"],
  };
  // The new tab screen: [label, element, how it's resized]
  const START = {
    mark: ["Seek logo", ".np-mark", "scale"], clock: ["Clock", "#clock", "scale"], field: ["Search field", "#big-field", "box"],
    tiles: ["Shortcuts", "#tiles", "scale"], hint: ["Key hints", "#empty .hint", "scale"],
  };
  const NEEDED = ["tabs", "settings", "win"]; // can be moved, not put away
  // Parts that Settings › Toolbar can hide too: one list for both, `hiddenParts`.
  const SHARED = ["address", "spacename", "spaces", "profile", "pins", "nowplaying"];
  // [smallest, biggest]. Column widths are a share of the line, the bar's are pixels.
  const LIMITS = {
    btn: { w: [22, 160], h: [22, 64], r: [0, 32] }, face: { s: [20, 64] },
    field: { w: [15, 100], bw: [80, 1200], h: [24, 72], r: [0, 36] }, row: { w: [15, 100], h: [22, 72], r: [0, 36] },
    title: { w: [15, 100], h: [20, 64] }, dots: { w: [15, 100], bw: [30, 400], h: [16, 48] },
    pins: { w: [15, 100], h: [24, 90], r: [0, 45] }, tabs: { w: [30, 100], bw: [120, 2400], h: [22, 64], r: [0, 32] },
    card: { w: [30, 100], r: [0, 36] }, win: { w: [22, 64], h: [20, 48], r: [0, 24] },
    start: { s: [0.4, 3], w: [160, 1200], h: [32, 110], r: [0, 55] },
  };
  const LAYOUTS = ["side", "sidetop", "pagebar", "arc", "top"];
  const hasColumn = (l) => l !== "top" && l !== "island";
  const hasBar = (l) => l !== "side" && l !== "island";
  const isMac = root.classList.contains("macos") || (window.SeekOS && SeekOS.mac);

  function allowed(name, zone, layout) {
    if (!PARTS[name] || (zone === "col" ? !hasColumn(layout) : !hasBar(layout))) return false;
    if (name === "tabs") return zone === (layout === "top" ? "bar" : "col");
    return !!PARTS[name][zone === "col" ? 2 : 3];
  }
  const namesFor = (layout) => Object.keys(PARTS).filter((n) => !(isMac && n === "win") && (allowed(n, "col", layout) || allowed(n, "bar", layout)));

  // Seek's own arrangement for this layout, as the settings have it now.
  function own(s, layout) {
    const { top, bottom, hidden } = SeekToolbar.arrangement({ ...s, layout });
    const hide = hidden.slice();
    const col = [], line = (...i) => { i = i.filter((n) => namesFor(layout).includes(n)); if (i.length) col.push({ i, a: "" }); };
    let barList = [];
    const early = !["after", "bottom"].includes(s.newTabButton);
    if (s.newTabButton === "hidden") hide.push("newtab");
    if (layout === "top") {
      barList = [...top, "tabs", "newtab", "address", "spaces", ...bottom, ...hidden, "profile", "win"];
      if (s.newTabButton === "bottom") barList = ["newtab", ...barList.filter((n) => n !== "newtab")];
    } else if (hasColumn(layout)) {
      if (layout === "side") { line(...top, "win"); line("address"); if (s.showControls === false) hide.push("back", "forward", "reload"); }
      else {
        barList = [...top, "address", ...(layout === "arc" ? [] : ["win"])];
        if (layout === "arc") line("win");
      }
      line("pins");
      line("spacename", "profile");
      if (early) line("newtab");
      line("tabs");
      if (!early) line("newtab");
      line("nowplaying");
      const foot = [...bottom, ...hidden].filter((n) => n !== "newspace");
      line(...foot, "spaces", "newspace");
    }
    return { col, bar: barList.filter((n) => namesFor(layout).includes(n)), size: {}, hide: [...new Set(hide)] };
  }

  const isMap = (o) => !!o && typeof o === "object" && !Array.isArray(o);
  const has = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
  const within = (v, [a, b]) => Math.min(b, Math.max(a, v));
  function cleanSize(raw, limits, inBar) {
    const out = {};
    if (!isMap(raw)) return out;
    for (const k of ["w", "h", "r", "s"]) {
      const range = (k === "w" && inBar && limits.bw) || limits[k];
      if (range && Number.isFinite(raw[k])) out[k] = Math.round(within(raw[k], range) * 100) / 100;
    }
    return out;
  }
  // The least room a part takes, to tell whether one more fits on a line.
  const least = (n) => ({ btn: 22, win: 88, face: 24, tabs: 70, field: 80 })[PARTS[n][1]] || 32;
  const ROOM = 168; // the narrowest column, inside its padding
  const fits = (list) => list.reduce((a, n) => a + least(n), 0) <= ROOM + (list.length > 8 ? 60 : 0);

  // One layout's arrangement made safe and complete: every part is in it
  // exactly once, and a part this version adds gets a place. null: Seek's own.
  function clean(all, layout, s) {
    const raw = isMap(all) && has(all, layout) && all[layout];
    if (!isMap(raw) || !LAYOUTS.includes(layout)) return null;
    const names = namesFor(layout), seen = new Set();
    const take = (list, zone) => (Array.isArray(list) ? list : []).filter((n) => typeof n === "string" && names.includes(n) && allowed(n, zone, layout) && !seen.has(n) && seen.add(n));
    const col = [];
    for (const l of Array.isArray(raw.col) ? raw.col.slice(0, 40) : []) {
      const i = take(l && l.i, "col");
      if (!i.length) continue;
      const a = ["center", "end", "spread"].includes(l.a) ? l.a : "";
      // The address always has room to say where you are: what doesn't fit beside it goes under it.
      if (i.includes("address") && !fits(i)) col.push({ i: ["address"], a: "" }, { i: i.filter((n) => n !== "address"), a });
      else col.push({ i, a });
    }
    const barList = take(raw.bar, "bar");
    const mine = own(s, layout);
    for (const n of names) {
      if (seen.has(n)) continue;
      if (mine.bar.includes(n) || !hasColumn(layout)) barList.splice(barList.includes("win") ? barList.indexOf("win") : barList.length, 0, n);
      else col.push({ i: [n], a: "" });
    }
    const hide = (Array.isArray(raw.hide) ? raw.hide : []).filter((n, i, a) => names.includes(n) && !NEEDED.includes(n) && !SHARED.includes(n) && a.indexOf(n) === i);
    const size = {};
    for (const n of names) {
      const z = cleanSize(isMap(raw.size) && has(raw.size, n) && raw.size[n], LIMITS[barList.includes(n) && PARTS[n][1] === "row" ? "btn" : PARTS[n][1]], barList.includes(n));
      if (Object.keys(z).length) size[n] = z;
    }
    return { col, bar: barList, size, hide };
  }
  function cleanStart(all) {
    const raw = isMap(all) && has(all, "start") && all.start;
    if (!isMap(raw)) return null;
    const out = {};
    for (const n of Object.keys(START)) {
      const p = has(raw, n) && isMap(raw[n]) ? raw[n] : {};
      const back = { mark: -190, clock: -115, field: -30, tiles: 85, hint: 190 }[n];
      const num = (v, or) => (Number.isFinite(v) ? Math.round(within(v, [-3000, 3000])) : or);
      const ax = ["l", "r"].includes(p.ax) ? p.ax : "c", ay = ["t", "b"].includes(p.ay) ? p.ay : "c";
      out[n] = { ax, x: num(p.x, 0), ay, y: num(p.y, back), ...cleanSize(p, LIMITS.start) };
    }
    return out;
  }
  // The whole setting made safe, for anything that brings one in from outside.
  function cleanAll(raw, s) {
    const out = {};
    for (const l of LAYOUTS) { const m = clean(raw, l, s || {}); if (m) out[l] = m; }
    const start = cleanStart(raw);
    if (start) out.start = start;
    return out;
  }

  // ------------------------------------------------------------ on the page
  // Seek's own places, to go back to.
  const homes = [column, $(".top"), $(".space-title"), $(".foot"), bar].map((box) => [box, [...box.children]]);
  let on = false, last = "", lastSize = "", lastStart = "";

  const VARS = ["w", "h", "r", "s"];
  function dress(node, size, unit) {
    for (const k of VARS) {
      const v = size && size[k];
      node.classList.toggle("ar-" + k, v != null);
      if (v == null) node.style.removeProperty("--ar-" + k);
      else node.style.setProperty("--ar-" + k, k === "s" && unit === "start" ? v : k === "w" ? v + unit : v + "px");
    }
  }
  const nodeOf = (name, zone) => $(PARTS[name][zone === "col" ? 2 : 3]);
  const nodes = {};
  for (const n of Object.keys(PARTS)) nodes[n] = { col: PARTS[n][2] && nodeOf(n, "col"), bar: PARTS[n][3] && nodeOf(n, "bar") };

  const gone = (s, m) => new Set([...m.hide, ...(s.hiddenParts || []).filter((n) => SHARED.includes(n))]);

  function restore() {
    if (!on) return;
    on = false;
    last = "";
    root.classList.remove("arranged");
    for (const n of Object.values(nodes)) for (const node of [n.col, n.bar]) if (node) { node.classList.remove("here"); dress(node); }
    for (const [box, children] of homes) box.append(...children);
    column.querySelectorAll(".ar-line").forEach((l) => l.remove());
  }

  function apply(s) {
    const layout = s.layout || "side", editing = !!Seek.editing;
    applyStart(s);
    let m = s.minimalist && !editing ? null : clean(s.arrange, layout, s);
    if (!m && editing && layout !== "island") m = own(s, layout);
    if (!m) {
      if (on) { restore(); SeekToolbar.forget(); }
      SeekToolbar.apply(s);
      return;
    }
    const hidden = gone(s, m);
    const signature = JSON.stringify([layout, m.col, m.bar, [...hidden]]), sizes = JSON.stringify(m.size);
    if (on && signature === last && sizes === lastSize) return;
    const moved = !on || signature !== last;
    on = true;
    last = signature;
    lastSize = sizes;
    root.classList.add("arranged");
    if (moved) arrange(m, hidden);
    for (const [zone, list] of [["col", m.col.flatMap((l) => l.i)], ["bar", m.bar]]) {
      for (const name of list) dress(nodes[name][zone], m.size[name], zone === "bar" || ["btn", "win"].includes(PARTS[name][1]) ? "px" : "%");
    }
  }
  function arrange(m, hidden) {
    const tabs = [nodes.tabs.col, nodes.tabs.bar], at = tabs.map((t) => [t.scrollTop, t.scrollLeft]);
    const park = $("#tool-park");
    for (const n of Object.values(nodes)) for (const node of [n.col, n.bar]) if (node) { node.classList.remove("here"); dress(node); park.append(node); }
    const put = (name, zone, into) => {
      if (hidden.has(name)) return;
      nodes[name][zone].classList.add("here");
      into.append(nodes[name][zone]);
    };
    column.querySelectorAll(".ar-line").forEach((l) => l.remove());
    m.col.forEach((l, n) => {
      const box = document.createElement("div");
      box.className = "ar-line" + (l.i.includes("tabs") ? " grow" : "") + (l.a ? " at-" + l.a : "");
      box.setAttribute("data-tauri-drag-region", "");
      box.dataset.line = n;
      for (const name of l.i) put(name, "col", box);
      column.append(box);
      if (l.i.includes("tabs")) column.append($("#prompts")); // its cards stay under the tabs
    });
    for (const name of m.bar) {
      if (name === "win") bar.append($("#t-prompts"));
      put(name, "bar", bar);
    }
    tabs.forEach((t, i) => { [t.scrollTop, t.scrollLeft] = at[i]; }); // moving it had put it back to the top
  }

  function applyStart(s) {
    const start = cleanStart(s.arrange);
    const signature = JSON.stringify(start);
    if (signature === lastStart) return;
    lastStart = signature;
    root.classList.toggle("start-moved", !!start);
    for (const [name, [, sel]] of Object.entries(START)) {
      const node = $(sel), p = start && start[name];
      dress(node, p, "start");
      if (p && p.w) node.style.setProperty("--ar-w", p.w + "px");
      node.style.left = p ? place(p.ax, p.x) : "";
      node.style.top = p ? place(p.ay, p.y) : "";
    }
  }
  // Measured from the nearest edge or the middle, so it holds in any window
  // size; never outside the screen.
  const place = (from, v) => `clamp(24px, ${from === "c" ? `calc(50% + ${v}px)` : "lt".includes(from) ? v + "px" : `calc(100% - ${v}px)`}, calc(100% - 24px))`;

  window.SeekArrange = {
    PARTS, START, NEEDED, SHARED, LIMITS, LAYOUTS, apply, own, clean, cleanStart, cleanAll, allowed, fits, gone, hasColumn, hasBar, namesFor, nodes,
    is: () => on,
    moved: (s) => isMap(s.arrange) && Object.keys(s.arrange).length > 0,
  };
})();
