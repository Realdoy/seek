// Makes every Seek icon from the brand arrow (assets/logo/brand/arrow-white.svg):
// the white arrow on a near-black rounded tile, rendered by Chromium so edges are clean.
// Run: node tools/make_icons.js   (needs Playwright with Chromium)
// Writes assets/logo/seek-icon-1024.png, src-tauri/icons/*, ui/logo.png, site/logo.png, site/favicon.png.
const fs = require("fs"), path = require("path");
const { chromium } = require("playwright");
const root = path.join(__dirname, "..");
const ARROW = "M0 98 234 0 143 221 118 146 36 200 122 110 141 167 147 80Z"; // 234 x 221

// One tile. Small sizes get a fuller tile and a bigger arrow so it still reads at 16 px.
function tile(px) {
  const small = px <= 32;
  const S = 1024, m = small ? 24 : 40, r = small ? 200 : 210, w = S - 2 * m;
  const aw = w * (small ? 0.66 : 0.56), k = aw / 234, ah = 221 * k;
  const ax = (S - aw) / 2 - aw * 0.01, ay = (S - ah) / 2 + ah * 0.02;
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${px}" height="${px}" viewBox="0 0 ${S} ${S}">
<defs><linearGradient id="bg" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#2a2a2d"/><stop offset="1" stop-color="#0b0b0d"/></linearGradient>
<linearGradient id="rim" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#fff" stop-opacity=".22"/><stop offset=".5" stop-color="#fff" stop-opacity=".06"/><stop offset="1" stop-color="#fff" stop-opacity=".03"/></linearGradient></defs>
<rect x="${m}" y="${m}" width="${w}" height="${w}" rx="${r}" fill="url(#bg)"/>
${small ? "" : `<rect x="${m + 2}" y="${m + 2}" width="${w - 4}" height="${w - 4}" rx="${r - 2}" fill="none" stroke="url(#rim)" stroke-width="4"/>`}
<path fill="#fff" transform="translate(${ax.toFixed(1)} ${ay.toFixed(1)}) scale(${k.toFixed(4)})" d="${ARROW}"/></svg>`;
}

function ico(frames) { // [{size, png}] -> .ico with PNG frames
  const head = Buffer.alloc(6 + 16 * frames.length);
  head.writeUInt16LE(0, 0); head.writeUInt16LE(1, 2); head.writeUInt16LE(frames.length, 4);
  let off = head.length;
  frames.forEach((f, i) => {
    const e = 6 + 16 * i;
    head.writeUInt8(f.size >= 256 ? 0 : f.size, e); head.writeUInt8(f.size >= 256 ? 0 : f.size, e + 1);
    head.writeUInt16LE(1, e + 4); head.writeUInt16LE(32, e + 6);
    head.writeUInt32LE(f.png.length, e + 8); head.writeUInt32LE(off, e + 12); off += f.png.length;
  });
  return Buffer.concat([head, ...frames.map((f) => f.png)]);
}

(async () => {
  const browser = await chromium.launch();
  const page = await browser.newPage();
  const cache = {};
  const render = async (px) => {
    if (cache[px]) return cache[px];
    await page.setViewportSize({ width: px, height: px });
    await page.setContent(`<html><body style="margin:0;background:transparent">${tile(px)}</body></html>`);
    return (cache[px] = await page.locator("svg").screenshot({ omitBackground: true }));
  };
  const out = { "assets/logo/seek-icon-1024.png": 1024, "src-tauri/icons/icon.png": 512, "src-tauri/icons/128x128.png": 128,
    "src-tauri/icons/32x32.png": 32, "ui/logo.png": 256, "site/logo.png": 256, "site/favicon.png": 64 };
  for (const [f, px] of Object.entries(out)) fs.writeFileSync(path.join(root, f), await render(px));
  const frames = [];
  for (const px of [16, 24, 32, 48, 64, 128, 256]) frames.push({ size: px, png: await render(px) });
  fs.writeFileSync(path.join(root, "src-tauri/icons/icon.ico"), ico(frames));
  fs.writeFileSync(path.join(root, "assets/logo/seek-icon.svg"), tile(1024));
  await browser.close();
})();
