// The welcome tour: shown once (new users, and anyone who never saw it;
// existing choices are simply pre-selected), and again from Settings › About
// or Ctrl+K › Welcome tour. Every step can be skipped; nothing is changed
// unless you pick it.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc } = Seek;
  // Bump to show the tour once more to everyone who saw an older one (1.7: new
  // AI steps, so it shows again after updating).
  const VERSION = "1.7.0";
  const older = (v) => { if (!v) return true; const [a, b] = v.split(".").map(Number); return a < 1 || (a === 1 && (b || 0) < 7); };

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
    side: `<i class="mini lay l-side"><b></b><s></s></i>`,
    top: `<i class="mini lay l-top"><b></b><s></s></i>`,
    island: `<i class="mini lay l-island"><b></b><s></s></i>`,
  };
  function sw(key, title, help) {
    const b = el("button", "switch" + (Seek.settings[key] ? " on" : ""));
    b.addEventListener("click", async () => { const s = await Seek.ui.set({ [key]: !Seek.settings[key] }); b.classList.toggle("on", !!s[key]); });
    const r = el("div", "wl-opt", `<div><b>${esc(title)}</b><small>${esc(help)}</small></div>`);
    r.append(b);
    return r;
  }

  // A small round badge for each browser and AI app: its logo (ui/brands, from
  // Simple Icons) in white on its colour. OpenAI isn't there, so it gets
  // chatgpt.com's own icon; Edge (not there either), anything unknown, or offline, gets a letter.
  const logo = (c, svg, letter) => ({ c, svg, letter });
  const site = (c, url, letter) => ({ c, url, letter });
  const brands = {
    Chrome: logo("#4285f4", "googlechrome", "C"), Edge: { c: "#0c8fd6", letter: "E" },
    Brave: logo("#fb542b", "brave", "B"), Vivaldi: logo("#ef3939", "vivaldi", "V"), Opera: logo("#ff1b2d", "opera", "O"),
    "Opera GX": logo("#ee2950", "operagx", "GX"), "Opera Air": logo("#7c5cff", "opera", "Air"), Firefox: logo("#ff7139", "firefoxbrowser", "F"), Safari: logo("#0a84ff", "safari", "S"),
    claude: logo("#d97757", "claude", "C"), openai: site("#10a37f", "https://chatgpt.com/favicon.ico", "G"),
    gemini: logo("#8e75b2", "googlegemini", "G"), cursor: logo("#1f1f1f", "cursor", "Cu"), copilot: logo("#1f1f1f", "githubcopilot", "VS"),
    windsurf: logo("#0b100f", "windsurf", "W"), lmstudio: logo("#1f1f1f", "lmstudio", "LM"), perplexity: logo("#1fb8cd", "perplexity", "P"),
  };
  const badgeOf = (b, name) => {
    if (!b || (!b.svg && !b.url)) return `<i class="wl-badge" style="--c:${b ? b.c : "#6e6e73"}">${esc(b ? b.letter : (name || "?")[0])}</i>`;
    const img = b.svg ? `<img src="brands/${b.svg}.svg" alt="" data-letter="${esc(b.letter)}">`
      : `<img class="site" src="${esc(b.url)}" alt="" data-letter="${esc(b.letter)}">`;
    return `<i class="wl-badge${b.url ? " site" : ""}" style="--c:${b.c}">${img}</i>`;
  };
  const badgeFor = (name) => badgeOf(brands[name], name);
  // "Chrome", "Chrome and Opera", "Chrome, Opera and Edge".
  const joinNames = (a) => a.length < 2 ? a.join("") : a.slice(0, -1).join(", ") + " and " + a[a.length - 1];

  // Import is the step people care about most, so it comes right after hello.
  // Every browser found on the PC is a card (Opera, Opera GX, Edge... not just
  // Chrome); the ticked ones come over when you press Next, no other button.
  // Safari is the exception: macOS only gives out a file you export yourself.
  async function importStep() {
    const f = el("div", "wl-step", `<h2>Bring your things over</h2><p>Bookmarks, history and saved passwords come over from the browsers you used before. Opera's Speed Dial comes too. Nothing leaves your PC.</p>`);
    const sources = await invoke("import_sources").catch(() => []);
    const names = [...new Set(sources.map((s) => s.browser))];
    if (!names.length) {
      f.append(el("p", "wl-msg", "No other browser was found on this PC, so there's nothing to bring over. You can import later in Settings › Import."));
      return f;
    }
    const fromFile = (n) => sources.some((s) => s.browser === n && s.file);
    // Chrome if it's here, otherwise the first browser found. Keep what was
    // picked, and what already came over, when coming Back to this step.
    const picked = importStep.picked || (importStep.picked = new Set([names.includes("Chrome") ? "Chrome" : names[0]]));
    const done = importStep.done || (importStep.done = new Set());
    const grid = el("div", "wl-browsers");
    const msg = el("p", "wl-msg");
    const say = () => {
      const p = names.filter((n) => picked.has(n) && !done.has(n));
      msg.textContent = p.length ? `Press Next to bring over ${joinNames(p)}.` : done.size ? "Already brought over. Press Next to go on." : "Nothing ticked, so Next goes on without importing.";
    };
    for (const n of names) {
      const count = sources.filter((s) => s.browser === n).length;
      const sub = done.has(n) ? "Brought over" : fromFile(n) ? "With a file it makes" : count === 1 ? "1 profile" : `${count} profiles`;
      const b = el("button", "wl-browser" + (picked.has(n) ? " on" : ""), `${badgeFor(n)}<span><b>${esc(n)}</b><small>${sub}</small></span><i class="wl-tick"></i>`);
      b.addEventListener("click", () => {
        picked.has(n) ? picked.delete(n) : picked.add(n);
        b.classList.toggle("on", picked.has(n));
        say();
      });
      grid.append(b);
    }
    say();
    f.append(grid, msg);
    f.busy = "Importing…";
    f.next = async () => {
      const todo = names.filter((n) => picked.has(n) && !done.has(n));
      const direct = todo.filter((n) => !fromFile(n));
      let text = "";
      if (direct.length) {
        const r = await invoke("import_run", { ids: sources.filter((s) => direct.includes(s.browser)).map((s) => s.id) });
        direct.forEach((n) => done.add(n));
        text = Seek.importSummary(r);
        if (direct.includes("Chrome")) { try { const n = await invoke("shortcuts_import_chrome"); text += n ? ` Added ${n} new-tab shortcuts.` : ""; } catch {} }
      }
      const safari = todo.find(fromFile);
      if (!safari) return text;
      // Its own small page: the file, then on by itself. Next goes on without.
      const box = Seek.safariImport((r) => { done.add(safari); f.go(join(text, Seek.importSummary(r))); });
      f.replaceChildren(el("h2", "", "Now Safari"), el("p", "", "A Mac lets no other app read Safari's passwords, so Safari puts everything in a file for you."), box, el("p", "wl-msg", esc(text)));
      f.next = async () => text;
      return false;
    };
    return f;
  }
  const join = (...a) => a.filter(Boolean).join(" ");

  // Connect AI apps: each agent Seek knows (agents.rs decides the list, so new
  // ones show up here by themselves) is a card. Installed ones are ticked;
  // Next adds Seek's plugin to the ticked ones. Not installed: a "Get it" link.
  // Logo and download page for each AI (ids from agents.rs and ask.rs).
  const aiInfo = {
    "claude-app": ["claude", "https://claude.ai/download"],
    "claude-code": ["claude", "https://claude.com/product/claude-code"],
    codex: ["openai", "https://developers.openai.com/codex"],
    cursor: ["cursor", "https://cursor.com/download"],
    gemini: ["gemini", "https://github.com/google-gemini/gemini-cli"],
    vscode: ["copilot", "https://code.visualstudio.com/download"],
    windsurf: ["windsurf", "https://windsurf.com/download"],
    lmstudio: ["lmstudio", "https://lmstudio.ai/download"],
    "claude-web": ["claude"],
    chatgpt: ["openai"],
    "gemini-web": ["gemini"],
    perplexity: ["perplexity"],
  };
  const aiBadge = (a) => badgeOf(brands[(aiInfo[a.id] || [])[0]], a.name);
  async function aiStep() {
    const f = el("div", "wl-step", `<h2>Bring your AI along</h2><p>Seek's plugin lets Claude and other AI apps open pages, read and click for you. Connect as many as you like: each one works in a space of its own, and you can watch or stop any of them. Optional.</p>`);
    let list = await invoke("agents_status").catch(() => []);
    const grid = el("div", "wl-browsers wl-ais");
    const msg = el("p", "wl-msg");
    const picked = aiStep.picked || new Set(list.filter((a) => a.installed && !a.connected).map((a) => a.id));
    aiStep.picked = picked;
    const label = () => {
      const p = list.filter((a) => picked.has(a.id) && !a.connected);
      msg.textContent = p.length ? `Press Next to connect ${joinNames(p.map((a) => a.name))}.` : "";
    };
    function draw() {
      // Installed first, then the ones to get.
      const sorted = [...list].sort((a, b) => (b.installed || b.connected) - (a.installed || a.connected));
      grid.replaceChildren(...sorted.map((a) => {
        const ready = a.installed || a.connected;
        const on = a.connected || picked.has(a.id);
        const sub = a.connected ? "Connected" : a.installed ? "Found on this PC" : "Not installed";
        const b = el("button", "wl-browser" + (on ? " on" : "") + (a.connected ? " wl-fixed" : "") + (ready ? "" : " wl-get"),
          `${aiBadge(a)}<span><b>${esc(a.name)}</b><small>${sub}</small></span>` + (ready ? `<i class="wl-tick"></i>` : `<i class="wl-link">Get it</i>`));
        b.addEventListener("click", () => {
          if (a.connected) return;
          if (!ready) {
            const url = (aiInfo[a.id] || [])[1];
            if (url) { invoke("open_url", { input: url, background: true }); msg.textContent = `${a.name}'s download page opened in a new tab. Install it, then come back to this step (Ctrl+K › Welcome tour) or Settings › AI › Agents.`; }
            return;
          }
          picked.has(a.id) ? picked.delete(a.id) : picked.add(a.id);
          b.classList.toggle("on", picked.has(a.id));
          label();
        });
        return b;
      }));
      label();
    }
    f.busy = "Connecting…";
    f.next = async () => {
      const lines = [];
      for (const a of list.filter((a) => picked.has(a.id) && !a.connected)) {
        try { lines.push(`${a.name}: ${await invoke("agent_connect", { id: a.id })}`); }
        catch (e) { lines.push(`${a.name}: ${e}`); }
        picked.delete(a.id);
      }
      return lines.join(" ");
    };
    const other = el("button", "btn", "Another AI app…");
    other.addEventListener("click", async () => {
      try {
        const m = await invoke("agent_manual");
        await navigator.clipboard.writeText(m.json);
        msg.textContent = "Copied. Paste it into your AI app's MCP settings (the plugin setup). Settings › AI › Agents shows it again.";
      } catch (e) { msg.textContent = String(e); }
    });
    if (!list.length) {
      f.append(el("p", "wl-msg", "You can connect AI apps later in Settings › AI › Agents."));
      return f;
    }
    draw();
    const row = el("div", "wl-actions");
    row.append(other);
    f.append(grid, row, msg);
    return f;
  }

  // Your AI: which AI Ctrl+K › Ask hands tasks to, and its model.
  async function yourAiStep() {
    const f = el("div", "wl-step", `<h2>Which AI should Seek ask?</h2><p>Type a task in the command bar (Ctrl+K) and pick <b>Ask</b>. An AI app on this PC does it in Seek for you; a chat site answers on its page. Your other AI apps stay connected and can still use Seek. Change it any time in Settings › AI › Agents.</p>`);
    let data = { list: [], current: "" };
    try { data = await invoke("ai_choices"); } catch (e) {}
    const shown = data.list.filter((a) => a.installed);
    const grid = el("div", "wl-browsers wl-ais");
    const models = el("div", "seg wl-models");
    const draw = () => {
      grid.replaceChildren(...shown.map((a) => {
        const on = a.id === data.current;
        const b = el("button", "wl-browser" + (on ? " on" : ""), `${aiBadge(a)}<span><b>${esc(a.name)}</b><small>${a.kind === "agent" ? "Does tasks in Seek" : "Chat site"}</small></span><i class="wl-tick"></i>`);
        b.addEventListener("click", async () => {
          data.current = a.id;
          const patch = { aiChoice: a.id, aiModel: "" };
          if (a.kind === "web") patch.claudeUrl = a.url;
          await invoke("set_settings", { patch }).then((st) => { Seek.settings = st; });
          draw();
        });
        return b;
      }));
      const a = shown.find((x) => x.id === data.current);
      const list = a && a.kind === "agent" ? a.models : [];
      models.hidden = list.length < 2;
      models.replaceChildren(...list.map(([v, l]) => {
        const b = el("button", (Seek.settings.aiModel || "") === v ? "on" : "", esc(l));
        b.addEventListener("click", async () => { Seek.settings = await invoke("set_settings", { patch: { aiModel: v } }); draw(); });
        return b;
      }));
    };
    draw();
    f.append(grid, models);
    return f;
  }

  const colours = ["#5b6cff", "#0091ff", "#12a594", "#30a46c", "#f76b15", "#e5484d", "#d6409f", "#8e4ec6", "#6e6e73"];

  const steps = [
    () => {
      const f = el("div", "wl-step wl-hello");
      f.innerHTML = `<img src="logo.png" alt="" class="wl-logo"><h1>Welcome to Seek</h1>
        <p>A small, quiet browser that stays light on memory. Let's make it yours. It takes about a minute, and you can skip any step.</p>
        <div class="wl-pills"><span>Your bookmarks and passwords</span><span>Ad blocking built in</span><span>Claude and AI agents</span></div>`;
      return f;
    },
    importStep,
    () => {
      const f = el("div", "wl-step", `<h2>How should Seek look?</h2><p>Pick a theme and a colour. Each space can have its own colour later.</p>`);
      f.append(card([["light", "Light", art.light], ["dark", "Dark", art.dark], ["system", SeekOS.win ? "Like Windows" : "Like the system", art.system]], "theme"));
      const space = Seek.currentSpace && Seek.currentSpace();
      if (space) {
        const row = el("div", "swatches wl-swatches");
        for (const c of colours) {
          const b = el("button", "swatch" + (space.color === c ? " on" : ""));
          b.style.setProperty("--c", c);
          b.title = "Colour";
          b.addEventListener("click", () => {
            invoke("edit_space", { id: space.id, color: c });
            row.querySelectorAll(".swatch").forEach((x) => x.classList.toggle("on", x === b));
          });
          row.append(b);
        }
        f.append(row);
      }
      return f;
    },
    () => {
      const f = el("div", "wl-step", `<h2>Where do your tabs go?</h2><p>Down the side gives pages the most room. Add a bar on top for back, forward, reload and the address, or a slim bar right above the page. You can change it any time in Settings › Layout.</p>`);
      f.append(Seek.layoutCards());
      return f;
    },
    () => {
      const f = el("div", "wl-step", `<h2>Which search do you like?</h2><p>What you type in the address bar searches here. Results come in your language and region.</p>`);
      const row = el("div", "wl-chips");
      for (const [v, t] of [["google", "Google"], ["duckduckgo", "DuckDuckGo"], ["bing", "Bing"], ["brave", "Brave Search"], ["ecosia", "Ecosia"], ["startpage", "Startpage"]]) {
        const b = el("button", "wl-chip" + (Seek.settings.searchEngine === v ? " on" : ""), esc(t));
        b.addEventListener("click", async () => {
          await Seek.ui.set({ searchEngine: v });
          row.querySelectorAll(".wl-chip").forEach((x) => x.classList.toggle("on", x === b));
        });
        row.append(b);
      }
      f.append(row);
      return f;
    },
    aiStep,
    yourAiStep,
    async function defaultStep() {
      const f = el("div", "wl-step", `<h2>Make Seek your browser</h2><p>Links you click in other apps will open in Seek.${SeekOS.win ? " Windows asks you to confirm with one click." : SeekOS.mac ? " macOS asks you to confirm." : ""}</p>`);
      if (await invoke("default_browser_status")) { f.append(el("p", "wl-msg", "Seek is your default browser.")); return f; }
      if (defaultStep.want === undefined) defaultStep.want = true;
      const row = el("div", "wl-chips");
      for (const [v, t] of [[true, "Yes, use Seek"], [false, "Not now"]]) {
        const b = el("button", "wl-chip" + (defaultStep.want === v ? " on" : ""), t);
        b.addEventListener("click", () => {
          defaultStep.want = v;
          row.querySelectorAll(".wl-chip").forEach((x) => x.classList.toggle("on", x === b));
        });
        row.append(b);
      }
      f.append(row);
      f.next = async () => {
        if (!defaultStep.want) return "";
        await invoke("make_default_browser");
        defaultStep.want = false; // Back and Next again doesn't ask twice
        return Seek.defaultSaid();
      };
      return f;
    },
    () => {
      const f = el("div", "wl-step", `<h2>A few extras</h2><p>All of these can be changed later in Settings.</p>`);
      f.append(
        sw("adblock", "Block ads and trackers", "Pages load faster and use less memory."),
        sw("showClaudeButton", "Claude button", "Ctrl+J opens Claude in a window of its own."),
        sw("pauseOtherApps", "One thing plays at a time", "A video in Seek pauses Spotify, Apple Music and other tabs."),
      );
      if (SeekOS.win) f.append(el("p", "wl-note", esc(Seek.smartScreen)));
      return f;
    },
    () => {
      const f = el("div", "wl-step wl-hello");
      const keys = [["Ctrl+T", "New tab"], ["Ctrl+K", "Switch tabs"], ["Ctrl+J", "Ask Claude"], ["Ctrl+,", "Settings"]];
      f.innerHTML = `<img src="logo.png" alt="" class="wl-logo small"><h1>You're all set</h1>
        <p>A few keys worth knowing. This tour is in Settings › About if you want it again.</p>
        <div class="wl-keys">${keys.map(([k, t]) => `<span><kbd>${esc(k)}</kbd>${esc(t)}</span>`).join("")}</div>`;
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
    let step = null;
    let busy = false;
    // note: what the step before did ("Brought in 120 bookmarks...").
    async function show(note) {
      const n = i;
      const s = await steps[n]();
      if (n !== i) return; // moved on while this step was loading
      step = s;
      step.go = (said) => { if (step === s) { i++; show(said); } };
      if (note) step.append(el("p", "wl-note", esc(note)));
      body.replaceChildren(step);
      dots.replaceChildren(...steps.map((_, n) => el("i", n === i ? "on" : "")));
      back.style.visibility = i ? "" : "hidden";
      next.textContent = i === 0 ? "Let's go" : i === steps.length - 1 ? "Start browsing" : "Next";
    }
    async function finish() {
      // Whatever happens to the note that it's done, the tour closes.
      try { await Seek.ui.set({ onboardingDone: VERSION, askedDefault: true }); } catch (e) { Seek.toast(String(e)); }
      box.remove();
      open = false;
      invoke("cover", { on: false });
    }
    // Next does what's ticked on a step (import, connect...), then moves on.
    // When that fails it says so and stays; Next again goes on without it.
    async function forward() {
      if (busy) return;
      let note = "";
      const s = step;
      if (s && s.next && !s.failed) {
        const label = next.textContent;
        busy = next.disabled = back.disabled = true;
        if (s.busy) next.textContent = s.busy;
        try { note = await s.next(); }
        catch (e) {
          s.failed = true;
          s.append(el("p", "wl-note", esc(`${e} Press Next to go on without it.`)));
          note = false;
        }
        busy = next.disabled = back.disabled = false;
        next.textContent = label;
        if (note === false || !open || step !== s) return;
      }
      if (i < steps.length - 1) { i++; show(note); } else finish();
    }
    next.addEventListener("click", forward);
    back.addEventListener("click", () => { if (i && !busy) { i--; show(); } });
    dots.addEventListener("click", (e) => { const n = [...dots.children].indexOf(e.target); if (n >= 0 && n !== i && !busy) { i = n; show(); } });
    skip.addEventListener("click", finish);
    // Esc closes, the arrow keys step through (not while typing).
    box.addEventListener("keydown", (e) => {
      if (e.key === "Escape") finish();
      else if (e.target.matches("input, textarea")) return;
      else if (e.key === "ArrowRight") next.click();
      else if (e.key === "ArrowLeft") back.click();
    });
    panel.tabIndex = -1;
    show().then(() => panel.focus());
  };

  window.__TAURI__.webview.getCurrentWebview().listen("welcome", () => Seek.welcome());

  // Once for everyone on 1.0, after Seek has its settings.
  (async function () {
    if (Seek.windowed) return;
    for (let n = 0; n < 50 && !Object.keys(Seek.settings).length; n++) await new Promise((r) => setTimeout(r, 40));
    if (older(Seek.settings.onboardingDone)) setTimeout(() => Seek.welcome(), 400);
  })();
})();
