// Put before an extension's background script (extensions.rs `help_windows`).
// WebView2 opens the windows and tabs an extension asks for, but answers with
// nothing instead of the new window. Extensions count on that answer: Bitwarden's
// passkey question ends right there, and its window stays behind, dead.
// So the answer is looked up here. Nor does it say when such a window closes
// (chrome.windows.onRemoved): Bitwarden then lets the page go on.
(() => {
  if (typeof chrome !== "object" || !chrome.windows || !chrome.tabs || globalThis.__seekWindows) return;
  Object.defineProperty(globalThis, "__seekWindows", { value: true });
  const { tabs, windows } = chrome;
  const wait = (ms) => new Promise((ok) => setTimeout(ok, ms));
  const query = tabs.query.bind(tabs), get = windows.get.bind(windows);
  const listening = new Set();
  const { onRemoved } = windows, listen = onRemoved.addListener.bind(onRemoved), stop = onRemoved.removeListener.bind(onRemoved);
  const told = new Set(); // windows already said to be closed, by WebView2 or here
  const closed = (id) => { if (!told.has(id)) { told.add(id); for (const f of [...listening]) try { f(id); } catch (e) { console.error(e); } } };
  listen(closed);
  onRemoved.addListener = (f) => { listening.add(f); };
  onRemoved.removeListener = (f) => { listening.delete(f); stop(f); };
  onRemoved.hasListener = (f) => listening.has(f);
  async function watch(tab) {
    // An hour at most: asking keeps the background script awake.
    for (let i = 0; i < 3600; i++) {
      await wait(1000);
      if (!(await query({})).some((t) => t.id === tab.id)) return closed(tab.windowId);
    }
  }
  function answering(api, name, of) {
    const real = api[name].bind(api);
    const run = async (options) => {
      const before = new Set((await query({})).map((t) => t.id));
      const said = await real(options);
      if (said) return said;
      for (let i = 0; i < 50; i++) {
        const tab = (await query({})).filter((t) => !before.has(t.id)).pop();
        if (tab) return of(tab, options);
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
  answering(windows, "create", async (tab, { width, height } = {}) => {
    watch(tab).catch(() => {});
    // The size it asked for got lost too: said again, Seek hears it (`stay_in_place`).
    if (width && height) await windows.update(tab.windowId, { width: Math.round(width), height: Math.round(height) }).catch(() => {});
    return (await get(tab.windowId, { populate: true })) || { id: tab.windowId, tabs: [tab] };
  });
})();
