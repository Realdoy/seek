// Full screen without the engine's own (webkitgtk.rs says when, and why): the
// element fills the page, Seek makes the window fill the screen. Runs beside
// the page's scripts, in every frame, before them.
(() => {
  if (window.__seekFull || !window.chrome || !chrome.webview || Element.prototype.requestFullscreen) return;
  const say = chrome.webview.postMessage.bind(chrome.webview);
  const up = window.parent === window ? null : window.parent;
  const MARK = "data-seek-full", TALK = "__seekFullScreen";
  const stack = []; // { el, look, undo }, the last one shows
  let sheet = null, waiting = null;
  const top = () => (stack.length ? stack[stack.length - 1].el : null);

  // A site's own rules for ":fullscreen", which the engine never sees as true.
  // `look`: what the element had by itself, under everything the site says.
  function rules(on, look) {
    if (sheet) document.adoptedStyleSheets = document.adoptedStyleSheets.filter((s) => s !== sheet);
    sheet = null;
    if (!on) return;
    const out = [`:where([${MARK}]) { ${look} }`];
    const walk = (list, wrap) => {
      for (const r of list) {
        if (r.selectorText && /:(-webkit-full-screen|fullscreen)(?![-\w])/.test(r.selectorText)) {
          out.push(wrap(r.cssText.replace(/:(-webkit-full-screen|fullscreen)(?![-\w])/g, `[${MARK}]`)));
        } else if (r.cssRules && r.cssRules.length && r.conditionText !== undefined) {
          const kind = r.cssText.slice(0, r.cssText.indexOf("{"));
          walk(r.cssRules, (t) => wrap(`${kind}{${t}}`));
        }
      }
    };
    for (const s of document.styleSheets) {
      try { walk(s.cssRules, (t) => t); } catch (e) {} // another site's sheet can't be read
    }
    sheet = new CSSStyleSheet();
    sheet.replaceSync(out.join("\n"));
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  }

  function show(el) {
    const undo = [];
    let look = "";
    const style = (e, k, v) => {
      const was = [e.style.getPropertyValue(k), e.style.getPropertyPriority(k)];
      e.style.setProperty(k, v, "important");
      undo.push(() => { if (e.style.getPropertyPriority(k)) was[0] ? e.style.setProperty(k, ...was) : e.style.removeProperty(k); });
    };
    const root = document.documentElement;
    const bare = !el.getAttribute("style"), bareRoot = !root.getAttribute("style");
    el.setAttribute(MARK, "");
    if (el !== root) {
      // As a popover it lies above everything, whatever is around it. That
      // brings a look of its own, so the element's is written down first.
      const was = getComputedStyle(el);
      const clear = /^(transparent|rgba\(.*, 0\))$/.test(was.backgroundColor);
      look = ["padding", "color", "overflow", "border"].map((k) => `${k}: ${was.getPropertyValue(k)};`).join(" ")
        + ` background-color: ${clear ? "#000" : was.backgroundColor}; display: ${was.display === "inline" ? "block" : was.display};`;
      if (el.showPopover && !el.hasAttribute("popover") && el.localName !== "dialog") {
        el.setAttribute("popover", "manual");
        try { el.showPopover(); } catch (e) {}
        undo.push(() => { try { el.hidePopover(); } catch (e) {} el.removeAttribute("popover"); });
      }
      if (el.localName === "iframe") for (const k of ["border", "padding"]) style(el, k, "0");
      const fill = { position: "fixed", top: "0", left: "0", right: "auto", bottom: "auto", width: "100vw", height: "100vh", margin: "0", "min-width": "0", "min-height": "0", "max-width": "none", "max-height": "none", "box-sizing": "border-box", transform: "none", "z-index": "2147483647" };
      for (const k in fill) style(el, k, fill[k]);
      if (el.localName === "video") style(el, "object-fit", "contain");
      style(root, "overflow", "hidden");
    }
    return { el, look, undo: () => {
      undo.reverse().forEach((f) => f());
      el.removeAttribute(MARK);
      if (bare && !el.getAttribute("style")) el.removeAttribute("style");
      if (bareRoot && !root.getAttribute("style")) root.removeAttribute("style");
    } };
  }

  const tell = (name, el) => {
    const at = el && el.isConnected ? el : document;
    for (const n of [name, "webkit" + name]) at.dispatchEvent(new Event(n, { bubbles: true, composed: true }));
  };
  const child = (on) => { const e = top(); if (!on && e && e.localName === "iframe") e.contentWindow && e.contentWindow.postMessage({ [TALK]: "end" }, "*"); };
  // The window follows a moment later: a page looks at its size when it hears.
  const settled = () => new Promise((done) => {
    let t = 0;
    const end = () => { clearTimeout(t); removeEventListener("resize", end); requestAnimationFrame(() => done()); };
    addEventListener("resize", end);
    t = setTimeout(end, 400);
  });

  // The frame around this one has to grow too, and so on up to the page.
  const outside = (what) => {
    if (!up) return say(JSON.stringify({ seek: "full", on: what === "start" })), Promise.resolve(true);
    up.postMessage({ [TALK]: what }, "*");
    if (what !== "start") return Promise.resolve(true);
    return new Promise((done) => { waiting = done; setTimeout(() => done(false), 1500); });
  };

  async function enter(el) {
    const fail = (why) => { tell("fullscreenerror", el); throw new TypeError(why); };
    if (!el.isConnected) fail("Element is not connected");
    if (navigator.userActivation && !navigator.userActivation.isActive) fail("Full screen needs a click or a key press");
    if (top() === el) return;
    const first = !stack.length;
    if (first && !(await outside("start"))) fail("Full screen is not allowed here");
    if (!el.isConnected) { if (first) outside("end"); fail("Element is not connected"); }
    const size = first ? settled() : Promise.resolve();
    rules(false);
    const now = show(el);
    stack.push(now);
    rules(true, now.look);
    gone.observe(document, { childList: true, subtree: true });
    await size;
    if (top() === el) tell("fullscreenchange", el);
  }

  async function leave(all) {
    if (!stack.length) return;
    child(false);
    const el = top();
    do stack.pop().undo(); while (all && stack.length);
    let size = Promise.resolve();
    rules(stack.length > 0, stack.length ? stack[stack.length - 1].look : "");
    if (!stack.length) {
      gone.disconnect();
      size = settled();
      outside("end");
    }
    await size;
    tell("fullscreenchange", el);
  }
  const gone = new MutationObserver(() => { const e = top(); if (e && !e.isConnected) leave(true); });

  addEventListener("message", (e) => {
    const what = e.data && typeof e.data === "object" && e.data[TALK];
    if (!what) return;
    e.stopImmediatePropagation();
    if (e.source === up && up) {
      if (what === "yes" || what === "no") { if (waiting) waiting(what === "yes"); waiting = null; }
      if (what === "end") leave(true);
      return;
    }
    const frame = [...document.querySelectorAll("iframe")].find((f) => f.contentWindow === e.source);
    if (!frame) return;
    if (what === "end") { if (top() === frame) leave(false); return; }
    if (what !== "start") return;
    const may = frame.allowFullscreen || frame.hasAttribute("webkitallowfullscreen") || /(^|;)\s*fullscreen(?!\s*'none')/.test(frame.allow || "");
    (may ? enter(frame) : Promise.reject()).then(() => e.source.postMessage({ [TALK]: "yes" }, "*"), () => e.source.postMessage({ [TALK]: "no" }, "*"));
  }, true);

  addEventListener("keydown", (e) => {
    if (e.key !== "Escape" || !e.isTrusted || !stack.length) return;
    e.preventDefault();
    e.stopImmediatePropagation();
    leave(true);
  }, true);

  // What the page finds. An element inside a component is its host from outside.
  const seen = (root) => {
    let e = top();
    while (e && e.getRootNode() !== root) e = e.getRootNode().host;
    return e || null;
  };
  const put = (on, name, d) => { try { Object.defineProperty(on, name, { configurable: true, enumerable: true, ...d }); } catch (e) {} };
  const ask = { value: function requestFullscreen() { return enter(this); }, writable: true };
  const old = { value: function () { enter(this).catch(() => {}); }, writable: true };
  put(Element.prototype, "requestFullscreen", ask);
  for (const n of ["webkitRequestFullscreen", "webkitRequestFullScreen"]) put(Element.prototype, n, old);
  const V = HTMLVideoElement.prototype;
  for (const n of ["webkitEnterFullscreen", "webkitEnterFullScreen"]) put(V, n, old);
  for (const n of ["webkitExitFullscreen", "webkitExitFullScreen"]) put(V, n, { value: function () { leave(true); }, writable: true });
  put(V, "webkitSupportsFullscreen", { get: () => true });
  put(V, "webkitDisplayingFullscreen", { get() { return top() === this; } });
  const D = Document.prototype;
  put(D, "exitFullscreen", { value: function exitFullscreen() { return stack.length ? leave(false) : Promise.reject(new TypeError("Not in full screen")); }, writable: true });
  for (const n of ["webkitExitFullscreen", "webkitCancelFullScreen"]) put(D, n, { value: function () { leave(false); }, writable: true });
  for (const n of ["fullscreenEnabled", "webkitFullscreenEnabled"]) put(D, n, { get: () => true });
  for (const n of ["fullscreenElement", "webkitFullscreenElement", "webkitCurrentFullScreenElement"]) put(D, n, { get() { return this === document ? seen(this) : null; } });
  for (const n of ["fullscreen", "webkitIsFullScreen"]) put(D, n, { get() { return this === document && !!top(); } });
  put(ShadowRoot.prototype, "fullscreenElement", { get() { return top() && top().getRootNode() === this ? top() : null; } });
  for (const n of ["fullscreenchange", "fullscreenerror", "webkitfullscreenchange", "webkitfullscreenerror"]) {
    for (const on of [D, Element.prototype]) {
      const set = new WeakMap();
      if ("on" + n in on) continue;
      put(on, "on" + n, {
        get() { return set.get(this) || null; },
        set(f) { if (set.get(this)) this.removeEventListener(n, set.get(this)); set.delete(this); if (typeof f === "function") { set.set(this, f); this.addEventListener(n, f); } },
      });
    }
  }
  Object.defineProperty(window, "__seekFull", { value: true });
})();
