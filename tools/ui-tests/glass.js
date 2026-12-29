// Liquid Glass on Seek's floating surfaces, over a stand-in page. Served with Seek's own CSP.
// SHOTS=<folder> also saves pictures of it.
const { chromium, check, done, settle } = require("./lib.js");
const fs = require("fs"), path = require("path"), http = require("http");
const ui = path.join(__dirname, "../../ui");
const csp = JSON.parse(fs.readFileSync(path.join(__dirname, "../../src-tauri/tauri.conf.json"))).app.security.csp;
const types = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".png": "image/png", ".svg": "image/svg+xml" };
const server = http.createServer((q, r) => {
  const f = path.join(ui, decodeURIComponent(new URL(q.url, "http://x").pathname));
  if (!f.startsWith(ui) || !fs.existsSync(f) || fs.statSync(f).isDirectory()) return r.writeHead(404).end();
  r.writeHead(200, { "content-type": types[path.extname(f)] || "application/octet-stream", "content-security-policy": csp });
  fs.createReadStream(f).pipe(r);
});
const PAGE = `<body style="margin:0;font:17px/1.6 Georgia;background:#fff;color:#1a1a1a"><div style="height:250px;background:linear-gradient(120deg,#0b3d6b,#2b8ccf 45%,#ffb36b 80%,#f2643d)"></div>
  <div style="padding:22px 60px"><h1 style="font-size:38px;margin:0 0 10px">Glaciers in the Alps are shrinking faster</h1><div style="columns:2;gap:40px">${"<p>Measurements from this summer show that the ice lost more of its depth than in any year on record, and the villages below are changing their plans. </p>".repeat(6)}</div>
  <div style="display:flex;gap:14px">${["#e5484d", "#30a46c", "#f5a524", "#5b6cff"].map((c) => `<div style="flex:1;height:120px;border-radius:12px;background:${c}"></div>`).join("")}</div></div>`;

(async () => {
  await new Promise((ok) => server.listen(0, "127.0.0.1", ok));
  const at = `http://127.0.0.1:${server.address().port}/index.html`;
  const b = await chromium.launch();
  const shots = process.env.SHOTS;
  const p0 = await b.newPage({ viewport: { width: 1012, height: 784 } });
  await p0.setContent(PAGE);
  const pic = "data:image/jpeg;base64," + (await p0.screenshot({ type: "jpeg", quality: 85 })).toString("base64");
  // WALL=<jpg>: a wallpaper for the new tab pictures.
  const wall = process.env.WALL ? "data:image/jpeg;base64," + fs.readFileSync(process.env.WALL).toString("base64") : "";
  const errors = [];
  async function open(settings, noTab) {
    const page = await b.newPage({ viewport: { width: 1280, height: 800 }, deviceScaleFactor: shots ? 2 : 1 });
    page.on("pageerror", (e) => errors.push(e.message));
    page.on("console", (m) => m.type() === "error" && !/ERR_|404/.test(m.text()) && errors.push(m.text()));
    await page.addInitScript({ path: path.join(__dirname, "stub.js") });
    await page.addInitScript(([s, pic, noTab, wall]) => {
      window.chrome ||= {}; // WebView2 has it, headless Chromium doesn't: the glass looks for it
      Object.assign(window.__settings, s);
      if (noTab) window.__state.active = null;
      __answers.shortcuts_get = () => ({ list: ["Mail", "Maps", "News", "Music"].map((t) => ({ title: t, url: `https://${t.toLowerCase()}.example/` })) });
      __answers.update_status = () => ({ current: "2.1.0" });
      __answers.newtab_image_get = () => wall || pic;
      __answers.cover = ({ on }) => __emit("cover-picture", on ? { src: pic, tab: 1, gen: 1 } : null);
    }, [settings, pic, noTab, wall]);
    await page.goto(at);
    await page.waitForTimeout(700);
    return page;
  }
  // The glass's own filter, once it's there (it may take a moment on a busy computer).
  const bent = (page, sel) => page.waitForFunction((s) => {
    const p = document.querySelector(s + " > .glass-pane > .lg");
    const f = p ? getComputedStyle(p, "::before").backdropFilter : "";
    return /url\(/.test(f) && f;
  }, sel, { timeout: 8000 }).then((h) => h.jsonValue(), () => "");
  const snap = (page, name) => shots && page.screenshot({ path: path.join(shots, name + ".png") });

  for (const theme of ["light", "dark"]) {
    const page = await open({ theme, liquidGlass: true });
    await page.evaluate(() => Seek.openPalette("new"));
    await page.keyboard.type("se");
    await page.waitForTimeout(500);
    check(/url\(/.test(await bent(page, ".palette")), `${theme}: the command bar bends the page (${await bent(page, ".palette")})`);
    check(await page.evaluate(() => [...document.querySelectorAll("body > svg filter")].every((f) => f.querySelectorAll("feImage").length === 1)), "the command bar's filter keeps one copy of the picture");
    await snap(page, `search-${theme}`);
    await page.keyboard.press("Escape");
    await settle(page);
    await page.evaluate(() => Seek.openMenu([{ label: "Pin", icon: "pin", run() {} }, { label: "Duplicate", icon: "copy", key: "Ctrl+Shift+D", run() {} }, { label: "Copy link", icon: "copy", run() {} }, "-", { label: "Mute", icon: "close", run() {} }, { label: "Close", icon: "close", danger: true, run() {} }], 470, 150));
    await page.waitForTimeout(400);
    check(/url\(/.test(await bent(page, "#menu")), `${theme}: a menu bends the page`);
    await snap(page, `menu-${theme}`);
    // Off again: nothing of it is left, and the plain look is back.
    await page.evaluate(() => { Seek.closeMenu(); __settings.liquidGlass = false; __emit("settings", { ...__settings }); });
    await settle(page);
    check(await page.evaluate(() => !document.querySelector(".glass-pane, .glassed")), `${theme}: switching off removes every pane`);
    await page.close();

    const start = await open({ theme, liquidGlass: true, newTabLook: "image" }, true);
    check(/url\(/.test(await bent(start, "#big-field")), `${theme}: the new tab's field bends the wallpaper`);
    check(await start.evaluate(() => document.querySelectorAll("#tiles .ti.glassed").length === document.querySelectorAll("#tiles .ti").length), "every shortcut is glass");
    await snap(start, `new-tab-${theme}`);
    await start.evaluate(() => Seek.openPanel("settings", "about"));
    await start.waitForTimeout(500);
    check(await start.evaluate(() => /This-is-NOREAL/.test(document.querySelector(".collab").textContent)), "About names This-is-NOREAL");
    check(await start.evaluate(() => /Write to support@seek\.lu/.test(document.body.textContent)), "About has the support address");
    if (theme === "light") {
      await start.evaluate(() => { __log.length = 0; [...document.querySelectorAll("button")].find((b) => /on seek\.lu/.test(b.textContent)).click(); });
      check(await start.evaluate(() => __log.some((l) => l.cmd === "open_url" && JSON.stringify(l).includes("https://seek.lu/"))), "About opens the website");
      check(await start.evaluate(() => !document.querySelector("#overlay .panel")), "and Settings makes way for it");
      await start.evaluate(() => Seek.openPanel("settings", "about"));
      await start.waitForTimeout(300);
    }
    await snap(start, `about-${theme}`);
    await start.evaluate(() => Seek.openPanel("settings", "look"));
    await start.waitForTimeout(300);
    check(await start.evaluate(() => !!document.querySelector(".cz-by")), "Appearance names This-is-NOREAL");
    await start.evaluate(() => document.querySelector(".cz-by").scrollIntoView({ block: "center" }));
    await snap(start, `settings-${theme}`);
    await start.close();
  }

  // The glass waits until the page has given way to its picture (else its place flashes grey).
  {
    const page = await open({ theme: "light", liquidGlass: true });
    await page.evaluate(() => { __answers.cover = () => null; Seek.openPalette("new"); });
    await page.waitForTimeout(500);
    check(await page.evaluate(() => !document.querySelector(".palette.glassed")), "no glass while the page's picture isn't there");
    await page.evaluate((pic) => __emit("cover-picture", { src: pic, tab: 1, gen: 1 }), pic);
    await page.waitForFunction(() => document.querySelector(".palette.glassed"));
    check(await page.evaluate(() => __log.some((l) => l.cmd === "cover_ready")), "the page was told to hide before the glass came");
    await page.close();
  }
  // Text stays readable over the pages that go against the theme most.
  for (const [theme, back, shade = "bright"] of [["light", "#000"], ["light", "#fff"], ["dark", "#fff"], ["dark", "#000"], ["light", "#c22"], ["dark", "#7bf"], ["dark", "#fff", "deep"], ["dark", "#000", "deep"]]) {
    const flat = await b.newPage({ viewport: { width: 1012, height: 784 } });
    await flat.setContent(`<body style="margin:0;background:${back}">`);
    const src = "data:image/png;base64," + (await flat.screenshot()).toString("base64");
    await flat.close();
    const page = await open({ theme, liquidGlass: true, liquidShade: shade });
    await page.evaluate((src) => { __answers.cover = ({ on }) => __emit("cover-picture", on ? { src, tab: 1, gen: 1 } : null); Seek.openPalette("new");
      window.__fills = [];
      (function look() { const g = document.querySelector(".palette .lg"); if (g) __fills.push(getComputedStyle(g, "::before").backgroundColor); requestAnimationFrame(look); })();
    }, src);
    await bent(page, ".palette");
    // The dimming around it has come to rest too.
    await page.waitForFunction(() => document.getAnimations().every((a) => a.playState !== "running" || a.effect.getTiming().iterations === Infinity));
    await page.waitForTimeout(150);
    const fills = await page.evaluate(() => window.__fills);
    check(fills.length > 3 && new Set(fills).size === 1, `${theme} over ${back}: the glass has its final fill from its first frame (${[...new Set(fills)].length} fills)`);
    const box = await page.locator(".palette").boundingBox();
    const ground = (await page.screenshot()).toString("base64"); // whole: in a tiny cut-out the glass isn't drawn at every scale
    const bad = await page.evaluate(async ([ground, x, y]) => {
      const c = Object.assign(document.createElement("canvas"), { width: 1, height: 1 }).getContext("2d", { willReadFrequently: true });
      const img = new Image(); img.src = "data:image/png;base64," + ground; await img.decode();
      const lum = () => { const [r, g, b] = [...c.getImageData(0, 0, 1, 1).data].slice(0, 3).map((v) => ((v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
      const on = (color) => { c.drawImage(img, x * devicePixelRatio, y * devicePixelRatio, 1, 1, 0, 0, 1, 1); if (color) { c.fillStyle = color; c.fillRect(0, 0, 1, 1); } return lum(); };
      const under = on(), out = {};
      const p = document.querySelector(".palette");
      for (const [name, color] of Object.entries({
        placeholder: getComputedStyle(p.querySelector("input"), "::placeholder").color, mode: getComputedStyle(p.querySelector(".mode")).color,
        row: getComputedStyle(p.querySelector(".item .t")).color, site: getComputedStyle(p.querySelector(".item .k")).color })) {
        const t = on(color); out[name] = +((Math.max(t, under) + 0.05) / (Math.min(t, under) + 0.05)).toFixed(1);
      }
      return out;
    }, [ground, box.x + box.width / 2, box.y + 8]);
    check(Object.values(bad).every((v) => v >= 4.5), `${shade}, ${theme} over ${back}: contrast ${JSON.stringify(bad)}`);
    const own = await page.evaluate(() => parseInt(document.querySelector(".palette > .glass-pane").style.getPropertyValue("--ground")));
    if (theme === "dark" && back === "#000") check(shade === "deep" ? own === 18 : own > 60, `${shade} glass over a dark page has its own ground (${own})`);
    if (shots) console.log(theme, back, JSON.stringify(bad));
    await page.close();
  }

  // Another tab: the highlight slides there as a lens, every time, and leaves nothing behind.
  {
    const page = await open({ liquidGlass: true, liquidStyle: "balanced", liquidBend: 80 });
    for (const id of [2, 1, 2]) {
      await page.evaluate((id) => { __state.active = id; __emit("tabs", structuredClone(__state)); }, id);
      const seen = await page.waitForFunction(() => {
        const l = document.querySelector(".tab-lens:not([hidden])"), f = l && /url\("#(\w+)"\)/.exec(getComputedStyle(l.firstChild).filter);
        return !!f && !!document.getElementById(f[1]) && /evenodd/.test(document.querySelector("#tabs").style.clipPath) && !!l.querySelector(".row");
      }, null, { timeout: 4000 }).then(() => true, () => false);
      check(seen, `switching to tab ${id}: the lens bends what it passes`);
      await page.waitForFunction(() => !document.querySelector(".tab-lens:not([hidden])"), null, { timeout: 4000 });
      check(await page.evaluate(() => !document.querySelector(".tab-lens:not([hidden]), .gliding, .tab-lens .row") && !document.querySelector("#tabs").style.clipPath), "the lens is gone once it's there");
    }
    // The choices in Settings show at once.
    await page.evaluate(() => Seek.openPanel("settings", "look"));
    const amount = () => page.waitForFunction(() => document.querySelector(".glass-try.glassed > .glass-pane"), null, { timeout: 4000 })
      .then((h) => h.evaluate((n) => [parseFloat(n.style.getPropertyValue("--fill")), parseFloat(n.firstChild.style.getPropertyValue("--lg-strength"))]));
    const [fill, strength] = await amount();
    await page.evaluate(() => SeekGlass.apply({ ...Seek.settings, liquidStyle: "frosted", liquidBend: 20 }));
    const [more, less] = await amount();
    check(more > fill && less < strength, `Frosted and less bend change the sample (${fill} to ${more}, ${strength} to ${less})`);
    await page.evaluate(() => SeekGlass.apply({ ...Seek.settings, liquidShade: "bright" }));
    const [airy] = await amount();
    await page.evaluate(() => { __log.length = 0; [...document.querySelectorAll(".panel button")].find((b) => b.textContent === "Deep").click(); });
    await page.waitForFunction(() => __log.some((l) => JSON.stringify(l).includes('"deep"')), null, { timeout: 4000 }).catch(() => {});
    check(await page.evaluate(() => __log.some((l) => JSON.stringify(l).includes('"deep"'))), "choosing Deep saves it");
    await page.evaluate(() => SeekGlass.apply({ ...Seek.settings, liquidShade: "deep" }));
    const [deep] = await amount();
    check(deep > airy, `Deep changes the sample at once (${airy} to ${deep})`);
    await page.close();
  }

  // Light theme over a dark page: surfaces over it open dark, one over the tabs doesn't.
  {
    const night = await b.newPage({ viewport: { width: 1012, height: 784 } });
    await night.setContent('<body style="background:#111">');
    const src = "data:image/jpeg;base64," + (await night.screenshot({ type: "jpeg" })).toString("base64");
    await night.close();
    const page = await open({ theme: "light", liquidGlass: true });
    await page.evaluate((src) => { __answers.tab_preview = () => src; __answers.cover = ({ on }) => __emit("cover-picture", on ? { src, tab: 1, gen: 1 } : null); Seek.openPalette("new"); }, src);
    check(await page.waitForFunction(() => document.querySelector(".palette.glass-dark:not(.glassed)"), null, { timeout: 4000, polling: "raf" }).then(() => true, () => false), "the first command bar over a dark page is dark before it turns to glass");
    await bent(page, ".palette");
    await page.keyboard.press("Escape");
    await settle(page);
    await page.evaluate(() => { window.__saw = 0; new MutationObserver(() => { if (document.querySelector("#menu.glass-dark")) __saw++; }).observe(document.querySelector("#menu"), { attributes: true });
      Seek.openMenu([{ label: "Pin", icon: "pin", run() {} }], 20, 200); });
    await bent(page, "#menu");
    check(await page.evaluate(() => __saw === 0), "a menu over the tabs keeps the theme's own tone");
    // The theme changes under an open menu: it stays readable and gets new glass.
    for (const theme of ["dark", "light", "dark"]) {
      const thin = await page.evaluate(async (theme) => {
        __settings.theme = theme;
        __emit("settings", { ...__settings });
        const m = document.querySelector("#menu"), seen = [];
        for (let i = 0; i < 8 && !m.classList.contains("glassed"); i++) {
          const c = getComputedStyle(m).backgroundColor;
          if (/^rgba|\/ /.test(c)) seen.push(c);
          await new Promise(requestAnimationFrame);
        }
        return seen;
      }, theme);
      check(!thin.length, `changing to ${theme}: the open menu has its full ground from the first frame (${thin})`);
      await bent(page, "#menu");
    }
    check(/url\(/.test(await bent(page, "#menu")) && await page.evaluate(() => document.querySelector("#menu .lg").dataset.tone === "dark"), "and turns to glass in the new theme");
    await page.close();
  }

  const off = await open({ liquidGlass: false });
  await off.evaluate(() => Seek.openPalette("new"));
  await settle(off);
  check(await off.evaluate(() => !window.LiquidGlass && !document.querySelector('link[href*="liquid"]')), "off: nothing of it is loaded");
  check(!errors.length, [...new Set(errors)].join(" | "));
  await b.close();
  server.close();
  done();
})();
