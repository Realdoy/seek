// A profile's round picture, drawn the same way everywhere (the column, the
// bars, the Island's dock, menus, Ctrl+K and Settings).
(function () {
  const Seek = (window.Seek = window.Seek || {});

  // Built-in pictures (ui/avatars, made by tools/make_avatars.py).
  Seek.AVATARS = ["fox", "cat", "owl", "panda", "frog", "penguin", "whale", "bunny", "mountain", "moon", "leaf", "flower",
    "bloom", "orbit", "waves", "tiles", "arcs", "prism", "dunes", "rings", "blobs", "stripes", "sunrise", "confetti"];
  // Backgrounds behind initials, besides a plain colour (profiles.rs knows g1..g8).
  Seek.GRADIENTS = {
    g1: ["#ff8a5b", "#ea4c89"], g2: ["#5b6cff", "#8e4ec6"], g3: ["#12a594", "#0091ff"], g4: ["#f6b73c", "#f76b15"],
    g5: ["#30a46c", "#0f766e"], g6: ["#e5484d", "#8e4ec6"], g7: ["#3a3f55", "#171923"], g8: ["#38bdf8", "#6366f1"],
  };
  Seek.faceBg = (bg) => {
    const g = Seek.GRADIENTS[bg];
    return g ? `linear-gradient(135deg, ${g[0]}, ${g[1]})` : bg;
  };
  // What a profile with no picture shows: its letters, or its name's first.
  Seek.initialsOf = (p) => (p.initials || [...((p.name || "").trim() || "?")][0]).toUpperCase();

  Seek.face = function (p, cls = "") {
    const f = document.createElement("span");
    f.className = "face " + cls;
    f.style.setProperty("--c", p.color);
    const src = p.avatar === "photo" ? p.photo : /^art:[a-z]+$/.test(p.avatar || "") ? `avatars/${p.avatar.slice(4)}.svg` : "";
    if (src) {
      const img = document.createElement("img");
      img.src = src;
      img.alt = "";
      img.draggable = false;
      f.classList.add("pic");
      f.append(img);
      return f;
    }
    const s = document.createElement("span");
    s.textContent = p.icon || Seek.initialsOf(p);
    if (p.icon) s.className = "emoji";
    else {
      if (s.textContent.length > 1) f.classList.add("two");
      if (p.bg) {
        f.classList.add("solid");
        f.style.setProperty("--bg", Seek.faceBg(p.bg));
      }
    }
    f.append(s);
    return f;
  };
})();
