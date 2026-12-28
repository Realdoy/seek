// A stand-in for the app behind Seek's interface: logs every call, answers enough of them.
(() => {
  const log = (window.__log = []);
  const handlers = (window.__on = {});
  const settings = (window.__settings = {
    theme: "light", layout: "side", columnWidth: 260, density: "comfortable", newTabLook: "plain", onboardingDone: "99",
    askedDefault: true, showShortcuts: true, tabPreviews: false, pageZoom: 100, hiddenParts: [], toolbarTop: [], toolbarBottom: [],
  });
  const tab = (id, title) => ({ id, title, url: `https://site${id}.example/`, space: 1, state: id === 1 ? "awake" : "hidden", favicon: "" });
  const state = (window.__state = {
    tabs: [tab(1, "First page"), tab(2, "Second page")], spaces: [{ id: 1, name: "Personal", color: "#5b6cff", icon: "" }],
    activeSpace: 1, active: 1, blocked: 0, window: "main", windows: ["main"], groups: [],
  });
  window.__emit = (ev, payload) => (handlers[ev] || []).forEach((f) => f({ payload }));
  const answers = window.__answers = { // a test may put its own in
    get_settings: () => ({ ...settings }),
    set_settings: ({ patch }) => ({ ...Object.assign(settings, patch) }),
    snapshot: () => JSON.parse(JSON.stringify(state)),
    page_area: () => window.__area || [260, 8, innerWidth - 268, innerHeight - 16],
    keys_get: () => ({ rows: [{ id: "new-tab", label: "New tab", group: "Tabs", keys: ["Ctrl+T"] }, { id: "close-tab", label: "Close tab", group: "Tabs", keys: ["Ctrl+W"] }], fixed: [], map: { [84 | (1 << 8)]: "new-tab", [188 | (1 << 8)]: "settings" } }),
    profiles: () => ({ current: "main", list: [{ id: "main", name: "Personal", color: "#5b6cff", icon: "" }, { id: "w", name: "Work", color: "#30a46c", icon: "" }] }),
    profile_look: () => ({ theme: "system", newTabLook: "gradient", wallpaper: null }),
    select_tab: ({ id }) => { state.active = id; setTimeout(() => __emit("tabs", answers.snapshot()), 10); },
    passwords_list: () => [], passwords_never: () => [], vault_status: () => ({ connected: false }), cards_list: () => [], extensions_list: () => [{ id: "x", name: "uBlock", enabled: true, hasPopup: true, access: ["Read pages"] }],
    downloads_list: () => [], history: () => [{ url: "https://a.example/", title: "A", last: 1 }], bookmarks: () => [], readlist: () => [],
    shortcuts_get: () => ({ list: [] }), sites: () => ({}), suggest: () => [{ kind: "tab", tabId: 2, title: "Second page", url: "https://site2.example/" }], power_saving: () => false,
    selected_text: () => "some selected words", update_status: () => ({}), spotify_status: () => ({}), sync_status: () => ({}),
    permissions_list: () => ({ sites: [{ origin: "https://a-long-site-name.example", space: "", kind: "camera", value: "allow", saved: true }], agents: [{ name: "Claude", rules: [{ origin: "*", cap: "read", value: "allow", saved: true }] }], spaces: {} }), routines_list: () => [], agents_status: () => [], ai_choices: () => ({ list: [], chosen: "" }), import_sources: () => [],
    default_browser_status: () => ({}), passwords_count: () => 0, claude_app_connected: () => false, find_tabs: ({ query }) => ({ tabs: state.tabs.filter((x) => (x.title + " " + x.url).toLowerCase().includes(query.toLowerCase())).map((x) => ({ ...x, window: 1 })), bookmarks: [], history: [] }),
  };
  window.__TAURI__ = {
    core: { invoke: (cmd, args = {}) => { log.push({ cmd, args, at: performance.now() }); return new Promise((ok) => setTimeout(ok, 1)).then(() => (answers[cmd] ? answers[cmd](args) : null)); } },
    webview: { getCurrentWebview: () => ({ listen: (ev, fn) => { (handlers[ev] ||= []).push(fn); return Promise.resolve(() => {}); } }) },
  };
})();
