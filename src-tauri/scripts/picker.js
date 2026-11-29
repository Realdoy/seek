// Hide anything: the next element clicked on the page is hidden for good on
// this site. Esc leaves without hiding. Runs in the page; reports back
// through WebView2's message channel with a one-time key.
(function (nonce) {
  if (window.__seekPicker) return;
  window.__seekPicker = true;
  const box = document.createElement("div");
  box.style.cssText = "position:fixed;z-index:2147483647;pointer-events:none;border:2px solid #5b6cff;background:rgba(91,108,255,.12);border-radius:4px;transition:all .06s;display:none";
  const tip = document.createElement("div");
  tip.textContent = "Click what to hide on this site · Esc to cancel";
  tip.style.cssText = "position:fixed;z-index:2147483647;left:50%;top:14px;transform:translateX(-50%);font:600 13px system-ui,sans-serif;color:#fff;background:#1d1d1f;padding:8px 14px;border-radius:999px;pointer-events:none";
  document.documentElement.append(box, tip);
  let target = null;

  function selector(el) {
    if (el.id && /^[A-Za-z][\w-]*$/.test(el.id) && document.querySelectorAll("#" + el.id).length === 1) return "#" + el.id;
    const parts = [];
    while (el && el.nodeType === 1 && el !== document.body && parts.length < 6) {
      let part = el.localName;
      const cls = [...el.classList].filter((c) => /^[A-Za-z][\w-]*$/.test(c) && !/\d{3,}/.test(c)).slice(0, 2);
      if (cls.length) part += "." + cls.join(".");
      const parent = el.parentElement;
      if (parent) {
        const same = [...parent.children].filter((c) => c.localName === el.localName);
        if (same.length > 1 && !cls.length) part += ":nth-of-type(" + (same.indexOf(el) + 1) + ")";
      }
      parts.unshift(part);
      const sel = parts.join(" > ");
      if (document.querySelectorAll(sel).length === 1) return sel;
      if (el.id && /^[A-Za-z][\w-]*$/.test(el.id)) { parts[0] = "#" + el.id; return parts.join(" > "); }
      el = parent;
    }
    return parts.join(" > ");
  }
  function move(e) {
    target = e.target;
    const r = target.getBoundingClientRect();
    Object.assign(box.style, { display: "block", left: r.left + "px", top: r.top + "px", width: r.width + "px", height: r.height + "px" });
  }
  function done() {
    removeEventListener("mousemove", move, true);
    removeEventListener("click", click, true);
    removeEventListener("keydown", key, true);
    box.remove(); tip.remove();
    window.__seekPicker = false;
  }
  function click(e) {
    e.preventDefault(); e.stopPropagation();
    if (!target) return;
    const sel = selector(target);
    target.style.setProperty("display", "none", "important");
    done();
    window.chrome.webview.postMessage(JSON.stringify({ seek: "hide", nonce, selector: sel, host: location.hostname.replace(/^www\./, "") }));
  }
  function key(e) { if (e.key === "Escape") { e.preventDefault(); done(); } }
  addEventListener("mousemove", move, true);
  addEventListener("click", click, true);
  addEventListener("keydown", key, true);
})
