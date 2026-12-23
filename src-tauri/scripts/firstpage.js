// The first page of a tab that another page opened: WebView2 loses what Seek's
// scripts send from there. So they send it here, and Seek waits at the other end
// (webview2.rs listen_first_page): the promise it holds ends with the next message.
(function () {
  const wv = window.chrome && chrome.webview;
  if (!wv || "__seekLine" in window) return;
  const waiting = [];
  let give = null;
  const take = () => JSON.stringify({ at: location.href, m: waiting.splice(0) });
  Object.defineProperty(wv, "postMessage", { configurable: true, value: (m) => {
    waiting.push(typeof m === "string" ? m : JSON.stringify(m));
    if (waiting.length > 50) waiting.shift();
    if (give) { const g = give; give = null; g(take()); }
  } });
  Object.defineProperty(window, "__seekLine", { value: () => new Promise((ok) => { if (waiting.length) ok(take()); else give = ok; }) });
})();
