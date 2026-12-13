// Shortcut tiles, saved passwords and cards, the "save password?" and
// "default browser?" cards in the column, and the Settings pages for them.
(function () {
  const { invoke } = window.__TAURI__.core;
  const listen = (ev, fn) => window.__TAURI__.webview.getCurrentWebview().listen(ev, fn);
  const { el, esc, hostOf } = Seek;
  const $ = (s, e = document) => e.querySelector(s);

  // ------------------------------------------------------------ shortcut tiles
  Seek.pages = {}; // Settings pages defined in this file (filled in below)
  Seek.tiles = { custom: false, list: [] };
  let saveTilesHook = null; // the Settings page's list, while it's open
  async function loadTiles() {
    Seek.tiles = await invoke("shortcuts_get");
    drawEmptyTiles();
  }
  // "Most visited" tiles change as you browse: fetch them again when they show.
  Seek.reloadTiles = async function () {
    if (Seek.tiles.custom) return;
    await loadTiles();
    const row = $(".palette .tiles");
    if (row) Seek.tilesInto(row, row._open);
  };
  // A name for a tile: its title, unless that's just an address ("https://www.ikea.com/de/..."),
  // then the site's name ("Ikea").
  function tileName(t) {
    const title = (t.title || "").trim();
    if (title && !/^(https?:\/\/|www\.)/i.test(title)) return title;
    const host = hostOf(t.url) || t.url;
    if (/^[\d.]+$/.test(host) || host === "localhost") return host;
    const parts = host.split(".");
    const core = parts.length > 2 && parts[parts.length - 2].length <= 3 ? parts[parts.length - 3] : parts[parts.length - 2] || parts[0];
    return core ? core[0].toUpperCase() + core.slice(1) : host;
  }
  Seek.tileName = tileName;
  function tileIcon(url, title) {
    const host = hostOf(url);
    const letter = esc((title || host || "?")[0].toUpperCase());
    // Local devices (router, NAS) and plain-http sites rarely have a fetchable icon: a letter tile.
    const local = !host || /^[\d.]+$/.test(host) || host === "localhost" || /\.(local|lan|home|fritz\.box)$/i.test(host) || host === "fritz.box";
    if (!/^https:/.test(url) || local) return `<span class="letter">${letter}</span>`;
    return `<img src="https://${esc(host)}/favicon.ico" alt="" data-letter="${letter}">`;
  }
  async function saveTiles(list) {
    Seek.tiles = await invoke("shortcuts_set", { list });
    drawEmptyTiles();
    if (saveTilesHook && $(".panel")) saveTilesHook();
    if (Seek.overlayOpen === "palette") {
      const row = $(".palette .tiles");
      if (row) Seek.tilesInto(row, row._open);
    }
  }
  function editTile(index, x, y) {
    const t = index == null ? { title: "", url: "" } : Seek.tiles.list[index];
    const name = el("input", "text-in");
    name.placeholder = "Name";
    name.value = t.title;
    const url = el("input", "text-in");
    url.placeholder = "Address, like youtube.com";
    url.value = t.url;
    const done = () => {
      if (!url.value.trim()) return;
      const list = Seek.tiles.list.slice();
      const item = { title: name.value.trim(), url: url.value.trim() };
      if (index == null) list.push(item); else list[index] = item;
      Seek.closeMenu();
      saveTiles(list);
    };
    [name, url].forEach((i) => i.addEventListener("keydown", (e) => { if (e.key === "Enter") done(); }));
    Seek.openMenu([
      { custom: el("div", "menu-title", index == null ? "Add shortcut" : "Edit shortcut") },
      { custom: name }, { custom: url },
      { label: "Save", icon: "check", run: done },
    ], x, y);
    setTimeout(() => (index == null ? url : name).focus(), 0);
  }
  /** Draws the tiles into `box`; `open(url)` runs on a click. */
  Seek.tilesInto = function (box, open) {
    box._open = open;
    box.replaceChildren();
    Seek.tiles.list.forEach((t, n) => {
      const name = tileName(t);
      const b = el("button", "tile", `<span class="ti">${tileIcon(t.url, name)}</span><span class="tt">${esc(name)}</span>`);
      b.title = `${t.title}\n${t.url}`;
      b.addEventListener("click", () => open(t.url));
      b.addEventListener("auxclick", (e) => { if (e.button === 1) invoke("open_url", { input: t.url, background: true }); });
      b.addEventListener("contextmenu", (e) => {
        e.preventDefault();
        Seek.openMenu([
          { label: "Open in a new tab", icon: "tab", run: () => invoke("open_url", { input: t.url, background: true }) },
          { label: "Edit", icon: "edit", run: () => editTile(n, e.clientX, e.clientY) },
          { label: "Remove", icon: "trash", danger: true, run: () => saveTiles(Seek.tiles.list.filter((_, i) => i !== n)) },
        ], e.clientX, e.clientY);
      });
      box.append(b);
    });
    if (Seek.tiles.list.length < 20) {
      const add = el("button", "tile add", `<span class="ti">${icon("plus", 18)}</span><span class="tt">Add shortcut</span>`);
      add.addEventListener("click", (e) => editTile(null, e.clientX, e.clientY));
      box.append(add);
    }
  };
  function drawEmptyTiles() {
    const box = $("#tiles");
    box.style.display = Seek.settings.showShortcuts === false ? "none" : "";
    Seek.tilesInto(box, (url) => invoke("open_url", { input: url }));
  }

  // ------------------------------------------------------------ passwords: key button
  let pwList = [];
  Seek.refreshPw = async function () {
    pwList = await invoke("passwords_list");
    Seek.draw();
  };
  // Passwords changed in the Settings window: the key button here follows.
  window.addEventListener("focus", () => { if (!Seek.windowed) Seek.refreshPw(); });
  const near = (a, b) => a === b || a.endsWith("." + b) || b.endsWith("." + a);
  function loginsFor(url) {
    if (!/^https:/.test(url || "")) return [];
    const host = hostOf(url);
    return host ? pwList.filter((l) => near(l.host, host)) : [];
  }
  Seek.keyMenu = function (x, y) {
    const t = Seek.activeTab();
    if (!t) return;
    const mine = loginsFor(t.url);
    Seek.openMenu([
      { custom: el("div", "menu-title", "Fill in a saved password") },
      ...mine.map((l) => ({ label: l.user || "(no username)", icon: "user", run: async () => {
        try { await invoke("fill_login", { host: l.host, user: l.user }); invoke("focus_page"); } catch (e) { Seek.toast(String(e)); }
      } })),
      "-",
      { label: "Manage passwords", icon: "key", run: () => Seek.openPanel("settings", "passwords", hostOf(t.url)) },
    ], x, y);
  };

  // ------------------------------------------------------------ cards: card button
  const cardTabs = new Map(); // tab id -> host where card fields were seen
  let cardList = [];
  async function refreshCards() { cardList = await invoke("cards_list"); }
  Seek.cardMenu = async function (x, y) {
    await refreshCards();
    Seek.openMenu([
      { custom: el("div", "menu-title", "Fill in a saved card") },
      ...cardList.map((c) => ({ label: `${c.label}  ${c.exp}`, icon: "card", run: async () => {
        try { await invoke("fill_card", { id: c.id }); Seek.toast("Card filled in. Type the security code yourself."); invoke("focus_page"); }
        catch (e) { Seek.toast(String(e)); }
      } })),
      ...(cardList.length ? ["-"] : []),
      { label: cardList.length ? "Manage cards" : "Add a card…", icon: cardList.length ? "settings" : "plus", run: () => Seek.openPanel("settings", "cards") },
    ], x, y);
  };
  listen("cardfields", (e) => {
    cardTabs.set(e.payload.tabId, e.payload.host);
    Seek.draw();
  });

  // ------------------------------------------------------------ cards in the column
  const prompts = []; // { kind, tabId?, ... }
  function addPrompt(p) {
    const i = prompts.findIndex((x) => x.kind === p.kind && x.tabId === p.tabId);
    if (i >= 0) prompts.splice(i, 1);
    prompts.push(p);
    drawPrompts();
  }
  function dropPrompt(p) {
    const i = prompts.indexOf(p);
    if (i >= 0) prompts.splice(i, 1);
    drawPrompts();
  }
  function promptCard(p) {
    const c = el("div", "prompt");
    const actions = el("div", "acts");
    const btn = (text, cls, run) => { const b = el("button", "btn " + cls, esc(text)); b.addEventListener("click", run); actions.append(b); };
    const x = el("button", "ib x", icon("close", 13));
    x.title = "Not now";
    if (p.kind === "pw") {
      c.append(el("div", "pt", `${icon("key", 15)}<span>${p.update ? "Update" : "Save"} password for <b>${esc(p.host)}</b>?</span>`));
      if (p.user) c.append(el("div", "ps", esc(p.user)));
      btn(p.update ? "Update" : "Save", "primary", async () => { await invoke("password_answer", { tabId: p.tabId, action: "save" }); dropPrompt(p); Seek.refreshPw(); Seek.toast("Password saved in Seek"); });
      btn("Never here", "", async () => { await invoke("password_answer", { tabId: p.tabId, action: "never" }); dropPrompt(p); });
      x.addEventListener("click", () => { invoke("password_answer", { tabId: p.tabId, action: "dismiss" }); dropPrompt(p); });
    } else if (p.kind === "perm") {
      c.append(el("div", "pt", `${icon({ camera: "camera", microphone: "mic", location: "globe" }[p.perm] || "shield", 15)}<span><b>${esc(p.host)}</b> wants to ${esc(p.what)}</span>`));
      const rem = el("label", "check small");
      const cb = el("input");
      cb.type = "checkbox";
      cb.checked = true;
      rem.append(cb, el("span", "", "Remember for this site"));
      c.append(rem);
      const answer = (allow) => { invoke("permission_answer", { id: p.id, allow, remember: cb.checked }); dropPrompt(p); };
      btn("Allow", "primary", () => answer(true));
      btn("Block", "", () => answer(false));
      x.addEventListener("click", () => answer(false));
    } else if (p.kind === "update") {
      c.append(el("div", "pt", `${icon("download", 15)}<span>Seek ${esc(p.version)} is ready</span>`));
      c.append(el("div", "ps", "Your tabs come back after the restart."));
      btn("Restart to update", "primary", async () => {
        try { await invoke("update_install"); } catch (e) { Seek.toast(String(e)); }
      });
      x.addEventListener("click", () => dropPrompt(p));
    } else if (p.kind === "default") {
      c.append(el("div", "pt", `${icon("globe", 15)}<span>Make Seek your default browser?</span>`));
      c.append(el("div", "ps", "Links you click in other apps will open here."));
      btn("Yes", "primary", async () => {
        dropPrompt(p);
        try { await invoke("make_default_browser"); Seek.toast("In Windows' window, click \"Set default\""); } catch (e) { Seek.toast(String(e)); }
      });
      x.addEventListener("click", () => { Seek.ui.set({ askedDefault: true }); dropPrompt(p); });
      btn("Not now", "", () => { Seek.ui.set({ askedDefault: true }); dropPrompt(p); });
    } else if (p.kind === "claude-plugin") {
      c.append(el("div", "pt", `${icon("claude", 15)}<span>Get the Seek plugin for Claude?</span>`));
      c.append(el("div", "ps", "Optional: lets the Claude app use your tabs."));
      btn("Set it up", "primary", async () => {
        dropPrompt(p);
        try {
          await invoke("connect_claude_app");
          Seek.ui.set({ askedClaudePlugin: true });
          Seek.toast("Seek added to the Claude app. Quit Claude fully and open it again.");
        } catch (e) {
          // No Claude desktop app on this PC: the plugin lives there, so offer it.
          invoke("open_url", { input: "https://claude.ai/download" });
          Seek.toast("The plugin works in the Claude desktop app. Install it, then use Settings › Claude › Connect.");
        }
      });
      btn("Don't ask again", "", () => { Seek.ui.set({ askedClaudePlugin: true }); dropPrompt(p); });
      x.addEventListener("click", () => dropPrompt(p)); // not now: asks again next time Seek starts
    } else if (p.kind === "answer") {
      // What an agent asked from the command bar came back with.
      c.classList.add("agent", "answer");
      const who = esc(p.agent);
      const head = p.state === "started" ? `<span class="pulse"></span><span>Asked ${who}</span>`
        : p.state === "failed" ? `${icon("agent", 15)}<span>${who} couldn't finish</span>`
        : `${icon("agent", 15)}<span>${who} answered</span>`;
      c.append(el("div", "pt", head));
      c.append(el("div", "ps task", esc(p.task)));
      if (p.state === "started" && p.doing) c.append(el("div", "ps", esc(p.doing)));
      if (p.answer) {
        c.append(el("div", "answer-text", plainMarkdown(p.answer)));
        if (p.state === "done") btn("Copy", "", () => { navigator.clipboard.writeText(p.answer).catch(() => {}); Seek.toast("Copied"); });
        if (p.state === "done" && !Seek.routines.has(p.task)) btn("Save as routine", "", () => { Seek.routines.add(p.task, p.agentId); drawPrompts(true); Seek.toast("Saved. Type a word of it in the command bar to run it again."); });
      }
      if (p.tab != null && Seek.state.active !== p.tab) btn(p.state === "started" ? "Watch" : "Show pages", "", () => invoke("agent_watch", { tabId: p.tab }));
      if (p.state === "started") btn("Stop", "", () => invoke("agent_cancel"));
      x.title = "Close";
      x.addEventListener("click", () => dropPrompt(p));
    } else if (p.kind === "agent") {
      // What Claude is doing in Seek (control.rs): Watch / Take over / Stop.
      c.classList.add("agent", p.state);
      if (p.color) c.style.setProperty("--agent", p.color);
      const who = esc(p.agent || "Your agent");
      const ic = /^Claude/.test(p.agent || "") ? "claude" : "agent";
      const line = p.state === "working" ? `<span class="pulse"></span><span>${who} is working${p.ownSpace ? " in its space" : ""}</span>`
        : p.state === "stopped" ? `${icon(ic, 15)}<span>${who} is stopped in Seek</span>`
        : `${icon(ic, 15)}<span>${who} finished</span>`;
      c.append(el("div", "pt", line));
      const sub = p.state === "stopped" ? "Paused until you let it continue." : p.doing || p.title || "";
      if (sub) c.append(el("div", "ps", esc(sub)));
      const showing = p.tab != null && Seek.state.active === p.tab;
      if (p.state === "stopped") {
        btn("Let it continue", "primary", () => { invoke("agent_continue"); dropPrompt(p); });
        x.addEventListener("click", () => dropPrompt(p));
      } else {
        if (p.tab != null && !showing) btn(p.state === "working" ? "Watch" : "Show", p.state === "working" ? "" : "primary", () => invoke("agent_watch", { tabId: p.tab }));
        if (p.state === "working") {
          btn("Take over", "", () => invoke("agent_stop", { takeOver: true, tabId: p.tab }));
          btn("Stop", "", () => invoke("agent_stop", { takeOver: false, tabId: p.tab }));
        }
        x.title = "Hide";
        x.addEventListener("click", () => { agentHidden = p.state === "working"; dropPrompt(p); });
      }
    }
    c.append(actions, x);
    return c;
  }
  // Redrawn only when what it shows changes: the column redraws on every tab
  // update, and a card rebuilt under the pointer loses the click being made.
  let promptsKey = "";
  // Agents' answers: a little markdown made readable (bold, headings, lists,
  // tables as lines), everything else as plain text.
  function plainMarkdown(text) {
    return String(text).split("\n")
      .filter((l) => !/^\s*\|?\s*:?-{2,}/.test(l))
      .map((l) => {
        let h = esc(l.replace(/^\s*#{1,6}\s+/, "").replace(/^\s*[*]\s+/, "- "));
        if (/^\s*\|.*\|\s*$/.test(l)) h = h.trim().replace(/^\|\s*|\s*\|$/g, "").split(/\s*\|\s*/).join(" · ");
        return h.replace(/\*\*(.+?)\*\*/g, "<b>$1</b>").replace(/`([^`]+)`/g, "$1");
      }).join("\n");
  }
  function drawPrompts(force) {
    const active = Seek.state.active;
    const shown = prompts.filter((p) => p.tabId == null || p.tabId === active).slice(-2);
    const key = JSON.stringify(shown) + "|" + active;
    if (!force && key === promptsKey && $("#prompts").childElementCount === shown.length) return;
    promptsKey = key;
    for (const box of [$("#prompts"), $("#t-prompts")]) box.replaceChildren(...shown.map(promptCard));
  }
  listen("pwsave", (e) => addPrompt({ kind: "pw", ...e.payload }));
  // A task asked from the command bar gets one card: the agent's steps show
  // on it while it works, then its answer.
  let asking = null;
  listen("agent-answer", (e) => {
    if (Seek.windowed) return;
    const a = e.payload || {};
    const old = prompts.find((p) => p.kind === "answer");
    asking = a.state === "started" ? a.agent : null;
    const step = prompts.find((p) => p.kind === "agent" && p.agent === a.agent);
    if (step && a.state !== "started") dropPrompt(step);
    addPrompt({ kind: "answer", tabId: null, tab: a.state === "started" ? null : old?.tab ?? null, ...a });
  });
  // Routines: tasks you saved from an agent's answer, run again with one pick in
  // the command bar (kept in this PC's interface storage).
  Seek.routines = {
    list() { try { return JSON.parse(localStorage.getItem("seek.routines") || "[]"); } catch { return []; } },
    save(l) { localStorage.setItem("seek.routines", JSON.stringify(l)); },
    has(task) { return this.list().some((r) => r.task === task); },
    add(task, agent) { const l = this.list().filter((r) => r.task !== task); l.unshift({ task, agent: agent || "", saved: Date.now() }); this.save(l.slice(0, 50)); },
    remove(task) { this.save(this.list().filter((r) => r.task !== task)); },
    run(r) { return invoke("agent_ask", { task: r.task, agent: r.agent || null }).catch((e) => Seek.toast(String(e))); },
  };
  // Agents the command bar can ask (Claude Code, Codex), found once per run.
  let runners = [];
  invoke("agent_runners").then((r) => { runners = r || []; }).catch(() => {});
  Seek.askRunner = () => runners.find((r) => r.id === Seek.settings.askAgent) || runners[0] || null;
  Seek.runners = () => runners;
  // An AI agent at work (control.rs). The card follows each step; "finished" goes
  // away by itself after a while. Hidden while working stays hidden until
  // Claude's next task.
  let agentHidden = false, agentTimer = 0;
  listen("agent", (e) => {
    if (Seek.windowed) return;
    const a = e.payload || {};
    // The command-bar task's own agent: its card follows along instead.
    const task = asking && a.agent === asking && prompts.find((p) => p.kind === "answer" && p.state === "started");
    if (task) {
      if (a.working) { task.doing = a.doing || task.doing; if (a.tabId != null) task.tab = a.tabId; drawPrompts(); }
      return;
    }
    const old = prompts.find((p) => p.kind === "agent");
    clearTimeout(agentTimer);
    if (a.gone) { if (old) dropPrompt(old); return; }
    const state = a.stopped ? "stopped" : a.working ? "working" : "done";
    if (state === "working" && agentHidden) return;
    if (state !== "working") agentHidden = false;
    if (state === "done" && !old) return;
    const p = { kind: "agent", tabId: null, state, tab: a.tabId ?? old?.tab ?? null, doing: a.doing || (state === "working" ? old?.doing : ""), title: a.title || old?.title || "", ownSpace: a.ownSpace ?? old?.ownSpace, agent: a.agent || old?.agent || "", color: a.color || old?.color || "" };
    if (old && state === "working" && old.state === "working") {
      // Same card, new step: redraw it in place.
      Object.assign(old, p);
      drawPrompts();
    } else addPrompt(p);
    if (state === "done") agentTimer = setTimeout(() => { const q = prompts.find((x) => x.kind === "agent" && x.state === "done"); if (q) dropPrompt(q); }, 20000);
  });
  listen("update-ready", (e) => addPrompt({ kind: "update", tabId: null, version: e.payload.version }));

  // Claude open in Seek: once per run, a quiet card suggests the Seek plugin for
  // the Claude app. Never blocks Claude; skipped when it's already set up.
  let pluginAsked = false;
  const prevOnState = Seek.onState;
  Seek.onState = function () {
    if (prevOnState) prevOnState();
    if (pluginAsked || Seek.windowed || Seek.settings.askedClaudePlugin) return;
    const st = Seek.state;
    const open = st && st.tabs.some((t) => !t.private && t.space === st.activeSpace && t.state === "awake" && /(^|\.)claude\.ai$/.test(hostOf(t.url)));
    if (!open) return;
    pluginAsked = true;
    invoke("claude_app_connected").then((on) => {
      if (on && Seek.settings.claudeControl) Seek.ui.set({ askedClaudePlugin: true });
      else addPrompt({ kind: "claude-plugin", tabId: null });
    }).catch(() => {});
  };

  // ------------------------------------------------------------ downloads
  let dlList = [];
  const size = (b) => (b >= 1e9 ? (b / 1e9).toFixed(1) + " GB" : b >= 1e6 ? (b / 1e6).toFixed(1) + " MB" : b >= 1e3 ? Math.round(b / 1e3) + " KB" : b + " B");
  let dlSeen = new Set(), dlDrawPage = null;
  function drawDlButton() {
    const b = $("#dl");
    if (!b) return;
    const active = dlList.filter((d) => d.state === "in_progress");
    const recent = dlList.some((d) => d.started > Seek.startedAt);
    b.hidden = !active.length && !recent;
    const pct = active.length ? Math.round(100 * active.reduce((a, d) => a + d.received, 0) / Math.max(1, active.reduce((a, d) => a + (d.total || 0), 0))) : 100;
    b.innerHTML = icon("download", 15) + (active.length ? `<svg class="ring" viewBox="0 0 36 36"><circle cx="18" cy="18" r="16" pathLength="100" stroke-dasharray="${pct} 100"/></svg>` : "");
    b.classList.toggle("busy", !!active.length);
    b.title = active.length ? `Downloading ${active.length} file${active.length > 1 ? "s" : ""}… (Ctrl+Shift+J)` : "Downloads (Ctrl+Shift+J)";
  }
  Seek.startedAt = Math.floor(Date.now() / 1000);
  function onDownloads(list) {
    for (const d of list) {
      const key = d.id + d.state;
      if (dlSeen.has(key)) continue;
      const fresh = d.started >= Seek.startedAt;
      if (fresh && d.state === "in_progress" && !Seek.windowed) Seek.toast(`Downloading ${d.name}`);
      if (fresh && d.state === "done" && dlSeen.size && !Seek.windowed) Seek.toast(`Downloaded ${d.name}`);
      dlSeen.add(key);
    }
    dlList = list;
    drawDlButton();
    if (dlDrawPage && $(".panel")) dlDrawPage();
  }
  listen("downloads", (e) => onDownloads(e.payload));
  invoke("downloads_list").then((l) => { l.forEach((d) => dlSeen.add(d.id + d.state)); onDownloads(l); });
  $("#dl") && $("#dl").addEventListener("click", () => Seek.openPanel("downloads"));

  Seek.pages.downloads = function (body) {
    const { head, group, opt, toggle } = U();
    const list = el("div", "list-rows");
    const clear = el("button", "btn", "Clear list");
    clear.addEventListener("click", () => invoke("downloads_clear"));
    const top = el("div", "opt");
    top.append(el("small", "", "Clearing the list keeps the files."), el("div"));
    top.lastChild.append(clear);
    body.append(
      head("Downloads", "Files you downloaded in Seek. Ctrl+Shift+J opens this page."),
      group("", opt("Ask where to save each file", "Off: files go to your Downloads folder.", toggle("askWhereToSave"))),
      group("", top, list),
    );
    function row(d) {
      const pct = d.total ? Math.min(100, Math.round((100 * d.received) / d.total)) : 0;
      const status = d.state === "in_progress" ? (d.total ? `${size(d.received)} of ${size(d.total)}` : size(d.received))
        : d.state === "done" ? size(d.received || d.total) : d.state === "cancelled" ? "Cancelled" : "Failed";
      const r = el("div", "lrow dl " + d.state, `<span class="fav">${icon(d.state === "done" ? "download" : d.state === "in_progress" ? "download" : "close", 16)}</span>
        <span class="t"><span class="n">${esc(d.name)}</span>${d.state === "in_progress" ? `<span class="bar"><i style="width:${pct}%"></i></span>` : ""}</span>
        <span class="u">${esc(status)}</span>`);
      r.title = d.url;
      const add = (ic, title, run) => { const b = el("button", "ib", icon(ic, 14)); b.title = title; b.style.visibility = "visible"; b.addEventListener("click", (e) => { e.stopPropagation(); run(); }); r.append(b); };
      if (d.state === "in_progress") add("close", "Cancel", () => invoke("download_cancel", { id: d.id }));
      else {
        if (d.state === "done") add("arrowright", "Open", () => invoke("download_open", { id: d.id }).catch((e) => Seek.toast(String(e))));
        add("folder", "Show in folder", () => invoke("download_show", { id: d.id }));
        add("trash", "Remove from list", () => invoke("download_remove", { id: d.id }));
      }
      if (d.state === "done") r.addEventListener("dblclick", () => invoke("download_open", { id: d.id }));
      return r;
    }
    dlDrawPage = () => {
      list.replaceChildren(...dlList.map(row));
      if (!dlList.length) list.append(el("p", "lead", "Nothing downloaded yet."));
    };
    dlDrawPage();
  };

  // ------------------------------------------------------------ site permissions
  const mediaTabs = new Map(); // tab id -> host where camera/mic was allowed
  listen("permission", (e) => addPrompt({ ...e.payload, perm: e.payload.kind, kind: "perm" }));
  listen("media", (e) => { mediaTabs.set(e.payload.tabId, e.payload.host); Seek.draw(); });

  // ------------------------------------------------------------ extensions
  let extList = [];
  async function refreshExts() {
    try { extList = await invoke("extensions_list"); } catch { extList = []; }
    const b = $("#exts");
    if (b) b.hidden = Seek.windowed || !extList.some((x) => x.enabled && (x.hasPopup || x.hasOptions));
  }
  $("#exts") && $("#exts").addEventListener("click", (e) => {
    const r = e.currentTarget.getBoundingClientRect();
    Seek.openMenu([
      { custom: el("div", "menu-title", "Extensions") },
      ...extList.filter((x) => x.enabled && (x.hasPopup || x.hasOptions)).map((x) => ({
        label: x.name, icon: "puzzle", run: () => invoke("extension_open", { id: x.id, page: x.hasPopup ? "popup" : "options" }).catch((err) => Seek.toast(String(err))),
      })),
      "-",
      { label: "Manage extensions", icon: "settings", run: () => Seek.openPanel("settings", "extensions") },
    ], r.left, r.top - 8);
  });

  Seek.pages.extensions = async function (body) {
    const { head, group } = U();
    const input = el("input", "text-in");
    input.placeholder = "Paste a Chrome Web Store link or extension ID";
    input.style.flex = "1";
    const add = el("button", "btn primary", "Add");
    const msg = el("small");
    const addRow = el("div", "opt");
    addRow.style.gap = "8px";
    addRow.append(input, add);
    const list = el("div", "list-rows");
    body.append(
      head("Extensions", "Chrome extensions, run by WebView2. Many work; some only partly, because WebView2 doesn't have every Chrome extension feature. Each one uses a little extra memory."),
      group("Add an extension", addRow, msg),
      group("Installed", list),
    );
    async function go() {
      if (!input.value.trim()) return;
      add.disabled = true;
      add.textContent = "Adding…";
      msg.textContent = "";
      try {
        const x = await invoke("extension_add", { input: input.value });
        msg.textContent = `Added ${x.name}.` + (x.hasPopup ? " Click the puzzle button at the bottom of the column to open it." : "");
        input.value = "";
      } catch (e) { msg.textContent = String(e); }
      add.disabled = false;
      add.textContent = "Add";
      draw();
    }
    add.addEventListener("click", go);
    input.addEventListener("keydown", (e) => { if (e.key === "Enter") go(); });
    async function draw() {
      await refreshExts();
      list.replaceChildren(...extList.map((x) => {
        const r = el("div", "lrow", `<span class="fav">${icon("puzzle", 16)}</span><span class="t">${esc(x.name)}</span><span class="u">${esc(x.version ? "v" + x.version : "")}</span>`);
        const sw = el("button", "switch" + (x.enabled ? " on" : ""));
        sw.title = x.enabled ? "Turn off" : "Turn on";
        sw.addEventListener("click", async () => { await invoke("extension_enable", { id: x.id, on: !x.enabled }); draw(); });
        const btns = [];
        if (x.hasPopup) btns.push(["arrowright", "Open", () => invoke("extension_open", { id: x.id, page: "popup" })]);
        if (x.hasOptions) btns.push(["settings", "Options", () => invoke("extension_open", { id: x.id, page: "options" })]);
        btns.push(["trash", "Remove", async () => { if (confirm(`Remove ${x.name}?`)) { await invoke("extension_remove", { id: x.id }); draw(); } }]);
        for (const [ic, t, run] of btns) {
          const b = el("button", "ib", icon(ic, 14));
          b.title = t;
          b.style.visibility = "visible";
          b.addEventListener("click", () => Promise.resolve(run()).catch((e) => Seek.toast(String(e))));
          r.append(b);
        }
        r.append(sw);
        return r;
      }));
      if (!extList.length) list.append(el("p", "lead", "None yet. Try uBlock Origin Lite: chromewebstore.google.com/detail/ddkjiahejlhfcafbddmgiahcphecmpfh"));
    }
    draw();
  };

  Seek.pages.music = function (body) {
    const { head, group, opt, toggle, seg } = U();
    const go = el("button", "btn primary", "Open music");
    go.addEventListener("click", () => { invoke("open_music"); });
    body.append(
      head("Music", "Your music service in a pinned tab that keeps playing while you browse; it shows in Now playing at the bottom of the column. The ♪ button opens it."),
      group("",
        opt("Service", "", seg("musicService", [["spotify", "Spotify"], ["applemusic", "Apple Music"], ["youtubemusic", "YouTube Music"], ["soundcloud", "SoundCloud"]])),
        opt("Music tab", Seek.musicNote || "", go),
      ),
      group("One thing plays at a time",
        opt("Pause other tabs", "When a tab starts playing, the others pause.", toggle("pauseOtherTabs")),
        opt("Pause music apps", "A video in Seek pauses Spotify, Apple Music and other apps that are playing.", toggle("pauseOtherApps")),
        opt("Play them again afterwards", "When Seek is quiet again, those apps carry on.", toggle("resumeOtherApps")),
      ),
    );
  };

  Seek.pages.about = async function (body) {
    const { head, group, opt, toggle } = U();
    const st = await invoke("update_status");
    const check = el("button", "btn primary", st.ready ? `Restart to update to ${st.ready}` : "Check for updates");
    const note = el("small", "", st.ready ? "Downloaded and ready." : "Seek looks once a day by itself.");
    check.addEventListener("click", async () => {
      if (check.dataset.ready) { try { await invoke("update_install"); } catch (e) { note.textContent = String(e); } return; }
      check.textContent = "Checking…";
      try {
        const r = await invoke("update_check");
        if (r.ready) { check.textContent = `Restart to update to ${r.ready}`; check.dataset.ready = "1"; note.textContent = "Downloaded and ready."; }
        else { check.textContent = "Check for updates"; note.textContent = `You have the newest Seek (${r.current}).`; }
      } catch (e) { check.textContent = "Check for updates"; note.textContent = "Couldn't check: " + e; }
    });
    if (st.ready) check.dataset.ready = "1";
    const row = opt(`Seek ${st.current}`, "", check);
    row.querySelector(".l").append(note);
    const tour = el("button", "btn", "Show the welcome tour");
    tour.addEventListener("click", () => { invoke("close_settings_window"); invoke("open_welcome"); });
    const logo = el("img", "about-logo");
    logo.src = "logo.png";
    body.append(
      logo,
      head(`Seek ${st.current}`, "A small, quiet browser for Windows. It uses the WebView2 engine already on your PC, so the app itself stays tiny."),
      group("Updates", row, opt("Update Seek by itself", "New versions download in the background; you choose when to restart.", toggle("autoUpdate"))),
      group("", opt("Welcome tour", "Look, tabs, importing from Chrome, default browser, extras.", tour)),
      el("p", "lead", "Inspired by Search for the Mac. Uses Brave's adblock-rust, EasyList and EasyPrivacy, and Mozilla's Readability."),
    );
  };

  // ------------------------------------------------------------ now playing
  Seek.appMedia = null;
  listen("appmedia", (e) => { Seek.appMedia = e.payload; drawNowPlaying(); });
  // The tab that most recently started playing; a paused one stays until
  // another plays or it's closed or leaves the page.
  const playedAt = new Map(); // tab id -> when it last started playing
  function drawNowPlaying() {
    const box = $("#nowplaying");
    if (!box || Seek.windowed) return;
    const tabs = Seek.state.tabs.filter((t) => !t.private);
    const playing = (t) => t.audible || (t.media && t.media.state === "playing");
    for (const t of tabs) if (playing(t) && !playedAt.has(t.id)) playedAt.set(t.id, Date.now());
    for (const t of tabs) if (!playing(t) && playedAt.has(t.id) && !(t.media && t.media.state === "paused")) playedAt.delete(t.id);
    for (const id of [...playedAt.keys()]) if (!tabs.some((t) => t.id === id)) playedAt.delete(id);
    const order = tabs.filter((t) => playedAt.has(t.id)).sort((a, b) => playedAt.get(b.id) - playedAt.get(a.id));
    const t = order.find(playing) || order[0];
    // Nothing in Seek playing: show the music app (Spotify, Apple Music...) instead.
    const am = Seek.appMedia;
    if ((!t || (!playing(t) && am && am.state === "playing")) && am && am.title) {
      box.hidden = false;
      box.innerHTML = `<span class="fav"><span class="letter app">${esc(am.app[0] || "♪")}</span></span><span class="np-text" title="${esc(am.app)}"><span class="np-title">${esc(am.title)}</span><span class="np-sub">${esc(am.artist || am.app)}${am.artist ? " · " + esc(am.app) : ""}</span></span><span class="np-btns"></span>`;
      const btns = box.querySelector(".np-btns");
      const add = (ic, label, action, show = true) => {
        if (!show) return;
        const b = el("button", "ib", icon(ic, 14));
        b.title = label;
        b.addEventListener("click", (e) => { e.stopPropagation(); invoke("app_media_action", { action }); });
        btns.append(b);
      };
      add("prev", "Previous", "previous", am.canPrev);
      add(am.state === "playing" ? "pause" : "play", am.state === "playing" ? "Pause" : "Play", "playpause");
      add("next", "Next", "next", am.canNext);
      box.onclick = null;
      return;
    }
    if (!t) { box.hidden = true; box.replaceChildren(); return; }
    const m = t.media || {};
    const isPlaying = playing(t);
    const others = order.filter((x) => x.id !== t.id && playing(x)).length;
    const title = m.title || Seek.nameOf(t);
    const host = hostOf(t.url);
    const sub = m.artist || (title === host ? (isPlaying ? "Playing" : "Paused") : host);
    box.hidden = false;
    box.innerHTML = `${Seek.favicon(t, 16)}<span class="np-text" title="Go to this tab"><span class="np-title">${esc(title)}</span><span class="np-sub">${esc(sub)}${others ? ` · +${others} more` : ""}</span></span><span class="np-btns"></span>`;
    const btns = box.querySelector(".np-btns");
    const add = (ic, label, run, show = true) => {
      if (!show) return;
      const b = el("button", "ib", icon(ic, 14));
      b.title = label;
      b.addEventListener("click", (e) => { e.stopPropagation(); run(); });
      btns.append(b);
    };
    const acts = m.actions || [];
    add("prev", "Previous", () => invoke("media_action", { id: t.id, action: "previoustrack" }), acts.includes("previoustrack"));
    add(isPlaying ? "pause" : "play", isPlaying ? "Pause" : "Play", () => invoke("media_action", { id: t.id, action: isPlaying ? "pause" : "play" }));
    add("next", "Next", () => invoke("media_action", { id: t.id, action: "nexttrack" }), acts.includes("nexttrack") || /youtube\.com$/.test(hostOf(t.url)));
    add(t.muted ? "muted" : "sound", t.muted ? "Unmute" : "Mute", () => invoke("toggle_mute", { id: t.id }));
    // Floating video, without going to the tab (only when it plays something).
    add("pip", "Floating video", () => invoke("media_action", { id: t.id, action: "pip" }), isPlaying && t.id !== Seek.state.active);
    box.onclick = () => invoke("select_tab", { id: t.id });
  }

  // ------------------------------------------------------------ after each redraw
  Seek.afterDraw = function (tab) {
    drawNowPlaying();
    const keys = tab ? loginsFor(tab.url) : [];
    const cardHost = tab && cardTabs.get(tab.id);
    const showCard = !!(tab && cardHost && cardHost === hostOf(tab.url) && Seek.settings.offerCards !== false);
    const media = tab && mediaTabs.get(tab.id) === hostOf(tab.url);
    const m = $("#address .media");
    if (m) { m.hidden = !media; m.innerHTML = media ? icon("camera", 14) : ""; }
    for (const a of [$("#address"), $("#t-address")]) {
      const k = $(".key", a), c = $(".card", a);
      k.hidden = !keys.length;
      k.innerHTML = keys.length ? icon("key", 14) : "";
      c.hidden = !showCard;
      c.innerHTML = showCard ? icon("card", 14) : "";
    }
    const claude = Seek.settings.showClaudeButton !== false;
    $("#claude").style.display = claude ? "" : "none";
    $("#t-claude").style.display = claude ? "" : "none";
    if (!tab) drawEmptyTiles();
    drawPrompts();
  };

  // ------------------------------------------------------------ Settings pages
  const U = () => Seek.ui;

  Seek.pages.newtab = function (body) {
    const { head, group, opt, toggle } = U();
    const list = el("div", "list-rows");
    const mode = el("small");
    function draw() {
      mode.textContent = Seek.tiles.custom ? "Your own list." : "Showing the sites you visit most, until you add or edit one.";
      list.replaceChildren();
      Seek.tiles.list.forEach((t, n) => {
        const r = el("div", "lrow", `<span class="fav">${tileIcon(t.url, t.title)}</span><span class="t">${esc(t.title)}</span><span class="u">${esc(hostOf(t.url) || t.url)}</span>`);
        const up = el("button", "ib", icon("back", 14));
        up.style.transform = "rotate(90deg)";
        up.title = "Move up";
        up.addEventListener("click", () => { if (!n) return; const l = Seek.tiles.list.slice(); [l[n - 1], l[n]] = [l[n], l[n - 1]]; saveTiles(l); });
        const ed = el("button", "ib", icon("edit", 14));
        ed.title = "Edit";
        ed.addEventListener("click", (e) => editTile(n, e.clientX, e.clientY));
        const rm = el("button", "ib", icon("trash", 14));
        rm.title = "Remove";
        rm.addEventListener("click", () => saveTiles(Seek.tiles.list.filter((_, i) => i !== n)));
        r.append(up, ed, rm);
        list.append(r);
      });
    }
    const add = el("button", "btn primary", "Add shortcut");
    add.addEventListener("click", (e) => editTile(null, e.clientX, e.clientY));
    const chrome = el("button", "btn", "Bring in Chrome's shortcuts");
    chrome.addEventListener("click", async () => {
      try { const n = await invoke("shortcuts_import_chrome"); await loadTiles(); draw(); Seek.toast(n ? `Added ${n} shortcut${n === 1 ? "" : "s"} from Chrome` : "You have Chrome's shortcuts already"); }
      catch (e) { Seek.toast(String(e)); }
    });
    const reset = el("button", "btn", "Use most visited");
    reset.addEventListener("click", () => { if (confirm("Forget your own shortcuts and show the sites you visit most?")) saveTiles(null); });
    const actions = el("div", "opt");
    actions.append(mode, el("div"));
    actions.lastChild.append(reset, chrome, add);
    body.append(
      head("New tab and shortcuts", "Tiles on the new tab screen and in the new tab bar (Ctrl+T). Right-click a tile to edit or remove it."),
      group("", opt("Show shortcuts", "", toggle("showShortcuts", () => drawEmptyTiles()))),
      group("Shortcuts", actions, list),
    );
    // Redraw this list when a tile is edited from the menu.
    saveTilesHook = () => draw();
    draw();
  };

  Seek.pages.passwords = async function (body, focusHost) {
    const { head, group, opt, toggle, passwordsImport } = U();
    body.append(
      head("Passwords", "Kept on this PC, encrypted with your Windows account. Seek fills them in on sign-in pages: look for the key in the address field."),
      group("",
        opt("Fill in passwords", "On a sign-in page, a saved login goes in by itself; with several, pick one from the list.", toggle("fillPasswords")),
        opt("Offer to save passwords", "After you sign in somewhere new, a card in the column asks.", toggle("savePasswords")),
      ),
    );
    const search = el("input", "text-in");
    search.placeholder = "Search passwords";
    search.style.width = "100%";
    search.value = focusHost || "";
    const list = el("div", "list-rows");
    const addBtn = el("button", "btn primary", "Add password");
    const count = el("small");
    const top = el("div", "opt");
    top.append(count, el("div"));
    top.lastChild.append(addBtn);
    body.append(group("Saved passwords", top, search, list));
    const never = el("div", "list-rows");
    const neverGroup = group("Never saved on these sites", never);
    body.append(neverGroup);
    await passwordsImport(body, () => load());

    function editor(entry) {
      const f = el("div", "pw-edit");
      const site = el("input", "text-in"); site.placeholder = "Site, like github.com"; site.value = entry ? entry.host : "";
      const user = el("input", "text-in"); user.placeholder = "Username or email"; user.value = entry ? entry.user : "";
      const pass = el("input", "text-in"); pass.type = "password"; pass.placeholder = "Password";
      if (entry) invoke("password_reveal", { host: entry.host, user: entry.user }).then((p) => (pass.value = p || ""));
      const eye = el("button", "ib", icon("eye", 14)); eye.title = "Show";
      eye.addEventListener("click", () => (pass.type = pass.type === "password" ? "text" : "password"));
      const save = el("button", "btn primary", "Save");
      const cancel = el("button", "btn", "Cancel");
      const msg = el("small");
      save.addEventListener("click", async () => {
        try {
          await invoke("password_save", { host: site.value, user: user.value.trim(), pass: pass.value, oldUser: entry ? entry.user : null });
          if (entry && crateHost(site.value) !== entry.host) await invoke("password_delete", { host: entry.host, user: entry.user });
          await load();
        } catch (e) { msg.textContent = String(e); }
      });
      cancel.addEventListener("click", load);
      f.append(site, user, pass, eye, save, cancel, msg);
      return f;
    }
    const crateHost = (s) => hostOf(/^\w+:\/\//.test(s.trim()) ? s.trim() : "https://" + s.trim());
    addBtn.addEventListener("click", () => { list.prepend(editor(null)); list.querySelector("input").focus(); });

    function row(entry) {
      const r = el("div", "lrow", `<span class="fav"><span class="letter">${esc(entry.host[0].toUpperCase())}</span></span><span class="t">${esc(entry.host)}</span><span class="u">${esc(entry.user || "(no username)")}</span>`);
      const dots = el("span", "pw-dots", "••••••••");
      const eye = el("button", "ib", icon("eye", 14)); eye.title = "Show password";
      eye.addEventListener("click", async () => {
        if (dots.dataset.on) { dots.textContent = "••••••••"; delete dots.dataset.on; return; }
        dots.textContent = (await invoke("password_reveal", { host: entry.host, user: entry.user })) || "";
        dots.dataset.on = "1";
      });
      const copy = el("button", "ib", icon("copy", 14)); copy.title = "Copy password";
      copy.addEventListener("click", async () => {
        const p = await invoke("password_reveal", { host: entry.host, user: entry.user });
        await navigator.clipboard.writeText(p || "");
        Seek.toast("Password copied");
      });
      const ed = el("button", "ib", icon("edit", 14)); ed.title = "Edit";
      ed.addEventListener("click", () => r.replaceWith(editor(entry)));
      const rm = el("button", "ib", icon("trash", 14)); rm.title = "Delete";
      rm.addEventListener("click", async () => {
        if (!confirm(`Delete the password for ${entry.user || "(no username)"} on ${entry.host}?`)) return;
        await invoke("password_delete", { host: entry.host, user: entry.user });
        load();
      });
      const open = el("button", "ib", icon("arrowright", 14)); open.title = "Open the site";
      open.addEventListener("click", () => { Seek.closeOverlay(false); invoke("open_url", { input: "https://" + entry.host }); });
      r.append(dots, eye, copy, ed, rm, open);
      r.querySelectorAll(".ib").forEach((b) => (b.style.visibility = "visible"));
      return r;
    }
    let all = [];
    function draw() {
      const q = search.value.trim().toLowerCase();
      const shown = all.filter((e) => !q || (e.host + " " + e.user).toLowerCase().includes(q));
      count.textContent = all.length ? `${all.length} saved${q ? `, ${shown.length} shown` : ""}.` : "None saved yet. Import them below, or sign in somewhere and click Save.";
      list.replaceChildren(...shown.slice(0, 300).map(row));
      if (all.length && !shown.length) list.append(el("p", "lead", "Nothing found."));
    }
    async function load() {
      all = await invoke("passwords_list");
      pwList = all;
      draw();
      const hosts = await invoke("passwords_never");
      never.replaceChildren(...hosts.map((h) => {
        const r = el("div", "lrow", `<span class="t">${esc(h)}</span>`);
        const x = el("button", "btn", "Allow again");
        x.addEventListener("click", async () => { await invoke("passwords_never_remove", { host: h }); load(); });
        r.append(x);
        return r;
      }));
      neverGroup.style.display = hosts.length ? "" : "none";
      Seek.draw();
    }
    search.addEventListener("input", draw);
    load();
  };

  Seek.pages.cards = async function (body) {
    const { head, group, opt, toggle } = U();
    body.append(
      head("Payment cards", "Kept on this PC, encrypted with your Windows account. The security code (CVV) is never saved: you type it each time."),
      group("", opt("Offer saved cards", "On a payment page, a card button appears in the address field. Click it and pick a card.", toggle("offerCards"))),
    );
    const list = el("div", "list-rows");
    const add = el("button", "btn primary", "Add card");
    const top = el("div", "opt");
    top.append(el("small", "", "Cards only go into secure (https) pages, and only when you pick one."), el("div"));
    top.lastChild.append(add);
    body.append(group("Saved cards", top, list));

    function editor(card) {
      const f = el("div", "card-edit");
      const nick = el("input", "text-in"); nick.placeholder = "Nickname (optional)"; nick.value = card ? card.nickname : "";
      const name = el("input", "text-in"); name.placeholder = "Name on card"; name.value = card ? card.name : "";
      const num = el("input", "text-in"); num.placeholder = "Card number"; num.inputMode = "numeric"; num.autocomplete = "off"; num.value = card ? card.number.replace(/(\d{4})(?=\d)/g, "$1 ") : "";
      const mm = el("input", "text-in"); mm.placeholder = "MM"; mm.maxLength = 2; mm.inputMode = "numeric"; mm.value = card ? String(card.expMonth).padStart(2, "0") : "";
      const yy = el("input", "text-in"); yy.placeholder = "YYYY"; yy.maxLength = 4; yy.inputMode = "numeric"; yy.value = card ? card.expYear : "";
      [mm, yy].forEach((i) => (i.style.width = "70px"));
      const save = el("button", "btn primary", "Save");
      const cancel = el("button", "btn", "Cancel");
      const msg = el("small");
      save.addEventListener("click", async () => {
        try {
          await invoke("card_save", { card: { id: card ? card.id : 0, nickname: nick.value.trim(), name: name.value.trim(), number: num.value, expMonth: Number(mm.value) || 0, expYear: Number(yy.value) || 0 } });
          load();
        } catch (e) { msg.textContent = String(e); }
      });
      cancel.addEventListener("click", load);
      f.append(nick, name, num, mm, yy, save, cancel, msg);
      return f;
    }
    add.addEventListener("click", () => { list.prepend(editor(null)); list.querySelector("input").focus(); });
    async function load() {
      await refreshCards();
      list.replaceChildren(...cardList.map((c) => {
        const r = el("div", "lrow", `<span class="fav">${icon("card", 16)}</span><span class="t">${esc(c.label)}</span><span class="u">${esc(c.name)}</span><span class="when">${esc(c.exp)}</span>`);
        const ed = el("button", "ib", icon("edit", 14)); ed.title = "Edit";
        ed.addEventListener("click", async () => r.replaceWith(editor(await invoke("card_get", { id: c.id }))));
        const rm = el("button", "ib", icon("trash", 14)); rm.title = "Delete";
        rm.addEventListener("click", async () => { if (confirm(`Delete ${c.label}?`)) { await invoke("card_delete", { id: c.id }); load(); } });
        r.append(ed, rm);
        r.querySelectorAll(".ib").forEach((b) => (b.style.visibility = "visible"));
        return r;
      }));
      if (!cardList.length) list.append(el("p", "lead", "No cards yet."));
    }
    load();
  };

  Seek.pages.claude = function (body) {
    const { head, group, opt, toggle, seg, set } = U();
    const url = el("input", "text-in");
    url.value = Seek.settings.claudeUrl || "https://claude.ai/new";
    url.addEventListener("change", () => set({ claudeUrl: url.value.trim() }));
    const tryIt = el("button", "btn primary", "Open Claude now");
    tryIt.addEventListener("click", () => { Seek.closeOverlay(false); invoke("open_claude"); });
    const agents = el("button", "btn", "AI agents…");
    agents.addEventListener("click", () => Seek.openPanel("settings", "agents"));
    body.append(
      head("Claude", "Claude one key away: Ctrl+J, or the Claude button at the bottom of the column. Press it again to close the split."),
      group("",
        opt("Claude button", "In the column, next to Settings.", toggle("showClaudeButton")),
        opt("Opens", "", seg("claudeBeside", [[true, "Beside the page"], [false, "In its own tab"]])),
        opt("Address", "Where Claude opens. claude.ai/new starts a fresh chat.", url),
        opt("Try it", "", tryIt),
      ),
      group("Let Claude use Seek",
        opt("Claude, Codex and other agents", "Let AI agents open pages, read, click and type in Seek, in a space of their own.", agents),
      ),
    );
  };

  function routinesGroup() {
    const box = el("div");
    const draw = () => {
      const l = Seek.routines.list();
      box.replaceChildren(...(l.length ? l.map((r) => {
        const run = el("button", "btn", "Run");
        run.addEventListener("click", () => { Seek.closeOverlay(true); Seek.routines.run(r); });
        const rm = el("button", "btn", "Remove");
        rm.addEventListener("click", () => { Seek.routines.remove(r.task); draw(); });
        const acts = el("div", "acts-inline");
        acts.append(run, rm);
        return Seek.ui.opt(r.task, "", acts);
      }) : [el("p", "lead", "None yet. After an agent answers a task you asked from the command bar, press \"Save as routine\" to run it again with one pick.")]));
    };
    draw();
    return Seek.ui.group("Routines", box);
  }

  Seek.pages.agents = function (body) {
    const { head, group, opt, toggle } = U();
    const control = toggle("claudeControl");
    const rows = el("div");
    const note = el("p", "lead", "");
    async function load() {
      let list = [];
      try { list = await invoke("agents_status"); } catch (e) {}
      rows.replaceChildren(...list.map((a) => {
        const b = el("button", "btn" + (a.connected ? "" : " primary"), a.connected ? "Connect again" : "Connect");
        b.disabled = !a.installed && !a.connected;
        b.addEventListener("click", async () => {
          b.disabled = true;
          try { const msg = await invoke("agent_connect", { id: a.id }); note.textContent = `${a.name}: ${msg}`; Seek.toast(`Seek added to ${a.name}`); control.classList.add("on"); }
          catch (e) { note.textContent = `${a.name}: ${e}`; }
          load();
        });
        return opt(a.name, a.connected ? "Connected." : a.installed ? "Not connected yet." : "Not installed on this PC.", b);
      }));
    }
    const other = el("button", "btn", "Show setup");
    const otherBox = el("pre", "code-box");
    otherBox.hidden = true;
    other.addEventListener("click", async () => {
      try {
        const m = await invoke("agent_manual");
        otherBox.textContent = m.json;
        otherBox.hidden = false;
        navigator.clipboard.writeText(m.json).catch(() => {});
        Seek.toast("Copied. Paste it into your agent's MCP settings.");
      } catch (e) { Seek.toast(String(e)); }
    });
    body.append(
      head("AI agents", "Let AI agents such as Claude, Codex or Cursor use Seek for you, signed in where you are. Each agent works in a space of its own, in the background, so you keep your page. A card in the column says what it's doing, with Watch, Take over and Stop."),
      group("",
        opt("Let AI agents use Seek", "Agents can list, open and close tabs, read pages (frames and web components too), click, type and take screenshots. Only programs on this PC with Seek's secret key can connect; web pages can't. Private tabs, passwords and cards stay out of reach, and agents can't type into password fields.", control),
        opt("Agents work in their own space", "Off: pages an agent opens come to the front, in the space you're in.", toggle("agentsOwnSpace")),
      ),
      group("Ask an agent from the command bar",
        runners.length
          ? opt("Agent to ask", "Type a task in the command bar (Ctrl+K or Ctrl+T) and pick \"Ask …\", or press Ctrl+Enter. The agent does it in its own space and its answer shows in the column.", U().select("askAgent", [["", `First found (${runners[0].name})`], ...runners.map((r) => [r.id, r.name])]))
          : opt("No agent program found", "Install Claude Code or Codex (their command-line programs) to ask them from the command bar.", el("span")),
      ),
      routinesGroup(),
      group("Connect an agent", rows, opt("Another agent", "Any app that takes MCP servers: copies the settings to paste in.", other), otherBox, note),
    );
    load();
  };

  // ------------------------------------------------------------ start
  (async function start() {
    // Wait for app.js to have the settings.
    for (let i = 0; i < 50 && !Object.keys(Seek.settings).length; i++) await new Promise((r) => setTimeout(r, 40));
    await Promise.all([loadTiles(), Seek.refreshPw(), refreshCards(), refreshExts()]);
    if (!Seek.windowed) {
      const st = await invoke("update_status");
      if (st.ready) addPrompt({ kind: "update", tabId: null, version: st.ready });
    }
    // The welcome tour asks about the default browser itself.
    const tourDue = !Seek.settings.onboardingDone || Number(Seek.settings.onboardingDone.split(".")[0]) < 1;
    if (!Seek.windowed && !Seek.settings.askedDefault && !tourDue) {
      const on = await invoke("default_browser_status");
      if (!on) addPrompt({ kind: "default", tabId: null });
      else Seek.ui.set({ askedDefault: true });
    }
  })();
})();
