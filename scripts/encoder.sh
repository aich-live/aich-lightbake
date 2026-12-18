#!/usr/bin/env bash
# Verify the release before extracting or running its build system.
# The optional archive argument supports offline builds.
set -euo pipefail
target=${1:?expected platform}
work=$(mktemp -d)
archive=${2:-$work/source.tar.gz}
tag=v2_50
expected=216e49e1f4213d4bfa4afaa07527e16bac28533dddd444197d3aa19230ac130c
if [[ -z ${2:-} ]]; then
  curl --fail --location --retry 3 -o "$archive" \
    "https://codeload.github.com/BinomialLLC/basis_universal/tar.gz/refs/tags/$tag"
fi
actual=$(node -e '
  const hash = require("node:crypto").createHash("sha256");
  process.stdin.on("data", chunk => hash.update(chunk));
  process.stdin.on("end", () => console.log(hash.digest("hex")));
' < "$archive")
if [[ "$actual" != "$expected" ]]; then
  echo "Unexpected encoder SHA-256: $actual" >&2
  exit 1
fi
echo "Verified $tag SHA-256 $actual" >&2
tar -xzf "$archive" -C "$work"
source_dir="$work/basis_universal-${tag#v}"
static=OFF
if [[ $target == linux-* ]]; then
  static=ON
fi
cmake -S "$source_dir" -B "$work/build" -DCMAKE_BUILD_TYPE=Release \
  -DCMAKE_MSVC_RUNTIME_LIBRARY=MultiThreaded \
  -DBASISU_EXAMPLES=OFF -DBASISU_SSE=OFF -DBASISU_ZSTD=ON -DBASISU_STATIC="$static" >&2
cmake --build "$work/build" --config Release --target basisu --parallel 2 >&2
echo "$source_dir"
