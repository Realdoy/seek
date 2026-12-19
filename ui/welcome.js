// The welcome tour: shown once to everyone on Seek 1.0 (new and existing
// users; existing choices are simply pre-selected), and again from
// Settings › About. Every step can be skipped; nothing is changed unless you pick it.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc } = Seek;
  const VERSION = "1.0.0";
  const older = (v) => !v || v.split(".").map(Number)[0] < 1;

  function card(choices, key, after) {
    const row = el("div", "wl-cards");
    for (const [value, title, art] of choices) {
      const b = el("button", "wl-card" + (String(Seek.settings[key]) === String(value) ? " on" : ""), `<span class="wl-art">${art}</span><span>${esc(title)}</span>`);
      b.addEventListener("click", async () => {
        await Seek.ui.set({ [key]: value });
        row.querySelectorAll(".wl-card").forEach((x) => x.classList.toggle("on", x === b));
        if (after) after(value);
      });
      row.append(b);
    }
    return row;
  }
  const art = {
    light: `<i class="mini light"><b></b><s></s></i>`,
    dark: `<i class="mini dark"><b></b><s></s></i>`,
    system: `<i class="mini half"><b></b><s></s></i>`,
    side: `<i class="mini lay side"><b></b><s></s></i>`,
    top: `<i class="mini lay top"><b></b><s></s></i>`,
  };
  function sw(key, title, help) {
    const b = el("button", "switch" + (Seek.settings[key] ? " on" : ""));
    b.addEventListener("click", async () => { const s = await Seek.ui.set({ [key]: !Seek.settings[key] }); b.classList.toggle("on", !!s[key]); });
    const r = el("div", "wl-opt", `<div><b>${esc(title)}</b><small>${esc(help)}</small></div>`);
    r.append(b);
    return r;
  }

  const steps = [
    () => {
      const f = el("div", "wl-step wl-hello");
      f.innerHTML = `<img src="logo.png" alt="" class="wl-logo"><h1>Welcome to Seek 1.0</h1>
        <p>A small, quiet browser for Windows. Let's set it up the way you like. It takes about a minute, and you can skip any step.</p>`;
      return f;
    },
    () => {
      const f = el("div", "wl-step", `<h2>How should Seek look?</h2><p>You can change this any time in Settings › Look.</p>`);
      f.append(card([["light", "Light", art.light], ["dark", "Dark", art.dark], ["system", "Like Windows", art.system]], "theme"));
      return f;
    },
    () => {
      const f = el("div", "wl-step", `<h2>Where do your tabs go?</h2><p>Down the side gives pages the most room. Ctrl+Shift+S switches.</p>`);
      f.append(card([["side", "Down the side", art.side], ["top", "Across the top", art.top]], "layout"));
      return f;
    },
    async () => {
      const f = el("div", "wl-step", `<h2>Bring your things over</h2><p>Bookmarks, history, saved passwords and shortcuts come over in one click from Chrome, Opera, Edge, Brave or Vivaldi; nothing leaves your PC.</p>`);
      const msg = el("p", "wl-msg");
      const found = await invoke("import_sources").catch(() => []);
      // Chrome if it's here, otherwise the first browser found (Opera, Edge...).
      const from = found.some((s) => s.browser === "Chrome") ? "Chrome" : found.find((s) => s.browser !== "Firefox")?.browser || found[0]?.browser || "Chrome";
      const go = el("button", "btn primary", `Import from ${from}`);
      const pw = el("button", "btn", "Passwords…");
      go.addEventListener("click", async () => {
        go.disabled = true; go.textContent = "Importing…";
        try {
          const sources = await invoke("import_sources");
          const ids = sources.filter((s) => s.browser === from).map((s) => s.id);
          let text = "";
          if (ids.length) {
            const r = await invoke("import_run", { ids });
            text = Seek.importSummary ? Seek.importSummary(r) : `Brought in ${r.bookmarks} bookmarks and ${r.history} history entries.`;
          } else text = `${from} isn't on this PC.`;
          if (from === "Chrome") { try { const n = await invoke("shortcuts_import_chrome"); text += n ? ` Added ${n} shortcuts.` : ""; } catch {} }
          msg.textContent = text;
          go.textContent = "Done";
        } catch (e) { msg.textContent = String(e); go.disabled = false; go.textContent = `Import from ${from}`; }
      });
      pw.addEventListener("click", () => Seek.openPanel("settings", "passwords"));
      const row = el("div", "wl-actions");
      row.append(go, pw);
      f.append(row, msg);
      return f;
    },
    async () => {
      const f = el("div", "wl-step", `<h2>Make Seek your browser</h2><p>Links you click in other apps will open in Seek. Windows asks you to confirm with one click.</p>`);
      const msg = el("p", "wl-msg");
      const go = el("button", "btn primary", "Make Seek my default browser");
      if (await invoke("default_browser_status")) { go.textContent = "Seek is your default browser"; go.disabled = true; }
      go.addEventListener("click", async () => {
        try { await invoke("make_default_browser"); msg.textContent = "In the Windows window that opened, click \"Set default\" at the top."; }
        catch (e) { msg.textContent = String(e); }
      });
      f.append(go, msg);
      return f;
    },
    () => {
      const f = el("div", "wl-step", `<h2>A few extras</h2><p>All of these can be changed later in Settings.</p>`);
      f.append(
        sw("adblock", "Block ads and trackers", "Pages load faster and use less memory."),
        sw("showClaudeButton", "Claude button", "Ask Claude beside any page with Ctrl+J."),
        sw("pauseOtherApps", "One thing plays at a time", "A video in Seek pauses Spotify, Apple Music and other tabs."),
      );
      return f;
    },
    () => {
      const f = el("div", "wl-step wl-hello");
      f.innerHTML = `<img src="logo.png" alt="" class="wl-logo small"><h1>You're all set</h1>
        <p>Ctrl+T opens a new tab, Ctrl+K switches tabs, Ctrl+J asks Claude, and Ctrl+, opens Settings.</p>`;
      return f;
    },
  ];

  let open = false;
  Seek.welcome = async function () {
    if (open || Seek.windowed) return;
    open = true;
    Seek.closeOverlay && Seek.closeOverlay(false);
    if (Seek.activeTab()) invoke("cover", { on: true });
    const box = el("div", "welcome");
    const panel = el("div", "wl-panel");
    const body = el("div", "wl-body");
    const dots = el("div", "wl-dots");
    const back = el("button", "btn", "Back");
    const next = el("button", "btn primary", "Next");
    const skip = el("button", "wl-skip", "Skip tour");
    const foot = el("div", "wl-foot");
    foot.append(dots, el("span", "wl-gap"), back, next);
    panel.append(skip, body, foot);
    box.append(panel);
    document.body.append(box);
    let i = 0;
    async function show() {
      body.replaceChildren(await steps[i]());
      dots.replaceChildren(...steps.map((_, n) => el("i", n === i ? "on" : "")));
      back.style.visibility = i ? "" : "hidden";
      next.textContent = i === 0 ? "Let's go" : i === steps.length - 1 ? "Start browsing" : "Next";
    }
    async function finish() {
      await Seek.ui.set({ onboardingDone: VERSION, askedDefault: true });
      box.remove();
      open = false;
      invoke("cover", { on: false });
    }
    next.addEventListener("click", () => { if (i < steps.length - 1) { i++; show(); } else finish(); });
    back.addEventListener("click", () => { if (i) { i--; show(); } });
    skip.addEventListener("click", finish);
    box.addEventListener("keydown", (e) => { if (e.key === "Escape") finish(); });
    show();
  };

  window.__TAURI__.webview.getCurrentWebview().listen("welcome", () => Seek.welcome());

  // Once for everyone on 1.0, after Seek has its settings.
  (async function () {
    if (Seek.windowed) return;
    for (let n = 0; n < 50 && !Object.keys(Seek.settings).length; n++) await new Promise((r) => setTimeout(r, 40));
    if (older(Seek.settings.onboardingDone)) setTimeout(() => Seek.welcome(), 400);
  })();
})();
