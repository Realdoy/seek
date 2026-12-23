// "Find on page", in Seek's look on every system. WebKit has no find box of its
// own; on Windows it stands in for Edge's (findkey.js). A small box in the
// page's corner. It searches the text itself, because WebKit's own search also
// finds the words typed into the box. It doesn't look inside iframes.
// Calling it again while it's open just selects its text.
(function (nextKey) {
  if (window.__seekFind) return window.__seekFind.open(nextKey);
  const MOST = 2000;
  let host = null, input, count, timer = 0, found = [], at = -1, sheet = null;
  // The page's text as one string, with a line break wherever a block ends,
  // so a word split over <b> tags is still found and two columns aren't joined.
  function read() {
    const parts = [], shown = new Map();
    let text = "", last = null;
    const visible = (e) => {
      if (!shown.has(e)) shown.set(e, e.checkVisibility ? e.checkVisibility({ visibilityProperty: true }) : e.getClientRects().length > 0);
      return shown.get(e);
    };
    const blocks = new Map();
    const block = (e) => {
      if (blocks.has(e)) return blocks.get(e);
      const b = !e.parentElement || !getComputedStyle(e).display.startsWith("inline") ? e : block(e.parentElement);
      blocks.set(e, b);
      return b;
    };
    const walk = document.createTreeWalker(document.body || document.documentElement, NodeFilter.SHOW_TEXT);
    for (let n; (n = walk.nextNode());) {
      const e = n.parentElement;
      if (!e || !n.data || /^(SCRIPT|STYLE|NOSCRIPT|TEXTAREA|TITLE)$/i.test(e.tagName) || !visible(e)) continue;
      const b = block(e);
      if (last && b !== last) text += "\n";
      last = b;
      parts.push([text.length, n]);
      text += n.data;
    }
    return { text, parts };
  }
  function look(word) {
    found = [];
    if (!word) return;
    const { text, parts } = read();
    const re = new RegExp(word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&").replace(/\s+/g, "\\s+"), "giu");
    let i = 0;
    const place = (pos) => {
      while (i + 1 < parts.length && parts[i + 1][0] <= pos) i++;
      return [parts[i][1], Math.min(pos - parts[i][0], parts[i][1].data.length)];
    };
    for (let m; found.length < MOST && (m = re.exec(text));) {
      const r = document.createRange();
      r.setStart(...place(m.index));
      const [n, o] = place(m.index + m[0].length - 1);
      r.setEnd(n, Math.min(o + 1, n.data.length));
      found.push(r);
    }
  }
  function show() {
    count.textContent = input.value ? (found.length ? at + 1 + "/" + found.length + (found.length === MOST ? "+" : "") : "0") : "";
    const r = found[at];
    if (window.CSS && CSS.highlights) {
      if (!sheet) {
        sheet = new CSSStyleSheet();
        sheet.replaceSync("::highlight(seek-find){background:#ffe066;color:#111}::highlight(seek-found){background:#ff9632;color:#111}");
        document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
      }
      CSS.highlights.set("seek-find", new Highlight(...found.filter((x) => x !== r)));
      CSS.highlights.set("seek-found", r ? new Highlight(r) : new Highlight());
    }
    if (!r) return;
    const b = r.getBoundingClientRect();
    if (b.top < 60 || b.bottom > innerHeight - 20 || b.left < 0 || b.right > innerWidth)
      r.startContainer.parentElement.scrollIntoView({ block: "center", inline: "nearest" });
  }
  function search() {
    look(input.value);
    // From what's on the screen on, not from the top of the page.
    at = found.findIndex((r) => r.getBoundingClientRect().bottom > 0);
    if (at < 0 && found.length) at = 0;
    show();
  }
  function step(back) {
    clearTimeout(timer);
    // The page may have changed since.
    const before = found[at], n = found.length;
    look(input.value);
    if (!before || n !== found.length) return search();
    at = (at + (back ? -1 : 1) + n) % n;
    show();
  }
  function close() {
    if (!host) return;
    host.remove();
    host = null;
    // What was found last stays selected, as in other browsers.
    const r = found[at];
    if (r) { const s = getSelection(); s.removeAllRanges(); s.addRange(r); }
    found = [];
    if (sheet) {
      CSS.highlights.delete("seek-find");
      CSS.highlights.delete("seek-found");
      document.adoptedStyleSheets = document.adoptedStyleSheets.filter((x) => x !== sheet);
      sheet = null;
    }
  }
  function build() {
    host = document.createElement("div");
    host.style.cssText = "all:initial;display:block!important;position:fixed;top:12px;right:20px;z-index:2147483647";
    const root = host.attachShadow({ mode: "closed" });
    // Made piece by piece: some pages only allow HTML text from their own scripts.
    const el = (tag, cls, text) => {
      const e = document.createElement(tag);
      e.className = cls;
      if (text) e.textContent = text;
      return e;
    };
    // Not a <style>: many pages only allow their own.
    const style = new CSSStyleSheet();
    style.replaceSync(`
      .b{display:flex;align-items:center;gap:2px;font:13px "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;background:#fff;color:#1d1d1f;border-radius:13px;padding:6px;box-shadow:0 12px 40px rgba(0,0,0,.18),0 2px 6px rgba(0,0,0,.08),0 0 0 1px rgba(0,0,0,.07)}
      input{all:unset;width:190px;padding:4px 8px;font:inherit;color:inherit;cursor:text}
      .n{min-width:44px;text-align:right;padding-right:6px;color:#888;font-size:12px;font-variant-numeric:tabular-nums}
      button{all:unset;width:26px;height:26px;border-radius:8px;text-align:center;cursor:default}
      button:hover{background:rgba(128,128,128,.18)} button:focus-visible{outline:2px solid #5b6cff}
      @media (prefers-color-scheme:dark){.b{background:#262628;color:#f1f1f3;box-shadow:0 6px 24px rgba(0,0,0,.5),0 0 0 1px rgba(255,255,255,.1)}}`);
    root.adoptedStyleSheets = [style];
    const box = el("div", "b");
    input = el("input", "");
    input.placeholder = "Find on page";
    input.spellcheck = false;
    count = el("span", "n");
    const up = el("button", "", "\u2191"), down = el("button", "", "\u2193"), x = el("button", "", "\u2715");
    up.title = "Previous"; down.title = "Next"; x.title = "Close";
    box.append(input, count, up, down, x);
    root.append(box);
    input.addEventListener("input", () => { clearTimeout(timer); timer = setTimeout(search, 120); });
    up.addEventListener("click", () => step(true));
    down.addEventListener("click", () => step(false));
    x.addEventListener("click", close);
    // The page's own shortcuts must not see what is typed here.
    for (const t of ["keydown", "keyup", "keypress", "input"]) box.addEventListener(t, (e) => e.stopPropagation());
    box.addEventListener("keydown", (e) => {
      if (e.key === "Escape") { e.preventDefault(); close(); }
      else if (e.key === "Enter" && e.target === input) { e.preventDefault(); step(e.shiftKey); }
      // Windows: findkey.js doesn't hear these from in here, and Edge's own box
      // would open. (On Linux and the Mac, Rust takes them.)
      else if (window.chrome && chrome.webview && !e.altKey && !e.metaKey) {
        const k = e.key.toLowerCase();
        if ((k === "f3" && !e.ctrlKey) || (k === "g" && e.ctrlKey)) { e.preventDefault(); step(e.shiftKey); }
        else if (k === "f" && e.ctrlKey && !e.shiftKey) { e.preventDefault(); input.select(); }
      }
    });
    document.documentElement.appendChild(host);
  }
  const api = {
    open(next) {
      if (next && host && input.value) return step(next === "back");
      if (!host) build();
      input.focus();
      input.select();
      if (input.value) search();
    },
  };
  Object.defineProperty(window, "__seekFind", { value: api });
  api.open();
})
