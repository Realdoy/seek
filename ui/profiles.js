// Profiles (profiles.rs): the little face in the column, its menu, and
// Settings › Profiles. Each profile is a Seek of its own; switching puts it
// in this window's place (swap.rs).
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc, toast, face } = Seek;
  const $ = (s) => document.querySelector(s);
  const COLORS = ["#5b6cff", "#e5484d", "#30a46c", "#f76b15", "#8e4ec6", "#0091ff", "#d6409f", "#12a594", "#978365", "#6e6e73"];
  const EMOJI = ["🦊", "🐼", "🐸", "🐧", "🐙", "🦉", "🐢", "🦄", "🐝", "🐱", "🐶", "🐻", "💼", "🎮", "📚", "🎵", "🎨", "⚽", "✈️", "🏠", "🌿", "🚀", "☕", "⭐"];
  const THEMES = [["system", SeekOS.win ? "Windows" : "System"], ["light", "Light"], ["dark", "Dark"], ["time", "By time"]];
  const LOOKS = [["plain", "Plain"], ["gradient", "Gradient"], ["dots", "Dots"], ["aurora", "Aurora"], ["sunset", "Sunset"], ["paper", "Paper"], ["image", "Your picture"]];
  const MAX_ABOUT = 80;

  Seek.profiles = { current: "main", list: [] };
  const mine = () => Seek.profiles.list.find((p) => p.id === Seek.profiles.current) || { name: "Personal", color: COLORS[0], icon: "" };
  // Favourites first; inside each group, the order you gave them.
  const inOrder = () => [...Seek.profiles.list].sort((a, b) => !!b.favorite - !!a.favorite);
  const load = async () => { Seek.profiles = await invoke("profiles"); drawFace(); return Seek.profiles; };

  function drawFace() {
    for (const b of [$("#profile"), $("#t-profile")]) {
      const k = Seek.keyFor("profiles");
      b.replaceChildren(face(mine()));
      b.title = `Profile: ${mine().name}${k ? ` (${k})` : ""}`;
    }
  }

  const switchTo = (id) => {
    const p = Seek.profiles.list.find((p) => p.id === id);
    if (p && !p.open) toast(`Opening ${p.name}…`); // the first time takes a moment
    return invoke("profile_open", { id }).catch((e) => toast(String(e), 4000));
  };
  const beside = (id) => invoke("profile_open", { id, separate: true }).catch((e) => toast(String(e), 4000));

  // Where the menu hangs from: the face in the column or the top bar; in the
  // Island the dock's (a webview of its own, so worked out: keep in step with
  // island.rs). None when no face is showing (a folded column).
  function anchor() {
    if (document.documentElement.classList.contains("island-layout")) {
      const up = Seek.settings.islandTop;
      const w = Math.max(320, Math.min(860, innerWidth - (up ? 264 : 48)));
      const right = Math.round((innerWidth - w) / 2) + w - 10, top = up ? 10 : innerHeight - 58 - 14; // clear of the whole dock
      return { left: right - 32, right, top, bottom: top + 58 };
    }
    const b = [$("#profile"), $("#t-profile")].find((b) => b.offsetParent);
    return b ? b.getBoundingClientRect() : null;
  }

  // The face, Ctrl+Shift+U and the dock all come here: open, or close again.
  async function menu() {
    if (Seek.menuOpen && $("#menu").dataset.of === "profiles") return Seek.closeMenu({ why: "toggle" });
    // Island: pressing the dock's face takes focus from here, which has just
    // closed the menu; don't open it straight back.
    const closed = Seek.menuClosed;
    if (document.documentElement.classList.contains("island-layout") && closed && closed.of === "profiles" && Date.now() - closed.at < 400) return (Seek.menuClosed = null);
    await load().catch(() => {});
    const items = inOrder().map((p) => {
      const here = p.id === Seek.profiles.current;
      return {
        label: p.name, sub: p.about, face: face(p, "mid"), on: here,
        tail: here ? `<span class="tick" title="Active">${icon("check", 14, 2.4)}</span>` : p.open ? `<i class="open-dot" title="Open"></i>` : "",
        run: () => (here ? 0 : switchTo(p.id)),
      };
    });
    Seek.openMenu([
      { custom: el("div", "menu-title", "Profiles") }, ...items, "-",
      { label: "New profile", icon: "plus", run: () => Seek.openPanel("settings", "profiles", "new") },
      { label: "Manage profiles", icon: "settings", run: () => Seek.openPanel("settings", "profiles") },
    ], innerWidth / 2 - 110, innerHeight / 3, anchor());
    $("#menu").dataset.of = "profiles";
    for (const b of [$("#profile"), $("#t-profile")]) b.setAttribute("aria-expanded", String(!!b.offsetParent));
  }
  Seek.profileMenu = menu;

  for (const id of ["#profile", "#t-profile"]) {
    $(id).setAttribute("aria-haspopup", "menu");
    $(id).setAttribute("aria-expanded", "false");
    $(id).addEventListener("click", menu);
  }
  // From the keyboard, or the Island's dock.
  listen("profile-menu", menu);
  let onChange = null; // the settings list, while it's showing
  listen("profiles", (e) => { Seek.profiles = e.payload; drawFace(); if (onChange) onChange(); });
  listen("keys", () => drawFace());
  // A picture dropped beside the editor must not open in place of Seek.
  for (const ev of ["dragover", "drop"]) addEventListener(ev, (e) => { if (e.dataTransfer && [...e.dataTransfer.types].includes("Files")) e.preventDefault(); });

  // Ctrl+K: "Switch to Work", next to every other action.
  Seek.profileActions = () => [
    ...inOrder().filter((p) => p.id !== Seek.profiles.current).map((p) => ({ t: `Switch to profile: ${p.name}`, i: "user", face: face(p, "small"), run: () => switchTo(p.id) })),
    { t: "New profile", i: "user", run: () => Seek.openPanel("settings", "profiles", "new") },
  ];

  // ------------------------------------------------------------ Settings › Profiles
  function button(text, run, cls = "btn") {
    const b = el("button", cls, esc(text));
    b.type = "button";
    b.addEventListener("click", run);
    return b;
  }

  // Deleting can't be undone, so it gets a question of its own.
  async function confirmDelete(p, done) {
    const yes = await Seek.layers.ask({
      title: `Delete “${p.name}”?`,
      text: "Its tabs, history, bookmarks, passwords, cards, extensions and logins are removed from this PC for good. This can't be undone.",
      yes: "Delete profile", danger: true, head: face(p, "huge"),
    });
    if (!yes) return;
    try { await invoke("profile_delete", { id: p.id }); toast(`${p.name} deleted`); } catch (e) { toast(String(e), 4000); }
    done();
  }

  // A little Seek window in the chosen theme, colour and wallpaper.
  function miniWindow(d, p, wallpaper) {
    const dark = SeekLook.themeDark({ ...Seek.settings, theme: d.theme });
    const m = el("div", "pf-mini" + (dark ? " dark" : ""));
    m.style.setProperty("--space", d.color);
    const side = el("div", "pm-side");
    side.append(el("i", "pm-field"), el("i", "pm-row"), el("i", "pm-row on"), el("i", "pm-row"), face(p, "tiny"));
    const page = el("div", `pm-page look-swatch look-${d.newTabLook}`);
    const art = el("i");
    if (d.newTabLook === "image" && wallpaper) art.style.background = `url("${wallpaper}") center / cover`;
    page.append(art, el("b"));
    m.append(side, page);
    return m;
  }

  // Create or edit. Nothing is kept until Save.
  async function editor(root, p, back) {
    const fresh = !p;
    const look = await invoke("profile_look", { id: fresh ? Seek.profiles.current : p.id }).catch(() => ({ theme: "system", newTabLook: "gradient", wallpaper: null }));
    if (!root.isConnected) return;
    // A new one starts with a picture and colour nobody has yet.
    const pick = (all, taken) => { const free = all.filter((v) => !taken.includes(v)); const from = free.length ? free : all; return from[Math.floor(Math.random() * from.length)]; };
    const start = p || {
      name: "", about: "", initials: "", bg: "", icon: "",
      avatar: "art:" + pick(Seek.AVATARS, Seek.profiles.list.map((o) => (o.avatar || "").slice(4))),
      color: pick(COLORS.slice(0, 8), Seek.profiles.list.map((o) => o.color)),
    };
    const d = {
      name: start.name, about: start.about || "", color: start.color, icon: start.icon || "", avatar: start.avatar || "",
      initials: start.initials || "", bg: start.bg || "", photo: null, theme: look.theme, newTabLook: look.newTabLook, wallpaper: null,
    };
    const first = { ...d }; // to tell whether anything was changed
    let saved = start.photo || null; // the photo it has now
    let wasReset = false;
    let crop = null;
    const shown = () => ({ ...d, name: d.name.trim() || "?", photo: d.photo || saved });

    const preview = el("aside", "pf-preview");
    function paint() {
      const who = shown();
      preview.replaceChildren(
        face(who, "giant"),
        el("b", "", esc(d.name.trim() || "New profile")),
        el("small", "", esc(d.about.trim())),
        miniWindow(d, who, d.wallpaper || look.wallpaper),
      );
    }

    // ---- picture
    const panes = el("div", "pf-pane");
    const tabs = el("div", "seg pf-tabs");
    let tab = d.avatar === "photo" ? "photo" : d.avatar.startsWith("art:") ? "art" : d.icon ? "emoji" : "initials";
    const file = el("input");
    file.type = "file";
    file.accept = "image/png,image/jpeg,image/webp,.png,.jpg,.jpeg,.webp";
    file.hidden = true;
    const note = el("small", "pf-note");

    async function usePhoto(f) {
      note.textContent = "";
      try {
        const next = await Seek.cropper(f, () => { if (next === crop) { d.photo = next.data(); paint(); } });
        if (crop) crop.done();
        crop = next;
        d.avatar = "photo";
        tab = "photo";
        picture();
      } catch (e) {
        note.textContent = String(e);
      }
    }
    file.addEventListener("change", () => { if (file.files[0]) usePhoto(file.files[0]); file.value = ""; });

    function choices(cls, list, on, make, choose) {
      const g = el("div", cls);
      for (const v of list) {
        const b = make(v);
        b.type = "button";
        b.classList.toggle("on", on(v));
        b.setAttribute("aria-pressed", String(on(v)));
        b.addEventListener("click", () => {
          choose(v);
          g.querySelectorAll("button").forEach((o) => { o.classList.toggle("on", o === b); o.setAttribute("aria-pressed", String(o === b)); });
          paint();
        });
        g.append(b);
      }
      return g;
    }

    function picture() {
      tabs.querySelectorAll("button").forEach((b) => b.classList.toggle("on", b.dataset.tab === tab));
      if (tab === "photo") {
        const another = button(crop || saved ? "Choose another picture…" : "Choose a picture…", () => file.click(), crop || saved ? "btn" : "btn primary");
        const hint = el("small", "pf-note", "PNG, JPG or WebP. You can also drop one here.");
        panes.replaceChildren(...(crop ? [crop.box] : []), another, hint);
      } else if (tab === "art") {
        panes.replaceChildren(choices("pf-grid art", Seek.AVATARS, (v) => d.avatar === "art:" + v,
          (v) => { const b = el("button"); b.title = v[0].toUpperCase() + v.slice(1); b.append(face({ avatar: "art:" + v, color: d.color, name: v }, "big")); return b; },
          (v) => { d.avatar = "art:" + v; }));
      } else if (tab === "emoji") {
        const any = el("input", "text-in");
        any.placeholder = SeekOS.win ? "Or type any emoji (Windows key + .)" : "Or type any emoji";
        any.value = d.icon && !EMOJI.includes(d.icon) ? d.icon : "";
        any.addEventListener("input", () => {
          const first = [...new Intl.Segmenter().segment(any.value.trim())][0];
          if (!first) return;
          d.icon = first.segment;
          d.avatar = "";
          panes.querySelectorAll(".pf-grid button").forEach((b) => b.classList.toggle("on", b.textContent === d.icon));
          paint();
        });
        panes.replaceChildren(choices("pf-grid", EMOJI, (v) => !d.avatar && d.icon === v,
          (v) => el("button", "", `<span class="emoji">${v}</span>`),
          (v) => { d.icon = v; d.avatar = ""; any.value = ""; }), any);
      } else {
        const letters = el("input", "text-in pf-letters");
        letters.maxLength = 2;
        letters.placeholder = Seek.initialsOf({ name: d.name });
        letters.value = d.initials;
        letters.setAttribute("aria-label", "Initials");
        letters.addEventListener("input", () => { d.initials = letters.value.trim(); paint(); });
        const label = el("label", "pf-field");
        label.append(el("span", "", "Letters"), letters);
        panes.replaceChildren(label, choices("pf-grid colors", ["", ...COLORS.slice(0, 8), ...Object.keys(Seek.GRADIENTS)], (v) => d.bg === v,
          (v) => { const b = el("button", "swatch" + (v ? "" : " tint")); b.title = v ? "Background" : "A soft tint of the accent colour"; if (v) b.style.setProperty("--c", Seek.faceBg(v)); return b; },
          (v) => { d.bg = v; }));
      }
    }
    for (const [key, text] of [["photo", "Photo"], ["art", "Avatars"], ["emoji", "Emoji"], ["initials", "Initials"]]) {
      const b = button(text, () => {
        tab = key;
        if (key === "photo" && (d.photo || saved)) d.avatar = "photo";
        if (key === "initials") { d.avatar = ""; d.icon = ""; }
        picture();
        paint();
      }, "");
      b.dataset.tab = key;
      tabs.append(b);
    }
    const reset = button("Reset picture", () => {
      if (crop) crop.done();
      crop = null;
      wasReset = !!start.photo;
      saved = null;
      Object.assign(d, { avatar: "", icon: "", initials: "", bg: "", photo: null });
      tab = "initials";
      picture();
      paint();
    }, "btn small ghost");

    // ---- name and description
    const name = el("input", "text-in");
    name.value = d.name;
    name.maxLength = 30;
    name.placeholder = "Work, School, Gaming…";
    const about = el("input", "text-in");
    about.value = d.about;
    about.maxLength = MAX_ABOUT;
    about.placeholder = "Optional: what it's for";
    name.addEventListener("input", () => { d.name = name.value; paint(); });
    about.addEventListener("input", () => { d.about = about.value; paint(); });
    const field = (text, input) => { const l = el("label", "pf-field"); l.append(el("span", "", text), input); return l; };

    // ---- accent, theme, wallpaper
    const custom = el("input", "pf-color");
    custom.type = "color";
    custom.value = d.color;
    custom.title = "Any colour";
    const accent = choices("pf-grid colors", COLORS, (v) => d.color === v,
      (v) => { const b = el("button", "swatch"); b.title = "Colour"; b.style.setProperty("--c", v); return b; },
      (v) => { d.color = v; custom.value = v; });
    custom.addEventListener("input", () => {
      d.color = custom.value;
      accent.querySelectorAll("button").forEach((b) => b.classList.remove("on"));
      paint();
    });
    accent.append(custom);
    const theme = el("div", "seg");
    for (const [value, text] of THEMES) {
      const b = button(text, () => { d.theme = value; theme.querySelectorAll("button").forEach((o) => o.classList.toggle("on", o === b)); paint(); }, d.theme === value ? "on" : "");
      theme.append(b);
    }
    const paper = el("input");
    paper.type = "file";
    paper.accept = "image/*";
    paper.hidden = true;
    const walls = el("div", "looks");
    const drawWalls = () => walls.replaceChildren(...LOOKS.map(([v, t]) => {
      const b = button("", () => {
        // Your picture: choose one the first time, or again when it's already chosen.
        if (v === "image" && (d.newTabLook === "image" || !(d.wallpaper || look.wallpaper))) return paper.click();
        d.newTabLook = v;
        drawWalls();
        paint();
      }, `look-swatch look-${v}${d.newTabLook === v ? " on" : ""}`);
      b.style.setProperty("--space", d.color);
      b.append(el("i"), el("span", "", t));
      return b;
    }));
    paper.addEventListener("change", async () => {
      const f = paper.files[0];
      paper.value = "";
      if (!f) return;
      try {
        d.wallpaper = await Seek.shrinkPicture(f);
        d.newTabLook = "image";
        drawWalls();
        paint();
      } catch (e) {
        toast("That file isn't a picture Seek can open.", 4000);
      }
    });

    // ---- save or not
    const error = el("small", "pf-error");
    const cancel = button("Cancel", () => leave());
    const save = button(fresh ? "Create and open" : "Save", async () => {
      if (save.disabled) return;
      save.disabled = true;
      error.textContent = "";
      const draft = { ...d, photo: d.avatar === "photo" ? d.photo : null };
      // Only what was changed: an untouched theme stays as that profile has it.
      if (!fresh && d.theme === look.theme) draft.theme = null;
      if (!fresh && d.newTabLook === look.newTabLook) draft.newTabLook = null;
      try {
        if (fresh) {
          const id = await invoke("profile_add", { draft });
          toast("Opening your new profile…");
          switchTo(id);
        } else {
          await invoke("profile_edit", { id: p.id, draft });
          toast("Profile saved");
        }
        leave();
      } catch (e) {
        error.textContent = String(e);
        save.disabled = false;
      }
    }, "btn primary");
    function leave() {
      if (crop) crop.done();
      crop = null;
      back();
    }
    name.addEventListener("keydown", (e) => { if (e.key === "Enter") save.click(); });
    about.addEventListener("keydown", (e) => { if (e.key === "Enter") save.click(); });

    const head = el("div", "pf-head");
    head.append(tabs, reset);
    const form = el("div", "pf-form");
    const { group, opt } = Seek.ui;
    const pictureBox = el("div", "pf-box");
    pictureBox.append(head, panes, note, file);
    const who = el("div", "pf-box");
    who.append(field("Name", name), field("Description", about));
    const wall = opt("Wallpaper", "Shown on the new tab screen.", walls);
    wall.classList.add("pf-wall");
    form.append(
      group("Picture", pictureBox),
      group("About", who),
      group("Look", opt("Accent colour", "", accent), opt("Theme", "", theme), wall, paper),
    );
    const foot = el("div", "pf-foot");
    foot.append(error, cancel, save);
    const box = el("div", "pf-editor guarded");
    box._unsaved = () => wasReset || Object.keys(first).some((k) => d[k] !== first[k]);
    box.append(preview, form);
    box.addEventListener("drop", (e) => { const f = e.dataTransfer && e.dataTransfer.files[0]; if (f) usePhoto(f); });

    drawWalls();
    picture();
    paint();
    root.replaceChildren(el("h3", "", fresh ? "New profile" : "Edit profile"),
      el("p", "lead", fresh ? "It starts with this one's settings and shortcuts, but none of its data." : "Nothing changes until you save."), box, foot);
    root.closest(".body")?.scrollTo(0, 0);
    if (fresh) setTimeout(() => name.focus(), 0);
  }

  // The list: reorder by dragging the handle (or Alt+Up / Down).
  function dragToSort(grip, row, list) {
    const group = () => [...list.children].filter((r) => r.dataset.fav === row.dataset.fav);
    const commit = (rows) => {
      const other = [...list.children].filter((r) => r.dataset.fav !== row.dataset.fav);
      const all = row.dataset.fav === "1" ? [...rows, ...other] : [...other, ...rows];
      list.replaceChildren(...all);
      invoke("profile_reorder", { ids: all.map((r) => r.dataset.id) }).catch((e) => { toast(String(e)); load().then(() => onChange && onChange()); });
    };
    grip.addEventListener("keydown", (e) => {
      if (!e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
      e.preventDefault();
      e.stopPropagation();
      const rows = group(), from = rows.indexOf(row), to = from + (e.key === "ArrowUp" ? -1 : 1);
      if (to < 0 || to >= rows.length) return;
      rows.splice(to, 0, ...rows.splice(from, 1));
      commit(rows);
      grip.focus();
    });
    grip.addEventListener("pointerdown", (e) => {
      if (e.button) return;
      e.preventDefault();
      grip.setPointerCapture(e.pointerId);
      const scroller = list.closest(".body");
      const rows = group(), from = rows.indexOf(row);
      const tops = rows.map((r) => r.offsetTop), height = row.offsetHeight, gap = 8;
      const startY = e.clientY + (scroller ? scroller.scrollTop : 0);
      let to = from;
      list.dataset.sorting = "1";
      row.classList.add("lifted");
      const move = (ev) => {
        if (scroller) {
          const r = scroller.getBoundingClientRect();
          if (ev.clientY < r.top + 40) scroller.scrollTop -= 10;
          else if (ev.clientY > r.bottom - 40) scroller.scrollTop += 10;
        }
        const dy = Math.max(tops[0] - tops[from], Math.min(tops[tops.length - 1] - tops[from], ev.clientY + (scroller ? scroller.scrollTop : 0) - startY));
        row.style.transform = `translateY(${dy}px)`;
        const at = tops[from] + dy;
        to = tops.reduce((best, t, i) => (Math.abs(t - at) < Math.abs(tops[best] - at) ? i : best), 0);
        rows.forEach((r, i) => {
          if (r === row) return;
          r.style.transform = i > from && i <= to ? `translateY(${-height - gap}px)` : i < from && i >= to ? `translateY(${height + gap}px)` : "";
        });
      };
      const up = (ev) => {
        grip.removeEventListener("pointermove", move);
        grip.removeEventListener("pointerup", up);
        grip.removeEventListener("pointercancel", up);
        delete list.dataset.sorting;
        row.classList.remove("lifted");
        rows.forEach((r) => (r.style.transform = ""));
        if (ev.type === "pointerup" && to !== from) {
          rows.splice(to, 0, ...rows.splice(from, 1));
          commit(rows);
        }
      };
      grip.addEventListener("pointermove", move);
      grip.addEventListener("pointerup", up);
      grip.addEventListener("pointercancel", up);
    });
  }

  Seek.pages.profiles = async function (body, arg) {
    const root = el("div", "pf-page");
    body.append(root);
    const list = el("div", "pf-list");

    function card(p) {
      const here = p.id === Seek.profiles.current;
      const row = el("div", "pf-card" + (here ? " here" : ""));
      row.dataset.id = p.id;
      row.dataset.fav = p.favorite ? "1" : "0";
      row.style.setProperty("--c", p.color);
      const grip = el("button", "ib pf-grip", "⠿");
      grip.title = "Drag to reorder (Alt+Up or Down)";
      grip.setAttribute("aria-label", `Reorder ${p.name}`);
      const text = el("div", "pf-text", `<b>${esc(p.name)}</b>${p.about ? `<span>${esc(p.about)}</span>` : ""}<small class="pf-state">${here ? "Active now" : p.away ? "Ready in the background" : p.open ? "Open in another window" : "Not open"}</small>`);
      const star = el("button", "ib pf-star" + (p.favorite ? " on" : ""), icon("star", 16));
      star.title = p.favorite ? "Remove from favourites" : "Add to favourites";
      star.setAttribute("aria-pressed", String(!!p.favorite));
      star.addEventListener("click", () => invoke("profile_favorite", { id: p.id, on: !p.favorite }).catch((e) => toast(String(e))));
      const acts = el("div", "pf-acts");
      if (!here) acts.append(button(p.open && !p.away ? "Show" : "Switch", () => switchTo(p.id), "btn small primary"));
      if (!here && (!p.open || p.away)) acts.append(button("New window", () => beside(p.id), "btn small ghost"));
      acts.append(
        button("Edit", () => edit(p), "btn small"),
        button("Duplicate", () => invoke("profile_duplicate", { id: p.id }).then(() => toast(`Copied ${p.name}'s setup, without its data`, 3000)).catch((e) => toast(String(e), 4000)), "btn small ghost"),
      );
      if (!here && p.id !== "main") {
        const del = button("Delete", () => confirmDelete(p, () => load().then(draw)), "btn small ghost pf-del");
        if (p.open && !p.away) { del.disabled = true; del.title = "Close its window first"; }
        acts.append(del);
      }
      row.append(grip, face(p, "large"), text, star, acts);
      dragToSort(grip, row, list);
      return row;
    }

    function draw() {
      if (list.dataset.sorting) return;
      list.replaceChildren(...inOrder().map(card));
    }

    const edit = (p) => { onChange = null; editor(root, p, show); };

    function show() {
      if (!root.isConnected && root.parentNode !== body) return;
      const { group, opt, head } = Seek.ui;
      onChange = () => { if (list.isConnected) draw(); };
      draw();
      root.replaceChildren(
        head("Profiles", "Each profile is like a separate Seek: its own tabs, history, bookmarks, passwords, extensions and logins. One that isn't open uses no memory."),
        list,
        group("", opt("New profile", "Its own name, picture, colour and wallpaper.", button("New profile", () => edit(null), "btn primary"))),
        el("p", "lead", `Links from other apps open in the profile you used last. Anyone who uses this ${SeekOS.win ? "Windows " : "user "}account can open every profile, so it keeps things apart, not secret.`),
      );
    }

    await load().catch(() => {});
    if (arg === "new") return edit(null);
    show();
  };

  load().catch(() => drawFace());
})();
