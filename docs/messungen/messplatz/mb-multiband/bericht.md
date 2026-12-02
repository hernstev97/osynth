# Multiband-Dynamik gegen Pro-MB: Abgleichsbericht (OSY-61)

Stand: 02.12.2026. Vorbild: FabFilter Pro-MB als Windows-VST3 über yabridge, gemessen mit
`osynth-messplatz` (48 kHz, Blockgröße 512), offline und stumm. Eigenes Gerät: `eigen:multiband`
auf dem Branch `feat/osy-61-multiband-dsp`.

**Das Vorbild wurde zweimal geladen**, je ein Prozessstart mit `"halten": true`, beide Reihen
ohne Fehler: Reihe 1 mit 203 Fällen (zuvor mit `echo` trocken geprobt), Reihe 2 mit 22 Fällen
für die Messarten aus Paket M (zuvor mit dem eigenen Gerät geprobt, Abschnitt 8). Damit ist
das Budget von zwei Läufen aufgebraucht. Alles Weitere rechnet aus den gespeicherten Daten.

## Wie man es nachrechnet

```
python3 tools/messplatz/reihe_mb_multiband.py                    # schreibt die Reihen
target/release/osynth-messplatz reihe docs/messungen/messplatz/mb-multiband/eigen/reihe.json
python3 tools/messplatz/mb_multiband_abgleich.py abgleich        # Tabelle und Bilder
```

- `referenz/<fall>/promb/{daten,fall}.json`: die Messung des Vorbilds je Fall (Zahlen auf
  sieben Stellen gerundet), `referenz/reihe.json` die Reihe, `referenz/reglerwege.json` die
  Anzeige des Vorbilds zu jedem normiert gesetzten Regler.
- `eigen/reihe.json`: dieselben Fälle für das eigene Gerät. Seine Ergebnisse liegen unter
  `target/messplatz/mb-eigen` und nicht im Repo.
- [`abgleich.md`](abgleich.md): je Fall die größte Abweichung (194 Fälle), `abgleich.json`
  dasselbe als Daten.
- `referenz2/` und `eigen2/reihe.json`: die zweite Reihe (`tools/messplatz/reihe_mb_multiband2.py`).

Die Fälle: `n_` neutral (Summe der Bänder), `f_` Flanken über den Bandpegel, `k_` statische
Kennlinie, `s_` Sprungantwort, `h_` Obertöne, `l_` Latenz, `p_` Reglerwege (nur Vorbild).
Betrag und Phase gelten von 20 Hz bis 20 kHz.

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
| 24 dB/Okt, Pegel −12 / −6 / +6 / +12 dB | 0,01 | 0,01 | 0,00 |
| 24 dB/Okt, Pegel −30 dB | **0,70** | 0,01 | 0,00 |
| 36 und 48 dB/Okt, −12 dB | 0,01 | 0,02 | 0,00 |
| 12 dB/Okt, −12 dB | **0,32** | 0,00 | 0,00 |
| 18 dB/Okt, −12 dB | **0,44** | 0,00 | 0,00 |
| 6 dB/Okt, −12 dB | **1,54** | 0,00 | 0,00 |
| 12 dB/Okt unten, 48 oben, −12 dB | **3,20** | 0,00 | 0,00 |
| schmales Band 1000–1500 Hz, −12 dB | 0,33 | 0,00 | 0,00 |
| Band am unteren und oberen Rand | 0,00 | – | 0,00 |
| zwei Bänder nebeneinander, −6/−6 und −6/+6 dB | 0,02 | 0,00 | 0,02 |
| Solo | 0,04 | 1,46 (bei 21 Hz, 50 dB unter dem Band) | 0,04 |
| Stumm | **4,14** | 0,01 | 0,00 |

„Linear“ und „Minimal“ decken sich mit dem Vorbild. „Dynamisch“ deckt sich bei 24, 36 und
48 dB/Okt; die fett gesetzten Abweichungen sind in Abschnitt 7 erklärt.

![Dynamisch](bilder/flanken-dynamisch.png)
![Linear](bilder/flanken-linear.png)
![Minimal](bilder/flanken-minimal.png)
![Dynamisch, wo es abweicht](bilder/flanken-dynamisch-abweichung.png)
![Nebeneinander und Stumm](bilder/nebeneinander-und-stumm.png)

Gemessen und übernommen: Ein Band rechnet mindestens 0,8 Oktaven breit (1000–1500 Hz
eingestellt ergibt 1000–1741 Hz), und eine Grenze am Rand des Bereichs (30 Hz, 30 kHz) hat
keine Kante.

## 3. Statische Kennlinie

Ton 1 kHz im Band 200–2000 Hz, Schwelle −30 dB, −60 bis 0 dBFS in Schritten von 2 dB.
Größte Abweichung der Verstärkung am Ausgang:

| Fall | Abweichung |
|---|---|
| Kompression abwärts, Ratio 1,25 / 2 / 4 / 8 / 100, hartes Knie, Bereich −30 | 0,01 / 0,03 / 0,09 / 0,22 / 0,40 dB (jeweils bei 0 dBFS) |
| Knie 12 / 24 / 36 / 48 dB | 0,09 / 0,07 / 0,05 / 0,05 dB |
| Bereich −6 / −12 / −20 dB | 0,02 / 0,02 / 0,03 dB |
| Bereich −12 mit Knie 24 | 0,20 dB |
| Bereich −12 mit Ratio 100 | 0,04 dB |
| Kompression aufwärts, Bereich +6 / +12, mit Knie 24 | 0,02 / 0,03 / 0,04 dB |
| Expansion abwärts, Bereich −12; Ratio 1,25 | 0,03 / 0,01 dB |
| Expansion abwärts, Bereich −30 (Ratio 4, 100, Knie 24) | 0,44 dB (am Boden, siehe Abschnitt 7) |
| Expansion aufwärts, Ratio 1,25 / 4 / 100 | 0,01 / 0,02 / 0,05 dB |
| Modus Linear und Minimal, Ratio 4 | 0,02 dB |
| Mix 50 % | 0,01 dB |
| Mix 200 % | 1,99 dB (bei 0 dBFS, über 40 dB Absenkung, siehe Abschnitt 7) |
| Band ohne Kanten (30 Hz – 30 kHz) | 0,02 dB |
| schmales Band 800–1250 Hz | 0,15 dB |
| Ton am Bandrand: 2 / 3 / 4 kHz | 0,27 / 0,01 / 0,00 dB |

![Kompression](bilder/kennlinie-kompression.png)
![Aufwärts und Expansion](bilder/kennlinie-expansion-aufwaerts.png)

## 4. Zeitverhalten

Sprung −36 → −6 → −36 dBFS, 1 kHz, Schwelle −18 dB, 4:1, Lookahead 0. Je Fall Vorbild / eigen.
„Verlauf“ ist die größte Abweichung der Verstärkung über die ganze Messung, ohne die 10 ms um
die Sprünge (dort misst das Verfahren den Einschwinger der Bandfilter mit).

| Fall | Attack bis 63 % (ms) | Release bis 63 % (ms) | eingeschwungen (dB) | Verlauf (dB) |
|---|---|---|---|---|
| Attack 0 % | 0,48 / 1,00 | 158 / 173 | −7,77 / −7,79 | 0,37 |
| Attack 20 % | 0,83 / 1,31 | 169 / 173 | −7,77 / −7,79 | 0,10 |
| Attack 35 % | 3,94 / 4,44 | 169 / 173 | −7,77 / −7,79 | 0,10 |
| Attack 50 % | 15,9 / 16,2 | 169 / 173 | −7,77 / −7,78 | 0,10 |
| Attack 75 % | 80,0 / 78,3 | 169 / 173 | −7,77 / −7,77 | 0,09 |
| Attack 100 % | 244 / 237 | 171 / 172 | −7,61 / −7,63 | 0,09 |
| Release 0 % | 0,83 / 1,31 | 115 / 116 | −7,77 / −7,79 | 0,11 |
| Release 35 % | 0,83 / 1,31 | 262 / 267 | −7,77 / −7,79 | 0,09 |
| Release 50 % | 0,83 / 1,31 | 361 / 361 | −7,77 / −7,79 | 0,08 |
| Release 75 % | 0,83 / 1,31 | 845 / 890 | −7,80 / −7,79 | 0,21 |
| Release 50 % nach 20 ms Dauer | 0,84 / 1,32 | 240 / 268 | −7,92 / −7,88 | 0,68 |
| Band 30–200 Hz, Ton 100 Hz, 0 % | 3,66 / 8,42 | 118 / 122 | −7,78 / −7,79 | 0,60 |
| Band 3–20 kHz, Ton 6 kHz, 0 % | 0,15 / 0,24 | – | −7,59 / −7,96 | 0,39 |
| Band ohne Kanten | 0,44 / 0,79 | 165 / 169 | −9,00 / −9,02 | 0,18 |
| Expansion abwärts (Gate) | 0,50 / 0,90 | 199 / 164 | 0,00 / 0,00 | 1,65 |
| Kompression aufwärts | 0,45 / 0,99 | 206 / 172 | 0,00 / 0,00 | 1,76 |
| Modus Linear | 0,43 / 1,34 | 167 / 173 | −7,84 / −7,76 | 0,13 |
| Lookahead 5 ms | 0,27 / 0,36 | 171 / 173 | −7,77 / −7,79 | 0,44 |
| Lookahead 20 ms | (beginnt 20 ms vorher) | 177 / 173 | −7,77 / −7,79 | 0,55 |

Der Attack ist am schnellen Ende rund eine halbe Millisekunde langsamer als am Vorbild
(Abschnitt 7). Release, eingeschwungener Wert und die Reglerwege ab 35 % decken sich.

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

## 7. Was nicht angleichbar ist, mit Zahl und Grund

| Was | Abweichung | Grund |
|---|---|---|
| Dynamisch, Band mit zwei verschieden steilen Kanten | 3,2 dB bei 354 Hz (12 und 48 dB/Okt, −12 dB) | Das dynamische Filter ist nur für gleiche Flanken geschlossen lösbar. Zwei Stufen hintereinander überschwingen bei tiefer Absenkung (+1,4 dB gemessen). Es rechnet darum beide Kanten mit dem Mittel (hier 30 dB/Okt). „Linear“ und „Minimal“ halten beide Flanken exakt. **Offen**, siehe unten. |
| Dynamisch, Stumm | 4,1 dB bei 1375 Hz | Das Vorbild schaltet hier anders stumm als in seinen anderen Modi (Kante −9,1 statt −6,0 dB). Das eigene Gerät senkt in allen drei Modi gleich ab (wie das Vorbild in „Linear“ und „Minimal“). |
| Dynamisch, 6 dB/Okt | 1,5 dB in der Bandmitte | Das Ziel `(f/fc)^1` hat kein rationales Filter. Hier ein Filter erster Ordnung je Kante; das Vorbild weicht an dieser Stelle selbst 1,6 dB von seinem linearphasigen Modus ab. |
| Dynamisch, 18 dB/Okt (auch 30, 42) | 0,44 dB | Ungerade Flanken rechnen als Mittel der beiden geraden Nachbarn. |
| Dynamisch, 12 dB/Okt | 0,32 dB | Das eigene Filter trifft das gemeinsame Ziel exakt; das Vorbild weicht dort 0,29 dB von seinem eigenen Modus „Linear“ ab. |
| Dynamisch, Absenkung über 20 dB | 0,7 dB bei −30 dB Bandpegel, 0,44 dB am Boden des Gates, 2,0 dB bei Mix 200 % | wie oben: Das Vorbild senkt in der Bandmitte tiefer, als seine eigene Weiche es täte. Das eigene Filter folgt der Weiche. |
| Flanken stufenlos | 9 dB/Okt rechnet als 12: 1,7 dB | Gerechnet wird in Schritten von 6 dB/Okt; der Parameter selbst ist stufenlos (6 … 48), eine feinere Rechnung braucht also keine neue ID. |
| Attack am schnellen Ende | 0,48 / 1,00 ms (0 %), 0,83 / 1,31 ms (20 %) | Bandfilter und Hüllkurve des Detektors brauchen rund 0,8 ms. Der Lookahead (Vorgabe 1 ms) gleicht das aus. Tiefes Band (30–200 Hz): 3,7 / 8,4 ms. |
| Gate schließt, Kompression aufwärts regelt hoch | 199 / 164 ms und 206 / 172 ms | Das Vorbild ist unter der Schwelle rund 20 % langsamer als über ihr; hier gilt dieselbe Release-Zeit. |
| Release nach kurzer Spitze | 240 / 268 ms | Die Ladezeit des zweiten Release-Pols ist angenommen. |
| Lookahead, Form | nach der halben Zeit 65 % / 62 %, 5 ms vor dem Einsatz 92 % / 94 % | eigene Form (Mittelung über 80 % der Zeit, 20 % Vorhalt). |
| THD bei 1 kHz ohne Überabtastung | −141 / −124 dB | Welligkeit der Hüllkurve (±0,04 dB); unhörbar. |
| Latenz der Überabtastung | 34 / 39 und 40 / 45 Samples | eigene Halbbandfilter (100 dB Sperrdämpfung, Durchlass bis 20 kHz). |

**Am Vorbild nicht gemessen** (Abschnitt 8): externe Sidechain, freier Bereich der Erkennung,
Stereo-Kopplung und „nur Mitte“ bzw. „nur Seite“. Die zweite Reihe hat diese Regler gesetzt,
das Vorbild hat nicht darauf reagiert, weil sein Schalter „Expert Mode“ (ID 142) aus war; das
war ein Fehler in meiner Planung, den die Trockenprobe mit dem eigenen Gerät nicht zeigen
konnte. Diese Funktionen sind im eigenen Gerät gebaut und in
`crates/osynth-geraete/tests/multiband.rs` gegen ihre Beschreibung im Handbuch geprüft, aber
nicht gegen das Vorbild. Ein dritter Lauf (mit ID 142 = Enabled, sonst die Fälle der Reihe 2)
würde das nachholen; den muss Steven freigeben.

**Offen:** Im Modus „Dynamisch“ fehlt eine exakte Lösung für Bänder mit zwei verschieden
steilen Kanten. Sie braucht die Nullstellen eines Polynoms bis zum achten Grad im Takt der
Regelung, stetig verfolgt, damit die Filterabschnitte beim Regeln nicht springen. Das ist
machbar, war in diesem Paket aber nicht sauber zu Ende zu bringen.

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
| externe Sidechain, Auslöser 1 kHz | reagiert nicht (Expert Mode aus) | −10,2 dB, Attack 1,2 ms, Release 175 ms bis 63 % |
| freier Bereich 3–8 kHz, Auslöser 5 kHz / 700 Hz an der Sidechain | reagiert nicht | −9,8 dB / 0,0 dB |
| nur Mitte, Signal nur links: Mitte / Seite | −18,0 / −18,0 dB (wie voll gekoppelt) | −18,0 / −6,0 dB |
| nur Seite, Signal nur links: Mitte / Seite | −18,0 / −18,0 dB | −6,0 / −18,0 dB |

Ein Band regelt das Nachbarband nicht mit: 0,02 dB bei 12 dB Regelung, in allen drei Modi und
am Vorbild wie hier. Die Summe der solo gehörten Bänder ergibt in jedem Modus das Ganze; im
Modus „Dynamisch“ kommen die Solo-Bänder dafür aus der Weiche des Modus „Minimal“ (vorher
aus einzelnen Bandpässen: 0,115 dB Abweichung).

Die drei Fälle zur Stereo-Kopplung (Auslöser nur links, Messton auf beiden Kanälen) sagen
nichts aus: Die Messart wertet den Verlauf nur links aus, und ihre Kennzahl „rechts gegen
links“ enthält den Auslöser selbst. Sie stehen der Vollständigkeit halber in den Daten.
