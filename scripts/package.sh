#!/usr/bin/env bash
# Build and test both tarballs in the target runtime.
set -euo pipefail
source_dir=$(bash scripts/encoder.sh "$PLATFORM")
bash scripts/pack.sh "$PLATFORM" "$LIGHTBAKE_BINARY" "$PWD/packages" "$source_dir"
wc -c packages/*.tgz
bash scripts/smoke.sh "$PWD/packages"
