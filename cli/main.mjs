#!/usr/bin/env node
// Run one bounded Cycles session and encode its outputs.
// Only the completed bundle and optional reference frames leave the scratch directory.
import { availableParallelism, tmpdir } from "node:os";
import { mkdtempSync, readFileSync, writeFileSync, mkdirSync, copyFileSync, rmSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { fileURLToPath } from "node:url";
import { resolve } from "node:path";
import { parseArgs } from "node:util";
import { prepare } from "./scene.mjs";
import { groups, manifest } from "../dist/contract.js";

const json = (file) => JSON.parse(readFileSync(file, "utf8"));
function asset(path) {
  const data = readFileSync(path);
  return { sha256: createHash("sha256").update(data).digest("hex"), bytes: data.length };
}

function encode(tmp, out, index, size) {
  const path = tmp + "/" + index;
  execFileSync(
    "basisu",
    ["-hdr", "-ktx2_zstandard_level", "19", path + ".hdr", "-output_file", path + ".ktx2"],
    { stdio: "inherit" },
  );
  const data = readFileSync(path + ".ktx2");
  if (data.readUInt32LE(44) !== 2 || data.readUInt32LE(20) !== size || data.readUInt32LE(24) !== size)
    throw Error("Unexpected KTX2 dimensions or compression");
  if (data.readUInt32LE(40) !== 1) throw Error("Expected one atlas level");
  const info = asset(path + ".ktx2");
  copyFileSync(path + ".ktx2", out + "/" + info.sha256 + ".ktx2");
  return info;
}

async function bake(input, opts, tmp) {
  const out = resolve(opts.out);
  const list = groups.parse(json(opts.groups));
  const size = manifest.shape.size.parse(Number(opts.size ?? 1024));
  const samples = manifest.shape.samples.parse(Number(opts.samples ?? 64));
  const cores = availableParallelism();
  const threads = process.platform === "linux" ? cores : Math.max(1, Math.floor(cores / 2));
  const views = opts.views ? json(opts.views) : undefined;
  const save = await prepare(input, tmp);
  writeFileSync(tmp + "/job.json", JSON.stringify({ groups: list, size, samples, threads, views }));
  render(tmp, threads);
  mkdirSync(out, { recursive: true });
  const scene = out + "/scene.glb";
  if (resolve(input) === scene) throw Error("Choose a separate output directory");
  await save(scene);
  const bundle = manifest.parse({
    version: 1,
    size,
    samples,
    scene: asset(scene),
    encoding: "uastc-hdr-4x4-zstd",
    groups: list.map((g, i) => ({ ...g, ...encode(tmp, out, i, size) })),
  });
  writeFileSync(out + "/manifest.json", JSON.stringify(bundle, null, 2));
  if (views) copyFileSync(tmp + "/bake.json", out + "/bake.json");
  views?.forEach((_, i) => copyFileSync(tmp + "/" + i + ".f32", out + "/" + i + ".f32"));
  console.table(bundle.groups.map(({ id, bytes }) => ({ id, bytes })));
  console.log("GLB", bundle.scene.bytes, "manifest", asset(out + "/manifest.json").bytes);
}

const {
  positionals: [command, file],
  values,
} = parseArgs({
  allowPositionals: true,
  options: Object.fromEntries(
    ["groups", "out", "size", "samples", "views"].map((k) => [k, { type: "string" }]),
  ),
});
if (command === "validate") manifest.parse(json(file));
else if (command === "bake" && file && values.out && values.groups) {
  const tmp = mkdtempSync(tmpdir() + "/lightbake-");
  try {
    await bake(file, values, tmp);
  } finally {
    rmSync(tmp, { recursive: true });
  }
} else throw Error("lightbake bake scene.glb --groups groups.json --out dir");

function render(tmp, threads) {
  const script = fileURLToPath(new URL("../blender/render.py", import.meta.url));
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
      script,
      "--",
      tmp,
    ],
    { stdio: "inherit", env: { ...process.env, OPENBLAS_NUM_THREADS: "1", OMP_NUM_THREADS: "1" } },
  );
}
