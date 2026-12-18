// Hash the complete native handoff in group order, before external compression.
// Run with the same fixture and release build on each architecture.
import { createHash } from "node:crypto";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import assert from "node:assert/strict";
import { prepare } from "../cli/scene.mjs";

export async function verify(dir, groups, workers) {
  await prepare(dir + "/room.glb", dir);
  function digest(threads) {
    const job = { groups, size: 256, samples: 16, threads };
    writeFileSync(dir + "/job.json", JSON.stringify(job));
    execFileSync("nice", ["-n", "10", "target/release/lightbake-native", dir]);
    const hash = createHash("sha256").update(readFileSync(dir + "/uv.bin"));
    for (const i of groups.keys()) hash.update(readFileSync(dir + "/" + i + ".hdr"));
    return hash.digest("hex");
  }
  const single = digest(1);
  const parallel = digest(workers);
  console.log(process.platform, process.arch, workers, single, parallel);
  assert.equal(single, parallel);
  assert.equal(single, "a6fb531d6d826bd0e4520d6b9aed891cbd04cefdaf775b64c1d7b3774a006835");
}
