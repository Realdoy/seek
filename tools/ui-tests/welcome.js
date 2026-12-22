// The welcome tour: what's ticked happens when you press Next, with no button of its own.
const { chromium, start, calls, check, S, done } = require("./lib.js");
const MAC = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)";
(async () => {
  const browser = await chromium.launch();
  const report = { bookmarks: 12, history: 340, passwords: 7, cards: 0, locked: 0, errors: [] };
  async function tour({ sources, mac = false, fail = false }) {
    const { page, errors } = await start(browser, { settings: { onboardingDone: "99" } });
    if (mac) await page.evaluate((ua) => { SeekOS.mac = true; SeekOS.win = false; }, MAC);
    await page.evaluate(([sources, report, fail]) => {
      Object.assign(window.__answers, {
        import_sources: () => sources,
        import_run: () => { if (fail) throw "The file is busy."; return report; },
        import_safari: () => ({ ...report, bookmarks: 5, cards: 1 }),
        shortcuts_import_chrome: () => 3,
        agents_status: () => [{ id: "cursor", name: "Cursor", installed: true, connected: false }, { id: "windsurf", name: "Windsurf", installed: false, connected: false }],
        agent_connect: () => "connected.",
        default_browser_status: () => false,
      });
      Seek.welcome();
    }, [sources, report, fail]);
    await page.waitForTimeout(150);
    const next = async () => { await page.click(".wl-foot .primary"); await page.waitForTimeout(150); };
    const title = () => page.textContent(".wl-step h1, .wl-step h2");
    const note = async () => (await page.$(".wl-note")) ? page.textContent(".wl-note") : "";
    return { page, errors, next, title, note };
  }
  const chrome = [{ id: "c1", browser: "Chrome", profile: "A" }, { id: "c2", browser: "Chrome", profile: "B" }, { id: "o", browser: "Opera", profile: "Main" }];

  { // Import, AI apps and the default browser: Next is the only button needed.
    const t = await tour({ sources: chrome });
    await t.next();
    check(/Bring your things/.test(await t.title()), "import step");
    check(!(await t.page.$(".wl-step .btn.primary")), "no button of its own on the import step");
    check(/Press Next to bring over Chrome\./.test(await t.page.textContent(".wl-msg")), "says what Next does");
    await t.page.click('.wl-browser:has-text("Opera")');
    await t.page.screenshot({ path: `${S}/wl-import.png` });
    await t.next();
    const runs = await calls(t.page, "import_run");
    check(runs.length === 1 && runs[0].ids.join() === "c1,c2,o", "Next imports what's ticked");
    check(/look/.test(await t.title()), "and goes on");
    check(/12 bookmarks.*7 passwords.*3 new-tab/.test(await t.note()), "and says what came over");
    await t.page.screenshot({ path: `${S}/wl-note.png` });
    await t.page.click('.wl-foot .btn:has-text("Back")');
    await t.page.waitForTimeout(100);
    check(/Already brought over/.test(await t.page.textContent(".wl-msg")), "Back: known as done");
    await t.next();
    check((await calls(t.page, "import_run")).length === 1, "not imported twice");
    await t.next(); await t.next(); await t.next();
    check(/AI along/.test(await t.title()), "AI step");
    await t.next();
    const c = await calls(t.page, "agent_connect");
    check(c.length === 1 && c[0].id === "cursor", "Next connects the ticked AI app");
    check(/Cursor: connected/.test(await t.note()), "says it's connected");
    await t.next();
    check(/Make Seek your browser/.test(await t.title()), "default browser step");
    await t.page.screenshot({ path: `${S}/wl-default.png` });
    await t.next();
    check((await calls(t.page, "make_default_browser")).length === 1, "Next makes Seek the default");
    check(!t.errors.length, "no errors: " + t.errors.join(" | "));
    await t.page.close();
  }
  { // Nothing ticked, "Not now": nothing happens.
    const t = await tour({ sources: chrome });
    await t.next();
    await t.page.click('.wl-browser:has-text("Chrome")');
    check(/Nothing ticked/.test(await t.page.textContent(".wl-msg")), "says nothing is ticked");
    await t.next();
    check(!(await calls(t.page, "import_run")).length && /look/.test(await t.title()), "unticked: goes on without importing");
    for (let i = 0; i < 5; i++) { if (/AI along/.test(await t.title())) await t.page.click('.wl-browser:has-text("Cursor")'); await t.next(); }
    check(!(await calls(t.page, "agent_connect")).length, "unticked AI app isn't connected");
    await t.page.click('.wl-chip:has-text("Not now")');
    await t.next();
    check(!(await calls(t.page, "make_default_browser")).length, "Not now leaves the default browser alone");
    await t.page.close();
  }
  { // It fails: said, and Next goes on without it.
    const t = await tour({ sources: chrome, fail: true });
    await t.next(); await t.next();
    check(/Bring your things/.test(await t.title()) && /busy.*Next to go on/.test(await t.note()), "a failed import stays and says why");
    await t.next();
    check(/look/.test(await t.title()), "then Next goes on");
    await t.page.close();
  }
  { // A Mac with only Safari: the file, then on by itself.
    const t = await tour({ sources: [{ id: "Safari", browser: "Safari", profile: "", file: true }], mac: true });
    await t.next();
    check(/Press Next to bring over Safari/.test(await t.page.textContent(".wl-msg")), "Safari is ticked");
    await t.next();
    check(/Now Safari/.test(await t.title()) && !(await calls(t.page, "import_run")).length, "Safari's page");
    await t.page.screenshot({ path: `${S}/wl-safari.png` });
    await t.page.click('.btn:has-text("Open Safari")');
    check((await calls(t.page, "safari_export")).length === 1, "opens Safari");
    await t.page.setInputFiles(".safari-in input", { name: "Safari Export.zip", mimeType: "application/zip", buffer: Buffer.from("PK") });
    await t.page.waitForTimeout(200);
    check(/look/.test(await t.title()), "the file is chosen: goes on by itself");
    check(/5 bookmarks.*1 card.*delete "Safari Export\.zip"/.test(await t.note()), "says what came and to delete the file");
    check(!t.errors.length, "no errors: " + t.errors.join(" | "));
    await t.page.close();
  }
  await browser.close();
  done();
})();
