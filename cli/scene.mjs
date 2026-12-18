// Read glTF accessors directly, including TEXCOORD_1 without TEXCOORD_0.
// Corner expansion keeps seams independent when Blender packs new charts.
import { NodeIO } from "@gltf-transform/core";
import { writeFileSync, readFileSync } from "node:fs";

function triangles(p) {
  const ids =
    p.getIndices()?.getArray() ??
    Array.from({ length: p.getAttribute("POSITION").getCount() }, (_, i) => i);
  if (p.getMode() === 4) return Array.from(ids);
  if (![5, 6].includes(p.getMode())) throw Error("Expected triangle geometry");
  const result = [];
  for (let i = 2; i < ids.length; i++) {
    const a = p.getMode() === 6 ? 0 : i - 2;
    const b = i - 1;
    const flip = p.getMode() === 5 && i % 2;
    result.push(ids[flip ? b : a], ids[flip ? a : b], ids[i]);
  }
  return result;
}

function expand(p, ids) {
  for (const key of p.listSemantics()) {
    const a = p.getAttribute(key);
    const n = a.getElementSize();
    const src = a.getArray();
    const out = new src.constructor(n * ids.length);
    ids.forEach((id, i) => out.set(src.subarray(id * n, id * n + n), i * n));
    p.setAttribute(key, a.clone().setArray(out));
  }
  p.setIndices(null).setMode(4);
}

function collect(doc) {
  const root = doc.getRoot();
  const parts = [];
  const seen = new Set();
  let pack = false;
  (root.getDefaultScene() ?? root.listScenes()[0]).traverse((node) => {
    const mesh = node.getMesh();
    if (!mesh) return;
    if (node.getSkin()) throw Error("Freeze skinned meshes before baking");
    const copy = mesh.clone();
    for (const src of mesh.listPrimitives()) {
      if (src.listTargets().length) throw Error("Freeze morph targets before baking");
      const p = src.clone();
      copy.removePrimitive(src).addPrimitive(p);
      pack ||= !p.getAttribute("TEXCOORD_1") || seen.has(src);
      seen.add(src);
      parts.push({ node, p, ids: triangles(p) });
    }
    node.setMesh(copy);
  });
  if (!parts.length) throw Error("No triangles");
  for (const mesh of seen) {
    for (const parent of mesh.listParents()) {
      if (parent.propertyType === "Mesh" && parent.listParents().length === 1) parent.dispose();
    }
  }
  return { parts, pack };
}

export async function prepare(file, tmp) {
  const io = new NodeIO();
  const doc = await io.read(file);
  const { parts, pack } = collect(doc);
  const records = parts.map(({ node, p, ids }) => {
    const pos = p.getAttribute("POSITION");
    const uv = p.getAttribute("TEXCOORD_1");
    const record = {
      matrix: node.getWorldMatrix(),
      color: p.getMaterial()?.getBaseColorFactor() ?? [1, 1, 1, 1],
      xyz: ids.map((i) => pos.getElement(i, [])),
      uv: pack ? null : ids.map((i) => uv.getElement(i, [])),
    };
    if (pack) expand(p, ids);
    return record;
  });
  writeFileSync(tmp + "/mesh.json", JSON.stringify(records));
  return async (output) => {
    if (pack) {
      const bytes = readFileSync(tmp + "/uv.bin");
      const view = new Float32Array(bytes.buffer, bytes.byteOffset, bytes.length / 4);
      let offset = 0;
      for (const { p, ids } of parts) {
        const uv = doc
          .createAccessor()
          .setType("VEC2")
          .setArray(view.slice(offset, offset + 2 * ids.length));
        p.setAttribute("TEXCOORD_1", uv);
        offset += ids.length * 2;
      }
      if (offset !== view.length) throw Error("UV count mismatch");
    }
    const [first, ...others] = doc.getRoot().listBuffers();
    for (const a of doc.getRoot().listAccessors()) a.setBuffer(first);
    for (const b of others) b.dispose();
    await io.write(output, doc);
  };
}
