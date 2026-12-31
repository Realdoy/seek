// Settings: nine pages with parts, folded rows, and search that finds both.
// SHOTS=<folder> saves a picture of every part.
const t = require("./lib.js");
const { check, settle, calls } = t;
const PARTS = ["browsing", "tabs", "keys", "import", "look", "skins", "layout", "toolbar", "tablook", "newtab", "privacy", "permissions", "sites",
  "passwords", "cards", "claude", "agents", "music", "extensions", "profiles", "sync", "about"];
(async () => {
  const browser = await t.chromium.launch();
  const { page, errors } = await t.start(browser, { size: [1280, 860], settings: { liquidGlass: false, searchEngine: "google", aiOpen: "window", sleepPace: "normal", accentMode: "space", accent: "#5b6cff", tint: 100, corners: "rounded", font: "system", fontSize: 13, blur: 0, autoUpdate: true, adblock: true } });
  const open = async (s, arg) => { await page.evaluate(([s, a]) => Seek.openPanel("settings", s, a), [s, arg]); await settle(page); };
  const on = () => page.evaluate(() => [document.querySelector("#overlay nav .on span").textContent, (document.querySelector("#overlay .parts .on") || {}).textContent]);
  await open();
  check((await on()).join() === "General,Basics", "opens on General");
  check((await page.locator("#overlay nav button").count()) === (await page.evaluate(() => (SeekOS.win ? 9 : 8))), "a short list of pages");
  for (const s of PARTS) {
    if (s === "extensions" && !(await page.evaluate(() => SeekOS.win))) continue;
    await open(s);
    check((await page.locator("#overlay .part").evaluate((e) => e.children.length)) > 0, `${s}: has something in it`);
    check((await page.locator("#overlay nav button.on").count()) === 1, `${s}: its page is marked`);
    check((await page.locator("#overlay .body h3:visible").count()) === 1, `${s}: one title`);
    if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/${s}.png` });
  }
  // Tabs: click, and arrow keys keep the focus.
  await open("look");
  await page.locator("#overlay .parts [data-part='toolbar']").click(); await settle(page);
  check((await on()).join() === "Appearance,Toolbar", "a tab opens its part");
  await page.keyboard.press("ArrowRight"); await settle(page);
  check((await on()).join() === "Appearance,Tabs" && (await page.evaluate(() => document.activeElement.dataset.part)) === "tablook", "arrow keys move along the tabs");
  await page.locator("#overlay nav button[data-key='privacy']").click(); await settle(page);
  check((await on()).join() === "Privacy and sites,Privacy", "the list opens a page's first part");
  // A choice that redraws the part keeps its fold open.
  await open("look");
  check(!(await page.locator("#overlay .more .opt >> text='Gradient'").isVisible()), "folded rows are out of sight");
  await page.locator("#overlay .more > summary").first().click();
  await page.locator("#overlay .more .opt", { hasText: "Gradient" }).locator(".switch").click(); await settle(page);
  check(await page.locator("#overlay .more .opt", { hasText: "Gradient angle" }).isVisible(), "the fold stays open after a choice in it");
  // The basics are on the first page, and search finds each setting once.
  await open("browsing");
  for (const what of ["Theme", "Where your tabs go", "New tab background", "Text size", "Block ads and trackers", "Offer to save passwords", "Put unused tabs to sleep", "Bring your things over"])
    check(await page.locator("#overlay .part .opt", { hasText: what }).first().isVisible(), `Basics has ${what}`);
  await page.locator("#overlay .part .seg button", { hasText: "Dark" }).click(); await settle(page);
  check(await page.evaluate(() => document.documentElement.classList.contains("dark")), "Basics: Dark turns Seek dark");
  await page.locator("#overlay .part .seg button", { hasText: "Light" }).click(); await settle(page);
  await page.locator("#overlay .part button", { hasText: "Import…" }).click(); await settle(page);
  check((await on()).join() === "General,Import", "Basics: Import opens Import");
  await page.locator(".nav-search").fill("block ads"); await page.waitForTimeout(500);
  check((await page.locator(".search-hit", { hasText: "Block ads and trackers" }).count()) === 1, "search shows a setting once");
  await page.locator(".nav-search").fill(""); await page.waitForTimeout(200);
  // Its own search address shows only for that engine.
  await open("browsing");
  const custom = page.locator("#overlay .opt", { hasText: "Custom search address" });
  check(!(await custom.isVisible()), "no custom address for Google");
  await page.locator("#overlay .opt", { hasText: "Search engine" }).locator("select").selectOption("custom");
  check(await custom.isVisible(), "custom address when picked");
  // Microsoft's licence asks for the SmartScreen notice; the licences of what Seek is built with travel with it.
  await open("privacy");
  if (await page.evaluate(() => SeekOS.win)) check(await page.locator("#overlay .opt", { hasText: "sends it to Microsoft" }).isVisible(), "Privacy says what SmartScreen sends");
  // Discord: what it may show is there to choose only while it's on.
  const row = (text) => page.locator("#overlay .opt", { hasText: text });
  check(!(await row("Name well-known sites").isVisible()) && !(await row("Show the video or game too").isVisible()), "Discord is off, its choices hidden");
  await row("Show Seek on your Discord profile").locator(".switch").click(); await settle(page);
  check((await row("Name well-known sites").isVisible()) && !(await row("Show the video or game too").isVisible()), "on: naming sites can be chosen");
  await row("Name well-known sites").locator(".switch").click(); await settle(page);
  check(await row("Show the video or game too").isVisible(), "titles only with sites");
  await open("about");
  const texts = require("fs").readFileSync(__dirname + "/../../ui/licences.txt", "utf8"); // pages from file:// can't fetch
  await page.evaluate((x) => { window.fetch = async () => new Response(x); }, texts);
  await page.locator("#overlay .more > summary", { hasText: "Open-source licences" }).click();
  await page.locator("#overlay .licences").waitFor();
  check((await page.locator("#overlay .licences").textContent()).includes("Mozilla Public License"), "About opens the licences");
  if (process.env.SHOTS) await page.screenshot({ path: `${process.env.SHOTS}/licences.png` });
  // Search opens the right part, and the fold the row is in.
  for (const [q, title, where] of [["icon colour", "Icon colour", "Appearance,Look"], ["upload", "Folders agents can upload from", "AI,Agents"], ["https", "Try HTTPS first", "Privacy and sites,Privacy"]]) {
    await page.locator(".nav-search").fill(q); await page.waitForTimeout(500);
    await page.locator(".search-hit", { hasText: title }).first().click(); await settle(page);
    check((await on()).join() === where, `search "${q}" opens ${where}: ${await on()}`);
    check(await page.locator("#overlay .part .opt", { hasText: title }).first().isVisible(), `search "${q}" shows the row`);
  }
  await open("profiles", "new");
  check(await page.locator("#overlay .part h3", { hasText: "New profile" }).isVisible(), "the profile editor keeps its title");
  await page.evaluate(() => document.querySelectorAll(".guarded").forEach((f) => { f._unsaved = null; f.classList.remove("guarded"); }));
  // Quick clicks through slow parts: nothing of the earlier ones is left behind.
  await page.evaluate(() => { for (const k of ["sites", "sync", "permissions"]) Seek.openPanel("settings", k); });
  await page.waitForTimeout(300);
  check((await page.locator("#overlay .part").count()) === 1 && !(await page.locator("#overlay .part", { hasText: "Sync folder" }).count()), "slow parts don't mix");
  check(!errors.length, "no errors: " + errors.join(" | "));
  await browser.close();
  t.done();
})();
