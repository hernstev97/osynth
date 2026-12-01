# Kanal-EQ: Tabellen des Messberichts

Erzeugt von `tools/geraete_kurven.py` aus den JSON-Dateien in diesem Ordner. Nicht von Hand ändern.

## Größte Abweichung vom Soll bis 20 kHz je Filterart und Abtastrate

Über alle gemessenen Bänder der Art (Bandfrequenzen 30 Hz, 1, 10, 16, 20 kHz; Gains, Güten und Flanken laut `abweichungen.csv`), wo das Soll über −80 dB liegt (Kerbe: über −30 dB).

| Art | 44,1 kHz | 48 kHz | 96 kHz |
|---|---:|---:|---:|
| Glocke | 0,005 dB | 0,004 dB | 0,001 dB |
| Tiefen-Shelf | 0,006 dB | 0,003 dB | 0,000 dB |
| Höhen-Shelf | 0,034 dB | 0,010 dB | 0,002 dB |
| Hochpass | 0,228 dB | 0,102 dB | 0,004 dB |
| Tiefpass | 0,049 dB | 0,013 dB | 0,003 dB |
| Kerbe | 0,038 dB | 0,001 dB | 0,000 dB |
| Bandpass | 0,014 dB | 0,010 dB | 0,001 dB |
| Kippe | 0,010 dB | 0,010 dB | 0,001 dB |

## Die 20 größten Abweichungen bis 20 kHz

| Band | Abtastrate | Abweichung | bei | nur ein Biquad (gerechnet) | Abschnitte |
|---|---:|---:|---:|---:|---:|
| Hochpass 20 kHz, Q 0,71, 96 dB/Okt | 44,1 kHz | 0,228 dB | 18,79 kHz | 0,803 dB | 16 |
| Hochpass 20 kHz, Q 0,71, 72 dB/Okt | 44,1 kHz | 0,200 dB | 18,79 kHz | 1,162 dB | 12 |
| Hochpass 20 kHz, Q 0,71, 48 dB/Okt | 44,1 kHz | 0,148 dB | 18,463 kHz | 1,065 dB | 8 |
| Hochpass 20 kHz, Q 2, 12 dB/Okt | 44,1 kHz | 0,125 dB | 18,463 kHz | 1,647 dB | 2 |
| Hochpass 16 kHz, Q 0,71, 96 dB/Okt | 44,1 kHz | 0,104 dB | 18,463 kHz | 0,097 dB | 16 |
| Hochpass 20 kHz, Q 0,71, 36 dB/Okt | 44,1 kHz | 0,104 dB | 18,463 kHz | 0,841 dB | 6 |
| Hochpass 20 kHz, Q 0,71, 96 dB/Okt | 48,0 kHz | 0,102 dB | 15,363 kHz | 0,515 dB | 16 |
| Hochpass 20 kHz, Q 2, 12 dB/Okt | 48,0 kHz | 0,093 dB | 516 Hz | 1,469 dB | 2 |
| Hochpass 20 kHz, Q 0,71, 72 dB/Okt | 48,0 kHz | 0,087 dB | 15,092 kHz | 0,872 dB | 12 |
| Hochpass 16 kHz, Q 0,71, 72 dB/Okt | 44,1 kHz | 0,070 dB | 18,463 kHz | 0,468 dB | 12 |
| Hochpass 20 kHz, Q 0,71, 36 dB/Okt | 48,0 kHz | 0,068 dB | 4,352 kHz | 0,459 dB | 6 |
| Hochpass 20 kHz, Q 0,71, 48 dB/Okt | 48,0 kHz | 0,067 dB | 14,826 kHz | 0,666 dB | 8 |
| Hochpass 20 kHz, Q 0,71, 24 dB/Okt | 44,1 kHz | 0,061 dB | 18,463 kHz | 0,805 dB | 4 |
| Hochpass 16 kHz, Q 0,71, 48 dB/Okt | 44,1 kHz | 0,054 dB | 18,463 kHz | 0,326 dB | 8 |
| Hochpass 16 kHz, Q 2, 12 dB/Okt | 44,1 kHz | 0,054 dB | 479 Hz | 1,251 dB | 2 |
| Hochpass 16 kHz, Q 0,71, 96 dB/Okt | 48,0 kHz | 0,054 dB | 19,7 kHz | 0,067 dB | 16 |
| Tiefpass 1 kHz, Q 0,71, 18 dB/Okt | 44,1 kHz | 0,049 dB | 19,806 kHz | 0,870 dB | 4 |
| Hochpass 16 kHz, Q 0,71, 36 dB/Okt | 44,1 kHz | 0,045 dB | 18,463 kHz | 0,256 dB | 6 |
| Hochpass 16 kHz, Q 2, 12 dB/Okt | 48,0 kHz | 0,045 dB | 448 Hz | 0,805 dB | 2 |
| Kerbe 20 kHz, Q 4 | 44,1 kHz | 0,038 dB | 19,123 kHz | 1,351 dB | 2 |

## Glocke und Shelf: größte Abweichung bis 20 kHz je Bandfrequenz

| Abtastrate | Art | 30 Hz | 1 kHz | 10 kHz | 16 kHz | 20 kHz | nur ein Biquad, größter Wert |
|---|---|---:|---:|---:|---:|---:|---:|
| 44,1 kHz | Glocke | 0,0000 | 0,0007 | 0,0026 | 0,0030 | 0,0049 | 0,304 |
| 44,1 kHz | Tiefen-Shelf | 0,0000 | 0,0018 | 0,0021 | 0,0056 | 0,0061 | 0,175 |
| 44,1 kHz | Höhen-Shelf | 0,0000 | 0,0019 | 0,0103 | 0,0099 | 0,0344 | 0,742 |
| 48,0 kHz | Glocke | 0,0000 | 0,0004 | 0,0030 | 0,0031 | 0,0036 | 0,245 |
| 48,0 kHz | Tiefen-Shelf | 0,0000 | 0,0006 | 0,0024 | 0,0026 | 0,0027 | 0,105 |
| 48,0 kHz | Höhen-Shelf | 0,0000 | 0,0005 | 0,0077 | 0,0103 | 0,0101 | 0,415 |
| 96,0 kHz | Glocke | 0,0000 | 0,0008 | 0,0002 | 0,0002 | 0,0003 | 0,028 |
| 96,0 kHz | Tiefen-Shelf | 0,0000 | 0,0001 | 0,0003 | 0,0002 | 0,0001 | 0,019 |
| 96,0 kHz | Höhen-Shelf | 0,0000 | 0,0003 | 0,0016 | 0,0022 | 0,0013 | 0,083 |

Alle Werte in dB.

## Abweichung bis kurz vor Nyquist (0,499 · Abtastrate)

| Art | 44,1 kHz | 48 kHz | 96 kHz |
|---|---:|---:|---:|
| Glocke | 1,52 dB | 0,69 dB | 1,62 dB |
| Tiefen-Shelf | 0,45 dB | 0,32 dB | 0,70 dB |
| Höhen-Shelf | 0,39 dB | 0,29 dB | 1,44 dB |
| Hochpass | 0,90 dB | 0,57 dB | 1,38 dB |
| Tiefpass | 3,47 dB | 3,55 dB | 2,56 dB |
| Kerbe | 1,76 dB | 0,47 dB | 0,05 dB |
| Bandpass | 0,51 dB | 0,49 dB | 2,61 dB |
| Kippe | 0,17 dB | 0,17 dB | 1,44 dB |

## Phase: größte Abweichung vom analogen Vorbild

| Band | Abtastrate | bis 5 kHz | bis 10 kHz | bis 20 kHz |
|---|---:|---:|---:|---:|
| Glocke 1 kHz, +6 dB, Q 1 | 44,1 kHz | 0,33° | 0,69° | 1,53° |
| Glocke 10 kHz, +6 dB, Q 1 | 44,1 kHz | 2,33° | 4,92° | 12,43° |
| Höhen-Shelf 10 kHz, +6 dB, Q 0,71, 12 dB/Okt | 44,1 kHz | 2,42° | 5,04° | 11,81° |
| Hochpass 80 Hz, Q 0,71, 24 dB/Okt | 44,1 kHz | 0,10° | 0,21° | 0,46° |
| Glocke 1 kHz, +6 dB, Q 1 | 48,0 kHz | 0,28° | 0,58° | 1,28° |
| Glocke 10 kHz, +6 dB, Q 1 | 48,0 kHz | 2,05° | 4,33° | 10,36° |
| Höhen-Shelf 10 kHz, +6 dB, Q 0,71, 12 dB/Okt | 48,0 kHz | 2,03° | 4,25° | 9,67° |
| Hochpass 80 Hz, Q 0,71, 24 dB/Okt | 48,0 kHz | 0,08° | 0,17° | 0,38° |
| Glocke 1 kHz, +6 dB, Q 1 | 96,0 kHz | 0,07° | 0,14° | 0,29° |
| Glocke 10 kHz, +6 dB, Q 1 | 96,0 kHz | 0,65° | 1,29° | 2,70° |
| Höhen-Shelf 10 kHz, +6 dB, Q 0,71, 12 dB/Okt | 96,0 kHz | 0,51° | 1,00° | 2,08° |
| Hochpass 80 Hz, Q 0,71, 24 dB/Okt | 96,0 kHz | 0,02° | 0,04° | 0,09° |

## Durchlass

| Fall | bitgleich | größte Abweichung |
|---|---|---|
| ohne Bänder, Ausgang 0 dB | ja | keine |
| sechs Bänder mit 0 dB Gain (Glocke, Shelf, Kippe; Stereo, Mitte, Links) | ja | keine |
| Bänder angelegt, aber ausgeschaltet | ja | keine |
| Gain-Skalierung 0 % | ja | keine |
| Glocke +9 dB nur auf der Mitte, Signal nur in der Seite | ja | keine |
| Glocke +9 dB nur links: rechter Kanal | ja | keine |

Gemeldete Latenz: 0 Samples (laut Modell 0).

## THD+N

| Einstellung | Abtastrate | Ton | Pegel | THD+N | THD+N des Eingangs (Messgrenze) |
|---|---:|---:|---:|---:|---:|
| typisch (8 Bänder) | 44,1 kHz | 1 kHz | −1 dBFS | −148,5 dB | −153,0 dB |
| typisch (8 Bänder) | 44,1 kHz | 1 kHz | −60 dBFS | −148,0 dB | −151,9 dB |
| typisch (8 Bänder) | 44,1 kHz | 50 Hz | −1 dBFS | −148,7 dB | −153,0 dB |
| typisch (8 Bänder) | 44,1 kHz | 50 Hz | −60 dBFS | −148,2 dB | −151,9 dB |
| typisch (8 Bänder) | 48,0 kHz | 1 kHz | −1 dBFS | −153,2 dB | −156,7 dB |
| typisch (8 Bänder) | 48,0 kHz | 1 kHz | −60 dBFS | −150,0 dB | −151,2 dB |
| typisch (8 Bänder) | 48,0 kHz | 50 Hz | −1 dBFS | −148,5 dB | −152,6 dB |
| typisch (8 Bänder) | 48,0 kHz | 50 Hz | −60 dBFS | −148,8 dB | −152,1 dB |
| typisch (8 Bänder) | 96,0 kHz | 1 kHz | −1 dBFS | −148,9 dB | −152,4 dB |
| typisch (8 Bänder) | 96,0 kHz | 1 kHz | −60 dBFS | −151,3 dB | −150,7 dB |
| typisch (8 Bänder) | 96,0 kHz | 50 Hz | −1 dBFS | −149,8 dB | −152,7 dB |
| typisch (8 Bänder) | 96,0 kHz | 50 Hz | −60 dBFS | −149,2 dB | −151,6 dB |
| Glocke 30 Hz +12 dB Q 10 und Glocke 45 Hz −9 dB Q 10 | 96,0 kHz | 30 Hz | −13 dBFS | −152,4 dB | −152,9 dB |
| Glocke 30 Hz +12 dB Q 10 und Glocke 45 Hz −9 dB Q 10 | 96,0 kHz | 30 Hz | −60 dBFS | −152,8 dB | −151,7 dB |
| Glocke 20 Hz +12 dB Q 30 und Glocke 30 Hz −9 dB Q 30 | 192,0 kHz | 20 Hz | −13 dBFS | −152,8 dB | −153,0 dB |
| Glocke 20 Hz +12 dB Q 30 und Glocke 30 Hz −9 dB Q 30 | 192,0 kHz | 20 Hz | −60 dBFS | −151,8 dB | −151,8 dB |
| Glocke 50 Hz +12 dB Q 40 und Glocke 75 Hz −9 dB Q 40 | 96,0 kHz | 50 Hz | −13 dBFS | −152,7 dB | −153,1 dB |
| Glocke 50 Hz +12 dB Q 40 und Glocke 75 Hz −9 dB Q 40 | 96,0 kHz | 50 Hz | −60 dBFS | −152,2 dB | −151,6 dB |

Stille am Eingang: größter Ausgangswert 0 (genau 0 = kein Eigenrauschen).

## Parameterfahrten

| Fahrt | Block | Energie außerhalb Ton ± 300 Hz | größter Sprung von Sample zu Sample |
|---|---:|---:|---:|
| Gain einer Glocke (1 kHz, Q 2) von −12 auf +12 dB und zurück in 1,4 s | 64 | −105,2 dB | 0,0492 |
| Frequenz einer Glocke (+12 dB, Q 4) von 250 Hz auf 4 kHz in 1,4 s, über den Ton hinweg | 64 | −145,1 dB | 0,0520 |
| Q einer Glocke (1,5 kHz, +12 dB) von 0,3 auf 18 in 1,4 s | 64 | −125,8 dB | 0,0470 |
| Gain eines Höhen-Shelfs (9 kHz) von −12 auf +12 dB in 1,4 s, Ton 12 kHz | 64 | −111,1 dB | 0,3763 |
| Ausgang von −18 auf +6 dB und Skalierung von 0 auf 200 % in 1,4 s | 64 | −149,6 dB | 0,1924 |
| Sprünge: Gain 0/+18/−18/+6 dB, Frequenz 200/800/100/200 Hz, Ausgang 0/−12/0/+6 dB alle 160 ms, Ton 200 Hz | 64 | −64,0 dB | 0,0261 |
| Gain einer Glocke (1 kHz, Q 2) von −12 auf +12 dB und zurück in 1,4 s | 512 | −90,2 dB | 0,0500 |
| Frequenz einer Glocke (+12 dB, Q 4) von 250 Hz auf 4 kHz in 1,4 s, über den Ton hinweg | 512 | −145,1 dB | 0,0520 |
| Q einer Glocke (1,5 kHz, +12 dB) von 0,3 auf 18 in 1,4 s | 512 | −125,8 dB | 0,0470 |
| Gain eines Höhen-Shelfs (9 kHz) von −12 auf +12 dB in 1,4 s, Ton 12 kHz | 512 | −111,0 dB | 0,3763 |
| Ausgang von −18 auf +6 dB und Skalierung von 0 auf 200 % in 1,4 s | 512 | −149,6 dB | 0,1924 |
| Sprünge: Gain 0/+18/−18/+6 dB, Frequenz 200/800/100/200 Hz, Ausgang 0/−12/0/+6 dB alle 160 ms, Ton 200 Hz | 512 | −64,0 dB | 0,0261 |

Messgrenze (derselbe Ton ohne Fahrt): −151,9 dB.

Umbau (Ton 100 Hz; alle 107 ms: Band aus, an, Art Tiefen-Shelf, Flanke 48 dB/Okt, Kanal Mitte, Art Hochpass, zurück zur Glocke): größter Sprung 0,0104 (steilste Stelle des Tons selbst: 0,0104), Energie über 1,5 kHz −75,3 dB.

## Stille und Denormale

typisch (8 Bänder), dazu eine dynamische Glocke und eine Glocke 30 Hz +12 dB Q 10; 2 s Rauschen, dann 40 s Stille.

|  | mit Schutz (FTZ/DAZ) | ohne Schutz |
|---|---:|---:|
| Ausgang genau 0 nach | 13,67 s | 13,67 s |
| Rechenzeit mit Signal | 151,5 ns je Sample | 150,2 ns je Sample |
| Rechenzeit in der Stille, höchster Sekundenwert | 145,4 ns je Sample | 151,1 ns je Sample |
| Rechenzeit in der Stille, letzte Sekunde | 79,9 ns je Sample | 80,7 ns je Sample |

## Dynamische Bänder

| Dynamik | Gain | größte Abweichung der gemessenen Kennlinie von der Formel |
|---:|---:|---:|
| −6 dB | 0 dB | 0,000 dB |
| 9 dB | 0 dB | 0,000 dB |
| −12 dB | 4 dB | 0,000 dB |
| −24 dB | 0 dB | 0,000 dB |

| Attack eingestellt | gemessen (63 %) | Release eingestellt | gemessen (63 %) |
|---:|---:|---:|---:|
| 5 ms | 5,3 ms | 50 ms | 58,0 ms |
| 20 ms | 20,3 ms | 150 ms | 158,0 ms |
| 100 ms | 100,3 ms | 400 ms | 408,0 ms |

| Fall (Glocke 1 kHz, Dynamik −9 dB, Schwelle −30 dBFS) | Gain bei 1 kHz | Anzeige |
|---|---:|---:|
| Quelle Sidechain: eigenes Signal −50 dBFS, Sidechain 1 kHz −6 dBFS (im Band) | −9,00 dB | −9,00 dB |
| Quelle Sidechain: eigenes Signal −50 dBFS, Sidechain 60 Hz −6 dBFS (außerhalb des Bands) | 0,00 dB | 0,00 dB |
| Quelle Sidechain: eigenes Signal −6 dBFS, Sidechain 1 kHz −60 dBFS | 0,00 dB | 0,00 dB |
| Quelle Sidechain, aber keine angeschlossen: eigenes Signal −6 dBFS | −9,00 dB | −9,00 dB |
| Quelle eigenes Signal: eigenes Signal −50 dBFS, Sidechain 1 kHz 0 dBFS | 0,00 dB | 0,00 dB |

| Fall | THD+N bzw. Seitenband |
|---|---:|
| Glocke 1000 Hz, Dynamik −12 dB, Dauerton −24 dBFS (halber Versatz), Attack 20 ms, Release 150 ms | −145,4 dB |
| Glocke 1000 Hz, Dynamik −12 dB, Dauerton −24 dBFS (halber Versatz), Attack 0,1 ms, Release 5 ms | −145,4 dB |
| Glocke 100 Hz, Dynamik −12 dB, Dauerton −24 dBFS (halber Versatz), Attack 20 ms, Release 150 ms | −146,2 dB |
| Glocke 5000 Hz, Dynamik −12 dB, Dauerton −24 dBFS (halber Versatz), Attack 5 ms, Release 50 ms | −146,7 dB |
| zwei Töne 980 und 1020 Hz je −30 dBFS (Schwebung 40 Hz) in einer Glocke 1 kHz, Dynamik −12 dB, Attack 20 ms, Release 150 ms: Seitenband bei 1060 Hz gegenüber dem Ton | −39,2 dB |
| zwei Töne 980 und 1020 Hz je −30 dBFS (Schwebung 40 Hz) in einer Glocke 1 kHz, Dynamik −12 dB, Attack 1 ms, Release 20 ms: Seitenband bei 1060 Hz gegenüber dem Ton | −21,8 dB |

## Rechenzeit

| Fall | Abtastrate | Abschnitte 2. Ordnung | ns je Sample (Stereo) | Anteil eines Kerns |
|---|---:|---:|---:|---:|
| ohne Bänder | 48 kHz | 0 | 3,3 | 0,02 % |
| 24 Bänder angelegt, alle ausgeschaltet | 48 kHz | 0 | 3,3 | 0,02 % |
| 8 Glocken (60 Hz … 12 kHz), ruhend | 48 kHz | 12 | 58,3 | 0,28 % |
| 8 Glocken, Gain und Frequenz aller Bänder fahren in jedem Block | 48 kHz | 12 | 426,1 | 2,04 % |
| typisch (Hochpass, Shelves, 4 Glocken, Tiefpass) | 48 kHz | 13 | 61,5 | 0,29 % |
| 24 Bänder mit 96 dB/Okt (Hoch-, Tiefpass, Shelves) | 48 kHz | 251 | 914,7 | 4,39 % |
| 24 dynamische Glocken auf Rauschen | 48 kHz | 33 | 446,6 | 2,14 % |
| ohne Bänder | 96 kHz | 0 | 3,3 | 0,03 % |
| 24 Bänder angelegt, alle ausgeschaltet | 96 kHz | 0 | 3,3 | 0,03 % |
| 8 Glocken (60 Hz … 12 kHz), ruhend | 96 kHz | 11 | 53,4 | 0,51 % |
| 8 Glocken, Gain und Frequenz aller Bänder fahren in jedem Block | 96 kHz | 11 | 320,8 | 3,08 % |
| typisch (Hochpass, Shelves, 4 Glocken, Tiefpass) | 96 kHz | 11 | 53,7 | 0,52 % |
| 24 Bänder mit 96 dB/Okt (Hoch-, Tiefpass, Shelves) | 96 kHz | 215 | 782,7 | 7,51 % |
| 24 dynamische Glocken auf Rauschen | 96 kHz | 28 | 425,9 | 4,09 % |

| Entwurf (Neuberechnung der Koeffizienten) | Zeit |
|---|---:|
| Glocke 200 Hz (ein Abschnitt) | 281 ns |
| Glocke 8 kHz (mit Korrektur) | 897 ns |
| Höhen-Shelf 8 kHz 96 dB/Okt (16 Abschnitte) | 6521 ns |
