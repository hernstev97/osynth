#!/usr/bin/env python3
"""Zieht einen Regler in einem Plugin-Fenster (X11 über XWayland) ohne echte Maus:
schickt ButtonPress, MotionNotify und ButtonRelease per XSendEvent an das eingebettete
Plugin-Fenster. Für Tests des Rückwegs Plugin-Fenster -> Host.
Aufruf: x11_regler_ziehen.py <Titelanfang> <x%> <y%> [dy=60]"""
import sys, time
from Xlib import X, display
from Xlib.protocol import event

titel, px, py = sys.argv[1], float(sys.argv[2]), float(sys.argv[3])
dy = int(sys.argv[4]) if len(sys.argv) > 4 else 60
d = display.Display()
root = d.screen().root
utf8 = d.intern_atom("UTF8_STRING")
nwn = d.intern_atom("_NET_WM_NAME")

def name(w):
    try:
        p = w.get_full_property(nwn, utf8)
        if p: return p.value.decode("utf-8", "replace")
    except Exception: pass
    try: return w.get_wm_name() or ""
    except Exception: return ""

def finde(w):
    if name(w).startswith(titel): return w
    for c in w.query_tree().children:
        r = finde(c)
        if r: return r
    return None

top = finde(root)
if not top: sys.exit(f"Fenster '{titel}' nicht gefunden")
# das tiefste Kindfenster ist das des Plugins
ziel = top
while ziel.query_tree().children:
    ziel = ziel.query_tree().children[0]
g = ziel.get_geometry()
x, y = int(g.width * px / 100), int(g.height * py / 100)
root_xy = ziel.translate_coords(root, x, y)
def send(ev):
    ziel.send_event(ev, propagate=False, event_mask=0)
    d.flush()
t = X.CurrentTime
common = dict(time=t, root=root, window=ziel, same_screen=1, child=X.NONE)
send(event.MotionNotify(root_x=root_xy.x, root_y=root_xy.y, event_x=x, event_y=y, state=0, detail=0, **common))
time.sleep(0.05)
send(event.ButtonPress(root_x=root_xy.x, root_y=root_xy.y, event_x=x, event_y=y, state=0, detail=1, **common))
for i in range(1, 11):
    time.sleep(0.03)
    yy = y - dy * i // 10
    send(event.MotionNotify(root_x=root_xy.x, root_y=root_xy.y - dy * i // 10, event_x=x, event_y=yy, state=X.Button1Mask, detail=0, **common))
time.sleep(0.05)
send(event.ButtonRelease(root_x=root_xy.x, root_y=root_xy.y - dy, event_x=x, event_y=y - dy, state=X.Button1Mask, detail=1, **common))
print(f"gezogen: Fenster 0x{ziel.id:x} ({g.width}x{g.height}) bei {x},{y} um {dy} px nach oben")
