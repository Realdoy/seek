// Linux and the Mac: WebKit doesn't hand Seek a page's frames, so each frame
// asks for work itself. Its question stays open until Seek has a script for
// just that frame (a card for a payment box, an AI agent reading the page);
// the answer is the next question. In Seek's own script world: the page can't
// see or answer any of it.
(function () {
  if (window.top === window || window.__seekFrame || !window.chrome || !chrome.webview) return;
  Object.defineProperty(window, "__seekFrame", { value: true });
  const wv = chrome.webview;
  const me = [...crypto.getRandomValues(new Uint32Array(3))].join("-");
  const say = (more) => wv.postMessage(JSON.stringify({ seek: "frame", me, ...more }));
  wv.addEventListener("message", (e) => {
    const d = e.data;
    if (!d || typeof d.frameJs !== "string") return;
    let out;
    try { out = JSON.stringify((0, eval)(d.frameJs)); } catch (err) {}
    say({ ask: d.ask, out: out === undefined ? "null" : out });
  });
  // The empty page a frame starts with is gone in a moment, without a word.
  if (location.protocol === "about:") setTimeout(say, 400, {}); else say({});
  addEventListener("pagehide", () => say({ bye: true }));
  addEventListener("pageshow", (e) => { if (e.persisted) say({}); });
})();
