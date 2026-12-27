#!/bin/sh
# bots.sh [matches-per-seed-block]: plays bot matches on four cores and fails on a stalemate, a
# lopsided map, or a simulation too slow for its 1/60 s step.
set -e
n=${1:-10}; mkdir -p build
blood pkg fetch
blood build --release --opt 3 --lto full headless.main -o build/headless
pids=""
for s in 1000 2000 3000 4000; do ./build/headless "$n" $s > build/bots$s.txt & pids="$pids $!"; done
for p in $pids; do wait "$p"; done
cat build/bots?000.txt | awk '
  /^seed/ { games++; if ($0 ~ /nobody/) stuck++; for (i = 1; i <= NF; i++) if ($i == "us/step") { if ($(i-1) > slow) slow = $(i-1) } }
  /^Jade won/ { jade += $3 }
  END {
    printf "%d matches, Jade won %d, %d stalemates, slowest average step %d us\n", games, jade, stuck, slow
    if (!games || stuck || slow > 1000) exit 1
    # Four standard deviations either side of even.
    d = jade - games / 2; if (d * d > 4 * games) exit 1
  }'
