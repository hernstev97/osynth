#!/usr/bin/env bash
# Baut das pacman-Paket für CachyOS/Arch aus den Release-Programmen.
# Ergebnis: target/paket/osynth-<version>-x86_64.pkg.tar.zst
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p osynth -p osynth-plugin-worker
ver="0.1.0.r$(git rev-list --count HEAD).g$(git rev-parse --short HEAD)"
bau="target/paket/bau"
rm -rf "$bau"
mkdir -p "$bau"
cp packaging/arch/{PKGBUILD,osynth.desktop,osynth.svg,LIESMICH.txt} "$bau/"
cp target/release/osynth target/release/osynth-plugin-worker "$bau/"
cp crates/osynth/fonts/Inter-LICENSE.txt "$bau/LICENSE-Inter.txt"
cp material/drums_120bpm.wav material/keys_120bpm.wav "$bau/"
sed -i "s/^pkgver=.*/pkgver=$ver/" "$bau/PKGBUILD"
( cd "$bau" && PKGDEST=.. makepkg -f --nodeps --noconfirm >/dev/null )
ls -la target/paket/*.pkg.tar.zst
