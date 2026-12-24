// YouTube's ads. They come from YouTube's own servers, inside the same answers
// and streams as the videos, so stopping requests (shield.rs) can't reach them.
// Before YouTube's player reads an answer, the list of ads is taken out of it;
// if an ad starts all the same, it is skipped at once, without sound.
// Part of doc_script (webview2.rs), so a tab can have two copies: the newest one
// says whether the blocker is on. `offHosts`: sites where you turned it off.
(function (on, offHosts) {
  const YT = /(^|\.)(youtube|youtube-nocookie|youtubekids)\.com$/;
  let host = location.hostname;
  // YouTube takes untouched functions out of an empty frame: those too.
  if (!host && window.parent !== window) { try { host = window.parent.location.hostname; } catch { return; } }
  if (!YT.test(host)) return;
  // On or off goes by the site in the tab, also for a video inside another page.
  const up = location.ancestorOrigins;
  let site = host;
  if (up && up.length) { try { site = new URL(up[up.length - 1]).hostname; } catch {} }
  on = on && !offHosts.includes(site.replace(/^www\./, ""));
  if (window.__seekYtAds) return window.__seekYtAds(on);
  Object.defineProperty(window, "__seekYtAds", { value: (v) => { on = v; if (on) start(); } });

  const LISTS = ["adPlacements", "adSlots", "playerAds"];
  const isAd = (e) => !!e?.command?.reelWatchEndpoint?.adClientParams?.isAd; // among Shorts
  function clean(o) {
    if (!on || !o || typeof o !== "object") return o;
    try {
      for (const part of Array.isArray(o) ? o : [o]) {
        if (!part || typeof part !== "object") continue;
        const ready = part.endpoint?.watchEndpoint?.unserializedPrefetchData?.playerResponse;
        for (const answer of [part, part.playerResponse, ready]) {
          if (answer && typeof answer === "object") for (const k of LISTS) if (k in answer) delete answer[k];
        }
        for (const list of [part.entries, part.reelWatchSequenceResponse?.entries]) {
          if (Array.isArray(list)) for (let i = list.length; i--;) if (isAd(list[i])) list.splice(i, 1);
        }
      }
    } catch {}
    return o;
  }

  // Nothing on the page is touched while the blocker is off.
  let started = false;
  function start() {
    if (started) return;
    started = true;
    // The first video's answer is written in the page itself.
    // (In a tab opened from a link this script can come after it: then it is taken as it is.)
    let first = clean(window.ytInitialPlayerResponse);
    try {
      Object.defineProperty(window, "ytInitialPlayerResponse", {
        configurable: true, enumerable: true, get: () => first, set(v) { first = clean(v); },
      });
    } catch {}
    // The next ones are fetched.
    JSON.parse = new Proxy(JSON.parse, { apply: (f, self, args) => clean(Reflect.apply(f, self, args)) });
    Response.prototype.json = new Proxy(Response.prototype.json, { apply: (f, self, args) => Reflect.apply(f, self, args).then(clean) });
    for (const what of ["playing", "timeupdate"]) document.addEventListener(what, look, true);
  }

  // An ad that plays all the same. Only looked at while a video plays.
  let before = null; // the video's own sound and speed
  function look(e) {
    const v = e.target;
    if (!(v instanceof HTMLVideoElement)) return;
    const player = v.closest(".html5-video-player");
    if (!on || !player || !player.classList.contains("ad-showing")) {
      if (before && before.v === v) {
        v.muted = before.muted;
        v.playbackRate = before.rate;
        before = null;
      }
      return;
    }
    if (!before || before.v !== v) before = { v, muted: v.muted, rate: v.playbackRate };
    v.muted = true;
    player.querySelector(".ytp-skip-ad-button, .ytp-ad-skip-button, .ytp-ad-skip-button-modern")?.click();
    // To its end, unless ad and video are one stream: that would skip the video too.
    let length = 0;
    try { length = +player.getPlayerResponse().videoDetails.lengthSeconds || 0; } catch {}
    if (isFinite(v.duration) && length && v.duration < length - 2) {
      if (v.currentTime < v.duration - 0.2) v.currentTime = v.duration - 0.1;
    } else if (v.playbackRate !== 16) v.playbackRate = 16;
  }

  if (on) start();
})
