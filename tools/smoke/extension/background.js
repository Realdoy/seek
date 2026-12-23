// Answers the page's part, and opens the options page when asked.
chrome.runtime.onMessage.addListener((m, from, answer) => {
  (async () => {
    if (m === "options") {
      const t = await chrome.tabs.create({ url: chrome.runtime.getURL("options.html") });
      return answer({ opened: typeof t?.id });
    }
    await chrome.storage.local.set({ word: "kept" });
    const all = await chrome.tabs.query({});
    const [active] = await chrome.tabs.query({ active: true, currentWindow: true });
    answer({ tabs: all.length, active: active?.title, me: from.tab?.id === active?.id, word: (await chrome.storage.local.get("word")).word });
  })().catch((e) => answer({ error: String(e) }));
  return true;
});
