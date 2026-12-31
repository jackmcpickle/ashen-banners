#!/bin/sh
# Example persistent player. March toward the opposing citadel and attack nearby enemies.
set -eu
cd "$(dirname "$0")/../.."
# Dollar names below are jq bindings.
# shellcheck disable=SC2016
exec mise x -- jq -r --unbuffered '
  def distance($p): ((.x - $p.x) * (.x - $p.x) + (.y - $p.y) * (.y - $p.y)) | sqrt;
  def order($p; $action): [ .tick, ($p.x | round), ($p.y | round), $action ] | join(" ");
  (.units | map(select(.kind == "self")) | first) as $me |
  (.units | map(select(.ally == false))) as $foes |
  if $me == null then order({x:0,y:0}; "wait")
  else
    ($foes | min_by(distance($me))) as $enemy |
    (if .champion == "Han Lian" or .champion == "Shen Yu" then 13 else 2.5 end) as $reach |
    if $enemy == null then order($me; "wait")
    elif ($enemy | distance($me)) <= $reach then
      order($enemy; if .fury >= 100 then "3" elif .cooldowns[0] == 0 then "1" else "light" end)
    elif ($enemy | distance($me)) < 18 then order($enemy; "walk")
    else order(($foes | map(select(.kind == "citadel")) | first) // $enemy; "walk")
    end
  end'
