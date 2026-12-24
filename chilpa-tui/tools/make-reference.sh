#!/bin/sh
# Makes the pictures tests/scaling.rs compares with.
set -e
cd "$(dirname "$0")/../tests/fixtures"
python3 - <<'P'
import numpy as np
from PIL import Image
n = 400
y, x = np.mgrid[0:n, 0:n] / n
# Rings that get finer outwards over a gradient, and a block of thin lines.
rings = (np.sin(260 * ((x - .5) ** 2 + (y - .5) ** 2)) > 0) * 1.0
img = np.stack([rings * (.4 + .6 * x), rings * (1 - .5 * y), .25 + .7 * rings * y], -1)
img[300:, 300:] = ((np.arange(100) // 2 % 2)[None, :, None] * np.array([1, .9, .3]))
Image.fromarray((img * 255).round().astype(np.uint8)).save("detail.png", optimize=True)
P
magick detail.png -colorspace RGB -filter Lanczos -resize '80x80!' -colorspace sRGB -depth 8 -strip reference.png
