// Top bar: hover card, narrow windows, and Slim bar's hidden toolbar.
const { chromium, start, calls, clear, settle, check, done } = require("./lib.js");
(async () => {
  const b = await chromium.launch();
  const bar = (w) => ({ layout: "top", size: [w, 600], area: [8, 46, w - 16, 546] });
  for (const w of [640, 760, 1280]) {
    const { page, errors } = await start(b, bar(w));
    const room = await page.evaluate(() => document.querySelector("#strip-tabs").getBoundingClientRect().width);
    check(room >= 150, `top ${w}: the tabs have room (${room})`);
    check(!errors.length, errors.join());
    await page.close();
  }
  {
    const { page } = await start(b, { ...bar(1280), settings: { tabPreviews: true } });
    const ids = await page.evaluate(() => [...document.querySelectorAll("#strip-tabs [data-id]")].map((r) => [Number(r.dataset.id), Number(r.dataset.id) === Seek.state.active]));
    const front = ids.find((x) => x[1]), other = ids.find((x) => !x[1]);
    const rest = async (id) => { await page.mouse.move(640, 400); await clear(page); await page.hover(`#strip-tabs [data-id="${id}"]`); await page.waitForTimeout(700); };
    const covers = async () => (await calls(page, "cover")).filter((c) => c.on).length;
    await rest(front[0]); check(!(await covers()), "resting on the tab you're on leaves the page alone");
    await rest(other[0]); check(await covers(), "resting on another tab shows its card");
    await page.evaluate(() => { Seek.state.tabs.find((t) => t.id === Seek.state.active).audible = true; });
    await rest(other[0]); check(!(await covers()), "no card while the page plays sound");
    await page.evaluate(() => { Seek.state.tabs.find((t) => t.id === Seek.state.active).audible = false; });
    await page.mouse.move(640, 400); await clear(page);
    await page.click(`#strip-tabs [data-id="${other[0]}"]`); await page.mouse.move(...Object.values(await page.evaluate((i) => { const r = document.querySelector(`#strip-tabs [data-id="${i}"]`).getBoundingClientRect(); return [r.left + 30, r.top + 12]; }, other[0])));
    await page.waitForTimeout(700); check(!(await covers()), "no card on a tab just clicked");
    await page.close();
  }
  for (const layout of ["top", "side"]) {
    const { page } = await start(b, { ...bar(760), layout });
    const list = layout === "top" ? "#strip-tabs" : "#tabs";
    const seen = () => page.evaluate((l) => { const a = document.querySelector(l).getBoundingClientRect(), r = document.querySelector(l + " .active").getBoundingClientRect(); return r.left >= a.left - 2 && r.right <= a.right + 2 && r.top >= a.top - 2 && r.bottom <= a.bottom + 2; }, list);
    const go = (i) => page.evaluate((n) => { __state.active = 900 + n; __emit("tabs", JSON.parse(JSON.stringify(__state))); }, i);
    await page.evaluate(() => { const t = __state.tabs.find((x) => !x.pinned && x.space === __state.activeSpace); for (let i = 0; i < 40; i++) __state.tabs.push({ ...t, id: 900 + i, group: null }); });
    await go(39); check(await seen(), `${layout}: the last of many tabs is in sight when you switch to it`);
    await go(0); check(await seen(), `${layout}: and so is the first`);
    if (layout === "top") {
      const at = () => page.evaluate(() => document.querySelector("#strip-tabs").scrollLeft);
      await page.hover("#strip-tabs .active"); const was = await at();
      await page.mouse.wheel(0, 300); await page.waitForTimeout(100); const now = await at();
      check(now > was + 200, `the wheel scrolls the tabs (${was} to ${now})`);
      await page.evaluate(() => { __state.tabs[0].title = "New title"; __emit("tabs", JSON.parse(JSON.stringify(__state))); });
      check(await at() === now, "a page's new title doesn't scroll them back");
    }
    await page.close();
  }
  {
    // The page moves down when the bar comes out, as browser.rs lays it out.
    const { page } = await start(b, { layout: "arc", area: [260, 8, 1012, 784], settings: { barAutohide: true } });
    await page.evaluate(() => new MutationObserver(() => setTimeout(() => window.__emit && window.__emit("layout", document.documentElement.classList.contains("peek") ? [260, 44, 1012, 748] : [260, 8, 1012, 784]), 30)).observe(document.documentElement, { attributes: true, attributeFilter: ["class"] }));
    await page.mouse.move(700, 300); await page.mouse.move(700, 3); for (let i = 0; i < 30; i++) { await page.mouse.move(700 + (i % 2), 3); await page.waitForTimeout(50); }
    const flips = (await calls(page, "peek")).length;
    check(flips === 1, `Slim bar comes out once and stays (${flips} changes)`);
    await page.mouse.move(700, 20); await settle(page);
    check(await page.evaluate(() => document.documentElement.classList.contains("peek")), "Slim bar stays while pointed at");
    await page.mouse.move(700, 300); await settle(page);
    check(!(await page.evaluate(() => document.documentElement.classList.contains("peek"))), "and goes when the pointer leaves");
  }
  await b.close();
  done();
})();
