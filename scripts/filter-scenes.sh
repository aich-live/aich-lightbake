#!/usr/bin/env bash
# Compare the world-space filter with its stored figures in all scenes, or in the named ones.
# With --record, measure the current filter and replace the stored figures.
# With --shade, measure shaded strips at three radii and atlas widths without recording.
#   scripts/filter-scenes.sh [--record | --shade] [scene ...]
set -euo pipefail
cd "$(dirname "$0")/.."
name=full_set
if [[ ${1:-} == --record ]]; then
  name=record
  shift
  export FILTER_SCENES_RECORD=$PWD/crates/baker/tests/filter/reference.tsv
elif [[ ${1:-} == --shade ]]; then
  name=shaded_strips
  shift
  for scene in "$@"; do
    case "$scene" in
      terrace15|finish10|plain) ;;
      *) echo "Expected terrace15, finish10 or plain, got $scene" >&2; exit 2 ;;
    esac
  done
fi
FILTER_SCENES="$*" cargo test --locked --release --test filter -- \
  --exact "$name" --ignored --nocapture
