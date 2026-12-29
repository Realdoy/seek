// Your own Vaultwarden server: Settings > Passwords, the key menu, the "Save password?" card.
const t = require("./lib.js");
const { check, calls, clear, settle } = t;
const shot = (page, name) => process.env.SHOTS && page.screenshot({ path: `${process.env.SHOTS}/${name}.png` });
(async () => {
  const browser = await t.chromium.launch();
  const { page, errors } = await t.start(browser, { size: [1100, 900] });
  page.setDefaultTimeout(3000);
  await page.evaluate(() => {
    const on = { connected: true, locked: false, server: "https://vault.example.com", email: "me@example.com", count: 42, synced: Date.now() / 1000 - 300, keep: true, save: true, problem: "" };
    window.__vault = { connected: false };
    window.__reply = () => (window.__vault = { ...on });
    const mine = { host: "site2.example", user: "local", site: "site2.example", vault: "" };
    const theirs = { host: "site1.example", user: "me", site: "site1.example", vault: "id-1" };
    Object.assign(__answers, {
      vault_status: () => __vault,
      vault_connect: (a) => __reply(a),
      vault_sync: () => __vault,
      vault_set: (a) => (window.__vault = { ...__vault, ...a }),
      vault_disconnect: () => { window.__vault = { connected: false }; },
      passwords_list: () => (__vault.connected && !__vault.locked ? [theirs, mine] : [mine]),
      password_reveal: ({ vault }) => (vault === "id-1" ? "from the vault" : "own"),
    });
    Seek.openPanel("settings", "passwords");
  });
  await settle(page);
  const box = page.locator(".vault-box");
  const press = async (label) => { await box.locator("button", { hasText: label }).click(); await settle(page); };
  const says = () => box.locator(".pw-edit small").textContent();

  console.log("== connecting");
  await press("Connect"); await shot(page, "connect");
  await page.evaluate(() => { window.__reply = () => { throw "Username or password is incorrect. Try again"; }; });
  await page.keyboard.type("vault.example.com"); await page.keyboard.press("Tab");
  await page.keyboard.type("me@example.com"); await page.keyboard.press("Tab");
  await page.keyboard.type("wrong"); await page.keyboard.press("Enter"); await settle(page);
  check(/incorrect/.test(await says()), "a wrong password says so");
  check((await box.locator("input").nth(0).inputValue()) === "vault.example.com", "and what you typed stays");

  console.log("== a second step");
  await page.evaluate(() => { window.__reply = ({ code }) => (code && code.code === "123456" ? (window.__vault = { connected: true, locked: false, server: "https://vault.example.com", email: "me@example.com", count: 42, synced: Date.now() / 1000 - 300, keep: true, save: true, problem: "" }) : { code: [0, 1] }); });
  await box.locator("input[type=password]").fill("right");
  await press("Connect");
  check(/authenticator/.test(await says()), "asks for the app's code"); await shot(page, "code");
  await clear(page);
  await box.locator("select").selectOption("1"); await settle(page);
  check((await calls(page, "vault_connect"))[0]?.code?.kind === 1, "email: the server is asked to send one");
  check(/email with a code/.test(await says()), "and says to look there");
  await box.locator("input[placeholder=Code]").fill("123456"); await press("Connect");
  const last = (await calls(page, "vault_connect")).pop();
  check(last.keep === true && last.code.code === "123456" && last.password === "right", "the code goes with the password");
  check(/42 website logins/.test(await box.textContent()), "connected"); await shot(page, "connected");
  check((await box.locator("input").count()) === 0, "no password left on the page");

  console.log("== its logins");
  const row = page.locator(".list-rows .lrow", { hasText: "site1.example" });
  check((await row.locator(".from").count()) === 1 && (await row.locator("[title=Edit], [title=Delete]").count()) === 0, "marked, and not changed here");
  await row.locator("[title='Show password']").click(); await settle(page);
  check((await row.locator(".pw-dots").textContent()) === "from the vault", "the eye shows the vault's");
  const own = page.locator(".list-rows .lrow", { hasText: "site2.example" });
  check((await own.locator(".from").count()) === 0 && (await own.locator("[title=Edit]").count()) === 1, "Seek's own as before");
  await box.locator(".opt", { hasText: "Save new passwords there" }).locator(".switch").click(); await settle(page);
  check((await calls(page, "vault_set"))[0]?.save === false, "the switch");

  console.log("== changed elsewhere");
  await page.evaluate(() => { __vault = { ...__vault, locked: true, problem: "Your server signed Seek out." }; __emit("passwords", {}); }); await settle(page);
  check(/signed Seek out/.test(await box.textContent()) && (await box.locator("input").count()) === 1, "signed out: only the master password is asked"); await shot(page, "locked");
  check((await row.count()) === 0, "and its logins are gone from the list");
  await box.locator("input").fill("half typ");
  await page.evaluate(() => __emit("passwords", {})); await settle(page);
  check((await box.locator("input").inputValue()) === "half typ", "news doesn't take what you're typing");
  await press("Disconnect");
  await page.locator("dialog[open]").getByRole("button", { name: "Disconnect" }).click(); await page.waitForTimeout(250);
  check((await calls(page, "vault_disconnect")).length === 1 && /Connect your own/.test(await box.textContent()), "disconnect");
  await page.close();

  console.log("== the key menu and the card");
  const { page: p, errors: e2 } = await t.start(browser);
  await p.evaluate(async () => {
    __answers.passwords_list = () => [{ host: "site1.example", user: "me", site: "site1.example", vault: "id-1" }];
    __answers.password_answer = () => true;
    await Seek.refreshPw(); Seek.keyMenu(100, 100);
  });
  await settle(p);
  await p.locator("#menu", { hasText: "me · Vaultwarden" }).getByText("me · Vaultwarden").click(); await settle(p);
  check((await calls(p, "fill_login"))[0]?.vault === "id-1", "the key menu fills in the vault's");
  await p.evaluate(() => __emit("pwsave", { tabId: 1, host: "site1.example", user: "me", update: false })); await settle(p);
  await p.locator("#prompts .prompt button", { hasText: "Save" }).click(); await settle(p);
  check(/your Vaultwarden/.test(await p.evaluate(() => document.querySelector("#toast").textContent)), "the card says where it went");
  check(!errors.length && !e2.length, "no errors: " + [...errors, ...e2][0]);
  await browser.close();
  t.done();
})();
