# OSYNTH

Stevens eigene DAW für Linux (Wayland, PipeWire). Der Name kommt von OSINT und Synth. Der Repo-Ordner heißt weiter `daw`.

**Stand:** Meilenstein 1 in Arbeit, Etappe 1 (erste spielbare Fassung) läuft. Zwischenstand und Testliste: [docs/m1-zwischenstand.md](docs/m1-zwischenstand.md), Plan und Entscheidungen: [docs/m1-plan.md](docs/m1-plan.md), unverhandelbare Qualitätsziele für Entwicklung und Agenten: [docs/standards.md](docs/standards.md) (Kurzfassung: [AGENTS.md](AGENTS.md)). Der Durchstich davor: [docs/durchstich-bericht.md](docs/durchstich-bericht.md).

```sh
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth          # oder: --demo
```

| Ordner | Inhalt |
|---|---|
| `crates/osynth` | das Programm: Oberfläche (egui/wgpu, nur Wayland) |
| `crates/osynth-engine` | Audio-Engine: Transport, Clips, MIDI, Mixer, Ausgangsschutz, Export |
| `crates/osynth-plugin-host` | Plugin-Prozesse: Aufsicht, Neustart, Parameter, Fenster, Suche |
| `crates/osynth-modell` | Projektmodell |
| `crates/osynth-stretch` | Time-Stretch: Signalsmith (Rhythmisch), Rubber Band R3 (Tonal) |
| `crates/ui-probe-egui`, `-slint`, `-gtk` | Wayland-Testfenster für den Schärfevergleich |
| `crates/osynth-ipc` | gemeinsamer Speicher und Futexe zwischen Engine und Plugin-Prozess |
| `crates/osynth-plugin-worker` | Plugin-Prozess: hostet ein CLAP- oder VST3-Plugin |
| `crates/osynth-engine-probe` | Engine mit JACK/PipeWire, Absturztest, Messungen |
| `crates/stretch-lab` | Time-Stretch-Werkzeug (Rubber Band, Signalsmith, Bungee, Beats) |
| `crates/projektstand` | Versionierung von Projekten |
| `blindtest/` | Hörvergleich für Time-Stretch (`python3 blindtest/server.py`, Port 8777) |
| `tools/` | Screenshots, Messreihen, Hilfsskripte |

Fremdquellen für `stretch-lab` holt `tools/fetch-third-party.sh`, die CC0-Samples `tools/fetch-sounds.sh`.
