// Pages in trouble: the cards for a page that hangs, a blocked pop-up and
// "Website broken?", and what trouble.js notes for the diagnosis.
const t = require("./lib.js");
const fs = require("fs");
const path = require("path");
const { check, calls, clear, settle } = t;
(async () => {
  const browser = await t.chromium.launch();
  const { page, errors } = await t.start(browser);
  page.setDefaultTimeout(3000);
  const emit = async (name, p) => { await page.evaluate(([n, p]) => __emit(n, p), [name, p]); await settle(page); };
  const card = () => page.evaluate(() => [...document.querySelectorAll("#prompts .prompt")].map((c) => c.textContent).join("|"));
  const press = async (label) => { await page.locator("#prompts .prompt button", { hasText: label }).first().click(); await settle(page); };
  const tab = await page.evaluate(() => ({ id: Seek.state.active, url: Seek.activeTab().url }));

  console.log("== a page that hangs");
  await emit("hung", { tabId: tab.id, on: true });
  check(/isn't answering/.test(await card()), "a card asks: " + (await card()));
  await emit("hung", { tabId: tab.id, on: true });
  check((await page.locator("#prompts .prompt").count()) === 1, "told twice, one card");
  await emit("hung", { tabId: tab.id, on: false });
  check((await card()) === "", "it goes by itself when the page is back");
  await emit("hung", { tabId: tab.id, on: true }); await press("Wait");
  await emit("hung", { tabId: tab.id, on: true });
  check((await card()) === "", "after Wait it leaves you alone for a while");
  await emit("hung", { tabId: tab.id, on: false }); await emit("hung", { tabId: tab.id, on: true }); await press("Reload");
  check((await calls(page, "restart_page")).some((c) => c.id === tab.id), "Reload gives it a new page");
  await emit("hung", { tabId: 99, on: true });
  check((await card()) === "", "another tab's card isn't shown here");
  await emit("hung", { tabId: 99, on: false });

  console.log("== a blocked pop-up");
  const host = new URL(tab.url).hostname.replace(/^www\./, ""), blocked = { tabId: tab.id, host, origin: new URL(tab.url).origin, space: "1", private: false, url: "https://pop.example/" };
  await emit("popup-blocked", blocked); await clear(page); await press("Open it");
  check((await calls(page, "open_url"))[0]?.input === "https://pop.example/", "Open it opens it");
  await emit("popup-blocked", blocked); await clear(page); await press("Always allow");
  const set = (await calls(page, "permission_set"))[0];
  check(set && set.kind === "popups" && set.value === "allow" && set.origin === blocked.origin, "Always allow is kept for the site: " + JSON.stringify(set));

  console.log("== Website broken?");
  await page.evaluate(() => {
    __answers.website_broken = () => true; __answers.diagnosis = () => "Website broken in Seek";
    Object.defineProperty(navigator, "clipboard", { value: { writeText: async (s) => { window.__copied = s; } } });
    Seek.pageMenu(200, 200);
  });
  await settle(page);
  await page.getByText("Website broken?").click(); await settle(page);
  check((await calls(page, "website_broken"))[0]?.id === tab.id, "one click in the page menu");
  check(/without the ad blocker/.test(await card()), "and a card says what happened: " + (await card()));
  await page.screenshot({ path: path.join(t.S, "broken.png") });
  await press("Copy diagnosis");
  check((await page.evaluate(() => window.__copied)) === "Website broken in Seek", "the diagnosis is copied");
  await clear(page); await press("Block ads again");
  const e = (await calls(page, "edit_site"))[0];
  check(e && e.host === host && e.adblockOff === false && (await calls(page, "go"))[0]?.to === "reload", "Block ads again puts it back and reloads");
  check((await card()) === "", "and the card goes");
  check(!errors.length, "no errors: " + errors[0]);
  await page.close();

  console.log("== what the diagnosis is made of");
  const p = await browser.newPage();
  await p.addInitScript(fs.readFileSync(path.join(__dirname, "../../src-tauri/scripts/trouble.js"), "utf8"));
  await p.route("**/*", (r) => r.request().url().endsWith("/") ? r.fulfill({ contentType: "text/html", body: "<img src=/gone.png><img src=/gone.png><script>setTimeout(()=>nope(),0);Promise.reject(new Error('late'))</script>" }) : r.abort());
  await p.goto("https://broken.example/"); await p.waitForTimeout(300);
  const said = JSON.stringify(await p.evaluate(() => __seekTrouble()));
  check(/"file","img","https:\/\/broken.example\/gone.png",2/.test(said) && /nope is not defined/.test(said) && /"late"/.test(said), "files that don't load, script errors: " + said);
  await browser.close();
  t.done();
})();
