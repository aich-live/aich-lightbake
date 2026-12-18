// Drive the browser comparison through the example server.
// Fail on page errors or missing frames.
import { createServer } from "vite";
import { chromium } from "playwright";
import { readFileSync, writeFileSync, statSync } from "node:fs";
const server = await createServer({
  root: "examples",
  server: { port: 0, fs: { allow: [process.cwd()] } },
});
await server.listen();
let browser;
try {
  browser = await chromium.launch({ args: ["--enable-unsafe-swiftshader"] });
  const page = await browser.newPage();
  page.on("console", (msg) => console.log(msg.text()));
  page.on("pageerror", (err) => console.error(err));
  const single = process.argv.includes("--single");
  await page.goto(server.resolvedUrls.local[0] + (single ? "?lab-single" : "?lab"));
  await page.waitForFunction(() => window.result !== undefined, null, { timeout: 90000 });
  const { png, scores } = await page.evaluate(() => window.result);
  if (!scores.length || scores.some((row) => !Object.values(row).every(Number.isFinite)))
    throw Error("Invalid comparison");
  console.table(scores);
  const read = (name) => JSON.parse(readFileSync("examples/out/" + name, "utf8"));
  const manifest = read("manifest.json");
  const bytes = statSync("examples/out/manifest.json").size + manifest.scene.bytes +
    manifest.groups.reduce((n, group) => n + group.bytes, 0);
  const report = { ...read("bake.json"), coverage: single ? 1 : 5, bytes, scores };
  writeFileSync("examples/out/results.json", JSON.stringify(report, null, 2));
  console.log(JSON.stringify(report));
  writeFileSync("examples/out/sheet.png", Buffer.from(png.split(",")[1], "base64"));
} finally {
  await browser?.close();
  await server.close();
}
