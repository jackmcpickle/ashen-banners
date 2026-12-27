#!/bin/sh
# fallback.sh BINARY OUTDIR: draws the river as this GPU does by itself and as one that isn't Apple's own must,
# and fails if the two differ. A virtual GPU may claim a feature and draw it wrongly, which nothing else shows.
[ $# -eq 2 ] || { echo "usage: sh tools/fallback.sh BINARY OUTDIR" >&2; exit 2; }
bin=$1; out=$2; mkdir -p "$out"
river() { env "$@" ASHEN_AT=30 ASHEN_X=62 ASHEN_Y=98 ASHEN_YAW=-0.785 ASHEN_SHOT="$shot" "$bin"; }
# With ASHEN_FALLBACK=1 set for the whole job, both are drawn that way, and agree.
shot=$out/river.png; river || exit 1
shot=$out/river-fallback.png; river ASHEN_FALLBACK=1 || exit 1
blood run tools.golden.main -- "$out/river.png" "$out/river-fallback.png" && exit 0
echo "The river differs with and without ASHEN_FALLBACK=1, or couldn't be compared. If river.png is the wrong one," >&2
echo "this GPU claims a feature it can't draw with: set ASHEN_FALLBACK=1 for the whole job." >&2
exit 1
