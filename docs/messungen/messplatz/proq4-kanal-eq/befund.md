# Pro-Q 4 gegen Kanal-EQ: Befund

Stand 01.12.2026 (OSY-63, Grundlage für OSY-59). Erste Messung mit dem Messplatz nach bestandener
Prüfreihe (`docs/messplatz-pruefung.md`).

Gemessen: FabFilter Pro-Q 4 (Windows-VST3 über yabridge) und der Kanal-EQ von OSYNTH, je ein
Band mit denselben angezeigten Werten, 55 Fälle, 48 kHz (vier Fälle bei 44,1 und 96 kHz).
Frequenzgang aus der Impulsantwort, 48 Punkte je Oktave. Abweichung heißt immer Kanal-EQ minus
Pro-Q 4 im Hörbereich, wo beide Kurven über −60 dB liegen.

- Alle Fälle mit Bildern: [`uebersicht.md`](uebersicht.md); je Fall `<fall>/vergleich/vergleich.md`.
- Tabelle „welches Q am Kanal-EQ trifft Pro-Q 4“: [`q_abgleich.tsv`](q_abgleich.tsv).
- Nachstellen: `python3 tools/messplatz/reihe_proq4_kanal_eq.py`, dann
  `target/release/osynth-messplatz reihe docs/messungen/messplatz/proq4-kanal-eq/reihe.json`
  (20 Sekunden), dann `python3 tools/messplatz/q_abgleich.py` (5 Minuten).

## 1. Q bedeutet in Pro-Q 4 etwas anderes

Das ist der größte Unterschied, und er ist einfach: **Pro-Q 4 zeigt ein Q, das um √2 größer ist
als das des Kanal-EQ.** Q 1 in Pro-Q 4 ist Q 0,7071 im Kanal-EQ. Das gilt für Glocke, Shelves,
Hoch- und Tiefpass, Kerbe und Bandpass gleich.

Mit gleicher Anzeige weichen die Kurven deshalb überall ab:

| Filter, gleiche Anzeige | größte Abweichung |
|---|---:|
| Glocke +3 / +6 / −12 / ±18 dB (egal welches Q und welche Frequenz) | 0,51 / 0,99 / 1,79 / 2,33 dB |
| Shelf 12 dB/Okt, ±6 / +12 dB | 1,14 / 1,97 dB |
| Shelf 24 dB/Okt, +6 dB | 0,62 dB |
| Hoch- und Tiefpass ab 12 dB/Okt, Kerbe | 3,01 dB an der Eckfrequenz |

Hoch- und Tiefpass zeigen es am deutlichsten: Pro-Q 4 liegt bei Q 1 an der Eckfrequenz bei
−3 dB (Butterworth), der Kanal-EQ bei 0 dB.

Stellt man am Kanal-EQ Q · 0,7071 ein, decken sich die Kurven (Pro-Q 4 im Modus Zero Latency):

| Filter, Kanal-EQ mit Q · 0,7071 | größte Abweichung |
|---|---:|
| Glocke 100 Hz, +6 dB, Q 1 und 4 | 0,0001 dB |
| Glocke 1 kHz, +6 und −12 dB, Q 4 und 10 | 0,0004 … 0,0016 dB |
| Glocke 1 kHz, Q 1: +3 / +6 / −12 / ±18 dB | 0,004 / 0,008 / 0,019 / 0,035 dB |
| Glocke 1 kHz, Q 0,5: +6 / −12 dB | 0,026 / 0,058 dB |
| Tiefen-Shelf 100 Hz, 12 und 24 dB/Okt, ±6 und +12 dB | unter 0,0001 dB |
| Hochpass 100 Hz, 12 / 24 / 48 / 96 dB/Okt | 0,0000 … 0,0002 dB |
| Kerbe 1 kHz, Q 4 | 0,0006 dB |

Die Reste der breiten Glocken liegen bei 6 bis 10 kHz, gehören also schon zu Abschnitt 2.

Filter mit 6 dB/Okt haben kein Q; sie sind ohne Umrechnung gleich (Hochpass und Tiefen-Shelf
0,000 dB).

Für OSY-59 ist das eine Entscheidung, keine Rechenaufgabe: Entweder zeigt der Kanal-EQ künftig
das Q wie Pro-Q 4 (angezeigtes Q = inneres Q · √2), oder er bleibt bei seiner Zählung und
Einstellungen lassen sich nicht eins zu eins übertragen.

## 2. Nahe der halben Abtastrate weicht „Zero Latency“ ab, nicht der Kanal-EQ

Pro-Q 4 hat drei Phasenmodi. Im Betrag sind „Natural Phase“ und „Linear Phase“ praktisch
gleich. „Zero Latency“ (die Voreinstellung) verbiegt die Kurve zu hohen Frequenzen hin. Der
Kanal-EQ liegt auf der Kurve von Natural und Linear Phase:

| Fall (Kanal-EQ mit Q · 0,7071) | gegen Zero Latency | gegen Natural Phase | gegen Linear Phase |
|---|---:|---:|---:|
| Glocke 1 kHz, +6 dB, Q 1 | 0,008 dB | 0,0001 dB | 0,0003 dB |
| Glocke 10 kHz, +6 dB, Q 1 | 0,13 dB | 0,002 dB | 0,002 dB |
| Tiefpass 8 kHz, 24 dB/Okt | 2,0 dB bei 19,9 kHz | 0,007 dB | 0,005 dB |

Weitere Zahlen gegen Zero Latency bei 48 kHz, alle mit Q · 0,7071:

| Filter | größte Abweichung |
|---|---:|
| Glocke 10 kHz, Q 4 | 0,08 dB |
| Glocke 16 kHz, Q 1 / Q 4 | 0,06 / 0,12 dB |
| Höhen-Shelf 8 kHz: 6 dB/Okt; 12 dB/Okt ±6 / +12 dB; 24 dB/Okt | 0,05; 0,04 / 0,10; 0,10 dB |
| Tiefpass 8 kHz: 6 / 12 / 24 / 48 / 96 dB/Okt | 0,21 / 0,99 / 2,00 / 3,10 / 1,04 dB |
| Bandpass 1 kHz, Q 4 | 0,34 dB bei 19,9 kHz |

Bei 96 kHz schrumpft der Unterschied (Tiefpass 24 dB/Okt: 0,17 dB, Glocke 10 kHz: 0,09 dB),
bei 44,1 kHz ist er etwas größer (2,04 und 0,14 dB).

Ein Beispiel in Zahlen, Tiefpass 8 kHz, 24 dB/Okt, Betrag bei 20 kHz: Zero Latency −33,7 dB,
Natural Phase −31,7 dB. Ein analoges Butterworth-Filter vierter Ordnung hat dort −31,8 dB.

Heißt für OSY-59: Im Betrag ist der Kanal-EQ schon dort, wo Pro-Q 4 in seinen beiden
aufwendigeren Modi ist. Wer die Kurve von Zero Latency nachbauen will, müsste sie bei hohen
Frequenzen absichtlich verbiegen. Hörbar ist der Unterschied am ehesten bei Tiefpässen.

## 3. Was der Kanal-EQ nicht hat: Phasenmodi

Der Kanal-EQ rechnet minimalphasig ohne Latenz. Pro-Q 4 meldet bei 48 kHz:

| Modus | Latenz | Phase |
|---|---:|---|
| Zero Latency | 0 Samples | minimalphasig |
| Natural Phase | 320 Samples (6,7 ms) | zwischen minimalphasig und linear |
| Linear Phase, Auflösung Medium | 5120 Samples (107 ms) | linear |
| Linear Phase, Auflösung Maximum | 66 560 Samples (1,39 s) | linear |

Die Spitze der Impulsantwort einer Glocke liegt in allen drei Modi genau bei der gemeldeten
Latenz.

Gegen Zero Latency stimmt die Phase des Kanal-EQ (mit Q · 0,7071) bei Glocken, Shelves,
Hochpass und Kerbe auf 0,0 bis 0,5° überein, bei Glocken ab 10 kHz auf 1,3 bis 1,8°. Bei den
Tiefpässen 8 kHz sind es 4° (12 dB/Okt) bis 26° (96 dB/Okt).

Linear Phase hat bei tiefen Frequenzen eine endliche Auflösung: Ein Hochpass 100 Hz mit
24 dB/Okt weicht bei Auflösung Medium um 2,0 dB bei 20 Hz vom Kanal-EQ ab, bei Auflösung
Maximum um 0,008 dB.

## 4. Kippe (Tilt Shelf) ist ein anderes Filter

Beide kippen bei +6 dB um ±6 dB um die Mittenfrequenz. Pro-Q 4 kippt steiler: bei 300 Hz
−5,87 dB, der Kanal-EQ −4,75 dB; bei 3 kHz +5,81 gegen +4,53 dB. Größte Abweichung 1,87 dB.
Q ändert am Kanal-EQ daran nichts.

## 5. Kleine Reste

- Sucht man je Fall das Q, das am besten passt, statt fest 0,7071 zu nehmen, landet man bei
  breiten oder kräftigen Glocken leicht daneben: Faktor 0,712 bei Q 0,5, Faktor 0,710 bei
  ±18 dB. Die Spalten dazu stehen in `q_abgleich.tsv`.

## 6. CPU

Ein Band, 48 kHz, Blöcke von 512 Samples, Median je Block: Pro-Q 4 26 µs (0,24 % eines Kerns),
Kanal-EQ 8 µs (0,07 %). Bei Pro-Q 4 steckt die Brücke über Wine mit in der Zahl.

## Was nicht gemessen wurde

- Dynamische Bänder, Spectral, Character (Subtle, Warm), Mid/Side, Auto Gain, Gain Scale,
  mehrere Bänder zugleich.
- Brickwall und die Flanken 18, 36, 72 dB/Okt.
- Verzerrung: Ob Pro-Q 4 im Modus Clean Obertöne erzeugt, ist nicht gemessen.
- Linear Phase mit Auflösung Maximum ist hier nur an halb so vielen Punkten verglichen, weil
  die lange Latenz die FFT-Länge der Messung an Pro-Q 4 verdoppelt.
- Pro-L 2 und Pro-MB.
