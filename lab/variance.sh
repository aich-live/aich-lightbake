#!/usr/bin/env bash
# Compare the native baker against the fixed daylight renders.
# Usage: variance.sh <prepared fixture directory holding input.glb and job.json>
set -euo pipefail
fixture=$1
work=${LAB_WORK:?set LAB_WORK to the experiment root}
python=$HOME/blender-5.2.2/5.2/python/bin/python3.13
out=$(mktemp -d "$work/variance.XXXXXXXX")
echo "Output $out"
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
"$python" -c 'import numpy'
nice -n 15 cargo build --release --locked -j 2
binary=${CARGO_TARGET_DIR:-target}/release/lightbake-native
mkdir "$out/fixture"
cp "$fixture"/{input.glb,job.json} "$out/fixture/"
for threads in 1 2; do
    sed -i "s/\"threads\":[12]/\"threads\":$threads/" "$out/fixture/job.json"
    "$binary" "$out/fixture"
    digest=$(cat "$out/fixture/uv.bin" "$out"/fixture/{0..5}.hdr | sha256sum | cut -c1-64)
    echo "fixture $threads $digest"
    test "$digest" = a6fb531d6d826bd0e4520d6b9aed891cbd04cefdaf775b64c1d7b3774a006835
done
nice -n 15 "$python" -u lab/daylight.py "$work" "$out" "$binary"
