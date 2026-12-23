// The Christmas and New Year looks: which one on which day, what they add, and
// that nothing of them stays when they're off. SHOTS=<folder> saves pictures.
const { chromium, check, done } = require("./lib.js");
const path = require("path"), fs = require("fs"), http = require("http");
// Served with Seek's own rules on what may load: the trees are masks, which don't work from file://.
const ui = path.join(__dirname, "../../ui");
const csp = JSON.parse(fs.readFileSync(path.join(__dirname, "../../src-tauri/tauri.conf.json"))).app.security.csp;
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml" };
const missing = [];
const server = http.createServer((q, r) => {
  const f = path.join(ui, decodeURIComponent(new URL(q.url, "http://x").pathname));
  if (!f.startsWith(ui) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) { if (/holiday/.test(q.url)) missing.push(q.url); return r.writeHead(404).end(); }
  r.writeHead(200, { "content-type": types[path.extname(f)] || "application/octet-stream", "content-security-policy": csp });
  fs.createReadStream(f).pipe(r);
});
let UI = "";
// A few pages at a time: quicker, without crowding the computer.
async function each(list, fn, at = 4) { const todo = [...list]; await Promise.all(Array.from({ length: at }, async () => { while (todo.length) await fn(todo.shift()); })); }
const shots = process.env.SHOTS;

(async () => {
  await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
  UI = `http://127.0.0.1:${server.address().port}/index.html`;
  const b = await chromium.launch();
  const errors = [];
  async function open(when, settings = {}, { page: onPage = false, size = [1280, 800], run = true, calm = false, area = null } = {}) {
    const page = await b.newPage({ viewport: { width: size[0], height: size[1] }, deviceScaleFactor: shots ? 2 : 1, reducedMotion: calm ? "reduce" : "no-preference" });
    page.on("pageerror", (e) => errors.push(e.message + " " + e.stack));
    if (run) await page.clock.install({ time: new Date(when) });
    else await page.clock.setFixedTime(new Date(when));
    await page.addInitScript({ path: path.join(__dirname, "stub.js") });
    await page.addInitScript(([s, onPage, area]) => {
      if (area) window.__area = area;
      Object.assign(window.__settings, { liquidGlass: false, holiday: "auto", holidayColors: true }, s);
      if (!onPage) window.__state.active = null;
      __state.tabs = ["Weather in Luxembourg", "Christmas market opening hours", "Gift ideas", "Train times"].map((title, i) => ({ ...__state.tabs[0], id: i + 1, title, url: `https://site${i}.example/`, state: "awake" }));
      __answers.newtab_image_get = () => "data:image/svg+xml," + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" width="1200" height="800"><rect width="1200" height="800" fill="#e8aecb"/></svg>');
      __answers.shortcuts_get = () => ({ list: ["Mail", "Maps", "News", "Music"].map((t) => ({ title: t, url: `https://${t.toLowerCase()}.example/` })) });
    }, [settings, onPage, area]);
    await page.goto(UI);
    if (run) await page.clock.runFor(1000); else await page.waitForTimeout(600);
    return page;
  }
  const look = (page) => page.evaluate(() => ({
    kind: ["christmas", "newyear"].filter((k) => document.documentElement.classList.contains("hol-" + k)).join(),
    parts: document.querySelectorAll('[class*="hol-"]:not(html, .hol-switch)').length,
    accent: document.documentElement.style.getPropertyValue("--space"),
    text: document.querySelector(".hol-greeting")?.textContent || "",
    logo: document.querySelectorAll("#empty .np-mark").length, snow: !!document.querySelector(".egg-snow"), fire: !!document.querySelector(".hol-fire"),
  }));

  await each([
    ["2026-11-30T12:00", "", ""], ["2026-12-01T00:00", "christmas", "24 days until Christmas"], ["2026-12-23T10:00", "christmas", "2 days until Christmas"],
    ["2026-12-24T10:00", "christmas", "It's Christmas Eve"], ["2026-12-25T10:00", "christmas", "Merry Christmas"], ["2026-12-26T23:00", "christmas", "Merry Christmas"],
    ["2026-12-27T10:00", "newyear", "5 days until 2027"], ["2026-12-30T10:00", "newyear", "2 days until 2027"], ["2026-12-31T10:15", "newyear", "13 h 45 min until 2027"],
    ["2027-01-01T10:00", "newyear", "Happy New Year 2027"], ["2027-01-03T23:00", "newyear", "Happy New Year 2027"], ["2027-01-04T10:00", "", ""],
  ], async ([when, kind, text]) => {
    const page = await open(when);
    const l = await look(page);
    check(l.kind === kind && (kind ? l.parts > 0 : l.parts === 0), `${when}: ${kind || "nothing"} (${JSON.stringify(l)})`);
    // A minute may pass while the page opens.
    check(l.text === text || (/min/.test(text) && /min until 2027/.test(l.text)), `${when}: says "${text}" (${l.text})`);
    check(l.snow === (kind === "christmas") && l.fire === (kind === "newyear"), `${when}: snow at Christmas, fireworks at New Year (${JSON.stringify(l)})`);
    await page.close();
  });

  { // Off, and back: nothing stays, and your own accent returns.
    const page = await open("2026-12-23T10:00");
    check((await look(page)).accent === "#c8323c", "the holiday's accent");
    for (const [patch, kind, accent] of [[{ holidayColors: false }, "christmas", "#5b6cff"], [{ holidayColors: true, skin: "neon" }, "christmas", "#5b6cff"], [{ skin: "", holiday: "newyear" }, "newyear", "#8f650a"], [{ holiday: "off" }, "", "#5b6cff"]]) {
      await page.evaluate((p) => { Object.assign(__settings, p); __emit("settings", { ...__settings }); }, patch);
      await page.clock.runFor(400);
      const l = await look(page);
      check(l.kind === kind && l.accent === accent && l.logo === 1 && (kind || l.parts === 0), `${JSON.stringify(patch)}: ${JSON.stringify(l)}`);
    }
    check(await page.evaluate(() => !__log.some((c) => c.cmd === "set_settings")), "nothing was written to the settings");
    await page.close();
  }
  { // The year turns while the new tab is open.
    const page = await open("2026-12-31T23:59:30");
    check(/^0:\d\d until 2027$/.test((await look(page)).text), "the last hour counts in seconds: " + (await look(page)).text);
    await page.clock.runFor(32000);
    check((await look(page)).text === "Happy New Year 2027", "midnight");
    check(/2027/.test(await page.evaluate(() => document.querySelector("#toast").textContent)), "a cheer at midnight");
    await page.close();
    const day = await open("2026-12-26T23:59:50");
    await day.clock.runFor(12000);
    check((await look(day)).kind === "newyear", "Christmas gives way to New Year with Seek open");
    await day.close();
  }
  { // A page in front: no canvas, and the lights come to rest.
    const page = await open("2026-12-28T10:00", {}, { page: true });
    check(!(await look(page)).fire, "no fireworks behind a page");
    await page.clock.runFor(20000);
    const busy = await page.evaluate(() => { let n = 0; const o = new MutationObserver((l) => (n += l.length)); document.querySelectorAll(".hol-lights").forEach((x) => o.observe(x, { attributes: true })); window.__n = () => n; });
    await page.clock.runFor(10000);
    check(await page.evaluate(() => __n() === 0 && !document.querySelector(".hol-lights:is(.one, .two)")), "the lights rest");
    await page.evaluate(() => { __state.active = null; __emit("tabs", JSON.parse(JSON.stringify(__state))); });
    await page.clock.runFor(500);
    check((await look(page)).fire, "fireworks once the new tab shows");
    await page.close();
  }
  { // Battery or less motion: still pictures.
    const page = await open("2026-12-28T10:00", {}, { calm: true });
    const l = await look(page);
    check(l.kind === "newyear" && !l.fire && l.parts > 0, "less motion: no fireworks");
    await page.close();
  }
  { // Liquid Glass over the night sky is dark, in the light theme too, and light again after.
    const page = await b.newPage({ viewport: { width: 1280, height: 800 } });
    await page.addInitScript({ path: path.join(__dirname, "stub.js") });
    await page.addInitScript(() => { window.chrome ||= {}; window.__state.active = null; Object.assign(__settings, { theme: "light", liquidGlass: true, holiday: "newyear" }); });
    await page.goto(UI);
    const glass = (dark) => page.waitForFunction((d) => { const f = document.querySelector("#big-field.glassed"); return f && f.classList.contains("glass-dark") === d; }, dark, { timeout: 8000 }).then(() => true, () => false);
    check(await glass(true), "glass on the night sky is dark, so its text can be read");
    await page.evaluate(() => { __settings.holiday = "off"; __emit("settings", { ...__settings }); });
    await page.waitForTimeout(400);
    check(await glass(false), "and follows the theme again after");
    await page.close();
  }
  { // A new tab and a column rearranged in edit mode: the hat follows the logo, the line the clock.
    const arrange = { side: { col: [{ i: ["address"] }, { i: ["settings", "claude", "music"] }, { i: ["tabs"] }, { i: ["spaces"] }], bar: [], size: {}, hide: [] },
      start: { mark: { ax: "c", x: -300, ay: "c", y: -100, s: 1.5 }, clock: { ax: "c", x: 200, ay: "c", y: -200 }, field: { ax: "c", x: 0, ay: "c", y: 0 }, tiles: { ax: "c", x: 0, ay: "c", y: 110 }, hint: { ax: "c", x: 0, ay: "c", y: 220 } } };
    const page = await open("2026-12-23T10:00", { arrange }, { run: false });
    const at = await page.evaluate(() => { const r = (s) => document.querySelector(s).getBoundingClientRect(), m = r(".np-mark"), h = r(".hol-hat"), c = r("#clock"), g = r(".hol-greeting");
      return { moved: document.documentElement.classList.contains("start-moved"), hat: Math.hypot(m.left - h.left, m.top - h.top), line: Math.abs(c.left + c.width / 2 - g.left - g.width / 2), under: g.top - c.bottom }; });
    check(at.moved && at.hat < 2 && at.line < 2 && at.under > 0 && at.under < 20, "follows a rearranged new tab: " + JSON.stringify(at));
    if (shots) await page.screenshot({ path: path.join(shots, "christmas-arranged.png") });
    await page.close();
  }
  { // The switch: off (snow too) and on again, from the corner, the right-click menu, Ctrl+K and Settings.
    const page = await open("2026-12-23T10:00");
    const is = async (on, what) => { await page.clock.runFor(500); const l = await look(page); check((l.kind === "christmas") === on && l.snow === on && (await page.locator(".hol-switch").getAttribute("aria-checked")) === String(on), `${what}: ${on ? "on" : "off"} (${JSON.stringify(l)})`); };
    await page.evaluate(() => { const set = __answers.set_settings; __answers.set_settings = (a) => { const s = set(a); setTimeout(() => __emit("settings", { ...__settings }), 1); return s; }; });
    await page.locator(".hol-switch").click(); await is(false, "corner");
    check(await page.evaluate(() => __settings.holiday === "off"), "it's saved");
    await page.locator(".hol-switch").click(); await is(true, "corner");
    check(await page.evaluate(() => __settings.holiday === "auto"), "on again goes by date");
    await page.locator("#empty").click({ button: "right", position: { x: 700, y: 120 } });
    await page.clock.runFor(300);
    await page.getByText("Turn off the Christmas look").click(); await is(false, "right-click");
    await page.evaluate(() => Seek.eggFor("christmas").run()); await is(true, "Ctrl+K");
    await page.evaluate(() => Seek.openPanel("settings", "look"));
    await page.clock.runFor(500);
    check(await page.evaluate(() => /Christmas/.test(document.querySelector("#overlay .group .opt").textContent)), "first in Appearance while it's the season");
    await page.evaluate(() => document.querySelector("#overlay .group .opt .switch").click()); await is(false, "Settings");
    await page.close();
    const july = await open("2026-07-10T10:00");
    check(await july.locator(".hol-switch").count() === 0 && !(await july.evaluate(() => Seek.eggFor("christmas"))), "no switch out of season");
    await july.close();
  }
  { // The settings.
    const page = await open("2026-12-23T10:00");
    await page.evaluate(() => Seek.openPanel("settings", "look"));
    await page.clock.runFor(500);
    await page.evaluate(() => [...document.querySelectorAll(".opt .seg button")].find((x) => x.textContent === "New Year" && x.closest(".seg")).click());
    await page.clock.runFor(500);
    check(await page.evaluate(() => __settings.holiday === "newyear"), "Settings picks a look");
    await page.close();
  }

  if (shots) {
    const bar = [8, 46, 1264, 746];
    const sky = () => { const e = document.querySelector("#empty"), r = e.getBoundingClientRect(); for (const [x, y] of [[.17, .24], [.82, .22], [.66, .13], [.35, .15]]) e.dispatchEvent(new MouseEvent("click", { clientX: r.left + r.width * x, clientY: r.top + r.height * y })); };
    const settings = () => { Seek.openPanel("settings", "look"); setTimeout(() => [...document.querySelectorAll(".opt")].find((o) => /Christmas and New Year/.test(o.textContent)).scrollIntoView({ block: "center" }), 400); };
    await each([
      ["christmas-light", "2026-12-23T16:32", { theme: "light" }, { wait: 13500 }], ["christmas-picture", "2026-12-23T11:41", { theme: "light", newTabLook: "image" }], ["christmas-off", "2026-12-23T11:41", { theme: "light", holiday: "off" }], ["christmas-dark", "2026-12-24T18:04", { theme: "dark" }, { wait: 13500 }],
      ["christmas-top", "2026-12-23T16:32", { theme: "dark", layout: "top" }, { area: bar }], ["christmas-glass", "2026-12-23T16:32", { theme: "dark", liquidGlass: true }],
      ["christmas-settings", "2026-12-23T16:32", { theme: "light" }, { act: settings }], ["christmas-small", "2026-12-23T16:32", { theme: "light" }, { size: [900, 540] }],
      ["newyear-light", "2026-12-28T20:15", { theme: "light", liquidGlass: true }, { wait: 9500, act: sky, after: 2700 }], ["newyear-dark", "2026-12-31T22:48", { theme: "dark" }, { wait: 9500, act: sky, after: 2700 }],
      ["newyear-top", "2026-12-31T22:48", { theme: "dark", layout: "top" }, { area: bar, act: sky, after: 2700 }],
    ], async ([name, when, set, opt = {}]) => {
      const page = await open(when, set, { ...opt, run: false });
      await page.waitForTimeout(opt.wait || 3000);
      if (opt.act) { await page.evaluate(opt.act); await page.waitForTimeout(opt.after || 1200); }
      await page.screenshot({ path: path.join(shots, name + ".png") });
      await page.close();
    }, 3);
  }
  check(!missing.length, "missing pictures: " + missing.join());
  check(!errors.length, [...new Set(errors)].join(" | "));
  await b.close();
  server.close();
  done();
})();
