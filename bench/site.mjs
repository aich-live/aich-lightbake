// Run after npm run site:room. Measure gain calculation on the home page's
// manifest and slider states, with input construction outside the timed loop.
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { arch, cpus, platform } from "node:os";
import { manifest, weights } from "../dist/index.js";
import { lighting } from "../site/lighting.mjs";

const path = new URL("../site/public/room/living/manifest.json", import.meta.url);
const bundle = manifest.parse(JSON.parse(readFileSync(path, "utf8")));
const ids = ["sky", "early", "high", "late", "reading", "east", "west"];
assert.deepEqual(bundle.groups.map(group => group.id), ids);
const levels = { reading: 100, east: 75, west: 50 };
const day = Array.from({ length: 193 }, (_, i) => lighting(360 + i * 5, levels));
assert.deepEqual(weights(bundle, lighting(21 * 60, levels)), [0, 0, 0, 0, 1, 0.75, 0.5]);
assert.equal(weights(bundle, lighting(9 * 60, levels))[2], 1);

// Check the two worked examples before timing.
const suns = [-1, 1].map(x => ({ kind: "sun", direction: [x, 1, 0] }));
const noon = { sky: 0, sun: 2, direction: [0, 1, 0], lamps: {} };
assert.deepEqual(weights({ groups: suns }, noon), [1, 1]);
const groups = [suns[1], { kind: "lamp", id: "reading" }, { kind: "lamp", id: "pendants" }];
const dusk = { sky: 0, sun: 2, direction: [1, -1, 0], lamps: { reading: 0.6 } };
assert.deepEqual(weights({ groups }, dusk), [0, 0.6, 0]);

function sample(duration) {
  let calls = 0;
  let sum = 0;
  const start = performance.now();
  let elapsed;
  do {
    for (const state of day) {
      const gains = weights(bundle, state);
      sum += gains[0] + gains[1] + gains[2] + gains[3];
    }
    calls += day.length;
    elapsed = performance.now() - start;
  } while (elapsed < duration);
  assert.ok(Number.isFinite(sum) && sum > 0);
  return calls * 1000 / elapsed;
}

sample(2000);
const rates = Array.from({ length: 11 }, () => sample(5000)).sort((a, b) => a - b);
const median = rates[Math.floor(rates.length / 2)];
console.log(`Machine: ${cpus()[0].model}, ${platform()} ${arch()}. Runtime: Node.js ${process.version}.

| Input | Median gain calculations/s | Median µs/calculation |
| --- | ---: | ---: |
| Living room, seven groups | ${Math.round(median)} | ${(1e6 / median).toFixed(3)} |

Both worked examples matched. One warm-up, then 11 five-second batches on one thread.`);
