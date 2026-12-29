// Printing (Windows; print.rs): what comes out on the left, the choices on the
// right. A PDF tab, and a website's own Print button, still get the engine's:
// a page waits for its own print(), and changes itself back right after.
(function () {
  const { invoke } = window.__TAURI__.core;
  const listen = (ev, fn) => window.__TAURI__.webview.getCurrentWebview().listen(ev, fn);
  const { el, esc } = Seek;
  const PDF = ""; // the first "printer"
  let last = null; // your choices, until Seek closes

  Seek.print = async function () {
    const tab = Seek.activeTab();
    if (!tab || tab.start || tab.crashed || tab.failed || Seek.overlayOpen) return;
    const can = await invoke("print_start", { id: tab.id }).catch(() => null);
    if (!can) return; // the engine shows its own (a PDF)
    const id = tab.id;
    const card = Seek.utility("Print", "");
    card.classList.add("print");
    card.querySelector(":scope > p").remove();
    const o = { printer: can.printers.includes(can.usual) ? can.usual : PDF, copies: 1, pages: "", wide: false, color: true, paper: can.paper, margins: "normal", scale: 100, sides: "one", backgrounds: false, header: false, ...last };
    if (o.printer !== PDF && !can.printers.includes(o.printer)) o.printer = PDF;

    const body = el("div", "print-body"), left = el("div", "print-look"), right = el("div", "print-set");
    const sheet = el("div", "print-sheet"), img = el("img"), note = el("div", "print-note", "Getting it ready\u2026");
    img.alt = "";
    sheet.append(img, note);
    const nav = el("div", "print-nav"), back = el("button", "ib", icon("back", 15)), count = el("span"), fwd = el("button", "ib", icon("forward", 15));
    back.title = "Previous page"; fwd.title = "Next page";
    nav.append(back, count, fwd);
    left.append(sheet, nav);

    let at = 1, many = 0, turn = 0, timer = 0;
    const gone = () => !card.isConnected || Seek.overlayOpen !== "utility";
    const go = el("button", "btn primary");
    async function show() {
      const mine = turn;
      count.textContent = many ? `${at} of ${many}` : "";
      back.disabled = at <= 1; fwd.disabled = at >= many;
      const src = await invoke("print_page", { n: at }).catch(() => null);
      if (mine !== turn || gone()) return;
      if (src) { img.src = src; note.hidden = true; img.hidden = false; } else { note.textContent = "No picture of this page"; note.hidden = false; img.hidden = true; }
    }
    async function draw() {
      const mine = ++turn;
      go.disabled = true;
      sheet.classList.add("busy");
      try {
        const n = await invoke("print_preview", { id, o });
        if (mine !== turn || gone()) return;
        many = n;
        at = Math.min(at, many);
        await show();
        go.disabled = false;
      } catch (e) {
        if (mine !== turn || gone()) return;
        many = 0; count.textContent = "";
        back.disabled = fwd.disabled = true;
        img.hidden = true; note.hidden = false; note.textContent = String(e);
      }
      if (mine === turn) sheet.classList.remove("busy");
    }
    const soon = () => { clearTimeout(timer); go.disabled = true; timer = setTimeout(draw, 350); };
    back.onclick = () => { at--; turn++; show(); };
    fwd.onclick = () => { at++; turn++; show(); };

    const row = (name, input) => { const r = el("label", "print-row", `<span>${esc(name)}</span>`); r.append(input); return r; };
    const pick = (key, list, after) => {
      const s = el("select", "text-in");
      for (const [v, t] of list) { const x = el("option", "", esc(t)); x.value = String(v); s.append(x); }
      s.value = String(o[key]);
      s.onchange = () => { o[key] = list.find(([v]) => String(v) === s.value)[0]; (after || soon)(); };
      return s;
    };
    const copies = el("input", "text-in"), pages = el("input", "text-in");
    copies.type = "number"; copies.min = 1; copies.max = 999; copies.value = o.copies;
    copies.onchange = () => { copies.value = o.copies = Math.min(999, Math.max(1, Math.round(Number(copies.value)) || 1)); };
    pages.placeholder = "All, or 1-3, 5"; pages.value = o.pages;
    pages.oninput = () => { o.pages = pages.value.trim(); soon(); };
    const tick = (key, name) => { const l = el("label", "print-tick"), i = el("input"); i.type = "checkbox"; i.checked = o[key]; i.onchange = () => { o[key] = i.checked; soon(); }; l.append(i, el("span", "", esc(name))); return l; };
    const papers = [["a4", "A4"], ["a5", "A5"], ["a3", "A3"], ["letter", "Letter"], ["legal", "Legal"]];

    const onPaper = [row("Copies", copies), row("Colour", pick("color", [[true, "Colour"], [false, "Black and white"]], () => {})), row("Sides", pick("sides", [["one", "One side"], ["long", "Both sides"], ["short", "Both, flip on short edge"]], () => {}))];
    const forPrinter = () => { const pdf = o.printer === PDF; for (const r of onPaper) r.hidden = pdf; go.textContent = pdf ? "Save" : "Print"; };
    const more = el("details", "print-more", "<summary>More</summary>");
    more.append(row("Paper", pick("paper", papers)), row("Margins", pick("margins", [["normal", "Normal"], ["small", "Small"], ["none", "None"]])),
      row("Size", pick("scale", [50, 60, 70, 80, 90, 100, 110, 125, 150, 200].map((n) => [n, n + " %"]))), tick("backgrounds", "Backgrounds"), tick("header", "Date, title and address"));
    const own = el("button", "link", "Windows' own print window");
    own.onclick = () => { Seek.closeOverlay(true); invoke("print_engine", { id }); };
    const acts = el("div", "util-row"), cancel = el("button", "btn", "Cancel");
    cancel.onclick = () => Seek.closeOverlay(true, { why: "toggle" });
    acts.append(cancel, go);
    right.append(row("Printer", pick("printer", [[PDF, "Save as PDF"], ...can.printers.map((p) => [p, p])], forPrinter)), ...onPaper, row("Pages", pages),
      row("Layout", pick("wide", [[false, "Upright"], [true, "Sideways"]])), more, own, acts);
    forPrinter();
    body.append(left, right);
    card.append(body);
    go.onclick = async () => {
      go.disabled = true;
      last = { ...o, copies: 1, pages: "" };
      try {
        if (o.printer === PDF) {
          const name = await invoke("print_save", { title: tab.title || "" });
          if (!name) { go.disabled = false; return; } // you closed Windows' box
          Seek.closeOverlay(true);
          Seek.toast(`Saved as ${name}`);
        } else {
          const done = invoke("print_go", { id, o });
          Seek.closeOverlay(true);
          Seek.toast(`Printing on ${o.printer}`);
          await done;
        }
      } catch (e) { Seek.toast(String(e)); if (!gone()) go.disabled = false; }
    };
    draw();
    go.focus();
    const open = setInterval(() => { if (gone()) { clearInterval(open); invoke("print_end"); } }, 2000);
  };
  listen("print", () => Seek.print());
})();
