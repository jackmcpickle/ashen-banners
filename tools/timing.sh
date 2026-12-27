#!/bin/sh
# timing.sh NEW [OLD]: GPU time of six fixed views at two sizes, on this Mac, in one or two minutes.
#
# NEW and OLD are built games, such as build/ashen. With both, they take turns, so that whatever else the
# Mac is doing falls on both alike. Each figure is a median over many drawings of one still frame; the
# table gives the lowest and the middle of the rounds. The lowest is the one to compare when others are
# using the GPU. A row marked ? moved about too much to trust.
#
# ROUNDS=n (3) and FRAMES=n (16) trade time for certainty.
[ $# -ge 1 ] && [ $# -le 2 ] || { echo "usage: sh tools/timing.sh NEW [OLD]" >&2; exit 2; }
rounds=${ROUNDS:-3}; frames=${FRAMES:-16}
tmp=$(mktemp -d) || exit 1
trap 'rm -rf "$tmp"' EXIT

# A game reads its assets from the folder it's run in: its own project's, if it's in one, or this one.
home_of() {
  up=$(cd "$(dirname "$1")/.." && pwd) || return 1
  if [ -f "$up/assets/font.txt" ]; then echo "$up"; else pwd; fi
}

# once NAME BINARY VIEW SIZE SETTINGS...: adds one figure to the list
once() {
  name=$1; bin=$2; view=$3; size=$4; shift 4
  ms=$(cd "$(home_of "$bin")" && env "$@" ASHEN_PIXELS="$size" ASHEN_TIME="$frames" ASHEN_STAGES=0 ASHEN_SHOT="$tmp/shot.png" "$bin" 2>&1 |
    sed -n 's/^gpu ms: median \([0-9.]*\).*/\1/p')
  [ -n "$ms" ] || { echo "timing: $bin printed no GPU time for $view" >&2; exit 1; }
  echo "$view $size $name $ms" >> "$tmp/figures"
}

views() {
  for size in 1280x720 2560x1600; do
    once "$1" "$2" bridge-fight "$size" ASHEN_AT=57 ASHEN_X=108 ASHEN_Y=108 ASHEN_YAW=0.785 || return 1
    once "$1" "$2" forest "$size" ASHEN_AT=30 ASHEN_X=40 ASHEN_Y=60 ASHEN_YAW=0.785 ASHEN_PITCH=0.25 || return 1
    once "$1" "$2" pass-gate "$size" ASHEN_AT=30 ASHEN_X=42 ASHEN_Y=42 ASHEN_YAW=-2.356 || return 1
    once "$1" "$2" temple "$size" ASHEN_AT=30 ASHEN_X=30 ASHEN_Y=30 ASHEN_YAW=-2.356 || return 1
    once "$1" "$2" temple-out "$size" ASHEN_AT=30 ASHEN_X=24 ASHEN_Y=24 ASHEN_YAW=0.785 || return 1
    once "$1" "$2" six-furies "$size" ASHEN_AT=60 ASHEN_X=104 ASHEN_Y=104 ASHEN_YAW=0.785 ASHEN_ALL=1 ASHEN_FURY=3 ASHEN_SINCE=0.6 || return 1
  done
}

# Full paths, as each game is run in its own folder.
full() { echo "$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"; }
new=$(full "$1"); old=${2:+$(full "$2")}
for bin in "$new" ${old:+"$old"}; do [ -x "$bin" ] || { echo "timing: no game at $bin" >&2; exit 2; }; done

n=0
while [ $n -lt "$rounds" ]; do
  if [ -n "$old" ]; then views old "$old" || exit 1; fi
  views new "$new" || exit 1
  n=$((n + 1))
done

load=$(sysctl -n vm.loadavg | tr -d '{}' | awk '{ print $1 }')
sort -k1,1 -k2,2 -k3,3 -k4,4n "$tmp/figures" | awk -v load="$load" -v cores="$(sysctl -n hw.ncpu)" -v both="${old:+1}" '
  function flush() {
    if (!n) return
    row = view " " size; if (!(row in seen)) { seen[row] = 1; order[++rows] = row }
    low[row, name] = v[1]; mid[row, name] = v[int(n / 2) + 1]
    if (mid[row, name] > v[1] * 1.08) { shaky[row] = 1; bad++ }
    total++; n = 0
  }
  { if ($1 != view || $2 != size || $3 != name) { flush(); view = $1; size = $2; name = $3 } v[++n] = $4 }
  END {
    flush()
    if (both) printf "%-13s %-10s %15s %15s %8s\n", "GPU ms", "", "old low/median", "new low/median", "low +/-"
    else printf "%-13s %-10s %15s\n", "GPU ms", "", "low/median"
    for (k = 1; k <= rows; k++) {
      split(order[k], p, " ")
      printf "%-13s %-10s", p[1], p[2]
      if (both) printf " %7.2f %7.2f", low[order[k], "old"], mid[order[k], "old"]
      printf " %7.2f %7.2f", low[order[k], "new"], mid[order[k], "new"]
      if (both) printf " %+8.2f", low[order[k], "new"] - low[order[k], "old"]
      print shaky[order[k]] ? " ?" : ""
    }
    printf "load %.1f on %d cores, %d of %d figures unsteady: ", load, cores, bad, total
    if (bad * 4 > total) print "the Mac is too busy to trust these. Run it again when it is quiet."
    else if (bad) print "trust the rows without a ?, and the lowest figures."
    else print "steady."
  }'
