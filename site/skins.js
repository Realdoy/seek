// The skins page: shows what's in skins/ on GitHub (the same shelf Seek reads), so a new skin is here
// as soon as it's approved. Names and texts come from strangers: they only ever go in as text.
(() => {
  const SHELF = "https://raw.githubusercontent.com/Realdoy/seek/main/skins/";
  const DE = {
    pageTitle: "Skins für Seek Browser: kostenlose Designs", title: "Skins für Seek", get: "Seek holen",
    lead: "Ein ganz neuer Look für deinen Browser. Such dir einen aus oder mach deinen eigenen.",
    easy: "In Seek", easyText: "Öffne Settings, Appearance, Skins und klick auf „Put on“. Alle Skins von hier sind auch dort.",
    file: "Als Datei", fileText: "Lade ihn hier herunter. Dann in Seek: Skins, Yours, „Open a file“.",
    own: "Deiner", ownText: "Mach einen unter Skins, „Make one“, und teile ihn dort. Wir schauen jeden an, bevor er hier erscheint.",
    wait: "Der Marktplatz öffnet sich…", find: "Skins suchen", all: "Alle", by: "von", download: "Herunterladen", busy: "Moment…",
    none: "So einen gibt es noch nicht. Mach den ersten.", away: "Der Marktplatz ist gerade nicht erreichbar. Lade die Seite gleich noch einmal.",
    failed: "Das hat nicht geklappt. Versuch es gleich noch einmal.",
    note: "Skins funktionieren im neuesten Seek. Sie enthalten nur Farben, Formen, Größen und ein Bild, nie Code. An deine Tabs oder Passwörter kommen sie nicht.",
    dark: "Dunkel", light: "Hell", colourful: "Bunt", calm: "Ruhig", neon: "Neon", nature: "Natur", space: "Weltraum", gaming: "Gaming", retro: "Retro", minimal: "Schlicht", cute: "Süß", holiday: "Feiertage",
  };
  const EN = { find: "Search skins", all: "All", by: "by", download: "Download", busy: "One moment…", none: "No skin like that yet. Make the first one.",
    away: "The marketplace can't be reached right now. Reload the page in a moment.", failed: "That didn't work. Try again in a moment." };
  const de = new URLSearchParams(location.search).has("de");
  const t = (k) => (de && DE[k]) || EN[k] || k[0].toUpperCase() + k.slice(1);
  const $ = (s) => document.querySelector(s);
  if (de) {
    document.documentElement.lang = "de";
    document.title = DE.pageTitle;
    $('link[rel="canonical"]').href += "?de";
    for (const n of document.querySelectorAll("[data-t]")) n.textContent = DE[n.dataset.t];
    for (const a of document.querySelectorAll('a[href^="./"]')) a.setAttribute("href", "de/" + a.getAttribute("href").slice(2));
    Object.assign($('footer a[href="privacy.html"]'), { href: "privacy.html#de", textContent: "Datenschutz" });
    Object.assign($('footer a[href="https://seek.lu/legal/"]'), { href: "https://seek.lu/legal/#de", textContent: "Impressum" });
    const lang = $("footer .lang");
    Object.assign(lang, { href: "skins.html", hreflang: "en", lang: "en", textContent: "English" });
    $("#find").placeholder = DE.find;
    $("#find").setAttribute("aria-label", DE.find);
  }

  const el = (tag, cls, text) => { const n = document.createElement(tag); if (cls) n.className = cls; if (text) n.textContent = text; return n; };
  const hex = (c) => (/^#[0-9a-f]{6}$/i.test(c || "") ? c : "");
  const number = (v, or) => (Number.isFinite(v) ? v : or);
  const PATTERNS = ["dots", "grid", "lines", "stars", "waves"];

  // A little Seek wearing it: the same drawing as ui/skins.js.
  function preview(skin) {
    const k = skin.look, dark = k.theme === "dark";
    const bg = hex(dark ? k.bgDark : k.bgLight) || (dark ? "#161618" : "#f4f4f6");
    const accent = hex(k.accent) || "#5b6cff";
    const m = el("div", "sk-mini");
    m.setAttribute("aria-hidden", "true");
    if (PATTERNS.includes(k.framePattern)) m.classList.add("pat-" + k.framePattern);
    if (k.layout === "top") m.classList.add("flat");
    if (k.columnRight) m.classList.add("right");
    if (k.glow) m.classList.add("glows");
    if (["pill", "square", "underline"].includes(k.tabShape)) m.classList.add("t-" + k.tabShape);
    const vars = {
      "--space": accent, "--base": bg, "--ink": hex(dark ? k.fgDark : k.fgLight) || (dark ? "#f2f2f4" : "#1c1c1e"),
      "--chosen": `color-mix(in srgb, ${bg}, #fff ${dark ? 11 : 80}%)`, "--tint-k": number(k.tint, 100) / 100, "--glow": number(k.glow, 0) / 100,
      "--r": (k.corners === "square" ? 1 : k.corners === "custom" ? number(k.cornerRadius, 10) * 0.6 : 6) + "px",
    };
    for (const [name, v] of Object.entries(vars)) m.style.setProperty(name, v);
    if (k.gradient) m.style.backgroundImage = `linear-gradient(${number(k.gradientAngle, 160)}deg, color-mix(in srgb, ${hex(k.gradientFrom) || accent} 34%, transparent), color-mix(in srgb, ${hex(k.gradientTo) || "#d6409f"} 34%, transparent))`;
    const side = el("div", "sk-side");
    side.append(el("i", "f"), el("i", "on"), el("i"), el("i"));
    const look = /^[a-z]+$/.test(k.newTabLook || "") ? k.newTabLook : "gradient";
    const page = el("div", "sk-page nt-" + look);
    if (look === "own") page.style.background = `linear-gradient(160deg, ${hex(k.ntFrom) || accent}, ${hex(k.ntTo) || bg})`;
    if (skin.picture) page.style.background = `url("${SHELF}${skin.id}/small.jpg") center / cover`;
    page.append(el("b"), el("i"));
    m.append(side, page);
    return m;
  }

  // One file with everything in it, picture too: Seek opens it under Skins › Yours.
  async function download(skin) {
    const { format, id, name, by, about, tags, look } = skin;
    const file = { format, id, name, by, about, tags, look, picture: false };
    if (skin.picture) {
      const r = await fetch(`${SHELF}${id}/picture.jpg`);
      if (!r.ok) throw new Error(r.status);
      const bytes = new Uint8Array(await r.arrayBuffer());
      let text = "";
      for (let i = 0; i < bytes.length; i += 8192) text += String.fromCharCode(...bytes.subarray(i, i + 8192));
      file.picture = "data:image/jpeg;base64," + btoa(text);
    }
    const a = el("a");
    a.href = URL.createObjectURL(new Blob([JSON.stringify(file, null, 2)], { type: "application/octet-stream" }));
    a.download = id + ".seekskin";
    a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 30000);
  }

  function card(skin) {
    const c = el("article", "skin");
    c.id = skin.id;
    const words = el("div", "words");
    words.append(el("h2", "", skin.name));
    if (skin.by) words.append(el("small", "", `${t("by")} ${skin.by}`));
    if (skin.about) words.append(el("p", "", skin.about));
    const acts = el("div", "acts"), b = el("button", "btn btn-soft btn-sm", t("download"));
    b.setAttribute("aria-label", `${t("download")}: ${skin.name}`);
    b.addEventListener("click", async () => {
      b.disabled = true;
      b.textContent = t("busy");
      try { await download(skin); b.textContent = t("download"); } catch { b.textContent = t("failed"); }
      b.disabled = false;
    });
    acts.append(b);
    c.append(preview(skin), words, acts);
    return c;
  }

  let skins = [], tag = "";
  function fill() {
    const words = $("#find").value.toLowerCase().split(/\s+/).filter(Boolean);
    const hits = skins.filter((s) => (!tag || s.tags.includes(tag)) && words.every((w) => `${s.name} ${s.by} ${s.about} ${s.tags.join(" ")} ${s.tags.map(t).join(" ")}`.toLowerCase().includes(w)));
    $("#shelf").replaceChildren(...(hits.length ? hits.map(card) : [el("p", "lead", t("none"))]));
    for (const b of $("#tags").children) { b.classList.toggle("on", b.dataset.tag === tag); b.setAttribute("aria-pressed", String(b.dataset.tag === tag)); }
  }
  fetch(SHELF + "index.json").then((r) => (r.ok ? r.json() : Promise.reject(r.status))).then((d) => {
    skins = d.skins.filter((s) => /^[a-z0-9][a-z0-9-]{0,39}$/.test(s.id) && s.look && Array.isArray(s.tags));
    $("#tags").append(...["", ...new Set(skins.flatMap((s) => s.tags))].map((k) => {
      const b = el("button", "", t(k || "all"));
      b.dataset.tag = k;
      b.addEventListener("click", () => { tag = k; fill(); });
      return b;
    }));
    $("#find").addEventListener("input", fill);
    fill();
    const wanted = location.hash && document.getElementById(location.hash.slice(1));
    if (wanted) wanted.scrollIntoView();
  }).catch(() => $("#shelf").replaceChildren(el("p", "lead", t("away"))));
})();
