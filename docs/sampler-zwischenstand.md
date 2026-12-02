# Zwischenstand: OSYNTH Sampler (OSY-99 / Auftrag 0290)

Eigenes Sampler-Instrument für OSYNTH nach dem Aufbau von Logic Pro Quick Sampler, vollständig gestaltet im OSYNTH-Designsystem (`theme.rs`).

* Recherche: [`docs/sampler-recherche.md`](sampler-recherche.md)
* Messdaten (Leistung): [`docs/messungen/leistung/sampler-64-stimmen.json`](messungen/leistung/sampler-64-stimmen.json) (Gegenprobe vorher: [`sampler-64-stimmen-vorher.json`](messungen/leistung/sampler-64-stimmen-vorher.json))
* Bilder (DP-2 @ 1,7× und HDMI-A-1 @ 1,0×): [`docs/bilder/sampler/`](bilder/sampler/)

---

## 1. Startbefehl

Nach Paketinstallation durch Aleister startet OSYNTH wie gewohnt:

```bash
osynth
```

Oder direkt aus dem Worktree (ohne Paketinstallation):

```bash
target/release/osynth
```

---

## 2. Prüfliste für Steven (bitte leise anfangen!)

> **Gehörschutz:** OSYNTH startet mit Kopfhörer-Deckel (−12 dB) und Ausgangsschutz (+18 dBFS). Bitte trotzdem beim ersten Anspielen von Samples und Filter-Resonanz **leise beginnen**.

1. **Neuen Sampler einfügen & Sample aus der Bibliothek laden**
   * Im Arrangement auf `+` klicken → **„Spur mit OSYNTH Sampler“** (oder **„OSYNTH Sampler“** aus der Plugins-Leiste auf eine MIDI-Spur bzw. unter die letzte Spur ziehen).
   * Ein Sample aus der linken **Samples-Bibliothek** (oder aus Dolphin) auf das offene Sampler-Fenster ziehen → es erscheinen die zwei Ablagezonen **„Original“** und **„Optimiert“**.
   * Einmal auf **Original** ablegen (behält Grundton/Pegel/Länge), einmal ein tonales Pad/Synth-Sample auf **Optimiert** ablegen (Stille am Rand wird gekürzt, Pegel auf −1 dBFS angeglichen, Grundton per YIN erkannt, bei gehaltenen Klängen automatisch ein Loop gesetzt).
   * Gegenprobe **Alt-Ablage**: Ein Sample aus der Bibliothek mit gedrückter **Alt-Taste** unter die letzte Spur ziehen → erzeugt direkt eine MIDI-Spur mit OSYNTH Sampler und öffnet das Fenster.
2. **Classic-Modus & Wellenform**
   * Start- (`S`), Ende- (`E`), Fade- und Loop-Marker (`LS` / `LE`) in der Wellenform ziehen; per Mausrad hineinzoomen (`Umschalt + Mausrad` zum Verschieben).
   * Loop-Modi durchprobieren: **Vorwärts**, **Rückwärts**, **Ping-Pong**, **Ausklang** (Loop läuft beim Halten, nach Loslassen läuft der Rest bis Sample-Ende aus) + **Xfade**.
   * **Flex** / **Tempo folgen** und **Speed** (`1/8` bis `8`) testen.
   * Über das **Zahnrad-Menü** oben rechts: *Optimieren*, *Stille abschneiden*, *Tonhöhe erkennen*, *Loop automatisch suchen*, *Auf Start–Ende zuschneiden (Crop)*, *Tempo aus Loop-Länge ableiten*.
3. **One-Shot-Modus**
   * Auf **One Shot** schalten, Drum-Sample laden, kurz antippen → Sample spielt unabhängig von Note-Off vollständig aus.
4. **Slice-Modus & MIDI-Muster**
   * Drum-Loop laden, auf **Slice** schalten.
   * Slice-Arten prüfen: **Transienten** (mit Empfindlichkeit-Regler, nutzt `osynth-stretch::transienten`), **Raster** (`1/4`…`1/32 T`), **Gleich groß** (`2…64`), **Manuell** (Doppelklick setzt Slice, Ziehen verschiebt, Rechtsklick löscht).
   * Klick auf eine Noten-Marke (`C 1`, `C# 1`, …) hört den Slice direkt vor.
   * **Gate** und **Bis Ende** testen.
   * Auf **MIDI-Muster** klicken → legt direkt einen MIDI-Clip mit aufsteigender chromatischer Slice-Folge in der Spur an.
5. **Synthese-Deck (LFO 1/2, Mod-Matrix, Pitch, Filter, Amp)**
   * **Filter** einschalten, durch die 12 Modelle wechseln (u. a. *LP 24 dB Warm*, *LP 24 dB Fett*, *LP 12 dB Rau*, *HP 24 dB*, *BP*, *Notch*, *Peak*), Cutoff, Resonanz, Drive, Filter-Hüllkurve und Key-Tracking prüfen.
   * **Hüllkurven** direkt im Graphen ziehen (A/H/D/S/R) und Modus-Pille (`AD` / `AR` / `AHD` / `ADSR` / `AHDSR`) umschalten.
   * **LFO 1 / LFO 2** (Sync, Wellenformen, Poly/Mono, Ziel/Via) und **MOD**-Reiter (8 Mod-Matrix-Slots) testen.
   * **Pitch**: Halbtöne, Fein, Glide (mit `Mono` oder `Legato` bei Amp → Polyphonie), Pitchbend, Sustain-Pedal (CC 64), Modwheel (CC 1).
   * **Automation**: Einen Parameter (z. B. Filter Cutoff) per Touch/Latch aufzeichnen und im Read-Modus wiedergeben.
6. **Audio aus dem Arrangement in den Sampler**
   * Rechtsklick auf einen Audioclip → **„In OSYNTH Sampler öffnen“**, oder einen einzelnen Audioclip direkt in ein offenes Sampler-Fenster ziehen.
7. **Recorder-Modus & OSY-74 (Eingangs-Disziplin)**
   * Auf **Recorder** schalten: im Leerlauf zeigt die Statuszeile *„Bereit · Eingang geschlossen“* (PipeWire-Aufnahme-Eingang bleibt unverbunden).
   * **Mithören** ein-/ausschalten oder Aufnahme (**Sofort** / **Ab Schwellwert** mit ziehbarer Schwellwert-Linie) starten und stoppen → die Aufnahme landet als 32-Bit-WAV im Projektspeicher, der Sampler springt in den Classic-Modus, und der Eingang schließt sofort wieder.
8. **Speichern, Undo & Neustart**
   * `Strg+Z` / `Strg+Umschalt+Z` prüfen, Projekt sichern, OSYNTH schließen und neu öffnen → Sample, Einstellungen, Slices und Automation sind vollständig wieder da.

---

## 3. Messwerte & Prüfbelege

### Klang & Resampling (`osynth-geraete --test sampler`)
* **Aliasing-Unterdrückung (+12 Halbtöne, 15 kHz @ 48 kHz):** **165,8 dB** (Nutzton −8,0 dB, Faltprodukt bei 18 kHz −173,8 dB)
* **Aliasing-Unterdrückung (+24 Halbtöne, 15 kHz @ 48 kHz):** **152,1 dB** (Nutzton −8,0 dB, Faltprodukt bei 12 kHz −160,1 dB)
* **Filter-Sperrdämpfung (LP 24 dB Warm, 3 Oktaven über Cutoff):** **−73,3 dB** (Soll 4-Pol: −72,2 dB)
* **Echtzeit im Audio-Thread (`assert_no_alloc`):** **0 Heap-Allokationen** bei 16 Stimmen + Filter + Drive + LFO + Mod-Matrix + lockfreiem Sample-Tausch
* **Blockgrößen-Invarianz:** Blockgröße 1 vs. 256 bitgleich (inkl. Filter, LFO, Hüllkurven, Loop)
* **Selbstheilung:** NaN/Inf im Sample oder Filter werden ohne Ausbreiten abgefangen

### Leistung (`osynth --leistung`, 4 Instanzen × je 16 Stimmen = **64 aktive Stereo-Stimmen** mit 24-dB-Filter, 2×-OS-Drive, Loop und LFO, stumm über PipeWire, 48 kHz, Puffer 512 = 10,67 ms, `nice -n 19`, **ohne** Leistungsprofil):

| Kennzahl | Vorher (vor DSP-Optimierung) | Nachher (mit Cache/Chunking/fast-math) |
|---|---|---|
| Mittel je Block | 49,3 % | **24,8 %** |
| 50 % der Blöcke | < 100 % | **< 2 %** |
| 99 % der Blöcke | > 100 % | **< 80 %** |
| Höchstwert | 144,8 % (15,45 ms) | **96,5 % (10,29 ms)** |
| Audio-Server-Aussetzer (xruns) | 0 | **0** |
| Blöcke über 100 % | 121 | **0** |
| Verpasste Plugin-Blöcke | 0 | **0** |
| Größte Aufruf-Verspätung | 10,89 ms | **0,28 ms** |
| Seitenfehler im Audio-Thread | 0 klein / 0 groß | **0 klein / 0 groß** |

*(Mit aktivem OSYNTH-Leistungsprofil im Normalbetrieb sinkt die Rechenzeit noch weiter auf rund 40 % dieser Werte.)*

### Plattform, Designsystem & Tests
* **Wayland-only:** `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` ist **leer**; bei den echten Monitor-Aufnahmen (`tools/ui_shots.sh`) **0 X11-Verbindungen**, `fractional-scale` `preferred_scale(120)` (1,0× HDMI-A-1) und `preferred_scale(204)` (1,7× DP-2).
* **Designsystem:** `cargo test -p osynth --test designsystem` **grün** mit **0 neuen Ausnahmen** (`theme.rs`-Farbrollen, Schriftstufen, Radien und 1-px-Striche).
* **Automatisierte Tests:** alle betroffenen Crates grün (`osynth-modell` 64, `osynth-geraete` 86 + Integration + 7 Sampler-DSP/Akustik/No-Alloc, `osynth-stretch` 13, `projektstand` 43, `osynth-engine` 89 + `sampler` [inkl. OSY-74 & 64 Stimmen] + `leistung` + `echtzeit` + `automation` + `bitgleich` + `eingang`, `osynth-messplatz` alle, `osynth` inkl. `designsystem`, `eigen_sampler`, `eigen_eq`, `eigen_werkzeug`, `eigen_limiter`, `eigen_sichern`, `spuren_ablage`, `mixer_inserts`).

---

## 4. Bildschirmfotos

### Echte Monitor-Aufnahmen (`tools/ui_shots.sh`)
* DP-2 (3840×2160, Skalierung 1,7×): [`docs/bilder/sampler/sampler-monitor-DP-2.png`](bilder/sampler/sampler-monitor-DP-2.png)
* HDMI-A-1 (1920×1080, Skalierung 1,0×): [`docs/bilder/sampler/sampler-monitor-HDMI-A-1.png`](bilder/sampler/sampler-monitor-HDMI-A-1.png)

### Alle Ansichten in OSYNTH (`ansicht`)
* Leer (Ablagezonen **Original** / **Optimiert**): [`docs/bilder/sampler/sampler-leer-1506x847@1.7.png`](bilder/sampler/sampler-leer-1506x847@1.7.png)
* Classic (Stereo-Wellenform, Loop, Live-Abspielköpfe, Geräte-Kette): [`docs/bilder/sampler/sampler-classic-1506x847@1.7.png`](bilder/sampler/sampler-classic-1506x847@1.7.png) und [`sampler-classic-1920x1080@1.png`](bilder/sampler/sampler-classic-1920x1080@1.png)
* Slice (Transienten-Marker, Noten-Marken, MIDI-Muster): [`docs/bilder/sampler/sampler-slice-1506x847@1.7.png`](bilder/sampler/sampler-slice-1506x847@1.7.png)
* Recorder (Schwellwert-Marker, Eingangspegel, OSY-74): [`docs/bilder/sampler/sampler-recorder-1506x847@1.7.png`](bilder/sampler/sampler-recorder-1506x847@1.7.png)

---

## 5. Offene Bedienfragen für Steven (mit Vorschlag)

Alle Stellen sind im Code sauber an einzelnen Konstanten/Standardwerten getrennt und schnell änderbar:

1. **Sample unter die letzte Spur ziehen → Sampler-Spur:**
   * **Aktuell:** Normales Ablegen erzeugt weiterhin eine Audiospur (mit Hinweis *„Neue Audiospur (Alt: OSYNTH Sampler)“*); mit gedrückter **Alt-Taste** (`SAMPLER_ABLAGE_TASTE_ALT` in `crates/osynth/src/eigen/sampler.rs`) entsteht eine MIDI-Spur mit OSYNTH Sampler (Importart `Original`).
   * **Vorschlag:** So beibehalten – oder soll `Alt` mit **Optimiert** statt `Original` importieren, oder lieber ein kleines Auswahl-Popup (`Audiospur | Sampler Original | Sampler Optimiert`) erscheinen?
2. **Filter beim neuen Sampler standardmäßig aus:**
   * **Aktuell:** `filter_an = false` (wie Logic Quick Sampler, unverfälschter Sample-Klang direkt nach dem Laden).
   * **Vorschlag:** So lassen, damit Drums und One-Shots ohne Klangfärbung starten.
3. **Slice-Starttaste `C 1` (MIDI 36) & Vorhören:**
   * **Aktuell:** Slice 1 liegt auf `C 1` (Logic-Standard), Klick auf die Noten-Marke in der Wellenform triggert die Note live.
   * **Vorschlag:** Beibehalten; bei Wunsch können wir beim Klick auch das Loslassen der Maus als Note-Off senden (für `Gate`-Modus).
4. **Offen / für eine spätere Runde zurückgestellt:**
   * **Nulldurchgang-Snap live beim Ziehen von Markern:** Die Offline-Funktion `nulldurchgang_suchen` ist im DSP-Kern und beim „Optimiert“-Import aktiv; das Einrasten beim Ziehen in der UI nutzt aktuell Raster und Transienten (Nulldurchgang-Snapping beim Live-Ziehen bräuchte Zugriff auf Roh-PCM im UI-Thread).
   * **Mono-/Poly-Pitch-Anzeige in Cent-Skala beim Optimiert-Menü** und eigene Werks-Presets für den Sampler (Preset-Speichern/-Laden über den gemeinsamen OSYNTH-Preset-Kopf funktioniert bereits vollständig).
