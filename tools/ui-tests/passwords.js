// "Save password?": the card in Seek's column, and what fill.js tells Seek after a sign-in.
const t = require("./lib.js");
const fs = require("fs");
const path = require("path");
const { check, calls, clear, settle } = t;
const FILL = fs.readFileSync(path.join(__dirname, "../../src-tauri/scripts/fill.js"), "utf8");
(async () => {
  const browser = await t.chromium.launch();
  const { page, errors } = await t.start(browser);
  page.setDefaultTimeout(3000);
  const offer = (o = {}) => page.evaluate((p) => __emit("pwsave", p), { tabId: 1, host: "site1.example", user: "me", update: false, ...o });
  const cards = () => page.locator("#prompts .prompt").count();
  const press = async (label) => { await page.locator("#prompts .prompt button", { hasText: label }).click(); await settle(page); };
  const toast = () => page.evaluate(() => document.querySelector("#toast")?.textContent || "");

  console.log("== the card answers the first click");
  await offer(); await settle(page); await press("Save");
  check((await cards()) === 0 && (await calls(page, "password_answer")).length === 1, "one offer: Save saves and closes");
  // A second try at signing in: the same site and name again, maybe another password.
  for (const label of ["Save", "Never here"]) {
    await clear(page);
    await offer(); await settle(page); await offer(); await settle(page);
    check((await cards()) === 1, `offered twice: one card (${label})`);
    await press(label);
    check((await cards()) === 0, `offered twice: ${label} closes it`);
    await page.reload(); await page.waitForTimeout(150);
  }
  await offer(); await offer(); await settle(page);
  await page.locator("#prompts .prompt .x").click(); await settle(page);
  check((await cards()) === 0, "offered twice: the X closes it");

  console.log("== a click while another card changes");
  await page.reload(); await page.waitForTimeout(150);
  await page.evaluate(() => __emit("agent", { working: true, agent: "Claude", tabId: 2, doing: "Reading" }));
  await offer(); await settle(page); await clear(page);
  const b = await page.locator("#prompts .prompt button", { hasText: "Save" }).boundingBox();
  await page.mouse.move(b.x + b.width / 2, b.y + b.height / 2);
  await page.mouse.down();
  await page.evaluate(() => __emit("agent", { working: true, agent: "Claude", tabId: 2, doing: "Clicking" }));
  await page.mouse.up(); await settle(page);
  check((await calls(page, "password_answer")).length === 1, "an agent's next step doesn't eat the click");
  check(/Clicking/.test(await page.locator("#prompts").textContent()), "and its card still follows");

  console.log("== saving that fails says so");
  await page.reload(); await page.waitForTimeout(150);
  await page.evaluate(() => { __answers.password_answer = () => { throw "Couldn't save it."; }; });
  await offer(); await settle(page); await press("Save");
  check((await cards()) === 1, "the card stays, to try again");
  check(/Couldn't save it/.test(await page.locator("#prompts .prompt").textContent()), "it says why, on the card");
  await page.evaluate(() => { __answers.password_answer = () => new Promise((ok) => (window.__ok = ok)); });
  await clear(page); await press("Save");
  check(/Saving/.test(await page.locator("#prompts .prompt").textContent()), "a slow server: it says it's saving");
  await page.locator("#prompts .btn.primary").click(); await settle(page);
  check((await calls(page, "password_answer")).length === 1, "a second click meanwhile sends nothing");
  await page.evaluate(() => __ok(true)); await settle(page);
  check((await cards()) === 0 && /Vaultwarden/.test(await toast()), "then it's saved");

  console.log("== your own server can't be reached");
  const why = "This computer can't find your server (nas.tail1234.ts.net). Is Tailscale on and connected here?";
  const offline = (v) => page.evaluate(([why, v]) => {
    __answers.vault_status = () => v;
    __answers.password_answer = ({ action }) => { if (action === "save") throw why; return false; };
  }, [why, v]);
  const extra = () => page.locator("#prompts .prompt button", { hasText: "Save in Seek" }).count();
  await offline({ connected: true, locked: false, save: true });
  await offer(); await settle(page);
  check((await extra()) === 0, "at first only Save and Never here");
  await press("Save"); await press(/^Save$/);
  check((await extra()) === 1 && /Tailscale/.test(await page.locator("#prompts .prompt").textContent()), "it failed, twice: why, and one way to keep it in Seek");
  if (process.env.SHOTS) await page.locator("#prompts .prompt").screenshot({ path: `${process.env.SHOTS}/no-server.png` });
  await clear(page); await press("Save in Seek");
  check((await calls(page, "password_answer"))[0]?.action === "here" && (await cards()) === 0 && /saved in Seek/.test(await toast()), "it's saved in Seek");
  await offer({ update: true }); await settle(page); await press("Update");
  check((await extra()) === 0, "a changed password belongs where the login is: no second place");
  await page.locator("#prompts .prompt .x").click(); await settle(page);
  await offline({ connected: false });
  await offer(); await settle(page); await press("Save");
  check((await extra()) === 0, "no server connected: nothing about it");
  await page.locator("#prompts .prompt .x").click(); await settle(page);

  console.log("== messages are beside the page, not behind it");
  for (const layout of ["side", "top"]) {
    const { page: q } = await t.start(browser, { layout, area: layout === "top" ? [8, 48, 1264, 744] : null });
    const over = await q.evaluate(() => {
      Seek.toast("Your server isn't answering. Is it on, and are you at home?");
      const a = document.querySelector("#toast").getBoundingClientRect(), b = document.querySelector("#stage").getBoundingClientRect();
      return { seen: !!Seek.activeTab(), over: a.right > b.left + 1 && a.left < b.right - 1 && a.bottom > b.top + 1 && a.top < b.bottom - 1, a: [a.left, a.top, a.right, a.bottom], b: [b.left, b.top] };
    });
    check(over.seen && !over.over && over.a[0] >= 0 && over.a[1] >= 0, `${layout}: ${JSON.stringify(over)}`);
    if (process.env.SHOTS) await q.screenshot({ path: `${process.env.SHOTS}/toast-${layout}.png` });
    await q.close();
  }
  check(!errors.length, "no errors: " + errors[0]);
  await page.close();

  console.log("== is it you?");
  const { page: own } = await t.start(browser, { settings: { askOwner: true } });
  own.setDefaultTimeout(3000);
  await own.evaluate(() => {
    __answers.passwords_list = () => [{ host: "site1.example", user: "me" }];
    __answers.cards_list = () => [{ id: 1, label: "Visa 1234", name: "Me", exp: "01/30" }];
    __answers.owner_can_ask = () => true;
    __answers.password_reveal = __answers.card_get = () => { if (window.__no) throw "Not shown"; return window.__card || "hunter2"; };
    window.__no = true;
    Seek.openPanel("settings", "passwords");
  });
  await settle(own);
  const row = own.locator(".list-rows .lrow", { hasText: "site1.example" });
  const said = async (what) => { check(/Not shown/.test(await own.evaluate(() => document.querySelector("#toast").textContent)), `${what}: says why`); await own.evaluate(() => (document.querySelector("#toast").textContent = "")); };
  await row.locator("[title='Show password']").click(); await settle(own);
  check(/•/.test(await row.locator(".pw-dots").textContent()), "a no: the dots stay"); await said("eye");
  await row.locator("[title=Edit]").click(); await settle(own);
  check((await own.locator(".pw-edit").count()) === 0, "a no: no form"); await said("edit");
  await own.evaluate(() => (window.__no = false));
  await row.locator("[title='Show password']").click(); await settle(own);
  check((await row.locator(".pw-dots").textContent()) === "hunter2", "a yes: the password");
  await row.locator("[title=Edit]").click(); await settle(own);
  check((await own.locator(".pw-edit input[type=password]").inputValue()) === "hunter2", "a yes: the form has it");
  await own.evaluate(() => { __answers.set_settings = () => { throw "Not shown"; }; });
  const sw = own.locator(".opt", { hasText: "Ask if it's you" }).locator(".switch").first();
  await sw.click(); await settle(own);
  check(await sw.evaluate((b) => b.classList.contains("on")), "turning it off needs a yes too"); await said("switch");
  await own.evaluate(() => { __answers.owner_can_ask = () => false; window.__no = true; Seek.openPanel("settings", "passwords", null); });
  await own.evaluate(() => Seek.openPanel("settings", "cards")); await settle(own);
  check(/Set up a PIN/.test(await own.locator(".opt", { hasText: "Ask if it's you" }).last().textContent()), "no PIN: it says how to get one");
  await own.locator(".lrow", { hasText: "Visa 1234" }).locator("[title=Edit]").click(); await settle(own);
  check((await own.locator(".card-edit").count()) === 0, "a card: a no keeps it closed"); await said("card");

  console.log("== an extension's update that wants more");
  await own.evaluate(() => {
    __answers.extensions_list = () => [{ id: "x", storeId: "s", name: "uBlock", version: "1", enabled: true, access: [], newer: { version: "2", access: ["Read and change cookies"] } }];
    Seek.openPanel("settings", "extensions"); __emit("extensions", null);
  });
  await settle(own);
  check(/uBlock wants more/.test(await own.evaluate(() => document.querySelector("#toast").textContent)), "a word about it");
  check(/Read and change cookies/.test(await own.locator(".ext-offer").textContent()), "what it wants");
  await own.locator(".ext-offer button").click(); await settle(own);
  check((await calls(own, "extension_add"))[0]?.id === "s", "and a yes adds it");
  await own.close();

  console.log("== what the page sends");
  const site = async (html) => {
    const p = await browser.newPage();
    p.setDefaultTimeout(3000);
    await p.addInitScript(() => { window.chrome = window.chrome || {}; window.__sent = []; chrome.webview = { postMessage: (s) => __sent.push(JSON.parse(s)), addEventListener(_, f) { (window.__heard ||= []).push(f); } }; });
    await p.addInitScript(FILL);
    await p.route("**/*", (r) => r.fulfill({ contentType: "text/html", body: html }));
    await p.goto("https://login.example/");
    return p;
  };
  const last = (p) => p.evaluate(() => __sent.filter((m) => m.seek === "pwsave").map((m) => [m.user, m.pass]).pop());
  const FORM = (more = "") => `<form onsubmit="event.preventDefault();${more}"><input name=email type=email><input id=p name=pw type=password>
    <button type=button id=eye onclick="p.type=p.type==='password'?'text':'password'">Show</button><button id=go>Sign in</button></form>`;
  let p = await site(FORM());
  await p.fill("[name=email]", "me@x.example"); await p.fill("#p", "secret1"); await p.click("#go");
  check(String(await last(p)) === "me@x.example,secret1", "plain form: " + await last(p));
  await p.close();
  p = await site(FORM());
  await p.fill("[name=email]", "me@x.example"); await p.fill("#p", "sec"); await p.click("#eye"); await p.fill("#p", "secret2"); await p.click("#go");
  check(String(await last(p)) === "me@x.example,secret2", "password shown as text: " + await last(p));
  await p.close();
  p = await site(FORM("this.remove()"));
  await p.click("#eye"); await p.fill("[name=email]", "me@x.example"); await p.fill("#p", "secret3"); await p.press("#p", "Enter");
  check(String(await last(p)) === "me@x.example,secret3", "shown before typing: " + await last(p));
  await p.close();
  console.log("== fields inside web components");
  // Each field in a component of its own (as Reddit does), the whole form in one, and one that comes later.
  const NEST = `<script>
    const make = (name, html) => customElements.define(name, class extends HTMLElement { connectedCallback() { this.attachShadow({ mode: "open" }).innerHTML = html(this); } });
    make("x-input", (e) => "<label>" + e.id + "<input name=" + e.id + " type=" + e.getAttribute("type") + "></label>");
    make("x-button", () => "<button><span>Sign in</span></button>");
    make("x-login", () => "<input name=search placeholder=Search><x-input id=email type=email></x-input><x-input id=pw type=password></x-input><x-button></x-button>");
    make("x-form", () => "<form onsubmit='event.preventDefault()'><input name=email type=email><input name=pw type=password><button>Go</button></form>");
  </script>`;
  const give = (p, list) => p.evaluate((l) => __heard.forEach((f) => f({ data: { seekPw: l } })), list);
  const value = (p, name) => p.locator(`input[name=${name}]`).inputValue();
  for (const [what, body] of [["one component for each field", "<x-login></x-login>"], ["the form in one component", "<x-form></x-form>"]]) {
    p = await site(NEST + body);
    await p.waitForTimeout(100);
    check(await p.evaluate(() => __sent.some((m) => m.seek === "pw")), what + ": Seek is asked for logins");
    await give(p, [{ user: "me@x.example", pass: "s4" }]);
    check((await value(p, "email")) === "me@x.example" && (await value(p, "pw")) === "s4", what + ": filled");
    if (body.includes("login")) check((await value(p, "search")) === "", what + ": and nothing else is");
    await p.fill("input[name=pw]", "other5");
    await p.locator("button").click();
    check(String(await last(p)) === "me@x.example,other5", what + ": offered to save: " + await last(p));
    await p.close();
    p = await site(NEST + body);
    await p.fill("input[name=email]", "me@x.example"); await p.fill("input[name=pw]", "enter6"); await p.press("input[name=pw]", "Enter");
    check(String(await last(p)) === "me@x.example,enter6", what + ": also with Enter: " + await last(p));
    await p.close();
  }
  p = await site(NEST + "<main></main>");
  await p.waitForTimeout(3300); // past the last look
  await p.evaluate(() => document.querySelector("main").append(document.createElement("x-form")));
  await p.focus("input[name=pw]");
  check(await p.evaluate(() => __sent.some((m) => m.seek === "pw")), "a component that comes later: noticed when you click in it");
  await give(p, [{ user: "me@x.example", pass: "s7" }]);
  check((await value(p, "pw")) === "s7", "and filled");
  await p.close();
  console.log("== sign-ins without a real button or form");
  // What was sent survives the page it came from: many sites go to the next one at once.
  const visit = async (body, act, wait = 0) => {
    const p = await browser.newPage(), sent = [];
    p.setDefaultTimeout(3000);
    p.on("console", (m) => m.text().startsWith("SEEK ") && sent.push(JSON.parse(m.text().slice(5))));
    await p.addInitScript(() => { window.chrome = window.chrome || {}; chrome.webview = { postMessage: (s) => console.log("SEEK " + s), addEventListener() {} }; });
    await p.addInitScript(FILL);
    await p.route("**/*", (r) => r.fulfill({ contentType: "text/html", body: new URL(r.request().url()).pathname === "/" ? body : "<h1>Next</h1>" }));
    await p.goto("https://login.example/");
    await act(p);
    await p.waitForTimeout(wait || 300);
    await p.close();
    return String(sent.filter((m) => m.seek === "pwsave").map((m) => [m.user, m.pass]).pop() || "");
  };
  const BOX = (go, wrap = "div") => `<${wrap} id=box><input name=email type=email><input id=p name=pw type=password></${wrap}>${go}`;
  const enter = (go = "#go") => async (p) => { await p.fill("[name=email]", "me@x.example"); await p.fill("#p", "secret8"); await p.click(go); };
  const GOOD = "me@x.example,secret8", next = "setTimeout(()=>location.href='/home',100)", hide = "setTimeout(()=>{box.style.display='none';document.body.append('Hello')},100)";
  const saved = async (what, body, act = enter(), wait) => { const got = await visit(body, act, wait); check(got === GOOD, `${what}: ${got || "nothing"}`); };
  const quiet = async (what, body, act = enter()) => { const got = await visit(body, act, 2500); check(got === "", `${what}: nothing to save, got ${got || "nothing"}`); };
  const TWIN = `<input name=email type=email><input id=h name=pw type=password style="display:none"><input id=p oninput="h.value=this.value">`;
  await Promise.all([
    saved("a link as the button, then the next page", BOX(`<a id=go href="#" onclick="${next};return false">Sign in</a>`)),
    saved("a javascript: link", BOX(`<a id=go href="javascript:void(${next})">Sign in</a>`)),
    saved("a box as the button", BOX(`<div id=go style="cursor:pointer"><span>Sign in</span></div><script>go.addEventListener("click",()=>{${next}})</script>`)),
    saved("a box that sends the form by script", BOX(`<span id=go onclick="box.submit()">Sign in</span>`, "form action=/home")),
    saved("a box, and the form is only hidden", BOX(`<div id=go onclick="${hide}">Sign in</div>`), enter(), 1500),
    saved("a button in another form", BOX(`<form onsubmit="event.preventDefault();${next}"><button id=go>Sign in</button></form>`)),
    saved("a text box that shows dots", BOX(`<button id=go>Sign in</button>`).replace("type=password", "type=text style='-webkit-text-security:disc'")),
    saved("two boxes for one password, the readable one in use", TWIN + "<button id=go>Sign in</button>"),
    saved("and a box as the button", TWIN + `<div id=go onclick="${next}">Sign in</div>`),
    saved("in a component that takes its form away", `<x-l></x-l><script>customElements.define("x-l",class extends HTMLElement{connectedCallback(){const r=this.attachShadow({mode:"open"});r.innerHTML=\`${BOX("<div id=go style='cursor:pointer'>Sign in</div>")}\`;r.querySelector("#go").onclick=()=>setTimeout(()=>r.innerHTML="Hello",100)}})</script>`, enter(), 1500),
    quiet("Forgot your password", BOX(`<a id=go href="/forgot">Forgot?</a>`)),
    quiet("a click on nothing, then away", BOX(`<p id=go>Welcome</p><script>go.addEventListener("mouseup",()=>{${next}})</script>`)),
    quiet("a box that shows the password", BOX(`<div id=go onclick="p.type='text'">Show</div>`)),
    quiet("a masked code from a text message", BOX(`<button id=go>OK</button>`).replace("type=password", "type=text autocomplete=one-time-code style='-webkit-text-security:disc'")),
  ]);
  await browser.close();
  t.done();
})();
