/* Liquid Glass – Kantenbrechung, Linsen, Druck und Menue fuer .lg, ohne Abhaengigkeiten.
   Karte je Groesse/Radius: Abstand zur Kante -> Verschiebung -> feDisplacementMap im backdrop-filter.
   Nur Chromium rendert url() in backdrop-filter; sonst bleibt der CSS-Rueckfall (Blur + Saettigung + feiner Rand).
   Safari ab 26.4 bricht ueber [data-lg-mirror] trotzdem echt: an einem Abbild des Grunds im Glas (siehe reflect). */
(() => {
  'use strict';
  const NS = 'http://www.w3.org/2000/svg';
  const refracts = !!window.chrome && /Chrome\/\d+/.test(navigator.userAgent) && CSS.supports('backdrop-filter', 'url(#a)');
  const root = document.documentElement;
  /* Safari ab 26.4 (erkannt an display: grid-lanes) kachelt feDisplacementMap lueckenlos. <html data-lg-mirrors="on|off"> uebersteuert */
  const mirrors = !refracts && (root.dataset.lgMirrors ? root.dataset.lgMirrors === 'on' : !window.chrome && /AppleWebKit/.test(navigator.userAgent) && CSS.supports('display', 'grid-lanes'));
  const calm = matchMedia('(prefers-reduced-transparency: reduce)');
  const bold = matchMedia('(prefers-contrast: more)');
  const night = matchMedia('(prefers-color-scheme: dark)');
  const still = matchMedia('(prefers-reduced-motion: reduce)');
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  let defs, uid = 0;
  const cache = new Map(), state = new WeakMap(), all = new Set();

  /* Eine Feder fuer alles Bewegte: rechnet in echter Zeit, also auf 60 und 120 Hz gleich schnell, und laesst sich jederzeit umkehren */
  const moving = new Set(); let beat = 0, last = 0;
  function tick(now) {
    const dt = clamp((now - last) / 1000, .001, .034); last = now;
    for (const s of [...moving]) {
      for (let n = Math.ceil(dt * 240), h = dt / n; n--;) { s.v += ((s.to - s.x) * s.k - s.v * s.c) * h; s.x += s.v * h; }
      if (Math.abs(s.to - s.x) < s.eps && Math.abs(s.v) < s.eps * 20) { s.x = s.to; s.v = 0; moving.delete(s); }
      s.show(s.x, s.v); if (!moving.has(s)) s.rest?.();
    }
    beat = moving.size ? requestAnimationFrame(tick) : 0;
  }
  function spring(k, c, show, x = 0, eps = .002) {
    const s = { k, c, show, x, v: 0, to: x, eps, go(to) {
      s.to = to;
      if (still.matches) { s.x = to; s.v = 0; moving.delete(s); show(to, 0); s.rest?.(); return; }
      moving.add(s); if (!beat) { last = performance.now(); beat = requestAnimationFrame(tick); }
    } };
    return s;
  }

  /* Optik je Variante. H = halbe kurze Seite in px. Alle Glaeser sind dieselbe Linse, nur verschieden breit:
     bevel: Tiefe der gewoelbten Kante in px (ohne Angabe bis zur Mitte); innerhalb davon ist das Glas plan.
     zoom:  verkleinert den Grund im gewoelbten Teil, Linien biegen sich zur Kante hin.
     fold:  im aeusseren Anteil laeuft der Blick zurueck nach innen, bis edge * bevel: das Motiv schliesst sich vor der Kante und spiegelt sich in ihr.
     swell: statt zoom: Mitte 1:1, erst davor wird der Grund zur Kante hin gestaucht (Linse der Leiste)
     side:  abweichende Werte fuer die Flanken (oben und unten laeuft die Leistenkante durch, seitlich biegen sich Zeichen)
     disp:  Farbsaum: Rot wird schwaecher, Blau staerker gebrochen */
  const optics = {
    regular: H => ({ bevel: Math.min(H, H < 90 ? 24 + .22 * H : 34), zoom: .7, fold: .36, edge: .3, disp: 0 }),
    clear:   H => ({ zoom: .76, fold: .25, edge: .4, disp: .1 }),
    lens:    H => ({ zoom: H < 26 ? .7 : .82, fold: .3, edge: .3, disp: .5 }),
    bar:     H => ({ zoom: 1, swell: .14, fold: .14, edge: .02, disp: .85, side: { swell: .03, fold: .28, edge: .36 } }),
  };
  optics.tint = optics.regular;

  /* Verschiebung (px, positiv = nach innen abtasten) in Tiefe s unter der Kante, B = Tiefe der Woelbung. Eine einzige glatte Kurve ohne Knick, nie ueber
     den eigenen Rand hinaus. k = --lg-strength bis 1 */
  function lens(s, o, B) {
    const u = 1 - clamp(s / B, 0, 1), k = clamp((u - 1 + o.fold) / o.fold, 0, 1), S = k * k;
    if (o.swell) { const t = clamp((u - .48) / .32, 0, 1); const v = B * (u - (u + o.swell * t * t * (3 - 2 * t)) * (1 - S) - (1 - o.edge) * S) * (o.k ?? 1), m = Math.max(.01, s - .5) / (1 + o.disp / 2);
      return v < 0 ? v / (1 + (-v / m) ** 3) ** (1 / 3) : v; }   // weich begrenzt: auch Blau tastet nie ueber den eigenen Rand hinaus
    return B * (u - u / (o.zoom ** 5 + (o.zoom < 1 ? (u / .96) ** 5 : 0)) ** .2 * (1 - S) - o.edge * S) * (o.k ?? 1);
  }

  /* Abstandsfelder: liefern [Tiefe, nx, ny] (n = nach aussen) */
  function rectField(w, h, r, soft) {
    const rf = clamp(Math.max(r, soft), 0, Math.min(w, h) / 2);
    return (x, y) => {
      const px = x - w / 2, py = y - h / 2, ax = Math.abs(px), ay = Math.abs(py);
      const qx = ax - w / 2 + r, qy = ay - h / 2 + r;
      const s = r - Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) - Math.min(Math.max(qx, qy), 0);
      let nx = Math.max(ax - w / 2 + rf, 0), ny = Math.max(ay - h / 2 + rf, 0);
      if (!nx && !ny) w - 2 * ax < h - 2 * ay ? nx = 1 : ny = 1;
      const l = Math.hypot(nx, ny);
      return [s, Math.sign(px) * nx / l, Math.sign(py) * ny / l];
    };
  }
  function blobField(shapes, k) {
    const one = shapes.map(([x, y, w, h, r]) => (X, Y) => {
      const qx = Math.abs(X - x - w / 2) - w / 2 + r, qy = Math.abs(Y - y - h / 2) - h / 2 + r;
      return Math.hypot(Math.max(qx, 0), Math.max(qy, 0)) + Math.min(Math.max(qx, qy), 0) - r;
    });
    const d = (X, Y) => one.reduce((m, f) => {
      const v = f(X, Y); if (m === null) return v;
      const e = Math.max(k - Math.abs(m - v), 0) / k; return Math.min(m, v) - e * e * e * k / 6;
    }, null);
    return (X, Y) => {
      const gx = d(X + .5, Y) - d(X - .5, Y), gy = d(X, Y + .5) - d(X, Y - .5), l = Math.hypot(gx, gy) || 1;
      return [-d(X, Y), gx / l, gy / l];
    };
  }

  const canvas = (w, h, paint) => {
    const c = document.createElement('canvas'); c.width = w; c.height = h;
    const x = c.getContext('2d'), img = x.createImageData(w, h);
    paint(img.data); x.putImageData(img, 0, 0); return c.toDataURL();
  };

  /* Der Browser verschiebt mit 8 Bit je Achse und ohne Zwischenwerte. Darum vier Karten in Geraeteaufloesung, jede um einen
     Bruchteil eines Pixels versetzt gerechnet (gedrehtes Raster): ihr Mittel ist echte 4-fach-Kantenglaettung ohne Weichzeichner. */
  const TAPS = [[-.125, -.375], [.375, -.125], [.125, .375], [-.375, .125]];
  function makeMap(w, h, H, field, o, inset) {
    const dpr = clamp(devicePixelRatio, 1, 3), q = Math.min(dpr, Math.sqrt(420000 / (w * h))), W = Math.ceil(w * q), G = Math.ceil(h * q);
    const lut = new Float32Array(Math.ceil(H) * 8 + 9).map((_, i) => lens(i / 8, o, o.bevel || H)), flank = o.side ? lut.map((_, i) => lens(i / 8, { ...o, ...o.side }, o.bevel || H)) : lut;
    const max = [...lut, ...flank].reduce((m, v) => Math.max(m, Math.abs(v)), 1) + 1, scale = 2 * max, unit = 255 / scale;
    const urls = TAPS.map(([tx, ty]) => canvas(W, G, D => {
      const P = new Uint32Array(D.buffer), calm = 0xff008080;
      tx /= dpr; ty /= dpr;
      for (let j = 0, i = 0; j < G; j++) for (let k = 0; k < W; k++, i++) {
        const X = (k + .5) * w / W, Y = (j + .5) * h / G;
        if (X > inset && X < w - inset && Y > inset && Y < h - inset) { P[i] = calm; continue; }
        const [s, nx, ny] = field(X + tx, Y + ty), c = clamp(s, 0, H);
        if (s >= o.bevel) { P[i] = calm; continue; }   // Mitte unberuehrt = gestochen scharf
        const f = c * 8, n = f | 0;
        const at = L => L[n] + (L[n + 1] - L[n]) * (f - n), a = at(lut), d = Math.min(o.side ? a + (at(flank) - a) * nx * nx : a, max - 1);
        P[i] = (0xff000000 | Math.round(255 * clamp(1.6 - 4 * s / (o.bevel || H), 0, 1)) << 16 | Math.round(127.5 + (ty - ny * d) * unit) << 8 | Math.round(127.5 + (tx - nx * d) * unit)) >>> 0;
      }
    }));
    return { urls, scale };
  }
  const mapFor = (key, w, h, H, field, o, inset) => {
    if (key) key += '|' + devicePixelRatio;
    let m = cache.get(key);
    if (!m) { m = makeMap(w, h, H, field(), o, inset); if (key) { cache.set(key, m); if (cache.size > 48) cache.delete(cache.keys().next().value); } }
    m.ready ||= Promise.all(m.urls.map(u => { const p = new Image(); p.src = u; return p.decode().catch(() => {}); }));
    return m;
  };

  const el = (n, a, p) => { const e = document.createElementNS(NS, n); for (const k in a) e.setAttribute(k, a[k]); p.append(e); return e; };
  /* steps = [{ map, power(m) }]: mehrere Brechungen nacheinander, jede mit eigener Staerke (Menue: Knopfkante geht, Menuekante kommt).
     Bereich in Prozent: Karten dehnen sich mit dem Koerper. f.lgPower(x) stellt die Staerke ohne neue Karte. */
  function makeFilter(steps, disp = 0, hue, ground) {
    if (!defs) {
      const svg = el('svg', { width: 0, height: 0, 'aria-hidden': 'true', style: 'position:absolute;pointer-events:none' }, document.body);
      defs = el('defs', {}, svg);
    }
    const f = el('filter', { id: 'lg' + ++uid, x: 0, y: 0, width: '100%', height: '100%', 'color-interpolation-filters': 'sRGB' }, defs), set = [];
    const wide = disp > .4, N = wide && refracts ? 6 : 4, taps = [...Array(N).keys()];       // kraeftiger Farbsaum: in Chromium sechs Proben, damit er verlaeuft; WebKit rechnet auf dem Prozessor, dort vier
    taps.forEach(t => {
      let from = 'SourceGraphic';
      steps.forEach(({ map, power }, i) => {
        el('feImage', { href: map.urls[t % 4], preserveAspectRatio: 'none', result: 'm' }, f);
        const d = el('feDisplacementMap', { in: from, in2: 'm', xChannelSelector: 'R', yChannelSelector: 'G', result: from = 't' + t + i }, f);
        set.push(x => d.setAttribute('scale', map.scale * (power ? power(x) : x) * (1 + (t / (N - 1) - .5) * disp)));
      });
      if (ground && !t) el('feFlood', { 'flood-color': ground, result: 'g' }, f);
      const m = el('feMerge', { result: 's' + t }, f); el('feMergeNode', { in: ground ? 'g' : 'SourceGraphic' }, m); el('feMergeNode', { in: from }, m);   // daneben getastet: ungebrochener Grund statt Loch
    });
    const mean = (a, b, r) => el('feComposite', { in: a, in2: b, operator: 'arithmetic', k1: 0, k2: .5, k3: .5, k4: 0, result: r }, f);
    if (N === 6) {
      const third = (a, b, c, r) => { mean(a, b, r + 1); el('feComposite', { in: r + 1, in2: c, operator: 'arithmetic', k1: 0, k2: .667, k3: .333, k4: 0, result: r }, f); };
      third('s0', 's1', 's2', 'a'); third('s3', 's4', 's5', 'b'); mean('s2', 's3', 'o');
    } else { mean('s0', 's1', 'a'); mean('s2', 's3', 'b'); disp ? mean('s1', 's2', 'o') : mean('a', 'b', 'o'); }
    if (disp) {                                                   // Farbsaum: Rot aus den schwaecheren, Blau aus den staerkeren Taps
      [['a', '1 0 0 0 0 0 0 0 0 0 0 0 0 0 0'], ['o', '0 0 0 0 0 0 1 0 0 0 0 0 0 0 0'], ['b', '0 0 0 0 0 0 0 0 0 0 0 0 1 0 0']]
        .forEach(([r, m], i) => el('feColorMatrix', { in: r, values: m + ' 0 0 0 1 0', result: 'c' + i }, f));
      el('feBlend', { in: 'c0', in2: 'c1', mode: 'screen', result: 'd' }, f); el('feBlend', { in: 'd', in2: 'c2', mode: 'screen', result: 'o' }, f);
    }
    if (wide) {                                                   // der Farbsaum am Rand wird um einen halben Pixel geglaettet, die Mitte bleibt scharf (Gewicht: Blaukanal der Karte)
      el('feGaussianBlur', { in: 'o', stdDeviation: .55, result: 'q' }, f); el('feColorMatrix', { in: 'm', values: '0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 1 0 0', result: 'w' }, f);
      el('feComposite', { in: 'q', in2: 'w', operator: 'in', result: 'q' }, f); const m = el('feMerge', { result: 'o' }, f); ['o', 'q'].forEach(i => el('feMergeNode', { in: i }, m));
    }
    if (ground) {                                                 // eigener Inhalt auf durchsichtigem Grund: Farbsaum gegen einen angenommenen Grund rechnen, dann auf die Zeichen beschneiden
      const u = el('feMerge', { result: 'u' }, f); taps.forEach(t => el('feMergeNode', { in: 't' + t + (steps.length - 1) }, u)); el('feComposite', { in: 'o', in2: 'u', operator: 'in' }, f);
    }
    if (hue) {                                                    // Farbglas: Grund mal Farbe, die Tiefen auf 55 % angehoben
      const t = el('feComponentTransfer', {}, f); ['R', 'G', 'B'].forEach((c, i) => el('feFunc' + c, { type: 'linear', slope: .45 * hue[i], intercept: .55 * hue[i] }, t));
    }
    f.lgPower = x => set.forEach(s => s(x)); f.lgPower(1);
    return f;
  }

  /* Maske und Rand fuer verschmolzene Formen */
  function blobImages(w, h, field) {
    const z = devicePixelRatio > 1 ? 2 : 1, P = 32;
    const mask = canvas(w * z, h * z, D => {
      for (let i = 0; i < D.length; i += 4) { const p = i / 4, s = field((p % (w * z) + .5) / z, ((p / (w * z) | 0) + .5) / z)[0]; D[i + 3] = 255 * clamp(s * z + .5, 0, 1); }
    });
    const W = Math.round((w + 2 * P) * z), G = Math.round((h + 2 * P) * z);
    const rim = canvas(W, G, D => {
      for (let j = 0, i = 0; j < G; j++) for (let k = 0; k < W; k++, i += 4) {
        const x = (k + .5) / z - P, y = (j + .5) / z - P, [s, nx, ny] = field(x, y);
        if (s > -.5) {
          const L = Math.abs(nx * .6 + ny * .8), core = clamp(1.2 - Math.abs(s - .5), 0, 1), glow = Math.exp(-Math.max(s, 0) / 4);
          D[i] = D[i + 1] = D[i + 2] = 255; D[i + 3] = 255 * clamp((.12 + .7 * L * L * L) * core + .14 * glow * L, 0, 1) * clamp(s * z + .5, 0, 1);
        } else D[i + 3] = 255 * .16 * Math.exp(Math.min(field(x, y - 8)[0], 0) / 9);
      }
    });
    return { mask, rim };
  }

  /* Farbe von --lg-tint als [r, g, b] von 0 bis 1, egal wie sie geschrieben ist */
  const ink = color => { const x = document.createElement('canvas').getContext('2d', { willReadFrequently: true }); x.fillStyle = color; x.fillRect(0, 0, 1, 1); return [...x.getImageData(0, 0, 1, 1).data].slice(0, 3).map(v => v / 255); };
  function hueOf(node) { const s = add(node, ''); s.style.cssText = 'position:absolute;background:var(--lg-tint)'; const c = getComputedStyle(s).backgroundColor; s.remove(); return c; }
  /* --lg-strength: Staerke der Brechung. Unter 1 wird der Versatz kleiner, darueber Woelbung und Umkehr kraeftiger */
  const strength = node => { const v = parseFloat(getComputedStyle(node).getPropertyValue('--lg-strength')); return clamp(isNaN(v) ? 1 : v, 0, 2); };
  const forced = (o, k) => k === 1 ? o : k < 1 ? { ...o, k, disp: o.disp * k } : { ...o, disp: o.disp * k, zoom: o.zoom / (1 + .3 * (k - 1)), fold: Math.min(.7, o.fold * (.5 + .5 * k)), ...(o.swell && { swell: Math.min(.18, o.swell * k) }) };
  /* Kann der Browser eigenen Inhalt mit filter: url() brechen? Chromium ja. WebKit beweist es an einem Probebild: ein Quadrat muss versetzt im Canvas landen */
  let warps = refracts;
  function prove() {
    if (warps || window.chrome || !/AppleWebKit/.test(navigator.userAgent) || root.dataset.lgWarps === 'off' || !CSS.supports('contain', 'strict')) return;
    const map = canvas(8, 8, D => { for (let i = 0; i < D.length; i += 4) { D[i] = 255; D[i + 1] = 128; D[i + 2] = 0; D[i + 3] = 255; } }), p = new Image();
    p.onload = async () => {
      const c = document.createElement('canvas'); c.width = 40; c.height = 20; const x = c.getContext('2d', { willReadFrequently: true });
      for (let n = 0; n < 6 && !warps; n++) {                       // das innere Bild kommt in WebKit manchmal erst einen Moment spaeter
        x.clearRect(0, 0, 40, 20); x.drawImage(p, 0, 0); let d; try { d = x.getImageData(0, 10, 40, 1).data; } catch { return; }
        warps = d[4 * 15 + 3] > 200 && d[4 * 25 + 3] < 50; if (!warps) await new Promise(r => setTimeout(r, 60));
      }
      if (warps) { all.forEach(n => state.get(n)?.echo && draw(n)); for (const z of document.querySelectorAll('[data-lg-mirror]')) if (document.querySelector('.lg-tabs:not(.lg-seg)')) { await new Promise(r => setTimeout(r, 120)); plateOf(z); } }
    };
    p.src = 'data:image/svg+xml,' + encodeURIComponent(`<svg xmlns="${NS}" width="40" height="20"><filter id="a" x="0" y="0" width="40" height="20" filterUnits="userSpaceOnUse" color-interpolation-filters="sRGB"><feImage href="${map}" preserveAspectRatio="none" result="m"/><feDisplacementMap in="SourceGraphic" in2="m" scale="20" xChannelSelector="R" yChannelSelector="G"/></filter><g filter="url(#a)"><path d="M20 0h10v20H20z"/></g></svg>`);
  }
  /* Das Glas ueber eigenem Inhalt (Zeichen der Leiste, Spur des Reglers) traegt eine Kopie davon in sich, gebrochen und mit Farbsaum. Das Original ist unter der
     Linse ausgeschnitten. So bricht die Linse auch dort, wo backdrop-filter kein url() kann. */
  function echoIn(knob) {
    const box = add(knob, 'lg-echo'), lens = add(box, ''); knob.inert = true;
    const st = state.get(knob) || {}; st.echo = lens; state.set(knob, st); return lens;
  }
  const hole = (x, y, w, h) => { const r = Math.min(w, h) / 2, a = `a${r} ${r} 0 0 1 `; return `path(evenodd,"M-99 -99H4999V999H-99ZM${x + r} ${y}h${w - 2 * r}${a}0 ${h}h${2 * r - w}${a}0 ${-h}z")`; };
  /* ---- Abbild: WebKit kann url() nur im gewoehnlichen filter. Darum traegt Glas, das ganz ueber einem [data-lg-mirror] liegt und mit ihm scrollt, eine
     Kopie dieses Grunds in sich (Shadow DOM: unsichtbar fuer Seite, Suche und Screenreader), deckungsgleich gelegt und durch dieselbe Karte gebrochen.
     Faerbung und Unschaerfe macht weiter der backdrop-filter darueber. ---- */
  const plates = new Map();   // Grund -> fertige Kopie
  const SOLID = '.lg, input, select, textarea, video, canvas, iframe, object', MAXNODES = 400, MAXAREA = 100000;
  /* Scheibe, auf die ein Abbild beschnitten wird: ohne contain rechnet WebKit alles Ueberstehende zum Filterbereich und die Karte sitzt daneben */
  const pane = n => { const p = own('div', 'position:absolute;inset:0;overflow:hidden;contain:strict'); p.append(n); return p; };
  const own = (tag, css) => { const e = document.createElement(tag); e.style.cssText = css; return e; };
  function bake(src, parts) {                                      // parts: nur diese Kinder (Zeichen einer Leiste), in der Farbe der Umgebung
    const host = own('div', `all:initial;position:absolute;left:0;top:0;width:${src.offsetWidth}px;height:0;overflow:hidden;visibility:hidden`), pairs = [];
    const twin = n => {
      if (n.nodeType === 3) return n.cloneNode(); if (n.nodeType !== 1 || n.matches('script, style, template')) return '';
      const cs = getComputedStyle(n); if (cs.display === 'none' || cs.position === 'fixed') return '';
      if (n.matches('use')) {                                      // <use> findet sein Symbol im Shadow DOM nicht: Symbol einsetzen
        const s = document.querySelector(n.getAttribute('href') || '#_'), v = document.createElementNS(NS, 'svg'); if (!s) return '';
        if (s.getAttribute('viewBox')) v.setAttribute('viewBox', s.getAttribute('viewBox')); v.append(...[...s.childNodes].map(k => k.cloneNode(true))); return v;
      }
      const solid = n.matches(SOLID), c = solid ? document.createElement('div') : n.cloneNode(false); c.removeAttribute('style'); pairs.push([c, cs, solid]);
      if (solid) return c;
      const extra = p => { const q = getComputedStyle(n, p), t = q.content; if (n.namespaceURI === NS || !t || /^(none|normal)$/.test(t) || q.display === 'none') return ''; const e = document.createElement('span'); if (/^"/.test(t)) e.textContent = t.slice(1, -1); pairs.push([e, q]); return e; };
      c.append(extra('::before'), ...[...n.childNodes].map(twin), extra('::after')); return c;
    };
    const copy = parts ? own('div', 'position:absolute;left:0;top:0') : twin(src); if (!copy) return null;
    if (parts) copy.append(...parts.map(twin));
    host.attachShadow({ mode: 'open' }).append(copy); document.body.append(host);
    /* nur was vom Browserstandard abweicht, wird festgehalten: von oben nach unten, damit Vererbtes schon stimmt */
    for (const [c, cs, solid] of pairs) {
      const mine = getComputedStyle(c); let css = '';
      for (const p of cs) if (!/^(anim|trans(ition|form-o)|persp|content|cursor|(min-|max-)?(inline|block)-size|.*-(inline|block))/.test(p)) { const v = cs.getPropertyValue(p); if (v !== mine.getPropertyValue(p)) css += p + ':' + v + ';'; }
      c.style.cssText = css + 'animation:none;transition:none;will-change:auto;-webkit-backdrop-filter:none;backdrop-filter:none;' + (/auto|scroll/.test(cs.overflow) ? 'overflow:hidden;' : '') + (solid ? 'visibility:hidden;' : '');   // nichts darf eine eigene Ebene bilden: WebKit liesse sonst den ganzen Filter weg
    }
    host.remove();
    if (parts) {
      let ink; for (const [c, cs] of pairs) {
        const i = [...copy.children].indexOf(c), n = parts[i], z = c.style; if (n) { ink = cs.color; z.cssText += `;position:absolute;margin:0;left:${n.offsetLeft}px;top:${n.offsetTop}px;width:${n.offsetWidth}px;height:${n.offsetHeight}px;scale:none;clip-path:none`; }
        if (cs.color === ink) z.color = 'inherit'; for (const p of ['fill', 'stroke', 'webkitTextFillColor', 'webkitTextStrokeColor', 'textDecorationColor']) if (cs[p] === ink) z[p] = 'currentColor'; z.textShadow = z.filter = 'none';
      }
      return copy;
    }
    const base = [src]; while (base[0] && /^(transparent|rgba\(.*, 0\))$/.test(getComputedStyle(base[0]).backgroundColor)) base.unshift(base[0].parentElement);
    copy.style.cssText += `position:absolute;margin:0;right:auto;bottom:auto;box-sizing:border-box;width:${src.offsetWidth}px;height:${src.offsetHeight}px;background-color:${base[0] ? getComputedStyle(base[0]).backgroundColor : 'Canvas'}`;
    copy.lgSize = src.offsetWidth + 'x' + src.offsetHeight; return copy;
  }
  const renew = new Set(); let later = 0;
  const outdated = src => { renew.add(src); later ||= requestAnimationFrame(() => {
    later = 0; for (const s of renew) plates.set(s, null); const was = new Set(renew); renew.clear(); all.forEach(n => { const st = state.get(n); if (st && (!st.src || was.has(st.src))) draw(n); });
  }); };
  const srcSize = !refracts && new ResizeObserver(es => es.forEach(({ target: t }) => { const p = plates.get(t); if (p && p.lgSize !== t.offsetWidth + 'x' + t.offsetHeight) outdated(t); }));
  const srcEdit = !refracts && new MutationObserver(es => { for (const e of es) { const t = e.target.nodeType === 1 ? e.target : e.target.parentElement; if (t && !t.closest('.lg, .lg-slider, .lg-switch')) outdated(t.closest('[data-lg-mirror]')); } });
  let awake = false;   // erst nach dem Laden und je Bild ein Glas: der Seitenaufbau wartet nie darauf
  const wake = async () => { awake = true; for (const n of [...all]) if (n.closest('[data-lg-mirror]')) { draw(n); await new Promise(r => setTimeout(r, 16)); }
    if (document.querySelector('[data-lg-menu]')) for (const z of document.querySelectorAll('[data-lg-mirror]')) if (z.offsetHeight) { await new Promise(r => setTimeout(r, 120)); plateOf(z); } };   // fuer Menues bereitlegen, sonst stockt das erste Oeffnen
  if (mirrors) document.readyState === 'complete' ? setTimeout(wake) : addEventListener('load', () => setTimeout(wake));
  const rebake = () => plates.forEach((_, src) => outdated(src));
  if (!refracts) { document.fonts?.addEventListener('loadingdone', rebake); night.addEventListener('change', rebake); }
  function plateOf(src) {
    if (!plates.has(src)) { srcSize.observe(src); srcEdit.observe(src, { subtree: true, childList: true, characterData: true, attributeFilter: ['class', 'style', 'src', 'hidden'] }); }
    if (!plates.get(src)) plates.set(src, src.querySelectorAll('*').length > MAXNODES ? 0 : bake(src));
    return plates.get(src);
  }
  /* Safari 26 malt ein schwarzes Kaestchen, wenn ein Filter ganz ausserhalb des Bilds liegt (WebKit-Fehler 314999): dort haengt er darum nie */
  const glimpse = mirrors && new IntersectionObserver(es => es.forEach(e => { const st = state.get(e.target); if (st) { st.seen = e.isIntersecting; dress(st); } }));
  const dress = st => { if (st.lens && st.mirror) st.lens.style.filter = st.seen && st.url ? st.url : ''; };
  function reflect(node, w, h, st) {
    const drop = () => { if (st.mirror) { st.mirror.remove(); glimpse.unobserve(node); } st.mirror = st.src = st.copy = null; return false; };
    if (!mirrors || !awake || calm.matches || bold.matches || w * h > MAXAREA || node.matches('.lg-knob, .lg-seg, [data-lg-blob]') || node.parentElement.closest('.lg')) return drop();
    const menu = node.matches('.lg-menu');
    if (menu && (open?.menu !== node || !open.full || open.host.closest('dialog') || node.style.position === 'fixed' && scrollY > 4)) return drop();   // ueber einem Dialog oder einer aufgeloesten Scrollkante stimmte das Abbild nicht
    const b = node.getBoundingClientRect(), x = b.x + b.width / 2 - w / 2, y = b.y + b.height / 2 - h / 2;      // Mitte: stimmt auch, waehrend der Knopf gedrueckt waechst
    const src = menu ? [...document.querySelectorAll('[data-lg-mirror]')].find(z => { const r = z.getBoundingClientRect(); return r.width && y >= r.y - .5 && y + h <= r.bottom + .5; }) : node.closest('[data-lg-mirror]'), a = src?.getBoundingClientRect();
    if (!a || x < a.x - .5 || y < a.y - .5 || x + w > a.right + .5 || y + h > a.bottom + .5) return drop();
    if (!menu) for (let n = node; n !== src; n = n.parentElement) if (/fixed|sticky/.test(getComputedStyle(n).position)) return drop();   // liefe beim Scrollen dem Grund hinterher
    const plate = plateOf(src); if (!plate) return drop();
    if (!st.mirror) { st.url = ''; st.mirror = add(node, 'lg-mirror'); glimpse.observe(node); st.mirror.inert = true; st.lens = add(st.mirror, ''); st.lens.style.cssText = 'position:absolute;inset:0'; st.lens.attachShadow({ mode: 'open' }); }   // aussen Form, innen Filter: erst brechen, dann beschneiden
    if (st.plate !== plate || !st.copy) { st.plate = plate; st.copy = plate.cloneNode(true); st.lens.shadowRoot.replaceChildren(pane(st.copy)); }
    st.src = src; st.copy.style.left = x - a.x === 0 ? '0' : a.x - x + 'px'; st.copy.style.top = a.y - y + 'px';
    return true;
  }

  /* Tiefe in der Linse, in der eine Kante erscheint, die in Wahrheit `at` px unter ihrem Rand liegt */
  const seen = (at, o, B) => { let s = B; while (s > 0 && s + lens(s, o, B) > at) s -= .25; return s; };

  function draw(node) {
    if (!node.isConnected) { if (!node.matches('.lg-menu')) all.delete(node); state.get(node)?.f?.remove(); return; }
    const w = node.offsetWidth, h = node.offsetHeight; if (!w || !h) return;
    const H = Math.min(w, h) / 2, blob = node.dataset.lgBlob, kind = node.dataset.lgKind || node.dataset.lg || 'regular';
    node.dataset.lgSize = H < 40 ? 's' : H < 90 ? 'm' : 'l';
    const rad = getComputedStyle(node).borderTopLeftRadius;
    const r = Math.min(H, rad.endsWith('%') ? parseFloat(rad) / 100 * w : parseFloat(rad) || 0);
    const form = [w, h, r, kind, blob, node.dataset.lgK, node.dataset.lgOptics].join('|'), hue = kind === 'tint' ? hueOf(node) : '', k = strength(node);
    const st = state.get(node) || {}, copied = reflect(node, w, h, st), key = form + hue + '|' + k + copied + (st.echo ? warps + bold.matches + node.dataset.tone : ''); if (st.key === key && st.dpr === devicePixelRatio) return;
    st.key = key; st.dpr = devicePixelRatio; state.set(node, st);
    let field, size = H;
    const pre = optics[kind] || optics.regular;
    if (blob) {
      const list = JSON.parse(blob); size = Math.max(...list.map(s => Math.min(s[2], s[3]) / 2));
      field = blobField(list, +node.dataset.lgK || 40);
      const im = blobImages(w, h, field);
      node.style.setProperty('--lg-mask', `url(${im.mask})`); node.style.setProperty('--lg-rimimg', `url(${im.rim})`);
    }
    const echo = st.echo && warps && !calm.matches && !bold.matches; if (st.echo) node.toggleAttribute('data-lg-echo', echo);
    if (!(refracts || copied || echo) || calm.matches) {
      node.style.removeProperty('--lg-ref'); delete node.dataset.lgHue; return;
    }
    const o = forced({ ...pre(size), ...JSON.parse(node.dataset.lgOptics || '{}') }, k);
    const map = st.map = mapFor(blob ? null : form + '|' + k, w, h, size, () => field || rectField(w, h, r, o.bevel ? o.bevel * 1.6 : r), o, blob || !o.bevel ? 1e9 : o.bevel + .3 * r);
    if (kind === 'bar') node.style.setProperty('--lg-band', seen(-node.offsetTop, o, size).toFixed(2) + 'px');
    const fringe = o.disp * clamp(devicePixelRatio - .6, 0, 1);   // Farbsaum bleibt schmaler als ein Pixel
    if (echo) {
      const old = st.ef, f = st.ef = makeFilter([{ map }], o.disp * clamp(devicePixelRatio - 1, 0, 1), null, node.dataset.tone === 'dark' ? '#5b5f69' : '#f1f1f4');
      map.ready.then(() => { if (st.ef === f) st.echo.style.filter = `url(#${f.id})`; setTimeout(() => old?.remove(), 80); });
    }
    if (refracts || copied) wear(node, st, makeFilter([{ map }], fringe, hue && !copied && ink(hue)), map.ready);
  }
  /* Filter anlegen, sobald seine Karten dekodiert sind; der alte bleibt bis dahin */
  function wear(node, st, f, ready) {
    const old = st.f, turn = st.turn = (st.turn || 0) + 1;
    st.f = f; if (st.power !== undefined) f.lgPower(st.power);
    return ready.then(() => new Promise(done => requestAnimationFrame(() => {
      if (turn === st.turn) { if (st.mirror) { st.url = `url(#${f.id})`; dress(st); } else if (refracts) node.style.setProperty('--lg-ref', `url(#${f.id})`); node.toggleAttribute('data-lg-hue', node.dataset.lg === 'tint' && !st.mirror); }
      setTimeout(() => old?.remove(), 80); done();
    })));
  }
  const power = (node, x) => { const st = state.get(node) || {}; state.set(node, st); st.power = x; st.f?.lgPower(x); };

  /* Hell/Dunkel: kleine Elemente richten sich nach [data-lg-bg="dark|light [busy|plain]"] darunter */
  function tone(anew) {
    const zones = [...document.querySelectorAll('[data-lg-bg]')].map(z => [z, z.getBoundingClientRect()]);
    for (const n of all) {
      if (n.matches('.lg-menu') && !anew && n.dataset.tone) continue;   // Menue behaelt den Ton, mit dem es aufging
      const want = n.dataset.lgTone; let t = want, over = '';
      if (want !== 'light' && want !== 'dark') {
        const b = n.getBoundingClientRect(), x = b.x + b.width / 2, y = b.y + b.height / 2;
        const holder = n.parentElement.closest('.lg');
        const under = !holder && zones.findLast(([, r]) => x >= r.left && x < r.right && y >= r.top && y < r.bottom);
        const bg = under ? under[0].dataset.lgBg : '';
        t = holder ? holder.dataset.tone : /dark|light/.exec(bg)?.[0] || (night.matches ? 'dark' : 'light');
        if (n.dataset.lgSize === 'l' && n.dataset.tone && !anew) t = n.dataset.tone;   // grosse Flaechen kippen nur mit dem Systemthema
        over = bg.replace(/dark|light/, '').trim();
      }
      if (n.dataset.tone !== t) { n.dataset.tone = t; if (state.get(n)?.echo) draw(n); }
      if (over) n.dataset.lgOver = over; else delete n.dataset.lgOver;
    }
  }
  let queued = 0;
  const soon = () => { queued ||= requestAnimationFrame(() => { queued = 0; tone(); }); };

  const ro = new ResizeObserver(es => { for (const e of es) draw(e.target); soon(); });
  const add = (parent, cls, kind) => { const s = document.createElement('span'); s.className = cls; if (kind) s.dataset.lg = kind; s.setAttribute('aria-hidden', 'true'); parent.append(s); return s; };
  /* Daumen und Linse sind EIN Koerper: --lg-live 0 = fester Daumen, 1 = klare Linse. Groesse, Fuellung, Rand, Schatten und Brechung haengen alle daran */
  const melt = (knob, more) => spring(300, 25, x => {
    knob.style.setProperty('--lg-live', x.toFixed(4)); power(knob, clamp(x, 0, 1)); knob.toggleAttribute('data-live', x > .02); more?.(x);
  });

  function tabs(nav) {
    const items = [...nav.querySelectorAll(':scope > button')], knob = add(nav, 'lg lg-knob', 'lens');
    let on = Math.max(0, items.findIndex(b => b.ariaCurrent === 'true')), drag = null;
    const at = i => items[i].offsetLeft + items[i].offsetWidth / 2;
    const near = x => items.reduce((m, _, i) => Math.abs(at(i) - x) < Math.abs(at(m) - x) ? i : m, 0);
    const glass = echoIn(knob); glass.attachShadow({ mode: 'open' }); knob.dataset.lgKind = 'bar';
    let stale = true, held = false, copy, dx = 0, dy = 0;
    const fresh = () => {
      if (!stale || !nav.offsetWidth) return; stale = held = false; copy = bake(nav, items);
      glass.shadowRoot.replaceChildren(pane(copy));
    };
    /* Ohne url() im backdrop-filter: auch der Seitengrund rings um die Leiste kommt als Kopie mit in die Linse (Flaechen mit data-lg-mirror), damit er oben und unten
       als gestauchtes Band hineinlaeuft. In der Leiste selbst bleibt der echte, weichgezeichnete Grund stehen */
    let ring = [];
    const around = () => {
      const w = nav.offsetWidth, h = nav.offsetHeight, P = 16, b = nav.getBoundingClientRect();
      if (!held) {
        held = true; copy.querySelector('[data-ring]')?.remove(); ring = [];
        const box = own('div', `position:absolute;left:${-P}px;top:${-P}px;width:${w + 2 * P}px;height:${h + 2 * P}px;overflow:hidden;clip-path:${hole(P, P, w, h)}`), seam = own('div', `position:absolute;inset:${P - 1}px;border-radius:999px;border:1px solid var(--lg-seam)`); box.dataset.ring = '';
        for (const src of document.querySelectorAll('[data-lg-mirror]')) {
          const a = src.getBoundingClientRect(); if (a.bottom < b.top - P || a.top > b.bottom + P) continue;
          const plate = plateOf(src)?.cloneNode(true); if (plate) { ring.push([src, plate]); box.append(plate); }
        }
        box.append(seam); copy.prepend(box);
      }
      for (const [src, plate] of ring) { const a = src.getBoundingClientRect(); plate.style.left = a.x - b.x + P + 'px'; plate.style.top = a.y - b.y + P + 'px'; }
    };
    if (!refracts) addEventListener('scroll', () => { if (held) around(); }, { passive: true });
    const place = () => {
      const w = items[on].offsetWidth, k = clamp(Math.abs(pos.v) / 9000, 0, .12), W = w + 2 * dx, G = nav.offsetHeight - 2 * top, X = pos.x - W / 2, sx = k > .002 ? 1 + k : 1;
      knob.style.width = W + 'px'; knob.style.transform = `translateX(${X}px)` + (sx > 1 ? ` scale(${sx},${1 / sx})` : '');
      const live = lens.x > .02, cut = live && knob.hasAttribute('data-lg-echo');
      if (!live) held = false;
      if (cut) { fresh(); if (!refracts && !held) around(); copy.style.transformOrigin = `${pos.x}px ${nav.offsetHeight / 2}px`; copy.style.transform = `translate(${-X}px,${-top}px) scale(${1 / sx},${sx})`; }
      const a = (1 - lens.x) * dx, b = (1 - lens.x) * dy, Q = (W - 2 * a) * sx, R = (G - 2 * b) / sx, L = pos.x - Q / 2, T = nav.offsetHeight / 2 - R / 2;
      nav.toggleAttribute('data-lg-echo', cut); if (cut) nav.style.setProperty('--lg-cut', hole(L, T, Q, R));
      items.forEach((b, i) => { b.style.clipPath = cut ? hole(L - b.offsetLeft, T - b.offsetTop, Q, R) : ''; b.toggleAttribute('data-near', i === near(pos.x)); });
    };
    let top = 0;
    const measure = () => { top = knob.offsetTop; dx = dy = parseFloat(getComputedStyle(nav).paddingTop) - top; };   // ringsum gleich viel: die Linse bleibt konzentrisch zur Leiste
    const pos = spring(300, 26, () => { if (!drag && Math.abs(pos.to - pos.x) < 5) lens.go(0); place(); }, 0, .2);
    const lens = melt(knob, () => place());
    const choose = i => {
      if (i !== on) { on = i; items.forEach((b, j) => b.ariaCurrent = String(j === i)); nav.dispatchEvent(new CustomEvent('lg-change', { detail: i, bubbles: true })); }
    };
    const go = i => { choose(i); if (Math.abs(at(i) - pos.x) > 5) lens.go(1); pos.go(at(i)); };
    items.forEach((b, i) => { b.ariaCurrent = String(i === on); b.addEventListener('click', e => { if (e.detail === 0) go(i); }); });
    const local = e => clamp(e.clientX - nav.getBoundingClientRect().left, at(0), at(items.length - 1));
    nav.addEventListener('pointerdown', e => { if (e.button) return; nav.setPointerCapture(e.pointerId); drag = true; lens.go(1); pos.go(local(e)); });
    nav.addEventListener('pointermove', e => { if (drag) { pos.go(local(e)); choose(near(pos.to)); } });
    const end = () => { if (!drag) return; drag = null; go(near(pos.to)); };
    nav.addEventListener('pointerup', end); nav.addEventListener('pointercancel', end);
    new ResizeObserver(() => { measure(); stale = true; setTimeout(fresh, 60); if (!drag) { pos.x = pos.to = at(on); pos.v = 0; place(); } }).observe(nav);
    new MutationObserver(es => { if (es.some(e => !knob.contains(e.target) && e.target !== nav)) { stale = true; if (!lens.x) setTimeout(fresh, 60); } }).observe(nav, { subtree: true, childList: true, characterData: true, attributeFilter: ['class', 'href', 'hidden'] });
    measure(); pos.x = pos.to = at(on); lens.show(0);
    nav.lgSelect = go;
  }
  function knobbed(box) {
    const inp = box.querySelector('input'), range = inp.type === 'range'; const track = add(box, 'lg-track'), knob = add(box, 'lg lg-knob', 'lens'), lens = melt(knob, () => { if (!refracts) follow(); });
    const bed = refracts ? null : own('div', ''); if (bed) { bed.className = 'lg-bed'; add(bed, 'lg-track'); echoIn(knob).append(pane(bed)); }
    let run = 0;
    /* Ohne url() im backdrop-filter: die Spur laeuft als Kopie durch die Linse, das Original ist darunter ausgeschnitten */
    const follow = () => { run ||= requestAnimationFrame(() => {
      run = 0; const live = knob.hasAttribute('data-live') && knob.hasAttribute('data-lg-echo'); if (!live) { track.style.clipPath = ''; return; }
      const c = getComputedStyle(knob), x = parseFloat(c.left), a = (1 - lens.x) * 10, b = (1 - lens.x) * 7;
      bed.style.cssText = `left:${-x}px;top:${-knob.offsetTop}px;width:${box.offsetWidth}px;height:${box.offsetHeight}px`;
      track.style.clipPath = hole(x + a - track.offsetLeft, knob.offsetTop + b - track.offsetTop, knob.offsetWidth - 2 * a, knob.offsetHeight - 2 * b); follow();
    }); };
    lens.show(0);
    if (range) {
      knob.dataset.lgOptics = '{"zoom":1,"edge":0.68}';          // Spur laeuft gerade durch und weitet sich erst am Rand
      const val = () => (inp.value - (inp.min || 0)) / ((inp.max || 100) - (inp.min || 0));
      let seen = 0, x0 = 0;
      const p = spring(900, 60, x => box.style.setProperty('--p', x), val(), .001); p.show(p.x);
      const pull = spring(260, 22, s => knob.style.scale = s > .004 ? `${1 + s} ${1 - .75 * s}` : '');   // schnell gezogen: laenger und flacher
      const sync = () => {
        const v = val(), now = performance.now(), run = box.offsetWidth - 38, dx = Math.abs(v - x0) * run, dt = Math.max(now - seen, 8);
        if (dx > 24 && dt > 60) p.go(v); else { p.x = p.to = v; p.v = 0; moving.delete(p); p.show(v); }
        if (lens.to && dt < 60) { pull.go(clamp(dx / dt * .09, 0, .16)); clearTimeout(pull.t); pull.t = setTimeout(() => pull.go(0), 70); }
        x0 = v; seen = now;
      };
      x0 = val(); inp.addEventListener('input', sync); inp.addEventListener('change', sync); inp.form?.addEventListener('reset', () => setTimeout(sync));
    }
    let timer, held = false;
    inp.addEventListener('pointerdown', e => { if (e.button || inp.disabled) return; clearTimeout(timer); held = true; lens.go(1); });
    const off = () => { if (held) { held = false; timer = setTimeout(() => lens.go(0), range ? 0 : 200); } };
    addEventListener('pointerup', off); addEventListener('pointercancel', off);
    if (!range) slide(inp, knob);
  }
  /* Schalter: Daumen folgt dem Finger, die Spur faerbt sich sofort nach der Seite, auf der er gerade ist (data-side). Der Wert selbst wechselt erst beim Loslassen */
  function slide(inp, knob) {
    const box = inp.parentElement; let from = null, moved = false, x = 0, lo, hi;
    const measure = () => { const g = parseFloat(getComputedStyle(box).getPropertyValue('--lg-gap')), dx = parseFloat(getComputedStyle(knob).getPropertyValue('--lg-dx')); lo = g - dx; hi = box.offsetWidth - knob.offsetWidth + dx - g; };
    const side = () => x > (lo + hi) / 2;
    inp.addEventListener('pointerdown', e => { if (e.button) return; from = e.clientX; moved = false; measure(); inp.setPointerCapture(e.pointerId); });
    inp.addEventListener('pointermove', e => {
      if (from === null || !(moved ||= Math.abs(e.clientX - from) > 4)) return;
      x = clamp((inp.checked ? hi : lo) + e.clientX - from, lo, hi); knob.dataset.drag = ''; knob.style.left = x + 'px'; box.dataset.side = side() ? 'on' : 'off';
    });
    const drop = take => {
      if (from === null) return;
      from = null; delete knob.dataset.drag; knob.style.left = '';
      if (take && moved && side() !== inp.checked) {
        inp.checked = !inp.checked; for (const t of ['input', 'change']) inp.dispatchEvent(new Event(t, { bubbles: true }));
      }
      delete box.dataset.side;
    };
    inp.addEventListener('pointerup', () => drop(true)); inp.addEventListener('pointercancel', () => drop(false));
    inp.addEventListener('click', e => { if (moved && e.detail) e.preventDefault(); moved = false; });   // Ziehen ist kein zweiter Tipp
  }

  /* ---- Menue: der Glaskoerper des Ausloesers WIRD das Menue. <button data-lg-menu="id"> + <div class="lg lg-menu" id="id" role="menu"> ----
     Beim Oeffnen gibt der Ausloeser sein Glas ab; das Menue beginnt mit genau dessen Rechteck, Radius, Fuellung und Brechung und waechst,
     eine Ecke bleibt auf dem Ausloeser liegen. Schliessen laeuft denselben Weg zurueck. */
  const itemsOf = m => [...m.querySelectorAll('[role^=menuitem]:not([aria-disabled=true], :disabled)')].filter(b => !b.closest('.lg-ghost'));
  /* Koerper eines Bedienelements: es selbst, oder die kleine Glasgruppe, in der es liegt */
  const bodyOf = b => { const g = b.parentElement?.closest('.lg'); return !b.matches('.lg') && g && !g.matches('.lg-tabs, .lg-menu') && b.parentElement === g && g.offsetHeight < 80 ? g : b; };
  let open = null, eat = false;
  function placeMenu(o) {
    const { host, menu } = o, r = host.getBoundingClientRect(), k = host.offsetWidth / r.width, W = r.width * k, G = r.height * k;   // ohne Druck-Skalierung
    const x = r.x + (r.width - W) / 2, y = r.y + (r.height - G) / 2, vw = document.documentElement.clientWidth, vh = innerHeight, E = 8;
    menu.style.minWidth = W + 'px';
    const w = menu.offsetWidth, h = menu.offsetHeight;
    if (o.right === undefined) {                                // Ecke nach Platz: aus der rechten Haelfte nach links, unten kein Platz -> nach oben
      const toL = x + W - w >= E, toR = x + w <= vw - E; o.right = x + W / 2 > vw / 2 ? toL || !toR : !toR && toL;
      o.up = y + h > vh - E && (y + G - h >= E || y + G / 2 > vh / 2);
    }
    menu.style.left = menu.style.top = '0'; const z = menu.getBoundingClientRect();
    menu.style.left = (o.right ? x + W - w : x) - z.x + 'px'; menu.style.top = (o.up ? y + G - h : y) - z.y + 'px';
    const s = menu.style, dx = o.s ? 0 : (r.width - W) / 2, dy = o.s ? 0 : (r.height - G) / 2;   // beginnt gedrueckt: also mit dem gewachsenen Rechteck
    s.setProperty('--lg-t', (o.up ? h - G : 0) - dy + 'px'); s.setProperty('--lg-b', (o.up ? 0 : h - G) - dy + 'px');
    s.setProperty('--lg-l', (o.right ? w - W : 0) - dx + 'px'); s.setProperty('--lg-r', (o.right ? 0 : w - W) - dx + 'px');
  }
  async function openMenu(btn, menu) {
    if (open?.btn === btn) {
      if (!open.closing) return closeMenu();
      open.closing = false; delete menu.dataset.closing; btn.ariaExpanded = 'true'; Object.assign(open.s, { k: 230, c: 25, eps: .001, rest: null }).go(1);   // mitten im Schliessen: umkehren
      return itemsOf(menu)[0]?.focus({ preventScroll: true });
    }
    if (open) finish(open);
    const host = bodyOf(btn), o = open = { btn, menu, host };
    btn.dispatchEvent(new CustomEvent('lg-menu', { detail: menu, bubbles: true }));            // letzte Gelegenheit, den Inhalt zu fuellen
    let far = false; for (let n = host; n && n !== document.body; n = n.parentElement) far ||= /fixed|sticky/.test(getComputedStyle(n).position);
    menu.style.position = far || host.closest('dialog') ? 'fixed' : 'absolute';
    (btn.closest('dialog') || document.body).append(menu); menu.dataset.lgReady = ''; menu.querySelector('.lg-ghost')?.remove();
    menu.querySelectorAll(':scope > button:not([role])').forEach(b => b.setAttribute('role', 'menuitem'));
    itemsOf(menu).forEach(b => b.tabIndex = -1);
    const cs = getComputedStyle(host), glass = host.matches('.lg'), v = (n, d) => glass ? cs.getPropertyValue(n) || d : d;
    if (menu.dataset.lgTone || glass) menu.dataset.tone = menu.dataset.lgTone || host.dataset.tone; else delete menu.dataset.tone;
    placeMenu(o); all.has(menu) ? tone() : init(menu); draw(menu);
    const st = state.get(menu), mine = st?.map, his = glass && state.get(host)?.map;
    for (const [n, x] of [['--lg-fill0', 'lgHue' in host.dataset ? hueOf(host) : glass ? v('--lg-fill') : cs.backgroundColor], ['--lg-blur0', v('--lg-blur', '0px')], ['--lg-sat0', v('--lg-sat', 1)], ['--lg-bright0', v('--lg-bright', 1)],
      ['--lg-shade0', v('--lg-shade', 0)], ['--lg-rad0', Math.min(host.offsetHeight / 2, parseFloat(cs.borderTopLeftRadius) || 0) + 'px'], ['--lg-glass0', +glass]]) menu.style.setProperty(n, x);
    /* Zeichen des Ausloesers als Abbild obenauf: blenden aus, waehrend der Koerper waechst */
    const g = host.cloneNode(true); g.querySelector(':scope > .lg-mirror')?.remove(); g.classList.add('lg-ghost'); g.inert = true; g.setAttribute('aria-hidden', 'true');
    [g, ...g.querySelectorAll('*')].forEach(n => { n.removeAttribute('id'); n.removeAttribute('data-lg-menu'); n.removeAttribute('data-pressed'); n.removeAttribute('role'); });
    g.style.cssText += `;position:absolute;margin:0;width:${host.offsetWidth}px;height:${host.offsetHeight}px;inset:${o.up ? 'auto' : 0} ${o.right ? 0 : 'auto'} ${o.up ? 0 : 'auto'} ${o.right ? 'auto' : 0};color:${cs.color};font:${cs.font}`;
    menu.append(g);
    if (mine && st && refracts) {
      const steps = [{ map: mine, power: x => clamp(x, 0, 1) }]; if (his) steps.unshift({ map: his, power: x => clamp(1 - x, 0, 1) });
      st.power = 0; const f = makeFilter(steps); f.lgPower(0); await Promise.race([wear(menu, st, f, mine.ready), new Promise(r => setTimeout(r, 90))]);
    }
    if (open !== o) return;
    const show = x => {
      const s = menu.style, c = clamp(x, 0, 1); s.setProperty('--lg-m', x.toFixed(4)); s.setProperty('--lg-mix', (c * 100).toFixed(2) + '%');
      s.setProperty('--lg-in', clamp((x - .88) / .12, 0, 1).toFixed(3)); s.setProperty('--lg-out', clamp(1 - x / .3, 0, 1).toFixed(3)); if (refracts) power(menu, x); else if (mirrors && !o.full && x > .97) { o.full = true; draw(menu); }
    };
    o.s = spring(230, 25, show, 0, .001); show(0);
    menu.dataset.open = ''; host.dataset.lgGone = ''; btn.setAttribute('aria-haspopup', 'menu'); btn.ariaExpanded = 'true';
    itemsOf(menu)[0]?.focus({ preventScroll: true }); o.s.go(1);
  }
  function closeMenu(back = true) {
    const o = open; if (!o || o.closing) return;
    o.closing = true; o.btn.ariaExpanded = 'false';
    if (!o.s) return finish(o);
    if (back && o.menu.contains(document.activeElement)) o.btn.focus({ preventScroll: true });
    if (!o.host.isConnected) return finish(o);
    o.menu.dataset.closing = ''; o.s.k = 330; o.s.c = 35; o.s.eps = .004; o.s.rest = () => finish(o); o.s.go(0);
  }
  function finish(o) {
    moving.delete(o.s); delete o.host.dataset.lgGone; o.btn.ariaExpanded = 'false';
    delete o.menu.dataset.open; delete o.menu.dataset.closing; delete o.menu.dataset.lgReady; o.menu.style.left = o.menu.style.top = '0'; o.menu.querySelector('.lg-ghost')?.remove();
    if (open === o) open = null;
    const st = state.get(o.menu); if (st?.mirror) reflect(o.menu, 1, 1, st); if (st && !refracts) st.key = '';
  }
  const byTrigger = e => { const b = e.target.closest?.('[data-lg-menu]'), m = b && !b.closest('.lg-ghost') && document.getElementById(b.dataset.lgMenu); return m && [b, m]; };
  addEventListener('click', e => {
    if (eat) { eat = false; e.preventDefault(); e.stopPropagation(); return; }                  // Tipp daneben schliesst nur
    if (open && !open.closing && open.menu.contains(e.target)) { if (e.target.closest('[role^=menuitem]:not([aria-disabled=true])')) closeMenu(); return; }
    const t = byTrigger(e); if (t) openMenu(...t);
  }, true);
  addEventListener('pointerdown', e => { eat = false; if (open && !open.closing && !open.menu.contains(e.target)) { eat = true; closeMenu(); } }, true);
  addEventListener('mousedown', e => { if (eat) e.preventDefault(); }, true);                  // Fokus bleibt beim Ausloeser
  addEventListener('keydown', e => {
    eat = false;
    if (!open || open.closing) { const t = /^Arrow(Down|Up)$/.test(e.key) && byTrigger(e); if (t) { e.preventDefault(); openMenu(...t); } return; }
    const b = itemsOf(open.menu), i = b.indexOf(document.activeElement), to = { ArrowDown: i + 1, ArrowUp: i < 0 ? -1 : i - 1, Home: 0, End: -1 }[e.key];
    if (to !== undefined) b.at(to % b.length)?.focus(); else if (e.key === 'Escape' || e.key === 'Tab') closeMenu(); else return;
    e.preventDefault(); e.stopPropagation();
  }, true);
  const follow = () => { if (open?.s) { placeMenu(open); if (state.get(open.menu)?.mirror) draw(open.menu); } };
  addEventListener('scroll', follow, { passive: true, capture: true }); addEventListener('resize', follow);

  prove();
  function init(root = document) {
    const pick = s => [...(root.matches?.(s) ? [root] : []), ...root.querySelectorAll(s)];
    pick('.lg-tabs').forEach(n => n.lgSelect || tabs(n));
    pick('.lg-slider, .lg-switch').forEach(n => n.querySelector('.lg-knob') || knobbed(n));
    pick('[data-lg-menu]').forEach(n => { n.setAttribute('aria-haspopup', 'menu'); n.ariaExpanded ??= 'false'; });
    pick('.lg').forEach(n => { if (n.closest('.lg-ghost')) return; if (!all.has(n)) { all.add(n); ro.observe(n); }
      const shut = n.matches('.lg-menu:not([data-lg-ready])'); if (shut) n.dataset.lgReady = '';   // geschlossenes Menue: nur zum Vorbereiten kurz messen
      draw(n); if (shut) delete n.dataset.lgReady; });
    tone();
  }
  /* Druck: der Koerper waechst (kleine staerker als grosse), auch bei kurzem Tipp sichtbar */
  const press = e => {
    const b = e.target.closest?.('button, a, .lg-btn'); if (!b || b.disabled || e.button || b.closest('.lg-tabs, .lg-menu')) return;
    const n = bodyOf(b), r = n.getBoundingClientRect(), t = performance.now();
    n.style.setProperty('--lg-x', e.clientX - r.x + 'px'); n.style.setProperty('--lg-y', e.clientY - r.y + 'px');
    n.style.setProperty('--lg-grow', clamp(1 + 7 / Math.max(r.width, r.height), 1.04, 1.08).toFixed(3)); n.dataset.pressed = '';
    const up = () => { setTimeout(() => delete n.dataset.pressed, Math.max(0, 110 - performance.now() + t)); removeEventListener('pointerup', up); removeEventListener('pointercancel', up); };
    addEventListener('pointerup', up); addEventListener('pointercancel', up);
  };
  addEventListener('pointerdown', press); addEventListener('scroll', soon, { passive: true, capture: true }); addEventListener('resize', soon);
  night.addEventListener('change', () => { tone(true); all.forEach(draw); });
  const anew = () => all.forEach(n => { const s = state.get(n); if (s) s.key = ''; draw(n); });
  calm.addEventListener('change', anew); bold.addEventListener('change', anew);
  new MutationObserver(() => { const k = strength(document.documentElement); if (k !== was) { was = k; all.forEach(draw); } }).observe(document.documentElement, { attributes: true, attributeFilter: ['style', 'class'] });   // --lg-strength im Betrieb geaendert
  let was = strength(document.documentElement);
  const watch = () => matchMedia(`(resolution: ${devicePixelRatio}dppx)`).addEventListener('change', () => { cache.clear(); all.forEach(draw); watch(); }, { once: true }); watch();   // Zoom, anderer Bildschirm
  window.LiquidGlass = { init, refresh: n => { if (n) draw(n); else { rebake(); all.forEach(draw); } soon(); }, openMenu, closeMenu, get menuOpen() { return !!open && !open.closing; }, optics, refracts, mirrors, get warps() { return warps; } };
  document.documentElement.dataset.lgRefracts = refracts;
  document.readyState === 'loading' ? addEventListener('DOMContentLoaded', () => init()) : init();
})();
