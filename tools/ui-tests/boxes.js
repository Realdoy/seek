// What websites ask (ui/boxes.js), the print window (ui/print.js), and Seek's own
// "are you sure?". SHOTS=<folder> saves pictures.
const { chromium, start, info, calls, clear, settle, check, done } = require("./lib");
const SHOTS = process.env.SHOTS;
(async () => {
  const b = await chromium.launch();
  const say = (page, o) => page.evaluate((o) => __emit("box", o), o);
  const dialog = (page) => page.evaluate(() => { const d = document.querySelector("dialog[open]"); return d && { title: d.querySelector("h4").textContent, text: d.querySelector("p")?.textContent || "", buttons: [...d.querySelectorAll("button")].map((x) => x.textContent), at: document.activeElement.textContent || document.activeElement.type, tick: d.querySelector("label")?.textContent || "" }; });
  const press = async (page, label) => { await page.locator("dialog[open]").getByRole("button", { name: label, exact: true }).click(); await settle(page); };
  const shot = async (page, name) => { if (SHOTS) { await page.waitForTimeout(250); await page.screenshot({ path: `${SHOTS}/${name}.png` }); } };
  for (const theme of ["light", "dark"]) {
    const { page, errors } = await start(b, { settings: { theme } });
    await say(page, { id: 1, tab: 1, kind: "alert", host: "example.com", text: "Saved.\n<b>Not bold</b>", more: false }); await settle(page);
    let d = await dialog(page);
    check(d.title === "example.com says" && d.text.includes("<b>Not bold</b>") && d.buttons.join() === "OK" && d.at === "OK" && !d.tick, "a message " + JSON.stringify(d));
    check((await calls(page, "cover")).at(-1).on === true && (await calls(page, "box_open")).length === 1, "over the page, with the keyboard");
    await shot(page, `alert-${theme}`);
    await page.keyboard.press("Enter"); await settle(page);
    let a = (await calls(page, "box_answer")).at(-1);
    check(a.id === 1 && a.yes === true && !(await dialog(page)), "Enter answers");
    check((await calls(page, "cover")).at(-1).on === false, "the page is back");

    // Two at once: one after the other, the page doesn't flash in between.
    await clear(page);
    await say(page, { id: 2, tab: 1, kind: "confirm", host: "example.com", text: "Really?", more: true });
    await say(page, { id: 3, tab: 1, kind: "prompt", host: "", text: "Your name?", value: "Numa", more: true }); await settle(page);
    d = await dialog(page);
    check(d.title === "example.com asks" && d.buttons.join() === "Cancel,OK" && d.at === "OK" && /No more/.test(d.tick), "a question " + JSON.stringify(d));
    await page.keyboard.press("Escape"); await settle(page);
    a = (await calls(page, "box_answer")).at(-1);
    check(a.id === 2 && a.yes === false, "Esc says no");
    d = await dialog(page);
    check(d && d.title === "This page asks", "then the next one");
    check(!(await calls(page, "cover")).some((c) => c.on === false), "the page stays covered in between");
    await page.keyboard.type("Moien"); await page.locator("dialog[open] label").click(); await page.keyboard.press("Tab");
    await shot(page, `prompt-${theme}`);
    await press(page, "OK");
    a = (await calls(page, "box_answer")).at(-1);
    check(a.id === 3 && a.yes && a.values[0] === "Moien" && a.tick === true, "text and tick " + JSON.stringify(a));

    // Signing in to a server
    await say(page, { id: 4, tab: 1, kind: "login", host: "192.168.1.1", secure: false, again: true }); await settle(page);
    d = await dialog(page);
    check(/isn't private/.test(d.text) && /wasn't right/.test(d.text), "a sign-in says what's wrong");
    await page.keyboard.type("admin"); await page.keyboard.press("Enter"); await page.keyboard.type("secret");
    await shot(page, `login-${theme}`);
    await page.keyboard.press("Enter"); await settle(page);
    a = (await calls(page, "box_answer")).at(-1);
    check(a.id === 4 && a.yes && a.values.join() === "admin,secret", "name, Enter, password, Enter " + JSON.stringify(a));

    // Another app: no answer in the first half second
    await say(page, { id: 5, tab: 1, kind: "app", host: "zoom.us", app: "Zoom Meetings", scheme: "zoommtg", keep: true }); await page.waitForTimeout(100);
    d = await dialog(page);
    await page.locator("dialog[open]").getByRole("button", { name: "Open", exact: true }).click({ force: true });
    check(!!(await dialog(page)), "a click at once does nothing");
    check(d.title === "Open Zoom Meetings?" && d.at === "Cancel" && d.tick === "Always open it from zoom.us", "an app " + JSON.stringify(d));
    await page.waitForTimeout(500);
    await shot(page, `app-${theme}`);
    await press(page, "Open");
    check((await calls(page, "box_answer")).at(-1).yes === true, "then it does");
    await say(page, { id: 6, tab: 1, kind: "app", host: "x.lu", app: null, scheme: "foo" }); await settle(page);
    d = await dialog(page);
    check(d.buttons.join() === "OK" && d.text.includes("foo:"), "no app for it"); await press(page, "OK");
    await say(page, { id: 7, tab: 1, kind: "leave", host: "x.lu", text: "x" }); await settle(page);
    d = await dialog(page);
    check(d.buttons.join() === "Stay,Leave" && d.at === "Stay", "leaving a page"); await shot(page, `leave-${theme}`); await press(page, "Stay");
    check(!errors.length, "no errors " + errors.join("; "));
    await page.close();
  }
  { // Another tab asks: a card, then the question when you go there
    const { page, errors } = await start(b);
    await say(page, { id: 1, tab: 2, kind: "alert", host: "b.lu", text: "hi" }); await settle(page);
    check(!(await dialog(page)) && (await page.locator("#prompts .prompt").innerText()).includes("b.lu is asking something"), "a card for a tab behind");
    await shot(page, "card");
    await page.locator("#prompts .prompt .btn").click(); await settle(page); await settle(page);
    check((await dialog(page))?.title === "b.lu says" && !(await page.locator("#prompts .prompt").count()), "Show goes there");
    // Away without an answer, and back
    await page.evaluate(() => { __state.active = 1; __emit("tabs", __answers.snapshot()); }); await settle(page);
    check(!(await dialog(page)) && !(await calls(page, "box_answer")).length, "another tab: put away, not answered");
    await page.evaluate(() => { __state.active = 2; __emit("tabs", __answers.snapshot()); }); await settle(page);
    check((await dialog(page))?.title === "b.lu says", "and there again");
    await page.evaluate(() => __emit("boxes-gone", { ids: [1] })); await settle(page);
    check(!(await dialog(page)) && !(await calls(page, "box_answer")).length && !(await page.locator("#prompts .prompt").count()), "its page went: gone");
    // One of Seek's own is open: after it
    await page.evaluate(() => { window.said = Seek.sure("Sure?", "x", "Do it"); }); await settle(page);
    await say(page, { id: 2, tab: 2, kind: "alert", host: "b.lu", text: "hi" }); await settle(page);
    check((await dialog(page)).title === "Sure?", "Seek's own question first"); await press(page, "Do it");
    check(await page.evaluate(() => window.said) === true && (await dialog(page))?.title === "b.lu says", "then the page's"); await press(page, "OK");
    check(!errors.length, "no errors " + errors.join("; "));
    await page.close();
  }
  { // Lost pages
    const { page } = await start(b);
    const lost = (failed) => page.evaluate((f) => { __state.tabs[0].failed = f; __emit("tabs", __answers.snapshot()); }, failed);
    const shown = () => page.evaluate(() => [...document.querySelectorAll("#unreached button")].filter((x) => x.offsetParent).map((x) => x.textContent).join());
    await lost("cert"); check((await shown()) === "Go back,Details", "not safe: back or details " + (await shown())); await shot(page, "cert");
    await page.locator("#unreached-more").click(); await page.locator("#unreached-back").click();
    check((await calls(page, "show_engine_page"))[0].id === 1 && (await calls(page, "leave_unsafe"))[0].id === 1, "both do it");
    for (const w of ["missing", "denied", "broken", "loop", "odd", "refused"]) { await lost(w); check((await shown()) === "Try again" && (await page.locator("#unreached .crash-title").innerText()).length > 5, w); }
    await lost("missing"); await shot(page, "missing");
    await page.close();
  }
  for (const theme of ["light", "dark"]) { // Printing
    const { page, errors } = await start(b, { settings: { theme } });
    await page.evaluate(() => {
      SeekOS.win = true;
      __answers.print_start = () => ({ printers: ["Brother HL-L2350DW", "Canon"], usual: "Canon", paper: "a4" });
      __answers.print_preview = ({ o }) => { if (o.pages === "x") throw "Pages look like this: 1-3, 5"; return 3; };
      __answers.print_page = ({ n }) => { const c = Object.assign(document.createElement("canvas"), { width: 778, height: 1100 }), g = c.getContext("2d"); g.fillStyle = "#fff"; g.fillRect(0, 0, 778, 1100); g.fillStyle = "#222"; g.font = "40px Georgia"; g.fillText("A page, sheet " + n, 60, 110); g.fillStyle = "#999"; for (let y = 170; y < 1000; y += 34) g.fillRect(60, y, 560 + (y * 37) % 100, 10); return c.toDataURL(); };
      __answers.print_save = () => "A page.pdf"; __emit("print");
    });
    await page.waitForTimeout(400);
    check((await info(page)).overlay === "utility" && (await page.locator(".print-nav span").innerText()) === "1 of 3", "the print window");
    await shot(page, `print-${theme}`);
    await page.locator(".print-nav button").nth(1).click(); await settle(page);
    check((await calls(page, "print_page")).at(-1).n === 2, "the next page");
    await page.locator(".print-set input[placeholder]").fill("x"); await page.waitForTimeout(600);
    check((await page.locator(".print-note").innerText()).includes("1-3, 5") && await page.locator(".print-set .btn.primary").isDisabled(), "says what is wrong");
    await page.locator(".print-set input[placeholder]").fill("1-2"); await page.waitForTimeout(600);
    await page.locator(".print-set .btn.primary").click(); await settle(page);
    let p = (await calls(page, "print_go"))[0];
    check(p && p.o.printer === "Canon" && p.o.pages === "1-2" && p.o.copies === 1 && p.o.color === true && !(await info(page)).overlay, "goes to the printer " + JSON.stringify(p));
    await page.evaluate(() => __emit("print")); await page.waitForTimeout(300);
    await page.locator(".print-set select").first().selectOption(""); await settle(page);
    check(!(await page.getByText("Copies").isVisible()) && (await page.locator(".print-set .btn.primary").innerText()) === "Save", "as a PDF");
    await page.locator(".print-more summary").click(); await shot(page, `print-pdf-${theme}`);
    await page.locator(".print-set .btn.primary").click(); await settle(page);
    check((await calls(page, "print_save")).length === 1 && (await calls(page, "print_go")).length === 1, "saved");
    check(!errors.length, "no errors " + errors.join("; "));
    await page.close();
  }
  { // "chrome://settings" typed
    const { page } = await start(b);
    await page.evaluate(() => { __answers.is_address = () => false; Seek.openPalette("new", "chrome://downloads"); }); await settle(page);
    await page.keyboard.press("Enter"); await page.waitForTimeout(300);
    check((await info(page)).panel && !(await calls(page, "open_url")).length, "Seek's own page for another browser's address");
    await page.close();
  }
  await b.close();
  done();
})();
