// Draws the pictures of the extensions made for Seek: node tools/extensions/make_icons.js
const { chromium } = require("playwright");
const path = require("path");
const LOOKS = {
  "no-shorts": ["#ff5a5f", "#d6336c", '<rect x="44" y="26" width="40" height="76" rx="10"/><path d="M57 52v24l20-12z" fill="#fff" stroke="none"/><path d="M26 102 102 26"/>'],
  "video-speed": ["#5b8cff", "#3b5bdb", '<path d="M30 90a42 42 0 1 1 68 0"/><path d="M64 68 84 44"/><circle cx="64" cy="68" r="5" fill="#fff"/>'],
  "site-notes": ["#ffc14d", "#f08c00", '<path d="M36 26h56v52L74 102H36z"/><path d="M92 78H74v24M50 46h28M50 62h20"/>'],
  "copy-anywhere": ["#38c793", "#0c8f6b", '<rect x="50" y="50" width="48" height="50" rx="9"/><path d="M36 78h-1a7 7 0 0 1-7-7V35a7 7 0 0 1 7-7h34a7 7 0 0 1 7 7v1"/>'],
};
(async () => {
  const browser = await chromium.launch(), page = await browser.newPage({ viewport: { width: 128, height: 128 } });
  for (const [name, [from, to, lines]] of Object.entries(LOOKS)) {
    await page.setContent(`<style>body{margin:0}</style><svg xmlns="http://www.w3.org/2000/svg" width="128" height="128" viewBox="0 0 128 128"><defs><linearGradient id="g" x2="0" y2="1"><stop stop-color="${from}"/><stop offset="1" stop-color="${to}"/></linearGradient></defs><rect width="128" height="128" rx="30" fill="url(#g)"/><g fill="none" stroke="#fff" stroke-width="8" stroke-linecap="round" stroke-linejoin="round">${lines}</g></svg>`);
    await page.screenshot({ path: path.join(__dirname, "../../extensions", name, "files/icon.png"), omitBackground: true });
  }
  await browser.close();
})();
