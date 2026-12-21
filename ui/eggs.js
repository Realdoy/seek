// Easter eggs. Hidden on purpose and free when nobody finds them: nothing
// runs or draws until one is triggered (the snow only on the new tab screen
// in December, and only while that screen is showing).
//
//   Ctrl+K, then type:  do a barrel roll · hide and seek · moien · party
//                       credits · let it snow (on/off)
//   Anywhere in Seek's own interface: ↑ ↑ ↓ ↓ ← → ← → B A
//   Settings › About Seek: click the logo 7 times
(function () {
  const { invoke } = window.__TAURI__.core;
  const $ = (s) => document.querySelector(s);
  const root = document.documentElement;
  const calm = () => root.classList.contains("battery") || matchMedia("(prefers-reduced-motion: reduce)").matches;
  const say = (t, ms) => Seek.toast && Seek.toast(t, ms || Math.max(2200, t.length * 55));
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const spaceColor = () => getComputedStyle(root).getPropertyValue("--space").trim() || "#5b6cff";

  // ------------------------------------------------------------ found counter
  const ALL = ["barrel", "hide", "moien", "party", "credits", "konami", "logo"];
  function found(id) {
    let got = [];
    try { got = JSON.parse(localStorage.getItem("seek-eggs") || "[]"); } catch (e) {}
    const isNew = !got.includes(id);
    if (isNew) { got.push(id); try { localStorage.setItem("seek-eggs", JSON.stringify(got)); } catch (e) {} }
    return isNew ? ` (easter egg ${got.length} of ${ALL.length})` : "";
  }

  // ------------------------------------------------------------ the page underneath
  // Pages are their own windows on top of Seek's interface, so an effect over
  // the page needs the page swapped for its picture first (the same cover the
  // menus use). From Ctrl+K the page is already covered.
  async function overPage(fn) {
    const own = !Seek.windowed && !Seek.overlayOpen && Seek.activeTab && Seek.activeTab();
    if (own) {
      invoke("cover", { on: true });
      for (let t = 0; t < 800 && $("#cover-pic").hidden; t += 40) await sleep(40);
      await sleep(80);
    }
    try { await fn(); } finally { if (own && !Seek.overlayOpen) invoke("cover", { on: false }); }
  }

  // ------------------------------------------------------------ arrow confetti
  // Seek arrows falling and tumbling, drawn on one canvas that goes away after.
  function confetti(colors, count = 90, ms = 2600) {
    if (calm()) return Promise.resolve();
    const c = document.createElement("canvas");
    const dpr = devicePixelRatio || 1;
    c.width = innerWidth * dpr; c.height = innerHeight * dpr;
    Object.assign(c.style, { position: "fixed", inset: "0", width: "100%", height: "100%", pointerEvents: "none", zIndex: 9999 });
    document.body.append(c);
    const g = c.getContext("2d");
    g.scale(dpr, dpr);
    const arrow = new Path2D(SEEK_ARROW);
    const bits = Array.from({ length: count }, () => ({
      x: Math.random() * innerWidth, y: -20 - Math.random() * innerHeight * 0.6,
      vx: (Math.random() - 0.5) * 2.4, vy: 2 + Math.random() * 3.5,
      r: Math.random() * 6.3, vr: (Math.random() - 0.5) * 0.22,
      s: 0.6 + Math.random() * 0.8, col: colors[Math.floor(Math.random() * colors.length)],
    }));
    const start = performance.now();
    return new Promise((done) => {
      (function frame(now) {
        const t = now - start;
        g.clearRect(0, 0, innerWidth, innerHeight);
        g.globalAlpha = t > ms - 500 ? Math.max(0, (ms - t) / 500) : 1;
        for (const b of bits) {
          b.x += b.vx; b.y += b.vy; b.vy += 0.04; b.r += b.vr;
          g.save(); g.translate(b.x, b.y); g.rotate(b.r); g.scale(b.s, b.s); g.translate(-12, -12);
          g.fillStyle = b.col; g.fill(arrow); g.restore();
        }
        if (t < ms) requestAnimationFrame(frame); else { c.remove(); done(); }
      })(start);
    });
  }

  // ------------------------------------------------------------ the eggs
  async function barrelRoll() {
    say("Wheee!" + found("barrel"));
    if (calm()) return;
    await overPage(() => document.body.animate([{ transform: "rotate(0)" }, { transform: "rotate(360deg)" }], { duration: 1100, easing: "cubic-bezier(.6,0,.3,1)" }).finished);
  }

  async function party() {
    say("🎉 Party in Seek!" + found("party"));
    await overPage(() => confetti([spaceColor(), "#ff5d8f", "#ffc83d", "#3ddc97", "#5ab0ff"]));
  }

  async function moien() {
    say("Moien! Wéi geet et? 🇱🇺" + found("moien"));
    await overPage(() => confetti(["#ed2939", "#ffffff", "#00a1de"], 110));
  }

  // Messages sit at the bottom of the window, which is often over the page:
  // keep the page's picture in its place while they're up.
  const tell = (t) => { say(t); return overPage(() => sleep(Math.max(2200, t.length * 55))); };

  function credits() {
    return tell("Seek is made by Realdoy, with help from BitBoxBusiness. Thanks for seeking with us 💜" + found("credits"));
  }

  // Hide and seek: a tiny Seek arrow hides somewhere in Seek's own interface.
  let hiding = null;
  function hideAndSeek() {
    if (hiding) return tell("I'm already hiding… keep looking 👀");
    const visible = (el) => { if (!el) return null; const r = el.getBoundingClientRect(); return r.width > 40 && r.height > 40 ? r : null; };
    // Over the page would be behind it, so: the column, the top bar, or the empty screen.
    const area = (!(Seek.activeTab && Seek.activeTab()) && visible($("#stage"))) || visible($("#column")) || visible($("#topbar")) || { left: 0, top: 0, width: innerWidth, height: 60 };
    const size = 16;
    const b = document.createElement("button");
    b.className = "egg-hider";
    b.title = "";
    b.innerHTML = seekArrow(size, Math.floor(Math.random() * 360));
    Object.assign(b.style, {
      left: Math.round(area.left + 6 + Math.random() * Math.max(0, area.width - size - 12)) + "px",
      top: Math.round(area.top + 6 + Math.random() * Math.max(0, area.height - size - 12)) + "px",
    });
    document.body.append(b);
    const since = Date.now();
    const end = (won) => {
      clearTimeout(hiding.timer);
      hiding = null;
      if (won) {
        const s = Math.round((Date.now() - since) / 1000);
        say(`Found me in ${s} second${s === 1 ? "" : "s"}! 🏆` + found("hide"));
        b.remove();
        overPage(() => confetti([spaceColor(), "#ffc83d"], 60, 1800));
      } else {
        // Gave up looking: the arrow pops up and waves, then goes home.
        b.classList.add("peek");
        b.title = "Here I am! Try “hide and seek” in Ctrl+K again.";
        setTimeout(() => b.remove(), 4000);
      }
    };
    b.addEventListener("mousedown", (e) => { e.preventDefault(); e.stopPropagation(); if (hiding) end(true); });
    hiding = { timer: setTimeout(() => end(false), 60000) };
    return tell("Ready or not… I'm hiding somewhere in Seek. Find the little arrow! 👀");
  }

  function snowSwitch() {
    const off = localStorage.getItem("seek-snow") === "off";
    localStorage.setItem("seek-snow", off ? "on" : "off");
    snow.check(true);
    return tell(off ? "Let it snow ❄️ (on the new tab screen in December)" : "Snow off");
  }

  // Hidden Ctrl+K phrases (palette.js asks here). first: shown above the
  // search; otherwise right under it, so searching the words still works.
  const PHRASES = [
    [/^do a barrel roll$|^z or r twice$/, { t: "Do a barrel roll", first: true, run: barrelRoll }],
    [/^(hide and seek|hide ?& ?seek|seek seek)$/, { t: "Play hide and seek", first: true, run: hideAndSeek }],
    [/^(moien|moin|hallo seek|hello seek|hi seek)!?$/, { t: "Say moien to Seek", run: moien }],
    [/^(party|party time|confetti|🎉)$/, { t: "Throw a party", run: party }],
    [/^(credits|who made seek\??|about seek's makers)$/, { t: "Who made Seek?", run: credits }],
    [/^(let it snow|snow)$/, { t: "Let it snow (on or off)", run: snowSwitch }],
  ];
  Seek.eggFor = function (q) {
    q = q.trim().toLowerCase();
    for (const [re, egg] of PHRASES) if (re.test(q)) return { ...egg, i: "sparkle", k: "✨", egg: true };
    return null;
  };

  // ------------------------------------------------------------ Konami code
  const KONAMI = ["arrowup", "arrowup", "arrowdown", "arrowdown", "arrowleft", "arrowright", "arrowleft", "arrowright", "b", "a"];
  let at = 0;
  document.addEventListener("keydown", (e) => {
    const k = (e.key || "").toLowerCase();
    at = k === KONAMI[at] ? at + 1 : k === KONAMI[0] ? 1 : 0;
    if (at < KONAMI.length) return;
    at = 0;
    if (Seek.overlayOpen && Seek.closeOverlay) Seek.closeOverlay(false);
    say("🕹️ Cheat code accepted: infinite tabs unlocked (they were already infinite)" + found("konami"));
    overPage(() => confetti(["#ff5d8f", "#ffc83d", "#3ddc97", "#5ab0ff", "#b07cff"], 140, 3200));
  });

  // ------------------------------------------------------------ About logo, 7 clicks
  let clicks = 0, clickTimer;
  document.addEventListener("click", (e) => {
    const logo = e.target.closest && e.target.closest(".about-logo");
    if (!logo) return;
    clearTimeout(clickTimer);
    clickTimer = setTimeout(() => (clicks = 0), 2500);
    clicks++;
    if (clicks >= 4 && clicks < 7) say(`${7 - clicks} more…`);
    if (clicks < 7) return;
    clicks = 0;
    if (!calm()) logo.animate([{ transform: "rotate(0) scale(1)" }, { transform: "rotate(-20deg) scale(1.25)" }, { transform: "rotate(360deg) scale(1)" }], { duration: 900, easing: "ease-in-out" });
    say("You're a true seeker. Seek keeps looking so you don't have to 🔎" + found("logo"));
    confetti([spaceColor(), "#ffc83d", "#ffffff"], 70, 2200);
  });

  // ------------------------------------------------------------ December snow
  // Gentle snow on the new tab screen from 1 to 26 December. Runs at 30 fps
  // and only while that screen shows; "let it snow" in Ctrl+K turns it off.
  const snow = (function () {
    let canvas = null, flakes = [], raf = 0, last = 0;
    const season = () => { const d = new Date(); return d.getMonth() === 11 && d.getDate() <= 26; };
    const wanted = () => !Seek.windowed && season() && localStorage.getItem("seek-snow") !== "off" && !calm() && !document.hidden && $("#empty") && $("#empty").style.display !== "none";
    function stop() { cancelAnimationFrame(raf); raf = 0; if (canvas) { canvas.remove(); canvas = null; flakes = []; } }
    function start() {
      const box = $("#empty");
      canvas = document.createElement("canvas");
      canvas.className = "egg-snow";
      box.prepend(canvas);
      const g = canvas.getContext("2d");
      const size = () => { const r = box.getBoundingClientRect(); canvas.width = r.width; canvas.height = r.height; };
      size();
      flakes = Array.from({ length: 50 }, () => ({ x: Math.random() * canvas.width, y: Math.random() * canvas.height, r: 1 + Math.random() * 2.4, v: 0.4 + Math.random() * 0.9, w: Math.random() * 6.3 }));
      const frame = (now) => {
        raf = requestAnimationFrame(frame);
        if (now - last < 33) return;
        last = now;
        const r = box.getBoundingClientRect();
        if (Math.abs(r.width - canvas.width) > 2 || Math.abs(r.height - canvas.height) > 2) size();
        g.clearRect(0, 0, canvas.width, canvas.height);
        g.fillStyle = root.classList.contains("dark") ? "rgba(255,255,255,.75)" : spaceColor();
        g.globalAlpha = root.classList.contains("dark") ? 1 : 0.35;
        for (const f of flakes) {
          f.y += f.v; f.w += 0.02; f.x += Math.sin(f.w) * 0.4;
          if (f.y > canvas.height + 4) { f.y = -4; f.x = Math.random() * canvas.width; }
          g.beginPath(); g.arc(f.x, f.y, f.r, 0, 6.29); g.fill();
        }
      };
      raf = requestAnimationFrame(frame);
    }
    function check(restart) {
      if (restart) stop();
      const want = wanted();
      if (want && !canvas) start(); else if (!want && canvas) stop();
    }
    const empty = $("#empty");
    if (empty) new MutationObserver(() => check()).observe(empty, { attributes: true, attributeFilter: ["style"] });
    new MutationObserver(() => check()).observe(root, { attributes: true, attributeFilter: ["class"] });
    document.addEventListener("visibilitychange", () => check());
    setTimeout(() => check(), 300);
    return { check };
  })();

  // New Year: a one-off cheer the first time Seek's interface opens on 1 January.
  (function () {
    const d = new Date();
    if (Seek.windowed || d.getMonth() !== 0 || d.getDate() !== 1) return;
    const key = "seek-newyear-" + d.getFullYear();
    if (localStorage.getItem(key)) return;
    localStorage.setItem(key, "1");
    setTimeout(() => { say(`Happy ${d.getFullYear()} from Seek! 🎆`); overPage(() => confetti(["#ffc83d", "#ffffff", spaceColor()], 120, 3200)); }, 1500);
  })();
})();
