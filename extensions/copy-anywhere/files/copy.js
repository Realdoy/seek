// Only where you said so (the popup): elsewhere it does nothing.
let on = false;
const style = document.createElement("style");
style.textContent = "*, *::before, *::after { -webkit-user-select: text !important; user-select: text !important; }";
function set(sites) {
  on = sites.includes(location.hostname);
  if (on) (document.head || document.documentElement).append(style);
  else style.remove();
}
// The page doesn't get to hear these, so it can't say no.
for (const e of ["selectstart", "copy", "cut", "contextmenu", "dragstart"]) {
  window.addEventListener(e, (x) => { if (on) x.stopImmediatePropagation(); }, true);
}
chrome.storage.local.get({ sites: [] }).then((s) => set(s.sites));
chrome.storage.onChanged.addListener((c) => c.sites && set(c.sites.newValue || []));
