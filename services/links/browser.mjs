// The page is served entirely from the generated files. No web request can escape the fixture.
import { createRequire } from "node:module";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import assert from "node:assert/strict";
const { chromium, webkit } = createRequire(new URL("../../apps/web/package.json", import.meta.url))("playwright");
const origin = "https://join.example.org";
const code = "hf1-" + "a".repeat(32) + "-" + "b".repeat(32) + "-" + Buffer.from("https://mailbox.example.org").toString("hex");
for (const engine of [chromium, webkit]) {
  const browser = await engine.launch();
  try {
    const ctx = await browser.newContext({ serviceWorkers: "block" });
    const page = await ctx.newPage();
    const unexpected = [];
    await ctx.route("**/*", async route => {
      const url = new URL(route.request().url());
      if (url.origin !== origin || url.search || !["/join/", "/join/index.html", "/join/page.js", "/join/invite.mjs"].includes(url.pathname)) {
        unexpected.push(url.origin);
        return route.abort();
      }
      const name = url.pathname.endsWith("/") ? "join/index.html" : url.pathname.slice(1);
      await route.fulfill({body: await readFile(resolve(process.argv[2], name)),
        contentType: name.endsWith(".html") ? "text/html" : "text/javascript"});
    });
    await page.addInitScript(() => Object.defineProperty(navigator, "clipboard", {
      value: { writeText: async text => { window.copied = text; } },
    }));
    page.setDefaultTimeout(5000);
    await page.goto(origin + "/join/#" + code);
    await page.locator("#open").waitFor();
    assert.equal(await page.locator("#open").getAttribute("href"), "riveras://join?invite=" + code);
    await page.locator("#copy").click();
    assert.equal(await page.evaluate(() => window.copied), code);
    await page.evaluate(() => { location.hash = "#incomplete"; });
    await page.locator("#missing").waitFor();
    assert.equal(await page.locator("#open").getAttribute("href"), null);
    assert.deepEqual(unexpected, []);
    console.log(engine.name(), "PASS invitation handoff, copy, changed fragment and no unexpected requests");
  } finally { await browser.close(); }
}
