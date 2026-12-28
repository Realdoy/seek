// "Pin to Windows taskbar": where it is offered, the site or only the page, and
// the icons handed to Windows, from every kind of picture a site can have.
const t = require("./lib.js");
const { check, calls, clear, settle } = t;
(async () => {
  const browser = await t.chromium.launch();
  const { page, errors } = await t.start(browser);
  page.setDefaultTimeout(3000);
  await page.evaluate(() => {
    window.__look = { name: "Example", icon: [], src: "" };
    __answers.taskbar_look = () => window.__look;
    __answers.taskbar_pin = () => "pinned";
  });
  const tab = (more) => page.evaluate((m) => ({ ...Seek.activeTab(), start: false, private: false, url: "https://www.example.com/", ...m }), more || {});
  // The PNGs of the last pin: their real sizes, and the colour in the middle.
  const icons = async () => {
    const list = (await calls(page, "taskbar_pin")).at(-1).icons;
    return page.evaluate((l) => Promise.all(l.map(async (b) => {
      const i = new Image(); i.src = "data:image/png;base64," + b; await i.decode();
      const c = document.createElement("canvas"); c.width = i.width; c.height = i.height;
      const g = c.getContext("2d"); g.drawImage(i, 0, 0);
      return { w: i.width, h: i.height, mid: [...g.getImageData(i.width >> 1, i.height >> 1, 1, 1).data].join(), corner: g.getImageData(0, 0, 1, 1).data[3] };
    })), list);
  };
  const pin = async (look, more) => {
    await page.evaluate((l) => { window.__look = l; }, look); await clear(page);
    await page.evaluate((tb) => Seek.pinTaskbar(tb, 200, 200), await tab(more));
    await page.waitForTimeout(400);
  };

  console.log("== where it is");
  const offered = async (m) => page.evaluate((tb) => Seek.canTaskbar(tb), await tab(m));
  check(await offered(), "a website");
  check(!(await offered({ private: true })), "not a private tab");
  check(!(await offered({ url: "file:///c:/x.html" })) && !(await offered({ start: true })), "not a file or the new tab");
  await page.evaluate(() => Seek.pageMenu(200, 200)); await settle(page);
  check(await page.getByText("Pin to Windows taskbar").isVisible(), "in the page menu");
  await page.screenshot({ path: (process.env.SHOTS || t.S) + "/taskbar-menu.png" });
  await page.keyboard.press("Escape"); await settle(page);

  console.log("== the front page: one click");
  await pin({ name: "Example", icon: [], src: "" });
  let c = (await calls(page, "taskbar_pin"))[0];
  check(c && c.whole === true && c.name === "Example", "the site under its own name");
  let all = await icons();
  check(all.map((i) => i.w).join() === "16,24,32,48,64,128,256" && all.every((i) => i.w === i.h && i.corner < 128), "no icon: the letter, in every size");
  await pin({ name: "", icon: [], src: "" });
  check((await calls(page, "taskbar_pin"))[0].name === "example.com", "no name: its address");

  console.log("== further in: the site or the page");
  await pin({ name: "Example", icon: [], src: "" }, { url: "https://www.example.com/a?b=1", title: "Page A" });
  check((await calls(page, "taskbar_pin")).length === 0, "asks first");
  await page.screenshot({ path: (process.env.SHOTS || t.S) + "/taskbar-choice.png" });
  await page.getByText("Only this page").click(); await page.waitForTimeout(400);
  c = (await calls(page, "taskbar_pin"))[0];
  check(c && c.whole === false && c.name === "Page A", "only the page, under its title: " + JSON.stringify(c && [c.whole, c.name]));

  console.log("== pictures");
  const bytes = (s) => [...Buffer.from(s)];
  await pin({ name: "E", src: "", icon: bytes('<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10" fill="#f00"/></svg>') });
  all = await icons();
  check(all.length === 7 && all.every((i) => i.mid === "255,0,0,255"), "SVG without a size: " + JSON.stringify(all.map((i) => i.mid)));
  const png = await page.evaluate(() => { const c = document.createElement("canvas"); c.width = 180; c.height = 90; const g = c.getContext("2d"); g.fillStyle = "#0f0"; g.fillRect(0, 0, 180, 90); return c.toDataURL().split(",")[1]; });
  await pin({ name: "E", src: "", icon: [...Buffer.from(png, "base64")] });
  all = await icons();
  check(all.at(-1).w === 128 && all.every((i) => i.mid === "0,255,0,255" && i.corner === 0), "PNG, not square: whole, in the middle, not blown up");
  await pin({ name: "E", src: "data:image/png;base64," + png, icon: [] });
  check((await icons()).at(-1).mid === "0,255,0,255", "written out in the page");
  await pin({ name: "E", src: "", icon: bytes("GIF89a broken") });
  check((await icons()).length === 7, "a broken picture: the letter");

  console.log("== what you hear");
  for (const [said, heard] of [["pinned", "E is in your taskbar now"], ["already", "E is in your taskbar already"], ["declined", null]]) {
    await page.evaluate((s) => { __answers.taskbar_pin = () => s; document.querySelectorAll("#toast, .toast").forEach((n) => (n.textContent = "")); }, said);
    await pin({ name: "E", icon: [], src: "" });
    const text = await page.evaluate(() => [...document.querySelectorAll("#toast, .toast")].map((n) => n.textContent).join("|"));
    check(heard ? text.includes(heard) : !text, `${said}: "${text}"`);
  }
  check(errors.length === 0, errors.join("\n"));
  await browser.close();
  t.done();
})();
