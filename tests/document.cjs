// Optional offline presentation test. Requires Playwright and system Chromium.
const { chromium } = require("playwright");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");

(async () => {
  const browser = await chromium.launch({
    executablePath: process.env.CHROMIUM || "/usr/bin/chromium", headless: true,
  });
  try {
    for (const width of [390, 1280]) {
      const page = await browser.newPage({viewport: {width, height: 900}, offline: true});
      const errors = [];
      page.on("pageerror", err => errors.push(String(err)));
      const filename = path.join(__dirname, "..", "PortC_Software_Design_Document.html");
      await page.setContent(fs.readFileSync(filename, "utf8"));
      const stats = await page.evaluate(() => {
        const count = s => document.querySelectorAll(s).length;
        const links = [...document.querySelectorAll("nav a")];
        const before = document.documentElement.dataset.night;
        document.querySelector("#theme").click();
        document.querySelector("#expand").click();
        const search = document.querySelector("#search");
        search.value = "allocation";
        search.dispatchEvent(new Event("input"));
        return {width: document.documentElement.scrollWidth,
                figures: count("figure svg"), tables: count("table"),
                highlighted: count("pre code.sourceCode span"),
                anchors: links.every(a => document.getElementById(a.hash.slice(1))),
                links: links.length, filtered: links.filter(a => a.hidden).length,
                switched: before !== document.documentElement.dataset.night,
                expanded: count("details[open]")};
      });
      console.log(stats);
      assert.deepEqual(errors, []);
      assert.equal(stats.figures, 5);
      assert(stats.width <= width && stats.tables >= 6 && stats.highlighted > 10);
      assert(stats.switched && stats.anchors && stats.expanded >= 3);
      assert(stats.links > 12 && stats.filtered > 0 && stats.filtered < stats.links);
      await page.close();
    }
  } finally {
    await browser.close();
  }
})().catch(err => { console.error(err); process.exitCode = 1; });
