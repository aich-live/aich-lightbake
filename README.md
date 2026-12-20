# aich-lightbake

Bake static diffuse global illumination for three.js and vary the lighting at runtime.
Licensed under MIT OR Apache-2.0. See [MIT](LICENSE-MIT) and [Apache-2.0](LICENSE-APACHE).

## Install

Use Node 22.18 or later. Each supported platform package includes the baker and
`basisu` v2_50 with HDR and Zstandard support. Encoder notices are in `licenses/basisu`.
Baking needs neither a Rust toolchain nor Blender.

```sh
npm install aich-lightbake
npx lightbake bake scene.glb --groups groups.json --out out
npx lightbake validate out/manifest.json
```

Keep optional dependencies enabled. The CLI selects one exact-version
`aich-lightbake-<platform>` package by Node OS, CPU and Linux C library.

| OS | Platform suffix |
| --- | --- |
| macOS | `darwin-arm64`, `darwin-x64` |
| Linux with glibc | `linux-x64-glibc`, `linux-arm64-glibc` |
| Linux with musl | `linux-x64-musl` |
| Windows | `win32-x64` |

### Verify the binary

Before baking, the CLI runs `lightbake-native --version` and checks the exact version.
This checks compatibility. For byte verification, download `SHA256SUMS` from the matching
release and compare the installed file's SHA-256 with the `lightbake-native-<platform>`
entry (append `.exe` on Windows). For example, on macOS arm64 run

```sh
shasum -a 256 node_modules/aich-lightbake-darwin-arm64/lightbake-native
grep 'lightbake-native-darwin-arm64$' SHA256SUMS
```

### Build from source

To supply a missing platform binary, install the matching crate and set the override
to its executable. Use the installed npm package version in place of `0.1.1` for other releases.

```sh
cargo install lightbake-native --version '=0.1.1' --locked
export LIGHTBAKE_BINARY="$(command -v lightbake-native)"
```

For development, the source lockfile links local platform manifests without binaries.
Build the checkout and set the baker override before using the CLI, fixture or digest.
If the package lacks the encoder, the CLI uses `LIGHTBAKE_BASISU` and then `basisu` on PATH.
For source builds, use an HDR-capable encoder with Zstandard support.

## Run the room

Only the lab reference cameras and point-source calibration require Blender with Cycles and NumPy.
Supported Blender range is 4.3.2 through 5.2.x. Endpoint tests use 4.3.2 and 5.2.6 LTS.
The browser needs WebGL 2, half-float render targets, Web Crypto and worker support.

```sh
cargo install --path crates/baker --locked
export LIGHTBAKE_BINARY="$(command -v lightbake-native)"
npm ci && npm test && npm run build
npx playwright install chromium --only-shell
npm run lab
npm run demo
```

The lab generates a room and bakes it. To skip browser scoring, run `npm run fixture` before
`npm run demo`. The sliders control the sun path, direct and indirect solar gain together,
sky radiance, and two lamp circuits. The fixture source is [lab/fixture.mjs](lab/fixture.mjs).
Unit tests need neither Blender nor a browser.

## Bake a scene

```sh
node cli/main.mjs bake scene.glb --groups examples/groups.json --out out --size 1024 --samples 64
node cli/main.mjs validate out/manifest.json
```

The installed command is `lightbake`. Size and samples above are defaults. Use a fresh output
directory. Supply a glTF 2.0 file or GLB with static triangle surfaces in metres. The
[group list](examples/groups.json) is an array with unique IDs.

| Kind | Unit input |
| --- | --- |
| sky | Uniform white world with unit radiance |
| sun | Unit irradiance, Y-up direction toward the source |
| lamp | One or more Y-up points, power per point in Cycles units, optional linear RGB color |

Build the release binary for the target platform before invoking the CLI. The CLI normalizes
GLB or glTF input to an embedded GLB. The native reader resolves node transforms, base color
textures and normalized atlas coordinates, including TEXCOORD_1 without TEXCOORD_0.
Existing UVs must form one shared, non-overlapping atlas with padding. Missing UVs or repeated
placements trigger a full repack. The native skyline packer reserves four texels around each
chart. Always render the resulting `scene.glb`.

The [native tracer](PROVENANCE.md) shares paths between groups with receiver
color excluded. For each covered pixel, barycentric interpolation recovers a world position.
A Gaussian averages up to 16 nearest samples within 24 cm on the same plane. A ray lifted
5 mm off the surface rejects obstructed pairs. If that ray exits through a back face and
the reverse ray hits the same boundary, the buried sample takes its visible neighbor's
filtered value. Crowded corners search up to 64 candidates for this extension.
Four rounds of edge dilation fill gutters.
Rows start at v = 0. Half-float RGB passes through RGBE to basisu for UASTC HDR 4x4 KTX2
with Zstandard. Each file is named `<sha256>.ktx2`. The [schema](manifest.schema.json)
describes version 1. The runtime validator also checks unique IDs and nonzero sun vectors.

## Runtime

Serve the bundle and the two basis_transcoder files from three/examples/jsm/libs/basis.
Supply a directory URL ending in a slash. Use the same three.js installation for the renderer
and the loader.

```js
import { load, adapt } from "aich-lightbake";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";

const rig = await load(renderer, new URL("./out/", location.href), "./out/basis/");
const model = (await new GLTFLoader().parseAsync(rig.scene, "")).scene;
scene.add(model);
const restore = rig.apply(model);
rig.update({ sky: 1, sun: 1, direction: [1, 1, 0], lamps: { reading: 0.7 } });
renderer.render(scene, camera);
```

The loader verifies byte lengths and SHA-256 before parsing. The two closest sun directions
share intensity by inverse angular distance. Below the horizon solar gain becomes zero.
Omitted dimmers are off. Changed weights trigger additive GPU draws into one half-float target.
Standard and physical materials sample channel 1 with intensity π to compensate for diffuse
division by π. Disable duplicate scene lights and environment fill. Call `restore()` before
`rig.dispose()`. With tone mapping enabled, optional `adapt(renderer, scene, camera, dtSeconds)`
eases exposure toward middle grey using a small synchronous log-luminance readback.

## Measurement

The fixture has an east window, sofa, rug and two lamp circuits. Both [views](examples/views.json)
use the first sun, sky and both circuits at full strength. The dynamic comparison uses ambient fill,
a directional light and unshadowed point lights. Each frame is scaled to mean linear luminance 0.18,
mapped by x/(1+x) and converted to 8-bit sRGB. PSNR is 10 log10(255² / RGB MSE). SSIM uses display
luma, non-overlapping 8×8 blocks, population moments and constants 0.01 and 0.03 relative to white.

Run these commands after the setup above on a Linux CPU machine. Save the fast sheet before the
second run replaces it. Each run writes a sheet and `results.json` under `examples/out/`. The
bundle size counts only the manifest, scene GLB and six referenced KTX2 files.

```sh
npm run lab
cp examples/out/sheet.png examples/out/fast.png
npm run showcase
node lab/crops.mjs examples/out/fast.png examples/out/sheet.png
```

### Native bake comparison

Both views use 256-sample reference frames. Values within a pair follow view order.
The default camera integrates a 5×5 grid in linear light. Seam PSNR covers visible normal
discontinuities expanded by one pixel, with 7,605 and 9,915 pixels in the two masks.
The reference bake rows use the recorded seam-corrected results at revision `398029a`.
Measurements used eight threads on an 8-CPU Linux machine. Wall times exclude compression,
reference rendering and scoring. Load varied between runs.

| Bake | Size × samples | Seconds | PSNR (dB) | SSIM | Seam PSNR (dB) |
| --- | --- | ---: | --- | --- | --- |
| Reference | 256² × 16 | 1.88 | 34.188 / 34.791 | .877 / .904 | 30.16 / 30.92 |
| Native | 256² × 16 | 0.34 | 34.613 / 35.407 | .886 / .911 | 31.18 / 32.14 |
| Reference | 1024² × 256 | 364.63 | 38.094 / 37.993 | .918 / .938 | 34.27 / 34.20 |
| Native | 1024² × 256 | 41.78 | 38.102 / 38.121 | .918 / .937 | 34.19 / 34.33 |

Run `node lab/run.mjs --single` on the same bundle to reproduce the original centre-sample
comparison. Native fast PSNR was 33.77 / 33.92 dB with SSIM .875 / .898 and seam PSNR
28.11 / 27.89 dB. Native showcase PSNR was 36.70 / 35.83 dB with SSIM .907 / .925 and
seam PSNR 29.94 / 28.81 dB. The original comparison follows below.

### Historical reference bakes

Both bakes used version 5.2.6, seed 0 and eight CPU threads. Times include geometry,
packing, six diffuse passes and filtering. They exclude truth rendering, encoding and scoring.

| Atlas | Samples | Bake (s) | Bundle (bytes) |
| --- | ---: | ---: | ---: |
| 256² | 16 | 1.88 | 228,082 |
| 1024² | 256 | 364.63 | 2,474,918 |

The [measurements](lab/results.json) use the same 256-sample reference frames before and
after extension. The final sheet uses the second table. Each output pixel averages a 5×5 grid
of linear samples in both lighting paths to resolve subpixel cushion gaps. The mask uses native
resolution. All PSNR columns are in dB. Seam PSNR uses the same graded RGB error
restricted to visible folds and silhouettes. Mark both pixels of each horizontal or vertical
pair whose encoded view normals differ by at least 0.2 in Euclidean distance, then expand
one pixel in all directions. The masks cover 7,605 and 9,915 pixels respectively. Parallel
surfaces with identical normals can meet without triggering this mask.

### Single centre sample

| Bake | View | Dynamic | Before | After | Seam before | Seam after | SSIM after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 256² × 16 | 1 | 23.13 | 33.25 | 33.46 | 27.54 | 27.86 | 0.865 |
| 256² × 16 | 2 | 19.70 | 33.31 | 33.45 | 27.24 | 27.36 | 0.891 |
| 1024² × 256 | 1 | 23.13 | 36.64 | 36.92 | 29.99 | 30.61 | 0.910 |
| 1024² × 256 | 2 | 19.70 | 35.70 | 35.80 | 28.70 | 28.88 | 0.928 |

### 5×5 coverage

| Bake | View | Dynamic | Before | After | Seam before | Seam after | SSIM after |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 256² × 16 | 1 | 23.16 | 34.01 | 34.19 | 29.81 | 30.16 | 0.877 |
| 256² × 16 | 2 | 19.71 | 34.64 | 34.79 | 30.69 | 30.92 | 0.904 |
| 1024² × 256 | 1 | 23.16 | 38.06 | 38.09 | 34.17 | 34.27 | 0.918 |
| 1024² × 256 | 2 | 19.71 | 37.96 | 37.99 | 34.06 | 34.20 | 0.938 |

The lab now traces 256 reference samples at both settings. To reuse existing reference frames,
run `node lab/fixture.mjs --showcase --reuse-truth && node lab/run.mjs`. To compare the fast
native UV and RGBE digest across thread counts and architectures, run
`node lab/fixture.mjs --digest` after the release build. Run
`blender -b --python-exit-code 1 -P lab/lamp.py` for point-source calibration.

### Wall detail

![Path-traced reference, dynamic lighting and showcase bake](lab/sheet.png)

![Fast and showcase crops at twice native size](lab/crops.png)

With 16 paths per texel, sampling noise survives the world-space average as broad patches.
The Gaussian has a 10 cm standard deviation and a 24 cm cutoff. Its 16 nearest candidates
include points later rejected for orientation, plane distance or occlusion. At 256² the atlas
covered 29,596 texels, or 9.46 texels/m estimated as √(covered texels / total surface area).
At 1024² it covered 845,575 texels (50.56 texels/m). Median distance to the farthest accepted
neighbor fell from 14.45 to 4.64 cm. Median effective taps (1 / sum of squared normalized weights)
rose from 6.10 to 15.98. The showcase increases path count and density while retaining local
shadow detail. Both adaptive sampling and image denoising are disabled.

In separate 5.2.6 fast runs against 32-sample truth, bypassing the average reduced PSNR to
27.96/29.20 dB. Disabling four-pixel dilation reduced it to 27.42/28.39 dB. Keep both stages.
The [atlas and texel probes](docs/investigation-seams.md) show how covered samples
inside overlapping walls and beneath cushions entered bilinear reads. The corner regression
isolates this error with two planes and synthetic transport.

Maximum absolute half-float rounding error was below 0.00049 in both runs. Each KTX2 has one
level and the mixed half-float target uses linear sampling without mip generation. This avoids
averaging unrelated charts at coarse levels. Zstandard level 19 controls lossless compression.

## Limits

- The default scene is static. Freeze deformation and unpack compressed meshes before baking.
  Lines, points, skinning, morphs and extension-specific materials are outside this pipeline.
- The bake uses flat faces and nearest repeat sampling of PNG or JPEG textures. Transparency, emission,
  metallic reflections and normal maps are omitted from transport. Use diffuse opaque surfaces.
- Sparse sun directions crossfade shadows. Small charts can lose detail and low sample counts
  leave noise. More padding and resolution help with bleeding. Corner expansion increases GLB size.
- The lab measures one lighting state. It does not measure interpolation error between sun samples.
