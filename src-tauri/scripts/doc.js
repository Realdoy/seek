// Runs before each page draws: your hidden elements and own CSS for this
// site, and dark pages for sites that have no dark look of their own.
(function (bySite, dark) {
  const host = location.hostname.replace(/^www\./, "");
  const css = bySite[host] || "";
  function add(id, text) {
    const s = document.createElement("style");
    s.id = id;
    s.textContent = text;
    (document.head || document.documentElement).appendChild(s);
  }
  if (css) {
    if (document.documentElement) add("seek-site", css);
    else document.addEventListener("readystatechange", () => add("seek-site", css), { once: true });
  }
  if (!dark || location.protocol === "chrome-extension:") return;
  addEventListener("DOMContentLoaded", () => {
    const rgb = (el) => (getComputedStyle(el).backgroundColor.match(/[\d.]+/g) || []).map(Number);
    let c = rgb(document.body);
    if (!c.length || c[3] === 0) c = rgb(document.documentElement);
    const light = !c.length || c[3] === 0 || (0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]) / 255 > 0.6;
    if (!light) return;
    add("seek-dark", "html{filter:invert(.9) hue-rotate(180deg);background:#fff}" +
      "img,video,picture,canvas,iframe,embed,object,svg image,[style*='background-image']{filter:invert(1) hue-rotate(180deg)}");
  });
})
