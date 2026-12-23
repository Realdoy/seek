// The dunes banner (site/art/dunes.svg + the logo and "Browse your way."), as pictures.
// Usage: node tools/make_banner.js   (needs Playwright)
//   site/og.jpg                          the picture shown when the website is shared
//   assets/banner/youtube-2560x1440.jpg  YouTube: the middle 1546x423 is what phones show, 2560x423 computers
//   assets/banner/banner-1800x720.jpg    everywhere else (Discord, X, ...)
const { chromium } = require("playwright");
const fs = require("fs"), path = require("path");
const root = path.join(__dirname, "..");
const read = f => fs.readFileSync(path.join(root, f), "utf8");
const uri = s => "data:image/svg+xml;base64," + Buffer.from(s).toString("base64");
// The grain is drawn at the picture's own size, so it stays fine on big ones.
const art = read("site/art/dunes.svg").replace('<rect width="1200" height="900" filter="url(#g)"/>', "");
const grain = '<svg xmlns="http://www.w3.org/2000/svg" width="100%" height="100%">' +
  read("site/art/dunes.svg").match(/<defs>[\s\S]*?<\/defs>/)[0] + '<rect width="100%" height="100%" filter="url(#g)"/></svg>';
const logo = read("site/art/lockup.svg");

// zoom: pixels per drawing unit; top: where the drawing starts; logo: width and top edge
const out = [
  { file: "site/og.jpg", w: 1200, h: 630, zoom: 1.2, top: -140, logoW: 520, logoY: 140 },
  { file: "assets/banner/youtube-2560x1440.jpg", w: 2560, h: 1440, zoom: 2.1334, top: -270, logoW: 500, logoY: 548,
    // sun and little arrow moved into the strip computers show
    move: [['cy="300" r="130"', 'cy="452" r="100"'], ["translate(880 250) rotate(4) scale(0.55)", "translate(772 408) rotate(4) scale(0.36)"]] },
  { file: "assets/banner/banner-1800x720.jpg", w: 1800, h: 720, zoom: 1.5, top: -255, logoW: 600, logoY: 135 },
];
(async () => {
  const b = await chromium.launch();
  for (const o of out) {
    const p = await b.newPage({ viewport: { width: o.w, height: o.h } });
    await p.setContent(`<style>body{margin:0;overflow:hidden;background:#f1d9c3}img{position:absolute}</style>
      <img src="${uri((o.move || []).reduce((s, [a, b]) => s.replace(a, b), art))}" style="width:${1200 * o.zoom}px;height:${900 * o.zoom}px;left:${(o.w - 1200 * o.zoom) / 2}px;top:${o.top}px">
      <img src="${uri(grain)}" style="inset:0;width:${o.w}px;height:${o.h}px">
      <img src="${uri(logo)}" style="width:${o.logoW}px;left:${(o.w - o.logoW) / 2}px;top:${o.logoY}px">`);
    await p.waitForFunction(() => [...document.images].every(i => i.complete && i.naturalWidth));
    const file = path.join(root, o.file);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    await p.screenshot({ path: file, type: "jpeg", quality: 88 });
    await p.close();
  }
  await b.close();
})();
