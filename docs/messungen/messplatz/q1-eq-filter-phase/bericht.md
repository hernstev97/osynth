# Q1: Kanal-EQ gegen Pro-Q 4 – Bandformen, Phasenmodi, Charakter, Auto Gain

Stand 02.12.2026, Auftrag 0291, Paket Q1 (OSY-59, OSY-83, OSY-84). Branch
`feat/osy-59-eq-filter-phase`.

Gemessen mit dem Messplatz: FabFilter Pro-Q 4 (Windows-VST3 über yabridge) in **einer**
Messreihe mit gehaltenem Plugin (234 Fälle, ein Prozessstart, dazu sechs Fälle mit anderer
Abtastrate), danach der Kanal-EQ beliebig oft gegen die gespeicherten Daten. Abweichung heißt
immer Kanal-EQ minus Pro-Q 4 bis 20 kHz, wo beide Kurven über −60 dB liegen.

- Referenzdaten des Originals: [`referenz/`](referenz/) (je Fall `daten.json`, `fall.json`).
- Alle Fälle mit Zahlen: [`abgleich.tsv`](abgleich.tsv), Obertöne: [`obertoene.tsv`](obertoene.tsv).
- Nachstellen (lädt kein Plugin):
  `python3 tools/messplatz/reihe_q1_referenz.py eigen`, dann
  `target/release/osynth-messplatz reihe target/messplatz/q1/eigen/reihe.json`, dann
  `python3 tools/messplatz/q1_auswerten.py`. Die vollständigen Vergleiche je Fall liegen danach
  unter `target/messplatz/q1/vergleich/`.
- Der Kanal-EQ bekommt in allen Fällen das Q des Vorbilds mal 0,7071 (OSY-83).

## Ergebnis in einer Tabelle

| Gruppe | Fälle | größte Abweichung Betrag | größte Abweichung Phase |
|---|---:|---:|---:|
| Neue Bandformen in Natural Phase (Glocke, Kerbe, Bandpass mit 12 bis 96 dB/Okt in 12er-Schritten; Shelf, Hoch-, Tiefpass, Kipp-Shelf, flache Kippe, Allpass) | 106 | 0,02 dB (im Mittel 0,0006 dB) | 0,09° (ein Fall 18,8°, siehe 1.) |
| Steilwand (Brickwall) in Natural Phase | 9 | 0,09 dB (Tiefpass 1 kHz) bis 7,6 dB in der Flanke (Tiefpass 10 kHz) | 1,4° |
| Lineare Phase, alle fünf Auflösungen, 44,1 / 48 / 96 kHz | 32 | 0,008 dB | 0,00° |
| Natural Phase nahe der halben Abtastrate (Glocke 10 und 18 kHz, Tiefpass 18 kHz, Shelf 16 kHz) | 6 | 0,0001 dB | 0,002° |
| Ohne Latenz gegen „Zero Latency“ | 14 | wie im Befund vom 01.12.: gleich bis auf die Höhen, wo Zero Latency die Kurve verbiegt (Glocke 10 kHz 0,13 dB, Tiefpass 8 kHz 2,0 dB) | |
| Auto Gain | 26 | 0,19 dB im Ausgleich (im Mittel 0,09 dB) | |
| Charakter: 2. Harmonische von „Warm“ ohne Band, 50 Hz … 5 kHz, −36 … 0 dBFS | 24 Töne | 0,6 dB | im Bass 8° |
| Gain-Skalierung, Ausgang, Balance | 9 | 0,02 dB | |
| Zwischenflanken 18 und 30 dB/Okt bei Glocke, Kerbe, Bandpass; Bandpass mit 6 dB/Okt | 7 | **nicht nachgebaut**, siehe „Offen“ | |

Latenz: in allen Fällen dieselbe Zahl wie das Original (0 / 320 / 3072 / 5120 / 9216 / 17 408 /
66 560 Samples bei 44,1 und 48 kHz, 10 240 bei 96 kHz und „Mittel“). Ausnahme sind die
Charakter-Modi: Das Original meldet dort 3 Samples, der Kanal-EQ 0.

## 1. Bandformen

Das Original ist im Modus „Natural Phase“ bis 0,96 · halbe Abtastrate das analoge Filter, in
Betrag und Phase. Aus den Messungen dort sind die analogen Vorbilder abgelesen (Pole und
Nullstellen durch Anpassung an die komplexe Kurve) und als Soll-Kurven übernommen
(`bausteine/filter.rs`, `Vorgabe::analog`). Der Test `eq_formen.rs` hält die Soll-Kurven gegen
52 Referenzfälle.

| Form | Was das Original tut (gemessen) | Abweichung Kanal-EQ |
|---|---|---:|
| Glocke mit Flanke 24 … 96 dB/Okt | Butterworth-Shelf der Ordnung Flanke/12 mit dem vollen Gain, auf die Bandfrequenz transformiert (`p = Q·(s + 1/s)`). Flache Kuppe, steile Seiten. 12 dB/Okt ist die gewohnte Glocke. | 0,0002 … 0,0007 dB |
| Kerbe mit Flanke | Butterworth-Tiefpass der Ordnung Flanke/12 in `p = 1/(Q·(s + 1/s))` | 0,0003 dB |
| Bandpass mit Flanke | derselbe Tiefpass in `p = Q·(s + 1/s)` | 0,0016 dB (96 dB/Okt) |
| Shelf, Q | Q wirkt nur auf das schärfste Teilfilter: Güte = Butterworth · (angezeigtes Q)^0,4698. Der ganze Reglerweg 0,025 … 40 ändert die Güte um den Faktor 5,66 in jede Richtung. | 0,0001 dB |
| Hoch- und Tiefpass, Q ab 24 dB/Okt | Q wirkt nur auf das schärfste Teilfilter (Güte = Butterworth · angezeigtes Q); an der Eckfrequenz derselbe Pegel wie bisher, daneben eine andere Kurve | 0,007 dB (48 dB/Okt, Q 4) |
| Kipp-Shelf (Tilt Shelf), 6 … 96 dB/Okt | Höhen-Shelf mit dem doppelten Gain, um −Gain verschoben; Q wie beim Shelf | 0,0000 dB (12 dB/Okt) … 0,006 dB (96) |
| Flache Kippe (Flat Tilt) | sechs Paare aus Nullstelle und Pol im Abstand von 2,5 Oktaven bei **festen** Frequenzen (8,4 Hz … 48,7 kHz), Gain/5 dB je Oktave; die Bandfrequenz verschiebt nur den Pegel; Q und Flanke wirken nicht | 0,0000 dB |
| Allpass, 6 … 96 dB/Okt | Ordnung Flanke/6, Pole nach Butterworth, Q auf dem schärfsten Teilfilter; ändert nur die Phase; in Linear Phase wirkt er nicht | Betrag 0,0002 dB, Phase 0,09° |
| Steilwand (Brickwall) | elliptisches Filter 12. Ordnung, 0,025 dB Welligkeit, 90 dB Sperrdämpfung, Durchlasskante bei der Bandfrequenz; Q wirkt nicht | siehe unten |

![Glocke 24 dB/Okt](bilder/glocke_1000hz_+6db_q1_24dbokt_np_betrag.svg)
![Glocke 96 dB/Okt, Q 4](bilder/glocke_1000hz_+6db_q4_96dbokt_np_betrag.svg)
![Kerbe 48 dB/Okt](bilder/kerbe_1000hz_q1_48dbokt_np_betrag.svg)
![Bandpass 96 dB/Okt](bilder/bandpass_1000hz_q1_96dbokt_np_betrag.svg)
![Tiefen-Shelf 24 dB/Okt, Q 4](bilder/tiefenshelf_1000hz_+6db_q4_24dbokt_np_betrag.svg)
![Hochpass 48 dB/Okt, Q 4](bilder/hochpass_1000hz_q4_48dbokt_np_betrag.svg)
![Kipp-Shelf 12 dB/Okt](bilder/kippshelf_1000hz_+6db_q1_12dbokt_np_betrag.svg)
![Flache Kippe](bilder/flachkippe_1000hz_+6db_q1_12dbokt_np_betrag.svg)
![Allpass 24 dB/Okt, Phase](bilder/allpass_1000hz_q1_24dbokt_np_phase.svg)

Ein Ausreißer in der Phase: Hochpass 1 kHz mit 96 dB/Okt, 18,8° bei 19,9 kHz. Dort weicht das
**Original** in Natural Phase vom analogen Filter ab (der Kanal-EQ liegt auf dem Soll); der
Betrag stimmt auf 0,02 dB.

### OSY-84: die Kippe

Die bisherige „Kippe“ ist das Kipp-Shelf des Originals mit **6 dB/Okt** (Soll deckungsgleich,
im Test geprüft). Das Original steht in der Werkseinstellung auf 12 dB/Okt, daher die
1,87 dB Unterschied im Befund vom 01.12. Die Kippe bleibt (alter Name im Projekt, klanggleich);
neu ist „Kipp-Shelf“ mit wählbarer Flanke.

### Steilwand

| Fall | Durchlassbereich | Flanke bis −60 dB |
|---|---:|---:|
| Tiefpass 1 kHz, Natural Phase | 0,02 dB | 0,09 dB |
| Hochpass 1 kHz, Natural Phase | 0,02 dB | 0,43 dB |
| Hochpass 60 Hz, Natural Phase | 0,001 dB | 0,001 dB |
| Tiefpass 1 kHz und 10 kHz, Linear Phase | 0,0004 dB | 0,0004 dB |
| Tiefpass 10 kHz, Natural Phase, 48 kHz | 0,03 dB | **7,6 dB** bei 10,85 kHz |
| Tiefpass 8 kHz, Natural Phase, 44,1 / 96 kHz | 0,03 dB | 2,5 / 1,1 dB |

![Steilwand Tiefpass 1 kHz](bilder/tiefpass_1000hz_q1_steilwand_np_betrag.svg)
![Steilwand Tiefpass 10 kHz](bilder/tiefpass_10000hz_q1_steilwand_np_betrag.svg)

Die Flanke fällt 90 dB innerhalb von 16 % der Frequenz. Nahe der halben Abtastrate sitzt die
digitale Flanke des Kanal-EQ ein halbes Prozent neben der analogen (einige Nullstellen des
Vorbilds liegen über der halben Abtastrate); in dB ist das in der Flanke viel, im
Durchlassbereich und im Sperrbereich nichts. Der Korrekturkern der Natürlichen Phase ist für
so steile Kurven zu kurz. In Linear Phase deckt sich die Steilwand auf 0,0004 dB.

## 2. Q-Zählung (OSY-83)

Bestätigt für **alle** Arten, auch die neuen: angezeigtes Q des Originals = inneres Q · √2.
Im Modell gibt es dafür `EqGueteZaehlung` (eigene Zählung / wie das Vorbild) mit Umrechnung in
beide Richtungen und Text; innen (Projekt, Parameter, DSP) ändert sich nichts. Die Oberfläche
muss die Wahl noch anbieten.

## 3. Phasenmodi

| Modus | Latenz 48 kHz | Betrag gegen Original | Phase gegen Original |
|---|---:|---:|---:|
| Ohne Latenz (Zero Latency) | 0 | bis 5 kHz gleich; darüber liegt der Kanal-EQ auf dem analogen Soll, das Original nicht | |
| Natürliche Phase | 320 | 0,0001 dB (ohne Steilwand) | 0,002° |
| Lineare Phase Niedrig / Mittel / Hoch / Sehr hoch / Maximal | 3072 / 5120 / 9216 / 17 408 / 66 560 | 0,008 dB | 0,00° |

![Glocke 10 kHz, Natürliche Phase, Phase](bilder/glocke_10000hz_+6db_q1_12dbokt_np_phase.svg)
![Glocke 18 kHz, Natürliche Phase](bilder/glocke_18000hz_+6db_q1_12dbokt_np_betrag.svg)
![Glocke 100 Hz, Lineare Phase Niedrig](bilder/glocke_100hz_+12db_q4_12dbokt_lp_low_betrag.svg)
![Hochpass 30 Hz, Lineare Phase Mittel](bilder/hochpass_30hz_q1_48dbokt_lp_medium_betrag.svg)

**Worin sich „Ohne Latenz“ und „Natürliche Phase“ unterscheiden:** im Betrag nicht (beide
folgen dem analogen Filter bis kurz vor die halbe Abtastrate). Ohne Latenz ist die Phase die
eines digitalen minimalphasigen Filters und weicht zu den Höhen hin ab: Glocke 10 kHz bei
48 kHz 4,9° bei 15 kHz und 11,8° bei 20 kHz neben dem analogen Filter. Die Natürliche Phase
legt dahinter einen kurzen Korrekturkern (`H_analog / H_digital`, 513 Abgriffe) und trifft
damit auch die Phase: 0,00° bis 22 kHz, wie das Original.

**Lineare Phase, so rechnet das Original (gemessen):** Der Kern ist die nullphasige
Impulsantwort des Betrags der analogen Kurve, an genau so vielen Frequenzen abgetastet, wie
der Kern lang ist, mit einem Hann-Fenster der halben Länge 2048 / 4096 / 8192 / 16 384 /
65 536 Samples; dazu 1024 Samples Blocklänge. Der Kanal-EQ rechnet genau so. Die
Impulsantworten beider Geräte unterscheiden sich um −138 bis −173 dB zur Spitze.

### Vor-Echo (aus der Impulsantwort, von Hand)

Größter Betrag vor der Spitze, bezogen auf die Spitze, in vier Abständen (Samples vor der
Spitze); dazu die Energie vor der Spitze.

| Fall | Gerät | Energie davor | 1…8 | 9…64 | 65…512 | 513…4096 |
|---|---|---:|---:|---:|---:|---:|
| Glocke 10 kHz +6 dB, Natürliche Phase | Original | −21,7 dB | −24 | −41 | −90 | |
| | Kanal-EQ | −21,8 dB | −24 | −41 | −78 | |
| Höhen-Shelf 16 kHz +6 dB, Natürliche Phase | Original | −16,0 dB | −18 | −36 | −83 | |
| | Kanal-EQ | −16,3 dB | −18 | −37 | −80 | |
| Tiefpass 8 kHz 24 dB/Okt, Natürliche Phase | Original | −45,7 dB | −45 | −63 | −105 | |
| | Kanal-EQ | −46,4 dB | −45 | −69 | −100 | |
| Glocke 1 kHz +6 dB, Lineare Phase (jede Auflösung) | beide | −18,6 dB | −24 | −35 | −73 | −171 / −175 |
| Glocke 100 Hz +12 dB Q 4, Lineare Phase Niedrig | beide | −25,4 dB | −46 | −46 | −50 | −57 |
| Glocke 100 Hz +12 dB Q 4, Lineare Phase Maximal | beide | −24,6 dB | −46 | −46 | −50 | −55 |
| Hochpass 30 Hz 48 dB/Okt, Lineare Phase Mittel | beide | −32,9 dB | −59 | −59 | −59 | −65 |
| Steilwand 10 kHz, Lineare Phase Mittel | beide | −5,5 dB | −3 | −25 | −44 | −128 |

In der Natürlichen Phase schwingt der Kanal-EQ 65 bis 512 Samples vor der Spitze etwas mehr
vor als das Original (−78 statt −90 dB), davor gleich. In der Linearen Phase ist das Vor-Echo
dasselbe.

### Umschalten, Fahrten, dynamische Bänder

- Der Modus bestimmt die Latenz. Sie steht für ein Gerät fest; wechselt der Modus im Projekt,
  meldet `osynth_geraete::latenz` die neue Zahl, und die Engine baut den Graphen neu (sie
  blendet dabei aus, wartet die Latenz ab und blendet ein). Umgehen bleibt latenzgleich.
- Fahrten: Ohne Latenz und in Natürlicher Phase folgen die Filter sofort; der Korrekturkern
  wird in wenigen Millisekunden nachgebaut und überblendet. In Linearer Phase entsteht bei
  jeder Änderung ein neuer Kern (Bau in Scheiben im Audio-Thread, rund 50 ms bei „Mittel“,
  0,5 s bei „Maximal“), alt und neu werden über einen Block überblendet. Kein Knacken
  (Test `fahrten_und_umschalten_ohne_knacken`).
- Dynamische Bänder wirken in jedem Modus (Naht siehe Abschlussbericht); in Linearer Phase
  folgt der Versatz mit der Dauer eines Kernbaus.

## 4. Charakter

Am Original gemessen (Obertöne bei 50, 100, 1000, 5000 Hz, −36 … 0 dBFS, ohne Band und mit
Bändern). Eigene Namen: **Sauber, Dezent, Warm** (Clean, Subtle, Warm).

| | Original | Kanal-EQ |
|---|---|---|
| Sauber | Klirr unter −170 dB | bitgleich wie ohne die Stufe |
| Dezent, bis −6 dBFS | nichts über −110 dBc, Pegel +0,011 dB, Rauschen −105 dBFS | bitgleich (kein Zusatz, kein Rauschen) |
| Dezent, 0 dBFS, 50 / 100 Hz | H2 −46 / −45, H3 −43 / −45, H4 −50 / −48, H5 −49 / −51 dBc | H2 −50, H3 −50, H4 −51, H5 −51 dBc |
| Dezent, 0 dBFS, 1 kHz / 5 kHz | −92 dBc / nichts | −85 dBc / nichts |
| Warm, H2 bei 1 kHz, 0 / −12 / −36 dBFS | −27,9 / −39,9 / −63,9 dBc | −27,3 / −39,3 / −63,3 dBc |
| Warm, H2 bei 50 / 100 / 5000 Hz, 0 dBFS | −22,1 / −21,9 / −28,5 dBc | −22,1 / −22,4 / −28,0 dBc |
| Warm, Phasenlage der H2 im Bass | +91° / +83° | +84° / +75° |
| Warm, Pegel | +0,55 dB | +0,55 dB |
| Warm, H3 bei 51 Hz, 0 dBFS | −75,5 dBc | −74,9 dBc |
| Latenz | 3 Samples | 0 |
| Rauschen (Rest ohne Obertöne) | −105 dBFS | keines (−149 dB) |
| Aliasing laut Messplatz, Warm, 1 kHz / 5 kHz bei 0 dBFS | −119 / −107 dBc | −130 / −167 dBc |
| Warm mit Glocke 100 Hz +12 dB, Ton 100 Hz, Ausgang +0,5 / +6,5 / +12,5 dBFS: H2 | −20 / −24 / −26 dBc | −22 / −14 / −18 dBc |
| dasselbe: H3 | −41 / −18 / −11 dBc | −75 / −22 / −12 dBc |
| dasselbe: Pegel des Grundtons gegen +12,5 dB | −0,1 / −1,8 / −5,9 dB | 0,0 / −1,3 / −6,0 dB |

Gebaut ist: ein Sättiger (Knie-Clipper mit versetztem Arbeitspunkt hinter einem Filter, das
die Höhen schwächer sieht, vierfach überabgetastet mit ADAA) und für „Warm“ das Quadrat des
Signals mit angehobenem Bass. Gerechnet wird nur der Zusatz und zum Signal addiert.

Was **nicht** stimmt und warum:

- Das Original rauscht in beiden Modi mit rund −105 dBFS. Nicht nachgebaut (bewusst).
- Beim Original sättigen offenbar einzelne Bänder früher als der Ausgang: Mit einer Glocke
  100 Hz +12 dB hat „Warm“ bei +0,5 dBFS am Ausgang −41 dBc H3, ohne Band bei demselben
  Pegel unter −150 dBc. Der Kanal-EQ sättigt nur nach dem Pegel hinter den Bändern
  (dort −75 dBc). Weit über der Vollaussteuerung liegt die 2. Harmonische des Kanal-EQ
  8 bis 10 dB über der des Originals (Tabelle).
- **Sättigung in den Höhen über der Vollaussteuerung ist falsch.** „Dezent“, Ton 5 kHz mit
  +6 dBFS am Ausgang (Höhen-Shelf +12 dB): Original H3 −33 dBc und Pegel −0,3 dB; Kanal-EQ
  H3 −17 dBc und Pegel **+0,65 dB**. Grund: Der Zusatz läuft durch die Halbbandfilter der
  Überabtastung und kommt rund 3 Samples später als das trockene Signal; im Bass ist das
  nichts, bei 5 kHz sind es 130° Phase, und der Anteil, der den Grundton absenken soll,
  addiert sich schief. Das Original verzögert dafür den trockenen Weg und meldet 3 Samples
  Latenz. Der Ausweg hier ist derselbe (Latenz 3 in „Dezent“ und „Warm“, der Wechsel von und
  zu „Sauber“ ändert dann die Latenz); nicht mehr gebaut. Bis zur Vollaussteuerung und im
  Bass stimmt die Stufe (Tabelle).
- Die Phasenlage der Obertöne stimmt im Bass; bei 1 und 5 kHz liegt sie beim Kanal-EQ aus
  demselben Grund später.

## 5. Auto Gain und Gain-Skalierung

**Gain-Skalierung:** 0 … 200 % wie das Original, multipliziert den Gain in dB (200 % von
+6 dB ist die Kurve von +12 dB, auch bei Kipp-Shelf und flacher Kippe). Abweichung 0,02 dB.

**Auto Gain:** Das Original misst nichts, es rechnet aus den Einstellungen. An 25
Einstellungen gemessen passt mit höchstens 0,13 dB Rest (im Mittel 0,04 dB): Der Ausgleich
ist der Kehrwert des **Mittelwerts des Betrags** (linear, nicht der Leistung) der Kurve aller
Bänder, gleichmäßig über den Logarithmus der Frequenz von 38,6 Hz bis 13,6 kHz. Die
Gain-Skalierung zählt mit, der Phasenmodus nicht. So ist es gebaut.

| Einstellung | Ausgleich Original | Ausgleich Kanal-EQ |
|---|---:|---:|
| Glocke 1 kHz +12 dB, Q 1 | −4,20 dB | −4,14 dB |
| Glocke 1 kHz +6 dB, Q 1 (und +12 dB bei 50 % Skalierung) | −1,84 dB | −1,81 dB |
| Glocke 1 kHz −12 dB, Q 1 | +2,65 dB | +2,60 dB |
| Glocke 1 kHz +12 dB, Q 4 | −1,52 dB | −1,49 dB |
| Hochpass 1 kHz, 24 dB/Okt | +6,28 dB | +6,47 dB |
| Hochpass 100 Hz, 24 dB/Okt | +1,13 dB | +1,28 dB |
| Bandpass 1 kHz, Q 1 | +7,50 dB | +7,61 dB |
| Tiefen-Shelf 1 kHz +12 dB | −8,05 dB | −8,16 dB |
| flache Kippe +6 dB | −0,05 dB | +0,06 dB |

![Auto Gain, Glocke +12 dB](bilder/glocke_1000hz_+12db_q1_12dbokt_zl_autogain_betrag.svg)

## 6. Ausgang

Balance wie das Original (die abgewandte Seite fällt linear: halb nach links ist rechts
−6,02 dB), wahlweise Links/Rechts oder Mitte/Seite; Polarität drehen. Der Ausgangspegel
bleibt bei −36 … +36 dB (das Original geht bis −∞).

## Rechenzeit

Acht Bänder, 48 kHz, Blöcke von 512 Samples, Median je Block (Rechner nebenher belastet):

| Modus | Median | Maximum |
|---|---:|---:|
| Ohne Latenz | 36 µs (0,34 %) | 75 µs |
| Natürliche Phase | 78 µs (0,73 %) | 109 µs |
| Lineare Phase, Mittel | 117 µs (1,1 %) | 366 µs |
| Lineare Phase, Maximal | 191 µs (1,8 %) | 446 µs |
| Ohne Latenz, Charakter Warm | 102 µs (0,96 %) | 184 µs |

Pro-Q 4 über die Wine-Brücke: 30 µs (Zero Latency), 100 µs (Natural Phase), 50 … 140 µs
(Linear Phase).

Speicher je Gerät im Modus Lineare Phase: rund 2 MB (Mittel) bis 30 MB (Maximal bei 48 kHz;
bei 96 kHz das Doppelte), beim Anlegen reserviert.

## Offen

1. **Zwischenflanken bei Glocke, Kerbe, Bandpass.** Das Original kann jede Flanke; bei diesen
   drei Arten folgen die Stufen zwischen den 12er-Schritten einer Regel, die vom Gain abhängt
   (Glocke 18 dB/Okt: Shelf zweiter Ordnung mit Güte 0,590 bei +6 dB und 0,578 bei +12 dB).
   Nicht entschlüsselt. Der Kanal-EQ bietet für diese Arten 12, 24, 36, 48, 72, 96 dB/Okt; mit
   18 dB/Okt rechnet er wie mit 12 (Abweichung dann 0,43 dB bei +6 dB, 0,89 dB bei +12 dB,
   3,0 dB an Kerbe und Bandpass). Bandpass unter 12 dB/Okt gibt es nicht.
2. **Beliebige Flanken** (z. B. 30 dB/Okt bei Hoch- und Tiefpass: am Original ein
   Butterworth-Filter fünfter Ordnung). Die Bausteine können jede ganze Ordnung; das Modell
   bietet die acht Stufen 6 … 96.
3. **Steilwand nahe der halben Abtastrate** in Natürlicher Phase und ohne Latenz: Flanke bis
   7,6 dB neben dem Original (siehe 1.).
4. **Charakter:** Sättigung in den Höhen über der Vollaussteuerung (falscher Pegel, siehe 4.;
   Ausweg: 3 Samples Latenz wie das Original), Sättigung einzelner Bänder, Rauschen.
5. **Gain-Q-Kopplung** des Originals (ein Schalter, kein Parameter): nicht gemessen.
