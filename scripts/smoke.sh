#!/usr/bin/env bash
# Exercise the installed CLI without the checkout or a binary override.
# Optionally compare the digest fixture against an absolute reference encoder.
set -euo pipefail
packages=${1:?expected absolute tarball directory}
fixture=$PWD/examples
project=$(mktemp -d)
unset LIGHTBAKE_BINARY LIGHTBAKE_BASISU
cd "$project"
echo '{"private":true}' > package.json
npm install --no-audit --no-fund "$packages"/*.tgz
for file in LICENSE NOTICE LICENSES/MIT.txt LICENSES/BSD-3-clause.txt zstd/LICENSE; do
  test -s node_modules/aich-lightbake-*/licenses/basisu/"$file"
done
if [[ $OSTYPE == darwin* ]]; then
  mkdir tools
  for tool in node npm npx; do
    ln -s "$(command -v "$tool")" "tools/$tool"
  done
  export PATH="$project/tools:/usr/bin:/bin"
fi
if command -v basisu; then
  echo "Smoke test requires a PATH without basisu" >&2
  exit 1
fi
node --input-type=module -e '
  import { encoder } from "./node_modules/aich-lightbake/cli/native.mjs";
  import { isAbsolute } from "node:path";
  if (!isAbsolute(encoder("missing-encoder"))) throw Error("Expected packaged encoder");
'
npx --no-install lightbake bake "$fixture/out/room.glb" --groups "$fixture/groups.json" \
  --out out --size 256 --samples 16
npx --no-install lightbake validate out/manifest.json
if [[ -n ${2:-} ]]; then
  count=$(node -p 'require("./out/manifest.json").groups.length')
  for ((i=0; i<count; i++)); do
    "$2" -hdr -no_multithreading -ktx2_zstandard_level 19 "$fixture/out/$i.hdr" \
      -output_file "$i.ktx2"
    hash=$(node -p "require('./out/manifest.json').groups[$i].sha256")
    cmp "$i.ktx2" "out/$hash.ktx2"
    echo "Matched group $i $hash"
  done
fi
