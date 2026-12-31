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
    speak(row, title);
    return row;
  }
  // For screen readers: a control without words of its own gets its row's
  // name, and switches and choices say whether they're on.
  function speak(row, name) {
    const tell = () => {
      for (const c of row.querySelectorAll("button, input, select, textarea")) {
        if (!c.hasAttribute("aria-label") && !c.title && !(c.tagName === "BUTTON" && c.textContent.trim())) c.setAttribute("aria-label", name);
        if (c.classList.contains("switch")) { c.setAttribute("role", "switch"); c.setAttribute("aria-checked", String(c.classList.contains("on"))); }
        else if (c.parentElement.classList.contains("seg")) c.setAttribute("aria-pressed", String(c.classList.contains("on")));
      }
    };
    tell();
    if (row.querySelector(".switch, .seg")) new MutationObserver(tell).observe(row, { subtree: true, childList: true, attributeFilter: ["class"] });
  }
  Seek.speak = speak;
  // A picture made small enough to keep as a new-tab background.
  Seek.shrinkPicture = async function (file) {
    const img = await createImageBitmap(file);
    const scale = Math.min(1, 1600 / img.width, 1000 / img.height);
    const c = el("canvas");
    c.width = Math.round(img.width * scale);
    c.height = Math.round(img.height * scale);
    c.getContext("2d").drawImage(img, 0, 0, c.width, c.height);
    img.close();
    return c.toDataURL("image/jpeg", 0.82);
  };
  // The new-tab screen's look: built-in backgrounds, or your own picture
  // (made small first and kept in Seek's folder, so it costs little memory).
  Seek.newTabGallery = newTabGallery;
  function newTabGallery(after) {
    const looks = [["plain", "Plain"], ["gradient", "Gradient"], ["dots", "Dots"], ["aurora", "Aurora"], ["sunset", "Sunset"], ["paper", "Paper"], ["own", "Two colours"], ["image", "Your picture"]];
    const box = el("div", "looks");
    const draw = () => {
      box.replaceChildren(...looks.map(([v, t]) => {
        const b = el("button", "look-swatch look-" + v + (Seek.settings.newTabLook === v ? " on" : ""), `<i></i><span>${esc(t)}</span>`);
        b.addEventListener("click", async () => {
          if (v === "image") {
            const f = el("input");
            f.type = "file";
            f.accept = "image/*";
            f.addEventListener("change", async () => {
              const file = f.files[0];
              if (!file) return;
              await invoke("newtab_image_set", { data: await Seek.shrinkPicture(file) });
              await set({ newTabLook: "image" });
              after ? after() : draw();
            });
            f.click();
            return;
          }
          await set({ newTabLook: v });
          after ? after() : draw();
        });
        return b;
      }));
    };
    draw();
    return box;
  }

  // The layouts, as little pictures (Settings › Layout and the welcome tour).
  Seek.LAYOUTS = [
    // "pagebar" still works for anyone who picked it in 1.8.0, but isn't offered.
    ["side", "Vertical tabs"], ["sidetop", "Side + top bar"], ["arc", "Slim bar"],
    ["top", "Classic top"], ["island", "Floating"],
  ];
  Seek.layoutCards = function (after) {
    const row = el("div", "wl-cards wrap lay-cards");
    for (const [value, title] of Seek.LAYOUTS) {
      const b = el("button", "wl-card" + (Seek.settings.layout === value ? " on" : ""), `<span class="wl-art"><i class="mini lay l-${value}"><b></b><s></s></i></span><span>${esc(title)}</span>`);
      b.addEventListener("click", async () => {
        await Seek.ui.set({ layout: value });
        row.querySelectorAll(".wl-card").forEach((x) => x.classList.toggle("on", x === b));
        after && after();
      });
      row.append(b);
    }
    return row;
  };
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
    b.addEventListener("click", async () => { const s = await set({ [key]: !Seek.settings[key] }).catch((e) => Seek.toast(String(e))); if (!s) return; b.classList.toggle("on", !!s[key]); after && after(s); });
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
  // Rows few people need, folded away until asked for.
  function more(title, ...rows) {
    const d = el("details", "more");
    d.append(el("summary", "opt", `<span>${esc(title)}</span>${icon("forward", 14)}`), ...rows);
    return d;
  }
  function head(title, lead) {
    const f = document.createDocumentFragment();
    f.append(el("h3", "part-name", esc(title)));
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
        result.textContent = `Imported ${n} password${n === 1 ? "" : "s"}. Seek fills them in when you sign in. Now delete the file "${f.name}" (and empty the ${SeekOS.win ? "Recycle Bin" : "Trash"}): anyone who opens it can read your passwords.`;
      } catch (e) {
        result.textContent = String(e);
      }
      file.value = "";
      show();
      if (Seek.refreshPw) Seek.refreshPw();
      if (after) after();
    });
    clear.addEventListener("click", async () => {
      if (!(await Seek.sure("Remove every password?", "All passwords saved in Seek go. This can't be undone.", "Remove all"))) return;
      try { await invoke("passwords_clear"); result.textContent = "Removed."; } catch (e) { result.textContent = String(e); }
      show();
      if (Seek.refreshPw) Seek.refreshPw();
      if (after) after();
    });
    const steps = el("ol", "steps", `
      <li>In Chrome, open <b>chrome://password-manager/settings</b> (Edge: <b>edge://wallet/passwords</b>, Firefox: <b>about:logins</b> › ⋯ menu).</li>
      <li>Click <b>Export passwords</b> (Chrome asks for your computer's PIN or password). It saves a .csv file, usually in Downloads.</li>
      <li>Click the button below and choose that file.</li>`);
    const row = el("div", "opt");
    row.style.display = "block";
    row.append(steps);
    const actions = el("div", "opt");
    actions.append(count, el("div", "", ""));
    actions.lastChild.append(clear, pick, file);
    body.append(group("Passwords", row, actions), result);
    show();
    return show;
  }

  // Discord Rich Presence (discord.rs). What it shows only matters while it's on.
  function discordGroup() {
    const sites = opt("Name well-known sites", "YouTube, Twitch, Spotify, Chess.com, Roblox, GitHub and a few more. Any other site is only \"Browsing the web\".", toggle("discordSites", () => shown()));
    const titles = opt("Show the video or game too", "The page's title on those sites, like the name of a YouTube video.", toggle("discordTitles"));
    const shown = () => {
      sites.hidden = !Seek.settings.discordPresence;
      titles.hidden = sites.hidden || !Seek.settings.discordSites;
    };
    const g = group("Discord",
      opt("Show Seek on your Discord profile", "Anyone who can see your Discord activity sees that you use Seek. Needs the Discord app open on this PC. Never shown: private tabs, web addresses, and what AI agents do.", toggle("discordPresence", () => shown())),
      sites, titles);
    shown();
    return g;
  }

  // The building blocks, for the pages in extras.js.
  Seek.ui = { set, opt, seg, toggle, select, group, more, head, passwordsImport: passwords };

  // ------------------------------------------------------------ settings sections
  // Nine pages in the list; a page with several parts shows them as tabs at its
  // top. Everything else opens a part by its own key ("passwords", "sites").
  const PAGES = [
    { t: "General", i: "settings", parts: [["browsing", "Basics"], ["tabs", "Tabs and memory"], ["keys", "Shortcuts"], ["import", "Import"]] },
    { t: "Appearance", i: "palette", parts: [["look", "Look"], ["skins", "Skins"], ["layout", "Layout"], ["toolbar", "Toolbar"], ["tablook", "Tabs"], ["newtab", "New tab"]] },
    { t: "Privacy and sites", i: "shield", parts: [["privacy", "Privacy"], ["permissions", "Permissions"], ["sites", "Sites"]] },
    { t: "Passwords and cards", i: "key", parts: [["passwords", "Passwords"], ["cards", "Cards"]] },
    { t: "AI", i: "claude", parts: [["claude", "Chat"], ["agents", "Agents"]] },
    { t: "Music", i: "music", parts: [["music", "Music"]] },
    ...(SeekOS.win || SeekOS.mac ? [{ t: "Extensions", i: "puzzle", parts: [["extensions", "Installed"], ["extstore", "Store"]] }] : []), // not in WebKitGTK
    { t: "Profiles and sync", i: "user", parts: [["profiles", "Profiles"], ["sync", "Sync"]] },
    { t: "About Seek", i: "info", parts: [["about", "About Seek"]] },
  ];
  // Every part by its key: its page, its own name, and the way to it.
  const SECTIONS = {};
  for (const page of PAGES) for (const [key, t] of page.parts) SECTIONS[key] = { page, t, path: page.parts.length > 1 ? `${page.t} › ${t}` : page.t };
  Seek.settingPages = () => Object.entries(SECTIONS).map(([key, s]) => [key, s.path]);

  const draw = {
    look: (body) => Seek.pages.look(body),
    skins: (body) => Seek.pages.skins(body),
    layout: (body) => Seek.pages.layout(body),
    toolbar: (body) => Seek.pages.toolbar(body),
    tablook: (body) => Seek.pages.tablook(body),
    tabs(body) {
      body.append(
        head("Tabs and memory", "Tabs you aren't looking at give their memory back. Coming back to a frozen tab is instant; a sleeping tab reloads."),
        group("Memory",
          opt("Sleep", "Sooner: frozen after 30 s, asleep after 5 min. Normal: 1 and 15 min. Later: 15 min and 2 h. With many tabs open, the ones you used longest ago sleep sooner, unless you typed something in them. Tabs playing sound stay awake.",
            seg("sleepPace", [["sooner", "Sooner"], ["normal", "Normal"], ["later", "Later"], ["never", "Never"]])),
          opt("Battery saver", "On battery, tabs sleep sooner and Seek stops its animations.", toggle("batterySaver")),
          opt("Close old tabs", "Tabs you haven't opened for this long close on their own. Pins never do.",
            select("closeOldTabs", [["never", "Never"], ["12h", "After 12 hours"], ["24h", "After a day"], ["7d", "After a week"], ["30d", "After a month"]])),
        ),
        group("Opening and switching",
          opt("New tabs open", "", seg("newTabPosition", [["next", "Next to the current tab"], ["end", "At the end"]])),
          opt("Switch to new tabs opened from links", "Off: they wait in the background, next to the page you're on.", toggle("switchToLinkTabs")),
          opt("Group tabs opened from links", "A page and the links you open from it in new tabs become a tab group, named after the site. A pinned tab stays put; its links share a group.", toggle("groupLinkTabs")),
          opt("Double-click to switch tabs", "Off: one click switches.", toggle("doubleClickTabs")),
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
          defaultHelp.textContent = Seek.defaultSaid();
        } catch (e) { defaultHelp.textContent = String(e); }
      });
      invoke("default_browser_status").then((on) => {
        defaultHelp.textContent = on ? "Seek is your default browser." : "Links from other apps open in another browser now.";
        if (on) { if (SeekOS.win) makeDefault.textContent = "Open Windows settings"; else makeDefault.hidden = true; }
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
      // Its own address only matters when that engine is picked.
      const engine = select("searchEngine", [["google", "Google"], ["duckduckgo", "DuckDuckGo"], ["bing", "Bing"], ["brave", "Brave Search"], ["startpage", "Startpage"], ["ecosia", "Ecosia"], ["kagi", "Kagi"], ["custom", "Custom"]]);
      const customRow = opt("Custom search address", "%s is where your words go.", custom);
      const showCustom = () => (customRow.hidden = engine.value !== "custom");
      engine.addEventListener("change", showCustom);
      showCustom();
      const downloads = el("button", "btn", "Open downloads");
      downloads.addEventListener("click", () => Seek.openPanel("downloads"));
      // What most people look for first, also on its own page. Search leaves
      // these copies out, so each setting is found once.
      const copy = (row) => { row.dataset.copy = "1"; return row; };
      const go = (text, key) => {
        const b = el("button", "btn", esc(text));
        b.addEventListener("click", () => Seek.openPanel("settings", key));
        return b;
      };
      const layout = el("div", "opt lay-row");
      layout.append(el("div", "l", "<span>Where your tabs go</span>"), Seek.layoutCards());
      const looks = opt("New tab background", "", newTabGallery());
      looks.classList.add("lay-row");
      body.append(
        head("Basics", ""),
        group("",
          defaultRow,
          copy(opt("Bring your things over", "Bookmarks, history and passwords from Chrome, Edge, Firefox and others.", go("Import…", "import"))),
          opt("Reopen last session's tabs", "Restored tabs cost nothing until you click them.", toggle("restoreSession")),
        ),
        group("Look",
          copy(opt("Theme", "", seg("theme", [["system", SeekOS.win ? "Windows" : "System"], ["light", "Light"], ["dark", "Dark"], ["time", "By time"]]))),
          copy(layout),
          copy(looks),
          copy(opt("Text size", "In Seek itself, not on pages.", Seek.range(Seek.settings.fontSize || 13, 11, 17, 0.5, (v) => v + " px", null, (v) => set({ fontSize: v })))),
          copy(opt("More looks", "Colours, glass, skins, toolbar buttons and how tabs look.", go("Appearance", "look"))),
        ),
        group("Everyday",
          copy(opt("Block ads and trackers", "", toggle("adblock"))),
          copy(opt("Offer to save passwords", "", toggle("savePasswords"))),
          copy(opt("Put unused tabs to sleep", "Saves memory. They wake up when you click them.", seg("sleepPace", [["sooner", "Sooner"], ["normal", "Normal"], ["later", "Later"], ["never", "Never"]]))),
          copy(opt("Keyboard shortcuts", "See them all, and change any key.", go("Shortcuts", "keys"))),
        ),
        group("Searching",
          opt("Search engine", "", engine),
          customRow,
          opt("Region", "Which country searches and sites answer for. Sites see it after Seek restarts.", select("region", [
            ["auto", SeekOS.win ? "Same as Windows" : "Same as the system"], ["de-LU", "Luxembourg (Deutsch)"], ["fr-LU", "Luxembourg (Français)"], ["lb-LU", "Lëtzebuergesch"], ["en-LU", "Luxembourg (English)"],
            ["de-DE", "Deutschland"], ["fr-FR", "France"], ["fr-BE", "Belgique (Français)"], ["nl-BE", "België (Nederlands)"], ["nl-NL", "Nederland"],
            ["de-AT", "Österreich"], ["de-CH", "Schweiz (Deutsch)"], ["fr-CH", "Suisse (Français)"], ["it-IT", "Italia"], ["es-ES", "España"], ["pt-PT", "Portugal"],
            ["en-GB", "United Kingdom"], ["en-IE", "Ireland"], ["en-US", "United States"]])),
        ),
        group("Pages",
          opt("Page zoom", "How big every page is. Ctrl+Plus and Ctrl+Minus still change one page.", zoom),
          opt("Dark pages", "Darkens sites that have no dark look of their own.", toggle("darkPages")),
        ),
        group("Downloads",
          opt("Ask where to save each file", "Off: files go to your Downloads folder.", toggle("askWhereToSave")),
          opt("Your downloads", "Also on Ctrl+Shift+J.", downloads),
        ),
      );
    },
    profiles: (body, arg) => Seek.pages.profiles(body, arg),
    newtab: (body) => Seek.pages.newtab(body),
    passwords: (body, arg) => Seek.pages.passwords(body, arg),
    cards: (body) => Seek.pages.cards(body),
    claude: (body) => Seek.pages.claude(body),
    agents: (body) => Seek.pages.agents(body),
    music: (body) => Seek.pages.music(body),
    extstore: (body) => Seek.pages.extstore(body),
    extensions: (body, arg) => Seek.pages.extensions(body, arg),
    permissions: (body, arg) => Seek.pages.permissions(body, arg),
    privacy(body) {
      const link = (text, url) => {
        const b = el("button", "btn", esc(text));
        b.addEventListener("click", () => { Seek.closeOverlay(false); invoke("open_url", { input: url }); });
        return b;
      };
      const refresh = el("button", "btn", "Update lists now");
      refresh.addEventListener("click", async () => {
        refresh.textContent = "Updating…";
        try { const n = await invoke("refresh_filters"); refresh.textContent = `Updated (${n} lists)`; } catch (e) { refresh.textContent = "Couldn't update"; Seek.toast(String(e)); }
      });
      const clear = el("button", "btn", "Clear history");
      clear.addEventListener("click", async () => { await invoke("clear_history"); Seek.toast("History cleared"); });
      body.append(
        head("Privacy", "Seek has no account and sends no usage data. What does leave your computer is listed at the end of this page."),
        group("Ad and tracker blocker",
          opt("Block ads and trackers", `EasyList and EasyPrivacy, checked before each request is made. ${Seek.state.blocked} blocked this session.`, toggle("adblock")),
          opt("Filter lists", "Fetched once a week.", refresh),
        ),
        group("History",
          opt("History is kept on this PC only", "Private tabs (Ctrl+Shift+N) never write any.", clear),
          opt("Clear history when Seek closes", "Tabs still come back; the list of visited pages doesn't.", toggle("clearHistoryOnExit")),
        ),
        group("Connections", opt("Try HTTPS first", "Addresses typed without http:// open securely.", toggle("httpsFirst"))),
        discordGroup(),
        group("What leaves your computer",
          // Microsoft's licence for WebView2 asks for this notice wherever SmartScreen is on.
          ...(SeekOS.win ? [opt("Microsoft Defender SmartScreen", Seek.smartScreen, link("Microsoft's privacy statement", "https://aka.ms/privacy")),
            opt("The engine", "Pages run in Microsoft's WebView2. It sends Microsoft the data it needs to work, and reports when it crashes. More only if Windows is set to share it: Windows Settings › Privacy & security › Diagnostics & feedback.", el("span"))] : []),
          opt("Seek itself", "It looks for new versions, skins, its extension store and ad blocker lists at GitHub and easylist.to. They see your internet address, like any website.", el("span")),
          opt("What you use", "Searches go to your search engine, questions to the AI you picked, a link you check to VirusTotal, music controls to Spotify if you connect it.", link("All of it", "https://seek.lu/seek/privacy.html")),
        ),
      );
    },
    async sites(body, focusHost) {
      body.append(head("Sites", "What you changed per site: always dark, zoom, hidden elements, your own CSS, and the ad blocker."));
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
            const name = Seek.hiddenName(sel);
            const r = el("div", "lrow", `<span class="t" title="${esc(sel)}">${esc(name)}</span>`);
            const x = el("button", "ib", icon("trash", 14));
            x.title = "Show it again";
            x.addEventListener("click", () => { site.hidden.splice(n, 1); invoke("edit_site", { host, hidden: site.hidden }); drawHidden(); });
            r.append(x);
            return r;
          }));
          if (!site.hidden.length) hidden.append(el("div", "lead", "Nothing hidden here. Ctrl+Shift+H on the page."));
          else if (site.hidden.length > 1) {
            const allBtn = el("button", "btn", `Show all ${site.hidden.length} again`);
            allBtn.addEventListener("click", () => { site.hidden = []; invoke("edit_site", { host, hidden: [] }); drawHidden(); });
            hidden.append(allBtn);
          }
        };
        drawHidden();
        const cssRow = el("div", "opt");
        cssRow.style.display = "block";
        cssRow.append(el("div", "l", "<span>Your CSS</span>"), css);
        const hiddenRow = el("div", "opt");
        hiddenRow.style.display = "block";
        hiddenRow.append(el("div", "l", "<span>Hidden elements</span>"), hidden);
        const perms = el("button", "btn", "Open");
        perms.addEventListener("click", () => Seek.openPanel("settings", "permissions", host));
        const dark = el("button", "switch" + (site.dark ? " on" : ""));
        dark.addEventListener("click", () => {
          site.dark = !site.dark;
          dark.classList.toggle("on", site.dark);
          invoke("edit_site", { host, dark: site.dark });
        });
        const zoomRows = site.zoom > 0 ? [opt("Zoom", `${Math.round(site.zoom * 100)} % on this site (Ctrl+plus / minus).`, (() => {
          const b = el("button", "btn", "Reset");
          b.addEventListener("click", () => { invoke("edit_site", { host, zoom: 0 }); b.closest(".opt").remove(); });
          return b;
        })())] : [];
        body.append(group(host, opt("Ad blocker on this site", "", off), opt("Always dark", "Seek darkens this site when it has no dark look of its own.", dark), ...zoomRows, opt("Permissions", "Camera, microphone, location and more.", perms), hiddenRow, cssRow));
      }
    },
    async sync(body) {
      body.append(head("Sync", `Keep bookmarks, reading list, shortcuts and settings the same on your PCs, through a folder both can see (OneDrive${SeekOS.win ? "" : " or Dropbox"} is easiest). Nothing goes to Seek or anyone else.`));
      const st = await invoke("sync_status");
      const folder = el("input", "text-in");
      folder.placeholder = SeekOS.win ? "C:\\Users\\you\\OneDrive\\Seek" : "~/Dropbox/Seek";
      folder.value = st.folder || "";
      folder.style.minWidth = "320px";
      folder.addEventListener("change", () => invoke("set_settings", { patch: { syncFolder: folder.value.trim() } }));
      const od = await invoke("sync_onedrive");
      const useOd = el("button", "btn", "Use OneDrive");
      useOd.hidden = !od;
      useOd.addEventListener("click", async () => { folder.value = od; await invoke("set_settings", { patch: { syncFolder: od } }); status.textContent = "Folder set. Do the same on your other PC."; });
      const status = el("small", "", st.last ? `Last synced ${new Date(st.last * 1000).toLocaleString()}` : "Not synced yet.");
      if (st.error) status.textContent = st.error;
      const now = el("button", "btn primary", "Sync now");
      now.addEventListener("click", async () => {
        now.disabled = true; status.textContent = "Syncing…";
        try { status.textContent = await invoke("sync_now"); } catch (e) { status.textContent = String(e); }
        now.disabled = false;
      });
      const folderBox = el("div", "");
      folderBox.style.cssText = "display:flex;gap:8px;align-items:center;flex-wrap:wrap";
      folderBox.append(folder, useOd);
      const nowBox = el("div", "");
      nowBox.style.cssText = "display:flex;gap:10px;align-items:center";
      nowBox.append(now, status);
      const pass = el("input", "text-in");
      pass.type = "password";
      pass.placeholder = st.hasPassphrase ? "Passphrase set (type a new one to change)" : "At least 8 characters";
      const passBtn = el("button", "btn", st.hasPassphrase ? "Change" : "Set");
      const passMsg = el("small", "");
      passBtn.addEventListener("click", async () => {
        try { await invoke("sync_passphrase", { passphrase: pass.value }); passMsg.textContent = pass.value ? "Saved. Use the same passphrase on your other PC." : "Removed: passwords and cards stay on this PC."; pass.value = ""; }
        catch (e) { passMsg.textContent = String(e); }
      });
      const passBox = el("div", "");
      passBox.style.cssText = "display:flex;gap:8px;align-items:center;flex-wrap:wrap";
      passBox.append(pass, passBtn, passMsg);
      body.append(
        group("Folder", opt("Sync folder", "The same folder on every PC (OneDrive, Dropbox, a network drive). Syncs about once a minute.", folderBox), opt("Now", "", nowBox)),
        group("What syncs", opt("Bookmarks, reading list, new-tab shortcuts, look and browsing settings", "Always, once a folder is set.", el("span", "", "")),
          opt("History", "Sites you visited.", toggle("syncHistory"))),
        group("Passwords and cards", opt("Sync passphrase", "Only with a passphrase are passwords and cards synced, encrypted with it (AES-256). Without it they never leave this PC. If you forget it, nothing is lost here; just set a new one on both PCs.", passBox)),
      );
    },
    async import(body) {
      body.append(head("Import", "Bring bookmarks, history and saved passwords from another browser on this PC: Chrome, Edge, Opera, Opera GX, Brave, Vivaldi, Firefox or Safari. It works while that browser is open, and nothing leaves your PC."));
      const sources = (await invoke("import_sources")).filter((s) => !s.file);
      let count = null; // refreshes the number of saved passwords below
      const safari = () => {
        const g = group("Safari");
        const said = el("p", "lead");
        g.append(Seek.safariImport((r) => { said.textContent = importSummary(r); if (count) count(); }));
        body.append(g, said);
      };
      if (!sources.length) { if (!SeekOS.mac) body.append(el("p", "lead", "No other browser found on this PC.")); safari(); count = await passwords(body); return; }
      const g = group("Found on this PC");
      const boxes = [];
      for (const s of sources) {
        const row = el("label", "check");
        const cb = el("input");
        cb.type = "checkbox";
        // Chrome by default; with no Chrome here, whatever was found.
        cb.checked = s.browser === "Chrome" || !sources.some((x) => x.browser === "Chrome");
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
        result.textContent = importSummary(r);
      });
      body.append(g, go, result);
      safari();
      count = await passwords(body);
    },
    async keys(body) {
      let data = await invoke("keys_get");
      Seek.keys = data;
      let stop = null; // ends a recording in progress
      const wrap = el("div");
      const reset = el("button", "btn", "Reset all");
      reset.addEventListener("click", async () => {
        if (!(await Seek.sure("Reset all shortcuts?", "Every key goes back to the way Seek came.", "Reset all"))) return;
        data = await invoke("keys_reset", { id: null }); Seek.keys = data; draw(); Seek.toast("Shortcuts are back to normal");
      });
      const names = { Control: "Ctrl", Shift: "Shift", Alt: "Alt" };
      // Click a key, press the new one: Esc cancels.
      function record(row, chip, note) {
        if (stop) stop();
        const label = chip.textContent;
        chip.classList.add("rec");
        chip.textContent = "Press keys…";
        note.textContent = "Esc to cancel";
        const onKey = async (e) => {
          e.preventDefault(); e.stopImmediatePropagation();
          if (e.key === "Escape") return end(true, "esc");
          if (names[e.key] || e.key === "Meta") {
            chip.textContent = [e.ctrlKey && "Ctrl", e.altKey && "Alt", e.shiftKey && "Shift"].filter(Boolean).join("+") + "+…";
            return;
          }
          const code = e.keyCode | (((e.ctrlKey ? 1 : 0) | (e.shiftKey ? 2 : 0) | (e.altKey ? 4 : 0)) << 8);
          try {
            const r = await invoke("keys_set", { id: row.id, code });
            data = r.keys; Seek.keys = data; end(false); draw();
            if (r.takenFrom) Seek.toast(`Taken from "${r.takenFrom}"`);
          } catch (err) { note.textContent = String(err); chip.textContent = "Press keys…"; }
        };
        const onUp = (e) => { e.preventDefault(); e.stopImmediatePropagation(); };
        const layer = Seek.layers.open({ id: "record", node: () => chip, blur: true, dismiss: (why) => end(true, why) });
        function end(cancelled, why) {
          window.removeEventListener("keydown", onKey, true);
          window.removeEventListener("keyup", onUp, true);
          Seek.layers.end(layer, { node: chip, why: why === "esc" ? "outside" : why, now: true, uncover: false, hide: () => {} });
          stop = null;
          // Put the key's label back (no redraw: that would swallow the click
          // that cancelled this).
          if (cancelled) { chip.classList.remove("rec"); chip.textContent = label; note.textContent = ""; }
        }
        window.addEventListener("keydown", onKey, true);
        window.addEventListener("keyup", onUp, true);
        stop = () => end(false);
      }
      function control(row) {
        const box = el("div", "keyset");
        const note = el("small", "keynote");
        const chips = row.keys.length ? row.keys : [null];
        for (const k of chips) {
          const chip = el("button", "keychip" + (k ? "" : " off"), esc(k || "No key"));
          chip.title = "Click, then press the new keys";
          chip.addEventListener("click", () => record(row, chip, note));
          box.append(chip);
        }
        if (row.keys.length) {
          const off = el("button", "ib keyx", icon("close", 13));
          off.title = "No key for this";
          off.addEventListener("click", async () => { const r = await invoke("keys_set", { id: row.id, code: null }); data = r.keys; Seek.keys = data; draw(); });
          box.append(off);
        }
        if (row.changed) {
          const back = el("button", "ib keyx", icon("reload", 13));
          back.title = "Back to Seek's key";
          back.addEventListener("click", async () => { data = await invoke("keys_reset", { id: row.id }); Seek.keys = data; draw(); });
          box.append(back);
        }
        const cell = el("div", "keycell");
        cell.append(box, note);
        return cell;
      }
      function draw() {
        const groups = [];
        for (const r of data.rows) {
          let g = groups.find((x) => x.name === r.group);
          if (!g) groups.push((g = { name: r.group, rows: [] }));
          g.rows.push(r);
        }
        wrap.replaceChildren(
          ...groups.map((g) => group(g.name, ...g.rows.map((r) => opt(r.label, "", control(r))))),
          group("Always the same", ...data.fixed.map(([what, key]) => opt(what, "", el("span", "keychip fixed", esc(key))))),
        );
      }
      draw();
      body.append(head("Shortcuts", "Click a key to change it, then press the keys you want. Hold Ctrl or Alt with them, or use F1 to F12."), reset, wrap);
    },
    about: (body) => Seek.pages.about(body),
  };

  // What an import brought in, in one sentence.
  function importSummary(r) {
const some = (n, one, many = one + "s") => `${n} ${n === 1 ? one : many}`;
    const what = [some(r.bookmarks, "bookmark"), some(r.history, "history entry", "history entries"), some(r.passwords, "password")];
    if (r.cards) what.push(some(r.cards, "card"));
    let t = `Brought in ${what.slice(0, -1).join(", ")} and ${what[what.length - 1]}.`;
    if (r.locked) t += ` ${r.locked} passwords are locked by that browser (new Chrome and Edge do this): export them there as a file and add it under Passwords below.`;
    if (r.file) t += ` Now delete "${r.file}": anyone who opens it can read your passwords.`;
    if (r.errors.length) t += " Problems: " + r.errors.join("; ");
    return t;
  }
  Seek.importSummary = importSummary;

  // Safari's things come in the file it exports (safari.rs): on this Mac, or
  // sent over from an iPhone. Calls after(report) when it's in.
  Seek.safariImport = function (after) {
    const box = el("div", "safari-in", SeekOS.mac
      ? `<ol class="steps"><li>In Safari's menu: <b>File › Export Browsing Data to File…</b> Tick what you want and save it.</li><li>Choose that file here. That's all.</li></ol>`
      : `<ol class="steps"><li>On the Mac, in Safari: <b>File › Export Browsing Data to File…</b> On an iPhone: <b>Settings › Apps › Safari › Export</b>.</li><li>Bring the file to this PC and choose it here.</li></ol>`);
    const file = el("input");
    file.type = "file";
    file.accept = ".zip,.html,.csv,.json";
    file.hidden = true;
    const row = el("div", "wl-actions");
    const msg = el("p", "wl-msg");
    if (SeekOS.mac) {
      const open = el("button", "btn", "Open Safari");
      open.addEventListener("click", () => invoke("safari_export"));
      row.append(open);
    }
    const pick = el("button", "btn primary", "Choose the file…");
    pick.addEventListener("click", () => file.click());
    file.addEventListener("change", async () => {
      const f = file.files[0];
      if (!f) return;
      file.value = "";
      pick.disabled = true; pick.textContent = "Importing…";
      try {
        const data = await new Promise((ok, no) => {
          const reader = new FileReader();
          reader.onload = () => ok(reader.result.slice(reader.result.indexOf(",") + 1));
          reader.onerror = () => no("This file can't be read.");
          reader.readAsDataURL(f);
        });
        const r = await invoke("import_safari", { file: data });
        msg.textContent = "";
        if (Seek.refreshPw) Seek.refreshPw();
        after({ ...r, file: f.name });
      } catch (e) { msg.textContent = String(e); }
      pick.disabled = false; pick.textContent = "Choose the file…";
    });
    row.append(pick, file);
    box.append(row, msg);
    return box;
  };

  // ------------------------------------------------------------ the panel frame
  function frame(name, navItems, onPick) {
    Seek.closeOverlay(false);
    const ov = $("#overlay");
    ov.className = "";
    ov.hidden = false;
    Seek.overlayOpen = "panel";
    const p = el("div", "panel");
    p.tabIndex = -1;
    const close = el("button", "ib close-panel", icon("close", 15));
    close.title = "Close (Esc)";
    if (Seek.windowed) {
      // Its own window: the panel is the whole window.
      close.addEventListener("click", () => invoke("close_settings_window"));
    } else {
      close.addEventListener("click", () => Seek.layers.leave().then((ok) => ok && Seek.closeOverlay(true, { why: "toggle" })));
    }
    const body = el("div", "body");
    if (navItems) {
      const nav = el("nav");
      nav.append(el("h2", "", "Settings"));
      for (const it of navItems) {
        const b = el("button", "", `${icon(it.i, 15)}<span>${esc(it.t)}</span>`);
        b.dataset.key = it.parts[0][0];
        b.title = it.t;
        b.addEventListener("click", () => onPick(it.parts[0][0]));
        nav.append(b);
      }
      p.append(nav);
    }
    p.append(body, close);
    Seek.panelName = name;
    if (Seek.windowed) ov.replaceChildren(p);
    else {
      const layer = Seek.openOverlay(".panel", name === "settings" ? "#open-settings" : "");
      ov.append(p);
      Seek.placeOverlay();
      if (Seek.activeTab()) layer.cover();
      p.focus({ preventScroll: true });
    }
    return { p, body };
  }

  if (Seek.windowed) {
    // Nothing to close over a page here; opening a link leaves the window as it is.
    Seek.closeOverlay = function () {};
    document.title = "Seek Settings";
  }

  // The settings button and the shortcuts: open, or close what they opened.
  Seek.togglePanel = function (name) {
    const same = !Seek.windowed && Seek.overlayOpen === "panel" && Seek.panelName === name;
    return Seek.layers.leave().then((ok) => {
      if (!ok) return;
      if (same) Seek.closeOverlay(true, { why: "toggle" });
      else Seek.openPanel(name);
    });
  };

  Seek.openPanel = function (name, section, arg) {
    // Settings, History and Bookmarks open over the page, in the same window
    // (owner, 1.8.1: "it sucks that I always have to open Settings in a new window").
    if (Seek.windowed) document.title = name === "history" ? "History - Seek" : name === "bookmarks" ? "Bookmarks - Seek" : section === "downloads" ? "Downloads - Seek" : "Seek Settings";
    if (name === "downloads") return Seek.downloadsPage(frame(name, null).body);
    if (name === "history") return history();
    if (name === "bookmarks") return section === "reading" ? readingList() : bookmarks();
    const { p, body } = frame("settings", PAGES, (key) => pick(key));
    let current = SECTIONS[section] ? section : "browsing";
    // `arg` is for the part asked for (a site, "new"), not the ones you go to next.
    async function pick(key, arg, focus) {
      if (!(await Seek.layers.leave(body))) return;
      current = key;
      const page = SECTIONS[key].page;
      p.querySelectorAll("nav button").forEach((b) => b.classList.toggle("on", b.dataset.key === page.parts[0][0]));
      // A fresh box each time: a slow part that finishes late can't land in the next one.
      const box = el("div", "part");
      body.replaceChildren(...(page.parts.length > 1 ? [el("h3", "", esc(page.t)), partTabs(page, key, pick)] : []), box);
      box.classList.toggle("tabbed", page.parts.length > 1);
      body.scrollTop = 0;
      if (focus) body.querySelector(".parts .on")?.focus({ preventScroll: true });
      await draw[key](box, arg);
    }
    settingsSearch(p, body, pick, () => current);
    pick(current, arg);
  };

  // The parts of a page, as tabs under its name. Arrow keys move between them.
  function partTabs(page, key, pick) {
    const s = el("div", "seg parts");
    s.setAttribute("role", "tablist");
    s.setAttribute("aria-label", page.t);
    page.parts.forEach(([k, t], n) => {
      const b = el("button", k === key ? "on" : "", esc(t));
      b.dataset.part = k;
      b.setAttribute("role", "tab");
      b.setAttribute("aria-selected", String(k === key));
      b.tabIndex = k === key ? 0 : -1;
      b.addEventListener("click", () => k !== key && pick(k, undefined, true));
      b.addEventListener("keydown", (e) => {
        const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
        if (!step) return;
        e.preventDefault();
        pick(page.parts[(n + step + page.parts.length) % page.parts.length][0], undefined, true);
      });
      s.append(b);
    });
    return s;
  }

  // ---- search in Settings: one box above the sections finds any setting
  // by its name, its help text or a few extra words ("dark" finds Theme and
  // Dark pages), across every section.
  const KEYWORDS = {
    look: "appearance theme dark light colour color accent glass mica acrylic blur transparency gradient tint background text icon font size corners rounded square density compact time schedule christmas new year holiday festive lights fireworks",
    skins: "skin skins theme themes marketplace store download upload share make look opera gx mods customise neon",
    profiles: "profile profiles person people account user users work school switch guest",
    layout: "edit mode move drag resize customise column sidebar side top tabs island floating dock fold hide width right toolbar bar height address centred arc page compact minimalist vertical",
    toolbar: "edit mode move resize toolbar buttons drag arrange order hide show elements back forward reload customise",
    tablook: "tab width height shape animation hover preview close button pinned group colour active new tab favicon icons only",
    tabs: "sleep memory ram freeze suspend battery close old tabs new tab position double click switch links background",
    browsing: "browsing default browser search engine region country language luxembourg google duckduckgo bing zoom dark pages reopen restore session downloads download files save folder ask where",
    newtab: "new tab screen wallpaper picture background shortcuts tiles speed dial snow christmas fun easter eggs",
    passwords: "password passwords login logins sign in save fill autofill import csv vaultwarden bitwarden vault server master",
    cards: "card cards credit payment pay autofill",
    claude: "claude ai assistant control plugin mcp window compact small docked side panel always on top",
    music: "music spotify apple youtube pause now playing",
    extensions: "extensions add-ons addons chrome web store installed remove update pin developer mode dev unpacked load folder reload id",
    extstore: "extensions extension store add-ons addons marketplace download get ublock bitwarden dark reader sponsorblock shorts speed notes",
    privacy: "discord rich presence status activity premid microsoft smartscreen defender data sent telemetry history clear https secure privacy ad blocker ads trackers block filter lists",
    permissions: "permissions permission allow block camera microphone location notifications clipboard ai claude agents extensions reset revoke",
    sites: "sites site hidden css zoom dark",
    import: "import chrome edge brave firefox bookmarks history",
    sync: "sync onedrive dropbox other pc passphrase backup",
    keys: "shortcuts keyboard keys hotkeys keybinds key binds rebind change keys",
    about: "licence license open source legal about version update updates check welcome tour coffee donate support credits liquid glass bitboxbusiness joschy this-is-noreal website seek.lu email mail contact support help news what's new community github discord youtube instagram",
  };
  // Extra words for single rows (the section words above only find the section).
  const ROW_KEYS = {
    "Theme": "dark light mode night appearance schedule time", "Liquid Glass": "apple refraction bend bitboxbusiness joschy this-is-noreal frosted transparent blur", "Colour": "color accent", "Glass": "transparent blur mica acrylic",
    "Density": "compact small screen", "Dark pages": "night mode invert", "Search engine": "google duckduckgo bing custom address",
    "Page zoom": "size bigger smaller", "Sleep": "memory ram freeze", "Battery saver": "laptop power",
    "Block ads and trackers": "adblock ublock", "Always dark": "night",
    "Icons only": "favicon", "Current tab": "active highlight", "Hide the sidebar": "auto fold", "Hide the toolbar": "auto",
  };
  let searchIndex = null;
  async function buildIndex() {
    const out = [];
    for (const [key, sec] of Object.entries(SECTIONS)) {
      out.push({ key, title: sec.t, help: "", section: sec.path, words: `${sec.path} ${KEYWORDS[key] || ""}`, isSection: true });
      const box = el("div");
      try { await draw[key](box); } catch (e) { continue; }
      for (const row of box.querySelectorAll(".opt")) {
        const title = (row.querySelector(".l > span") || {}).textContent || "";
        if (!title.trim() || row.hidden || row.dataset.copy) continue;
        const help = (row.querySelector(".l > small") || {}).textContent || "";
        out.push({ key, title, help, section: sec.path, words: ROW_KEYS[title] || "" });
      }
    }
    return out;
  }
  function settingsSearch(p, body, pick, current) {
    const nav = p.querySelector("nav");
    if (!nav) return;
    const box = el("input", "text-in nav-search");
    box.placeholder = "Search settings";
    box.spellcheck = false;
    nav.insertBefore(box, nav.children[1]);
    const mark = (text, words) => {
      const find = words.filter((w) => w.length > 1).map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
      if (!find.length) return esc(text);
      // Every second piece is a match; each is escaped on its own.
      return text.split(new RegExp(`(${find.join("|")})`, "ig")).map((s, i) => (i % 2 ? `<mark>${esc(s)}</mark>` : esc(s))).join("");
    };
    let shown = [], sel = 0;
    async function run() {
      const q = box.value.trim().toLowerCase();
      if (!q) { pick(current()); return; }
      // Results replace the section: not over unsaved changes without asking.
      if (!(await Seek.layers.leave(body))) { box.value = ""; return; }
      if (!searchIndex) searchIndex = await buildIndex();
      const words = q.split(/\s+/);
      shown = searchIndex.filter((it) => {
        const hay = `${it.title} ${it.help} ${it.words}`.toLowerCase();
        return words.every((w) => hay.includes(w));
      });
      // Rows whose own name matches first.
      shown.sort((a, b) => (words.some((w) => b.title.toLowerCase().includes(w)) - words.some((w) => a.title.toLowerCase().includes(w))));
      sel = 0;
      p.querySelectorAll("nav button").forEach((b) => b.classList.remove("on"));
      body.replaceChildren();
      body.append(head("Search", shown.length ? `${shown.length} found for "${box.value.trim()}"` : `Nothing found for "${box.value.trim()}".`));
      const bySec = new Map();
      for (const it of shown) { if (!bySec.has(it.section)) bySec.set(it.section, []); bySec.get(it.section).push(it); }
      let n = 0;
      for (const [sec, items] of bySec) {
        const g = el("div", "group search-group");
        g.append(el("h4", "", esc(sec)));
        for (const it of items) {
          const r = el("button", "opt search-hit" + (n === sel ? " sel" : ""), `<div class="l"><span>${mark(it.isSection ? `Open ${it.title}` : it.title, words)}</span>${it.help ? `<small>${mark(it.help, words)}</small>` : ""}</div>${icon("forward", 14)}`);
          r.dataset.n = n++;
          r.addEventListener("click", () => go(it));
          g.append(r);
        }
        body.append(g);
      }
    }
    async function go(it) {
      box.value = "";
      await pick(it.key);
      if (it.isSection) return;
      const row = [...body.querySelectorAll(".opt")].find((r) => ((r.querySelector(".l > span") || {}).textContent || "") === it.title);
      if (row) {
        const fold = row.closest("details");
        if (fold) fold.open = true;
        row.scrollIntoView({ block: "center" });
        row.classList.add("flash");
        setTimeout(() => row.classList.remove("flash"), 1600);
      }
    }
    let t = 0;
    box.addEventListener("input", () => { clearTimeout(t); t = setTimeout(run, 80); });
    box.addEventListener("keydown", (e) => {
      const hits = body.querySelectorAll(".search-hit");
      if (e.key === "Escape") {
        if (box.value) { e.preventDefault(); e.stopPropagation(); box.value = ""; pick(current()); }
      } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
        if (!hits.length) return;
        e.preventDefault();
        sel = Math.max(0, Math.min(hits.length - 1, sel + (e.key === "ArrowDown" ? 1 : -1)));
        hits.forEach((h, i) => h.classList.toggle("sel", i === sel));
        hits[sel].scrollIntoView({ block: "nearest" });
      } else if (e.key === "Enter" && shown[sel]) { e.preventDefault(); go(shown[sel]); }
    });
  }
  // Ctrl+F, or just start typing anywhere that isn't a field, searches. One
  // listener for good: one per opened panel kept every old panel in memory.
  document.addEventListener("keydown", (e) => {
    const box = $("#overlay .nav-search");
    if (!box) return;
    const typing = e.target.closest && e.target.closest("input, textarea, select, [contenteditable]");
    if (e.ctrlKey && e.key.toLowerCase() === "f") { e.preventDefault(); box.focus(); box.select(); return; }
    if (!typing && !e.ctrlKey && !e.altKey && !e.metaKey && e.key.length === 1 && e.key !== " ") box.focus();
  });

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
    const { body } = frame("history", null);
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

  // Bookmarks and the reading list sit side by side: a switch at the top.
  function shelfSwitch(body, on) {
    const s = el("div", "seg shelf");
    for (const [key, label] of [["bookmarks", "Bookmarks"], ["reading", "Reading list"]]) {
      const b = el("button", key === on ? "on" : "", label);
      b.addEventListener("click", () => key !== on && Seek.openPanel("bookmarks", key === "reading" ? "reading" : undefined));
      s.append(b);
    }
    body.append(s);
  }

  async function readingList() {
    const { body } = frame("bookmarks", null);
    document.title = "Reading list - Seek";
    shelfSwitch(body, "reading");
    const list = el("div", "list-rows");
    body.append(head("Reading list", "Pages you saved for later (Ctrl+Shift+L, or right-click a tab). Opening one marks it read."), list);
    async function draw() {
      const all = await invoke("readlist");
      list.replaceChildren();
      for (const [title, items] of [["To read", all.filter((i) => !i.read)], ["Read", all.filter((i) => i.read)]]) {
        if (!items.length) continue;
        list.append(el("div", "day", title));
        for (const it of items) {
          const r = el("div", "lrow" + (it.read ? " read" : ""), `${siteIcon(it.url)}<span class="t">${esc(it.title || it.url)}</span><span class="u">${esc(hostOf(it.url))}</span>`);
          const mark = el("button", "ib", icon(it.read ? "reload" : "check", 14));
          mark.title = it.read ? "Mark as unread" : "Mark as read";
          mark.addEventListener("click", async (e) => { e.stopPropagation(); await invoke("readlist_mark", { url: it.url, read: !it.read }); draw(); });
          const x = el("button", "ib", icon("trash", 14));
          x.title = "Remove";
          x.addEventListener("click", async (e) => { e.stopPropagation(); await invoke("readlist_remove", { url: it.url }); draw(); });
          r.append(mark, x);
          r.addEventListener("click", async () => { await invoke("readlist_mark", { url: it.url, read: true }); invoke("open_url", { input: it.url }); draw(); });
          list.append(r);
        }
      }
      if (!all.length) list.append(el("p", "lead", "Nothing saved yet. On any page press Ctrl+Shift+L to save it for later."));
    }
    draw();
  }

  async function bookmarks() {
    const { body } = frame("bookmarks", null);
    shelfSwitch(body, "bookmarks");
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
