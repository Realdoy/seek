const say = (t) => document.body.append(Object.assign(document.createElement("p"), { textContent: t }));
say("content script here, " + chrome.runtime.getURL("x"));
setTimeout(async () => {
  say("background says " + JSON.stringify(await chrome.runtime.sendMessage("hello")));
  if (location.hash === "#options") say("options " + JSON.stringify(await chrome.runtime.sendMessage("options")));
}, 1500);
