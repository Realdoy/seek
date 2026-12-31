// The command bar (Ctrl+T, Ctrl+L, Ctrl+K): one field over the page that
// opens addresses, searches, switches to open tabs, finds bookmarks and
// history, and runs Seek's own actions. Everything it offers is local.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc, hostOf } = Seek;
  const $ = (s, e = document) => e.querySelector(s);

  const ENGINES = { google: "Google", duckduckgo: "DuckDuckGo", bing: "Bing", brave: "Brave Search", startpage: "Startpage", ecosia: "Ecosia", kagi: "Kagi", custom: "your search engine" };

  const ACTIONS = [
    { t: "Ask AI about selected text", i:"claude", k: "Ctrl+Shift+A", key: "ask-selection", tab:true, run:()=>Seek.askSelection() },
    { t: "Check link on VirusTotal", i:"shield", run:()=>Seek.checkLink() },
    { t: "Manage site cookies", i:"settings", tab:true, run:()=>Seek.cookies() },
    { t: "Phone preview · test mobile layout", i: "globe", tab: true, run: () => Seek.phoneMenu(Seek.activeTab().id) },
    ...(SeekOS.win ? [{ t: "Pin this website to the Windows taskbar", i: "taskbar", tab: true, run: () => { const t = Seek.activeTab(); if (Seek.canTaskbar(t)) Seek.pinTaskbar(t); else Seek.toast("Only websites can go in the taskbar, and not from a private tab"); } }] : []),
    { t: "Open AI chat", i: "claude", k: "Ctrl+J", key: "claude", run: () => invoke("open_claude") },
    { t: "AI chat in its own window", i: "pip", run: () => Seek.aiIn("window") },
    { t: "AI chat in a small window", i: "tab", run: () => Seek.aiIn("compact") },
    { t: "AI chat in the side panel", i: "split", run: () => Seek.aiIn("docked") },
    { t: "Your AI (choose which AI Ctrl+K asks)", i: "settings", run: () => Seek.openPanel("settings", "agents") },
    { t: "Settings", i: "settings", k: "Ctrl+,", key: "settings", run: () => Seek.openPanel("settings") },
    { t: "Passwords", i: "key", run: () => Seek.openPanel("settings", "passwords") },
    { t: "Payment cards", i: "card", run: () => Seek.openPanel("settings", "cards") },
    { t: "Shortcuts on the new tab screen", i: "grid", run: () => Seek.openPanel("settings", "newtab") },
    { t: "Downloads", i: "download", k: "Ctrl+Shift+J", key: "downloads", run: () => Seek.openPanel("downloads") },
    { t: "Music", i: "music", run: () => invoke("open_music") },
    { t: "Welcome tour", i: "info", run: () => Seek.welcome && Seek.welcome() },
    ...(SeekOS.win || SeekOS.mac ? [{ t: "Extensions", i: "puzzle", run: () => Seek.openPanel("settings", "extensions") }, { t: "Extension store", i: "puzzle", run: () => Seek.openPanel("settings", "extstore") }] : []),
    { t: "Check for updates", i: "download", run: () => Seek.openPanel("settings", "about") },
    { t: "History", i: "clock", k: "Ctrl+H", key: "history", run: () => Seek.openPanel("history") },
    { t: "Bookmarks", i: "star", run: () => Seek.openPanel("bookmarks") },
    { t: "Reading list", i: "reader", run: () => Seek.openPanel("bookmarks", "reading") },
    { t: "Translate this page (with Google)", i: "globe", tab: true, run: () => Seek.translateActive() },
    { t: "Save for later (reading list)", i: "reader", k: "Ctrl+Shift+L", key: "save-for-later", tab: true, run: () => invoke("shortcut", { name: "save-for-later" }) },
    { t: "Import from Chrome, Edge, Brave, Firefox", i: "import", run: () => Seek.openPanel("settings", "import") },
    { t: "New private tab", i: "incognito", k: "Ctrl+Shift+N", key: "new-private-tab", run: () => Seek.openPalette("private") },
    { t: "Reopen closed tab", i: "reload", k: "Ctrl+Shift+T", key: "reopen", run: () => invoke("reopen_closed") },
    { t: "Sleep all other tabs (free memory)", i: "zzz", run: async () => { const n = await invoke("sleep_others"); Seek.toast(n ? `${n} tab${n > 1 ? "s" : ""} put to sleep` : "No other tabs to put to sleep"); } },
    { t: "New window", i: "pip", k: "Ctrl+N", key: "new-window", run: () => invoke("new_window") },
    { t: "Reading mode", i: "reader", k: "Ctrl+Shift+R", key: "reader", tab: true, run: () => invoke("shortcut", { name: "reader" }) },
    { t: "Hide something on this page", i: "eyeoff", k: "Ctrl+Shift+H", key: "hide", tab: true, run: () => invoke("shortcut", { name: "hide" }) },
    { t: "Floating video", i: "pip", k: "Ctrl+Shift+P", key: "float", tab: true, run: () => invoke("shortcut", { name: "float" }) },
    { t: "Split view", i: "split", k: "Ctrl+Shift+/", key: "split", tab: true, run: () => invoke("shortcut", { name: "split" }) },
    { t: "Bookmark this page", i: "star", k: "Ctrl+D", key: "bookmark", tab: true, run: () => invoke("shortcut", { name: "bookmark" }) },
    { t: "Full screen", i: "maximize", k: "F11", key: "full-screen", run: () => invoke("full_screen") },
    { t: "Fold the column", i: "sidebar", k: "Ctrl+S", key: "fold", run: () => invoke("shortcut", { name: "fold" }) },
    { t: "Tabs on the side or on top", i: "layout", k: "Ctrl+Shift+S", key: "layout", run: () => invoke("shortcut", { name: "layout" }) },
    { t: "Island layout (floating dock)", i: "layout", run: () => invoke("set_settings", { patch: { layout: "island" } }) },
    { t: "Tabs down the side (column)", i: "sidebar", run: () => invoke("set_settings", { patch: { layout: "side" } }) },
    { t: "Tabs on the side, bar across the top", i: "layout", run: () => invoke("set_settings", { patch: { layout: "sidetop" } }) },
    { t: "Slim bar layout", i: "layout", run: () => invoke("set_settings", { patch: { layout: "arc" } }) },
    { t: "Edit mode: move and resize everything", i: "edit", run: () => Seek.edit.start() },
    { t: "Put the layout back (undo edit mode)", i: "reload", run: () => Seek.edit.putBack() },
    { t: "New space", i: "plus", run: () => invoke("add_space", { name: "", color: "" }) },
    { t: "Dark theme", i: "moon", run: () => invoke("set_settings", { patch: { theme: "dark" } }) },
    { t: "Light theme", i: "sun", run: () => invoke("set_settings", { patch: { theme: "light" } }) },
    { t: SeekOS.win ? "Theme follows Windows" : "Theme follows the system", i: "palette", run: () => invoke("set_settings", { patch: { theme: "system" } }) },
    { t: "Ad blocker on or off", i: "shield", run: async () => { const s = await invoke("set_settings", { patch: { adblock: !Seek.settings.adblock } }); Seek.toast(s.adblock ? "Ad blocker on" : "Ad blocker off"); } },
    { t: "Make Seek the default browser", i: "globe", run: () => invoke("open_default_apps") },
  ];

  // Every setting can be reached from here: switches flip at once, the rest
  // open their page in Settings. (The pages themselves come from panels.js.)
  const SETTINGS = [
    ["look", "Theme"], ["look", "Colour of this space"], ...(SeekOS.win ? [["look", "Glass", "glass"], ["look", "Glass style"]] : []), ["look", "Corners"], ["look", "Density (compact)"],
    ["look", "Font"], ["newtab", "New tab screen"], ["tablook", "Close buttons on tabs", "showCloseButtons"], ["toolbar", "Back, forward and reload buttons", "showControls"],
    ["layout", "Tabs on the side or on top"], ["layout", "Column side"], ["layout", "Column width"], ["layout", "Fold the column away", "folded"], ["layout", "Page as a card", "pageInset"],
    ["tabs", "Sleep (when tabs sleep)"], ["tabs", "Close old tabs"], ["tabs", "New tabs open"], ["tabs", "Switch to new tabs opened from links", "switchToLinkTabs"], ["tabs", "Group tabs opened from links", "groupLinkTabs"], ["tabs", "Double-click to switch tabs", "doubleClickTabs"],
    ["tabs", "Battery saver", "batterySaver"], ["tablook", "Preview tabs on hover", "tabPreviews"], ["browsing", "Reopen last session's tabs", "restoreSession"],
    ["browsing", "Default browser"], ["browsing", "Search engine"], ["privacy", "Try HTTPS first", "httpsFirst"], ["browsing", "Page zoom"],
    ["browsing", "Dark pages", "darkPages"], ["privacy", "Clear history when Seek closes", "clearHistoryOnExit"],
    ["privacy", "Block ads and trackers", "adblock"], ["privacy", "Filter lists"], ["newtab", "Shortcut tiles"], ["passwords", "Offer to save passwords"],
    ["passwords", "Import passwords (CSV)"], ["cards", "Saved cards"], ["agents", "Let AI agents use Seek (Claude, Codex, Cursor...)"], ["agents", "Agents work in their own space", "agentsOwnSpace"], ["agents", "Show the agent's cursor", "agentCursor"], ["agents", "Your AI and model"], ["agents", "Saved routines"], ["agents", "Connect Codex, Claude Code, Gemini, Cursor, VS Code or Windsurf"], ["claude", "Claude beside the page"],
    ["music", "Pause music when another tab plays"], ["sync", "Sync folder (OneDrive)"], ["sync", "Sync passphrase for passwords"], ["sync", "Sync history", "syncHistory"], ["browsing", "Ask where to save downloads"], ["permissions", "Site permissions (camera, microphone...)"],
  ];
  const settingActions = () => [
    ...SETTINGS.map(([sec, t, key]) => key
      ? { t: `${t}: turn ${Seek.settings[key] ? "off" : "on"}`, i: "settings", run: async () => { const s = await invoke("set_settings", { patch: { [key]: !Seek.settings[key] } }); Seek.toast(`${t}: ${s[key] ? "on" : "off"}`); } }
      : { t: `Setting: ${t}`, i: "settings", run: () => Seek.openPanel("settings", sec) }),
    ...Seek.settingPages().map(([sec, t]) => ({ t: `Settings › ${t}`, i: "settings", run: () => Seek.openPanel("settings", sec) })),
  ];

  let mode = "new", items = [], sel = 0, query = "", seq = 0;
  // Your AI's name and the saved routines, fetched when the bar opens.
  let aiName = "your AI", routineActions = [];
  async function loadAiBits() {
    try {
      const d = await invoke("ai_choices");
      aiName = (d.list.find((a) => a.id === d.current) || {}).name || "your AI";
    } catch (e) {}
    try {
      routineActions = (await invoke("routines_list")).map((r) => ({ t: `Run routine: ${r.name}`, i: "reload", run: () => { invoke("routine_run", { id: r.id }); Seek.toast(`Running \u201c${r.name}\u201d`); } }));
    } catch (e) {}
  }
  // "?task" or "ask task" goes straight to your AI.
  const askText = (q) => { const m = q.match(/^(?:\?|ask\s+)(.+)/i); return m ? m[1].trim() : ""; };

  function looksLikeAddress(q) {
    if (/\s/.test(q)) return false;
    if (/^(https?:|file:|about:|localhost)/i.test(q)) return true;
    return /^[^\s/]+\.[a-z]{2,}(\/|$|:|\?)/i.test(q) || /^\d+\.\d+\.\d+\.\d+/.test(q);
  }

  function iconFor(item) {
    if (item.kind === "action") return item.face ? item.face.outerHTML : icon(item.i, 16);
    if (item.kind === "search") return icon("search", 16);
    if (item.kind === "go") return icon("globe", 16);
    if (item.favicon) return `<img src="${esc(item.favicon)}" alt="" data-letter="${esc((hostOf(item.url) || "?")[0].toUpperCase())}">`;
    return icon(item.kind === "bookmark" ? "star" : item.kind === "history" ? "clock" : "tab", 16);
  }

  // Loose matching: every typed letter appears in order. Higher is better:
  // whole-word and early matches win; -1 when it doesn't match at all.
  function fuzzy(q, text) {
    q = q.toLowerCase().trim();
    if (!q) return 0;
    text = (text || "").toLowerCase();
    const at = text.indexOf(q);
    if (at >= 0) return 1000 - at + (at === 0 || /\W/.test(text[at - 1]) ? 200 : 0);
    let score = 0, last = -1, run = 0;
    for (const ch of q.replace(/\s+/g, "")) {
      const i = text.indexOf(ch, last + 1);
      if (i < 0) return -1;
      run = i === last + 1 ? run + 1 : 0;
      score += 10 + run * 8 - Math.min(9, i - last - 1);
      last = i;
    }
    return score;
  }

  function label(item) {
    if (item.kind === "tab" && item.k) return item.k;
    return { tab: "Switch to tab", bookmark: "Bookmark", history: "", go: "Open", search: "Search", action: (item.key ? Seek.keyFor(item.key) : item.k) || "" }[item.kind] ?? "";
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
    const actions = (q ? [...ACTIONS, ...(Seek.profileActions ? Seek.profileActions() : []), ...routineActions, ...(Seek.extActions ? Seek.extActions() : []), ...settingActions()].map((a) => [fuzzy(q, a.t), a]).filter(([s]) => s >= 500 || (q.length >= 4 && s >= q.length * 14)).sort((x, y) => y[0] - x[0]).map(([, a]) => a) : [])
      .filter((a) => hasTab || !a.tab)
      .slice(0, 6)
      .map((a) => ({ ...a, kind: "action", title: a.t, section: "Actions" }));

    if (mode === "tabs") {
      // Rows go in at once (this window's tabs, Ask AI), so a quick Enter picks a tab
      // rather than falling through; all windows, bookmarks and history follow.
      const ask = q ? [{kind:"action", i:"claude", title:"Ask "+aiName+" · "+(askText(q)||q), k:"AI",run:()=>Seek.askAi(askText(q)||q)}] : [];
      // A hidden phrase (eggs.js) goes first, even before asking the AI.
      const eggNow = Seek.eggFor && q && Seek.eggFor(q);
      const eggs = eggNow ? [{ ...eggNow, kind: "action", title: eggNow.t, section: "" }] : [];
      const direct = !!askText(q);
      const quickMin = Math.min(500, q.replace(/\s/g, "").length * 11);
      const quick = q && !direct ? Seek.state.tabs.filter((t) => !t.private && !t.start).map((t) => [fuzzy(q, (t.title || "") + " " + t.url), t]).filter(([s]) => s >= quickMin).sort((a, b) => b[0] - a[0])
        .map(([, t]) => ({ kind: "tab", title: t.title || t.url, url: t.url, tabId: t.id, favicon: t.favicon, section: "Open tabs" })) : [];
      items = [...eggs, ...(direct ? ask : []), ...quick, ...(direct ? [] : ask), ...actions]; sel = 0; render();
      // Every open tab (all windows and spaces), then bookmarks and history,
      // matched loosely ("gthb" finds GitHub), best matches first. Seek ranks
      // them (suggest.rs find_tabs) and sends only the results.
      const found = await invoke("find_tabs", { query: q });
      if (my !== seq) return;
      const spaceName = (id) => (Seek.state.spaces.find((s) => s.id === id) || {}).name || "";
      const many = (Seek.state.windows || []).length > 1;
      const where = (t) => [many ? `Window ${t.window}` : "", Seek.state.spaces.length > 1 ? spaceName(t.space) : ""].filter(Boolean).join(" · ");
      items = [
        ...(direct ? ask : []),
        ...found.tabs.map((t) => ({ kind: "tab", title: t.title || t.url, url: t.url, tabId: t.id, favicon: t.favicon, section: "Open tabs", k: where(t) })),
        ...(direct ? [] : ask), ...actions,
        ...found.bookmarks.map((m) => ({ kind: "bookmark", title: m.title || m.url, url: m.url, section: "Bookmarks" })),
        ...found.history.map((h) => ({ kind: "history", title: h.title || h.url, url: h.url, section: "History" })),
      ];
      items.unshift(...eggs);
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

    // Seek itself decides (omnibox.rs), so the row says what Enter will do.
    const [found, goes] = await Promise.all([invoke("suggest", { input: q }), invoke("is_address", { input: q })]);
    if (my !== seq) return;
    const address = goes ?? looksLikeAddress(q);
    const first = address
      ? { kind: "go", title: q, url: q }
      : { kind: "search", title: `${q}`, url: q, k: `Search ${ENGINES[Seek.settings.searchEngine] || "the web"}` };
    first.section = "";
    const sugg = found.map((s) => {
      const t = s.tabId != null ? tabsById.get(s.tabId) : null;
      return { kind: s.kind, title: s.title || s.url, url: s.url, tabId: s.tabId, favicon: t ? t.favicon : "", section: s.kind === "tab" ? "Open tabs" : "Bookmarks and history" };
    });
    if (first.kind === "search") first.title = q;
    // Ask your AI: right under the search, or first with "?" / "ask ".
    const direct = askText(q);
    const ask = direct || (!address && q.length > 2)
      ? { kind: "action", i: "claude", title: `Ask ${aiName}: ${direct || q}`, k: "AI", section: "", run: () => Seek.askAi && Seek.askAi(direct || q) }
      : null;
    items = direct && ask ? [ask, first, ...sugg.filter((s) => s.kind === "tab"), ...actions, ...sugg.filter((s) => s.kind !== "tab")]
      : [first, ...(ask ? [ask] : []), ...sugg.filter((s) => s.kind === "tab"), ...actions, ...sugg.filter((s) => s.kind !== "tab")];
    // A hidden phrase (eggs.js): above the search, or right under it.
    const egg = Seek.eggFor && Seek.eggFor(q);
    if (egg) items.splice(egg.first ? 0 : 1, 0, { ...egg, kind: "action", title: egg.t, section: "" });
    sel = 0;
    render();
  }

  function choose(it, background) {
    if (!it) return;
    if (it.kind === "action") {
      Seek.closeOverlay(false);
      // The page gets the keyboard only if the action opened nothing: a menu closes
      // when Seek loses the keyboard, so it would vanish as soon as it appeared.
      Promise.resolve(it.run()).finally(() => setTimeout(() => { if (!Seek.overlayOpen && !Seek.layers.covering()) invoke("cover", { on: false, focus: !Seek.layers.top() }); }, 60));
      return;
    }
    // A tab: select_tab ends the cover itself. Sending "cover off" as well
    // raced it and could leave the old page showing over the chosen tab.
    Seek.closeOverlay(false);
    if (it.kind === "tab") return invoke("select_tab", { id: it.tabId });
    const input = it.kind === "search" ? it.title : it.url;
    // Another browser's address for something Seek has itself.
    const own = /^(?:chrome|edge|about|seek):(?:\/\/)?(settings|preferences|history|downloads|extensions|password-manager|bookmarks)\b/i.exec(it.url || "");
    if (own) return Seek.ownPage(own[1].toLowerCase(), (/[?&]id=([a-p]{32})\b/.exec(it.url) || [])[1]);
    if (mode === "edit" && !background) invoke("navigate", { input });
    else invoke("open_url", { input, private: mode === "private", background: !!background });
  }

  // `text`: what was already typed (on the Start page).
  Seek.openPalette = function (m, text) {
    Seek.closeOverlay(false);
    mode = m || "new";
    const tab = Seek.activeTab();
    if (mode === "edit" && !tab) mode = "new";
    const ov = $("#overlay");
    ov.className = "dim";
    ov.hidden = false;
    Seek.overlayOpen = "palette";
    const layer = Seek.openOverlay(".palette");
    if (tab) layer.cover();
    const titles = { new: "New tab", private: "Private tab", edit: "", tabs: "Switch tab" };
    const box = el("div", "palette");
    box.innerHTML = `<div class="field">${icon(mode === "tabs" ? "tab" : mode === "private" ? "incognito" : "search", 18)}
      <input spellcheck="false" autocomplete="off" placeholder="${mode === "tabs" ? "Find a tab (or ? to ask your AI)" : "Search or enter address"}">
      <span class="mode">${esc(titles[mode] || "")}</span></div><div class="list"></div>`;
    // Centre it over the page area, and no wider than that.
    const [x, , w] = Seek.area;
    box.style.width = Math.min(640, Math.max(300, w - 24)) + "px";
    box.style.transform = `translateX(${Math.round(x + w / 2 - innerWidth / 2)}px)`;
    ov.append(box);
    SeekGlass.put(box);
    const input = $("input", box);
    query = mode === "edit" ? tab.url : text || "";
    input.value = query;
    input.addEventListener("input", () => { query = input.value; update(); });
    input.addEventListener("keydown", (e) => {
      if (e.isComposing) return;
      if (e.key === "ArrowDown" || (e.key === "Tab" && !e.shiftKey)) { e.preventDefault(); sel = Math.min(items.length - 1, sel + 1); mark(); }
      else if (e.key === "ArrowUp" || (e.key === "Tab" && e.shiftKey)) { e.preventDefault(); sel = Math.max(0, sel - 1); mark(); }
      else if (e.key === "Enter") {
        e.preventDefault();
        const q = input.value.trim();
        if (e.isComposing) return;
        // Ctrl+K finds tabs: Enter takes the selected row. Asking the AI is a row
        // too (first with "?"); only with nothing to pick does Enter ask it.
        if (mode==="tabs" && q && !items.length) {
          Seek.closeOverlay(true);
          Seek.askAi(askText(q)||q);
          return;
        }
        if (!items.length && q) choose(looksLikeAddress(q) ? { kind: "go", url: q } : { kind: "search", title: q }, e.altKey);
        else choose(items[sel], e.altKey);
      }
    });
    // Focus at once so nothing typed quickly is lost; typed text stays unselected.
    input.focus();
    if (!text) input.select();
    if (mode === "edit") { items = []; render(); } else { update(); loadAiBits().then(() => { if (query.trim()) update(); }); }
    if ((mode === "new" || mode === "private") && Seek.reloadTiles) Seek.reloadTiles();
  };

  // What the overlay is holding (command bar, panel, small card), as a layer.
  // The "catch" under it takes the presses on the page's part of the window.
  let overlayLayer = null;
  Seek.openOverlay = function (card, toggles) {
    const ov = $("#overlay");
    const under = el("div", "catch");
    ov.replaceChildren(under);
    overlayLayer = Seek.layers.open({
      id: "overlay", node: () => ov.querySelector(`:scope > ${card}`), modal: true, toggles,
      dismiss: (why) => Seek.closeOverlay(true, { why }),
    });
    Seek.placeOverlay();
    return overlayLayer;
  };

  // `backToPage` false: something else takes over (another panel, a tab just
  // picked), so it goes at once and the page is left to whatever comes next.
  Seek.closeOverlay = function (backToPage = true, { why = "code" } = {}) {
    const ov = $("#overlay");
    Seek.layers.flush(ov);
    if (!Seek.overlayOpen) return;
    Seek.overlayOpen = null;
    Seek.layers.end(overlayLayer, {
      node: ov, why, uncover: backToPage, now: !backToPage,
      hide: () => { ov.hidden = true; ov.className = ""; ov.replaceChildren(); },
    });
    // Not during the press or click that closed it: redrawing would take the
    // button out from under the pointer.
    setTimeout(Seek.draw, 0);
  };
})();
