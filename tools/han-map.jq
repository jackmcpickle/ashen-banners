# Read one snapshot per line. Draw the player last so nearby troops cannot obscure the marker.
def mark:
  if .kind == "self" then "@"
  else ({"tower":"T","citadel":"C","hero":"H","troop":"+"}[.kind]) as $symbol
    | if .ally then $symbol else ($symbol | ascii_downcase) end
  end;

if .error then .error else
  (reduce (.units | sort_by(.kind == "self")[]) as $u
    ({}; .[([$u.x, $u.y] | map(. / 7 | round) | tostring)] = ($u | mark))) as $cells
  | "\u001b[2J\u001b[H\(.champion) (\(.side))    Tick \(.tick)    Level \(.level)    K/D \(.kills)/\(.deaths)    \(.winner)",
    (range(32; -1; -1) as $y |
      [range(33) as $x | $cells[([$x,$y] | tostring)] // " "] | join(" ")),
    "@ self   H/h heroes   T/t towers   C/c citadels   + troops",
    "Uppercase allies, lowercase enemies. Coordinates increase right and up."
end
