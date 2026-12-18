// Match mean linear luminance before a common display transform.
// Both inputs are bottom-up RGBA floats.
export function grade(raw: Float32Array, w: number, h: number) {
  let sum = 0;
  for (let i = 0; i < raw.length; i += 4)
    sum += 0.2126 * raw[i] + 0.7152 * raw[i + 1] + 0.0722 * raw[i + 2];
  if (!(sum > 0)) throw Error("Empty frame");
  const scale = (0.18 * w * h) / sum;
  const image = new ImageData(w, h);
  for (let i = 0; i < w * h; i++) {
    const dest = ((h - 1 - Math.floor(i / w)) * w + (i % w)) * 4;
    for (let c = 0; c < 3; c++) {
      const linear = Math.max(0, raw[i * 4 + c] * scale);
      const x = linear / (1 + linear);
      image.data[dest + c] = 255 * (x <= 0.0031308 ? 12.92 * x : 1.055 * x ** (1 / 2.4) - 0.055);
    }
    image.data[dest + 3] = 255;
  }
  return image;
}
export function psnr(a: Uint8ClampedArray, b: Uint8ClampedArray, mask?: Uint8Array) {
  let error = 0;
  let count = 0;
  for (let i = 0; i < a.length; i += 4) {
    if (mask && !mask[i / 4]) continue;
    for (let c = i; c < i + 3; c++) error += (a[c] - b[c]) ** 2;
    count++;
  }
  if (!count) throw Error("Empty comparison band");
  return 10 * Math.log10((255 ** 2 * count * 3) / error);
}
export async function compare(
  views: { width: number; height: number }[],
  plain: Float32Array[],
  masks: Uint8Array[],
  lit: Float32Array[],
) {
  const { width: w, height: h } = views[0];
  const sheet = document.createElement("canvas");
  sheet.width = w * 3;
  sheet.height = h * views.length + 24;
  const ctx = sheet.getContext("2d")!;
  ctx.fillStyle = "#171c1b";
  ctx.fillRect(0, 0, sheet.width, 24);
  ctx.fillStyle = "#fff5e2";
  ctx.font = "14px sans-serif";
  ["Cycles", "Dynamic", "Baked"].forEach((s, i) => ctx.fillText(s, i * w + 8, 17));
  const scores = [];
  for (let i = 0; i < views.length; i++) {
    const truth = new Float32Array(await (await fetch("./out/" + i + ".f32")).arrayBuffer());
    const [a, b, c] = [truth, plain[i], lit[i]].map((frame, j) => {
      const image = grade(frame, w, h);
      ctx.putImageData(image, j * w, i * h + 24);
      return image.data;
    });
    scores.push({
      view: i + 1,
      dynamic: psnr(a, b),
      baked: psnr(a, c),
      seam: psnr(a, c, masks[i]),
      edgePixels: masks[i].reduce((n, x) => n + x, 0),
      dynamicSSIM: ssim(a, b, w),
      bakedSSIM: ssim(a, c, w),
    });
  }
  return { png: sheet.toDataURL(), scores };
}

// Non-overlapping 8x8 display luma blocks with population moments.
export function ssim(a: Uint8ClampedArray, b: Uint8ClampedArray, width: number) {
  const luma = (p: Uint8ClampedArray, i: number) =>
    0.2126 * p[i] + 0.7152 * p[i + 1] + 0.0722 * p[i + 2];
  const height = a.length / (4 * width);
  const c1 = 2.55 ** 2;
  const c2 = 7.65 ** 2;
  let total = 0;
  let blocks = 0;
  for (let y = 0; y < height; y += 8) {
    for (let x = 0; x < width; x += 8) {
      let sx = 0, sy = 0, square = 0, product = 0, n = 0;
      for (let j = y; j < Math.min(y + 8, height); j++) {
        for (let k = x; k < Math.min(x + 8, width); k++) {
          const i = 4 * (j * width + k);
          const u = luma(a, i);
          const v = luma(b, i);
          sx += u;
          sy += v;
          square += u * u + v * v;
          product += u * v;
          n++;
        }
      }
      const means = (sx * sx + sy * sy) / (n * n);
      const cross = (2 * sx * sy) / (n * n);
      total += ((cross + c1) * (2 * product / n - cross + c2)) /
        ((means + c1) * (square / n - means + c2));
      blocks++;
    }
  }
  return total / blocks;
}
