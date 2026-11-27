#!/usr/bin/env bash
# Startet ein UI-Testfenster ohne DISPLAY (also ohne X11-Möglichkeit), schaltet es
# nacheinander auf DP-2 und HDMI-A-1 in den Vollbildmodus und speichert native Screenshots.
# Aufruf: ui_shots.sh <binary> <titelmuster> <name> <zielordner>
set -uo pipefail
bin="$1"; pat="$2"; name="$3"; out="$4"
here="$(cd "$(dirname "$0")" && pwd)"
mkdir -p "$out"
env -u DISPLAY WAYLAND_DEBUG=1 setsid "$bin" > "$out/$name-wayland.log" 2>&1 &
pid=$!
sleep 3
for mon in DP-2 HDMI-A-1; do
  FULLSCREEN=1 "$here/kwin_move.sh" "$pat" "$mon" >/dev/null
  sleep 2.5
  python3 "$here/kwin_shot.py" "$mon" "$out/$name-$mon.png"
done
echo "X11-Verbindungen des Prozesses: $(ss -xp 2>/dev/null | grep "pid=$pid," | grep -c X11-unix)"
kill "$pid" 2>/dev/null
sleep 0.5
echo "fractional-scale Ereignisse: $(grep -oE 'preferred_scale\([0-9]+\)' "$out/$name-wayland.log" | sort -u | tr '\n' ' ')"
echo "viewport-Ziele: $(grep -oE 'set_destination\([0-9, ]+\)' "$out/$name-wayland.log" | sort -u | tr '\n' ' ')"
