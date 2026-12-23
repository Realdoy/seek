// Which holiday it is: Christmas from 1 to 26 December, then New Year up to
// 3 January. Settings can pin one or turn it off. look.js puts it on <html>
// (also in the Island dock), holiday.css and festive.js dress Seek up. Nothing
// here is written to your settings, so your own look is back by itself after.
(function () {
  const KINDS = ["christmas", "newyear"];
  // Red and gold that stay readable on Seek's light and dark surfaces.
  const ACCENT = { christmas: { light: "#c8323c", dark: "#e5525a" }, newyear: { light: "#8f650a", dark: "#e3b341" } };

  function season(d = new Date()) {
    const month = d.getMonth(), day = d.getDate();
    if (month === 11) return day <= 26 ? "christmas" : "newyear";
    return month === 0 && day <= 3 ? "newyear" : "";
  }
  const of = (s) => (KINDS.includes(s.holiday) ? s.holiday : s.holiday === "off" ? "" : season());
  // The holiday's own colours: not over a skin's, and not when turned off.
  const accent = (s, dark) => {
    const kind = of(s);
    return kind && s.holidayColors !== false && !s.skin ? ACCENT[kind][dark ? "dark" : "light"] : "";
  };

  // The line under the clock.
  function greeting(kind, d = new Date()) {
    const month = d.getMonth(), day = d.getDate(), days = (n) => `${n} day${n === 1 ? "" : "s"}`;
    if (kind === "christmas") {
      if (month !== 11 || day > 24) return "Merry Christmas";
      return day === 24 ? "It's Christmas Eve" : `${days(25 - day)} until Christmas`;
    }
    if (month !== 11) return month === 0 ? `Happy New Year ${d.getFullYear()}` : "Happy New Year";
    const next = d.getFullYear() + 1;
    if (day < 31) return `${days(32 - day)} until ${next}`;
    const left = Math.ceil((new Date(next, 0, 1) - d) / 1000), two = (n) => String(n).padStart(2, "0");
    const h = Math.floor(left / 3600), m = Math.floor(left / 60) % 60;
    return h ? `${h} h ${two(m)} min until ${next}` : `${m}:${two(left % 60)} until ${next}`;
  }

  window.SeekHoliday = { KINDS, season, of, accent, greeting };
})();
