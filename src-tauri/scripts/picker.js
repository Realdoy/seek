// Hide anything, for good: point at something on the page and click it, and
// it stays hidden on every page of this site from now on. Keeps going until
// Done or Esc, so several things can go in one round.
//   Up / Down arrow: pick the bigger box around it / back to the smaller one.
//   Shift+click: hide everything that looks like it (every ad box of a kind).
//   Ctrl+Z or Backspace: show the last one again.
// Runs in the page; reports each change back through WebView2's message
// channel with this round's key (Seek drops anything without it).
(function (nonce) {
  // Ctrl+Shift+H again while picking: Done (with the new round's key).
  if (window.__seekPicker) return window.__seekPicker(nonce);
  window.__seekPicker = (k) => { nonce = k; finish(); };
  const host = location.hostname.replace(/^www\./, "");
  const send = (m) => window.chrome.webview.postMessage(JSON.stringify(Object.assign({ nonce, host }, m)));

  // Seek's own bits live in a closed shadow root: the page's CSS can't touch them.
  const shell = document.createElement("seek-picker");
  shell.style.cssText = "all:initial;position:fixed;inset:0;z-index:2147483647;pointer-events:none";
  const ui = shell.attachShadow({ mode: "closed" });
  // Made piece by piece: strict sites allow neither innerHTML nor a <style>.
  const sheet = new CSSStyleSheet();
  sheet.replaceSync(`
    *{box-sizing:border-box;font:500 13px/1.3 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif}
    .box{position:fixed;display:none;border:2px solid #ff4d5e;background:rgba(255,77,94,.14);border-radius:5px;transition:all .07s ease-out}
    .box.all{border-style:dashed}
    .tag{position:fixed;display:none;max-width:60vw;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;color:#fff;background:#ff4d5e;padding:3px 8px;border-radius:6px;font-size:12px}
    .bar{position:fixed;left:50%;top:14px;transform:translateX(-50%);display:flex;align-items:center;gap:6px;pointer-events:auto;
      color:#f5f5f7;background:rgba(29,29,31,.92);backdrop-filter:blur(14px);padding:6px 6px 6px 16px;border-radius:999px;box-shadow:0 8px 30px rgba(0,0,0,.28)}
    .bar span{white-space:nowrap}
    .bar b{font-weight:650}
    @media (max-width:820px){.hint{display:none}}
    .hint{opacity:.7;font-size:12px;margin-right:6px}
    button{all:unset;cursor:pointer;padding:6px 12px;border-radius:999px;font-weight:600;color:#f5f5f7;background:rgba(255,255,255,.1)}
    button:hover{background:rgba(255,255,255,.2)}
    button.go{background:#f5f5f7;color:#1d1d1f}
    button[disabled]{opacity:.35;pointer-events:none}
  `);
  ui.adoptedStyleSheets = [sheet];
  const el = (tag, cls, ...inside) => {
    const e = document.createElement(tag);
    e.className = cls;
    e.append(...inside);
    return e;
  };
  ui.append(el("div", "box"), el("div", "tag"), el("div", "bar",
    el("span", "msg"),
    el("span", "hint", "↑ ↓ bigger/smaller · Shift+click: all like it"),
    el("button", "undo", "Undo"), el("button", "go", "Done")));
  const $ = (s) => ui.querySelector(s);
  const box = $(".box"), tag = $(".tag"), msg = $(".msg"), undoBtn = $(".undo");
  document.documentElement.append(shell);

  // What this round hid, so it shows at once and Undo can take it back.
  const done = []; // { sel }
  const draw = () => seekStyle("seek-pick", done.map((d) => d.sel + "{display:none!important}").join("\n")); // style.js

  let target = null; // what the pointer is on
  let stack = []; // bigger boxes chosen with Up, to come back down with Down
  let all = false; // Shift held: everything like it

  const okName = (c) => /^[A-Za-z_][\w-]*$/.test(c) && !/\d{3,}/.test(c) && c.length < 40;
  function selector(el) {
    if (el.id && okName(el.id) && document.querySelectorAll("#" + el.id).length === 1) return "#" + el.id;
    const parts = [];
    while (el && el.nodeType === 1 && el !== document.body && el !== document.documentElement && parts.length < 6) {
      let part = el.localName;
      const cls = [...el.classList].filter(okName).slice(0, 2);
      if (cls.length) part += "." + cls.join(".");
      const parent = el.parentElement;
      if (parent) {
        const same = [...parent.children].filter((c) => c.localName === el.localName);
        if (same.length > 1 && !cls.length) part += ":nth-of-type(" + (same.indexOf(el) + 1) + ")";
      }
      parts.unshift(part);
      const sel = parts.join(" > ");
      if (document.querySelectorAll(sel).length === 1) return sel;
      if (el.id && okName(el.id)) { parts[0] = "#" + el.id; return parts.join(" > "); }
      el = parent;
    }
    return parts.join(" > ");
  }
  // "All like it": its tag and classes, wherever it is. Needs a class to go by.
  function likeIt(el) {
    const cls = [...el.classList].filter(okName).slice(0, 3);
    if (!cls.length) return null;
    const sel = el.localName + "." + cls.join(".");
    return document.querySelectorAll(sel).length > 1 ? sel : null;
  }
  const kinds = { img: "Picture", picture: "Picture", video: "Video", iframe: "Embedded box", aside: "Side panel", nav: "Menu",
    header: "Header", footer: "Footer", form: "Form", button: "Button", a: "Link", svg: "Icon", dialog: "Pop-up", section: "Section" };
  let named = null, name = "";
  function label(el) {
    if (el === named) return name;
    named = el;
    return (name = describe(el));
  }
  function describe(el) {
    let kind = kinds[el.localName] || "Box";
    const pos = getComputedStyle(el).position;
    if (kind === "Box" && (pos === "fixed" || pos === "sticky")) kind = "Floating box";
    const text = (el.getAttribute("aria-label") || el.getAttribute("alt") || el.innerText || el.title || "").replace(/\s+/g, " ").trim();
    return text ? `${kind} “${text.slice(0, 48)}${text.length > 48 ? "…" : ""}”` : kind;
  }

  function current() { return stack.length ? stack[stack.length - 1] : target; }
  function show() {
    const el = current();
    if (!el || !el.getBoundingClientRect) { box.style.display = tag.style.display = "none"; return; }
    const like = all && likeIt(el);
    const r = el.getBoundingClientRect();
    Object.assign(box.style, { display: "block", left: r.left - 2 + "px", top: r.top - 2 + "px", width: r.width + 4 + "px", height: r.height + 4 + "px" });
    box.classList.toggle("all", !!like);
    const n = like ? document.querySelectorAll(like).length : 0;
    tag.textContent = (like ? `All ${n} like this · ` : "") + label(el) + ` · ${Math.round(r.width)}×${Math.round(r.height)}`;
    tag.style.display = "block";
    const below = r.top < 64;
    Object.assign(tag.style, { left: Math.max(4, Math.min(r.left, innerWidth - 300)) + "px", top: (below ? Math.min(r.bottom + 6, innerHeight - 28) : r.top - 26) + "px" });
  }
  function status() {
    undoBtn.disabled = !done.length;
    const n = done.length;
    msg.replaceChildren(el("b", "", n ? `${n} hidden` : "Click what to hide"), n ? " · click more, or Done" : ` on ${host}`);
  }

  const ours = (e) => e.composedPath().includes(shell);
  function move(e) {
    if (ours(e)) { box.style.display = tag.style.display = "none"; return; }
    all = e.shiftKey;
    if (e.target !== target) { target = e.target; stack = []; }
    show();
  }
  function block(e) {
    if (ours(e)) return;
    e.preventDefault(); e.stopPropagation(); e.stopImmediatePropagation();
  }
  function click(e) {
    if (ours(e)) return;
    block(e);
    const el = current();
    if (!el || el === document.body || el === document.documentElement) return;
    const like = e.shiftKey && likeIt(el);
    const sel = like || selector(el);
    if (!sel || done.some((d) => d.sel === sel)) return;
    const name = like ? `All like: ${label(el)}` : label(el);
    done.push({ sel });
    draw();
    send({ seek: "hide", selector: sel, label: name });
    target = null; stack = [];
    box.style.display = tag.style.display = "none";
    status();
  }
  function undo() {
    const last = done.pop();
    if (!last) return;
    draw();
    send({ seek: "unhide", selector: last.sel });
    status();
  }
  function finish() {
    removeEventListener("mousemove", move, true);
    for (const t of ["click", "mousedown", "mouseup", "pointerdown", "pointerup", "auxclick", "dblclick", "contextmenu"]) removeEventListener(t, t === "click" ? click : block, true);
    removeEventListener("keydown", key, true);
    removeEventListener("keyup", shift, true);
    removeEventListener("scroll", show, true);
    shell.remove();
    window.__seekPicker = false;
    send({ seek: "hide-end", count: done.length });
    // Seek's saved rules (style#seek-site) have taken over by now.
    setTimeout(() => window.__seekPicker || seekStyle("seek-pick", ""), 1500);
  }
  function key(e) {
    const stop = () => { e.preventDefault(); e.stopPropagation(); e.stopImmediatePropagation(); };
    if (e.key === "Escape" || e.key === "Enter") { stop(); finish(); }
    else if (e.key === "ArrowUp") {
      stop();
      const p = current() && current().parentElement;
      if (p && p !== document.body && p !== document.documentElement) { stack.push(p); show(); }
    } else if (e.key === "ArrowDown") { stop(); stack.pop(); show(); }
    else if ((e.key === "z" && (e.ctrlKey || e.metaKey)) || e.key === "Backspace") { stop(); undo(); }
    else if (e.key === "Shift") { all = true; show(); }
  }
  function shift(e) { if (e.key === "Shift") { all = false; show(); } }

  status();
  undoBtn.addEventListener("click", undo);
  $(".go").addEventListener("click", finish);
  addEventListener("mousemove", move, true);
  for (const t of ["click", "mousedown", "mouseup", "pointerdown", "pointerup", "auxclick", "dblclick", "contextmenu"]) addEventListener(t, t === "click" ? click : block, true);
  addEventListener("keydown", key, true);
  addEventListener("keyup", shift, true);
  addEventListener("scroll", show, true);
})
