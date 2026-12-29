// What a website puts in your way: its messages and questions (alert, confirm,
// prompt), "leave this page?", signing in to a server, and opening another app.
// The engine would draw these in its own look; boxes.rs holds them and sends
// them here instead (Windows). One at a time, over the page that asked. One of a
// tab you aren't looking at waits, with a card in the column.
(function () {
  const { invoke } = window.__TAURI__.core;
  const listen = (ev, fn) => window.__TAURI__.webview.getCurrentWebview().listen(ev, fn);
  const waiting = []; // { id, tab, kind, host, ... }, the oldest first
  let showing = null;

  const inFront = (b) => { const a = Seek.state.active, p = Seek.splitPair(); return b.tab === a || !!(p && p.includes(a) && p.includes(b.tab)); };

  function words(b) {
    const who = b.host || "This page";
    if (b.kind === "alert") return { title: `${who} says`, text: b.text, yes: "OK", no: null };
    if (b.kind === "confirm") return { title: `${who} asks`, text: b.text, yes: "OK", first: true };
    if (b.kind === "prompt") return { title: `${who} asks`, text: b.text, yes: "OK", fields: [{ value: b.value }] };
    if (b.kind === "leave") return { title: "Leave this page?", text: "What you typed or changed there may not be saved.", yes: "Leave", no: "Stay", danger: true };
    if (b.kind === "login") {
      return {
        title: `Sign in to ${who}`,
        text: (b.again ? "That name or password wasn't right. " : "") + (b.secure ? "This server wants a name and a password." : "This connection isn't private: someone on the same network could read the password."),
        yes: "Sign in", fields: [{ label: "Name" }, { label: "Password", type: "password" }],
      };
    }
    if (!b.app) return { title: "Nothing to open this with", text: `${who} wants to open another app (${b.scheme}:), but there is none for it on this PC.`, yes: "OK", no: null };
    return { title: `Open ${b.app}?`, text: `${who} wants to open this app.`, yes: "Open", slow: true, tick: b.keep ? `Always open it from ${who}` : "" };
  }

  async function next() {
    if (Seek.windowed) return;
    for (const b of waiting) {
      const away = !inFront(b) && b !== showing;
      if (away && !b.card) Seek.prompts.add((b.card = { kind: "box", tabId: null, id: b.id, tab: b.tab, host: b.host }));
      if (!away && b.card) { Seek.prompts.drop(b.card); b.card = null; }
    }
    if (showing) {
      // You went to another tab: it is asked again when you're back.
      if (!inFront(showing)) Seek.layers.dropAsk("left");
      return;
    }
    const b = waiting.find(inFront);
    if (!b) return;
    showing = b;
    // One of Seek's own questions is open: after it.
    while (Seek.layers.asking()) await Seek.layers.asking();
    if (!waiting.includes(b) || !inFront(b)) { showing = null; return next(); }
    invoke("box_open", { tab: b.tab }); // the keyboard comes here from the page
    const got = {};
    const w = words(b);
    const yes = await Seek.layers.ask({ ...w, tick: w.tick || (b.more ? "No more messages from this page" : ""), got, cover: true, cls: "box" + (b.kind === "leave" ? "" : " words") });
    showing = null;
    if (yes !== undefined && waiting.includes(b)) {
      waiting.splice(waiting.indexOf(b), 1);
      invoke("box_answer", { id: b.id, yes, values: got.values, tick: got.tick });
    }
    next();
  }

  listen("box", (e) => { waiting.push(e.payload); next(); });
  // Their page went, or was closed.
  listen("boxes-gone", (e) => {
    for (const b of waiting.filter((b) => e.payload.ids.includes(b.id))) {
      waiting.splice(waiting.indexOf(b), 1);
      if (b.card) Seek.prompts.drop(b.card);
      if (b === showing) Seek.layers.dropAsk();
    }
  });
  const before = Seek.onState;
  Seek.onState = () => { if (before) before(); if (waiting.length) next(); };
})();
