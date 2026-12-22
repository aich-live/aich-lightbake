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
- `fillBuried` defaults to `true`: a texel whose centre is buried in another solid takes the light of a
  nearby coplanar texel, so bilinear sampling shows no dark seam. Set it to `false` for consumers that
  treat lit texels as valid world-space samples. Each texel then
  keeps its own filtered estimate. Fully covered texels are dark but can pick up some light from partly
  exposed neighbours. A buried centre gets no primary sun. With a profiled sky or zero bounces, a texel
  that is partly exposed gets the light of its exposed part.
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
