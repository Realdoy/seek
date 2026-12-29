// The toolbar buttons: which of them show, where, and in what order
// (Settings › Toolbar). The buttons themselves are moved, so what a click
// does stays with them. Window buttons are never part of this.
(function () {
  const $ = (s) => document.querySelector(s);
  const root = document.documentElement;
  // [name, element, label, icon]
  const ITEMS = [
    ["back", "#back", "Back", "back"], ["forward", "#forward", "Forward", "forward"], ["reload", "#reload", "Reload", "reload"],
    ["settings", "#open-settings", "Settings", "settings"], ["claude", "#claude", "Claude", "claude"], ["music", "#music", "Music", "music"],
    ["downloads", "#dl", "Downloads", "download"], ["extensions", "#exts", "Extensions", "puzzle"], ["newspace", "#add-space", "New space", "plus"],
  ];
  const NAMES = ITEMS.map((i) => i[0]);
  const TOP = ["back", "forward", "reload"];
  const nodes = new Map(ITEMS.map(([name, sel]) => [name, $(sel)]));
  const park = Object.assign(document.createElement("div"), { hidden: true, id: "tool-park" });
  document.body.append(park);

  // Which buttons are where. Empty lists in the settings mean Seek's own.
  function arrangement(s) {
    let top = (s.toolbarTop || []).filter((n) => NAMES.includes(n));
    let bottom = (s.toolbarBottom || []).filter((n) => NAMES.includes(n) && !top.includes(n));
    const own = !(s.toolbarTop || []).length && !(s.toolbarBottom || []).length;
    if (own) {
      top = TOP.slice();
      // The classic top bar has no room to spare: just these on the right.
      bottom = s.layout === "top" ? ["downloads", "extensions", "claude", "settings"] : NAMES.filter((n) => !TOP.includes(n));
    }
    // Settings can't be lost.
    if (!top.includes("settings") && !bottom.includes("settings")) bottom.unshift("settings");
    return { top, bottom, hidden: NAMES.filter((n) => !top.includes(n) && !bottom.includes(n)), own };
  }

  let last = "";
  function apply(s) {
    const layout = s.layout || "side";
    const { top, bottom } = arrangement(s);
    const signature = JSON.stringify([layout, top, bottom]);
    if (signature === last) return;
    last = signature;
    const bar = ["top", "sidetop", "pagebar", "arc"].includes(layout);
    for (const node of nodes.values()) park.append(node);
    const head = bar ? $("#topbar .nav") : $(".top .nav");
    head.append(...top.map((n) => nodes.get(n)));
    if (layout === "top") { $("#t-tools").append(...bottom.map((n) => nodes.get(n))); return; }
    // The column's foot: buttons, the space dots, then "new space".
    const spaces = $("#spaces");
    for (const n of bottom) {
      if (n === "newspace") spaces.after(nodes.get(n));
      else spaces.before(nodes.get(n));
    }
  }

  // arrange.js moved the buttons: put them in place again next time.
  window.SeekToolbar = { ITEMS, arrangement, apply, forget: () => { last = ""; } };
})();
