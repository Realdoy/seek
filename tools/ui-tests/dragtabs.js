// Dragging tabs with a real mouse: onto another one makes a group, the edges and gaps move it.
const { chromium, start, calls, clear, settle, check, done } = require("./lib.js");
const SHOTS = process.env.SHOTS;
(async () => {
  const b = await chromium.launch();
  const open = async (layout, extra = {}) => {
    const got = await start(b, { layout, settings: extra, area: layout === "top" ? [8, 46, 1264, 746] : null });
    await got.page.evaluate(() => {
      const t = __state.tabs[1], names = ["News", "Recipes", "Maps", "Mail", "Music"];
      __state.groups = [{ id: 50, space: 1, name: "Work", color: "#30a46c", collapsed: false }];
      __state.tabs = [{ ...t, id: 9, title: "Pin", pinned: true }, ...names.map((title, i) => ({ ...t, id: i + 1, title, url: `https://s${i + 1}.example/`, group: i === 2 || i === 3 ? 50 : null }))];
      __emit("tabs", JSON.parse(JSON.stringify(__state)));
    });
    await settle(got.page);
    return got;
  };
  for (const [layout, extra] of [["side", {}], ["side", { iconTabs: true }], ["top", {}]]) {
    const { page, errors } = await open(layout, extra);
    const name = `${layout}${extra.iconTabs ? " icons" : ""}`, list = layout === "top" ? "#strip-tabs" : "#tabs";
    const across = name !== "side";
    // Drags tab `id` to a part (0 to 1) of tab `to`; `act` looks before letting go.
    const drag = async (id, to, part, act) => {
      await clear(page);
      const from = await page.locator(`${list} [data-id="${id}"]`).boundingBox(), r = await page.locator(to).boundingBox();
      await page.mouse.move(from.x + from.width / 2, from.y + from.height / 2);
      await page.mouse.down();
      const x = across ? r.x + r.width * part : r.x + r.width / 2, y = across ? r.y + r.height / 2 : r.y + r.height * part;
      await page.mouse.move(x - 6, y, { steps: 3 }); await page.mouse.move(x, y, { steps: 3 });
      await page.waitForTimeout(60);
      if (act) await act();
      await page.mouse.up(); await settle(page);
      check(!(await page.locator(".drop-before, .drop-after, .drop-into, .dragging").count()), `${name}: no mark stays behind`);
      const l = await page.evaluate(() => __log.filter((c) => ["group_onto", "group_set", "move_tab", "detach_tab"].includes(c.cmd)).map((c) => [c.cmd, c.args]));
      return JSON.stringify(l);
    };
    const row = (id) => `${list} [data-id="${id}"]`;
    const is = (got, cmd, args, what) => check(got === JSON.stringify(cmd ? [[cmd, args]] : []), `${name}: ${what} (${got})`);
    const move = (id, before, group, pinned = false) => ({ id, before, pinned, setGroup: true, group });

    is(await drag(1, row(2), 0.5, async () => {
      check(await page.locator(row(2) + ".drop-into").count() === 1, `${name}: the tab underneath lights up`);
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name.replace(" ", "-")}-onto.png` });
    }), "group_onto", { tab: 1, onto: 2 }, "the middle of a loose tab makes a group");
    is(await drag(1, row(3), 0.5), "group_onto", { tab: 1, onto: 3 }, "the middle of a grouped tab joins its group");
    is(await drag(5, row(1), 0.1, async () => { check(await page.locator(row(1) + ".drop-before").count() === 1, `${name}: a line before it`); }), "move_tab", move(5, 1, null), "the front edge puts it before");
    is(await drag(5, row(1), 0.9, async () => {
      check(await page.locator(row(1) + ".drop-after").count() === 1, `${name}: a line after it`);
      if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name.replace(" ", "-")}-after.png` });
    }), "move_tab", move(5, 2, null), "the back edge puts it after");
    is(await drag(1, row(3), 0.9), "move_tab", move(1, 4, 50), "between two tabs of a group: into it");
    is(await drag(3, row(4), 0.6), "move_tab", move(3, 5, 50), "in its own group it only changes place");
    is(await drag(3, row(5), 0.9), "move_tab", move(3, null, null), "after a loose tab: out of its group");
    is(await drag(1, row(1), 0.7), null, null, "let go on itself: nothing");
    if (layout === "side") is(await drag(1, '[data-group-head="50"]', 0.5), "group_set", { tab: 1, group: 50 }, "a group's name still takes it in");
    is(await drag(1, `${list === "#tabs" ? "#pins" : list} [data-id="9"]`, 0.5), "move_tab", move(1, 9, null, true), "onto a pin: pinned");
    check(!errors.length, `${name}: ${errors.join()}`);
    await page.close();
  }
  await b.close();
  done();
})();
