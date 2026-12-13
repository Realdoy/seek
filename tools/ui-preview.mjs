// node tools/ui-preview.mjs <out-dir> [ui-dir]
// Screenshots of Seek's interface without Windows: loads ui/index.html in
// Chromium with a stand-in for Tauri (made-up tabs, a picture of a page where
// the real page would be, a wallpaper standing in for Windows' Acrylic).
// For looking at styles only; the real thing is still the PC.
import { createRequire } from "node:module";
const { chromium } = createRequire(import.meta.url)("playwright");
import { mkdirSync } from "node:fs";
import { resolve, join } from "node:path";
import { pathToFileURL } from "node:url";

const out = resolve(process.argv[2] || "shots");
const ui = resolve(process.argv[3] || "ui");
mkdirSync(out, { recursive: true });
const W = 1280, H = 800;

const browser = await chromium.launch();

// A made-up page, pictured once, shown where the page webview would be.
async function pagePicture() {
  const p = await browser.newPage({ viewport: { width: 1012, height: 784 } });
  await p.setContent(`<body style="margin:0;font:16px/1.55 Georgia,serif;color:#222;background:#fff">
  <div style="height:56px;background:#0f3d3e;color:#fff;display:flex;align-items:center;padding:0 28px;font:600 18px system-ui">The Daily Field <span style="margin-left:auto;font-weight:400;font-size:14px;opacity:.8">World · Tech · Science · Culture</span></div>
  <div style="display:flex;gap:28px;padding:28px">
   <div style="flex:2"><div style="height:300px;border-radius:6px;background:linear-gradient(135deg,#f6a54b,#e4572e 40%,#2b4c7e)"></div>
   <h1 style="font-size:34px;line-height:1.15;margin:18px 0 10px">Glaciers in the Alps are retreating faster than any model predicted</h1>
   <p style="color:#555">New measurements from twelve stations show the ice is thinning by almost two metres a year, and researchers say the next decade will decide what is left.</p>
   <p>Researchers from three universities spent the summer on the ice, drilling and measuring. What they found surprised even the most pessimistic among them.</p></div>
   <div style="flex:1;display:flex;flex-direction:column;gap:14px">${[["#7bb662","Markets close higher"],["#4f86c6","A new kind of battery"],["#c64f8a","Festival season opens"],["#e2b33c","The quiet return of trains"]].map(([c,t])=>`<div style="display:flex;gap:12px"><div style="width:84px;height:62px;border-radius:4px;background:${c}"></div><b style="font:600 15px system-ui">${t}</b></div>`).join("")}</div>
  </div></body>`);
  const b64 = (await p.screenshot({ type: "jpeg", quality: 70 })).toString("base64");
  await p.close();
  return "data:image/jpeg;base64," + b64;
}
const pic = await pagePicture();

const tabs = [
  [1, "Mail", "https://mail.example.com", true], [2, "Calendar", "https://calendar.example.com", true],
  [3, "Music", "https://music.example.com", true], [4, "Docs", "https://docs.example.com", true],
  [5, "Glaciers in the Alps are retreating faster", "https://dailyfield.example.com/alps", false],
  [6, "Seek on GitHub", "https://github.com/realdoy/seek", false],
  [7, "Weekend train times", "https://trains.example.lu", false],
  [8, "Recipe: lemon risotto", "https://cooking.example.com/risotto", false],
  [9, "Windows 11 design principles", "https://learn.example.com/design", false],
].map(([id, title, url, pinned]) => ({ id, space: 1, url, title, favicon: "", pinned, private: false, state: id === 7 ? "asleep" : "awake",
  loading: false, audible: false, muted: false, reader: false, keepAwake: false, bookmarked: id === 5, media: "none", group: null, zoom: 1, crashed: false, lang: "" }));

async function shot(name, { dark = false, glass = true, style = "acrylic", newTab = false, action = null } = {}) {
  const ctx = await browser.newContext({ viewport: { width: W, height: H }, deviceScaleFactor: 2, colorScheme: dark ? "dark" : "light" });
  const page = await ctx.newPage();
  const state = { tabs: newTab ? tabs.filter((t) => t.pinned) : tabs, spaces: [{ id: 1, name: "Personal", color: "#5b6cff", icon: "" }, { id: 2, name: "Work", color: "#e5484d", icon: "" }],
    activeSpace: 1, active: newTab ? null : 5, blocked: 0, window: "main", windows: ["main"], groups: [] };
  const settings = { theme: dark ? "dark" : "light", glass, glassStyle: style, layout: "column", pageInset: true, showCloseButtons: true, newTabLook: "plain", tabPreviews: true, onboardingDone: 9 };
  await page.addInitScript(({ state, settings, pic, glass, dark, style }) => {
    const area = [260, 8, 1012, 784];
    let covered = false;
    const answers = { get_settings: settings, snapshot: state, page_area: area, tab_preview: pic, suggest: [], power_saving: false };
    window.__TAURI__ = {
      core: { invoke: async (cmd, args) => {
        if (cmd === "cover") { covered = args.on; const f = document.getElementById("fake-page"); if (f) f.style.display = covered ? "none" : "block"; }
        return answers[cmd] ?? null;
      } },
      webview: { getCurrentWebview: () => ({ listen: async () => () => {} }) },
      window: { getCurrentWindow: () => new Proxy({}, { get: () => async () => {} }) },
      event: { listen: async () => () => {} },
    };
    addEventListener("DOMContentLoaded", () => {
      // What Windows draws behind a see-through window: a wallpaper, frosted.
      const wall = document.createElement("style");
      wall.textContent = glass ? `html { background:
        ${dark ? "linear-gradient(rgba(32,32,36,.62), rgba(32,32,36,.62))" : "linear-gradient(rgba(243,243,246,.5), rgba(243,243,246,.5))"},
        radial-gradient(60% 70% at 10% 20%, #3f6fd8, transparent 70%), radial-gradient(50% 60% at 30% 90%, #8b4fd8, transparent 70%),
        radial-gradient(60% 60% at 90% 10%, #2fb6c9, transparent 70%), linear-gradient(160deg, #1d3c8f, #6a2fa0); }`
        : "";
      document.head.append(wall);
      if (state.active) {
        const f = document.createElement("img");
        f.id = "fake-page"; f.src = pic;
        Object.assign(f.style, { position: "fixed", left: area[0] + "px", top: area[1] + "px", width: area[2] + "px", height: area[3] + "px", borderRadius: "10px", zIndex: 10 });
        document.body.append(f);
      }
    });
  }, { state, settings, pic, glass, dark, style });
  await page.goto(pathToFileURL(join(ui, "index.html")).href);
  await page.waitForTimeout(400);
  if (action === "palette") { await page.evaluate(() => Seek.openPalette("tabs")); await page.waitForTimeout(200); await page.keyboard.type("e"); await page.waitForTimeout(400); }
  if (action === "menu") {
    const row = page.locator('#tabs [data-id="6"]');
    await row.click({ button: "right" });
    await page.waitForTimeout(400);
  }
  if (action === "hover") { await page.locator('#tabs [data-id="8"]').hover(); await page.waitForTimeout(250); }
  await page.screenshot({ path: join(out, name + ".png") });
  await ctx.close();
}

const only = process.env.ONLY;
const all = {
  "1-column-light": { action: "hover" },
  "2-column-dark": { dark: true, action: "hover" },
  "3-command-bar": { action: "palette" },
  "4-tab-menu": { action: "menu" },
  "5-new-tab": { newTab: true },
  "6-command-bar-dark": { dark: true, action: "palette" },
};
for (const [n, o] of Object.entries(all)) if (!only || n.includes(only)) await shot(n, o);
await browser.close();
console.log("saved to " + out);
