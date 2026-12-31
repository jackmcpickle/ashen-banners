#!/bin/sh
# bake.sh ID: sculpts one champion for the close camera, unless build/hero-ID.abm is newer than all it is made from.
set -eu
cd "$(dirname "$0")/.."
id=$1
name=$(echo wei luo bao shen han gu | cut -d ' ' -f $((id + 1)))
out=build/hero-$id.abm
if [ "$id" = 0 ]; then motion=tools/wei_motion.blood; else motion=tools/drills.blood; fi
# The sculpting tools and this champion's own files. Han Lian is built on Luo Qing.
of_theirs() {
    for f in tools/sculpt/*.blood; do
        case "$(basename "$f")" in
            "$name"* | portraits.blood) echo "$f" ;;
            bust* | visage* | tresses*) case "$name" in luo | han | gu) echo "$f" "tools/blender/heads/$name.head" ;; esac ;;
            luo*) if [ "$name" = han ]; then echo "$f"; fi ;;
            wei* | bao* | shen* | han* | gu* | troop* | beast* | wolf* | serpent* | sleeper* | bandit* | temple* | pass* | ford* | *_tests*) ;;
            *) echo "$f" ;;
        esac
    done
    echo "$motion scene/${name}_moves.blood scene/stance.blood scene/rig.blood scene/strands.blood scene/gaze.blood"
}
sources=$(of_theirs)
# shellcheck disable=SC2086 # a list of plain file names
if [ -s "$out" ] && [ -z "$(find $sources -newer "$out" -print -quit)" ]; then exit 0; fi
echo "$name: sculpting for the close camera, which takes a few minutes"
export BLOOD_THREADS="${BLOOD_THREADS:-3}"
if [ "$id" = 0 ]; then
    nice mise x -- blood run --release tools.sculpt.wei.main -- portrait "build/new-$id.abm"
else
    nice mise x -- blood run --release tools.sculpt.portraits.main -- "$id" "build/new-$id.abm"
fi
# A bake that was stopped halfway never takes the place of a whole one.
mv "build/new-$id.abm" "$out"
