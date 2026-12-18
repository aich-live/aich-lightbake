// Exercise bundle semantics, transport weights and atlas preservation.
// No renderer, browser or Blender installation is needed.
import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { Document, NodeIO } from "@gltf-transform/core";
import { z } from "zod";
import { prepare } from "../cli/scene.mjs";
import { manifest, weights, verified } from "../src/index.ts";
import { psnr } from "../examples/score.ts";

const info = { sha256: "a".repeat(64), bytes: 120 };
const groups = JSON.parse(readFileSync("examples/groups.json")).map((g) => ({ ...g, ...info }));
const bundle = {
  version: 1,
  size: 256,
  samples: 16,
  scene: info,
  encoding: "uastc-hdr-4x4-zstd",
  groups,
};
const light = { sky: 0.3, sun: 2, direction: [1, 1, 0], lamps: { reading: 0.6 } };
test("schema follows validator", () => {
  assert.deepEqual(z.toJSONSchema(manifest), JSON.parse(readFileSync("manifest.schema.json")));
  assert.deepEqual(manifest.parse(bundle), bundle);
});
test("reject ambiguous or malformed manifests", () => {
  for (const patch of [
    { groups: [] },
    { groups: [groups[0], groups[0]] },
    { scene: { ...info, sha256: "bad" } },
    { size: 17 },
    { version: 0 },
    { groups: [{ ...groups[1], direction: [0, 0, 0] }] },
  ]) {
    assert.equal(manifest.safeParse({ ...bundle, ...patch }).success, false);
  }
});
test("direction match and independent switches", () => {
  assert.deepEqual(weights(bundle, light), [0.3, 0, 2, 0, 0.6, 0]);
});
test("sun shares conserve energy", () => {
  const w = weights(bundle, { ...light, direction: [1, 0.72, 0.2] });
  assert.ok(w[2] > 0 && w[3] > 0);
  assert.equal(w[2] + w[3], 2);
});
test("no solar contribution below horizon", () => {
  assert.deepEqual(weights(bundle, { ...light, direction: [0, -1, 0] }), [0.3, 0, 0, 0, 0.6, 0]);
});
test("digest mismatch fails", async () => {
  await assert.rejects(verified(new URL("data:,abc"), { ...info, bytes: 3 }), /digest/);
});
test("PSNR ignores alpha and uses all RGB channels", () => {
  assert.equal(psnr([255, 255, 255, 0], [0, 0, 0, 255]), 0);
  assert.equal(psnr([0, 0, 0, 0], [0, 0, 0, 255]), Infinity);
});
for (const existing of [true, false]) {
  test(existing ? "standalone TEXCOORD_1" : "generated seams", async (t) => {
    const folder = mkdtempSync(tmpdir() + "/atlas-");
    t.after(() => rmSync(folder, { recursive: true }));
    const d = new Document();
    const buffer = d.createBuffer();
    const attr = (type, values) => d.createAccessor().setBuffer(buffer).setType(type).setArray(values);
    const p = d
      .createPrimitive()
      .setAttribute("POSITION", attr("VEC3", new Float32Array([0, 0, 0, 1, 0, 0, 0, 1, 0])))
      .setIndices(attr("SCALAR", new Uint16Array([0, 1, 2])));
    const uv = new Float32Array([0, 0, 1, 0, 0, 1]);
    if (existing) p.setAttribute("TEXCOORD_1", attr("VEC2", uv));
    d.createScene().addChild(d.createNode().setMesh(d.createMesh().addPrimitive(p)));
    const io = new NodeIO();
    const file = folder + "/test.glb";
    await io.write(file, d);
    const save = await prepare(file, folder);
    if (!existing) writeFileSync(folder + "/uv.bin", uv);
    await save(file);
    const mesh = (await io.read(file)).getRoot().listNodes()[0].getMesh();
    assert.deepEqual(mesh.listPrimitives()[0].getAttribute("TEXCOORD_1").getArray(), uv);
  });
}
