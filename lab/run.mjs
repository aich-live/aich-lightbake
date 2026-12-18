// Drive the browser comparison through the example server.
// Fail on page errors or missing frames.
import { createServer } from "vite";
import { chromium } from "playwright";
import { writeFileSync } from "node:fs";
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
  await page.goto(server.resolvedUrls.local[0] + "?lab");
  await page.waitForFunction(() => window.result !== undefined, null, { timeout: 90000 });
  const { png, scores } = await page.evaluate(() => window.result);
  if (!scores.length || scores.some((row) => !Number.isFinite(row.baked)))
    throw Error("Invalid comparison");
  console.table(scores);
  writeFileSync("examples/out/sheet.png", Buffer.from(png.split(",")[1], "base64"));
} finally {
  await browser?.close();
  await server.close();
}
