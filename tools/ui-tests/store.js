// Settings › Extensions › Store: finding, adding, what it asks before that. SHOTS=<folder> saves pictures.
const { chromium, start, calls, settle, check, done } = require("./lib.js");
const fs = require("fs"), path = require("path");
const SHOTS = process.env.SHOTS, SHOP = path.join(__dirname, "../../extensions");
const index = JSON.parse(fs.readFileSync(path.join(SHOP, "index.json"), "utf8"));
const LIST = { kinds: index.kinds, list: index.extensions.map((x) => ({ storeId: x.ext, name: x.name, by: x.by, about: x.about, kind: x.kind, ours: x.from === "seek", tried: !!x.tried, page: "https://example.com/" + x.id, icon: "data:image/png;base64," + fs.readFileSync(path.join(SHOP, x.icon)).toString("base64") })) };
const NOTES = LIST.list.find((x) => x.name === "Site Notes"), DARK = LIST.list.find((x) => x.name === "Dark Reader");

(async () => {
  const browser = await chromium.launch(), all = [];
  const go = async (o, list = LIST) => {
    const s = await start(browser, o); all.push(s);
    await s.page.evaluate((l) => {
      window.__mine = [];
      __answers.extensions_list = () => JSON.parse(JSON.stringify(__mine));
      __answers.extensions_store = () => { if (!l) throw "Seek's store can't be reached right now."; return l; };
      __answers.extension_check = ({ input }) => ({ id: input, name: "x", about: "", icon: l.list.find((x) => x.storeId === input).icon, access: ["Use the page in front when you click it", "Read and change <b>everything</b>"], added: false, newAccess: [] });
      __answers.extension_add = ({ id }) => { const x = { id: "in-" + id, storeId: id, ours: true, name: l.list.find((x) => x.storeId === id).name, version: "1.0", about: "", icon: "", enabled: true, hasPopup: true, access: [] }; __mine.push(x); return x; };
    }, list);
    await s.page.evaluate(() => Seek.openPanel("settings", "extstore")); await s.page.waitForTimeout(400);
    return s.page;
  };
  const shot = async (page, name) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };
  const cards = (page) => page.locator(".es-card:visible").count();
  const card = (page, name) => page.locator(".es-card").filter({ has: page.locator("b", { hasText: new RegExp(`^${name}$`) }) });

  for (const [theme, size] of [["light", [1280, 900]], ["dark", [1280, 900]], ["light", [760, 600]]]) {
    const at = `${theme} ${size[0]}: `, page = await go({ settings: { theme }, size });
    check(await cards(page) === LIST.list.length, at + "everything is there");
    const wide = await page.evaluate(() => [...document.querySelectorAll(".es-card")].filter((c) => c.scrollWidth > c.clientWidth + 1).length + (document.querySelector(".es-grid").scrollWidth > document.querySelector(".es-grid").clientWidth + 1 ? 1 : 0));
    check(!wide, at + "nothing sticks out");
    await shot(page, `store-${theme}-${size[0]}`);
  }

  const page = await go({ size: [1280, 900] });
  check((await page.locator(".es-h").first().textContent()) === "Made by Seek", "Seek's own come first");
  await page.fill(".sk-bar input", "youtube short"); await settle(page);
  check(await cards(page) === 1, "search");
  await page.fill(".sk-bar input", "zzz"); await settle(page);
  check(/Nothing like that/.test(await page.locator(".panel").textContent()), "nothing found");
  await page.fill(".sk-bar input", ""); await page.locator(".sk-tag", { hasText: "Writing" }).click(); await settle(page);
  check(await cards(page) === LIST.list.filter((x) => x.kind === "writing").length, "one kind");
  await page.locator(".sk-tag", { hasText: "All" }).click(); await settle(page);

  await card(page, "Site Notes").locator(".btn").click(); await settle(page);
  check((await calls(page, "extension_check"))[0]?.input === NOTES.storeId && !(await calls(page, "extension_add")).length, "Add looks it up and asks first");
  const ask = page.locator("dialog[open]");
  check(/Add Site Notes\?/.test(await ask.textContent()) && await ask.locator("li").count() === 2 && !(await ask.locator("li b").count()), "says what it may do, as plain text");
  await shot(page, "ask");
  await ask.locator("button", { hasText: "Cancel" }).click(); await settle(page);
  check(!(await calls(page, "extension_add")).length && await card(page, "Site Notes").locator(".btn").isEnabled(), "no: nothing is added");
  await card(page, "Site Notes").locator(".btn").click(); await settle(page);
  await page.locator("dialog[open] .primary").click(); await settle(page);
  check((await calls(page, "extension_add"))[0]?.id === NOTES.storeId, "yes: added");
  check(await card(page, "Site Notes").locator(".btn").textContent() === "Added" && await card(page, "Site Notes").locator(".btn").isDisabled(), "and the store knows");
  await page.evaluate(() => { __answers.extension_check = () => { throw "It didn't work."; }; });
  await card(page, "Dark Reader").locator(".btn").click(); await settle(page);
  check(/It didn't work/.test(await page.locator("body").textContent()) && await card(page, "Dark Reader").locator(".btn").isEnabled(), "a failure is said, and can be tried again");
  await page.locator("[data-part=extensions]").click(); await settle(page);
  await page.locator(".ext-item summary").click();
  check(!(await page.locator(".ext-item", { hasText: "Site Notes" }).locator("button", { hasText: "Page in the store" }).count()), "one from Seek has no page at Chrome's");
  await page.locator("button", { hasText: "Open the store" }).click(); await settle(page);
  check(await cards(page) === LIST.list.length, "back to the store from Installed");
  await card(page, "Dark Reader").locator(".ib").click(); await settle(page);
  await page.locator("#menu button", { hasText: "Chrome" }).click(); await settle(page);
  check((await calls(page, "open_url"))[0]?.input === DARK.page, "its page opens");

  const off = await go({}, null);
  check(/can't be reached/.test(await off.locator(".panel").textContent()), "without internet it says so");
  await off.evaluate((l) => { __answers.extensions_store = () => l; }, LIST);
  await off.locator(".panel button", { hasText: "Try again" }).click(); await settle(off);
  check(await cards(off) === LIST.list.length && (await calls(off, "extensions_store")).at(-1).again === true, "and tries again");

  const quiet = await go({}); // search in Settings draws every page unseen
  await quiet.evaluate(() => { Seek.openPanel("settings", "browsing"); __log.length = 0; }); await settle(quiet);
  await quiet.fill(".nav-search", "store"); await quiet.waitForTimeout(500);
  check(!(await calls(quiet, "extensions_store")).length, "nothing is fetched for a search in Settings");
  for (const s of all) check(!s.errors.length, "no errors: " + s.errors.join("; "));
  await browser.close();
  done();
})();
