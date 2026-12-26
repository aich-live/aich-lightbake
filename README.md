# aich-lightbake

Bake diffuse lighting for static glTF scenes and mix sun, sky and lamps in three.js.

[![CI](https://github.com/aich-live/aich-lightbake/actions/workflows/ci.yml/badge.svg)][ci]
[![npm](https://img.shields.io/npm/v/aich-lightbake)](https://www.npmjs.com/package/aich-lightbake)
[![License](https://img.shields.io/npm/l/aich-lightbake)](#license)

[ci]: https://github.com/aich-live/aich-lightbake/actions/workflows/ci.yml

[![Living room lit by baked morning sun, with lamp and time controls](https://raw.githubusercontent.com/aich-live/aich-lightbake/main/docs/demo.webp)](https://lightbake.aich.live)

**[Live demo](https://lightbake.aich.live)** · [Guide](https://lightbake.aich.live/guide) · [Examples](https://lightbake.aich.live/examples) · [API](https://lightbake.aich.live/api) · [Validation](https://lightbake.aich.live/validation)

**Speed:** 544,479 lighting updates per second for seven light groups on one thread. [Conditions and more figures](#performance)

## What it does

- Reads glTF 2.0 triangles in metres with Y up. Packs missing lightmap UVs on the CPU.
- Traces shared diffuse paths with cosine sampling and next-event estimation ([PBRT], 4th ed., 2023,
  chapters 8, 12 and 13). Each group stores its lighting without the receiver colour.
- Writes a GLB, a manifest and one Zstandard-compressed UASTC HDR 4×4 KTX2 atlas per group.
- Accepts [prepared jobs] in the native executable, with fixed atlases, sky brightness profiles,
  indirect-only suns, furniture probes and a world-space filter.
- Verifies the assets and mixes them on the GPU. Try the [lighting examples](https://lightbake.aich.live/examples).

## Why use it

<!-- #region why -->
- **Skip manual UV packing.** The baker packs missing lightmap UVs on the CPU.
- **Dim lamps independently.** Each circuit has its own map, including light bounced off other surfaces.
- **Move the sun between samples.** The two nearest directions share the sun gain by angular distance.
- **Reuse the lightmap across views.** Moving the camera leaves the mix intact when gains stay the same.

Geometry stays fixed. The bake does not model transparency or mirror reflections.
<!-- #endregion why -->

## Performance

<!-- #region performance -->
On an Intel Core i3-8100B at 3.60 GHz (Linux x64), Node.js v24.21.0 swept the clock in five-minute steps on one thread.
Medians cover 11 five-second batches after warm-up, excluding loading, GPU mixing and drawing.

| Input | Median gain calculations/s | Median µs/calculation |
| --- | ---: | ---: |
| Living room, seven groups | 544,479 | 1.84 |

For the [six-group study](https://github.com/aich-live/aich-lightbake/blob/main/docs/measurements.md),
the native bake took 0.34 s at 256² with 16 samples per texel and 41.78 s at 1024² with 256 samples.
The run used eight threads on an eight-CPU Linux machine under varying load.
Wall times exclude compression, reference rendering and scoring.
<!-- #endregion performance -->

## Install

Build from source with Node.js 22.18 or later and stable Rust.

```sh
git clone https://github.com/aich-live/aich-lightbake
cd aich-lightbake && npm ci && npm run build
cargo build --locked --release
export LIGHTBAKE_BINARY=$PWD/target/release/lightbake-native
```

Set `LIGHTBAKE_BASISU` to a Basis Universal v2_50 encoder with HDR and Zstandard support, or put it on PATH.
Then run `node cli/main.mjs bake`. Prebuilt bakers for these systems are on
[GitHub Releases](https://github.com/aich-live/aich-lightbake/releases). Use one with the source of its tag.

| System | Architectures |
| --- | --- |
| macOS | arm64, x64 |
| Linux | glibc arm64 and x64, musl x64 |
| Windows | x64 |

The CLI checks the native version before baking. Compare the executable's SHA-256 with
`lightbake-native-<platform>` in the release SHA256SUMS file (append .exe on Windows).
Browser rendering requires WebGL 2, half-float render targets, workers and Web Crypto.

## Quick start

<!-- #region quick -->
Run this ES module in Node. Synthetic asset metadata lets you calculate gains without fetching files.

```js
import { manifest, weights } from "aich-lightbake";

const asset = { bytes: 120, sha256: "a".repeat(64) };
const bundle = manifest.parse({
  version: 1, encoding: "uastc-hdr-4x4-zstd",
  size: 256, samples: 16, scene: asset,
  groups: [{ kind: "sky", id: "sky", ...asset }],
});
const state = { sky: 0.3, sun: 0, direction: [0, 1, 0], lamps: {} };
console.log(weights(bundle, state)[0]);
```

```text
0.3
```
<!-- #endregion quick -->

## API

<!-- #region api -->
<!-- #region cli -->
### Bake and validate

```
npx lightbake bake scene.glb --groups groups.json --out out [--size 1024] [--samples 64]
npx lightbake validate out/manifest.json
```

| Parameter | Unit | Meaning |
| --- | --- | --- |
| scene.glb | m | Static GLB or glTF with external resources resolved from its directory |
| --groups | file | [Group list] with unique IDs and nonzero sun vectors |
| --out | directory | Fresh destination for the bundle |
| --size | texels | Square edge, multiple of four from 4 to 16384 |
| --samples | paths/texel | Positive integer |
| manifest.json | file | Version 1 bundle description |

Bake writes the bundle and prints timing and sizes. Validate checks metadata only and succeeds silently.
Invalid inputs, incompatible binaries and encoding failures exit nonzero.
<!-- #endregion cli -->

### Parse metadata

```
manifest.parse(input: unknown): Manifest
```

| Parameter | Unit | Meaning |
| --- | --- | --- |
| input | JSON value | Version, encoding, size, samples, scene and nonempty groups |

Returns a validated `Manifest`. Each asset has a positive byte count and lowercase SHA-256 hex digest.
Invalid fields or duplicate IDs raise a Zod error. Use `manifest.safeParse` for a success flag instead.
The JSON Schema is exported as `aich-lightbake/schema`.

### weights

```
weights(bundle: Manifest, state: Lighting): number[]
```

| Parameter | Unit | Meaning |
| --- | --- | --- |
| bundle | — | Validated metadata in atlas order |
| state.sky, state.sun | gain | Multipliers for unit radiance and unit irradiance |
| state.direction | — | Y-up Vector toward the sun, a triple of numbers |
| state.lamps | gain | Record keyed by lamp ID, missing keys are off |

`Lighting` contains the four state fields above. Returns one gain per group.
The two nearest sun directions share the gain by inverse angle. At or below the horizon both are off.
Negative or nonfinite resulting gains throw.

### verified

```
verified(url: URL, expected: Manifest["scene"]): Promise<ArrayBuffer>
```

| Parameter | Unit | Meaning |
| --- | --- | --- |
| url | URL | Scene or atlas location |
| expected | bytes and SHA-256 | Asset metadata |

Returns the downloaded bytes. Rejects fetch, HTTP, length and digest failures.

### load

```
load(renderer: WebGLRenderer, base: URL, transcoderPath: string)
```

| Parameter | Unit | Meaning |
| --- | --- | --- |
| renderer | — | three.js WebGL renderer |
| base | URL | Bundle directory ending in / |
| transcoderPath | URL string | Directory with three.js Basis transcoder JS and WASM, ending in / |

Resolves to a rig with `scene` (GLB ArrayBuffer), `bundle` (Manifest) and the methods below.
Rejects invalid metadata, failed verification, decoder errors and mismatched atlas sizes.

### Apply and update the rig

```
rig.apply(root: Object3D): () => void
rig.update(state: Lighting): void
rig.dispose(): void
```

| Parameter | Unit | Meaning |
| --- | --- | --- |
| root | — | Output scene parsed with GLTFLoader from the same three.js installation |
| state | gains and direction | Inputs to weights, with the same errors |

Apply clones standard and physical materials on meshes with uv1 and returns a restore function.
Other meshes are skipped. Update redraws only for changed gains. Disable duplicate lights and environment
fill. Call restore before dispose releases the textures and render target. See the [viewer].

### adapt

```
adapt(renderer: WebGLRenderer, scene: Scene, camera: Camera, seconds: number): void
```

| Parameter | Unit | Meaning |
| --- | --- | --- |
| renderer | — | Renderer with tone mapping enabled |
| scene | — | Lit three.js scene |
| camera | — | Metering view |
| seconds | s | Elapsed frame time |

Reads a 32×20 half-float frame synchronously and eases exposure toward middle grey (0.18).
Requires rendering and pixel readback support. Renderer errors propagate.
<!-- #endregion api -->

## Worked examples

<!-- #region worked -->
### Halfway between sun samples

Equal angular distances split a gain of 2 equally. These minimal JavaScript inputs contain
only the fields read by weights. The [runtime tests] check conservation with a complete manifest.

```js
import { weights } from "aich-lightbake";

const groups = [-1, 1].map(x => ({ kind: "sun", direction: [x, 1, 0] }));
const state = { sky: 0, sun: 2, direction: [0, 1, 0], lamps: {} };
console.log(weights({ groups }, state).join(", "));
```

```text
1, 1
```

### Reading after sunset

The sun is below the horizon. The reading circuit runs at 60% and the omitted pendants stay off.
The IDs and lamp order follow the [group list].

```js
import { weights } from "aich-lightbake";

const groups = [
  { kind: "sun", direction: [1, 1, 0] },
  { kind: "lamp", id: "reading" },
  { kind: "lamp", id: "pendants" },
];
const state = { sky: 0, sun: 2, direction: [1, -1, 0], lamps: { reading: 0.6 } };
console.log(weights({ groups }, state).join(", "));
```

```text
0, 0.6, 0
```
<!-- #endregion worked -->

## Validation

<!-- #region validation -->
The [runtime tests] check the schema, gains and asset verification. The [native tests] cover transport
and packing. A white diffuse receiver one metre from a 24-unit point source receives
24/(4π) divided by π, or 6/π². The [Cycles calibration] measures this independently.

Against 256-sample Cycles references, the 256² native bake at 16 paths per texel reached
34.613 and 35.407 dB PSNR across two views. See [measurements] for masks, timings and images.
These scores describe one lighting state.
<!-- #endregion validation -->

<!-- #region limits -->
## Limits

- Freeze deformation and unpack compressed meshes first. Lines, points, skinning and morphs are unsupported.
- Use opaque diffuse surfaces. Transport ignores transparency, emission, metal reflections and normal maps.
- Existing UVs need a shared padded atlas. Small charts lose detail. Sparse sun samples crossfade shadows.
- The optional world-space filter of [prepared jobs] blends parallel surfaces less than 2 cm apart.
<!-- #endregion limits -->

## Determinism and platforms

The [digest fixture] compares UV and RGBE bytes before compression across worker counts and CI targets.
It does not establish identical GPU output.

## Development

Run `npm ci`, then `npm test` to build TypeScript and run the tests including all three README examples.
Run `cargo test --locked --release` and `cargo build --locked --release` for the native crate.
After a change to `worldFilter`, compare all [filter scenes] with `scripts/filter-scenes.sh`.
Set `LIGHTBAKE_BINARY` to the resulting lightbake-native executable for source CLI use.
Local platform links lack binaries. Set `LIGHTBAKE_BASISU` to an HDR and Zstandard capable basisu
or put it on PATH.

Run `npm run site:dev` or `npm run site:build` for the docs, room images and live sun calculator.
These require only Node and the installed dependencies. To embed the interactive WebGL room,
set both binary overrides above and run `npm run site:room` before starting or building the site.
Regenerate both rooms in `site/public/room` after viewer changes. Run `node bench/site.mjs` for gain timing.

For [measurements], install Blender 4.3.2–5.2.x with Cycles and NumPy, then run
`npx playwright install chromium --only-shell` and `npm run lab`. Run `npm run demo` to explore the result.

## License

[MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE). See [provenance] for methods and attribution.
Platform packages carry Basis Universal and Zstandard notices under `licenses/basisu`.

<!-- #region sources -->
[PBRT]: https://pbr-book.org/4ed/
[group list]: https://github.com/aich-live/aich-lightbake/blob/main/examples/groups.json
[viewer]: https://github.com/aich-live/aich-lightbake/blob/main/examples/main.ts
[runtime tests]: https://github.com/aich-live/aich-lightbake/blob/main/test/light.mjs
[native tests]: https://github.com/aich-live/aich-lightbake/tree/main/crates/baker
[Cycles calibration]: https://github.com/aich-live/aich-lightbake/blob/main/lab/lamp.py
[measurements]: https://github.com/aich-live/aich-lightbake/blob/main/docs/measurements.md
[filter scenes]: https://github.com/aich-live/aich-lightbake/blob/main/docs/filter-scenes.md
[prepared jobs]: https://github.com/aich-live/aich-lightbake/blob/main/crates/baker/README.md#prepared-scene-jobs
[digest fixture]: https://github.com/aich-live/aich-lightbake/blob/main/lab/digest.mjs
[provenance]: https://github.com/aich-live/aich-lightbake/blob/main/PROVENANCE.md
<!-- #endregion sources -->
