#!/usr/bin/env python3
"""Setzt zwei Bilder desselben Ausschnitts nebeneinander: links „vorher“, rechts „nachher“.

Aufruf: ui_vergleich.py <vorher.png> <nachher.png> <x> <y> <b> <h> <ziel.png> [--ppp 1.7] [--titel TEXT]
        [--nachher-xy X Y]

x, y, b, h sind logische Punkte (wie im Programm); `--ppp` ist die Skalierung des Bilds
(DP-2: 1.7, HDMI-A-1: 1). Der Ausschnitt wird nicht skaliert, jedes Gerätepixel bleibt eins.
`--nachher-xy` verschiebt den Ausschnitt im Nachher-Bild, wenn das Element gewandert ist.
Für ein einzelnes Bild (Vorschlag, Zustand): <vorher.png> und <nachher.png> gleich und
`--einzeln` angeben.
"""
import argparse
from PIL import Image, ImageDraw, ImageFont

p = argparse.ArgumentParser()
p.add_argument("vorher"); p.add_argument("nachher")
p.add_argument("x", type=float); p.add_argument("y", type=float)
p.add_argument("b", type=float); p.add_argument("h", type=float)
p.add_argument("ziel")
p.add_argument("--ppp", type=float, default=1.7)
p.add_argument("--titel", default="")
p.add_argument("--nachher-xy", type=float, nargs=2)
p.add_argument("--einzeln", action="store_true")
p.add_argument("--marken", nargs=2, default=["vorher", "nachher"])
a = p.parse_args()

def schnitt(pfad, x, y):
    im = Image.open(pfad).convert("RGB")
    k = [round(v * a.ppp) for v in (x, y, x + a.b, y + a.h)]
    k = [max(0, k[0]), max(0, k[1]), min(im.width, k[2]), min(im.height, k[3])]
    return im.crop(k)

def schrift(g):
    for f in ("/usr/share/fonts/inter/Inter-Medium.otf", "/usr/share/fonts/TTF/Inter-Medium.ttf", "/usr/share/fonts/noto/NotoSans-Medium.ttf", "/usr/share/fonts/TTF/DejaVuSans.ttf"):
        try:
            return ImageFont.truetype(f, g)
        except OSError:
            pass
    return ImageFont.load_default()

teile = [(a.marken[0], schnitt(a.vorher, a.x, a.y))]
if not a.einzeln:
    nx, ny = a.nachher_xy if a.nachher_xy else (a.x, a.y)
    teile.append((a.marken[1], schnitt(a.nachher, nx, ny)))
rand, kopf, luecke = 16, 30, 16
titel_h = 30 if a.titel else 0
b = sum(t[1].width for t in teile) + luecke * (len(teile) - 1) + 2 * rand
h = max(t[1].height for t in teile) + kopf + titel_h + 2 * rand
bild = Image.new("RGB", (b, h), (0x12, 0x12, 0x13))
z = ImageDraw.Draw(bild)
if a.titel:
    z.text((rand, rand - 2), a.titel, font=schrift(18), fill=(0xf4, 0xf4, 0xf5))
x = rand
for name, t in teile:
    if not a.einzeln:
        farbe = (0x9d, 0x9d, 0xa3) if name == a.marken[0] else (0xef, 0xb0, 0x3a)
        z.text((x, rand + titel_h), name.upper(), font=schrift(14), fill=farbe)
    bild.paste(t, (x, rand + titel_h + kopf))
    z.rectangle([x - 1, rand + titel_h + kopf - 1, x + t.width, rand + titel_h + kopf + t.height], outline=(0x3a, 0x3a, 0x3e))
    x += t.width + luecke
bild.save(a.ziel)
print(a.ziel, bild.size)
