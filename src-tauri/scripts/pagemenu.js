// The right-click menu on pages, in Seek's look instead of Edge's (Windows).
// pagelook.rs hands over the engine's own list and runs this in a script world
// of its own: the page can't see the menu, press it or read the answer.
// Returns "ok" once it's showing; `__seekMenu` then holds the promise of what
// was picked (its number, or -1). Anything else: the engine shows its own menu.
(function (m) {
  if (!document.body || document.contentType === "application/pdf" || !HTMLElement.prototype.showPopover) return "no";
  if (globalThis.__seekMenuEnd) globalThis.__seekMenuEnd(-1);
  const PATHS = {
    back: "M15 18l-6-6 6-6", forward: "M9 18l6-6-6-6", reload: "M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7",
    copy: "M8 8h11v11H8zM5 16V5h11", cut: "M6 20a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM18 20a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM7.5 15.5L17 4M16.5 15.5L7 4",
    paste: "M8 5H5v16h14V5h-3M9 3h6v4H9z", undo: "M9 14l-5-5 5-5M4 9h10a6 6 0 0 1 0 12h-3", redo: "M15 14l5-5-5-5M20 9H10a6 6 0 0 0 0 12h3",
    tab: "M4 6h16v12H4zM4 10h16", save: "M12 4v11M7 10l5 5 5-5M5 20h14", link: "M10 14a4 4 0 0 0 6 .4l3-3a4 4 0 0 0-5.7-5.7l-1.5 1.5M14 10a4 4 0 0 0-6-.4l-3 3a4 4 0 0 0 5.7 5.7l1.5-1.5",
    print: "M7 9V4h10v5M7 17H4V9h16v8h-3M7 14h10v6H7z", image: "M4 5h16v14H4zM4 16l5-5 4 4 2-2 5 5M15 9h.01", code: "M8 7l-5 5 5 5M16 7l5 5-5 5",
    all: "M4 4h16v16H4zM8 9h8M8 12h8M8 15h5", smile: "M12 21a9 9 0 1 1 0-18 9 9 0 0 1 0 18zM8.5 14a4 4 0 0 0 7 0M9 9.5h.01M15 9.5h.01",
    shield: "M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z", sparkle: "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8z",
    check: "M5 12l5 5 9-10", more: "M9 6l6 6-6 6",
  };
  const ICONS = {
    back: "back", forward: "forward", reload: "reload", copy: "copy", cut: "cut", paste: "paste", pasteAndMatchStyle: "paste", undo: "undo", redo: "redo",
    openLinkInNewWindow: "tab", saveAs: "save", saveLinkAs: "save", saveImageAs: "save", saveMediaAs: "save", saveVideoFrameAs: "image",
    copyLinkLocation: "link", copyLink: "link", copyLinkToHighlight: "link", copyImage: "image", copyImageLocation: "link", copyVideoFrame: "image", print: "print",
    inspectElement: "code", selectAll: "all", emoji: "smile",
  };
  const NAV = ["back", "forward", "reload"];
  const css = `
    :host{color-scheme:light;--bg:#fff;--ink:#1d1d1f;--quiet:#77777c;--faint:#a0a0a5;--line:rgba(0,0,0,.08);--hot:color-mix(in srgb,var(--accent) 13%,transparent);
      --pop:0 12px 40px rgba(0,0,0,.18),0 2px 6px rgba(0,0,0,.08),0 0 0 1px rgba(0,0,0,.07)}
    :host(.dark){color-scheme:dark;--bg:#262628;--ink:#f1f1f3;--quiet:#9a9aa0;--faint:#7c7c82;--line:rgba(255,255,255,.09);--hot:color-mix(in srgb,var(--accent) 30%,transparent);
      --pop:0 16px 48px rgba(0,0,0,.55),0 2px 6px rgba(0,0,0,.3),0 0 0 1px rgba(255,255,255,.09)}
    .back{position:absolute;inset:0}
    .menu{outline:none;position:absolute;box-sizing:border-box;min-width:236px;max-width:360px;max-height:calc(100% - 12px);overflow:auto;scrollbar-width:none;padding:6px;
      background:var(--bg);color:var(--ink);border-radius:var(--round);box-shadow:var(--pop);font:13px/1.35 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;
      user-select:none;cursor:default;animation:in .11s cubic-bezier(.2,.8,.2,1)}
    @keyframes in{from{opacity:0;transform:scale(.97)}}
    @media (prefers-reduced-motion:reduce){.menu{animation:none}}
    .i{display:flex;align-items:center;gap:10px;height:32px;padding:0 10px;border-radius:calc(var(--round) - 5px)}
    .i>span{flex:1;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis}
    .i>kbd{font:11.5px "Segoe UI",system-ui,sans-serif;color:var(--faint);padding-left:14px}
    .i>svg{flex:none;color:var(--quiet)} .i.tick>svg{color:var(--accent)}
    .hot{background:var(--hot)} .off{opacity:.36}
    .nav{display:flex;gap:2px} .nav .i{flex:1;justify-content:center;padding:0}
    .kids{padding-left:14px} .turn>svg:last-child{transform:rotate(90deg)}
    hr{border:0;height:1px;background:var(--line);margin:5px 6px}`;

  const host = document.createElement("div");
  const put = (k, v) => host.style.setProperty(k, v, "important");
  // Important and inline: no style of the page can hide or move the menu.
  for (const [k, v] of Object.entries({
    all: "initial", position: "fixed", inset: "0", width: "100%", height: "100%", "max-width": "none", "max-height": "none", margin: "0", padding: "0", border: "0",
    display: "block", visibility: "visible", opacity: "1", transform: "none", filter: "none", "clip-path": "none", "pointer-events": "auto",
    background: "transparent", overflow: "hidden", "z-index": "2147483647", zoom: "1",
  })) put(k, v);
  put("--accent", m.accent);
  put("--round", m.square ? "6px" : "13px");
  host.popover = "manual";
  if (matchMedia("(prefers-color-scheme: dark)").matches) host.className = "dark";
  const root = host.attachShadow({ mode: "closed" });
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(css);
  root.adoptedStyleSheets = [sheet];

  const svg = (name, size) => {
    const NS = "http://www.w3.org/2000/svg", s = document.createElementNS(NS, "svg"), p = document.createElementNS(NS, "path");
    for (const [k, v] of Object.entries({ viewBox: "0 0 24 24", width: size, height: size, fill: "none", stroke: "currentColor", "stroke-width": 1.8, "stroke-linecap": "round", "stroke-linejoin": "round" })) s.setAttribute(k, v);
    p.setAttribute("d", PATHS[name] || "");
    s.append(p);
    return s;
  };
  const box = document.createElement("div");
  box.className = "menu";
  box.setAttribute("role", "menu");
  // Fills the page behind the menu: a press on the host itself never enters its
  // shadow root, so without this a click outside goes unnoticed.
  const back = document.createElement("div");
  back.className = "back";
  root.append(back, box);

  let hot = null, done, ended = false, focused = document.hasFocus();
  globalThis.__seekMenu = new Promise((r) => (done = r));
  const rows = () => [...box.querySelectorAll(".i:not(.off)")].filter((r) => !r.closest("[hidden]"));
  function light(r) {
    if (hot === r) return;
    if (hot) hot.classList.remove("hot");
    hot = r;
    if (r) { r.classList.add("hot"); r.scrollIntoView({ block: "nearest" }); }
  }
  const act = new Map();
  function row(it, small) {
    const r = document.createElement("div");
    r.className = "i" + (it.on ? "" : " off") + (it.checked ? " tick" : "");
    r.setAttribute("role", "menuitem");
    r.append(svg(it.checked ? "check" : ICONS[it.name] || it.icon || "", small ? 17 : 15));
    if (small) r.title = it.label + (it.key ? ` (${it.key})` : "");
    else {
      const l = document.createElement("span");
      l.textContent = it.label;
      r.append(l);
      if (it.key) { const k = document.createElement("kbd"); k.textContent = it.key; r.append(k); }
    }
    act.set(r, () => end(it.id));
    return r;
  }
  function fill(into, items) {
    // Back, forward and reload share one line of buttons.
    const nav = items.filter((i) => NAV.includes(i.name));
    if (nav.length > 1) {
      const line = document.createElement("div");
      line.className = "nav";
      for (const n of NAV) for (const i of nav) if (i.name === n) line.append(row(i, true));
      into.append(line, document.createElement("hr"));
      items = items.filter((i) => !nav.includes(i));
    }
    for (const it of items) {
      if (it.line) { into.append(document.createElement("hr")); continue; }
      const r = row(it);
      into.append(r);
      if (it.items) {
        const kids = document.createElement("div");
        kids.className = "kids";
        kids.hidden = true;
        fill(kids, it.items);
        r.append(svg("more", 13));
        into.append(kids);
        act.set(r, () => { kids.hidden = !kids.hidden; r.classList.toggle("turn", !kids.hidden); place(); });
      }
    }
    // No line at the start, at the end or twice.
    for (const h of [...into.children]) if (h.tagName === "HR" && (!h.previousElementSibling || !h.nextElementSibling || h.nextElementSibling.tagName === "HR")) h.remove();
    if (into.lastElementChild && into.lastElementChild.tagName === "HR") into.lastElementChild.remove();
  }
  fill(box, m.items);
  if (!rows().length) return "no";

  // The menu keeps its size however far the page is zoomed (or how it was scaled).
  const zoom = m.zoom > 0 ? m.zoom : 1;
  box.style.zoom = String(1 / zoom);
  function place() {
    const W = innerWidth * zoom, H = innerHeight * zoom, w = box.offsetWidth, h = box.offsetHeight;
    const x = (m.x / devicePixelRatio) * zoom, y = (m.y / devicePixelRatio) * zoom;
    const left = x + w > W - 6 ? x - w : x, top = y + h > H - 6 ? (y - h >= 6 ? y - h : H - h - 6) : y;
    box.style.left = Math.max(6, Math.min(left, W - w - 6)) + "px";
    box.style.top = Math.max(6, top) + "px";
    box.style.transformOrigin = `${left < x ? "right" : "left"} ${top < y ? "bottom" : "top"}`;
  }

  const stop = (e) => { e.preventDefault(); e.stopImmediatePropagation(); };
  const rowOf = (e) => { const r = e.target.closest && e.target.closest(".i"); return r && !r.classList.contains("off") ? r : null; };
  function down(e) {
    stop(e); // keeps the page's selection and the text box you were in
    if (e.isTrusted && !e.composedPath().includes(box) && e.type === "pointerdown") end(-1);
  }
  function up(e) {
    stop(e);
    const r = e.isTrusted && rowOf(e);
    // The right button's own release, where the menu opened, picks nothing.
    if (r && (e.button === 0 || performance.now() - shown > 350)) act.get(r)();
  }
  function key(e) {
    if (!e.isTrusted) return;
    stop(e);
    const all = rows(), i = all.indexOf(hot), go = (n) => light(all[(n + all.length) % all.length]);
    if (e.key === "ArrowDown") go(i + 1);
    else if (e.key === "ArrowUp") go(i < 0 ? -1 : i - 1);
    else if (e.key === "ArrowRight" && hot && hot.closest(".nav")) go(i + 1);
    else if (e.key === "ArrowLeft" && hot && hot.closest(".nav")) go(i - 1);
    else if (e.key === "Home") go(0);
    else if (e.key === "End") go(-1);
    else if ((e.key === "Enter" || e.key === " ") && hot) act.get(hot)();
    else if (!["Shift", "Control", "Alt", "Meta", "ArrowLeft", "ArrowRight"].includes(e.key)) end(-1);
  }
  const leave = () => end(-1);
  root.addEventListener("pointermove", (e) => light(rowOf(e)));
  root.addEventListener("pointerdown", down);
  root.addEventListener("mousedown", down);
  root.addEventListener("pointerup", up);
  root.addEventListener("wheel", (e) => { if (!e.composedPath().includes(box)) leave(); }, { passive: true });
  for (const t of ["mouseup", "click", "auxclick", "contextmenu"]) root.addEventListener(t, stop);
  const watch = [[window, "keydown", key], [window, "blur", leave], [window, "resize", leave], [document, "fullscreenchange", leave]];
  // The page touched the menu's own element, or took it out: it goes. Anything
  // else coming or going beside it (Seek's link address does) is fine.
  const guard = new MutationObserver((l) => { if (!host.isConnected || l.some((c) => c.type === "attributes")) leave(); });
  // A press on Seek itself or another program (a frame that has the keyboard sends no blur).
  const look = setInterval(() => { if (document.hasFocus()) focused = true; else if (focused || !host.isConnected) leave(); }, 250);
  function end(what) {
    if (ended) return;
    ended = true;
    guard.disconnect();
    clearInterval(look);
    for (const [on, t, f] of watch) on.removeEventListener(t, f, true);
    host.remove();
    globalThis.__seekMenuEnd = null;
    if (!frame || !frame.isConnected) return done(what);
    // The frame gets the keyboard back first: Copy and Paste act where it is.
    frame.focus({ preventScroll: true });
    setTimeout(() => done(what), 30);
  }
  globalThis.__seekMenuEnd = end;
  document.documentElement.append(host);
  host.showPopover();
  place();
  const shown = performance.now();
  // Right-clicked in a frame: it has the keyboard, and Esc and the arrows would go there.
  const frame = /^I?FRAME$/.test(document.activeElement?.tagName) ? document.activeElement : null;
  if (frame) { box.tabIndex = -1; box.focus({ preventScroll: true }); }
  for (const [on, t, f] of watch) on.addEventListener(t, f, true);
  guard.observe(host, { attributes: true });
  guard.observe(document.documentElement, { childList: true });
  return "ok";
})
