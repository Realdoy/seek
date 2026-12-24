// A tab opened in the background: what it wants to play waits until you look at
// it. No function of the page is replaced (bot checks look for that): a video
// or sound that starts is paused at once, and goes on when Seek calls
// __seekHold(). Seek also keeps such a tab silent, so nothing is heard before.
(function () {
  if ("__seekHold" in window) return;
  const kept = new Set(); // what wanted to play
  let on = true;
  const say = (w, what) => { try { w.postMessage({ __seekHold: what }, "*"); } catch {} };

  function hold(el) {
    // Already on its way before this script came: back to where it began.
    const from = el.played.length ? el.played.start(0) : null;
    if (!kept.size && window.top !== window) say(window.top, "waiting?");
    kept.add(el);
    el.pause();
    if (from !== null && isFinite(el.duration) && el.currentTime - from < 15) el.currentTime = from;
  }
  const started = (e) => { if (e.target instanceof HTMLMediaElement && !e.target.paused) hold(e.target); };

  function go() {
    if (on) {
      on = false;
      removeEventListener("play", started, true);
      for (const el of kept) if (el.paused) el.play().catch(() => {});
      kept.clear();
    }
    for (let i = 0; i < window.length; i++) say(window[i], "go");
  }
  Object.defineProperty(window, "__seekHold", { value: go });

  addEventListener("play", started, true);
  addEventListener("message", (e) => {
    const what = e.data && e.data.__seekHold;
    if (!what) return;
    e.stopImmediatePropagation();
    if (what === "go" && (e.source === window.parent || e.source === window.top)) go();
    // A frame that came late, after the tab was opened.
    else if (what === "waiting?" && !on) say(e.source, "go");
  }, true);
  for (const el of document.querySelectorAll("video, audio")) if (!el.paused) hold(el);
})();
