const site = document.getElementById("site"), text = document.getElementById("text"), list = document.getElementById("list"), others = document.getElementById("others");
const key = (host) => `note:${host}`;
let host = "";
function show(h, note) {
  host = h;
  site.textContent = h;
  text.value = note || "";
}
// Written down at each letter: the popup can be closed at any moment.
text.addEventListener("input", () => {
  if (!host) return;
  if (text.value.trim()) chrome.storage.local.set({ [key(host)]: text.value });
  else chrome.storage.local.remove(key(host));
});
(async () => {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  let here = "";
  try {
    const url = new URL(tab.url);
    if (/^https?:$/.test(url.protocol)) here = url.hostname.replace(/^www\./, "");
  } catch { /* a page without an address */ }
  const all = await chrome.storage.local.get(null);
  if (here) show(here, all[key(here)]);
  else {
    text.disabled = true;
    text.placeholder = "Open a website first.";
  }
  const rest = Object.keys(all).filter((k) => k.startsWith("note:") && k !== key(here)).sort();
  others.hidden = !rest.length;
  for (const k of rest) {
    const b = document.createElement("button");
    b.textContent = k.slice(5);
    b.addEventListener("click", async () => {
      text.disabled = false;
      show(k.slice(5), (await chrome.storage.local.get(k))[k]);
      text.focus();
    });
    list.append(b);
  }
  text.focus();
})();
