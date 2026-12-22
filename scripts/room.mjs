// Bake the synthetic fixture without the offline reference render.
// Copy only the files requested by the static viewer.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { resolve } from "node:path";
import { build } from "vite";

const dir = "site/.vitepress/cache/fixture";
const room = resolve("site/public/room");
execFileSync(process.execPath, ["lab/fixture.mjs", "--reuse-truth"], {
  env: {
    ...process.env,
    LIGHTBAKE_FIXTURE_DIR: dir,
  },
  stdio: "inherit",
});
await build({
  root: "examples",
  base: "./",
  publicDir: false,
  resolve: { alias: { "../src/index.js": resolve("dist/index.js") } },
  build: { target: "esnext", outDir: room, emptyOutDir: true },
});
copyFileSync("examples/views.json", room + "/views.json");
mkdirSync(room + "/out/basis", { recursive: true });
const { groups } = JSON.parse(readFileSync(dir + "/manifest.json", "utf8"));
const maps = groups.map(({ sha256 }) => sha256 + ".ktx2");
const basis = ["basis/basis_transcoder.js", "basis/basis_transcoder.wasm"];
for (const file of ["manifest.json", "scene.glb", ...maps, ...basis]) {
  copyFileSync(dir + "/" + file, room + "/out/" + file);
}

// Keep the measured study intact. Bake each pendant separately for the home page.
const sources = JSON.parse(readFileSync("examples/groups.json", "utf8"));
const circuits = sources.flatMap((group) => {
  if (group.id !== "pendants") return [group];
  return group.points.map((point, index) => ({
    ...group,
    id: index === 0 ? "east" : "west",
    points: [point],
  }));
});
const config = dir + "/living.json";
writeFileSync(config, JSON.stringify(circuits));
execFileSync(
  process.execPath,
  [
    "cli/main.mjs", "bake", dir + "/room.glb",
    "--out", room + "/living", "--groups", config,
    "--size", "1024", "--samples", "256",
  ],
  { stdio: "inherit" },
);
