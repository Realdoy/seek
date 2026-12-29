// Settings › Appearance, Layout, Toolbar and Tab looks. look.js and
// toolbar.js turn what's chosen here into what you see.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc } = Seek;
  const U = () => Seek.ui;
  const S = () => Seek.settings;
  const ACCENTS = ["#5b6cff", "#e5484d", "#30a46c", "#f76b15", "#8e4ec6", "#0091ff", "#d6409f", "#978365", "#12a594", "#6e6e73"];
  const FONTS = ["Segoe UI", "Bahnschrift", "Calibri", "Cambria", "Candara", "Consolas", "Constantia", "Corbel", "Verdana", "Tahoma",
    "Trebuchet MS", "Arial", "Century Gothic", "Franklin Gothic Medium", "Georgia", "Lucida Sans Unicode", "Comic Sans MS"];

  // Draws a page again (a choice can add or remove rows), keeping your place.
  function redraw(page, body) {
    const scroller = body.closest(".body") || body, at = scroller.scrollTop;
    const open = [...body.querySelectorAll("details[open] > summary")].map((s) => s.textContent);
    body.replaceChildren();
    page(body);
    for (const s of body.querySelectorAll("details > summary")) if (open.includes(s.textContent)) s.parentNode.open = true;
    scroller.scrollTop = at;
  }
  // The look while a slider or colour is being moved, before it's saved.
  const preview = (patch) => { SeekLook.apply({ ...S(), ...patch }, Seek.currentSpace()); SeekGlass.apply({ ...S(), ...patch }); };

  function startOver(reset) {
    const b = el("button", "btn", "Reset");
    b.addEventListener("click", reset);
    return U().group("", U().opt("Start over", "Put this page back to how Seek came.", b));
  }
  function seg(value, choices, pick) {
    const s = el("div", "seg");
    for (const [v, text] of choices) {
      const b = el("button", value === v ? "on" : "", esc(text));
      b.addEventListener("click", () => pick(v));
      s.append(b);
    }
    return s;
  }
  function range(value, min, max, step, show, onMove, onDone) {
    const box = el("div", "cz-range");
    const input = el("input");
    input.type = "range";
    Object.assign(input, { min, max, step });
    input.value = value;
    const out = el("output", "", esc(show(Number(value))));
    let moving = false;
    const done = () => { moving = false; onDone(Number(input.value)); };
    input.addEventListener("input", () => { moving = true; out.textContent = show(Number(input.value)); onMove && onMove(Number(input.value)); });
    input.addEventListener("change", done);
    // Let go right where it started: no "change" comes then.
    for (const e of ["pointerup", "pointercancel", "blur"]) input.addEventListener(e, () => setTimeout(() => moving && done()));
    box.append(input, out);
    return box;
  }
  Seek.range = range;
  // A range that shows its change at once and saves when you let go.
  const slider = (key, min, max, step, show) =>
    range(S()[key], min, max, step, show, (v) => preview({ [key]: v }), (v) => U().set({ [key]: v }));
  // A colour of your own; "Seek's" puts Seek's colour back.
  function colour(key, fallback, after) {
    const box = el("div", "cz-row");
    const input = el("input", "cz-color");
    input.type = "color";
    input.value = S()[key] || fallback;
    input.addEventListener("input", () => preview({ [key]: input.value }));
    input.addEventListener("change", () => U().set({ [key]: input.value }).then(after));
    if (S()[key]) {
      const back = el("button", "btn small ghost", "Seek's");
      back.addEventListener("click", () => U().set({ [key]: "" }).then(after));
      box.append(back);
    }
    box.append(input);
    return box;
  }

  Seek.colour = colour;

  // ------------------------------------------------------------ Appearance
  const APPEARANCE = {
    theme: "light", holiday: "auto", holidayColors: true, darkFrom: "19:00", lightFrom: "07:00", accentMode: "space", accent: "#5b6cff",
    bgLight: "", bgDark: "", fgLight: "", fgDark: "", iconColor: "", gradient: false, gradientFrom: "", gradientTo: "",
    gradientAngle: 160, tint: 100, liquidGlass: SeekOS.win, liquidStyle: "balanced", liquidShade: "bright", liquidBend: 80, glass: false, glassStyle: "acrylic", seeThrough: 55, blur: 0, corners: "rounded",
    cornerRadius: 10, density: "comfortable", font: "system", fontName: "", fontSize: 13,
    glow: 0, framePattern: "none", ntFrom: "", ntTo: "", skin: "",
  };

  function look(body) {
    const { set, opt, group, toggle, more } = U();
    const again = () => redraw(look, body);
    const choose = (patch) => set(patch).then(again);
    const space = Seek.currentSpace();
    const one = S().accentMode === "one";

    const time = (key) => {
      const i = el("input", "text-in cz-time");
      i.type = "time";
      i.value = S()[key];
      i.addEventListener("change", () => i.value && set({ [key]: i.value }));
      return i;
    };
    const themeRows = [opt("Theme", "Pages follow it when they have a dark look of their own.",
      seg(S().theme, [["system", SeekOS.win ? "Windows" : "System"], ["light", "Light"], ["dark", "Dark"], ["time", "By time"]], (v) => choose({ theme: v })))];
    if (S().theme === "time") themeRows.push(opt("Dark from", "", time("darkFrom")), opt("Light again from", "", time("lightFrom")));

    const holiday = S().holiday || "auto";
    const now = SeekHoliday.season(), festive = el("button", "switch" + (holiday === "off" ? "" : " on"));
    festive.setAttribute("role", "switch");
    festive.addEventListener("click", () => choose({ holiday: holiday === "off" ? "auto" : "off" }));
    const holidayRows = [opt("Christmas and New Year look", "Christmas from 1 to 26 December, then New Year until 3 January. Your own look comes back after.", festive)];
    if (holiday !== "off") holidayRows.push(opt("Which one", "", seg(holiday, [["auto", "By date"], ["christmas", "Christmas"], ["newyear", "New Year"]], (v) => choose({ holiday: v }))));
    if (holiday !== "off") holidayRows.push(opt("Holiday colours", S().skin ? "Your skin keeps its own colours." : "Red and green, or midnight and gold, instead of your accent colour.", toggle("holidayColors", again)));

    const holidays = group("Holidays", ...holidayRows);

    // One accent for everything, or a colour for each space.
    const accents = el("div", "swatches");
    const current = one ? S().accent : (space && space.color) || S().accent;
    const pick = (c) => (one ? set({ accent: c }) : invoke("edit_space", { id: space.id, color: c }));
    for (const c of ACCENTS) {
      const b = el("button", "swatch" + (current === c ? " on" : ""));
      b.style.setProperty("--c", c);
      b.title = c;
      b.addEventListener("click", () => {
        pick(c);
        accents.querySelectorAll(".swatch").forEach((x) => x.classList.toggle("on", x === b));
      });
      accents.append(b);
    }
    const any = el("input", "cz-color");
    any.type = "color";
    any.value = /^#[0-9a-f]{6}$/i.test(current) ? current : "#5b6cff";
    any.title = "Any colour";
    any.addEventListener("change", () => pick(any.value));
    accents.append(any);

    // Your own background and text colours, one pair per theme.
    const readable = (dark) => {
      const bg = (dark ? S().bgDark : S().bgLight) || (dark ? "#161618" : "#f4f4f6");
      const own = dark ? S().fgDark : S().fgLight;
      const ink = own || (SeekLook.luminance(bg) < 0.2 ? "#f2f2f4" : "#1c1c1e");
      return SeekLook.contrast(bg, ink) >= 4.5;
    };
    const paint = (label, key, fallback, dark) => {
      const row = opt(label, "", colour(key, fallback, again));
      if (S()[key] && !readable(dark)) row.querySelector(".l").append(el("small", "cz-warn", "Hard to read with these two colours."));
      return row;
    };

    const tintRows = [
      opt("Gradient", "Two colours washed across Seek's frame.", toggle("gradient", again)),
    ];
    if (S().gradient) {
      tintRows.push(
        opt("Gradient, first colour", "", colour("gradientFrom", current.length === 7 ? current : "#5b6cff", again)),
        opt("Gradient, second colour", "", colour("gradientTo", "#d6409f", again)),
        opt("Gradient angle", "", slider("gradientAngle", 0, 360, 5, (v) => v + "°")),
      );
    }

    const glassRows = !SeekOS.win ? [] : [opt("Glass", "See-through frame (Windows 11). Uses a little more GPU.", toggle("glass", again))];
    if (S().glass && SeekOS.win) {
      glassRows.push(
        opt("Glass style", "Frosted shows what's behind the window, blurred; Subtle is Windows' calm Mica tint.", seg(S().glassStyle, [["acrylic", "Frosted"], ["mica", "Subtle"]], (v) => choose({ glassStyle: v }))),
        opt("See-through amount", "Windows decides how strong the blur is; this is how much of it shows.", slider("seeThrough", 0, 100, 5, (v) => v + " %")),
      );
    }
    const credit = opt("Liquid Glass", SeekOS.win ? "Menus, search, tabs and the new tab look and move like real glass. Uses a little GPU while one is open." : "See-through menus, search and new tab. The full effect needs Windows.", toggle("liquidGlass", again));
    const by = el("button", "cz-by", "Made with Liquid Glass by This-is-NOREAL");
    by.addEventListener("click", () => invoke("open_url", { input: SeekGlass.BY }));
    credit.querySelector(".l").append(by);
    const liquid = [credit];
    if (S().liquidGlass) {
      const sample = el("div", "glass-sample", `<div class="glass-try"><b>Liquid Glass</b><small>This is how menus and search will look.</small></div>`);
      SeekGlass.put(sample.firstChild);
      liquid.push(sample,
        opt("Glass look", "How much of the page shows through.", seg(S().liquidStyle || "balanced", [["clear", "Clear"], ["balanced", "Balanced"], ["frosted", "Frosted"]], (v) => choose({ liquidStyle: v }))),
        opt("Glass shade", "Bright stands out on dark pages. Deep is darker and calmer.", seg(S().liquidShade || "bright", [["bright", "Bright"], ["deep", "Deep"]], (v) => choose({ liquidShade: v }))));
      if (SeekOS.win) liquid.push(opt("Bend", "How strongly the edge bends what's behind it.", slider("liquidBend", 0, 100, 5, (v) => (v ? v + " %" : "Flat"))));
    }
    glassRows.unshift(...liquid);
    if (!S().liquidGlass) glassRows.push(opt("Blur behind menus and search", "Frosted menus. Uses a little GPU while one is open.", slider("blur", 0, 30, 2, (v) => (v ? v + " px" : "Off"))));

    const shape = [opt("Corners", "", seg(S().corners, [["rounded", "Rounded"], ["square", "Square"], ["custom", "My own"]], (v) => choose({ corners: v })))];
    if (S().corners === "custom") shape.push(opt("Corner radius", "", slider("cornerRadius", 0, 18, 1, (v) => v + " px")));
    shape.push(
      opt("Density", "How much room everything gets.", seg(S().density, [["compact", "Compact"], ["comfortable", "Comfortable"], ["roomy", "Roomy"]], (v) => choose({ density: v }))),
      opt("Font", "", seg(S().font, [["system", "Segoe"], ["serif", "Serif"], ["mono", "Mono"], ["custom", "My own"]], (v) => choose({ font: v }))),
    );
    if (S().font === "custom") {
      const name = el("input", "text-in");
      name.value = S().fontName;
      name.placeholder = "A font installed on this PC";
      name.setAttribute("list", "cz-fonts");
      const list = el("datalist");
      list.id = "cz-fonts";
      list.append(...FONTS.map((f) => Object.assign(el("option"), { value: f })));
      name.addEventListener("change", () => set({ fontName: name.value }));
      const box = el("div");
      box.append(name, list);
      shape.push(opt("Font name", "Pick one or type its name.", box));
    }
    shape.push(opt("Text size", "", slider("fontSize", 11, 17, 0.5, (v) => v + " px")));

    body.append(
      U().head("Appearance", "Colours, shapes and text."),
      ...(now ? [holidays] : []), // in season it comes first
      group("Theme", ...themeRows),
      ...(now ? [] : [holidays]),
      group("Colour",
        opt("Accent colour for", "", seg(S().accentMode, [["space", "Each space"], ["one", "Everything"]], (v) => choose({ accentMode: v }))),
        opt("Colour", one ? "Used in every space." : `The colour of this space (${space ? space.name : ""}).`, accents),
        opt("Tint strength", "How much of the accent colours Seek's frame.", slider("tint", 0, 400, 10, (v) => v + " %")),
        opt("Glow", "A neon edge around the page and the current tab.", slider("glow", 0, 100, 5, (v) => (v ? v + " %" : "Off"))),
        opt("Pattern", "Drawn on Seek's frame in the accent colour.", seg(S().framePattern || "none",
          [["none", "None"], ["dots", "Dots"], ["grid", "Grid"], ["lines", "Lines"], ["stars", "Stars"], ["waves", "Waves"]], (v) => choose({ framePattern: v }))),
        more("More colours",
          paint("Background, light theme", "bgLight", "#f4f4f6", false),
          paint("Text, light theme", "fgLight", "#1c1c1e", false),
          paint("Background, dark theme", "bgDark", "#161618", true),
          paint("Text, dark theme", "fgDark", "#f2f2f4", true),
          opt("Icon colour", "The buttons in the column and the bars.", colour("iconColor", "#6e6e73", again)),
          ...tintRows,
        ),
      ),
      group("Glass", ...glassRows),
      group("Shape and text", ...shape),
      startOver(() => choose(APPEARANCE)),
    );
  }

  // ------------------------------------------------------------ Layout
  const LAYOUT = {
    layout: "side", columnRight: false, columnWidth: 260, folded: false, pageInset: true, minimalist: false,
    barAutohide: false, barHeight: 46, centerAddress: false, islandTop: false, islandAutohide: true,
  };

  // The way into edit mode (edit.js), on the pages about where things are.
  function editRow() {
    const b = el("button", "btn primary", "Edit mode");
    b.addEventListener("click", () => Seek.edit.start());
    return U().group("", U().opt("Move and resize everything", "Drag each part of Seek where you want it and pull its corners.", b));
  }

  function layout(body) {
    const { set, opt, group, toggle } = U();
    const again = () => redraw(layout, body);
    const choose = (patch) => set(patch).then(again);
    const l = S().layout;
    const column = !["top", "island"].includes(l);
    const bar = ["top", "sidetop", "pagebar", "arc"].includes(l);
    const compact = el("button", "switch" + (S().density === "compact" ? " on" : ""));
    compact.setAttribute("role", "switch");
    compact.addEventListener("click", () => choose({ density: S().density === "compact" ? "comfortable" : "compact" }));

    body.append(
      U().head("Layout", "Where the tabs go. Ctrl+Shift+S switches between the side and the top."),
      Seek.layoutCards(again),
      ...(Seek.windowed ? [] : [editRow()]),
      group("",
        opt("Compact", "Smaller rows and buttons, for small screens.", compact),
        opt("Minimalist", "Only tabs, the address and Settings. Turn it off and everything comes back.", toggle("minimalist")),
        opt("Page as a card", "A small margin and rounded frame around the page.", toggle("pageInset")),
      ),
    );
    if (column) {
      body.append(group("Sidebar",
        opt("Sidebar side", "", seg(S().columnRight, [[false, "Left"], [true, "Right"]], (v) => choose({ columnRight: v }))),
        opt("Sidebar width", "", range(S().columnWidth, 180, 420, 10, (v) => v + " px", null, (v) => set({ columnWidth: v }))),
        opt("Hide the sidebar", "Ctrl+S. Point at the window's edge to bring it back for a moment.", toggle("folded")),
      ));
    }
    if (bar) {
      body.append(group("Toolbar",
        opt("Hide the toolbar", "Point at the top edge to bring it back.", toggle("barAutohide")),
        opt("Toolbar height", "", range(S().barHeight, 40, 64, 2, (v) => v + " px", null, (v) => set({ barHeight: v }))),
        opt("Address in the middle", "", toggle("centerAddress")),
      ));
    } else if (l === "side") {
      body.append(group("Address", opt("Address in the middle", "", toggle("centerAddress"))));
    }
    if (l === "island") {
      body.append(group("Floating toolbar",
        opt("Position", "", seg(S().islandTop, [[true, "Top"], [false, "Bottom"]], (v) => choose({ islandTop: v }))),
        opt("Hide it when not used", "Point at that edge to bring it back.", toggle("islandAutohide")),
      ));
    }
    body.append(startOver(() => choose(LAYOUT)));
  }

  // ------------------------------------------------------------ Toolbar
  const TOOLBAR = { toolbarTop: [], toolbarBottom: [], hiddenParts: [], showControls: true, arrange: {} };

  function toolbar(body) {
    const { set, opt, group, toggle } = U();
    const again = () => redraw(toolbar, body);
    const choose = (patch) => set(patch).then(again);
    body.append(U().head("Toolbar", "Drag the buttons where you want them. Or select one and use the arrow keys."));
    if (!Seek.windowed) body.append(editRow());
    // Arranged by hand in edit mode: that decides where the buttons are.
    const byHand = !!SeekArrange.clean(S().arrange, S().layout, S());

    if (byHand) {
      const back = el("button", "btn", "Use Seek's");
      back.addEventListener("click", () => { const arrange = { ...S().arrange }; delete arrange[S().layout]; choose({ arrange }); });
      body.append(group("Buttons", opt("You arranged this layout in edit mode", "Seek's own arrangement brings the list of buttons back here.", back)));
    } else if (S().layout === "island") {
      body.append(group("Buttons", opt("Floating toolbar", "Its buttons have a fixed order. Pick another layout to arrange them.", el("span"))));
    } else {
      const top = S().layout === "top";
      const arr = SeekToolbar.arrangement(S());
      const zones = [["top", top ? "Left of the bar" : "Top"], ["bottom", top ? "Right of the bar" : "Bottom"], ["hidden", "Hidden"]];
      const box = el("div", "cz-zones");
      // Puts `name` into `zone`, before the button `before` (or at the end).
      const move = (name, zone, before) => {
        const next = { top: arr.top.filter((n) => n !== name), bottom: arr.bottom.filter((n) => n !== name), hidden: arr.hidden.filter((n) => n !== name) };
        const at = before ? next[zone].indexOf(before) : -1;
        next[zone].splice(at < 0 ? next[zone].length : at, 0, name);
        return set({ toolbarTop: next.top, toolbarBottom: next.bottom }).then(() => {
          again();
          body.querySelector(`.cz-chip[data-name="${name}"]`)?.focus();
        });
      };
      for (const [zone, label] of zones) {
        const wrap = el("div", "cz-zone", `<b>${esc(label)}</b>`);
        const drop = el("div", "cz-drop");
        drop.dataset.zone = zone;
        for (const name of arr[zone]) {
          const [, , text, ic] = SeekToolbar.ITEMS.find((i) => i[0] === name);
          const chip = el("button", "cz-chip", `${icon(ic, 14)}<span>${esc(text)}</span>`);
          chip.dataset.name = name;
          chip.addEventListener("keydown", (e) => {
            const list = arr[zone], i = list.indexOf(name), z = zones.findIndex((x) => x[0] === zone);
            let go = null;
            if (e.key === "ArrowLeft" && i > 0) go = [zone, list[i - 1]];
            else if (e.key === "ArrowRight" && i < list.length - 1) go = [zone, list[i + 2]];
            else if (e.key === "ArrowUp" && z > 0) go = [zones[z - 1][0]];
            else if (e.key === "ArrowDown" && z < zones.length - 1) go = [zones[z + 1][0]];
            if (!go) return;
            e.preventDefault();
            move(name, go[0], go[1]);
          });
          // Pointer events, not HTML drag and drop (which needs Tauri's drop catcher off).
          chip.addEventListener("pointerdown", (e) => {
            if (e.button !== 0) return;
            chip.setPointerCapture(e.pointerId);
            chip.classList.add("lifted");
            let target = null;
            const over = (ev) => {
              const under = document.elementFromPoint(ev.clientX, ev.clientY);
              const to = under && under.closest(".cz-drop");
              box.querySelectorAll(".cz-drop").forEach((d) => d.classList.toggle("over", d === to));
              const other = under && under.closest(".cz-chip");
              let before = other && other !== chip ? other.dataset.name : null;
              // Past a button's middle: after it.
              if (before) {
                const r = other.getBoundingClientRect();
                if (ev.clientX > r.left + r.width / 2) before = other.nextElementSibling?.dataset.name || null;
              }
              target = to ? [to.dataset.zone, before === name ? null : before] : null;
            };
            const done = (ev) => {
              chip.removeEventListener("pointermove", over);
              chip.removeEventListener("pointerup", done);
              chip.removeEventListener("pointercancel", done);
              chip.classList.remove("lifted");
              box.querySelectorAll(".cz-drop").forEach((d) => d.classList.remove("over"));
              if (ev.type === "pointerup" && target && Math.hypot(ev.clientX - e.clientX, ev.clientY - e.clientY) > 5) move(name, ...target);
            };
            chip.addEventListener("pointermove", over);
            chip.addEventListener("pointerup", done);
            chip.addEventListener("pointercancel", done);
          });
          drop.append(chip);
        }
        wrap.append(drop);
        box.append(wrap);
      }
      body.append(group("Buttons", box));
    }

    const gone = new Set(S().hiddenParts || []);
    const part = ([key, text]) => {
      const b = el("button", "switch" + (gone.has(key) ? "" : " on"));
      b.setAttribute("role", "switch");
      b.addEventListener("click", () => {
        gone.has(key) ? gone.delete(key) : gone.add(key);
        b.classList.toggle("on", !gone.has(key));
        set({ hiddenParts: [...gone] });
      });
      return opt(text, "", b);
    };
    body.append(group("Show",
      ...(S().layout === "side" && !byHand ? [opt("Back, forward and reload buttons", "", toggle("showControls"))] : []),
      ...SeekLook.PARTS.map(part),
    ), startOver(() => choose(TOOLBAR)));
  }

  // ------------------------------------------------------------ Tab looks
  const TABS = {
    tabWidth: 220, tabHeight: 0, tabShape: "rounded", tabAnimations: true, tabPreviews: true, previewDelay: 400,
    previewPicture: true, closeButton: "", showCloseButtons: true, pinStyle: "tiles", activeStyle: "card",
    iconTabs: false, newTabButton: "default", groupStyle: "dot",
  };

  function tablook(body) {
    const { set, opt, group, toggle } = U();
    const again = () => redraw(tablook, body);
    const choose = (patch) => set(patch).then(again);
    const top = S().layout === "top";
    const pick = (key, choices) => seg(S()[key], choices, (v) => choose({ [key]: v }));

    const height = el("div", "cz-row");
    if (S().tabHeight) {
      const auto = el("button", "btn small ghost", "Automatic");
      auto.addEventListener("click", () => choose({ tabHeight: 0 }));
      height.append(auto);
    }
    height.append(range(S().tabHeight || 34, 24, 48, 1, (v) => (S().tabHeight || v !== 34 ? v + " px" : "Auto"),
      (v) => preview({ tabHeight: v }), (v) => choose({ tabHeight: v })));

    const previews = [opt("Preview tabs on hover", "Rest the pointer on a tab to see it and whether it's asleep.", toggle("tabPreviews", again))];
    if (S().tabPreviews) {
      previews.push(
        opt("Picture of the page", "", toggle("previewPicture")),
        opt("Show after", "", range(S().previewDelay, 100, 1500, 100, (v) => (v / 1000).toFixed(1) + " s", null, (v) => set({ previewDelay: v }))),
      );
    }

    body.append(
      U().head("Tabs", "How tabs look. When they sleep is in General › Tabs and memory."),
      group("Size and shape",
        ...(top ? [opt("Tab width", "The widest a tab gets.", slider("tabWidth", 100, 320, 10, (v) => v + " px"))] : []),
        opt("Tab shape", "", pick("tabShape", [["rounded", "Rounded"], ["pill", "Pill"], ["square", "Square"], ["underline", "Line"], ["classic", "Classic"]])),
        opt("Current tab", "How the tab you're on stands out.", pick("activeStyle", [["card", "Card"], ["fill", "Colour"], ["flat", "Soft"], ["outline", "Outline"], ["underline", "Line"]])),
        opt("Icons only", "Tabs show just the site's icon.", toggle("iconTabs")),
        opt("Tab height", "", height),
        opt("Tab animations", "", toggle("tabAnimations")),
      ),
      group("Buttons, pins and groups",
        opt("Close button", "", seg(SeekLook.closeButton(S()), [["always", "Always"], ["active", "Current + hover"], ["hover", "Hover"], ["never", "Never"]],
          (v) => choose({ closeButton: v, showCloseButtons: v === "always" || v === "active" }))),
        opt("Pinned tabs", "", pick("pinStyle", [["tiles", "Tiles"], ["icons", "Icons"], ["rows", "Rows"]])),
        opt("New tab button", "", pick("newTabButton", top
          ? [["default", "Far end"], ["after", "After tabs"], ["bottom", "Far left"], ["hidden", "Hidden"]]
          : [["default", "Above tabs"], ["after", "After tabs"], ["bottom", "Bottom"], ["hidden", "Hidden"]])),
        opt("Tab groups", "Their colours: right-click a group.", pick("groupStyle", [["dot", "Dot"], ["fill", "Filled"]])),
      ),
      group("Previews", ...previews),
      startOver(() => choose(TABS)),
    );
  }

  Object.assign((Seek.pages = Seek.pages || {}), { look, layout, toolbar, tablook });
})();
