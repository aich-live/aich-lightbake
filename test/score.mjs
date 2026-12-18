// Exercise display-space scoring without a browser or renderer.
// Flat blocks and partial edge blocks must contribute to the result.
import test from "node:test";
import assert from "node:assert/strict";
import { edgeBand } from "../examples/edges.ts";
import { psnr, ssim } from "../examples/score.ts";

test("SSIM measures luminance and includes partial blocks", () => {
  const a = new Uint8ClampedArray(9 * 8 * 4);
  const b = a.slice();
  assert.equal(ssim(a, b, 9), 1);
  for (let i = 32; i < b.length; i += 36) b.fill(255, i, i + 3);
  assert.ok(Math.abs(ssim(a, b, 9) - (1 + 1 / 10001) / 2) < 1e-8);
});

test("SSIM detects inverted contrast with equal means", () => {
  const a = Uint8ClampedArray.of(0, 0, 0, 255, 255, 255, 255, 255);
  const b = Uint8ClampedArray.of(255, 255, 255, 255, 0, 0, 0, 255);
  assert.ok(ssim(a, b, 2) < -0.99);
  assert.equal(ssim(a, b, 2), ssim(b, a, 2));
});

test("edge scores flip the normal pass and ignore distant errors", () => {
  const normals = new Float32Array(6 * 4);
  normals[0] = 1;
  const mask = edgeBand(normals, 1, 6);
  assert.deepEqual([...mask], [0, 0, 0, 1, 1, 1]);
  const a = new Uint8ClampedArray(24);
  const b = a.slice();
  b.fill(255, 0, 4);
  b[20] = 255;
  assert.equal(psnr(a, b, mask), 10 * Math.log10(9));
  assert.throws(() => psnr(a, b, mask.fill(0)), /Empty/);
});
