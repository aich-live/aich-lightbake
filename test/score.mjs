// Exercise display-space scoring without a browser or renderer.
// Flat blocks and partial edge blocks must contribute to the result.
import test from "node:test";
import assert from "node:assert/strict";
import { ssim } from "../examples/score.ts";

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
