#!/usr/bin/env python3
"""Vergleichsbild für OSY-4 (Raster-Varianten): gleiche Ausschnitte aus Arrangement und
Pianoroll je Variante untereinander, in Originalpixeln (nicht verkleinert).

python3 tools/raster_vergleich.py <ordner mit raster-<v>-<szene>-<monitor>.png> <monitor> <ziel.png>
Braucht nur Pillow.
"""
import sys
from PIL import Image, ImageDraw, ImageFont

ordner, monitor, ziel = sys.argv[1:4]
ppp = 1.7 if monitor == "DP-2" else 1.0
# Ausschnitte in logischen Punkten (x0, y0, x1, y1)
arr = (440, 213, 1200, 553)
roll = (70, 880, 830, 1220) if monitor == "DP-2" else (70, 735, 830, 1075)
varianten = [("vorher", "vorher (heute)"), ("a", "A zurückhaltend"), ("b", "B FL-nah"), ("c", "C kräftig")]

def px(r):
    return tuple(round(v * ppp) for v in r)

def schrift(g):
    import os
    inter = os.path.join(os.path.dirname(__file__), "../crates/osynth/fonts/Inter-Medium.ttf")
    return ImageFont.truetype(inter, g)

a, r = px(arr), px(roll)
bw = (a[2] - a[0]) + (r[2] - r[0])
luecke = round(12 * ppp)
kopf = round(26 * ppp)
zeile_h = max(a[3] - a[1], r[3] - r[1])
bild = Image.new("RGB", (bw + 3 * luecke, len(varianten) * (zeile_h + kopf + luecke) + luecke), (12, 12, 13))
d = ImageDraw.Draw(bild)
f = schrift(round(15 * ppp))
y = luecke
for v, titel in varianten:
    d.text((luecke, y + round(4 * ppp)), f"{titel}   ·   Arrangement | Pianoroll   ·   {monitor}, Originalpixel", fill=(230, 230, 232), font=f)
    y += kopf
    for i, (szene, aus) in enumerate([("arrangement", a), ("pianoroll", r)]):
        im = Image.open(f"{ordner}/raster-{v}-{szene}-{monitor}.png").convert("RGB").crop(aus)
        x = luecke if i == 0 else 2 * luecke + (a[2] - a[0])
        bild.paste(im, (x, y))
    y += zeile_h + luecke
bild.save(ziel)
print(ziel)
