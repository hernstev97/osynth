#!/usr/bin/env bash
# Rendert Szenen des Beispiels `ansicht` (und `eq_bild`, `komp_bild`) ohne Fenster und ohne Ton
# in den Größen beider Monitore: DP-2 (2259 × 1271 Punkte bei Skalierung 1,7) und HDMI-A-1
# (1920 × 1080 bei 1,0). Einstellungen, „Zuletzt“-Liste und Demo-Projekt liegen in einem
# eigenen Temp-Ordner, nie in ~/.config.
#
# Aufruf: tools/ui_bilder.sh <zielordner> <szene> [<szene> …]
#   Szene `eq:<name>` nimmt das Beispiel `eq_bild`, `komp:<name>` das Beispiel `komp_bild`,
#   `demo:<name>` setzt OSYNTH_BILD_DEMO=1 (Einstellungen/Bibliothek über dem Demo-Projekt).
# Vorher bauen: cargo build --release -p osynth -p osynth-plugin-worker -p osynth-testplugin \
#   --example ansicht --example eq_bild --example komp_bild
set -uo pipefail
ziel="$(realpath -m "$1")"; shift
hier="$(cd "$(dirname "$0")/.." && pwd)"
mkdir -p "$ziel"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
eins() {
  local szene="$1" b="$2" h="$3" ppp="$4" bin=ansicht name="$1"
  local -a umg=()
  case "$szene" in
    eq:*) bin=eq_bild; name="${szene#eq:}"; umg+=(OSYNTH_BILD_DEMO=1) ;;
    komp:*) bin=komp_bild; name="${szene#komp:}"; umg+=(OSYNTH_BILD_DEMO=1) ;;
    demo:*) name="${szene#demo:}"; umg+=(OSYNTH_BILD_DEMO=1) ;;
  esac
  local lauf="$tmp/$bin-$name-$b"
  mkdir -p "$lauf/config" "$lauf/data" "$lauf/demo" "$lauf/aus"
  if env "${umg[@]}" XDG_CONFIG_HOME="$lauf/config" XDG_DATA_HOME="$lauf/data" OSYNTH_DEMO_ORDNER="$lauf/demo" \
      DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x \
      "$hier/target/release/examples/$bin" "$lauf/aus" "$b" "$h" "$ppp" "$name" > "$lauf/log" 2>&1; then
    local pre=""
    [ "$bin" = ansicht ] || pre="${bin%_bild}-"
    for f in "$lauf/aus"/*.png; do [ -e "$f" ] && mv "$f" "$ziel/$pre$(basename "$f")"; done
  else
    echo "FEHLER $szene ${b}x${h}: $(tail -3 "$lauf/log" | tr '\n' ' ')" >&2
  fi
}
export -f eins; export tmp ziel hier
printf '%s\n' "$@" | xargs -P "${UI_BILDER_PARALLEL:-6}" -I{} bash -c 'eins "{}" 2259 1271 1.7; eins "{}" 1920 1080 1'
