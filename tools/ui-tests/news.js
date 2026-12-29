// What's new: the card after an update, the card before it, and Settings > About.
const { chromium, start, calls, settle, check, done } = require("./lib.js");
const fs = require("fs"), path = require("path");
const SHOTS = process.env.SHOTS;
const text = (v) => fs.readFileSync(path.join(__dirname, `../../docs/release-notes-${v}.md`), "utf8");
(async () => {
  const b = await chromium.launch();
  process.on("unhandledRejection", (e) => { console.error(String(e).slice(0, 400)); process.exit(1); });
  const open = async (status, settings = {}, layout = "side") => {
    const page = await b.newPage({ viewport: { width: 1280, height: 800 } });
    const errors = [];
    page.setDefaultTimeout(4000);
    page.on("pageerror", (e) => errors.push(e.message));
    await page.addInitScript({ path: path.join(__dirname, "stub.js") });
    await page.addInitScript(([s, st]) => { Object.assign(__settings, s); if (s.layout !== "side" || s.folded) window.__area = [8, 60, 1264, 732]; __answers.update_status = () => st; }, [{ layout, holiday: "off", ...settings }, status]);
    await page.goto("file://" + path.join(__dirname, "../../ui/index.html"));
    await page.waitForTimeout(500);
    return { page, errors };
  };
  const news = ["2.2.4", "2.2.3"].map((version) => ({ version, text: text(version) }));
  const now = { current: "2.2.4", ready: null, readyNotes: "", news, notes: news[0] };

  let { page, errors } = await open(now);
  const card = page.locator("#prompts .prompt");
  check(/New in Seek 2\.2\.4/.test(await card.innerText()), "after an update a card says what's new");
  check(await card.locator("li").count() === 6, "every line, of the skipped version too");
  check(!/\*\*|New in Seek 2\.2\.3/.test(await card.innerText()) && /Seek 2\.2\.3/.test(await card.innerText()), "no stars, one title, the older version named");
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/after.png` });
  await page.waitForTimeout(1000);
  check(await card.count() === 1 && !(await calls(page, "news_seen")).length, "it stays until you close it");
  await card.getByText("OK").click(); await settle(page);
  check(await card.count() === 0 && (await calls(page, "news_seen")).length === 1, "OK closes it for good");
  await page.evaluate((notes) => __emit("update-ready", { version: "2.2.5", notes }), "**New in Seek 2.2.5**\n- One <b>thing</b>.\n\n**Linux**\n- For Linux.\n\n**Mac**\n- For the Mac.\n\n**Mac and Linux**\n- For both.\n\n**Windows**\n- For Windows.");
  await settle(page);
  const ready = await card.innerText();
  check(/2\.2\.5 is ready/.test(ready) && /One <b>thing<\/b>\./.test(ready), "before an update too, as plain text");
  const mine = await page.evaluate(() => (SeekOS.win ? "Windows" : SeekOS.mac ? "Mac" : "Linux"));
  for (const os of ["Windows", "Linux"]) check(ready.includes(`For ${os}.`) === (mine === os), `lines only for ${os}`);
  check(ready.includes("For the Mac.") === (mine === "Mac") && ready.includes("For both.") === (mine !== "Windows"), "lines only for the Mac, or for both");
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/before.png` });
  check(!errors.length, errors.join()); await page.close();

  ({ page, errors } = await open(now));
  await page.evaluate(() => __emit("news-seen")); await settle(page);
  check(await page.locator("#prompts .prompt").count() === 0, "closed in one window, closed in all");
  await page.close();

  ({ page, errors } = await open(now, {}, "top"));
  await page.locator("#t-prompts").getByText("See what's new").click(); await page.waitForTimeout(400);
  check((await calls(page, "news_seen")).length === 1, "on top: a button opens it");
  check((await calls(page, "open_settings_window")).length === 1 || /New in Seek 2\.2\.4/.test(await page.locator("body").innerText()), "in Settings > About");
  check(!errors.length, errors.join()); await page.close();

  for (const s of [{ folded: true }, { layout: "island" }]) {
    ({ page, errors } = await open(now, s));
    check(await page.locator("#ask-bar .prompt").isVisible(), `${JSON.stringify(s)}: a line by the page`);
    if (SHOTS) await page.screenshot({ path: `${SHOTS}/${s.layout || "folded"}.png` });
    await page.locator("#ask-bar .prompt .x").click(); await settle(page);
    check(!(await page.locator("#ask-bar").isVisible()), "and gone when closed");
    check(!errors.length, errors.join()); await page.close();
  }

  ({ page, errors } = await open({ ...now, news: [] }));
  check(await page.locator("#prompts .prompt").count() === 0, "nothing new, no card");
  await page.close();
  page = await b.newPage({ viewport: { width: 980, height: 760 } });
  await page.addInitScript({ path: path.join(__dirname, "stub.js") });
  await page.addInitScript((st) => { __answers.update_status = () => st; __answers.update_check = () => ({ current: "2.2.4", ready: "2.2.5", readyNotes: "- Something new." }); }, { ...now, news: [] });
  await page.goto("file://" + path.join(__dirname, "../../ui/index.html") + "?window=settings&section=about"); await page.waitForTimeout(600);
  let about = await page.locator("body").innerText();
  check(/New in Seek 2\.2\.4/i.test(about) && /YouTube's video ads/.test(about), "Settings > About has it any time");
  if (SHOTS) await page.screenshot({ path: `${SHOTS}/about.png` });
  check(await page.locator(".about-tile").count() === 4 && await page.locator(".about-links button").count() === 4, "with the ways to Seek's makers");
  check(await page.locator(".about-all").count() === 0, "a short list is whole");
  await page.getByText("Check for updates").click(); await settle(page);
  about = await page.locator("body").innerText();
  check(/New in Seek 2\.2\.5/i.test(about) && /Something new\./.test(about), "and what the downloaded one brings");
  await page.evaluate((notes) => { __answers.update_status = () => ({ current: "2.2.4", news: [], notes: { version: "2.2.4", text: notes } }); return Seek.openPanel("settings", "about"); }, "- A line.\n".repeat(30)); await settle(page);
  check(await page.locator(".news.cut").count() === 1, "a long list starts cut off");
  await page.getByText("Show all").click();
  check(await page.locator(".news.cut, .about-all").count() === 0, "Show all shows it");
  await b.close();
  done();
})();
