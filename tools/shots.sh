#!/bin/sh
# shots.sh "ENV=.. ENV=.." ... : renders captures side by side into build/shots/sheet.png
set -e
mkdir -p build/shots; n=0
for s in "$@"; do
  # The loop keeps its own copy of the settings, so the arguments can become the list of pictures.
  [ $n -gt 0 ] || set --
  n=$((n+1)); shot=build/shots/s$n.ppm; set -- "$@" "$shot"
  rm -f "$shot"
  env -S "$s" ASHEN_SHOT="$shot" ./build/ashen >/dev/null &
done; wait
blood run tools.sheet.main -- build/shots/sheet.png "$@"
