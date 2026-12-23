// Settings › Skins: put on, get, make and share whole looks. A skin is only
// data (src-tauri/src/skins.rs checks it); the marketplace is the skins/ folder
// of Seek's GitHub repository. Previews are drawn here from the skin itself, so
// what you see is what you get.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc } = Seek;
  const U = () => Seek.ui;
  const MARKET = "https://raw.githubusercontent.com/Realdoy/seek/main/skins/";
  const ISSUES = "https://github.com/Realdoy/seek/issues/new";
  const TAGS = ["dark", "light", "colourful", "calm", "neon", "nature", "space", "gaming", "retro", "minimal", "cute", "holiday"];
  // Things a skin can move or resize, besides colours (rules.json: "layout").
  const LAYOUT = ["layout", "columnWidth", "columnRight", "pageInset", "barHeight", "centerAddress", "islandTop", "iconTabs", "tabWidth",
    "newTabButton", "toolbarTop", "toolbarBottom", "hiddenParts", "arrange"];
  const movesThings = (skin) => LAYOUT.some((k) => k in skin.look);
  const moveToo = () => localStorage.getItem("seek.skins.layout") === "1";
  const say = (e) => Seek.toast(String(e), 5000);

  // ------------------------------------------------------------ a little Seek wearing it
  function preview(skin, picture) {
    const k = skin.look;
    const v = SeekLook.colours({ ...k, theme: k.theme || Seek.settings.theme, accentMode: "one" });
    const m = el("div", "sk-mini");
    m.setAttribute("aria-hidden", "true");
    if (k.framePattern && k.framePattern !== "none") m.classList.add("pat-" + k.framePattern);
    if (k.layout === "top") m.classList.add("flat");
    if (k.columnRight) m.classList.add("right");
    if (k.glow) m.classList.add("glows");
    if (["pill", "square", "underline"].includes(k.tabShape)) m.classList.add("t-" + k.tabShape);
    const corner = k.corners === "square" ? 1 : k.corners === "custom" ? (k.cornerRadius ?? 10) * 0.6 : 6;
    const vars = { "--space": v.accent, "--base": v.bg, "--ink": v.ink, "--chosen": v.chosen, "--tint-k": (k.tint ?? 100) / 100, "--r": corner + "px", "--glow": (k.glow || 0) / 100 };
    for (const [name, value] of Object.entries(vars)) m.style.setProperty(name, value);
    if (k.gradient) {
      m.style.backgroundImage = `linear-gradient(${Number(k.gradientAngle ?? 160)}deg, color-mix(in srgb, ${k.gradientFrom || v.accent} 34%, transparent), color-mix(in srgb, ${k.gradientTo || "#d6409f"} 34%, transparent))`;
    }
    const side = el("div", "sk-side");
    side.append(el("i", "f"), el("i", "on"), el("i"), el("i"));
    const page = el("div", "sk-page nt-" + (k.newTabLook || "gradient"));
    if (k.newTabLook === "own") page.style.background = SeekLook.ownBackground(k, v);
    if (k.newTabLook === "image" && picture) page.style.background = `url("${picture}") center / cover`;
    page.append(el("b"), el("i"));
    m.append(side, page);
    return m;
  }

  // ------------------------------------------------------------ putting on, taking off
  async function wear(id, after) {
    try {
      Seek.settings = await invoke("skin_wear", { id, layout: moveToo() });
      Seek.draw();
      after();
    } catch (e) { say(e); }
  }

  function page(body) {
    const head = U().head("Skins", "A whole new look in one click. Get one from other people, or make your own.");
    const on = el("div");
    const tabs = el("div", "seg shelf sk-tabs");
    const shelf = el("div");
    body.append(head, on, tabs, shelf);
    const st = { tab: "market", market: null, error: "", mine: [], pictures: {}, find: "", tag: "" };

    const names = [["market", "Marketplace"], ["mine", "Yours"], ["make", "Make one"]];
    function drawTabs() {
      tabs.replaceChildren(...names.map(([key, text]) => {
        const b = el("button", st.tab === key ? "on" : "", esc(text));
        b.setAttribute("aria-pressed", String(st.tab === key));
        b.addEventListener("click", async () => {
          if (!(await Seek.layers.leave(shelf))) return;
          st.tab = key;
          draw();
        });
        return b;
      }));
    }

    function drawOn() {
      const id = Seek.settings.skin;
      on.replaceChildren();
      if (!id) return;
      const skin = st.mine.find((s) => s.id === id);
      const off = el("button", "btn", "Take it off");
      off.addEventListener("click", () => wear(null, () => { draw(); Seek.toast("Your own look is back"); }));
      on.append(U().group("", U().opt(`Wearing ${skin ? skin.name : "a skin"}`, "Change anything you like in Appearance. Taking it off brings back your look from before.", off)));
    }

    // ---- one skin
    function card(skin, mine) {
      const c = el("article", "sk-card" + (Seek.settings.skin === skin.id ? " on" : ""));
      const have = mine || st.mine.some((s) => s.id === skin.id && !s.own);
      const pic = !skin.picture ? "" : mine ? st.pictures[skin.id] : `${MARKET}${skin.id}/small.jpg`;
      c.append(preview(skin, pic));
      const words = el("div", "sk-words", `<b>${esc(skin.name)}</b><small>${skin.own ? "Made by you" : skin.by ? "by " + esc(skin.by) : ""}</small>${skin.about ? `<p>${esc(skin.about)}</p>` : ""}`);
      const foot = el("div", "sk-foot");
      const go = el("button", "btn small primary", Seek.settings.skin === skin.id ? "On" : "Put on");
      go.disabled = Seek.settings.skin === skin.id;
      go.setAttribute("aria-label", `${go.textContent}: ${skin.name}`);
      go.addEventListener("click", async () => {
        go.disabled = true;
        go.textContent = "One moment…";
        try {
          if (!have) await invoke("skin_get", { id: skin.id });
          await wear(skin.id, refresh);
        } catch (e) { say(e); }
        draw();
      });
      const more = el("button", "ib", icon("more", 15));
      more.title = "More";
      more.setAttribute("aria-haspopup", "menu");
      more.addEventListener("click", () => {
        const r = more.getBoundingClientRect();
        Seek.openMenu(mine ? [
          ...(skin.own ? [{ label: "Share in the marketplace…", icon: "globe", run: () => share(skin) }] : []),
          { label: "Save as a file", icon: "download", run: () => invoke("skin_export", { id: skin.id }).then(() => Seek.toast("Saved in Downloads"), say) },
          { label: "Remove", icon: "trash", danger: true, run: () => remove(skin) },
        ] : [
          { label: "Report this skin", icon: "info", run: () => invoke("open_url", { input: `${ISSUES}?title=${encodeURIComponent("Report skin: " + skin.id)}` }) },
        ], r.right, r.bottom + 4, r);
      });
      foot.append(go);
      if (movesThings(skin)) foot.append(el("small", "sk-moves", moveToo() ? "Changes the layout" : "Has its own layout"));
      foot.append(more);
      c.append(words, foot);
      return c;
    }

    async function remove(skin) {
      const yes = await Seek.layers.ask({ title: `Remove ${skin.name}?`, text: skin.own ? "You made this one. It can't be brought back." : "You can get it again from the marketplace.", yes: "Remove", no: "Keep", danger: true });
      if (!yes) return;
      if (Seek.settings.skin === skin.id) await wear(null, () => {});
      await invoke("skin_remove", { id: skin.id });
      await refresh();
    }

    async function share(skin) {
      try {
        const s = await invoke("skin_share", { id: skin.id });
        await invoke("open_url", { input: s.url });
        Seek.toast(s.picture ? "Drop the picture from your Downloads into GitHub's form, then send it" : "Check GitHub's form and send it", 7000);
        if (!Seek.windowed) Seek.closeOverlay(true);
      } catch (e) { say(e); }
    }

    // ---- the three shelves
    function drawMarket() {
      if (st.error) {
        const again = el("button", "btn", "Try again");
        again.addEventListener("click", () => load(true));
        return shelf.replaceChildren(U().group("", U().opt("The marketplace isn't there", st.error, again)));
      }
      if (!st.market) return shelf.replaceChildren(el("p", "lead", "Opening the marketplace…"));
      const bar = el("div", "sk-bar");
      const find = el("input", "text-in");
      find.placeholder = "Search skins";
      find.type = "search";
      find.value = st.find;
      const chips = el("div", "sk-tags");
      const grid = el("div", "sk-grid");
      const fill = () => {
        const words = st.find.toLowerCase().split(/\s+/).filter(Boolean);
        const hits = st.market.filter((s) => (!st.tag || s.tags.includes(st.tag)) && words.every((w) => `${s.name} ${s.by} ${s.about} ${s.tags.join(" ")}`.toLowerCase().includes(w)));
        grid.replaceChildren(...hits.map((s) => card(s, false)));
        if (!hits.length) grid.append(el("p", "lead", "No skin like that yet. Make the first one."));
        for (const b of chips.children) { b.classList.toggle("on", b.dataset.tag === st.tag); b.setAttribute("aria-pressed", String(b.dataset.tag === st.tag)); }
      };
      find.addEventListener("input", () => { st.find = find.value; fill(); });
      for (const t of ["", ...TAGS.filter((t) => st.market.some((s) => s.tags.includes(t)))]) {
        const b = el("button", "sk-tag", esc(t ? t[0].toUpperCase() + t.slice(1) : "All"));
        b.dataset.tag = t;
        b.addEventListener("click", () => { st.tag = t; fill(); });
        chips.append(b);
      }
      bar.append(find, chips);
      shelf.replaceChildren(bar, grid, layoutSwitch());
      fill();
    }

    function layoutSwitch() {
      const b = el("button", "switch" + (moveToo() ? " on" : ""));
      b.setAttribute("role", "switch");
      b.addEventListener("click", () => {
        localStorage.setItem("seek.skins.layout", moveToo() ? "0" : "1");
        const worn = st.mine.find((s) => s.id === Seek.settings.skin);
        if (worn && movesThings(worn)) wear(worn.id, draw); else draw();
      });
      return U().group("", U().opt("Skins may change the layout", "Some skins also move tabs and buttons. Off: they only change colours and shapes.", b));
    }

    function drawMine() {
      const grid = el("div", "sk-grid");
      grid.append(...st.mine.map((s) => card(s, true)));
      const open = el("button", "btn", "Open a file");
      open.addEventListener("click", () => {
        const f = el("input");
        f.type = "file";
        f.accept = ".seekskin,.json";
        f.addEventListener("change", async () => {
          if (!f.files[0]) return;
          try {
            const s = await invoke("skin_import", { text: await f.files[0].text() });
            Seek.toast(`${s.name} is here`);
            await refresh();
          } catch (e) { say(e); }
        });
        f.click();
      });
      shelf.replaceChildren(
        ...(st.mine.length ? [grid] : [el("p", "lead", "Skins you get or make are kept here.")]),
        U().group("", U().opt("A skin someone sent you", "A .seekskin file. It can only change how Seek looks.", open)),
        layoutSwitch(),
      );
    }

    function drawMake() {
      const { opt, group } = U();
      const text = (max, hint) => { const i = el("input", "text-in"); i.maxLength = max; i.placeholder = hint; return i; };
      const name = text(32, "Neon night"), by = text(32, "Your name or nickname"), about = text(160, "One line about it");
      by.value = localStorage.getItem("seek.skins.by") || "";
      const picked = new Set();
      const chips = el("div", "sk-tags");
      for (const t of TAGS) {
        const b = el("button", "sk-tag", esc(t[0].toUpperCase() + t.slice(1)));
        b.setAttribute("aria-pressed", "false");
        b.addEventListener("click", () => {
          if (!picked.delete(t) && picked.size < 4) picked.add(t);
          b.classList.toggle("on", picked.has(t));
          b.setAttribute("aria-pressed", String(picked.has(t)));
        });
        chips.append(b);
      }
      let withLayout = false;
      const lay = el("button", "switch");
      lay.setAttribute("role", "switch");
      lay.addEventListener("click", () => { withLayout = !withLayout; lay.classList.toggle("on", withLayout); });
      const accent = () => { const s = Seek.settings, sp = Seek.currentSpace(); const c = (s.accentMode !== "one" && sp && sp.color) || s.accent; return /^#[0-9a-f]{6}$/i.test(c) ? c : "#5b6cff"; };
      const save = el("button", "btn primary", "Save skin");
      const form = el("div", "guarded");
      form._unsaved = () => !!(name.value.trim() || about.value.trim());
      save.addEventListener("click", async () => {
        try {
          const s = await invoke("skin_save", { name: name.value, by: by.value, about: about.value, tags: [...picked], accent: accent(), layout: withLayout });
          localStorage.setItem("seek.skins.by", by.value.trim());
          form._unsaved = null;
          st.tab = "mine";
          await refresh();
          Seek.toast(`${s.name} is saved. Its ⋯ menu shares it.`, 5000);
        } catch (e) { say(e); }
      });
      const change = el("button", "btn", "Open Appearance");
      change.addEventListener("click", () => Seek.openPanel("settings", "look"));
      const now = el("div", "sk-now");
      const s = Seek.settings;
      const mini = preview({ look: { ...s, accent: accent(), theme: SeekLook.themeDark(s) ? "dark" : "light" } }, "");
      now.append(mini);
      if (s.newTabLook === "image") invoke("newtab_image_get").then((d) => d && (mini.querySelector(".sk-page").style.background = `url("${d}") center / cover`));
      form.append(
        group("This is your skin: how Seek looks right now", now, opt("Change it first", "Colours, glow, patterns, glass, corners, and the new tab.", change)),
        group("About it", opt("Name", "", name), opt("Made by", "Shown to others if you share it.", by), opt("About", "", about), opt("Kind", "Up to four.", chips),
          opt("Keep the layout in it", "Where tabs and buttons are, and their sizes, as you set them in edit mode.", lay)),
        save,
      );
      shelf.replaceChildren(form);
    }

    function draw() {
      drawTabs();
      drawOn();
      ({ market: drawMarket, mine: drawMine, make: drawMake })[st.tab]();
    }
    async function refresh() {
      st.mine = (await invoke("skins_mine")) || [];
      await Promise.all(st.mine.filter((s) => s.picture && !st.pictures[s.id]).map(async (s) => { st.pictures[s.id] = await invoke("skin_picture", { id: s.id }); }));
      draw();
    }
    async function load(again) {
      st.error = "";
      st.market = null;
      if (st.tab === "market") drawMarket();
      try { st.market = (await invoke("skins_market", { again })) || []; } catch (e) { st.error = String(e); }
      if (st.tab === "market" && body.isConnected) drawMarket();
    }

    draw();
    // The search in Settings draws every page out of sight: nothing is fetched for that.
    if (!body.isConnected) return;
    return refresh().then(() => { load(false); });
  }

  Seek.skinsPage = page;
  Object.assign((Seek.pages = Seek.pages || {}), { skins: page });
})();
