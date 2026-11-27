#!/usr/bin/env python3
"""Bildschirmfoto eines Monitors in nativer Auflösung über KWin ScreenShot2.
Aufruf: kwin_shot.py <Monitorname, z.B. DP-2> <ausgabe.png>"""
import os, sys, dbus
from PIL import Image

name, out = sys.argv[1], sys.argv[2]
bus = dbus.SessionBus()
obj = bus.get_object("org.kde.KWin", "/org/kde/KWin/ScreenShot2")
iface = dbus.Interface(obj, "org.kde.KWin.ScreenShot2")
r, w = os.pipe()
meta = iface.CaptureScreen(name, {"native-resolution": True, "include-cursor": False}, dbus.types.UnixFd(w))
os.close(w)
data = b""
while True:
    chunk = os.read(r, 1 << 20)
    if not chunk:
        break
    data += chunk
width, height, stride = int(meta["width"]), int(meta["height"]), int(meta["stride"])
fmt = int(meta["format"])  # QImage::Format
# QImage::Format_ARGB32_Premultiplied=6, Format_RGB32=4 -> BGRA im Speicher
raw = "RGBA" if fmt in (16, 17, 18) else "BGRA"  # RGBX/RGBA8888 vs. ARGB32
img = Image.frombuffer("RGBA", (width, height), data, "raw", raw, stride, 1)
img.convert("RGB").save(out)
print(f"{name}: {width}x{height} format={fmt} scale={meta.get('scale')}")
