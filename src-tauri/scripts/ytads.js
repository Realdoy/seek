// YouTube's ads. They come from YouTube's own servers, inside the same answers
// and streams as the videos, so stopping requests (shield.rs) can't reach them.
// Before YouTube's player reads an answer, the list of ads is taken out of it;
// if an ad starts all the same, it runs silent and at double speed.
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

  // Every few seconds YouTube feeds its own page a made-up answer with ads, through
  // JSON.parse, new Response().json() and fetch() of a data: address that claims to be
  // an answer, and says "Ad blockers are not allowed" if the ads are gone. So only
  // answers that really came from YouTube's servers are touched, by where they came from.
  const ANSWER = /^https:\/\/[^/]+\/youtubei\/v1\/(player|get_watch|reel\/reel_watch_sequence)(\?|$)/;
  const cameFrom = Object.getOwnPropertyDescriptor(Response.prototype, "url").get;
  const ADS = ["adPlacements", "adSlots", "playerAds"];
  const inText = new RegExp(`"(${ADS.join("|")})":`, "g");
  const isAd = (e) => !!e?.command?.reelWatchEndpoint?.adClientParams?.isAd; // among Shorts

  function cleanText(text) {
    if (text.includes('"isAd":')) {
      try {
        const o = JSON.parse(text), list = o.entries || o.reelWatchSequenceResponse?.entries;
        if (Array.isArray(list)) {
          for (let i = list.length; i--;) if (isAd(list[i])) list.splice(i, 1);
          text = JSON.stringify(o);
        }
      } catch {}
    }
    return text.replace(inText, '"no_ads":');
  }
  async function cleanAnswer(res) {
    const url = cameFrom.call(res);
    if (!on || !res.ok || !ANSWER.test(url)) return res;
    const made = new Response(cleanText(await res.text()), { status: res.status, statusText: res.statusText, headers: res.headers });
    Object.defineProperty(made, "url", { value: url });
    return made;
  }

  // Nothing on the page is touched while the blocker is off.
  let started = false;
  function start() {
    if (started) return;
    started = true;
    // The first video's answer is written in the page itself.
    // (In a tab opened from a link this script can come after it: then it is taken as it is.)
    const clean = (v) => {
      if (on && v && typeof v === "object") for (const k of ADS) delete v[k];
      return v;
    };
    let first = clean(window.ytInitialPlayerResponse);
    try {
      Object.defineProperty(window, "ytInitialPlayerResponse", {
        configurable: true, enumerable: true, get: () => first, set(v) { first = clean(v); },
      });
    } catch {}
    // The next ones are fetched.
    window.fetch = new Proxy(window.fetch, { apply: (f, self, args) => Reflect.apply(f, self, args).then(cleanAnswer) });
    for (const what of ["playing", "timeupdate"]) document.addEventListener(what, look, true);
  }

  // An ad that plays all the same: silent, at double speed. YouTube notices when
  // an ad takes less than 40% of its time, or a press on "Skip" that isn't yours.
  // Only looked at while a video plays.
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
    if (v.playbackRate !== 2) v.playbackRate = 2;
  }

  if (on) start();
})
