// Seek's interface: the column (or the bar across the top), and everything
// drawn over the page. It never touches a page; it asks the app and redraws
// when told something changed.
const { invoke } = window.__TAURI__.core;
// Events for this window's interface only (each Seek window has its own).
const listen = (ev, fn) => window.__TAURI__.webview.getCurrentWebview().listen(ev, fn);
const $ = (s, el = document) => el.querySelector(s);
const root = document.documentElement;

const Seek = (window.Seek = {
  // What keeps passwords encrypted, and what to say after "make Seek the default".
  vaultName: SeekOS.win ? "your Windows account" : SeekOS.mac ? "a key in your Mac's keychain" : "a key in your system's keyring",
  defaultSaid: () => (SeekOS.win ? "In the Windows window that opened, click \"Set default\" at the top." : SeekOS.mac ? "Choose \"Use Seek\" in the question macOS asks." : "Done. Links from other apps open in Seek now."),
  layers: window.SeekLayers, // dismiss.js: how panels, menus and dialogs close
  state: { tabs: [], spaces: [], activeSpace: 0, active: null, blocked: 0 },
  settings: {},
  area: [260, 8, 1000, 800],
  overlayOpen: null, // "palette" | "panel" | null
  // This page also runs in the Settings window (index.html?window=settings),
  // where only the panel shows.
  windowed: new URLSearchParams(location.search).get("window") === "settings",
  full: false, // F11 (browser.rs: toggle_full)
});
root.classList.toggle("settings-window", Seek.windowed);

// ------------------------------------------------------------ helpers
function el(tag, cls, html) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (html != null) e.innerHTML = html;
  return e;
}
function esc(s) {
  return String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
}
function hostOf(url) {
  try { return new URL(url).hostname.replace(/^www\./, ""); } catch { return ""; }
}
function nameOf(tab) {
  if (tab.title && tab.title !== tab.url) return tab.title.replace(/^\(\d+\+?\)\s*/, "");
  return hostOf(tab.url) || tab.url || "New Tab";
}
function badgeOf(tab) {
  const m = /^\((\d+\+?)\)/.exec(tab.title || "");
  return m ? m[1] : "";
}
function favicon(tab, size = 16) {
  if (tab.start) return `<span class="fav"><img src="logo.png" width="${size}" height="${size}" alt=""></span>`;
  const letter = (hostOf(tab.url) || nameOf(tab) || "?")[0].toUpperCase();
  const fallback = `<span class="letter">${esc(letter)}</span>`;
  if (tab.favicon && /^(https?:|data:)/.test(tab.favicon)) {
    return `<span class="fav"><img src="${esc(tab.favicon)}" width="${size}" height="${size}" alt="" data-letter="${esc(letter)}"></span>`;
  }
  return `<span class="fav">${fallback}</span>`;
}
// A site icon that fails to load (or loads as an empty 1×1 picture) becomes
// the site's first letter.
function letterFor(img) {
  img.replaceWith(Object.assign(document.createElement("span"), { className: "letter", textContent: img.dataset.letter }));
}
document.addEventListener("error", (e) => {
  const img = e.target;
  if (img.tagName === "IMG" && img.dataset.letter) letterFor(img);
}, true);
document.addEventListener("load", (e) => {
  const img = e.target;
  if (img.tagName === "IMG" && img.dataset.letter && img.naturalWidth <= 2) letterFor(img);
}, true);
Seek.favicon = favicon;
Seek.esc = esc;
Seek.hostOf = hostOf;
Seek.nameOf = nameOf;

// The page in front, or null: a new tab (the Start page) has no page, so the
// field, the star, menus and covers treat it like having nothing open.
function activeTab() { return Seek.state.tabs.find((t) => t.id === Seek.state.active && !t.start) || null; }
function currentSpace() { return Seek.state.spaces.find((s) => s.id === Seek.state.activeSpace) || Seek.state.spaces[0]; }
function spaceTabs() { return Seek.state.tabs.filter((t) => t.space === Seek.state.activeSpace); }
// "chrome://settings" and the like, typed: Seek's own.
// `id`: the extension it is about.
Seek.ownPage = (name, id) => {
  const part = { extensions: "extensions", "password-manager": "passwords" }[name];
  if (["history", "downloads", "bookmarks"].includes(name)) Seek.openPanel(name);
  else Seek.openPanel("settings", part, id ? "#" + id : undefined);
};
Seek.splitPair = splitPair;
function splitPair() {
  const s = currentSpace();
  return s && s.split ? [s.split[0], s.split[1]] : null;
}

let toastTimer;
function toast(text, ms = Math.min(6000, Math.max(1800, String(text).length * 55))) {
  const t = $("#toast");
  t.textContent = text;
  t.hidden = false;
  placeToast(t);
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => (t.hidden = true), ms);
}
Seek.toast = toast;
// A web page lies over the interface, so in the middle of the window nobody
// would see it: beside the page then, in the column or the bar.
function placeToast(t) {
  t.classList.remove("beside");
  t.removeAttribute("style");
  if (Seek.windowed || !activeTab() || Seek.overlayOpen || !Seek.area) return;
  const [x, y, w] = Seek.area, right = innerWidth - x - w;
  const at = x >= 160 ? [0, x] : right >= 160 ? [x + w, right] : null;
  if (at) {
    const shown = (sel) => { const r = $(sel)?.getBoundingClientRect(); return r && r.height ? r.top : innerHeight; };
    Object.assign(t.style, { left: at[0] + at[1] / 2 + "px", maxWidth: at[1] - 16 + "px", bottom: innerHeight - Math.min(shown("#prompts"), shown("#column .foot")) + 8 + "px" });
  } else if (y >= 34) Object.assign(t.style, { top: "3px", bottom: "auto" });
  else return;
  t.classList.add("beside");
}

// ------------------------------------------------------------ settings -> look
function applyLook() {
  const s = Seek.settings;
  SeekLook.apply(s, currentSpace());
  root.classList.toggle("top-layout", s.layout === "top");
  root.classList.toggle("island-layout", s.layout === "island");
  for (const l of ["sidetop", "pagebar", "arc"]) root.classList.toggle(l + "-layout", s.layout === l);
  const bar = ["top", "sidetop", "pagebar", "arc"].includes(s.layout);
  // F11: both tuck away, whatever the settings say.
  root.classList.toggle("bar-tucks", (!!s.barAutohide || Seek.full) && bar);
  SeekGlass.apply(s);
  SeekArrange.apply(s); // your own arrangement (edit mode), or Seek's: toolbar.js
  placeBar();
  root.classList.toggle("folded", (!!s.folded || Seek.full) && s.layout !== "top");
  root.classList.toggle("right", !!s.columnRight);
  root.classList.toggle("no-inset", !s.pageInset || Seek.full);
  for (const look of ["plain", "gradient", "dots", "aurora", "sunset", "paper", "own", "image"]) root.classList.toggle("look-" + look, s.newTabLook === look);
  // Your own picture: read once from Seek's folder, then kept.
  if (s.newTabLook === "image" && !Seek.ntImage) {
    Seek.ntImage = "loading";
    invoke("newtab_image_get").then((d) => { Seek.ntImage = d || ""; if (d) root.style.setProperty("--nt-image", `url("${d}")`); });
  }
  // Compact: the default column is narrower (small screens); a set width stays.
  const col = s.columnWidth || 260;
  root.style.setProperty("--column", (s.density === "compact" && col === 260 ? 224 : col) + "px");
  for (const id of ["#back", "#forward", "#reload"]) $(id).style.visibility = s.showControls === false && s.layout === "side" && !SeekArrange.is() ? "hidden" : "";
  placeNewTab();
}
// The New Tab row: above the tabs, or below them.
function placeNewTab() {
  if (SeekArrange.is()) return; // it has its place
  const row = $("#new-tab"), tabs = $("#tabs");
  const below = Seek.settings.newTabButton === "after" || Seek.settings.newTabButton === "bottom";
  if (below && row.previousElementSibling !== tabs) tabs.after(row);
  else if (!below && row.nextElementSibling !== tabs) tabs.before(row);
}
matchMedia("(prefers-color-scheme: dark)").addEventListener("change", applyLook);

function placeStage([x, y, w, h]) {
  Seek.area = [x, y, w, h];
  Object.assign($("#stage").style, { left: x + "px", top: y + "px", width: w + "px", height: h + "px", right: "auto", bottom: "auto" });
  // browser.rs leaves this line free: above the page, or below it when the Island's dock is on top.
  const under = Seek.settings?.layout === "island" && Seek.settings.islandTop;
  Object.assign($("#ask-bar").style, { left: x + "px", width: w + "px", top: (under ? y + h : y - 46) + "px" });
  placeBar();
  drawSplitHandle();
  placeOverlay(); // what's open over the page stays on it
}
// The overlay only catches the pointer over the page's part of the window
// (its "catch" layer), so Seek's own column and bar stay clickable. Panels are
// a card in the middle of that part, with room around it to click.
function placeOverlay() {
  if (Seek.windowed) return;
  const [x, y, w, h] = Seek.area;
  const c = $("#overlay > .catch");
  if (c) Object.assign(c.style, { left: x + "px", top: y + "px", width: w + "px", height: h + "px" });
  const p = $("#overlay > .panel");
  if (!p) return;
  const gap = Math.round(Math.max(16, Math.min(40, Math.min(w, h) * 0.05)));
  let top = y, bottom = y + h;
  // Island: clear of the floating dock and the window buttons (island.rs).
  if (root.classList.contains("island-layout")) {
    if (Seek.settings.islandTop) top = Math.max(top, 68);
    else { bottom = Math.min(bottom, innerHeight - 72); top = Math.max(top, 46 - gap); }
  }
  const pw = Math.min(1080, w - 2 * gap), ph = Math.min(780, bottom - top - 2 * gap);
  Object.assign(p.style, {
    left: Math.round(x + (w - pw) / 2) + "px", top: Math.round(top + (bottom - top - ph) / 2) + "px",
    width: pw + "px", height: ph + "px",
  });
}
Seek.placeOverlay = placeOverlay;
// "Bar above the page" and Slim bar (layout "arc"): the bar sits exactly over the page.
function placeBar() {
  const tb = $("#topbar"), a = Seek.area;
  const pagebar = root.classList.contains("pagebar-layout"), arc = root.classList.contains("arc-layout");
  // Where only the page's part has a bar, so does the strip that brings it back.
  Object.assign($("#bar-strip").style, a && (pagebar || arc) ? { left: a[0] + "px", width: a[2] + "px", right: "auto" } : { left: "", width: "", right: "" });
  if (!a || !(pagebar || arc)) { Object.assign(tb.style, { left: "", width: "", right: "", top: "", height: "" }); return; }
  // As browser.rs lays the page out: Slim bar's strip is 10 px less than the bar.
  const h = Seek.settings.barHeight || 46, slim = h - 10;
  Object.assign(tb.style, { left: a[0] + "px", width: a[2] + "px", right: "auto", top: (arc ? Math.max(0, a[1] - slim - ($("#ask-bar").hidden ? 0 : 46)) : 0) + "px", height: (arc ? slim : h) + "px" });
}

// ------------------------------------------------------------ a tab's own volume
// In whole percent, 0 is muted. While you turn it, the app's answer lags a
// little behind: what you set counts, and it is told at most every 50 ms.
const turning = new Map(); // tab id -> { pct, told, timer }
function volumeOf(t) { return turning.get(t.id)?.pct ?? (t.muted ? 0 : Math.round((t.volume ?? 1) * 100)); }
function soundIcon(t) { const v = volumeOf(t); return v === 0 ? "muted" : v < 60 ? "soundlow" : "sound"; }
function setVolume(id, pct) {
  pct = Math.max(0, Math.min(100, Math.round(pct)));
  const w = turning.get(id) || { told: null, sending: 0 };
  w.pct = pct;
  turning.set(id, w);
  const tell = () => { w.sending = 0; if (w.told !== w.pct) { w.told = w.pct; invoke("set_volume", { id, volume: w.pct / 100 }); } };
  if (!w.sending) w.sending = setTimeout(tell, 50);
  clearTimeout(w.timer);
  w.timer = setTimeout(() => { turning.delete(id); draw(); }, 900);
}
// The slider, as a row in a menu. The speaker mutes, and brings the sound back.
function volumeRow(t) {
  const box = el("div", "menu-vol"), mute = el("button"), input = el("input"), out = el("output");
  Object.assign(input, { type: "range", min: 0, max: 100, step: 1 });
  input.setAttribute("aria-label", "Volume of this tab");
  let last = Math.round((t.volume ?? 1) * 100);
  const show = (v) => {
    input.value = v;
    out.textContent = v + "%";
    mute.innerHTML = icon(v === 0 ? "muted" : v < 60 ? "soundlow" : "sound", 15);
    mute.title = v ? "Mute" : "Unmute";
    mute.setAttribute("aria-label", mute.title);
  };
  const go = (v) => { v = Math.max(0, Math.min(100, v)); if (v) last = v; show(v); setVolume(t.id, v); };
  input.addEventListener("input", () => go(Number(input.value)));
  mute.addEventListener("click", () => go(Number(input.value) ? 0 : last));
  box.addEventListener("wheel", (e) => { e.preventDefault(); const n = notches(e); if (n) go(Number(input.value) + n * 5); }, { passive: false });
  box.append(mute, input, out);
  show(volumeOf(t));
  return box;
}
Seek.volumeMenu = (t, x, y, anchor) => openMenu([{ custom: el("div", "menu-title", "Volume of this tab") }, { custom: volumeRow(t) }], x, y, anchor);
Seek.volumeOf = volumeOf;
Seek.soundIcon = soundIcon;
// A mouse wheel's steps, up is louder; a touchpad's small ones are added up.
let wheelSum = 0, wheelAt = 0;
function notches(e) {
  if (e.shiftKey || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return 0;
  if (Date.now() - wheelAt > 300) wheelSum = 0;
  wheelAt = Date.now();
  wheelSum -= e.deltaMode ? e.deltaY * 33 : e.deltaY;
  const n = Math.trunc(wheelSum / 50);
  if (!n) return 0;
  wheelSum = 0;
  return Math.sign(n);
}

// ------------------------------------------------------------ drawing
function tabRow(tab) {
  const b = el("button", "row " + (tab.start ? "start" : tab.state));
  b.dataset.id = tab.id;
  b.draggable = true;
  if (tab.id === Seek.state.active) b.classList.add("active");
  if (tab.loading) b.classList.add("loading");
  if (tab.private) b.classList.add("private");
  const pair = splitPair();
  if (pair && pair.includes(tab.id)) b.classList.add("split-mate");
  const badge = badgeOf(tab);
  const sound = tab.audible || tab.muted || turning.has(tab.id)
    ? `<span class="snd" data-act="mute" title="${tab.muted ? "Unmute" : "Mute"} (Ctrl+Shift+M)\nVolume ${volumeOf(tab)}%: scroll here or right-click to change it">${turning.has(tab.id) ? `<b>${volumeOf(tab)}</b>` : icon(soundIcon(tab), 14)}</span>`
    : "";
  const zz = tab.crashed ? `<span class="snd crash" title="This page crashed: open it to reload">!</span>`
    : tab.state === "asleep" ? `<span class="snd zz" title="Asleep: reloads when opened">${icon("zzz", 12)}</span>` : "";
  b.innerHTML = `${favicon(tab)}<span class="title">${esc(nameOf(tab))}</span>
    ${badge ? `<span class="badge" style="position:static">${esc(badge)}</span>` : ""}
    <span class="end">${sound}${zz}<span class="x" data-act="close" title="Close (Ctrl+W)">${icon("close", 13, 2)}</span></span>`;
  b.title = tab.start ? nameOf(tab) : `${nameOf(tab)}\n${tab.url}`;
  if (tab.group != null) {
    const g = groupOf(tab.group);
    if (g) { b.dataset.group = g.id; b.classList.add("in-group"); b.style.setProperty("--g", g.color); }
  }
  return b;
}

// ------------------------------------------------------------ tab groups
function groupOf(id) { return (Seek.state.groups || []).find((g) => g.id === id); }
function groupHead(g, count, hasActive) {
  const b = el("button", "group-head" + (g.collapsed ? " collapsed" : ""));
  b.dataset.groupHead = g.id;
  b.style.setProperty("--g", g.color);
  b.innerHTML = `<i class="gdot"></i><span class="gname">${esc(g.name)}</span><span class="gcount">${count}</span>${icon("forward", 12, 2)}`;
  b.title = g.collapsed ? "Show this group's tabs" : "Fold this group";
  if (hasActive && g.collapsed) b.classList.add("has-active");
  return b;
}
// Rows for the column: groups get a header, their tabs follow; a folded
// group shows only its header (and the tab you're on, if it's in there).
function rowsWithGroups(loose) {
  const out = [];
  let i = 0;
  while (i < loose.length) {
    const t = loose[i];
    const g = t.group != null ? groupOf(t.group) : null;
    if (!g) { out.push(tabRow(t)); i++; continue; }
    const run = [];
    while (i < loose.length && loose[i].group === g.id) run.push(loose[i++]);
    const hasActive = run.some((x) => x.id === Seek.state.active);
    out.push(groupHead(g, run.length, hasActive));
    for (const x of run) if (!g.collapsed || x.id === Seek.state.active) out.push(tabRow(x));
  }
  return out;
}
function groupMenu(id, x, y) {
  const g = groupOf(id);
  if (!g) return;
  const name = el("input", "text-in");
  name.value = g.name;
  name.addEventListener("keydown", (e) => { if (e.key === "Enter") { invoke("group_edit", { id, name: name.value }); closeMenu(); } });
  const colors = el("div", "colors");
  for (const c of ["#5b6cff", "#e5484d", "#30a46c", "#f76b15", "#8e4ec6", "#0091ff", "#d6409f", "#978365"]) {
    const s = el("button", "swatch" + (c === g.color ? " on" : ""));
    s.style.setProperty("--c", c);
    s.addEventListener("click", () => { invoke("group_edit", { id, color: c }); closeMenu(); });
    colors.append(s);
  }
  const any = el("input", "color-pick");
  any.type = "color";
  any.value = /^#[0-9a-f]{6}$/i.test(g.color) ? g.color : "#5b6cff";
  any.title = "Any colour";
  any.addEventListener("change", () => invoke("group_edit", { id, color: any.value }));
  colors.append(any);
  Seek.openMenu([
    { custom: name }, { custom: colors }, "-",
    { label: g.collapsed ? "Show tabs" : "Fold group", icon: "forward", run: () => invoke("group_edit", { id, collapsed: !g.collapsed }) },
    { label: "New tab in this group", icon: "plus", run: async () => {
      const first = Seek.state.tabs.find((t) => t.group === id);
      if (!first) return;
      await invoke("select_tab", { id: first.id });
      await Seek.newTab();
      const now = await invoke("snapshot");
      if (now.active != null) invoke("group_set", { tab: now.active, group: id });
    } },
    { label: "Ungroup", icon: "close", run: () => invoke("group_delete", { id, closeTabs: false }) },
    { label: "Close the group's tabs", icon: "trash", danger: true, run: () => invoke("group_delete", { id, closeTabs: true }) },
  ], x, y);
  setTimeout(() => name.focus(), 0);
}

function pinTile(tab) {
  const b = el("button", "pin " + tab.state);
  b.dataset.id = tab.id;
  b.draggable = true;
  if (tab.id === Seek.state.active) b.classList.add("active");
  if (tab.loading) b.classList.add("loading");
  const badge = badgeOf(tab);
  b.innerHTML = favicon(tab, 20) + `<span class="pt">${esc(nameOf(tab))}</span>` + (badge ? `<span class="badge">${parseInt(badge, 10) > 9 ? "9+" : esc(badge)}</span>` : "");
  // The small tile has room for one digit; the whole number is in the hint.
  b.title = `${nameOf(tab)}${badge ? ` (${badge})` : ""}\n${tab.url}`;
  return b;
}

function spaceDot(space) {
  const b = el("button", "dot" + (space.id === Seek.state.activeSpace ? " on" : ""));
  b.dataset.space = space.id;
  b.style.setProperty("--c", space.color);
  b.title = space.name;
  b.innerHTML = space.icon ? `<span class="emoji">${esc(space.icon)}</span>` : "<i></i>";
  return b;
}

let inSight = "";
function draw() {
  // Mid-drag, redrawing the rows would cancel the drag: wait for the drop.
  if (Seek.dragging) { Seek.pendingDraw = true; return; }
  applyLook();
  const tabs = spaceTabs();
  const pins = tabs.filter((t) => t.pinned);
  const loose = tabs.filter((t) => !t.pinned);
  $("#pins").replaceChildren(...pins.map(pinTile));
  // Rows glide to their new place (opened, closed, moved) instead of jumping:
  // first/last/invert/play with transforms only, and new rows fade in.
  const before = new Map([...document.querySelectorAll("#tabs [data-id], #tabs [data-group-head]")].map((r) => [r.dataset.id || "g" + r.dataset.groupHead, r.getBoundingClientRect().top]));
  $("#tabs").replaceChildren(...rowsWithGroups(loose));
  if (before.size && !root.classList.contains("battery") && !root.classList.contains("still-tabs") && !matchMedia("(prefers-reduced-motion: reduce)").matches) {
    for (const r of document.querySelectorAll("#tabs [data-id], #tabs [data-group-head]")) {
      const key = r.dataset.id || "g" + r.dataset.groupHead;
      const was = before.get(key);
      if (was == null) { r.animate([{ opacity: 0, transform: "translateY(-4px)" }, { opacity: 1, transform: "none" }], { duration: 160, easing: "cubic-bezier(.2,.7,.2,1)" }); continue; }
      const dy = was - r.getBoundingClientRect().top;
      if (Math.abs(dy) > 1) r.animate([{ transform: `translateY(${dy}px)` }, { transform: "none" }], { duration: 180, easing: "cubic-bezier(.2,.7,.2,1)" });
    }
  }
  const space = currentSpace();
  $("#space-name").textContent = space ? space.name : "";
  $("#spaces").replaceChildren(...Seek.state.spaces.map(spaceDot));
  $("#t-spaces").replaceChildren(...(Seek.state.spaces.length > 1 ? Seek.state.spaces.map(spaceDot) : []));
  $("#strip-tabs").replaceChildren(...pins.map(pinTile), ...loose.map(tabRow));
  // The tab you switched to is in sight, however many there are. Only then:
  // a redraw doesn't undo your own scrolling.
  SeekGlass.glide();
  const shown = `${Seek.state.active} ${Seek.settings.layout}`;
  if (shown !== inSight) {
    inSight = shown;
    for (const row of document.querySelectorAll("#tabs .active, #strip-tabs .active")) row.scrollIntoView({ block: "nearest", inline: "nearest" });
  }

  const tab = activeTab();
  for (const a of [$("#address"), $("#t-address")]) {
    const host = $(".host", a);
    // Too long to fit: a site loses its beginning, never its end (the part
    // that says whose it is).
    const site = tab ? hostOf(tab.url) : "";
    const text = el("bdi");
    text.textContent = tab ? (site || tab.url) : "Search or enter address";
    host.replaceChildren(text);
    host.classList.toggle("site", !!site);
    host.classList.toggle("placeholder", !tab);
    $(".lock", a).innerHTML = icon(tab ? (tab.url.startsWith("https:") ? "lock" : "globe") : "search", 14);
    // A page in another language: a Translate button (only on a click does
    // anything go to Google).
    let tb = $(".translate", a);
    if (tab && canTranslate(tab)) {
      if (!tb) { tb = el("span", "translate", icon("globe", 14)); tb.title = "Translate this page"; a.insertBefore(tb, $(".host", a).nextSibling); }
      tb.onclick = (e) => { e.stopPropagation(); const r = tb.getBoundingClientRect(); translateMenu(tab, r.left, r.bottom + 4); };
    } else if (tb) tb.remove();
    // Zoomed page: its zoom shows in the field; a click puts it back.
    let zb = $(".zoom", a);
    const zoomed = tab && tab.zoom && Math.abs(tab.zoom - (Seek.settings.pageZoom || 100) / 100) > 0.01;
    if (zoomed) {
      if (!zb) { zb = el("span", "zoom"); zb.title = "Zoom for this site (Ctrl+0 to reset). Click to reset."; a.insertBefore(zb, $(".host", a).nextSibling); }
      zb.textContent = Math.round(tab.zoom * 100) + "%";
      zb.onclick = (e) => { e.stopPropagation(); invoke("edit_site", { host: hostOf(tab.url), zoom: 0 }); };
    } else if (zb) zb.remove();
    const star = $(".star", a);
    if (star) {
      star.innerHTML = tab ? icon("star", 14) : "";
      star.classList.toggle("on", !!(tab && tab.bookmarked));
      star.title = tab && tab.bookmarked ? "Remove bookmark (Ctrl+D)" : "Bookmark (Ctrl+D)";
    }
  }
  // The tab in front crashed: a card with Reload instead of a white page.
  $("#crashed").hidden = !(tab && tab.crashed);
  if (tab && tab.crashed) $("#crashed .crash-sub").textContent = `${nameOf(tab)} stopped working. Your other tabs are fine.`;
  // The page couldn't be reached: Seek's card instead of the engine's error page.
  const lost = tab && !tab.crashed && !splitPair() && tab.failed;
  $("#unreached").hidden = !lost;
  if (lost) {
    const site = hostOf(tab.url) || "This site";
    const [title, sub] = {
      // How the engine's own page for these looks is one press away: only there can you go on.
      cert: ["This site isn't safe to open", `${site} can't prove that it's really itself. Someone could be reading along, so passwords and cards don't belong there.`],
      loop: ["This page sends you in circles", `${site} keeps sending Seek from one address to the next. Removing its cookies often helps.`],
      odd: ["This site gave a strange answer", `${site} sent something Seek can't show. Try again in a moment.`],
      missing: ["This page isn't here", `${site} has nothing at this address. It may have moved.`],
      denied: ["This page is locked", `${site} doesn't let you see this page.`],
      broken: ["This site has a problem", `${site} couldn't make the page. That's on their side: try again in a moment.`],
      name: ["Can't find this site", `There's no site at ${site}. Check the address for a typo.`],
      offline: ["You're offline", "The page opens by itself when you're back online."],
      network: ["Can't reach this site", `${site} is in your own network. Is it on? If it is, allow Seek in System Settings \u203a Privacy & Security \u203a Local Network.`],
      unsafe: ["This site isn't safe to open", `${site} can't prove that it's really itself, so Seek didn't connect. Is your Mac's date right? Then try again later.`],
      slow: ["This site isn't answering", `${site} took too long. It may be busy or down.`],
      refused: ["Can't reach this site", `${site} didn't let Seek connect. It may be down for a moment.`],
    }[lost];
    $("#unreached .crash-title").textContent = title;
    $("#unreached .crash-sub").textContent = sub;
    const again = $("#unreached-retry");
    $("#unreached-back").hidden = lost !== "cert";
    $("#unreached-more").hidden = lost !== "cert";
    again.hidden = lost === "cert";
    again.disabled = tab.loading;
    again.textContent = tab.loading ? "Trying\u2026" : "Try again";
  }
  // Phone preview: the page sits phone-sized in the middle; dim the card around it.
  $("#stage").classList.toggle("phone", !!(tab && phoneSizes.has(tab.id)));
  const wasHidden = $("#empty").style.display === "none";
  $("#empty").style.display = tab && !Seek.editing ? "none" : "";
  if (!tab && wasHidden && Seek.reloadTiles) Seek.reloadTiles();
  drawSplitHandle();
  if (!Seek.windowed) document.title = tab ? `${nameOf(tab)} - Seek` : "Seek";
  if (Seek.afterDraw) Seek.afterDraw(tab);
  if (Seek.editing) Seek.editing.refresh();
}
Seek.draw = draw;
Seek.activeTab = activeTab;
Seek.currentSpace = currentSpace;
Seek.el = el;

function drawSplitHandle() {
  const h = $("#split-handle");
  const s = currentSpace();
  const pair = splitPair();
  if (!pair || !pair.includes(Seek.state.active) || Seek.overlayOpen) { h.style.display = "none"; return; }
  const share = s.split[2] || 0.5;
  const w = Seek.area[2];
  const left = Math.round((w - 6) * Math.min(0.8, Math.max(0.2, share)));
  Object.assign(h.style, { display: "block", left: left + "px" });
}

// ------------------------------------------------------------ static icons
function paintIcons() {
  for (const [sel, name] of [
    ["#back", "back"], ["#forward", "forward"], ["#reload", "reload"],
    ["#open-settings", "settings"], ["#add-space", "plus"], ["#t-new", "plus"],
    ["#claude", "claude"], ["#exts", "puzzle"], ["#music", "music"],
  ]) $(sel).innerHTML = icon(name, 16);
  document.querySelectorAll("[data-win]").forEach((b) => {
    b.innerHTML = icon(b.dataset.win === "close" ? "close" : b.dataset.win, b.dataset.win === "maximize" ? 12 : 14);
  });
  $("#new-tab .fav").innerHTML = icon("plus", 13, 2);
  $("#big-field").innerHTML = `${icon("search", 17)}<span>Search or enter address</span>`;
  $("#empty .hint").innerHTML = [["Ctrl T", "new tab"], ["Ctrl K", "switch tabs"], ["Ctrl J", "AI chat"], ["Ctrl ,", "settings"]]
    .map(([k, w]) => `<span><kbd>${k}</kbd>${w}</span>`).join("");
}

// ------------------------------------------------------------ clicks
// Switching happens on mouse-down, not on click: pages redraw the column all
// the time (titles, icons, loading), and a row redrawn between press and
// release swallowed the click, so it sometimes took two. "Double-click to
// switch tabs" in Settings turns the old way back on, deliberately.
function tabClick(e) {
  const head = e.target.closest("[data-group-head]");
  if (head) {
    const g = groupOf(Number(head.dataset.groupHead));
    if (g) invoke("group_edit", { id: g.id, collapsed: !g.collapsed });
    return;
  }
  // Close and mute act on press + release (tabRelease), not on click: a
  // redraw between the two swallowed the click, so closing took two clicks.
}
function tabAct(id, act) {
  if (act === "close") invoke("close_tab", { id });
  else if (act === "mute") invoke("toggle_mute", { id });
}
// A press remembers which tab (by id, so a redraw can't lose it); letting go
// on that same tab without moving switches to it. Moving starts a drag instead.
let press = null;
function tabPress(e) {
  if (e.button > 1) { press = null; return; }
  const row = e.target.closest("[data-id]");
  const act = e.target.closest("[data-act]")?.dataset.act || "";
  press = row ? { button: e.button, id: Number(row.dataset.id), x: e.clientX, y: e.clientY, act } : null;
}
function tabRelease(e) {
  const p = press;
  press = null;
  if (!p || e.button !== p.button) return;
  const row = e.target.closest("[data-id]");
  if (!row || Number(row.dataset.id) !== p.id) return;
  // Middle button: closes a tab, never a pinned one.
  if (p.button === 1) { if (!row.classList.contains("pin")) invoke("close_tab", { id: p.id }); return; }
  if (p.act) {
    // Same button under the mouse when let go (found again by id after a redraw).
    if ((e.target.closest("[data-act]")?.dataset.act || "") === p.act) tabAct(p.id, p.act);
    return;
  }
  if (Seek.settings.doubleClickTabs) return;
  if (Math.abs(e.clientX - p.x) > 4 || Math.abs(e.clientY - p.y) > 4) return;
  if (p.id !== Seek.state.active) invoke("select_tab", { id: p.id });
}
document.addEventListener("dragstart", () => { press = null; }, true);
for (const list of ["#tabs", "#pins", "#strip-tabs"]) {
  const l = $(list);
  // Over a tab's speaker the wheel turns that tab's volume.
  l.addEventListener("wheel", (e) => {
    const t = e.target.closest('[data-act="mute"]') && Seek.state.tabs.find((x) => x.id === Number(e.target.closest("[data-id]")?.dataset.id));
    if (!t || Math.abs(e.deltaX) > Math.abs(e.deltaY)) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    const n = notches(e);
    if (n) { setVolume(t.id, volumeOf(t) + n * 5); draw(); }
  }, { passive: false });
  l.addEventListener("click", tabClick);
  l.addEventListener("mousedown", tabPress);
  l.addEventListener("mouseup", tabRelease);
  l.addEventListener("dblclick", (e) => {
    const row = e.target.closest("[data-id]");
    if (row && Seek.settings.doubleClickTabs && !e.target.closest("[data-act]")) invoke("select_tab", { id: Number(row.dataset.id) });
  });
  l.addEventListener("mousedown", (e) => { if (e.button === 1) e.preventDefault(); }); // no autoscroll
  l.addEventListener("contextmenu", (e) => {
    const head = e.target.closest("[data-group-head]");
    if (head) { e.preventDefault(); groupMenu(Number(head.dataset.groupHead), e.clientX, e.clientY); return; }
    const row = e.target.closest("[data-id]");
    if (!row) return;
    e.preventDefault();
    const t = e.target.closest('[data-act="mute"]') && Seek.state.tabs.find((x) => x.id === Number(row.dataset.id));
    if (t) return Seek.volumeMenu(t, e.clientX, e.clientY);
    tabMenu(Number(row.dataset.id), e.clientX, e.clientY);
  });
}
for (const s of ["#spaces", "#t-spaces"]) {
  $(s).addEventListener("click", (e) => {
    const d = e.target.closest("[data-space]");
    if (d) invoke("switch_space", { id: Number(d.dataset.space) });
  });
  $(s).addEventListener("contextmenu", (e) => {
    const d = e.target.closest("[data-space]");
    if (!d) return;
    e.preventDefault();
    spaceMenu(Number(d.dataset.space), e.clientX, e.clientY);
  });
  // Middle click closes a space, like a tab. An empty space goes at once;
  // one with tabs asks first (one more click), since its tabs go with it.
  // Press and release, as for tabs: a redraw in between loses a click.
  let pressed = "";
  $(s).addEventListener("mousedown", (e) => {
    pressed = (e.button === 1 && e.target.closest("[data-space]")?.dataset.space) || "";
    if (pressed) e.preventDefault();
  });
  $(s).addEventListener("mouseup", (e) => {
    const id = e.button === 1 && pressed;
    pressed = "";
    if (id && e.target.closest("[data-space]")?.dataset.space === id) closeSpace(Number(id), e.clientX, e.clientY);
  });
}
function closeSpace(id, x, y) {
  const s = Seek.state.spaces.find((s) => s.id === id);
  if (!s) return;
  if (Seek.state.spaces.length < 2) { toast("This is your only space, so it stays"); return; }
  const n = Seek.state.tabs.filter((t) => t.space === id).length;
  if (!n) { invoke("delete_space", { id }); return; }
  openMenu([{ label: `Close "${s.name || "space"}" and its ${n} tab${n > 1 ? "s" : ""}`, icon: "trash", danger: true,
    run: () => invoke("delete_space", { id }) }], x, y);
}
// Two fingers sideways on the column (or Shift+wheel) moves between spaces.
let wheelAcc = 0, wheelTimer;
$("#column").addEventListener("wheel", (e) => {
  const dx = Math.abs(e.deltaX) > Math.abs(e.deltaY) ? e.deltaX : (e.shiftKey ? e.deltaY : 0);
  if (!dx || Seek.state.spaces.length < 2) return;
  wheelAcc += dx;
  clearTimeout(wheelTimer);
  wheelTimer = setTimeout(() => (wheelAcc = 0), 250);
  if (Math.abs(wheelAcc) > 120) {
    invoke("shortcut", { name: wheelAcc > 0 ? "next-space" : "previous-space" });
    wheelAcc = 0;
  }
}, { passive: true });

// The tabs in the top bar scroll with an ordinary mouse wheel.
$("#strip-tabs").addEventListener("wheel", (e) => {
  if (Math.abs(e.deltaY) > Math.abs(e.deltaX)) { e.currentTarget.scrollLeft += e.deltaY; e.preventDefault(); }
}, { passive: false });

// New tab: the app opens (or goes back to) a tab showing the Start page.
Seek.newTab = () => { document.activeElement?.blur(); return invoke("shortcut", { name: "new-tab" }); };
$("#new-tab").addEventListener("click", () => Seek.newTab());
$("#unreached-retry").addEventListener("click", () => invoke("go", { to: "reload" }));
$("#unreached-back").addEventListener("click", () => { const t = activeTab(); if (t) invoke("leave_unsafe", { id: t.id }); });
$("#unreached-more").addEventListener("click", () => { const t = activeTab(); if (t) invoke("show_engine_page", { id: t.id }); });
addEventListener("online", () => { const t = activeTab(); if (t && t.failed === "offline" && !t.loading) invoke("go", { to: "reload" }); });
$("#crash-reload").addEventListener("click", () => { const t = activeTab(); if (t) invoke("select_tab", { id: t.id }); });
// No middle-click autoscroll anywhere in the column.
$("#column").addEventListener("mousedown", (e) => { if (e.button === 1) e.preventDefault(); });
$("#t-new").addEventListener("click", () => Seek.newTab());
$("#big-field").addEventListener("click", () => Seek.openPalette("new"));
// The key and card buttons in the field (extras.js fills their menus).
function fieldButton(e) {
  const b = e.target.closest(".key, .card");
  if (!b) return false;
  const r = b.getBoundingClientRect();
  const of = b.classList.contains("key") ? "key" : "card";
  if (Seek.menuOpen && $("#menu").dataset.of === of) closeMenu({ why: "toggle" });
  else if (of === "key") Seek.keyMenu(r.left, r.bottom + 4);
  else Seek.cardMenu(r.left, r.bottom + 4);
  return true;
}
$("#address").addEventListener("click", (e) => {
  if (fieldButton(e)) return;
  if (e.target.closest(".star")) {
    const t = activeTab();
    if (t) invoke("toggle_bookmark", { url: t.url, title: t.title }).then((on) => toast(on ? "Bookmarked" : "Bookmark removed"));
    return;
  }
  Seek.openPalette(activeTab() ? "edit" : "new");
});
$("#address").addEventListener("contextmenu", (e) => { e.preventDefault(); pageMenu(e.clientX, e.clientY); });
$("#t-address").addEventListener("click", (e) => {
  if (fieldButton(e)) return;
  if (e.target.closest(".star")) {
    const t = activeTab();
    if (t) invoke("toggle_bookmark", { url: t.url, title: t.title }).then((on) => toast(on ? "Bookmarked" : "Bookmark removed"));
    return;
  }
  Seek.openPalette(activeTab() ? "edit" : "new");
});
$("#t-address").addEventListener("contextmenu", (e) => { e.preventDefault(); pageMenu(e.clientX, e.clientY); });
$("#claude").addEventListener("click", () => invoke("open_claude"));
$("#claude").addEventListener("contextmenu", (e) => { e.preventDefault(); Seek.aiMenu(e.clientX, e.clientY); });
$("#music").addEventListener("click", () => invoke("open_music"));
for (const to of ["back", "forward", "reload"]) $("#" + to).addEventListener("click", () => invoke("go", { to }));
$("#open-settings").addEventListener("click", () => Seek.togglePanel("settings"));
$("#add-space").addEventListener("click", () => invoke("add_space", { name: "", color: "" }));
document.querySelectorAll("[data-win]").forEach(b=>b.addEventListener("click",()=>invoke("window_action",{action:b.dataset.win})));
// Every empty bit of Seek's own chrome moves the window (and a double-click
// there maximizes: Tauri does that itself, so no handler of ours, or it would
// toggle twice). Only the element itself counts, never the buttons in it.
for (const sel of ["body", "#column", "#pins", "#tabs", ".foot", "#spaces", "#topbar", "#strip-tabs", "#t-spaces", "#t-prompts", "#fold-strip", ".top", ".top .nav", ".top .win", "#topbar .nav"]) {
  document.querySelectorAll(sel).forEach((d) => d.setAttribute("data-tauri-drag-region", ""));
}
// Not while full screen (F11): the window would slide off the screen.
document.addEventListener("mousedown", (e) => {
  if (Seek.full && e.target.hasAttribute?.("data-tauri-drag-region")) {
    e.target.removeAttribute("data-tauri-drag-region");
    setTimeout(() => e.target.setAttribute("data-tauri-drag-region", ""));
  }
}, true);

// Folded column: the strip at the edge brings it out while the pointer is there.
let peekTimer;
$("#fold-strip").addEventListener("mouseenter", () => {
  peekTimer = setTimeout(() => { root.classList.add("peek"); invoke("peek", { on: true }); }, 120);
});
$("#fold-strip").addEventListener("mouseleave", () => clearTimeout(peekTimer));
$("#column").addEventListener("mouseleave", () => {
  if (root.classList.contains("peek") && !Seek.menuOpen && !Seek.editing) { root.classList.remove("peek"); invoke("peek", { on: false }); }
});

// A top bar that tucks itself away: the strip at the edge brings it out.
let barTimer;
$("#bar-strip").addEventListener("mouseenter", () => {
  barTimer = setTimeout(() => { root.classList.add("peek"); invoke("peek", { on: true }); }, 120);
});
$("#bar-strip").addEventListener("mouseleave", () => clearTimeout(barTimer));
$("#topbar").addEventListener("mouseleave", () => {
  if (root.classList.contains("bar-tucks") && root.classList.contains("peek") && !Seek.menuOpen && !Seek.barWanted && !Seek.editing) { root.classList.remove("peek"); invoke("peek", { on: false }); }
});

// A link or file dropped on Seek's own interface must not open in place of it.
// (Tabs being moved carry plain text; a file for the profile editor and text
// for a field still land.)
for (const ev of ["dragover", "drop"]) addEventListener(ev, (e) => {
  const types = e.dataTransfer ? [...e.dataTransfer.types] : [];
  if (e.defaultPrevented || (!types.includes("Files") && !types.includes("text/uri-list"))) return;
  if (!types.includes("Files") && e.target.closest && e.target.closest("input, textarea")) return;
  e.preventDefault();
});

// Split view divider.
(function splitDrag() {
  const h = $("#split-handle");
  h.addEventListener("pointerdown", (e) => {
    h.setPointerCapture(e.pointerId);
    const move = (ev) => {
      const share = (ev.clientX - Seek.area[0]) / Seek.area[2];
      h.style.left = Math.round(ev.clientX - Seek.area[0] - 3) + "px";
      invoke("split_share", { share });
    };
    const up = () => { h.removeEventListener("pointermove", move); h.removeEventListener("pointerup", up); h.removeEventListener("pointercancel", up); };
    h.addEventListener("pointermove", move);
    h.addEventListener("pointerup", up);
    h.addEventListener("pointercancel", up);
  });
})();

// ------------------------------------------------------------ hover preview
// Resting the pointer on a tab shows a card: a picture of the page (taken
// when it last left the screen), its name, site and whether it's awake or
// asleep. In the top bar the card hangs over the page, so the page is swapped
// for its still picture while the card shows (as menus do).
(function hoverPreview() {
  let timer = 0, shown = null, covered = false, clicked = null;
  const card = el("div", "peek-card");
  card.hidden = true;
  document.body.appendChild(card);
  const stateText = {
    awake: "On screen", hidden: "Open in the background", suspended: "Paused to save memory",
    asleep: "Asleep: uses no memory, reloads when opened", unloaded: "Not loaded yet: uses no memory",
  };
  function hide() {
    clearTimeout(timer);
    shown = null;
    card.hidden = true;
    if (covered && !Seek.overlayOpen && !Seek.menuOpen && !SeekLayers.covering()) invoke("cover", { on: false });
    covered = false;
    delete card.dataset.over;
  }
  SeekLayers.onOpen(hide); // the card is only a tooltip: anything opening replaces it
  async function show(row) {
    const id = Number(row.dataset.id);
    const t = Seek.state.tabs.find((x) => x.id === id);
    if (!t || t.start || Seek.dragging || Seek.menuOpen || Seek.overlayOpen) return;
    // In the top bar the page has to stand still under the card: not for the
    // page you're on, and never while it plays something.
    if (row.closest("#strip-tabs")) {
      const front = activeTab();
      if (id === Seek.state.active || (front && (front.audible || front.muted))) return;
    }
    shown = id;
    const awake = ["awake", "hidden", "suspended"].includes(t.state);
    const [pic, mem] = await Promise.all([
      id === Seek.state.active || Seek.settings.previewPicture === false ? null : invoke("tab_preview", { id }).catch(() => null),
      awake ? invoke("tab_memory", { id }).catch(() => null) : null,
    ]);
    if (shown !== id) return;
    const memText = mem ? `${mem.mb} MB${mem.shared > 1 ? ` (shared by ${mem.shared} tabs of this site)` : ""}` : "";
    card.innerHTML = `${pic ? `<img class="shot" src="${esc(pic)}" alt="">` : ""}
      <div class="meta">${favicon(t)}<div class="txt"><div class="name">${esc(nameOf(t))}</div>
      <div class="site">${esc(hostOf(t.url) || t.url)}</div></div></div>
      <div class="st">${esc(t.muted ? "Muted" : t.audible ? "Playing sound" + (volumeOf(t) < 100 ? ` at ${volumeOf(t)}%` : "") : stateText[t.state] || "")}${memText ? `<br>Memory: ${esc(memText)}` : ""}</div>`;
    SeekGlass.put(card);
    const col = $("#column").getBoundingClientRect(), r = row.getBoundingClientRect();
    const strip = !!row.closest("#strip-tabs");
    const width = strip ? 260 : Math.max(180, col.width - 16);
    card.style.left = (strip ? Math.max(8, Math.min(r.left, innerWidth - width - 8)) : col.left + 8) + "px";
    card.style.width = width + "px";
    card.hidden = false;
    const h = card.offsetHeight;
    const below = r.bottom + 6 + h < innerHeight - 8;
    card.style.top = (below ? r.bottom + 6 : Math.max(8, r.top - 6 - h)) + "px";
    if (strip && !covered && activeTab() && !Seek.overlayOpen) { covered = true; card.dataset.over = ""; invoke("cover", { on: true }); }
  }
  for (const list of ["#tabs", "#pins", "#strip-tabs"]) {
    const l = $(list);
    l.addEventListener("mouseover", (e) => {
      const row = e.target.closest("[data-id]");
      if (!row || Seek.settings.tabPreviews === false) return;
      if (clicked === row.dataset.id) return;
      clicked = null;
      if (shown === Number(row.dataset.id) && !card.hidden) return;
      clearTimeout(timer);
      card.hidden = true;
      timer = setTimeout(() => show(row), Seek.settings.previewDelay || 400);
    });
    l.addEventListener("mouseleave", () => { clicked = null; hide(); });
    // A click is not a rest: no card until the pointer moves to another tab.
    l.addEventListener("mousedown", (e) => { hide(); const row = e.target.closest("[data-id]"); clicked = row ? row.dataset.id : null; });
    l.addEventListener("scroll", hide, { passive: true });
  }
  document.addEventListener("dragstart", hide, true);
  addEventListener("blur", hide);
  // Coming onto the column: a fresh picture of the page in front, before you
  // switch away from it.
  let lastPic = 0;
  $("#column").addEventListener("mouseenter", () => {
    if (Seek.settings.tabPreviews === false || Date.now() - lastPic < 3000) return;
    lastPic = Date.now();
    invoke("picture_front");
  });
})();

// ------------------------------------------------------------ drag and drop in the column
(function dragTabs() {
  let dragId = null;
  function endDrag() {
    Seek.dragging = false;
    document.querySelectorAll(".dragging").forEach((r) => r.classList.remove("dragging"));
    if (Seek.pendingDraw) { Seek.pendingDraw = false; draw(); }
  }
  function clearMarks() { document.querySelectorAll(".drop-before, .drop-after, .drop-into").forEach((x) => x.classList.remove("drop-before", "drop-after", "drop-into")); }
  // What letting go here does. The middle of a tab groups the two; its edges,
  // and the gaps between tabs, put the dragged one there.
  function dropAt(l, e) {
    const across = l.id === "strip-tabs" || (l.id === "tabs" && root.classList.contains("icon-tabs"));
    const head = e.target.closest("[data-group-head]");
    if (head) return { into: head, group: Number(head.dataset.groupHead) };
    const tabs = spaceTabs(), tabOf = (r) => tabs.find((t) => t.id === Number(r.dataset.id));
    let row = e.target.closest("[data-id]");
    if (!row) {
      // Between two rows: before the next one. Below them all: to the end.
      const next = [...l.children].find((r) => {
        const b = r.getBoundingClientRect();
        if (l.id === "strip-tabs") return e.clientX < b.left;
        return across ? e.clientY < b.top || (e.clientY < b.bottom && e.clientX < b.left) : e.clientY < b.top;
      });
      if (!next) return { before: null, group: null };
      if (next.dataset.groupHead) {
        const first = tabs.find((t) => t.group === Number(next.dataset.groupHead) && t.id !== dragId);
        return { before: first ? first.id : null, group: null };
      }
      row = next;
      if (Number(row.dataset.id) === dragId) return null;
      return { mark: row, side: "drop-before", before: Number(row.dataset.id), pinned: row.classList.contains("pin"), group: groupFor(tabs, tabOf(row), false, across) };
    }
    const id = Number(row.dataset.id), t = tabOf(row);
    if (id === dragId || !t) return null;
    if (t.pinned) return { mark: row, side: "drop-before", before: id, pinned: true };
    const b = row.getBoundingClientRect();
    const at = across ? (e.clientX - b.left) / b.width : (e.clientY - b.top) / b.height;
    const mates = t.group != null && t.group === (tabs.find((x) => x.id === dragId) || {}).group;
    if (!mates && at > 0.28 && at < 0.72) return { into: row, onto: id };
    if (at < 0.5) return { mark: row, side: "drop-before", before: id, group: groupFor(tabs, t, false, across) };
    const rest = tabs.filter((x) => x.id !== dragId), next = rest[rest.indexOf(t) + 1];
    return { mark: row, side: "drop-after", before: next ? next.id : null, group: groupFor(tabs, t, true, across) };
  }
  // The group of a tab put next to `t`: that tab's. In a row of tabs there is
  // no group header to drop above, so its outer edges are outside the group.
  function groupFor(tabs, t, after, across) {
    if (!t || t.group == null) return null;
    if (!across) return t.group;
    const rest = tabs.filter((x) => x.id !== dragId), next = rest[rest.indexOf(t) + (after ? 1 : -1)];
    const own = (tabs.find((x) => x.id === dragId) || {}).group;
    return own === t.group || (next && next.group === t.group) ? t.group : null;
  }
  for (const list of ["#tabs", "#pins", "#strip-tabs"]) {
    const l = $(list);
    l.addEventListener("dragstart", (e) => {
      const row = e.target.closest("[data-id]");
      if (!row) return;
      dragId = Number(row.dataset.id);
      Seek.dragging = true;
      row.classList.add("dragging");
      e.dataTransfer.effectAllowed = "move";
      e.dataTransfer.setData("text/plain", row.title.split("\n")[1] || "");
    });
    l.addEventListener("dragover", (e) => {
      if (dragId == null) return;
      e.preventDefault();
      clearMarks();
      const to = dropAt(l, e);
      if (to && to.into) to.into.classList.add("drop-into");
      else if (to && to.mark) to.mark.classList.add(to.side);
    });
    l.addEventListener("drop", (e) => {
      e.preventDefault();
      clearMarks();
      if (dragId == null) return;
      const id = dragId, to = dropAt(l, e);
      dragId = null;
      if (!to) return; // on itself
      if (to.onto != null) invoke("group_onto", { tab: id, onto: to.onto });
      // Onto a group's header: the tab joins that group.
      else if (to.into) invoke("group_set", { tab: id, group: to.group });
      // In the top strip, pins and tabs share one row: dropping onto a pin pins.
      else invoke("move_tab", { id, before: to.before, pinned: list === "#pins" || !!to.pinned, setGroup: true, group: to.group ?? null });
    });
    l.addEventListener("dragend", (e) => {
      // Dropped outside Seek's window: the tab gets a window of its own.
      const outside = e.screenX < window.screenX || e.screenX > window.screenX + window.outerWidth
        || e.screenY < window.screenY || e.screenY > window.screenY + window.outerHeight;
      // Screen pixels for Windows: the page's are scaled by the display.
      const k = window.devicePixelRatio || 1;
      if (dragId != null && outside) invoke("detach_tab", { id: dragId, x: e.screenX * k, y: e.screenY * k }).catch((er) => toast(String(er)));
      dragId = null;
      clearMarks();
      endDrag();
    });
  }
  // Dropping on the pins area when it's empty pins the tab.
  $("#column").addEventListener("dragover", (e) => { if (dragId != null) e.preventDefault(); });
  $(".space-title").addEventListener("drop", (e) => {
    e.preventDefault();
    if (dragId != null) invoke("move_tab", { id: dragId, before: null, pinned: true });
    dragId = null;
  });
  // Onto a space's dot: the tab moves to that space.
  for (const s of ["#spaces", "#t-spaces"]) {
    $(s).addEventListener("dragover", (e) => { if (dragId != null && e.target.closest("[data-space]")) e.preventDefault(); });
    $(s).addEventListener("drop", (e) => {
      const d = e.target.closest("[data-space]");
      if (!d || dragId == null) return;
      e.preventDefault();
      invoke("move_to_space", { id: dragId, space: Number(d.dataset.space) });
      dragId = null;
    });
  }
})();

// ------------------------------------------------------------ menus
let menuLayer = null;
// why: "outside", "esc", "blur", "toggle", or "code" (something replaces it).
function closeMenu({ why = "code" } = {}) {
  const m = $("#menu");
  SeekLayers.flush(m);
  if (m.hidden || !Seek.menuOpen) return;
  Seek.menuClosed = { of: m.dataset.of, at: Date.now() };
  delete m.dataset.of;
  document.querySelectorAll('[aria-expanded="true"]').forEach((b) => b.setAttribute("aria-expanded", "false"));
  Seek.menuOpen = false;
  SeekLayers.end(menuLayer, { node: m, why, hide: () => (m.hidden = true) });
}
Seek.closeMenu = closeMenu;

// anchor (optional): the rectangle of the button the menu belongs to. It then
// opens under it, right edges lined up, or above it when there's no room.
// No x, no y and no anchor: over the middle of the page, where the command bar was.
function openMenu(items, x, y, anchor) {
  const m = $("#menu");
  closeMenu();
  m.replaceChildren();
  for (const it of items) {
    if (it === "-") { m.append(el("hr")); continue; }
    if (it.custom) { m.append(it.custom); continue; }
    const b = el("button", it.danger ? "danger" : it.on ? "on" : "", `${icon(it.icon || "arrowright", 15)}<span>${esc(it.label)}${it.sub ? `<small>${esc(it.sub)}</small>` : ""}</span>${it.key ? `<span class="k">${esc(it.key)}</span>` : ""}${it.tail || ""}`);
    if (it.face) b.firstChild.replaceWith(it.face); // a profile's picture instead of an icon
    b.addEventListener("click", () => { closeMenu(); it.run(); });
    m.append(b);
  }
  SeekGlass.put(m);
  m.hidden = false;
  Seek.menuOpen = true;
  menuLayer = SeekLayers.open({
    id: "menu", node: () => m, blur: true,
    toggles: "[aria-haspopup], #address .key, #address .card, #t-address .key, #t-address .card",
    dismiss: (why) => closeMenu({ why }),
  });
  // Sidebar menus can stay entirely outside the page webview.
  const [sx,sy,sw,sh] = Seek.area;
  const centred = x == null && !anchor;
  const rail = centred ? null : x <= sx ? [0,sx] : x >= sx + sw ? [sx+sw,innerWidth] : null;
  const fit = rail && rail[1]-rail[0] >= 175 && !Seek.overlayOpen && !items.some(it => it.custom && !it.custom.matches?.(".menu-title, .ext-row, .menu-vol"));
  m.classList.toggle("in-rail", !!fit);
  m.style.width = fit ? (rail[1]-rail[0]-12)+"px" : "";
  if (anchor) m.style.left = m.style.top = "0px"; // measure it unsqueezed
  // Anchored: the layout size (the pop-in animation shrinks what the rect says).
  const r = anchor || centred ? { width: m.offsetWidth, height: m.offsetHeight } : m.getBoundingClientRect();
  const up = !!anchor && anchor.bottom + 4 + r.height > innerHeight - 8 && anchor.top - 4 - r.height >= 8;
  if (anchor) { x = anchor.right - r.width; y = up ? anchor.top - 4 - r.height : anchor.bottom + 4; }
  if (centred) { x = sx + (sw - r.width) / 2; y = sy + sh * 0.12; }
  const left = Math.max(8, fit ? rail[0]+6 : Math.min(x, innerWidth - r.width - 8));
  const top = Math.max(8, Math.min(y, innerHeight - r.height - 8));
  m.style.left = left + "px";
  m.style.top = top + "px";
  m.style.transformOrigin = anchor ? (up ? "bottom right" : "top right") : centred ? "top" : "";
  // A menu reaching over the page needs the page out of the way.
  const [ax, ay, aw, ah] = Seek.area;
  const overlaps = !fit && !(left + r.width < ax || left > ax + aw || top + r.height < ay || top > ay + ah);
  if (overlaps && !Seek.overlayOpen && activeTab()) menuLayer.cover();
}
Seek.openMenu = openMenu;

// "Add to group" in a tab's menu: a new group, or one of this space's groups.
function groupItems(t) {
  if (t.pinned) return [];
  const here = (Seek.state.groups || []).filter((g) => g.space === t.space && g.id !== t.group);
  return [
    { label: "Add to new group", icon: "plus", run: () => invoke("group_new", { tab: t.id }) },
    ...here.map((g) => ({ label: `Add to "${g.name}"`, icon: "arrowright", run: () => invoke("group_set", { tab: t.id, group: g.id }) })),
    ...(t.group != null ? [{ label: "Remove from group", icon: "close", run: () => invoke("group_set", { tab: t.id, group: null }) }] : []),
  ];
}

function tabMenu(id, x, y) {
  const t = Seek.state.tabs.find((t) => t.id === id);
  if (!t) return;
  const others = Seek.state.spaces.filter((s) => s.id !== t.space);
  const pair = splitPair();
  // A new tab has no page yet: only what moves or closes it.
  if (t.start) {
    return openMenu([
      ...groupItems(t),
      ...others.map((s) => ({ label: `Move to ${s.name}`, icon: "arrowright", run: () => invoke("move_to_space", { id, space: s.id }) })),
      { label: "Close", icon: "close", key: "Ctrl+W", danger: true, run: () => invoke("close_tab", { id }) },
    ], x, y);
  }
  const items = [
    { label: t.pinned ? "Unpin" : "Pin", icon: "pin", run: () => invoke("toggle_pin", { id }) },
    { label: "Duplicate", icon: "copy", key: "Ctrl+Shift+D", run: () => invoke("duplicate_tab", { id }) },
    { label: "Move to new window", icon: "pip", run: () => invoke("detach_tab", { id, x: null, y: null }).catch((e) => toast(String(e))) },
    // Into another Seek window ("Window 2" ...; the first one is "Main window").
    ...(Seek.state.windows || []).filter((w) => w !== Seek.state.window).map((w) => ({
      label: w === "main" ? "Move to main window" : `Move to window ${w.replace("win-", "")}`, icon: "pip",
      run: () => invoke("move_to_window", { id, window: w }).catch((e) => toast(String(e))),
    })),
    { label: "Copy link", icon: "copy", run: () => { navigator.clipboard.writeText(t.url); toast("Link copied"); } },
    { label: t.bookmarked ? "Remove bookmark" : "Bookmark", icon: "star", run: () => invoke("toggle_bookmark", { url: t.url, title: t.title }) },
    ...(Seek.canTaskbar(t) ? [{ label: "Pin to Windows taskbar", icon: "taskbar", run: () => Seek.pinTaskbar(t, x, y) }] : []),
    ...groupItems(t),
    { label: "Save for later", icon: "reader", key: Seek.keyFor("save-for-later"), run: () => invoke("readlist_add", { url: t.url, title: t.title }).then(() => toast("Saved to your reading list"), (e) => toast(String(e))) },
    "-",
    pair && pair.includes(id)
      ? { label: "Separate split view", icon: "split", run: () => invoke("unsplit") }
      : { label: "Open beside current tab", icon: "split", run: () => invoke("split_with", { id: id === Seek.state.active ? null : id }) },
    { custom: volumeRow(t) },
    { label: t.muted ? "Unmute" : "Mute", icon: t.muted ? "sound" : "muted", run: () => invoke("toggle_mute", { id }) },
    { label: t.keepAwake ? "Let it sleep" : "Keep awake", icon: "bolt", run: () => invoke("toggle_keep_awake", { id }) },
    ...(t.state === "hidden" || t.state === "suspended" ? [{ label: "Put to sleep now", icon: "zzz", run: () => invoke("sleep_tab", { id }) }] : []),
    { label: "Sleep all other tabs", icon: "zzz", run: async () => { const n = await invoke("sleep_others"); toast(n ? `${n} tab${n > 1 ? "s" : ""} put to sleep` : "No other tabs to put to sleep"); } },
    ...others.map((s) => ({ label: `Move to ${s.name}`, icon: "arrowright", run: () => invoke("move_to_space", { id, space: s.id }) })),
    "-",
    { label: "Close tabs below", icon: "close", run: () => invoke("close_others", { id, below: true }) },
    { label: "Close other tabs", icon: "close", run: () => invoke("close_others", { id, below: false }) },
    // Closing a pin keeps its icon: a second item takes that away too.
    ...(t.pinned && !t.private
      ? [
          ...(t.state === "asleep" || t.state === "unloaded" ? [] : [{ label: "Close, keep the icon", icon: "close", key: "Ctrl+W", run: () => invoke("close_tab", { id }) }]),
          { label: "Unpin and close", icon: "trash", danger: true, run: async () => { await invoke("toggle_pin", { id }); await invoke("close_tab", { id }); } },
        ]
      : [{ label: "Close", icon: "close", key: "Ctrl+W", danger: true, run: () => invoke("close_tab", { id }) }]),
  ];
  openMenu(items, x, y);
}

const SPACE_COLORS = ["#5b6cff", "#e5484d", "#30a46c", "#f76b15", "#8e4ec6", "#0091ff", "#d6409f", "#978365", "#12a594", "#6e6e73"];
const SPACE_ICONS = ["", "🏠", "💼", "🎮", "🎵", "📚", "🛒", "✈️", "💡", "🎨", "🧪", "⭐"];

function spaceMenu(id, x, y) {
  const s = Seek.state.spaces.find((s) => s.id === id);
  if (!s) return;
  const name = el("input", "text-in");
  name.value = s.name;
  name.placeholder = "Space name";
  name.addEventListener("keydown", (e) => { if (e.key === "Enter") { invoke("edit_space", { id, name: name.value }); closeMenu(); } });
  name.addEventListener("change", () => invoke("edit_space", { id, name: name.value }));
  const colors = el("div", "colors");
  for (const c of SPACE_COLORS) {
    const sw = el("button", "swatch" + (c === s.color ? " on" : ""));
    sw.style.setProperty("--c", c);
    sw.addEventListener("click", () => { invoke("edit_space", { id, color: c }); closeMenu(); });
    colors.append(sw);
  }
  const icons = el("div", "colors");
  for (const i of SPACE_ICONS) {
    const b = el("button", "dot", i ? `<span class="emoji">${i}</span>` : "<i></i>");
    b.style.setProperty("--c", s.color);
    b.title = i ? "Use this icon" : "No icon, just the colour";
    b.addEventListener("click", () => { invoke("edit_space", { id, icon: i }); closeMenu(); });
    icons.append(b);
  }
  // Any emoji or symbol you like (Win+. opens Windows' emoji picker).
  const own = el("input", "text-in");
  own.placeholder = "Or type any emoji or symbol (Win+.)";
  own.maxLength = 8;
  own.addEventListener("keydown", (e) => { if (e.key === "Enter" && own.value.trim()) { invoke("edit_space", { id, icon: [...own.value.trim()].slice(0, 2).join("") }); closeMenu(); } });
  // Any colour: Windows' colour picker.
  const pick = el("input");
  pick.type = "color";
  pick.value = /^#[0-9a-f]{6}$/i.test(s.color) ? s.color : "#5b6cff";
  pick.title = "Any colour";
  pick.className = "color-pick";
  pick.addEventListener("change", () => invoke("edit_space", { id, color: pick.value }));
  colors.append(pick);
  openMenu([
    { custom: name }, { custom: colors }, { custom: icons }, { custom: own }, "-",
    { label: s.separate ? "Separate logins: on (turn off)" : "Separate logins for this space", icon: "key",
      run: () => invoke("edit_space", { id, separate: !s.separate }).then(() => toast(s.separate
        ? "This space shares logins with the others again"
        : "This space now has its own logins and cookies. Sign in here with another account. Uses a bit more memory (about 30–60 MB) while its tabs are open.")) },
    { label: "New space", icon: "plus", run: () => invoke("add_space", { name: "", color: "" }) },
    ...(Seek.state.spaces.length > 1 ? [{ label: "Delete space and its tabs", icon: "trash", danger: true, run: () => closeSpace(id, x, y) }] : []),
  ], x, y);
  setTimeout(() => name.focus(), 0);
}

// ------------------------------------------------------------ translate
const myLang = (navigator.language || "en").split("-")[0].toLowerCase();
function canTranslate(t) {
  const l = (t.lang || "").split("-")[0].toLowerCase();
  return !!l && l !== myLang && /^https?:/.test(t.url) && !/\.translate\.goog$/.test(hostOf(t.url));
}
function translateUrl(t) {
  return `https://translate.google.com/translate?sl=auto&tl=${encodeURIComponent(navigator.language || "en")}&u=${encodeURIComponent(t.url)}`;
}
function translateMenu(t, x, y) {
  const names = new Intl.DisplayNames(["en"], { type: "language" });
  const from = (() => { try { return names.of((t.lang || "").split("-")[0]); } catch { return t.lang; } })();
  openMenu([
    { custom: el("div", "menu-title", esc(`This page is in ${from}.`)) },
    { label: `Translate into ${names.of(myLang)} with Google`, icon: "globe", run: () => invoke("navigate", { input: translateUrl(t) }) },
    { custom: el("div", "menu-note", "Google gets this page's address and translates what it sees there. Pages behind a sign-in may not translate.") },
  ], x, y);
}
Seek.translateActive = () => { const t = activeTab(); if (t && /^https?:/.test(t.url)) invoke("navigate", { input: translateUrl(t) }); };

// ------------------------------------------------------------ websites in the Windows taskbar
Seek.canTaskbar = (t) => SeekOS.win && !t.private && !t.start && /^https?:/.test(t.url);

// The site's icon in the sizes Windows uses, as PNGs. Sites have any kind of
// picture; the interface can draw them all. No icon: the letter Seek shows too.
async function taskbarIcons(look, host) {
  let src = look.src;
  if (!src && look.icon.length) {
    const bytes = new Uint8Array(look.icon);
    let text = "";
    for (let i = 0; i < bytes.length; i += 8192) text += String.fromCharCode(...bytes.subarray(i, i + 8192));
    // Only SVG needs its kind said; the others say it themselves.
    src = `data:image/${/^[^\0]{0,2000}<svg/i.test(text) ? "svg+xml" : "png"};base64,${btoa(text)}`;
  }
  const img = new Image();
  img.src = src;
  const drawn = !!src && await img.decode().then(() => true, () => false);
  const vector = /^data:image\/svg/.test(src);
  const w = img.naturalWidth || 1, h = img.naturalHeight || 1;
  // A small icon isn't blown up: Windows does that no worse.
  const most = !drawn || vector ? 256 : Math.max(48, w, h);
  return [16, 24, 32, 48, 64, 128, 256].filter((s) => s <= most).map((s) => {
    const c = document.createElement("canvas");
    c.width = c.height = s;
    const g = c.getContext("2d");
    g.imageSmoothingQuality = "high";
    if (drawn) {
      const k = s / Math.max(w, h);
      g.drawImage(img, (s - w * k) / 2, (s - h * k) / 2, w * k, h * k);
    } else {
      g.fillStyle = "#5b6cff";
      g.beginPath();
      g.roundRect(0, 0, s, s, s * 0.22);
      g.fill();
      g.fillStyle = "#fff";
      g.font = `600 ${s * 0.6}px "Segoe UI", sans-serif`;
      g.textAlign = "center";
      g.textBaseline = "middle";
      g.fillText((host[0] || "?").toUpperCase(), s / 2, s * 0.54);
    }
    return c.toDataURL("image/png").split(",")[1];
  });
}

async function toTaskbar(t, whole) {
  try {
    const host = hostOf(t.url);
    const look = await invoke("taskbar_look", { id: t.id });
    const name = whole ? look.name || host : nameOf(t);
    const said = await invoke("taskbar_pin", { id: t.id, name, whole, icons: await taskbarIcons(look, host) });
    if (said === "pinned") toast(`${name} is in your taskbar now`);
    if (said === "already") toast(`${name} is in your taskbar already`);
  } catch (e) { toast(String(e)); }
}

// On a page further in, you say whether you mean the site or that page.
Seek.pinTaskbar = (t, x, y) => {
  const u = new URL(t.url);
  if (u.pathname === "/" && !u.search) return toTaskbar(t, true);
  openMenu([
    { custom: el("div", "menu-title", "Pin to Windows taskbar") },
    { label: `The website ${hostOf(t.url)}`, icon: "globe", run: () => toTaskbar(t, true) },
    { label: "Only this page", icon: "tab", run: () => toTaskbar(t, false) },
  ], x, y);
};

const phoneSizes = new Map();
// Without a place (from the command bar) it opens over the middle of the page.
Seek.phoneMenu = function(id, x, y) {
  const size = phoneSizes.get(id);
  async function apply(width, height) {
    try {
      await invoke("phone_preview", { id, width, height });
      if (width) phoneSizes.set(id, [width, height]); else phoneSizes.delete(id);
      draw();
      toast(width ? "Phone preview · " + width + " × " + height : "Desktop view");
    } catch (e) { toast(String(e)); }
  }
  openMenu([
    {custom: el("div", "menu-title", size ? "Preview · " + size.join(" × ") : "Responsive preview")},
    ...[[360,800],[390,844],[430,932],[768,1024]].map(([w,h]) => ({
      label: (w === 768 ? "Tablet" : "Phone") + " · " + w + " × " + h, icon:"globe", run:()=>apply(w,h)
    })),
    ...(size ? [{label:"Rotate", icon:"reload",run:()=>apply(size[1],size[0])}] : []),
    "-", {label:"Desktop view",icon:"window",run:()=>apply(0,0)}
  ], x, y);
};
async function pageMenu(x, y) {
  const t = activeTab();
  if (!t) return;
  const host = hostOf(t.url);
  const site = host ? ((await invoke("sites").catch(() => ({})))[host] || {}) : {};
  const zoomed = t.zoom && Math.abs(t.zoom - (Seek.settings.pageZoom || 100) / 100) > 0.01;
  openMenu([
    { label: "Copy link", icon: "copy", key: Seek.keyFor("copy-address"), run: () => { navigator.clipboard.writeText(t.url); toast("Link copied"); } },
    { label: "Ask about selection", key: Seek.keyFor("ask-selection"), icon:"claude", run:()=>Seek.askSelection() },
    { label: "Check link on VirusTotal", icon:"shield", run:()=>Seek.checkLink() },
    { label: "Manage cookies", icon:"settings", run:()=>Seek.cookies() },
    { label: "Phone preview", icon: "globe", run: () => Seek.phoneMenu(t.id, x, y) },
    ...(Seek.canTaskbar(t) ? [{ label: "Pin to Windows taskbar", icon: "taskbar", run: () => Seek.pinTaskbar(t, x, y) }] : []),
    { label: "Reading mode", icon: "reader", key: Seek.keyFor("reader"), run: () => invoke("shortcut", { name: "reader" }) },
    { label: "Hide something on this page", icon: "eyeoff", key: Seek.keyFor("hide"), run: () => invoke("shortcut", { name: "hide" }) },
    { label: "Floating video", icon: "pip", key: Seek.keyFor("float"), run: () => invoke("shortcut", { name: "float" }) },
    { label: "Split view", icon: "split", key: Seek.keyFor("split"), run: () => invoke("shortcut", { name: "split" }) },
    { label: "Save for later", icon: "reader", key: Seek.keyFor("save-for-later"), run: () => invoke("shortcut", { name: "save-for-later" }) },
    ...(/^https?:/.test(t.url) ? [{ label: "Translate with Google", icon: "globe", run: () => invoke("navigate", { input: translateUrl(t) }) }] : []),
    "-",
    ...(host && (site.hidden || []).length ? [{ label: `Hidden on this site (${site.hidden.length})…`, icon: "eye", run: () => hiddenMenu(host, site.hidden, x, y) }] : []),
    ...(host ? [{ label: site.dark ? `Stop making ${host} dark` : `Always dark on ${host}`, icon: "moon", run: () => invoke("edit_site", { host, dark: !site.dark }) }] : []),
    ...(host && /^https?:/.test(t.url) ? [{ label: "Website broken?", icon: "reload", run: () => Seek.websiteBroken(t) }] : []),
    ...(host && zoomed ? [{ label: `Reset zoom (${Math.round(t.zoom * 100)} %)`, icon: "search", key: "Ctrl+0", run: () => invoke("edit_site", { host, zoom: 0 }) }] : []),
    { label: `Permissions for ${hostOf(t.url)}`, icon: "shield", run: () => Seek.openPanel("settings", "permissions", hostOf(t.url)) },
    { label: `Site settings for ${hostOf(t.url)}`, icon: "shield", run: () => Seek.openPanel("settings", "sites", hostOf(t.url)) },
  ], x, y);
}
Seek.pageMenu = pageMenu;

// What you hid on a site ("/* name */ selector" each), to show one again or all.
const hiddenName = (h) => { const m = /^\s*\/\*\s*(.*?)\s*\*\/\s*([\s\S]*)$/.exec(h); return m ? m[1] : h; };
Seek.hiddenName = hiddenName;
function hiddenMenu(host, hidden, x, y) {
  openMenu([
    { custom: el("div", "menu-title", esc(`Hidden on ${host}`)) },
    ...hidden.map((h) => ({ label: hiddenName(h), icon: "eye", run: () => {
      invoke("edit_site", { host, hidden: hidden.filter((o) => o !== h) });
      toast("Showing it again");
    } })),
    "-",
    { label: "Hide more", icon: "eyeoff", key: Seek.keyFor("hide"), run: () => invoke("shortcut", { name: "hide" }) },
    ...(hidden.length > 1 ? [{ label: `Show all ${hidden.length} again`, icon: "eye", run: () => { invoke("edit_site", { host, hidden: [] }); toast(`Showing everything on ${host} again`); } }] : []),
  ], x, y);
}

// ------------------------------------------------------------ keys while the interface has the keyboard
// What a shortcut does while Seek's own interface has the keyboard. Most go
// straight to the UI; the rest go to browser::shortcut like a page's keys.
function runKey(id, tab) {
  // These two open and close their panel; everything else may leave Settings,
  // so unsaved changes are asked about first.
  if (id === "settings" || id === "history" || id === "downloads") return Seek.togglePanel(id);
  SeekLayers.leave().then((ok) => ok && doKey(id, tab));
}
function doKey(id, tab) {
  const m = /^(tab|space)-(\d)$/.exec(id);
  if (m) {
    const n = Number(m[2]);
    if (m[1] === "space") { const s = Seek.state.spaces[n - 1]; if (s) invoke("switch_space", { id: s.id }); }
    else { const ts = spaceTabs(); const t = n === 9 ? ts[ts.length - 1] : ts[n - 1]; if (t) invoke("select_tab", { id: t.id }); }
    return;
  }
  const local = {
    "new-tab": () => Seek.newTab(),
    "new-private-tab": () => Seek.openPalette("private"),
    "new-window": () => invoke("new_window"),
    "reopen": () => invoke("reopen_closed"),
    "field": () => Seek.openPalette(tab ? "edit" : "new"),
    "switcher": () => Seek.openPalette("tabs"),
    "claude": () => invoke("open_claude"),
    "close-tab": () => Seek.state.active != null && invoke("close_tab", { id: Seek.state.active }),
    "duplicate": () => tab && invoke("duplicate_tab", { id: tab.id }),
    "ask-selection": () => Seek.askSelection(),
  }[id];
  if (local) local(); else invoke("shortcut", { name: id });
}
// The key an action has now ("Ctrl+Shift+R"), for menus; "" if none.
Seek.keyFor = (id) => ((Seek.keys && Seek.keys.rows.find((r) => r.id === id)) || { keys: [] }).keys[0] || "";
listen("keys", (e) => { Seek.keys = e.payload; });

const keyId = (e) => Seek.keys && Seek.keys.map[String(e.keyCode | (((e.ctrlKey ? 1 : 0) | (e.shiftKey ? 2 : 0) | (e.altKey ? 4 : 0)) << 8))];
// Full screen (F11) works whatever is open: the command bar, a dialog, edit
// mode, the Settings window. Not while Settings waits for a new key.
addEventListener("keydown", (e) => {
  if (keyId(e) !== "full-screen" || document.querySelector(".keychip.rec")) return;
  e.preventDefault(); e.stopImmediatePropagation();
  if (!e.repeat) invoke("full_screen");
}, true);
// The window went full screen with it, or came back (browser.rs).
listen("full-screen", (e) => {
  Seek.full = !!e.payload;
  clearTimeout(peekTimer); clearTimeout(barTimer);
  const out = !!(Seek.barWanted || Seek.editing); // a question in the bar, or edit mode
  if (out !== root.classList.contains("peek") || out) { root.classList.toggle("peek", out); invoke("peek", { on: out }); }
  draw(); if (Seek.onState) Seek.onState();
});

document.addEventListener("keydown", (e) => {
  // Esc on anything open was taken by dismiss.js, which runs first.
  if (e.key === "Escape" && e.defaultPrevented) return;
  if (Seek.windowed) {
    // The Settings window: Esc or Ctrl+W closes it; other keys belong to its fields.
    const typing = e.target.closest && e.target.closest("input, textarea, select");
    if ((e.key === "Escape" && !typing) || (e.ctrlKey && e.key.toLowerCase() === "w")) {
      e.preventDefault();
      SeekLayers.leave().then((ok) => ok && invoke("close_settings_window"));
    }
    return;
  }
  if (e.key === "Escape") return void invoke("focus_page");
  if (Seek.overlayOpen === "utility") return;
  if (Seek.overlayOpen === "palette") return; // the palette handles its own keys
  const tab = activeTab();
  // Your shortcuts (Settings › Shortcuts): the same table the pages use, from keys.rs.
  const id = (e.ctrlKey || e.altKey || (e.keyCode >= 112 && e.keyCode <= 135)) && keyId(e);
  if (id) { e.preventDefault(); runKey(id, tab); return; }
  if (e.ctrlKey && !e.altKey) {
    const k = e.key.toLowerCase();
    if (k === "r") { e.preventDefault(); invoke("go", { to: "reload" }); }
    // Not Seek's own window on paper, but the page you're on.
    if (k === "p" && SeekOS.win) { e.preventDefault(); Seek.print(); }
  } else if (e.altKey && e.key === "ArrowLeft") invoke("go", { to: "back" });
  else if (e.altKey && e.key === "ArrowRight") invoke("go", { to: "forward" });
  else if (e.key === "F5") { e.preventDefault(); invoke("go", { to: "reload" }); }
});

// ------------------------------------------------------------ typing on the Start page
// The first letter opens the search box with it, so Ctrl+T then typing works.
function onStartPage(target) {
  return !Seek.windowed && !activeTab() && !Seek.overlayOpen && $("#overlay").hidden && $("#menu").hidden
    && !(target.closest && target.closest("input, textarea, select, [contenteditable]"));
}
document.addEventListener("keydown", (e) => {
  if (e.defaultPrevented || e.metaKey || !onStartPage(e.target)) return;
  if ((e.ctrlKey || e.altKey) && !e.getModifierState("AltGraph")) return;
  // Accents and input methods compose in the box itself: don't swallow their key.
  if (e.key === "Dead" || e.keyCode === 229) return Seek.openPalette("new");
  if (e.key.length !== 1 || e.key === " ") return;
  e.preventDefault();
  Seek.openPalette("new", e.key);
});
document.addEventListener("paste", (e) => {
  const text = (e.clipboardData?.getData("text") || "").trim();
  if (!text || !onStartPage(e.target)) return;
  e.preventDefault();
  Seek.openPalette("new", text);
});

// ------------------------------------------------------------ clock on the empty screen
function tick() {
  const d = new Date();
  $("#clock").textContent = d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  $("#clock").dataset.at = `${d.getHours()}:${String(d.getMinutes()).padStart(2, "0")}`; // a few times wear something (theme.css)
}
setInterval(() => { if (!document.hidden && $("#empty").style.display !== "none") tick(); }, 15000);

// ------------------------------------------------------------ events from the app
// The same state again (another window changed, a page re-sent its title)
// redraws nothing: less work while pages load.
let lastState = "";
listen("tabs", (e) => {
  const s = JSON.stringify(e.payload);
  if (s === lastState) return;
  lastState = s;
  const was = Seek.state.active;
  Seek.state = e.payload; draw(); if (Seek.onState) Seek.onState();
  // Another tab came to the front (the Island's dock, a key): it has the
  // window now, so a panel closes.
  if (was !== Seek.state.active) leftPanel();
  // Another tab came to the front: the old page's picture must not linger.
  if (!$("#cover-pic").hidden && String(Seek.state.active) !== $("#cover-pic").dataset.tab) clearCoverPic();
});
listen("settings", (e) => { Seek.settings = e.payload; draw(); });
// A menu goes over the page: the app sends a picture of the page, we draw it
// in the page's place, and only then does the real page hide. So the page
// stays as it was under the menu instead of turning into a gray box.
let coverTurn = 0;
function clearCoverPic() { const img = $("#cover-pic"); coverTurn++; img.hidden = true; img.removeAttribute("src"); }
listen("cover-picture", async (e) => {
  const p = e.payload, img = $("#cover-pic"), turn = ++coverTurn;
  if (!p) { clearCoverPic(); return; }
  img.src = p.src;
  img.dataset.tab = p.tab;
  try { await img.decode(); } catch {}
  if (turn !== coverTurn) return;
  img.hidden = false;
  // Three frames, so it is surely on the screen before the page goes.
  const frame = (n) => new Promise((ok) => requestAnimationFrame(() => ok(n > 1 && frame(n - 1))));
  frame(3).then(() => { if (turn === coverTurn) { invoke("cover_ready", { gen: p.gen }); SeekGlass.covered(); } });
});
// Battery saver: no animations while the PC runs on battery.
listen("power", (e) => root.classList.toggle("battery", !!e.payload));
invoke("power_saving").then((on) => root.classList.toggle("battery", !!on)).catch(() => {});
let areaSent = false;
listen("layout", (e) => { areaSent = true; placeStage(e.payload); });
function leftPanel() {
  if (Seek.windowed || Seek.overlayOpen !== "panel") return;
  if (!SeekLayers.unsaved($("#overlay")).length) return Seek.closeOverlay(false);
  // Unsaved changes: hide the new page again while asking.
  invoke("cover", { on: true });
  SeekLayers.leave().then((ok) => (ok ? Seek.closeOverlay(true) : null));
}
listen("palette", (e) => SeekLayers.leave().then((ok) => ok && Seek.openPalette(e.payload.mode)));
// "chrome://extensions" opened by an extension.
listen("own-page", (e) => SeekLayers.leave().then((ok) => ok && Seek.ownPage(e.payload.name, e.payload.id)));
listen("start", () => SeekLayers.leave().then((ok) => { if (ok) { closeMenu(); Seek.closeOverlay(false); } }));
listen("panel", (e) => e.payload.section ? Seek.openPanel(e.payload.panel, e.payload.section) : Seek.togglePanel(e.payload.panel));
listen("close-space", (e) => closeSpace(e.payload.id)); // middle click in the dock
listen("toast", (e) => toast(String(e.payload)));
listen("newtab-image", () => { Seek.ntImage = null; applyLook(); });
listen("copy", (e) => { navigator.clipboard.writeText(e.payload); toast("Link copied"); });
listen("sites", (e) => {
  const n = (e.payload && e.payload.count) || 0;
  if (n) toast(`${n === 1 ? "1 thing" : n + " things"} hidden on ${e.payload.host} for good. Page menu › Show hidden to undo.`);
});

(async function start() {
  paintIcons();
  Seek.settings = await invoke("get_settings");
  invoke("keys_get").then((k) => { Seek.keys = k; }).catch(() => {});
  // Last session's tabs may come back while these are on their way: what was
  // sent since is newer than the answer, and isn't sent again.
  const state = await invoke("snapshot");
  if (!lastState) Seek.state = state;
  const area = await invoke("page_area");
  if (!areaSent) placeStage(area);
  tick();
  draw();
  if (Seek.windowed) {
    const q = new URLSearchParams(location.search);
    Seek.openPanel(q.get("panel") || "settings", q.get("section") || undefined, q.get("arg") || undefined);
    listen("open-panel", (e) => Seek.openPanel(e.payload.panel, e.payload.section || undefined, e.payload.arg || undefined));
  }
})();
