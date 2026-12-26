#!/bin/sh
# shots.sh name "ENV=.. ENV=.." ... : renders captures side by side into build/shots/sheet.png
mkdir -p build/shots; n=0; list=""
for s in "$@"; do
  n=$((n+1)); list="$list build/shots/s$n.ppm"
  env $s ASHEN_SHOT=build/shots/s$n.ppm ./build/ashen >/dev/null &
done; wait
python3 - $list <<'P'
import sys
from PIL import Image
im=[Image.open(p).resize((960,540),Image.LANCZOS) for p in sys.argv[1:]]
c=2; r=(len(im)+1)//2; o=Image.new("RGB",(960*c,540*r))
for i,m in enumerate(im): o.paste(m,(960*(i%c),540*(i//c)))
o.save("build/shots/sheet.png")
P
