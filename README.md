# OSYNTH

Eine native Digital Audio Workstation (DAW) für **Linux (Wayland, PipeWire)**, geschrieben in **Rust**. OSYNTH richtet sich an elektronische Musikproduktion und lineares Arrangieren und verbindet Arbeitsabläufe aus Logic Pro, Ableton Live und FL Studio auf einer aufgeräumten, hochauflösenden Oberfläche (`egui`/`wgpu`). Das Hauptprogramm ist strikt **Wayland-only** (keine X11-Abhängigkeiten); fremde CLAP- und VST3-Plugins laufen isoliert in eigenen Prozessen.

![OSYNTH Arrangement-Gesamtansicht im Demo-Projekt „Nachtfahrt“](docs/bilder/readme/arrangement.webp)

> **Gehörschutz:** OSYNTH startet ab Werk mit aktivem **Kopfhörer-Modus (−12 dB fester Ausgangsdeckel)**. Als allerletzte Stufe vor dem Audio-Ausgang läuft ein verriegelnder **Ausgangsschutz** (Standard **+18 dBFS**, einstellbar von 0 bis +36 dBFS, sowie sofortiges Stummschalten mit sanfter Blende bei `NaN` oder `Inf` bis zur manuellen Freigabe). Beim ersten Abspielen trotzdem immer leise beginnen.

---

## Funktionen

### Arrangement, Werkzeuge & Time-Stretch
- Lineares Arrangement mit Audio- und MIDI-Spuren, einblendbaren Bus- und Master-Spuren sowie **Ordner- und Summen-Stapeln** (`Strg+Umschalt+D`).
- **Spur einfrieren** (komplett oder nur Instrument): rendert Pre-Fader-WAV ins Objektlager, beendet eingefrorene Plugin-Prozesse (0 % Plugin-CPU) und lässt Fader, Pan, Sends, M/S und Automation weiter live arbeiten.
- Clips mit 11 Farben, Clip-Lautstärke, Ein-/Ausblenden, mittigen Überblendungen mit biegbarer Kurve sowie nahtlosen Audio- und MIDI-Loops.
- **12 Werkzeuge im Logic-Stil** (Linksklick- und `Strg+Klick`-Werkzeug, Schnellwahl mit `T` / `Umschalt+T` und Ziffern `1`–`9`): Zeiger, Stift, Schere, Kleben, Solo, Stumm, Zoom, Blende, Automation-Auswahl, Automation-Kurve, Marquee und Flex.
- **Time-Stretch & Pitch** pro Audioclip mit *Signalsmith Stretch* („Rhythmisch“) und *Rubber Band R3* („Tonal“), latenzkompensiert; **Flex Time** mit Transientenerkennung und verschiebbaren Markern im Arrangement und Audio-Editor *(Flex Pitch ist noch nicht gebaut)*.
- Audio- und MIDI-Aufnahme inkl. Cycle-Aufnahme *(legt je Durchgang einen eigenen Clip an; Take-Ordner gibt es noch nicht)*.

### Pianoroll, Step-Sequencer & Drummer
- **Pianoroll** mit Notenbearbeitung an beiden Kanten, Quantisieren (Raster, Stärke, Swing, Notenenden), Skalen-Hervorhebung, **Anschlag-Spur** (Velocity) sowie **Reglerspuren** für Pitchbend, Modulation (CC 1), Sustain (CC 64) und weitere MIDI-Controller.
- **Step-Sequencer** im FL-Stil über Muster-Clips im Arrangement: Zeilen-Notenlänge, pro-Step Anschlag, Pan und Tonhöhe, Swing, Choke-Gruppen sowie ein eingebautes **Drum-Kit** mit AHDR-Hüllkurve und einzelnem Mixer-Kanal je Drum-Zeile (im Mixer aufklappbar).
- **Drummer** für elektronische Musik: 8 Stile (*House*, *Tech House*, *Techno*, *Trap*, *Drum & Bass*, *UK Garage*, *Hip-Hop*, *Electro*), 2D-Feld (*laut/leise × einfach/komplex*), Regler je Instrumentengruppe, Fills, Swing, Ghosts, Übergabe per „Von Hand weiter“ sowie 3 per Drum-Synthese erzeugte Werks-Kits (*Rund*, *Druck*, *Hart*, CC0).

### Eigene Geräte (`osynth-geraete`)
Alle eigenen Geräte rechnen ohne Speicherreservierung direkt im Audio-Thread, sind vollständig automatisierbar und speichern ihre Einstellungen lesbar im Projekt:
- **OSYNTH Sampler:** 4 Modi (*Classic*, *One Shot*, *Slice* mit Transienten/Raster/Gleich groß/Manuell und MIDI-Muster-Erzeugung, *Recorder* mit Sofort- oder Schwellwert-Start), Import *Original* und *Optimiert* (Stille kürzen, Pegelangleich, YIN-Tonhöhenerkennung, Auto-Loop), 4 Loop-Modi + Crossfade, Flex / Tempo folgen, 12 Filtermodelle, 2 LFOs, 8-fach-Mod-Matrix sowie Pitch-, Filter- und Amp-Hüllkurven. *(Teilweise: Nulldurchgang-Snap läuft beim „Optimiert“-Import, noch nicht live beim Marker-Ziehen; eigene Sampler-Werks-Presets stehen noch aus.)*
- **Kanal-EQ:** bis zu 24 Bänder (Glocke, Tiefen-/Höhen-Shelf, Hoch-/Tiefpass, Kerbe, Bandpass, Kippe; 6–96 dB/Okt; Stereo/L/R/M/S), dynamische Bänder (Glocke und Shelf, eigenes Signal oder Sidechain, automatische Schwelle), 3-fach-Analyzer (*Vor*, *Nach*, *Sidechain*), 0 Samples Latenz und Mini-Kurve im Mixer. *(Hinweis: Lineare Phase, Natürliche Phase, Zwischenflanken, Brickwall und Allpass sind auf `main` noch nicht enthalten.)*
- **Kompressor:** 7 Schaltungstypen (*Klar Digital*, *VCA Studio*, *FET Studio*, *VCA Klassik*, *VCA Bus*, *FET Vintage*, *Opto Röhre*), Rack-Oberfläche mit Zeiger- und Kurvenansicht, Sidechain-Filter (5 Typen) mit Abhören, Auto Gain, Verzerrung (*Aus*, *Weich*, *Hart*, *Clip*), Ausgangs-Limiter und Parallel-Mix. *(Teilweise: Schaltungsfärbung nach Recherche modelliert, noch nicht an einer Hardware-/Original-Referenz kalibriert; interner Limiter arbeitet ohne True-Peak-Vorausschau.)*
- **Limiter:** 5 Stile (*Klar*, *Transparent*, *Druckvoll*, *Laut*, *Sanft*), True-Peak-Lookahead, Überabtastung (*Aus*, 2×, 4×, 8×), ADAA1, Kanal-Kopplung, 1:1-Hörvergleich, Dither (16/24 Bit), Echtzeit-Verlauf mit LUFS/True Peak/GR sowie Kompakt- und Erweitert-Ansicht.
- **Kanal-Werkzeug:** Gain, Balance, Stereo-Breite (0–200 %), Mono, Bass-Mono (Linkwitz-Riley), Phase L/R, Kanaltausch, DC-Filter und Korrelationsmeter.

### Fremde Plugins (CLAP & VST3)
- **Prozess-Isolation:** Jedes fremde CLAP- oder VST3-Plugin läuft in einem eigenen `osynth-plugin-worker`-Prozess (`memfd`, `mlock`, prozessübergreifende Futexe, `pidfd`). Stürzt ein Plugin ab oder hängt es, laufen DAW und übrige Spuren weiter; das Plugin startet mit seinem letzten Zustand automatisch neu.
- Windows-VST3-Plugins laufen über `yabridge` (Plugin-Fenster über XWayland, das Hauptprogramm bleibt frei von X11).
- Unterstützung für **Multi-Out-Instrumente** (bis 16 Stereo-Ausgänge im Mixer aufklappbar), **Sidechain** (vor Effekten, vor Fader oder nach Fader), Geräte-Kette mit Makros sowie speicherbare Presets und Geräte-Ketten.

### Mixer, Automation, Tempo & Varispeed
- **Mixer** mit EQ-Mini-Vorschau, unbegrenzt scrollbaren Insert-Plätzen inkl. knackfreiem Drag-&-Drop-Umsortieren, Sends auf Return-Busse, Gruppen-Bussen, automatischem Latenzausgleich (PDC), integrierter LUFS-/True-Peak-/LRA-Messung und Ausgangsschutz-Feld.
- **Automation** in Unterspuren (`A`) für Lautstärke, Pan, Stumm, Sends, eigene Geräte und Plugin-Parameter (*Aus*, *Read*, *Touch*, *Latch*, *Write*), latenzkompensiert.
- Globale Spur (`G`) für Tempo-Sprünge, analytische Tempo-Rampen und Taktartwechsel sowie **Varispeed** in 3 Modi (*Nur Geschwindigkeit*, *Geschwindigkeit und Tonhöhe*, *Varispeed und MIDI*).

### Bibliothek, Versionierung, Export & Diagnose
- **Sample- und Plugin-Bibliothek** als Ordnerbaum (`~/Musik/OSYNTH/Bibliothek/`) mit Drag-&-Drop, BPM-/Tonart-Erkennung (WAV, FLAC, MP3, OGG, AIFF) und **Wellenform-Vorschau** samt Loop und Projekttempo-Synchronisation.
- Absturzsicheres Speichern (`tmp → fsync → rename`), `flock`-Sitzungssperre *(schreibgeschütztes Mehrfach-Öffnen noch nicht vorhanden)*, Autosicherung und eingebaute **Projekt-Versionierung** (`projektstand`, schreibgeschütztes BLAKE3-Objektlager, Klartext-Änderungen und Varianten).
- **Offline-Export (`Strg+B`)** über denselben Audio-Kern: Master oder Stems je Spur/Bus, WAV (16/24/32-Bit Float), reines Rust-FLAC (16/24-Bit), MP3 (128–320 kbit/s, benötigt `lame` oder `ffmpeg` im `PATH`), Normalisieren (*Aus*, *Übersteuerung*, *Spitze*). *(Abtastraten 44,1 und 96 kHz sind offline und im Export geprüft; der Live-Betrieb über JACK ist bisher vor allem bei 48 kHz getestet.)*
- Logic-orientierte Standardkürzel mit `Strg` (frei anpassbar unter `Strg+,`), durchsuchbare Tastenkürzel-Übersicht (`F1`), CPU-Anzeige (Mittelwert + 2-s-Spitze + Aussetzer-Zähler), automatisches System-Leistungsprofil via `power-profiles-daemon` (abschaltbar), Offline-Messplatz (`osynth-messplatz`) und stiller Benchmark (`osynth --leistung`).

---

## Galerie

### Ansichten

| Mixer mit Inserts, EQ-Vorschau & Sends | Pianoroll mit Skala & Anschlag-Spur |
| :---: | :---: |
| [![Mixer mit Inserts und Sends](docs/bilder/readme/mixer.webp)](docs/bilder/readme/mixer.webp) | [![Pianoroll mit Anschlag-Spur](docs/bilder/readme/pianoroll.webp)](docs/bilder/readme/pianoroll.webp) |
| **Step-Sequencer mit Drummer** | **Automation mit Unterspuren & Modi** |
| [![Step-Sequencer mit Drummer](docs/bilder/readme/step-sequencer-drummer.webp)](docs/bilder/readme/step-sequencer-drummer.webp) | [![Automation](docs/bilder/readme/automation.webp)](docs/bilder/readme/automation.webp) |

### Bibliothek mit Wellenform-Vorschau

![Bibliothek mit Wellenform-Vorschau im Projekttempo](docs/bilder/readme/bibliothek.webp)

### Eigene Geräte

| OSYNTH Sampler | Kanal-EQ (dynamisch & Sidechain-Analyzer) |
| :---: | :---: |
| [![OSYNTH Sampler](docs/bilder/readme/sampler.webp)](docs/bilder/readme/sampler.webp) | [![Kanal-EQ](docs/bilder/readme/kanal-eq.webp)](docs/bilder/readme/kanal-eq.webp) |
| **Kompressor (7 Schaltungstypen, Rack-Stil)** | **Limiter (5 Stile, True Peak & Oversampling)** |
| [![Kompressor](docs/bilder/readme/kompressor.webp)](docs/bilder/readme/kompressor.webp) | [![Limiter](docs/bilder/readme/limiter.webp)](docs/bilder/readme/limiter.webp) |

---

## Bauen und Installieren

### 1. Fremdquellen holen
`osynth-stretch` baut *Signalsmith Stretch* (MIT) aus dem Ordner `third_party/` (oder dem Pfad in `OSYNTH_THIRD_PARTY`):

```sh
./tools/fetch-third-party.sh
```

*(Für `stretch-lab` holt `./tools/fetch-sounds.sh` zusätzlich die CC0-Einzelsamples aus VCSL; Details in [SOUNDS.md](SOUNDS.md).)*

### 2. Mit Cargo bauen und starten
Immer `osynth` und `osynth-plugin-worker` zusammen bauen (der Plugin-Prozess wird neben dem Hauptprogramm erwartet):

```sh
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth            # letzte Sitzung oder neues Projekt in ~/Musik/OSYNTH
./target/release/osynth --demo     # Demo-Projekt „Nachtfahrt“ (ohne Ton)
```

Weitere Aufrufe ohne Fenster und ohne Ton:

```sh
./target/release/osynth --selbsttest                 # Rauchtest (Exit 0 = ok)
./target/release/osynth --leistung <PROJEKTORDNER>   # stiller Engine-Messlauf (Aussetzer & Spitzen)
```

Für den Offline-Messplatz (Alternative zu Plugin Doctor unter Linux, Anleitung in [docs/messplatz.md](docs/messplatz.md)):

```sh
cargo build --release -p osynth-messplatz -p osynth-plugin-worker -p osynth-messplatz-pruefplugin
```

### 3. Paket für Arch Linux / CachyOS bauen
`tools/paket-arch.sh` baut beide Release-Programme und verpackt sie inkl. `.desktop`-Eintrag, Symbol und CC0-Beispiel-Loops mit `makepkg`:

```sh
./tools/paket-arch.sh
sudo pacman -U target/paket/osynth-*.pkg.tar.zst
```

Für zuverlässige Echtzeit-Prioritäten und unbegrenztes `mlock` im Audio-Thread empfiehlt sich unter Arch/CachyOS einmalig die Gruppe `realtime` (danach neu anmelden):

```sh
sudo usermod -aG realtime "$USER"
```

---

## Abhängigkeiten

### Pflicht (Bau & Laufzeit)
- **Rust-Toolchain** mit Edition 2024 (`cargo`, `rustc`), **C++17-Compiler** (`gcc`/`g++` oder `clang`) und `pkg-config`
- **Audio & DSP:** `pipewire-jack` (PipeWire mit JACK-Schnittstelle), `rubberband` (≥ 4.0 mit R3-Engine, inkl. pkg-config; Debian/Ubuntu: `librubberband-dev`), `fftw`, `libsamplerate`
- **Grafik & Desktop:** Wayland-Sitzung, `wayland`, `libxkbcommon`, `vulkan-icd-loader` + passender Vulkan-Treiber (`vulkan-radeon`, `vulkan-intel` oder `nvidia-utils`), `dbus` (Dateidialoge über `xdg-desktop-portal`, Leistungsprofil)
- **Fremdquellen per `tools/fetch-third-party.sh`:** `signalsmith-stretch` 1.4.0 (MIT) und `signalsmith-linear` 0.6.6 (MIT)

### Optional
- `xorg-xwayland`: grafische Fenster fremder CLAP-/VST3-Plugins (X11, ausschließlich im isolierten `osynth-plugin-worker`)
- `yabridge`: Windows-VST3-Plugins über Wine
- `power-profiles-daemon`: hält das System-Leistungsprofil, solange OSYNTH läuft (in den Einstellungen abschaltbar)
- `realtime-privileges`: Echtzeit-Priorität und `mlock` ohne Limit
- `lame` oder `ffmpeg`: MP3-Export (WAV und FLAC sind direkt in Rust eingebaut)
- `soundtouch` + `bungee` (`tools/fetch-third-party.sh`): nur für `crates/stretch-lab`
- `python3` mit `numpy`/`scipy` (`tools/messplatz-gegenprobe/einrichten.sh`): nur für die unabhängige Gegenprobe des Messplatzes

---

## Aufbau des Repositories

### Crates

| Crate | Aufgabe |
|---|---|
| `crates/osynth` | Hauptprogramm: Oberfläche (`egui`/`wgpu`, strikt Wayland-only), Arrangement, Mixer, Editoren, Bibliothek |
| `crates/osynth-engine` | Echtzeit-Audio-Engine (Zero-Alloc): Transport, Signalgraph, PDC, MIDI, Mixer, Busse/Sends, Ausgangsschutz, Aufnahme, Offline-Export |
| `crates/osynth-geraete` | Eigene DSP-Geräte ohne I/O und ohne Heap-Allokation: Kanal-EQ, Kompressor, Limiter, Kanal-Werkzeug, OSYNTH Sampler |
| `crates/osynth-drummer` | Drummer für elektronische Musik: 8 Stile, Mustererzeuger und 3 Werks-Kits aus Drum-Synthese (reine Daten/DSP) |
| `crates/osynth-modell` | Projektmodell (Spuren, Clips, Noten, Muster, Automation, Mixer, Geräte, Tempo/Varispeed) – reine Daten, kein I/O |
| `crates/osynth-plugin-host` | Host-Seite der Plugin-Isolation: Suche, Start, Aufsicht, Absturz-Neustart, Parameter, Fenster, Echtzeit-Slot |
| `crates/osynth-plugin-worker` | Isolierter Plugin-Prozess für je ein CLAP- oder VST3-Plugin (X11/XWayland-Fenster nur hier) |
| `crates/osynth-ipc` | Gemeinsamer Speicher (`memfd`/`mlock`) und prozessübergreifende Futex-Signale zwischen Engine und Worker |
| `crates/osynth-stretch` | Time-Stretch und Pitch: Signalsmith Stretch (Rhythmisch) und Rubber Band R3 (Tonal) |
| `crates/projektstand` | Absturzsichere Projekt-Versionierung, Varianten, BLAKE3-Objektlager, Sitzungssperre und Sicherung |
| `crates/osynth-messplatz` | Offline-Messplatz für Plugins und eigene Geräte (Frequenzgang, Phase, Obertöne, Kennlinie, Sprung, CPU) |
| `crates/osynth-messplatz-pruefplugin` | CLAP-Prüfplugin mit analytischen Referenzgeräten für die automatische Messplatz-Prüfreihe |
| `crates/osynth-testplugin` | Deterministische CLAP-Testplugins für Sidechain, Multi-Out und MIDI-Regler |
| `crates/osynth-engine-probe` | Durchstich- und Diagnosewerkzeug für JACK/PipeWire, Absturztests und Echtzeit-Messungen |
| `crates/stretch-lab` | Vergleichs- und Messwerkzeug für Time-Stretch-Verfahren (Rubber Band, Signalsmith, Bungee, SoundTouch) |
| `crates/ui-probe-egui`, `-gtk`, `-slint` | Frühere Wayland-Testfenster für den Schärfe- und Skalierungsvergleich |

### Weitere Ordner & Dokumentation
- `docs/` – Pläne, Zwischenstände, Architekturziele ([docs/standards.md](docs/standards.md), Kurzfassung in [AGENTS.md](AGENTS.md)), Messberichte und Messplatz-Anleitung ([docs/messplatz.md](docs/messplatz.md))
- `packaging/arch/` – `PKGBUILD`, `.desktop`-Datei, App-Symbol und Paket-`LIESMICH.txt`
- `tools/` – Skripte zum Holen von Fremdquellen/Samples, Paketbau (`paket-arch.sh`), Screenshots (`ui_bilder.sh`, `ui_shots.sh`, `kwin_shot.py`) und Messreihen
- `material/` – CC0-Test-Loops (Herkunft und Aufbau in [SOUNDS.md](SOUNDS.md))
- `blindtest/` – Lokale Weboberfläche für Time-Stretch-Hörvergleiche (`python3 blindtest/server.py`, Port 8777)

---

## Gehörschutz

OSYNTH ist von Grund auf darauf ausgelegt, Ohren und Hardware vor Software- oder Plugin-Fehlern zu schützen:

- **Kopfhörer-Modus** ist standardmäßig aktiv und legt einen festen **−12 dB**-Deckel auf den Ausgang.
- **Ausgangsschutz** sitzt verbindlich als allerletzte Stufe hinter Master-Effekten und Varispeed. Überschreitet das Signal die Schutzgrenze (Standard **+18 dBFS**, in den Einstellungen änderbar) oder treten `NaN`/`Inf` auf, schaltet die Engine im selben Block mit sanfter Blende stumm, nennt die Quelle in der Kopfzeile und bleibt stumm bis zur bewussten Freigabe.
- Alle automatisierten Tests und Messläufe (`cargo test`, `--selbsttest`, `--leistung`, `osynth-messplatz`) rendern ausschließlich offline und stumm.

---

## Lizenz

OSYNTH steht unter der **GNU General Public License v3.0 oder neuer (`GPL-3.0-or-later`)** – siehe [LICENSE](LICENSE).

- Eingebettete Schriftart **Inter**: SIL Open Font License 1.1 ([crates/osynth/fonts/Inter-LICENSE.txt](crates/osynth/fonts/Inter-LICENSE.txt)).
- Mitgeliefertes Klangmaterial (`material/` und synthetisierte Werks-Kits): **CC0 1.0** – Details in [SOUNDS.md](SOUNDS.md).
