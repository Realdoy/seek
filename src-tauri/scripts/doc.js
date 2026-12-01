// Runs before each page draws: your hidden elements and own CSS for this
// site, and dark pages for sites that have no dark look of their own.
// It is installed when the tab is made (so the first page gets it) and again
// whenever your site styles or dark pages change. Both copies run on later
// pages; the newest one wins and the older one does nothing.
(function (bySite, dark, darkSites) {
  const me = (window.__seekDoc = (window.__seekDoc || 0) + 1);
  const latest = () => window.__seekDoc === me;
  const host = location.hostname.replace(/^www\./, "");
  // "Always dark" for this site (page menu or Settings › Sites).
  dark = dark || (darkSites || []).includes(host);
  const css = bySite[host] || "";
  function drop(id) {
    const old = document.getElementById(id);
    if (old) old.remove();
  }
  function add(id, text) {
    if (!latest()) return;
    drop(id);
    const s = document.createElement("style");
    s.id = id;
    s.textContent = text;
    (document.head || document.documentElement).appendChild(s);
  }
  function later(fn) {
    if (document.documentElement) fn();
    else document.addEventListener("readystatechange", fn, { once: true });
  }
  later(() => {
    if (!latest()) return;
    if (css) add("seek-site", css);
    else drop("seek-site");
    if (!dark) drop("seek-dark");
  });
  if (!dark || location.protocol === "chrome-extension:") return;
  const darken = () => {
    if (!latest()) return;
    const rgb = (el) => (getComputedStyle(el).backgroundColor.match(/[\d.]+/g) || []).map(Number);
    let c = rgb(document.body);
    if (!c.length || c[3] === 0) c = rgb(document.documentElement);
    const light = !c.length || c[3] === 0 || (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) / 255 > 0.6;
    if (!light) return;
    add("seek-dark", "html{filter:invert(.9) hue-rotate(180deg);background:#fff}" +
      "img,video,picture,canvas,iframe,embed,object,svg image,[style*='background-image']{filter:invert(1) hue-rotate(180deg)}");
  };
  // Run again on a page that's already there (a site switched to dark now).
  if (document.readyState === "loading") addEventListener("DOMContentLoaded", darken);
  else darken();
})
