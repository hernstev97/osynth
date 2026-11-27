#!/usr/bin/env bash
# Holt die CC0-Einzelsamples aus VCSL (Versilian Community Sample Library, CC0 1.0)
# in einer festen Version nach third_party/vcsl/. Daraus baut `stretch-lab make-loops`
# die beiden Test-Loops. Quelle und Lizenz: siehe SOUNDS.md.
set -euo pipefail
cd "$(dirname "$0")/.."
REV=c1ea7bcc3c7309650ab0da9d15c9cd1fbc4a4c7e
BASE="https://raw.githubusercontent.com/sgossner/VCSL/$REV"
DEST=third_party/vcsl
mkdir -p "$DEST"
FILES=(
  "Membranophones/Struck Membranophones/Bass Drum 1/BDrumNew_hit_v7_rr1_Sum.wav"
  "Membranophones/Struck Membranophones/Bass Drum 1/BDrumNew_hit_v5_rr1_Sum.wav"
  "Membranophones/Struck Membranophones/Snare Drum, Modern 1/Snare2_HitSN_v7_rr1_Mid.wav"
  "Membranophones/Struck Membranophones/Snare Drum, Modern 1/Snare2_HitSN_v7_rr2_Mid.wav"
  "Membranophones/Struck Membranophones/Snare Drum, Modern 1/Snare2_HitSN_v3_rr1_Mid.wav"
  "Idiophones/Struck Idiophones/Hi-Hat Cymbal/HiHat_HitC_v3_rr1_Mid.wav"
  "Idiophones/Struck Idiophones/Hi-Hat Cymbal/HiHat_HitC_v3_rr2_Mid.wav"
  "Idiophones/Struck Idiophones/Hi-Hat Cymbal/HiHat_HitC_v1_rr1_Mid.wav"
  "Idiophones/Struck Idiophones/Hi-Hat Cymbal/HiHat_HitO_rr1_Mid.wav"
  "Idiophones/Struck Idiophones/Claps/Clap_rr1.wav"
  "Idiophones/Struck Idiophones/Shaker, Small/Mid_ShakerDouble_Down_rr1.wav"
  "Chordophones/Zithers/Upright Piano, Yamaha/Sustains/Upright1_Sus_C2_vl2_rr1.wav"
  "Chordophones/Zithers/Upright Piano, Yamaha/Sustains/Upright1_Sus_G2_vl2_rr1.wav"
  "Chordophones/Zithers/Upright Piano, Yamaha/Sustains/Upright1_Sus_C3_vl2_rr1.wav"
  "Chordophones/Zithers/Upright Piano, Yamaha/Sustains/Upright1_Sus_G3_vl2_rr1.wav"
  "Chordophones/Zithers/Upright Piano, Yamaha/Sustains/Upright1_Sus_C4_vl2_rr1.wav"
  "Chordophones/Zithers/Upright Piano, Yamaha/Sustains/Upright1_Sus_G4_vl2_rr1.wav"
  "Idiophones/Struck Idiophones/Vibraphone/Hard Mallets/Vibes_hard_B3_v2_rr1_Main.wav"
  "Idiophones/Struck Idiophones/Vibraphone/Hard Mallets/Vibes_hard_D4_v2_rr1_Main.wav"
  "Idiophones/Struck Idiophones/Vibraphone/Hard Mallets/Vibes_hard_F4_v2_rr1_Main.wav"
  "Idiophones/Struck Idiophones/Vibraphone/Hard Mallets/Vibes_hard_A4_v2_rr1_Main.wav"
  "Idiophones/Struck Idiophones/Vibraphone/Hard Mallets/Vibes_hard_C5_v2_rr1_Main.wav"
  "Idiophones/Struck Idiophones/Vibraphone/Hard Mallets/Vibes_hard_E5_v2_rr1_Main.wav"
  "LICENSE"
)
for f in "${FILES[@]}"; do
  out="$DEST/$(basename "$f")"
  [ -s "$out" ] && continue
  url="$BASE/$(python3 -c 'import sys,urllib.parse;print(urllib.parse.quote(sys.argv[1]))' "$f")"
  curl -fsSL "$url" -o "$out.orig"
  # Manche VCSL-Dateien haben einen ungewöhnlichen fmt-Chunk, den die Rust-WAV-Bibliothek
  # ablehnt. Verlustfrei in Standard-WAV (24-Bit-PCM, keine Metadaten) umverpacken.
  case "$f" in
    *.wav) ffmpeg -v error -y -i "$out.orig" -map_metadata -1 -c:a pcm_s24le "$out" && rm "$out.orig" ;;
    *) mv "$out.orig" "$out" ;;
  esac
done
( cd "$DEST" && sha256sum -- *.wav > SHA256SUMS )
echo "VCSL @ $REV -> $DEST ($(ls "$DEST"/*.wav | wc -l) Dateien)"
