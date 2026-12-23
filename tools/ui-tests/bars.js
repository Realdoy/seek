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
  for (const [layout, extra] of [["island", {}], ["island", { islandTop: true }], ["side", { folded: true }], ["side", {}]]) {
    const under = extra.islandTop, out = layout === "island" || extra.folded;
    const { page, errors } = await start(b, { layout, size: [820, 560], area: [8, 8, 804, 544], settings: extra });
    const name = `${layout} ${JSON.stringify(extra)}`;
    await page.evaluate(() => __emit("permission", { id: 9, tabId: 1, host: "a.example", kind: "camera", what: "use your camera", choices: ["once", "always", "block"] }));
    await settle(page);
    const on = await calls(page, "ask_bar");
    if (!out) { check(!on.length, `${name}: the column shows the question itself`); await page.close(); continue; }
    check(on.length === 1 && on[0].on, `${name}: the page makes room for a question`);
    await page.evaluate((u) => __emit("layout", u ? [8, 8, 804, 498] : [8, 54, 804, 498]), under);
    const box = await page.locator("#ask-bar .prompt").boundingBox();
    check(box && (under ? box.y >= 506 : box.y + box.height <= 54) && box.y >= 0 && box.y + box.height <= 560, `${name}: it is in sight (${JSON.stringify(box)})`);
    if (layout === "island") check(box.x + box.width <= 820 - 122, `${name}: clear of the window buttons`);
    await page.waitForTimeout(400); // a card takes no click in its first half second
    await page.click("#ask-bar .btn.primary"); await settle(page);
    check((await calls(page, "permission_answer")).length === 1, `${name}: and can be answered`);
    check((await calls(page, "ask_bar")).at(-1).on === false && await page.locator("#ask-bar").isHidden(), `${name}: then the page has its room back`);
    check(!errors.length, errors.join());
    await page.close();
  }
  {
    const { page } = await start(b, { layout: "top", size: [820, 560], area: [8, 8, 804, 544], settings: { barAutohide: true } });
    const out = () => page.evaluate(() => document.documentElement.classList.contains("peek"));
    await page.evaluate(() => __emit("permission", { id: 9, tabId: 1, host: "a.example", kind: "camera", what: "use your camera", choices: ["once", "block"] }));
    await settle(page); check(await out(), "a hidden top bar comes out with a question");
    await page.mouse.move(400, 20); await page.mouse.move(400, 300); await settle(page); check(await out(), "and stays until it's answered");
    await page.click("#t-prompts .btn.primary"); await settle(page); check(!(await out()), "then hides again");
    await page.close();
  }
  {
    // The app redraws the column when it gets the keyboard: between press and release.
    const { page } = await start(b, {});
    await page.evaluate(() => { __state.spaces.push({ id: 2, name: "Work", color: "#30a46c", icon: "" }); __state.tabs.push({ ...__state.tabs[1], id: 3, space: 2, title: "Third" }); __emit("tabs", JSON.parse(JSON.stringify(__state))); });
    const middle = async (sel) => {
      const r = await page.locator(sel).boundingBox();
      await page.mouse.move(r.x + r.width / 2, r.y + r.height / 2); await page.mouse.down({ button: "middle" });
      await page.evaluate(() => { __state.tabs[0].title += "."; __emit("tabs", JSON.parse(JSON.stringify(__state))); });
      await page.mouse.up({ button: "middle" }); await settle(page);
    };
    await middle('#tabs [data-id="2"]');
    check((await calls(page, "close_tab")).map((c) => c.id).join() === "2", "a middle click closes a tab, also when the column redraws");
    await middle('#spaces [data-space="2"]');
    check(/Close .Work. and its 1 tab/.test(await page.locator("#menu").innerText()), "and asks before closing a space with a tab");
    await page.keyboard.press("Escape"); await settle(page);
    await page.evaluate(() => __emit("close-space", { id: 2 })); await settle(page); // a middle click in the dock
    check(await page.locator("#menu").isVisible() && /Close .Work. and its 1 tab/.test(await page.locator("#menu").innerText()), "the dock's middle click asks the same");
    check(!(await calls(page, "delete_space")).length, "and closes nothing by itself");
    await page.keyboard.press("Escape"); await settle(page); await clear(page);
    await page.click('#spaces [data-space="2"]', { button: "right" }); await settle(page);
    await page.getByText("Delete space and its tabs").click(); await settle(page);
    check(/Close .Work./.test(await page.locator("#menu").innerText()), "deleting it from its menu asks too");
    check(!(await calls(page, "cover")).some((c) => !c.on && c.focus), "and the page doesn't take the keyboard from that question");
    await page.locator("#menu button").click(); await settle(page);
    check((await calls(page, "delete_space")).length === 1, "a yes deletes it");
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
