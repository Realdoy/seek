// Seek's own helpers on a page with a strict Content-Security-Policy (no foreign
// <style>, Trusted Types): hiding things, dark pages, reading mode, the password list.
// SCRIPTS=<folder> tries another copy of the scripts.
const t = require("./lib.js");
const fs = require("fs");
const path = require("path");
const { check } = t;
const DIR = process.env.SCRIPTS || path.join(__dirname, "../../src-tauri/scripts");
const js = (n) => { try { return fs.readFileSync(path.join(DIR, n + ".js"), "utf8").trimEnd(); } catch { return "()=>{}"; } };
const HTML = fs.readFileSync(path.join(__dirname, "../test-pages/sites/strict.html"), "utf8");
const styled = (s) => `(()=>{const seekStyle=${js("style")};\n${s}})();`; // webview2.rs with_style
const doc = (map, dark) => styled(`(${js("doc")})(${JSON.stringify(map)}, ${dark}, [])`);
(async () => {
  const browser = await t.chromium.launch();
  async function open(html, ...scripts) {
    const p = await browser.newPage({ viewport: { width: 1000, height: 700 } });
    p.setDefaultTimeout(3000);
    p.errors = [];
    p.on("pageerror", (e) => p.errors.push(e.message));
    await p.addInitScript(() => {
      window.chrome = window.chrome || {}; window.__sent = []; window.__roots = [];
      chrome.webview = { postMessage: (s) => __sent.push(JSON.parse(s)), addEventListener(_, f) { window.__toPage = f; } };
      const attach = Element.prototype.attachShadow;
      Element.prototype.attachShadow = function (o) { const r = attach.call(this, o); __roots.push(r); return r; };
    });
    for (const s of scripts) await p.addInitScript(s);
    await p.route("**/*", (r) => r.fulfill({ contentType: "text/html", body: html }));
    await p.goto("https://strict.example/");
    return p;
  }
  // As WebView2's ExecuteScript does: the text itself, in the page.
  const run = async (p, s) => { try { return await p.evaluate(s); } catch (e) { p.errors.push(e.message.split("\n")[0]); } };
  const look = (p, sel, prop) => p.evaluate(([s, k]) => { const e = document.querySelector(s); return e && getComputedStyle(e)[k]; }, [sel, prop]);

  for (const [kind, html] of [["strict site", HTML], ["plain site", HTML.replace(/<meta http-equiv.*\n/, "")]]) {
    console.log("== " + kind);
    const hide = { "strict.example": "#menu{display:none!important}" };
    let p = await open(html, doc(hide, true));
    check((await look(p, "#menu", "display")) === "none", kind + ": hidden element stays hidden");
    check(/invert/.test(await look(p, "html", "filter")), kind + ": dark page");
    await run(p, doc({}, false));
    check((await look(p, "#menu", "display")) !== "none" && (await look(p, "html", "filter")) === "none", kind + ": and off again");
    await run(p, styled(`seekStyle('seek-shield', ".promo-box{display:none!important}")`));
    check((await look(p, ".promo-box", "display")) === "none", kind + ": the ad blocker's hiding");
    check(!p.errors.length, kind + ": no errors: " + p.errors[0]);
    await p.close();

    p = await open(html);
    await run(p, styled(`(${js("picker")})(7)`));
    const bar = () => p.evaluate(() => { const r = __roots[0]; return r && r.querySelector(".msg") && r.querySelector(".msg").textContent; });
    check(/Click what to hide on strict\.example/.test(await bar()), kind + ": picker's bar: " + (await bar()));
    check(await p.evaluate(() => { const b = __roots[0] && __roots[0].querySelector(".bar"); return !!b && getComputedStyle(b).position === "fixed" && getComputedStyle(b).borderRadius === "999px"; }), kind + ": it looks right");
    const b = await p.locator(".promo-box").boundingBox();
    await p.mouse.click(b.x + 20, b.y + 5, { delay: 20 });
    check((await look(p, ".promo-box", "display")) === "none", kind + ": a click hides it");
    check(/1 hidden/.test(await bar()), kind + ": and is counted: " + (await bar()));
    await p.keyboard.press("Control+z");
    check((await look(p, ".promo-box", "display")) !== "none", kind + ": Ctrl+Z brings it back");
    check(String(await p.evaluate(() => __sent.map((m) => m.seek))) === "hide,unhide", kind + ": Seek is told");
    check(!p.errors.length, kind + ": no errors: " + p.errors[0]);
    await p.close();

    p = await open(html);
    const said = await run(p, `${js("Readability")}\n;(${js("reader")})(true);`);
    check(said === "ok", kind + ": reading mode: " + said);
    check((await look(p, "body", "maxWidth")) === "680px" && (await look(p, "html", "backgroundColor")) === "rgb(27, 27, 29)", kind + ": its look");
    check(await p.evaluate(() => /harbour was quiet/.test(document.body.textContent) && !document.querySelector("#login, #menu")), kind + ": the article alone");
    check(!p.errors.length, kind + ": no errors: " + p.errors[0]);
    await p.close();

    p = await open(html, js("fill"));
    await p.evaluate(() => window.__toPage({ data: { seekPw: [{ user: "anna", pass: "a1" }, { user: "ben", pass: "b2" }] } }));
    await p.focus("#p");
    const names = await p.evaluate(() => { const r = __roots[__roots.length - 1]; return r ? [...r.querySelectorAll("button")].map((b) => b.textContent).join() : ""; });
    check(names === "anna,ben", kind + ": the list of logins: " + names);
    const spot = await p.evaluate(() => { const r = __roots[__roots.length - 1], b = r && r.querySelectorAll("button")[1]; if (!b) return null; const q = b.getBoundingClientRect(); return [q.x + 20, q.y + 5, getComputedStyle(b).display]; });
    check(spot && spot[2] === "block", kind + ": styled");
    if (spot) await p.mouse.click(spot[0], spot[1]);
    check((await p.inputValue("#p")) === "b2" && (await p.inputValue("[name=email]")) === "ben", kind + ": picking one fills it");
    check(!p.errors.length, kind + ": no errors: " + p.errors[0]);
    await p.close();
  }
  await browser.close();
  t.done();
})();
