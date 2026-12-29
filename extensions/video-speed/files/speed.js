// 1 means "leave it alone": the page's own speed buttons keep working then.
let speed = 1;
const every = () => document.querySelectorAll("video, audio");
function set(m) {
  if (speed === 1 || m.playbackRate === speed) return;
  m.defaultPlaybackRate = speed;
  m.playbackRate = speed;
}
// Media events don't bubble, but they can be caught on their way down.
for (const e of ["play", "playing", "loadeddata"]) {
  document.addEventListener(e, (x) => x.target instanceof HTMLMediaElement && set(x.target), true);
}
chrome.storage.local.get({ speed: 1 }).then((s) => { speed = s.speed; every().forEach(set); });
chrome.storage.onChanged.addListener((c) => {
  if (!c.speed) return;
  speed = c.speed.newValue || 1;
  for (const m of every()) {
    m.defaultPlaybackRate = speed;
    m.playbackRate = speed;
  }
});
