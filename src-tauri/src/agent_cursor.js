(function () {
  if (window.__seekCursor) return window.__seekCursor;
  // Drawn with DOM + inline style only (no <style>, no innerHTML), so strict
  // pages (CSP, Trusted Types) still show it. Never takes clicks.
  const S = (el, o) => { for (const k in o) el.style.setProperty(k, o[k], "important"); return el; };
  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let host, layer, ptr, path, label, color = "#d97757", x = -1, y = -1, timer = 0, guard = 0, staying = false, hidden = false;
  const build = () => {
    const box = { position: "fixed", left: "0", top: "0", width: "0", height: "0", right: "auto", bottom: "auto", margin: "0", padding: "0", border: "0", background: "none", "z-index": "2147483647", "pointer-events": "none", display: "block", overflow: "visible" };
    host = S(document.createElement("seek-agent-cursor"), box);
    // What goes over the page's own dialogs is inside the closed root: password
    // extensions count every popover on the page itself, bring their menu to the
    // front again each time, and soon warn about the page (Bitwarden).
    layer = S(document.createElement("div"), box);
    layer.popover = "manual";
    host.attachShadow({ mode: "closed" }).append(layer);
    ptr = S(document.createElement("div"), { position: "fixed", left: "0", top: "0", "pointer-events": "none", opacity: "0", "will-change": "transform", filter: "drop-shadow(0 2px 5px rgba(0,0,0,.3))" });
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("width", "22"); svg.setAttribute("height", "22"); svg.setAttribute("viewBox", "0 0 22 22");
    S(svg, { display: "block", overflow: "visible" });
    path = document.createElementNS(ns, "path");
    path.setAttribute("d", "M3 2.5 L18.6 10.3 L11.5 12.2 L8.3 19.2 Z");
    path.setAttribute("stroke", "#fff"); path.setAttribute("stroke-width", "1.7"); path.setAttribute("stroke-linejoin", "round");
    svg.appendChild(path);
    label = S(document.createElement("div"), { position: "absolute", left: "14px", top: "17px", padding: "3px 9px", "border-radius": "999px", color: "#fff", font: "600 11.5px/1.35 'Segoe UI Variable Text','Segoe UI',system-ui,sans-serif", "white-space": "nowrap", "max-width": "280px", overflow: "hidden", "text-overflow": "ellipsis", "letter-spacing": ".01em", "box-shadow": "0 0 0 1.5px rgba(255,255,255,.92)" });
    ptr.append(svg, label);
    layer.append(ptr);
  };
  const ensure = (c) => {
    if (!host) build();
    color = c || color;
    path.setAttribute("fill", color);
    label.style.setProperty("background", color, "important");
    if (!host.isConnected) document.documentElement.appendChild(host);
    host.style.setProperty("display", hidden ? "none" : "block", "important");
    top();
  };
  // In the browser's top layer, above a dialog that opened after it.
  const top = () => {
    try {
      const open = layer.matches(":popover-open");
      if (open && !document.querySelector(":modal")) return;
      if (open) layer.hidePopover();
      layer.showPopover();
    } catch (e) {}
  };
  const place = (anim) => {
    ptr.style.setProperty("transition", anim ? "transform 420ms cubic-bezier(.3,.7,.2,1), opacity 160ms" : "opacity 160ms", "important");
    ptr.style.setProperty("transform", `translate(${Math.round(x - 3)}px,${Math.round(y - 2.5)}px)`, "important");
  };
  const fade = () => { clearTimeout(timer); clearInterval(guard); guard = 0; if (ptr) ptr.style.setProperty("opacity", "0", "important"); };
  // Fades after 8 s. While you watch (`staying`) it only drops what it was
  // doing, and goes 2 minutes after the last step, when watching ends too.
  const idle = () => {
    clearTimeout(timer);
    if (!staying) { clearInterval(guard); guard = 0; timer = setTimeout(fade, 8000); return; }
    timer = setTimeout(() => { say(name); timer = setTimeout(fade, 112000); }, 8000);
    // A page that builds itself anew throws it out: back in.
    if (!guard) guard = setInterval(() => { if (!host.isConnected && document.documentElement) { document.documentElement.appendChild(host); top(); } }, 500);
  };
  let name = "";
  const say = (t) => {
    label.textContent = t;
    const flip = x + 14 + label.offsetWidth > innerWidth - 4;
    label.style.setProperty("left", flip ? `${4 - label.offsetWidth}px` : "14px", "important");
  };
  // Where an element is on this page, also when it sits in a same-site frame.
  const center = (e) => {
    const r = e.getBoundingClientRect();
    let cx = r.left + Math.min(r.width / 2, 60), cy = r.top + r.height / 2;
    let w = e.ownerDocument && e.ownerDocument.defaultView;
    while (w && w !== window && w.frameElement) {
      const f = w.frameElement.getBoundingClientRect();
      cx += f.left + w.frameElement.clientLeft; cy += f.top + w.frameElement.clientTop;
      w = w.parent;
    }
    return [Math.max(4, Math.min(innerWidth - 8, cx)), Math.max(4, Math.min(innerHeight - 8, cy))];
  };
  const api = {
    // Moves to (nx, ny) with "Name · doing" beside it; slides there when `anim`.
    // Returns where that is, as parts of the page's width and height.
    to(nx, ny, c, who, doing, anim) {
      ensure(c);
      name = who;
      if (x < 0 || ptr.style.opacity === "0") {
        // Comes in from a little below right of where it's going.
        x = Math.min(innerWidth - 30, nx + 110); y = Math.min(innerHeight - 30, ny + 80);
        place(false); void ptr.offsetWidth;
      }
      x = nx; y = ny;
      say(doing ? `${name} \u00b7 ${doing}` : name);
      ptr.style.setProperty("opacity", "1", "important");
      place(anim && !reduce);
      idle();
      return [x / innerWidth, y / innerHeight];
    },
    at(e, c, who, doing, anim) { const [cx, cy] = center(e); return api.to(cx, cy, c, who, doing, anim); },
    stay(on) { staying = on; return api; },
    // Stays where it is with a new text; on a new page it's at (fx, fy).
    rest(fx, fy, c, who, doing) {
      const here = x >= 0 && ptr.style.opacity !== "0";
      ensure(c);
      if (!here) { x = fx * innerWidth; y = fy * innerHeight; }
      x = Math.max(4, Math.min(innerWidth - 8, x)); y = Math.max(4, Math.min(innerHeight - 8, y));
      name = who;
      say(doing ? `${name} \u00b7 ${doing}` : name);
      if (!here) place(false);
      ptr.style.setProperty("opacity", "1", "important");
      idle();
      return true;
    },
    gone() { staying = false; fade(); },
    // A ring where it clicks.
    click() {
      if (!host) return;
      const r = S(document.createElement("div"), { position: "fixed", left: `${x - 15}px`, top: `${y - 15}px`, width: "30px", height: "30px", "border-radius": "50%", border: `2.5px solid ${color}`, "box-sizing": "border-box", "pointer-events": "none" });
      layer.insertBefore(r, ptr);
      const a = r.animate([{ transform: "scale(.3)", opacity: 0.95 }, { transform: "scale(1.5)", opacity: 0 }], { duration: reduce ? 1 : 520, easing: "ease-out" });
      a.onfinish = () => r.remove();
      idle();
    },
    hide() { hidden = true; if (host) host.style.setProperty("display", "none", "important"); },
    show() { hidden = false; if (host) host.style.setProperty("display", "block", "important"); },
  };
  return (window.__seekCursor = api);
})()
