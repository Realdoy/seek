// Seek's interface: the column and the field. It never touches a page; it
// asks the app (Rust) and redraws when told the tabs changed.
const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

const field = document.getElementById("field");
const pins = document.getElementById("pins");
const list = document.getElementById("tabs");
const summary = document.getElementById("summary");

let state = { tabs: [], active: null };
// "edit" changes the tab in front; "new" opens a new tab.
let mode = "edit";

function activeTab() {
  return state.tabs.find((t) => t.id === state.active) || null;
}

function name(tab) {
  if (tab.title && tab.title !== tab.url) return tab.title;
  try { return new URL(tab.url).hostname.replace(/^www\./, ""); } catch { return tab.url; }
}

function row(tab) {
  const li = document.createElement("li");
  li.className = "tab" + (tab.id === state.active ? " active" : "");
  li.dataset.state = tab.state;
  li.title = tab.url;

  const dot = document.createElement("span");
  dot.className = "dot";
  const title = document.createElement("span");
  title.className = "title";
  title.textContent = name(tab);
  const close = document.createElement("button");
  close.className = "close";
  close.setAttribute("aria-label", "Close tab");
  close.textContent = "×";

  li.append(dot, title, close);
  li.addEventListener("click", (e) => {
    if (e.target === close) invoke("close_tab", { id: tab.id });
    else invoke("select_tab", { id: tab.id });
  });
  li.addEventListener("auxclick", (e) => {
    if (e.button === 1) invoke("close_tab", { id: tab.id });
  });
  // Right-click pins or unpins. A real menu comes in Phase 1.
  li.addEventListener("contextmenu", (e) => {
    e.preventDefault();
    invoke("toggle_pin", { id: tab.id });
  });
  return li;
}

function draw() {
  pins.replaceChildren(...state.tabs.filter((t) => t.pinned).map(row));
  list.replaceChildren(...state.tabs.filter((t) => !t.pinned).map(row));
  const count = (s) => state.tabs.filter((t) => s.includes(t.state)).length;
  const awake = count(["awake", "hidden"]);
  const frozen = count(["suspended"]);
  const asleep = count(["asleep", "unloaded"]);
  summary.textContent = state.tabs.length ? `${awake} awake · ${frozen} frozen · ${asleep} asleep` : "";
  if (document.activeElement !== field) {
    const tab = activeTab();
    field.value = tab ? tab.url : "";
  }
}

function openField(newTab) {
  mode = newTab || !activeTab() ? "new" : "edit";
  field.value = mode === "new" ? "" : activeTab().url;
  field.focus();
  field.select();
}

field.addEventListener("focus", () => {
  if (mode !== "new") mode = "edit";
});
field.addEventListener("keydown", (e) => {
  if (e.key === "Enter") {
    const input = field.value.trim();
    if (!input) return;
    invoke(mode === "new" || !activeTab() ? "open_url" : "navigate", { input });
    mode = "edit";
    field.blur();
  } else if (e.key === "Escape") {
    mode = "edit";
    field.blur();
    draw();
    invoke("focus_page");
  }
});
field.addEventListener("blur", () => { mode = "edit"; });

document.getElementById("new").addEventListener("click", () => openField(true));
document.getElementById("back").addEventListener("click", () => invoke("go", { to: "back" }));
document.getElementById("forward").addEventListener("click", () => invoke("go", { to: "forward" }));
document.getElementById("reload").addEventListener("click", () => invoke("go", { to: "reload" }));

// The same shortcuts as in a page (see webview2.rs), for when the column has the keyboard.
document.addEventListener("keydown", (e) => {
  const tab = activeTab();
  if (e.ctrlKey && !e.altKey) {
    const k = e.key.toLowerCase();
    if (k === "t" && e.shiftKey) invoke("reopen_closed");
    else if (k === "t") openField(true);
    else if (k === "l") openField(false);
    else if (k === "w" && tab) invoke("close_tab", { id: tab.id });
    else if (e.key === "Tab" && state.tabs.length) {
      const i = state.tabs.findIndex((t) => t.id === state.active);
      const n = state.tabs.length;
      invoke("select_tab", { id: state.tabs[(i + (e.shiftKey ? n - 1 : 1)) % n].id });
    } else return;
    e.preventDefault();
  } else if (e.altKey && e.key === "ArrowLeft") invoke("go", { to: "back" });
  else if (e.altKey && e.key === "ArrowRight") invoke("go", { to: "forward" });
  else if (e.key === "F5") invoke("go", { to: "reload" });
});

listen("tabs", (e) => { state = e.payload; draw(); });
listen("focus-field", (e) => openField(e.payload));
invoke("snapshot").then((s) => {
  state = s;
  draw();
  if (!state.tabs.length) openField(true);
});
