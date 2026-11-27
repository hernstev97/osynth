#!/usr/bin/env bash
# Erzeugt die Spektrogramm-Übersichten für docs/teil-3-stretch.md.
# Benötigt: gebautes stretch-lab, ffmpeg (mit drawtext). Einzelbilder landen in scratch/figures/.
set -euo pipefail
cd "$(dirname "$0")/.."
tmp=scratch/figures
mkdir -p "$tmp" docs/img
cargo run --release -q -p stretch-lab -- render --out scratch/render-figures --figures "$tmp" >/dev/null
label() { # Verfahrens-ID -> Beschriftung
  case $1 in
    ideal) echo "Ideal (neu eingespielt)";; rubberband-r3) echo "Rubber Band R3";;
    signalsmith) echo "Signalsmith Stretch";; bungee) echo "Bungee Basic";;
    beats) echo "Beats-Modus (eigen)";; soundtouch) echo "SoundTouch (Anker)";;
  esac
}
for case in drums-tempo-20 "keys-pitch+5"; do
  args=(); filt=""; i=0
  for e in ideal rubberband-r3 signalsmith bungee beats soundtouch; do
    args+=(-i "$tmp/spek-$case-$e.png")
    filt+="[$i]drawtext=text='$(label $e)':x=12:y=10:fontsize=22:fontcolor=white:box=1:boxcolor=black@0.6:boxborderw=6[v$i];"
    i=$((i+1))
  done
  filt+="[v0][v1][v2][v3][v4][v5]vstack=inputs=6"
  ffmpeg -v error -y "${args[@]}" -filter_complex "$filt" -q:v 4 "docs/img/spektrogramme-$case.jpg"
done
ls -la docs/img
