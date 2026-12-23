// Puts a card you picked in Seek into a payment box that a shop shows from a
// payment company (Stripe, Braintree, Adyen ...). Seek runs this in the shop
// page's frames only after you pick a card, and only when the shop page itself
// is https. Seek only sends it to frames whose real address is one of the known
// payment companies (webview2.rs); the check here is a second one. Card number, name and expiry
// often sit in separate frames; each one fills what it has.
(function (c, processors) {
  if (window.top === window || location.protocol !== "https:") return;
  const host = location.hostname;
  if (!processors.some((d) => host === d || host.endsWith("." + d))) return;
  const visible = (el) => el.offsetParent !== null && !el.disabled && !el.readOnly;
  const text = (i) => (i.name || "") + " " + (i.id || "") + " " + (i.placeholder || "") + " " + (i.getAttribute("aria-label") || "");
  const CARD = {
    number: (i) => /cc-number/.test(i.autocomplete) || /card.?num|cc.?num|cardnumber|numberinput|kartennummer|numero.?carte/i.test(text(i)),
    name: (i) => /cc-name/.test(i.autocomplete) || /card.?holder|name.?on.?card|cc.?name|karteninhaber/i.test(text(i)),
    month: (i) => /cc-exp-month/.test(i.autocomplete) || /exp\w*.?(month|mm)\b|cc.?month/i.test(text(i)),
    year: (i) => /cc-exp-year/.test(i.autocomplete) || /exp\w*.?(year|yy)\b|cc.?year/i.test(text(i)),
    exp: (i) => /^cc-exp$/.test(i.autocomplete) || /expir|exp.?date|mm.?\/.?yy|ablauf/i.test(text(i)),
  };
  function set(el, value) {
    if (!el || value == null) return;
    el.focus();
    const proto = Object.getOwnPropertyDescriptor(el.tagName === "SELECT" ? HTMLSelectElement.prototype : HTMLInputElement.prototype, "value");
    proto.set.call(el, String(value));
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
    el.blur();
  }
  const all = [...document.querySelectorAll("input, select")].filter((i) => visible(i) && i.type !== "hidden");
  const find = (test) => all.find(test);
  set(find(CARD.number), c.number);
  set(find(CARD.name), c.name);
  const mm = String(c.month).padStart(2, "0"), yyyy = String(c.year), yy = yyyy.slice(-2);
  const month = find(CARD.month), year = find(CARD.year);
  if (month) set(month, mm);
  if (year) set(year, year.maxLength === 2 ? yy : yyyy);
  if (!month && !year) set(find((i) => CARD.exp(i) && !CARD.number(i)), `${mm} / ${yy}`);
})
