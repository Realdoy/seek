// Ctrl+F opens Seek's find box (find.js) instead of Edge's (Windows). Only when
// the page doesn't use the key itself (Google Docs does), and not where Seek's
// box can't look: most of the page being a frame. There, and in PDFs, the
// engine's own box still opens.
// Ctrl+0 goes the same way: it puts the zoom back, also in frames.
(function () {
  if (window.__seekFindKey || !window.chrome || !chrome.webview) return;
  Object.defineProperty(window, "__seekFindKey", { value: true });
  const wv = chrome.webview;
  const framed = () => [...document.querySelectorAll("iframe,frame,embed,object")].some((f) => {
    const r = f.getBoundingClientRect();
    const w = Math.min(r.right, innerWidth) - Math.max(r.left, 0), h = Math.min(r.bottom, innerHeight) - Math.max(r.top, 0);
    return w > 0 && h > 0 && w * h > innerWidth * innerHeight * 0.3;
  });
  const zero = (e) => (e.code === "Digit0" || e.code === "Numpad0") && e.ctrlKey && !e.shiftKey;
  let now = null;
  function last(e) {
    // Left over from a key the page stopped on its way: this one isn't it.
    if (e !== now) return;
    if (e.defaultPrevented) return;
    if (zero(e)) {
      e.preventDefault();
      wv.postMessage(JSON.stringify({ seek: "zoom0" }));
      return;
    }
    if (window.top !== window || framed()) return;
    const go = e.key === "F3" || e.key.toLowerCase() === "g" ? (e.shiftKey ? "back" : "next") : "";
    e.preventDefault();
    wv.postMessage(JSON.stringify({ seek: "find", go }));
  }
  addEventListener("keydown", (e) => {
    const k = (e.key || "").toLowerCase(), ctrl = e.ctrlKey && !e.altKey && !e.metaKey;
    if (!e.isTrusted || !((ctrl && zero(e)) || (ctrl && !e.shiftKey && k === "f") || (ctrl && k === "g") || (k === "f3" && !e.ctrlKey && !e.altKey))) return;
    now = e;
    // Added now, so it runs after every listener the page has.
    addEventListener("keydown", last, { once: true });
  }, true);
})();
