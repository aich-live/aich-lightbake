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

Unknown fields in the job, a group or `worldFilter` cause an error naming the field.
Each group may include an `id` string. The group order sets the output file numbers.

- Set `extras.lightbakeRole` on a mesh node or primitive. The primitive takes precedence.
  A `receiver` (default) gets atlas space and participates in transport. A `blocker`
  participates in shadows and diffuse bounces only. A `pass-through` surface is omitted.
- A `probe` receives light and uses the same atlas rules as a receiver. Each consecutive
  pair of triangles in the primitive forms one quad. Rays pass through it without
  reflecting. Every covered texel gets the mean of that quad's raw samples for each
  group. Neither smoothing pass reads or writes probe lighting.
- `fixedAtlas` requires TEXCOORD_1 on each receiver (float or normalized unsigned byte/short).
  UVs must lie in the unit square. Triangle interiors cannot overlap, even below texel scale.
  Shared edges are allowed, with 1e-6 of the atlas width for rounded corners. Degenerate UV triangles have no coverage. No uv.bin is generated.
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

## World-space filtering

Add `"worldFilter": {"radius": 0.3}` to the job to filter each group after smoothing.
The radius is a positive distance in metres. The filter uses texel centres across UV
charts. It averages lit neighbours closer than the radius with a Gaussian whose
standard deviation is half the radius. A lit texel has a self-weight of one.

A texel with light in any raw group counts as lit. An unlit texel can receive light
from neighbours but contributes none. With no eligible neighbours it keeps its value.

Face normals must have a dot product above 0.9. The second centre must be less than
2 cm from the plane of the first, in atlas index order. The segment between the
centres, lifted 2 cm along the first normal, must clear receivers and blockers.
A face too small to cover a texel centre keeps the samples of its clipped texels.

Texels inside another solid then take the values of the nearest texel outside every solid
on their plane, or on any face if their plane has none nearby, whatever `fillBuried` says.
Bilinear sampling would otherwise show them as a dark line along the joint. A texel is inside
if three of five lines through it leave a solid at both ends. An unlit texel is also inside if
one of five rays reaches the back of a face first. Solids need outward normals, and single sheets hide nothing that has light.

The baker grows an eight-texel margin after this pass. Omitting `worldFilter`
keeps the four-texel margin.

Two limits apply to `worldFilter`:

- Parallel surfaces closer than 2 cm count as one plane. A picture, rug or cabinet door a few
  millimetres off a larger surface blends with it: it can turn 10 to 30 % darker, with a dark halo around it.
- The fill for hidden texels has no distance limit when their own plane has no open texel.
  An unlit sealed room containing a single-sheet mesh can take light from outside it.

Omit `worldFilter` and raise `samples` where these cases matter.
