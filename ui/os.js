// Which system Seek runs on, for the few places where the words or the
// choices differ. Windows is the default: only WebKit (Linux, the Mac) isn't it.
window.SeekOS = (() => {
  const ua = navigator.userAgent;
  const name = /Chrome\//.test(ua) ? "Windows" : /Mac OS X/.test(ua) ? "macOS" : "Linux";
  return { name, win: name === "Windows", mac: name === "macOS" };
})();
document.documentElement.classList.add(SeekOS.name.toLowerCase());

// On the Mac, Command does what Ctrl does elsewhere, and this is a Mac, not a
// PC. Seek's texts are written once, for Windows and Linux; here the words are
// swapped as they come on screen. Tab titles, addresses and what you type stay
// as they are.
if (SeekOS.mac) {
  const ctrl = Object.getOwnPropertyDescriptor(KeyboardEvent.prototype, "ctrlKey").get;
  const meta = Object.getOwnPropertyDescriptor(KeyboardEvent.prototype, "metaKey").get;
  Object.defineProperty(KeyboardEvent.prototype, "ctrlKey", { get() { return ctrl.call(this) || meta.call(this); } });
  Object.defineProperty(KeyboardEvent.prototype, "metaKey", { get() { return false; } });

  const THEIRS = ".title, .host, .gname, .t, .u, textarea, [contenteditable]";
  const say = (t) => t.replace(/\bCtrl(?:\+| (?=\S{1,5}\b|,))/g, "\u2318").replace(/\bCtrl\b/g, "\u2318").replace(/\b(this|your|your other|the) PC\b/g, "$1 Mac").replace(/\bPCs\b/g, "Macs");
  const fix = (n) => {
    if (n.nodeType === 3) {
      if (!/Ctrl|PC/.test(n.data) || (n.parentElement && n.parentElement.closest(THEIRS))) return;
      const t = say(n.data);
      if (t !== n.data) n.data = t;
    } else if (n.nodeType === 1) {
      if (n.title && /Ctrl|PC/.test(n.title) && !n.closest("[data-id]")) { const t = say(n.title); if (t !== n.title) n.title = t; }
      n.childNodes.forEach(fix);
    }
  };
  new MutationObserver((all) => {
    for (const m of all) {
      if (m.type === "childList") m.addedNodes.forEach(fix);
      else fix(m.target);
    }
  }).observe(document.documentElement, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ["title"] });
  fix(document.documentElement);
}
