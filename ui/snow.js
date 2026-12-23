// Snow on the new tab screen (1 to 26 December, or whenever you type
// "let it snow" in Ctrl+K). It falls in three depths with real gusts, settles
// on the search field, the tiles and the ground, and slides off what you point
// at. After a while a snowman turns up.
//
// Cost: one canvas and one ~30 fps loop, only while that screen shows (~15 fps
// when Seek isn't the window in use); everything is freed when it goes. Flakes
// are small pictures drawn once, not shapes drawn every frame.
(function () {
  const $ = (s) => document.querySelector(s);
  const root = document.documentElement;
  const rnd = (a, b) => a + Math.random() * (b - a);
  const CELL = 4; // px per column of settled snow
  const calm = () => root.classList.contains("battery") || matchMedia("(prefers-reduced-motion: reduce)").matches;
  // The New Year look has fireworks instead, over a night sky.
  const night = () => root.classList.contains("hol-newyear");
  const season = () => !night() && (root.classList.contains("hol-christmas") || SeekHoliday.season() === "christmas");
  // "off" | "always" (asked for, any month) | anything else: Christmas time only.
  const mode = () => localStorage.getItem("seek-snow");
  const enabled = () => mode() === "always" || (mode() !== "off" && season());
  const showing = () => { const e = $("#empty"); return !!e && e.style.display !== "none"; };
  const wanted = () => !Seek.windowed && enabled() && !calm() && !document.hidden && showing();

  let s = null; // everything while it snows; null when it doesn't

  // ------------------------------------------------------------ pictures
  function sprite(size, draw) {
    const c = document.createElement("canvas");
    c.width = c.height = size;
    const g = c.getContext("2d");
    g.translate(size / 2, size / 2);
    draw(g, size / 2);
    return c;
  }
  // White on dark or on a photo; icy blue on light, where white would vanish.
  const lightLook = () => !root.classList.contains("dark") && !root.classList.contains("look-image") && !night();
  function sprites() {
    const ink = lightLook() ? "136,168,216" : "255,255,255";
    const puff = (hard) => sprite(32, (g, r) => {
      const f = g.createRadialGradient(0, 0, 0, 0, 0, r);
      f.addColorStop(0, `rgba(${ink},1)`); f.addColorStop(hard, `rgba(${ink},.85)`); f.addColorStop(1, `rgba(${ink},0)`);
      g.fillStyle = f; g.fillRect(-r, -r, 2 * r, 2 * r);
    });
    const crystal = (arms) => sprite(48, (g, r) => {
      g.strokeStyle = `rgba(${ink},.95)`; g.lineWidth = 2.6; g.lineCap = "round";
      for (let a = 0; a < 6; a++) {
        g.beginPath(); g.moveTo(0, 0); g.lineTo(0, -r + 3);
        for (const [at, len] of arms) { g.moveTo(-len, -r * at - len * 0.6); g.lineTo(0, -r * at); g.lineTo(len, -r * at - len * 0.6); }
        g.stroke(); g.rotate(Math.PI / 3);
      }
    });
    return { soft: puff(0.15), dot: puff(0.55), crystals: [crystal([[0.5, 6]]), crystal([[0.35, 4], [0.62, 6]])] };
  }

  // ------------------------------------------------------------ flakes
  function flake(f, anywhere) {
    const deep = Math.random();
    f.depth = deep < 0.5 ? 0 : deep < 0.9 ? 1 : 2; // far, middle, near
    f.r = [rnd(1.1, 1.9), rnd(2.1, 3.8), rnd(5, 8)][f.depth];
    f.v = [rnd(9, 16), rnd(20, 34), rnd(40, 58)][f.depth]; // px a second
    f.a = [0.45, 0.85, 0.7][f.depth];
    f.img = f.depth === 2 && Math.random() < 0.75 ? s.pics.crystals[Math.random() < 0.5 ? 0 : 1] : f.depth ? s.pics.dot : s.pics.soft;
    f.turn = rnd(0, 6.3); f.spin = rnd(-0.6, 0.6);
    f.sway = rnd(0, 6.3); f.swing = rnd(0.5, 1.3);
    f.px = 0; // push from the pointer
    f.x = rnd(-40, s.w + 40);
    f.y = anywhere ? rnd(0, s.h) : rnd(-30, -8);
    return f;
  }

  // ------------------------------------------------------------ settled snow
  // A surface is a row of columns: how far down each starts (rounded corners)
  // and how much snow it can hold.
  function surface(el, x, y, w, radius, max, ground) {
    const n = Math.max(2, Math.ceil(w / CELL) + 1);
    const o = { el, x, y, w, ground, n, h: new Float32Array(n), cap: new Float32Array(n), dip: new Float32Array(n) };
    const seed = rnd(0, 9);
    for (let i = 0; i < n; i++) {
      const at = Math.min(i * CELL, w), edge = Math.min(at, w - at);
      if (ground) { o.cap[i] = max * (0.62 + 0.24 * Math.sin(at / 170 + seed) + 0.14 * Math.sin(at / 61 + seed * 2)); continue; }
      const in_ = Math.max(0, radius - edge);
      o.dip[i] = radius - Math.sqrt(Math.max(0, radius * radius - in_ * in_));
      // Nothing holds on where the curve gets steep; the pile rounds off towards it.
      const from = radius * 0.32, half = w / 2 - from, t = Math.min(1, Math.abs(at - w / 2) / half);
      o.cap[i] = max * (1 - Math.pow(t, w > 200 ? 10 : 2.2));
    }
    return o;
  }
  // Looks where the field and tiles are now, keeping the snow on ones that didn't move size.
  function measure() {
    const box = $("#empty").getBoundingClientRect();
    if (!box.width || !box.height) return;
    if (Math.abs(box.width - s.w) > 1 || Math.abs(box.height - s.h) > 1 || !s.sized) {
      s.w = box.width; s.h = box.height; s.sized = true;
      // Sharp enough for crystals without paying for a full high-DPI canvas.
      const k = Math.min(devicePixelRatio || 1, 1.5);
      s.canvas.width = Math.round(s.w * k); s.canvas.height = Math.round(s.h * k);
      s.g.setTransform(k, 0, 0, k, 0, 0);
      const many = Math.round(Math.min(170, Math.max(40, (s.w * s.h) / 7000)));
      while (s.flakes.length < many) s.flakes.push(flake({}, true));
      s.many = many;
    }
    const old = s.surfaces;
    const keep = (el, x, y, w, r, max, ground) => {
      const was = old.find((o) => o.el === el && Math.abs(o.w - w) < 1);
      if (was) { if (was.x !== x || was.y !== y) { was.x = x; was.y = y; was.path = null; } return was; }
      const o = surface(el, x, y, w, r, max, ground);
      for (let i = 0; i < o.n; i++) o.h[i] = o.cap[i] * (ground ? 0.6 : 0.55); // it has been snowing already
      return o;
    };
    const on = (el, max) => {
      const r = el.getBoundingClientRect();
      return keep(el, r.left - box.left, r.top - box.top, r.width, Math.min(r.height / 2, parseFloat(getComputedStyle(el).borderTopLeftRadius) || 0, r.width / 2), max);
    };
    s.surfaces = [keep(null, 0, s.h, s.w, 0, 26, true), on($("#big-field"), 12), ...[...document.querySelectorAll("#tiles .ti")].map((t) => on(t, 10))];
  }
  function settle(o, x, size) {
    o.path = null;
    const at = Math.round((x - o.x) / CELL);
    const lump = size * (o.ground ? 0.9 : 0.35);
    for (let d = -3; d <= 3; d++) {
      const i = at + d;
      if (i >= 0 && i < o.n) o.h[i] = Math.min(o.cap[i], o.h[i] + lump * (1 - Math.abs(d) / 4));
    }
    // Peaks slide down a little, so it piles up smooth.
    for (let i = Math.max(1, at - 5); i < Math.min(o.n - 1, at + 6); i++) o.h[i] = Math.min(o.cap[i], o.h[i] * 0.6 + (o.h[i - 1] + o.h[i + 1]) * 0.2);
  }
  // Pointing at something shakes its snow off.
  function shake(o) {
    let load = 0;
    for (const h of o.h) load += h;
    if (load < o.n * 0.8) return;
    const bits = Math.min(26, 6 + Math.round(o.w / 22));
    for (let k = 0; k < bits; k++) {
      const i = Math.floor(rnd(0, o.n));
      if (o.h[i] > 0.6) s.bits.push({ x: o.x + i * CELL, y: o.y + o.dip[i] - o.h[i], vx: rnd(-26, 26), vy: rnd(-46, -8), r: rnd(1.4, 3.4), life: rnd(0.7, 1.3) });
    }
    for (let i = 0; i < o.n; i++) o.h[i] *= 0.12;
    o.path = null;
  }

  // Each stretch of snow is one soft shape: over the top, back along the edge it lies on.
  function drawSurface(g, o) {
    const bare = (i) => !o.ground && o.h[i] < 0.5;
    const X = (i) => o.x + Math.min(i * CELL, o.w), top = (i) => o.y + o.dip[i] - o.h[i];
    g.fillStyle = o.ground ? s.groundFill : s.capFill;
    if (o.path) { g.fill(o.path); return; } // same as last frame: most frames nothing lands
    const p = (o.path = new Path2D());
    for (let i = 0; i < o.n; i++) {
      if (bare(i)) continue;
      let j = i;
      while (j + 1 < o.n && !bare(j + 1)) j++;
      const base = (k) => o.y + o.dip[k] + (o.ground ? 2 : Math.min(3, o.h[k] * 0.4)); // hugs the edge a little
      if (j > i) {
        p.moveTo(X(i), base(i));
        for (let k = i; k < j; k++) p.quadraticCurveTo(X(k), top(k), (X(k) + X(k + 1)) / 2, (top(k) + top(k + 1)) / 2);
        p.lineTo(X(j), top(j));
        for (let k = j; k >= i; k--) p.lineTo(X(k), base(k));
        p.closePath();
      }
      i = j;
    }
    g.fill(p);
  }

  // ------------------------------------------------------------ the loop
  function frame(now) {
    s.raf = requestAnimationFrame(frame);
    const gap = document.hasFocus() ? 32 : 64;
    if (now - s.last < gap) return;
    const dt = Math.min(0.1, (now - s.last) / 1000);
    s.last = now;
    s.t += dt;
    if (now - s.measured > 1500) { s.measured = now; measure(); }
    const storm = now < s.stormEnds ? 1 : 0;
    s.storm += (storm - s.storm) * Math.min(1, dt * 1.5);
    const { g, w, h, flakes } = s;
    if (storm && flakes.length < s.many * 5) for (let i = 0; i < 12; i++) flakes.push(flake({}));
    // Slow gusts from two waves that never line up the same way twice.
    const wind = Math.sin(s.t * 0.21) * 9 + Math.sin(s.t * 0.083 + 2) * 12 + s.storm * 260;
    g.clearRect(0, 0, w, h);
    for (let i = flakes.length - 1; i >= 0; i--) {
      const f = flakes[i], near = [0.45, 1, 1.7][f.depth];
      const before = f.y;
      f.sway += dt * f.swing;
      f.turn += f.spin * dt * (1 + s.storm * 5);
      if (s.mouse && f.depth) {
        const dx = f.x - s.mouse.x, dy = f.y - s.mouse.y, d2 = dx * dx + dy * dy;
        if (d2 < 8100) f.px += (s.mouse.vx * 0.5 + Math.sign(dx) * 14) * (1 - d2 / 8100) * near * dt * 8;
      }
      f.px *= 1 - Math.min(1, dt * 1.6);
      f.x += (wind * near + Math.sin(f.sway) * 9 + f.px) * dt;
      f.y += f.v * (1 + s.storm * 3) * dt;
      let gone = f.y > h + 10;
      if (f.depth && !gone) {
        for (const o of s.surfaces) {
          if (f.x < o.x || f.x > o.x + o.w || (f.depth === 2 && !o.ground)) continue; // near ones pass in front
          const c = Math.min(o.n - 1, Math.round((f.x - o.x) / CELL));
          const top = o.y + o.dip[c] - o.h[c];
          if (o.cap[c] > 0.5 && before <= top + 3 && f.y >= top) { settle(o, f.x, f.r); gone = true; break; }
        }
      }
      if (gone) {
        if (!storm && flakes.length > s.many) { flakes.splice(i, 1); continue; }
        flake(f);
        if (s.storm > 0.2) f.x = rnd(-w * 0.6, w);
        continue;
      }
      if (f.x > w + 50) f.x = -40; else if (f.x < -50) f.x = w + 40;
      g.globalAlpha = f.a;
      const d = f.r * 2;
      if (f.depth === 2) { g.save(); g.translate(f.x, f.y); g.rotate(f.turn); g.drawImage(f.img, -d / 2 - 1, -d / 2 - 1, d + 2, d + 2); g.restore(); }
      else g.drawImage(f.img, f.x - f.r, f.y - f.r, d, d);
    }
    for (let i = s.bits.length - 1; i >= 0; i--) {
      const b = s.bits[i];
      b.life -= dt; b.vy += 190 * dt; b.x += b.vx * dt; b.y += b.vy * dt;
      if (b.life <= 0 || b.y > h) { s.bits.splice(i, 1); continue; }
      g.globalAlpha = Math.min(1, b.life * 2);
      g.drawImage(s.pics.dot, b.x - b.r, b.y - b.r, b.r * 2, b.r * 2);
    }
    g.globalAlpha = 1;
    for (const o of s.surfaces) drawSurface(g, o);
    if (s.mouse) s.mouse.vx *= 0.8;
  }

  // ------------------------------------------------------------ the snowman
  const LINES = ["Moien! ⛄", "Brrr… lovely weather.", "Got any carrots?", "I'm just chilling.", "Please don't open the sauna website.", "Snow place like Seek."];
  let line = 0;
  function snowman() {
    const b = document.createElement("button");
    b.className = "snowman";
    b.setAttribute("aria-label", "Snowman");
    b.innerHTML = `<svg viewBox="0 0 64 88" width="58" height="80" aria-hidden="true">
      <g fill="none" stroke="#9a6b49" stroke-width="2.4" stroke-linecap="round"><path d="M17 48 5 38M8 40.500 5.500 45M47 48l12-12M56 39l4 2"/></g>
      <circle cx="32" cy="66" r="20" fill="#fff" stroke="#c9d7ea"/><circle cx="32" cy="42" r="14.500" fill="#fff" stroke="#c9d7ea"/>
      <g class="sm-head"><circle cx="32" cy="24" r="11.500" fill="#fff" stroke="#c9d7ea"/>
        <g class="sm-eyes" fill="#26262b"><circle cx="28" cy="21.500" r="1.600"/><circle cx="36.500" cy="21.500" r="1.600"/></g>
        <path d="M32 24.500 43 27l-11 1.800z" fill="#f58a3c"/><path d="M27 29.500q4 3 7.500 1" fill="none" stroke="#26262b" stroke-width="1.300" stroke-linecap="round"/>
        <g class="sm-hat" fill="#3d3d4a" stroke="#6f7183" stroke-width=".8"><rect x="19.500" y="12.500" width="25" height="3" rx="1.500"/><rect x="24" y="1.500" width="16" height="12" rx="1.500"/><rect x="24" y="9.500" width="16" height="2.800" fill="var(--space)" stroke="none"/></g></g>
      <path d="M21 33q11 6 22 0l1 4.500q-12 6-24 0zM40 37l5 12-5 1.500-4-11.500z" fill="var(--space)"/>
      <g fill="#26262b"><circle cx="32" cy="46" r="1.500"/><circle cx="32" cy="58" r="1.600"/><circle cx="32" cy="66" r="1.600"/></g></svg>`;
    b.addEventListener("click", () => {
      b.classList.remove("hop"); void b.offsetWidth; b.classList.add("hop");
      Seek.toast(LINES[line++ % LINES.length] + (Seek.eggFound ? Seek.eggFound("snowman") : ""), 2600);
    });
    return b;
  }

  // ------------------------------------------------------------ on and off
  const look = () => (lightLook() ? "light" : "dark");
  function stop() {
    if (!s) return;
    cancelAnimationFrame(s.raf);
    clearTimeout(s.manTimer);
    s.away.abort();
    s.canvas.width = s.canvas.height = 0; // gives the memory back now, not at the next clean-up
    s.canvas.remove();
    if (s.man) s.man.remove();
    s = null;
  }
  function start() {
    const box = $("#empty");
    const canvas = document.createElement("canvas");
    canvas.className = "egg-snow";
    const away = new AbortController();
    s = { canvas, g: canvas.getContext("2d"), away, w: 0, h: 0, t: rnd(0, 60), last: 0, measured: 0, flakes: [], bits: [], surfaces: [], many: 0, storm: 0, stormEnds: 0, mouse: null, look: look(), light: lightLook(), pics: sprites() };
    box.append(canvas);
    measure();
    if (!s.sized) { stop(); return; }
    const fade = (from, a, b) => { const f = s.g.createLinearGradient(0, from, 0, from + 30); f.addColorStop(0, a); f.addColorStop(1, b); return f; };
    s.groundFill = s.light ? fade(s.h - 26, "#eef4fd", "#c9daf3") : fade(s.h - 26, "rgba(255,255,255,.95)", "rgba(214,226,246,.85)");
    s.capFill = s.light ? "#d3e1f6" : "rgba(246,249,255,.96)";
    box.addEventListener("pointermove", (e) => {
      const r = canvas.getBoundingClientRect(), x = e.clientX - r.left, y = e.clientY - r.top;
      s.mouse = { x, y, vx: s.mouse ? Math.max(-60, Math.min(60, s.mouse.vx * 0.6 + (x - s.mouse.x))) : 0 };
    }, { signal: away.signal, passive: true });
    box.addEventListener("pointerleave", () => (s.mouse = null), { signal: away.signal });
    box.addEventListener("pointerover", (e) => {
      const el = e.target.closest(".big-field, .tile");
      if (!el || el.contains(e.relatedTarget)) return;
      const o = s.surfaces.find((o) => o.el && el.contains(o.el));
      if (o) shake(o);
    }, { signal: away.signal });
    s.manTimer = setTimeout(() => { if (s) { s.man = snowman(); canvas.before(s.man); } }, 20000);
    s.raf = requestAnimationFrame(frame);
  }
  function check() {
    const want = wanted();
    if (s && (!want || s.look !== look())) stop();
    if (want && !s) start();
  }

  // Free when it isn't snowing: these only fire when the screen or look changes.
  const empty = $("#empty");
  if (empty && !Seek.windowed) {
    new MutationObserver(check).observe(empty, { attributes: true, attributeFilter: ["style"] });
    new MutationObserver(check).observe(root, { attributes: true, attributeFilter: ["class"] });
    document.addEventListener("visibilitychange", check);
    setTimeout(check, 300);
  }

  Seek.snow = {
    enabled,
    set(on) {
      localStorage.setItem("seek-snow", on ? (season() ? "on" : "always") : "off");
      check();
    },
    // A snowstorm for a quarter of a minute. False when there's nowhere to snow.
    blizzard() {
      if (Seek.windowed || calm() || !showing()) return false;
      if (!enabled()) this.set(true);
      check();
      if (s) s.stormEnds = performance.now() + 15000;
      return !!s;
    },
  };
})();
