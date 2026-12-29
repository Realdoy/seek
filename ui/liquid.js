// Liquid Glass by This-is-NOREAL (ui/liquid-glass/) on Seek's floating
// surfaces: the command bar, menus, the downloads card, the tab preview and
// the new tab's search field and shortcuts. While one of them is over a page,
// the page is a still picture in this same document (#cover-pic), so the glass
// really bends it. Nothing is loaded until the setting is on and a surface shows.
(function () {
  const root = document.documentElement;
  let on = false, loading = null, made = "", style = "balanced", bend = 80, airy = true;

  let styled = false;
  function styles() {
    if (styled) return;
    styled = true;
    for (const href of ["liquid-glass/liquid-glass.css", "liquid.css"]) {
      const l = document.createElement("link");
      l.rel = "stylesheet";
      l.href = href;
      document.head.append(l);
    }
  }
  function load() {
    loading ||= new Promise((ok, no) => {
      const s = document.createElement("script");
      s.src = "liquid-glass/liquid-glass.js";
      s.onload = () => { thinAll(); ok(); };
      s.onerror = no;
      document.head.append(s);
    });
    return loading;
  }
  const tone = () => (root.classList.contains("dark") ? "dark" : "light");

  // Working out how a pane bends takes a moment (up to 0.1 s for the command
  // bar), and the command bar changes height with every letter. So the glass
  // itself has a size of its own that follows only when the surface has come to
  // rest at a clearly different one; until then the drawn glass stretches along.
  const STRETCH = 1.25;
  const waiting = new WeakMap();
  const far = (a, b) => !a || Math.max(a / b, b / a) > STRETCH;
  const sizes = new ResizeObserver((all) => {
    for (const { target: pane } of all) {
      clearTimeout(waiting.get(pane));
      if (!pane.isConnected) { sizes.unobserve(pane); continue; }
      waiting.set(pane, setTimeout(fit, pane.firstChild.style.width ? 200 : 50, pane));
    }
  });
  function fit(pane) {
    const w = pane.offsetWidth, h = pane.offsetHeight, glass = pane.firstChild;
    if (!w || !h || !(far(parseFloat(glass.style.width), w) || far(parseFloat(glass.style.height), h))) return;
    glass.style.width = w + "px";
    glass.style.height = h + "px"; // the library redraws it from here
  }

  // The library smooths the bent edge with four copies of the picture behind,
  // most of what the glass costs in graphics memory. Two of them, mirrored
  // around the middle, look the same on Seek's surfaces.
  function thin(filter) {
    const moving = !!filter.querySelector("feColorMatrix"); // the lens on the tabs
    copies(filter, moving);
    // In a see-through window the tabs' names would show through next to their
    // bent picture, twice: the frame's own colour goes in between.
    if (moving || !root.classList.contains("glass")) return;
    const make = (name, of, inside = filter) => { const n = document.createElementNS(filter.namespaceURI, name); for (const k in of) n.setAttribute(k, of[k]); inside.append(n); return n; };
    filter.lastElementChild.setAttribute("result", "bent");
    make("feFlood", { result: "ground", style: "flood-color: var(--base)" });
    const both = make("feMerge", {});
    make("feMergeNode", { in: "ground" }, both);
    make("feMergeNode", { in: "bent" }, both);
  }
  function copies(filter, moving) {
    if (moving || root.classList.contains("glass")) filter.querySelectorAll("feMergeNode[in=SourceGraphic]").forEach((n) => n.remove());
    const all = [...filter.children], [a, b] = all.filter((n) => n.localName === "feMerge");
    const from = all.indexOf(a), to = all.indexOf(b);
    const third = all.filter((n) => n.localName === "feMerge")[2];
    if (!third) return;
    // The command bar is large and softer: one copy does.
    if (!moving && document.querySelector(".palette > .glass-pane")) { all.forEach((n, i) => { if (i > from) n.remove(); }); return; }
    all.forEach((n, i) => { if (i > from && i <= to || i > all.indexOf(third)) n.remove(); });
    const mean = document.createElementNS(filter.namespaceURI, "feComposite");
    for (const [k, v] of Object.entries({ in: a.getAttribute("result"), in2: third.getAttribute("result"), operator: "arithmetic", k1: 0, k2: 0.5, k3: 0.5, k4: 0 })) mean.setAttribute(k, v);
    filter.append(mean);
  }
  const each = (list) => list.forEach((r) => r.addedNodes.forEach((n) => n.localName === "filter" && thin(n)));
  function thinAll() {
    const seen = new MutationObserver(() => {
      const defs = document.querySelector("body > svg > defs");
      if (!defs || !defs.querySelector('filter[id^="lg"]')) return;
      seen.disconnect();
      defs.querySelectorAll("filter").forEach(thin);
      new MutationObserver(each).observe(defs, { childList: true });
    });
    seen.observe(document.body, { childList: true });
  }

  // A surface opens in its plain look and turns to glass once it has come to
  // rest and the page under it has given way to its picture. Any sooner and
  // the picture's first frame comes late: the page's place flashes grey.
  const OPENS = 170, GIVES_WAY = 120, NO_PICTURE = 900; // ms
  let waiters = [];
  const covered = () => { const go = waiters; waiters = []; setTimeout(() => go.forEach((w) => w.go()), GIVES_WAY); };
  const picture = () => document.querySelector("#cover-pic");
  const overPage = (node) => !picture().hidden || SeekLayers.covering() || "over" in node.dataset;
  function rest(node) {
    if (node.matches("#big-field, .ti, .collab-card, .glass-try")) return Promise.resolve();
    return new Promise((ok) => {
      const after = new Promise((r) => setTimeout(r, OPENS));
      // The cover is asked for just after the surface is put up.
      queueMicrotask(() => {
        if (!picture().hidden || !overPage(node)) return after.then(ok);
        // Closed before its picture came: let go of it.
        waiters = waiters.filter((w) => w.node.isConnected || clearTimeout(w.late));
        const w = { node, go: () => { clearTimeout(w.late); after.then(ok); } };
        w.late = setTimeout(() => { waiters = waiters.filter((x) => x !== w); ok(); }, NO_PICTURE);
        waiters.push(w);
      });
    });
  }

  // How bright it is behind a surface: 96 spots of the page's picture or of the
  // new tab's wallpaper, darkest first. Nothing: Seek's own colours are behind.
  const probe = document.createElement("canvas");
  probe.width = 12;
  probe.height = 8;
  const wall = { src: "", small: null, ready: null };
  function wallpaper() {
    if (!Seek.ntImage || !root.classList.contains("look-image")) return Promise.resolve(wall.small = null, wall.src = "");
    if (wall.src === Seek.ntImage) return wall.ready;
    const img = new Image();
    img.src = wall.src = Seek.ntImage;
    return wall.ready = img.decode().then(() => {
      const c = document.createElement("canvas"), k = Math.min(1, 160 / Math.max(img.naturalWidth, img.naturalHeight));
      c.width = Math.max(1, img.naturalWidth * k);
      c.height = Math.max(1, img.naturalHeight * k);
      c.getContext("2d", { willReadFrequently: true }).drawImage(img, 0, 0, c.width, c.height);
      wall.small = c;
    }, () => { wall.small = null; });
  }
  function behind(node) {
    let img = picture(), p = img.getBoundingClientRect(), w = img.naturalWidth, h = img.naturalHeight;
    if (img.hidden) {
      const start = document.querySelector("#empty");
      img = wall.small;
      // The New Year look (holiday.css) puts a night sky there, in the light theme too.
      if (!img && root.classList.contains("hol-newyear") && start.contains(node)) return Array(96).fill(0.1);
      if (!img || !start.offsetWidth) return null;
      p = start.getBoundingClientRect(); // the wallpaper fills it, cut to fit
      const k = Math.max(p.width / img.width, p.height / img.height), cw = img.width * k, ch = img.height * k;
      p = { left: p.left + (p.width - cw) / 2, top: p.top + (p.height - ch) / 2, width: cw, height: ch };
      w = img.width;
      h = img.height;
    }
    const r = node.getBoundingClientRect(), tall = node.matches(".palette") ? 480 : r.height; // it grows as you type
    const x0 = Math.max(p.left, r.left), y0 = Math.max(p.top, r.top), x1 = Math.min(p.left + p.width, r.right), y1 = Math.min(p.top + p.height, r.top + tall);
    if (x1 <= x0 || y1 <= y0) return null; // beside the page
    try {
      const c = probe.getContext("2d", { willReadFrequently: true }), kx = w / p.width, ky = h / p.height;
      c.clearRect(0, 0, 12, 8);
      c.drawImage(img, (x0 - p.left) * kx, (y0 - p.top) * ky, (x1 - x0) * kx, (y1 - y0) * ky, 0, 0, 12, 8);
      const d = c.getImageData(0, 0, 12, 8).data, light = [];
      for (let i = 0; i < d.length; i += 4) light.push((0.3 * d[i] + 0.59 * d[i + 1] + 0.11 * d[i + 2]) / 255);
      return light.sort((a, b) => a - b);
    } catch { return null; }
  }

  // Which glass: light or dark, how much of its own colour, how far it dims
  // what's behind. As in the original it stays as clear as the text on it
  // allows, and turns dark over a dark page instead of going milky.
  const clamp = (v, a, b) => Math.min(b, Math.max(a, v));
  const STYLES = { clear: { fill: -0.14, soft: 0.5 }, balanced: { fill: 0, soft: 1 }, frosted: { fill: 0.2, soft: 3 } };
  function look(node) {
    const l = glassFor(node), s = STYLES[style] || STYLES.balanced;
    const fill = l.need ? Math.max(l.need, l.fill + s.fill) : clamp(l.fill + s.fill, 0.08, 0.8);
    const seen = l.hi !== undefined, shape = { fill, blur: (l.small ? 0.6 : l.bar ? 5 : 2) * s.soft, bend: (bend / 50) * (l.small ? 0.8 : 1), ground: "18 18 24" };
    if (!airy) return { ...l, ...shape, bright: seen ? Math.min(l.small ? 0.88 : 0.72, (l.small ? 0.46 : 0.4) / Math.max(l.hi, 0.01)) : l.bright };
    // Bright: over a dark page dark glass is lighter than the page, so it stands out instead of turning
    // black. It dims only as far as white text needs: the brightest part behind ends at `level`.
    const lift = seen ? clamp((0.45 - l.hi) / 0.3, 0, 1) : 0, ground = [18 + 74 * lift, 18 + 76 * lift, 24 + 84 * lift].map(Math.round);
    const level = l.small ? 0.42 : 0.34;
    const bright = seen ? clamp((level - fill * ground[1] / 255) / (1 - fill) / Math.max(l.hi, 0.01), 0.3, 0.86) : l.bright;
    return { ...l, ...shape, bright, ground: ground.join(" "), blur: l.bar ? 4 * s.soft : shape.blur, bend: Math.min(2, shape.bend * (l.small ? 1 : 1.15)) };
  }
  function glassFor(node) {
    const theme = tone(), tile = node.matches(".ti"), small = tile || node.matches("#big-field");
    const spots = behind(node), dim = node.matches(".palette") ? (theme === "dark" ? 0.62 : 0.86) : 1; // #overlay.dim
    // Windows' own glass is behind (a menu over the tabs): unknown, so more colour.
    const bar = node.matches(".palette"); // much to read, over a page full of words
    if (!spots && !small && root.classList.contains("glass")) return { tone: theme, fill: 0.62, need: 0.55, small, bright: theme === "dark" ? 0.8 : 1.02 };
    // Its own colourful picture is behind these two, the same in both themes.
    if (node.matches(".collab-card")) return airy ? { tone: "light", fill: 0.3, small, bright: 1.02 } : { tone: theme, fill: theme === "dark" ? 0.5 : 0.4, small, bright: theme === "dark" ? 0.8 : 1.02 };
    if (node.matches(".glass-try")) return theme === "dark" ? { tone: "dark", fill: airy ? 0.18 : 0.27, small, hi: 0.3 } : { tone: "light", fill: airy ? 0.3 : 0.42, small, bright: 1.02 };
    if (!spots) return { tone: theme, fill: theme === "dark" ? 0.3 : small ? 0.3 : 0.42, small, bar, bright: theme === "dark" ? 0.8 : 1.02 };
    const [lo, mid, hi] = [9, 48, 86].map((i) => spots[i] * dim); // the worst tenths decide, not single spots
    const over = (ground) => (ground - lo) / (1 - Math.min(lo, 0.99)); // white needed to lift the darkest part there
    if (tile) return { tone: "light", fill: 0.22, need: clamp(over(0.52), 0.12, 0.52), small, bright: 1.02 }; // sites' own icons are often black
    if (mid < (small ? 0.55 : 0.42) || !small && theme === "dark") return { tone: "dark", seen: true, fill: airy ? (small ? 0.12 : bar ? 0.26 : 0.18) : small ? 0.16 : bar ? 0.36 : 0.27, small, bar, hi };
    return { tone: "light", seen: true, fill: small ? 0.22 : bar ? (airy ? 0.44 : 0.5) : airy ? 0.34 : 0.4, need: clamp(over(0.7), 0.12, 0.72), small, bar, bright: 1.02 };
  }
  // The tone each tab's page asked for: its surfaces open in it at once, not
  // white and then dark. Not known yet: the tab's hover picture tells.
  const tones = new Map();
  const page = () => {
    const t = Seek.state && Seek.state.tabs.find((x) => x.id === Seek.state.active);
    return t && !t.start ? { id: t.id, key: `${t.url} ${tone()}` } : null;
  };
  const known = (p) => p && (tones.get(p.id) || {}).key === p.key && tones.get(p.id).tone;
  function learn(p, t) {
    if (!p) return;
    tones.delete(p.id);
    tones.set(p.id, { key: p.key, tone: t });
    if (tones.size > 60) tones.delete(tones.keys().next().value);
  }
  function foresee(node, pane) {
    const p = page();
    if (!p || !node.matches(".palette, .menu") || tone() === "dark" || !overPage(node)) return;
    if (known(p)) return wear(node, known(p));
    window.__TAURI__.core.invoke("tab_preview", { id: p.id }).then(async (src) => {
      if (!src || pane.isConnected === false || node.classList.contains("glassed")) return;
      const img = new Image();
      img.src = src;
      await img.decode();
      const c = probe.getContext("2d", { willReadFrequently: true });
      c.drawImage(img, 0, 0, 12, 8);
      const d = c.getImageData(0, 0, 12, 8).data, light = [];
      for (let i = 0; i < d.length; i += 4) light.push((0.3 * d[i] + 0.59 * d[i + 1] + 0.11 * d[i + 2]) / 255);
      light.sort((a, b) => a - b);
      if (light[48] < 0.42 && pane.isConnected && !node.classList.contains("glassed")) wear(node, "dark");
    }).catch(() => {});
  }
  function wear(node, t) {
    node.classList.toggle("glass-dark", t === "dark" && tone() === "light");
    node.classList.toggle("glass-light", t === "light" && tone() === "dark");
  }

  // The glass is a pane of its own behind the surface's content, so its styles
  // never meet Seek's. A surface that was emptied and filled again gets a new one.
  function put(node) {
    if (!on || !node || node.querySelector(":scope > .glass-pane")) return;
    const pane = document.createElement("span"), glass = document.createElement("span");
    pane.className = "glass-pane";
    pane.setAttribute("aria-hidden", "true");
    pane.append(glass);
    node.classList.remove("glassed");
    wear(node, tone());
    node.append(pane);
    queueMicrotask(() => foresee(node, pane)); // it has its place by then
    Promise.all([load(), rest(node), wallpaper()]).then(() => {
      if (!on || !pane.isConnected || !node.offsetWidth && node.matches(".palette, .menu, .dlpop, .peek-card")) return pane.remove();
      // Measured before anything changes: it lays the page out, and a half-made
      // glass would show, in the wrong brightness.
      const l = look(node);
      pane.style.setProperty("--fill", (l.fill * 100).toFixed(0) + "%");
      pane.style.setProperty("--bright", l.bright.toFixed(2));
      pane.style.setProperty("--ground", l.ground);
      pane.dataset.shade = airy ? "bright" : "deep";
      pane.style.setProperty("--soft", l.blur + "px");
      glass.style.setProperty("--lg-strength", l.bend.toFixed(2)); // the library reads a plain number
      glass.dataset.lgTone = glass.dataset.tone = l.tone;
      wear(node, l.tone);
      if (l.seen && node.matches(".palette, .menu") && !picture().hidden) learn(page(), l.tone);
      glass.className = "lg";
      node.classList.add("glassed");
      LiquidGlass.init(pane);
      sizes.observe(pane);
    }, () => pane.remove()); // not loaded: the surface keeps its plain look
  }
  const newTab = () => document.querySelectorAll("#big-field, #tiles .ti").forEach(put);

  // Another tab: the highlight travels there as a lens and bends the names it
  // passes. It carries a copy of the tabs, and the tabs themselves are cut out
  // under it: in a see-through window anything else would show them twice.
  // At rest nothing is drawn or running.
  let at = null, lens = null, trip = 0;
  const GLIDE = 340; // ms
  const eased = (t) => 1 + 1.9 * (t - 1) ** 3 + 0.9 * (t - 1) ** 2; // a little too far, then back
  function glide() {
    const row = [...document.querySelectorAll("#tabs .row.active, #strip-tabs .row.active")].find((r) => r.offsetWidth);
    const was = at, r = row && row.getBoundingClientRect();
    at = row && { id: row.dataset.id, list: row.parentElement.id, space: Seek.state.activeSpace, x: r.left, y: r.top };
    if (!on || !row || !was || was.id === at.id || was.list !== at.list || was.space !== at.space || Seek.dragging) return;
    if (root.matches(".battery, .still-tabs, .act-underline, .act-outline") || matchMedia("(prefers-reduced-motion: reduce)").matches || document.hidden) return;
    const box = row.closest(".tabs, .strip-tabs"), turn = ++trip;
    load().then(() => {
      if (turn !== trip || !row.isConnected) return;
      if (!lens) {
        lens = document.createElement("span");
        lens.className = "lg tab-lens";
        lens.dataset.lg = "lens";
        lens.setAttribute("aria-hidden", "true");
        lens.append(document.createElement("span"));
      }
      const to = row.getBoundingClientRect(), all = box.getBoundingClientRect();
      if (to.top < all.top - 4 || to.bottom > all.bottom + 4) return stop();
      const from = { x: was.x, y: clamp(was.y, all.top - to.height, all.bottom) };
      const radius = parseFloat(getComputedStyle(row).borderTopLeftRadius) || 0;
      Object.assign(lens.style, { left: to.left + "px", top: to.top + "px", width: to.width + "px", height: to.height + "px", borderRadius: radius + "px" });
      lens.dataset.lgTone = lens.dataset.tone = tone();
      const copy = box.cloneNode(true);
      copy.removeAttribute("id");
      copy.classList.add("gliding");
      copy.inert = true;
      for (const n of copy.querySelectorAll("[id], [data-id]")) { n.removeAttribute("id"); n.removeAttribute("data-id"); }
      copy.style.cssText = `position:absolute;margin:0;overflow:visible;clip-path:none;width:${all.width}px;height:${all.height}px`;
      lens.firstChild.replaceChildren(copy);
      lens.hidden = false;
      if (!lens.isConnected) { document.body.append(lens); LiquidGlass.init(lens); }
      box.classList.add("gliding");
      const w = to.width, h = to.height, c = Math.min(radius, w / 2, h / 2), arc = `a${c} ${c} 0 0 1 `;
      const start = performance.now();
      const step = (now) => {
        if (turn !== trip) return;
        const t = clamp((now - start) / GLIDE, 0, 1), k = 1 - eased(t), x = to.left + (from.x - to.left) * k, y = to.top + (from.y - to.top) * k;
        if (t >= 1 || !box.isConnected) return stop();
        lens.style.translate = `${x - to.left}px ${y - to.top}px`;
        copy.style.left = all.left - x - box.scrollLeft + "px";
        copy.style.top = all.top - y - box.scrollTop + "px";
        // Everything but the lens's own shape.
        box.style.clipPath = `path(evenodd, "M-99 -99H9999V9999H-99ZM${x - all.left + c} ${y - all.top}h${w - 2 * c}${arc}${c} ${c}v${h - 2 * c}${arc}${-c} ${c}h${2 * c - w}${arc}${-c} ${-c}v${2 * c - h}${arc}${c} ${-c}z")`;
        requestAnimationFrame(step);
      };
      step(start);
    }, () => {});
  }
  function stop() {
    trip++;
    for (const b of document.querySelectorAll("#tabs, #strip-tabs")) { b.classList.remove("gliding"); b.style.clipPath = ""; }
    if (!lens) return;
    lens.hidden = true;
    lens.firstChild.replaceChildren();
  }

  function apply(s) {
    on = !!s.liquidGlass;
    const tuned = (s.liquidStyle || "balanced") + (s.liquidBend ?? 80) + (s.liquidShade || "bright");
    style = s.liquidStyle || "balanced";
    bend = s.liquidBend ?? 80;
    airy = s.liquidShade !== "deep";
    if (on) styles();
    root.classList.toggle("liquid", on);
    if (!on) {
      document.querySelectorAll(".glass-pane").forEach((p) => p.remove());
      stop();
      document.querySelectorAll(".glassed").forEach((n) => n.classList.remove("glassed", "glass-dark", "glass-light"));
      return;
    }
    // Another theme or wallpaper: the glass is chosen anew.
    const now = tone() + (root.classList.contains("look-image") ? (Seek.ntImage || "").length : "-") + root.classList.contains("hol-newyear") + tuned;
    // What is open gets its new glass at once, it never stands there without any.
    if (now !== made) document.querySelectorAll(".glass-pane").forEach((p) => {
      const node = p.parentElement;
      p.remove();
      node.classList.remove("glassed");
      if (node.offsetWidth) put(node);
    });
    made = now;
    newTab();
  }

  window.SeekGlass = { apply, put, newTab, covered, glide, BY: "https://github.com/This-is-NOREAL/liquid-glass" };
})();
