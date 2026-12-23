// Settings › Skins with the real shelf (skins/index.json). SHOTS=<folder> saves pictures.
const { chromium, start, calls, check, done } = require("./lib.js");
const fs = require("fs"), path = require("path");
const ROOT = path.join(__dirname, "../../skins");
const market = JSON.parse(fs.readFileSync(path.join(ROOT, "index.json"), "utf8")).skins;
const shots = process.env.SHOTS;
const jpg = (id) => `data:image/jpeg;base64,${fs.readFileSync(path.join(ROOT, id, "picture.jpg")).toString("base64")}`;

(async () => {
  const b = await chromium.launch();
  const open = async (settings = {}, size = [1280, 800]) => {
    const r = await start(b, { settings, size });
    // The marketplace's small pictures come from this folder, not from the internet.
    await r.page.route("https://raw.githubusercontent.com/**", (route) => route.fulfill({ path: path.join(ROOT, new URL(route.request().url()).pathname.split("/skins/")[1]) }));
    await r.page.evaluate((market) => {
      window.__mine = [];
      Object.assign(__answers, {
        skins_market: () => { if (window.__offline) throw "The marketplace can't be reached right now. Check your internet connection."; return market; },
        skins_mine: () => __mine.slice(),
        skin_get: ({ id }) => { const s = market.find((x) => x.id === id); __mine.unshift(s); return s; },
        skin_wear: ({ id }) => { const s = __mine.find((x) => x.id === id); Object.assign(__settings, { glow: 0, framePattern: "none", bgDark: "", newTabLook: "plain" }, s ? s.look : {}, { skin: id || "", accentMode: "one" }); return { ...__settings }; },
        skin_save: (a) => { const s = { format: 1, id: "mine", name: a.name, by: a.by, about: a.about, tags: a.tags, look: { accent: a.accent }, picture: false, own: true }; __mine.unshift(s); return s; },
        skin_share: () => ({ url: "https://github.com/Realdoy/seek/issues/new?template=skin.yml", picture: false }),
        skin_remove: ({ id }) => { __mine = __mine.filter((s) => s.id !== id); },
        skin_picture: () => null, newtab_image_get: () => window.__pic || null,
      });
    }, market);
    return r;
  };
  const go = async (page) => { await page.evaluate(() => { Seek.openPanel("settings", "skins"); }); await page.waitForSelector(".sk-card"); await page.waitForTimeout(200); };
  const root = (page) => page.evaluate(() => document.documentElement.className);

  const { page, errors } = await open();
  await go(page);
  check((await page.locator(".sk-card").count()) === market.length, "every skin has a card");
  if (shots) await page.screenshot({ path: `${shots}/marketplace.png` });
  await page.fill(".sk-bar input", "red playing");
  check((await page.locator(".sk-card").count()) === 1, "search finds one");
  await page.fill(".sk-bar input", "");
  await page.click('.sk-tag[data-tag="cute"]');
  check((await page.locator(".sk-card").count()) === market.filter((s) => s.tags.includes("cute")).length, "a kind filters");
  await page.click('.sk-tag[data-tag=""]');
  const neon = page.locator(".sk-card", { hasText: "Neon Night" });
  await neon.getByRole("button", { name: /Put on/ }).click();
  await page.waitForTimeout(250);
  check((await calls(page, "skin_get")).length === 1 && (await calls(page, "skin_wear"))[0].id === "neon-night", "put on gets it, then wears it");
  check((await calls(page, "skin_wear"))[0].layout === false, "the layout stays unless you want it");
  check(/glows/.test(await root(page)) && /pat-grid/.test(await root(page)), "glow and pattern are on");
  check(await page.getByText("Wearing Neon Night").isVisible(), "says what's on");
  await page.getByRole("button", { name: "Take it off" }).click();
  await page.waitForTimeout(200);
  check((await calls(page, "skin_wear")).at(-1).id === null && !/glows/.test(await root(page)), "takes it off");

  // Yours, made here
  await page.locator(".sk-tabs button", { hasText: "Make one" }).click();
  await page.getByPlaceholder("Neon night").fill("My <b>own</b>");
  await page.getByRole("button", { name: "Save skin" }).click();
  await page.waitForTimeout(250);
  check((await page.locator(".sk-words b").first().textContent()) === "My <b>own</b>", "a name is text, not HTML");
  await page.locator(".sk-card .ib").first().click();
  check(await page.getByText("Share in the marketplace").isVisible(), "yours can be shared");
  await page.getByText("Share in the marketplace").click();
  await page.waitForTimeout(200);
  check((await calls(page, "open_url")).some((c) => c.input.startsWith("https://github.com/Realdoy/seek/")), "sharing opens GitHub's form");

  // No internet
  await page.evaluate(() => { window.__offline = true; Seek.openPanel("settings", "skins"); });
  await page.waitForTimeout(250);
  check(await page.getByText("can't be reached").isVisible(), "says when there's no internet");
  await page.evaluate(() => { window.__log.length = 0; Seek.openPanel("settings", "look"); });
  await page.waitForTimeout(100);
  await page.locator(".nav-search input, input.nav-search").first().fill("glow");
  await page.waitForTimeout(500);
  check(!(await calls(page, "skins_market")).length, "searching Settings doesn't go online");
  check(!errors.length, [...new Set(errors)].join(" | "));
  await page.close();

  // How they look: every skin on the new tab and beside a page
  for (const s of market) {
    const { page, errors } = await open({}, [1100, 700]);
    await page.evaluate(([s, pic]) => { window.__pic = pic; __mine.push(s); __state.active = null; __emit("tabs", JSON.parse(JSON.stringify(__state))); __answers.skin_wear({ id: s.id }); Seek.ntImage = null; __emit("settings", { ...__settings }); }, [s, s.picture ? jpg(s.id) : null]);
    await page.waitForTimeout(250);
    const seen = await page.evaluate(() => {
      const c = getComputedStyle(document.documentElement);
      const px = (v) => { const d = document.createElement("canvas").getContext("2d"); d.fillStyle = v; d.fillRect(0, 0, 1, 1); return "#" + [...d.getImageData(0, 0, 1, 1).data].slice(0, 3).map((n) => n.toString(16).padStart(2, "0")).join(""); };
      return SeekLook.contrast(px(c.getPropertyValue("--ink")), px(c.getPropertyValue("--base")));
    });
    check(seen >= 4.5, `${s.name}: text contrast ${seen.toFixed(1)}`);
    check(!errors.length, `${s.name}: ${errors.join(" | ")}`);
    if (shots) await page.screenshot({ path: `${shots}/skin-${s.id}.png` });
    await page.close();
  }
  await b.close();
  done();
})();
