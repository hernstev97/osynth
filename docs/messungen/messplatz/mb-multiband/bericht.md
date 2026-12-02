# Multiband-Dynamik gegen Pro-MB: Abgleichsbericht (OSY-61)

Stand: 02.12.2026. Vorbild: FabFilter Pro-MB als Windows-VST3 über yabridge, gemessen mit
`osynth-messplatz` (48 kHz, Blockgröße 512), offline und stumm. Eigenes Gerät: `eigen:multiband`
auf dem Branch `feat/osy-61-multiband-dsp`.

**Das Vorbild wurde dreimal geladen**, je ein Prozessstart mit `"halten": true`, alle Reihen
ohne Fehler: Reihe 1 mit 203 Fällen (zuvor mit `echo` trocken geprobt), Reihe 2 mit 22 Fällen
für die Messarten aus Paket M, Reihe 3 mit 133 Fällen (beide zuvor mit dem eigenen Gerät
geprobt; Reihe 3 mit „Expert Mode“ an, Abschnitt 9). Damit sind alle drei freigegebenen Läufe
aufgebraucht. Alles Weitere rechnet aus den gespeicherten Daten.

## Wie man es nachrechnet

```
python3 tools/messplatz/reihe_mb_multiband.py                    # schreibt die Reihen (auch …2.py, …3.py)
for r in eigen eigen2 eigen3; do
  target/release/osynth-messplatz reihe docs/messungen/messplatz/mb-multiband/$r/reihe.json
done
python3 tools/messplatz/mb_multiband_abgleich.py abgleich        # Tabelle und Bilder
```

- `referenz/<fall>/promb/{daten,fall}.json`: die Messung des Vorbilds je Fall (Zahlen auf
  sieben Stellen gerundet), `referenz/reihe.json` die Reihe, `referenz/reglerwege.json` die
  Anzeige des Vorbilds zu jedem normiert gesetzten Regler.
- `eigen/reihe.json`: dieselben Fälle für das eigene Gerät. Seine Ergebnisse liegen unter
  `target/messplatz/mb-eigen` und nicht im Repo.
- [`abgleich.md`](abgleich.md): je Fall die größte Abweichung (349 Fälle aus allen drei
  Reihen), `abgleich.json` dasselbe als Daten.
- `referenz2/` und `eigen2/reihe.json`: die zweite Reihe (`tools/messplatz/reihe_mb_multiband2.py`).
- `referenz3/` und `eigen3/reihe.json`: die dritte Reihe (`tools/messplatz/reihe_mb_multiband3.py`).

Die Fälle: `n_` neutral (Summe der Bänder), `f_` Flanken über den Bandpegel, `k_` statische
Kennlinie, `s_` Sprungantwort, `h_` Obertöne, `l_` Latenz, `p_` Reglerwege (nur Vorbild); in
der dritten Reihe `d_` Modus „Dynamisch“, `lin_`/`min_` gebrochene Flanken in den anderen
Modi, `t_` Zeitverhalten, `e_` Expert Mode. Betrag und Phase gelten von 20 Hz bis 20 kHz.

## 1. Summe der Bänder bei neutraler Einstellung

Bereich 0 dB, Pegel 0 dB; ein Band, zwei nebeneinander, zwei mit Lücke, vier über das ganze
Spektrum, sechs gemischt.

| Modus | Betrag der Summe, eigen | Betrag, Vorbild | Phase eigen gegen Vorbild |
|---|---|---|---|
| Dynamisch | 0,000 dB (Abweichung unter 2·10⁻¹⁴ dB) | 0,000 dB | 0,00° (beide exakt 0°) |
| Linear | 0,000 dB | 0,000 dB | 0,00° |
| Minimal | höchstens 0,0006 dB | höchstens 0,0007 dB | höchstens 0,009° |

Im Modus „Minimal“ ist die Summe ein Allpass. Die Phase folgt dem Vorbild auf ein hundertstel
Grad, auch mit zwölf Kanten und gemischten Flanken (6, 12, 18, 24, 36, 48 und 12/48 dB/Okt):

![Phase im Modus Minimal](bilder/phase-minimal-neutral.png)

## 2. Flanken der Bandgrenzen

Statisch gemessen über den Bandpegel (Band 200–2000 Hz, Bereich 0). Größte Abweichung des
Betrags in dB:

| Fall | Dynamisch | Linear | Minimal |
|---|---|---|---|
| 24 dB/Okt, Pegel −12 / −6 / +6 / +12 / +30 dB | 0,06 / 0,01 / 0,00 / 0,00 / 0,00 | 0,01 | 0,00 |
| 24 dB/Okt, Pegel −18 / −24 / −30 dB | 0,12 / 0,01 / 0,02 (vorher 0,70) | 0,01 | 0,00 |
| 36 und 48 dB/Okt, −12 dB | 0,01 | 0,02 | 0,00 |
| 12 dB/Okt, −12 dB | 0,01 (vorher 0,32) | 0,00 | 0,00 |
| 18 dB/Okt, −12 dB | 0,01 (vorher 0,44) | 0,00 | 0,00 |
| 6 dB/Okt, −12 dB | 0,02 (vorher 1,54) | 0,00 | 0,00 |
| 12 dB/Okt unten, 48 oben, −12 dB | 0,01 (vorher 3,20) | 0,00 | 0,00 |
| schmales Band 1000–1500 Hz, −12 dB | 0,02 (vorher 0,33) | 0,00 | 0,00 |
| Band am unteren und oberen Rand | 0,00 | – | 0,00 |
| zwei Bänder nebeneinander, −6/−6, −12/−12, −6/+6 dB; drei mit −6 dB | 0,11 / 0,10 / 0,06 / 0,17 | 0,00 | 0,02 |
| Solo | 0,04 | 1,46 (bei 21 Hz, 50 dB unter dem Band) | 0,04 |
| Stumm | 0,07 (vorher 4,14) | 0,01 | 0,00 |

Alle drei Modi decken sich mit dem Vorbild. Im Modus „Dynamisch“ ist das Filter jetzt gebaut
wie am Vorbild (Abschnitt 9.1); auch die Phase folgt ihm dort auf wenige zehntel Grad
(12/48 dB/Okt: vorher 21°, jetzt 0,1°). Mehr Fälle für diesen Modus in Abschnitt 9.

![Dynamisch](bilder/flanken-dynamisch.png)
![Linear](bilder/flanken-linear.png)
![Minimal](bilder/flanken-minimal.png)
![Dynamisch: 6 und 18 dB/Okt, schmales Band](bilder/flanken-dynamisch-abweichung.png)
![Nebeneinander und Stumm](bilder/nebeneinander-und-stumm.png)

Gemessen und übernommen: Ein Band rechnet mindestens 0,8 Oktaven breit (1000–1500 Hz
eingestellt ergibt 1000–1741 Hz), und eine Grenze am Rand des Bereichs (30 Hz, 30 kHz) hat
keine Kante.

## 3. Statische Kennlinie

Ton 1 kHz im Band 200–2000 Hz, Schwelle −30 dB, −60 bis 0 dBFS in Schritten von 2 dB.
Größte Abweichung der Verstärkung am Ausgang:

| Fall | Abweichung |
|---|---|
| Kompression abwärts, Ratio 1,25 / 2 / 4 / 8 / 100, hartes Knie, Bereich −30 | 0,01 / 0,06 / 0,09 / 0,09 / 0,11 dB |
| Knie 12 / 24 / 36 / 48 dB | 0,09 / 0,07 / 0,08 / 0,08 dB |
| Bereich −6 / −12 / −20 dB | 0,02 / 0,02 / 0,08 dB |
| Bereich −12 mit Knie 24 | 0,20 dB |
| Bereich −12 mit Ratio 100 | 0,04 dB |
| Kompression aufwärts, Bereich +6 / +12, mit Knie 24 | 0,02 / 0,03 / 0,04 dB |
| Expansion abwärts, Bereich −12; Ratio 1,25 | 0,03 / 0,01 dB |
| Expansion abwärts, Bereich −30 (Ratio 4, 100, Knie 24) | 0,07 / 0,02 / 0,03 dB (vorher 0,44 am Boden) |
| Expansion aufwärts, Ratio 1,25 / 4 / 100 | 0,01 / 0,02 / 0,05 dB |
| Modus Linear und Minimal, Ratio 4 | 0,02 dB |
| Mix 50 % | 0,01 dB |
| Mix 200 % | 0,10 dB (vorher 1,99 bei über 40 dB Absenkung) |
| Band ohne Kanten (30 Hz – 30 kHz) | 0,02 dB |
| schmales Band 800–1250 Hz | 0,16 dB |
| Ton am Bandrand: 2 / 3 / 4 kHz | 0,08 / 0,01 / 0,00 dB |

![Kompression](bilder/kennlinie-kompression.png)
![Aufwärts und Expansion](bilder/kennlinie-expansion-aufwaerts.png)

## 4. Zeitverhalten

Sprung −36 → −6 → −36 dBFS, 1 kHz, Schwelle −18 dB, 4:1, Lookahead 0. Je Fall Vorbild / eigen.
„Verlauf“ ist die größte Abweichung der Verstärkung über die ganze Messung, ohne die 10 ms um
die Sprünge (dort misst das Verfahren den Einschwinger der Bandfilter mit).

| Fall | Attack bis 63 % (ms) | Release bis 63 % (ms) | eingeschwungen (dB) | Verlauf (dB) |
|---|---|---|---|---|
| Attack 0 % | 0,48 / 0,48 (vorher 1,00) | 158 / 173 | −7,77 / −7,80 | 0,37 |
| Attack 20 % | 0,83 / 0,81 (vorher 1,31) | 169 / 173 | −7,77 / −7,80 | 0,10 |
| Attack 35 % | 3,94 / 3,97 | 169 / 173 | −7,77 / −7,79 | 0,10 |
| Attack 50 % | 15,9 / 15,7 | 169 / 173 | −7,77 / −7,79 | 0,10 |
| Attack 75 % | 80,0 / 77,8 | 169 / 173 | −7,77 / −7,78 | 0,09 |
| Attack 100 % | 244 / 237 | 171 / 172 | −7,61 / −7,64 | 0,10 |
| Release 0 % | 0,83 / 0,81 | 115 / 116 | −7,77 / −7,80 | 0,12 |
| Release 35 % | 0,83 / 0,81 | 262 / 267 | −7,77 / −7,80 | 0,08 |
| Release 50 % | 0,83 / 0,81 | 361 / 361 | −7,77 / −7,80 | 0,08 |
| Release 75 % | 0,83 / 0,81 | 845 / 889 | −7,80 / −7,80 | 0,21 |
| Release 50 % nach 20 ms Dauer | 0,84 / 0,82 | 240 / 267 | −7,92 / −7,89 | 0,68 |
| Band 30–200 Hz, Ton 100 Hz, 0 % | 3,66 / 5,31 (vorher 8,42) | 118 / 122 | −7,78 / −7,79 | 0,70 |
| Band 3–20 kHz, Ton 6 kHz, 0 % | 0,15 / 0,19 | – | −7,59 / −7,96 | 0,39 |
| Band 800–1250 Hz | 1,93 / 1,59 | – | −2,55 / −2,57 | 0,17 |
| Band ohne Kanten | 0,44 / 0,43 (vorher 0,79) | 165 / 169 | −9,00 / −9,02 | 0,18 |
| Expansion abwärts (Gate) | 0,50 / 0,44 | 199 / 208 (vorher 164) | 0,00 / 0,00 | 0,38 (vorher 1,65) |
| Kompression aufwärts | 0,45 / 0,46 | 206 / 217 (vorher 172) | 0,00 / 0,00 | 0,46 (vorher 1,76) |
| Modus Linear | 0,43 / 0,86 (vorher 1,34) | 167 / 173 | −7,84 / −7,76 | 0,13 |
| Modus Minimal | 0,29 / 0,34 | – | −7,77 / −7,79 | 0,10 |
| Lookahead 5 ms | 0,27 / 0,36 | 171 / 173 | −7,77 / −7,80 | 0,43 |
| Lookahead 20 ms | (beginnt 20 ms vorher) | 177 / 173 | −7,77 / −7,80 | 0,55 |

Attack, Release, eingeschwungener Wert und Reglerwege decken sich. Was am schnellen Ende und
unter der Schwelle angeglichen wurde, steht in Abschnitt 9.4.

![Attack](bilder/sprung-attack.png)
![Release](bilder/sprung-release.png)
![Lookahead](bilder/sprung-lookahead.png)

## 5. Obertöne bei aktiver Regelung

Band 50 Hz – 10 kHz, Schwelle −18 dB, 4:1, Bereich −12 dB, Töne mit −6 dBFS. THD und
Aliasing in dB, je Vorbild / eigen.

| Fall | 100 Hz THD | 100 Hz Alias | 1 kHz THD | 1 kHz Alias | 5 kHz THD | 5 kHz Alias |
|---|---|---|---|---|---|---|
| Attack/Release 20 %, ohne Überabtastung | −61 / −103 | −108 / −107 | −148 / −127 | −84 / −117 | −159 / −159 | −84 / −115 |
| 20 %, 2× | −61 / −98 | −114 / −108 | −115 / −115 | −99 / −103 | −114 / −114 | −90 / −90 |
| 20 %, 4× | −61 / −100 | −113 / −108 | −115 / −113 | −102 / −102 | −113 / −114 | −89 / −89 |
| 0 %, ohne Überabtastung | −57 / −101 | −100 / −102 | −141 / −124 | −71 / −103 | −151 / −157 | −71 / −105 |
| 0 %, 2× | −57 / −99 | −102 / −102 | −115 / −115 | −83 / −99 | −114 / −114 | −82 / −90 |
| 0 %, 4× | −57 / −99 | −102 / −103 | −115 / −113 | −99 / −100 | −113 / −114 | −88 / −89 |
| 0 %, Lookahead 0 | −39 / −104 | −103 / −152 | −138 / −120 | −71 / −107 | −158 / −154 | −71 / −105 |
| Modus Linear, 0 % | −57 / −65 | −53 / −53 | −103 / −103 | −65 / −67 | −114 / −113 | −71 / −81 |
| Modus Minimal, 0 % | −59 / −89 | −103 / −86 | −157 / −118 | −71 / −103 | −193 / −129 | −72 / −106 |

Stand der ersten Reihe; nach der Angleichung des Modus „Dynamisch“ verschieben sich einzelne
Werte des eigenen Geräts um wenige dB (alle Zahlen in [`abgleich.md`](abgleich.md)), am
deutlichsten das Aliasing bei 100 Hz mit Lookahead 0 (−111 statt −152 dB).
Bei 100 Hz ist das eigene Gerät um 40 dB sauberer (der Detektor misst die Hüllkurve ohne
Welligkeit), bei 1 kHz liegt das Vorbild ohne Überabtastung um 15 bis 20 dB vorn, beide weit
unter dem Hörbaren. Das Aliasing ist ohne Überabtastung um 30 dB geringer als am Vorbild.

## 6. Latenz (Samples bei 48 kHz)

| Einstellung | Vorbild | eigen |
|---|---|---|
| Dynamisch oder Minimal, Lookahead aus | 0 | 0 |
| Dynamisch oder Minimal, Lookahead an | 960 | 960 |
| Linear, Lookahead aus / an | 3072 / 4032 | 3072 / 4032 |
| Überabtastung 2× (dazu) | 34 | 39 |
| Überabtastung 4× (dazu) | 40 | 45 |
| ohne Band, Lookahead des Bands 0 ms | 960 | 960 |

Die Latenz hängt nur an drei Schaltern (Lookahead, Modus, Überabtastung). Der Lookahead je
Band und alle anderen Regler ändern sie nicht; die Engine baut also nur neu, wenn einer der
drei Schalter kippt. Bei anderen Abtastraten: Lookahead 20 ms (882 Samples bei 44,1 kHz,
1920 bei 96 kHz), Linear 3072 Samples bis 50 kHz, 6144 bis 100 kHz, 12288 darüber. Am Vorbild
sind andere Abtastraten nicht gemessen (jede hätte es neu geladen).

## 7. Was abweicht, mit Zahl und Grund

Stand nach der dritten Reihe. Je Zeile Vorbild / eigen, wo zwei Zahlen stehen.

| Was | Abweichung | Grund |
|---|---|---|
| Dynamisch, gebrochene und ungerade Flanken bei anderen Pegeln als −12 dB | 15 dB/Okt: 0,77 dB (−24 dB), 0,66 dB (+12 dB); 21 dB/Okt: 1,27 und 0,78 dB; 9 dB/Okt: 0,25 und 0,41 dB; 18 / 30 / 42 dB/Okt: bis 0,25 / 0,28 / 0,32 dB | Der Aufbau des Filters ist je Flanke bei −12 dB gemessen und trifft dort auf 0,03 dB. Wie das Vorbild bei diesen Flanken die Pole mit dem Pegel verschiebt, folgt einer Regel, die sich aus zwei weiteren Pegeln je Flanke nicht eindeutig ablesen ließ; hier gilt die Regel der geraden Flanken. |
| Dynamisch, verschieden steile Kanten, tief abgesenkt | 12/48 dB/Okt: 0,57 dB bei −24 dB, 1,42 dB stumm; 24/48 dB/Okt stumm: 3,26 dB | Bei −12 dB stimmt es (0,01 bis 0,16 dB). Tiefer begrenzt das Vorbild das Plateau nach einer Regel, die ich nicht gefunden habe; hier eine Näherung aus drei Messpunkten. Die Abweichung liegt, wo das Band schon 20 bis 45 dB abgesenkt ist. |
| Dynamisch, 6 dB/Okt an einer Kante, andere Flanke an der zweiten | 4,1 bis 4,5 dB (6/24 dB/Okt) | Das Vorbild rechnet diese Paarung anders als alle anderen (keine gemeinsame Polspreizung, Plateau schon bei −12 dB begrenzt); zwei Fälle reichen nicht für die Regel. Mit 6 dB/Okt an beiden Kanten stimmt es (0,02 bis 0,09 dB). |
| Dynamisch, Bänder Seite an Seite | 0,10 bis 0,17 dB an der gemeinsamen Kante | Die Pole der gemeinsamen Kante liegen am Vorbild etwas anders als bei einem einzelnen Band. |
| Attack ohne Lookahead | 0 %: 1,00 / 1,18 ms, im ganzen Bereich 0,23 / 0,50 ms; 50 %: 21,8 / 16,4 ms | Die Hüllkurve des Detektors braucht 0,3 bis 0,5 ms; ohne Lookahead ist nichts da, um das auszugleichen. Bei 50 % ist das Vorbild ohne Lookahead langsamer als mit (21,8 statt 16,1 ms), das eigene Gerät nicht. |
| Attack im tiefen Band (30–200 Hz) | 3,7 / 5,3 ms | wie oben; ausgeglichen wird die Laufzeit der Hüllkurve, nicht die des Bandfilters. |
| Release ohne Lookahead | 154 / 173 ms (Release 20 %), 104 / 116 ms (0 %) | Das Vorbild gibt ohne Lookahead rund 10 % schneller frei als mit; hier gilt eine Release-Zeit. |
| Schließen unter der Schwelle, Form | bis 63 % 152 / 155, 199 / 208, 367 / 385 ms; von 10 auf 90 % 209 / 263, 272 / 302, 543 / 569 ms | Das Vorbild beginnt später und fällt dann steiler. Hier ein zusätzliches Glied von 40 ms; die Zeit bis 63 % stimmt auf 5 %, die Form nicht ganz (Abschnitt 9.4). |
| Release nach kurzer Spitze | 240 / 267 ms | Die Ladezeit des zweiten Release-Pols ist angenommen. |
| Lookahead, Form | nach der halben Zeit 65 % / 62 %, 5 ms vor dem Einsatz 92 % / 94 % | eigene Form (Mittelung über 80 % der Zeit, 20 % Vorhalt). |
| Kopplung, Auslöser leise | −6,8 / −7,9 dB (100 %), −3,0 / −4,2 dB (50 %) bei −20 dBFS | Der Detektor des Vorbilds liest einen 300-Hz-Auslöser neben dem Messton rund 0,8 dB unter dessen Spitze, der eigene folgt der Spitze der Schwebung. Bei −10 dBFS: höchstens 0,3 dB (Abschnitt 9.5). |
| eigener Erkennungsbereich 3–8 kHz | Mitte −10,5 / −10,3 dB, auf der Grenze −10,1 / −9,7 dB | Der Bereich des Vorbilds ist an den Grenzen etwas breiter als ein Butterworth-Filter mit −3 dB. |
| THD bei 1 kHz ohne Überabtastung | −141 / −124 dB | Welligkeit der Hüllkurve (±0,04 dB); unhörbar. |
| Latenz der Überabtastung | 34 / 39 und 40 / 45 Samples | eigene Halbbandfilter (100 dB Sperrdämpfung, Durchlass bis 20 kHz). |

Die Kurve in der Oberfläche (`multiband::kurve_db`) zeichnet weiter das Gesetz der Weiche. Im
Modus „Dynamisch“ weicht das Filter davon ab, wo das Vorbild es auch tut: stumm (Bandmitte
−33,8 statt −34,1 dB, aber Kante −9,1 statt −6,0 dB) und bei tiefer Absenkung.

## 8. Zweite Reihe: Summe der Weiche, Vor-Echo, Aliasing, Nachbarband, Mitte/Seite

Mit den Messarten aus Paket M (`"summe"`, `"neutral"`, `vorecho`, `aliasprofil`, `band`,
`"kanaele"`). Je Zeile Vorbild / eigen.

| Messung | Vorbild | eigen |
|---|---|---|
| Summe der Weiche, drei Bänder über alles, jedes solo gemessen und komplex addiert, gegen das Ganze: Dynamisch | 0,0000 dB | 0,0000 dB |
| dasselbe, Linear | 0,0000 dB | 0,0009 dB |
| dasselbe, Minimal | 0,0000 dB | 0,0000 dB |
| Vor-Echo, Linear, Band 200–2000 Hz mit −12 dB, 24 dB/Okt: Energie vor der Latenz | −18,03 dB | −18,03 dB |
| dasselbe mit 48 dB/Okt | −17,44 dB | −17,44 dB |
| Vor-Echo, Dynamisch | keines | keines |
| Aliasing über die Frequenz, schnellste Regelung, ohne Überabtastung (schlechtester Wert) | −31,7 dB | −66,8 dB |
| dasselbe mit 2× / 4× | −44,8 / −57,9 dB | −61,7 / −61,6 dB |
| Nachbarband: Auslöser 300 Hz im Band 100–1000 Hz (12 dB Regelung), Messton 4 kHz im Band darüber, alle drei Modi | −0,02 dB | −0,02 dB |
| Messton 600 Hz im selben Band | −9,19 dB | −9,19 dB |
| Balance Mitte/Seite (Seite −6 dB), Signal nur links, Band 200–2000 Hz: Mitte / Seite bei 632 Hz | −6,02 / −11,87 dB | −6,02 / −11,87 dB (über die Frequenz 0,00 dB Abweichung) |

Externe Sidechain, eigener Erkennungsbereich, Kopplung und „nur Mitte“ / „nur Seite“ hat das
Vorbild in dieser Reihe nicht ausgeführt, weil sein Schalter „Expert Mode“ (ID 142) aus war
(mein Planungsfehler). Die dritte Reihe hat das nachgeholt: Abschnitt 9.5.

Ein Band regelt das Nachbarband nicht mit: 0,02 dB bei 12 dB Regelung, in allen drei Modi und
am Vorbild wie hier. Die Summe der solo gehörten Bänder ergibt in jedem Modus das Ganze; im
Modus „Dynamisch“ kommen die Solo-Bänder dafür aus der Weiche des Modus „Minimal“ (vorher
aus einzelnen Bandpässen: 0,115 dB Abweichung).

Die drei Fälle zur Stereo-Kopplung dieser Reihe (Auslöser nur links, Messton auf beiden
Kanälen) sagen nichts aus; die dritte Reihe misst sie mit dem Auslöser rechts und dem Messton
links.

## 9. Dritte Reihe: Dynamisch im Einzelnen, stufenlose Flanken, Zeit, Expert Mode

### 9.1 Wie das Vorbild das dynamische Filter baut

Aus den gespeicherten Frequenzgängen (Betrag und Phase) lassen sich Pole und Nullstellen des
Filters ablesen: Eine rationale Funktion passender Ordnung trifft jede Messung auf unter
0,001 dB. Daraus ergibt sich der Aufbau, den `crates/osynth-geraete/src/multiband/filter.rs`
jetzt nachrechnet ((M) gemessen, (A) angenommen):

1. **Zwei Stufen hintereinander** (M): die untere Kante von 1 auf das Plateau `γ`, die obere
   zurück auf 1. Bei 12, 24, 36 und 48 dB/Okt sind die Pole zwei gleiche Butterworth-Filter
   hintereinander, die Nullstellen die um `γ^(∓1/m)` verschobenen Pole (`m` = Flanke / 6).
2. **Die Pole liegen nicht auf den Bandgrenzen** (M), sondern um einen Faktor `x` nach außen
   (`f1/x`, `f2·x`), und zwar so, dass die Bandmitte den Wert der Weiche hat:
   `T0 = 1 + (g − 1)·H(f1)·T(f2)`. Mit `K = (f2/f1)^(m/2)`: `q = √(γ·T0)`,
   `K' = (1 − q)/(q − γ)`, `x = (K'/K)^(1/m)`. Nachrechnung gegen die Messung: 0,00 bis 0,07 dB.
3. **Das Plateau ist der Bandgain, aber nie tiefer als `T0/4`** (M: gemessen 0,25 bis
   0,26 · T0 in acht Fällen). Ein stummes Band rechnet mit −60 dB (M: breites Band
   −60,00 dB); ein stummes Band von 200 Hz bis 2 kHz mit 24 dB/Okt hat darum ein Plateau von
   −45,7 dB, Pole bei 170 Hz und 2,35 kHz und in der Mitte −33,8 dB.
4. **6 dB/Okt** (M): ein Filter erster Ordnung je Kante, dieselben Regeln mit seinem Betrag.
5. **Verschieden steile Kanten** (M): beide Stufen haben dieselbe Spreizung in ihrer eigenen
   Potenz, `x1^m1 = x2^m2` (12/48 dB/Okt: 1,0222 und 1,0222; 12/24: 1,1289 und 1,1275). Welche
   Bedingung das Vorbild dafür löst, ließ sich nicht ablesen; hier trifft das Filter das
   Gesetz an dessen tiefster Stelle (A).
6. **Ungerade und gebrochene Flanken** (M): eigener Aufbau je Flanke, zum Beispiel bei
   18 dB/Okt ein reeller Pol und ein Paar unter 43,9°, bei 15 dB/Okt dasselbe mit 30,7°, bei
   21 dB/Okt zwei Paare (47° und 37,5°, das zweite 34 % höher). 17 Stützstellen von 12 bis
   48 dB/Okt sind gemessen und liegen als Tabelle im Code; dazwischen mischt das Gerät die
   Abschnitte (A). Unter 12 dB/Okt: doppelter reeller Pol mit zwei Nullstellen, vier
   Stützstellen.

### 9.2 Dynamisch: Sonderfälle

Band 200 Hz – 2 kHz, wenn nichts anderes steht. Größte Abweichung des Betrags, dahinter der
Stand vor der Angleichung, wo der Fall schon gemessen war.

| Fall | Abweichung |
|---|---|
| stumm: 6 / 12 / 18 / 24 / 36 / 48 dB/Okt | 0,09 / 0,08 / 0,25 / 0,07 (vorher 4,14) / 0,06 / 0,15 dB |
| stumm: schmal (1–1,74 kHz), breit (50 Hz – 10 kHz), nur eine Kante | 0,06 / 0,14 / 0,00 dB |
| 6 dB/Okt: −12 / −24 / −30 dB / +12 dB | 0,02 (vorher 1,54) / 0,08 / 0,08 / 0,02 dB |
| 12 dB/Okt: −12 / −24 / −30 / +12 dB | 0,01 (vorher 0,32) / 0,05 / 0,06 / 0,04 dB |
| 18 dB/Okt: −12 / −24 / −30 / +12 dB | 0,01 (vorher 0,44) / 0,01 / 0,11 / 0,22 dB |
| 24 dB/Okt: −18 / −24 / −30 dB | 0,12 / 0,01 / 0,02 (vorher 0,70) dB |
| schmales Band −24 dB, breites Band −30 dB | 0,05 / 0,00 dB |
| Kanten 12/48 dB/Okt, −12 dB | 0,01 dB (vorher 3,20) |
| Kanten 12/24, 24/12, 24/48, 48/24, 48/12, 18/36 dB/Okt, −12 dB | 0,15 / 0,16 / 0,01 / 0,01 / 0,01 / 0,04 dB |
| Kanten 12/48 dB/Okt: −24 dB, stumm; 24/48 stumm | 0,57 / 1,42 / 3,26 dB |
| Kanten 6/24 und 24/6 dB/Okt | 4,1 bis 4,5 dB |
| Bandpegel mit Mix 200 % | 0,01 dB (vorher 0,34) |

![Stumm](bilder/dynamisch-stumm.png)
![Verschieden steile Kanten](bilder/dynamisch-verschiedene-flanken.png)

### 9.3 Flanken stufenlos

| Modus | Was das Vorbild tut | eigen gegen Vorbild |
|---|---|---|
| Linear | das Gesetz `1/(1 + (f/fc)^m)` mit gebrochenem `m` (auf 0,02 dB) | 9 / 15 / 27 dB/Okt: 0,00 / 0,00 / 0,01 dB |
| Minimal | rechnet in Stufen von 12 dB/Okt: 9, 10,5 und 15 wie 12; 18 und 21 wie 24; 27 wie 24; 30 und 33 wie 36; 39 wie 36; 42 und 45 wie 48; 7,5 dB/Okt wie 6 (Weiche erster Ordnung) | alle 15 Fälle 0,00 dB, Phase 0,0° |
| Dynamisch | eigener Aufbau je Flanke (9.1) | bei −12 dB: 7,5 / 9 / 10,5 / 13,5 / 15 / 16,5 / 19,5 / 21 / 22,5 / 27 / 33 / 39 / 45 dB/Okt: 0,02 / 0,05 / 0,09 / 0,01 / 0,01 / 0,01 / 0,03 / 0,02 / 0,03 / 0,03 / 0,02 / 0,02 / 0,03 dB; bei −24 und +12 dB siehe Abschnitt 7 |

Vorher rechneten alle drei Modi auf 6 dB/Okt gerundet (9 dB/Okt wie 12: 1,7 dB daneben). Die
Flanke gleitet im Modus „Dynamisch“ ohne Umbau des Bands (30 ms); „Minimal“ blendet die
Weiche über, wenn die Stufe wechselt, „Linear“ entwirft das Bandfilter neu.

![Dynamisch, gebrochene Flanken](bilder/dynamisch-gebrochene-flanken.png)
![Linear und Minimal](bilder/gebrochene-flanken-linear-minimal.png)

### 9.4 Zeitverhalten

Sprung −36 → −6 → −36 dBFS, 1 kHz, Schwelle −18 dB, 4:1. Je Zelle Vorbild / eigen in ms bis 63 %.

| Attack am Regler | Band 200 Hz – 2 kHz, Lookahead an | ganzer Bereich, Lookahead an | 200 Hz – 2 kHz, Lookahead aus | ganzer Bereich, Lookahead aus |
|---|---|---|---|---|
| 0 % | 0,48 / 0,48 (vorher 1,00) | 0,31 / 0,31 | 1,00 / 1,18 | 0,23 / 0,50 |
| 10 % | 0,50 / 0,52 | 0,32 / 0,33 | – | – |
| 15 % | 0,59 / 0,65 | – | – | – |
| 20 % | 0,83 / 0,81 (vorher 1,31) | 0,44 / 0,43 | 1,42 / 1,43 | 0,80 / 0,83 |
| 25 % | 1,28 / 1,21 | – | – | – |
| 30 % | 2,24 / 2,07 | – | – | – |
| 35 % | 3,94 / 3,97 | 3,79 / 3,69 | – | – |
| 50 % | 15,9 / 15,7 | 16,1 / 15,8 | 21,8 / 16,4 | – |

Ist der Lookahead eingeschaltet, setzt die Regelung am Vorbild 0,4 bis 0,6 ms früher ein als
ohne, auch wenn der Lookahead des Bands auf 0 ms steht: Es gleicht die Laufzeit seines
Detektors aus. Das eigene Gerät hält jetzt um die Laufzeit seiner Hüllkurve an der Bandmitte
vor (0,45 ms im Band 200 Hz – 2 kHz), das Release beginnt deshalb nicht früher.

Unter der Schwelle (Gate schließt, Kompression aufwärts regelt hoch), Release bis 63 %:

| Fall | Vorbild | eigen | vorher |
|---|---|---|---|
| Expansion, Release 0 % | 152 ms | 155 ms | 108 ms |
| Expansion, Release 20 % (Attack 0 / 20 / 50 %) | 217 / 199 / 199 ms | 208 ms | 164 ms |
| Expansion, Release 50 % | 367 ms | 385 ms | 342 ms |
| Expansion, ganzer Bereich; Schwelle −8 dB | 203 / 198 ms | 215 / 207 ms | 170 / 162 ms |
| Kompression aufwärts, Release 0 / 20 / 50 % | 158 / 206 / 383 ms | 162 / 217 / 401 ms | 116 / 172 / 358 ms |

Das Vorbild schließt unter der Schwelle später, als sein Release über der Schwelle es täte,
unabhängig von der Schwelle. Das eigene Gerät hängt dafür in der Schließrichtung ein Glied
von 40 ms an (A). Die Zeit bis 63 % stimmt damit auf 5 %; das Vorbild beginnt etwas später und
fällt dann steiler (Bild).

![Attack am schnellen Ende](bilder/sprung-attack-schnell.png)
![Unter der Schwelle](bilder/sprung-unter-der-schwelle.png)

### 9.5 Expert Mode: Sidechain, eigener Bereich, Kopplung, Mitte/Seite

Band 200 Hz – 2 kHz, 24 dB/Okt, Schwelle −30 dB, 4:1, Bereich −12 dB; Messton 1 kHz mit
−40 dBFS, Auslöser mit −10 dBFS. Pegeländerung am Messton, Vorbild / eigen (vorher).

| Fall | Ergebnis |
|---|---|
| externe Sidechain, Auslöser 1 kHz (Bandmitte) | −10,27 / −10,30 dB |
| Auslöser 2 kHz (auf der Bandgrenze) | −9,64 / −9,68 dB (vorher −8,67) |
| Auslöser 4 kHz (eine Oktave darüber) | −0,10 / −0,12 dB |
| externe Sidechain, Attack/Release 0 / 20 / 50 %: Attack bis 63 % | 0,25 / 0,28, 0,66 / 0,65, 15,4 / 15,2 ms |
| dasselbe: Release bis 63 % | 115 / 119, 171 / 175, 364 / 365 ms |
| eigener Bereich 3–8 kHz, eigenes Signal: Auslöser 5 kHz / 3 kHz / 700 Hz | −10,48 / −10,25, −10,12 / −9,66 (vorher −8,62), −0,03 / 0,00 dB |
| eigener Bereich an der externen Sidechain: 5 kHz / 700 Hz | −10,48 / −10,25, −0,03 / 0,00 dB |

Hört ein Band die externe Sidechain oder einen eigenen Bereich, filtert das Vorbild den
Detektor mit −3 dB an der Grenze und steil darüber hinaus; hört es sich selbst, ist es der
Bandzweig der Weiche mit −6 dB (Abschnitt 3, Ton am Bandrand). Das eigene Gerät nimmt dafür
jetzt Butterworth-Kanten derselben Steilheit.

Stereo-Kopplung, Band ohne Kanten: Auslöser 300 Hz nur rechts, Pegeländerung links.

| Kopplung | Auslöser −10 dBFS | Auslöser −20 dBFS |
|---|---|---|
| 0 % | 0,00 / 0,00 dB | – |
| 25 % | −6,41 / −6,72 dB (vorher 0,00) | – |
| 50 % | −9,68 / −9,89 dB (vorher −3,85) | −3,01 / −4,15 dB (vorher −0,30) |
| 75 % | −10,98 / −11,12 dB (vorher −9,01) | – |
| 100 % | −11,59 / −11,67 dB | −6,82 / −7,91 dB |

Die Kopplung mischt die Amplituden der beiden Kanäle, nicht ihre Pegel in dB: Der linke Kanal
hört `(1 − k)·links + k·max(links, rechts)`.

„Nur Mitte“ und „nur Seite“ (Band ohne Kanten, Schwelle −40 dB, 100:1, Bereich −12 dB), Pegel
des Wegs gegen den Eingang bei −30 / −20 / −10 dBFS:

| Fall | Vorbild | eigen |
|---|---|---|
| nur Mitte 100 %, Signal nur links: Mitte | −10,03 / −17,35 / −18,02 dB | −10,01 / −17,31 / −18,02 dB |
| nur Mitte 50 %, Signal nur links: Mitte | −13,45 / −18,01 / −18,02 dB | −13,40 / −18,00 / −18,02 dB |
| nur Seite 50 %, Signal nur links: Mitte | −8,96 / −10,09 / −10,09 dB | −8,95 / −10,09 / −10,09 dB (vorher −12,02 bei −10 dBFS) |
| nur Seite 50 %, Signal in der Mitte: Mitte | −1,77 / −3,94 / −4,07 dB | −1,77 / −3,93 / −4,07 dB (vorher 0,00) |
| nur Mitte, Signal in der Mitte; nur Seite 100 % | wie das eigene Gerät | höchstens 0,06 dB Abweichung |

Daraus (M): Der Detektor hört bei „nur Mitte“ mit dem Anteil `p` die Mischung
`(1 − p)·max(links, rechts) + p·|Mitte|` (wieder Amplituden), und der andere Anteil bekommt
die Pegeländerung linear anteilig, `(1 − p)·g + p`.

![Kopplung](bilder/kopplung.png)

## 10. Prüfungen zum Stand der dritten Reihe

Alle offline und stumm, mit `nice -n 19`, drei Build-Jobs und vier Test-Threads.

| Prüfung | Ergebnis |
|---|---|
| `cargo test -p osynth-modell -p osynth-geraete -p osynth-engine -p osynth-messplatz -p projektstand` | 790 bestanden, 0 fehlgeschlagen, 4 schon vorher mit `#[ignore]` markiert |
| ausgelassen | `sidechain_vst3::pro_c3_mit_sidechain` (osynth-engine): Der Test lädt Pro-C 3 über yabridge und zählte damit als FabFilter-Lauf |
| `cargo test -p osynth --lib --test eigen_multiband --test eigen_limiter --test eigen_kompressor --test eigen_werkzeug --test mixer_inserts` (Sandbox, eigener `OSYNTH_DEMO_ORDNER`) | 243 bestanden, 0 fehlgeschlagen |
| ohne Speicherreservierung im Audio-Pfad (`crates/osynth-geraete/tests/multiband_echtzeit.rs`) | bestanden |
| Blockgrößen 1 bis 4096, `NaN`/`Inf` auf einem und beiden Kanälen und der Sidechain (`tests/multiband.rs`) | bestanden |
| `cargo tree -p osynth -e normal \| grep -iE "x11\|xcb\|xlib"` | leer |

Rechenlast, sechs regelnde Bänder bei 48 kHz, ohne Überabtastung: 7 bis 10 % eines Kerns im
Modus „Dynamisch“, wie vor dem Umbau (grobe Messung; der Rechner war währenddessen durch
andere Builds ausgelastet, die Einzelwerte streuen um ein Drittel).
