const site = document.getElementById("site"), on = document.getElementById("on");
(async () => {
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  let host = "";
  try {
    const url = new URL(tab.url);
    if (/^https?:$/.test(url.protocol)) host = url.hostname;
  } catch { /* a page without an address */ }
  if (!host) return void (site.textContent = "Open a website first.");
  site.textContent = host;
  on.disabled = false;
  const show = (yes) => {
    on.setAttribute("aria-pressed", String(yes));
    on.textContent = yes ? "Copying is allowed here" : "Allow copying here";
  };
  const read = async () => (await chrome.storage.local.get({ sites: [] })).sites;
  show((await read()).includes(host));
  on.addEventListener("click", async () => {
    const sites = await read(), yes = !sites.includes(host);
    await chrome.storage.local.set({ sites: yes ? [...sites, host] : sites.filter((s) => s !== host) });
    show(yes);
  });
})();
