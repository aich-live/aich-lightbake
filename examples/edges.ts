// Find visible folds and silhouettes in a bottom-up view-space normal pass.
// Return a top-down mask matching the graded frames.
export function edgeBand(normals: Float32Array, width: number, height: number) {
  const mask = new Uint8Array(width * height);
  function mark(i: number, j: number) {
    let delta = 0;
    for (let c = 0; c < 3; c++) delta += (normals[i * 4 + c] - normals[j * 4 + c]) ** 2;
    if (delta < 0.04) return;
    for (const p of [i, j]) {
      const x = p % width;
      const y = height - 1 - Math.floor(p / width);
      for (let r = Math.max(y - 1, 0); r <= Math.min(y + 1, height - 1); r++)
        mask.fill(1, r * width + Math.max(0, x - 1), r * width + Math.min(width, x + 2));
    }
  }
  for (let i = 0; i < mask.length; i++) {
    if (i % width > 0) mark(i, i - 1);
    if (i >= width) mark(i, i - width);
  }
  return mask;
}
