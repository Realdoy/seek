// Puts one of Seek's stylesheets on the page (or takes it off again, with no text).
// A site may allow only its own <style>s (its Content-Security-Policy): there it
// goes in as a sheet made by script, which those rules don't cover. Not everywhere,
// because sites that set such sheets themselves throw out everyone else's.
(function (id, text) {
  if (!("__seekCss" in window)) Object.defineProperty(window, "__seekCss", { value: {} });
  const made = window.__seekCss;
  const drop = (sheet) => { document.adoptedStyleSheets = document.adoptedStyleSheets.filter((s) => s !== sheet); };
  const old = document.getElementById(id);
  if (old) old.remove();
  if (made[id]) { drop(made[id]); delete made[id]; }
  if (!text) return;
  const s = document.createElement("style");
  s.id = id;
  s.textContent = text;
  (document.head || document.documentElement).appendChild(s);
  if (s.sheet) return;
  s.remove();
  const sheet = (made[id] = new CSSStyleSheet());
  sheet.replaceSync(text);
  const put = () => {
    if (made[id] === sheet && !document.adoptedStyleSheets.includes(sheet)) document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
  };
  put();
  if (document.readyState !== "complete") addEventListener("load", put, { once: true });
})
