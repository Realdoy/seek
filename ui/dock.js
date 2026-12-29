// The Island layout's floating pieces (island.rs): the dock at the bottom
// (dock.html) and the window buttons in the corner (dock.html?part=controls).
// Each is a tiny page of its own; it shows this window's tabs and asks the
// app to do things, like the column does in the other layouts.
(function () {
  const { invoke } = window.__TAURI__.core;
  const listen = (ev, fn) => window.__TAURI__.webview.getCurrentWebview().listen(ev, fn);
  const root = document.documentElement;
  const dock = document.getElementById("dock");
  const part = new URLSearchParams(location.search).get("part") || "dock";
  let state = { tabs: [], spaces: [], active: null, activeSpace: 0 };
  let settings = {};
  let profile = null; // this Seek's
  const setProfile = (v) => { profile = v.list.find((p) => p.id === v.current) || null; };

  const esc = (s) => String(s ?? "").replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" }[c]));
  const hostOf = (u) => { try { return new URL(u).hostname.replace(/^www\./, ""); } catch { return ""; } };
  const nameOf = (t) => (t.title && t.title !== t.url ? t.title : hostOf(t.url) || "New Tab");
  const btn = (cls, html, title, run) => {
    const b = document.createElement("button");
    b.className = cls;
    b.innerHTML = html;
    if (title) b.title = title;
    if (run) b.addEventListener("click", (e) => { e.stopPropagation(); run(e); });
    return b;
  };
  // A link or file dropped here must not open in place of the dock.
  for (const ev of ["dragover", "drop"]) addEventListener(ev, (e) => e.preventDefault());
  // A site icon that fails to load becomes the site's first letter.
  document.addEventListener("error", (e) => {
    const img = e.target;
    if (img.tagName === "IMG" && img.dataset.letter) img.replaceWith(Object.assign(document.createElement("span"), { className: "letter", textContent: img.dataset.letter }));
  }, true);
  function fav(t) {
    if (t.start) return `<img src="logo.png" alt="">`;
    const letter = esc((hostOf(t.url) || "?")[0].toUpperCase());
    if (t.favicon && /^(https?:|data:)/.test(t.favicon)) return `<img src="${esc(t.favicon)}" alt="" data-letter="${letter}">`;
    return `<span class="letter">${letter}</span>`;
  }

  function applyLook() {
    SeekLook.apply(settings, state.spaces.find((x) => x.id === state.activeSpace));
  }

  function drawControls() {
    dock.className = "dock controls";
    dock.replaceChildren(
      btn("ib", icon("minimize", 14), "Minimise", () => invoke("window_action", { action: "minimize" })),
      btn("ib", icon("maximize", 12), "Maximise", () => invoke("window_action", { action: "maximize" })),
      btn("ib close", icon("close", 14), "Close", () => invoke("window_action", { action: "close" })),
    );
  }

  function drawDock() {
    applyLook();
    const tabs = state.tabs.filter((t) => t.space === state.activeSpace);
    const active = state.tabs.find((t) => t.id === state.active && !t.start);
    const items = [];
    const logo = btn("logo", `<img src="logo.png" alt="">`, "Search or switch (Ctrl+K)", () => invoke("shortcut", { name: "switcher" }));
    items.push(logo);
    items.push(btn("ib", icon("back", 16), "Back", () => invoke("go", { to: "back" })));
    items.push(btn("ib", icon("forward", 16), "Forward", () => invoke("go", { to: "forward" })));
    const pill = btn("pill", `${icon(active ? (active.url.startsWith("https:") ? "lock" : "globe") : "search", 13)}<span${active && hostOf(active.url) ? ` class="site"` : ""}><bdi>${esc(active ? hostOf(active.url) || active.url : "Search or enter address")}</bdi></span>`,
      "Ctrl+L", () => invoke("shortcut", { name: "field" }));
    items.push(pill);
    const strip = document.createElement("div");
    strip.className = "favs";
    for (const t of tabs) {
      const b = btn("tabfav" + (t.id === state.active ? " on" : "") + (t.state === "asleep" || t.state === "unloaded" ? " sleepy" : ""),
        fav(t) + (t.audible ? `<i class="snd">${icon(t.muted ? "muted" : "sound", 9)}</i>` : ""), nameOf(t), () => invoke("select_tab", { id: t.id }));
      if (!t.pinned) b.dataset.id = t.id; // a pinned tab stays on a middle click
      strip.append(b);
    }
    items.push(strip);
    items.push(btn("ib", icon("plus", 16), "New tab (Ctrl+T)", () => invoke("shortcut", { name: "new-tab" })));
    if (settings.showClaudeButton !== false) items.push(btn("ib", icon("claude", 16), "Claude (Ctrl+J)", () => invoke("open_claude")));
    // Always there, unless taken out in Settings › Toolbar.
    const tools = [...(settings.toolbarTop || []), ...(settings.toolbarBottom || [])];
    if (!tools.length || tools.includes("downloads")) items.push(btn("ib", seekArrow(15), "Downloads (Ctrl+Shift+J)", () => invoke("shortcut", { name: "downloads" })));
    // Now playing: a small play/pause for the tab that plays.
    const playing = state.tabs.find((t) => t.audible || (t.media && t.media.state === "playing"));
    if (playing && playing.id !== state.active) {
      const isOn = playing.audible || (playing.media && playing.media.state === "playing");
      items.push(btn("np", `${fav(playing)}${icon(isOn ? "pause" : "play", 12)}`, `${nameOf(playing)}: ${isOn ? "pause" : "play"}`,
        () => invoke("media_action", { id: playing.id, action: isOn ? "pause" : "play" })));
    }
    if (state.spaces.length > 1 && !(settings.hiddenParts || []).includes("spaces")) {
      const sp = document.createElement("div");
      sp.className = "spaces";
      for (const s of state.spaces) {
        const d = btn("dot" + (s.id === state.activeSpace ? " on" : ""), s.icon ? `<span class="emoji">${esc(s.icon)}</span>` : "<i></i>", s.name, () => invoke("switch_space", { id: s.id }));
        d.style.setProperty("--c", s.color);
        d.dataset.space = s.id;
        sp.append(d);
      }
      items.push(sp);
    }
    items.push(btn("ib", icon("settings", 16), "Settings (Ctrl+,)", () => invoke("shortcut", { name: "settings" })));
    if (profile && !(settings.hiddenParts || []).includes("profile")) {
      const face = btn("face-btn", "", `Profile: ${profile.name}`, () => invoke("shortcut", { name: "profiles" }));
      face.append(Seek.face(profile));
      items.push(face);
    }
    dock.className = "dock";
    dock.replaceChildren(...items);
    const on = strip.querySelector(".on");
    if (on) on.scrollIntoView({ inline: "nearest", block: "nearest" });
  }

  const draw = () => (part === "controls" ? drawControls() : drawDock());
  // What was sent while the first answers were on their way is newer than them.
  const sent = {};
  listen("tabs", (e) => { sent.tabs = true; state = e.payload; draw(); });
  listen("settings", (e) => { sent.settings = true; settings = e.payload; applyLook(); draw(); });
  listen("profiles", (e) => { setProfile(e.payload); draw(); });
  if (part === "dock") invoke("profiles").then((v) => { setProfile(v); draw(); }).catch(() => {});
  matchMedia("(prefers-color-scheme: dark)").addEventListener("change", () => { applyLook(); });
  // Full screen (F11) also after a click in the dock.
  let keys = null;
  invoke("keys_get").then((k) => { keys = k; }).catch(() => {});
  listen("keys", (e) => { keys = e.payload; });
  // The dock's empty bits move the window, but not then.
  listen("full-screen", (e) => dock.toggleAttribute("data-tauri-drag-region", !e.payload));
  addEventListener("keydown", (e) => {
    const code = e.keyCode | (((e.ctrlKey ? 1 : 0) | (e.shiftKey ? 2 : 0) | (e.altKey ? 4 : 0)) << 8);
    if (!keys || keys.map[code] !== "full-screen") return;
    e.preventDefault();
    if (!e.repeat) invoke("full_screen");
  });
  Promise.all([invoke("snapshot"), invoke("get_settings")]).then(([s, st]) => { if (!sent.tabs) state = s; if (!sent.settings) settings = st; applyLook(); draw(); });
  // Middle button on a tab or a space closes it. Press and release by id: a redraw in
  // between (Seek getting the keyboard) loses a click.
  let pressed = null;
  const tabAt = (e) => { const b = e.button === 1 && e.target.closest("[data-id], [data-space]"); return b ? (b.dataset.id ? "tab " + b.dataset.id : "space " + b.dataset.space) : null; };
  dock.addEventListener("mousedown", (e) => { pressed = tabAt(e); if (pressed) e.preventDefault(); });
  dock.addEventListener("mouseup", (e) => { const id = tabAt(e); if (id && id === pressed) invoke(id.startsWith("tab") ? "close_tab" : "close_space", { id: Number(id.split(" ")[1]) }); pressed = null; });
  // Wheel over the tab icons scrolls them sideways.
  dock.addEventListener("wheel", (e) => {
    const f = dock.querySelector(".favs");
    if (f && Math.abs(e.deltaY) > Math.abs(e.deltaX)) { f.scrollLeft += e.deltaY; e.preventDefault(); }
  }, { passive: false });
})();
