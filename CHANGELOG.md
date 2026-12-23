# Changelog

## Unreleased

- Report unknown fields by name in prepared jobs and light groups.
- Bake invisible `probe` quads with one mean light value per quad and group.
- Add optional `worldFilter` to prepared jobs. It averages nearby coplanar samples after smoothing
  and grows the atlas margin to eight texels.
- With `worldFilter`, texels inside another solid take the values of the nearest texel outside,
  on the same plane if there is one. This removes most dark lines where two solids meet.
- Allow receiver UV triangles to overlap by 1e-6 of the atlas width at rounded corners.
- Bake indirect light for skies with a brightness profile, and suns without their direct part.
- Add `fillBuried` to prepared jobs. When `false`, texels buried in another solid keep their own estimate
  instead of a neighbour's light. The default output does not change.

## 0.1.2

- Document the CLI and three.js runtime with executable examples and an interactive room.
- Link all platform packages to the documentation and include npm archives in release checksums.
- Keep the native baking algorithm and bundle format unchanged.
