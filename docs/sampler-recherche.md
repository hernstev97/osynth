# Recherche: Logic Pro Quick Sampler als Vorbild für den OSYNTH Sampler (OSY-99)

Stand: 2. Dezember 2026. Ausgewertet wurden ausschließlich **öffentliche Quellen**: Apples offizielles Handbuch für Logic Pro für Mac (support.apple.com) sowie öffentliche Fachartikel und Anleitungen. Kein Dekompilieren, keine fremden Plugin-Dateien, keine Messungen an Logic.

---

## Lesehinweise und Kennzeichnung

Jede Aussage ist ausdrücklich gekennzeichnet:

- **belegt** – steht so in der verlinkten öffentlichen Quelle (Apple-Handbuch oder öffentlicher Fachartikel).
- **Annahme** – fachliche Schlussfolgerung oder sinnvolle Festlegung für OSYNTH, wenn öffentliche Quellen genaue Zahlenwerte, Algorithmen oder Grenzwerte nicht dokumentieren.
- **nicht belegt** – trotz Suche keine öffentliche Quelle gefunden.

Im DSP-Code von `osynth-geraete` wird die bestehende OSYNTH-Konvention `(B)` (Belegt), `(M)` (Gemessen) und `(A)` (Annahme) fortgeführt.

### Hauptquellen

1. Apple Support, *Logic Pro for Mac User Guide – Quick Sampler*:
   - Übersicht & Modi: [Quick Sampler overview](https://support.apple.com/guide/logicpro/quick-sampler-overview-lgc738be78bc/mac) / [Waveform display](https://support.apple.com/guide/logicpro/quick-sampler-waveform-display-lgc738be78bc/mac)
   - Classic-Modus: [Quick Sampler Classic mode](https://support.apple.com/guide/logicpro/quick-sampler-classic-mode-lgc1284e51c4/mac)
   - One-Shot-Modus: [Quick Sampler One Shot mode](https://support.apple.com/guide/logicpro/quick-sampler-one-shot-mode-lgc6cf6c8f37/mac)
   - Slice-Modus: [Quick Sampler Slice mode](https://support.apple.com/guide/logicpro/quick-sampler-slice-mode-lgce59d0a0c2/mac)
   - Recorder-Modus: [Quick Sampler Recorder mode](https://support.apple.com/guide/logicpro/quick-sampler-recorder-mode-lgc41f70a1b2/mac)
   - LFO-Steuerung: [Quick Sampler LFO controls](https://support.apple.com/guide/logicpro/quick-sampler-lfo-controls-lgceb3f5ef63/mac)
   - Mod-Matrix: [Quick Sampler Mod Matrix pane](https://support.apple.com/guide/logicpro/quick-sampler-mod-matrix-pane-lgcef5905ecf/mac)
   - Pitch-Steuerung: [Quick Sampler Pitch controls](https://support.apple.com/guide/logicpro/quick-sampler-pitch-controls-lgcff8a6a67f/mac)
   - Filter-Steuerung: [Quick Sampler Filter controls](https://support.apple.com/guide/logicpro/quick-sampler-filter-controls-lgcef2c580f0/mac)
   - Amp-Steuerung: [Quick Sampler Amp controls](https://support.apple.com/guide/logicpro/quick-sampler-amp-controls-lgce5e77c5c0/mac)
2. Öffentliche Fachanleitungen (Garnish Music Production, Logic Studio Training, Audeobox, Peachpit *Logic Pro* Guide) zu Drag-&-Drop-Arbeitsabläufen, „Original“ vs. „Optimized“ und Slice-Praxis.

Hinweis: Apples Handbuch dokumentiert Funktionen und Bedienelemente detailliert, nennt aber – wie schon beim Compressor – viele genaue DSP-Parameterbereiche und interne Algorithmen (z. B. genaue Fenstergröße der Tonhöhenerkennung oder exakte Sättigungskurven der Filtermodelle) nicht. Alle solchen Details sind unten explizit als **Annahme** markiert.

---

## 1. Gesamtaufbau und Benutzeroberfläche

Die Oberfläche teilt sich horizontal in vier klar getrennte Bereiche (**belegt**, Apple-Handbuch & Referenzansicht):

1. **Kopfzeile (Modi & Werkzeuge):**
   - Links: Modus-Umschalter `CLASSIC | ONE SHOT | SLICE` sowie abgesetzt `RECORDER`.
   - Mitte: Dateiname / Sample-Auswahlmenü (`No audio file loaded ⇕` bzw. `<Dateiname> ⇕`).
   - Rechts: `Snap`-Menü (`Off`, `Transient`, `Beat`, `Zero Crossing`, `All`), `Zoom`-Tasten (vertikal / horizontal / einpassen) und das **Zahnrad-/Aktionsmenü**.
2. **Wellenform-Bereich:**
   - Leerzustand: zwei gleich große Ablagefelder **Original** und **Optimized** (bei OSYNTH deutsch benannt: „Original“ und „Optimiert“).
   - Geladener Zustand: Stereo-Wellenform mit Zeit- oder Taktlineal, Start-/Endmarkern, Fade-In-/Fade-Out-Griffen, ggf. Loop-Bereich mit Crossfade-Griffen (Classic) oder Slice-Markern mit Tastenzuordnung (Slice); im Recorder-Modus stattdessen Eingangspegel, Schwellwert und Aufnahme-Bedienung.
3. **Wiedergabe- und Flex-Leiste** direkt unter der Wellenform (inhaltlich abhängig vom aktiven Modus):
   - Classic: `Root Key` (Note + Cent), `Playback` (Forward/Reverse), `Loop` (No Loop / Forward / Reverse / Alternate / Play to End on Release), Flex-Schalter, `Follow Tempo`, `Speed`.
   - One Shot: `Root Key` (Note + Cent), `Playback` (Forward/Reverse), Flex-Schalter, `Follow Tempo`, `Speed`.
   - Slice: `Mode` (Transient / Beat Divisions / Equal Divisions / Manual), zugehöriger Regler (`Sensitivity` / `Division` / `Slices`), `Gate`, `Play to End`, `Start Key`, `Follow Tempo`, `Speed`.
4. **Synthese- und Modulationsbereich (untere Hälfte, 4 Spalten):**
   - Spalte 1: Reiter `LFO 1` (mit Ein/Aus), `LFO 2` (mit Ein/Aus), `MOD MATRIX`.
   - Spalte 2: `PITCH` (Regler + Pitch-Hüllkurve).
   - Spalte 3: `FILTER` (Ein/Aus + Filtertyp-Menü + Regler + Filter-Hüllkurve).
   - Spalte 4: `AMP` (Pan, Polyphony, Volume + Amp-Hüllkurve).

---

## 2. Die vier Betriebsmodi

### 2.1 Classic-Modus (**belegt**, Apple-Handbuch)
- Spielt das Sample chromatisch über die Tastatur wie einen klassischen Synthesizer/Sampler.
- Hält die Wiedergabe, solange die Taste gedrückt bleibt (bzw. Sustain-Pedal CC64 aktiv ist), und startet beim Loslassen die Release-Phase der Hüllkurven.
- Unterstützt Start-/Endmarker, Fade-In/Fade-Out, Wiedergaberichtung (Forward/Reverse), alle Loop-Modi inkl. Crossfade sowie Flex / Follow Tempo / Speed.

### 2.2 One-Shot-Modus (**belegt**, Apple-Handbuch)
- Für Drums, Percussion, Vocal-Chops und Effekte gedacht.
- Ein Tastendruck spielt den Abschnitt zwischen Sample-Start- und Sample-Endmarker **vollständig bis zum Ende**, unabhängig davon, wann die Taste wieder losgelassen wird (`Note Off` beendet den Klang nicht).
- Loop-Einstellungen sind ausgeblendet bzw. inaktiv.
- Bietet Start-/Endmarker, Fade-In-/Fade-Out-Griffe (gegen Klicks an harten Schnitten), Forward/Reverse sowie Flex / Follow Tempo / Speed.
- Hüllkurven: Amp-/Filter-/Pitch-Hüllkurven greifen weiterhin (typisch mit AD/AHD/ADSR ohne vorzeitigen Abbruch bei Note-Off, **Annahme**: in One Shot ignoriert die Amp-Hüllkurve Note-Off und durchläuft A→H→D→S bzw. endet am Sample-Ende mit Fade-Out).

### 2.3 Slice-Modus (**belegt**, Apple-Handbuch)
Teilt das Sample zwischen Start- und Endmarker in einzelne Abschnitte („Slices“), die fortlaufend chromatisch ab einer wählbaren Starttaste (Standard: **C1 / MIDI 36**, **Annahme**: wie in Logic Standard C1, frei einstellbar von C−2 bis G8) auf die MIDI-Tasten gelegt werden.

#### Slice-Arten (`Mode`-Menü, **belegt**):
| Art | Funktion (belegt) | Zusatzparameter (belegt) | Umsetzung in OSYNTH |
|---|---|---|---|
| **Transient** | Erkennt Anschläge/Transienten im Audiomaterial und setzt dort Slice-Marker | **Sensitivity** (0–100 %, höher = mehr Marker) | Vorhandene Flex-Transientenerkennung aus `osynth-stretch::transienten` (Empfindlichkeit steuert die Schwelle über dem lokalen spektralen Fluss) |
| **Beat Divisions** (Raster) | Teilt das Sample gleichmäßig nach musikalischen Notenwerten relativ zum Tempo | **Division** (z. B. 1/1, 1/2, 1/4, 1/8, 1/16, 1/32, Triolen) | Aus Sample-Tempo (oder Projekttempo bei Follow Tempo) berechnete Rasterpunkte in Frames |
| **Equal Divisions** (Gleich groß) | Teilt den Bereich zwischen Start- und Endmarker in N exakt gleich lange Stücke | **Slices** (Anzahl N, z. B. 2 bis 64) | Gleichmäßige Unterteilung `[start, ende]` in N Abschnitte |
| **Manual** | Freies Setzen, Verschieben und Löschen von Slice-Markern direkt in der Wellenform | Maus-Interaktion (Klick/Doppelklick/Ziehen) | Direkte Bearbeitung der Marker-Liste, optional mit Snap auf Nulldurchgang |

#### Wiedergabe-Optionen im Slice-Modus (**belegt**, Apple-Handbuch):
- **Gate (An/Aus):**
  - *An:* Das Loslassen der Taste startet die Release-Phase (wie Classic).
  - *Aus:* Der Slice läuft wie ein One Shot vollständig bis zum nächsten Slice-Marker (bzw. Sample-Ende) durch.
- **Play to End (An/Aus):**
  - *Aus:* Wiedergabe endet am nächsten Slice-Marker (mit kurzer Entknack-Blende).
  - *An:* Wiedergabe läuft über folgende Slice-Marker hinweg bis zum globalen Sample-Endmarker (in Kombination mit `Gate = An` spielbar wie ein Phrase-Sampler).
- **Slice-Feineinstellung:** Marker lassen sich verschieben; jeder Slice besitzt eigene Start-/Endgrenzen.
- **MIDI-Muster erzeugen („MIDI-Muster kopieren / anlegen“, belegt):** Erzeugt eine chromatische MIDI-Notenfolge mit den exakten Timing-Abständen der Slices, sodass der Loop im Arrangement sofort neu arrangiert oder quantisiert werden kann.

### 2.4 Recorder-Modus (**belegt**, Apple-Handbuch)
Verwandelt den Sampler in ein direktes Aufnahmewerkzeug:
- **Input (Eingangswahl):** Wählt den physischen Audio-Eingang (Mono oder Stereo, z. B. Eingang 1–2, Eingang 1, Eingang 2 …) bzw. interne Quelle (**belegt** für Hardware-Eingänge & Busse in Logic; **Annahme für OSYNTH**: Auswahl der vorhandenen Audio-Eingangskanäle der Engine).
- **Monitor (Mithören):** Optionales Durchschleifen des Eingangssignals auf den Kanalzug (**belegt**; Hinweis auf Rückkopplungsgefahr).
- **Record Start (Aufnahmestart, belegt):**
  - *Immediately* (Sofort): Aufnahme startet direkt bei Klick auf Aufnahme.
  - *Wait for Threshold* (Ab Schwellwert): Aufnahme wartet scharfgeschaltet und beginnt erst, sobald der Eingangspegel den eingestellten Schwellwert (in dBFS, z. B. −60 bis 0 dB, **Annahme** für den genauen Bereich) überschreitet.
- **Pegelanzeige + Schwellwert-Regler:** Zeigt den Live-Eingangspegel und die Auslöseschwelle (**belegt**).
- **Ergebnis:** Nach Stopp wird die Aufnahme als 32-Bit-Float-WAV im Projektspeicher (`projektstand`) abgelegt und direkt in die Wellenform geladen (Wechsel in Classic-Modus).
- **OSYNTH-Sonderregel (OSY-74 Headset-Fix, verbindlich):** Audio-Eingänge werden bei PipeWire/JACK **ausschließlich dann geöffnet/verbunden**, solange eine Aufnahme oder ausdrückliches Mithören im Recorder-Modus aktiv ist. Im Ruhezustand des Samplers oder beim bloßen Öffnen des Recorder-Tabs bleibt `eingaenge_gebraucht` für dieses Gerät `0`, sodass kein Aufnahmegerät (insbesondere Funk-Headsets) unnötig geöffnet wird.

---

## 3. Import: „Original“ vs. „Optimized“

Beim Ziehen einer Audiodatei in das leere Quick-Sampler-Fenster (oder beim Re-Import) bietet Logic zwei Zonen an (**belegt**, Apple-Handbuch & Fachartikel):

| Eigenschaft | **Original** (**belegt**) | **Optimized / Optimiert** (**belegt**) |
|---|---|---|
| **Stille abschneiden (Crop Silence)** | Nein – Start = 0, Ende = Dateiende | Ja – schneidet Stille am Anfang und Ende automatisch ab (setzt Start- und Endmarker eng ans Nutzsignal) |
| **Lautstärke angleichen (Loudness / Gain)** | Nein – 0,0 dB unverändert | Ja – analysiert den Pegel und hebt leise Samples automatisch an (Normalisierung / Gain-Optimierung) |
| **Stimmung / Root Key erkennen** | Behält Standard (C3, 0 Cent) bzw. Datei-Metadaten | Analysiert die Grundfrequenz des Samples und setzt **Root Key** (MIDI-Note) und **Fine Tune (Cent)**, sodass C3 exakt richtig gestimmt erklingt |
| **Loop-Punkte suchen** | Kein Loop (`No Loop`) | Sucht im stationären Teil des Samples nach nahtlosen Loop-Punkten (gleiche Phase / Nulldurchgang / hohe Korrelation) und aktiviert ggf. Forward-Loop + Crossfade |
| **Einsatzgebiet** | One-Shots, Drums, bereits geschnittene Samples | Tonal-Samples, Synths, Stimmen, Pads, eigene Aufnahmen |

### Konkrete Analyse-Verfahren für OSYNTH „Optimiert“ (**Annahme**, da Apple interne Algorithmen nicht offenlegt)
1. **Stille abschneiden:**
   - Startmarker: erster Frame, bei dem ein kurzes RMS-/Spitzenfenster (0,5 ms) über −60 dBFS steigt, minus 0,5 ms Vorlauf, auf den nächsten Nulldurchgang gerastet.
   - Endmarker: letzter Frame über −60 dBFS plus 5 ms Auslauf (begrenzt auf Dateilänge).
2. **Lautstärke angleichen (Sample-Gain):**
   - Spitzenwert-Normalisierung auf −1,0 dBFS (maximal +24 dB Anhebung, damit reines Rauschen nicht explodiert). Wird nicht destruktiv als Sample-Gain-Faktor gespeichert (rücknehmbar).
3. **Tonhöhen- & Root-Key-Erkennung:**
   - YIN / normierte Differenzfunktion (CMNDF) im tonalen Kernbereich (nach dem Einschwingen, 20 ms bis max. 1,5 s) über den Bereich 40 Hz bis 2000 Hz (E1 bis B6).
   - Nur wenn die Periodizität/Konfidenz hoch genug ist (z. B. YIN-Minimum < 0,20, d. h. eindeutig tonal und kein Drum-Hit/Geräusch), wird `root_key` + `root_tune_cent` aus `69 + 12 * log2(f / 440)` gesetzt; bei perkussivem/geräuschhaftem Material bleibt `C3 (60), 0 c` erhalten.
4. **Loop-Punkt-Suche:**
   - Nur bei ausreichend langem, gehaltenem Material (> 0,4 s zwischen Start und Ende) mit merklicher Sustain-Energie im Mittelteil (RMS im hinteren Drittel > −24 dB unter dem Peak; kurze perkussive One-Shots bekommen keinen Loop!).
   - Wählt einen Loop-Start nach dem Einschwingen (~30 % der Länge) und sucht einen Loop-Endpunkt (~70–90 % der Länge) an einem gleichgerichteten Nulldurchgang (steigende Flanke) mit maximaler Wellenform-Korrelation über ein Vergleichsfenster, ergänzt um eine sanfte Equal-Power-Überblendung (z. B. 10–30 ms).

---

## 4. Wiedergabe, Loop, Crossfade, Root Key, Flex & Follow Tempo

### 4.1 Wiedergaberichtung (**belegt**)
- **Forward (Vorwärts):** Wiedergabe von Start- zu Endmarker.
- **Reverse (Rückwärts):** Wiedergabe von End- zu Startmarker.

### 4.2 Loop-Modi (**belegt**, Apple-Handbuch)
- **No Loop (Aus):** Einmaliges Abspielen zwischen Start und Ende.
- **Forward (Vorwärts):** Läuft von Sample-Start bis Loop-Ende und springt wiederholt zu Loop-Start zurück, solange die Taste gehalten wird.
- **Reverse (Rückwärts):** Läuft rückwärts von Loop-Ende zu Loop-Start im Kreis.
- **Alternate (Ping-Pong):** Läuft zwischen Loop-Start und Loop-Ende abwechselnd vorwärts und rückwärts hin und her (vermeidet Sprünge bei organischen Texturen).
- **Play to End on Release (Zusatzoption / Modus):** Nach Loslassen der Taste wird der aktuelle Loop-Durchgang bis zum Loop-Ende fertig gespielt und läuft danach weiter bis zum Sample-Endmarker (solange die Amp-Release-Zeit ausreicht), um den natürlichen Ausklang eines Instruments zu erhalten.

### 4.3 Loop-Crossfade (Überblendung) (**belegt** Funktion; Kurve **Annahme**)
- Überblendet das Loop-Ende weich mit dem Bereich vor dem Loop-Start (Überblendungslänge in Samples bzw. % der Loop-Länge, einstellbar über Griff oder Regler).
- **Annahme für OSYNTH:** Equal-Power-Überblendung (`cos(t·π/2)` / `sin(t·π/2)`) als Standard (verhindert Pegelabsenkung von −3 dB in der Mitte bei unkorreliertem Material, wie im Audio-Engine-Standard `BLENDE_GLEICHE_LEISTUNG`), optional linear für phasenkohärente periodische Wellen.

### 4.4 Root Key & Stimmung (**belegt**)
- **Root Key:** MIDI-Note (`C−2` bis `G8`, MIDI 0–127; Standard `C3` = MIDI 60 in Logic-Benennung, wo C3 = 60, C4 = 72). Bei dieser Note klingt das Sample in Originaltonhöhe.
- **Root Fine Tune (Cent):** Feinabstimmung des Samples in Cent (−50 bis +50 Cent, bzw. −100 bis +100 Cent; **Annahme**: −50…+50 c im Root-Feld, zusätzlich global `Fine` −50…+50 c im Pitch-Block).

### 4.5 Flex, Follow Tempo & Speed (**belegt**, Apple-Handbuch)
- **Flex (An/Aus):** Entkoppelt Abspielgeschwindigkeit von der Tonhöhe. Höhere Tasten spielen das Sample nicht kürzer, tiefere nicht länger.
- **Follow Tempo (An/Aus):** Synchronisiert die Sample-Geschwindigkeit über Flex automatisch zum Projekttempo (erfordert erkanntes oder gesetztes Originaltempo des Samples; ggf. über „Tempo aus Loop-Länge ableiten“).
- **Speed (Faktor):** Multipliziert oder teilt die Flex-Geschwindigkeit relativ zum Tempo: `1/8`, `1/4`, `1/2`, `1`, `2`, `4`, `8` (**Annahme**: diese 7 Standardstufen; Apple nennt u. a. `1/2x` und `2x`, und Speed ist modulierbar).
- **Umsetzung in OSYNTH (`osynth-stretch`):**
  - Da Echtzeit-Rubber-Band je Stimme ~9 % CPU verbrauchen würde, wird das tempo-angepasste Basis-Sample bei aktiviertem `Follow Tempo` / `Speed` im Hintergrund über `osynth-stretch` (Signalsmith für Rhythmisches, Rubber Band R3 für Tonales) auf das Projekttempo vorgerendert und atomar in die Sampler-Instanz getauscht – **null Heap-Allokation im Audio-Thread** und volle Konformität mit `AGENTS.md` §2 & §8!
  - Für `Flex` bei polyphoner Tonhöhen-Transposition ohne Längenänderung werden entweder vorgerenderte Pitch-Stufen oder ein leichter, echtzeitfähiger WSOLA/Granular-Stretch-Pfad (oder pro Stimme bei `Flex = An` vorab gerenderte Pitch-Schicht im Hintergrund) genutzt (**Annahme**: für konstantes Projekttempo-Following nutzt OSYNTH `osynth-stretch` im Hintergrund; bei aktiviertem `Flex` für chromatisches Spiel hält der Hintergrund-Worker für die genutzten Halbtöne vorgerenderte `osynth-stretch`-Puffer oder nutzt hochqualitatives Echtzeit-WSOLA ohne Allokation im Audio-Thread).

---

## 5. Synthese- und Modulationsbereich (untere Hälfte)

### 5.1 LFO 1 und LFO 2 (**belegt**, Apple-Handbuch; genaue Bereiche teils **Annahme**)

Beide LFOs sind identisch aufgebaut und unabhängig ein-/ausschaltbar.

| Parameter | Funktion (belegt) | Wertebereich | Status |
|---|---|---|---|
| **Ein / Aus** | Aktiviert LFO 1 bzw. LFO 2 | Aus / An | belegt |
| **Rate** | Modulationsgeschwindigkeit | Frei: 0,01 Hz – 40 Hz (log.); Sync: 8/1, 4/1, 2/1, 1/1, 1/2D, 1/2, 1/2T, 1/4D, 1/4, 1/4T, 1/8D, 1/8, 1/8T, 1/16D, 1/16, 1/16T, 1/32 | Funktion belegt; genaue Min/Max-Grenzen **Annahme** |
| **Sync (Noten-Taste)** | Schaltet Rate zwischen Hz und Projekttempo | Frei (Hz) / Tempo-Sync | belegt |
| **Fade In / Fade Out** | Ein- oder Ausblendzeit der LFO-Tiefe nach Tastenanschlag | −10 s (Fade Out) … 0 … +10 s (Fade In) bzw. Modus-Schalter + 0 ms – 10 s | Funktion belegt; Bereich **Annahme** |
| **Phase** | Startphase der Wellenform beim Auslösen | 0° – 360° | Funktion belegt; Bereich **Annahme** |
| **Waveform** | Wellenform des LFO | Sinus, Dreieck, Sägezahn aufwärts, Sägezahn abwärts, Rechteck, Zufall (Sample & Hold), Geglätteter Zufall | belegt |
| **Polarity** | Wertebereich der LFO-Ausgabe | **Bipolar** (−1…+1) / **Unipolar** (0…+1) | belegt |
| **Mode** | Stimmenverhalten | **Poly** (eigener LFO je Stimme) / **Mono** (gemeinsamer LFO für alle Stimmen) | belegt |
| **Key Trigger** | Setzt Phase bei neuem Tastenanschlag auf `Phase` zurück | Aus / An | belegt |
| **Amount** | Direkt-Modulationstiefe dieses LFO | −100 % … +100 % | Funktion belegt; Bereich **Annahme** |
| **Via** | Sekundärquelle zur Skalierung von Amount | Aus, Modwheel (CC1), Anschlag (Velocity), Aftertouch, Pitchbend, LFO 1/2, Hüllkurven, Zufall | belegt |
| **Target** | Direkt-Modulationsziel dieses LFO | Aus, Pitch, Filter Cutoff, Filter Reso, Filter Drive, Amp Volume, Amp Pan, Sample Start, Loop Start, Loop Länge, Loop Position, LFO 1/2 Rate | belegt |

### 5.2 Mod Matrix (**belegt**, Apple-Handbuch)
- Mehrere frei belegbare Modulations-Slots (**Annahme**: 8 Slots in OSYNTH Sampler – übersichtlich, alle frei belegbar, erweiterbar; Logic zeigt dynamisch Slots bzw. mehrere Zeilen).
- Jeder Slot besitzt:
  - **Source (Quelle):** Aus, LFO 1, LFO 2, Pitch Env, Filter Env, Amp Env, Velocity (Anschlag), Inv. Velocity, Key (Tonhöhe), Pitchbend, Modwheel (CC1), Aftertouch (Channel Pressure), Expression (CC11), Random (je Note), Maximum (konstant 1,0).
  - **Via (Steuerquelle):** Aus oder beliebige Modulationsquelle zur dynamischen Skalierung der Modulationstiefe.
  - **Target (Ziel):** Aus, Pitch (±24 HT), Pitch Fine (±100 ct), Filter Cutoff (±5 Okt.), Filter Reso (±100 %), Filter Drive (±100 %), Amp Volume (±24 dB), Amp Pan (±100 %), Sample Start (±100 %), Sample End (±100 %), Loop Start (±100 %), Loop Position (±100 %), LFO 1 Rate, LFO 2 Rate, LFO 1 Amount, LFO 2 Amount, Flex Speed.
  - **Amount (Tiefe):** −100 % bis +100 % (mit aktivem `Via`: `Min Amount` bis `Max Amount`, **belegt**).

### 5.3 Pitch-Bereich (**belegt**, Apple-Handbuch; Bereiche teils **Annahme**)

| Parameter | Funktion (belegt) | Wertebereich | Status |
|---|---|---|---|
| **Coarse** | Grobstimmung in Halbtönen | −36 … +36 Halbtöne (Standard 0) | Funktion belegt; Bereich **Annahme** |
| **Fine** | Feinstimmung in Cent | −50 … +50 Cent (Standard 0) | Funktion belegt; Bereich **Annahme** |
| **Glide** | Portamento-Gleitzeit zwischen Noten | 0 ms … 5000 ms (log., Standard 0 ms) | Funktion belegt; Bereich **Annahme** |
| **Env Depth** | Stärke der Pitch-Hüllkurve | −48 … +48 Halbtöne (Standard 0) | Funktion belegt; Bereich **Annahme** |
| **Key Tracking** | Schaltet Tonhöhen-Folge über die Tastatur ein/aus (Aus = alle Tasten spielen Originalhöhe) | Aus / An (Standard An; im Slice-Modus standardmäßig Aus je Slice) | belegt |
| **Bend Range** | Pitchbend-Umfang in Halbtönen | 0 … 24 Halbtöne (Standard 2; optional getrennt Up/Down) | Funktion belegt; Standard 2 aus Referenzbild belegt |
| **Pitch Envelope** | Multimode-Hüllkurve (AD, AR, AHD, ADSR, AHDSR) + `Vel %` | A/H/D/R: 0 ms – 10 s; S: 0–100 %; Vel: 0–100 %; Standard AD mit D = 51 ms | Struktur & AD-Standard aus Referenzbild belegt; Grenzen **Annahme** |

### 5.4 Filter-Bereich (**belegt**, Apple-Handbuch; DSP-Modelle **Annahme**)

Schaltbar über eigenen Power-Schalter am Modul-Kopf.

#### Filtertypen & Charakter-Modelle (**belegt**, Apple-Handbuch):
Logic Quick Sampler kombiniert Grundformen (**LP, HP, BP, BR/Notch, Peaking**) mit analogen/SVF-Charaktermodellen (**Lush, Lush (Fat), Sharp/Crisp, Edgy, Gritty, Creamy**):

| Modell (OSYNTH-Name) | Vorbild-Charakter (belegt) | Polzahl / Flanke | DSP-Umsetzung in OSYNTH (**Annahme**) |
|---|---|---|---|
| **LP 12 dB Sanft** *(Lush 12 / Creamy)* | Warmer, runder 2-Pol-Tiefpass (Standard im Referenzbild: `LP 12dB Lush`) | 2-Pol (12 dB/Okt.) | 64-Bit-TPT-SVF mit weicher Drive-Tanh-Sättigung + dezenter Bass-Erhaltung |
| **LP 24 dB Warm** *(Lush 24)* | Klassischer 4-Pol-Ladder-Tiefpass | 4-Pol (24 dB/Okt.) | 4-Pol-ZDF-Ladder / kaskadierte TPT-SVF-Stufen mit Sättigung im Rückkopplungspfad |
| **LP 24 dB Fett** *(Lush Fat)* | 4-Pol-Tiefpass mit Bass-Kompensation bei hoher Resonanz | 4-Pol (24 dB/Okt.) | Wie LP 24 dB Warm mit automatischer Bass-Anhebung proportional zu `Reso` (kompensiert den −12-dB-Durchlassverlust einer Ladder bei hoher Resonanz) |
| **LP 12 dB Klar** *(Sharp / Crisp)* | Präziser, sauberer 2-Pol-Tiefpass | 2-Pol (12 dB/Okt.) | Reiner 64-Bit-TPT-SVF mit geringster Eigenfärbung |
| **LP 24 dB Kantig** *(Edgy 24)* | Steiler, durchsetzungsstarker 4-Pol-Tiefpass | 4-Pol (24 dB/Okt.) | Zwei kaskadierte TPT-SVF + leichte asymmetrische/kubische Sättigung |
| **LP 12 dB Rau** *(Gritty)* | Stark sättigender 2-Pol-Tiefpass bei Drive/Reso | 2-Pol (12 dB/Okt.) | 2× überabgetasteter TPT-SVF mit ADAA1-Sättigung am Eingang und im Bandpass-Rückkopplungszweig |
| **HP 12 dB Klar** | 2-Pol-Hochpass | 2-Pol (12 dB/Okt.) | 64-Bit-TPT-SVF Hochpass |
| **HP 24 dB Kantig** | 4-Pol-Hochpass | 4-Pol (24 dB/Okt.) | Zwei kaskadierte 64-Bit-TPT-SVF Hochpässe |
| **BP 12 dB Sanft** | 2-Pol-Bandpass | 2-Pol (6 dB/Okt. je Seite) | 64-Bit-TPT-SVF Bandpass |
| **BP 24 dB Kantig** | 4-Pol-Bandpass | 4-Pol (12 dB/Okt. je Seite) | Kaskadierter 64-Bit-TPT-SVF Bandpass |
| **Notch 12 dB** *(BR)* | Kerbfilter (Bandsperre) | 2-Pol | 64-Bit-TPT-SVF Notch (`LP + HP`) |
| **Peak 12 dB** *(Peaking)* | Schmalbandige Resonanz-Anhebung | 2-Pol | 64-Bit-TPT-SVF Peaking (`1 + g·BP`) |

#### Filter-Parameter (**belegt**):
| Parameter | Funktion (belegt) | Wertebereich | Status |
|---|---|---|---|
| **Ein / Aus** | Filter aktivieren/umgehen | Aus / An (Standard Aus bei leer, An bei Bedarf) | belegt |
| **Filter Type** | Wahl aus den oben genannten 12 Typen | Auswahl (Standard `LP 12 dB Sanft`) | belegt |
| **Cutoff** | Grenzfrequenz | 20 Hz – 20 kHz (logarithmisch, Standard 20 kHz) | Funktion belegt; Bereich **Annahme** |
| **Reso** | Resonanz / Güte an der Grenzfrequenz | 0 % – 100 % (bis knapp unter Selbstoszillation bzw. sanft begrenzt bei 100 %) | Funktion belegt; Bereich **Annahme** |
| **Drive** | Übersteuerung in den Filtereingang | 0 % – 100 % (0 bis +24 dB interner Antrieb durch ADAA1-Tanh-Sättigung mit 2×-Oversampling bei Drive > 0) | Funktion belegt; Skalierung **Annahme** |
| **Env Depth** | Stärke der Filter-Hüllkurve | −100 % … +100 % (±5 Oktaven auf Cutoff) | Funktion belegt; Bereich **Annahme** |
| **Keyscale** | Tastaturfolge der Cutoff-Frequenz (0 % = fest, 100 % = 1:1 mit Tonhöhe) | 0 % – 100 % (Bezugspunkt C3 / MIDI 60) | belegt |
| **Filter Envelope** | Multimode-Hüllkurve (AD, AR, AHD, ADSR, AHDSR) + `Vel %` | A/H/D/R: 0 ms – 10 s; S: 0–100 %; Vel: 0–100 % | Struktur belegt; Grenzen **Annahme** |

### 5.5 Amp-Bereich (**belegt**, Apple-Handbuch)

| Parameter | Funktion (belegt) | Wertebereich | Status |
|---|---|---|---|
| **Pan** | Stereo-Panorama | −100 % (L) … 0 % (Mitte) … +100 % (R), Constant-Power (−3 dB Mitte) | Funktion belegt; Pan-Gesetz **Annahme** |
| **Polyphony** | Maximale gleichzeitige Stimmen | `Mono`, `Legato`, `2`, `4`, `6`, `8`, `12`, `16` (Standard), `24`, `32`, `64` | belegt (Standard `16` aus Referenzbild) |
| **Volume** | Ausgangslautstärke des Samplers | −∞ (−60 dB) … +12 dB (Standard 0,0 dB bzw. −6,0 dB) | Funktion belegt; Bereich **Annahme** |
| **Amp Envelope** | Multimode-Hüllkurve (AD, AR, AHD, ADSR, AHDSR) + `Vel dB` | A: 0–10 s, H: 0–10 s, D: 0–10 s, S: 0–100 %, R: 0–10 s (Standard R = 131 ms wie im Referenzbild, mind. 0,5 ms Declick-Schutz), Vel: 0–48 dB Dynamikumfang | Struktur & Standardwerte (S=100 %, R=131 ms) aus Referenzbild belegt; Grenzen **Annahme** |

### 5.6 Hüllkurven-Details (Pitch, Filter, Amp) (**belegt** Typen & Kurven; mathematische Form **Annahme**)
- Alle drei Hüllkurven bieten umschaltbare Typen: **AD**, **AR**, **AHD**, **ADSR**, **AHDSR**.
- Interaktive grafische Darstellung mit verschiebbaren Knoten für A, H, D, S, R sowie Krümmungspunkten (**belegt**: direktes Ziehen der Kurven).
- **Klickfreiheit (OSYNTH-Anforderung):**
  - Auch bei `Attack = 0 ms` oder `Release = 0 ms` wird eine minimale Mikro-Rampe (~0,3 ms = ~14 Samples bei 48 kHz) eingehalten, sodass kein DC-Sprung knackt.
  - Beim Voice-Stealing (Überschreiten der Polyphonie) oder Monophonie-Retrigger wird die älteste/leiseste Stimme über 3 ms sanft ausgeblendet statt hart abgeschnitten.
  - Exponentielle/konkave Abkling- und Release-Kurven (analoges RC-Verhalten, über Krümmungsparameter von konkav über linear bis konvex einstellbar).

---

## 6. Zahnrad-Menü (Action), Snap & Zoom

### 6.1 Snap-Menü (**belegt**, Apple-Handbuch)
Steuert das Einrasten beim Verschieben von Start-, End-, Loop- und Slice-Markern:
- **Off (Aus):** Freies Verschieben auf beliebige Samples.
- **Zero Crossing (Nulldurchgang):** Rastet Marker auf den nächstgelegenen Nulldurchgang (Vermeidung von Klicks).
- **Transient:** Rastet auf erkannte Transienten.
- **Beat:** Rastet auf musikalische Taktraster (relativ zum Sample-Tempo).
- **All (Alle):** Kombination (Transienten, Beats, Nulldurchgänge).

### 6.2 Zoom-Steuerung (**belegt**, Referenzbild & Apple-Handbuch)
- Vertikaler Wellenform-Zoom (leise Samples besser sichtbar).
- Horizontaler Zoom + Scrollen (samplegenaues Setzen von Loop- und Startpunkten) sowie Einpassen (`Zoom Fit`).

### 6.3 Zahnrad-Menü / Aktionsmenü (**belegt**, Apple-Handbuch)
Kontextabhängige Aktionen für das geladene Sample:
- **Sample laden …** (Dateidialog) / **Sample entfernen**
- **Neu laden: Original** / **Neu laden: Optimiert** (*Reimport Original / Optimized*)
- **Stimmung automatisch erkennen** (Root Key & Cent neu analysieren)
- **Lautstärke optimieren** (*Optimize Sample Gain*)
- **Stille abschneiden** (*Crop Silence* – setzt Start-/Endmarker eng ans Signal)
- **Auto-Loop suchen** (*Auto-Loop* – sucht optimale Loop-Punkte und schaltet Loop an)
- **Loop-Überblendung optimieren** (*Optimize Loop Crossfade*)
- **Transienten neu analysieren** (*Re-Analyze Transients*)
- **Tempo aus Loop-Länge ableiten** (*Derive Tempo from Loop Length*)
- **MIDI-Muster aus Slices erzeugen** (im Slice-Modus: legt einen MIDI-Clip auf der Spur an, der alle Slices in Original-Timing abspielt)
- **Auf Auswahl beschneiden** (*Crop Sample* – schneidet die Marker-Auswahl als neues Sample im Projektspeicher zu)

---

## 7. Drag & Drop aus Bibliothek, Arrangement und Dateimanager

### 7.1 Verhalten in Logic Pro (**belegt**)
- Ziehen einer Audiodatei direkt in das offene Quick-Sampler-Fenster zeigt die beiden Zonen **Original** und **Optimized** (beim Ablegen wird entsprechend importiert).
- Ziehen einer Audiodatei aus Browser/Finder in den **leeren Bereich unter den Spurköpfen** bietet das Anlegen einer neuen Quick-Sampler-Spur an, während das Ablegen auf der Zeitleiste eine normale Audiospur erzeugt.
- Ziehen einer Audio-Region aus dem Arrangement in das Quick-Sampler-Fenster übernimmt diese Region direkt als Sample.

### 7.2 Umsetzung in OSYNTH (sauber getrennt & leicht änderbar)
In OSYNTH sollen alle vier Arbeitswege nahtlos funktionieren:
1. **Aus der Bibliothek (`Ziehgut::Datei` / `Ziehgut::Sample`) oder Dateimanager (Wayland DnD) direkt ins Sampler-Fenster:**
   - Über dem Wellenform-Bereich erscheinen beim Ziehen die beiden Ablagezonen **Original** (links) und **Optimiert** (rechts).
   - Ablegen kopiert die Datei unveränderlich per BLAKE3 in den Projekt-Inhaltsspeicher (`projektstand`), sodass der Song selbstständig bleibt, auch wenn sich die Bibliothek ändert.
2. **Aus dem Arrangement (Audio-Clip) direkt ins Sampler-Fenster:**
   - Ein Audioclip lässt sich aus dem Arrangement per Drag & Drop (oder über das Clip-Kontextmenü „In OSYNTH Sampler öffnen“) direkt in einen offenen Sampler oder als neue Sampler-Spur übernehmen.
3. **Aus der Bibliothek / Projekt-Samples / Dateimanager auf den leeren Bereich unter den Spuren:**
   - Normal: legt eine neue **Audiospur** an (bisheriges Verhalten bleibt unverändert).
   - **Mit gehaltener Taste (`Alt`, zentral als Konstante `SAMPLER_ABLAGE_TASTE` konfigurierbar):** legt eine neue **MIDI-Spur mit OSYNTH Sampler** an, lädt das Sample automatisch in den Projektspeicher und den Sampler und öffnet das Sampler-Fenster. Beim Überfahren des leeren Bereichs weist der Ablagerahmen direkt darauf hin (`„Neue Audiospur (Alt: OSYNTH Sampler)“` bzw. bei gedrücktem `Alt`: `„Neue MIDI-Spur mit OSYNTH Sampler“`).
4. **Über das `+`-Spurmenü und den Plugin-Browser:**
   - Im `+`-Menü des Arrangements: „Spur mit OSYNTH Sampler“.
   - Im Plugin-Browser / Mixer-Instrumentenplatz unter „OSYNTH“ als Instrument gelistet (`EigenArt::Sampler`, `instrument = true`).

---

## 8. Klangqualität und DSP-Architektur für OSYNTH

Zur Erfüllung von `AGENTS.md` (§2, §4, §8) und Stevens Klangansprüchen:

1. **Aliasingfreies Resampling beim Transponieren:**
   - Naives lineares oder kubisches Interpolieren erzeugt beim Hochtransponieren (Pitch-Ratio `r > 1`, z. B. +12 oder +24 Halbtöne) starkes Aliasing, weil Frequenzen oberhalb `fs / (2·r)` zurückgefaltet werden.
   - **Lösung in OSYNTH Sampler:** **Bandbegrenztes Mipmap-Resampling + 4-Punkt-Hermite/Catmull-Rom- bzw. 8-Tap-Kaiser-Sinc-Interpolation**:
     - Beim Laden eines Samples im Hintergrund (außerhalb des Audio-Threads!) erzeugt der Sampler eine **Oktav-Mipmap-Pyramide** (Stufen 0 = Original, Stufe 1 = ½ Bandbreite, Stufe 2 = ¼, Stufe 3 = ⅛, Stufe 4 = 1/16, jeweils durch den vorhandenen phasenlinearen / Kaiser-Tiefpass bandbegrenzt!).
     - Im Audio-Thread wählt jede Stimme je Sample anhand der aktuellen Schrittweite `rate = pitch_ratio` die passende Mipmap-Stufe (mit weicher Überblendung zwischen Nachbarstufen bei gleitendem Pitch/Glide!) und interpoliert innerhalb der Stufe mit **8-Tap-Kaiser-Sinc (β = 6,5, 256 Phasen tabelliert)** bzw. **kubischer Hermite-Interpolation** (auf 2× überabgetasteter Basisstufe).
     - Ergebnis: **> 85–95 dB Aliasing-Unterdrückung selbst bei +24 oder +36 Halbtönen Transposition**, **O(1) Rechenzeit pro Sample** (unabhängig davon, wie hoch transponiert wird!), und **null Heap-Allokation im Audio-Thread**!
2. **Filter-Qualität:**
   - Alle Filtertypen basieren auf 64-Bit-Zustandsvariablenfiltern (TPT-SVF, `f64`) bzw. 4-Pol-ZDF-Ladder mit stabiler Parameter-Glättung (kein Knacken bei schnellen LFO-/Hüllkurven-Sweeps).
   - Bei `Drive > 0` oder stark sättigenden Charaktertypen (`Rau`/`Gritty`, `Warm`/`Lush`, `Fett`/`Lush Fat`): 2×-Überabtastung + `Adaa1<Tanh>` aus `osynth-geraete::bausteine::saettigung` gegen Aliasing der nichtlinearen Sättigung.
   - Selbstheilung gegen `NaN`/`Inf` in allen Filterzuständen und Stimmen.
3. **MIDI-Vollständigkeit:**
   - Samplegenaue Verarbeitung aller `EV_MIDI`-Ereignisse im Block (Note On, Note Off, Velocity, Pitchbend 14-Bit mit einstellbarem `Bend Range`, Sustain-Pedal CC64, Modwheel CC1, Expression CC11, Channel Aftertouch, All Notes Off CC123, All Sound Off CC120).
4. **Echtzeit-Sicherheit & Leistung (`AGENTS.md` §2 & §8):**
   - Fest vorallokierter Stimmenpool (`MAX_STIMMEN = 64`, ohne `Vec`-Wachstum im Audio-Thread).
   - Sample-Daten (`Arc<SamplerAudio>`) werden im Hintergrund dekodiert, analysiert, ggf. über `osynth-stretch` auf Tempo gedehnt und mit Mipmaps vorbereitet, dann lockfrei per `rtrb` an die Instanz übergeben; abgelöste `Arc<SamplerAudio>` wandern über `VonKern::Muell` zurück aus dem Audio-Thread (niemals `drop` im Audio-Callback!).
   - Alle Parameter sind im Modell (`SamplerEinstellung`) als reine Daten gespeichert, voll automatisierbar (`ParamBereich`), Undo-/Redo-fähig und über `projektstand` versioniert.
