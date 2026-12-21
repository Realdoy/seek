// A selector that finds the same element next time (saved routines): an id,
// a telling attribute, or the path from the nearest such ancestor. Relative
// to the element's own root (the document, or a web component's shadow root).
((e) => {
  if (!e || e.nodeType !== 1) return null;
  const root = e.getRootNode();
  const unique = (s) => { try { return root.querySelectorAll(s).length === 1; } catch (_) { return false; } };
  const own = (el) => {
    if (el.id && !/\d{4,}|[:.]/.test(el.id) && unique("#" + CSS.escape(el.id))) return "#" + CSS.escape(el.id);
    for (const a of ["data-testid", "data-test-id", "name", "aria-label", "placeholder", "title", "type"]) {
      const v = el.getAttribute && el.getAttribute(a);
      if (v && v.length < 80) {
        const s = el.localName + "[" + a + "=" + JSON.stringify(v) + "]";
        if (unique(s)) return s;
      }
    }
    return null;
  };
  const self = own(e);
  if (self) return self;
  const parts = [];
  let n = e;
  while (n && n.nodeType === 1) {
    if (n !== e) {
      const u = own(n);
      if (u) { parts.unshift(u); break; }
    }
    let i = 1, p = n;
    while ((p = p.previousElementSibling)) if (p.localName === n.localName) i++;
    parts.unshift(n.localName + ":nth-of-type(" + i + ")");
    n = n.parentNode;
  }
  return parts.join(" > ");
})
