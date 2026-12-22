# Changelog

## Unreleased

- Bake indirect light for skies with a brightness profile, and suns without their direct part.
- Add `fillBuried` to prepared jobs. When `false`, texels buried in another solid keep their own estimate
  instead of a neighbour's light. The default output does not change.

## 0.1.2

- Document the CLI and three.js runtime with executable examples and an interactive room.
- Link all platform packages to the documentation and include npm archives in release checksums.
- Keep the native baking algorithm and bundle format unchanged.
