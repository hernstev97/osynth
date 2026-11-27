#!/usr/bin/env bash
# Holt die Fremdbibliotheken für stretch-lab in festen Versionen nach third_party/.
# Wird von niemandem automatisch aufgerufen; einmal ausführen, dann `cargo build -p stretch-lab`.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p third_party

fetch() { # name url ref
  local name=$1 url=$2 ref=$3
  if [ -d "third_party/$name/.git" ]; then
    git -C "third_party/$name" fetch -q --tags origin
  else
    git clone -q "$url" "third_party/$name"
  fi
  git -C "third_party/$name" -c advice.detachedHead=false checkout -q "$ref"
  git -C "third_party/$name" submodule -q update --init --recursive
  echo "$name: $(git -C third_party/$name rev-parse HEAD) ($ref)"
}

# Signalsmith Stretch (MIT) + Signalsmith Linear (MIT, wird vom Header gebraucht)
fetch signalsmith-stretch https://github.com/Signalsmith-Audio/signalsmith-stretch.git 1.4.0
fetch signalsmith-linear  https://github.com/Signalsmith-Audio/linear.git 0.6.6
# Bungee (MPL-2.0), mit Submodulen eigen (MPL-2.0) und pffft (BSD-artig)
fetch bungee https://github.com/bungee-audio-stretch/bungee.git v2.4.39
