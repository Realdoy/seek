// Settings -> how Seek looks: colours, sizes and shapes as classes and CSS
// variables on <html>. The column, the bars, the Settings window and the
// Island dock all call this, so they can't drift apart. custom.css draws it.
(function () {
  const root = document.documentElement;
  const media = matchMedia("(prefers-color-scheme: dark)");
  const HEX = /^#[0-9a-f]{6}$/i;
  const hex = (c) => (HEX.test(c || "") ? c : "");

  const minutes = (t, or) => {
    const m = /^(\d{1,2}):(\d{2})$/.exec(t || "");
    return m && m[1] < 24 && m[2] < 60 ? Number(m[1]) * 60 + Number(m[2]) : or;
  };
  // Theme "By time", as settings.rs works it out: the dark part may cross midnight.
  function darkAt(now, darkFrom, lightFrom) {
    const d = minutes(darkFrom, 19 * 60), l = minutes(lightFrom, 7 * 60);
    return d <= l ? now >= d && now < l : now >= d || now < l;
  }
  // Is the chosen theme dark right now? (Before any colour of your own.)
  function themeDark(s) {
    if (s.theme === "time") { const t = new Date(); return darkAt(t.getHours() * 60 + t.getMinutes(), s.darkFrom, s.lightFrom); }
    return s.theme === "dark" || (s.theme !== "light" && media.matches);
  }

  function luminance(c) {
    const [r, g, b] = [1, 3, 5].map((i) => {
      const v = parseInt(c.slice(i, i + 2), 16) / 255;
      return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
    });
    return 0.2126 * r + 0.7152 * g + 0.0722 * b;
  }
  const contrast = (a, b) => {
    const [x, y] = [luminance(a), luminance(b)].sort((p, q) => q - p);
    return (x + 0.05) / (y + 0.05);
  };

  const flag = (name, on) => root.classList.toggle(name, !!on);
  const oneOf = (prefix, values, value) => { for (const v of values) flag(prefix + v, v === value); };
  const prop = (name, value) => (value === "" || value == null ? root.style.removeProperty(name) : root.style.setProperty(name, value));
  // A font's name goes into CSS between quotes: nothing that could end them.
  const fontName = (n) => String(n || "").replace(/["'\\;{}<>]/g, "").trim();

  // The main colours a look comes down to (the previews in Settings › Skins).
  function colours(s, space) {
    const picked = themeDark(s);
    const own = hex(picked ? s.bgDark : s.bgLight);
    const dark = own ? luminance(own) < 0.2 : picked;
    const bg = own || (dark ? "#161618" : "#f4f4f6");
    return {
      dark, bg,
      accent: hex((s.accentMode !== "one" && space && space.color) || s.accent) || "#5b6cff",
      ink: hex(picked ? s.fgDark : s.fgLight) || (dark ? "#f2f2f4" : "#1c1c1e"),
      chosen: `color-mix(in srgb, ${bg}, #fff ${dark ? 11 : 80}%)`,
    };
  }
  // New tab "Two colours": empty ones are the accent and the background.
  const ownBackground = (s, c) => `linear-gradient(160deg, ${hex(s.ntFrom) || c.accent}, ${hex(s.ntTo) || c.bg})`;

  // `space`: the space on screen (its colour is the accent, unless one accent
  // is used everywhere).
  function apply(s, space) {
    const picked = themeDark(s);
    // Your own background decides light or dark text and lines, so they stay readable.
    const bg = hex(picked ? s.bgDark : s.bgLight);
    const fg = hex(picked ? s.fgDark : s.fgLight);
    const dark = bg ? luminance(bg) < 0.2 : picked;
    flag("dark", dark);
    flag("glass", s.glass);

    // A holiday sits on top of your own look (holiday.js), and leaves with its last day.
    const holiday = SeekHoliday.of(s), dress = SeekHoliday.accent(s, dark);
    for (const k of SeekHoliday.KINDS) flag("hol-" + k, k === holiday);
    flag("hol-colors", dress);

    const accent = dress || (s.accentMode !== "one" && space && hex(space.color)) || hex(s.accent) || "#5b6cff";
    prop("--space", accent);
    flag("bright-accent", hex(accent) && luminance(accent) > 0.33);

    flag("own-bg", bg);
    prop("--base", bg);
    prop("--raise", bg && `color-mix(in srgb, ${bg}, #fff ${dark ? 6 : 65}%)`);
    prop("--chosen", bg && `color-mix(in srgb, ${bg}, #fff ${dark ? 11 : 80}%)`);
    prop("--ink", fg);
    prop("--quiet", fg && `color-mix(in srgb, ${fg} 68%, var(--base))`);
    prop("--faint", fg && `color-mix(in srgb, ${fg} 45%, var(--base))`);

    const tint = (s.tint ?? 100) / 100;
    flag("tinted", tint !== 1);
    prop("--tint-k", tint);

    flag("gradient", s.gradient);
    prop("--g-from", s.gradient ? hex(s.gradientFrom) || accent : "");
    prop("--g-to", s.gradient ? hex(s.gradientTo) || "#d6409f" : "");
    prop("--g-angle", s.gradient ? (s.gradientAngle ?? 160) + "deg" : "");

    const own = s.newTabLook === "own" ? colours(s, space) : null;
    prop("--nt-own", own ? ownBackground(s, own) : "");
    flag("nt-dark", own && (luminance(hex(s.ntFrom) || own.accent) + luminance(hex(s.ntTo) || own.bg)) / 2 < 0.3);

    flag("glows", s.glow > 0);
    prop("--glow", s.glow > 0 ? s.glow / 100 : "");
    const pattern = ["dots", "grid", "lines", "stars", "waves"].includes(s.framePattern);
    flag("patterned", pattern);
    oneOf("pat-", ["dots", "grid", "lines", "stars", "waves"], s.framePattern);

    flag("own-icons", hex(s.iconColor));
    prop("--icon", hex(s.iconColor));

    const see = s.seeThrough ?? 55;
    flag("veiled", s.glass && see !== 55);
    prop("--veil", see !== 55 ? `${100 - see}%` : "");
    flag("blurry", s.blur > 0);
    prop("--blur", s.blur > 0 ? s.blur + "px" : "");

    flag("compact", s.density === "compact");
    flag("roomy", s.density === "roomy");
    flag("square", s.corners === "square");
    const r = s.cornerRadius ?? 10;
    flag("own-corners", s.corners === "custom");
    prop("--rs", s.corners === "custom" ? r / 10 : s.corners === "square" ? 0.2 : "");

    flag("serif", s.font === "serif");
    flag("mono", s.font === "mono");
    const name = fontName(s.fontName);
    prop("--font", s.font === "custom" && name ? `"${name}", "Segoe UI", system-ui, sans-serif` : "");
    const size = s.fontSize || 13;
    prop("--fs", size !== 13 ? size / 13 : "");

    // ---- tabs
    oneOf("shape-", ["pill", "square", "underline", "classic"], s.tabShape);
    flag("still-tabs", s.tabAnimations === false);
    flag("own-height", s.tabHeight > 0);
    prop("--row", s.tabHeight > 0 ? s.tabHeight + "px" : "");
    prop("--tab-w", s.tabWidth && s.tabWidth !== 220 ? s.tabWidth + "px" : "");
    const close = closeButton(s);
    flag("no-close", close === "hover");
    flag("close-always", close === "always");
    flag("close-never", close === "never");
    oneOf("pins-", ["icons", "rows"], s.pinStyle);
    oneOf("act-", ["fill", "flat", "outline", "underline"], s.activeStyle);
    flag("icon-tabs", s.iconTabs);
    oneOf("newtab-", ["after", "bottom", "hidden"], s.newTabButton);
    flag("groups-fill", s.groupStyle === "fill");

    // ---- layout
    flag("center-address", s.centerAddress);
    flag("minimalist", s.minimalist);
    const gone = new Set(s.hiddenParts || []);
    for (const part of PARTS) flag("no-" + part[0], gone.has(part[0]));
    prop("--bar-h", s.barHeight && s.barHeight !== 46 ? s.barHeight + "px" : "");
  }

  const closeButton = (s) => s.closeButton || (s.showCloseButtons === false ? "hover" : "active");
  // Parts of the interface that can be hidden (Settings › Toolbar).
  const PARTS = [
    ["address", "Address field"], ["spacename", "Space name"], ["spaces", "Space dots"], ["profile", "Profile picture"],
    ["pins", "Pinned tabs"], ["nowplaying", "Now playing"], ["clock", "Clock on the new tab"], ["hint", "Key hints on the new tab"],
    ["mark", "Seek logo on the new tab"], ["field", "Search field on the new tab"], ["tiles", "Shortcuts on the new tab"],
  ];

  window.SeekLook = { apply, colours, ownBackground, themeDark, darkAt, luminance, contrast, closeButton, PARTS };
})();
