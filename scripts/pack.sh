#!/usr/bin/env bash
# Stage only the published files. Keep native build products outside source packages.
set -euo pipefail
target=${1:?expected platform}
binary=${2:?expected native executable}
output=${3:?expected absolute output directory}
stage=$(mktemp -d)
mkdir -p "$stage/main" "$stage/native" "$output"
cp -R package.json dist cli manifest.schema.json LICENSE-* README.md "$stage/main/"
cp "npm/$target/package.json" LICENSE-* "$stage/native/"
exe=lightbake-native
if [[ $target == win32-* ]]; then exe+=.exe; fi
cp "$binary" "$stage/native/$exe"
chmod +x "$stage/native/$exe"
if [[ -z ${GITHUB_ACTIONS:-} ]]; then
  security-guard artifact "$stage" --repo "$PWD"
fi
for package in native main; do
  (cd "$stage/$package" && npm pack --silent --pack-destination "$output")
done
