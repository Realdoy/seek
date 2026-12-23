const { chromium } = require("playwright");
const path = require("path");
const { pathToFileURL } = require("url");
const S = require("os").tmpdir(); // screenshots go here
const UI = pathToFileURL(path.join(__dirname, "../../ui/index.html")).href;
let fails = 0, passes = 0;
const check = (ok, what) => { if (ok) passes++; else { fails++; console.log("FAIL", what); } };
async function start(browser, { layout = "side", area, size = [1280, 800], settings = {}, url = "" } = {}) {
  const page = await browser.newPage({ viewport: { width: size[0], height: size[1] } });
  const errors = [];
  page.on("pageerror", (e) => errors.push(e.message + " @ " + String(e.stack).split("\n").slice(1, 3).join(" ")));
  page.on("console", (m) => m.type() === "error" && !/ERR_|net::/.test(m.text()) && errors.push(m.text()));
  await page.addInitScript({ path: path.join(__dirname, "stub.js") });
  await page.addInitScript(([s, a]) => { Object.assign(window.__settings, s); window.__area = a; }, [{ layout, holiday: "off", ...settings }, area || null]);
  await page.goto(UI + url);
  await page.waitForTimeout(150);
  return { page, errors };
}
const info = (page) => page.evaluate(() => ({ overlay: Seek.overlayOpen, menu: !!Seek.menuOpen, panel: !!document.querySelector("#overlay > .panel"), ask: !!document.querySelector("dialog[open]") }));
const calls = (page, cmd) => page.evaluate((c) => window.__log.filter((l) => l.cmd === c).map((l) => ({ ...l.args, at: l.at })), cmd);
const clear = (page) => page.evaluate(() => (window.__log.length = 0));
const settle = (page) => page.waitForTimeout(220);
module.exports = { chromium, start, info, calls, clear, settle, check, S, done: () => { console.log(`${passes} passed, ${fails} failed`); process.exit(fails ? 1 : 0); } };
