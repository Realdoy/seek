// Each tab's own volume: the slider, the wheel on the speaker, and what
// scripts/volume.js does to a page (real sound, measured) (SHOTS=<folder>).
const t = require("./lib.js");
const fs = require("fs"), path = require("path"), http = require("http");
const { check, calls, clear, settle } = t;
const SRC = fs.readFileSync(path.join(__dirname, "../../src-tauri/scripts/volume.js"), "utf8").trim();
const at = (v) => `(${SRC})(${v});`;

// One second of a tone, as a WAV.
const wav = (() => {
  const n = 8000, b = Buffer.alloc(44 + n * 2);
  b.write("RIFF"); b.writeUInt32LE(36 + n * 2, 4); b.write("WAVEfmt ", 8); b.writeUInt32LE(16, 16); b.writeUInt16LE(1, 20); b.writeUInt16LE(1, 22);
  b.writeUInt32LE(n, 24); b.writeUInt32LE(n * 2, 28); b.writeUInt16LE(2, 32); b.writeUInt16LE(16, 34); b.write("data", 36); b.writeUInt32LE(n * 2, 40);
  for (let i = 0; i < n; i++) b.writeInt16LE(Math.round(Math.sin(i / 3) * 16000), 44 + i * 2);
  return b;
})();
// Kept from before Seek's script: the volume an element really has, whatever
// the page is told, and the real connect().
const CLEAN = () => {
  const v = Object.getOwnPropertyDescriptor(HTMLMediaElement.prototype, "volume");
  window.real = (el) => +v.get.call(el).toFixed(3);
  window.slide = (el, to) => v.set.call(el, to);
  window.wire = AudioNode.prototype.connect;
};

(async () => {
  const browser = await t.chromium.launch({ args: ["--autoplay-policy=no-user-gesture-required"] });

  console.log("== in the column");
  const { page, errors } = await t.start(browser);
  page.setDefaultTimeout(3000);
  const shot = (n) => process.env.SHOTS && page.screenshot({ path: `${process.env.SHOTS}/volume-${n}.png` });
  const state = (m) => page.evaluate((m) => { Object.assign(__state.tabs[1], m); __emit("tabs", JSON.parse(JSON.stringify(__state))); }, m);
  await state({ audible: true, muted: false, volume: 1 }); await settle(page);
  const snd = page.locator('#tabs [data-id="2"] .snd');
  check(await snd.isVisible(), "a speaker on the tab that plays");
  await snd.hover();
  await page.mouse.wheel(0, 100); await page.waitForTimeout(80);
  check((await snd.textContent()) === "95", "the wheel shows the number: " + await snd.textContent());
  await page.mouse.wheel(0, 100); await page.waitForTimeout(120);
  check((await calls(page, "set_volume")).at(-1)?.volume === 0.9, "two notches down: 90 %");
  await page.waitForTimeout(1000);
  check((await snd.textContent()) === "", "and then the speaker again");
  await clear(page);
  await snd.click({ button: "right" }); await settle(page);
  check(await page.locator(".menu-vol input").isVisible() && await page.locator(".menu button").count() === 1, "right-click on it: only the volume");
  await shot("speaker");
  await page.locator(".menu-vol input").fill("30"); await page.waitForTimeout(100);
  check((await calls(page, "set_volume")).at(-1)?.volume === 0.3, "the slider");
  check((await page.locator(".menu-vol output").textContent()) === "30%" && await page.locator("#menu").isVisible(), "says so, and stays open");
  await page.locator(".menu-vol button").click(); await page.waitForTimeout(100);
  check((await calls(page, "set_volume")).at(-1)?.volume === 0, "its speaker: silent");
  await page.locator(".menu-vol button").click(); await page.waitForTimeout(100);
  check((await calls(page, "set_volume")).at(-1)?.volume === 0.3, "and back to 30 %");
  await page.keyboard.press("Escape"); await settle(page);
  await state({ audible: false, volume: 0.3 }); await page.waitForTimeout(1000);
  await page.locator('#tabs [data-id="2"]').click({ button: "right" }); await settle(page);
  check((await page.locator(".menu-vol output").textContent()) === "30%", "in the tab's menu, also for a silent tab");
  check(await page.locator(".menu.in-rail").count() === 1, "which still fits in the column");
  await shot("menu");
  await page.keyboard.press("Escape"); await settle(page);
  await state({ audible: true, media: { title: "A song", artist: "Someone", state: "playing", actions: ["pause", "nexttrack"], duration: 200, position: 50, positionAt: Date.now(), art: "" } }); await settle(page);
  await page.locator(".np-extra [title='Volume of this tab']").click(); await settle(page);
  check(await page.locator(".menu-vol input").isVisible(), "from Now playing");
  await shot("playing");
  check(!(await calls(page, "select_tab")).length, "without going to the tab");
  await page.keyboard.press("Escape");
  check(errors.length === 0, errors.join("\n"));

  // Two sites, so a frame can be of another one.
  const server = http.createServer((q, a) => {
    if (q.url === "/tone.wav") { a.writeHead(200, { "content-type": "audio/wav", "content-length": wav.length }); return a.end(wav); }
    a.writeHead(200, { "content-type": "text/html" });
    a.end(q.url === "/outer" ? `<head></head><body><iframe src="http://localhost:${server.address().port}/inner"></iframe></body>` : `<head></head><body><audio id="a" src="/tone.wav" loop></audio></body>`);
  });
  await new Promise((r) => server.listen(0, r));
  const base = `http://127.0.0.1:${server.address().port}`;
  const open = async (first, url = "/") => {
    const p = await browser.newPage();
    p.on("pageerror", (e) => check(false, "page error: " + e.message));
    await p.addInitScript(CLEAN);
    await p.addInitScript(at(first));
    await p.goto(base + url);
    return p;
  };
  const el = (p, f = "a") => p.evaluate((id) => { const a = document.getElementById(id); return [a.volume, real(a)]; }, f);

  console.log("== a page at full volume isn't touched");
  let p = await open(1);
  const untouched = () => p.evaluate(() => [HTMLMediaElement.prototype.play, AudioNode.prototype.connect].map((f) => Function.prototype.toString.call(f)).join() === "function play() { [native code] },function connect() { [native code] }");
  check(await untouched(), "nothing replaced");
  console.log("== videos and sounds, turned down while they play");
  await p.evaluate(() => { a.volume = 0.8; return a.play(); });
  await p.evaluate("__seekVolume(0.5)");
  check(String(await el(p)) === "0.8,0.4", "the page sees its own: " + await el(p));
  await p.evaluate(() => { a.volume = 0.6; });
  check(String(await el(p)) === "0.6,0.3", "the page changes it: " + await el(p));
  check(await p.evaluate(() => { try { a.volume = 2; } catch (e) { return e.name; } }) === "IndexSizeError" && String(await el(p)) === "0.6,0.3", "a wrong value fails as always");
  check(await p.evaluate(async () => { const b = new Audio("/tone.wav"); await b.play(); window.b = b; return real(b); }) === 0.5, "a sound that is on no page");
  await p.evaluate("__seekVolume(0.2)");
  check(await p.evaluate(() => real(b)) === 0.2 && String(await el(p)) === "0.6,0.12", "and further down");
  // The browser's own slider: no page script in between.
  await p.evaluate(() => slide(a, 0.15));
  await p.waitForTimeout(100);
  check(String(await el(p)) === "0.75,0.15", "the player's own slider is left where you put it: " + await el(p));
  await p.evaluate("__seekVolume(1)");
  check(String(await el(p)) === "0.75,0.75" && await p.evaluate(() => real(b)) === 1, "back to full");
  await p.close();

  console.log("== Web Audio");
  // What reaches the speakers: a context can't be recorded there, so the page's
  // last step before them is listened to, behind Seek's.
  const loud = (p, how) => p.evaluate(async (how) => {
    const AC = AudioContext, ctx = window.ctx ||= new AC();
    await ctx.resume();
    const ear = ctx.createAnalyser();
    const src = ctx.createConstantSource();
    const master = window.master || (window.master = (() => { const m = ctx.createGain(); m.connect(ctx.destination); return m; })());
    if (how === "source") { // turned down at the sound itself: listen after the page's own step
      wire.call(master, ear); src.connect(master); src.start();
    } else { // turned down at the end: Seek's step is the one it makes for this page
      const g = window.__steps[0]; wire.call(g, ear); src.connect(master); src.start();
    }
    await new Promise((r) => setTimeout(r, 250));
    const data = new Float32Array(32); ear.getFloatTimeDomainData(data);
    src.stop(); src.disconnect();
    return +data[31].toFixed(2);
  }, how);
  p = await browser.newPage();
  await p.addInitScript(CLEAN);
  // Notes the steps that are made, before Seek's script takes the constructor.
  await p.addInitScript(() => { const G = GainNode; window.__steps = []; window.GainNode = class extends G { constructor(...x) { super(...x); __steps.push(this); } }; });
  await p.addInitScript(at(0.25));
  await p.goto(base + "/");
  await p.evaluate(() => { window.ctx = new AudioContext(); window.master = ctx.createGain(); window.back = master.connect(ctx.destination); });
  check(await p.evaluate(() => back === ctx.destination && __steps.length === 1), "one step before the speakers, connect() answers as always");
  check(await loud(p, "end") === 0.25, "a new page: turned down");
  await p.evaluate("__seekVolume(0.5)");
  check(await loud(p, "end") === 0.5, "and changed");
  check(await p.evaluate(() => { master.disconnect(ctx.destination); try { master.disconnect(ctx.destination); return "quiet"; } catch (e) { return e.name; } }) === "InvalidAccessError", "disconnect() works, and fails when it should");
  check(await p.evaluate(async () => { const o = new OfflineAudioContext(1, 128, 44100), s = o.createConstantSource(); s.connect(o.destination); s.start(); return (await o.startRendering()).getChannelData(0)[100]; }) === 1, "sound that is only worked out stays as it is");
  check(await p.evaluate(() => { const s = ctx.createMediaElementSource(a); s.connect(master); return [a.volume, real(a)].join(); }) === "1,1", "a player heard through it isn't turned down twice");
  await p.close();
  p = await open(1);
  await p.evaluate(() => { window.ctx = new AudioContext(); window.master = ctx.createGain(); master.connect(ctx.destination); });
  check(await loud(p, "source") === 1, "running, full volume");
  await p.evaluate("__seekVolume(0.3)");
  check(await loud(p, "source") === 0.3, "turned down while it runs: the next sounds");
  check(await p.evaluate(() => { const s = ctx.createConstantSource(); s.connect(master); s.connect(master.gain); s.disconnect(master); s.disconnect(); s.connect(master); return "ok"; }) === "ok", "wiring back and forth");
  await p.close();

  console.log("== frames of other sites");
  p = await open(1, "/outer");
  const f = p.frames().find((x) => x.url().endsWith("/inner"));
  await p.evaluate("__seekVolume(0.4)"); await p.waitForTimeout(150);
  check(await f.evaluate(() => real(a)) === 0.4, "follow");
  await p.close();

  server.close();
  await browser.close();
  t.done();
})();
