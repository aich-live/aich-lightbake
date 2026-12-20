// Bake the synthetic fixture without the offline reference render.
// Copy only the files requested by the static viewer.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import { build } from "vite";

function baker() {
  if (process.env.LIGHTBAKE_BINARY) return process.env.LIGHTBAKE_BINARY;
  execFileSync("cargo", ["build", "--release", "--locked"], { stdio: "inherit" });
  const target = process.env.CARGO_TARGET_DIR ?? "target";
  return resolve(target, "release", process.platform === "win32" ? "lightbake-native.exe" : "lightbake-native");
}

function encoder() {
  if (process.env.LIGHTBAKE_BASISU) return process.env.LIGHTBAKE_BASISU;
  const source = execFileSync("bash", ["scripts/encoder.sh", process.platform + "-" + process.arch], {
    encoding: "utf8",
    stdio: ["ignore", "pipe", "inherit"],
  });
  return resolve(source.trim(), "bin/basisu");
}

const dir = "site/.vitepress/cache/fixture";
const room = resolve("site/public/room");
execFileSync(process.execPath, ["lab/fixture.mjs", "--reuse-truth"], {
  env: {
    ...process.env,
    LIGHTBAKE_FIXTURE_DIR: dir,
    LIGHTBAKE_BINARY: baker(),
    LIGHTBAKE_BASISU: encoder(),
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
