// Watching an agent: its cursor on the page (src-tauri/src/agent_cursor.js) and over the tab it goes to.
const { chromium, start, check, done } = require("./lib.js");
const fs = require("fs"), path = require("path");
const SHOTS = process.env.SHOTS;
const CURSOR = fs.readFileSync(path.join(__dirname, "../../src-tauri/src/agent_cursor.js"), "utf8").trim();
(async () => {
  const b = await chromium.launch();
  // The shadow root is closed: opened here so the test can look inside.
  const page = await b.newPage({ viewport: { width: 1000, height: 700 } });
  await page.clock.install();
  await page.addInitScript(() => { const a = Element.prototype.attachShadow; Element.prototype.attachShadow = function () { return (window.__root = a.call(this, { mode: "open" })); }; });
  await page.goto("data:text/html,<body style='height:3000px'><button id=b style='position:absolute;left:300px;top:200px'>Send</button><dialog id=d>Hello</dialog>");
  const run = (js) => page.evaluate(`${CURSOR}${js}`);
  const look = () => page.evaluate(() => { const p = __root.lastChild, r = p.getBoundingClientRect(); return { on: p.style.opacity !== "0" && !!r.width, text: p.lastChild.textContent, x: r.left, y: r.top, count: document.querySelectorAll("seek-agent-cursor").length }; });

  await run(`.stay(true).rest(.5,.5,"#d97757","Claude","reading example.com")`);
  let l = await look();
  check(l.on && l.text === "Claude \u00b7 reading example.com", "reading shows the cursor too");
  check(Math.abs(l.x - 497) < 3 && Math.abs(l.y - 347) < 4, `it is where it was on the last page (${l.x}, ${l.y})`);
  await page.clock.runFor(60000);
  l = await look();
  check(l.on && l.text === "Claude", "a minute of thinking: still there, with only its name");
  await page.clock.runFor(62000);
  check(!(await look()).on, "gone after two minutes");

  await run(`.stay(true).rest(.5,.5,"#d97757","Claude","")`);
  const at = await run(`.stay(true).at(document.querySelector("#b"),"#d97757","Claude","clicking",false)`);
  check(Array.isArray(at) && at[0] > 0.3 && at[0] < 0.4, `says where it went (${at})`);
  await page.evaluate(() => (document.body.innerHTML = "<dialog id=d>Hello</dialog>"));
  await page.clock.runFor(600);
  check((await look()).count === 1, "a page that builds itself anew keeps it");
  await page.evaluate(() => document.querySelector("#d").showModal());
  await run(`.stay(true).rest(.5,.5,"#d97757","Claude","waiting")`);
  check(await page.evaluate(() => document.querySelector("seek-agent-cursor").matches(":popover-open") && document.querySelector("#d").open), "in the top layer, and the page's dialog stays open");
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/dialog.png` });
  await page.evaluate(() => __seekCursor.hide());
  await run(`.stay(true).rest(.5,.5,"#d97757","Claude","x")`);
  check(await page.evaluate(() => getComputedStyle(document.querySelector("seek-agent-cursor")).display) === "none", "never on the agent's own screenshot");
  await page.evaluate(() => { __seekCursor.show(); __seekCursor.gone(); });
  check(!(await look()).on, "Stop takes it away");
  await run(`.stay(false).to(100,100,"#d97757","Claude","clicking",false)`);
  await page.clock.runFor(8100);
  check(!(await look()).on, "not watched: it fades after 8 seconds");

  for (const layout of ["side", "top"]) {
    const { page: ui, errors } = await start(b, { layout, area: layout === "top" ? [8, 46, 1264, 746] : null });
    await ui.evaluate(() => {
      const t = __state.tabs[1];
      __state.tabs = ["News", "Recipes", "Maps"].map((title, i) => ({ ...t, id: i + 1, title, url: `https://s${i + 1}.example/`, group: null }));
      __state.active = 1;
      __emit("tabs", JSON.parse(JSON.stringify(__state)));
    });
    await ui.waitForTimeout(250);
    await ui.evaluate(() => __emit("agent-goes", { tab: 3, color: "#d97757" }));
    await ui.waitForTimeout(400);
    const over = await ui.evaluate(() => {
      const c = document.querySelector(".agent-goes"), r = [...document.querySelectorAll('[data-id="3"]')].find((e) => e.getClientRects().length).getBoundingClientRect(), x = parseFloat(c?.style.left), y = parseFloat(c?.style.top);
      return !!c && x > r.left && x < r.right && y > r.top && y < r.bottom && getComputedStyle(c).pointerEvents === "none";
    });
    check(over, `${layout}: the cursor is over the tab it goes to`);
    if (SHOTS) await ui.screenshot({ path: `${SHOTS}/${layout}-tab.png` });
    await ui.waitForTimeout(900);
    check(!(await ui.locator(".agent-goes").count()), `${layout}: and leaves nothing behind`);
    await ui.evaluate(() => __emit("agent-goes", { tab: 99, color: "red;x" }));
    await ui.waitForTimeout(300);
    check(!errors.length, `${layout}: ${errors.join()}`);
    await ui.close();
  }
  await b.close();
  done();
})();
