#!/usr/bin/env bash
# Serial CPU reference sweep. Refuse to replace an earlier render.
set -euo pipefail
git rev-parse HEAD
work=${LAB_WORK:?set LAB_WORK to the experiment root}
install=$HOME/blender-5.2.2
export LD_LIBRARY_PATH=$install/deps/usr/lib/x86_64-linux-gnu
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
for slug in backyard-cottage brick-family-house-with-garage; do
    for seed in 0 1; do
        out=$work/daylight/$slug/$seed
        mkdir -p "$(dirname "$out")"
        mkdir "$out"
        nice -n 15 "$install/blender" -b -t 2 --python-exit-code 1 -P lab/daylight_reference.py \
            -- "$work/inputs/$slug" "$out" "$seed" 2>&1 | tee "$out/log"
        sha256sum "$out"/*.f16
    done
done
