// Liquid glass (1.5): while the page is out of the way for the command bar, a
// panel or a menu that reaches over it, the frame behind shows the page's last
// picture, frosted (see glass.css), instead of an empty frame. It watches the
// overlay and the menu open and close, so the rest of the interface doesn't
// need to know about it.
(function () {
  const root = document.documentElement;
  const overlay = document.getElementById("overlay");
  const menu = document.getElementById("menu");
  if (!overlay || !menu || Seek.windowed) return;
  let asked = 0, was = false;
  async function update() {
    const on = root.classList.contains("glass") && Seek.state.active != null &&
      (!overlay.hidden || (!menu.hidden && !!Seek.menuCovered));
    if (on === was) return;
    was = on;
    const n = ++asked;
    if (!on) return root.classList.remove("frosted");
    const pic = await invoke("tab_preview", { id: Seek.state.active }).catch(() => null);
    if (n !== asked || !pic) return; // closed again first, or no picture yet
    root.style.setProperty("--frost", `url("${pic}")`);
    root.classList.add("frosted");
  }
  const watch = new MutationObserver(update);
  watch.observe(overlay, { attributes: true, attributeFilter: ["hidden"] });
  watch.observe(menu, { attributes: true, attributeFilter: ["hidden"] });
})();
