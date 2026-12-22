// What WebView2 does by itself and WebKit leaves to the browser (Linux, the
// Mac): Ctrl+click or a middle click on a link opens it in a new tab.
(function () {
  if (window.__seekLinks || !window.chrome || !chrome.webview) return;
  Object.defineProperty(window, "__seekLinks", { value: true });
  const wv = chrome.webview;
  function open(e) {
    if (!e.isTrusted || e.defaultPrevented || !(e.button === 1 || (e.button === 0 && (e.ctrlKey || e.metaKey)))) return;
    // The link can be inside a web component.
    const a = e.composedPath().find((n) => n.nodeType === 1 && /^(a|area)$/i.test(n.localName) && n.href);
    if (!a) return;
    const url = new URL(typeof a.href === "string" ? a.href : a.href.baseVal, document.baseURI).href;
    if (!/^(https?|file):/.test(url)) return;
    e.preventDefault();
    wv.postMessage(JSON.stringify({ seek: "newtab", url }));
  }
  // Last of all, so a page that handles the click itself comes first.
  addEventListener("click", open);
  addEventListener("auxclick", open);
})();
