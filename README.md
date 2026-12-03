# OSYNTH

Eine native DAW für Linux (Wayland, PipeWire), geschrieben in Rust. Gedacht für elektronische Musik und lineares Arrangieren – ohne X11 im Hauptprogramm und mit Prozess-Isolation für fremde Plugins.

![OSYNTH Arrangement im Demo-Projekt „Nachtfahrt“](docs/bilder/readme/arrangement.webp)

> **Gehörschutz:** OSYNTH startet im Kopfhörer-Modus (−12 dB Ausgangsdeckel). Als letzte Stufe läuft immer ein verriegelnder Ausgangsschutz (Standard +18 dBFS, schaltet bei Überschreitung sowie `NaN`/`Inf` sofort stumm). Beim ersten Abspielen trotzdem leise beginnen.

## Überblick

- **Arrangement & Editoren:** Audio- und MIDI-Spuren, Busse, Ordner- und Summen-Stapel, Spur einfrieren, 12 Werkzeuge (`T`), Time-Stretch (*Signalsmith Stretch* & *Rubber Band R3*) mit Flex Time, Mehrfach-Loops (`L`) und schnelles Transponieren (`Umschalt`/`Strg` + `↑`/`↓`). Dazu Pianoroll mit Anschlag- und Controller-Spuren, ein FL-naher Step-Sequencer samt Drum-Kit und ein elektronischer Drummer (8 Stile, 3 Werks-Kits).
- **Inspektor, Mixer & Automation:** Fester Zweikanal-Inspektor links (`B`, gewählte Spur + Ziel- oder Send-Bus), Mixer mit EQ-Vorschau, scrollbaren Inserts, Sends, Gruppen-Bussen, automatischem Latenzausgleich (PDC) und LUFS-/True-Peak-Messung. Automation (`A`) in `Read`, `Touch`, `Latch` und `Write`, globale Tempo-/Taktartspur (`G`) und Varispeed.
- **CLAP- & VST3-Plugins:** Jedes fremde Plugin läuft in einem eigenen Worker-Prozess. Hängt oder stürzt eins ab, spielen DAW und übrige Spuren weiter und das Plugin startet mit seinem letzten Zustand neu. Windows-VST3 laufen über `yabridge`, Multi-Out und Sidechain werden unterstützt.
- **Bibliothek, Versionierung & Export:** Sample- und Plugin-Browser mit Wellenform-Vorschau im Projekttempo, eingebaute Projekt-Versionierung mit Varianten und Projektzeit, Offline-Export als WAV, FLAC oder MP3 (Master und Stems) sowie ein eigener Offline-Messplatz (`osynth-messplatz`).

### Eingebaute Geräte

Alle neun eigenen Geräte rechnen echtzeitfähig direkt im Audio-Thread und lassen sich unmittelbar im Geräte-Bereich (`D`) bedienen; die größeren haben zusätzlich ein eigenes Detailfenster:

- **OSYNTH Sampler** – Classic, One Shot, Slice (Transienten/Raster inkl. MIDI-Export) und Recorder, 12 Filtermodelle, LFOs, Mod-Matrix.
- **Kanal-EQ** – bis 24 Bänder, Null-/Natürliche/Lineare Phase, dynamische & spektrale Bänder, EQ-Angleich, Vor-/Nach-/Sidechain-Analyzer.
- **Multiband-Dynamik** – bis 6 Bänder für Kompression und Expansion, dynamische und lineare Phase, Lookahead, Sidechain je Band.
- **Kompressor** – 7 Schaltungen im Rack-Stil, Sidechain-Filter, Verzerrung, Parallel-Mix.
- **Limiter** – 8 Stile, True-Peak-Begrenzung, Überabtastung bis 32×, Dither, Lautheitsziele (EBU R128 / Streaming / K-System).
- **Clipper**, **Transient-Shaper**, **Überdreht** (Dreiband-Auf-/Abwärtskompressor) und **Kanal-Werkzeug** (Gain, Breite, Bass-Mono, Phase, Korrelation).

## Screenshots

| Mixer mit Inserts, EQ-Vorschau & Sends | Pianoroll mit Skala & Anschlag-Spur |
| :---: | :---: |
| [![Mixer](docs/bilder/readme/mixer.webp)](docs/bilder/readme/mixer.webp) | [![Pianoroll](docs/bilder/readme/pianoroll.webp)](docs/bilder/readme/pianoroll.webp) |
| **Step-Sequencer & Drummer** | **Automation mit Unterspuren** |
| [![Step-Sequencer & Drummer](docs/bilder/readme/step-sequencer-drummer.webp)](docs/bilder/readme/step-sequencer-drummer.webp) | [![Automation](docs/bilder/readme/automation.webp)](docs/bilder/readme/automation.webp) |

![Bibliothek mit Wellenform-Vorschau im Projekttempo](docs/bilder/readme/bibliothek.webp)

| OSYNTH Sampler | Kanal-EQ |
| :---: | :---: |
| [![OSYNTH Sampler](docs/bilder/readme/sampler.webp)](docs/bilder/readme/sampler.webp) | [![Kanal-EQ](docs/bilder/readme/kanal-eq.webp)](docs/bilder/readme/kanal-eq.webp) |
| **Kompressor** | **Limiter** |
| [![Kompressor](docs/bilder/readme/kompressor.webp)](docs/bilder/readme/kompressor.webp) | [![Limiter](docs/bilder/readme/limiter.webp)](docs/bilder/readme/limiter.webp) |

## Bauen & Installieren

**Voraussetzungen:**
- **Pflicht:** Rust-Toolchain (Edition 2024), C++17-Compiler, `pkg-config`, `pipewire-jack`, `rubberband` (≥ 4.0, R3), `fftw`, `libsamplerate`, Wayland + Vulkan-Treiber, `dbus`.
- **Optional:** `xorg-xwayland` (für Plugin-Fenster im isolierten Worker), `yabridge` (Windows-VST3), `power-profiles-daemon`, `realtime-privileges`, `lame` oder `ffmpeg` (für MP3-Export).

**1. Fremdquellen holen** (*Signalsmith Stretch* / *Linear*, MIT):

```sh
./tools/fetch-third-party.sh
```

**2. Bauen und starten** (`osynth` und `osynth-plugin-worker` immer zusammen bauen):

```sh
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth            # letzte Sitzung oder neues Projekt in ~/Musik/OSYNTH
./target/release/osynth --demo     # Demo „Nachtfahrt“ (ohne Ton)
```

Für Rauchtest und stillen Leistungs-Benchmark (ohne Fenster, ohne Ton):

```sh
./target/release/osynth --selbsttest
./target/release/osynth --leistung <PROJEKTORDNER>
```

**3. Paket für Arch Linux / CachyOS:**

```sh
./tools/paket-arch.sh
sudo pacman -U target/paket/osynth-*.pkg.tar.zst
```

Für Echtzeit-Prioritäten im Audio-Thread empfiehlt sich unter Arch/CachyOS die Gruppe `realtime` (`sudo usermod -aG realtime "$USER"`, danach neu anmelden).

## Projektstruktur

- `crates/osynth` – Oberfläche (`egui`/`wgpu`, strikt Wayland-only), Arrangement, Inspektor, Mixer, Editoren und Bibliothek
- `crates/osynth-engine` – Zero-Alloc-Audio-Engine (Signalgraph, PDC, MIDI, Aufnahme, Ausgangsschutz, Offline-Export)
- `crates/osynth-geraete` – die 9 eingebauten DSP-Geräte (ohne I/O und ohne Heap-Allokation)
- `crates/osynth-plugin-host`, `osynth-plugin-worker`, `osynth-ipc` – isolierte CLAP-/VST3-Plugin-Prozesse über Shared Memory & Futexe (X11/XWayland existiert nur im Worker)
- `crates/osynth-modell`, `osynth-drummer`, `osynth-stretch` – Projektmodell, Drummer-Kern und Time-Stretch
- `crates/projektstand` – absturzsichere Projekt-Versionierung mit BLAKE3-Objektlager
- `crates/osynth-messplatz` – Offline-Messplatz für Plugins und eigene Geräte (Anleitung in [docs/messplatz.md](docs/messplatz.md))

## Lizenz

OSYNTH steht unter der **GPL-3.0-or-later** ([LICENSE](LICENSE)).  
Die eingebettete Schriftart *Inter* nutzt die SIL OFL 1.1 ([crates/osynth/fonts/Inter-LICENSE.txt](crates/osynth/fonts/Inter-LICENSE.txt)), mitgelieferte Loops und Werks-Kits sind **CC0 1.0** ([SOUNDS.md](SOUNDS.md)).
