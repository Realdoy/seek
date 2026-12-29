// Tries the extensions made for Seek in Chromium: node tools/extensions/try.js (SHOTS=<folder> saves pictures)
const { chromium } = require("playwright");
const http = require("http"), fs = require("fs"), os = require("os"), path = require("path");
const SHOP = path.join(__dirname, "../../extensions"), SHOTS = process.env.SHOTS;
let failed = 0;
const check = (ok, what) => { console.log((ok ? "ok    " : "FAIL  ") + what); if (!ok) failed++; };
const wait = (ms) => new Promise((ok) => setTimeout(ok, ms));
const PAGE = `<title>A page</title><body style="user-select:none" oncopy="return false"><p id=p>Words to copy</p><audio id=a></audio>
<script>document.addEventListener("contextmenu", (e) => { window.heard = true; e.preventDefault(); });</script>`;
(async () => {
  const server = http.createServer((_, res) => res.end(PAGE)).listen(0), dir = fs.mkdtempSync(path.join(os.tmpdir(), "seek-try-"));
  const own = ["no-shorts", "video-speed", "site-notes", "copy-anywhere"].map((n) => path.join(SHOP, n, "files")).join(",");
  const browser = await chromium.launchPersistentContext(dir, { channel: "chromium", args: [`--disable-extensions-except=${own}`, `--load-extension=${own}`] });
  const site = `http://127.0.0.1:${server.address().port}/`, page = await browser.newPage();
  await browser.route("https://www.youtube.com/**", (r) => r.fulfill({ contentType: "text/html", body: `<title>yt</title><ytd-guide-entry-renderer><a title="Shorts" href="/shorts/">S</a></ytd-guide-entry-renderer><ytd-guide-entry-renderer id=home><a title="Home" href="/">H</a></ytd-guide-entry-renderer><ytd-rich-item-renderer id=short><a href="/shorts/abcdefghijk">x</a></ytd-rich-item-renderer><ytd-rich-item-renderer id=video><a href="/watch?v=1">y</a></ytd-rich-item-renderer>` }));
  await page.goto("https://www.youtube.com/");
  const seen = await page.evaluate(() => ["#home", "#video", "#short", "ytd-guide-entry-renderer"].map((s) => getComputedStyle(document.querySelector(s)).display !== "none"));
  check(seen.join() === "true,true,false,false", "No Shorts: they're gone, the rest stays");
  await page.goto("https://www.youtube.com/shorts/abcdefghijk").catch(() => {}); await wait(500);
  check(page.url() === "https://www.youtube.com/watch?v=abcdefghijk", "No Shorts: a link to one opens as a video");

  // The IDs Chromium gave them, from its own page.
  const list = await browser.newPage(); await list.goto("chrome://extensions");
  const ids = await list.evaluate(() => new Promise((ok) => chrome.management ? chrome.management.getAll((l) => ok(Object.fromEntries(l.map((x) => [x.name, x.id])))) : chrome.developerPrivate.getExtensionsInfo((l) => ok(Object.fromEntries(l.map((x) => [x.name, x.id]))))));
  await list.close();
  check(Object.keys(ids).length === 4, "all four load: " + Object.keys(ids));
  // As in Seek, the popup is told which page is in front (extpopup.js).
  const popup = async (name) => {
    const p = await browser.newPage(); await p.setViewportSize({ width: 270, height: 380 });
    p.on("pageerror", (e) => check(false, `${name}: ${e.message}`));
    await p.addInitScript((url) => { if (chrome.tabs) chrome.tabs.query = async () => [{ url }]; }, site);
    await p.goto(`chrome-extension://${ids[name]}/popup.html`); await wait(200);
    return p;
  };
  const shot = (p, n) => SHOTS && p.screenshot({ path: path.join(SHOTS, `own-${n}.png`) });

  await page.goto(site);
  let p = await popup("Video Speed");
  await p.click("button >> text=1.5×"); await wait(200);
  await shot(p, "speed");
  await page.evaluate(() => a.dispatchEvent(new Event("play")));
  check(await page.evaluate(() => a.playbackRate) === 1.5, "Video Speed: 1.5 at once");
  await page.reload(); await page.evaluate(() => a.dispatchEvent(new Event("play")));
  check(await page.evaluate(() => a.playbackRate) === 1.5, "Video Speed: still after a reload");
  await p.click("button >> text=/^1×$/"); await wait(200);
  check(await page.evaluate(() => a.playbackRate) === 1, "Video Speed: back to normal");
  await p.close();

  p = await popup("Site Notes");
  await p.fill("#text", "Remember <b>this</b>"); await wait(100); await p.close();
  p = await popup("Site Notes");
  check(await p.inputValue("#text") === "Remember <b>this</b>" && await p.textContent("#site") === "127.0.0.1", "Site Notes: kept for this site");
  await shot(p, "notes");
  await p.evaluate(() => chrome.storage.local.set({ "note:other.example": "Other" })); await p.reload(); await wait(200);
  await p.click("summary"); await p.click("#list button");
  check(await p.inputValue("#text") === "Other", "Site Notes: others can be opened");
  await p.fill("#text", ""); await wait(100);
  check(JSON.stringify(await p.evaluate(() => chrome.storage.local.get(null))) === JSON.stringify({ "note:127.0.0.1": "Remember <b>this</b>" }), "Site Notes: an empty one goes, the right one");
  await p.close();

  await page.bringToFront();
  const locked = () => page.evaluate(() => { window.heard = false; const e = new MouseEvent("contextmenu", { bubbles: true, cancelable: true }); window.p.dispatchEvent(e); return [getComputedStyle(window.p).userSelect, e.defaultPrevented, window.heard]; });
  check((await locked()).join() === "none,true,true", "Copy Anywhere: does nothing until you say so");
  p = await popup("Copy Anywhere"); await p.click("#on"); await wait(200); await shot(p, "copy");
  check((await locked()).join() === "text,false,false", "Copy Anywhere: allowed here");
  await page.reload(); await wait(200);
  check((await locked()).join() === "text,false,false", "Copy Anywhere: still after a reload");
  await p.click("#on"); await wait(200);
  check((await locked()).join() === "none,true,true", "Copy Anywhere: and off again");
  await browser.close(); server.close(); fs.rmSync(dir, { recursive: true, force: true });
  process.exit(failed ? 1 : 0);
})().catch((e) => { console.error(e); process.exit(1); });
