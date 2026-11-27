# OSYNTH

Stevens eigene DAW für Linux (Wayland, PipeWire). Der Name kommt von OSINT und Synth. Der Repo-Ordner heißt weiter `daw`.

**Stand:** Phase 0, Durchstich. Er belegt die riskanten Grundlagen, bevor die DAW gebaut wird. Ergebnis und Empfehlung: [docs/durchstich-bericht.md](docs/durchstich-bericht.md).

| Ordner | Inhalt |
|---|---|
| `crates/ui-probe-egui`, `-slint`, `-gtk` | Wayland-Testfenster für den Schärfevergleich |
| `crates/osynth-ipc` | gemeinsamer Speicher und Futexe zwischen Engine und Plugin-Prozess |
| `crates/osynth-plugin-worker` | Plugin-Prozess: hostet ein CLAP- oder VST3-Plugin |
| `crates/osynth-engine-probe` | Engine mit JACK/PipeWire, Absturztest, Messungen |
| `crates/stretch-lab` | Time-Stretch-Werkzeug (Rubber Band, Signalsmith, Bungee, Beats) |
| `crates/projektstand` | Versionierung von Projekten |
| `blindtest/` | Hörvergleich für Time-Stretch (`python3 blindtest/server.py`, Port 8777) |
| `tools/` | Screenshots, Messreihen, Hilfsskripte |

Fremdquellen für `stretch-lab` holt `tools/fetch-third-party.sh`, die CC0-Samples `tools/fetch-sounds.sh`.
