"""golden.py DIR: compares DIR/*.png or *.ppm with tests/golden/*.png and fails if any drifts.

The references come from the software renderer, so this also proves that Metal draws the same
picture. Both are shrunk first: anti-aliasing and rounding may differ, shapes and colours may not.
"""
import pathlib
import sys

from PIL import Image, ImageChops, ImageStat

SIZE = (320, 180)
MEAN, SPOT = 4.0, 40.0  # of 255: whole picture, and the worst 20x20 patch
bad = False
refs = sorted(pathlib.Path(__file__).parent.parent.glob("tests/golden/*.png"))
if not refs:
    sys.exit("no references")
for ref in refs:
    got = next((p for p in (pathlib.Path(sys.argv[1]) / (ref.stem + e) for e in (".png", ".ppm")) if p.exists()), None)
    if not got:
        print(ref.stem, "missing")
        bad = True
        continue
    a = Image.open(ref).convert("RGB")
    b = Image.open(got).convert("RGB").resize(SIZE, Image.BOX)
    d = ImageChops.difference(a, b)
    mean = sum(ImageStat.Stat(d).mean) / 3
    spot = max(d.resize((16, 9), Image.BOX).tobytes())
    ok = mean <= MEAN and spot <= SPOT
    bad |= not ok
    print(f"{ref.stem:8} mean {mean:5.2f}  worst patch {spot:3}  {'ok' if ok else 'DIFFERS'}")
sys.exit(bad)
