#!/usr/bin/env bash
# Compare the world-space filter with its stored figures in all scenes, or in the named ones.
# With --record, measure the current filter and replace the stored figures.
#   scripts/filter-scenes.sh [--record | scene ...]
set -euo pipefail
cd "$(dirname "$0")/.."
name=full_set
if [[ ${1:-} == --record ]]; then
  name=record
  shift
  export FILTER_SCENES_RECORD=$PWD/crates/baker/tests/filter/reference.tsv
fi
FILTER_SCENES="$*" cargo test --locked --release --test filter -- \
  --exact "$name" --ignored --nocapture
