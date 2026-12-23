// Is something typed on this page that a reload would lose? Asked just before a
// tab freezes (lifecycle.rs). true = keep the page longer. When in doubt, true:
// frameworks copy what you type into the field's default, so any text counts.
// Search boxes don't: they keep the last search on every results page.
(() => {
  const TYPED = /^(text|email|tel|url|number|password|date|datetime-local|month|week|time)$/;
  const search = (e) => e.type === "search" || /^(combobox|searchbox)$/.test(e.getAttribute("role") || "") || /^(q|query|search|search_query)$/i.test(e.name || "") || !!e.closest("[role=search], search");
  const shown = (e) => e.getClientRects().length > 0;
  const typed = (e) => {
    if (e.localName === "textarea") return !e.readOnly && !e.disabled && !!e.value.trim() && !search(e) && shown(e);
    if (e.localName === "input") {
      if (e.type === "file") return e.files.length > 0;
      if (e.type === "checkbox" || e.type === "radio") return e.checked !== e.defaultChecked && shown(e);
      return TYPED.test(e.type) && !e.readOnly && !e.disabled && !!e.value.trim() && !search(e) && shown(e);
    }
    return e.isContentEditable && !!e.textContent.trim() && !search(e) && shown(e);
  };
  const look = (root) => {
    for (const e of root.querySelectorAll("input, textarea, [contenteditable]")) if (typed(e)) return true;
    for (const e of root.querySelectorAll("*")) if (e.shadowRoot && look(e.shadowRoot)) return true;
    return false;
  };
  // Nothing was typed or picked here since the page came (typed.js): what stands in
  // its fields came with it.
  const none = window.__seekTyped === false;
  // Frames inside a frame aren't asked themselves: one you were in counts.
  if (window !== top && /^i?frame$/.test(document.activeElement?.localName || "")) return true;
  if (none) return false;
  try { return document.designMode === "on" || look(document); } catch { return true; }
})()
