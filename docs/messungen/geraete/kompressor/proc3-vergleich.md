# OSY-62: Black-Box-Vergleich Pro-C 3 gegen OSYNTH Kompressor

Stand: 2026-12-07 · Abtastrate 48 kHz · Blockgröße 512 · 0 Samples Latenz (Oversampling Aus)

## 1. Methode und Grundbedingungen

Alle Daten stammen aus reinen **Black-Box-Messungen** (Audio rein, Audio raus) über `osynth-messplatz` — keine fremden Binärdateien wurden gelesen oder dekompiliert.

- **Vorbild-Kandidat:** lokales VST3 `FabFilter Pro-C 3` (14 Stile, davon 12 Abwärts-Stile gemessen; `Upward` und `TTM` sind Aufwärts-/Sonder-Kompression und außer Scope).
- **Grundeinstellung am Vorbild:** `Auto Gain = Off`, `Sidechain-EQ Band 1 (85 Hz Low-Cut) = Unused`, `Character = Off`, `Lookahead = 0 ms`, `Hold = 0 ms`, `Range = 60 dB`, `Mix = 100 %`, `Wet Gain = 0 dB`, `Dry Gain = −∞`, `Oversampling = Off`, `Stereo Link = 100 %`.
- **Bezugs-Messreihe (`tools/messplatz/proc3_vergleich.py`):**
  - Statische Kennlinien `−50 … 0 dBFS` (2-dB-Schritte) bei `T = −24 dB, R = 4:1, K = 0 dB` sowie `T = −30 dB, R = 10:1, K = 12 dB`.
  - Sprungantworten `−40 → −6 → −40 dBFS` nach kurzer (`30 ms`) und langer (`2 s`) Last bei `A = 10 ms, R = 100 ms` (manuell und Auto-Release) sowie schneller Sprung (`A = 1 ms, R = 50 ms`).
  - Signalweg-Frequenzgang bei `1:1` (Neutraltest), Detektor-Gewichtung (`50 Hz, 100 Hz, 1 kHz, 4 kHz, 6 kHz`), Obertöne unter ~12 dB Pegelminderung (`100 Hz, 1 kHz, 5 kHz` bei `−10 dBFS, T = −26 dB`) und Aliasprofil (`1 kHz, 5 kHz, 10 kHz`).

## 2. Kernerkenntnisse aus der Messung des Vorbilds

1. **Neutraler Signalweg in allen Stilen:** Bei `1:1` und `Character = Off` verfärbt keiner der 12 gemessenen Stile den Frequenzgang (0,000 dB Abweichung; einzige Ausnahme `Classic` mit flachem `−1,035 dB` Gesamtpegelversatz über `30 Hz – 16 kHz`). Die alte OSYNTH-Fassung hatte dagegen bis zu `7,3 dB` Signalweg-EQ (`Opto Röhre`: `4,80 dB`, `VCA Bus`: `3,77 dB`, `FET Vintage`: `7,30 dB`) und permanenten Kunst-Klirr (`−23` bis `−39 dBc` THD) im Signalweg.
2. **Kein eingebauter Klirr in den Stilen:** Alle Obertöne der Pro-C-3-Stile entstehen allein durch die Regelwelligkeit (ausschließlich ungerade Harmonische, `H2 ≤ −119 dBc`). Sättigung liegt im Vorbild in der separaten Stufe `Character` (`Tube`, `Diode`, `Bright`), in OSYNTH entsprechend sauber getrennt in der Stufe **Verzerrung** (`Aus / Weich / Hart / Clip` mit 8×-Oversampling + ADAA).
   - Stichprobe `Character` am Vorbild (`1:1`, `1 kHz` bei `0 dBFS` / `+12 dBFS` Drive):
     - `Tube`: leichter Höhen-Tilt (`30 Hz: −0,15 dB`, `16 kHz: +0,26 dB`), bei `1:1` praktisch kein Klirr (`THD −140 dBc`, wirkt erst unter Modulation/Pegelspitzen).
     - `Diode`: symmetrisch ungeradzahlig (`0 dBFS`: `THD −49,8 dBc`, `H3 −49,8`, `H2 −92,2`; `+12 dBFS`: `THD −30,4 dBc`, `H3 −30,5`, `H5 −48,0`; Alias `−103 dBc`).
     - `Bright`: gemischt `H2 + H3` (`0 dBFS`: `THD −49,5 dBc`, `H2 −51,2`, `H3 −54,5`; `+12 dBFS`: `THD −35,9 dBc`, `H3 −36,1`, `H2 −52,6`; Alias `−100,9 dBc`).
3. **Woher der Stil-Charakter wirklich kommt:**
   - **Detektor-Mischung & Mindestknie:** `Clean` (`Klar`) mischt Spitze + RMS (`−2 dB` am Sinus) mit `~7,5 dB` Mindestknie; `Punch` und `Classic` mischen etwas spitzenbetonter (`−1 dB`); `Master`, `Bus`, `Pumpen` fahren eine exakte Spitzen-Kennlinie (`0,01–0,03 dB` Abstand).
   - **Spezial-Kennlinie `Vocal` (`Gesang`):** breites festes Knie (`~43 dB`) mit steiler wirksamer Ratio (`1 + 8 · (R − 1)`), das bereits weit unter der Schwelle weich zugreift.
   - **Programmabhängigkeit des Release (`2 s ÷ 30 ms`):** `Punch` (`1,00×`), `Opto` (`1,04×`, ohne langsames T4B-Gedächtnis) und `Pumpen` (`1,00×`) bleiben konstant; `Master` (`1,36×`) und `Klar` (`1,84×`) dehnen moderat; `Klassik` (`5,63×`), `Bus` (`6,02×`) und `Gesang` (`8,87×`) halten nach langen Phrasen drastisch länger fest.
   - **Konkave Pumpen-Hüllkurve:** `Pumping` (`Pumpen`) löst nicht exponentiell, sondern beschleunigend konkav (`1 − (t / T)²`): erst kurz oben bleiben, dann schnell aufziehen (`tau_r2 = 0,9095` am Vorbild, `0,8682` in OSYNTH; alle übrigen Stile liegen bei `0,98–1,00`).
   - **Detektor-Neigung:** `Opto` entlastet Bässe und betont Höhen (`50 Hz: −0,91 dB`, `6 kHz: +0,47 dB` gegen `1 kHz`), `Bus` entlastet Bässe leicht (`50 Hz: −0,37 dB`), alle anderen sind flach.

## 3. Die 8 OSYNTH-Stile und Projekt-Kompatibilität

Die 8 Stile decken alle klar getrennten Abwärts-Archetypen des Vorbilds ab. Die vier übrigen Abwärts-Stile (`Versatile`: GR@−6 = 11,6 dB, Atk 9,8 ms, Rel 28/85 ms; `Smooth`: GR@−6 = 8,2 dB, Atk 5,1 ms, Rel 15/74 ms; `Op-El`: GR@−6 = 11,2 dB, Atk 7,4 ms, Rel 41/45 ms; `Vari-Mu`: GR@−6 = 8,5 dB, Atk 7,0 ms, Rel 24/24 ms) sind Varianten zwischen `Klar`, `Opto` und `Gesang` und wurden bewusst nicht als zusätzliche Tasten in die Frontplatte gedrängt.

| # | OSYNTH-Stil | Vorbild | Alte OSYNTH-Schaltung (Serde-Alias) | Regler-Besonderheiten |
|---:|---|---|---|---|
| 1 | **Klar** | Clean | `digital` (Klar Digital) | Peak/RMS-Wahl aktiv, Mindestknie 7,5 dB |
| 2 | **Punch** | Punch | `studio_fet`, `klassik_vca` (FET Studio, VCA Klassik) | Festes exponentielles Release (1,0×) |
| 3 | **Klassik** | Classic | `studio_vca` (VCA Studio) | Feedback, festes Knie 4 dB (Knie-Regler gedimmt) |
| 4 | **Opto** | Opto | `opto` (Opto Röhre) | Weicher S-Attack, geneigter Detektor |
| 5 | **Gesang** | Vocal | *(neu)* | Festes 43-dB-Knie (Knie-Regler gedimmt), 8,3× Auto/Program-Release |
| 6 | **Master** | Mastering | *(neu)* | Exakte Kennlinie, ruhiges langsames Release, extrem klirrarm |
| 7 | **Bus** | Bus | `bus_vca` (VCA Bus) | Schneller Attack, 6,2× Glue-Release, leichte Bass-Entlastung |
| 8 | **Pumpen** | Pumping | `vintage_fet` (FET Vintage) | Sehr schneller Attack, konkaves beschleunigendes Release |

Alle bestehenden Projekte (geprüft u. a. `firstsong_osynth`, `Unbenannt 3`) laden über `#[serde(alias = ...)]` verlustfrei in die neuen Stile (abgesichert durch `alte_kompressor_schaltungen_laden_in_neue_stile` in `osynth-modell`).

## 4. Messvergleich: Pro-C 3 vs. OSYNTH vorher vs. OSYNTH nachher

| Stil | Messgröße | Pro-C 3 | OSYNTH vorher | OSYNTH nachher |
|---|---|---:|---:|---:|
| **Klar** ← Clean (alt: Klar Digital) | | | | |
| | Pegelminderung bei −18 / −6 / 0 dBFS (4:1, Knie 0) [dB] | 3.1 / 11.6 / 16.1 | 4.5 / 13.5 / 18.0 | 3.0 / 12.0 / 16.5 |
| | Pegelminderung bei −30 / −18 / 0 dBFS (10:1, Knie 12) [dB] | 0.8 / 8.9 / 25.7 | 1.5 / 10.8 / 27.0 | 0.6 / 9.0 / 25.2 |
| | Kennlinie: RMS-Abstand zu Pro-C 3 (beide Einstellungen) [dB] | 0.00 | 1.19 | 0.18 |
| | Attack t63 / t10–90 (Regler 10 ms) [ms] | 5.9 / 15.3 | 10.1 / 21.9 | 6.5 / 14.3 |
| | Attack t63 bei Regler 1 ms [ms] | 0.79 | 1.06 | 0.90 |
| | Überschwingen [dB] | 0.00 | 0.00 | 0.00 |
| | Release t63 nach 30 ms / 2 s (Regler 100 ms) [ms] | 36 / 66 | 121 / 115 | 32 / 69 |
| | Programmabhängigkeit Release (2 s ÷ 30 ms) | 1.84× | 0.96× | 2.15× |
| | Auto-Release t63 nach 30 ms / 2 s [ms] | 47 / 86 | 68 / 423 | 43 / 91 |
| | Detektor: GR 50 Hz − 1 kHz / 6 kHz − 1 kHz [dB] | +0.00 / +0.02 | -0.00 / +0.00 | -0.06 / -0.02 |
| | Signalweg bei 1:1: größte Abweichung [dB] | 0.000 | 0.000 | 0.000 |
| | THD 100 Hz / 1 kHz unter ~12 dB GR [dBc] | -40 / -60 | -169 / -181 | -58 / -130 |
| | H2 / H3 bei 1 kHz [dBc] | -138 / -60 | -160 / -160 | -160 / -130 |
| | Aliasing, stärkster Anteil (1–10 kHz) [dBc] | -66 | -141 | -111 |
| **Klassik** ← Classic (alt: VCA Studio) | | | | |
| | Pegelminderung bei −18 / −6 / 0 dBFS (4:1, Knie 0) [dB] | 3.3 / 12.6 / 17.4 | 4.7 / 14.0 / 18.7 | 3.8 / 12.8 / 17.3 |
| | Pegelminderung bei −30 / −18 / 0 dBFS (10:1, Knie 12) [dB] | 0.0 / 10.1 / 26.3 | 1.3 / 10.4 / 26.1 | 0.1 / 9.9 / 26.1 |
| | Kennlinie: RMS-Abstand zu Pro-C 3 (beide Einstellungen) [dB] | 0.00 | 0.78 | 0.35 |
| | Attack t63 / t10–90 (Regler 10 ms) [ms] | 7.2 / 31.6 | 2.5 / 5.2 | 6.8 / 16.3 |
| | Attack t63 bei Regler 1 ms [ms] | 1.29 | 0.48 | 0.88 |
| | Überschwingen [dB] | 0.00 | 0.09 | 0.00 |
| | Release t63 nach 30 ms / 2 s (Regler 100 ms) [ms] | 71 / 398 | 54 / 54 | 76 / 421 |
| | Programmabhängigkeit Release (2 s ÷ 30 ms) | 5.63× | 0.99× | 5.57× |
| | Auto-Release t63 nach 30 ms / 2 s [ms] | 74 / 363 | 26 / 153 | 81 / 382 |
| | Detektor: GR 50 Hz − 1 kHz / 6 kHz − 1 kHz [dB] | -0.08 / +0.16 | +1.01 / -0.44 | -0.12 / -0.00 |
| | Signalweg bei 1:1: größte Abweichung [dB] | 1.035 | 0.748 | 0.000 |
| | THD 100 Hz / 1 kHz unter ~12 dB GR [dBc] | -41 / -61 | -34 / -39 | -65 / -160 |
| | H2 / H3 bei 1 kHz [dBc] | -119 / -62 | -54 / -39 | -160 / -160 |
| | Aliasing, stärkster Anteil (1–10 kHz) [dBc] | -66 | -101 | -121 |
| **Opto** ← Opto (alt: Opto Röhre) | | | | |
| | Pegelminderung bei −18 / −6 / 0 dBFS (4:1, Knie 0) [dB] | 3.9 / 12.9 / 17.3 | 2.2 / 11.1 / 15.5 | 4.1 / 13.1 / 17.6 |
| | Pegelminderung bei −30 / −18 / 0 dBFS (10:1, Knie 12) [dB] | 1.1 / 10.1 / 26.3 | 0.3 / 8.0 / 23.8 | 1.1 / 10.3 / 26.5 |
| | Kennlinie: RMS-Abstand zu Pro-C 3 (beide Einstellungen) [dB] | 0.00 | 1.42 | 0.15 |
| | Attack t63 / t10–90 (Regler 10 ms) [ms] | 7.7 / 25.0 | 19.8 / 30.2 | 7.8 / 12.7 |
| | Attack t63 bei Regler 1 ms [ms] | 1.33 | 5.40 | 0.84 |
| | Überschwingen [dB] | 0.00 | 0.23 | 0.00 |
| | Release t63 nach 30 ms / 2 s (Regler 100 ms) [ms] | 55 / 57 | 94 / 114 | 54 / 54 |
| | Programmabhängigkeit Release (2 s ÷ 30 ms) | 1.04× | 1.21× | 1.00× |
| | Auto-Release t63 nach 30 ms / 2 s [ms] | 59 / 61 | 94 / 113 | 54 / 54 |
| | Detektor: GR 50 Hz − 1 kHz / 6 kHz − 1 kHz [dB] | -0.91 / +0.47 | -0.05 / +3.64 | -0.96 / +0.38 |
| | Signalweg bei 1:1: größte Abweichung [dB] | 0.000 | 4.797 | 0.000 |
| | THD 100 Hz / 1 kHz unter ~12 dB GR [dBc] | -45 / -78 | -26 / -31 | -97 / -180 |
| | H2 / H3 bei 1 kHz [dBc] | -160 / -79 | -31 / -45 | -160 / -160 |
| | Aliasing, stärkster Anteil (1–10 kHz) [dBc] | -72 | -74 | -127 |
| **Gesang** ← Vocal (neu) | | | | |
| | Pegelminderung bei −18 / −6 / 0 dBFS (4:1, Knie 0) [dB] | 8.5 / 18.1 / 23.6 | — | 8.4 / 17.4 / 23.0 |
| | Pegelminderung bei −30 / −18 / 0 dBFS (10:1, Knie 12) [dB] | 5.2 / 13.2 / 29.6 | — | 5.3 / 12.8 / 29.4 |
| | Kennlinie: RMS-Abstand zu Pro-C 3 (beide Einstellungen) [dB] | 0.00 | — | 0.45 |
| | Attack t63 / t10–90 (Regler 10 ms) [ms] | 18.7 / 122.9 | — | 19.0 / 41.7 |
| | Attack t63 bei Regler 1 ms [ms] | 1.84 | — | 1.95 |
| | Überschwingen [dB] | 0.00 | — | 0.00 |
| | Release t63 nach 30 ms / 2 s (Regler 100 ms) [ms] | 16 / 142 | — | 17 / 145 |
| | Programmabhängigkeit Release (2 s ÷ 30 ms) | 8.87× | — | 8.32× |
| | Auto-Release t63 nach 30 ms / 2 s [ms] | 12 / 115 | — | 14 / 120 |
| | Detektor: GR 50 Hz − 1 kHz / 6 kHz − 1 kHz [dB] | +0.01 / -0.05 | — | -0.28 / +0.00 |
| | Signalweg bei 1:1: größte Abweichung [dB] | 0.000 | — | 0.000 |
| | THD 100 Hz / 1 kHz unter ~12 dB GR [dBc] | -59 / -119 | — | -171 / -185 |
| | H2 / H3 bei 1 kHz [dBc] | -160 / -122 | — | -160 / -160 |
| | Aliasing, stärkster Anteil (1–10 kHz) [dBc] | -66 | — | -121 |
| **Master** ← Mastering (neu) | | | | |
| | Pegelminderung bei −18 / −6 / 0 dBFS (4:1, Knie 0) [dB] | 4.5 / 13.5 / 18.0 | — | 4.5 / 13.5 / 18.0 |
| | Pegelminderung bei −30 / −18 / 0 dBFS (10:1, Knie 12) [dB] | 1.3 / 10.8 / 27.0 | — | 1.4 / 10.8 / 27.0 |
| | Kennlinie: RMS-Abstand zu Pro-C 3 (beide Einstellungen) [dB] | 0.00 | — | 0.01 |
| | Attack t63 / t10–90 (Regler 10 ms) [ms] | 10.9 / 34.8 | — | 10.6 / 23.0 |
| | Attack t63 bei Regler 1 ms [ms] | 1.19 | — | 1.20 |
| | Überschwingen [dB] | 0.00 | — | 0.00 |
| | Release t63 nach 30 ms / 2 s (Regler 100 ms) [ms] | 196 / 266 | — | 198 / 267 |
| | Programmabhängigkeit Release (2 s ÷ 30 ms) | 1.36× | — | 1.35× |
| | Auto-Release t63 nach 30 ms / 2 s [ms] | 207 / 278 | — | 209 / 277 |
| | Detektor: GR 50 Hz − 1 kHz / 6 kHz − 1 kHz [dB] | +0.00 / +0.00 | — | -0.00 / +0.01 |
| | Signalweg bei 1:1: größte Abweichung [dB] | 0.000 | — | 0.000 |
| | THD 100 Hz / 1 kHz unter ~12 dB GR [dBc] | -171 / -147 | — | -169 / -183 |
| | H2 / H3 bei 1 kHz [dBc] | -160 / -150 | — | -160 / -160 |
| | Aliasing, stärkster Anteil (1–10 kHz) [dBc] | -99 | — | -144 |
| **Bus** ← Bus (alt: VCA Bus) | | | | |
| | Pegelminderung bei −18 / −6 / 0 dBFS (4:1, Knie 0) [dB] | 4.5 / 13.5 / 18.0 | 4.5 / 13.5 / 18.0 | 4.5 / 13.5 / 18.0 |
| | Pegelminderung bei −30 / −18 / 0 dBFS (10:1, Knie 12) [dB] | 1.3 / 10.8 / 27.0 | 0.2 / 10.8 / 27.0 | 1.3 / 10.8 / 27.0 |
| | Kennlinie: RMS-Abstand zu Pro-C 3 (beide Einstellungen) [dB] | 0.00 | 0.15 | 0.03 |
| | Attack t63 / t10–90 (Regler 10 ms) [ms] | 4.3 / 7.6 | 8.9 / 18.8 | 4.3 / 9.2 |
| | Attack t63 bei Regler 1 ms [ms] | 0.73 | 1.06 | 0.66 |
| | Überschwingen [dB] | 0.00 | 0.14 | 0.01 |
| | Release t63 nach 30 ms / 2 s (Regler 100 ms) [ms] | 59 / 353 | 86 / 82 | 56 / 349 |
| | Programmabhängigkeit Release (2 s ÷ 30 ms) | 6.02× | 0.96× | 6.25× |
| | Auto-Release t63 nach 30 ms / 2 s [ms] | 55 / 354 | 33 / 680 | 51 / 349 |
| | Detektor: GR 50 Hz − 1 kHz / 6 kHz − 1 kHz [dB] | -0.37 / +0.04 | -2.98 / -0.06 | -0.42 / +0.00 |
| | Signalweg bei 1:1: größte Abweichung [dB] | 0.000 | 3.772 | 0.000 |
| | THD 100 Hz / 1 kHz unter ~12 dB GR [dBc] | -49 / -92 | -27 / -36 | -60 / -182 |
| | H2 / H3 bei 1 kHz [dBc] | -160 / -94 | -50 / -36 | -160 / -160 |
| | Aliasing, stärkster Anteil (1–10 kHz) [dBc] | -69 | -99 | -123 |
| **Punch** ← Punch (alt: VCA Klassik) | | | | |
| | Pegelminderung bei −18 / −6 / 0 dBFS (4:1, Knie 0) [dB] | 3.9 / 12.5 / 17.0 | 2.2 / 11.2 / 15.7 | 3.7 / 12.7 / 17.2 |
| | Pegelminderung bei −30 / −18 / 0 dBFS (10:1, Knie 12) [dB] | 1.1 / 9.8 / 25.8 | -0.0 / 8.1 / 24.3 | 0.9 / 9.8 / 26.0 |
| | Kennlinie: RMS-Abstand zu Pro-C 3 (beide Einstellungen) [dB] | 0.00 | 1.14 | 0.14 |
| | Attack t63 / t10–90 (Regler 10 ms) [ms] | 6.4 / 16.0 | 9.2 / 33.4 | 6.4 / 13.8 |
| | Attack t63 bei Regler 1 ms [ms] | 0.85 | 9.17 | 0.75 |
| | Überschwingen [dB] | 0.00 | 0.00 | 0.00 |
| | Release t63 nach 30 ms / 2 s (Regler 100 ms) [ms] | 61 / 61 | 54 / 61 | 62 / 61 |
| | Programmabhängigkeit Release (2 s ÷ 30 ms) | 1.00× | 1.13× | 0.99× |
| | Auto-Release t63 nach 30 ms / 2 s [ms] | 45 / 44 | 54 / 61 | 45 / 45 |
| | Detektor: GR 50 Hz − 1 kHz / 6 kHz − 1 kHz [dB] | +0.00 / +0.07 | +0.35 / +0.01 | -0.02 / -0.01 |
| | Signalweg bei 1:1: größte Abweichung [dB] | 0.000 | 0.982 | 0.000 |
| | THD 100 Hz / 1 kHz unter ~12 dB GR [dBc] | -41 / -61 | -33 / -38 | -65 / -146 |
| | H2 / H3 bei 1 kHz [dBc] | -160 / -61 | -54 / -38 | -160 / -146 |
| | Aliasing, stärkster Anteil (1–10 kHz) [dBc] | -68 | -85 | -115 |
| **Pumpen** ← Pumping (alt: FET Vintage) | | | | |
| | Pegelminderung bei −18 / −6 / 0 dBFS (4:1, Knie 0) [dB] | 4.5 / 13.5 / 18.0 | 5.0 / 12.5 / 14.6 | 4.5 / 13.5 / 18.0 |
| | Pegelminderung bei −30 / −18 / 0 dBFS (10:1, Knie 12) [dB] | 1.3 / 10.8 / 27.0 | 1.5 / 11.0 / 16.8 | 1.3 / 10.8 / 27.0 |
| | Kennlinie: RMS-Abstand zu Pro-C 3 (beide Einstellungen) [dB] | 0.00 | 2.26 | 0.01 |
| | Attack t63 / t10–90 (Regler 10 ms) [ms] | 2.7 / 6.6 | 0.5 / 0.7 | 2.7 / 5.6 |
| | Attack t63 bei Regler 1 ms [ms] | 0.36 | 0.32 | 0.33 |
| | Überschwingen [dB] | 0.00 | 0.16 | 0.02 |
| | Release t63 nach 30 ms / 2 s (Regler 100 ms) [ms] | 87 / 87 | 33 / 31 | 89 / 89 |
| | Programmabhängigkeit Release (2 s ÷ 30 ms) | 1.00× | 0.95× | 1.00× |
| | Auto-Release t63 nach 30 ms / 2 s [ms] | 99 / 99 | 10 / 95 | 101 / 101 |
| | Detektor: GR 50 Hz − 1 kHz / 6 kHz − 1 kHz [dB] | -0.09 / +0.01 | +1.65 / +0.69 | -0.11 / +0.00 |
| | Signalweg bei 1:1: größte Abweichung [dB] | 0.000 | 7.298 | 0.000 |
| | THD 100 Hz / 1 kHz unter ~12 dB GR [dBc] | -74 / -118 | -16 / -23 | -99 / -183 |
| | H2 / H3 bei 1 kHz [dBc] | -160 / -119 | -26 / -27 | -160 / -160 |
| | Aliasing, stärkster Anteil (1–10 kHz) [dBc] | -65 | -89 | -115 |

**Release-Form (`tau_r2` der Exponential-Anpassung nach 2 s Last):**
Alle nicht-pumpenden Stile lösen exponentiell (`Pro-C 3: 0,9808–1,0000`, `OSYNTH: 0,9998–1,0000`), während **Pumpen** (`Pumping`) gezielt konkav beschleunigt (`Pro-C 3: 0,9095`, `OSYNTH: 0,8682`).

**Sauberkeit & Aliasing:** Durch 2×-Überabtastung im RMS-Zweig (`hoch_rms`) und 0,6-ms-Spitzenhaltefenster im Mischdetektor (`spitze_halt`, ohne zusätzliche Latenz und ohne Heap-Allokation) liegt das Regel-Aliasing in allen 8 OSYNTH-Stilen bei **−111 bis −144 dBc** (Pro-C 3 ohne Oversampling: −65 bis −99 dBc).

## 5. Paarweiser Stil-Blindabstand (alle 28 Paare)

Gemessen am exakt selben Signal und RMS-geglichen (`Δ_rms = RMS(y_a / rms(y_a) − y_b / rms(y_b))`):

| Testsignal | Kandidat | Paare > 0,12 | Kleinster Abstand | Median | Größter Abstand |
|---|---|---:|---:|---:|---:|
| **Dichter Mix-Loop** (`2,5 s`, 4:1, Knie 10,5 dB, je Stil auf 6,0 dB RMS-GR) | Pro-C 3 | **9 / 28** | 0,0168 (`Clean`–`Punch`) | 0,0905 | 0,2115 (`Mastering`–`Pumping`) |
| **Dichter Mix-Loop** (`2,5 s`, 4:1, Knie 10,5 dB, je Stil auf 6,0 dB RMS-GR) | OSYNTH nachher | **9 / 28** | 0,0142 (`Punch`–`Klassik`) | 0,0848 | 0,1750 (`Master`–`Pumpen`) |
| **Dynamisches Programmsignal** (`4,0 s`, T −24 dB, 6:1, Knie 0 dB, 10 / 100 ms) | Pro-C 3 | **23 / 28** | 0,0414 (`Clean`–`Punch`) | — | 0,2763 (`Vocal`–`Pumping`) |
| **Dynamisches Programmsignal** (`4,0 s`, T −24 dB, 6:1, Knie 0 dB, 10 / 100 ms) | OSYNTH nachher | **25 / 28** | 0,0656 (`Klassik`–`Bus`) | 0,1811 | 0,2773 (`Gesang`–`Pumpen`) |

**Einordnung:** Im früheren OSY-72-Stand erzeugten künstliche Signalweg-EQs (bis `7,3 dB`) und ständiger Klirr (`−23 dBc`) künstlich große Abstände selbst auf einem dichten Dauer-Loop. Da reale Pro-C-3-Stile (`Character = Off`) den Signalweg neutral lassen, erreicht auch das Original am dichten Loop bei Knie 10,5 dB (über dem 7,5-dB-Mindestknie von `Clean`) exakt `9/28` Paare über `0,12`. An einem dynamischen Signal mit isolierten Transienten, 1,5-s-Haltephrase mit Auslauf und Sub/Höhen-Kontrast (`dynamik_mix_programm` in `kompressor_akustik.rs`) trennen die rein dynamischen Unterschiede (`Pro-C 3: 23/28`, `OSYNTH: 25/28`) ohne jede künstliche Verfärbung.

## 6. Reproduktion

```bash
# 1. Messplatz bauen
OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party nice -n 19 ionice -c3 \
  cargo build --release -p osynth-messplatz -p osynth-plugin-worker -j 4

# 2. Kennzahlen Pro-C 3 und OSYNTH nachher messen
python3 tools/messplatz/proc3_vergleich.py messen proc3   /tmp/osy62/proc3
python3 tools/messplatz/proc3_vergleich.py messen nachher /tmp/osy62/nachher
python3 tools/messplatz/proc3_vergleich.py kennzahlen /tmp/osy62/proc3   proc3   > /tmp/osy62/proc3.json
python3 tools/messplatz/proc3_vergleich.py kennzahlen /tmp/osy62/nachher nachher > /tmp/osy62/nachher.json

# 3. Paarweiser Blind-Abstand (Mix-Loop)
python3 tools/messplatz/proc3_blind.py /tmp/osy62/blind proc3 osynth

# 4. Automatisierte Akustik-, Echtzeit- und Robustheits-Tests
OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party nice -n 19 ionice -c3 \
  cargo test --release -p osynth-geraete --test kompressor --test kompressor_akustik \
  --test kompressor_echtzeit --test blockgroesse --test robustheit -j 4
```
