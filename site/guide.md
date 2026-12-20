# Guide

## Bake once

Prepare a static glTF 2.0 scene in metres. Use Y up. Supply a shared, padded, non-overlapping
TEXCOORD_1 atlas or let the baker repack missing UVs and repeated placements.
Always render the output scene because its UVs can differ from the input.

Define each source in the [group list](https://github.com/aich-live/aich-lightbake/blob/main/examples/groups.json).
A white sky supplies unit radiance. A sun supplies unit irradiance along a direction toward the source.
Each lamp point receives the full group power in Cycles units. Its optional colour is linear RGB.

<!--@include: ../README.md#cli-->

## Mix in the browser

Serve the bundle over HTTPS or localhost. Copy the two basis_transcoder files from
`three/examples/jsm/libs/basis` to the transcoder directory. Use one three.js installation.
Parse the returned scene with GLTFLoader.parseAsync, attach the lightmap with apply and call update
before rendering. Disable duplicate scene lights and environment fill.

Each group has one UASTC HDR 4×4 KTX2 map with Zstandard compression.
The mixer accumulates active maps into a half-float target when gains change.
Channel 1 samples that target at intensity π to compensate for diffuse division by π.
Restore materials before disposing of the rig.

<!--@include: ../README.md#limits-->

<!--@include: ../README.md#sources-->
