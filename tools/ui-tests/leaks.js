// Opening and closing everything many times must not leave listeners or nodes behind.
const { chromium, start, check, done } = require("./lib.js");
(async () => {
  const b = await chromium.launch();
  const { page, errors } = await start(b, {});
  const cdp = await page.context().newCDPSession(page);
  await cdp.send("Performance.enable");
  const count = async () => {
    for (let i = 0; i < 3; i++) await cdp.send("HeapProfiler.collectGarbage");
    const m = Object.fromEntries((await cdp.send("Performance.getMetrics")).metrics.map((x) => [x.name, x.value]));
    return { listeners: m.JSEventListeners, nodes: m.Nodes, heap: Math.round(m.JSHeapUsedSize / 1024) };
  };
  const round = {
    settings: async () => { for (const k of Object.keys(await page.evaluate(() => Object.fromEntries(Object.keys(Seek.pages).map((k) => [k, 1]))))) { await page.evaluate((x) => { Seek.openPanel("settings", x); }, k); await page.waitForTimeout(8); } await page.evaluate(() => Seek.closeOverlay(true)); },
    editor: async () => { await page.evaluate(() => { Seek.openPanel("settings", "profiles", "new"); }); await page.waitForTimeout(40); await page.evaluate(() => Seek.closeOverlay(true)); },
    menus: async () => { await page.evaluate(() => Seek.profileMenu()); await page.waitForTimeout(8); await page.evaluate(() => Seek.closeMenu()); },
    palette: async () => { await page.evaluate(() => Seek.openPalette("tabs")); await page.waitForTimeout(8); await page.evaluate(() => Seek.closeOverlay(true)); },
    panels: async () => { for (const p of ["history", "bookmarks", "downloads"]) { await page.evaluate((x) => { Seek.openPanel(x); }, p); await page.waitForTimeout(8); } await page.evaluate(() => Seek.closeOverlay(true)); },
    tabs: async () => page.evaluate(() => { for (let i = 0; i < 10; i++) { __state.tabs[1].title = "Page " + Math.random(); __emit("tabs", JSON.parse(JSON.stringify(__state))); } }),
    cards: async () => page.evaluate(() => { const id = (window.__n = (window.__n || 100) + 1); __emit("permission", { id, tabId: 1, host: "a.example", kind: "camera", what: "use your camera", choices: ["once", "block"] }); __emit("permission-gone", { ids: [id] }); }),
    looks: async () => page.evaluate(async () => { for (const layout of ["top", "arc", "sidetop", "side"]) { __settings.layout = layout; __emit("settings", { ...__settings }); } }),
  };
  for (const [name, f] of Object.entries(round)) {
    for (let i = 0; i < 4; i++) await f();
    await page.waitForTimeout(400);
    const a = await count();
    for (let i = 0; i < 12; i++) await f();
    await page.waitForTimeout(400);
    const z = await count();
    check(z.listeners - a.listeners < 12 && z.nodes - a.nodes < 60, `${name}: listeners ${a.listeners} -> ${z.listeners}, nodes ${a.nodes} -> ${z.nodes}, heap ${a.heap} -> ${z.heap} KB`);
  }
  check(!errors.length, [...new Set(errors)].join(" | "));
  await b.close();
  done();
})();
