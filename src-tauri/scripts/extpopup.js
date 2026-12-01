// In an extension's popup window: "the current tab" is the page you were on
// in Seek, not the popup window itself. WebView2 has no toolbar, so without
// this, extensions that act on the current page (dark mode, translate, save
// to ...) would see the popup or nothing.
(function (front) {
  if (!window.chrome || !chrome.tabs || !chrome.tabs.query || window.__seekExtPopup) return;
  window.__seekExtPopup = true;
  const own = "chrome-extension://" + (chrome.runtime && chrome.runtime.id) + "/";
  const orig = chrome.tabs.query.bind(chrome.tabs);
  const fake = () => ({
    id: -1, index: 0, windowId: -1, active: true, highlighted: true, selected: true, pinned: false,
    incognito: false, status: "complete", url: front.url, title: front.title, favIconUrl: front.favicon || undefined,
  });
  function fix(q, tabs) {
    tabs = (tabs || []).filter((t) => !String(t.url || "").startsWith(own));
    if (!q || !(q.active || q.currentWindow || q.lastFocusedWindow)) return tabs;
    const m = tabs.find((t) => t.url === front.url) || tabs.find((t) => t.title === front.title);
    if (m) { m.active = true; m.highlighted = true; return q.active ? [m] : [m, ...tabs.filter((t) => t !== m)]; }
    return q.active ? [fake()] : [fake(), ...tabs];
  }
  chrome.tabs.query = function (q, cb) {
    const p = new Promise((resolve) => {
      let got = false;
      const done = (tabs) => { if (!got) { got = true; resolve(fix(q, tabs)); } };
      try {
        const r = orig(q || {}, done);
        if (r && r.then) r.then(done, () => done([]));
      } catch (e) {
        try { orig(q || {}).then(done, () => done([])); } catch (e2) { done([]); }
      }
      setTimeout(() => done([]), 1500);
    });
    if (typeof cb === "function") { p.then(cb); return; }
    return p;
  };
})
