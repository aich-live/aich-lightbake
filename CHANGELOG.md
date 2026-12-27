# Changelog

## 0.2.1 (2026-12-27)

- Keep a sealed room dark when it contains a single sheet. If a back face is the only
  evidence that a dark texel is hidden, `worldFilter` can copy light only from within three
  local texel widths. The search inside confirmed solids is unchanged.
- Compare the filter in twelve scenes at two atlas resolutions. Thin parts and shaded
  strips still have the limitations described in the
  [scene measurements](https://github.com/aich-live/aich-lightbake/blob/v0.2.1/docs/filter-scenes.md).

## 0.2.0

- Report unknown fields by name in prepared jobs and light groups.
- Bake invisible `probe` quads with one mean light value per quad and group.
- Add optional `worldFilter` to prepared jobs. It averages nearby coplanar samples after smoothing
  and grows the atlas margin to eight texels.
- With `worldFilter`, texels inside another solid take the values of the nearest texel outside,
  on the same plane if there is one. This removes most dark lines where two solids meet.
  Pictures, rugs and other parts closer than 2 cm to a parallel surface blend with it. See the limits
  in the [baker's README](https://github.com/aich-live/aich-lightbake/blob/main/crates/baker/README.md).
- Allow receiver UV triangles to overlap by 1e-6 of the atlas width at rounded corners.
- Bake indirect light for skies with a brightness profile, and suns without their direct part.
- Add `fillBuried` to prepared jobs. When `false`, texels buried in another solid keep their own estimate
  instead of a neighbour's light. The default output does not change.

## 0.1.2 (not released separately)

- Document the CLI and three.js runtime with executable examples and an interactive room.
- Link all platform packages to the documentation and include npm archives in release checksums.
- Keep the native baking algorithm and bundle format unchanged.
