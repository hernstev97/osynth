#!/usr/bin/env bash
# Bilder des Pakets G (UI-Feinschliff): die Fenster der eigenen Geräte allein, in Grund-,
# Mindest- und großer Größe, je in den Skalierungen beider Monitore (1,7 und 1,0). Ohne
# Fenster, ohne Ton; Einstellungen und Presets liegen in einem Temp-Ordner.
# Aufruf: tools/ui_bilder_g.sh <zielordner>
# Vorher bauen: cargo build --release -p osynth --example eq_bild
set -uo pipefail
ziel="$(realpath -m "$1")"; shift
hier="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$ziel"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
eins() {
  local szene="$1" b="$2" h="$3" ppp="$4" zusatz="${5:-}"
  local lauf="$tmp/$szene-$b-$ppp"
  mkdir -p "$lauf/config" "$lauf/data" "$lauf/demo" "$lauf/aus"
  if XDG_CONFIG_HOME="$lauf/config" XDG_DATA_HOME="$lauf/data" OSYNTH_DEMO_ORDNER="$lauf/demo" \
      DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x \
      "$hier/target/release/examples/eq_bild" "$lauf/aus" "$b" "$h" "$ppp" "$szene" > "$lauf/log" 2>&1; then
    for f in "$lauf/aus"/*.png; do [ -e "$f" ] && mv "$f" "$ziel/$szene$zusatz@$ppp.png"; done
  else
    echo "FEHLER $szene ${b}x${h}@$ppp: $(tail -3 "$lauf/log" | tr '\n' ' ')" >&2
  fi
}
export -f eins; export tmp ziel hier
{
  # Szene Breite Höhe [Zusatz im Dateinamen]
  for s in fenster fenster-band fenster-dynamik fenster-leer fenster-umgangen fenster-auto fenster-preset fenster-kontext fenster-art fenster-maus-power; do echo "$s 980 604"; done
  echo "fenster-dynamik 840 484 -klein"; echo "fenster-dynamik 1600 900 -gross"
  for s in limiter-fenster limiter-fenster-erweitert limiter-fenster-leer limiter-fenster-stark limiter-fenster-umgangen; do echo "$s 740 432"; done
  echo "limiter-fenster-erweitert 620 370 -klein"; echo "limiter-fenster 620 370 -klein"; echo "limiter-fenster-erweitert 1200 720 -gross"
  for s in werkzeug-fenster werkzeug-fenster-mono werkzeug-fenster-umgangen werkzeug-fenster-leer; do echo "$s 456 276"; done
  echo "werkzeug-fenster 400 258 -klein"; echo "werkzeug-fenster 760 420 -gross"
  echo "komp-fenster 900 564"
} | xargs -P "${UI_BILDER_PARALLEL:-6}" -L1 bash -c 'eins "$0" "$1" "$2" 1.7 "${3:-}"; eins "$0" "$1" "$2" 1 "${3:-}"'
