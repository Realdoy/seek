// Notes what draft.js and leave.js ask later: was something typed or picked on
// this page (__seekTyped), was it used at all (__seekUsed)? The engine's own
// answer to that (navigator.userActivation) is "yes" as soon as Seek asks a page
// something. Clicks count whoever makes them: an agent's come from a script.
(function () {
  if ("__seekTyped" in window) return;
  const notes = { __seekTyped: false, __seekUsed: false };
  const when = (name, types) => {
    Object.defineProperty(window, name, { get: () => notes[name] });
    for (const t of types) addEventListener(t, () => { notes[name] = true; }, { capture: true, once: true, passive: true });
  };
  when("__seekTyped", ["input", "change"]);
  when("__seekUsed", ["pointerdown", "keydown", "click", "input"]);
})();
