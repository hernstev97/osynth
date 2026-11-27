#!/usr/bin/env bash
# Rendert die Entwürfe zu PNG: logisch 2259x1271, Pixelverhältnis 1,7 (= 3840x2161)
# Aufruf: ./render.sh [a-studio b-hell c-nacht]
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p screenshots
names=("$@"); [ ${#names[@]} -eq 0 ] && names=(a-studio b-hell c-nacht d-mix e-mix-logic f-flach)
for name in "${names[@]}"; do
  for view in haupt kette; do
    hash=""; [ "$view" = kette ] && hash="#chain"
    google-chrome-stable --headless=new --disable-gpu --hide-scrollbars --no-first-run \
      --window-size=2259,1271 --force-device-scale-factor=1.7 \
      --virtual-time-budget=1500 \
      --screenshot="screenshots/${name}-${view}.png" "file://$PWD/${name}.html${hash}" 2>/dev/null
  done
done
