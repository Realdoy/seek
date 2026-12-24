// YouTube's ads (src-tauri/scripts/ytads.js), on pages made up here that answer as YouTube does.
// The real YouTube asks build machines to sign in.
const t = require("./lib.js");
const fs = require("fs");
const path = require("path");
const { check } = t;
const JS = fs.readFileSync(path.join(__dirname, "../../src-tauri/scripts/ytads.js"), "utf8").trimEnd();
const script = (on, off = []) => `(${JS})(${on}, ${JSON.stringify(off)});`; // webview2.rs doc_script
// A silent sound file stands in for a video.
function wav(seconds) {
  const n = seconds * 8000, b = Buffer.alloc(44 + n, 128);
  b.write("RIFF"); b.writeUInt32LE(36 + n, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22);
  b.writeUInt32LE(8000, 24); b.writeUInt32LE(8000, 28); b.writeUInt16LE(1, 32); b.writeUInt16LE(8, 34); b.write("data", 36); b.writeUInt32LE(n, 40);
  return "data:audio/wav;base64," + b.toString("base64");
}
const answer = { videoDetails: { lengthSeconds: "40" }, adPlacements: [1], adSlots: [2], playerAds: [3], streamingData: { a: 1 } };
const HTML = `<!doctype html><div class="html5-video-player" id="p"><video></video></div><iframe></iframe>
<script>var ytInitialPlayerResponse = ${JSON.stringify(answer)};</script>`;
const SHORTS = { entries: [{ command: { reelWatchEndpoint: { videoId: "a" } } }, { command: { reelWatchEndpoint: { adClientParams: { isAd: true } } } }] };
(async () => {
  const browser = await t.chromium.launch({ args: ["--autoplay-policy=no-user-gesture-required"] });
  async function open(url, ...scripts) {
    const p = await browser.newPage();
    p.errors = [];
    p.on("pageerror", (e) => p.errors.push(e.message));
    for (const s of scripts) await p.addInitScript(s);
    await p.route("**/*", (r) => {
      const u = r.request().url();
      if (u.includes("/youtubei/")) return r.fulfill({ json: u.includes("reel") ? SHORTS : u.includes("get_watch") ? [{ playerResponse: answer }, { response: {} }] : answer });
      if (u.startsWith("https://blog.")) return r.fulfill({ contentType: "text/html", body: `<iframe src="https://www.youtube-nocookie.com/embed/x"></iframe>` });
      return r.fulfill({ contentType: "text/html", body: HTML });
    });
    await p.goto(url);
    return p;
  }
  const ads = (p) => p.evaluate(async () => {
    const has = (o) => ["adPlacements", "adSlots", "playerAds"].some((k) => k in o);
    const get = (u) => fetch("/youtubei/v1/" + u);
    return {
      page: has(ytInitialPlayerResponse),
      json: has(await (await get("player")).json()),
      text: has(JSON.parse(await (await get("player")).text())),
      list: has((await (await get("get_watch")).json())[0].playerResponse),
      frame: has(frames[0].JSON.parse(await (await get("player")).text())),
      shorts: (await (await get("reel/reel_watch_sequence")).json()).entries.length > 1,
      rest: ytInitialPlayerResponse.streamingData.a === 1 && ytInitialPlayerResponse.videoDetails.lengthSeconds === "40",
    };
  });
  const said = (o) => Object.keys(o).filter((k) => o[k]).join();
  const ALL = "page,json,text,list,frame,shorts,rest", NONE = "rest";
  const YT = "https://www.youtube.com/watch?v=x";
  for (const [what, url, scripts, want] of [
    ["without Seek", YT, [], ALL],
    ["on", YT, [script(true)], NONE],
    ["on, music", "https://music.youtube.com/watch?v=x", [script(true)], NONE],
    ["off in Settings", YT, [script(false)], ALL],
    ["off for YouTube", YT, [script(true, ["youtube.com"])], ALL],
    ["turned off in an open tab", YT, [script(true), script(false)], ALL],
    ["turned on in an open tab", YT, [script(false), script(true)], NONE],
    ["another site", "https://notyoutube.com/", [script(true)], ALL],
  ]) {
    const p = await open(url, ...scripts);
    const got = said(await ads(p));
    check(got === want, `${what}: ${got}, not ${want}`);
    const native = await p.evaluate(() => JSON.parse('{"a":[1,null]}').a[0] === 1 && JSON.parse("null") === null && /native code/.test(Function.prototype.toString.call(JSON.parse)));
    check(native, what + ": JSON.parse is as before otherwise");
    check(!p.errors.length, what + ": no errors: " + p.errors[0]);
    await p.close();
  }
  // In a tab opened from a link the script comes late (webview2.rs first_page_scripts).
  {
    const p = await open(YT);
    await p.evaluate(script(true));
    const got = said(await ads(p));
    check(got === "frame,rest", "after the page's own scripts: " + got); // only a frame made before
    check(!p.errors.length, "late: no errors: " + p.errors[0]);
    await p.close();
  }
  // A video inside another page: that page's switch counts.
  for (const [off, want] of [[[], false], [["blog.example"], true]]) {
    const p = await open("https://blog.example/", script(true, off));
    const f = p.frames().find((x) => x.url().includes("nocookie"));
    await f.waitForFunction(() => window.ytInitialPlayerResponse);
    check((await f.evaluate(() => "adSlots" in ytInitialPlayerResponse)) === want, "inside another page, off for " + off);
    await p.close();
  }

  // An ad that starts all the same: 30 s, then the video.
  const play = (p, src, ad) => p.evaluate(async ([src, ad]) => {
    const v = document.querySelector("video"), box = document.querySelector("#p");
    box.getPlayerResponse = () => ({ videoDetails: { lengthSeconds: "40" } });
    box.classList.toggle("ad-showing", ad);
    v.volume = 0.5;
    v.src = src;
    const ended = new Promise((r) => v.addEventListener("ended", () => r(true), { once: true }));
    await v.play();
    return Promise.race([ended, new Promise((r) => setTimeout(() => r(false), 2000))]);
  }, [src, ad]);
  const state = (p) => p.evaluate(() => { const v = document.querySelector("video"); return { muted: v.muted, rate: v.playbackRate, at: v.currentTime }; });
  let p = await open(YT);
  check(!(await play(p, wav(30), true)), "without Seek the ad goes on");
  await p.close();
  p = await open(YT, script(true));
  check(await play(p, wav(30), true), "the ad is over at once");
  check((await state(p)).muted, "and silent");
  check(!(await play(p, wav(40), false)), "the video itself isn't skipped");
  let s = await state(p);
  check(!s.muted && s.rate === 1 && s.at > 1 && s.at < 4, "it plays with its sound, at its speed: " + JSON.stringify(s));
  // Ad and video in one stream: never jump to its end.
  check(!(await play(p, wav(70), true)), "one stream: no jump to the end");
  s = await state(p);
  check(s.rate === 16 && s.muted, "one stream: fast and silent: " + JSON.stringify(s));
  await p.evaluate(() => document.querySelector("#p").classList.remove("ad-showing"));
  await p.waitForTimeout(600);
  s = await state(p);
  check(s.rate === 1 && !s.muted && s.at < 69, "one stream: the video as before: " + JSON.stringify(s));
  check(!p.errors.length, "no errors: " + p.errors[0]);
  await browser.close();
  t.done();
})();
