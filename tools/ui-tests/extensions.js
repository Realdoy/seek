// Extensions: the puzzle and its menu, pinned ones, the card on the Chrome Web
// Store, Settings › Extensions. SHOTS=<folder> saves pictures.
const { chromium, start, calls, clear, settle, check, done } = require("./lib.js");
const SHOTS = process.env.SHOTS;
const UBO = "ddkjiahejlhfcafbddmgiahcphecmpfh", BIT = "nngceckbapebfimnlniiiahkandclblb";
const pic = (c, l) => "data:image/svg+xml;base64," + Buffer.from(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 48"><rect width="48" height="48" rx="11" fill="${c}"/><text x="24" y="34" font-size="28" font-family="sans-serif" font-weight="700" text-anchor="middle" fill="#fff">${l}</text></svg>`).toString("base64");
const LIST = [
  { id: "bit", storeId: BIT, name: "Bitwarden Password Manager", version: "2026.11.0", about: "At home, at work, or on the go, Bitwarden easily secures all your passwords, passkeys, and sensitive information.", icon: pic("#175ddc", "B"), enabled: true, pinned: false, lost: false, hasPopup: true, hasOptions: false, access: ["Read and change everything on every site", "Read what you copy"] },
  { id: "dark", storeId: "eimadpbcbfnmbkopoojfekhnkhdbieeh", name: "Dark Reader", version: "4.9", about: "Dark mode for every website.", icon: pic("#141e24", "D"), enabled: true, pinned: true, lost: false, hasPopup: true, hasOptions: true, access: ["Read and change everything on every site"] },
  { id: "alone", storeId: "", name: "Quiet helper", version: "1.0", about: "", icon: "", enabled: true, pinned: false, lost: false, hasPopup: false, hasOptions: false, access: [] },
];
const put = (page, list) => page.evaluate((l) => {
  window.__exts = l;
  __answers.extensions_list = () => JSON.parse(JSON.stringify(window.__exts));
  __answers.extension_pin = ({ id, on }) => { window.__exts.find((x) => x.id === id).pinned = on; __emit("extensions", null); };
  __emit("extensions", null);
}, list);

const item2 = (page, name) => page.locator(".ext-item", { hasText: name });

(async () => {
  const browser = await chromium.launch();
  const shot = async (page, name) => { if (SHOTS) await page.screenshot({ path: `${SHOTS}/${name}.png` }); };
  const all = [];
  const go = async (o) => { const s = await start(browser, o); all.push(s); return s.page; };
  const mac = await (await go({})).evaluate(() => SeekOS.win || SeekOS.mac);
  if (!mac) { console.log("(no extensions on this system's look)"); }

  console.log("== none yet");
  let page = await go({});
  await put(page, []); await settle(page);
  check(await page.locator("#exts").isVisible(), "the puzzle is there without any");
  await page.click("#exts"); await settle(page);
  check(/None yet/.test(await page.locator("#menu").textContent()), "and says so");
  check(await page.locator("#menu button", { hasText: "Manage extensions" }).count() === 1, "the page is one click away from there");
  await page.locator("#menu button", { hasText: "Extension store" }).click(); await settle(page);
  check((await calls(page, "extensions_store")).length === 1, "a click leads to Seek's store");
  await page.locator("[data-part=extensions]").click(); await settle(page);
  check(!(await page.locator(".group", { hasText: "Installed" }).last().isVisible()), "no empty list of installed ones");

  console.log("== the menu and pins");
  for (const [layout, size, width] of [["side", [1280, 800], 220], ["side", [1280, 800], 260], ["sidetop", [1280, 800], 260], ["top", [1000, 700], 260], ["arc", [1280, 800], 260]]) {
    const at = `${layout} ${width}: `;
    page = await go({ layout, size, settings: { columnWidth: width }, area: layout === "top" ? [8, 48, size[0] - 16, size[1] - 56] : [width, 8, size[0] - width - 8, size[1] - 16] });
    await put(page, LIST); await settle(page);
    const pin = page.locator(".ext-pins button");
    check(await pin.count() === 1 && await pin.isVisible(), at + "a pinned one has its own button");
    const box = await pin.boundingBox();
    check(box && box.x >= 0 && box.x + box.width <= size[0] && box.y + box.height <= size[1], at + "in sight");
    const cut = await page.evaluate(() => ["#exts", ".ext-pins button", "#open-settings", "#dl"].filter((s) => { const n = document.querySelector(s), r = n.getBoundingClientRect(); const e = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2); return !(e && n.contains(e)); }));
    check(!cut.length, at + "nothing lies over another: " + cut);
    await clear(page);
    await pin.click(); await settle(page);
    const o = (await calls(page, "extension_open"))[0];
    check(o?.id === "dark" && o.page === "popup" && Math.abs(o.button[0] - box.x) < 1 && Math.abs(o.button[3] - box.y - box.height) < 1, at + "its popup is asked for at that button " + JSON.stringify(o));
    await page.click("#exts"); await settle(page);
    await shot(page, `menu-${layout}-${width}`);
    check(await page.locator("#menu .ext-row").count() === 3, at + "the menu lists all three");
    check(await page.locator("#menu .ext-row button", { hasText: "Quiet helper" }).isDisabled(), at + "one without a page can't be opened");
    await page.locator("#menu .ext-row", { hasText: "Bitwarden" }).locator(".ext-pin").click(); await settle(page);
    check(await pin.count() === 2, at + "pinned from the menu");
    await page.locator("#menu .ext-row", { hasText: "Bitwarden" }).locator("button").first().click(); await settle(page);
    const b = (await calls(page, "extension_open"))[1];
    const puzzle = await page.locator("#exts").boundingBox();
    check(b?.id === "bit" && Math.abs(b.button[0] - puzzle.x) < 1, at + "opened from the menu: at the puzzle");
    check(!(await page.evaluate(() => Seek.menuOpen)), at + "the menu closes");
    await shot(page, `pins-${layout}-${width}`);
    await pin.first().click({ button: "right" }); await settle(page);
    await page.locator("#menu button", { hasText: "Unpin" }).click(); await settle(page);
    check(await pin.count() === 1, at + "unpinned with a right click");
    // Redrawn without need, a click being made would be lost.
    const same = await page.evaluate(async () => { const n = document.querySelector(".ext-pins button"); let moves = 0; new MutationObserver((m) => (moves += m.length)).observe(n.parentNode.parentNode, { childList: true }); Seek.draw(); Seek.draw(); await new Promise((r) => setTimeout(r, 50)); return n.isConnected && !moves; });
    check(same, at + "its button stays put when Seek redraws");
  }
  page = await go({ layout: "top" });
  await put(page, []); await settle(page);
  check(!(await page.locator("#exts").isVisible()), "tabs on top: no puzzle until there is one (no room)");

  console.log("== the Chrome Web Store");
  page = await go({});
  await put(page, LIST);
  const visit = async (url, title) => { await page.evaluate(([u, t]) => { Object.assign(__state.tabs[0], { url: u, title: t }); __emit("tabs", JSON.parse(JSON.stringify(__state))); }, [url, title]); await settle(page); };
  const card = page.locator("#prompts .prompt", { hasText: "to Seek?" });
  await visit(`https://chromewebstore.google.com/detail/ublock-origin-lite/${UBO}?hl=en`, "uBlock Origin Lite - Chrome Web Store");
  check(/Add uBlock Origin Lite to Seek\?/.test(await card.textContent()), "its page: a card offers to add it");
  await shot(page, "store-card");
  await page.evaluate((id) => { __answers.extension_check = () => ({ id, name: "uBlock Origin Lite", version: "2", about: "A content blocker.", icon: "", access: ["Block or change what pages load"], added: false, newAccess: [] }); }, UBO);
  await card.locator(".btn.primary").click(); await page.waitForTimeout(400);
  check((await calls(page, "extension_check"))[0]?.input === UBO, "a click looks it up in Settings");
  check(/Block or change what pages load/.test(await page.locator(".ext-offer").textContent()) && !(await calls(page, "extension_add")).length, "which asks before adding it");
  await shot(page, "offer");
  await page.locator(".ext-offer .btn.primary").click(); await settle(page);
  check((await calls(page, "extension_add"))[0]?.id === UBO, "a yes adds it");
  await page.keyboard.press("Escape"); await settle(page);
  await visit(`https://chromewebstore.google.com/detail/x/${BIT}`, "Bitwarden - Chrome Web Store");
  check(await card.count() === 0, "no card for one you have");
  for (const u of [`https://chromewebstore.google.com.evil.com/detail/x/${UBO}`, `https://evil.com/detail/x/${UBO}`, "https://chromewebstore.google.com/category/extensions", `http://chromewebstore.google.com/detail/x/${UBO}`]) {
    await visit(u, "x"); check(await card.count() === 0, "none on " + u);
  }
  await visit(`https://chromewebstore.google.com/detail/${UBO}`, "");
  check(/Add this extension/.test(await card.textContent()), "without its name yet");
  await card.locator(".x").click(); await settle(page);
  await page.evaluate(() => Seek.draw()); await settle(page);
  check(await card.count() === 0, "not now: it stays away");

  console.log("== Settings");
  page = await go({ size: [1280, 900] });
  await put(page, LIST.map((x) => x.id === "alone" ? { ...x, lost: true } : x));
  await page.evaluate(() => Seek.openPanel("settings", "extensions")); await page.waitForTimeout(400);
  await shot(page, "settings");
  const item = (name) => page.locator(".ext-item", { hasText: name });
  check(await item("Dark Reader").locator("img").evaluate((i) => i.complete && i.naturalWidth > 0), "its own picture");
  await item("Bitwarden").locator("[title='Give it a button of its own']").click(); await settle(page);
  check(await item("Bitwarden").locator("[title=Unpin]").count() === 1, "pinned here");
  await item("Bitwarden").locator("summary").click();
  await item("Bitwarden").locator(".switch").click(); await settle(page);
  check((await calls(page, "extension_enable"))[0]?.on === false, "switched off");
  check(await item("Bitwarden").locator("details").evaluate((d) => d.open), "its details stay unfolded");
  await item("Quiet helper").locator("button", { hasText: "Start it again" }).click(); await settle(page);
  check((await calls(page, "extension_repair"))[0]?.id === "alone", "one that isn't running can be started again");
  await page.evaluate(() => { __answers.extensions_update = () => "Everything is up to date."; });
  await page.locator("button", { hasText: "Check now" }).click(); await settle(page);
  check(await page.locator(".opt", { hasText: "Everything is up to date." }).count() === 1, "looks for updates");
  await item("Bitwarden").locator("button", { hasText: "Remove" }).click(); await settle(page);
  await page.locator("dialog[open]").getByRole("button", { name: "Remove" }).click(); await settle(page);
  check((await calls(page, "extension_remove"))[0]?.id === "bit", "removed after a yes");
  await item("Dark Reader").locator("summary").click();
  await item("Dark Reader").locator("button", { hasText: "Page in the store" }).click(); await settle(page);
  check(/detail\/eimadp/.test((await calls(page, "open_url"))[0]?.input) && !(await page.locator(".panel").count()), "its store page opens, Settings goes");
  console.log("== chrome://extensions, and developer mode");
  const PRE = "alcpghflcepghodbeepbignfpokjleab";
  page = await go({ size: [1280, 900] });
  await put(page, [{ ...LIST[1], id: PRE, name: "PreMiD", userScripts: true }, ...LIST.slice(1)]);
  await page.evaluate((id) => __emit("own-page", { name: "extensions", id }), PRE); await page.waitForTimeout(400);
  check(await item2(page, "PreMiD").locator("details").evaluate((d) => d.open), "an extension's own link shows it, unfolded");
  check(!(await calls(page, "extension_check")).length, "without looking anything up in the store");
  check(/user scripts/.test(await item2(page, "PreMiD").textContent()) && !/user scripts/.test(await item2(page, "Quiet helper").textContent()), "it says what can't work");
  await page.keyboard.press("Escape"); await settle(page);
  await page.evaluate(() => Seek.openPalette("new")); await settle(page);
  await page.keyboard.type("chrome://extensions"); await settle(page);
  await page.keyboard.press("Enter"); await page.waitForTimeout(400);
  check(await page.locator(".ext-item").count() === 3, "typed: the same page");
  const devSwitch = page.getByRole("switch", { name: "Developer mode" });
  const win = await page.evaluate(() => SeekOS.win);
  check(await devSwitch.isVisible() === win, "developer mode is on the page (Windows)");
  if (win) {
    check(!(await page.locator(".ext-dev").count()) && !(await page.locator("button", { hasText: "Choose folder" }).isVisible()), "off: nothing of it shows");
    await devSwitch.click(); await settle(page);
    check((await calls(page, "set_settings")).some((c) => c.patch.extDev === true), "switched on");
    check((await item2(page, "PreMiD").locator(".ext-dev").textContent()).includes(PRE), "IDs show");
    await shot(page, "developer");
    await page.evaluate(() => { __answers.extension_load = () => null; });
    await page.locator("button", { hasText: "Choose folder" }).click(); await settle(page);
    check(await page.locator(".ext-item").count() === 3, "closing the folder box adds nothing");
    await page.evaluate(() => { __answers.extension_load = () => { throw "There is no manifest.json in that folder."; }; });
    await page.locator("button", { hasText: "Choose folder" }).click(); await settle(page);
    check(await page.getByText("There is no manifest.json in that folder.").isVisible(), "a wrong folder: it says so");
    await page.evaluate(() => { __answers.extension_load = () => { const x = { id: "p".repeat(32), storeId: "", name: "My own", version: "0.1", about: "", icon: "", enabled: true, pinned: false, lost: false, unpacked: true, folder: "C:\\work\\<b>mine", hasPopup: false, hasOptions: false, access: [] }; window.__exts.push(x); return x; }; __answers.extension_reload = ({ id }) => window.__exts.find((x) => x.id === id); });
    await page.locator("button", { hasText: "Choose folder" }).click(); await settle(page);
    check((await item2(page, "My own").locator(".ext-dev").textContent()).includes("C:\\work\\<b>mine"), "one from a folder is there, with its folder");
    await item2(page, "My own").locator("[title=Reload]").click(); await settle(page);
    check((await calls(page, "extension_reload"))[0]?.id === "p".repeat(32), "reloaded");
    await item2(page, "My own").locator("button", { hasText: "Open its folder" }).click(); await settle(page);
    check((await calls(page, "extension_folder")).length === 1, "its folder opens");
    await item2(page, "My own").locator("button", { hasText: "Remove" }).click(); await settle(page);
    check(/Your folder stays/.test(await page.locator("dialog[open]").textContent()), "removing it leaves the folder");
    await shot(page, "developer-own");
  }
  for (const s of all) check(!s.errors.length, "no errors: " + s.errors.join("; "));
  await browser.close();
  done();
})();
