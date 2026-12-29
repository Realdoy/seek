const speed = document.getElementById("speed"), now = document.getElementById("now"), steps = document.getElementById("steps");
const STEPS = [0.75, 1, 1.25, 1.5, 2, 3];
function show(v) {
  speed.value = v;
  now.textContent = `${Number(v)}×`;
  for (const b of steps.children) b.setAttribute("aria-pressed", String(Number(b.value) === Number(v)));
}
function choose(v) {
  show(v);
  chrome.storage.local.set({ speed: Number(v) });
}
for (const v of STEPS) {
  const b = document.createElement("button");
  b.value = v;
  b.textContent = `${v}×`;
  b.addEventListener("click", () => choose(v));
  steps.append(b);
}
speed.addEventListener("input", () => choose(speed.value));
chrome.storage.local.get({ speed: 1 }).then((s) => show(s.speed));
