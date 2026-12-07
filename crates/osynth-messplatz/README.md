# `osynth-messplatz` – Headless-DSP-Messplatz & Abnahme-Gate

Deterministischer 64-Bit-Offline-Messplatz für eigene OSYNTH-Geräte (`eigen:*`), fremde Plugins (`clap:*`, `vst3:*`) und analytische Prüfgeräte (`referenz:*`). Spielt nichts hörbar ab.

Die vollständige Bedienungsanleitung steht in [docs/messplatz.md](../../docs/messplatz.md), die mathematischen Verfahren in [docs/messplatz-verfahren.md](../../docs/messplatz-verfahren.md).

## Bauen

```bash
OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party \
  nice -n 19 ionice -c3 cargo build --release -p osynth-messplatz -j 4
```

## Multimodale „Augen“ & Abnahme-Gates (P1 + P2)

### 1. Zentrales Abnahme-Gate (`abnahme`)

Prüft ein Gerät in einem Durchlauf über **44,1 / 48 / 96 kHz** und mehrere Blockgrößen (**64 / 256 / 512**) gegen harte Assertions:

```bash
target/release/osynth-messplatz abnahme eigen:clipper --setze 'Eingang=+10 dB' --aus target/abnahme/clipper
target/release/osynth-messplatz abnahme eigen:raumhall --setze '13=0 %' --edc-laenge 4.0 --aus target/abnahme/raumhall
target/release/osynth-messplatz abnahme eigen:kompressor --setze 'Schwelle=-18 dB' --setze 'Ratio=4:1' --aus target/abnahme/kompressor
```

**Geprüfte Gates:**
1. **Zero `NaN` / `Inf` / Denormals** (inkl. Stille-Test, Impuls-Abklingen, Rosa Rauschen und 0-dBFS-Burst über alle Raten × Blockgrößen).
2. **DC-Offset `< −80 dBFS`** (Polaritäts-Inversions-Paar auf 997-Hz-Sinus und Rosa Rauschen; frei von endlicher Rausch-Schiefe und Dynamik-Einschwingen).
3. **HF-Aliasing & THD+N (`5–15 kHz`, −6 dBFS)** je Abtastrate + **`sweep_spektrogramm.png`** (linear 0–Nyquist, Magma-Farbskala).
4. **Zipper-Noise-Check** bei automatisierter Parameterfahrt (Blockgröße 128) über die Hauptparameter + **`zipper_spektrogramm.png`**.
5. **Latenz-/Phasen-Konsistenz** (gemeldete Latenz vs. gemessene Impuls-Spitze, blockgrößen-invariant über alle Raten).

**Ausgabe im Zielordner:** `abnahme.json`, `abnahme.md`, `sweep_spektrogramm.png`, `zipper_spektrogramm.png`, `edc.png`, `impuls_spektrogramm.png`.
**Exit-Code:** `0` bei bestandenem Gate, `1` bei harten Verstößen, `2` bei Aufruf-/Laufzeitfehlern.

Optionen: `--raten 44100,48000,96000`, `--bloecke 64,256,512`, `--dc-grenze -80`, `--alias-grenze -40`, `--thdn-grenze <dB>`, `--zipper-grenze -70`, `--latenz-toleranz 4`, `--sweep-param <id|name>`, `--edc-laenge 2.5`.

### 2. ISO-3382 EDC / RT60 & Nachhall-Spektrogramm (`edc` / `messen edc`)

```bash
target/release/osynth-messplatz edc eigen:raumhall --laenge 4 --aus target/edc/raumhall
# oder gleichwertig:
target/release/osynth-messplatz messen edc --kandidat eigen:raumhall --laenge 4 --aus target/edc/raumhall
```

Berechnet die Schroeder-Rückwärtsintegration breitbandig und je Oktavband (`125, 250, 500, 1k, 2k, 4k, 8k Hz`, T20/T30/EDT inkl. `R²`) und schreibt neben `daten.json` / `bericht.md` auch **`edc.png`** und **`spektrogramm.png`**.

### 3. 2D-Spektrogramm-PNG aus WAV (`spektrogramm`)

```bash
target/release/osynth-messplatz spektrogramm antwort.wav --aus bild.png --skala linear --fft 2048 --sprung 256
```

Reiner Rust-Renderer (`png`-Crate, keine Systemabhängigkeiten), Magma-Farbskala mit dBFS-Farbbalken, wahlweise lineare (Aliasing-Faltungen) oder logarithmische (Hall-Ringing) Frequenzachse.

### 4. Neue Testsignale (`signal.rs`, `analyse/farina.rs`, `analyse/zipper.rs`)

- **Rosa Rauschen (`--quelle rosa`):** deterministische Saat, −3,01 dB/Oktave über 44,1 / 48 / 96 kHz, gleichstromfrei und RMS-kalibriert (`signal::rosa_rauschen`, `signal::rosa_rauschen_stereo`).
- **Farina-Log-Sine-Sweep (`analyse::farina`):** Sweep + kalibriertes Inversfilter + Entfaltung in lineare Impulsantwort und harmonische Impulsantworten (`H2..Hk`).
- **Automatisierte Parameterfahrten (`analyse::zipper`):** stetige Rampe je Block mit Hochpass-Residuum und latenz-invarianter Blockphasen-Klick-Erkennung.

### 5. Referenz-Matching: MR-STFT & `H2..H5`-Tabelle (`vergleichen`, `vergleichen-wav`)

- **`vergleichen <ordner A> <ordner B> --aus <ordner>`:**
  - Bei Oberton-Messungen enthält `vergleich.json` (`harmonische_tabelle`) und `vergleich.md` (`## Harmonische (H2–H5)`) die kompakte Gegenüberstellung von `H2`, `H3`, `H4`, `H5` in dBc sowie das `H2/H3`-Verhältnis und die Abweichung `B − A` in dB.
  - Liegen in beiden Ordnern `antwort.wav`-Dateien vor (`--rohdaten`), wird automatisch der latenzausgerichtete **Multi-Resolution STFT Loss** (`64, 128, 256, 512, 1024, 2048`: Spectral Convergence + Log-Magnitude-L1) berechnet.
- **`vergleichen-wav <ref.wav> <kandidat.wav> --aus <ordner>`:**
  - Direkter WAV-zu-WAV-Vergleich mit automatischer sample-genauer Kreuzkorrelations-Ausrichtung, MR-STFT (`mrstft.json`, `vergleich.md`) und beiden Spektrogramm-PNGs.

## Beispiel-Plots

- ![Clipper +10 dB Sweep-Spektrogramm](../../docs/messungen/messplatz/augen-beispiele/clipper_drive_sweep_spektrogramm.png)
- ![Raumhall ISO-3382 EDC](../../docs/messungen/messplatz/augen-beispiele/raumhall_edc.png)
- ![Kompressor Zipper-Sweep-Spektrogramm](../../docs/messungen/messplatz/augen-beispiele/kompressor_zipper_spektrogramm.png)
