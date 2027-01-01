#!/bin/sh
# A single close-up level for each inhabitant, in scene.beast_file order.
set -eu
cd "$(dirname "$0")/.."
export BLOOD_THREADS="${BLOOD_THREADS:-3}"
id=$1
kind=$(echo wolf bandit clay sleeper serpent | cut -d ' ' -f $((id + 1)))
out=build/jungle-$id.abm
# The rigs and tools are shared. Other creatures’ sculptures can change independently.
if [ -s "$out" ] && [ -z "$(find tools/sculpt tools/ford_jungle.blood scene -name '*.blood' \
    \( -name "$kind.blood" -o \( ! -name wolf.blood ! -name bandit.blood ! -name clay.blood ! -name serpent.blood ! -name sleeper.blood \) \) \
    -newer "$out" -print -quit)" ]; then exit 0; fi
echo "$kind: sculpting for the close camera"
nice mise x -- blood run --release tools.sculpt.beast.main -- bake "$kind" "$out.new" portrait
mv "$out.new" "$out"
