# Changelog

## Unreleased

- Bake indirect light for skies with a brightness profile, and suns without their direct part.
- Add `zeroBuried` to prepared jobs. Texels buried in another solid stay black instead of taking a
  neighbour's light. The default output does not change.

## 0.1.2

- Document the CLI and three.js runtime with executable examples and an interactive room.
- Link all platform packages to the documentation and include npm archives in release checksums.
- Keep the native baking algorithm and bundle format unchanged.
