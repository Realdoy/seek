// Settings › Extensions › Store: Seek's own extension store. What stands in it is
// the extensions/ folder of Seek's GitHub repository (src-tauri/src/shop.rs reads
// it). Nothing is added before you have seen what it may do.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc } = Seek;
  const SUGGEST = "https://github.com/Realdoy/seek/issues/new?template=extension.yml";
  const say = (e) => Seek.toast(String(e), 6000);

  Seek.pages.extstore = function (body) {
    const { head, group, opt } = Seek.ui;
    const st = { shelf: null, error: "", mine: [], find: "", kind: "", busy: new Set() };
    const shelf = el("div");
    const visit = (url) => { invoke("close_settings_window"); Seek.closeOverlay(false); invoke("open_url", { input: url }); };
    body.append(head("Store", "Small helpers for your browser, picked for Seek. You see what each one may do before it's added."), shelf);

    const has = (x) => st.mine.find((m) => m.storeId === x.storeId);

    // What it may do, then your yes.
    async function add(x) {
      if (st.busy.has(x.storeId)) return;
      st.busy.add(x.storeId);
      fill();
      try {
        const o = await invoke("extension_check", { input: x.storeId });
        const wants = o.added ? o.newAccess : o.access;
        const pic = el("div", "es-head", Seek.extIcon(o, 40));
        const list = wants.length ? el("ul", "es-wants", wants.map((w) => `<li>${esc(w)}</li>`).join("")) : null;
        // Settings may be closed by now: then nobody asked for this question.
        if (!body.isConnected) return;
        const yes = await Seek.layers.ask({ title: `Add ${x.name}?`, text: wants.length ? "It will be able to:" : "It doesn't ask for anything special.", more: list, head: pic, yes: "Add" });
        if (!yes) return;
        const got = await invoke("extension_add", { id: o.id });
        Seek.toast(`${x.name} is added.` + (got && got.hasPopup ? " It's behind the puzzle button." : "") + (SeekOS.mac ? " Restart Seek to use it in tabs that are already open." : " Reload open pages to use it there."), 6000);
      } catch (e) { say(e); } finally {
        st.busy.delete(x.storeId);
        await refresh();
      }
    }

    function card(x) {
      const c = el("article", "es-card"), mine = has(x), busy = st.busy.has(x.storeId);
      const pic = el("img");
      pic.width = pic.height = 40;
      pic.alt = "";
      pic.loading = "lazy";
      pic.addEventListener("error", () => pic.replaceWith(el("span", "es-none", icon("puzzle", 24))));
      pic.src = x.icon;
      const top = el("div", "es-top");
      top.append(pic, el("div", "es-who", `<b>${esc(x.name)}</b><small>${esc(x.ours ? "Made by Seek" : x.by ? "by " + x.by : "")}</small>`));
      const foot = el("div", "es-foot");
      const go = el("button", "btn small" + (mine ? "" : " primary"), mine ? "Added" : busy ? "One moment…" : "Add");
      go.disabled = !!mine || busy;
      go.setAttribute("aria-label", `${go.textContent}: ${x.name}`);
      go.addEventListener("click", () => add(x));
      foot.append(go);
      if (x.tried) foot.append(el("small", "es-tried", "Tried in Seek"));
      const more = el("button", "ib", icon("more", 15));
      more.title = "More";
      more.setAttribute("aria-haspopup", "menu");
      more.addEventListener("click", () => {
        const r = more.getBoundingClientRect();
        Seek.openMenu([
          { label: x.ours ? "See its code" : "Its page in Chrome's store", icon: "globe", run: () => visit(x.page) },
          ...(mine ? [{ label: "Manage", icon: "settings", run: () => Seek.openPanel("settings", "extensions") }] : []),
        ], r.right, r.bottom + 4, r);
      });
      foot.append(more);
      c.append(top, el("p", "", esc(x.about)), foot);
      return c;
    }

    let fill = () => {};
    function draw() {
      if (st.error) {
        fill = () => {};
        const again = el("button", "btn", "Try again");
        again.addEventListener("click", () => load(true));
        return shelf.replaceChildren(group("", opt("The store isn't there", st.error, again)));
      }
      if (!st.shelf) return shelf.replaceChildren(el("p", "lead", "Opening the store…"));
      const all = st.shelf.list;
      const find = el("input", "text-in");
      find.type = "search";
      find.placeholder = "Search extensions";
      find.setAttribute("aria-label", "Search extensions");
      find.value = st.find;
      find.addEventListener("input", () => { st.find = find.value; fill(); });
      const chips = el("div", "sk-tags"), bar = el("div", "sk-bar"), rows = el("div");
      for (const [key, name] of [["", "All"], ...st.shelf.kinds.filter(([k]) => all.some((x) => x.kind === k))]) {
        const b = el("button", "sk-tag", esc(name));
        b.dataset.kind = key;
        b.addEventListener("click", () => { st.kind = key; fill(); });
        chips.append(b);
      }
      bar.append(find, chips);
      fill = () => {
        for (const b of chips.children) { b.classList.toggle("on", b.dataset.kind === st.kind); b.setAttribute("aria-pressed", String(b.dataset.kind === st.kind)); }
        const words = st.find.toLowerCase().split(/\s+/).filter(Boolean);
        const hits = all.filter((x) => (!st.kind || x.kind === st.kind) && words.every((w) => `${x.name} ${x.by} ${x.about}`.toLowerCase().includes(w)));
        const part = (name, list) => {
          if (!list.length) return [];
          const grid = el("div", "es-grid");
          grid.append(...list.map(card));
          return [el("h4", "es-h", name), grid];
        };
        rows.replaceChildren(...part("Made by Seek", hits.filter((x) => x.ours)), ...part("From the Chrome Web Store", hits.filter((x) => !x.ours)));
        if (!hits.length) rows.append(el("p", "lead", "Nothing like that here yet."));
      };
      const other = el("button", "btn", "Add another way"), tell = el("button", "btn", "Suggest one");
      other.addEventListener("click", () => Seek.openPanel("settings", "extensions"));
      tell.addEventListener("click", () => visit(SUGGEST));
      shelf.replaceChildren(bar, rows, group("Not here?",
        opt("Any Chrome extension", "Paste its link under Installed.", other),
        opt("Should it be in the store?", "Tell us on GitHub. You need a free account there.", tell)));
      fill();
    }

    async function refresh() {
      try { st.mine = (await invoke("extensions_list")) || []; } catch { /* as it was */ }
      fill();
    }
    async function load(again) {
      st.error = "";
      st.shelf = null;
      draw();
      try { st.shelf = await invoke("extensions_store", { again }) || { kinds: [], list: [] }; } catch (e) { st.error = String(e); }
      if (body.isConnected) draw();
    }

    draw();
    // The search in Settings draws every page out of sight: nothing is fetched for that.
    if (!body.isConnected) return;
    refresh();
    load(false);
  };
})();
