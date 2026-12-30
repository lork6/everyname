// A próbaoldal ellenőrzése valódi böngészőben. Használat: node demo/test/site.mjs [képernyőképek mappája]
// A böngészőt a CHROME változó adja meg; enélkül a telepített Google Chrome-ot használja.
import assert from "node:assert/strict";
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize } from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright-core";

const root = fileURLToPath(new URL("../../_site/", import.meta.url));
const shots = process.argv[2];
const types = { ".html": "text/html", ".js": "text/javascript", ".mjs": "text/javascript", ".css": "text/css", ".json": "application/json", ".wasm": "application/wasm" };
// Almappából szolgálunk ki, ahogy a GitHub Pages is teszi.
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
  page.on("dialog", (d) => { problems.push(`felugró ablak: ${d.message()}`); d.dismiss(); });
  await page.goto(`http://127.0.0.1:${server.address().port}/everyname/`);
  await page.locator("#app").waitFor();
  const result = page.locator("#result");
  const search = async (q) => { await page.fill("#query", q); return page.locator("#list bdi").allTextContents(); };

  // egymezős űrlap: a név változatlan, és ékezet, aposztróf nélkül is megtalálható
  await page.fill("#full", "Zoë D’Arcy");
  assert.equal(await result.locator(".name").textContent(), "Zoë D’Arcy");
  if (shots) await page.screenshot({ path: join(shots, "egymezos.png") });
  await page.click("#form button[type=submit]");
  assert.deepEqual(await search("darcy zoe"), ["Zoë D’Arcy"]);

  // több mező: az összeállított név átírható, és az átírt alak marad meg
  await page.check("[value=multi]");
  await page.selectOption("#format", "surname_given");
  await page.fill("#part-surname", "Kovács");
  await page.fill("#part-given", "Anna");
  assert.equal(await page.inputValue("#full"), "Kovács Anna");
  if (shots) await page.screenshot({ path: join(shots, "tobbmezos.png") });
  await page.fill("#full", "Anna Kovács");
  assert.equal(await result.locator(".name").textContent(), "Anna Kovács");
  await page.selectOption("#format", "given_surname");
  await page.selectOption("#format", "surname_given");
  await page.fill("#part-surname", "王");
  await page.fill("#part-given", "小明");
  assert.equal(await page.inputValue("#full"), "王小明");
  await page.selectOption("#format", "single");
  await page.fill("#part-one", "徳仁");
  assert.equal(await result.locator(".name").textContent(), "徳仁");

  // támadó szöveg szövegként jelenik meg, hibás név érthető üzenetet kap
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

  // mobilon nincs vízszintes görgetés
  await page.setViewportSize({ width: 360, height: 740 });
  await page.fill("#full", "a".repeat(1000));
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), "vízszintes görgetés 360 képpontnál");
  await page.fill("#full", "Björk Guðmundsdóttir");
  if (shots) await page.screenshot({ path: join(shots, "mobil.png"), fullPage: true });

  assert.deepEqual(problems, []);
  console.log("Próbaoldal: rendben");
} finally {
  await browser.close();
  server.close();
}
