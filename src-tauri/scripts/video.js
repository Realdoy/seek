// Where you are in a video. A tab that goes to sleep closes its page, so the
// page would begin the video again: Seek notes the time and goes back to it.
// Runs in every frame (an embedded player too) and hands the time to the top
// page (media.js), which has the line to Seek.
(function () {
  if ("__seekVideo" in window) return;
  Object.defineProperty(window, "__seekVideo", { value: true });
  const SHORT = 30; // seconds: not worth it below
  const top = window.top;
  const say = (m) => { try { top.postMessage({ __seekVideo: m }, "*"); } catch {} };
  const busy = new Set(); // videos on their way back to their place
  const asked = new Map(); // question -> video
  let current = null, told = 0, count = 0, touched = 0;

  const counts = (el) => isFinite(el.duration) && el.duration >= SHORT && !el.loop;

  function tell(el) {
    // YouTube shows its ads in the video's own player.
    if (!counts(el) || busy.has(el) || el.closest(".ad-showing")) return;
    told = Date.now();
    say({ at: el.ended ? 0 : el.currentTime, length: el.duration, muted: el.muted });
  }
  function ask(el) {
    if (!counts(el) || busy.has(el)) return;
    asked.set(++count, el);
    say({ ask: count, length: el.duration });
  }

  // The player may start the video at its beginning again while it gets ready,
  // so for a while it is put back, unless you do something on the page yourself.
  function goTo(el, at) {
    if (busy.has(el) || !counts(el) || el.currentTime > at - 3) return;
    const length = el.duration, since = Date.now();
    let tries = 0;
    const check = () => {
      if (Date.now() - since > 10000 || touched > since) return end();
      if (Math.abs(el.duration - length) > 1.5 || el.currentTime > at - 3) return;
      if (++tries > 4) return end();
      el.currentTime = at;
    };
    const clock = setInterval(check, 300);
    function end() { clearInterval(clock); busy.delete(el); }
    busy.add(el);
    check();
  }

  const on = (type, f) => document.addEventListener(type, (e) => { if (e.target instanceof HTMLMediaElement) f(e.target); }, true);
  on("durationchange", ask);
  on("playing", (el) => { current = el; });
  on("timeupdate", (el) => { if (!el.paused && Date.now() - told > 5000) tell(el); });
  on("pause", tell);
  on("ended", tell);
  on("seeked", (el) => { if (touched) tell(el); });
  document.addEventListener("visibilitychange", () => { if (document.hidden && current) tell(current); }, true);
  for (const type of ["pointerdown", "keydown"]) addEventListener(type, (e) => { if (e.isTrusted) touched = Date.now(); }, true);
  addEventListener("message", (e) => {
    const m = e.data && e.data.__seekVideoAt;
    if (!m) return;
    e.stopImmediatePropagation();
    const el = asked.get(m.ask);
    asked.delete(m.ask);
    if (el && e.source === top && m.at > 0) goTo(el, m.at);
  }, true);
  // Already there when this script came.
  for (const el of document.querySelectorAll("video, audio")) ask(el);
})();
