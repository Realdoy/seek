// Put before an extension's background script (extensions.rs `help_windows`).
// WebView2 opens the windows and tabs an extension asks for, but answers with
// nothing instead of the new window. Extensions count on that answer: Bitwarden's
// passkey question ends right there, and its window stays behind, dead.
// So the answer is looked up here.
(() => {
  if (typeof chrome !== "object" || !chrome.windows || !chrome.tabs || globalThis.__seekWindows) return;
  Object.defineProperty(globalThis, "__seekWindows", { value: true });
  const { tabs, windows } = chrome;
  const wait = (ms) => new Promise((ok) => setTimeout(ok, ms));
  const query = tabs.query.bind(tabs), get = windows.get.bind(windows);
  function answering(api, name, of) {
    const real = api[name].bind(api);
    const run = async (options) => {
      const before = new Set((await query({})).map((t) => t.id));
      const said = await real(options);
      if (said) return said;
      for (let i = 0; i < 50; i++) {
        const tab = (await query({})).filter((t) => !before.has(t.id)).pop();
        if (tab) return of(tab);
        await wait(100);
      }
      return said;
    };
    api[name] = (options, done) => {
      const answer = run(options);
      if (typeof done !== "function") return answer;
      answer.then(done, () => done());
    };
  }
  answering(tabs, "create", (tab) => tab);
  answering(windows, "create", async (tab) => (await get(tab.windowId, { populate: true })) || { id: tab.windowId, tabs: [tab] });
})();
