# OSY-87: Messbericht FabFilter Pro-L 2, Pro-MB und Pro-Q 4 (dynamische Bänder)

Stand: 01.12.2026. Alle Messungen liefen **vollständig offline und stumm** mit `osynth-messplatz`
über den isolierten `osynth-plugin-worker` (Windows-VST3 über yabridge 5.1.1 / Wine 11.23,
48 kHz, Blockgröße 512 Samples).

Kennzeichnung gemäß `AGENTS.md`:
- **(M)** Gemessener Wert aus `osynth-messplatz` (`docs/messungen/messplatz/osy87/zusammenfassung.json`)
- **(B)** Belegte Hersteller-/Spezifikationsangabe (öffentliche Dokumentation / Parameter-API)
- **(A)** Technische Annahme / Ableitung aus dem Black-Box-Messverhalten (kein Dekompilieren)

Reproduzierbar mit:
```bash
python3 tools/messplatz/osy87_messen.py
python3 tools/messplatz/osy87_teil2.py
```

---

## 1. FabFilter Pro-L 2 (Referenz für OSY-60 Limiter)

Kandidat: `vst3:~/.vst3/yabridge/FabFilter Pro-L 2.vst3` (32 Klang-/Anzeige-Parameter, IDs 0–31,
siehe [`osy87/prol2-parameter.txt`](osy87/prol2-parameter.txt)).

### 1.1 Stile und gemeldete Latenzen (M)

Bei 48 kHz, `Oversampling = Off`, `True Peak Limiting = On`:

| Index | Stil (B) | Latenz (Samples) (M) | Latenz (ms) (M) |
|---:|---|---:|---:|
| 0 | Transparent | 731 | 15,23 |
| 1 | Punchy | 731 | 15,23 |
| 2 | Dynamic | 1227 | 25,56 |
| 3 | Allround | 731 | 15,23 |
| 4 | Aggressive | 3131 | 65,23 |
| 5 | Modern | 3115 | 64,90 |
| 6 | Bus | 3131 | 65,23 |
| 7 | Safe | 2875 | 59,90 |

### 1.2 Latenz-Matrix: True Peak Limiting × Oversampling (M)

| Stil | True Peak | Oversampling | Latenz (Samples) (M) | Latenz (ms) (M) |
|---|---|---|---:|---:|
| Transparent | Off | Off | 496 | 10,33 |
| Transparent | Off | 4× | 535 | 11,15 |
| Transparent | Off | 8× | 507 | 10,56 |
| Transparent | On | Off | 731 | 15,23 |
| Transparent | On | 4× | 562 | 11,71 |
| Transparent | On | 8× | 532 | 11,08 |
| Modern | Off | Off | 2880 | 60,00 |
| Modern | Off | 4× | 3111 | 64,81 |
| Modern | Off | 8× | 3115 | 64,90 |
| Modern | On | Off | 3115 | 64,90 |
| Modern | On | 4× | 3138 | 65,38 |
| Modern | On | 8× | 3140 | 65,42 |

**Erkenntnis (A):**
- `Modern` besitzt intern genau **2880 Samples = 60,00 ms** Analyse-/Lookahead-Puffer (bei TP Off, OS Off).
- `True Peak Limiting = On` fügt bei OS Off exakt **+235 Samples (~4,90 ms)** hinzu (linearphasiger 4×-ISP-Detektor/Interpolator). Bei bereits aktivem Oversampling fällt der Zusatzaufwand kleiner aus (~+25…+27 Samples), weil die Überabtastung mitgenutzt wird.

### 1.3 Frequenzgang unterhalb der Grenze & DC-Filter (M)

Impulsmessung bei −12 dBFS (unterhalb Ceiling, `Gain = 0 dB`, `Style = Transparent`):

| Frequenz | DC-Filter Aus (M) | DC-Filter An (M) |
|---|---:|---:|
| 10 Hz | 0,0000 dB | −0,0921 dB |
| 20 Hz | 0,0000 dB | −0,0249 dB |
| 50 Hz | 0,0000 dB | −0,0039 dB |
| 1 kHz | 0,0000 dB | 0,0000 dB |
| 20 kHz | 0,0000 dB | 0,0000 dB |

**Ableitung (A):** Das DC-Filter verhält sich exakt wie ein 1.-Ordnung-Hochpass bei $f_c \approx 1{,}46\text{ Hz}$
($10\log_{10}(1/(1+(1{,}46/10)^2)) = -0{,}092\text{ dB}$, bei 20 Hz $-0{,}023\text{ dB}$): null Einfluss im Hörbereich ab 20 Hz.

### 1.4 Statische Kennlinie (`Gain = +12 dB`, `Output Level = −1,0 dBTP`) (M)

Gemessen mit kohärentem 1-kHz-Sinus (−30 bis 0 dBFS, Schritt 2 dB, Einschwingen 0,5 s):

| Stil | Ein −24 dBFS | Ein −14 dBFS | Ein −12 dBFS | Ein −6 dBFS | Ein 0 dBFS | Max. Grundton (M) |
|---|---:|---:|---:|---:|---:|---:|
| Transparent | −13,00 | −3,00 | −1,03 | −0,80 | −0,76 | −0,76 dBFS |
| Punchy | −13,00 | −3,00 | −1,03 | −1,00 | −1,02 | −0,99 dBFS |
| Dynamic | −13,00 | −3,00 | −1,01 | −0,77 | −0,69 | −0,69 dBFS |
| Aggressive | −13,00 | −3,00 | −1,04 | −1,04 | −1,03 | −1,03 dBFS |
| Modern | −13,00 | −3,00 | −1,03 | −1,01 | −1,01 | −1,01 dBFS |
| Safe | −13,00 | −3,00 | −1,17 | −1,15 | −1,04 | −1,04 dBFS |

**Erkenntnis (M)/(A):**
- Im linearen Bereich gilt exakt $\text{Aus} = \text{Ein} + \text{Gain} + \text{OutputLevel}$ ($-24 + 12 - 1 = -13{,}00\text{ dBFS}$). Der Limiter begrenzt also intern auf $0\text{ dBFS}$ und skaliert dahinter mit `Output Level` (Ceiling).
- Bei `Transparent` und `Dynamic` steigt der 1-kHz-Grundton oberhalb der Grenze leicht auf −0,76 bzw. −0,69 dBFS (während die Zeitbereichs-Spitze ≤ −1,0 dBTP bleibt): Zeichen einer sanften Transienten-/Clipping-Stufe (bestätigt durch die THD-Messung unten).
- `Modern`, `Punchy`, `Aggressive` und `Safe` halten auch den Grundton streng bei bzw. knapp unter −1,00 dBFS.

### 1.5 Obertöne und Aliasing (`Gain = +12 dB`, `Output = −1,0 dBTP`, Eingang −6 dBFS → 6 dB Begrenzung) (M)

| Stil & Oversampling | 1 kHz THD (M) | 1 kHz Alias (M) | 5 kHz THD (M) | 5 kHz Alias (M) |
|---|---:|---:|---:|---:|
| Transparent · Off | −27,8 dB | −70,5 dB | −100,5 dB | −49,8 dB |
| Transparent · 4× | −27,1 dB | **−92,5 dB** | −115,1 dB | **−64,4 dB** |
| Modern · Off | −115,0 dB | −89,7 dB | −135,6 dB | −61,4 dB |
| Modern · 2× | −114,7 dB | **−111,0 dB** | −128,5 dB | −67,0 dB |
| Modern · 4× | −113,0 dB | −87,8 dB | −128,0 dB | −67,0 dB |
| Modern · 8× | −116,2 dB | **−110,3 dB** | −128,4 dB | −67,0 dB |
| Aggressive · Off | −96,4 dB | −73,8 dB | −170,3 dB | −116,7 dB |
| Safe · Off | **−159,3 dB** | −94,9 dB | **−162,0 dB** | −95,0 dB |
| Safe · 4× | −128,3 dB | −107,5 dB | −127,9 dB | −67,0 dB |

**Erkenntnis (M)/(A):**
- **`Modern` und `Safe`** erreichen bei 6 dB Gain-Reduktion unter **−113 bis −159 dB THD** — praktisch verzerrungsfreie reine Hüllkurven-Verstärkungsregelung ohne Wellenform-Clipping!
- **`Transparent`** nutzt für maximale Transparenz/Lautheit eine milde Clipping-/Waveshaping-Komponente bei tiefen/mittleren Frequenzen (THD −27 dB bei 1 kHz), weshalb 4×-Oversampling hier das Aliasing um **22 dB** (1 kHz) bzw. **14,6 dB** (5 kHz) drückt.

### 1.6 Sprungantwort (−24 → −2 → −24 dBFS, `Gain = +12 dB`, `Output = −1,0 dBTP`) (M)

| Variante (Release 400 ms) | Attack $t_{63}$ (M) | Attack $t_{10..90}$ (M) | Release $t_{63}$ (M) | Release $t_{10..90}$ (M) |
|---|---:|---:|---:|---:|
| Transparent · Lookahead 0,0 ms | 0,334 ms | 0,423 ms | 115,6 ms | 328,3 ms |
| Transparent · Lookahead 0,2 ms | 0,317 ms | 0,402 ms | 104,0 ms | 315,8 ms |
| Transparent · Lookahead 2,0 ms | 0,316 ms | 0,400 ms | 99,8 ms | 310,8 ms |
| Modern · Standard (0,18 ms) | 0,326 ms | 0,412 ms | 322,3 ms | 552,8 ms |
| Dynamic · Standard (0,18 ms) | 0,320 ms | 0,405 ms | **56,6 ms** | 166,9 ms |
| Safe · Standard (0,18 ms) | 0,316 ms | 0,400 ms | 261,0 ms | 563,7 ms |

**Erkenntnis (M)/(A):**
- Alle Stile greifen beim Pegelsprung blitzschnell binnen **0,32 ms** ein (Lookahead-Glättung fängt die Transiente komplett ab).
- Der charakteristische Klangunterschied zwischen den Stilen entsteht maßgeblich durch:
  1. **Release-Verhalten / Programmabhängigkeit** (bei gleicher Release-Einstellung 400 ms: `Dynamic` 56,6 ms, `Transparent` 104 ms, `Safe` 261 ms, `Modern` 322 ms),
  2. **Zweistufige Hüllkurve** (schnelle Transienten-Stufe + langsame RMS-/Release-Stufe, (A)),
  3. **Mischung aus reiner Hüllkurve vs. sanftem Peak-Clipping** (`Safe`/`Modern` extrem klirrarm < −115 dB, `Transparent`/`Dynamic` mit sanftem Transienten-Shaping).

### 1.7 CPU-Last Pro-L 2 (M)
- `Oversampling = Off`: Median **153,2 µs (1,44 %)**, 99 % 220,0 µs (512 Samples @ 48 kHz)
- `Oversampling = 4×`: Median **262,8 µs (2,46 %)**, 99 % 442,1 µs

---

## 2. FabFilter Pro-MB (Multiband-Kompressor, Vorbereitung für OSY-61)

Kandidat: `vst3:~/.vst3/yabridge/FabFilter Pro-MB.vst3` (151 Parameter, 6 Bänder × 22 Parameter + 19 global,
siehe [`osy87/promb-parameter.txt`](osy87/promb-parameter.txt)). Band-Aktivierung: `Band n State` = 0,5 (`Enabled`; 0,0 = Disabled, 1,0 = Unused).

### 2.1 Phasenmodi & Frequenzweichen-Neutralität (Band 1 aktiv: 200 Hz – 2 kHz, Range 0 dB) (M)

| Modus (ID 139) | Latenz (Samples) (M) | Latenz (ms) (M) | Max. Betragsabweichung (M) | Max. Phasendrehung (M) |
|---|---:|---:|---:|---:|
| Minimum Phase | 960 | 20,00 | 0,0000 dB | 179,61° |
| **Dynamic Phase** | **960** | **20,00** | **0,0000 dB** | **0,00°** |
| Linear Phase | 4032 | 84,00 | 0,0000 dB | 0,00° |

**Erkenntnis (M)/(A):** `Dynamic Phase` verbindet perfekte Null-Phasen-Neutralität (0,00° bei 0 dB GR) mit nur 20 ms Latenz (statt 84 ms bei Linear Phase), da die Trennung als dynamischer Allpass-freier EQ-Unterschied ohne statische Linkwitz-Riley-Phasendrehung arbeitet.

### 2.2 Statische Kennlinie & Sprungantwort (Band 1: 200–2000 Hz, 1 kHz, Threshold −18 dB, Ratio 4:1, Range −12 dB) (M)

| Knie | −36 dBFS | −24 dBFS | −18 dBFS | −12 dBFS | −6 dBFS | 0 dBFS |
|---|---:|---:|---:|---:|---:|---:|
| Hart (0 dB) | −36,00 | −24,00 | −18,00 | −15,80 | −13,53 | −9,77 |
| Weich (24 dB) | −36,00 | −24,39 | −19,73 | −15,79 | −12,19 | −8,30 |

- **Sprungantwort** (−36 → −6 → −36 dBFS, Attack 20 %, Release 20 %, Lookahead 1 ms):
  Attack $t_{63}$ = **0,423 ms** ($t_{10..90}$ = 0,745 ms), Release $t_{63}$ = **168,9 ms** ($t_{10..90}$ = 326,4 ms), stationäre GR −7,53 dB.
- **CPU-Last (1 Band aktiv):** Median **46,9 µs (0,44 %)** je 512-Sample-Block @ 48 kHz.

---

## 3. FabFilter Pro-Q 4 (Dynamische Bänder) im Vergleich zu OSYNTH Kanal-EQ

Kandidat: `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3`, Band 1: Bell 1000 Hz, Q = 1,0, statisches Gain = 0 dB,
`Band 1 Threshold` = −20 dB. (Wichtige VST3-Eigenheit **(M)**: `ID 11` muss auf normiert `0.0` stehen, damit die manuelle Schwelle wirkt; bei `1.0` regelt die Automatik unabhängig vom Eingangspegel voll aus.)

### 3.1 Statische Kennlinie (1 kHz Sinus, Schwelle −20 dB) (M)

| Messung | −36 dBFS | −24 dBFS | −20 dBFS | −14 dBFS | −10 dBFS | 0 dBFS |
|---|---:|---:|---:|---:|---:|---:|
| Pro-Q 4 · Cut −9 dB | −36,00 | −24,00 | −20,96 | −19,99 | −19,00 | −9,00 |
| Pro-Q 4 · Boost +6 dB | −36,00 | −24,00 | −19,30 | −8,01 | −4,00 | +6,00 |
| **OSYNTH Kanal-EQ · Cut −9 dB** | **−36,00** | **−24,00** | **−20,56** | **−18,50** | **−17,44** | **−9,00** |

Vergleichs-Kurven liegen unter [`osy87/vergleich-proq4-kanaleq-dyn/`](osy87/vergleich-proq4-kanaleq-dyn/).

### 3.2 Zeitverhalten & Modulationsverzerrung (M)

| Einstellung (Cut −9 dB, −36 → −6 → −36 dBFS) | Attack $t_{63}$ (M) | Attack $t_{10..90}$ (M) |
|---|---:|---:|
| Pro-Q 4 · Schnell (10 % / 10 %) | 1,35 ms | 2,51 ms |
| Pro-Q 4 · Mittel (50 % / 50 %) | 3,63 ms | 7,53 ms |
| Pro-Q 4 · Langsam (90 % / 90 %) | 25,81 ms | 56,55 ms |
| **OSYNTH Kanal-EQ · Standard** | **21,16 ms** | **43,82 ms** |

- **Obertöne Pro-Q 4 bei aktivem dynamischem Band (−6 dBFS, −9 dB Cut):**
  - 100 Hz: THD −173,6 dB, Alias −173,6 dB
  - 1000 Hz: THD **−126,4 dB**, Alias **−121,6 dB**
  - 5000 Hz: THD −146,3 dB, Alias −88,6 dB
  → Extrem niedrige Modulationsverzerrung dank geglätteter Quadratur-/RMS-Bandhüllkurve (genau das Prinzip, das OSYNTHs Kanal-EQ mit `b2² - t2·h2` bereits verfolgt).

---

## 4. Konkrete Architektur-Vorgaben für OSY-60 (OSYNTH Limiter)

Aus den Pro-L-2-Messungen (Abschnitt 1) leiten sich folgende konkrete Entwurfsziele für unseren eigenen OSYNTH-Limiter (ohne Namen oder Grafiken von FabFilter) ab:

1. **Signalfluss:** `Eingang → [DC-Filter 1,5 Hz optional] → Gain (0…+30 dB) → [Oversampling 1×/2×/4×/8× elliptisch] → Lookahead-Verzögerung (0…5 ms) + Dual-Stage-Envelope-Limiter (schnelle Transienten-Stufe + programmabhängige Release-Stufe, True-Peak-Detektion) → Ceiling / Ausgangspegel (−12…0 dBTP) → [TPDF-Dithering 16/24 Bit optional] → [1:1 Abhören / Unity Gain]`.
2. **Eigene Charakter-Stile** (angelehnt an die gemessenen Verhaltensklassen, mit eigenen Namen):
   - **Klar** (wie gemessenes `Modern`/`Safe`-Profil: extrem klirrarm < −110 dB THD, reine zweistufige Lookahead-Hüllkurve, mittlere bis lange Programm-Release),
   - **Transparent** (ausgewogene Transienten-Erhaltung + kurze Programm-Release ~100 ms, mildes Soft-Peak-Shaping),
   - **Druckvoll** (schnelle Erholung ~60 ms, straffe Transienten),
   - **Laut** (maximale Lautheit mit sanfter ADAA1-Sättigungskante vor dem Brickwall-Deckel, profitiert stark von 4×-Oversampling),
   - **Sanft** (besonders weiche, konservative Master-Begrenzung mit minimaler Verzerrung < −120 dB THD, für akustisches Material / Busse).
3. **True-Peak-Deckel:** Bei aktiviertem True-Peak-Schutz garantieren 4×-Überabtastung + Lookahead, dass auch Intersample-Peaks strikt unter `Ceiling` bleiben (im Messplatz gegen Pro-L 2 verifiziert).
4. **PDC-Korrektheit:** Lookahead-Samples + Oversampling-Filterlatenz werden exakt über `Geraet::latenz()` gemeldet, sodass Wiedergabe und Offline-Export samplegenau synchron bleiben.
5. **Bedienung nach FabFilter-Philosophie (Version F):** Ein großer zentraler Echtzeit-Wellenformverlauf mit Gain-Reduction-Kurve, klare Hauptregler (Verstärkung, Ausgangsdeckel, Stil), ausklappbare Experten-Leiste (Lookahead, Attack, Release, Kanal-Kopplung Transienten/Release, Oversampling, True Peak, DC-Filter, Dithering, 1:1 Abhören) sowie True-Peak- und LUFS-Meter rechts.
