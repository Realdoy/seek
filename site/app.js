// Seek's site: icons, quiet motion, the little demos, the latest release,
// and the measured comparison. No numbers are written into the page: they
// come from GitHub's API and bench/results.json.
const REPO = "Realdoy/seek";
// The German page (de/, made by tools/make_de.py) sets window.SEEK_T: English text -> German.
const DE = document.documentElement.lang === "de", ROOT = DE ? "../" : "";
const dec = s => DE ? String(s).replace(".", ",") : s;
const T = s => (window.SEEK_T || {})[s] || s;
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = s => String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

// ---- icons (24px grid, stroked) ----
const P = {
  download: "M12 4v11m0 0-4.5-4.5M12 15l4.5-4.5M5 20h14",
  arrow: "M5 12h14m-5-5 5 5-5 5",
  down: "m6 9 6 6 6-6",
  windows: "M3 5.5 10.5 4.4v7.1H3zm8.5-1.2L21 3v8.5h-9.5zM3 12.5h7.5v7.1L3 18.5zm8.5 0H21V21l-9.5-1.3z",
  linux: "M12 3c-2.2 0-3.5 1.7-3.5 4v2.5C8.5 11.5 6 13.5 6 17c0 2.5 2.5 4 6 4s6-1.5 6-4c0-3.5-2.5-5.5-2.5-7.5V7c0-2.3-1.3-4-3.5-4zM10.6 7.4h.01M13.4 7.4h.01M10.7 9.6l1.3 1.1 1.3-1.1",
  mac: "M5 5h14v10H5zM2.5 19h19",
  search: "M11 18a7 7 0 1 0 0-14 7 7 0 0 0 0 14zm9 2-4-4",
  pause: "M9 6v12M15 6v12", play: "M8 5.5v13l10-6.5z",
  fold: "M4 5h16v14H4zM9 5v14M6 8.5h1M6 11h1",
  split: "M4 5h16v14H4zM12 5v14",
  book: "M4 5.5C6.5 4.5 9.5 4.5 12 6c2.5-1.5 5.5-1.5 8-.5V19c-2.5-1-5.5-1-8 .5-2.5-1.5-5.5-1.5-8-.5zM12 6v13.5",
  puzzle: "M9 4h3a2 2 0 1 1 4 0h3v5a2 2 0 1 1 0 4v6h-5a2 2 0 1 0-4 0H5v-5a2 2 0 1 0 0-4V4z",
  eyeoff: "M3 3l18 18M10.6 6.1A9.7 9.7 0 0 1 12 6c5 0 8.5 4.5 9.5 6a17 17 0 0 1-2.6 3.3M6.6 6.6C4.5 8 3.1 10 2.5 12c1 1.5 4.5 6 9.5 6 1.7 0 3.2-.5 4.5-1.2M9.9 9.9a3 3 0 0 0 4.2 4.2",
  shield: "M12 3 19.5 6v5.5c0 4.5-3.2 8.2-7.5 9.5-4.3-1.3-7.5-5-7.5-9.5V6z",
  music: "M9 18V6l11-2v12M9 18a3 3 0 1 1-6 0 3 3 0 0 1 6 0zm11-2a3 3 0 1 1-6 0 3 3 0 0 1 6 0z",
  layers: "m12 3 9 5-9 5-9-5zm-9 9 9 5 9-5M3 16l9 5 9-5",
  spark: "M12 3c.6 4.5 2.5 7.4 7 9-4.5 1.6-6.4 4.5-7 9-.6-4.5-2.5-7.4-7-9 4.5-1.6 6.4-4.5 7-9z",
  key: "M15 9.5a5.5 5.5 0 1 1-1.6-3.9M15 9.5a1 1 0 1 1-2 0M13.4 13.4 21 21m-4-4 2-2",
  import: "M12 3v12m0 0-4-4m4 4 4-4M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4",
  moon: "M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z",
  code: "m9 8-5 4 5 4m6-8 5 4-5 4",
  command: "M9 9V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V9z",
  pin: "M12 16v5M8 3h8l-1 6 3 3v2H6v-2l3-3z",
  pip: "M3 5h18v14H3zm9 6h7v6h-7z",
  mute: "M4 9h4l5-4v14l-5-4H4zm13 0 4 6m0-6-4 6",
  mask: "M3 10c3-1 6-1 9 0 3-1 6-1 9 0-.5 4-3 6-6 6-1.5 0-2.5-1-3-2-.5 1-1.5 2-3 2-3 0-5.5-2-6-6z",
  brush: "M4 20c3 0 5-2 5-4.5a2.5 2.5 0 0 0-5 0V20zm4.5-6.5L19 3l2 2-10.5 10.5",
  clock: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zm0-13v4l3 2",
  bookmark: "M6 3h12v18l-6-4-6 4z",
  card: "M3 6h18v12H3zm0 4h18M7 15h3",
  tiles: "M4 4h7v7H4zm9 0h7v7h-7zM4 13h7v7H4zm9 0h7v7h-7z",
  check: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zm-4-9 3 3 5-6",
  lock: "M6 11h12v10H6zm3 0V8a3 3 0 0 1 6 0v3",
  refresh: "M20 11a8 8 0 0 0-14.5-4.5L4 8m0-5v5h5M4 13a8 8 0 0 0 14.5 4.5L20 16m0 5v-5h-5",
  palette: "M12 3a9 9 0 0 0 0 18c1.5 0 2-1 2-2s-1-2 0-3 4 0 5-1 2-2 2-4c0-4.5-4-8-9-8zM7.5 11h.01M10 7h.01M15 7h.01",
  type: "M5 6V4h14v2M12 4v16m-3 0h6",
  globe: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM3 12h18M12 3c2.5 3 2.5 15 0 18M12 3c-2.5 3-2.5 15 0 18",
  contrast: "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zm0-18v18",
  restore: "M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5",
  coffee: "M4 9h12v5a5 5 0 0 1-5 5H9a5 5 0 0 1-5-5zm12 1h2a2 2 0 0 1 0 4h-2M8 3v3m4-3v3",
  copy: "M8 8h12v12H8zM16 8V4H4v12h4",
  mouse: "M12 3a6 6 0 0 0-6 6v6a6 6 0 0 0 12 0V9a6 6 0 0 0-6-6zm0 3v3",
  wand: "M4 20 15 9m2-5v2m0 4v2m-4-6h2m4 0h2M19.5 6.5l-1 1",
  folder: "M3 6h6l2 2h10v11H3z",
  mic: "M9 11V6a3 3 0 0 1 6 0v5a3 3 0 0 1-6 0zm-3 0a6 6 0 0 0 12 0m-6 6v4",
  sun: "M12 17a5 5 0 1 0 0-10 5 5 0 0 0 0 10zm0-15v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5",
  zap: "M13 3 4 14h7l-1 7 9-11h-7z",
  history: "M3 12a9 9 0 1 0 3-6.7L3 8m0-5v5h5m4-1v5l3 2",
  window: "M3 5h18v14H3zm0 4h18",
  back: "m14 6-6 6 6 6", fwd: "m10 6 6 6-6 6", reload: "M19 12a7 7 0 1 1-2-5m2-3v4h-4",
  min: "M6 12h12", max: "M7 7h10v10H7z", close: "m7 7 10 10M17 7 7 17", plus: "M12 5v14M5 12h14",
  gear: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zm7.4-3a7.4 7.4 0 0 0-.1-1.2l2-1.6-2-3.4-2.4 1a7.5 7.5 0 0 0-2-1.2L14.5 3h-5l-.4 2.6a7.5 7.5 0 0 0-2 1.2l-2.4-1-2 3.4 2 1.6a7.4 7.4 0 0 0 0 2.4l-2 1.6 2 3.4 2.4-1a7.5 7.5 0 0 0 2 1.2l.4 2.6h5l.4-2.6a7.5 7.5 0 0 0 2-1.2l2.4 1 2-3.4-2-1.6c.1-.4.1-.8.1-1.2z",
  asterisk: "M12 4v16M5 8l14 8M19 8 5 16", note: "M9 17V6l10-2v11M9 17a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zm10-2a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z",
};
const svg = n => `<svg class="i" viewBox="0 0 24 24" aria-hidden="true"><path d="${P[n] || ""}"/></svg>`;
const paintIcons = (root = document) => $$("i[data-i]", root).forEach(el => el.outerHTML = svg(el.dataset.i));

// ---- everything else ----
const ALL = [
  ["spark", "Ask your AI from Ctrl+K", "Claude Code, Codex or Gemini does the task in Seek and answers on a card"],
  ["zap", "One-click routines", "Save what the AI did and run it again, without the AI"],
  ["mouse", "Fewer Allow clicks", "Agents ask you in Seek only before buying, sending or posting"],
  ["layers", "Pick any AI", "Claude, ChatGPT, Gemini, Perplexity, Codex: change it any time"],
  ["window", "Close a space with a middle click", "Like closing a tab"],
  ["mouse", "See where Claude clicks", "An orange cursor shows what the agent clicks and types, as it does it"],
  ["import", "Import from Opera", "Opera, Opera GX and Air, every profile, passwords too"],
  ["eyeoff", "Hide things for good", "Ctrl Shift H, pick several, undo, and see the list for each site"],
  ["globe", "Results for your country", "Searches and sites follow your region. Settings › Browsing › Region"],
  ["spark", "AI agents get their own space", "Claude, Codex or Cursor work in the background. Watch, take over or stop"],
  ["key", "Passwords in popups and frames", "Sign in with Google or Microsoft, and two-step sign-ins, fill and save"],
  ["window", "Tabs in their own window", "Move a tab out into a window of its own"],
  ["window", "Island layout", "The page fills the window, with a small floating dock"],
  ["layers", "Tab groups", "Named, coloured groups you can fold"],
  ["search", "Tab search", "Across windows, history and bookmarks"],
  ["moon", "Sleep all other tabs", "One click frees their memory; see memory per tab"],
  ["zap", "Battery saver", "Gentler on a laptop's battery"],
  ["mask", "Separate logins per space", "Work and personal accounts side by side"],
  ["refresh", "Sync", "Through a folder you choose, passwords encrypted"],
  ["bookmark", "Reading list", "Save pages for later"],
  ["globe", "Translate", "Translates a page through Google when you ask"],
  ["restore", "Crash recovery", "A page that crashes comes back with one click"],
  ["contrast", "Per-site zoom and dark", "Remembered for each site"],
  ["palette", "New-tab looks", "Pick a look, or use your own picture"],
  ["music", "Spotify control", "Play, pause and skip the Spotify app from Now playing"],
  ["search", "Find a tab", "Jump to any open tab by name. Ctrl K"],
  ["mouse", "Middle-click closes", "Click a tab with the wheel and it's gone"],
  ["pin", "Pinned sites", "Your favourites as tiles above the tabs"],
  ["window", "Tabs on top", "Prefer a strip? Ctrl Shift S switches"],
  ["tiles", "New-tab shortcuts", "Tiles like Chrome's, brought over from it"],
  ["music", "Music tab", "Spotify, Apple Music or YouTube Music, kept awake"],
  ["pip", "Picture in picture", "Videos float above your other windows"],
  ["mute", "Mute a tab", "Ctrl Shift M, or click the speaker"],
  ["mask", "Private tabs", "Nothing kept after you close them"],
  ["brush", "Your own style for a site", "A few lines of CSS, kept for that site"],
  ["contrast", "Dark pages", "Dark mode for sites that don't have one"],
  ["history", "History", "Searchable, and yours alone"],
  ["bookmark", "Bookmarks", "Ctrl D, sorted into folders"],
  ["card", "Saved cards", "Filled in only when you pick one, never the CVV"],
  ["download", "Downloads", "Progress in the column, a page for the rest"],
  ["mic", "Site permissions", "Camera, mic and location, asked once per site"],
  ["check", "Default browser", "Set up in the welcome tour"],
  ["wand", "Welcome tour", "Look, layout, import and default browser in a minute"],
  ["refresh", "Updates itself", "Quietly, in the background"],
  ["check", "Agents in one click", "Settings › AI › Agents connects the Claude app, Claude Code, Codex or Cursor"],
  ["sun", "Light, dark or Windows", "Follows your Windows setting if you like"],
  ["palette", "Accent colour", "Any colour, and each space can have its own"],
  ["layers", "Glass", "Frosted or subtle, on Windows 11"],
  ["type", "Fonts and density", "Three fonts, roomy or compact, round or square corners"],
  ["globe", "Your search engine", "Any engine, or your own"],
  ["lock", "HTTPS first", "Upgrades to a secure connection when it can"],
  ["restore", "Picks up where you left off", "Your tabs come back after a restart"],
  ["moon", "How fast tabs sleep", "Sooner, normal, later or never"],
  ["coffee", "Keep a tab awake", "For chats and dashboards"],
  ["copy", "Copy address", "Ctrl Shift C"],
  ["history", "Reopen a closed tab", "Ctrl Shift T"],
  ["folder", "Ask where to save", "Or straight to Downloads"],
  ["zap", "Small and fast", "Uses the engine already in Windows"],
];
(function buildAll() {
  const shown = 12;
  $("#allgrid").innerHTML = ALL.map(([i, t, d], n) =>
    `<li class="${n >= shown ? "extra" : ""}"><span class="ic">${svg(i)}</span><span><b>${esc(T(t))}</b>${esc(T(d))}</span></li>`).join("");
  $("#morecount").textContent = ALL.length - shown;
  $("#more").addEventListener("click", () => {
    const box = $(".all"); box.classList.toggle("open");
    $("#moretxt").innerHTML = box.classList.contains("open") ? T("Show fewer") : T("Show # more").replace("#", ALL.length - shown);
  });
})();
paintIcons();

const still = matchMedia("(prefers-reduced-motion: reduce)").matches;

// The colour around the pages follows the page you are on
{
  const root = document.documentElement, meta = document.querySelector("meta[name=theme-color]");
  const eye = new IntersectionObserver(es => es.forEach(e => {
    if (!e.isIntersecting) return;
    const [frame, on] = e.target.dataset.frame.split(" ");
    root.style.setProperty("--frame", frame); root.style.setProperty("--on", on || "#111"); root.style.setProperty("--hov", on ? "rgba(255,255,255,.14)" : "");
    if (meta) meta.content = frame;
  }), { rootMargin: "-45% 0px -54% 0px" });
  document.querySelectorAll("[data-frame]").forEach(s => eye.observe(s));
}

// fold demo: folds by itself when on screen (hover does it too)
const fold = $(".fold");
if (fold && !still) {
  let timer;
  new IntersectionObserver(([e]) => {
    clearInterval(timer);
    if (e.isIntersecting) timer = setInterval(() => fold.classList.toggle("folded"), 2600);
  }).observe(fold);
}

// ---- "rest of the day" picker ----
$$(".picker button").forEach(b => b.addEventListener("click", () => {
  $$(".picker button").forEach(x => x.classList.toggle("on", x === b));
  $$(".pv").forEach(v => v.classList.toggle("on", v.dataset.p === b.dataset.p));
}));

// ---- make it yours: real screenshots ----
const looks = $("#looks");
$$(".chipset").forEach(set => set.addEventListener("click", ev => {
  const b = ev.target.closest("button"); if (!b) return;
  $$("button", set).forEach(x => x.classList.toggle("on", x === b));
  looks.dataset[set.dataset.k] = b.dataset.v;
  const key = looks.dataset.theme + "-" + looks.dataset.layout;
  $$("img", looks).forEach(i => i.classList.toggle("on", i.dataset.l === key));
  const panel = $("#yourspanel");
  panel.classList.toggle("art-dawn", looks.dataset.theme === "light");
  panel.classList.toggle("art-night", looks.dataset.theme === "dark");
  panel.dataset.frame = looks.dataset.theme === "dark" ? "#151e2b #f6ecd4" : "#eadfca";
  const [frame, on] = panel.dataset.frame.split(" "), css = document.documentElement.style;
  css.setProperty("--frame", frame); css.setProperty("--on", on || "#111");
}));
$("img[data-l=light-side]", looks).classList.add("on");

// ---- download button + releases ----
const UA = navigator.userAgent;
const OS = /Windows/i.test(UA) ? "" : /Linux/i.test(UA) && !/Android/i.test(UA) ? "linux"
  : /Macintosh/i.test(UA) && navigator.maxTouchPoints < 2 ? "mac" : "phone"; // an iPad says Macintosh too
if (OS === "phone") $(".end .fine").insertAdjacentHTML("beforeend", " · " + T("For Windows, Linux and Mac"));
// The button at the top gives this computer's file; on a phone it goes to the choice of downloads.
// On Linux and the Mac their own button comes first, in black.
const top1 = $(".nav .dl");
if (OS === "phone") { top1.classList.remove("dl"); top1.href = "#download"; }
else if (OS) {
  top1.classList.replace("dl", "dl-" + OS); top1.href = $(".ctas .dl-" + OS).href;
  $$(".ctas .dl-" + OS).forEach(l => {
    const w = $(".dl", l.parentNode);
    l.classList.replace("btn-soft", "btn-ink"); w.classList.replace("btn-ink", "btn-soft");
    l.parentNode.insertBefore(l, w);
  });
}
fetch(`https://api.github.com/repos/${REPO}/releases?per_page=30`)
  .then(r => r.ok ? r.json() : Promise.reject())
  .then(list => {
    list = list.filter(r => !r.draft && !r.prerelease);
    if (!list.length) return;
    // each file from the newest release that has it (a quick Windows fix may come without Linux files)
    const file = re => list.flatMap(r => r.assets).find(a => re.test(a.name));
    const rel = list[0], exe = file(/-setup\.exe$/i), deb = file(/_amd64\.deb$/i), rpm = file(/x86_64\.rpm$/i), dmg = file(/\.dmg$/i);
    if (deb) $$("a.dl-linux").forEach(a => a.href = deb.browser_download_url);
    if (rpm) $$("a.dl-rpm").forEach(a => a.href = rpm.browser_download_url);
    if (dmg) $$("a.dl-mac").forEach(a => a.href = dmg.browser_download_url);
    if (exe) {
      $$("a.dl").forEach(a => a.href = exe.browser_download_url);
      $$(".js-size").forEach(e => e.textContent = dec((exe.size / 1048576).toFixed(1)) + " MB");
    }
    $$(".js-version").forEach(e => e.textContent = "Version " + rel.tag_name.replace(/^v/, ""));
    // The "New" pill is written by hand for each minor version (1.5, 1.6...). If a newer one
    // is out before the page is updated, it shows that release's own headline instead.
    const news = $(".news"), mm = v => v.replace(/^v/, "").split(".").map(Number);
    const [a, b] = mm(rel.tag_name), [c, d] = mm(news?.dataset.v || "0.0");
    if (news && (a > c || (a === c && b > d))) {
      const first = list.find(r => r.tag_name === `v${a}.${b}.0`) || rel;
      const head = (first.body || "").split("\n").map(s => s.trim()).find(Boolean) || "";
      const m = head.match(/^Seek [\d.]+:\s*([^,.(]+)/);
      $(".js-news", news).textContent = `Seek ${a}.${b}` + (m ? `: ${m[1].trim()}` : " " + T("is out"));
      news.href = rel.html_url;
    }
    const fmt = d => new Date(d).toLocaleDateString(DE ? "de-DE" : "en-GB", { day: "numeric", month: "short", year: "numeric" });
    $("#rels").innerHTML = list.slice(0, 4).map(r => {
      const first = (r.body || "").split("\n").map(s => s.replace(/^[-*#\s]+|\*+/g, "").trim()).find(Boolean) || r.name || "";
      return `<li><b>${esc(r.tag_name)}</b><span>${esc(first.slice(0, 90))}</span><span class="d">${fmt(r.published_at)}</span></li>`;
    }).join("");
  })
  .catch(() => { $("#rels").innerHTML = `<li class="ph"><a href="https://github.com/${REPO}/releases">${T("See all releases on GitHub")}</a></li>`; });

// ---- measured comparison ----
const METRICS = {
  installer_mb:             ["Download size", "The installer you download.", "mb"],
  disk_mb:                  ["Space on disk", "After installing.", "mb"],
  ram_idle_mb:              ["Memory, just opened", "One empty tab.", "mb"],
  ram_5tabs_mb:             ["Memory with 5 sites", "Five popular sites open.", "mb"],
  ram_10tabs_mb:            ["Memory with 10 sites", "Ten popular sites open.", "mb"],
  ram_10tabs_after_6min_mb: ["10 sites, 6 minutes later", "Time for idle tabs to sleep.", "mb"],
  cpu_idle_10tabs_pct:      ["CPU while idle", "Ten sites open, nobody touching the PC.", "pct"],
  startup_ms:               ["Time to start", "From click to a usable window.", "ms"],
};
const ORDER = ["Seek", "Chrome", "Edge", "Brave", "Opera", "Firefox"];
const num = v => typeof v === "number" ? v : (v && typeof v === "object" ? ["median", "mean", "avg", "value"].map(k => v[k]).find(x => typeof x === "number") ?? null : null);
function fmtv(v, u) {
  if (u === "mb") return (v < 10 ? dec(v.toFixed(1)) : Math.round(v).toLocaleString(DE ? "de-DE" : "en-US")) + " MB";
  if (u === "ms") return v >= 1000 ? dec((v / 1000).toFixed(1)) + " s" : Math.round(v) + " ms";
  if (u === "pct") return dec(v.toFixed(1)) + " %";
  return String(Math.round(v * 10) / 10);
}
function render(data) {
  const list = (data.browsers || []).filter(b => b && b.name);
  if (!list.length) return;
  const names = [...ORDER.filter(n => list.some(b => b.name === n)), ...list.map(b => b.name).filter(n => !ORDER.includes(n))];
  const by = Object.fromEntries(list.map(b => [b.name, b]));
  // only charts at least two browsers were measured on
  const keys = Object.keys(METRICS).filter(k => list.filter(b => num(b[k]) !== null).length >= 2);
  if (!keys.length) return;

  // headline: Seek against Chrome (or the first other browser), computed from the data
  const seek = by.Seek, rival = by.Chrome || list.find(b => b.name !== "Seek");
  const heads = [];
  if (seek && rival) {
    const cmp = (k, label) => {
      const a = num(seek[k]), b = num(rival[k]);
      if (a === null || b === null || !(a < b)) return;
      const r = b / a;
      heads.push(`<div class="head"><b>${r >= 2 ? (r >= 10 ? Math.round(r) : dec(r.toFixed(1))) + "×" : Math.round((1 - a / b) * 100) + " %"}</b><span>${esc(T("less # than").replace("#", T(label)))} ${esc(rival.name)}</span></div>`);
    };
    cmp("ram_10tabs_mb", "memory with 10 sites open");
    cmp("cpu_idle_10tabs_pct", "CPU while idle");
    cmp("ram_idle_mb", "memory with one tab open");
  }

  const hints = {
    disk_mb: "After installing. Seek also needs WebView2 (about 1.2 GB), which is part of Windows.",
    startup_ms: "Launch to first window (a rough measure). Chrome, Brave and Opera start a little faster than Seek here.",
  };
  const charts = keys.map(k => {
    const [title, hint, unit] = METRICS[k];
    const vals = names.map(n => [n, num(by[n][k])]);
    const max = Math.max(...vals.map(([, v]) => v ?? 0)) || 1;
    vals.sort((a, b) => (a[1] ?? Infinity) - (b[1] ?? Infinity));
    return `<div class="metric"><h3>${esc(T(title))}</h3><p class="hint">${esc(T(hints[k] || hint))}</p>${vals.map(([n, v]) => `
      <div class="bar${n === "Seek" ? " me" : ""}"><span>${esc(n)}</span>
      <span class="track"><span class="fill" style="width:${v === null ? 0 : Math.max(2, v / max * 100)}%"></span></span>
      <span class="v">${v === null ? T("not measured") : fmtv(v, unit)}</span></div>`).join("")}</div>`;
  }).join("");
  $("#bench").innerHTML = (heads.length ? `<div class="heads">${heads.join("")}</div>` : "") + charts;

  const versions = names.map(n => by[n].version ? `${n} ${by[n].version}` : n).join(", ");
  const missing = ORDER.filter(n => !by[n]);
  const wv = seek && num(seek.webview2_runtime_mb) ? ` (${fmtv(num(seek.webview2_runtime_mb), "mb")})` : "";
  const caveats = (DE ? [
    `${esc(data.measured || "")} auf ${esc(data.machine || "einem Windows-PC")}. ${esc(versions)}. Mediane aus ${esc(String(seek?.runs || 3))} Durchläufen, jeweils mit frischem Profil, ohne Erweiterungen und mit denselben zehn beliebten Websites.`,
    "Seek und Brave blockieren Werbung von Anfang an, die anderen nicht. Das spart Arbeitsspeicher auf Seiten mit viel Werbung.",
    `In der Größe von Seek ist WebView2 nicht enthalten, das Windows schon mitbringt${wv}.`,
    "Jeder Browser behielt seinen eigenen Speichersparer in der Standardeinstellung; Seek legt verdeckte Tabs nach ein paar Minuten schlafen.",
    "Der PC wurde normal benutzt, die Zahlen können also leicht schwanken.",
    by.Chrome && by.Chrome.runs === 2 ? "Einer der drei Chrome-Durchläufe fehlt, weil die Seiten nie geladen haben. Die Zahlen für Chrome stammen aus den anderen beiden." : "",
    "Firefox ist die Version aus dem Microsoft Store, und ein ganz neues Firefox-Profil hat beim ersten Start mehr zu tun.",
    missing.length ? `Nicht auf dem Test-PC installiert und darum nicht dabei: ${missing.join(", ")}.` : "",
  ] : [
    `${esc(data.measured || "")} on ${esc(data.machine || "a Windows PC")}. ${esc(versions)}. Medians of ${esc(String(seek?.runs || 3))} runs, each with a fresh profile and no extensions, the same ten popular sites.`,
    "Seek and Brave block ads by default, the others don't, which lowers memory on ad-heavy sites.",
    `Seek's size doesn't include the WebView2 engine that Windows already has${wv}.`,
    "Every browser kept its own memory saver at the default; Seek puts hidden tabs to sleep after a few minutes.",
    "The PC was in normal use, so numbers can wobble a little.",
    by.Chrome && by.Chrome.runs === 2 ? "One of Chrome's three runs is left out because its pages never loaded, so Chrome's numbers come from the other two." : "",
    "Firefox is the Microsoft Store version, and a brand-new Firefox profile does extra work on first start.",
    missing.length ? `${missing.join(" and ")} ${missing.length > 1 ? "weren't" : "wasn't"} installed on the test PC, so ${missing.length > 1 ? "they aren't" : "it isn't"} shown.` : "",
  ]).filter(Boolean);
  $("#bench-note").innerHTML = `<ul class="cav">${caveats.map(c => `<li>${c}</li>`).join("")}</ul>
    <a class="btn btn-soft btn-sm" href="${ROOT}results.json">${T("Every run, in full")}</a>`;
}
fetch(ROOT + "results.json", { cache: "no-cache" })
  .then(r => r.ok ? r.json() : Promise.reject())
  .then(render)
  .catch(() => {});
