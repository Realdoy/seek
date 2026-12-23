// Edit mode: dragging, resizing, putting away, undo, cancel, keys, and what a
// broken or made-up arrangement does. SHOTS=<folder> saves pictures.
const { chromium, start, calls, clear, settle, check, done } = require("./lib.js");
const AREA = { side: [260, 8, 1012, 784], sidetop: [260, 46, 1012, 746], pagebar: [260, 46, 1012, 746], arc: [260, 44, 1012, 748], top: [8, 46, 1264, 746], island: [0, 0, 1280, 800] };
const shoot = async (page, name) => process.env.SHOTS && page.screenshot({ path: `${process.env.SHOTS}/${name}.png` });
const mid = async (page, sel) => { const b = await page.locator(sel).boundingBox(); return [b.x + b.width / 2, b.y + b.height / 2, b]; };
const part = (n) => `.ed-box[data-part="${n}"]`;
const drag = async (page, from, to, up = true) => {
  await page.mouse.move(...from); await page.mouse.down();
  for (let i = 1; i <= 6; i++) await page.mouse.move(from[0] + ((to[0] - from[0]) * i) / 6, from[1] + ((to[1] - from[1]) * i) / 6);
  await page.waitForTimeout(40);
  if (up) { await page.mouse.up(); await page.waitForTimeout(260); }
};
const lines = (page) => page.evaluate(() => [...document.querySelectorAll(".ar-line")].filter((l) => l.offsetHeight).map((l) => [...l.children].map((c) => c.id || c.className.split(" ")[0]).join(" ")));
const saved = (page) => page.evaluate(() => JSON.parse(JSON.stringify(window.__settings.arrange || {})));
const edit = async (page) => { await page.evaluate(() => Seek.edit.start()); await page.waitForTimeout(250); };
const box = (page, sel) => page.locator(sel).boundingBox();

(async () => {
  const b = await chromium.launch();
  // Every layout: opens, changes nothing by itself, everything has an outline, closes.
  for (const layout of Object.keys(AREA)) for (const density of ["comfortable", "compact"]) {
    const { page, errors } = await start(b, { layout, area: AREA[layout], settings: { density } });
    const at = `${layout} ${density}`;
    // Something in every part: empty ones get a place to grab in edit mode.
    await page.evaluate(() => { __state.tabs.push({ ...__state.tabs[1], id: 9, pinned: true }); __state.spaces.push({ id: 2, name: "Work", color: "#30a46c", icon: "" }); __emit("tabs", JSON.parse(JSON.stringify(__state))); });
    const before = await page.evaluate(() => ["#address", "#t-address", "#tabs", "#strip-tabs", "#open-settings", "#reload", "#new-tab", "#t-new", "#profile"].map((s) => { const r = document.querySelector(s).getBoundingClientRect(); return [s, r.x, r.y, r.width, r.height]; }));
    await edit(page);
    check(await page.locator("#edit").isVisible(), `${at}: opens`);
    const after = await page.evaluate((l) => l.map(([s]) => { const r = document.querySelector(s).getBoundingClientRect(); return [s, r.x, r.y, r.width, r.height]; }), before);
    for (const [i, r] of before.entries()) check(!r[3] || r.slice(1, r[0] === "#tabs" ? 4 : 5).every((v, k) => Math.abs(v - after[i][k + 1]) <= 8), `${at}: ${r[0]} doesn't jump when edit mode opens (${r.slice(1).map(Math.round)} to ${after[i].slice(1).map(Math.round)})`);
    check(await page.locator("#empty").isVisible(), `${at}: the new tab screen is there to edit`);
    check((await calls(page, "cover")).at(-1)?.on === true, `${at}: the page is out of the way`);
    if (layout !== "island") check(await page.locator(part("settings")).count() === 1 && await page.locator(part("tabs")).count() === 1, `${at}: its parts can be picked`);
    if (density === "comfortable") await shoot(page, `edit-${layout}`);
    await page.getByRole("button", { name: "Done" }).click(); await settle(page);
    check(!(await page.locator("#edit").count()) && !(await calls(page, "set_settings")).length, `${at}: only looking saves nothing`);
    check((await calls(page, "cover")).at(-1)?.on === false, `${at}: the page comes back`);
    check(!(await page.evaluate(() => document.documentElement.classList.contains("arranged"))), `${at}: Seek's own arrangement stays`);
    check(!errors.length, `${at}: ${errors.join()}`);
    await page.close();
  }
  {
    const { page, errors } = await start(b, { layout: "side", area: AREA.side });
    await edit(page);
    const was = await lines(page);
    // A button from the foot into the line of the address field.
    let to = await mid(page, part("address"));
    await drag(page, (await mid(page, part("settings"))).slice(0, 2), [to[2].x + to[2].width - 6, to[1]]);
    check((await lines(page)).includes("address open-settings"), `Settings sits beside the address (${await lines(page)})`);
    check((await saved(page)).side.col.some((l) => l.i.join() === "address,settings"), "and that is saved");
    // The address below the tabs, on a line of its own.
    to = await mid(page, part("tabs"));
    await drag(page, (await mid(page, part("address"))).slice(0, 2), [to[0], to[2].y + to[2].height - 8]);
    let now = await lines(page);
    check(now.indexOf("address") > now.findIndex((l) => /^tabs/.test(l)), `the address goes under the tabs (${now})`);
    await page.keyboard.press("Control+z"); await page.keyboard.press("Control+z"); await settle(page);
    check(JSON.stringify(await lines(page)) === JSON.stringify(was), "two undos put both back");
    await page.keyboard.press("Control+y"); await settle(page);
    check((await lines(page)).includes("address open-settings"), "redo moves it again");
    // Resizing.
    await page.click(part("address"));
    let h = await mid(page, ".ed-h.h-se");
    const a0 = await box(page, "#address");
    await drag(page, h.slice(0, 2), [h[0] - 60, h[1] + 20]);
    const a1 = await box(page, "#address");
    check(Math.abs(a1.width - (a0.width - 60)) < 4 && Math.abs(a1.height - (a0.height + 20)) < 3, `pulling the corner follows the pointer (${a0.width}x${a0.height} to ${a1.width}x${a1.height})`);
    const roundness = page.getByLabel("Address field: Roundness");
    await roundness.fill("20"); await settle(page);
    check(await page.evaluate(() => getComputedStyle(document.querySelector("#address")).borderTopLeftRadius) === "20px", "roundness follows its slider");
    const n = (await saved(page)).side.size.address;
    check(n.r === 20 && n.h === Math.round(a1.height), `sizes are saved (${JSON.stringify(n)})`);
    await page.keyboard.press("Control+z"); await settle(page);
    check((await saved(page)).side.size.address.r == null, "a slider is one step back");
    // A slider let go where it started: everything else still works.
    const sl = await box(page, '.ed-sliders input[aria-label="Address field: Roundness"]'), sy = sl.y + sl.height / 2;
    const at0 = await page.evaluate(() => { const i = document.querySelector('.ed-sliders input[aria-label="Address field: Roundness"]'); return (i.value - i.min) / (i.max - i.min); });
    const sx = sl.x + 8 + (sl.width - 16) * at0;
    await page.mouse.move(sx, sy); await page.mouse.down(); await page.mouse.move(sx + 40, sy, { steps: 4 }); await page.mouse.move(sx, sy, { steps: 4 }); await page.mouse.up(); await settle(page);
    const pos0 = await lines(page);
    await drag(page, (await mid(page, part("reload"))).slice(0, 2), await mid(page, part("address")).then((m) => [m[2].x + 6, m[1]]));
    check(JSON.stringify(await lines(page)) !== JSON.stringify(pos0), "after a slider goes back to where it was, dragging still works");
    await page.keyboard.press("Control+z"); await settle(page);
    // A button bigger.
    await page.click(part("settings"));
    h = await mid(page, ".ed-h.h-se");
    await drag(page, h.slice(0, 2), [h[0] + 16, h[1] + 16]);
    const sb = await box(page, "#open-settings");
    check(sb.width > 38 && sb.height > 38, `a button grows (${sb.width}x${sb.height})`);
    // Away, and back.
    const tray = await mid(page, ".ed-panel");
    await drag(page, (await mid(page, part("music"))).slice(0, 2), [tray[0], tray[2].y + tray[2].height - 20]);
    check(!(await page.locator("#music").isVisible()), "dropped on the panel, Music is put away");
    await drag(page, (await mid(page, part("tabs"))).slice(0, 2), [tray[0], tray[2].y + tray[2].height - 20]);
    check(await page.locator("#tabs").isVisible(), "the tabs can't be");
    await page.locator(".ed-tray .cz-chip", { hasText: "Music" }).click(); await settle(page);
    check(await page.locator("#music").isVisible(), "a click brings Music back");
    await page.keyboard.press("Delete"); await settle(page);
    check(!(await page.locator("#music").isVisible()), "Delete puts it away");
    const line1 = await mid(page, part("spacename"));
    await drag(page, (await mid(page, ".ed-tray .cz-chip >> text=Music")).slice(0, 2), [line1[2].x + 60, line1[1]]);
    check((await lines(page)).some((l) => /space-title/.test(l) && /music/.test(l)), `or it's dragged out to a new place (${await lines(page)})`);
    // The column.
    const e = await mid(page, ".ed-edge.col");
    await drag(page, [e[0], 400], [e[0] + 70, 400]);
    check((await calls(page, "set_settings")).at(-1).patch.columnWidth === 330, "the sidebar gets wider");
    check(Math.abs((await box(page, "#stage")).x - 330) < 2, "and the page beside it follows");
    await page.evaluate(() => { window.__area = [330, 8, 942, 784]; });
    const e2 = await mid(page, ".ed-edge.col");
    await drag(page, [e2[0], 400], [1100, 400]);
    check((await calls(page, "set_settings")).at(-1).patch.columnRight === true && (await box(page, "#column")).x > 900, "dragged across, it changes sides");
    await shoot(page, "edit-changed");
    // Keys.
    await page.click(part("newtab")); await page.keyboard.press("ArrowDown"); await settle(page);
    now = await lines(page);
    check(now.findIndex((l) => /new-tab/.test(l)) === now.findIndex((l) => /^tabs/.test(l)) + 1, `arrow keys move a part (${now})`);
    await clear(page); await page.keyboard.press("Control+t"); await page.keyboard.press("x"); await settle(page);
    check(!(await calls(page, "shortcut")).length && !(await page.locator(".palette").count()), "Seek's shortcuts wait until edit mode is done");
    // Cancel.
    await page.getByRole("button", { name: "Cancel" }).click(); await settle(page);
    await page.locator("dialog").getByRole("button", { name: "Undo them" }).click(); await settle(page);
    check(!Object.keys(await saved(page)).length && !(await page.locator("#edit").count()), "Cancel puts back everything from before");
    check(!(await page.evaluate(() => document.documentElement.classList.contains("arranged"))) && await page.locator("#address").isVisible(), "on screen too");
    check(!errors.length, errors.join());
    await page.close();
  }
  {
    // Between the bar and the column, and what still works afterwards.
    const { page, errors } = await start(b, { layout: "sidetop", area: AREA.sidetop });
    await edit(page);
    const bar = await box(page, "#topbar");
    await drag(page, (await mid(page, part("claude"))).slice(0, 2), [bar.x + 14, bar.y + 22]);
    check(await page.evaluate(() => document.querySelector("#claude").parentElement.id) === "topbar", "a button goes from the column to the bar");
    await drag(page, (await mid(page, part("address"))).slice(0, 2), (await mid(page, part("spacename"))).slice(0, 2).map((v, i) => v - (i ? 12 : 0)));
    check(await page.locator("#address").isVisible() && !(await page.locator("#t-address").isVisible()), "the address goes from the bar to the column");
    await drag(page, (await mid(page, part("profile"))).slice(0, 2), [bar.x + 300, bar.y + 22]);
    check(await page.locator("#t-profile").isVisible() && !(await page.locator("#profile").isVisible()), "the profile picture goes up there");
    await page.getByRole("button", { name: "Done" }).click(); await settle(page);
    await clear(page);
    await page.click("#claude"); await page.click("#address"); await settle(page);
    check((await calls(page, "open_claude")).length === 1 && await page.locator(".palette").count() === 1, "moved parts still do their job");
    await page.keyboard.press("Escape"); await settle(page);
    await page.evaluate(() => { __settings.layout = "side"; __emit("settings", { ...__settings }); }); await settle(page);
    check(!(await page.evaluate(() => document.documentElement.classList.contains("arranged"))) && await page.evaluate(() => document.querySelector("#claude").parentElement.className === "foot"), "another layout is as Seek made it");
    await page.evaluate(() => { __settings.layout = "sidetop"; __emit("settings", { ...__settings }); }); await settle(page);
    check(await page.evaluate(() => document.querySelector("#claude").parentElement.id) === "topbar", "and this one comes back as you left it");
    await page.evaluate(() => { __settings.minimalist = true; __emit("settings", { ...__settings }); }); await settle(page);
    check(!(await page.locator("#claude").isVisible()) && await page.locator("#open-settings").isVisible(), "minimalist still hides the rest");
    check(!errors.length, errors.join());
    await page.close();
  }
  {
    // The new tab screen.
    const { page, errors } = await start(b, { layout: "side", area: AREA.side, settings: { newTabLook: "gradient" } });
    await edit(page);
    const clock = await mid(page, "#clock"), field = await box(page, "#big-field");
    await drag(page, clock.slice(0, 2), [420, 120]);
    const c = await mid(page, "#clock");
    check(Math.abs(c[0] - 420) < 3 && Math.abs(c[1] - 120) < 3, `the clock goes where you let go (${c.slice(0, 2)})`);
    const f2 = await box(page, "#big-field");
    check(Math.abs(f2.x - field.x) < 2 && Math.abs(f2.y - field.y) < 2, "and nothing else moves");
    let h = await mid(page, ".ed-h.h-se");
    await drag(page, h.slice(0, 2), [h[0] + 60, h[1] + 30]);
    check((await box(page, "#clock")).width > clock[2].width * 1.3, "its corner makes it bigger");
    await drag(page, (await mid(page, part("start:field"))).slice(0, 2), [768, 640]);
    check(Math.abs((await mid(page, "#big-field"))[0] - 766) < 2, "it catches on the middle");
    const fb = await box(page, "#big-field"), pb = await box(page, ".ed-panel");
    check(pb.y > fb.y + fb.height || pb.y + pb.height < fb.y, "the panel gets out of its way");
    const cb = await box(page, "#clock"), sb = await box(page, "#stage");
    check(cb.x >= sb.x && cb.y >= sb.y, `grown near the edge, it stays whole (${JSON.stringify(cb)})`);
    await shoot(page, "edit-start");
    await page.click(part("start:mark")); await page.keyboard.press("Delete"); await page.waitForTimeout(1300);
    check(!(await page.locator(".np-mark").isVisible()), "parts of it can be put away too");
    await page.click(part("start:field")); await page.keyboard.press("Delete"); await page.waitForTimeout(1300);
    await page.keyboard.press("Control+z"); await page.keyboard.press("Control+z"); await settle(page);
    check(await page.locator(".np-mark").isVisible() && await page.locator("#big-field").isVisible(), "and come back");
    const at = (await saved(page)).start.clock;
    check(at.ax === "l" && at.ay === "t", `near a corner it holds on to that corner (${JSON.stringify(at)})`);
    await page.getByRole("button", { name: "Done" }).click(); await settle(page);
    await page.evaluate(() => { __state.active = null; __emit("tabs", JSON.parse(JSON.stringify(__state))); __emit("layout", [260, 8, 560, 500]); }); await settle(page);
    const s = await box(page, "#stage"), all = await page.evaluate(() => ["#clock", "#big-field", ".np-mark"].map((q) => { const r = document.querySelector(q).getBoundingClientRect(); return [r.left + r.width / 2, r.top + r.height / 2]; }));
    check(all.every(([x, y]) => x > s.x && x < s.x + s.width && y > s.y && y < s.y + s.height), "in a small window everything is still in sight");
    await page.evaluate(() => Seek.edit.putBack()); await settle(page);
    check(!(await page.evaluate(() => document.documentElement.classList.contains("start-moved"))), "Ctrl+K can put it all back");
    check(!errors.length, errors.join());
    await page.close();
  }
  // Whatever is in the setting, the interface works and can't be lost.
  const junk = [null, 5, "x", [], { side: 5 }, { side: { col: "x", bar: 3, size: [], hide: {} } }, { side: { col: [null, { i: [1, null, "nope", "__proto__", "constructor"] }], hide: ["tabs", "settings", "win"] } },
    { side: { col: [{ i: ["tabs", "tabs", "address"], a: "\"><img>" }], size: { address: { w: 1e9, h: -5, r: "1px;}" }, tabs: { h: null }, settings: { w: 9999, h: 9999 } } } }, { start: { clock: { x: 1e12, y: "a", s: 99 }, evil: {} } },
    JSON.parse('{"__proto__":{"side":{}},"start":{"field":{"w":5,"h":5000}}}')];
  for (const [i, arrange] of junk.entries()) {
    const { page, errors } = await start(b, { layout: "side", area: AREA.side, settings: { arrange } });
    for (const sel of ["#open-settings", "#tabs", "#column .win"]) {
      const r = await box(page, sel);
      check(r && r.width > 10 && r.x >= 0 && r.x + r.width <= 261 && r.y >= 0 && r.y + r.height <= 800, `junk ${i}: ${sel} is in reach (${JSON.stringify(r)})`);
    }
    await edit(page); await page.getByRole("button", { name: "Done" }).click(); await settle(page);
    check(!errors.length, `junk ${i}: ${errors.join()}`);
    await page.close();
  }
  // A skin can't squeeze the address away, whatever it puts beside it.
  {
    const rest = ["back", "forward", "reload", "win", "pins", "spacename", "profile", "newtab", "nowplaying", "settings", "claude", "music", "downloads", "extensions", "spaces", "newspace"];
    const big = Object.fromEntries(rest.map((n) => [n, { w: 1200, h: 72, s: 64 }]));
    const cases = [["side", "#address", { col: [{ i: [...rest, "address"] }, { i: ["tabs"] }], size: big }], ["side", "#address", { col: [{ i: ["address", "tabs"] }], size: { tabs: { w: 100 } } }], ["side", "#address", { col: [{ i: ["address"] }], size: { address: { w: 15 } } }],
      ["top", "#t-address", { bar: ["tabs", ...rest, "address"], size: { ...big, tabs: { w: 2400 } } }], ["top", "#t-address", { bar: ["address"], size: { address: { w: 80 }, tabs: { w: 2400 } } }]];
    for (const [i, [layout, sel, m]] of cases.entries()) for (const columnWidth of [180, 260]) {
      const { page } = await start(b, { layout, area: AREA[layout], settings: { arrange: { [layout]: m }, columnWidth } });
      const r = await page.evaluate((q) => { const x = document.querySelector(q), h = x.querySelector(".host").getBoundingClientRect(), hit = document.elementFromPoint(h.left + h.width / 2, h.top + h.height / 2); return { w: Math.round(h.width), l: h.left, r: h.right, seen: x.contains(hit) }; }, sel);
      check(r.w >= 60 && r.seen && r.l >= 0 && r.r <= (layout === "side" ? columnWidth : 1280), `squeezed ${i} at ${columnWidth}: the address can still be read (${JSON.stringify(r)})`);
      await page.close();
    }
  }
  {
    // A narrow column, folded; right-click; the Settings pages.
    const { page, errors } = await start(b, { layout: "side", area: [8, 8, 1264, 784], settings: { folded: true, columnWidth: 180 } });
    await page.mouse.move(600, 400);
    await edit(page);
    check(await page.locator("#column").isVisible(), "a hidden sidebar comes out for edit mode");
    await page.keyboard.press("Escape"); await settle(page);
    check(!(await page.locator("#column").isVisible()) && !(await page.locator("#edit").count()), "Esc leaves, and it hides again");
    await page.evaluate(() => { __settings.folded = false; __emit("settings", { ...__settings }); __emit("layout", [180, 8, 1092, 784]); }); await settle(page);
    await page.mouse.click(90, 500, { button: "right" }); await settle(page);
    await page.locator("#menu").getByText("Edit mode").click(); await page.waitForTimeout(250);
    check(await page.locator("#edit").count() === 1, "right-click on the sidebar opens it");
    for (const p of ["back", "forward", "reload", "claude"]) { const t = await mid(page, part("address")); await drag(page, (await mid(page, part(p))).slice(0, 2), [t[2].x + 8, t[1]]); }
    const over = await page.evaluate(() => [...document.querySelectorAll("#column .here")].filter((x) => x.offsetWidth && x.getBoundingClientRect().right > 181).map((x) => x.id || x.className));
    check(!over.length, `however much goes on a line, it stays inside a narrow column (${over})`);
    await page.getByRole("button", { name: "Done" }).click(); await settle(page);
    await page.evaluate(() => Seek.openPanel("settings", "toolbar")); await page.waitForTimeout(250);
    check(await page.getByText("You arranged this layout in edit mode").isVisible(), "Settings says who arranges the buttons");
    await page.getByRole("button", { name: "Use Seek's" }).click(); await page.waitForTimeout(250);
    check(await page.locator(".cz-zones").count() === 1 && !(await page.evaluate(() => document.documentElement.classList.contains("arranged"))), "and can take it back");
    await page.locator(".panel").getByRole("button", { name: "Edit mode" }).click(); await page.waitForTimeout(250);
    check(await page.locator("#edit").count() === 1 && !(await page.locator(".panel").count()), "its button opens edit mode");
    check(!errors.length, errors.join());
    await page.close();
  }
  await b.close();
  done();
})();
