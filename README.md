# aich-lightbake

Bake static diffuse global illumination for three.js and vary the lighting at runtime.
Licensed under MIT OR Apache-2.0. See [MIT](LICENSE-MIT) and [Apache-2.0](LICENSE-APACHE).

## Run the room

Use Node 22.18 or later, Blender with Cycles and NumPy, and an HDR-capable basisu on PATH.
Supported Blender range is 4.3.2 through 5.2.x. Endpoint tests use 4.3.2 and 5.2.6 LTS.
The browser needs WebGL 2, half-float render targets, Web Crypto and worker support.

```sh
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

The direct accessor reader handles normalized UVs and world transforms. Blender's glTF
importer can drop TEXCOORD_1 when TEXCOORD_0 is absent. Existing UVs must form one shared,
non-overlapping atlas with padding. Missing UVs or repeated placements trigger a full repack.
Blender Lightmap Pack runs on the joined world-space triangles and ships with Blender, so the
bake needs no additional native unwrap dependency. Expanding indexed corners lets the new
UVs split across seams. Always render the resulting `scene.glb`.

Cycles traces direct and indirect diffuse light separately for each group with receiver
color excluded. For each covered pixel, barycentric interpolation recovers a world position.
A Gaussian averages up to 16 nearest samples within 24 cm on the same plane. A ray lifted
5 mm off the surface rejects obstructed pairs. Four rounds of edge dilation fill gutters.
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

### Fixture results

All runs used seed 0, eight threads on a shared 8-CPU Linux machine, basisu 2.50 and three.js r187.
Bake time covers geometry, packing, six diffuse passes and filtering. It excludes reference rendering,
encoding and browser scoring. CPU contention varied between runs.

| Blender | Atlas | Samples | Bake (s) | Bundle (bytes) |
| --- | ---: | ---: | ---: | ---: |
| 4.3.2 | 256² | 16 | 4.85 | 219,536 |
| 5.2.6 | 256² | 16 | 3.97 | 222,764 |
| 5.2.6 | 256² | 256 | 50.44 | 222,966 |
| 5.2.6 | 1024² | 256 | 937.15 | 2,457,687 |

The [measurements](lab/results.json) below use the same 256-sample path-traced frames for all
three 5.2.6 bakes. The contact sheet shows the showcase run. Increasing samples alone improved
PSNR by 1.84 and 1.21 dB. Increasing resolution at 256 samples added 1.56 and 1.18 dB.

| 256-sample truth | View | Dynamic dB | Baked dB | Dynamic SSIM | Baked SSIM |
| --- | ---: | ---: | ---: | ---: | ---: |
| 256² × 16 | 1 | 23.13 | 33.25 | 0.858 | 0.863 |
| 256² × 16 | 2 | 19.70 | 33.31 | 0.848 | 0.889 |
| 256² × 256 | 1 | 23.13 | 35.08 | 0.858 | 0.890 |
| 256² × 256 | 2 | 19.70 | 34.52 | 0.848 | 0.911 |
| 1024² × 256 | 1 | 23.13 | 36.64 | 0.858 | 0.907 |
| 1024² × 256 | 2 | 19.70 | 35.70 | 0.848 | 0.926 |

The CLI traces at least 32 reference samples, increasing to the bake sample count above 32.
For the sample control, run the fixture CLI with `--size 256 --samples 256` and the same views.
To rescore the fast bundle, save a copy of its output directory, replace its two `.f32` files
with the showcase references, set `referenceSamples` to 256 in its `bake.json` and run
`node lab/run.mjs` with that directory at `examples/out/`.

For comparison with the original 32-sample reference, the 4.3.2 rerun reproduced the published
bundle size and scores. On 5.2.6 the showcase scored 30.07 and 31.03 dB against 32-sample truth.

| 32-sample truth | View | Dynamic dB | Baked dB | Dynamic SSIM | Baked SSIM |
| --- | ---: | ---: | ---: | ---: | ---: |
| 4.3.2 fast | 1 | 22.39 | 29.17 | 0.535 | 0.559 |
| 4.3.2 fast | 2 | 19.40 | 30.19 | 0.605 | 0.659 |
| 5.2.6 fast | 1 | 22.39 | 29.08 | 0.535 | 0.559 |
| 5.2.6 fast | 2 | 19.40 | 30.06 | 0.605 | 0.657 |
| 5.2.6 showcase | 1 | 22.39 | 30.07 | 0.535 | 0.580 |
| 5.2.6 showcase | 2 | 19.40 | 31.03 | 0.605 | 0.676 |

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
The pack requests up to three pixels of margin per chart. Thin dark lines remain at some
wall joints. Increasing UASTC HDR 4×4 effort from default 1 to 3 gave only 29.10/30.08 dB
and increased the bundle to 236,008 bytes, so the showcase retains default effort.

Maximum absolute half-float rounding error was below 0.00049 in both runs. Each KTX2 has one
level and the mixed half-float target uses linear sampling without mip generation. This avoids
averaging unrelated charts at coarse levels. Zstandard level 19 controls lossless compression.

## Limits

- The default scene is static. Freeze deformation and unpack compressed meshes before baking.
  Lines, points, skinning, morphs and extension-specific materials are outside this pipeline.
- The bake uses flat faces and base color factors. Texture variation, transparency, emission,
  metallic reflections and normal maps are omitted from transport. Use diffuse opaque surfaces.
- Sparse sun directions crossfade shadows. Small charts can lose detail and low sample counts
  leave noise. More padding and resolution help with bleeding. Corner expansion increases GLB size.
- The lab measures one lighting state. It does not measure interpolation error between sun samples.
