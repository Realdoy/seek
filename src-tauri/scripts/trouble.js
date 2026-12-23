// "Website broken?" (trouble.rs): notes the page's script errors, and files that
// don't load, for the diagnosis you can copy. Only on a tab where you asked.
(function () {
  if (window.top !== window || "__seekTrouble" in window) return;
  const seen = new Map();
  const note = (kind, text, from) => {
    const key = JSON.stringify([kind, String(text).slice(0, 300), String(from || "")]);
    if (seen.has(key) || seen.size < 40) seen.set(key, (seen.get(key) || 0) + 1);
  };
  Object.defineProperty(window, "__seekTrouble", { value: () => [...seen].map(([k, n]) => [...JSON.parse(k), n]) });
  addEventListener("error", (e) => {
    const t = e.target;
    if (t && t !== window && t.localName) note("file", t.localName, t.src || t.href);
    else note("script", e.message, e.filename);
  }, true);
  addEventListener("unhandledrejection", (e) => note("script", (e.reason && e.reason.message) || e.reason, ""));
  addEventListener("securitypolicyviolation", (e) => note("rule", e.effectiveDirective, e.blockedURI));
})();
