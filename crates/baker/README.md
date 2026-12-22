# lightbake-native

CPU lightmap baker for the internal job format of the `aich-lightbake` CLI.
Licensed under MIT OR Apache-2.0.

Install the same version as the CLI and select the executable in the calling shell.

```sh
cargo install lightbake-native --locked
lightbake-native --version
export LIGHTBAKE_BINARY="$(command -v lightbake-native)"
```

The executable accepts one job directory containing a prepared `input.glb` and
`job.json`. The CLI prepares those inputs, applies generated UVs and encodes
the resulting HDR atlases with `basisu`.

## Prepared scene jobs

Call `lightbake_native::bake` or the native executable with a fresh directory.
The following job preserves UVs and writes direct lighting to `0.hdr` and `1.hdr`.

```json
{
  "size": 1024, "samples": 256, "threads": 2,
  "fixedAtlas": true, "maxBounces": 0,
  "groups": [
    {"kind": "sky", "profile": [[-1, 0], [0, 0], [1, 1]]},
    {"kind": "sky", "profile": [[0, 1], [1, 0]]}
  ]
}
```

- Set `extras.lightbakeRole` on a mesh node or primitive. The primitive takes precedence.
  A `receiver` (default) gets atlas space and participates in transport. A `blocker`
  participates in shadows and diffuse bounces only. A `pass-through` surface is omitted.
- `fixedAtlas` requires TEXCOORD_1 on each receiver (float or normalized unsigned byte/short).
  UVs must lie in the unit square. Triangle interiors cannot overlap, even below texel scale.
  Shared edges are allowed. Degenerate UV triangles have no coverage. No uv.bin is generated.
  By default a missing receiver set triggers packing of all receivers in traversal order.
- `zeroBuried` defaults to `false`, preserving the CLI's donor fill for bilinear sampling.
  Set it to `true` for consumers that treat lit texels as valid world-space samples.
  All groups then write black wherever the filter would copy a nearby coplanar texel
  across a single back-facing boundary. This local test does not classify solid interiors
  without a donor. Covered texels keep their place during padding, so their padding is black too.
  Use it with closed solids. The test probes 5 mm above the texel's centre, so it also clears texels
  beside the back of a single sheet, in gaps narrower than 5 mm and where only the centre is buried.
  Texels under covers thinner than 5 mm can stay lit.
- EXT_mesh_gpu_instancing applies local translation, rotation and scale beneath the node transform.
  Multiple placements sharing one primitive may block light. Give each receiving placement
  a separate primitive with unique UVs. Errors use zero-based node and primitive indices.
- Each sky profile lists strictly increasing pairs of direction Y in [-1,1] and nonnegative
  linear radiance. Values interpolate linearly and clamp to the first and last samples.
  Omitting the profile gives unit radiance. All groups share the same paths.
  `maxBounces` defaults to four diffuse reflections after the receiver. Zero keeps direct light only.
- For a white unit-irradiance sun with its primary contribution supplied at runtime,
  use `{"kind":"sun","direction":[0.35,1.6,1],"indirectOnly":true}`.
  The direction points toward the sun. This pass is black at zero bounces.
  Omitting `indirectOnly` includes direct sun. Profiled skies receive both direct
  and reflected light and use the clipped receiver footprint for shared paths.
