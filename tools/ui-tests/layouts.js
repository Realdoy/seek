const t = require("./lib.js");
const { check, info, calls, clear, settle } = t;
// Page areas roughly as browser.rs lays them out (w, h: window size).
const AREAS = {
  side: (w, h) => [260, 8, w - 268, h - 16],
  sidetop: (w, h) => [260, 54, w - 268, h - 62],
  top: (w, h) => [8, 86, w - 16, h - 94],
  pagebar: (w, h) => [260, 54, w - 268, h - 62],
  arc: (w, h) => [260, 44, w - 268, h - 52],
  island: (w, h) => [0, 0, w, h],
  "island-top": (w, h) => [0, 0, w, h],
  folded: (w, h) => [8, 8, w - 16, h - 16],
  "hidden-bar": (w, h) => [8, 8, w - 16, h - 16],
  fullscreen: (w, h) => [0, 0, w, h],
};
const SET = {
  "island-top": { layout: "island", islandTop: true }, island: { layout: "island" }, folded: { layout: "side", folded: true },
  "hidden-bar": { layout: "top", barAutohide: true }, fullscreen: { layout: "side" },
};
(async () => {
  const browser = await t.chromium.launch();
  for (const [name, area] of Object.entries(AREAS)) for (const [w, h, density, theme] of [[1280, 800, "comfortable", "light"], [820, 560, "compact", "dark"]]) {
    const at = `${name} ${w}x${h} ${density}`;
    console.log("--", at);
    const s = { layout: name, density, theme, ...SET[name] };
    const a = area(w, h);
    const { page, errors } = await t.start(browser, { layout: s.layout, area: a, size: [w, h], settings: s });
    const open = async () => { await page.evaluate(() => __emit("panel", { panel: "settings" })); await page.waitForTimeout(260); };
    await open();
    check((await info(page)).panel, `${at}: opens`);
    const r = await page.locator("#overlay > .panel").boundingBox();
    check(r.x - a[0] >= 15 && a[0] + a[2] - (r.x + r.width) >= 15 && r.y - a[1] >= 15 && a[1] + a[3] - (r.y + r.height) >= 15, `${at}: room around the card ${JSON.stringify(r)} in ${a}`);
    if (name === "island") check(r.y + r.height <= h - 72 && r.y >= 46, `${at}: clear of the dock and window buttons`);
    if (name === "island-top") check(r.y >= 68, `${at}: clear of the top dock`);
    if (w === 1280) await page.screenshot({ path: `${t.S}/shot-${name}.png` });
    // Inside stays open.
    await page.mouse.click(r.x + r.width - 80, r.y + 100);
    await page.mouse.click(r.x + 60, r.y + 20);
    await settle(page);
    check((await info(page)).panel, `${at}: a click inside keeps it open`);
    // A drag that starts inside and ends outside keeps it open.
    await page.mouse.move(r.x + 80, r.y + 20); await page.mouse.down(); await page.mouse.move(a[0] + 5, a[1] + 5); await page.mouse.up();
    await settle(page);
    check((await info(page)).panel, `${at}: drag out keeps it open`);
    // Window buttons are not under anything.
    const blocked = await page.evaluate(() => [...document.querySelectorAll("[data-win]")].filter((b) => b.offsetParent).filter((b) => {
      const r = b.getBoundingClientRect(); const e = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return !(e && b.contains(e));
    }).length);
    const inArea = await page.evaluate((a) => [...document.querySelectorAll("[data-win]")].filter((b) => b.offsetParent).some((b) => { const r = b.getBoundingClientRect(); return r.right > a[0] && r.bottom > a[1] && r.x < a[0] + a[2] && r.y < a[1] + a[3]; }), a);
    check(!blocked || inArea, `${at}: ${blocked} window buttons covered`);
    // A click on the page's part only closes; the page shows after the fade.
    await clear(page);
    const t0 = await page.evaluate(() => performance.now());
    await page.mouse.click(a[0] + 6, a[1] + a[3] / 2);
    check(await page.evaluate(() => !!document.querySelector("#overlay.closing")), `${at}: fades`);
    check((await calls(page, "cover")).length === 0, `${at}: page not shown before the fade ends`);
    await settle(page);
    let c = await calls(page, "cover");
    check((await info(page)).overlay === null, `${at}: outside click closes`);
    check(c.length === 1 && c[0].on === false && c[0].at - t0 >= 100, `${at}: one cover off, after the fade ${JSON.stringify(c)}`);
    check((await calls(page, "shortcut")).length === 0 && (await calls(page, "open_url")).length === 0 && (await info(page)).overlay === null, `${at}: nothing underneath was activated`);
    // Esc.
    await open(); await page.keyboard.press("Escape"); await settle(page);
    check((await info(page)).overlay === null, `${at}: Esc closes`);
    // Toggle by the same shortcut / dock button.
    await open(); await open();
    check((await info(page)).overlay === null, `${at}: asking again closes`);
    // Toggle by the settings button, where it shows.
    const btn = page.locator("#open-settings");
    if (name !== "fullscreen" && await btn.isVisible()) {
      await btn.click(); await settle(page);
      check((await info(page)).panel, `${at}: button opens`);
      await btn.click(); await settle(page);
      check((await info(page)).overlay === null, `${at}: button closes`);
    }
    // A tab click closes it and switches, in one click.
    const row = page.locator("#tabs [data-id='2'], #strip-tabs [data-id='2']").filter({ visible: true }).first();
    if (name !== "fullscreen" && await row.count()) {
      await open(); await clear(page);
      await row.click(); await settle(page);
      check((await info(page)).overlay === null && (await calls(page, "select_tab")).some((c) => c.id === 2), `${at}: tab click closes and switches ${JSON.stringify(await info(page))}`);
    }
    // A tab chosen elsewhere (the Island's dock).
    await open();
    await page.evaluate(() => { __state.active = __state.active === 1 ? 2 : 1; __emit("tabs", JSON.parse(JSON.stringify(__state))); });
    await settle(page);
    check((await info(page)).overlay === null, `${at}: another tab in front closes it`);
    check(!errors.length, `${at}: errors ${errors.join(" | ")}`);
    await page.close();
  }
  await browser.close();
  t.done();
})();
