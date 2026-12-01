// Settings, History and Bookmarks: panels over the page area.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc, hostOf } = Seek;
  const $ = (s, e = document) => e.querySelector(s);

  // ------------------------------------------------------------ building blocks
  function set(patch) {
    return invoke("set_settings", { patch }).then((s) => { Seek.settings = s; Seek.draw(); return s; });
  }
  function opt(title, help, control) {
    const row = el("div", "opt");
    row.innerHTML = `<div class="l"><span>${esc(title)}</span>${help ? `<small>${esc(help)}</small>` : ""}</div>`;
    row.append(control);
    return row;
  }
  function seg(key, choices) {
    const s = el("div", "seg");
    for (const [value, text] of choices) {
      const b = el("button", Seek.settings[key] === value ? "on" : "", esc(text));
      b.addEventListener("click", async () => { await set({ [key]: value }); s.querySelectorAll("button").forEach((x) => x.classList.toggle("on", x === b)); });
      s.append(b);
    }
    return s;
  }
  function toggle(key, after) {
    const b = el("button", "switch" + (Seek.settings[key] ? " on" : ""));
    b.setAttribute("role", "switch");
    b.addEventListener("click", async () => { const s = await set({ [key]: !Seek.settings[key] }); b.classList.toggle("on", !!s[key]); after && after(s); });
    return b;
  }
  function select(key, choices) {
    const s = el("select", "text-in");
    for (const [value, text] of choices) {
      const o = el("option", "", esc(text));
      o.value = value;
      o.selected = Seek.settings[key] === value;
      s.append(o);
    }
    s.addEventListener("change", () => set({ [key]: s.value }));
    return s;
  }
  function group(title, ...rows) {
    const g = el("div", "group");
    if (title) g.append(el("h4", "", esc(title)));
    g.append(...rows);
    return g;
  }
  function head(title, lead) {
    const f = document.createDocumentFragment();
    f.append(el("h3", "", esc(title)));
    if (lead) f.append(el("p", "lead", esc(lead)));
    return f;
  }

  // Passwords: from another browser's export file, kept encrypted on this PC.
  async function passwords(body, after) {
    const count = el("span");
    const show = async () => {
      const n = await invoke("passwords_count");
      count.textContent = n ? `${n} saved in Seek.` : "None saved in Seek yet.";
      clear.style.display = n ? "" : "none";
    };
    const file = el("input");
    file.type = "file";
    file.accept = ".csv,text/csv";
    file.style.display = "none";
    const pick = el("button", "btn primary", "Choose the passwords file…");
    const clear = el("button", "btn", "Remove all");
    const result = el("p", "lead");
    pick.addEventListener("click", () => file.click());
    file.addEventListener("change", async () => {
      const f = file.files[0];
      if (!f) return;
      try {
        const n = await invoke("passwords_import", { csv: await f.text() });
        result.textContent = `Imported ${n} password${n === 1 ? "" : "s"}. Seek fills them in when you sign in. Now delete the file "${f.name}" (and empty the Recycle Bin): anyone who opens it can read your passwords.`;
      } catch (e) {
        result.textContent = String(e);
      }
      file.value = "";
      show();
      if (Seek.refreshPw) Seek.refreshPw();
      if (after) after();
    });
    clear.addEventListener("click", async () => {
      if (!confirm("Remove every password saved in Seek? This can't be undone.")) return;
      await invoke("passwords_clear"); result.textContent = "Removed."; show();
      if (Seek.refreshPw) Seek.refreshPw();
      if (after) after();
    });
    const steps = el("ol", "steps", `
      <li>In Chrome, open <b>chrome://password-manager/settings</b> (Edge: <b>edge://wallet/passwords</b>, Firefox: <b>about:logins</b> › ⋯ menu).</li>
      <li>Click <b>Export passwords</b> (Chrome asks for your Windows PIN or password). It saves a .csv file, usually in Downloads.</li>
      <li>Click the button below and choose that file.</li>`);
    const row = el("div", "opt");
    row.style.display = "block";
    row.append(steps);
    const actions = el("div", "opt");
    actions.append(count, el("div", "", ""));
    actions.lastChild.append(clear, pick, file);
    body.append(group("Passwords", row, actions), result);
    show();
  }

  // The building blocks, for the pages in extras.js.
  Seek.ui = { set, opt, seg, toggle, select, group, head, passwordsImport: passwords };

  // ------------------------------------------------------------ settings sections
  const SECTIONS = {
    look: { t: "Look", i: "palette" },
    layout: { t: "Layout", i: "layout" },
    tabs: { t: "Tabs and memory", i: "tab" },
    browsing: { t: "Browsing", i: "globe" },
    newtab: { t: "New tab and shortcuts", i: "grid" },
    passwords: { t: "Passwords", i: "key" },
    cards: { t: "Payment cards", i: "card" },
    claude: { t: "Claude", i: "claude" },
    music: { t: "Music", i: "music" },
    extensions: { t: "Extensions", i: "puzzle" },
    downloads: { t: "Downloads", i: "download" },
    privacy: { t: "Privacy and blocking", i: "shield" },
    sites: { t: "Sites", i: "eyeoff" },
    import: { t: "Import", i: "import" },
    keys: { t: "Shortcuts", i: "keyboard" },
    about: { t: "About Seek", i: "info" },
  };

  const draw = {
    look(body) {
      const accents = el("div", "swatches");
      const space = Seek.currentSpace();
      for (const c of ["#5b6cff", "#e5484d", "#30a46c", "#f76b15", "#8e4ec6", "#0091ff", "#d6409f", "#978365", "#12a594", "#6e6e73"]) {
        const b = el("button", "swatch" + (space && space.color === c ? " on" : ""));
        b.style.setProperty("--c", c);
        b.addEventListener("click", () => {
          invoke("edit_space", { id: space.id, color: c });
          accents.querySelectorAll(".swatch").forEach((x) => x.classList.toggle("on", x === b));
        });
        accents.append(b);
      }
      const custom = el("input");
      custom.type = "color";
      custom.value = (space && space.color) || "#5b6cff";
      custom.style.cssText = "width:28px;height:24px;border:0;background:none;padding:0";
      custom.addEventListener("input", () => invoke("edit_space", { id: space.id, color: custom.value }));
      accents.append(custom);
      body.append(
        head("Look", "How Seek looks. Pages follow the theme when they have a dark look of their own."),
        group("",
          opt("Theme", "", seg("theme", [["system", "Windows"], ["light", "Light"], ["dark", "Dark"]])),
          opt("Colour", `The colour of this space (${space ? space.name : ""}). Each space can have its own.`, accents),
          opt("Glass", "See-through column (Windows 11). Uses a little more GPU.", toggle("glass")),
          opt("Glass style", "Frosted shows what's behind the window, blurred; Subtle is Windows' calm Mica tint.", seg("glassStyle", [["acrylic", "Frosted"], ["mica", "Subtle"]])),
          opt("Corners", "", seg("corners", [["rounded", "Rounded"], ["square", "Square"]])),
          opt("Density", "", seg("density", [["comfortable", "Comfortable"], ["compact", "Compact"]])),
          opt("Font", "", seg("font", [["system", "Segoe"], ["serif", "Serif"], ["mono", "Mono"]])),
          opt("New tab screen", "", seg("newTabLook", [["plain", "Plain"], ["gradient", "Gradient"], ["dots", "Dots"]])),
        ),
        group("",
          opt("Close buttons on tabs", "Off: they show only when you point at a tab.", toggle("showCloseButtons")),
          opt("Back, forward and reload buttons", "", toggle("showControls")),
        ),
      );
    },
    layout(body) {
      const width = el("input");
      width.type = "range"; width.min = 180; width.max = 420; width.step = 10;
      width.value = Seek.settings.columnWidth;
      width.addEventListener("change", () => set({ columnWidth: Number(width.value) }));
      body.append(
        head("Layout", "Where the tabs go and how much room the page gets."),
        group("",
          opt("Tabs", "Ctrl+Shift+S switches.", seg("layout", [["side", "Down the side"], ["top", "Across the top"]])),
          opt("Column side", "", seg("columnRight", [[false, "Left"], [true, "Right"]])),
          opt("Column width", "", width),
          opt("Fold the column away", "Ctrl+S. Point at the window's edge to bring it back for a moment.", toggle("folded")),
          opt("Page as a card", "A small margin and rounded frame around the page.", toggle("pageInset")),
        ),
      );
    },
    tabs(body) {
      body.append(
        head("Tabs and memory", "Tabs you aren't looking at give their memory back. Coming back to a frozen tab is instant; a sleeping tab reloads."),
        group("",
          opt("Sleep", "Sooner: frozen after 30 s, asleep after 5 min. Normal: 1 and 15 min. Later: 15 min and 2 h. Frozen tabs come back instantly; asleep ones reload. Tabs playing sound stay awake.",
            seg("sleepPace", [["sooner", "Sooner"], ["normal", "Normal"], ["later", "Later"], ["never", "Never"]])),
          opt("Close old tabs", "Tabs you haven't opened for this long close on their own. Pins never do.",
            select("closeOldTabs", [["never", "Never"], ["12h", "After 12 hours"], ["24h", "After a day"], ["7d", "After a week"], ["30d", "After a month"]])),
          opt("New tabs open", "", seg("newTabPosition", [["next", "Next to the current tab"], ["end", "At the end"]])),
          opt("Double-click to switch tabs", "Off: one click switches. Middle-click (the mouse wheel) closes a tab.", toggle("doubleClickTabs")),
          opt("Preview tabs on hover", "Rest the pointer on a tab in the column to see a picture of it and whether it's asleep.", toggle("tabPreviews")),
          opt("Reopen last session's tabs", "Restored tabs cost nothing until you click them.", toggle("restoreSession")),
        ),
      );
    },
    browsing(body) {
      const custom = el("input", "text-in");
      custom.placeholder = "https://example.com/search?q=%s";
      custom.value = Seek.settings.customSearch || "";
      custom.addEventListener("change", () => set({ customSearch: custom.value, searchEngine: custom.value.includes("%s") ? "custom" : Seek.settings.searchEngine }));
      const makeDefault = el("button", "btn primary", "Make Seek the default");
      const defaultHelp = el("small", "", "Checking…");
      makeDefault.addEventListener("click", async () => {
        try {
          await invoke("make_default_browser");
          defaultHelp.textContent = "Windows' Default apps opened on Seek. Click \"Set default\" at the top there.";
        } catch (e) { defaultHelp.textContent = String(e); }
      });
      invoke("default_browser_status").then((on) => {
        defaultHelp.textContent = on ? "Seek is your default browser." : "Links from other apps open in another browser now.";
        if (on) makeDefault.textContent = "Open Windows settings";
      });
      const defaultRow = opt("Default browser", "", makeDefault);
      defaultRow.querySelector(".l").append(defaultHelp);
      const zoom = el("select", "text-in");
      for (const z of [67, 75, 80, 90, 100, 110, 125, 150, 175]) {
        const o = el("option", "", z + "%");
        o.value = z;
        o.selected = z === Math.round(Seek.settings.pageZoom || 100);
        zoom.append(o);
      }
      zoom.addEventListener("change", () => set({ pageZoom: Number(zoom.value) }));
      body.append(
        head("Browsing", ""),
        group("", defaultRow),
        group("",
          opt("Search engine", "", select("searchEngine", [["google", "Google"], ["duckduckgo", "DuckDuckGo"], ["bing", "Bing"], ["brave", "Brave Search"], ["startpage", "Startpage"], ["ecosia", "Ecosia"], ["kagi", "Kagi"], ["custom", "Custom"]])),
          opt("Custom search address", "%s is where your words go.", custom),
          opt("Try HTTPS first", "Addresses typed without http:// open securely.", toggle("httpsFirst")),
          opt("Page zoom", "How big every page is. Ctrl+Plus and Ctrl+Minus still change one page.", zoom),
          opt("Dark pages", "Darkens sites that have no dark look of their own.", toggle("darkPages")),
          opt("Clear history when Seek closes", "Tabs still come back; the list of visited pages doesn't.", toggle("clearHistoryOnExit")),
        ),
      );
    },
    newtab: (body) => Seek.pages.newtab(body),
    passwords: (body, arg) => Seek.pages.passwords(body, arg),
    cards: (body) => Seek.pages.cards(body),
    claude: (body) => Seek.pages.claude(body),
    music: (body) => Seek.pages.music(body),
    extensions: (body) => Seek.pages.extensions(body),
    downloads: (body) => Seek.pages.downloads(body),
    privacy(body) {
      const refresh = el("button", "btn", "Update lists now");
      refresh.addEventListener("click", async () => {
        refresh.textContent = "Updating…";
        try { const n = await invoke("refresh_filters"); refresh.textContent = `Updated (${n} lists)`; } catch (e) { refresh.textContent = "Couldn't update"; Seek.toast(String(e)); }
      });
      const clear = el("button", "btn", "Clear history");
      clear.addEventListener("click", async () => { await invoke("clear_history"); Seek.toast("History cleared"); });
      body.append(
        head("Privacy and blocking", "Nothing you do in Seek is sent anywhere. No account, no telemetry."),
        group("Ad and tracker blocker",
          opt("Block ads and trackers", `EasyList and EasyPrivacy, checked before each request is made. ${Seek.state.blocked} blocked this session.`, toggle("adblock")),
          opt("Filter lists", "Fetched once a week.", refresh),
        ),
        group("History", opt("History is kept on this PC only", "Private tabs (Ctrl+Shift+N) never write any.", clear)),
      );
    },
    async sites(body, focusHost) {
      body.append(head("Sites", "What you changed per site: camera, microphone and other permissions, hidden elements, your own CSS, and the ad blocker."));
      const all = await invoke("sites");
      const t = Seek.activeTab();
      const current = focusHost || (t ? hostOf(t.url) : "");
      if (current && !all[current]) all[current] = { hidden: [], css: "", adblockOff: false };
      const hosts = Object.keys(all).sort((a, b) => (a === current ? -1 : b === current ? 1 : a.localeCompare(b)));
      if (!hosts.length) body.append(el("p", "lead", "Nothing yet. Press Ctrl+Shift+H on a page to hide something there for good."));
      for (const host of hosts) {
        const site = all[host];
        const css = el("textarea", "text-in");
        css.placeholder = "/* Your CSS for every page of this site, like Arc's Boosts */\nbody { font-size: 18px }";
        css.value = site.css || "";
        css.addEventListener("change", () => invoke("edit_site", { host, css: css.value }));
        const off = el("button", "switch" + (!site.adblockOff ? " on" : ""));
        off.addEventListener("click", () => {
          site.adblockOff = !site.adblockOff;
          off.classList.toggle("on", !site.adblockOff);
          invoke("edit_site", { host, adblockOff: site.adblockOff });
        });
        const hidden = el("div", "list-rows");
        const drawHidden = () => {
          hidden.replaceChildren(...site.hidden.map((sel, n) => {
            const r = el("div", "lrow", `<span class="t" style="font-family:Consolas,monospace;font-size:12px">${esc(sel)}</span>`);
            const x = el("button", "ib", icon("trash", 14));
            x.title = "Show it again";
            x.addEventListener("click", () => { site.hidden.splice(n, 1); invoke("edit_site", { host, hidden: site.hidden }); drawHidden(); });
            r.append(x);
            return r;
          }));
          if (!site.hidden.length) hidden.append(el("div", "lead", "Nothing hidden here. Ctrl+Shift+H on the page."));
        };
        drawHidden();
        const cssRow = el("div", "opt");
        cssRow.style.display = "block";
        cssRow.append(el("div", "l", "<span>Your CSS</span>"), css);
        const hiddenRow = el("div", "opt");
        hiddenRow.style.display = "block";
        hiddenRow.append(el("div", "l", "<span>Hidden elements</span>"), hidden);
        // Camera, microphone...: what this site may use.
        const perms = site.permissions || {};
        const kinds = [["camera", "Camera"], ["microphone", "Microphone"], ["location", "Location"], ["notifications", "Notifications"], ["clipboard", "Read clipboard"]];
        for (const k of Object.keys(perms)) if (!kinds.some(([x]) => x === k)) kinds.push([k, k[0].toUpperCase() + k.slice(1)]);
        const permRows = kinds.map(([k, label]) => {
          const s = el("select", "text-in");
          for (const [v, t] of [["ask", "Ask"], ["allow", "Allow"], ["block", "Block"]]) {
            const o = el("option", "", t);
            o.value = v;
            o.selected = (perms[k] || "ask") === v;
            s.append(o);
          }
          s.addEventListener("change", () => invoke("permission_set", { host, kind: k, value: s.value }));
          return opt(label, "", s);
        });
        body.append(group(host, opt("Ad blocker on this site", "", off), ...permRows, hiddenRow, cssRow));
      }
    },
    async import(body) {
      body.append(head("Import", "Bring bookmarks and history from another browser on this PC. It works while that browser is open, and nothing leaves your PC."));
      const sources = await invoke("import_sources");
      if (!sources.length) { body.append(el("p", "lead", "No other browser found on this PC.")); await passwords(body); return; }
      const g = group("Found on this PC");
      const boxes = [];
      for (const s of sources) {
        const row = el("label", "check");
        const cb = el("input");
        cb.type = "checkbox";
        cb.checked = s.browser === "Chrome";
        cb.value = s.id;
        boxes.push(cb);
        row.append(cb, el("span", "", `<b>${esc(s.browser)}</b> · ${esc(s.profile)}`));
        g.append(row);
      }
      const go = el("button", "btn primary", "Import");
      const result = el("p", "lead");
      go.addEventListener("click", async () => {
        const ids = boxes.filter((b) => b.checked).map((b) => b.value);
        if (!ids.length) return;
        go.textContent = "Importing…";
        const r = await invoke("import_run", { ids });
        go.textContent = "Import";
        result.textContent = `Brought in ${r.bookmarks} bookmarks and ${r.history} history entries.` + (r.errors.length ? " Problems: " + r.errors.join("; ") : "");
      });
      body.append(g, go, result);
      await passwords(body);
    },
    keys(body) {
      const keys = [
        ["Claude beside the page", "Ctrl+J"], ["Downloads", "Ctrl+Shift+J"], ["New tab", "Ctrl+T"], ["New private tab", "Ctrl+Shift+N"], ["Address and search", "Ctrl+L"], ["Switch tab", "Ctrl+K"],
        ["Close tab", "Ctrl+W"], ["Reopen closed tab", "Ctrl+Shift+T"], ["Next / previous tab", "Ctrl+Tab / Ctrl+Shift+Tab"],
        ["Tab 1 to 8, last tab", "Ctrl+1 … Ctrl+9"], ["Space 1 to 9", "Ctrl+Shift+1 … 9"], ["Next / previous space", "Ctrl+Alt+Down / Up"],
        ["Fold the column", "Ctrl+S"], ["Tabs on the side or top", "Ctrl+Shift+S"], ["Bookmark", "Ctrl+D"], ["Duplicate tab", "Ctrl+Shift+D"],
        ["Reading mode", "Ctrl+Shift+R"], ["Hide something", "Ctrl+Shift+H"], ["Floating video", "Ctrl+Shift+P"], ["Split view", "Ctrl+Shift+/"],
        ["Mute tab", "Ctrl+Shift+M"], ["Copy address", "Ctrl+Shift+C"], ["History", "Ctrl+H"], ["Settings", "Ctrl+,"],
        ["Find on page", "Ctrl+F"], ["Zoom", "Ctrl+Plus / Ctrl+Minus / Ctrl+0"], ["Back / forward", "Alt+Left / Alt+Right"], ["Print", "Ctrl+P"],
      ];
      const g = el("div", "keys");
      for (const [what, key] of keys) g.append(el("span", "", esc(what)), el("kbd", "", esc(key)));
      body.append(head("Shortcuts", ""), g);
    },
    about: (body) => Seek.pages.about(body),
  };

  // ------------------------------------------------------------ the panel frame
  function frame(navItems, onPick) {
    Seek.closeOverlay(false);
    const ov = $("#overlay");
    ov.className = "";
    ov.hidden = false;
    Seek.overlayOpen = "panel";
    const p = el("div", "panel");
    const close = el("button", "ib close-panel", icon("close", 15));
    close.title = "Close (Esc)";
    if (Seek.windowed) {
      // Its own window: the panel is the whole window.
      close.addEventListener("click", () => invoke("close_settings_window"));
    } else {
      if (Seek.activeTab()) invoke("cover", { on: true });
      const [x, y, w, h] = Seek.area;
      Object.assign(p.style, { left: x + "px", top: y + "px", width: w + "px", height: h + "px" });
      close.addEventListener("click", () => Seek.closeOverlay(true));
    }
    const body = el("div", "body");
    if (navItems) {
      const nav = el("nav");
      nav.append(el("h2", "", "Settings"));
      for (const [key, it] of Object.entries(navItems)) {
        const b = el("button", "", `${icon(it.i, 15)}<span>${esc(it.t)}</span>`);
        b.dataset.key = key;
        b.addEventListener("click", () => onPick(key));
        nav.append(b);
      }
      p.append(nav);
    }
    p.append(body, close);
    ov.replaceChildren(p);
    return { p, body };
  }

  if (Seek.windowed) {
    // Nothing to close over a page here; opening a link leaves the window as it is.
    Seek.closeOverlay = function () {};
    document.title = "Seek Settings";
  }

  Seek.openPanel = function (name, section, arg) {
    // In the main window, Settings, History and Bookmarks open in their own window.
    if (!Seek.windowed) {
      return invoke("open_settings_window", { panel: name || "settings", section: section || null, arg: arg || null });
    }
    document.title = name === "history" ? "History - Seek" : name === "bookmarks" ? "Bookmarks - Seek" : section === "downloads" ? "Downloads - Seek" : "Seek Settings";
    if (name === "downloads") return Seek.openPanel("settings", "downloads");
    if (name === "history") return history();
    if (name === "bookmarks") return bookmarks();
    const { p, body } = frame(SECTIONS, pick);
    async function pick(key) {
      p.querySelectorAll("nav button").forEach((b) => b.classList.toggle("on", b.dataset.key === key));
      body.replaceChildren();
      body.scrollTop = 0;
      await draw[key](body, arg);
    }
    pick(section || "look");
  };

  function ago(t) {
    const d = new Date(t * 1000);
    return d.toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
  }
  function dayOf(t) {
    const d = new Date(t * 1000), today = new Date();
    const days = Math.floor((new Date(today.toDateString()) - new Date(d.toDateString())) / 864e5);
    return days === 0 ? "Today" : days === 1 ? "Yesterday" : d.toLocaleDateString([], { weekday: "long", day: "numeric", month: "long" });
  }
  function siteIcon(url) {
    return `<span class="letter">${esc((hostOf(url) || "?")[0].toUpperCase())}</span>`;
  }

  function history() {
    const { body } = frame(null);
    const search = el("input", "text-in");
    search.placeholder = "Search history";
    search.style.width = "100%";
    const list = el("div", "list-rows");
    body.append(head("History", ""), search, list);
    async function load() {
      const visits = await invoke("history", { query: search.value, limit: 400 });
      list.replaceChildren();
      let day = "";
      for (const v of visits) {
        const d = dayOf(v.last);
        if (d !== day) { list.append(el("div", "day", esc(d))); day = d; }
        const r = el("div", "lrow", `${siteIcon(v.url)}<span class="t">${esc(v.title || v.url)}</span><span class="u">${esc(hostOf(v.url))}</span><span class="when">${ago(v.last)}</span>`);
        const x = el("button", "ib", icon("trash", 14));
        x.title = "Remove from history";
        x.addEventListener("click", async (e) => { e.stopPropagation(); await invoke("remove_history", { url: v.url }); r.remove(); });
        r.append(x);
        r.addEventListener("click", () => { Seek.closeOverlay(false); invoke("open_url", { input: v.url }); });
        list.append(r);
      }
      if (!visits.length) list.append(el("p", "lead", search.value ? "Nothing found." : "No history yet."));
    }
    search.addEventListener("input", load);
    setTimeout(() => search.focus(), 0);
    load();
  }

  async function bookmarks() {
    const { body } = frame(null);
    const search = el("input", "text-in");
    search.placeholder = "Search bookmarks";
    search.style.width = "100%";
    const list = el("div", "list-rows");
    body.append(head("Bookmarks", "Ctrl+D bookmarks the page you're on. They also come up as you type in the field."), search, list);
    const all = await invoke("bookmarks");
    function draw() {
      const q = search.value.toLowerCase();
      const shown = all.filter((b) => !q || (b.title + " " + b.url + " " + b.folder).toLowerCase().includes(q));
      const byFolder = new Map();
      for (const b of shown) {
        const f = b.folder || "Bookmarks";
        if (!byFolder.has(f)) byFolder.set(f, []);
        byFolder.get(f).push(b);
      }
      list.replaceChildren();
      for (const [folder, items] of byFolder) {
        list.append(el("div", "day", esc(folder)));
        for (const b of items) {
          const r = el("div", "lrow", `${siteIcon(b.url)}<span class="t">${esc(b.title || b.url)}</span><span class="u">${esc(hostOf(b.url))}</span>`);
          const x = el("button", "ib", icon("trash", 14));
          x.title = "Remove bookmark";
          x.addEventListener("click", async (e) => { e.stopPropagation(); await invoke("remove_bookmark", { url: b.url }); all.splice(all.indexOf(b), 1); r.remove(); });
          r.append(x);
          r.addEventListener("click", () => { Seek.closeOverlay(false); invoke("open_url", { input: b.url }); });
          list.append(r);
        }
      }
      if (!shown.length) list.append(el("p", "lead", all.length ? "Nothing found." : "No bookmarks yet. Import them from Chrome in Settings › Import."));
    }
    search.addEventListener("input", draw);
    setTimeout(() => search.focus(), 0);
    draw();
  }
})();
