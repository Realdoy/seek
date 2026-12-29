// Where a link goes, in the page's corner while the pointer is on it, in Seek's
// look instead of Edge's grey box (Windows; pagelook.rs sends the text).
(function (text) {
  const w = window, S = (w.__seekPill = w.__seekPill || {});
  clearTimeout(S.t);
  if (!text) { S.t = setTimeout(() => S.host && S.host.remove(), 80); return; }
  // A pointer only passing over links shows nothing.
  S.t = setTimeout(() => {
    if (!document.documentElement) return;
    if (!S.host) {
      S.host = document.createElement("div");
      const css = "all:initial;display:block!important;position:fixed;inset:auto auto 0 0;margin:0;padding:0;border:0;background:none;overflow:visible;pointer-events:none;z-index:2147483647";
      S.host.style.cssText = css;
      const root = S.host.attachShadow({ mode: "closed" }), sheet = new CSSStyleSheet();
      sheet.replaceSync(`.p{margin:8px;padding:5px 11px;max-width:min(560px,70vw);box-sizing:border-box;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;border-radius:999px;
        font:12px/1.4 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;background:#fff;color:#55555a;box-shadow:0 4px 16px rgba(0,0,0,.14),0 0 0 1px rgba(0,0,0,.07)} b{font-weight:600;color:#1d1d1f}
        @media (prefers-color-scheme:dark){.p{background:#262628;color:#a5a5ab;box-shadow:0 4px 16px rgba(0,0,0,.45),0 0 0 1px rgba(255,255,255,.09)} b{color:#f1f1f3}}`);
      root.adoptedStyleSheets = [sheet];
      S.box = document.createElement("div");
      S.box.className = "p";
      // The popover is inside the closed root, not on the page itself, where
      // password extensions (Bitwarden) take it for the page covering their menu.
      S.layer = document.createElement("div");
      S.layer.style.cssText = css;
      S.layer.popover = "manual";
      S.layer.append(S.box);
      root.append(S.layer);
    }
    // The site stands out, so a link that isn't what it says is easy to spot.
    const m = /^(https?:\/\/)([^/?#]*)(.*)$/s.exec(text);
    S.box.replaceChildren();
    if (m) {
      const b = document.createElement("b");
      b.textContent = m[2];
      S.box.append(m[1] === "http://" ? m[1] : "", b, m[3] === "/" ? "" : m[3]);
    } else S.box.textContent = text;
    if (!S.host.isConnected) document.documentElement.append(S.host);
    try { S.layer.hidePopover(); S.layer.showPopover(); } catch (e) {}
  }, S.host && S.host.isConnected ? 0 : 120);
})
