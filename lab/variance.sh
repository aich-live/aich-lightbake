#!/usr/bin/env bash
# Compare both native revisions against the fixed daylight renders on ucloud-bkk.
set -euo pipefail
git rev-parse HEAD || echo "Git metadata unavailable" >&2
work=$HOME/rattle-work
out=$(mktemp -d "$work/variance.XXXXXXXX")
echo "Output $out"
export OPENBLAS_NUM_THREADS=1 OMP_NUM_THREADS=1
nice -n 15 cargo build --release --locked -j 2
target=${CARGO_TARGET_DIR:-target}
export LIGHTBAKE_BINARY="$target/release/lightbake-native"
export LIGHTBAKE_FIXTURE_DIR="$out/fixture"
if [[ ! -d node_modules/three || ! -d node_modules/@gltf-transform/core ]]; then
    npm ci --ignore-scripts --omit=optional --no-audit --no-fund
fi
nice -n 15 node lab/fixture.mjs --digest --two-threads

# Separate profile keeps the baseline out of the release binary's cache slot.
baseline=ee48b1c58b44bb150f49fd6f2ec0e990493ce2a4
before=()
if git cat-file -e "$baseline^{commit}" 2>/dev/null; then
    mkdir "$out/base"
    git archive "$baseline" Cargo.toml Cargo.lock crates/baker | tar -x -C "$out/base"
    nice -n 15 cargo build --locked -j 2 --manifest-path "$out/base/Cargo.toml" \
        --config 'profile.baseline.inherits="release"' --profile baseline
    before=("${CARGO_TARGET_DIR:-$out/base/target}/baseline/lightbake-native")
else
    echo "Baseline $baseline absent from checkout, before timing unavailable" >&2
fi
nice -n 15 python3 -u lab/daylight.py "$work" "$out" "$LIGHTBAKE_BINARY" "${before[@]}"
