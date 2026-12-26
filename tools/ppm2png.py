#!/usr/bin/env python3
"""ppm2png.py in.ppm... : converts captures from the software host to PNG."""
import sys
from PIL import Image
for p in sys.argv[1:]: Image.open(p).save(p.rsplit(".", 1)[0] + ".png")
