// What a web page could try on Seek's own interface: cards that pop up under the
// pointer, long addresses, odd names, dropped links.
const { chromium, start, calls, clear, settle, check, S, done } = require("./lib.js");
const ask = (id) => ({ id, tabId: 1, host: `site${id}.example`, kind: "camera", what: "use your camera", choices: ["once", "always", "block", "never"] });
(async () => {
  const b = await chromium.launch();
  await Promise.all([
    (async () => {
      const { page, errors } = await start(b);
      await page.evaluate((p) => __emit("permission", p), ask(1));
      const button = page.locator("#prompts .btn").first();
      await button.click();
      check(!(await calls(page, "permission_answer")).length, "a card that just appeared takes no click");
      await page.waitForTimeout(550);
      for (const id of [2, 3]) await page.evaluate((p) => __emit("permission", p), ask(id));
      check(/site1\.example/.test(await page.locator("#prompts").innerText()), "newer questions don't push the first one away");
      check(!/site3\.example/.test(await page.locator("#prompts").innerText()), "the third waits its turn");
      await page.waitForTimeout(550);
      await button.click(); await settle(page);
      check((await calls(page, "permission_answer")).map((c) => c.id).join() === "1", "and then takes the answer");
      check(!errors.length, errors.join());
    })(),
    (async () => {
      const { page } = await start(b);
      await page.evaluate(() => { __state.tabs[0].url = "https://accounts.google.com.sign-in.verify.your.account.today.really-long-name.evil.example/"; __emit("tabs", JSON.parse(JSON.stringify(__state))); });
      const seen = await page.evaluate(() => {
        const h = document.querySelector("#address .host"), t = h.firstChild.firstChild, r = document.createRange(), box = h.getBoundingClientRect();
        r.setStart(t, t.length - 12); r.setEnd(t, t.length);
        const end = r.getBoundingClientRect();
        return { cut: h.scrollWidth > h.clientWidth, end: end.left >= box.left && end.right <= box.right + 1, text: t.data };
      });
      check(seen.cut && seen.end, `a long address keeps its end in sight (${JSON.stringify(seen)})`);
      await page.locator("#address").screenshot({ path: S + "/seek-address.png" });
      await page.evaluate(() => { __state.tabs[0].url = "https://192.168.1.10:8080/"; __emit("tabs", JSON.parse(JSON.stringify(__state))); });
      check(await page.locator("#address .host").innerText() === "192.168.1.10", "numbers stay in order");
    })(),
    (async () => {
      const { page } = await start(b);
      const drop = (type, on) => page.evaluate(([t, sel]) => {
        const d = new DataTransfer(); d.setData(t, "https://evil.example/");
        return !document.querySelector(sel).dispatchEvent(new DragEvent("drop", { dataTransfer: d, bubbles: true, cancelable: true }));
      }, [type, on]);
      check(await drop("text/uri-list", "body"), "a dropped link doesn't open in place of Seek");
      check(!(await drop("text/plain", "body")), "plain text is left alone");
    })(),
    (async () => {
      const { page, errors } = await start(b);
      await page.evaluate(() => Seek.openPanel("settings"));
      await settle(page);
      await page.fill(".nav-search", "amp ads"); await page.waitForTimeout(900);
      check(!/&amp;|&lt;|<mark>/.test(await page.locator("#overlay").innerText()), "marks in the settings search leave the text whole");
      await page.fill(".nav-search", "ads mark"); await page.waitForTimeout(300);
      check(!/&|mark>/.test((await page.locator("#overlay mark").allInnerTexts()).join()), "also when a word is in the mark itself");
      check(!errors.length, errors.join());
    })(),
    (async () => {
      // One command failing at the start must not keep the cards away.
      const page = await b.newPage();
      await page.addInitScript({ path: require("path").join(__dirname, "stub.js") });
      await page.addInitScript(() => {
        const real = __TAURI__.core.invoke;
        __settings.askedDefault = false;
        __TAURI__.core.invoke = (cmd, a) => (cmd === "cards_list" ? Promise.reject("locked") : cmd === "default_browser_status" ? Promise.resolve(false) : real(cmd, a));
      });
      await page.goto(require("url").pathToFileURL(require("path").join(__dirname, "../../ui/index.html")).href);
      await page.waitForTimeout(500);
      check(/default browser/.test(await page.locator("#prompts").innerText()), "the default-browser card still comes when the cards can't be read");
    })(),
  ]);
  await b.close();
  done();
})();
