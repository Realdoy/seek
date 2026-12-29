// What Seek draws on pages (the agent's cursor, where a link goes) next to a password extension's menu.
// Bitwarden brings its menu to the front again each time something else comes into the page's top layer, and
// after 7 times in 5 seconds it switches its menu off and shows an alert. BITWARDEN=<file> runs its own
// menu code (autofill-inline-menu-content.service.ts as plain JS, see status.md) instead of the count here.
const { chromium, check, done } = require("./lib.js");
const fs = require("fs"), path = require("path");
const read = (p) => fs.readFileSync(path.join(__dirname, "../../src-tauri", p), "utf8").trim();
const CURSOR = read("src/agent_cursor.js"), PILL = read("scripts/linkpill.js");
// Where Bitwarden looks: popovers and dialogs that come into the page, and their "toggle".
const EXTENSION = () => {
  const real = window.BitwardenMenu && new window.BitwardenMenu();
  const menu = document.createElement("x-menu"), seen = new WeakSet();
  let n = 0, since = Date.now();
  window.__front = 0;
  const others = () => [...document.querySelectorAll(":modal,:popover-open")].filter((e) => e !== menu);
  const front = () => {
    if (real) { window.__front += real.getUnownedTopLayerItems().length ? 1 : 0; return real.refreshTopLayerPosition(); }
    if (!others().length) return;
    menu.hidePopover(); menu.showPopover();
    window.__front++;
    if (Date.now() - since > 5000) { since = Date.now(); n = 0; } else if (n <= 5) n++; else alert("interferes");
  };
  const mine = (e) => e === menu || (real && real.isElementInlineMenu(e));
  const watch = (e) => {
    if (mine(e)) return;
    if (!seen.has(e)) { seen.add(e); e.addEventListener("toggle", (v) => v.newState === "open" && setTimeout(front, 100)); }
    front();
  };
  new MutationObserver((l) => {
    for (const m of l) {
      if (m.type === "attributes") { watch(m.target); continue; }
      for (const e of m.addedNodes) if (e.nodeType === 1) [e, ...e.querySelectorAll("*")].filter((x) => x.matches("[popover],dialog")).forEach(watch);
    }
  }).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ["popover"] });
  if (real) real.messageHandlers.appendAutofillInlineMenuToDom({ message: { overlayElement: "autofill-inline-menu-button" } });
  else { menu.popover = "manual"; document.body.append(menu); menu.showPopover(); }
  document.querySelectorAll("[popover],dialog").forEach(watch);
};
(async () => {
  const b = await chromium.launch();
  const open = async (modal) => {
    const page = await b.newPage({ viewport: { width: 1000, height: 700 } });
    page.alerts = 0;
    page.on("dialog", (d) => { page.alerts++; d.dismiss(); });
    await page.goto("data:text/html,<style>dialog::backdrop{background:gray}</style><body><dialog id=d style='width:600px;height:400px;background:navy'><input id=i></dialog><a href=x>1</a>");
    if (modal) await page.evaluate(() => { d.showModal(); i.focus(); });
    if (process.env.BITWARDEN) await page.evaluate(fs.readFileSync(process.env.BITWARDEN, "utf8"));
    await page.evaluate(EXTENSION);
    await page.waitForTimeout(300);
    await page.evaluate(() => (window.__front = 0));
    return page;
  };
  // Is something drawn at this spot, over the page's dialog and its backdrop?
  const spot = (page, x, y) => page.screenshot({ clip: { x, y, width: 12, height: 8 } });
  const over = async (page, clean, x, y) => !clean.equals(await spot(page, x, y));

  for (const modal of [true, false]) {
    const where = modal ? "in a dialog" : "on the page";
    let page = await open(modal), clean = await spot(page, 516, 302);
    for (let k = 0; k < 14; k++) {
      await page.evaluate(`${CURSOR}.stay(true).to(${450 + k * 5},300,"#d97757","Claude","typing",true)`);
      await page.waitForTimeout(200);
    }
    check(!page.alerts, `${where}: Claude at work, the extension warns`);
    check(!(await page.evaluate(() => __front)), `${where}: the cursor makes its menu jump`);
    await page.waitForTimeout(500);
    check(await over(page, clean, 516, 302), `${where}: the cursor is over it all`);
    await page.close();

    page = await open(modal);
    clean = await spot(page, 30, 676);
    for (let k = 0; k < 14; k++) {
      await page.evaluate(`(${PILL})("https://example.com/${k}")`);
      await page.waitForTimeout(200);
    }
    check(!page.alerts, `${where}: over 14 links, the extension warns`);
    check(!(await page.evaluate(() => __front)), `${where}: the link preview makes its menu jump`);
    check(await over(page, clean, 30, 676), `${where}: the link preview is over it all`);
    await page.evaluate(`(${PILL})("")`);
    await page.waitForTimeout(150);
    check(!(await over(page, clean, 30, 676)), `${where}: and goes`);
    await page.close();
  }
  await b.close();
  done();
})();
