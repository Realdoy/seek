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

  // Where the song is: from the page's own position state when it gives one,
  // else from the main <audio>/<video>. Sent only with other news (play,
  // pause, a jump, a new song), never every second: Seek's card moves its
  // bar by itself.
  let posState = null, posAt = 0;
  function where() {
    if (posState && posState.duration > 0) {
      const ran = state === "playing" || (navigator.mediaSession && navigator.mediaSession.playbackState === "playing");
      const p = (posState.position || 0) + (ran ? (Date.now() - posAt) / 1000 * (posState.playbackRate || 1) : 0);
      return { duration: posState.duration, position: Math.min(p, posState.duration) };
    }
    const el = media().filter((x) => isFinite(x.duration) && x.duration > 0).sort((a, b) => b.duration - a.duration)[0];
    return el ? { duration: el.duration, position: el.currentTime } : { duration: 0, position: 0 };
  }
  function artOf(m) {
    const list = (m && m.artwork) || [];
    let best = "", size = 0;
    for (const a of list) {
      const w = parseInt(String(a.sizes || "").split("x")[0], 10) || 1;
      const src = a.src ? new URL(a.src, location.href).href : "";
      // About 96-300 px is plenty for a 34 px cover; smaller files load faster.
      const score = w >= 96 ? 10000 - w : w;
      if (src.startsWith("https://") && score > size) { best = src; size = score; }
    }
    return best;
  }
  let lastSent = null;
  function report() {
    clearTimeout(timer);
    timer = setTimeout(() => {
      const ms = navigator.mediaSession;
      const m = ms && ms.metadata;
      const w = where();
      lastSent = { at: Date.now(), ...w };
      wv.postMessage(JSON.stringify({
        seek: "media",
        title: (m && m.title) || "",
        artist: (m && m.artist) || "",
        art: artOf(m),
        actions: Object.keys(handlers).filter((k) => handlers[k]),
        state: (ms && ms.playbackState !== "none" && ms.playbackState) || state,
        duration: w.duration,
        position: w.position,
        positionAt: Date.now(),
      }));
    }, 150);
  }
  // A page calling setPositionState every second only reports when that
  // isn't where Seek already thinks the song is (a jump, a new length).
  function positionNews() {
    if (!lastSent) return report();
    const w = where();
    const guess = lastSent.position + (state === "playing" ? (Date.now() - lastSent.at) / 1000 : 0);
    if (Math.abs(w.duration - lastSent.duration) > 1 || Math.abs(w.position - guess) > 2) report();
  }

  const ms = navigator.mediaSession;
  if (ms) {
    const set = ms.setActionHandler.bind(ms);
    ms.setActionHandler = function (action, fn) {
      handlers[action] = fn || null;
      report();
      return set(action, fn);
    };
    if (ms.setPositionState) {
      const setPos = ms.setPositionState.bind(ms);
      ms.setPositionState = function (st) {
        posState = st && st.duration ? { ...st } : null;
        posAt = Date.now();
        positionNews();
        return setPos(st);
      };
    }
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
  document.addEventListener("seeked", () => positionNews(), true);
  document.addEventListener("durationchange", () => positionNews(), true);

  // Where you are in the video (video.js, in every frame), for when the tab has
  // slept. `place`: where you were, for the first page after that (browser.rs).
  let place = window.__seekPlace, kept = null;
  delete window.__seekPlace;
  if (place && (Date.now() - place.made > 120000 || place.url !== location.href.split("#")[0])) place = null;
  addEventListener("message", (e) => {
    const v = e.data && e.data.__seekVideo;
    if (!v) return;
    e.stopImmediatePropagation();
    if (v.ask) {
      // An ad before the video has another length: it gets no answer to act on.
      const same = place && Math.abs(place.length - v.length) < 1.5;
      e.source.postMessage({ __seekVideoAt: { ask: v.ask, at: same ? place.at : 0 } }, "*");
      return;
    }
    // A silent one beside it (an ad, a preview) doesn't count for the page's video.
    if (v.muted && kept && !kept.muted && Math.abs(kept.length - v.length) > 1.5) return;
    kept = v;
    if (place && Math.abs(place.length - v.length) < 1.5) place = null;
    wv.postMessage(JSON.stringify({ seek: "video", at: v.at, length: v.length, url: location.href }));
  }, true);

  const media = () => [...document.querySelectorAll("video, audio")];
  wv.addEventListener("message", (e) => {
    const a = e.data && e.data.seekMedia;
    if (!a) return;
    const els = media();
    if (a === "seekto") {
      const t = +e.data.seekTime || 0;
      if (handlers.seekto) { try { handlers.seekto({ action: a, seekTime: t }); return; } catch {} }
      const el = els.filter((x) => isFinite(x.duration) && x.duration > 0).sort((p, q) => q.duration - p.duration)[0];
      if (el) el.currentTime = Math.min(t, el.duration);
      return;
    }
    if (handlers[a]) { try { handlers[a]({ action: a }); return; } catch {} }
    if (a === "play") (els.find((x) => x.paused && x.currentTime > 0) || els[0])?.play();
    else if (a === "pause") els.forEach((x) => x.pause());
    else if (a === "nexttrack") document.querySelector(".ytp-next-button")?.click();
    else if (a === "previoustrack") history.back();
  });
})();
