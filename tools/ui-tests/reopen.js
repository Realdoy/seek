// Seek starts: last session's tabs come back while the interface is still asking for its first state.
const { chromium, check, done } = require("./lib.js");
const path = require("path");
(async () => {
  const b = await chromium.launch();
  process.on("unhandledRejection", (e) => { console.error(String(e).slice(0, 400)); process.exit(1); });
  for (const file of ["index.html", "dock.html"]) {
    const page = await b.newPage({ viewport: { width: 1280, height: 800 } });
    await page.addInitScript({ path: path.join(__dirname, "stub.js") });
    await page.addInitScript(() => {
      __settings.holiday = "off";
      const now = __answers.snapshot, place = __answers.page_area;
      // The answers were made before the tabs were back, and arrive after the news that they are.
      __answers.snapshot = () => { __emit("tabs", now()); return { tabs: [], spaces: [], activeSpace: 0, active: null, blocked: 0, window: "main", windows: ["main"], groups: [] }; };
      __answers.page_area = () => { __emit("layout", [300, 8, 900, 700]); return place(); };
    });
    await page.goto("file://" + path.join(__dirname, "../../ui", file));
    await page.waitForTimeout(400);
    const html = await page.locator(file === "index.html" ? "#tabs" : "#dock").innerHTML();
    check(html.includes("First page") && html.includes("Second page"), `${file}: the tabs are there`);
    if (file === "index.html") check(await page.evaluate(() => document.querySelector("#stage").style.left) === "300px", "the page's place is the newest one");
    await page.close();
  }
  await b.close();
  done();
})();
