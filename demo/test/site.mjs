// Checks the demo page in a real browser. Usage: node demo/test/site.mjs [screenshot directory]
// CHROME sets the browser to use; without it, the installed Google Chrome is used.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const root = fileURLToPath(new URL("../../_site/", import.meta.url));
const shots = process.argv[2];
const types = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".css": "text/css", ".json": "application/json", ".wasm": "application/wasm" };
// Served from a subdirectory, as on GitHub Pages.
const server = createServer(async (req, res) => {
  const path = decodeURIComponent(new URL(req.url, "http://x").pathname).replace(/^\/everyname\//, "/").replace(/\/$/, "/index.html");
  try {
    const body = await readFile(join(root, normalize(path)));
    res.writeHead(200, { "content-type": types[extname(path)] ?? "application/octet-stream" }).end(body);
  } catch {
    res.writeHead(404).end();
  }
});
await new Promise((ok) => server.listen(0, "127.0.0.1", ok));

const browser = await chromium.launch(process.env.CHROME ? { executablePath: process.env.CHROME } : { channel: "chrome" });
try {
  const page = await browser.newPage({ viewport: { width: 1000, height: 1100 }, deviceScaleFactor: 2 });
  const problems = [];
  page.on("console", (m) => m.type() === "error" && problems.push(m.text()));
  page.on("pageerror", (e) => problems.push(String(e)));
  page.on("dialog", (d) => { problems.push(`dialog: ${d.message()}`); d.dismiss(); });
  await page.goto(`http://127.0.0.1:${server.address().port}/everyname/`);
  await page.locator("#app").waitFor();
  const result = page.locator("#result");
  const search = async (q) => { await page.fill("#query", q); return page.locator("#list bdi").allTextContents(); };

  // single field: the name is unchanged and is found without accents or apostrophes
  await page.fill("#full", "Zoë D’Arcy");
  assert.equal(await result.locator(".name").textContent(), "Zoë D’Arcy");
  // the format can be chosen on the single-field form too, without touching the name
  assert.ok(await page.locator("#format").isVisible());
  assert.match(await result.textContent(), /ElrendezésNincs megadva/);
  await page.selectOption("#format", "given_surname");
  assert.equal(await page.inputValue("#full"), "Zoë D’Arcy");
  assert.match(await result.textContent(), /ElrendezésUtónév, vezetéknévEltárolva: az utónév áll elöl/);
  assert.match(await result.textContent(), /first_name: \(üres\)/); // no guessing where the name splits
  if (shots) await page.screenshot({ path: join(shots, "single-field.png") });
  await page.click("#form button[type=submit]");
  assert.deepEqual(await search("darcy zoe"), ["Zoë D’Arcy"]);
  assert.match(await page.locator("#list small").textContent(), /utónév, vezetéknév/);

  // several fields: the composed name can be edited, and the edited form is kept
  await page.check("[value=multi]");
  await page.selectOption("#format", "surname_given");
  await page.fill("#part-surname", "Kovács");
  await page.fill("#part-given", "Anna");
  assert.equal(await page.inputValue("#full"), "Kovács Anna");
  if (shots) await page.screenshot({ path: join(shots, "multi-field.png") });
  await page.fill("#full", "Anna Kovács");
  assert.equal(await result.locator(".name").textContent(), "Anna Kovács");
  await page.selectOption("#format", "given_surname"); // the parts stay, the order follows the format
  assert.equal(await page.inputValue("#part-surname"), "Kovács");
  assert.equal(await page.inputValue("#full"), "Anna Kovács");
  await page.selectOption("#format", "surname_given");
  await page.fill("#part-surname", "王");
  await page.fill("#part-given", "小明");
  assert.equal(await page.inputValue("#full"), "王小明");
  await page.selectOption("#format", "single");
  await page.fill("#part-one", "徳仁");
  assert.equal(await result.locator(".name").textContent(), "徳仁");

  // an example keeps the chosen form and sets the format
  await page.locator("#examples button", { hasText: "Björk" }).click();
  assert.equal(await page.inputValue("#format"), "given_patronymic");
  assert.equal(await page.inputValue("#part-patronymic"), "Guðmundsdóttir");
  assert.equal(await page.inputValue("#full"), "Björk Guðmundsdóttir");

  // hostile text is shown as text, an invalid name gets a clear message
  await page.check("[value=single]");
  await page.fill("#full", "<img src=x onerror=alert(1)>");
  assert.equal(await result.locator(".name").textContent(), "<img src=x onerror=alert(1)>");
  assert.equal(await page.locator("img").count(), 0);
  await page.fill("#full", "...");
  assert.match(await result.textContent(), /legalább egy betűt/);

  assert.deepEqual(await search("mueller"), ["Jürgen Müller"]);

  await page.click("#run-tests");
  await page.locator("#tests .ok, #tests .error").first().waitFor();
  assert.equal(await page.locator("#tests .error").count(), 0, await page.locator("#tests").textContent());
  console.log(await page.locator("#tests p").textContent());

  // no horizontal scrolling on mobile
  await page.setViewportSize({ width: 360, height: 740 });
  await page.fill("#full", "a".repeat(1000));
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "horizontal scrolling at 360 pixels");
  await page.fill("#full", "Björk Guðmundsdóttir");
  const box = await page.locator("#format").boundingBox();
  assert.ok(box && box.y + box.height < 740, "the format list must be on the first screen of a phone");
  if (shots) await page.screenshot({ path: join(shots, "mobile.png"), fullPage: true });

  assert.deepEqual(problems, []);
  console.log("Demo page: OK");
} finally {
  await browser.close();
  server.close();
}
