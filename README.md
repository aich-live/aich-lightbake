# aich-lightbake

Bake static diffuse global illumination for three.js and vary the lighting at runtime.
Licensed under MIT OR Apache-2.0. See [MIT](LICENSE-MIT) and [Apache-2.0](LICENSE-APACHE).

## Run the room

Use Node 22.18 or later, Blender with Cycles and NumPy, and an HDR-capable basisu on PATH.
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

The room has an east window, sofa, rug and two circuits. Six 256² passes use 16 samples per
texel. The two [views](examples/views.json) use the first sun, sky and both circuits at full
strength. Cycles traces 32 samples per pixel. The dynamic comparison uses uniform ambient fill,
a directional light and unshadowed point lights. Each image is scaled to mean linear luminance
0.18, mapped by x/(1+x), then converted to 8-bit sRGB. PSNR is 10 log10(255² / RGB MSE).
The lab prints scores and sizes and writes `examples/out/sheet.png` with columns for Cycles,
dynamic lighting and baked lighting.

### Fixture results

Cycles 4.3.2, CPU rendering, three.js r187. The six diffuse bakes including geometry preparation
and filtering took 22.78 s. The complete fixture CLI run including reference renders and encoding
took 71.19 s.

| Camera | Dynamic PSNR (dB) | Baked PSNR (dB) | Gain (dB) |
| --- | ---: | ---: | ---: |
| 1 | 22.39 | 28.49 | 6.10 |
| 2 | 19.40 | 29.43 | 10.03 |

| Asset | Bytes |
| --- | ---: |
| Sky | 32,927 |
| Early sun | 30,678 |
| High sun | 33,429 |
| Late sun | 31,214 |
| Reading | 28,315 |
| Pendants | 28,228 |
| **Six KTX2 files** | **184,791** |
| Manifest | 1,796 |
| Scene GLB | 49,248 |
| **Complete bundle with scene** | **235,835** |

## Limits

- The default scene is static. Freeze deformation and unpack compressed meshes before baking.
  Lines, points, skinning, morphs and extension-specific materials are outside this pipeline.
- The bake uses flat faces and base color factors. Texture variation, transparency, emission,
  metallic reflections and normal maps are omitted from transport. Use diffuse opaque surfaces.
- Sparse sun directions crossfade shadows. Small charts can lose detail and low sample counts
  leave noise. More padding and resolution help with bleeding. Corner expansion increases GLB size.
- The lab measures one lighting state. It does not measure interpolation error between sun samples.
