// The command bar (Ctrl+T, Ctrl+L, Ctrl+K): one field over the page that
// opens addresses, searches, switches to open tabs, finds bookmarks and
// history, and runs Seek's own actions. Everything it offers is local.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc, hostOf } = Seek;
  const $ = (s, e = document) => e.querySelector(s);

  const ENGINES = { google: "Google", duckduckgo: "DuckDuckGo", bing: "Bing", brave: "Brave Search", startpage: "Startpage", ecosia: "Ecosia", kagi: "Kagi", custom: "your search engine" };

  const ACTIONS = [
    { t: "Ask Claude", i: "claude", k: "Ctrl+J", run: () => invoke("open_claude") },
    { t: "Settings", i: "settings", k: "Ctrl+,", run: () => Seek.openPanel("settings") },
    { t: "Passwords", i: "key", run: () => Seek.openPanel("settings", "passwords") },
    { t: "Payment cards", i: "card", run: () => Seek.openPanel("settings", "cards") },
    { t: "Shortcuts on the new tab screen", i: "grid", run: () => Seek.openPanel("settings", "newtab") },
    { t: "Downloads", i: "download", k: "Ctrl+Shift+J", run: () => Seek.openPanel("downloads") },
    { t: "Music", i: "music", run: () => invoke("open_music") },
    { t: "Welcome tour", i: "info", run: () => Seek.welcome && Seek.welcome() },
    { t: "Extensions", i: "puzzle", run: () => Seek.openPanel("settings", "extensions") },
    { t: "Check for updates", i: "download", run: () => Seek.openPanel("settings", "about") },
    { t: "History", i: "clock", k: "Ctrl+H", run: () => Seek.openPanel("history") },
    { t: "Bookmarks", i: "star", run: () => Seek.openPanel("bookmarks") },
    { t: "Import from Chrome, Edge, Brave, Firefox", i: "import", run: () => Seek.openPanel("settings", "import") },
    { t: "New private tab", i: "incognito", k: "Ctrl+Shift+N", run: () => Seek.openPalette("private") },
    { t: "Reopen closed tab", i: "reload", k: "Ctrl+Shift+T", run: () => invoke("reopen_closed") },
    { t: "Reading mode", i: "reader", k: "Ctrl+Shift+R", tab: true, run: () => invoke("shortcut", { name: "reader" }) },
    { t: "Hide something on this page", i: "eyeoff", k: "Ctrl+Shift+H", tab: true, run: () => invoke("shortcut", { name: "hide" }) },
    { t: "Floating video", i: "pip", k: "Ctrl+Shift+P", tab: true, run: () => invoke("shortcut", { name: "float" }) },
    { t: "Split view", i: "split", k: "Ctrl+Shift+/", tab: true, run: () => invoke("shortcut", { name: "split" }) },
    { t: "Bookmark this page", i: "star", k: "Ctrl+D", tab: true, run: () => invoke("shortcut", { name: "bookmark" }) },
    { t: "Fold the column", i: "sidebar", k: "Ctrl+S", run: () => invoke("shortcut", { name: "fold" }) },
    { t: "Tabs on the side or on top", i: "layout", k: "Ctrl+Shift+S", run: () => invoke("shortcut", { name: "layout" }) },
    { t: "New space", i: "plus", run: () => invoke("add_space", { name: "", color: "" }) },
    { t: "Dark theme", i: "moon", run: () => invoke("set_settings", { patch: { theme: "dark" } }) },
    { t: "Light theme", i: "sun", run: () => invoke("set_settings", { patch: { theme: "light" } }) },
    { t: "Theme follows Windows", i: "palette", run: () => invoke("set_settings", { patch: { theme: "system" } }) },
    { t: "Ad blocker on or off", i: "shield", run: async () => { const s = await invoke("set_settings", { patch: { adblock: !Seek.settings.adblock } }); Seek.toast(s.adblock ? "Ad blocker on" : "Ad blocker off"); } },
    { t: "Make Seek the default browser", i: "globe", run: () => invoke("open_default_apps") },
  ];

  let mode = "new", items = [], sel = 0, query = "", seq = 0;

  function looksLikeAddress(q) {
    if (/\s/.test(q)) return false;
    if (/^(https?:|file:|about:|localhost)/i.test(q)) return true;
    return /^[^\s/]+\.[a-z]{2,}(\/|$|:|\?)/i.test(q) || /^\d+\.\d+\.\d+\.\d+/.test(q);
  }

  function iconFor(item) {
    if (item.kind === "action") return icon(item.i, 16);
    if (item.kind === "search") return icon("search", 16);
    if (item.kind === "go") return icon("globe", 16);
    if (item.favicon) return `<img src="${esc(item.favicon)}" alt="" data-letter="${esc((hostOf(item.url) || "?")[0].toUpperCase())}">`;
    return icon(item.kind === "bookmark" ? "star" : item.kind === "history" ? "clock" : "tab", 16);
  }

  function label(item) {
    return { tab: "Switch to tab", bookmark: "Bookmark", history: "", go: "Open", search: "Search", action: item.k || "" }[item.kind] ?? "";
  }

  function render() {
    const list = $(".palette .list");
    if (!list) return;
    list.replaceChildren();
    // Shortcut tiles while nothing is typed in a new tab.
    if ((mode === "new" || mode === "private") && !query.trim() && Seek.settings.showShortcuts !== false && Seek.tilesInto) {
      const row = el("div", "tiles small");
      Seek.tilesInto(row, (url) => { Seek.closeOverlay(false); invoke("open_url", { input: url, private: mode === "private" }); });
      list.append(row);
    }
    let lastSection = null;
    items.forEach((it, n) => {
      if (it.section && it.section !== lastSection) {
        list.append(el("div", "section", esc(it.section)));
        lastSection = it.section;
      }
      const b = el("button", "item" + (n === sel ? " sel" : ""));
      const sub = it.url && it.kind !== "search" && it.kind !== "go" ? `<span class="u">${esc(hostOf(it.url))}</span>` : "";
      b.innerHTML = `<span class="ico">${iconFor(it)}</span><span class="t">${esc(it.title || it.url)}${sub}</span><span class="k">${esc(label(it))}</span>`;
      b.addEventListener("mousemove", () => { if (sel !== n) { sel = n; mark(); } });
      b.addEventListener("click", () => choose(it));
      list.append(b);
    });
  }
  function mark() {
    document.querySelectorAll(".palette .item").forEach((b, n) => b.classList.toggle("sel", n === sel));
    document.querySelectorAll(".palette .item")[sel]?.scrollIntoView({ block: "nearest" });
  }

  async function update() {
    const my = ++seq;
    const q = query.trim();
    const tabsById = new Map(Seek.state.tabs.map((t) => [t.id, t]));
    const hasTab = !!Seek.activeTab();
    const actions = (q ? ACTIONS.filter((a) => a.t.toLowerCase().includes(q.toLowerCase())) : [])
      .filter((a) => hasTab || !a.tab)
      .slice(0, 4)
      .map((a) => ({ ...a, kind: "action", title: a.t, section: "Actions" }));

    if (mode === "tabs") {
      const all = Seek.state.tabs.filter((t) => !q || (t.title + " " + t.url).toLowerCase().includes(q.toLowerCase()));
      const spaceName = (id) => (Seek.state.spaces.find((s) => s.id === id) || {}).name || "";
      items = all.map((t) => ({ kind: "tab", title: Seek.nameOf(t), url: t.url, tabId: t.id, favicon: t.favicon, section: Seek.state.spaces.length > 1 ? spaceName(t.space) : "Open tabs" }));
      sel = Math.min(sel, Math.max(0, items.length - 1));
      return render();
    }

    if (!q) {
      // Nothing typed: recent places and a few useful actions.
      const recent = await invoke("history", { query: "", limit: 6 });
      if (my !== seq) return;
      items = [
        ...recent.map((v) => ({ kind: "history", title: v.title || v.url, url: v.url, section: "Recent" })),
        ...ACTIONS.filter((a) => hasTab || !a.tab).slice(0, 4).map((a) => ({ ...a, kind: "action", title: a.t, section: "Actions" })),
      ];
      sel = 0;
      return render();
    }

    const first = looksLikeAddress(q)
      ? { kind: "go", title: q, url: q }
      : { kind: "search", title: `${q}`, url: q, k: `Search ${ENGINES[Seek.settings.searchEngine] || "the web"}` };
    first.section = "";
    const found = await invoke("suggest", { input: q });
    if (my !== seq) return;
    const sugg = found.map((s) => {
      const t = s.tabId != null ? tabsById.get(s.tabId) : null;
      return { kind: s.kind, title: s.title || s.url, url: s.url, tabId: s.tabId, favicon: t ? t.favicon : "", section: s.kind === "tab" ? "Open tabs" : "Bookmarks and history" };
    });
    if (first.kind === "search") first.title = q;
    items = [first, ...sugg.filter((s) => s.kind === "tab"), ...actions, ...sugg.filter((s) => s.kind !== "tab")];
    sel = 0;
    render();
  }

  function choose(it, background) {
    if (!it) return;
    if (it.kind === "action") {
      Seek.closeOverlay(false);
      Promise.resolve(it.run()).finally(() => setTimeout(() => { if (!Seek.overlayOpen) invoke("cover", { on: false }); }, 60));
      return;
    }
    Seek.closeOverlay(it.kind === "tab");
    if (it.kind === "tab") return invoke("select_tab", { id: it.tabId });
    const input = it.kind === "search" ? it.title : it.url;
    if (mode === "edit" && !background) invoke("navigate", { input });
    else invoke("open_url", { input, private: mode === "private", background: !!background });
  }

  Seek.openPalette = function (m) {
    Seek.closeOverlay(false);
    mode = m || "new";
    const tab = Seek.activeTab();
    if (mode === "edit" && !tab) mode = "new";
    const ov = $("#overlay");
    ov.className = "dim";
    ov.hidden = false;
    Seek.overlayOpen = "palette";
    if (tab) invoke("cover", { on: true });
    const titles = { new: "New tab", private: "Private tab", edit: "", tabs: "Switch tab" };
    const box = el("div", "palette");
    box.innerHTML = `<div class="field">${icon(mode === "tabs" ? "tab" : mode === "private" ? "incognito" : "search", 18)}
      <input spellcheck="false" autocomplete="off" placeholder="${mode === "tabs" ? "Find an open tab" : "Search or enter address"}">
      <span class="mode">${esc(titles[mode] || "")}</span></div><div class="list"></div>`;
    // Centre it over the page area.
    const [x, , w] = Seek.area;
    box.style.transform = `translateX(${Math.round(x + w / 2 - innerWidth / 2)}px)`;
    ov.replaceChildren(box);
    ov.onmousedown = (e) => { if (e.target === ov) Seek.closeOverlay(true); };
    const input = $("input", box);
    query = mode === "edit" ? tab.url : "";
    input.value = query;
    input.addEventListener("input", () => { query = input.value; update(); });
    input.addEventListener("keydown", (e) => {
      if (e.key === "ArrowDown" || (e.key === "Tab" && !e.shiftKey)) { e.preventDefault(); sel = Math.min(items.length - 1, sel + 1); mark(); }
      else if (e.key === "ArrowUp" || (e.key === "Tab" && e.shiftKey)) { e.preventDefault(); sel = Math.max(0, sel - 1); mark(); }
      else if (e.key === "Enter") {
        e.preventDefault();
        const q = input.value.trim();
        if (!items.length && q) choose(looksLikeAddress(q) ? { kind: "go", url: q } : { kind: "search", title: q }, e.altKey);
        else choose(items[sel], e.altKey);
      } else if (e.key === "Escape") { e.preventDefault(); Seek.closeOverlay(true); }
    });
    setTimeout(() => { input.focus(); input.select(); }, 0);
    if (mode === "edit") { items = []; render(); } else update();
    if ((mode === "new" || mode === "private") && Seek.reloadTiles) Seek.reloadTiles();
  };

  Seek.closeOverlay = function (backToPage = true) {
    const ov = $("#overlay");
    if (!Seek.overlayOpen) return;
    Seek.overlayOpen = null;
    ov.hidden = true;
    ov.replaceChildren();
    ov.onmousedown = null;
    Seek.draw();
    if (backToPage) invoke("cover", { on: false });
  };
})();
