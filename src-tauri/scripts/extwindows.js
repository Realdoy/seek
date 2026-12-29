// Put before an extension's background script (extensions.rs `help_windows`).
// WebView2 opens the windows and tabs an extension asks for, but answers with
// nothing instead of the new window. Extensions count on that answer: Bitwarden's
// passkey question ends right there, and its window stays behind, dead.
// So the answer is looked up here. Nor does it say when such a window closes
// (chrome.windows.onRemoved): Bitwarden then lets the page go on.
// And while a popup is open, it takes the popup for the current tab, not the page
// you are on: Dark Reader couldn't be turned off for a site. The popup knows (extpopup.js).
(() => {
  if (typeof chrome !== "object" || !chrome.windows || !chrome.tabs || globalThis.__seekWindows) return;
  Object.defineProperty(globalThis, "__seekWindows", { value: true });
  const { tabs, windows } = chrome;
  const wait = (ms) => new Promise((ok) => setTimeout(ok, ms));
  const query = tabs.query.bind(tabs);
  let front = null; // the page you are on, while a popup is open
  try {
    const line = new BroadcastChannel("seek-front");
    let heard;
    // Just started, maybe by the popup's first question: ask it once, and don't wait long.
    const asked = new Promise((ok) => { heard = ok; setTimeout(ok, 150); });
    line.onmessage = ({ data }) => { if (data && "front" in data) { front = data.front; heard(); } };
    line.postMessage("who");
    const current = async (q) => {
      await asked;
      if (front) {
        const all = await query({}), page = all.find((t) => t.url === front.url) || all.find((t) => t.title === front.title);
        if (page) return [Object.assign(page, { active: true, highlighted: true })];
      }
      return query(q);
    };
    tabs.query = (q, done) => {
      const answer = q && q.active && (q.currentWindow || q.lastFocusedWindow || q.windowId === undefined) ? current(q) : query(q || {});
      if (typeof done !== "function") return answer;
      answer.then(done, () => done([]));
    };
  } catch (e) { console.error(e); }
  const get = windows.get.bind(windows), update = windows.update.bind(windows);
  const sized = new Set(); // windows the extension gave another size itself
  windows.update = (id, how, ...done) => { if (how && (how.width || how.height)) sized.add(id); return update(id, how, ...done); };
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
    if (width && height) {
      const size = { width: Math.round(width), height: Math.round(height) };
      const say = () => update(tab.windowId, size).catch(() => {});
      await say();
      // Said while the window was still being made, it is lost: looked at again, a few times.
      (async () => {
        for (let i = 0; i < 4; i++) {
          await wait(400);
          const now = await get(tab.windowId);
          if (sized.has(tab.windowId) || (now.width === size.width && now.height === size.height)) return;
          await say();
        }
      })().catch(() => {});
    }
    return (await get(tab.windowId, { populate: true })) || { id: tab.windowId, tabs: [tab] };
  });
})();
