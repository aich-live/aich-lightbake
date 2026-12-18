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
export function psnr(a: Uint8ClampedArray, b: Uint8ClampedArray) {
  let error = 0;
  for (let i = 0; i < a.length; i++) if (i % 4 !== 3) error += (a[i] - b[i]) ** 2;
  return 10 * Math.log10((255 ** 2 * a.length * 0.75) / error);
}
export async function compare(
  views: { width: number; height: number }[],
  plain: Float32Array[],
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
    scores.push({ view: i + 1, dynamic: psnr(a, b), baked: psnr(a, c) });
  }
  return { png: sheet.toDataURL(), scores };
}
