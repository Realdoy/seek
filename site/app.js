// Fills in the latest installer link and the measured comparison.
// No numbers are written into this page: they come from bench/results.json.
const REPO = "Realdoy/seek";

// ---- download button ----
if (!/Windows/i.test(navigator.userAgent)) document.querySelector(".notwin").hidden = false;

fetch(`https://api.github.com/repos/${REPO}/releases/latest`)
  .then(r => r.ok ? r.json() : Promise.reject())
  .then(rel => {
    const exe = rel.assets.find(a => /-setup\.exe$/i.test(a.name));
    if (!exe) return;
    document.querySelectorAll("a.dl").forEach(a => a.href = exe.browser_download_url);
    const v = "Version " + rel.tag_name.replace(/^v/, "");
    const mb = (exe.size / 1048576).toFixed(1) + " MB";
    document.querySelectorAll(".js-version").forEach(e => e.textContent = v);
    document.querySelectorAll(".js-size").forEach(e => e.textContent = mb);
  })
  .catch(() => {}); // the links already point at the latest release page

// ---- Vergleich ----
const METRICS = {
  installer_mb:             ["Download size", "The installer you download.", "mb"],
  disk_mb:                  ["Space on disk", "After installing.", "mb"],
  ram_idle_mb:              ["Memory, just opened", "One empty tab.", "mb"],
  ram_5tabs_mb:             ["Memory with 5 sites", "Five popular sites open.", "mb"],
  ram_10tabs_mb:            ["Memory with 10 sites", "Ten popular sites open.", "mb"],
  ram_10tabs_after_6min_mb: ["10 sites, 6 minutes later", "Time for tabs you aren't using to sleep.", "mb"],
  cpu_idle_10tabs_pct:      ["CPU while idle", "Ten sites open, nobody touching the PC.", "pct"],
  startup_ms:               ["Time to start", "From click to a usable window.", "ms"],
};
const ORDER = ["Seek", "Chrome", "Edge", "Brave", "Firefox"];

function num(v) {
  if (typeof v === "number") return v;
  if (v && typeof v === "object") for (const k of ["median", "mean", "avg", "value"]) if (typeof v[k] === "number") return v[k];
  return null;
}
function fmt(v, unit) {
  if (unit === "mb") return v >= 1000 ? (v / 1024).toFixed(2) + " GB" : (v < 10 ? v.toFixed(1) : Math.round(v)) + " MB";
  if (unit === "ms") return v >= 1000 ? (v / 1000).toFixed(1) + " s" : Math.round(v) + " ms";
  if (unit === "pct") return v.toFixed(1) + " %";
  return String(Math.round(v * 10) / 10);
}
function label(key) {
  return key.replace(/_/g, " ").replace(/\b(mb|ms|pct)\b/, "").trim().replace(/^./, c => c.toUpperCase());
}
const esc = s => String(s).replace(/[&<>"]/g, c => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]));

function render(data) {
  const list = (data.browsers || []).filter(b => b && b.name);
  if (!list.length) return;
  const names = [...ORDER.filter(n => list.some(b => b.name === n)), ...list.map(b => b.name).filter(n => !ORDER.includes(n))];
  const by = Object.fromEntries(list.map(b => [b.name, b]));

  // known metrics first, then any other numeric field the test added
  const keys = Object.keys(METRICS).filter(k => list.some(b => num(b[k]) !== null));
  for (const b of list) for (const k of Object.keys(b))
    if (!keys.includes(k) && k !== "version" && /_(mb|ms|pct)$/.test(k) && num(b[k]) !== null) keys.push(k);
  if (!keys.length) return;

  const html = keys.map(k => {
    const [title, hint, unit] = METRICS[k] || [label(k), "", k.match(/_(mb|ms|pct)$/)[1]];
    const vals = names.map(n => [n, num(by[n][k])]);
    const max = Math.max(...vals.map(([, v]) => v ?? 0)) || 1;
    vals.sort((a, b) => (a[1] ?? Infinity) - (b[1] ?? Infinity));
    const rows = vals.map(([n, v]) => `
      <div class="bar${n === "Seek" ? " me" : ""}${v === null ? " none" : ""}">
        <span>${esc(n)}</span>
        <span class="track"><span class="fill" style="width:${v === null ? 0 : Math.max(2, v / max * 100)}%"></span></span>
        <span class="v">${v === null ? "not measured" : fmt(v, unit)}</span>
      </div>`).join("");
    return `<div class="metric"><h3>${esc(title)}</h3><p class="hint">${esc(hint)}</p>${rows}</div>`;
  }).join("");
  document.getElementById("bench").innerHTML = html;

  const versions = names.map(n => by[n].version ? `${n} ${by[n].version}` : null).filter(Boolean).join(", ");
  const bits = [
    data.measured && `Measured ${data.measured}`,
    data.machine && `on ${data.machine}`,
  ].filter(Boolean).join(" ");
  document.getElementById("bench-note").innerHTML =
    [bits && esc(bits) + ".", versions && esc(versions) + ".", data.notes && esc(data.notes),
     `<a href="https://github.com/${REPO}/tree/main/bench">How it was measured</a>`].filter(Boolean).join(" ");
}

// The copy deployed with the site first, then the live file on main.
fetch("results.json", { cache: "no-cache" })
  .then(r => r.ok ? r.json() : Promise.reject())
  .catch(() => fetch(`https://raw.githubusercontent.com/${REPO}/main/bench/results.json`).then(r => r.ok ? r.json() : Promise.reject()))
  .then(render)
  .catch(() => {}); // keep the "measurements are running" note
