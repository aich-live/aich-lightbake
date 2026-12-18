#!/usr/bin/env bash
# Exercise the installed CLI without the checkout or a binary override.
# The digest fixture writes the room before checking native output.
set -euo pipefail
packages=${1:?expected absolute tarball directory}
fixture=$PWD/examples
project=$(mktemp -d)
unset LIGHTBAKE_BINARY
cd "$project"
echo '{"private":true}' > package.json
npm install --no-audit --no-fund "$packages"/*.tgz
npx --no-install lightbake bake "$fixture/out/room.glb" --groups "$fixture/groups.json" \
  --out out --size 256 --samples 16
npx --no-install lightbake validate out/manifest.json
