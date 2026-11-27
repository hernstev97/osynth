#!/usr/bin/env python3
"""Sucht im Screenshot die 1-px-Streifen des Testbilds und misst, wie viele Pixel rein
schwarz/weiß sind (scharf) und wie viele Grautöne (vom Compositor skaliert = unscharf).
Speichert außerdem einen 4-fach vergrößerten Ausschnitt (Nearest Neighbor).
Aufruf: stripe_check.py <screenshot.png> <zoom-ausgabe.png>"""
import sys
import numpy as np
from PIL import Image
im = Image.open(sys.argv[1]).convert("RGB")
a = np.array(im.convert("L")).astype(int)
best = None
for y in range(0, min(a.shape[0], 700)):
    row = a[y, :900]
    alt = int(((row[:-1] < 60) & (row[1:] > 195)).sum())
    if best is None or alt > best[0]:
        best = (alt, y)
alt, y = best
row = a[y, :900]
idx = np.where((row[:-1] < 60) & (row[1:] > 195))[0]
x0, x1 = int(idx.min()) + 1, int(idx.max()) + 2
seg = row[x0:x1]
pure = float(((seg <= 8) | (seg >= 247)).mean())
gray = float(((seg > 40) & (seg < 215)).mean())
print(f"{sys.argv[1].rsplit('/',1)[-1]}: Zeile {y}, Streifen x={x0}..{x1}, Wechsel={alt}, rein s/w={pure:.1%}, mittelgrau={gray:.1%}, Beispiel={seg[:10].tolist()}")
y0 = max(0, y - 40)
crop = im.crop((max(0, x0 - 20), y0, max(0, x0 - 20) + 160, y0 + 80))
crop.resize((crop.width * 4, crop.height * 4), Image.NEAREST).save(sys.argv[2])
