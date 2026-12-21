// Profiles (profiles.rs): the little face in the column, its menu, and
// Settings › Profiles. Each profile is a Seek of its own, so switching opens
// (or brings forward) that profile's window.
(function () {
  const { invoke } = window.__TAURI__.core;
  const { el, esc, toast } = Seek;
  const $ = (s) => document.querySelector(s);
  const COLORS = ["#5b6cff", "#e5484d", "#30a46c", "#f76b15", "#8e4ec6", "#0091ff", "#d6409f", "#12a594"];
  const FACES = ["🦊", "🐼", "🐸", "🐧", "🐙", "🦉", "🐢", "🦄", "🐝", "🐱", "🐶", "🐻", "💼", "🎮", "📚", "🎵"];

  Seek.profiles = { current: "main", list: [] };
  const mine = () => Seek.profiles.list.find((p) => p.id === Seek.profiles.current) || { name: "Personal", color: COLORS[0], icon: "" };
  const load = async () => { Seek.profiles = await invoke("profiles"); drawFace(); return Seek.profiles; };

  // The round picture: an emoji, or the name's first letter.
  function face(p, cls = "") {
    const f = el("span", "face " + cls, p.icon ? `<span class="emoji">${esc(p.icon)}</span>` : esc(([...(p.name || "?")][0] || "?").toUpperCase()));
    f.style.setProperty("--c", p.color);
    return f;
  }

  function drawFace() {
    for (const b of [$("#profile"), $("#t-profile")]) {
      const k = Seek.keyFor("profiles");
      b.replaceChildren(face(mine()));
      b.title = `Profile: ${mine().name}${k ? ` (${k})` : ""}`;
    }
  }

  const switchTo = (id) => invoke("profile_open", { id }).catch((e) => toast(String(e)));

  async function menu(x, y) {
    await load().catch(() => {});
    const items = Seek.profiles.list.map((p) => ({
      label: p.name, face: face(p, "small"), on: p.id === Seek.profiles.current,
      run: () => (p.id === Seek.profiles.current ? 0 : switchTo(p.id)),
    }));
    Seek.openMenu([
      { custom: el("div", "menu-title", "Profiles") }, ...items, "-",
      { label: "New profile", icon: "plus", run: () => Seek.openPanel("settings", "profiles", "new") },
      { label: "Manage profiles", icon: "settings", run: () => Seek.openPanel("settings", "profiles") },
    ], x, y);
  }
  Seek.profileMenu = menu;

  for (const id of ["#profile", "#t-profile"]) {
    $(id).addEventListener("click", (e) => { const r = e.currentTarget.getBoundingClientRect(); menu(r.left, r.bottom + 4); });
  }
  // From the keyboard, or the Island's dock: under the face, or mid-window when it isn't showing.
  listen("profile-menu", () => {
    const b = [$("#profile"), $("#t-profile")].find((b) => b.offsetParent);
    const r = b && b.getBoundingClientRect();
    menu(r ? r.left : innerWidth / 2 - 110, r ? r.bottom + 4 : innerHeight / 3);
  });
  listen("profiles", (e) => { Seek.profiles = e.payload; drawFace(); });
  listen("keys", () => drawFace());

  // Ctrl+K: "Switch to Work", next to every other action.
  Seek.profileActions = () => [
    ...Seek.profiles.list.filter((p) => p.id !== Seek.profiles.current).map((p) => ({ t: `Switch to profile: ${p.name}`, i: "user", run: () => switchTo(p.id) })),
    { t: "New profile", i: "user", run: () => Seek.openPanel("settings", "profiles", "new") },
  ];

  // ------------------------------------------------------------ Settings › Profiles
  // Name, face and colour, for a new profile or one you have. change(patch) on every pick.
  function editor(p, change) {
    const box = el("div", "pf-edit");
    const name = el("input", "text-in");
    name.value = p.name;
    name.maxLength = 30;
    name.placeholder = "Name (Work, School, Gaming…)";
    name.addEventListener("change", () => change({ name: name.value }));
    const row = (list, key, make) => {
      const r = el("div", "pf-row");
      for (const v of list) {
        const b = make(v);
        b.classList.toggle("on", p[key] === v);
        b.addEventListener("click", () => {
          p[key] = v;
          r.querySelectorAll("button").forEach((o) => o.classList.toggle("on", o === b));
          change({ [key]: v });
        });
        r.append(b);
      }
      return r;
    };
    box.append(name,
      row(["", ...FACES], "icon", (v) => { const b = el("button", "dot", v ? `<span class="emoji">${v}</span>` : "A"); b.title = v ? "Use this face" : "First letter of the name"; return b; }),
      row(COLORS, "color", (v) => { const b = el("button", "swatch"); b.title = "Colour"; b.style.setProperty("--c", v); return b; }));
    return { box, name };
  }

  Seek.pages.profiles = async function (body, arg) {
    const { head, group } = Seek.ui;
    const list = el("div", "group pf-list");
    let editing = null, asking = null;

    function draw() {
      list.replaceChildren(...Seek.profiles.list.map((p) => {
        const here = p.id === Seek.profiles.current;
        const row = el("div", "opt pf");
        const who = el("div", "pf-who");
        who.append(face(p, "big"), el("div", "l", `<span>${esc(p.name)}</span><small>${here ? "You're here" : p.open ? "Open in another window" : "Not open"}</small>`));
        const acts = el("div", "pf-acts");
        const button = (text, run, cls = "btn") => { const b = el("button", cls, esc(text)); b.addEventListener("click", run); acts.append(b); };
        if (asking === p.id) {
          acts.append(el("small", "", "Its tabs, history, passwords and logins go for good."));
          button("Delete", async () => {
            asking = null;
            try { await invoke("profile_delete", { id: p.id }); toast(`${p.name} deleted`); } catch (e) { toast(String(e), 4000); }
            await load();
            draw();
          }, "btn pf-danger");
          button("Keep", () => { asking = null; draw(); });
        } else {
          if (!here) button(p.open ? "Show" : "Open", () => switchTo(p.id));
          button(editing === p.id ? "Done" : "Edit", () => { editing = editing === p.id ? null : p.id; draw(); });
          if (!here && p.id !== "main") button("Delete", () => { asking = p.id; draw(); });
        }
        row.append(who, acts);
        if (editing !== p.id) return row;
        const wrap = el("div", "pf-open");
        wrap.append(row, editor(p, async (patch) => {
          try { await invoke("profile_edit", { id: p.id, ...patch }); } catch (e) { toast(String(e)); }
          const shown = Seek.profiles.list.find((o) => o.id === p.id) || p;
          who.replaceChild(face(shown, "big"), who.firstChild);
          who.querySelector(".l span").textContent = shown.name;
        }).box);
        return wrap;
      }));
    }

    await load().catch(() => {});
    draw();

    // A new one starts with a face and colour nobody has yet.
    const free = (all, key) => all.filter((v) => !Seek.profiles.list.some((p) => p[key] === v));
    const pick = (all, key) => { const f = free(all, key); return (f.length ? f : all)[Math.floor(Math.random() * (f.length || all.length))]; };
    const fresh = { name: "", icon: pick(FACES.slice(0, 12), "icon"), color: pick(COLORS, "color") };
    const preview = el("div", "pf-new");
    const show = () => preview.replaceChildren(face({ ...fresh, name: fresh.name || "?" }, "huge"));
    show();
    const ed = editor(fresh, (patch) => { Object.assign(fresh, patch); show(); });
    const make = el("button", "btn primary", "Create and open");
    const create = async () => {
      if (make.disabled) return;
      make.disabled = true;
      try { await invoke("profile_add", { name: ed.name.value, color: fresh.color, icon: fresh.icon }); toast("Opening your new profile…"); Seek.openPanel("settings", "profiles"); }
      catch (e) { toast(String(e), 4000); make.disabled = false; }
    };
    make.addEventListener("click", create);
    ed.name.addEventListener("keydown", (e) => { if (e.key === "Enter") create(); });
    ed.box.append(make);
    const card = el("div", "pf-card");
    card.append(preview, ed.box);

    body.append(
      head("Profiles", "Each profile is like a separate Seek: its own tabs, history, bookmarks, passwords, extensions and logins. One that isn't open uses no memory."),
      list,
      group("New profile", card),
      el("p", "lead", "A new profile starts with this one's settings and shortcuts, but none of its data. Links from other apps open in the profile you used last. Anyone who uses this Windows account can open every profile, so it keeps things apart, not secret."),
    );
    if (arg === "new") setTimeout(() => { ed.name.focus(); card.scrollIntoView({ block: "center" }); }, 0);
  };

  load().catch(() => drawFace());
})();
