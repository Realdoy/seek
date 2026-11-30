// "Now playing": tells Seek what a page is playing (Media Session title,
// artist, which buttons the site supports, playing or paused) and carries out
// play / pause / next / previous from Seek's card. Event-driven: it wraps
// navigator.mediaSession and listens for play/pause on media elements.
(function () {
  if (window.top !== window || !window.chrome || !chrome.webview || window.__seekMedia) return;
  Object.defineProperty(window, "__seekMedia", { value: true });
  const wv = chrome.webview;
  const handlers = {};
  let state = "", timer = 0;

  function report() {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const ms = navigator.mediaSession;
      const m = ms && ms.metadata;
      wv.postMessage(JSON.stringify({
        seek: "media",
        title: (m && m.title) || "",
        artist: (m && m.artist) || "",
        actions: Object.keys(handlers).filter((k) => handlers[k]),
        state: (ms && ms.playbackState !== "none" && ms.playbackState) || state,
      }));
    }, 150);
  }

  const ms = navigator.mediaSession;
  if (ms) {
    const set = ms.setActionHandler.bind(ms);
    ms.setActionHandler = function (action, fn) {
      handlers[action] = fn || null;
      report();
      return set(action, fn);
    };
    for (const prop of ["metadata", "playbackState"]) {
      const proto = Object.getPrototypeOf(ms);
      const d = Object.getOwnPropertyDescriptor(proto, prop);
      if (!d || !d.set) continue;
      Object.defineProperty(ms, prop, {
        configurable: true,
        get() { return d.get.call(ms); },
        set(v) { d.set.call(ms, v); report(); },
      });
    }
  }
  // play / pause events don't bubble, but they can be caught on the way down.
  document.addEventListener("play", () => { state = "playing"; report(); }, true);
  document.addEventListener("playing", () => { state = "playing"; report(); }, true);
  document.addEventListener("pause", () => { state = "paused"; report(); }, true);

  const media = () => [...document.querySelectorAll("video, audio")];
  wv.addEventListener("message", (e) => {
    const a = e.data && e.data.seekMedia;
    if (!a) return;
    if (handlers[a]) { try { handlers[a]({ action: a }); return; } catch {} }
    const els = media();
    if (a === "play") (els.find((x) => x.paused && x.currentTime > 0) || els[0])?.play();
    else if (a === "pause") els.forEach((x) => x.pause());
    else if (a === "nexttrack") document.querySelector(".ytp-next-button")?.click();
    else if (a === "previoustrack") history.back();
  });
})();
