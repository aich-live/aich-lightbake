#!/usr/bin/env bash
# Build the HDR encoder used by the installation check.
set -euo pipefail
cmake -S encoder -B encoder-build -DCMAKE_BUILD_TYPE=Release \
  -DBASISU_EXAMPLES=OFF -DBASISU_SSE=OFF
cmake --build encoder-build --config Release --target basisu --parallel 2
export PATH="$PWD/encoder/bin:$PATH"
bash scripts/smoke.sh "$PWD/packages"
