const t = require("./lib.js");
const { check, info, calls, clear, settle } = t;
(async () => {
  const browser = await t.chromium.launch();
  const { page, errors } = await t.start(browser, { settings: { tint: 100 } });
  page.setDefaultTimeout(4000);
  const area = [260, 8, 1012, 784], outside = [266, 400];
  const out = async () => { await page.mouse.click(...outside); await settle(page); };
  const panel = async (section) => { await page.evaluate((s) => Seek.openPanel("settings", s), section); await page.waitForTimeout(300); };
  const closeAll = async () => { await page.evaluate(() => { document.querySelectorAll(".guarded").forEach((n) => (n._unsaved = null)); Seek.closeMenu(); Seek.closeOverlay(true); }); await settle(page); };
  const ask = () => page.locator("dialog[open]");
  const answer = async (label) => { await page.locator("dialog[open] button", { hasText: label }).click(); await settle(page); };

  console.log("== a menu over Settings: one layer per click");
  await panel("look");
  await page.evaluate(() => Seek.openMenu([{ label: "Item", run: () => (window.__ran = 1) }], 500, 300));
  await out();
  let s = await info(page);
  check(!s.menu && s.panel, "outside click with a menu over Settings closes the menu only");
  await out();
  check((await info(page)).overlay === null, "the next one closes Settings");
  await panel("look");
  await page.evaluate(() => Seek.openMenu([{ label: "Item", run: () => (window.__ran = 1) }], 500, 300));
  await page.locator("#menu button").click(); await settle(page);
  check((await info(page)).panel && (await page.evaluate(() => window.__ran)) === 1, "using a menu keeps its parent open");
  await page.evaluate(() => Seek.openMenu([{ label: "Item", run: () => 0 }], 500, 300));
  await page.keyboard.press("Escape"); await settle(page);
  s = await info(page); check(!s.menu && s.panel, "Esc closes the menu first");
  await page.keyboard.press("Escape"); await settle(page);
  check((await info(page)).overlay === null, "then Settings");

  console.log("== Ctrl+, from Seek's own interface");
  await page.keyboard.press("Control+,"); await settle(page);
  check((await info(page)).panel, "Ctrl+, opens");
  await page.keyboard.press("Control+,"); await settle(page);
  check((await info(page)).overlay === null, "Ctrl+, closes");

  console.log("== Phone preview from the command bar");
  // As in the app: giving the page the keyboard takes it from the interface.
  await page.evaluate(() => { __answers.cover = ({ on, focus }) => { if (!on && focus !== false) window.dispatchEvent(new Event("blur")); }; });
  for (const [where, a] of [["side column", area], ["narrow column", [190, 8, 1082, 784]], ["top bar", [8, 84, 1264, 708]]]) {
    await page.evaluate((v) => { Seek.area = v; Seek.openPalette("tabs"); }, a);
    await page.locator(".palette input").fill("phone preview"); await settle(page);
    await page.locator(".palette .item", { hasText: "test mobile layout" }).click(); await settle(page);
    check((await info(page)).menu, `${where}: the list of sizes stays open`);
    const b = await page.evaluate(() => { const r = document.querySelector("#menu").getBoundingClientRect(); return [r.left + r.width / 2, r.top, r.bottom]; });
    check(Math.abs(b[0] - (a[0] + a[2] / 2)) < 3 && b[1] >= a[1] && b[2] <= a[1] + a[3], `${where}: in the middle of the page (${b})`);
    await clear(page);
    if ((await info(page)).menu) await page.locator("#menu button", { hasText: "390" }).click();
    await settle(page);
    check((await calls(page, "phone_preview")).some((c) => c.id === 1 && c.width === 390 && c.height === 844), `${where}: a size starts the preview`);
    check((await calls(page, "cover")).some((c) => !c.on), `${where}: and the page comes back`);
    await closeAll();
  }
  await page.evaluate((v) => { delete __answers.cover; Seek.area = v; }, area);

  console.log("== a native select and colour picker");
  await panel("browsing");
  const select = page.locator("#overlay select").first();
  await select.click();
  const opened = await select.evaluate((n) => { try { return n.matches(":open"); } catch { return null; } });
  await page.mouse.click(...outside); await settle(page);
  check((await info(page)).panel, `outside press with a select open leaves Settings (open=${opened})`);
  await out();
  check((await info(page)).overlay === null, "and the one after closes it");

  console.log("== instant settings stay");
  await panel("look");
  await page.locator("#overlay .seg button", { hasText: "Dark" }).first().click(); await settle(page);
  await out();
  check((await page.evaluate(() => window.__settings.theme)) === "dark", "an applied setting survives closing");

  console.log("== shortcut recorder: a click elsewhere cancels only the recording");
  await panel("keys");
  const chip = page.locator("#overlay .keychip").first();
  await chip.click();
  await page.locator("#overlay .body h3").first().click(); await settle(page);
  check((await info(page)).panel && (await chip.textContent()) === "Ctrl+T", "click elsewhere cancels the recording");
  await chip.click(); await out();
  check((await info(page)).panel && (await chip.textContent()) === "Ctrl+T", "outside click while recording cancels only the recording");
  await chip.click(); await page.keyboard.press("Escape"); await settle(page);
  check((await info(page)).panel && (await chip.textContent()) === "Ctrl+T", "Esc ends only the recording");
  await out();

  console.log("== unsaved: password form");
  await panel("passwords");
  await page.locator("#overlay button", { hasText: /Add password|Add/ }).first().click();
  await out();
  check((await info(page)).overlay === null, "an untouched form doesn't ask");
  await panel("passwords");
  await page.locator("#overlay button", { hasText: /Add password|Add/ }).first().click();
  await page.locator(".pw-edit input").first().fill("github.com");
  await clear(page); await out();
  s = await info(page); check(s.ask && s.panel, "typed form: outside click asks");
  await answer("Keep editing");
  s = await info(page);
  check(!s.ask && s.panel && (await page.locator(".pw-edit input").first().inputValue()) === "github.com", "keep editing keeps it");
  await page.keyboard.press("Escape"); await settle(page);
  check((await info(page)).ask, "Esc asks too");
  await page.keyboard.press("Escape"); await settle(page);
  s = await info(page); check(!s.ask && s.panel, "Esc on the question keeps editing");
  await page.locator("#tabs [data-id='2']").click(); await settle(page);
  check((await info(page)).ask && (await calls(page, "select_tab")).length === 0, "a tab click asks and does nothing else");
  await answer("Keep editing");
  await page.locator("#overlay nav button[data-key='look']").click(); await settle(page);
  check((await info(page)).ask, "changing section asks");
  await answer("Keep editing");
  check((await page.locator(".pw-edit").count()) === 1, "still on the form");
  await page.locator("#overlay .close-panel").click(); await settle(page);
  check((await info(page)).ask, "the X asks");
  await answer("Keep editing");
  await page.evaluate(() => void __emit("palette", { mode: "new" })); await settle(page);
  check((await info(page)).ask, "a shortcut that would leave asks");
  await answer("Keep editing");
  console.log("== another tab chosen");
  // elsewhere
  await clear(page);
  await page.evaluate(() => { __state.active = __state.active === 1 ? 2 : 1; void __emit("tabs", JSON.parse(JSON.stringify(__state))); });
  await settle(page);
  check((await info(page)).ask && (await calls(page, "cover")).some((c) => c.on), "tab changed elsewhere: covers again and asks");
  await answer("Keep editing");
  await out(); await answer("Discard");
  s = await info(page); check(!s.ask && s.overlay === null, "discard closes");

  console.log("== unsaved: profile editor, and the delete question");
  await panel("profiles");
  await page.locator(".pf-card button", { hasText: "Edit" }).first().click(); await page.waitForTimeout(200);
  await out();
  check((await info(page)).overlay === null, "unchanged profile editor doesn't ask");
  await panel("profiles");
  await page.locator(".pf-card button", { hasText: "Edit" }).first().click(); await page.waitForTimeout(200);
  await page.locator(".pf-form input.text-in").first().fill("Changed");
  await out();
  check((await info(page)).ask, "changed profile editor asks");
  await answer("Discard");
  await panel("profiles");
  await page.locator(".pf-del").first().click(); await settle(page);
  check((await info(page)).ask, "delete asks");
  await page.locator("dialog[open] p").click(); await settle(page);
  check((await info(page)).ask, "click inside the dialog keeps it");
  await page.mouse.click(30, 400); await settle(page);
  s = await info(page);
  check(!s.ask && s.panel && (await calls(page, "profile_delete")).length === 0, "click outside the dialog cancels it only");
  await page.locator(".pf-del").first().click(); await settle(page);
  await answer("Delete profile");
  check((await calls(page, "profile_delete")).length === 1, "Delete profile deletes");
  await closeAll();

  console.log("== settings search keeps Esc for itself first");
  await panel("look");
  await page.locator(".nav-search").fill("dark"); await page.waitForTimeout(200);
  await page.keyboard.press("Escape"); await settle(page);
  check((await info(page)).panel && (await page.locator(".nav-search").inputValue()) === "", "Esc clears the search first");
  await page.keyboard.press("Escape"); await settle(page);
  check((await info(page)).overlay === null, "then closes");

  console.log("== command bar");
  await page.evaluate(() => Seek.openPalette("new")); await settle(page);
  await page.locator(".palette input").click(); await settle(page);
  check((await info(page)).overlay === "palette", "inside the command bar keeps it");
  await out();
  check((await info(page)).overlay === null, "outside closes the command bar");
  await page.evaluate(() => Seek.openPalette("new")); await settle(page);
  await page.keyboard.press("Escape"); await settle(page);
  check((await info(page)).overlay === null, "Esc closes the command bar");
  await clear(page);
  await page.evaluate(() => Seek.openPalette("tabs")); await page.waitForTimeout(200);
  await page.locator(".palette .item", { hasText: "page" }).first().click(); await settle(page);
  check((await calls(page, "cover")).every((c) => c.on), "picking a tab never sends cover off");

  console.log("== the command bar taking over from itself during a fade");
  await page.evaluate(() => Seek.openPalette("new")); await settle(page);
  await clear(page);
  await page.evaluate(() => { document.querySelector("#overlay > .catch"); Seek.closeOverlay(true, { why: "esc" }); Seek.openPalette("new"); });
  await page.waitForTimeout(400);
  check((await info(page)).overlay === "palette" && (await page.locator(".palette").count()) === 1 && (await calls(page, "cover")).every((c) => c.on), "reopening mid-fade keeps the page covered");
  await page.keyboard.press("Escape"); await settle(page);

  console.log("== small card (ask about selection)");
  await page.evaluate(() => Seek.askSelection()); await settle(page);
  await out();
  check((await info(page)).overlay === null, "empty ask card closes on outside click");
  await page.evaluate(() => Seek.askSelection()); await settle(page);
  await page.locator(".seek-utility input").fill("why?"); await out();
  check((await info(page)).ask, "a typed question asks before closing");
  await answer("Discard");
  check((await info(page)).overlay === null, "and discard closes it");

  await clear(page);
  await page.evaluate(() => __emit("ask-selection", "words from the right-click menu")); await settle(page);
  check((await page.locator(".seek-utility blockquote").textContent()) === "words from the right-click menu" && (await calls(page, "selected_text")).length === 0, "right-click: the card shows the text it was given");
  check(await page.evaluate(() => document.activeElement === document.querySelector(".seek-utility input")), "and you can type the question at once");
  await out();
  await page.evaluate(() => __emit("ask-selection", null)); await settle(page);
  check((await page.locator(".seek-utility blockquote").textContent()) === "some selected words", "without a text it reads the page");
  await out();

  console.log("== downloads card");
  await page.locator("#exts").click(); await settle(page);
  check((await info(page)).menu, "puzzle opens its menu");
  await page.locator("#exts").click(); await settle(page);
  check(!(await info(page)).menu, "puzzle again closes it");
  await page.evaluate(() => Seek.openDownloads()); await settle(page);
  const shown = () => page.evaluate(() => !document.querySelector("#dlpop").hidden);
  await page.locator("#dlpop .dlpop-head b").click(); await settle(page);
  check(await shown(), "inside the downloads card keeps it");
  await out(); check(!(await shown()), "outside closes the downloads card");
  await page.evaluate(() => Seek.openDownloads()); await settle(page);
  await page.keyboard.press("Escape"); await settle(page); check(!(await shown()), "Esc closes the downloads card");
  await page.evaluate(() => Seek.openDownloads()); await settle(page);
  await page.evaluate(() => dispatchEvent(new Event("blur"))); await settle(page); check(!(await shown()), "losing the keyboard closes it");

  console.log("== blur leaves Settings open");
  await panel("look");
  await page.evaluate(() => dispatchEvent(new Event("blur"))); await settle(page);
  check((await info(page)).panel, "losing the keyboard leaves Settings");
  // Tab stays inside
  for (let i = 0; i < 60; i++) await page.keyboard.press("Tab");
  check(await page.evaluate(() => !!document.activeElement.closest(".panel")), "Tab stays in the panel");
  await closeAll();

  console.log("== keyboard focus goes back to the button that opened it");
  await page.locator("#open-settings").focus();
  await page.keyboard.press("Enter"); await settle(page);
  check((await info(page)).panel, "Enter on the settings button opens");
  await clear(page);
  await page.keyboard.press("Escape"); await settle(page);
  check(await page.evaluate(() => document.activeElement.id === "open-settings"), "focus returns to the button");
  check((await calls(page, "cover")).some((c) => c.on === false && c.focus === false), "and the page doesn't take it");
  // opened by mouse: the page gets the keyboard
  await page.locator("#open-settings").click(); await settle(page);
  await clear(page); await page.keyboard.press("Escape"); await settle(page);
  check((await calls(page, "cover")).some((c) => c.on === false && c.focus === true), "opened by mouse: the page gets focus");

  console.log("== add-shortcut menu keeps typed text");
  await page.evaluate(() => { __state.active = null; __emit("tabs", JSON.parse(JSON.stringify(__state))); });
  await settle(page);
  await page.locator("#tiles .tile.add").click(); await settle(page);
  await page.locator("#menu input").nth(1).fill("example.com");
  await page.mouse.click(1200, 700); await settle(page);
  check((await info(page)).ask, "a half-typed shortcut asks before closing");
  await answer("Discard");
  check(!(await info(page)).menu, "discard closes the shortcut menu");

  console.log("== reduced motion: no fade");
  await page.emulateMedia({ reducedMotion: "reduce" });
  await panel("look"); await page.keyboard.press("Escape");
  check(await page.evaluate(() => document.querySelector("#overlay").hidden), "reduced motion closes at once");

  check(!errors.length, `errors ${errors.join(" | ")}`);
  await browser.close();

  console.log("== the separate Settings window: nothing to click outside of");
  const b2 = await t.chromium.launch();
  const w = await t.start(b2, { url: "?window=settings&panel=settings" });
  await w.page.mouse.click(5, 5); await settle(w.page);
  check(await w.page.evaluate(() => !!document.querySelector("#overlay > .panel")), "settings window stays on any click");
  await w.page.keyboard.press("Escape"); await settle(w.page);
  check((await calls(w.page, "close_settings_window")).length === 1, "Esc closes the settings window");
  check(!w.errors.length, `window errors ${w.errors.join(" | ")}`);
  await b2.close();
  t.done();
})();
