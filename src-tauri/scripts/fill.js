// Fills saved passwords. Asks Seek once a page shows a password field; Seek
// answers with the logins for the site really in the tab. One login is
// filled straight away; with several, a small list opens on the field.
(function () {
  if (window.top !== window || !window.chrome || !chrome.webview) return;
  if (location.protocol !== "https:" && location.hostname !== "localhost") return;
  const wv = chrome.webview;
  const post = wv.postMessage.bind(wv);
  let logins = null, asked = false, list = null;

  const visible = (el) => el.offsetParent !== null && !el.disabled && !el.readOnly;
  const passFields = () => [...document.querySelectorAll("input[type=password]")].filter(visible);
  function userFieldFor(pass) {
    const inputs = [...(pass.form || document).querySelectorAll("input")].filter(visible);
    const before = inputs.slice(0, inputs.indexOf(pass)).reverse();
    return before.find((i) => /^(text|email|tel)?$/.test(i.type) && i.type !== "hidden") || null;
  }
  function set(el, value) {
    if (!el) return;
    const proto = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
    proto.set.call(el, value);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  }
  function fill(login, pass) {
    set(userFieldFor(pass), login.user);
    set(pass, login.pass);
    closeList();
  }
  function closeList() { if (list) { list.remove(); list = null; } }
  function openList(pass) {
    closeList();
    const r = pass.getBoundingClientRect();
    const host = document.createElement("div");
    const root = host.attachShadow({ mode: "closed" });
    host.style.cssText = `position:fixed;z-index:2147483647;left:${r.left}px;top:${r.bottom + 4}px`;
    root.innerHTML = `<style>
      .l{font:13px system-ui,sans-serif;background:#fff;color:#222;border-radius:8px;box-shadow:0 6px 24px rgba(0,0,0,.18),0 0 0 1px rgba(0,0,0,.08);padding:4px;min-width:${Math.max(200, r.width)}px}
      .h{font-size:11px;color:#888;padding:4px 8px}
      button{all:unset;display:block;width:100%;box-sizing:border-box;padding:7px 8px;border-radius:6px;cursor:default}
      button:hover{background:#eef0ff}</style><div class="l"><div class="h">Saved in Seek</div></div>`;
    const box = root.querySelector(".l");
    logins.forEach((l) => {
      const b = document.createElement("button");
      b.textContent = l.user || "(no username)";
      b.addEventListener("mousedown", (e) => { e.preventDefault(); fill(l, pass); });
      box.appendChild(b);
    });
    document.documentElement.appendChild(host);
    list = host;
  }
  function offer() {
    const fields = passFields();
    if (!fields.length || !logins || !logins.length) return;
    fields.forEach((pass) => {
      if (pass.dataset.seekFill) return;
      pass.dataset.seekFill = "1";
      const user = userFieldFor(pass);
      [pass, user].forEach((f) => f && f.addEventListener("focus", () => logins.length > 1 && openList(pass)));
      [pass, user].forEach((f) => f && f.addEventListener("blur", () => setTimeout(closeList, 150)));
      if (logins.length === 1 && !pass.value) fill(logins[0], pass);
    });
  }
  wv.addEventListener("message", (e) => {
    if (!e.data || !Array.isArray(e.data.seekPw)) return;
    logins = e.data.seekPw;
    offer();
  });
  function check() {
    if (!passFields().length) return;
    if (!asked) { asked = true; post({ seek: "pw" }); } else offer();
  }
  addEventListener("DOMContentLoaded", check);
  addEventListener("load", check);
  let t = 0;
  new MutationObserver(() => { clearTimeout(t); t = setTimeout(check, 300); })
    .observe(document, { childList: true, subtree: true });
})();
