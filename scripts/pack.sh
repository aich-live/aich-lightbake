#!/usr/bin/env bash
# Stage only the published files. Keep native build products outside source packages.
set -euo pipefail
target=${1:?expected platform}
binary=${2:?expected native executable}
output=${3:?expected absolute output directory}
source_dir=${4:?expected verified encoder source directory}
stage=$(mktemp -d)
mkdir -p "$stage/main" "$stage/native" "$output"
cp -R package.json dist cli manifest.schema.json LICENSE-* README.md "$stage/main/"
cp "npm/$target/package.json" LICENSE-* "$stage/native/"
ext=
if [[ $target == win32-* ]]; then ext=.exe; fi
cp "$binary" "$stage/native/lightbake-native$ext"
cp "$source_dir/bin/basisu$ext" "$stage/native/"
chmod +x "$stage/native/lightbake-native$ext" "$stage/native/basisu$ext"
licenses="$stage/native/licenses/basisu"
mkdir -p "$licenses/zstd"
cp -R "$source_dir"/{LICENSE,NOTICE,LICENSES} "$licenses/"
cp "$source_dir/zstd/LICENSE" "$licenses/zstd/"
if [[ -z ${GITHUB_ACTIONS:-} ]]; then
  security-guard artifact "$stage" --repo "$PWD"
fi
for package in native main; do
  (cd "$stage/$package" && npm pack --silent --pack-destination "$output")
done
