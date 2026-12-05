// Seek's helper on every https page: saved passwords and cards.
// - A page with a password field asks Seek for the logins of the site really
//   in the tab. One login is filled straight away; with several, a small list
//   opens on the field.
// - After a sign-in form is sent, Seek is told, so it can offer to save it.
// - A page with card fields tells Seek; the card itself only arrives when you
//   pick it in Seek's own interface, never because a page asked.
// Messages go as JSON text: Tauri's page script only passes strings.
(function () {
  if (window.top !== window || !window.chrome || !chrome.webview || window.__seekFill) return;
  Object.defineProperty(window, "__seekFill", { value: true });
  if (location.protocol !== "https:" && location.hostname !== "localhost") return;
  const wv = chrome.webview;
  const post = (m) => wv.postMessage(JSON.stringify(m));
  let logins = null, asked = false, list = null, cardsTold = false, lastSent = "";

  const visible = (el) => el.offsetParent !== null && !el.disabled && !el.readOnly;
  const passFields = () => [...document.querySelectorAll("input[type=password]")].filter(visible);
  const isUserish = (i) => /^(text|email|tel)?$/.test(i.type) && visible(i);
  function userFieldFor(pass) {
    const inputs = [...(pass ? pass.form || document : document).querySelectorAll("input")].filter(visible);
    const before = pass ? inputs.slice(0, inputs.indexOf(pass)).reverse() : inputs;
    return before.find((i) => isUserish(i) && /user|mail|login|name|phone|id/i.test(i.name + i.id + i.autocomplete + i.type))
      || before.find(isUserish) || null;
  }
  function set(el, value) {
    if (!el || value == null) return;
    el.focus();
    const proto = Object.getOwnPropertyDescriptor(el.tagName === "SELECT" ? HTMLSelectElement.prototype : HTMLInputElement.prototype, "value");
    proto.set.call(el, String(value));
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  }
  function fill(login, pass) {
    pass = pass || passFields()[0];
    const user = userFieldFor(pass);
    if (login.user) set(user, login.user);
    if (pass) set(pass, login.pass);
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

  // ---- after signing in: offer to save
  function captureLogin(scope) {
    const fields = passFields().filter((p) => p.value && (!scope || scope.contains(p)));
    if (!fields.length) return;
    // A sign-up or change form has two password fields; the last is the new one.
    const pass = fields[fields.length - 1];
    const user = userFieldFor(fields[0]);
    const msg = { seek: "pwsave", user: user ? user.value.trim() : "", pass: pass.value };
    const key = msg.user + "\n" + msg.pass;
    if (key === lastSent) return;
    lastSent = key;
    post(msg);
  }
  addEventListener("submit", (e) => captureLogin(e.target), true);
  addEventListener("click", (e) => {
    const b = e.target.closest && e.target.closest("button, input[type=submit], [role=button]");
    if (b && passFields().some((p) => p.value)) captureLogin(b.form || null);
  }, true);
  addEventListener("keydown", (e) => {
    if (e.key === "Enter" && e.target && e.target.type === "password") captureLogin(e.target.form || null);
  }, true);

  // ---- cards
  const text = (i) => (i.name || "") + " " + (i.id || "") + " " + (i.placeholder || "") + " " + (i.getAttribute("aria-label") || "");
  const CARD = {
    number: (i) => /cc-number/.test(i.autocomplete) || /card.?num|cc.?num|cardnumber|kartennummer|numero.?carte/i.test(text(i)),
    name: (i) => /cc-name/.test(i.autocomplete) || /card.?holder|name.?on.?card|cc.?name|karteninhaber/i.test(text(i)),
    month: (i) => /cc-exp-month/.test(i.autocomplete) || /exp\w*.?(month|mm)\b|cc.?month/i.test(text(i)),
    year: (i) => /cc-exp-year/.test(i.autocomplete) || /exp\w*.?(year|yy)\b|cc.?year/i.test(text(i)),
    exp: (i) => /^cc-exp$/.test(i.autocomplete) || /expir|exp.?date|mm.?\/.?yy|ablauf/i.test(text(i)),
  };
  const formFields = () => [...document.querySelectorAll("input, select")].filter((i) => visible(i) && i.type !== "hidden");
  // Card boxes a payment company shows in a frame (same list as webview2.rs).
  const PAY = ["stripe.com", "braintreegateway.com", "braintree-api.com", "adyen.com", "checkout.com", "squareup.com",
    "squarecdn.com", "paypal.com", "recurly.com", "mollie.com", "worldpay.com", "authorize.net",
    "cybersource.com", "chargebee.com", "paddle.com", "klarna.com", "shopifycs.com", "shopify.com"];
  const payFrame = (f) => {
    try {
      const h = new URL(f.src, location.href).hostname;
      return f.offsetParent !== null && PAY.some((d) => h === d || h.endsWith("." + d)) && f.getBoundingClientRect().height > 20;
    } catch (e) { return false; }
  };
  function checkCards() {
    if (cardsTold) return;
    if (formFields().some(CARD.number) || [...document.querySelectorAll("iframe[src]")].some(payFrame)) {
      cardsTold = true;
      post({ seek: "cardfields" });
    }
  }
  function fillCard(c) {
    const all = formFields();
    const find = (test) => all.find(test);
    set(find(CARD.number), c.number);
    set(find(CARD.name), c.name);
    const mm = String(c.month).padStart(2, "0"), yyyy = String(c.year), yy = yyyy.slice(-2);
    const month = find(CARD.month), year = find(CARD.year);
    if (month) set(month, month.tagName === "SELECT" && ![...month.options].some((o) => o.value === mm) ? String(c.month) : mm);
    if (year) set(year, year.tagName === "SELECT" ? ([...year.options].some((o) => o.value === yyyy) ? yyyy : yy) : (year.maxLength === 2 ? yy : yyyy));
    if (!month && !year) set(find((i) => CARD.exp(i) && !CARD.number(i)), `${mm}/${yy}`);
  }

  wv.addEventListener("message", (e) => {
    const d = e.data;
    if (!d) return;
    if (Array.isArray(d.seekPw)) { logins = d.seekPw; offer(); }
    else if (d.seekFill) fill(d.seekFill);
    else if (d.seekCard) fillCard(d.seekCard);
  });
  function check() {
    checkCards();
    if (!passFields().length) return;
    if (!asked) { asked = true; post({ seek: "pw" }); } else offer();
  }
  addEventListener("DOMContentLoaded", check);
  addEventListener("load", check);
  // Look again when the page adds fields or frames (or one gets the focus),
  // when the page is idle. Busy pages (YouTube) change all the time: checking
  // on every change made them slower, so other changes are ignored.
  let pending = false;
  function soon() {
    if (pending) return;
    pending = true;
    const run = () => { pending = false; check(); };
    if (window.requestIdleCallback) requestIdleCallback(run, { timeout: 1000 }); else setTimeout(run, 300);
  }
  const matters = (n) => n.nodeType === 1 && (/^(INPUT|IFRAME|FORM|SELECT)$/.test(n.tagName) || (n.firstElementChild !== null && n.querySelector("input, iframe, select") !== null));
  new MutationObserver((records) => {
    if (pending) return;
    if (records.some((r) => [...r.addedNodes].some(matters))) soon();
  }).observe(document, { childList: true, subtree: true });
  addEventListener("focusin", (e) => { if (e.target && e.target.tagName === "INPUT") soon(); }, true);
})();
