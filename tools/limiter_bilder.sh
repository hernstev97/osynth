#!/usr/bin/env bash
# Rendert die Bilder des Limiter-Fensters (OSY-60, Paket UI-L) ohne Fenster und ohne Ton
# nach docs/bilder/fabfilter-nachbau/limiter/.
#
# Vorher bauen:
#   OSYNTH_THIRD_PARTY=… nice -n 19 env CARGO_BUILD_JOBS=3 cargo build -p osynth --example ansicht
#
# Die Szenen mit der ganzen App laufen mit einem leeren Zuhause: Die Demo lädt dann kein
# fremdes Plugin, und nichts aus der echten „Zuletzt“-Liste kommt ins Bild.
set -euo pipefail
cd "$(dirname "$0")/.."
ziel="${1:-docs/bilder/fabfilter-nachbau/limiter}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$ziel" "$tmp/config" "$tmp/data" "$tmp/home" "$tmp/demo" "$tmp/aus"
export XDG_CONFIG_HOME="$tmp/config" XDG_DATA_HOME="$tmp/data" OSYNTH_DEMO_ORDNER="$tmp/demo"
export DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x
unset WAYLAND_DISPLAY DISPLAY || true
bin=target/debug/examples/ansicht

bild() { # szene breite hoehe ppp
  nice -n 19 "$bin" "$tmp/aus" "$2" "$3" "$4" "$1" >/dev/null 2>&1
  cp "$tmp/aus/$1-$2x$3@$4.png" "$ziel/"
  echo "$ziel/$1-$2x$3@$4.png"
}

# das Fenster allein, in der Größe des Vorbilds, auf DP-2 (Skalierung 1,7)
for s in lim-leer lim-lauf lim-erweitert lim-stil lim-ziel lim-ueber lim-integriert \
         lim-art-langsam-bis-voll lim-art-schnell lim-art-langsam lim-art-alles lim-art-aus lim-art-reihe \
         lim-db16 lim-db32 lim-db48 lim-k14 lim-massstab lim-differenz lim-einheit lim-dither lim-umgangen \
         lim-vorbild lim-vorbild-stark lim-vorbild-ebu; do
  bild "$s" 950 570 1.7
done
# auf HDMI-A-1 (Skalierung 1,0), kleinste und große Fenstergröße
for s in lim-lauf lim-erweitert lim-ueber lim-vorbild; do
  bild "$s" 950 570 1
done
bild lim-klein 720 430 1.7
bild lim-klein 720 430 1
bild lim-erweitert 1400 840 1.7
# die ganze App auf beiden Monitoren
export HOME="$tmp/home"
for s in lim-app lim-app-kette; do
  bild "$s" 2259 1271 1.7
  bild "$s" 1920 1080 1
done
