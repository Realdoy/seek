// Notes that something was typed or picked on this page (draft.js asks later).
(function () {
  if ("__seekTyped" in window) return;
  let typed = false;
  Object.defineProperty(window, "__seekTyped", { get: () => typed });
  const on = () => { typed = true; };
  for (const t of ["input", "change"]) addEventListener(t, on, { capture: true, once: true, passive: true });
})();
