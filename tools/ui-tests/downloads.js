// The Downloads button: always there, in every layout, with nothing downloaded too (SHOTS=<folder>).
const { chromium, start, settle, check, done } = require("./lib.js");
(async () => {
  const b = await chromium.launch();
  const shots = process.env.SHOTS;
  for (const layout of ["side", "top", "sidetop", "pagebar", "arc"]) for (const width of layout === "top" ? [640, 1280] : [180, 260]) {
    const size = layout === "top" ? [width, 700] : [1280, 700];
    const area = layout === "top" ? [8, 46, size[0] - 16, 646] : undefined;
    const { page, errors } = await start(b, { layout, size, area, settings: layout === "top" ? {} : { columnWidth: width } });
    const name = `${layout} ${width}`;
    const at = await page.evaluate(() => {
      const d = document.querySelector("#dl"), r = d.getBoundingClientRect(), home = d.parentElement.getBoundingClientRect(), dots = document.querySelector("#spaces");
      return { hidden: d.hidden, w: r.width, h: r.height, inside: r.left >= home.left - 1 && r.right <= home.right + 1, clipped: d.parentElement.scrollWidth - d.parentElement.clientWidth, dots: [dots.clientWidth, dots.scrollWidth] };
    });
    console.log(name, JSON.stringify(at));
    check(!at.hidden && at.w > 20 && at.h > 20 && at.inside && at.clipped <= 1, `${name}: the button shows, whole`);
    if (shots) await page.screenshot({ path: `${shots}/${layout}-${width}.png` });
    {
      await page.evaluate(() => document.querySelector("#dl").click()); await settle(page);
      const card = await page.evaluate(() => { const p = document.querySelector("#dlpop"), r = p.getBoundingClientRect(); return !p.hidden && r.left >= 0 && r.right <= innerWidth && r.bottom <= innerHeight && p.textContent; });
      check(/Nothing downloaded yet/.test(card), `${name}: pressed, it says nothing is downloaded yet`);
      if (shots) await page.screenshot({ path: `${shots}/${layout}-${width}-open.png` });
    }
    check(!errors.length, errors.join());
    await page.close();
  }
  {
    // Old downloads from days ago, then one finishing: the button stays through all of it.
    const { page } = await start(b);
    const shown = (list) => page.evaluate((l) => { __emit("downloads", l); return !document.querySelector("#dl").hidden; }, list);
    const file = { id: 1, name: "a.zip", url: "https://a.example/a.zip", path: "C:\\a.zip", total: 100, received: 100, state: "done", started: 1000 };
    check(await shown([file]), "an old download: there");
    check(await shown([file, { ...file, id: 2, received: 10, state: "in_progress" }]), "while one runs: there");
    check(await shown([]), "list cleared: still there");
    await page.close();
  }
  {
    const { page } = await start(b, { settings: { toolbarTop: ["back"], toolbarBottom: ["settings"] } });
    check(await page.evaluate(() => !document.querySelector("#dl").getClientRects().length), "taken out in Settings › Toolbar: stays out");
    await page.close();
  }
  // The Island's dock is a page of its own.
  for (const width of [320, 520, 521, 760]) for (const out of [false, true]) {
    const page = await b.newPage({ viewport: { width, height: 58 } });
    await page.addInitScript({ path: require("path").join(__dirname, "stub.js") });
    if (out) await page.addInitScript(() => Object.assign(window.__settings, { toolbarTop: ["back"], toolbarBottom: ["settings"] }));
    await page.goto(require("url").pathToFileURL(require("path").join(__dirname, "../../ui/dock.html")).href);
    await page.waitForTimeout(200);
    const at = await page.evaluate(() => { const d = document.querySelector("#dock"), x = d.querySelector('[title^="Downloads"]'), last = d.lastElementChild.getBoundingClientRect(); return { there: !!x, w: x && x.getBoundingClientRect().width, end: last.right }; });
    console.log("dock", width, out, JSON.stringify(at));
    check(at.there === !out && at.end <= width, `dock ${width}: ${out ? "taken out stays out" : "Downloads is in it"}, all fits`);
    if (!out) {
      if (shots) await page.screenshot({ path: `${shots}/dock-${width}.png` });
      await page.click('[title^="Downloads"]');
      check(await page.evaluate(() => __log.some((l) => l.cmd === "shortcut" && l.args.name === "downloads")), `dock ${width}: pressed, it opens Downloads`);
    }
    await page.close();
  }
  await b.close();
  done();
})();
