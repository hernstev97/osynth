# Messplatz: Bericht der Prüfreihe

Stand 02.12.2026 (OSY-63). Erzeugt von `osynth-messplatz pruefreihe`; nicht von Hand ändern.
Die Grenzen stehen in `docs/messplatz-toleranzen.md`, die Rechenwege in `docs/messplatz-verfahren.md`.

## Ergebnis

**Bestanden.** 462 Fälle, 6030 Prüfungen, alle innerhalb der Grenzen.

| Abschnitt | Fälle | Prüfungen | bestanden |
|---|---:|---:|---:|
| 1. Durchleitung | 21 | 81 | 81 |
| 2. Reine Verzögerung | 18 | 84 | 84 |
| 3. Filter mit geschlossener Formel | 264 | 1053 | 1053 |
| 4. Statische Verzerrer | 12 | 741 | 741 |
| 5. Kompressor | 39 | 291 | 291 |
| 6. Zweite Rechnung in Python | – | 3013 | 3013 |
| 7. Wiederholbarkeit | – | 1 | 1 |
| 8. CPU-Last und Vergleich | – | 7 | 7 |
| 9. Gegenkontrolle: verstimmte Geräte fallen durch | – | 19 | 19 |
| 10. Zeitverhalten dynamischer Bänder (Auslöser im Hauptsignal und an der Sidechain) | 12 | 84 | 84 |
| 11. Kanäle (links, rechts, Mitte, Seite) | 8 | 53 | 53 |
| 12. True Peak | 28 | 147 | 147 |
| 13. Lautheit (EBU Tech 3341 und 3342) | 19 | 79 | 79 |
| 14. Vor- und Nachschwingen | 15 | 219 | 219 |
| 15. Summe der Frequenzweichen | 14 | 104 | 104 |
| 16. Aliasing-Profil und Zweiton | 12 | 54 | 54 |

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
| Python: Abklingen | 1,00e-6 dB | 4,77e-12 dB | `glocke_30hz_q10_+18db_96000` | 309 | 309 |
| Python: Abweichung von 0 dB und von der reinen Verzögerung | 1,00e-6 dB bzw. ° | 9,38e-13 dB bzw. ° | `weiche_bw2_kerbe_summe_48000` | 14 | 14 |
| Python: Aufholverstärkung | 0,001 dB | 1,99e-12 dB | `komp_t30_r20_k6_a100ms_r500ms_kennlinie_48000` | 19 | 19 |
| Python: Betrag | 1,00e-6 dB | 2,50e-10 dB | `hochpass_2000hz_o4_44100` | 324 | 324 |
| Python: Frequenzen der größten Abweichung | 0 | 0  | `weiche_lr4_gesamt_44100` | 14 | 14 |
| Python: Gruppenlaufzeit | 1,00e-6 Samples | 1,57e-9 Samples | `glocke_1000hz_q1_+6db_sweep_96000` | 324 | 324 |
| Python: Kennzahlen (Pegel, Lautheit, Verhältnisse) | 1,00e-6 dB | 2,13e-8 dB | `vorecho_tiefpass_100hz_o4_96000` | 74 | 74 |
| Python: Kennzahlen (Zeiten), relativ | 1,00e-6 | 0  | `spitzen_ebu15_fs4_0grad_44100` | 74 | 74 |
| Python: Kennzahlen (Zählwerte, Lagen in Samples) | 0 | 0  | `spitzen_ebu15_fs4_0grad_44100` | 74 | 74 |
| Python: Kniebreite | 0,005 dB | 1,28e-10 dB | `komp_t30_r20_k6_a100ms_r500ms_kennlinie_44100` | 19 | 19 |
| Python: Kurven, Stützstellen relativ | 1,00e-6 | 0  | `spitzen_ebu15_fs4_0grad_44100` | 74 | 74 |
| Python: Kurven, Werte | 1,00e-6 dB | 0 dB | `spitzen_ebu15_fs4_0grad_44100` | 74 | 74 |
| Python: Latenz | 0 | 0  | `durch_impuls_echo_44100` | 324 | 324 |
| Python: Pegel von Grundton, Obertönen, Alias-Anteilen | 1,00e-6 dB | 1,20e-11 dB | `clip_ton_48000` | 15 | 15 |
| Python: Phase | 1,00e-6 ° | 1,28e-12 ° | `hochpass_2000hz_o1_44100` | 324 | 324 |
| Python: Phase (Anteile ab −100 dBFS) | 1,00e-6 ° | 2,95e-11 ° | `clip_ton_96000` | 15 | 15 |
| Python: Punkte der Kennlinie | 1,00e-6 dB | 6,89e-13 dB | `komp_t30_r2_k0_a10ms_r100ms_kennlinie_96000` | 20 | 20 |
| Python: Ratio | 0,01 % | 2,00e-9 % | `komp_t18_r20_k0_a1ms_r50ms_kennlinie_48000` | 19 | 19 |
| Python: Schwelle | 0,001 dB | 1,53e-11 dB | `komp_t18_r20_k0_a1ms_r50ms_kennlinie_48000` | 19 | 19 |
| Python: THD, THD+N, Rest, Alias-Summe | 1,00e-6 dB | 6,93e-13 dB | `tanh1_ton_96000` | 15 | 15 |
| Python: Träger-Verlauf | 1,00e-6 dB | 1,80e-12 dB | `band_selbst_50hz_44100` | 37 | 37 |
| Python: Verstärkung vor und nach dem Sprung | 1,00e-6 dB | 2,70e-13 dB | `band_selbst_50hz_96000` | 37 | 37 |
| Python: Zeiten (63 %, 10–90 %, tau), relativ | 1,00e-6 | 4,82e-14  | `band_selbst_50hz_96000` | 37 | 37 |
| Python: genauer True Peak (eigene Suche auf beiden Seiten) | 0,001 dB | 1,82e-4 dB | `spitzen_clip_48000` | 28 | 28 |
| Python: gleiche Listen (Ordnungen, Punkte) | 0 | 0  | `durch_ton_plugin_44100` | 15 | 15 |
| Soll der Alias-Summe: Formel (Rust) gegen numerische Fourier-Reihe (Python) | 1,00e-7 dB | 1,58e-9 dB | `aliasprofil_clip_96000` | 6 | 6 |
| Soll der Energie vor der Spitze: Rust gegen Python | 1,00e-9 dB | 4,44e-16 dB | `vorecho_linfir_200hz_48000` | 6 | 6 |
| Sollkennlinie Rust gegen Python | 1,00e-9 dB | 0 dB | `komp_t30_r2_k0_a10ms_r100ms_kennlinie_44100` | 19 | 19 |
| Sollkurve Rust gegen scipy: Betrag | 1,00e-7 dB | 5,51e-9 dB | `glocke_30hz_q10_+18db_96000` | 319 | 319 |
| Sollkurve Rust gegen scipy: Phase | 1,00e-7 ° | 5,38e-8 ° | `glocke_30hz_q10_+18db_96000` | 319 | 319 |
| Sollspektrum Formel (Rust) gegen numerische Fourier-Reihe (Python), absolut | 1,00e-9 | 6,34e-14  | `clip_ton_44100` | 15 | 15 |
| Sollspektrum zweier Töne: Formel (Rust) gegen FFT der Kennlinie (Python), absolut | 1,00e-9 | 6,00e-17  | `zweiton_kubik_18k_19k_44100` | 3 | 3 |
| genauer True Peak (Rust) gegen die Interpolation der ganzen Aufnahme über die FFT (Python) | 0,001 dB | 3,83e-4 dB | `spitzen_clip_44100` | 28 | 28 |

## 7. Wiederholbarkeit

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Dateien, die sich zwischen zwei Läufen unterscheiden (von 5071) | 0 Dateien | 0 Dateien | `lauf1 gegen lauf2` | 1 | 1 |

Verglichen: 5071 Dateien je Lauf (Rohaufnahmen, JSON, Bilder, Berichte, Ergebnisse der Python-Rechnung), ohne die CPU-Messung (`leistung.json`, `leistung.md`). SHA-256 über alle Datei-Hashes des ersten Laufs: `81e5dac1695374393baa355a9c2226b8fe729edebef058505451e87eb47438a9`.

## 8. CPU-Last und Vergleich

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| CPU: Median der Blockzeit über der eingestellten Last | je Fall | 213 ns | `echo_500us` | 2 | 2 |
| CPU: Median unter der eingestellten Last | 0 ns | 0 ns | `echo_100us` | 2 | 2 |
| Vergleich: Kandidat gegen sich selbst | 0 | 0  | `vergleich` | 1 | 1 |
| Vergleich: Ort der größten Abweichung (Mittenfrequenz der Glocken) | 0,1 % | 0,003 % | `vergleich` | 1 | 1 |
| Vergleich: größte Abweichung zweier Glocken (Soll 0,5 dB) | 0,001 dB | 3,00e-7 dB | `vergleich` | 1 | 1 |

CPU-Messung gegen künstliche Last im Plugin-Prozess (Blockzeiten; diese Zahlen schwanken von Lauf zu Lauf):

| eingestellte Last | Median | Mittel | 99 % | Maximum |
|---:|---:|---:|---:|---:|
| 100 µs | 100,1 µs | 100,1 µs | 100,3 µs | 107,8 µs |
| 500 µs | 500,2 µs | 500,2 µs | 500,6 µs | 505 µs |

## 9. Gegenkontrolle: verstimmte Geräte fallen durch

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| erkannt an „Ausgang gleich Eingang“ (0 = erkannt) | 0 | 0  | `Lautheit: +0,2 dB bei 1 kHz statt Durchleitung` | 1 | 1 |
| erkannt an „Betrag gegen Soll“ (0 = erkannt) | 0 | 0  | `Glocke mit 6,002 statt 6 dB` | 2 | 2 |
| erkannt an „Energie vor der Spitze gegen Soll“ (0 = erkannt) | 0 | 0  | `Linearphasiger Tiefpass bei 201 statt 200 Hz` | 1 | 1 |
| erkannt an „Grundton und Obertöne“ (0 = erkannt) | 0 | 0  | `Clip bei 0,5002 statt 0,5` | 1 | 1 |
| erkannt an „Lage der Hauptspitze“ (0 = erkannt) | 0 | 0  | `Linearphasiger Tiefpass mit 1499 statt 1500 Samples Latenz` | 1 | 1 |
| erkannt an „Phase gegen Soll“ (0 = erkannt) | 0 | 0  | `Glocke bei 1000,5 statt 1000 Hz` | 1 | 1 |
| erkannt an „Ratio aus der Anpassung“ (0 = erkannt) | 0 | 0  | `Kompressor mit Ratio 4,01 statt 4` | 1 | 1 |
| erkannt an „Sample-Spitze gleich der Clip-Grenze“ (0 = erkannt) | 0 | 0  | `True Peak: Clip bei 0,5002 statt 0,5` | 1 | 1 |
| erkannt an „Schwelle aus der Anpassung“ (0 = erkannt) | 0 | 0  | `Kompressor mit Schwelle −30,02 statt −30 dB` | 1 | 1 |
| erkannt an „THD gegen Soll“ (0 = erkannt) | 0 | 0  | `Tanh mit drive 1,0005 statt 1` | 1 | 1 |
| erkannt an „Verstärkung des Messtons am Ende“ (0 = erkannt) | 0 | 0  | `Bandkompressor mit Schwelle −30,02 statt −30 dB (Auslöser im Hauptsignal)` | 1 | 1 |
| erkannt an „Zeitkonstante Attack“ (0 = erkannt) | 0 | 0  | `Kompressor mit Attack 10,05 statt 10 ms` | 2 | 2 |
| erkannt an „alle Mischprodukte“ (0 = erkannt) | 0 | 0  | `Zweiton: Tanh statt Kubik` | 1 | 1 |
| erkannt an „gemessene Latenz“ (0 = erkannt) | 0 | 0  | `Verzögerung 65 statt 64 Samples` | 1 | 1 |
| erkannt an „größte Abweichung der Phase von der reinen Verzögerung“ (0 = erkannt) | 0 | 0  | `Weiche (Linkwitz-Riley 4.) bei 1005 statt 1000 Hz` | 1 | 1 |
| erkannt an „größte Abweichung des Betrags von 0 dB“ (0 = erkannt) | 0 | 0  | `Weiche: Butterworth 2. statt Linkwitz-Riley 4. Ordnung` | 1 | 1 |
| erkannt an „stärkste Alias-Linie“ (0 = erkannt) | 0 | 0  | `Aliasing-Profil: Clip bei 0,502 statt 0,5` | 1 | 1 |

## 10. Zeitverhalten dynamischer Bänder (Auslöser im Hauptsignal und an der Sidechain)

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Verfahren Demodulation | 0 | 0  | `band_haupt_44100` | 12 | 12 |
| Verstärkung des Messtons am Ende gegen Kennlinie | 0,001 dB | 1,12e-7 dB | `band_sidechain_plugin_96000` | 24 | 24 |
| Zeit bis 63 % (Attack) | je Fall | 2,9878 ms | `band_selbst_50hz_48000` | 12 | 12 |
| Zeit bis 63 % (Release) | je Fall | 4,4141 ms | `band_selbst_50hz_48000` | 12 | 12 |
| Zeitkonstante Attack (Exponential-Anpassung) | 0,5 % | 0,0861 % | `band_selbst_50hz_96000` | 12 | 12 |
| Zeitkonstante Release (Exponential-Anpassung) | 0,5 % | 0,007 % | `band_selbst_50hz_96000` | 12 | 12 |

## 11. Kanäle (links, rechts, Mitte, Seite)

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Ausgang links: Abklingen im Messfenster | -140 dB | -400 dB | `kanal_links_glocke_48000` | 2 | 2 |
| Ausgang links: Betrag gegen Soll | 0,001 dB | 3,22e-7 dB | `kanal_links_glocke_48000` | 2 | 2 |
| Ausgang links: Phase gegen Soll | 0,01 ° | 8,00e-7 ° | `kanal_links_glocke_48000` | 2 | 2 |
| Ausgang links: Sprung 1: Verstärkung des Messtons am Ende gegen Kennlinie | 0,001 dB | 4,22e-8 dB | `kanal_band_ausloeser_links_48000` | 1 | 1 |
| Ausgang links: Sprung 1: Zeit bis 63 % (Attack) | 0,8917 ms | 0,1522 ms | `kanal_band_ausloeser_links_48000` | 1 | 1 |
| Ausgang links: Sprung 1: Zeitkonstante Attack (Exponential-Anpassung) | 0,5 % | 0,0131 % | `kanal_band_ausloeser_links_48000` | 1 | 1 |
| Ausgang links: Sprung 2: Verstärkung des Messtons am Ende gegen Kennlinie | 0,001 dB | 1,73e-8 dB | `kanal_band_ausloeser_links_48000` | 1 | 1 |
| Ausgang links: Sprung 2: Zeit bis 63 % (Release) | 1,7917 ms | 0,2203 ms | `kanal_band_ausloeser_links_48000` | 1 | 1 |
| Ausgang links: Sprung 2: Zeitkonstante Release (Exponential-Anpassung) | 0,5 % | 3,20e-4 % | `kanal_band_ausloeser_links_48000` | 1 | 1 |
| Ausgang links: Verfahren Demodulation | 0 | 0  | `kanal_band_ausloeser_links_48000` | 1 | 1 |
| Ausgang links: absoluter Fehler |H − H_soll| | 1,00e-6 | 4,21e-8  | `kanal_links_glocke_48000` | 2 | 2 |
| Ausgang links: still (Samples ungleich 0) | 0 Samples | 0 Samples | `kanal_rechts_glocke_48000` | 3 | 3 |
| Ausgang mitte: Abklingen im Messfenster | -140 dB | -400 dB | `kanal_mitte_ms_glocke_48000` | 1 | 1 |
| Ausgang mitte: Betrag gegen Soll | 0,001 dB | 3,22e-7 dB | `kanal_mitte_ms_glocke_48000` | 1 | 1 |
| Ausgang mitte: Phase gegen Soll | 0,01 ° | 8,00e-7 ° | `kanal_mitte_ms_glocke_48000` | 1 | 1 |
| Ausgang mitte: absoluter Fehler |H − H_soll| | 1,00e-6 | 4,21e-8  | `kanal_mitte_ms_glocke_48000` | 1 | 1 |
| Ausgang mitte: still (Samples ungleich 0) | 0 Samples | 0 Samples | `kanal_seite_ms_glocke_48000` | 1 | 1 |
| Ausgang rechts: Abklingen im Messfenster | -140 dB | -400 dB | `kanal_rechts_glocke_48000` | 2 | 2 |
| Ausgang rechts: Aufholverstärkung aus der Anpassung | 0,001 dB | 2,96e-8 dB | `kanal_rechts_kennlinie_48000` | 1 | 1 |
| Ausgang rechts: Betrag gegen Soll | 0,001 dB | 3,22e-7 dB | `kanal_rechts_glocke_48000` | 2 | 2 |
| Ausgang rechts: Kanal ohne Auslöser: Verstärkung bleibt 0 dB | 1,00e-6 dB | 1,73e-8 dB | `kanal_band_ausloeser_links_48000` | 1 | 1 |
| Ausgang rechts: Kanal ohne Auslöser: keine Zeiten | 0 | 0  | `kanal_band_ausloeser_links_48000` | 1 | 1 |
| Ausgang rechts: Kniebreite aus der Anpassung | 0,05 dB | 3,18e-7 dB | `kanal_rechts_kennlinie_48000` | 1 | 1 |
| Ausgang rechts: Phase gegen Soll | 0,01 ° | 8,00e-7 ° | `kanal_rechts_glocke_48000` | 2 | 2 |
| Ausgang rechts: Punkte der Kennlinie gegen Soll | 0,001 dB | 2,02e-7 dB | `kanal_rechts_kennlinie_48000` | 1 | 1 |
| Ausgang rechts: Ratio aus der Anpassung | 0,1 % | 2,27e-7 % | `kanal_rechts_kennlinie_48000` | 1 | 1 |
| Ausgang rechts: Schwelle aus der Anpassung | 0,01 dB | 1,89e-7 dB | `kanal_rechts_kennlinie_48000` | 1 | 1 |
| Ausgang rechts: Sprung 1: Verstärkung am Ende gegen Kennlinie | 0,001 dB | 2,14e-7 dB | `kanal_rechts_sprung_48000` | 1 | 1 |
| Ausgang rechts: Sprung 1: Zeit bis 63 % (Attack) | 0,3917 ms | 0,0481 ms | `kanal_rechts_sprung_48000` | 1 | 1 |
| Ausgang rechts: Sprung 1: Zeitkonstante Attack (Exponential-Anpassung) | 0,1 % | 3,18e-6 % | `kanal_rechts_sprung_48000` | 1 | 1 |
| Ausgang rechts: Sprung 2: Verstärkung am Ende gegen Kennlinie | 0,001 dB | 0 dB | `kanal_rechts_sprung_48000` | 1 | 1 |
| Ausgang rechts: Sprung 2: Zeit bis 63 % (Release) | 1,2917 ms | 0,1812 ms | `kanal_rechts_sprung_48000` | 1 | 1 |
| Ausgang rechts: Sprung 2: Zeitkonstante Release (Exponential-Anpassung) | 0,1 % | 8,92e-8 % | `kanal_rechts_sprung_48000` | 1 | 1 |
| Ausgang rechts: Verfahren Demodulation | 0 | 0  | `kanal_band_ausloeser_links_48000` | 1 | 1 |
| Ausgang rechts: Verfahren punktweise | 0 | 0  | `kanal_rechts_sprung_48000` | 1 | 1 |
| Ausgang rechts: absoluter Fehler |H − H_soll| | 1,00e-6 | 4,21e-8  | `kanal_rechts_glocke_48000` | 2 | 2 |
| Ausgang rechts: eingeschwungen (Drift im Messfenster) | 0,001 dB | 5,30e-8 dB | `kanal_rechts_kennlinie_48000` | 1 | 1 |
| Ausgang rechts: still (Samples ungleich 0) | 0 Samples | 0 Samples | `kanal_links_glocke_48000` | 1 | 1 |
| Ausgang seite: Abklingen im Messfenster | -140 dB | -400 dB | `kanal_seite_ms_glocke_48000` | 1 | 1 |
| Ausgang seite: Betrag gegen Soll | 0,001 dB | 3,22e-7 dB | `kanal_seite_ms_glocke_48000` | 1 | 1 |
| Ausgang seite: Phase gegen Soll | 0,01 ° | 8,00e-7 ° | `kanal_seite_ms_glocke_48000` | 1 | 1 |
| Ausgang seite: absoluter Fehler |H − H_soll| | 1,00e-6 | 4,21e-8  | `kanal_seite_ms_glocke_48000` | 1 | 1 |
| Ausgang seite: still (Samples ungleich 0) | 0 Samples | 0 Samples | `kanal_mitte_ms_glocke_48000` | 1 | 1 |

## 12. True Peak

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Clip: Sample-Spitze gleich der Clip-Grenze | 1,00e-6 dB | 0 dB | `spitzen_clip_44100` | 3 | 3 |
| Clip: genauer True Peak liegt über der Clip-Grenze | 0 | 0  | `spitzen_clip_44100` | 3 | 3 |
| Durchleitung: Ausgang gleich Eingang | 0 dB | 0 dB | `spitzen_ebu15_fs4_0grad_44100` | 25 | 25 |
| Sample-Spitze gegen Soll (größter Abtastwert des Sinus) | 1,00e-6 dB | 2,66e-7 dB | `spitzen_ebu18_fs8_67p5grad_44100` | 21 | 21 |
| Stellen über dem Deckel genau dann, wenn der True Peak (BS.1770) darüber liegt | 0 | 0  | `spitzen_ebu15_fs4_0grad_44100` | 28 | 28 |
| True Peak nach BS.1770 in der Toleranz aus EBU Tech 3341 (+0,2 / −0,4 dB) | 0 dB | 0 dB | `spitzen_ebu15_fs4_0grad_44100` | 15 | 15 |
| genauer True Peak gegen Soll (Amplitude des Sinus) | 0,001 dB | 3,19e-5 dB | `spitzen_ebu17_fs6_60grad_44100` | 21 | 21 |
| genauer True Peak gegen Soll (Summe der Interpolation in der Mitte) | 0,001 dB | 1,78e-15 dB | `spitzen_wechsel_44100` | 3 | 3 |
| genauer True Peak nicht unter der Sample-Spitze | 1,00e-9 dB | 0 dB | `spitzen_ebu15_fs4_0grad_44100` | 28 | 28 |

## 13. Lautheit (EBU Tech 3341 und 3342)

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Abstand zum Ziel −14 LUFS (Soll −9 LU) | 0,1 LU | 0,0067 LU | `lautheit_ziel_verfehlt_48000` | 1 | 1 |
| Ausgang gleich Eingang (integriert und jedes Fenster, nach Abzug der Latenz) | 1,00e-9 LU | 0 LU | `lautheit_ebu3341_1_44100` | 19 | 19 |
| Ausgang: Kurzzeit-Lautheit gegen EBU Tech 3341 | 0,1 LU | 0,0106 LU | `lautheit_ebu3341_1_96000` | 4 | 4 |
| Ausgang: Kurzzeit-Lautheit gegen EBU Tech 3341 (jedes Fenster) | 0,1 LU | 0,0137 LU | `lautheit_ebu3341_9_48000` | 1 | 1 |
| Ausgang: Lautheitsbereich gegen EBU Tech 3342 | 1 LU | 7,27e-8 LU | `lautheit_ebu3342_1_48000` | 6 | 6 |
| Ausgang: Momentan-Lautheit gegen EBU Tech 3341 | 0,1 LU | 0,0106 LU | `lautheit_ebu3341_1_96000` | 4 | 4 |
| Ausgang: Momentan-Lautheit gegen EBU Tech 3341 (jedes Fenster ab 1 s) | 0,1 LU | 0,0396 LU | `lautheit_ebu3341_12_48000` | 1 | 1 |
| Ausgang: integrierte Lautheit gegen EBU Tech 3341 | 0,1 LU | 0,0213 LU | `lautheit_ebu3341_5_48000` | 7 | 7 |
| Eingang: Kurzzeit-Lautheit gegen EBU Tech 3341 | 0,1 LU | 0,0106 LU | `lautheit_ebu3341_1_96000` | 4 | 4 |
| Eingang: Kurzzeit-Lautheit gegen EBU Tech 3341 (jedes Fenster) | 0,1 LU | 0,0137 LU | `lautheit_ebu3341_9_48000` | 1 | 1 |
| Eingang: Lautheitsbereich gegen EBU Tech 3342 | 1 LU | 7,27e-8 LU | `lautheit_ebu3342_1_48000` | 6 | 6 |
| Eingang: Momentan-Lautheit gegen EBU Tech 3341 | 0,1 LU | 0,0106 LU | `lautheit_ebu3341_1_96000` | 4 | 4 |
| Eingang: Momentan-Lautheit gegen EBU Tech 3341 (jedes Fenster ab 1 s) | 0,1 LU | 0,0396 LU | `lautheit_ebu3341_12_48000` | 1 | 1 |
| Eingang: integrierte Lautheit gegen EBU Tech 3341 | 0,1 LU | 0,0213 LU | `lautheit_ebu3341_5_48000` | 7 | 7 |
| Programmsignal: Lautheit wechselt (Lautheitsbereich über 3 LU) | 0 | 0  | `lautheit_programm_48000` | 1 | 1 |
| Urteil zum Lautheitsziel passt zu den Zahlen | 0 | 0  | `lautheit_ziel_getroffen_48000` | 3 | 3 |
| Ziel −14 LUFS: nicht eingehalten | 0 | 0  | `lautheit_ziel_verfehlt_48000` | 1 | 1 |
| Ziel −23 LUFS: eingehalten | 0 | 0  | `lautheit_ziel_getroffen_48000` | 1 | 1 |
| integrierte Lautheit eines Sinus gegen die Formel | 0,01 LU | 1,54e-6 LU | `lautheit_ebu3341_1_44100` | 7 | 7 |

## 14. Vor- und Nachschwingen

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Band: Energie vor der Spitze außerhalb des Bandfilters | -60 dB | -66,8751 dB | `vorecho_verzoegerung_1000_96000` | 27 | 27 |
| Band: Energie vor und nach der Spitze gleich | 1,00e-6 dB | 3,41e-13 dB | `vorecho_linfir_200hz_96000` | 24 | 24 |
| Band: Spitze der Hüllkurve auf der Hauptspitze | 0 Samples | 0 Samples | `vorecho_linfir_200hz_44100` | 51 | 51 |
| Band: Vor- und Nachschwingen gleich lang | 1 Samples | 0 Samples | `vorecho_linfir_200hz_44100` | 24 | 24 |
| Band: Vorschwingen gleich dem des Bandfilters allein | 1 Samples | 0 Samples | `vorecho_verzoegerung_1000_44100` | 27 | 27 |
| Energie nach der Spitze gegen Soll (gleich der davor) | 1,00e-4 dB | 3,03e-9 dB | `vorecho_linfir_200hz_48000` | 6 | 6 |
| Energie vor der Spitze gegen Soll ((E − h_mitte²)/2) | 1,00e-4 dB | 3,03e-9 dB | `vorecho_linfir_200hz_48000` | 6 | 6 |
| Energie vor der gemeldeten Latenz gegen Soll | 1,00e-4 dB | 3,03e-9 dB | `vorecho_linfir_200hz_48000` | 6 | 6 |
| Lage der Hauptspitze = Verzögerung | 0 Samples | 0 Samples | `vorecho_verzoegerung_1000_44100` | 3 | 3 |
| Lage der Hauptspitze = halbe Länge des Filters | 0 Samples | 0 Samples | `vorecho_linfir_200hz_44100` | 6 | 6 |
| Latenz 0: keine Energie vor der gemeldeten Latenz | 0 dB | 0 dB | `vorecho_glocke_100hz_44100` | 6 | 6 |
| Verzögerung: kein Vor- und Nachschwingen | 0 s | 0 s | `vorecho_verzoegerung_1000_44100` | 3 | 3 |
| Verzögerung: keine Energie vor und nach der Spitze | 0 dB | 0 dB | `vorecho_verzoegerung_1000_44100` | 3 | 3 |
| Vor- und Nachschwingen gleich lang (Symmetrie) | 1 Samples | 0 Samples | `vorecho_linfir_200hz_44100` | 6 | 6 |
| Vorschwingen bis −60 / −80 / −100 dB gegen Soll aus den Koeffizienten | 1 Samples | 0 Samples | `vorecho_linfir_200hz_44100` | 6 | 6 |
| gemeldete Latenz | 0 Samples | 0 Samples | `vorecho_linfir_200hz_44100` | 6 | 6 |
| minimalphasig: Hauptspitze im ersten Sample | 0 Samples | 0 Samples | `vorecho_glocke_100hz_44100` | 3 | 3 |
| minimalphasig: kein Vorschwingen | 0 s | 0 s | `vorecho_glocke_100hz_44100` | 3 | 3 |
| minimalphasig: keine Energie vor der Spitze (digital null) | 0 dB | 0 dB | `vorecho_glocke_100hz_44100` | 3 | 3 |

## 15. Summe der Frequenzweichen

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Abklingen im Messfenster | -140 dB | -400 dB | `weiche_lr4_gesamt_44100` | 14 | 14 |
| Betrag gegen Soll | 0,001 dB | 2,84e-6 dB | `weiche_lr2_kerbe_gesamt_48000` | 14 | 14 |
| Frequenz der größten Abweichung des Betrags | 0 Hz | 0 Hz | `weiche_lr2_kerbe_gesamt_48000` | 6 | 6 |
| Kerbe: Betrag fällt um mindestens 100 dB | 0 | 0  | `weiche_lr2_kerbe_gesamt_48000` | 4 | 4 |
| Phase gegen Soll | 0,01 ° | 8,44e-5 ° | `weiche_lr2_kerbe_gesamt_48000` | 14 | 14 |
| Summe der Teile gegen das ganze Gerät: Betrag (wo beide ≥ −60 dB) | 1,00e-4 dB | 3,29e-6 dB | `weiche_bw2_kerbe_summe_48000` | 7 | 7 |
| Summe der Teile gegen das ganze Gerät: Phase | 0,001 ° | 2,20e-5 ° | `weiche_bw2_kerbe_summe_48000` | 7 | 7 |
| absoluter Fehler |H − H_soll| | 1,00e-6 | 6,66e-8  | `weiche_lr2_gedreht_summe_48000` | 14 | 14 |
| größte Abweichung der Phase von der reinen Verzögerung gegen Soll | 0,01 ° | 8,44e-5 ° | `weiche_lr2_kerbe_gesamt_48000` | 14 | 14 |
| größte Abweichung des Betrags von 0 dB gegen Soll | 0,001 dB | 5,65e-7 dB | `weiche_lr4_summe_48000` | 10 | 10 |

## 16. Aliasing-Profil und Zweiton

| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |
|---|---:|---:|---|---:|---:|
| Alias-Summe gegen Soll (jeder Ton) | 0,01 dB | 7,15e-6 dB | `aliasprofil_clip_96000` | 6 | 6 |
| Grundton gegen Soll | 0,001 dB | 1,39e-9 dB | `aliasprofil_kubik_44100` | 6 | 6 |
| Rest (weder Ton noch Produkt) | -140 dBc | -147,0192 dBc | `zweiton_kubik_18k_19k_44100` | 6 | 6 |
| Summe der Faltprodukte gegen Soll | 0,01 dB | 3,63e-8 dB | `zweiton_kubik_18k_19k_44100` | 3 | 3 |
| Summe der Produkte unter fs/2 gegen Soll | 0,01 dB | 2,73e-8 dB | `zweiton_kubik_18k_19k_48000` | 3 | 3 |
| THD gegen Soll (jeder Ton) | 0,001 dB | 2,43e-7 dB | `aliasprofil_kubik_44100` | 6 | 6 |
| alle Mischprodukte, absoluter Fehler | 1,00e-8 | 3,72e-10  | `zweiton_kubik_18k_19k_44100` | 6 | 6 |
| beide Töne gegen Soll | 0,001 dB | 2,81e-9 dB | `zweiton_durch_18k_19k_96000` | 6 | 6 |
| keine Faltprodukte erwartet: Summe | -140 dBc | -175,952 dBc | `zweiton_durch_18k_19k_44100` | 3 | 3 |
| keine Produkte unter fs/2 erwartet: Summe | -140 dBc | -181,5529 dBc | `zweiton_durch_18k_19k_96000` | 3 | 3 |
| stärkste Alias-Linie gegen Soll (jeder Ton) | 0,001 dB | 2,82e-6 dB | `aliasprofil_clip_96000` | 6 | 6 |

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

**Erweiterung, 02.12.2026 (Auftrag 0291).** Sieben Messarten sind dazugekommen: Zeitverhalten
dynamischer Bänder (auch mit Auslöser an der Sidechain), Kanäle, True Peak, Lautheit, Vor- und
Nachschwingen, Summe der Frequenzweichen, Aliasing-Profil mit Zweiton (Abschnitte 10 bis 16
oben). Die Fälle der Abschnitte 1 bis 5 sind unverändert: Alle 3932 Dateien, die der Lauf vom
01.12. dafür schrieb (Rohaufnahmen, JSON, Bilder, Berichte, Ergebnisse der Python-Rechnung),
sind nach dem Umbau Byte für Byte dieselben.

Der erste Probelauf der neuen Fälle (kleine Auswahl, ohne Python) bestand 589 von 598
Prüfungen. Die neun Ausreißer hatten vier Ursachen im Verfahren, keine in den Grenzen; was
geändert wurde, steht in `messplatz-verfahren.md` unter „Präzisierungen aus dem Bau der
Messarten 8 bis 14“ und in `messplatz-toleranzen.md` unter „Änderungen“.

Was es nicht gibt: ein Prüfgerät „dieselbe Kennlinie, ideal bandbegrenzt“ (ohne Aliasing). Dafür
bräuchte das Prüfgerät eine eigene Überabtastung, deren Filter selbst Grenzen hat; die
Aliasing-Messung ist stattdessen an Kubik und Clip gegen die Formel und an der Durchleitung
(keine Produkte) geprüft. Schmalbandiges Rauschen als Auslöser der Band-Messung gibt es ebenfalls
nicht, nur Töne. Von den Fällen aus EBU Tech 3341 fehlen 6 (5.0), 7 und 8 (Aufnahmen der EBU),
10, 11, 13, 14 und 20 bis 23.

## Beispiele

Bilder aus dem Lauf. Die ersten sechs zeigen Messung und Sollwert übereinander.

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

Aus den Messarten von Auftrag 0291. Bandkompressor, Auslöser an der Sidechain: Verstärkung des
Messtons über der Zeit.

![Band, Verlauf](messungen/messplatz/pruefreihe/band_verlauf.svg)

Linearphasiger Tiefpass 200 Hz: Hüllkurve je Oktavband, Zeit 0 ist die Hauptspitze. Das
Vorschwingen liegt links davon.

![Vor-Echo je Band](messungen/messplatz/pruefreihe/vorecho_baender.svg)

Programmsignal: Momentan-Lautheit (Testsignal und Antwort der Durchleitung liegen übereinander).

![Lautheit](messungen/messplatz/pruefreihe/lautheit_momentan.svg)

Harter Clip bei ±0,5: True Peak je 20 ms; der Ausgang liegt über der Clip-Grenze von −6,02 dBFS.

![True Peak](messungen/messplatz/pruefreihe/spitzen_clip.svg)

## Nachstellen

```
tools/messplatz-gegenprobe/einrichten.sh
OSYNTH_THIRD_PARTY=$PWD/third_party cargo build --release \
    -p osynth-messplatz -p osynth-messplatz-pruefplugin -p osynth-plugin-worker
target/release/osynth-messplatz pruefreihe --aus target/messplatz/pruefreihe \
    --stand "<Datum>" --bericht docs/messplatz-pruefung.md \
    --anmerkung docs/messungen/messplatz/pruefreihe-anmerkung.md
```

Der Lauf dauert etwa drei Minuten (zwei Läufe mit Vergleich) und legt je Lauf rund 3 GB Rohaufnahmen unter
`target/` ab (nicht im Repo). Jeder Fall hat dort seinen Ordner mit Bericht, Bildern,
`daten.json` und `gegenprobe.json`.

## Nicht bestanden

Nichts.
