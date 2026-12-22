// Assemble a static room from boxes without UV attributes.
// A gap in the east wall admits the sky and directional light.
import { Document, NodeIO } from "@gltf-transform/core";
import { BoxGeometry } from "three";
import { mkdirSync, cpSync, writeFileSync, readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { availableParallelism } from "node:os";
import { verify } from "./digest.mjs";
import { collect } from "../cli/scene.mjs";
const doc = new Document();
const scene = doc.createScene();
const buffer = doc.createBuffer();
const white = [0.78, 0.74, 0.66];
const teal = [0.045, 0.26, 0.24];
const wood = [0.42, 0.21, 0.1];
function box(name, center, size, color = white) {
  const geo = new BoxGeometry(...size);
  const attr = (type, data) =>
    doc.createAccessor().setType(type).setArray(data).setBuffer(buffer);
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
    doc
      .createNode(name)
      .setMesh(doc.createMesh().addPrimitive(part))
      .setTranslation(center),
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
const dir = process.env.LIGHTBAKE_FIXTURE_DIR ?? "examples/out";
mkdirSync(dir, { recursive: true });
cpSync("node_modules/three/examples/jsm/libs/basis", dir + "/basis", {
  recursive: true,
});
await new NodeIO().write(dir + "/room.glb", doc);
const threads =
  process.platform === "linux"
    ? availableParallelism()
    : Math.max(1, Math.floor(availableParallelism() / 2));
const job = {
  groups: JSON.parse(readFileSync("examples/groups.json")),
  views: JSON.parse(readFileSync("examples/views.json")),
  samples: 256,
  threads,
};
if (process.argv.includes("--digest")) {
  const workers = process.argv.includes("--two-threads") ? 2 : threads;
  await verify(dir, job.groups, workers);
  process.exit(0);
}
const { parts } = collect(await new NodeIO().read(dir + "/room.glb"));
const records = parts.map(({ node, p, ids }) => ({
  matrix: node.getWorldMatrix(),
  color: p.getMaterial()?.getBaseColorFactor() ?? [1, 1, 1, 1],
  xyz: ids.map((i) => p.getAttribute("POSITION").getElement(i, [])),
}));
writeFileSync(dir + "/mesh.json", JSON.stringify(records));
writeFileSync(dir + "/job.json", JSON.stringify(job));
if (!process.argv.includes("--reuse-truth")) {
  execFileSync(
    "nice",
    [
      "-n",
      "10",
      "blender",
      "-b",
      "-t",
      String(threads),
      "--python-exit-code",
      "1",
      "-P",
      "lab/truth.py",
      "--",
      dir,
    ],
    { stdio: "inherit" },
  );
}
const start = performance.now();
const log = execFileSync(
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
  ],
  { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] },
);
console.log(log);
const bakeSeconds = Number(log.match(/Native bake seconds ([0-9.]+)/)?.[1]);
if (!Number.isFinite(bakeSeconds)) throw Error("Missing bake timing");
writeFileSync(
  dir + "/bake.json",
  JSON.stringify({
    size: showcase ? 1024 : 256,
    samples: showcase ? 256 : 16,
    threads,
    referenceSamples: 256,
    bakeSeconds,
    bundleSeconds: (performance.now() - start) / 1000,
  }),
);
