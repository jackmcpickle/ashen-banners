#!/usr/bin/env python3
"""Bakes the two UI fonts into one signed-distance atlas: assets/font.r8 + assets/font.txt.
Needs Pillow and numpy. Only run it again when the fonts or the character set change."""
import numpy as np
from PIL import Image, ImageDraw, ImageFont

CHARS = [chr(c) for c in range(32, 127)]
W, H, UP, SPREAD = 1024, 320, 4, 6
atlas = np.zeros((H, W), np.uint8)
lines, x, y, row = [], 1, 1, 0

def sdf(mask):
    r = SPREAD * UP
    big = np.pad(mask, r)
    def dist(m):
        d = np.full(m.shape, float(r))
        for oy in range(-r, r + 1):
            for ox in range(-r, r + 1):
                l = (ox * ox + oy * oy) ** 0.5
                if l < r: d = np.where(np.roll(m, (oy, ox), (0, 1)), np.minimum(d, l), d)
        return d
    f = np.where(big, dist(~big), -dist(big)) / r
    h, w = (f.shape[0] // UP) * UP, (f.shape[1] // UP) * UP
    f = f[:h, :w].reshape(h // UP, UP, w // UP, UP).mean((1, 3))
    return np.clip(f * 127 + 128, 0, 255).astype(np.uint8)

for fid, (path, size) in enumerate([("assets/BarlowCondensed-SemiBold.ttf", 34), ("assets/MarcellusSC-Regular.ttf", 44)]):
    font = ImageFont.truetype(path, size * UP)
    asc, desc = font.getmetrics()
    lines.append(f"font {fid} {size} {asc / UP:.2f} {desc / UP:.2f}")
    for c in CHARS:
        l, t, r, b = font.getbbox(c)
        adv = font.getlength(c) / UP
        if r <= l or b <= t:
            lines.append(f"g {fid} {ord(c)} 0 0 0 0 0 0 {adv:.2f}"); continue
        l, t = (l // UP) * UP, (t // UP) * UP
        im = Image.new("L", (r - l, b - t)); ImageDraw.Draw(im).text((-l, -t), c, font=font, fill=255)
        g = sdf(np.asarray(im) > 127)
        h, w = g.shape
        if x + w + 1 > W: x, y, row = 1, y + row + 1, 0
        atlas[y:y + h, x:x + w] = g
        lines.append(f"g {fid} {ord(c)} {x} {y} {w} {h} {l / UP - SPREAD:.2f} {t / UP - SPREAD:.2f} {adv:.2f}")
        x += w + 1; row = max(row, h)
assert y + row < H, (y, row)
atlas.tofile("assets/font.r8")
open("assets/font.txt", "w").write(f"atlas {W} {H} {SPREAD}\n" + "\n".join(lines) + "\n")
print("used", y + row, "of", H)
