// Seek's own skins: writes skins/<id>/ and draws their pictures (all drawn here, nothing borrowed).
//   node tools/skins/make_starters.js && python3 tools/skins/market.py index
const { chromium } = require("playwright");
const fs = require("fs"), path = require("path");
const OUT = path.join(__dirname, "../../skins");
const W = 1600, H = 1000;
let seed = 7;
const rnd = () => ((seed = (seed * 16807) % 2147483647) / 2147483647);
const svg = (defs, body) => `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}"><defs>${defs}</defs>${body}</svg>`;
const grad = (id, ...stops) => `<linearGradient id="${id}" x1="0" y1="0" x2="0" y2="1">${stops.map(([o, c, a = 1]) => `<stop offset="${o}" stop-color="${c}" stop-opacity="${a}"/>`).join("")}</linearGradient>`;
const glow = (id, c, a = 1) => `<radialGradient id="${id}"><stop offset="0" stop-color="${c}" stop-opacity="${a}"/><stop offset="1" stop-color="${c}" stop-opacity="0"/></radialGradient>`;
const sky = '<rect width="1600" height="1000" fill="url(#sky)"/>';
// A ridge line: a few waves on top of each other, closed at the bottom.
function ridge(y, high, rough, fill) {
  const p = [1, 2.3, 5.1, 11.7].map((f, i) => [f, rnd() * 7, high / (1 + i * (3 - rough * 2))]);
  let d = `M0 ${H}`;
  for (let x = 0; x <= W; x += 8) d += `L${x} ${(y - p.reduce((s, [f, o, a]) => s + Math.sin((x / W) * 6.28 * f + o) * a * 0.5, 0)).toFixed(1)}`;
  return `<path d="${d}L${W} ${H}Z" fill="${fill}"/>`;
}
const stars = (n, low, c = "#fff") => Array.from({ length: n }, () => `<circle cx="${(rnd() * W).toFixed(1)}" cy="${(rnd() * low).toFixed(1)}" r="${(0.5 + rnd() ** 4 * 2).toFixed(2)}" fill="${c}" opacity="${(0.3 + rnd() * 0.7).toFixed(2)}"/>`).join("");
function pines(y, high, n, fill) {
  let s = ridge(y + 20, high, 0, fill);
  for (let i = 0; i < n; i++) {
    const x = (i + rnd()) * (W / n), h = 70 + rnd() * 90, b = y + 45 + rnd() * 30;
    let d = "";
    for (let k = 0; k < 4; k++) { const t = b - h * (0.25 * k + 0.35), w = (h * 0.24) * (1 - k * 0.2); d += `M${x - w} ${t + h * 0.32}L${x} ${t}L${x + w} ${t + h * 0.32}Z`; }
    s += `<path d="${d}M${x - 3} ${b}h6v${-h * 0.4}h-6z" fill="${fill}"/><rect x="${x - 3}" y="${b - h * 0.3}" width="6" height="${H}" fill="${fill}"/>`;
  }
  return s;
}

const art = {
  neon() {
    let floor = "";
    for (let i = 0; i < 16; i++) { const y = 640 + 360 * (i / 15) ** 2.2; floor += `<path d="M0 ${y}H1600" stroke-width="${1 + i * 0.12}"/>`; }
    for (let i = -30; i <= 30; i++) floor += `<path d="M${800 + i * 38} 640L${800 + i * 260} 1000"/>`;
    let bars = "";
    for (let i = 0; i < 7; i++) bars += `<rect x="500" y="${468 + i * 26}" width="600" height="${3 + i * 2}" fill="#2a0b4e"/>`;
    return svg(grad("sky", [0, "#07040f"], [0.45, "#1c0838"], [0.64, "#5a1168"]) + grad("sun", [0, "#ffd166"], [0.5, "#ff5d8f"], [1, "#c026d3"]) + glow("g", "#ff2bd6", 0.55) + grad("fl", [0, "#2a0b4e"], [1, "#07040f"]) + '<clipPath id="disc"><circle cx="800" cy="480" r="191"/></clipPath>',
      sky + stars(260, 520) + '<circle cx="800" cy="500" r="430" fill="url(#g)"/><circle cx="800" cy="480" r="190" fill="url(#sun)"/>' + '<g clip-path="url(#disc)">' + bars + "</g>"
      + ridge(610, 70, 0.9, "#1a0730") + '<rect y="640" width="1600" height="360" fill="url(#fl)"/><g stroke="#ff2bd6" opacity=".75" fill="none">' + floor + "</g>");
  },
  forest() {
    return svg(grad("sky", [0, "#24473f"], [0.55, "#7fa58c"], [1, "#d6dcb4"]) + glow("g", "#fff3c4", 0.75) + grad("mist", [0, "#cfe0c3", 0], [1, "#cfe0c3", 0.35]),
      sky + '<circle cx="1120" cy="380" r="380" fill="url(#g)"/>' + ridge(470, 160, 0.5, "#5f8a77") + ridge(570, 130, 0.5, "#457061") + '<rect y="420" width="1600" height="260" fill="url(#mist)"/>'
      + pines(660, 90, 46, "#2f5749") + '<rect y="520" width="1600" height="280" fill="url(#mist)" opacity=".7"/>' + pines(770, 80, 34, "#1d3d33") + pines(900, 70, 24, "#0f2620"));
  },
  stars() {
    let band = "";
    for (let i = 0; i < 900; i++) { const t = rnd(), s = (rnd() + rnd() + rnd() - 1.5) * 210; band += `<circle cx="${(t * 1900 - 150 + s * 0.4).toFixed(1)}" cy="${(780 - t * 760 + s).toFixed(1)}" r="${(0.4 + rnd() * 0.9).toFixed(2)}" fill="#dfe6ff" opacity="${(0.15 + rnd() * 0.5).toFixed(2)}"/>`; }
    return svg(grad("sky", [0, "#050816"], [0.6, "#101c3f"], [1, "#2c3a6b"]) + glow("a", "#7c6cff", 0.32) + glow("b", "#ff9ec7", 0.2) + glow("c", "#4cc9f0", 0.2),
      sky + '<g transform="rotate(-25 800 420)"><ellipse cx="620" cy="430" rx="760" ry="170" fill="url(#a)"/><ellipse cx="980" cy="410" rx="430" ry="110" fill="url(#b)"/><ellipse cx="330" cy="470" rx="380" ry="120" fill="url(#c)"/></g>' + band + stars(420, 820)
      + ridge(790, 210, 0.75, "#0c1430") + ridge(880, 120, 0.7, "#060a1c"));
  },
  sakura() {
    let bloom = "", petals = "";
    const flower = (x, y, r, c) => { let s = ""; for (let i = 0; i < 5; i++) s += `<ellipse cx="${x}" cy="${y - r * 0.62}" rx="${r * 0.42}" ry="${r * 0.62}" transform="rotate(${i * 72 + r * 7} ${x} ${y})" fill="${c}"/>`; return s + `<circle cx="${x}" cy="${y}" r="${r * 0.2}" fill="#e2557f"/>`; };
    const pink = ["#ffd3e0", "#ffc0d3", "#ffe6ee", "#ffb1c8"];
    const branch = "M1640 90C1380 120 1240 60 1040 170S760 210 640 300M1240 105C1180 200 1100 260 1010 330M1460 110C1420 230 1350 290 1330 400";
    for (const [x, y, sp, n] of [[1040, 170, 90, 26], [760, 235, 70, 18], [640, 300, 45, 10], [1010, 330, 60, 16], [1240, 110, 90, 24], [1330, 400, 60, 16], [1470, 120, 110, 30], [1120, 240, 60, 12], [1400, 270, 60, 14]]) for (let i = 0; i < n; i++) bloom += flower(x + (rnd() - 0.5) * sp * 2, y + (rnd() - 0.5) * sp * 1.3, 15 + rnd() * 15, pink[(rnd() * 4) | 0]);
    for (let i = 0; i < 60; i++) { const x = rnd() * W, y = 250 + rnd() * 720; petals += `<ellipse cx="${x}" cy="${y}" rx="${4 + rnd() * 6}" ry="${3 + rnd() * 3}" transform="rotate(${rnd() * 180} ${x} ${y})" fill="${pink[(rnd() * 4) | 0]}" opacity="${0.5 + rnd() * 0.5}"/>`; }
    return svg(grad("sky", [0, "#e9b7cb"], [0.6, "#e6a9bd"], [1, "#d58fae"]) + glow("g", "#fff", 0.5), sky + '<circle cx="420" cy="360" r="420" fill="url(#g)"/>' + ridge(800, 130, 0.4, "#c97f9f") + ridge(890, 90, 0.4, "#b56a8d")
      + `<path d="${branch}" fill="none" stroke="#6b3b45" stroke-width="13" stroke-linecap="round"/>` + bloom + petals);
  },
  dunes() {
    const dune = (y, a, b, light, dark) => `<path d="M0 ${y}C${a} ${y - 190} ${b} ${y + 90} 1600 ${y - 90}V1000H0Z" fill="${light}"/><path d="M${a} ${y - 78}C${a + 190} ${y - 40} ${b} ${y + 80} 1600 ${y - 90}V1000H${a - 200}C${a + 60} ${y + 150} ${a + 120} ${y + 40} ${a} ${y - 78}Z" fill="${dark}" opacity=".55"/>`;
    return svg(grad("sky", [0, "#3b2a55"], [0.35, "#a34d62"], [0.62, "#f29a5f"], [1, "#ffd08a"]) + glow("g", "#fff0c2", 0.9), sky + '<circle cx="1090" cy="500" r="300" fill="url(#g)"/><circle cx="1090" cy="500" r="62" fill="#fff4d8"/>'
      + dune(640, 420, 1000, "#c8714c", "#8d4245") + dune(760, 700, 1150, "#a8523f", "#6d2f3b") + dune(910, 380, 900, "#7a3638", "#45202f"));
  },
};

const NAV = ["back", "forward", "reload"];
const SKINS = [
  ["Neon Night", "A synthwave sunset, with a pink glow around your tabs.", ["dark", "neon", "retro"], { theme: "dark", accent: "#ff2bd6", bgDark: "#0d0718", fgDark: "#f7eaff", iconColor: "#c58cff", gradient: true, gradientFrom: "#7a1cff", gradientTo: "#ff2bd6", gradientAngle: 170, glow: 75, framePattern: "grid", newTabLook: "image", activeStyle: "fill" }, "neon"],
  ["Red Core", "Black, sharp and red. For playing.", ["dark", "gaming", "neon"], { theme: "dark", accent: "#fa1e4e", bgDark: "#0e0c12", fgDark: "#f5f1f4", iconColor: "#fa5c7c", glow: 60, framePattern: "lines", corners: "square", tabShape: "square", activeStyle: "outline", newTabLook: "own", ntFrom: "#3a0716", ntTo: "#0e0c12", tint: 60 }],
  ["Deep Forest", "Pines in the morning mist.", ["dark", "nature", "calm"], { theme: "dark", accent: "#7fc79b", bgDark: "#12211c", fgDark: "#e6f0e6", iconColor: "#9cc3ab", gradient: true, gradientFrom: "#2f5749", gradientTo: "#5f8a77", newTabLook: "image" }, "forest"],
  ["Stargazer", "The Milky Way over the mountains.", ["dark", "space", "calm"], { theme: "dark", accent: "#8f9dff", bgDark: "#0a0f22", fgDark: "#e8ecff", iconColor: "#a9b3ea", framePattern: "stars", glow: 25, newTabLook: "image" }, "stars"],
  ["Sakura", "Cherry blossom, soft and pink.", ["light", "cute", "nature"], { theme: "light", accent: "#d6447a", bgLight: "#fdeff4", fgLight: "#4a2433", iconColor: "#b5557a", tint: 120, corners: "custom", cornerRadius: 16, tabShape: "pill", newTabLook: "image" }, "sakura"],
  ["Dunes", "The desert just before dark.", ["dark", "nature", "colourful"], { theme: "dark", accent: "#f29a5f", bgDark: "#241722", fgDark: "#fdeede", iconColor: "#dd9c7c", gradient: true, gradientFrom: "#a34d62", gradientTo: "#f29a5f", gradientAngle: 200, newTabLook: "image" }, "dunes"],
  ["Lagoon", "Clear water, from shallow to deep.", ["dark", "calm", "colourful"], { theme: "dark", accent: "#2dd4bf", bgDark: "#06222b", fgDark: "#e2fbf8", iconColor: "#7fd8d0", framePattern: "waves", gradient: true, gradientFrom: "#0ea5b7", gradientTo: "#1d4ed8", newTabLook: "own", ntFrom: "#0b6f80", ntTo: "#071a3a", tabShape: "pill", activeStyle: "fill" }],
  ["Paper and Ink", "Like a good book: serif letters, no fuss.", ["light", "calm", "minimal"], { theme: "light", accent: "#8a3b2a", bgLight: "#f4ecdb", fgLight: "#2e261c", iconColor: "#7a6a53", tint: 30, font: "serif", tabShape: "underline", newTabLook: "paper", corners: "custom", cornerRadius: 4 }],
  ["Terminal", "Green letters on black, all in one width.", ["dark", "retro", "minimal"], { theme: "dark", accent: "#3dff8a", bgDark: "#050a07", fgDark: "#b9f7cf", iconColor: "#4fc27c", tint: 20, font: "mono", corners: "square", tabShape: "square", activeStyle: "outline", density: "compact", glow: 30, newTabLook: "dots" }],
  ["Candy", "Sweet and bright.", ["light", "cute", "colourful"], { theme: "light", accent: "#a63df0", bgLight: "#fbf0ff", fgLight: "#3b1d52", iconColor: "#c04fd0", gradient: true, gradientFrom: "#ff8ac6", gradientTo: "#7cc7ff", gradientAngle: 150, corners: "custom", cornerRadius: 18, tabShape: "pill", activeStyle: "fill", newTabLook: "own", ntFrom: "#ffc2e2", ntTo: "#bfe3ff", density: "roomy" }],
  ["Fjord", "Cool grey-blue that stays out of your way.", ["dark", "calm", "minimal"], { theme: "dark", accent: "#88b4d8", bgDark: "#232a35", fgDark: "#e4eaf1", iconColor: "#93a4b8", tint: 50, newTabLook: "gradient", activeStyle: "flat" }],
  ["Arcade", "Orange on purple. Brings tabs across the top.", ["dark", "gaming", "retro"], { theme: "dark", accent: "#ff9f1c", bgDark: "#1d1036", fgDark: "#fff3df", iconColor: "#c79bff", glow: 45, framePattern: "dots", newTabLook: "own", ntFrom: "#5b21b6", ntTo: "#1d1036", tabShape: "classic", layout: "top", barHeight: 48, toolbarTop: NAV, toolbarBottom: ["claude", "music", "downloads", "extensions", "settings"] }],
];

(async () => {
  const b = await chromium.launch();
  const page = await b.newPage({ viewport: { width: W, height: H } });
  const shot = (quality) => page.screenshot({ type: "jpeg", quality });
  for (const [name, about, tags, look, picture] of SKINS) {
    const id = name.toLowerCase().replace(/[^a-z0-9]+/g, "-");
    const dir = path.join(OUT, id);
    fs.mkdirSync(dir, { recursive: true });
    const order = Object.keys(JSON.parse(fs.readFileSync(path.join(OUT, "rules.json"), "utf8")).look);
    const sorted = Object.fromEntries(order.filter((k) => k in look).map((k) => [k, look[k]]));
    fs.writeFileSync(path.join(dir, "skin.json"), JSON.stringify({ format: 1, id, name, by: "Seek", about, tags, look: sorted, picture: !!picture, added: "2026-12-23" }, null, 2) + "\n");
    if (!picture) continue;
    const pic = art[picture]();
    await page.setViewportSize({ width: W, height: H });
    await page.setContent(`<body style="margin:0">${pic}</body>`);
    fs.writeFileSync(path.join(dir, "picture.jpg"), await shot(82));
    await page.setViewportSize({ width: 480, height: 300 });
    await page.setContent(`<body style="margin:0;zoom:.3">${pic}</body>`);
    fs.writeFileSync(path.join(dir, "small.jpg"), await shot(80));
  }
  await b.close();
})();
