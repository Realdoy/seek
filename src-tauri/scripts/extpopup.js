// In an extension's popup and options windows.
// "The current tab" is the page you were on in Seek, not this window itself.
// WebView2 has no toolbar, so without this, extensions that act on the current
// page (dark mode, translate, save to ...) would see the popup or nothing.
(function (front) {
  if (window.__seekExtPopup) return;
  Object.defineProperty(window, "__seekExtPopup", { value: true });

  // How big the page wants to be: Seek makes the window fit (extensions.rs `at_button`).
  const view = window.chrome && chrome.webview;
  const tell = (m) => { try { view.postMessage(JSON.stringify(m)); } catch { /* not in Seek */ } };
  let said = "";
  function measure(again) {
    const root = document.documentElement, body = document.body;
    if (!body) return;
    // As wide as its content, and not stretched to the window it happens to have.
    const was = root.getAttribute("style");
    root.style.setProperty("width", "max-content", "important");
    root.style.setProperty("height", "auto", "important");
    let w = Math.ceil(Math.max(root.getBoundingClientRect().width, document.compatMode === "CSS1Compat" ? body.scrollWidth : 0));
    was === null ? root.removeAttribute("style") : root.setAttribute("style", was);
    // It only fills whatever it gets (Bitwarden): the usual width.
    if (w < 180) w = 380;
    // The height as it is laid out at the width it has now.
    root.style.setProperty("height", "auto", "important");
    const h = Math.ceil(Math.max(root.getBoundingClientRect().height, document.compatMode === "CSS1Compat" ? body.scrollHeight : 0));
    was === null ? root.removeAttribute("style") : root.setAttribute("style", was);
    changes.takeRecords();
    const now = w + "x" + h;
    if (!again && now === said) return;
    said = now;
    // An empty page is still being made: wait for it.
    if (w > 16 && h > 16) tell({ seek: "popup-size", w, h });
  }
  let timer = 0;
  const soon = () => { if (!timer) timer = setTimeout(() => { timer = 0; measure(); }, 30); };
  const changes = new MutationObserver(soon);
  function begin() {
    measure(true);
    changes.observe(document, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ["class", "style", "hidden", "open"] });
    addEventListener("resize", soon);
    // Pictures, letters and style sheets that come later, and Seek may only listen now.
    for (const ms of [100, 300, 700, 1500]) setTimeout(() => measure(true), ms);
  }
  // The extension's background part asks who is in front (extwindows.js).
  if (window === window.top && front.url) {
    const line = new BroadcastChannel("seek-front");
    line.onmessage = ({ data }) => { if (data === "who") line.postMessage({ front }); };
    line.postMessage({ front });
    addEventListener("pagehide", () => line.postMessage({ front: null }));
  }

  if (window !== window.top) { /* a frame inside it */ } else if (document.readyState === "complete") begin(); else addEventListener("load", begin);
  // Esc closes it, unless the page has a use for it.
  addEventListener("keydown", (e) => { if (e.key === "Escape" && !e.isComposing) setTimeout(() => { if (!e.defaultPrevented) tell({ seek: "popup-close" }); }, 0); }, true);

  if (!window.chrome || !chrome.tabs || !chrome.tabs.query) return;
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
