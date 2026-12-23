// Dresses Seek up while a holiday is on (holiday.js): lights above the column's
// buttons, and on the new tab screen a garland, a hat for the logo, trees with
// a sleigh now and then, or a town with fireworks and a countdown.
//
// Cost: small repeating pictures. The lights change step by step for a moment
// after you come to the window or point at them (on the new tab screen: while
// it's the window in use), then stay lit. The fireworks' canvas draws only
// while something is in the air, and rests when nobody has moved for a minute.
// Off, or out of season, nothing is made and no timer runs but one for midnight.
(function () {
  if (Seek.windowed) return; // Settings and other windows only take the colours
  const $ = (s) => document.querySelector(s);
  const root = document.documentElement;
  const rnd = (a, b) => a + Math.random() * (b - a);
  const calm = () => root.classList.contains("battery") || matchMedia("(prefers-reduced-motion: reduce)").matches;
  const showing = () => !document.hidden && $("#empty").style.display !== "none";
  const kindNow = () => SeekHoliday.KINDS.find((k) => root.classList.contains("hol-" + k)) || "";
  const add = (cls, tag = "div") => Object.assign(document.createElement(tag), { className: cls });

  // ------------------------------------------------------------ pictures
  const SANTA = `<svg viewBox="0 0 76 52" aria-hidden="true"><path d="M8 40C9 20 19 4 35 3c15-1 27 9 32 25l-9 4C55 25 52 21 48 20c3 6 5 13 5 20z" fill="#dc2f3b"/><path d="M48 20c-5-5-11-7-17-6 9 3 15 13 16 26h6c0-7-2-14-5-20z" fill="#a91d2a"/><path d="M14 32c2-11 7-19 15-23" fill="none" stroke="#fff" stroke-width="2.500" stroke-linecap="round" opacity=".28"/><rect x="3" y="35" width="56" height="13" rx="6.500" fill="#fff"/><path d="M3.200 43q28 5 55.600 0a6.500 6.500 0 0 1-6.300 5h-43a6.500 6.500 0 0 1-6.300-5z" fill="#d3deec"/><circle cx="63" cy="33" r="7" fill="#fff"/><path d="M57 36.500a7 7 0 0 0 12.900-2q-5 5-12.900 2z" fill="#d3deec"/></svg>`;
  const PARTY = `<svg viewBox="0 0 44 52" aria-hidden="true"><path d="M22 8 40 46Q22 53 4 46z" fill="#5b6cff"/><path d="M17.500 17.500 32 29l3 6.500L14.500 24zM11 31l24.500 15.500q-5 2-11 2.500L8 37.500z" fill="#ffd76a"/><path d="M22 8 40 46q-7 3-14 3z" fill="#000" opacity=".12"/><path d="M22 9 15 3l5 1 2-4 2 4 5-1z" fill="#ffd76a"/><circle cx="22" cy="8" r="4" fill="#fff"/></svg>`;
  function tree() {
    const ball = (x, y, c) => `<circle cx="${x}" cy="${y}" r="4.200" fill="${c}"/><circle cx="${x - 1.4}" cy="${y - 1.4}" r="1.100" fill="#fff" opacity=".8"/>`;
    const lamp = (x, y) => `<circle cx="${x}" cy="${y}" r="7" fill="url(#hol-lamp)"/><circle cx="${x}" cy="${y}" r="1.900" fill="#fff6d2"/>`;
    const gift = (x, y, w, h, c, r) => `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="2" fill="${c}"/><rect x="${x + w / 2 - 2}" y="${y}" width="4" height="${h}" fill="${r}"/><path d="M${x + w / 2} ${y}c-3-7-11-6-9-1 1 2 6 2 9 1 3 1 8 1 9-1 2-5-6-6-9 1z" fill="${r}"/>`;
    return `<svg viewBox="0 0 150 190" width="142" height="180" aria-hidden="true"><defs><radialGradient id="hol-lamp"><stop offset="0" stop-color="#ffe48f"/><stop offset=".35" stop-color="#ffd05a" stop-opacity=".5"/><stop offset="1" stop-color="#ffc83d" stop-opacity="0"/></radialGradient>
      <linearGradient id="hol-fir" x2="1"><stop offset="0" stop-color="#2f8a5c"/><stop offset=".55" stop-color="#22724a"/><stop offset="1" stop-color="#185338"/></linearGradient></defs>
      <rect x="67" y="156" width="16" height="24" rx="2" fill="#6f4a32"/>
      <g fill="url(#hol-fir)" stroke="#134430" stroke-opacity=".35" stroke-width=".8" stroke-linejoin="round">
        <path d="M75 82c12 28 30 50 54 68-8 6-15 6-20 3-5 7-13 9-19 4-5 6-13 7-18 1-6 5-13 4-17-2-6 5-13 3-17-3-6 3-12 2-17-3 24-18 42-40 54-68z"/>
        <path d="M75 50c10 26 24 44 43 59-6 5-12 5-16 2-4 6-11 7-16 2-5 6-12 6-16 0-5 5-11 4-15-1-5 4-11 3-15-2 18-15 26-34 35-60z"/>
        <path d="M75 18c8 23 18 38 33 51-5 4-10 4-14 1-4 5-9 5-13 1-4 5-10 5-13 0-4 4-9 3-12-1-4 3-9 2-12-2 14-13 23-27 31-50z"/></g>
      <g fill="none" stroke="#f3d489" stroke-width="1.500" opacity=".8"><path d="M51 59q24 15 41-7M41 97q36 21 63-5M31 139q46 24 88-3"/></g>
      ${ball(62, 68, "#e5484d")}${ball(88, 75, "#f3c24b")}${ball(54, 109, "#f3c24b")}${ball(80, 116, "#e5484d")}${ball(103, 105, "#8ec5ff")}${ball(42, 148, "#e5484d")}${ball(70, 156, "#8ec5ff")}${ball(98, 152, "#f3c24b")}
      <g class="la">${lamp(74, 48)}${lamp(76, 86)}${lamp(39, 111)}${lamp(108, 140)}${lamp(57, 138)}</g>
      <g class="lb">${lamp(63, 82)}${lamp(94, 92)}${lamp(66, 101)}${lamp(84, 134)}${lamp(28, 146)}</g>
      <g class="ls"><circle cx="75" cy="15" r="17" fill="url(#hol-lamp)"/></g><path d="m75 3 3.600 7.900 8.600 1-6.400 5.800 1.800 8.500L75 22l-7.600 4.200 1.800-8.500-6.400-5.800 8.600-1z" fill="#ffd45e" stroke="#d79a1e" stroke-width=".8"/>
      ${gift(18, 164, 26, 18, "#c8323c", "#f3d489")}${gift(98, 160, 22, 22, "#2f6fb3", "#fff")}${gift(48, 170, 17, 12, "#f3c24b", "#c8323c")}</svg>`;
  }
  // Two reindeer and a sleigh, all in one colour.
  function sleigh() {
    const deer = (x, y) => `<g transform="translate(${x} ${y})"><ellipse cx="17" cy="20" rx="11" ry="5.200"/><path d="M24 18l5-9 4.500 1.500L28 22z"/><path d="M28 9.500q1-4 5-3.500l6 3q1 2-1 2.500l-6 .8z"/><g fill="none" stroke="currentColor" stroke-width="1.300" stroke-linecap="round" stroke-linejoin="round"><path d="M31 6.500 28 1M29.500 4l-4-.5M33 6l2-6M34 3l4-1.500"/><path stroke-width="1.900" d="M25 23l7 3-1 5M22 24l5 6 4 1M10 23l-5 5-5-1M12 24l-3 7-5 1M6 18l-3-2"/></g></g>`;
    return `<svg viewBox="0 0 230 62" fill="currentColor" aria-hidden="true">${deer(182, 4)}${deer(130, 10)}
      <path d="M69 33q30 6 58-5l24-3 36-6" fill="none" stroke="currentColor" stroke-width="1"/>
      <path d="M12 24q-2 24 14 24h36q12 0 14-18l-8-1q-1 8-8 8H42q-8 0-10-14-2-7-11-7-9 1-9 8z"/><path d="M10 56h60q11-1 12-11M24 48v8M58 48v8" fill="none" stroke="currentColor" stroke-width="2.200" stroke-linecap="round"/>
      <path d="M19 22q-7-12 3-16 11-3 12 8 0 8-5 12z"/><path d="M44 37q-3-15 8-16 10 0 10 16z"/><circle cx="54" cy="16" r="5.500"/><path d="M48 14q2-10 11-8l5 5-4 .5q2 1 0 3z"/><circle cx="64.500" cy="11.500" r="1.900"/><path d="M58 25l12 5-1 3-13-3z"/></svg>`;
  }

  // ------------------------------------------------------------ the parts
  let on = ""; // the holiday Seek is dressed for
  let parts = null; // on the new tab: { scene, garland, greeting, hat, tree }
  let strings = []; // the lights outside it

  function dress(kind) {
    undress();
    on = kind;
    if (!kind) return;
    const column = add("hol-lights"), bar = add("hol-lights");
    $("#column .foot").before(column);
    $("#topbar").append(bar);
    strings = [column, bar];

    const box = $("#empty"), scene = add("hol-scene"), garland = add("hol-garland");
    const greeting = add("hol-greeting"), hat = add("hol-hat", "span");
    hat.innerHTML = kind === "christmas" ? SANTA : PARTY;
    box.append(hat);
    $("#clock").after(greeting);
    parts = { scene, garland, greeting, hat };
    if (kind === "christmas") {
      scene.append(add("hol-far"), add("hol-near"), add("hol-hill"));
      const t = (parts.tree = add("hol-tree", "button"));
      t.setAttribute("aria-label", "Christmas tree lights");
      t.innerHTML = tree();
      t.addEventListener("click", () => Seek.toast(t.classList.toggle("off") ? "Lights out" : "And there was light ✨"));
      scene.append(t);
    } else scene.append(add("hol-town"));
    scene.append(garland);
    box.prepend(scene);
    for (const s of ["#empty", "#clock", "#tiles", ".np-mark"]) moves.observe($(s));
    place();
  }
  // The hat goes where the logo is, and the line under the clock, wherever edit
  // mode (arrange.js) has put those: they stay Seek's own elements, in place.
  const moves = new ResizeObserver(() => place());
  function place() {
    if (!parts || !showing()) return;
    const box = $("#empty").getBoundingClientRect(), logo = $(".np-mark").getBoundingClientRect(), { hat, greeting } = parts;
    hat.hidden = !logo.width;
    Object.assign(hat.style, { left: logo.left - box.left + "px", top: logo.top - box.top + "px", scale: logo.width / 46 });
    const loose = root.classList.contains("start-moved"), clock = $("#clock").getBoundingClientRect();
    greeting.classList.toggle("loose", loose);
    greeting.hidden = false;
    Object.assign(greeting.style, loose ? { left: clock.left + clock.width / 2 - box.left + "px", top: clock.bottom + 8 - box.top + "px" } : { left: "", top: "" });
    if (!loose) return;
    const g = greeting.getBoundingClientRect();
    const covers = (e) => { const r = e.getBoundingClientRect(); return r.width && r.left < g.right && r.right > g.left && r.top < g.bottom && r.bottom > g.top; };
    greeting.hidden = !clock.width || ["#big-field", "#tiles", ".np-mark", "#empty .hint"].some((s) => covers($(s))); // no room there
  }
  function undress() {
    clearTimeout(lamps); clearTimeout(clockTimer); clearTimeout(sleighTimer);
    lamps = clockTimer = sleighTimer = 0;
    fire.stop();
    for (const s of strings) s.remove();
    strings = [];
    if (!parts) return;
    moves.disconnect();
    for (const p of [parts.hat, parts.scene, parts.greeting]) p.remove();
    parts = null;
  }

  // ------------------------------------------------------------ the lights
  let lamps = 0, step = 0, until = 0;
  const lit = () => [...strings, parts && parts.garland, parts && parts.tree].filter(Boolean);
  function twinkle() {
    clearTimeout(lamps);
    lamps = 0;
    const go = on && !calm() && !document.hidden && document.hasFocus() && (showing() || performance.now() < until);
    step = go ? step + 1 : 0;
    // Every other bulb dims in turn; at rest all of them are lit.
    for (const s of lit()) { s.classList.toggle("one", go && step % 2 === 1); s.classList.toggle("two", go && step % 2 === 0); }
    if (go) lamps = setTimeout(twinkle, 1300);
  }
  function wakeLights() {
    if (!on) return;
    until = performance.now() + 12000;
    if (!lamps) twinkle();
  }

  // ------------------------------------------------------------ the line under the clock
  let clockTimer = 0, counting = false;
  function greet() {
    clearTimeout(clockTimer);
    clockTimer = 0;
    if (!parts || !showing()) { counting = false; return; }
    const now = new Date(), text = SeekHoliday.greeting(on, now);
    if (parts.greeting.textContent !== text) parts.greeting.textContent = text;
    // The year turned while we were watching.
    if (on === "newyear" && now.getMonth() === 0 && now.getDate() === 1 && counting) {
      localStorage.setItem("seek-newyear-" + now.getFullYear(), "1"); // eggs.js cheers only once
      Seek.toast(`Happy New Year ${now.getFullYear()}! 🎆`, 8000);
      fire.finale();
    }
    counting = on === "newyear" && now.getMonth() === 11 && now.getDate() === 31;
    const lastHour = counting && now.getHours() === 23;
    clockTimer = setTimeout(greet, lastHour ? 1000 - now.getMilliseconds() : 60000 - (now % 60000) + 20);
  }

  // ------------------------------------------------------------ the sleigh
  let sleighTimer = 0;
  function sleighLater(first) {
    clearTimeout(sleighTimer);
    sleighTimer = 0;
    if (on !== "christmas" || !showing() || calm()) return;
    sleighTimer = setTimeout(() => {
      if (parts && showing() && document.hasFocus() && !calm() && !parts.scene.querySelector(".hol-sleigh")) {
        const s = add("hol-sleigh");
        s.innerHTML = sleigh();
        s.addEventListener("animationend", () => s.remove());
        parts.scene.append(s);
      }
      sleighLater();
    }, first ? 4000 : rnd(70000, 130000));
  }

  // ------------------------------------------------------------ fireworks
  const COLOURS = ["255,215,106", "255,120,140", "130,190,255", "150,240,190", "230,170,255", "255,255,255"];
  const fire = (function () {
    let c = null, g, w = 0, h = 0, raf = 0, next = 0, last = 0, moved = 0, big = 0;
    let rockets = [], sparks = [];
    const wanted = () => on === "newyear" && parts && showing() && !calm();

    function rocket(x, y) {
      const tx = x ?? w * rnd(0.08, 0.92), ty = y ?? h * rnd(0.12, 0.42), from = h - 40;
      const rise = Math.max(60, from - ty), vy = -Math.sqrt(2 * 210 * rise);
      const time = -vy / 210;
      const x0 = tx + rnd(-60, 60);
      rockets.push({ x: x0, y: from, px: x0, py: from, vx: (tx - x0) / time, vy, col: COLOURS[0] });
      run();
    }
    function burst(x, y) {
      const kind = Math.random(), a = COLOURS[Math.floor(rnd(0, COLOURS.length))], b = Math.random() < 0.4 ? COLOURS[Math.floor(rnd(0, COLOURS.length))] : a;
      const willow = kind > 0.75, ring = kind < 0.2;
      const many = ring ? 44 : willow ? 60 : 78, speed = rnd(115, 180);
      const lean = rnd(0, 6.3);
      for (let i = 0; i < many; i++) {
        const t = (i / many) * 6.283, v = ring ? speed : speed * Math.sqrt(Math.random()) * (willow ? 0.75 : 1);
        let vx = Math.cos(t) * v, vy = Math.sin(t) * v * (ring ? 0.38 : 1);
        if (ring) [vx, vy] = [vx * Math.cos(lean) - vy * Math.sin(lean), vx * Math.sin(lean) + vy * Math.cos(lean)];
        const life = willow ? rnd(1.6, 2.5) : rnd(0.9, 1.6);
        sparks.push({ x, y, px: x, py: y, vx, vy, life, full: life, col: willow ? COLOURS[0] : i % 2 ? a : b, fall: willow ? 75 : 55, r: willow ? 1.3 : 1.7 });
      }
    }
    function frame(now) {
      raf = requestAnimationFrame(frame);
      if (now - last < 30) return;
      const dt = Math.min(0.06, (now - last) / 1000);
      last = now;
      // What's there fades a little each time: that is the trail.
      g.globalCompositeOperation = "destination-out";
      g.fillStyle = "rgba(0,0,0,.2)";
      g.fillRect(0, 0, w, h);
      g.globalCompositeOperation = "lighter";
      g.lineCap = "round";
      for (let i = rockets.length - 1; i >= 0; i--) {
        const r = rockets[i];
        r.px = r.x; r.py = r.y;
        r.vy += 210 * dt; r.x += r.vx * dt; r.y += r.vy * dt;
        if (r.vy > -18) { rockets.splice(i, 1); burst(r.x, r.y); continue; }
        g.strokeStyle = `rgba(${r.col},.8)`; g.lineWidth = 1.6;
        g.beginPath(); g.moveTo(r.px, r.py); g.lineTo(r.x, r.y); g.stroke();
      }
      const slow = Math.pow(0.22, dt);
      for (let i = sparks.length - 1; i >= 0; i--) {
        const p = sparks[i];
        p.life -= dt;
        if (p.life <= 0) { sparks[i] = sparks[sparks.length - 1]; sparks.pop(); continue; }
        p.px = p.x; p.py = p.y;
        p.vx *= slow; p.vy = p.vy * slow + p.fall * dt;
        p.x += p.vx * dt; p.y += p.vy * dt;
        g.strokeStyle = `rgba(${p.col},${Math.min(1, (p.life / p.full) * 1.5).toFixed(2)})`; g.lineWidth = p.r;
        g.beginPath(); g.moveTo(p.px, p.py); g.lineTo(p.x, p.y); g.stroke();
      }
      if (!rockets.length && !sparks.length) {
        // Let the last trails fade, then draw nothing until the next one.
        g.globalCompositeOperation = "source-over";
        if ((fire.fade = (fire.fade || 0) + 1) > 14) { fire.fade = 0; g.clearRect(0, 0, w, h); cancelAnimationFrame(raf); raf = 0; }
      } else fire.fade = 0;
    }
    function run() { if (!raf && c) { last = performance.now(); raf = requestAnimationFrame(frame); } }
    function size() {
      const r = c.getBoundingClientRect(), k = Math.min(devicePixelRatio || 1, 1.25);
      if (Math.abs(r.width - w) < 1 && Math.abs(r.height - h) < 1) return;
      w = r.width; h = r.height;
      c.width = Math.round(w * k); c.height = Math.round(h * k);
      g.setTransform(k, 0, 0, k, 0, 0);
    }
    function plan() {
      clearTimeout(next);
      const now = performance.now(), party = now < big;
      next = setTimeout(() => {
        next = 0;
        if (!wanted()) return stop();
        size();
        const resting = !party && (!document.hasFocus() || performance.now() - moved > 60000);
        if (!resting) for (let i = party ? 2 : Math.random() < 0.25 ? 2 : 1; i > 0; i--) rocket();
        plan();
      }, party ? rnd(260, 700) : rnd(1500, 4200));
    }
    function start() {
      if (c || !wanted()) return;
      c = add("hol-fire", "canvas");
      parts.scene.prepend(c);
      g = c.getContext("2d");
      w = h = 0;
      size();
      moved = performance.now();
      plan();
    }
    function stop() {
      clearTimeout(next); cancelAnimationFrame(raf);
      next = raf = 0; rockets = []; sparks = [];
      if (c) { c.width = c.height = 0; c.remove(); c = null; } // gives the memory back now
    }
    return {
      start, stop,
      check() { wanted() ? start() : stop(); },
      moved() { moved = performance.now(); },
      at(x, y) { if (c) rocket(x, Math.min(y, h - 110)); },
      finale() { big = performance.now() + 30000; start(); if (c) plan(); },
    };
  })();

  // ------------------------------------------------------------ the switch
  // On the new tab all season, also in the right-click menu and Ctrl+K. Off
  // stays off; on again goes by the date, or takes the one it was before.
  let before = "";
  const NAMES = { christmas: "Christmas", newyear: "New Year" };
  const pick = add("hol-switch", "button");
  pick.setAttribute("role", "switch");
  pick.innerHTML = `<span></span><i class="switch"></i>`;
  pick.addEventListener("click", () => toggle());
  const which = () => on || SeekHoliday.season() || before;
  function toggle() {
    const kind = which(), off = !!on;
    if (!kind) return;
    if (off) before = kind;
    Seek.ui.set({ holiday: off ? "off" : SeekHoliday.season() === kind ? "auto" : kind });
    Seek.toast(`${NAMES[kind]} look ${off ? "off" : "on"}`);
  }
  function drawSwitch() {
    const kind = which();
    if (!kind) return pick.remove();
    pick.firstChild.textContent = NAMES[kind];
    pick.lastChild.classList.toggle("on", !!on);
    pick.setAttribute("aria-checked", !!on);
    pick.setAttribute("aria-label", NAMES[kind] + " look");
    if (!pick.isConnected) $("#empty").append(pick);
  }
  Seek.holiday = { toggle, label: () => which() && `Turn ${on ? "off" : "on"} the ${NAMES[which()]} look` };

  // ------------------------------------------------------------ on and off
  function check() {
    const kind = kindNow();
    if (kind !== on) { dress(kind); if (kind) hello(kind); }
    drawSwitch();
    if (!on) return;
    // Edit mode takes the column apart and puts it back: the lights go above the buttons again.
    const foot = $("#column .foot");
    if (foot && !root.classList.contains("arranged") && foot.previousElementSibling !== strings[0]) foot.before(strings[0]);
    if (showing()) {
      if (!clockTimer) greet();
      if (!sleighTimer) sleighLater(true);
      if (!lamps) twinkle();
      requestAnimationFrame(place); // whatever changed is laid out by then
    }
    fire.check();
  }
  // Said once a season: what happened, and where to turn it off.
  function hello(kind) {
    const key = `seek-holiday-${kind}-${new Date().getFullYear()}`;
    if (Seek.settings.holiday === kind || localStorage.getItem(key)) return;
    setTimeout(() => {
      if (on !== kind || !showing() || Seek.overlayOpen) return; // over a page it couldn't be seen: next time
      localStorage.setItem(key, "1");
      Seek.toast((kind === "christmas" ? "Seek is dressed up for Christmas 🎄" : "Seek is ready for New Year 🎆") + "  The switch is in the corner", 6000);
    }, 2500);
  }
  // The season may turn while Seek stays open, or the PC was asleep at midnight.
  let day = new Date().toDateString();
  function newDay() {
    const now = new Date();
    if (now.toDateString() !== day) { day = now.toDateString(); if (Seek.settings) applyLook(); check(); if (on) { clearTimeout(clockTimer); greet(); } }
    clearTimeout(newDay.timer);
    newDay.timer = setTimeout(newDay, new Date(now.getFullYear(), now.getMonth(), now.getDate() + 1) - now + 50);
  }

  const empty = $("#empty");
  new MutationObserver(check).observe(empty, { attributes: true, attributeFilter: ["style"] });
  new MutationObserver(check).observe(root, { attributes: true, attributeFilter: ["class"] });
  document.addEventListener("visibilitychange", () => { newDay(); check(); });
  window.addEventListener("focus", () => { newDay(); wakeLights(); });
  $("#column").addEventListener("pointerenter", wakeLights);
  $("#topbar").addEventListener("pointerenter", wakeLights);
  empty.addEventListener("pointermove", () => on === "newyear" && fire.moved(), { passive: true });
  // Click the sky: one goes up there.
  empty.addEventListener("click", (e) => {
    if (on !== "newyear" || !(e.target === empty || e.target.closest(".hol-scene"))) return;
    const r = empty.getBoundingClientRect();
    fire.at(e.clientX - r.left, e.clientY - r.top);
  });
  newDay();
  if (Seek.settings) check();
})();
