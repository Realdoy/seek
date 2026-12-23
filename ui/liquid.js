// Liquid Glass by BitBoxBusiness (ui/liquid-glass/) on Seek's floating
// surfaces: the command bar, menus, the downloads card, the tab preview and
// the new tab's search field and shortcuts. While one of them is over a page,
// the page is a still picture in this same document (#cover-pic), so the glass
// really bends it. Nothing is loaded until the setting is on and a surface shows.
(function () {
  const root = document.documentElement;
  let on = false, loading = null;

  function load() {
    loading ||= new Promise((ok, no) => {
      for (const href of ["liquid-glass/liquid-glass.css", "liquid.css"]) {
        const l = document.createElement("link");
        l.rel = "stylesheet";
        l.href = href;
        document.head.append(l);
      }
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

  // The library smooths the bent edge with four copies of the picture behind.
  // Under Seek's softer glass that can't be seen, and it is most of what the
  // glass costs in graphics memory: each filter keeps its first copy only.
  function thin(filter) {
    const end = filter.querySelector("feMerge");
    while (end && end.nextSibling) end.nextSibling.remove();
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
    if (node.matches("#big-field, .ti, .collab-card")) return Promise.resolve();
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

  // How much the page behind goes against the text on the glass, 0 to 1: a
  // dark page under light glass, or a light one under dark. liquid.css makes
  // the glass thicker for it.
  const probe = document.createElement("canvas");
  probe.width = 12;
  probe.height = 8;
  function against(node) {
    const img = picture(), dark = tone() === "dark";
    if (img.hidden) return root.classList.contains("look-image") && node.matches(".palette") ? 1 : 0;
    const p = img.getBoundingClientRect(), r = node.getBoundingClientRect();
    const h = node.matches(".palette") ? 480 : r.height; // it grows as you type
    const x0 = Math.max(p.left, r.left), y0 = Math.max(p.top, r.top), x1 = Math.min(p.right, r.right), y1 = Math.min(p.bottom, r.top + h);
    if (x1 <= x0 || y1 <= y0) return 0; // beside the page, over Seek's own colours
    try {
      const c = probe.getContext("2d", { willReadFrequently: true }), kx = img.naturalWidth / p.width, ky = img.naturalHeight / p.height;
      c.drawImage(img, (x0 - p.left) * kx, (y0 - p.top) * ky, (x1 - x0) * kx, (y1 - y0) * ky, 0, 0, 12, 8);
      const d = c.getImageData(0, 0, 12, 8).data, light = [];
      for (let i = 0; i < d.length; i += 4) light.push((0.3 * d[i] + 0.59 * d[i + 1] + 0.11 * d[i + 2]) / 255);
      light.sort((a, b) => a - b);
      return dark ? light[86] : 1 - light[9]; // the worst tenth decides
    } catch { return 1; }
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
    node.append(pane);
    Promise.all([load(), rest(node)]).then(() => {
      if (!on || !pane.isConnected || !node.offsetWidth && node.matches(".palette, .menu, .dlpop, .peek-card")) return pane.remove();
      // Measured before anything changes: it lays the page out, and a half-made
      // glass would show, in the wrong brightness.
      pane.style.setProperty("--against", against(node).toFixed(2));
      glass.dataset.lgTone = glass.dataset.tone = tone();
      glass.className = "lg";
      node.classList.add("glassed");
      LiquidGlass.init(pane);
      sizes.observe(pane);
    }, () => pane.remove()); // not loaded: the surface keeps its plain look
  }
  const newTab = () => document.querySelectorAll("#big-field, #tiles .ti").forEach(put);

  function apply(want) {
    on = !!want;
    root.classList.toggle("liquid", on);
    if (!on) {
      document.querySelectorAll(".glass-pane").forEach((p) => p.remove());
      document.querySelectorAll(".glassed").forEach((n) => n.classList.remove("glassed"));
      return;
    }
    document.querySelectorAll(".glass-pane > .lg").forEach((p) => { p.dataset.lgTone = p.dataset.tone = tone(); });
    newTab();
  }

  window.SeekGlass = { apply, put, newTab, covered, BY: "https://github.com/BitBoxBusiness/liquid-glass" };
})();
