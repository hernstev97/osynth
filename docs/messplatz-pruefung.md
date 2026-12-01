# Messplatz: Bericht der Prüfreihe

Stand 01.12.2026 (OSY-63). Erzeugt von `osynth-messplatz pruefreihe`; nicht von Hand ändern.
Die Grenzen stehen in `docs/messplatz-toleranzen.md`, die Rechenwege in `docs/messplatz-verfahren.md`.

## Ergebnis

**Bestanden.** 354 Fälle, 4598 Prüfungen, alle innerhalb der Grenzen.

| Abschnitt | Fälle | Prüfungen | bestanden |
|---|---:|---:|---:|
| 1. Durchleitung | 21 | 81 | 81 |
| 2. Reine Verzögerung | 18 | 84 | 84 |
| 3. Filter mit geschlossener Formel | 264 | 1053 | 1053 |
| 4. Statische Verzerrer | 12 | 741 | 741 |
| 5. Kompressor | 39 | 291 | 291 |
| 6. Zweite Rechnung in Python | – | 2331 | 2331 |
| 7. Wiederholbarkeit | – | 1 | 1 |
| 8. CPU-Last und Vergleich | – | 7 | 7 |
| 9. Gegenkontrolle: verstimmte Geräte fallen durch | – | 9 | 9 |

## 1. Durchleitung

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Ausgang bitgleich zum Eingang (abweichende Samples) | 0 Samples | 0 Samples | `durch_impuls_echo_44100` | 18 | 18 |
| Betrag (Impuls) | 1,00e-9 dB | 0 dB | `durch_impuls_echo_44100` | 9 | 9 |
| Betrag (Sweep) | 1,00e-6 dB | 0 dB | `durch_sweep_echo_44100` | 9 | 9 |
| Grundton und Obertöne ab −100 dBFS gegen Soll | 0,001 dB | 3,33e-9 dB | `durch_ton_plugin_44100` | 12 | 12 |
| Phase (Impuls) | 1,00e-9 ° | 0 ° | `durch_impuls_echo_44100` | 9 | 9 |
| Phase (Sweep) | 1,00e-6 ° | 0 ° | `durch_sweep_echo_44100` | 9 | 9 |
| THD+N des Testtons bei 0 dBFS (Boden der Auswertung) | -150 dB | -153,7451 dB | `durch_ton_plugin_48000` | 3 | 3 |
| alle berechneten Anteile, absoluter Fehler | 1,00e-8 | 5,00e-10  | `durch_ton_plugin_44100` | 12 | 12 |

Boden der Auswertung, gemessen an der Durchleitung (Testton 997 Hz, 32 Bit Gleitkomma). Der Weg selbst rauscht nicht: Ausgang und Eingang sind bitgleich, die Differenz ist digital null. Was hier steht, ist die Rundung des Testtons auf 32 Bit.

| Abtastrate | Pegel | THD+N | stärkster einzelner Anteil |
|---:|---:|---:|---:|
| 44100 Hz | 0 dBFS | -153,7 dB | -183,6 dBFS |
| 44100 Hz | -20 dBFS | -152,3 dB | -202,3 dBFS |
| 44100 Hz | -40 dBFS | -151,3 dB | -220,9 dBFS |
| 44100 Hz | -60 dBFS | -151,9 dB | -241,9 dBFS |
| 48000 Hz | 0 dBFS | -153,7 dB | -183,6 dBFS |
| 48000 Hz | -20 dBFS | -152,3 dB | -202,3 dBFS |
| 48000 Hz | -40 dBFS | -151,3 dB | -220,9 dBFS |
| 48000 Hz | -60 dBFS | -151,9 dB | -241,9 dBFS |
| 96000 Hz | 0 dBFS | -153,7 dB | -183,6 dBFS |
| 96000 Hz | -20 dBFS | -152,3 dB | -202,3 dBFS |
| 96000 Hz | -40 dBFS | -151,3 dB | -220,9 dBFS |
| 96000 Hz | -60 dBFS | -151,9 dB | -241,9 dBFS |

## 2. Reine Verzögerung

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Betrag | 1,00e-9 dB | 4,82e-15 dB | `verzoegerung_1000_impuls_44100` | 15 | 15 |
| Betrag (Sweep) | 0,001 dB | 1,74e-14 dB | `verzoegerung_64_sweep_44100` | 3 | 3 |
| Gruppenlaufzeit | 1,00e-6 Samples | 1,82e-12 Samples | `verzoegerung_4097_impuls_44100` | 15 | 15 |
| Phase nach Abzug der Latenz (Sweep) | 0,001 ° | 1,88e-12 ° | `verzoegerung_64_sweep_44100` | 3 | 3 |
| Phase nach Abzug der Latenz = Abweichung von der Geraden | 1,00e-6 ° | 1,16e-10 ° | `verzoegerung_4097_impuls_44100` | 15 | 15 |
| gemeldete Latenz | 0 Samples | 0 Samples | `verzoegerung_1_impuls_44100` | 18 | 18 |
| gemessene Latenz (Spitze der Impulsantwort) | 0 Samples | 0 Samples | `verzoegerung_1_impuls_44100` | 15 | 15 |

## 3. Filter mit geschlossener Formel

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Abklingen im Messfenster | -140 dB | -181,2928 dB | `glocke_30hz_q10_+18db_44100` | 261 | 261 |
| Betrag gegen Soll | 0,001 dB | 3,64e-5 dB | `hochpass_2000hz_o2_48000` | 261 | 261 |
| Betrag gegen Soll (Sweep) | 0,001 dB | 7,89e-7 dB | `glocke_1000hz_q1_+6db_sweep_44100` | 3 | 3 |
| Phase gegen Soll | 0,01 ° | 1,29e-4 ° | `hochpass_12000hz_o8_96000` | 261 | 261 |
| Phase gegen Soll (Sweep) | 0,01 ° | 6,55e-6 ° | `glocke_1000hz_q1_+6db_sweep_44100` | 3 | 3 |
| absoluter Fehler |H − H_soll| | 1,00e-6 | 1,79e-7  | `hoehenshelf_8000hz_+12db_48000` | 264 | 264 |

Größter Fehler des Betrags je Filterart und Abtastrate (dB, Hörbereich, Soll ≥ −40 dB):

| Filter | 44100 Hz | 48000 Hz | 96000 Hz |
|---|---:|---:|---:|
| glocke | 1,59e-6 | 1,62e-6 | 1,71e-6 |
| hochpass | 1,51e-5 | 3,64e-5 | 2,86e-5 |
| hoehenshelf | 5,43e-7 | 1,08e-6 | 7,02e-7 |
| tiefenshelf | 8,28e-7 | 1,12e-6 | 1,51e-6 |
| tiefpass | 1,78e-5 | 2,02e-5 | 7,54e-6 |

## 4. Statische Verzerrer

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Alias-Summe gegen Soll | 0,01 dB | 3,17e-5 dB | `tanh4_ton_48000` | 61 | 61 |
| Grundton und Obertöne ab −100 dBFS gegen Soll | 0,001 dB | 1,23e-4 dB | `tanh4_ton_44100` | 144 | 144 |
| THD gegen Soll | 0,001 dB | 1,75e-6 dB | `tanh1_ton_44100` | 110 | 110 |
| THD+N gegen Soll | 0,01 dB | 1,76e-6 dB | `tanh1_ton_48000` | 132 | 132 |
| alle berechneten Anteile, absoluter Fehler | 1,00e-8 | 7,56e-10  | `tanh4_ton_96000` | 144 | 144 |
| stärkster nicht erwarteter Anteil | -150 dBFS | -181,14 dBFS | `tanh4_ton_96000` | 75 | 75 |
| stärkster nicht erwarteter Oberton | -150 dBFS | -180,7251 dBFS | `tanh4_ton_96000` | 75 | 75 |

## 5. Kompressor

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Aufholverstärkung aus der Anpassung | 0,001 dB | 1,22e-8 dB | `komp_t30_r2_k0_a10ms_r100ms_kennlinie_44100` | 18 | 18 |
| Kniebreite aus der Anpassung | 0,05 dB | 3,08e-6 dB | `komp_t18_r2_k12_a100ms_r100ms_kennlinie_48000` | 18 | 18 |
| Punkte der Kennlinie gegen Soll | 0,001 dB | 4,06e-7 dB | `komp_t18_r20_k0_a1ms_r50ms_kennlinie_96000` | 18 | 18 |
| Ratio aus der Anpassung | 0,1 % | 1,38e-5 % | `komp_t18_r20_k0_a1ms_r50ms_kennlinie_96000` | 18 | 18 |
| Schwelle aus der Anpassung | 0,01 dB | 3,44e-7 dB | `komp_t18_r2_k12_a100ms_r100ms_kennlinie_44100` | 18 | 18 |
| Verfahren punktweise | 0 | 0  | `komp_t30_r2_k0_a10ms_r100ms_sprung_44100` | 21 | 21 |
| Verstärkung am Ende gegen Kennlinie | 0,001 dB | 1,76e-7 dB | `komp_treppe_96000` | 54 | 54 |
| Zeit bis 63 % (Attack) | je Fall | 0,1025 ms | `komp_treppe_44100` | 27 | 27 |
| Zeit bis 63 % (Release) | je Fall | 0,1972 ms | `komp_t30_r4_k6_a1ms_r50ms_sprung_44100` | 27 | 27 |
| Zeitkonstante Attack (Exponential-Anpassung) | 0,1 % | 0,0125 % | `komp_t30_r4_k6_a1ms_r50ms_sprung_44100` | 27 | 27 |
| Zeitkonstante Release (Exponential-Anpassung) | 0,1 % | 8,85e-6 % | `komp_treppe_96000` | 27 | 27 |
| eingeschwungen (Drift im Messfenster) | 0,001 dB | 7,32e-8 dB | `komp_t30_r20_k6_a100ms_r500ms_kennlinie_44100` | 18 | 18 |

## 6. Zweite Rechnung in Python

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Python: Abklingen | 1,00e-6 dB | 4,77e-12 dB | `glocke_30hz_q10_+18db_96000` | 285 | 285 |
| Python: Aufholverstärkung | 0,001 dB | 1,99e-12 dB | `komp_t30_r20_k6_a100ms_r500ms_kennlinie_48000` | 18 | 18 |
| Python: Betrag | 1,00e-6 dB | 2,50e-10 dB | `hochpass_2000hz_o4_44100` | 300 | 300 |
| Python: Gruppenlaufzeit | 1,00e-6 Samples | 1,57e-9 Samples | `glocke_1000hz_q1_+6db_sweep_96000` | 300 | 300 |
| Python: Kniebreite | 0,005 dB | 1,28e-10 dB | `komp_t30_r20_k6_a100ms_r500ms_kennlinie_44100` | 18 | 18 |
| Python: Latenz | 0 | 0  | `durch_impuls_echo_44100` | 300 | 300 |
| Python: Pegel von Grundton, Obertönen, Alias-Anteilen | 1,00e-6 dB | 1,20e-11 dB | `clip_ton_48000` | 15 | 15 |
| Python: Phase | 1,00e-6 ° | 1,28e-12 ° | `hochpass_2000hz_o1_44100` | 300 | 300 |
| Python: Phase (Anteile ab −100 dBFS) | 1,00e-6 ° | 2,95e-11 ° | `clip_ton_96000` | 15 | 15 |
| Python: Punkte der Kennlinie | 1,00e-6 dB | 6,89e-13 dB | `komp_t30_r2_k0_a10ms_r100ms_kennlinie_96000` | 18 | 18 |
| Python: Ratio | 0,01 % | 2,00e-9 % | `komp_t18_r20_k0_a1ms_r50ms_kennlinie_48000` | 18 | 18 |
| Python: Schwelle | 0,001 dB | 1,53e-11 dB | `komp_t18_r20_k0_a1ms_r50ms_kennlinie_48000` | 18 | 18 |
| Python: THD, THD+N, Rest, Alias-Summe | 1,00e-6 dB | 6,93e-13 dB | `tanh1_ton_96000` | 15 | 15 |
| Python: Träger-Verlauf | 1,00e-6 dB | 1,55e-14 dB | `komp_t18_r4_k12_a10ms_r500ms_sprung_96000` | 21 | 21 |
| Python: Verstärkung vor und nach dem Sprung | 1,00e-6 dB | 1,07e-14 dB | `komp_treppe_96000` | 21 | 21 |
| Python: Zeiten (63 %, 10–90 %, tau), relativ | 1,00e-6 | 2,20e-14  | `komp_t30_r20_k6_a100ms_r500ms_sprung_96000` | 21 | 21 |
| Python: gleiche Listen (Ordnungen, Punkte) | 0 | 0  | `durch_ton_plugin_44100` | 15 | 15 |
| Sollkennlinie Rust gegen Python | 1,00e-9 dB | 0 dB | `komp_t30_r2_k0_a10ms_r100ms_kennlinie_44100` | 18 | 18 |
| Sollkurve Rust gegen scipy: Betrag | 1,00e-7 dB | 5,51e-9 dB | `glocke_30hz_q10_+18db_96000` | 300 | 300 |
| Sollkurve Rust gegen scipy: Phase | 1,00e-7 ° | 5,38e-8 ° | `glocke_30hz_q10_+18db_96000` | 300 | 300 |
| Sollspektrum Formel (Rust) gegen numerische Fourier-Reihe (Python), absolut | 1,00e-9 | 6,34e-14  | `clip_ton_44100` | 15 | 15 |

## 7. Wiederholbarkeit

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Dateien, die sich zwischen zwei Läufen unterscheiden (von 3933) | 0 Dateien | 0 Dateien | `lauf1 gegen lauf2` | 1 | 1 |

Verglichen: 3933 Dateien je Lauf (Rohaufnahmen, JSON, Bilder, Berichte, Ergebnisse der Python-Rechnung), ohne die CPU-Messung (`leistung.json`, `leistung.md`). SHA-256 über alle Datei-Hashes des ersten Laufs: `5d05640a3acbff293bac854aea3942a1a1b57a59b77709d58df4d6ce09b26321`.

## 8. CPU-Last und Vergleich

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| CPU: Median der Blockzeit über der eingestellten Last | je Fall | 95 ns | `echo_100us` | 2 | 2 |
| CPU: Median unter der eingestellten Last | 0 ns | 0 ns | `echo_100us` | 2 | 2 |
| Vergleich: Kandidat gegen sich selbst | 0 | 0  | `vergleich` | 1 | 1 |
| Vergleich: Ort der größten Abweichung (Mittenfrequenz der Glocken) | 0,1 % | 0,003 % | `vergleich` | 1 | 1 |
| Vergleich: größte Abweichung zweier Glocken (Soll 0,5 dB) | 0,001 dB | 3,00e-7 dB | `vergleich` | 1 | 1 |

CPU-Messung gegen künstliche Last im Plugin-Prozess (Blockzeiten; diese Zahlen schwanken von Lauf zu Lauf):

| eingestellte Last | Median | Mittel | 99 % | Maximum |
|---:|---:|---:|---:|---:|
| 100 µs | 100,1 µs | 100,1 µs | 100,2 µs | 102,2 µs |
| 500 µs | 500,1 µs | 500,1 µs | 500,2 µs | 501,4 µs |

## 9. Gegenkontrolle: verstimmte Geräte fallen durch

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| erkannt an „Betrag gegen Soll“ (0 = erkannt) | 0 | 0  | `Glocke mit 6,002 statt 6 dB` | 2 | 2 |
| erkannt an „Grundton und Obertöne“ (0 = erkannt) | 0 | 0  | `Clip bei 0,5002 statt 0,5` | 1 | 1 |
| erkannt an „Phase gegen Soll“ (0 = erkannt) | 0 | 0  | `Glocke bei 1000,5 statt 1000 Hz` | 1 | 1 |
| erkannt an „Ratio aus der Anpassung“ (0 = erkannt) | 0 | 0  | `Kompressor mit Ratio 4,01 statt 4` | 1 | 1 |
| erkannt an „Schwelle aus der Anpassung“ (0 = erkannt) | 0 | 0  | `Kompressor mit Schwelle −30,02 statt −30 dB` | 1 | 1 |
| erkannt an „THD gegen Soll“ (0 = erkannt) | 0 | 0  | `Tanh mit drive 1,0005 statt 1` | 1 | 1 |
| erkannt an „Zeitkonstante Attack“ (0 = erkannt) | 0 | 0  | `Kompressor mit Attack 10,05 statt 10 ms` | 1 | 1 |
| erkannt an „gemessene Latenz“ (0 = erkannt) | 0 | 0  | `Verzögerung 65 statt 64 Samples` | 1 | 1 |

## Verlauf der Abnahme

**Erster voller Lauf, 01.12.2026: nicht bestanden.** 12 von 4598 Prüfungen lagen außerhalb der
Grenzen, alle bei einem Filter: Glocke 30 Hz, Q 10, +18 dB, bei allen drei Abtastraten (Betrag
bis 0,0092 dB neben dem Soll, Phase 0,055°). Ursache war die Prüfreihe, nicht die Auswertung:
Diese Glocke klingt mit einer Zeitkonstante von 0,3 s aus (Güte der Pole = Q · 10^(gain/40) =
28), das Messfenster war 2 s lang, die Impulsantwort also abgeschnitten. Der Messplatz hat das
selbst gemeldet: „Abklingen im Messfenster −78 dB“ statt höchstens −140 dB.

Änderung danach: Das Fenster für Glocken richtet sich nach ihrer Zeitkonstante (20
Zeitkonstanten, mindestens 2 s; für diese Glocke 6 s). Grenzen und Auswertung blieben
unverändert. Der Bericht oben ist der Lauf nach dieser Änderung.

Für echte Messungen heißt das: Bei schmalen, tiefen Filtern muss das Fenster lang genug sein.
Der Bericht jeder Messung warnt, wenn die Antwort im Fenster nicht abgeklungen ist.

## Beispiele

Sechs Bilder aus dem Lauf, jeweils Messung und Sollwert übereinander.

Glocke 1 kHz, Q 4, +18 dB bei 48 kHz, und die Abweichung vom Soll:

![Glocke, Betrag](messungen/messplatz/pruefreihe/glocke_betrag.svg)

![Glocke, Abweichung vom Soll](messungen/messplatz/pruefreihe/glocke_abweichung.svg)

Hochpass 200 Hz, 48 dB je Oktave:

![Hochpass, Betrag](messungen/messplatz/pruefreihe/hochpass_betrag.svg)

Harter Clip bei ±0,5, Ton 5 kHz mit 0 dBFS: Obertöne und die Anteile, die über der halben
Abtastrate liegen und zurückfalten:

![Clip, Spektrum](messungen/messplatz/pruefreihe/clip_spektrum.svg)

Kompressor-Prüfgerät, Schwelle −30 dB, Ratio 4, Knie 6 dB: Kennlinie und Pegelsprünge.

![Kompressor, Kennlinie](messungen/messplatz/pruefreihe/kompressor_kennlinie.svg)

![Kompressor, Verstärkung über der Zeit](messungen/messplatz/pruefreihe/kompressor_verlauf.svg)

Vergleich zweier Glocken mit 6,0 und 6,5 dB:

![Vergleich](messungen/messplatz/pruefreihe/vergleich_betrag.svg)

## Nachstellen

```
tools/messplatz-gegenprobe/einrichten.sh
OSYNTH_THIRD_PARTY=$PWD/third_party cargo build --release \
    -p osynth-messplatz -p osynth-messplatz-pruefplugin -p osynth-plugin-worker
target/release/osynth-messplatz pruefreihe --aus target/messplatz/pruefreihe \
    --stand "<Datum>" --bericht docs/messplatz-pruefung.md \
    --anmerkung docs/messungen/messplatz/pruefreihe-anmerkung.md
```

Der Lauf dauert etwa anderthalb Minuten und legt je Lauf rund 2 GB Rohaufnahmen unter
`target/` ab (nicht im Repo). Jeder Fall hat dort seinen Ordner mit Bericht, Bildern,
`daten.json` und `gegenprobe.json`.

## Nicht bestanden

Nichts.
