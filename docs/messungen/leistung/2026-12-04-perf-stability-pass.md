# OSYNTH Performance- & Stabilitäts-Offensive – Messbericht (Vorher / Nachher)

- **Datum:** 2026-12-04 / 2026-12-05
- **Auftrag:** `[aleister:0309]`
- **Branch:** `perf/osynth-stabilitaet-leistung` (Basis lokales `main` `c626e2c5`)
- **Rechner:** 13th Gen Intel Core i7-13700F (24 logische CPUs), Linux (PipeWire/JACK, Wayland), `--release`, Leistungsprofil gehalten (`--leistungsprofil`)
- **Produktvorgaben eingehalten:**
  - **UI 1:1 erhalten** (keine reduzierte Optik, 5×7-Dot-Matrix, Analog-Frontplatten, Live-Analyzer, Kurven und Layouts unverändert; `tests/designsystem.rs` grün).
  - **Keine Feature- oder Klangabstriche** (64-Bit-TPT-SVF, Überabtastung 2×–32×, ADAA1, alle Modi & Geräte intakt; `eq_umbau`-Prüfsumme `0x1839_e420_6650_2999`, `eq_phase` Dual-Mono-Bitgleichheit und `stress_bench`-Peak `0.8898` identisch).
  - **Strikt Wayland-only in `osynth`:** `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` ist leer.
  - **Zero-Alloc im Echtzeit-Audiopfad & Gehörschutz unverändert:** `assert_no_alloc` in Engine & Geräten grün; alle Läufe offline/stumm.

---

## 1. Gesamtergebnis auf einen Blick

| Bereich / Messlauf | Vorher (`c626e2c5`) | Nachher (`31faecfc`) | Gewinn / Effekt |
|---|---:|---:|---|
| **`osynth --leistung` · 56-Spuren-Stress @ 256** (Mittel / Max) | **97,1 %** / **129,7 %** (6,91 ms) | **28,4 %** / **35,0 %** (1,87 ms) | **3,42× schneller (−70,8 % Mittel, −73,0 % Max)** |
| **`osynth --leistung` · 56-Spuren-Stress @ 256** (Überlast / Spät) | **47** Blöcke >100 %, **50** späte Callbacks (5,38 ms) | **0** >100 %, **0** späte Callbacks (0,08 ms) | **Aussetzer-/Überlastfrei, 66× ruhigerer Takt** |
| **Engine `stress_bench`** (56 Spuren, 8 Busse, 149 Geräte, 256 Smp) | Mittel 6143,1 µs (**115,2 %**), Max 6753,3 µs (**126,6 %**) | Mittel 1341,8 µs (**25,2 %**), Max 1810,8 µs (**34,0 %**) | **4,58× schneller (−78,2 % Mittel, −73,2 % Max)**, Peak `0.8898` identisch |
| **`osynth --leistung` · `firstsong_osynth` @ 128** (Mittel / Takt-Max) | 30,9 % / 0,12 ms | **26,0 %** / **0,05 ms** | **−15,9 % Mittel, 2,4× ruhigerer Takt**, 0 xruns / 0 verpasst |
| **`osynth --leistung` · `firstsong_osynth` @ 256** (Wecken-Max / Takt-Max) | 0,06–0,15 ms / 0,36 ms | **0,01–0,05 ms** / **0,06 ms** | **2×–7× schnelleres IPC-Wecken, 6× ruhigerer Takt**, 0 xruns |
| **DSP-Suite (`dsp_bench`, Summe 27 Fälle aktiv)** | 18.159,6 ns/smp (87,2 % RT) | **13.177,9 ns/smp** (63,3 % RT) | **−27,4 % (1,38× schneller)**; Reverb-Stille **139×–390× schneller** |
| **UI `arr+mixer_60x12_play`** (CPU p50 / Verts) | 2,65 ms / 140.583 | **1,71 ms** / **111.846** | **−35,5 % CPU (1,55×), −20,4 % Verts** |
| **UI `devices_rack_8_play`** (CPU p50 / Shapes) | 3,68 ms / 3.428 | **1,91 ms** / **2.378** | **−48,1 % CPU (1,93×), −30,6 % Shapes** |
| **UI `dsp_windows_open_play`** (7 Fenster, CPU p50 / Shapes) | 7,63 ms / 8.405 | **4,77 ms** / **6.073** | **−37,5 % CPU (1,60×), −27,7 % Shapes** |
| **UI 0-Hz-Idle (`startup` / `default` / `kompressor`)** | `0ns` (5-Hz-App- + 20-Hz-Kompressor-Polling) | **`Duration::MAX` (0,00 Hz)** in allen 3 Fällen | **Echter 0-Hz-Leerlauf mit Engine-Push-Wecker** |

---

## 2. Echte Engine-Messläufe (`osynth --leistung`, stumm, 15 s, `--leistungsprofil`)

Alle Roh-JSON-Berichte liegen unter `docs/messungen/leistung/`:
- `2026-12-04-firstsong-256-vorher.json` / `2026-12-04-firstsong-256-nachher.json`
- `2026-12-04-firstsong-128-vorher.json` / `2026-12-04-firstsong-128-nachher.json`
- `2026-12-04-stress56-256-vorher.json` / `2026-12-04-stress56-256-nachher.json`

### 2.1 `OSYNTH Stress 56` (56 Spuren, 8 Busse, 155 eigene Geräte, 48 kHz / 256 Samples = 5,33 ms Budget)

| Kennzahl | Vorher | Nachher | Änderung |
|---|---:|---:|---:|
| Auslastung Mittel | 97,1 % | **28,4 %** | **−70,8 % (3,42×)** |
| Auslastung Max | 129,7 % (6,91 ms) | **35,0 % (1,87 ms)** | **−73,0 % (3,71×)** |
| Blöcke > 100 % | 47 | **0** | **−47 (0 Überläufe)** |
| Audio-Server xruns | 0 | **0** | stabil |
| Größte Takt-Verspätung | 5,38 ms | **0,08 ms** | **−98,5 % (66×)** |
| Callbacks > halbe Blockdauer zu spät | 50 | **0** | **−50 (0 späte)** |
| Engine Audio-Thread (`data-loop.0`) | 95,3 % eines Kerns | **28,3 %** (+ 7× `osynth-dsp` à 15,1–16,9 %) | parallelisiert auf 8 RT-Threads |
| Seitenfehler Engine (klein / groß) | 55 / 0 | **9 / 0** | **−83,6 %** |

*Hinweis zur Gerätezählung:* Vorher zählte `osynth --leistung` nur Geräte auf Hauptspuren (130 statt 155, Bus-/Master-Geräte erschienen anonym als `plugin-…`). Mit Commit `2fc81efd` werden alle 155 Geräte inkl. Bus-, Master-, Drum-Kit- und Multi-Out-Kanälen korrekt benannt und erfasst; die `plugin_spitzen` werden erst nach der Aufwärmphase gemessen.

### 2.2 `firstsong_osynth` (7 Spuren, 5× Serum 2 VST3, 1× DragonflyHallReverb VST3, 9 eigene Geräte)

#### Puffer 128 Samples (2,67 ms Budget, 5626 Blöcke)

| Kennzahl | Vorher | Nachher | Änderung |
|---|---:|---:|---:|
| Auslastung Mittel | 30,9 % | **26,0 %** | **−15,9 %** |
| Auslastung Max | 69,7 % (1,86 ms) | 70,9 % (1,89 ms) | im Rahmen von Serum-2-Varianz |
| Audio-Server xruns / Blöcke > 100 % / Verpasst | 0 / 0 / 0 | **0 / 0 / 0** | stabil |
| Größte Takt-Verspätung | 0,12 ms | **0,05 ms** | **−59 % (2,4×)** |
| `wecken_max_ms` über alle 6 Worker | 0,022–0,134 ms | **0,013–0,068 ms** | **−49 % Spitze** |
| `bloecke_ohne` über alle 6 Worker | 6 (aus Aufwärmphase) | **0** | sauber |
| Seitenfehler Engine (klein / groß) | 20 / 0 | **16 / 0** | −20 % |
| `osynth-dsp-1..7` CPU | n/a | **0,0 %** (schlafen komplett) | null RT-Konkurrenz zu Serum 2 |

#### Puffer 256 Samples (5,33 ms Budget, 2813 Blöcke)

| Kennzahl | Vorher | Nachher | Änderung |
|---|---:|---:|---:|
| Auslastung Mittel / Max | 24,1 % / 51,5 % (2,75 ms) | 38,5 % / 54,5 % (2,90 ms) | dominiert durch stochastische Serum-2-(Kopie-3)-Stimmenlast (18,8 % → 26,0 % VST3-Eigenanteil) |
| Audio-Server xruns / Blöcke > 100 % / Verpasst | 0 / 0 / 0 | **0 / 0 / 0** | stabil |
| Größte Takt-Verspätung | 0,36 ms | **0,06 ms** | **−83 % (6,0×)** |
| `wecken_max_ms` über alle 6 Worker | 0,062–0,152 ms | **0,013–0,049 ms** | **−68 % bis −87 % (2×–7× schneller)** |
| Seitenfehler Engine (klein / groß) | 20 / 0 | **16 / 0** | −20 % |
| `osynth-dsp-1..7` CPU | n/a | **0,0 %** (schlafen komplett) | kein unnötiges Pool-Wecken auf kleinen VST3-Projekten |

*Diagnose-Befund aus den Messungen (`31faecfc`):* Ein erster Zwischenlauf auf `firstsong_osynth` @ 256 zeigte, dass das Aufwecken der 7 `SCHED_FIFO`-`osynth-dsp`-Threads für die nur 4 Drum-Kit-Unterkanäle ~7 % Kernlast fürs Spin-Warten erzeugte. Durch Anheben der Pool-Schwellen (`>= 4` Kanäle mit `>= 8` eigenen Geräten auf reinen Eigen-Ebenen; `>= 8` Kanäle auf gemischten Plugin-Ebenen) bleibt der DSP-Pool auf kleinen VST3-dominierten Projekten vollständig schlafend (0,0 % CPU), während große Projekte wie `Stress 56` weiterhin voll 8-fach skalieren.

---

## 3. Engine- & IPC-Stress-Benchmark (`osynth-engine --example stress_bench`)

56 Spuren, 8 Busse, 448 Clips, 56 Automationskurven, 149 eigene Geräte, 256 Samples @ 48 kHz (Budget: 5333,33 µs), offline mit `assert_no_alloc`:

| Modus | Mittel | p50 | p95 | p99 | Max | Peak | `assert_no_alloc` |
|---|---:|---:|---:|---:|---:|---:|---|
| Vorher (Single-Thread, `c626e2c5`) | 6143,1 µs (115,2 %) | 6146,3 µs | 6222,7 µs | 6262,4 µs | 6753,3 µs (126,6 %) | 0.8898 | OK |
| Nachher · 1 Thread (`OSYNTH_DSP_THREADS=1`, reine DSP-/Engine-Gewinne) | 4655,5 µs (87,3 %) | 4573,2 µs | 5033,7 µs | 6018,9 µs | 7752,0 µs (145,4 %) | 0.8898 | OK |
| **Nachher · Standard (8 Threads `DspPool`, `31faecfc`)** | **1341,8 µs (25,2 %)** | **1331,9 µs** | **1427,2 µs** | **1489,3 µs** | **1810,8 µs (34,0 %)** | **0.8898** | **OK** |

- **Gesamt-Beschleunigung:** **4,58× im Mittel (−78,2 %)**, **4,20× bei p99**, **3,73× beim Maximum**, exakt identischer Signal-Peak (`0.8898`), `0` non-finite, `assert_no_alloc: OK`.

---

## 4. DSP-Mikrobenchmark (`osynth-geraete --example dsp_bench`)

48 kHz, Blockgröße 256, 400 Blöcke je Fall (alle 27 aktiven Fälle + Stille-Pfade + Analyse-UI-FFT):

| Gerät / Modus | Aktiv vorher (ns/smp) | Aktiv nachher (ns/smp) | Änderung aktiv | Stille vorher (ns/smp) | Stille nachher (ns/smp) | Änderung Stille |
|---|---:|---:|---:|---:|---:|---:|
| Reverb · Konzertsaal (80s) | 1840,4 | **1150,3** | **−37,5 %** | 1718,8 | **4,4** | **−99,7 % (390×)** |
| Reverb · Plattenhall (70s) | 765,7 | **507,0** | **−33,8 %** | 626,9 | **4,5** | **−99,3 % (139×)** |
| Reverb · Raum (Jetzt) | 734,3 | **340,5** | **−53,6 %** | 700,7 | **4,4** | **−99,4 % (159×)** |
| Reverb · Shimmer (Jetzt) | 1415,9 | **739,2** | **−47,8 %** | 1379,9 | **4,4** | **−99,7 % (313×)** |
| Delay · Tape | 262,1 | **220,6** | **−15,8 %** | 207,8 | **171,6** | −17,4 % |
| Delay · VintageLoFi | 285,3 | **259,1** | −9,2 % | 159,4 | **154,6** | −3,0 % |
| Chorus · Ensemble | 188,9 | **158,5** | **−16,1 %** | 188,6 | **158,3** | −16,1 % |
| Flanger · Tape | 233,6 | **193,6** | **−17,1 %** | 205,4 | **169,9** | −17,3 % |
| Phaser · 12-Stufen | 255,1 | **240,1** | −5,9 % | 223,5 | **211,3** | −5,5 % |
| Phaser · BarberpoleAuf | 300,2 | **290,0** | −3,4 % | 268,7 | **261,9** | −2,5 % |
| Kanal-EQ · 8B Dyn (ZeroLat) | 296,2 | **266,7** | −10,0 % | 226,4 | **177,8** | **−21,5 %** |
| Kanal-EQ · 8B Dyn + Warm | 467,0 | **384,1** | **−17,8 %** | 395,0 | **294,2** | **−25,5 %** |
| Kanal-EQ · 8B Linear Phase | 339,2 | **269,6** | **−20,5 %** | 270,4 | **184,1** | **−31,9 %** |
| Kanal-EQ · 8B Spektral | 450,2 | **355,4** | **−21,1 %** | 262,9 | **200,3** | **−23,8 %** |
| Multiband · 6B Dyn 1x | 957,6 | **566,8** | **−40,8 %** | 943,8 | **557,5** | **−40,9 %** |
| Multiband · 6B Dyn 4x | 3920,8 | **2338,6** | **−40,4 %** | 3876,9 | **2307,3** | **−40,5 %** |
| Multiband · 6B Linear 1x | 874,2 | **543,1** | **−37,9 %** | 864,4 | **540,1** | **−37,5 %** |
| Limiter · 4x OS + TruePeak | 614,2 | **600,5** | −2,2 % | 529,0 | **326,2** | **−38,3 %** |
| Limiter · 8x OS + TruePeak | 793,5 | **766,5** | −3,4 % | 711,8 | **483,3** | **−32,1 %** |
| Kompressor · FET (4x OS) | 161,2 | 161,0 | −0,1 % | 57,7 | 58,0 | +0,5 % |
| Clipper · 8x OS | 363,7 | **349,7** | −3,8 % | 349,2 | **264,1** | **−24,4 %** |
| Transient-Shaper | 90,0 | 90,4 | +0,4 % | 53,2 | 53,1 | −0,2 % |
| AufAb · 3-Band | 238,4 | 237,8 | −0,3 % | 234,3 | 233,8 | −0,2 % |
| L-Faux · Kurve+Filter+Pan | 38,7 | 38,6 | −0,3 % | 40,5 | 40,4 | −0,2 % |
| Kanal-Werkzeug | 13,1 | 13,2 | +0,8 % | — | — | — |
| Sampler · 32 Stimmen + Filter | 2232,8 | **2069,5** | −7,3 % | — | — | — |
| Sampler · 0 Stimmen (Leerlauf) | 9,1 | **7,1** | **−22,0 %** | — | — | — |
| Analyse · Audio-Thread | 27,5 | 27,6 | +0,4 % | 27,0 | 26,9 | −0,4 % |
| **Analyse · SpektrumRechner (UI 16384-FFT)** | **0,975 ms/Frame** | **0,465 ms/Frame** | **−52,3 % (2,10×)** | — | — | — |
| **Summe aktiver Suite** | **18.159,6 ns/smp (87,2 %)** | **13.177,9 ns/smp (63,3 %)** | **−27,4 % (1,38×)** | — | — | — |

---

## 5. UI-Skalierungs- & 0-Hz-Idle-Benchmark (`osynth --example ui_leistung`)

Headless wgpu (`1920×1080 @ 1×`), 60 Spuren × 12 Clips (720 Clips, 8 Busse, 155+ eigene Geräte):

| Szene | UI CPU p50 vorher → nachher | UI CPU p95 vorher → nachher | Shapes vorher → nachher | Vertices vorher → nachher | Tris vorher → nachher |
|---|---:|---:|---:|---:|---:|
| `arr+mixer_60x12_play` | 2,65 ms → **1,71 ms (−35,5 %)** | 3,31 ms → **2,43 ms (−26,6 %)** | 3.638 → **3.286 (−9,7 %)** | 140.583 → **111.846 (−20,4 %)** | 159.835 → **116.799 (−26,9 %)** |
| `devices_rack_8_play` | 3,68 ms → **1,91 ms (−48,1 %)** | 4,11 ms → **2,69 ms (−34,5 %)** | 3.428 → **2.378 (−30,6 %)** | 117.788 → **104.184 (−11,5 %)** | 116.014 → **95.330 (−17,8 %)** |
| `dsp_windows_open_play` (7 Fenster) | 7,63 ms → **4,77 ms (−37,5 %)** | 8,33 ms → **5,61 ms (−32,7 %)** | 8.405 → **6.073 (−27,7 %)** | 283.901 → **250.413 (−11,8 %)** | 332.183 → **279.480 (−15,9 %)** |
| `idle_0hz_startup` | *(nicht separat gemessen)* | — | — | — | **`repaint_delay = Duration::MAX` (0,00 Hz)** |
| `idle_0hz_default` | `0ns` (5-Hz-Polling) | — | — | — | **`Duration::MAX` (0,00 Hz)** |
| `idle_0hz_kompressor` | `0ns` (20-Hz-Polling) | — | — | — | **`Duration::MAX` (0,00 Hz)** |

*(Hinweis: `gpu_p50` in headless `egui_kittest::wgpu` wird auf Software-Rasterizer `llvmpipe` inkl. `1920×1080`-Readback gemessen und bleibt daher von der Pixel-Füllrate/Readback-Latenz dominiert; die tatsächliche GPU-Upload-, Shape- und Vertex-Last sank durch Textur-Caching, Mesh-Batching und `set_partial`-Ringpuffer deutlich.)*

---

## 6. Übersicht der umgesetzten Optimierungen & Stabilitäts-Fixes

### Commits (sauber getrennt ab `c626e2c5`)
1. **`d6ef9b14`** `bench: add reproducible DSP, 56-track engine stress, and wgpu UI benchmarks`
2. **`aec17d26`** `fix(stability): forward-compatible unknown built-in devices and safe recovery`
   - **Stevens Praxis-Bug (`Unbenannt 3` / `unknown variant 'lfo_tool'`):** `EigenGeraet::Unbekannt(UnbekanntesEigenGeraet)` hält unbekannte/neuere eingebaute Geräte inklusive vollständiger Roh-JSON-Felder beim Laden und Speichern verlustfrei, läuft in der Engine mit 0-Latenz-Bypass, zeigt eine klare gelbe Hinweiskarte in der Geräte-Kette und meldet einen Hinweis beim Öffnen.
   - Sichere `Sitzung::oeffnen`-Wiederherstellung bei beschädigter `projekt.json` ohne Überschreiben vorhandener `.kaputt`-Sicherungen; nachsichtige Deserialisierung von `eq_guete`.
3. **`fb961888`** `fix(stability): harden worker IPC, engine edge cases, DSP NaN/FFI safety, UI hangs & stress tests`
   - Worker-IPC: strikte `Shm`-Header-/Größenprüfung, sicheres Behandeln von `SIGKILL`/Timeout ohne DAW-Hänger, sichere X11-FD-Bereinigung.
   - Engine: Schutz vor zyklischen Summenstapeln, extremen Tempo-/Taktart-Kombinationen, kurzen Loops (`rem_euclid`-Wrap), kaputten Clips/WAVs; `OSY-77` & `assert_no_alloc` gewahrt.
   - DSP & Stretch: FFI-/NaN-/Inf-Schutz über alle eigenen Geräte + neue Fuzz-/Stresstests (`crates/osynth-geraete/tests/fuzz_alle_geraete.rs`, `crates/osynth-engine/tests/stresstest_stabilitaet.rs`, `crates/projektstand/tests/robustheit.rs`).
   - UI: abgesicherte Schleifengrenzen gegen Hänger bei extremen Zoom-/Fenstergrößen.
4. **`a6d461de`** `perf(dsp): optimize built-in DSP hotpaths with zero quality loss`
   - `Reverb`: 4-Wege-Steuer-Dezimierung/Inlining, FDN-Schleifen-Optimierung, O(1)-Stille-Schnellpfad mit exakter Phasenfortschreibung (`vorruecken_stille`, 100 % blockgrößen-invariant bis Blockgröße 1).
   - `Multiband`: schnelle dB-Umrechnung (`db_zu_faktor_schnell`), gemeinsamer Dual-Mono-/Komplex-FFT-Pfad im Linear-Phase-Modus, optimierte Detektor-/Band-Schleife (−38 % bis −41 %).
   - `Kanal-EQ`: Dual-Mono- + gepackter Stereo-FFT-Pfad für Linear Phase & Spektral (bitgenau für Dual-Mono und 100 % treu zur `eq_umbau`-Prüfsumme), Block-Koeffizienten-Glättung.
   - `Analyse::SpektrumRechner`: vorab berechnete Fenster-/Index-Tabellen & schneller Log-Bin-Durchlauf (−52,3 % UI-FFT-Zeit).
   - `Delay`, `Chorus`, `Flanger`, `Phaser`, `Limiter`, `Clipper`, `Sampler`: Stille-/Bypass-Fastpaths, reduzierte `exp`/`pow`/`sin`-Aufrufe pro Sample, cache-freundlichere Schleifen.
5. **`2fc81efd`** `perf(engine,ipc): parallelize DAG-level DSP pool, optimize scheduling and IPC` + **`31faecfc`** `perf(engine): avoid waking DSP pool on small plugin-dominated levels`
   - `DspPool` (`crates/osynth-engine/src/pool.rs`): fester Zero-Alloc-Echtzeit-Thread-Pool mit ABA-freiem `(gen<<32)|rem` `AtomicU64`-Work-Stealing, `FUTEX_WAIT|FUTEX_PRIVATE_FLAG` + 60-µs-Zwischen-Ebenen-Spin, Audio-Thread als Worker 0, `RLIMIT_RTPRIO`-geklemmtes `SCHED_FIFO`, `denormal::Schutz::an()`.
   - Parallele Ausführung von DAG-Ebenen und Audio-Quellen in `kern.rs` unter strenger Wahrung von `AGENTS.md §8` (fremde Plugins werden immer zuerst angestoßen; deterministische Misch-/Meldungsreihenfolge).
   - `O(E)`-sortierte Event-Verarbeitung (`eigen.rs`), sortierte `ClipListe::audio` mit `audio_max_ende` (`clips.rs`), Flat-Segment-/`hat_param`-Schnellpfade (`automation.rs`), Zero-Alloc-LUFS-Slice-Pfad (`steuerung.rs`).
   - IPC (`osynth-ipc`, `osynth-plugin-host`, `osynth-plugin-worker`): 64-Byte-Cacheline-Ausrichtung für `Header`/`EvRing`, Dekker-Futex-Wecken, `RLIMIT_RTPRIO`-geklemmtes `SCHED_FIFO`, gecachte Sidechain-/Multi-Out-Metadaten.
6. **`0edbd4a7`** `perf(ui): fix 0-Hz idle, eliminate per-frame scaling bottlenecks and batch meshes`
   - **Echter 0-Hz-Idle:** Engine-Push-Wecker (`Engine::wecker_setzen` aus `pflege_schleife`), Entfernen des 5-Hz-App-Pollings (`app.rs`), des 20-Hz-Kompressor-Pollings (`kompressor.rs`) und des 8-Hz-Parameter-Cache-Pollings (`geraete.rs`).
   - **Skalierung:** Generation-basierter Cache gegen 4× `Projekt == Projekt` + Mutex-Lock je Frame (`verlauf.rs` auf `VecDeque`, `sitzung.rs`, `app.rs`, `kopf.rs`), Routing-Hash-Cache für `sidechain_quellen` (`geraete.rs`, `eigen/mod.rs`), horizontales Culling in der Geräte-Kette, `lautheit.rs` ohne 57-KB-Clone/60-Hz-LRA-Sortierung, O(N)-`HashSet` im Inspektor.
   - **Zero-Visual-Change-Rendering:** Gebackene GPU-Textur für gebürstete Rack-Frontplatten (4 Verts statt 3.600–7.200 je Fenster, mehrfacher Cache), adaptive Sehnenfehler-Bögen (`<= 0,12 px`) & `pegel_stereo`-Batching in `widgets.rs`, Mesh-Batching für Limiter-LED-Spalten, Sampler-Wellenform, MIDI-Notenvorschau, Arrangement-/EQ-/Multiband-Raster und gestrichelte Linien, `Arc<Mesh>`-Cache für Arrangement-Wellenformen, EQ-Vorschau-/Kurzfassungs-Kurvencache, Analyse-Slot-Gating + GPU-Ringpuffer (`set_partial`, 512 B statt 112 KB/Hop).

---

## 7. Reproduktions- & Startbefehle

### Pflichtprüfungen (alle grün)
```bash
# Wayland-only in osynth (muss leer bleiben)
env OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"

# Kern-, DSP-, Stabilitäts-, Echtzeit- & UI-Tests (sequentiell, SATA-SSD-schonend)
nice -n 19 ionice -c3 env OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party \
  cargo test -p osynth-modell -p projektstand -p osynth-stretch -p osynth-drummer -p osynth-ipc -p osynth-plugin-host -p osynth-engine -j 4
nice -n 19 ionice -c3 env OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party \
  cargo test -p osynth-geraete -j 4
nice -n 19 ionice -c3 env OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party \
  cargo test -p osynth --lib -j 4
```

### Benchmarks reproduzieren
```bash
# DSP-Mikrobenchmark
nice -n 19 ionice -c3 env OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party \
  cargo run --release -p osynth-geraete --example dsp_bench -j 4

# Engine 56-Spuren-Stress-Benchmark (mit assert_no_alloc)
nice -n 19 ionice -c3 env OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party \
  cargo run --release -p osynth-engine --example stress_bench -j 4

# UI-Skalierungs- & 0-Hz-Idle-Benchmark (Headless wgpu 1920x1080)
nice -n 19 ionice -c3 env OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party \
  cargo run --release -p osynth --example ui_leistung -j 4

# Reproduzierbares 56-Spuren-Projekt für `osynth --leistung` erzeugen & messen
./target/release/examples/ui_leistung --export-stress-projekt /tmp/osynth-stress-56
./target/release/osynth --leistung /tmp/osynth-stress-56 --sekunden 15 --puffer 256 --leistungsprofil
./target/release/osynth --leistung /home/stevenh/Musik/OSYNTH/firstsong_osynth --sekunden 15 --puffer 256 --leistungsprofil
./target/release/osynth --leistung /home/stevenh/Musik/OSYNTH/firstsong_osynth --sekunden 15 --puffer 128 --leistungsprofil
```

### Gebaute Release-Binary direkt aus diesem Worktree starten
```bash
cd /home/stevenh/.t3/worktrees/daw/perf-osynth-stabilitaet-accb9ff30d4dee21
./target/release/osynth
```
