// Easter eggs. Hidden on purpose and free when nobody finds them: nothing
// runs or draws until one is triggered (little surprises on the new tab screen
// keep one timer, only while that screen is showing). The snow is in snow.js.
//
//   Ctrl+K, then type:  do a barrel roll · hide and seek · moien · party
//                       credits · let it snow (on/off) · blizzard
//   Anywhere in Seek's own interface: ↑ ↑ ↓ ↓ ← → ← → B A
//   Settings › About Seek: click the logo 7 times
//   New tab screen: boop whoever peeks over the search field · double-click the
//                   logo · say hi to the snowman
(function () {
  const { invoke } = window.__TAURI__.core;
  const $ = (s) => document.querySelector(s);
  const root = document.documentElement;
  const calm = () => root.classList.contains("battery") || matchMedia("(prefers-reduced-motion: reduce)").matches;
  const say = (t, ms) => Seek.toast && Seek.toast(t, ms || Math.max(2200, t.length * 55));
  const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
  const spaceColor = () => getComputedStyle(root).getPropertyValue("--space").trim() || "#5b6cff";

  // ------------------------------------------------------------ found counter
  const ALL = ["barrel", "hide", "moien", "party", "credits", "konami", "logo", "boop", "googly", "snowman"];
  function found(id) {
    let got = [];
    try { got = JSON.parse(localStorage.getItem("seek-eggs") || "[]"); } catch (e) {}
    const isNew = !got.includes(id);
    if (isNew) { got.push(id); try { localStorage.setItem("seek-eggs", JSON.stringify(got)); } catch (e) {} }
    if (!isNew) return "";
    return got.length >= ALL.length ? ` (that's all ${ALL.length} easter eggs. You legend 🏆)` : ` (easter egg ${got.length} of ${ALL.length})`;
  }
  Seek.eggFound = found;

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
    return tell("Seek is made by Realdoy, with help from BitBoxBusiness, who also made its Liquid Glass. Thanks for seeking with us 💜" + found("credits"));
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
    const on = !Seek.snow.enabled();
    Seek.snow.set(on);
    return tell(on ? "Let it snow ❄️ (on the new tab screen)" : "Snow off");
  }

  function blizzard() {
    return tell(Seek.snow.blizzard() ? "Hold on to your hat! 🌨️" : "Open the new tab screen first, then try again ❄️");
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
    [/^(christmas|xmas|x-mas|weihnachten|santa|new year|new years|silvester|holiday|holidays|festive)( look| theme| mode)?( on| off)?$/, () => { const t = Seek.holiday && Seek.holiday.label(); return t && { t, first: true, run: Seek.holiday.toggle }; }],
    [/^(blizzard|snowstorm|snow storm)$/, { t: "Start a blizzard", first: true, run: blizzard }],
  ];
  Seek.eggFor = function (q) {
    q = q.trim().toLowerCase();
    for (const [re, it] of PHRASES) {
      const egg = re.test(q) && (typeof it === "function" ? it() : it);
      if (egg) return { ...egg, i: "sparkle", k: "✨", egg: true };
    }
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

  // ------------------------------------------------------------ little surprises
  // Small things on the new tab screen: someone peeking over the search field,
  // and googly eyes for the logo. One timer while that screen shows, nothing
  // otherwise. Settings › New tab › Little surprises turns them off.
  const cute = () => localStorage.getItem("seek-cute") !== "off";
  Seek.cute = { enabled: cute, set(on) { localStorage.setItem("seek-cute", on ? "on" : "off"); if (!on) bye(); arm(); } };

  const EARS = {
    cat: '<path d="M9 20 11 5l11 8zM39 20 37 5 26 13z" fill="C"/><path d="M12 15l1-6 5 4zM36 15l-1-6-5 4z" fill="#ffb3c1"/>',
    fox: '<path d="M7 22 8 3l14 11zM41 22 40 3 26 14z" fill="C"/><path d="M10 13 10.500 7l5 4zM38 13l-.5-6-5 4z" fill="#3a2a26"/>',
    bunny: '<path d="M14 20C9 8 11 0 15 0s7 9 6 17zM34 20C39 8 37 0 33 0s-7 9-6 17z" fill="C"/><path d="M15.500 14c-2-6-1-10 0-10s3 5 2.500 9zM32.500 14c2-6 1-10 0-10s-3 5-2.500 9z" fill="#ffb3c1"/>',
  };
  const WHO = [["cat", "#8d8f9c", "#f4f4f7"], ["fox", "#f0803c", "#fff4ea"], ["bunny", "#cfc4bb", "#ffffff"]];
  let peeker = null, peekTimer = 0;
  const onScreen = () => !Seek.windowed && cute() && !document.hidden && $("#empty") && $("#empty").style.display !== "none";

  function bye() {
    if (!peeker) return;
    const p = peeker;
    peeker = null;
    clearTimeout(p.timer);
    p.classList.remove("up");
    setTimeout(() => p.remove(), 450);
  }
  function peek() {
    const field = $("#big-field"), box = $("#empty");
    if (peeker || !field || Seek.overlayOpen) return;
    const [kind, coat, face] = WHO[Math.floor(Math.random() * WHO.length)];
    const f = field.getBoundingClientRect(), r = box.getBoundingClientRect();
    const b = document.createElement("button");
    b.className = "peeker";
    b.setAttribute("aria-label", `A ${kind}`);
    b.innerHTML = `<svg viewBox="0 0 48 48" width="48" height="48" aria-hidden="true">${EARS[kind].replace(/C(?=")/g, coat)}<ellipse cx="24" cy="29" rx="18" ry="16" fill="${coat}"/><ellipse cx="24" cy="35" rx="11" ry="8" fill="${face}"/>
      <g class="pk-eyes" fill="#26262b"><circle cx="17" cy="26" r="2.400"/><circle cx="31" cy="26" r="2.400"/></g>
      <g class="pk-happy" fill="none" stroke="#26262b" stroke-width="2" stroke-linecap="round"><path d="M14 27q3-4 6 0M28 27q3-4 6 0"/></g>
      <path d="M22 31h4l-2 2.400z" fill="#e0697f"/><g fill="#ff8fa3" opacity=".45"><circle cx="12.500" cy="31" r="2.600"/><circle cx="35.500" cy="31" r="2.600"/></g></svg>`;
    b.style.left = Math.round(f.left - r.left + 40 + Math.random() * (f.width - 130)) + "px";
    b.style.top = Math.round(f.top - r.top - 43) + "px";
    b.addEventListener("click", () => {
      if (peeker !== b) return;
      const h = document.createElement("i");
      h.className = "pk-heart";
      h.textContent = "♥";
      b.append(h);
      b.classList.add("happy");
      say(`You booped the ${kind}!` + found("boop"), 2400);
      clearTimeout(b.timer);
      b.timer = setTimeout(bye, 1500);
    });
    box.append(b);
    peeker = b;
    void b.offsetWidth; // so it slides up instead of just being there
    b.classList.add("up");
    b.timer = setTimeout(bye, 7000);
  }
  function arm() {
    if (!onScreen()) { clearTimeout(peekTimer); peekTimer = 0; bye(); return; }
    if (peekTimer) return; // the screen redraws often; that mustn't keep putting it off
    peekTimer = setTimeout(() => {
      peekTimer = 0;
      if (onScreen() && Math.random() < 0.5) peek();
      arm();
    }, 15000 + Math.random() * 15000);
  }
  if (!Seek.windowed && $("#empty")) {
    new MutationObserver(arm).observe($("#empty"), { attributes: true, attributeFilter: ["style"] });
    document.addEventListener("visibilitychange", arm);
    arm();
  }

  // Double-click the new tab logo: it looks back at you for a while.
  const mark = $(".np-mark");
  if (mark) mark.addEventListener("dblclick", () => {
    if (!cute() || $(".googly")) return;
    const r = mark.getBoundingClientRect(), box = $("#empty").getBoundingClientRect();
    const g = document.createElement("div");
    g.className = "googly";
    g.innerHTML = "<i><b></b></i><i><b></b></i>";
    Object.assign(g.style, { left: r.left - box.left + "px", top: r.top - box.top + "px", width: r.width + "px", height: r.height + "px" });
    $("#empty").append(g);
    const follow = (e) => g.querySelectorAll("i").forEach((eye) => {
      const q = eye.getBoundingClientRect();
      const a = Math.atan2(e.clientY - q.top - q.height / 2, e.clientX - q.left - q.width / 2);
      eye.firstChild.style.transform = `translate(${Math.cos(a) * 4}px, ${Math.sin(a) * 4}px)`;
    });
    document.addEventListener("pointermove", follow, { passive: true });
    say("👀" + found("googly"));
    setTimeout(() => { document.removeEventListener("pointermove", follow); g.remove(); }, 12000);
  });

  // New Year: a one-off cheer the first time Seek's interface opens on 1 January.
  (function () {
    const d = new Date();
    if (Seek.windowed || d.getMonth() !== 0 || d.getDate() !== 1) return;
    const key = "seek-newyear-" + d.getFullYear();
    if (localStorage.getItem(key)) return;
    localStorage.setItem(key, "1");
    setTimeout(() => { if (Seek.settings && Seek.settings.holiday === "off") return; say(`Happy ${d.getFullYear()} from Seek! 🎆`); overPage(() => confetti(["#ffc83d", "#ffffff", spaceColor()], 120, 3200)); }, 1500);
  })();
})();
