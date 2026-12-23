// Full screen (F11): the key works whatever is open, and the column and bar tuck away and come back.
const { chromium, start, calls, clear, settle, check, done } = require("./lib.js");
(async () => {
  const b = await chromium.launch();
  const open = async (o) => {
    const p = await start(b, o);
    await p.page.evaluate(() => { const k = { rows: [{ id: "full-screen", label: "Full screen", group: "", keys: ["F11"] }], fixed: [], map: { 122: "full-screen", [75 | 256]: "switcher", [188 | 256]: "settings" } }; __answers.keys_get = () => k; __emit("keys", k); });
    return p;
  };
  const pressed = async (page) => { await clear(page); await page.keyboard.press("F11"); return (await calls(page, "full_screen")).length; };
  {
    const { page, errors } = await open({});
    check(await pressed(page) === 1, "a page's column");
    for (const [name, f] of [["the command bar", () => Seek.openPalette("tabs")], ["Settings", () => Seek.openPanel("settings")], ["edit mode", () => Seek.edit.start()]]) {
      await page.evaluate(() => Seek.closeOverlay && Seek.closeOverlay(true)); await settle(page);
      await page.evaluate(f); await settle(page);
      check(await pressed(page) === 1, name);
    }
    check(!errors.length, errors.join()); await page.close();
  }
  {
    const { page } = await open({ url: "?window=settings" });
    check(await pressed(page) === 1, "the Settings window");
    await page.evaluate(() => { const c = document.createElement("i"); c.className = "keychip rec"; document.body.append(c); });
    check(await pressed(page) === 0, "not while recording a new key");
    await page.close();
  }
  for (const layout of ["side", "top", "sidetop", "pagebar", "arc", "island"]) {
    const { page, errors } = await open({ layout });
    const seen = () => page.evaluate(() => ["#column", "#topbar"].map((s) => document.querySelector(s)).filter((e) => e.offsetParent || e.getClientRects().length).map((e) => e.id).join());
    const was = await seen();
    await page.evaluate(() => __emit("full-screen", true));
    check(await seen() === "", `${layout}: nothing beside the page (${await seen()})`);
    if (layout !== "island") {
      await clear(page);
      await page.hover(layout === "top" ? "#bar-strip" : "#fold-strip", { position: { x: 0, y: 300 * (layout !== "top") } }); await page.waitForTimeout(300);
      check(await seen() === was, `${layout}: the edge brings it back (${await seen()})`);
      check((await calls(page, "peek")).some((c) => c.on), `${layout}: and the page makes room`);
    }
    await page.evaluate(() => __emit("full-screen", false));
    check(await seen() === was && !(await page.evaluate(() => document.documentElement.classList.contains("peek"))), `${layout}: all back after`);
    check(!errors.length, errors.join()); await page.close();
  }
  await b.close(); done();
})();
