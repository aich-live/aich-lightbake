// Assemble a static room from boxes without UV attributes.
// A gap in the east wall admits the sky and directional light.
import { Document, NodeIO } from "@gltf-transform/core";
import { BoxGeometry } from "three";
import { mkdirSync, cpSync } from "node:fs";
import { execFileSync } from "node:child_process";
const doc = new Document();
const scene = doc.createScene();
const buffer = doc.createBuffer();
const white = [0.78, 0.74, 0.66];
const teal = [0.045, 0.26, 0.24];
const wood = [0.42, 0.21, 0.1];
function box(name, center, size, color = white) {
  const geo = new BoxGeometry(...size);
  const attr = (type, data) => doc.createAccessor().setType(type).setArray(data).setBuffer(buffer);
  const surface = doc
    .createMaterial()
    .setMetallicFactor(0)
    .setBaseColorFactor([...color, 1]);
  const part = doc
    .createPrimitive()
    .setMaterial(surface)
    .setAttribute("POSITION", attr("VEC3", geo.attributes.position.array))
    .setAttribute("NORMAL", attr("VEC3", geo.attributes.normal.array))
    .setIndices(attr("SCALAR", geo.index.array));
  scene.addChild(
    doc.createNode(name).setMesh(doc.createMesh().addPrimitive(part)).setTranslation(center),
  );
}
box("Floor", [0, -0.06, 0], [6, 0.12, 6], wood);
box("Ceiling", [0, 3.06, 0], [6, 0.12, 6]);
for (const z of [-3, 3]) box("Wall", [0, 1.5, z], [6, 3, 0.12]);
box("West", [-3, 1.5, 0], [0.12, 3, 6]);
for (const z of [-2.25, 2.25]) box("East", [3, 1.5, z], [0.12, 3, 1.5]);
box("Sill", [3, 0.4, 0], [0.12, 0.8, 3]);
box("Lintel", [3, 2.8, 0], [0.12, 0.4, 3]);
box("Mullion", [3, 1.7, 0], [0.08, 1.8, 0.07], wood);
box("Sofa base", [0, 0.23, -1.85], [2.8, 0.34, 1], teal);
box("Back", [0, 0.77, -2.22], [2.8, 0.74, 0.26], teal);
for (const x of [-1, 1]) {
  box("Seat", [x * 0.58, 0.52, -1.72], [1.14, 0.24, 0.72], [0.08, 0.36, 0.33]);
  box("Arm", [x * 1.29, 0.59, -1.72], [0.22, 0.4, 0.74], teal);
}
box("Rug", [0, 0.012, -0.2], [3.8, 0.024, 2], [0.66, 0.48, 0.29]);
const showcase = process.argv.includes("--showcase");
const dir = "examples/out";
mkdirSync(dir, { recursive: true });
cpSync("node_modules/three/examples/jsm/libs/basis", dir + "/basis", { recursive: true });
await new NodeIO().write(dir + "/room.glb", doc);
console.time("Bake, truth and encode");
execFileSync(
  process.execPath,
  [
    "cli/main.mjs",
    "bake",
    dir + "/room.glb",
    "--out",
    dir,
    "--groups",
    "examples/groups.json",
    "--size",
    showcase ? "1024" : "256",
    "--samples",
    showcase ? "256" : "16",
    "--views",
    "examples/views.json",
  ],
  { stdio: "inherit" },
);
console.timeEnd("Bake, truth and encode");
