// Compare the same back wall and sofa pixels in the two fixture sheets.
// Use integer magnification without interpolation or further grading.
import { readFileSync, writeFileSync } from "node:fs";
import { chromium } from "playwright";

const files = process.argv.slice(2);
if (files.length !== 2) throw Error("Expected fast and showcase PNG paths");
const sources = files.map((file) => "data:image/png;base64," + readFileSync(file).toString("base64"));
const browser = await chromium.launch();
try {
  const page = await browser.newPage();
  const png = await page.evaluate(async (urls) => {
    const sheet = document.createElement("canvas");
    sheet.width = 960;
    sheet.height = 424;
    const ctx = sheet.getContext("2d");
    ctx.imageSmoothingEnabled = false;
    ctx.fillStyle = "#171c1b";
    ctx.fillRect(0, 0, sheet.width, sheet.height);
    ctx.fillStyle = "#fff5e2";
    ctx.font = "14px sans-serif";
    for (const [i, url] of urls.entries()) {
      const image = new Image();
      image.src = url;
      await image.decode();
      if (image.width !== 1152 || image.height !== 504) throw Error("Unexpected fixture dimensions");
      ctx.fillText(i ? "1024² · 256 samples" : "256² · 16 samples", i * 480 + 8, 17);
      for (let row = 0; row < 2; row++) {
        const x = row ? 60 : 142;
        ctx.drawImage(image, 768 + x, 24 + row * 240 + 40, 240, 100, i * 480, 24 + row * 200, 480, 200);
      }
    }
    return sheet.toDataURL();
  }, sources);
  writeFileSync("examples/out/crops.png", Buffer.from(png.split(",")[1], "base64"));
} finally {
  await browser.close();
}
