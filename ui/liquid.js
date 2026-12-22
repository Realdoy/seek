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
      s.onload = ok;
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

  // The glass is a pane of its own behind the surface's content, so its styles
  // never meet Seek's. A surface that was emptied and filled again gets a new one.
  function put(node) {
    if (!on || !node || node.querySelector(":scope > .glass-pane")) return;
    const pane = document.createElement("span"), glass = document.createElement("span");
    pane.className = "glass-pane";
    pane.setAttribute("aria-hidden", "true");
    glass.className = "lg";
    glass.dataset.lgTone = glass.dataset.tone = tone();
    pane.append(glass);
    node.append(pane);
    load().then(() => {
      if (!on || !pane.isConnected) return;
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

  window.SeekGlass = { apply, put, newTab, BY: "https://github.com/BitBoxBusiness/liquid-glass" };
})();
