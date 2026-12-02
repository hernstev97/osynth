# Q1: Kanal-EQ gegen Pro-Q 4 – Bandformen, Phasenmodi, Charakter, Auto Gain

Stand 02.12.2026, Auftrag 0291, Paket Q1 (OSY-59, OSY-83, OSY-84). Branch
`feat/osy-59-eq-filter-phase`. Nachgeführt nach dem zweiten Schritt (Charakter mit 3 Samples
Latenz, Zwischenflanken, Steilwand ohne Latenz, Vor-Echo mit der neuen Messart, zweiter und
letzter Messlauf am Original) und nach dem **dritten Schritt** (Charakter sauber, Steilwand in
Natürlicher Phase, Vor-Echo der Natürlichen Phase; ohne weiteren Lauf am Original, nur gegen
die gespeicherten Daten) und nach dem **vierten Schritt** (viele Bänder auf gemischten
Kanalwegen in Natürlicher Phase, Abschnitt 7).

Gemessen mit dem Messplatz: FabFilter Pro-Q 4 (Windows-VST3 über yabridge) in **zwei**
Messreihen mit gehaltenem Plugin (234 Fälle, dazu sechs mit anderer Abtastrate; im zweiten
Schritt 102 Fälle), danach der Kanal-EQ beliebig oft gegen die gespeicherten Daten. Abweichung heißt
immer Kanal-EQ minus Pro-Q 4 bis 20 kHz, wo beide Kurven über −60 dB liegen.

- Referenzdaten des Originals: [`referenz/`](referenz/) und [`referenz2/`](referenz2/) (je Fall
  `daten.json`, `fall.json`).
- Alle Fälle mit Zahlen: [`abgleich.tsv`](abgleich.tsv), [`abgleich2.tsv`](abgleich2.tsv);
  Obertöne: [`obertoene.tsv`](obertoene.tsv), [`obertoene2.tsv`](obertoene2.tsv); Vor-Echo:
  [`vorecho.tsv`](vorecho.tsv); Aliasing: [`aliasprofil.tsv`](aliasprofil.tsv).
- Nachstellen (lädt kein Plugin):
  `python3 tools/messplatz/reihe_q1_referenz.py eigen` (und `eigen2`), dann
  `target/release/osynth-messplatz reihe target/messplatz/q1/eigen/reihe.json` (und `eigen2`), dann
  `python3 tools/messplatz/q1_auswerten.py`. Die vollständigen Vergleiche je Fall liegen danach
  unter `target/messplatz/q1/vergleich/`.
- Der Kanal-EQ bekommt in allen Fällen das Q des Vorbilds mal 0,7071 (OSY-83).

## Ergebnis in einer Tabelle

| Gruppe | Fälle | größte Abweichung Betrag | größte Abweichung Phase |
|---|---:|---:|---:|
| Neue Bandformen in Natural Phase (Glocke, Kerbe, Bandpass mit 12 bis 96 dB/Okt in 12er-Schritten; Shelf, Hoch-, Tiefpass, Kipp-Shelf, flache Kippe, Allpass) | 106 | 0,02 dB (im Mittel 0,0006 dB) | 0,09° (ein Fall 18,8°, siehe 1.) |
| Steilwand (Brickwall) ohne Latenz, Tiefpass 1 / 5 / 10 / 14 / 18 kHz | 5 | 0,0007 dB | 0,005° |
| Steilwand in Natural Phase | 12 | 0,8 dB in der Flanke (5 und 14 kHz, 8 kHz bei 96 kHz), sonst bis 0,35 dB; vor dem dritten Schritt 14,5 dB (18 kHz), siehe 1. | 3° (Hochpass 10 kHz), sonst 0,7° |
| Zwischenflanken: Glocke, Kerbe, Bandpass mit 18 dB/Okt, Bandpass mit 6 dB/Okt | 26 | 0,001 dB | 0,6° (Bandpass 6 dB/Okt, Q 4), sonst 0,004° |
| Kanalwege (Band auf Mitte, Seite, Links; Balance Mitte/Seite), beide Ausgänge | 12 | 0,008 dB bis 5 kHz (darüber der bekannte Unterschied zu Zero Latency) | |
| Vor-Echo, Lineare Phase, fünf Auflösungen, fünf Filter (Messart „vorecho“) | 25 | Energie vor der Latenz und Vorschwingen bis −60 / −100 dB gleich | |
| Vor-Echo, Natürliche Phase, fünf Filter | 5 | Energie vor der Latenz 0,01 bis 0,23 dB neben dem Original; Vorschwingen bis −100 dB gleich lang oder kürzer (siehe 3.) | |
| Lineare Phase, alle fünf Auflösungen, 44,1 / 48 / 96 kHz | 32 | 0,008 dB | 0,00° |
| Natural Phase nahe der halben Abtastrate (Glocke 10 und 18 kHz, Tiefpass 18 kHz, Shelf 16 kHz) | 6 | 0,0001 dB | 0,002° |
| Ohne Latenz gegen „Zero Latency“ | 14 | wie im Befund vom 01.12.: gleich bis auf die Höhen, wo Zero Latency die Kurve verbiegt (Glocke 10 kHz 0,13 dB, Tiefpass 8 kHz 2,0 dB) | |
| Auto Gain | 26 | 0,19 dB im Ausgleich (im Mittel 0,09 dB) | |
| Charakter: 2. Harmonische von „Warm“ ohne Band, 50 Hz … 10 kHz, −36 … 0 dBFS | 24 Töne | 0,6 dB | im Bass 8° |
| Charakter: Pegelreihen „Dezent“ und „Warm“ bis +6,5 dBFS am Ausgang, 51 Hz … 10 kHz | 200 Töne | Pegel 0,3 dB (51 Hz), sonst 0,18 dB; 2. Harmonische bis 7 dB (51 Hz), sonst bis 5 dB; 3. bis 3,6 dB | |
| Charakter: Aliasing, schlechteste Frequenz bei 0 dBFS, „Dezent“ / „Warm“ | 58 Punkte | −91,8 / −89,8 dBc (Original −90,8 / −31,6 dBc) | |
| Gain-Skalierung, Ausgang, Balance | 9 | 0,02 dB | |
| Zwischenflanken außerhalb der Stufen des Modells (15, 21, 27, 30, 42, 54 dB/Okt; Bandpass 3 und 9) | 17 | nicht im Modell, Regel für die Glocke bekannt, siehe 1. | |

Latenz: in allen Fällen dieselbe Zahl wie das Original (0 / 320 / 3072 / 5120 / 9216 / 17 408 /
66 560 Samples bei 44,1 und 48 kHz, 10 240 bei 96 kHz und „Mittel“; mit „Dezent“ oder „Warm“
3 Samples dazu).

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

### Zwischenflanken (zweiter Messlauf)

Entschlüsselt und gebaut:

- **Glocke mit 18 dB/Okt:** ein Shelf zweiter Ordnung mit den Radien g^(±1/4), auf die
  Bandfrequenz transformiert, dessen Dämpfung vom Gain abhängt: d² = 2·√2·cosh(ln(g)/4). An
  17 Gains von −24 bis +30 dB und drei Q gemessen, Abweichung höchstens 0,0007 dB. (Allgemein
  zwischen 12 und 24 dB/Okt, mit M = Flanke/12: d² = 2^(3−M)·cosh(ln(g)·√((2−M)/8)); an 13,5
  bis 22,5 dB/Okt geprüft, 0,002 dB.)
- **Kerbe und Bandpass mit 18 dB/Okt:** Tiefpass der Ordnung 1,5,
  (1 + p/√2) / (p² + √3·p + 1), in p = 1/(Q·(s + 1/s)) bzw. p = Q·(s + 1/s). 0,001 dB.
- **Bandpass mit 6 dB/Okt:** Tiefpass der Ordnung 0,5 als Leiter aus Polen im Abstand von
  2,5 Oktaven mit Nullstellen beim 2,3714-fachen. Betrag 0,001 dB; Phase bis 0,6° (Q 4, weit
  neben der Bandfrequenz), weil das Ende der Leiter des Originals nicht genau bekannt ist.

Das Modell bietet damit für Glocke und Kerbe 12, 18, 24, 36, 48, 72, 96 dB/Okt, für den
Bandpass dazu 6. Zwischen 24 und 36 dB/Okt ist die Regel ebenfalls gemessen (30 dB/Okt: ein
Polpaar mit dem Butterworth-Winkel der Ordnung 2,5 und dem Gain-Anteil 2/2,5, dazu ein
reeller Pol mit dem Anteil 0,5/2,5), aber nicht gebaut, weil das Modell diese Stufen nicht hat.

![Glocke 18 dB/Okt, +24 dB](bilder/glocke_1000hz_+24db_q1_18dbokt_np_betrag.svg)
![Kerbe 18 dB/Okt, Q 4](bilder/kerbe_1000hz_q4_18dbokt_np_betrag.svg)
![Bandpass 6 dB/Okt, Q 4](bilder/bandpass_1000hz_q4_6dbokt_np_betrag.svg)

### Steilwand

Der zweite Messlauf zeigt: Das Original rechnet die Steilwand **ohne Latenz als digitales
elliptisches Filter** (bilineare Transformation, an der Bandfrequenz vorverzerrt). Die Flanke
rückt deshalb nahe der halben Abtastrate zusammen; bei 18 kHz liegt −40 dB bei 18,39 kHz, das
skalierte analoge Filter hätte dort 19,39 kHz. Der Kanal-EQ rechnet ohne Latenz jetzt genauso:

| Tiefpass, ohne Latenz | Abweichung vom Original (Zero Latency) |
|---|---:|
| 1 / 5 / 10 kHz | 0,0002 / 0,0003 / 0,0003 dB |
| 14 / 18 kHz | 0,0006 / 0,0007 dB |

In **Linear Phase** nimmt das Original den Betrag des analogen Filters (Kanal-EQ: 0,0004 dB).

In **Natural Phase** liegt das Original dazwischen: der −3-dB-Punkt wie beim analogen Filter,
die tiefe Flanke nahe der bilinearen (bei 18 kHz −40 dB bei 18,61 kHz, −80 dB bei 18,68 kHz).

**Was das Original dort tut (dritter Schritt, aus den gespeicherten Messungen abgelesen):**
Teilt man seine Antwort in Natural Phase durch die seines Filters ohne Latenz, bleibt seine
Korrektur übrig. Sie folgt genau dem Verhältnis „analoges Filter durch bilineares Filter“, aber
nur bis kurz vor die erste Sperrnullstelle des bilinearen Filters; dort wächst das Verhältnis
über alle Grenzen, denn eine endliche Korrektur verschiebt keine Nullstelle. Ab da hält das
Original Betrag und Phase der Korrektur fest:

| Eckfrequenz (48 kHz) | Haltewert der Korrektur | ab | erste Nullstelle |
|---|---:|---:|---:|
| 10 kHz (Tief- und Hochpass) | 16,5 dB | 10 688 Hz | 10 988 Hz |
| 14 kHz | 31,4 dB | 14 719 Hz | 14 955 Hz |
| 18 kHz | 32,55 dB | 18 375 Hz | 18 682 Hz |
| 20 kHz | 34,2 dB | 20 250 Hz | 20 477 Hz |
| 8 kHz bei 44,1 kHz | 17,1 dB | 8699 Hz | 8864 Hz |

Die Haltepunkte sitzen auf einem Raster von 1/512 der Abtastrate (93,75 Hz); nach welcher Regel
das Original den Rasterpunkt wählt, ist aus den fünf Stützstellen nicht eindeutig abzulesen.
Sein Haltewert muss deshalb beim Durchfahren der Eckfrequenz um einige dB springen (bei
18 kHz sind es 8,5 dB je Rasterpunkt). Beim Hochpass korrigiert es unter dem Haltepunkt gar
nicht mehr; beim Tiefpass hält es bis zur halben Abtastrate und hebt damit seinen Sperrbereich
von −90 auf −56 … −59 dB (14 bis 20 kHz).

**Gebaut:** Die Korrektur folgt dem Verhältnis, bis ihr Betrag den Haltewert erreicht, und hält
ihn bis zur ersten Sperrnullstelle. Der Haltewert ist eine stetige Funktion der Eckfrequenz
relativ zur halben Abtastrate (geradlinig durch die Stützstellen: 17,1 dB bis 0,363, 16,5 dB
bei 0,417, 31,4 dB bei 0,583, 32,55 dB bei 0,75, 34,2 dB ab 0,833), **ohne** das Raster des
Originals: keine Sprünge (Test fährt die Eckfrequenz in 20-Hz-Schritten). Hinter der ersten
Nullstelle läuft die Korrektur aus; der Sperrbereich bleibt mit −60 … −90 dB tiefer als beim
Original. (M) die Stützstellen, (A) der Verlauf dazwischen und unter 0,36.

| Natural Phase | Durchlassbereich | Flanke bis −60 dB, vorher | jetzt |
|---|---:|---:|---:|
| Tiefpass 1 kHz | 0,02 dB | 0,06 dB | 0,08 dB |
| Hochpass 1 kHz / 60 Hz | 0,02 / 0,003 dB | 0,22 / 0,003 dB | 0,35 / 0,003 dB |
| Tiefpass 5 / 10 kHz | 0,03 dB | 0,9 / 1,4 dB | 0,8 / 0,10 dB |
| Tiefpass 8 kHz bei 44,1 / 96 kHz | 0,03 dB | 0,09 / 0,38 dB | 0,12 / 0,82 dB |
| Hochpass 10 kHz | 0,03 dB | 6,4 dB | 0,34 dB |
| Tiefpass 14 / 18 kHz | 0,05 dB | **11,8 / 14,5 dB** | **0,80 / 0,18 dB** |
| Tiefpass 20 kHz | 0,04 dB | 0,5 dB | 0,23 dB |

![Steilwand Tiefpass 1 kHz](bilder/tiefpass_1000hz_q1_steilwand_np_betrag.svg)
![Steilwand Tiefpass 14 kHz, ohne Latenz](bilder/tiefpass_14000hz_q1_steilwand_zl_betrag.svg)
![Steilwand Tiefpass 14 kHz, Natural Phase](bilder/tiefpass_14000hz_q1_steilwand_np_betrag.svg)
![Steilwand Tiefpass 18 kHz, Natural Phase](bilder/tiefpass_18000hz_q1_steilwand_np_betrag.svg)

Bei 44,1 und 96 kHz gibt es je eine Messung am Original (Tiefpass 8 kHz): 0,12 und 0,82 dB.
Für andere Eckfrequenzen bei diesen Raten ist der Haltewert **nicht gemessen**; angenommen ist,
dass er wie bei 48 kHz von der Eckfrequenz relativ zur halben Abtastrate abhängt (die Messung
bei 44,1 kHz passt dazu). Der erste Bericht nannte 7,6 dB bei 10 kHz als Fehler des Kanal-EQ;
das war zum größeren Teil die Abweichung des Originals vom analogen Filter.

## 2. Q-Zählung (OSY-83)

Bestätigt für **alle** Arten, auch die neuen: angezeigtes Q des Originals = inneres Q · √2.
Im Modell gibt es dafür `EqGueteZaehlung` (eigene Zählung / wie das Vorbild) mit Umrechnung in
beide Richtungen und Text; innen (Projekt, Parameter, DSP) ändert sich nichts. Die Oberfläche
muss die Wahl noch anbieten.

**Shelf (Befund aus Paket Q2, im dritten Schritt geprüft):** Q2 fand „das Vorbild zählt die
Güte des Shelfs anders, sein Q = (q / 0,7071)²“. Das ist dasselbe Gesetz, das hier schon im
Filter steckt, von der anderen Seite gesehen: Die Güte wirkt beim Shelf des Originals mit dem
Exponenten 0,47 auf das schärfste Teilfilter (`Q_teil = Q_Butterworth · Q^0,47`; gemessen an
Tiefen-Shelf Q 0,5 / 1 / 4 bei 12, 18, 24 und 48 dB/Okt und Kipp-Shelf Q 0,5 / 1 / 4, alle auf
0,0001 bis 0,002 dB). Q2 hat mit dem klassischen Shelf gemessen, dessen q unmittelbar die Güte
des Teilfilters ist (Rechenstand r521): Dort gilt Q = (q / 0,7071)^(1/0,47), also rund das
Quadrat. Folge:

- **Aktueller Rechenstand** (alles, was neu angelegt wird): Q · √2 gilt für jede Art, auch
  Shelf, Kipp-Shelf, Hoch- und Tiefpass. `EqGueteZaehlung` braucht dafür die Art nicht.
- **Shelf aus einem alten Projekt** (Rechenstand r521): andere Zählung. Dafür gibt es jetzt
  `EqGueteZaehlung::anzeige_band(typ, stand, q_innen)` und `innen_band(typ, stand, q_anzeige)`.
  Test `shelf_guete_in_der_zaehlung_des_vorbilds_je_rechenstand`: dasselbe angezeigte Q gibt in
  beiden Rechenständen dieselbe Kurve (0,02 dB), und die drei Stützstellen von Q2 (Q 0,4 /
  0,71 / 1,2 ↔ q 0,46 / 0,60 / 0,77) kommen heraus.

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
damit auch die Phase: 0,00° bis 22 kHz, wie das Original. Zur halben Abtastrate hin läuft die
Korrektur auf 1 aus (ein reelles Filter hat dort die Phase 0). Seit dem dritten Schritt hat
dieser Auslauf den am Original gemessenen Verlauf (Anteil der vollen Phase: 0,77 bei 23,6 kHz,
0,45 bei 23,8 kHz, 0,24 bei 23,9 kHz; gebaut als tanh über 400 Hz) statt einer Kosinus-Kante
zwischen 0,96 und 1,0 · Nyquist. Die Kante gab dem Kern ein Vorschwingen 16 bis 64 Samples vor
seiner Mitte (−45 statt −63 dB beim Original).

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

Diese Tabelle zeigt den Stand vor dem dritten Schritt: In der Natürlichen Phase schwang der
Kanal-EQ 65 bis 512 Samples vor der Spitze etwas mehr vor als das Original (−78 statt −90 dB).
Das ist behoben, siehe die nächste Tabelle. In der Linearen Phase ist das Vor-Echo dasselbe.

**Mit der Messart „vorecho“ (zweiter Messlauf, alle Fälle in [`vorecho.tsv`](vorecho.tsv)):**

| Fall | Modus | Energie vor der Latenz, Original / Kanal-EQ | Vorschwingen bis −60 dB | bis −100 dB |
|---|---|---:|---:|---:|
| Tiefpass 8 kHz, 24 dB/Okt | Lineare Phase, jede Auflösung | −6,07 / −6,07 dB | 0,271 / 0,271 ms | 0,708 / 0,708 ms |
| | Natürliche Phase | −45,74 / −45,97 dB (vorher −46,44) | 0,188 / 0,188 ms | 1,17 / 0,71 ms (vorher 1,88) |
| Hochpass 30 Hz, 48 dB/Okt | Lineare Phase Niedrig | −33,19 / −33,19 dB | 4,79 / 4,79 ms | 32,4 / 32,4 ms |
| | Lineare Phase Mittel | −32,92 / −32,92 dB | 5,02 / 5,02 ms | 50,8 / 50,8 ms |
| | Lineare Phase Maximal | −32,75 / −32,75 dB | 5,17 / 5,17 ms | 83,4 / 83,4 ms |
| | Natürliche Phase | −52,59 / −52,62 dB (vorher −52,75) | 0,02 / 0,02 ms | 0,83 / 0,88 ms (vorher 1,08) |
| Glocke 100 Hz +12 dB, Q 4 | Lineare Phase Niedrig | −25,36 / −25,36 dB | 15,0 / 15,0 ms | 35,8 / 35,8 ms |
| | Lineare Phase Maximal | −24,60 / −24,60 dB | 16,0 / 16,0 ms | 90,3 / 90,3 ms |
| | Natürliche Phase | −61,94 / −61,97 dB (vorher −62,10) | 0 / 0 ms | 0,63 / 0,60 ms (vorher 0,40) |
| Glocke 10 kHz +6 dB | Lineare Phase, jede Auflösung | −17,36 / −17,36 dB | 0,167 / 0,167 ms | 1,23 / 1,23 ms |
| | Natürliche Phase | −21,70 / −21,69 dB (vorher −21,76) | 0,73 / 0,75 ms (vorher 0,48) | 2,33 / 2,23 ms (vorher 2,42) |
| Steilwand 10 kHz | Lineare Phase, jede Auflösung | −5,45 / −5,45 dB | 3,02 / 3,02 ms | 7,4 / 7,4 ms |
| | Natürliche Phase | −68,16 / −68,14 dB (vorher −68,93) | 0,10 / 0,10 ms | 4,5 / 3,0 ms (vorher 5,2) |

Ohne Latenz gibt es bei beiden kein Vor-Echo. In Linearer Phase stimmen alle 25 Fälle in
Energie und Dauer überein. In Natürlicher Phase liegt die Energie vor der Latenz seit dem
dritten Schritt 0,01 bis 0,23 dB neben der des Originals (vorher 0,06 bis 0,8 dB). Bis −100 dB
schwingt der Kanal-EQ gleich lang vor wie das Original (Glocken, Hochpass: auf 0,1 ms) oder
kürzer (Tiefpass 8 kHz 0,71 statt 1,17 ms, Steilwand 3,0 statt 4,5 ms). Betrag und Phase aller
übrigen Fälle in Natürlicher Phase sind dabei unverändert geblieben (keine Änderung über
0,01 dB oder 0,03°).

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

Am Original gemessen: Obertöne bei 50, 100, 1000, 5000 Hz von −36 bis 0 dBFS, ohne Band und
mit Bändern; im zweiten Lauf eine Pegelreihe in 1-dB-Schritten bei 50 Hz bis 10 kHz, auch mit
+6 dB davor, und das Aliasing über die Frequenz. Eigene Namen: **Sauber, Dezent, Warm**
(Clean, Subtle, Warm).

**Umbau im zweiten Schritt:** Wie beim Original läuft in „Dezent“ und „Warm“ das ganze Signal
vierfach überabgetastet durch die Stufe, und sie meldet **3 Samples Latenz** (die Halbbänder
brauchen 2,9 Samples bei tiefen Frequenzen, 3,0 bei 5 kHz). „Sauber“ bleibt bitgleich und
ohne Latenz. Ob ein Gerät färbt, steht für das Gerät fest; der Wechsel von und zu „Sauber“
ändert die Latenz, die Engine baut den Graphen neu und blendet dabei. Zwischen „Dezent“ und
„Warm“ gleitet die Stufe im Lauf. Umgehen bleibt latenzgleich (Test).

Der Fehler des ersten Baus ist behoben: Dort kam der Zusatz der Sättigung 3 Samples nach dem
trockenen Signal, und bei 5 kHz mit +6 dBFS wurde der Grundton lauter (+0,65 dB) statt leiser.
Jetzt −0,7 dB, Original −0,3 dB (Test `saettigung_in_den_hoehen_senkt_den_pegel_wie_beim_vorbild`).

**Umbau im dritten Schritt (Charakter sauber):**

- **Kerbe an der Nyquist-Frequenz vor und hinter dem Sättiger.** Ursache des Aliasings von
  „Dezent“ bei 0 dBFS: Ein Halbband ist bei der halben Abtastrate erst 3 dB unten. Ein Ton bei
  23,5 kHz schwebt hinter dem Hochtasten mit seinem Spiegelbild bei 24,5 kHz, die Summe traf
  den Sättiger schon bei Vollaussteuerung, und es entstand ein Differenzton bei 1 kHz. Die
  Kerbe (Güte 3, bei 10 kHz 9° Phase) nimmt beide vor dem Sättiger weg; dahinter nimmt sie die
  Obertöne zwischen 20 und 28 kHz weg, die das letzte Halbband sonst zurückspiegelt.
- **Vor- und Nachfilter des Sättigers getrennt.** Die Pegelreihen zeigen: Beim Original setzt
  die Sättigung in den Höhen später ein, aber die Obertöne werden dort nicht wieder angehoben,
  sie fallen sogar. Das Vorfilter hebt den Bass (Einsatz 3,0 dB früher in „Dezent“, 4,6 dB in
  „Warm“) und senkt die Höhen leicht; das Nachfilter nimmt nur die Bassanhebung zurück und
  senkt die Obertöne über 2 kHz um 3,4 dB. Sättiger-Kennlinien neu an beide Reihen angepasst.
- **„Warm“:** andere Polarität des Sättigers. Seine 2. Harmonische hebt die des Quadrats
  teilweise auf, und sie bleibt wie beim Original über der Vollaussteuerung bei −20 … −24 dBc
  stehen. Das Quadrat rechnet hinter einem steilen Tiefpass (elliptisch, 12. Ordnung, Kante
  bei 0,215 · Abtastrate): Ein Quadrat verdoppelt die Bandbreite und nicht mehr, es kann so
  nicht zurückspiegeln, auch ohne Überabtastung. Töne über 10 kHz bekommen keine
  2. Harmonische mehr; sie läge über 20 kHz.

| | Original | Kanal-EQ vorher | Kanal-EQ jetzt |
|---|---|---|---|
| Sauber | Klirr unter −170 dB, Latenz 0 | bitgleich, Latenz 0 | unverändert |
| Latenz Dezent / Warm | 3 Samples | 3 Samples | 3 Samples |
| Frequenzgang Dezent ohne Band | flach, Phase dreht zu den Höhen | 0,03 dB | 0,03 dB |
| **Einsatz der Sättigung „Dezent“** (Pegel am Ausgang) bei 100 Hz / 1 kHz / 5 kHz / 10 kHz | −3,0 / 0,0 / +1,0 / +1,7 dBFS | −2,2 / +0,7 / +0,5 / +0,4 dBFS | rund −3,0 / +0,1 / +1,1 / +1,8 dBFS |
| Dezent ohne Band, 100 Hz, −1 und 0 dBFS: H2 / H3 | −53,5 / −54,1 und −44,7 / −45,4 dBc | −58,1 / −58,3 und −45,3 / −45,9 | −52,1 / −52,8 und −43,0 / −44,3 |
| Dezent ohne Band, 1 kHz, 0 dBFS | −92 dBc | nichts | nichts (Knie bei +0,13 dBFS) |
| Dezent mit +6 dB davor, 100 Hz, −6 / −4 / −2 / 0 dBFS: H3 | −45,9 / −33,2 / −23,9 / −17,6 dBc | −46,5 / −31,4 / −22,7 / −16,5 | −44,8 / −33,2 / −25,1 / −19,1 |
| dasselbe: Pegel des Grundtons | 5,90 / 5,71 / 5,19 / 4,21 dB | 5,89 / 5,63 / 4,97 / 3,75 | 5,88 / 5,67 / 5,16 / 4,22 |
| Dezent mit +6 dB, 1 kHz, −4 / −2 / 0 dBFS: H3 | −56,0 / −41,6 / −31,7 dBc | −51,5 / −34,6 / −25,1 | −54,9 / −40,8 / −31,3 |
| Dezent mit +6 dB, 5 kHz, 0 dBFS: H2 / H3, Pegel | −36,9 / −32,8 dBc, 5,69 dB | −32,9 / −26,4, 5,30 dB | −37,1 / −36,4, 5,78 dB |
| **Dezent mit +6 dB, 10 kHz, 0 dBFS: H2**, Pegel | −44,6 dBc, 5,70 dB | **−33,2**, 5,34 dB | **−41,8**, 5,88 dB |
| Warm, H2 bei 1 kHz, 0 / −12 / −36 dBFS | −27,9 / −39,9 / −63,9 dBc | −27,3 / −39,3 / −63,3 | −27,8 / −39,8 / −63,8 |
| Warm, H2 bei 50 / 100 / 5000 Hz, 0 dBFS | −22,1 / −21,9 / −28,5 dBc | −21,9 / −22,3 / −28,0 | −21,5 / −22,0 / −28,4 |
| Warm, Pegel | +0,55 dB | +0,55 dB | +0,55 dB |
| Warm mit +6 dB davor, 100 Hz, −4 / −2 / 0 dBFS: H3 | −38,8 / −27,8 / −21,9 dBc | −37,6 / −27,2 / −21,3 | −41,2 / −28,1 / −21,7 |
| dasselbe: Pegel des Grundtons | 6,38 / 6,05 / 5,47 dB | 6,36 / 6,00 / 5,34 | 6,41 / 6,07 / 5,42 |
| Warm mit +6 dB, 1 kHz und 5 kHz, 0 dBFS: H3 | −47,9 und −53,2 dBc | −45,7 und −55,6 | −46,5 und −56,4 |
| **Warm mit +6 dB, 100 Hz, 0 dBFS (+6,5 dBFS am Ausgang): H2** | −22,2 dBc | **−14,1** | **−23,8** |
| Rauschen (Rest ohne Obertöne) | −105 dBFS | keines | keines |
| **Aliasing, schlechteste Frequenz: Dezent bei −12 / 0 dBFS** | −90,7 / −90,8 dBc | −91,8 / **−56,1** | −91,8 / **−91,8** |
| Aliasing: Dezent mit +6 dB davor, 0 dBFS | −32,4 dBc | −24,4 | −64,6 |
| Aliasing: Warm bei −12 / 0 dBFS | −43,6 / −31,6 dBc | −39,7 / −27,7 | −91,4 / −89,8 |
| Aliasing: Warm mit +6 dB davor, −12 / 0 dBFS | −37,0 / −25,2 dBc | −33,7 / −24,0 | −90,8 / −81,4 |

Die Werte um −91 dBc sind der Boden der Messart (dieselbe Zahl beim Original und ohne
Sättigung). Mit +6 dB davor liegt „Dezent“ an 2 von 29 Frequenzen mehr als 3 dB über dem
Original, beide tief unten (schlechtester Rückstand 7,5 dB bei 2,5 kHz: −88,6 statt −96,1 dBc);
an den übrigen ist es gleich oder sauberer. Alle Punkte: [`aliasprofil.tsv`](aliasprofil.tsv).

Über die ganze Pegelreihe (−9 … 0 dBFS Eingang, mit und ohne +6 dB davor), größte Abweichung
vom Original:

| | Pegel vorher / jetzt | H2 vorher / jetzt | H3 vorher / jetzt |
|---|---:|---:|---:|
| Dezent, 51 Hz | 0,22 / 0,30 dB | 19,5 / 7,4 dB | 19,4 / 2,8 dB |
| Dezent, 100 Hz | 0,46 / 0,05 dB | 23,1 / 4,9 dB | 23,0 / 3,2 dB |
| Dezent, 1 kHz | 0,43 / 0,09 dB | 4,3 / 1,6 dB | 7,2 / 1,7 dB |
| Dezent, 5 kHz | 0,39 / 0,09 dB | 11,9 / 1,2 dB | 11,7 / 3,6 dB |
| Dezent, 10 kHz | 0,36 / 0,18 dB | 23,6 / 5,7 dB | |
| Warm, 51 Hz | 0,05 / 0,09 dB | 9,3 / 0,9 dB | 18,3 / 4,4 dB (ohne Band) |
| Warm, 100 Hz | 0,14 / 0,05 dB | 8,1 / 1,6 dB | 25,5 / 8,8 dB (am Einsatz) |
| Warm, 1 / 5 / 10 kHz | 0,01 / 0,02 dB | 0,8 / 0,7 dB | 6,5 / 5,9 dB (am Einsatz) |

(Abweichungen unter −90 dBc nicht gezählt. Die großen Zahlen „vorher“ bei 51 und 100 Hz kamen
vom Einsatz, der 0,8 dB zu spät lag: An der Stelle wächst ein Oberton um 25 dB je dB Pegel.)

Was **nicht** stimmt und warum:

- **„Dezent“ im tiefen Bass:** Bei 51 Hz und hohem Antrieb ist die 2. Harmonische 5 bis 7 dB
  zu stark (−27,1 statt −34,5 dBc bei +5,8 dBFS), die 3. passt auf 3 dB. Beim Original
  verschiebt sich das Verhältnis von 2. zu 3. Harmonischer mit der Frequenz hin und her
  (51 Hz: H3 7 dB über H2; 1 kHz: gleich; 5 kHz: H3 4 dB darüber). Das ist mit einer Kennlinie
  zwischen zwei Filtern nicht zu treffen; dort arbeiten offenbar zwei Stufen zusammen.
- **Bänder mit viel Gain:** An den Referenzdaten geprüft. In **„Dezent“** gibt es den Effekt
  nicht: Alle Fälle mit Band (Glocke 100 Hz +12 dB, Höhen-Shelf 5 kHz +12 dB, Glocke 1 kHz
  −12 dB) erklären sich auf 0,2 dB allein aus dem Pegel am Ausgang (z. B. Glocke 100 Hz +12 dB
  bei −12 dBFS Eingang: H2 / H3 −44,7 / −45,4 dBc, genau wie ohne Band bei 0 dBFS). In
  **„Warm“** setzt die Sättigung mit Band früher ein: mit +6 dB davor mindestens 0,1 dB
  (100 Hz) bis 0,4 dB (51 Hz), mit der Glocke 100 Hz +12 dB rund 1,7 dB (bei +0,46 dBFS am
  Ausgang H3 −40,5 dBc; der Kanal-EQ hat dort noch nichts, −130 dBc). Drei Punkte mit zwei Bandarten geben **keine Regel** her (ob Gain, Güte oder der
  Pegel im Band zählt, ist offen); nicht gebaut.
- **Hochpass bei 5 Hz in „Warm“:** Das Original legt ihn auf das ganze Signal (−0,26 dB bei
  20 Hz, −0,04 dB bei 51 Hz, dazu Phasendrehung im Bass). Hier sitzt er nur hinter dem
  Quadrat; der Frequenzgang von „Warm“ liegt deshalb bei 20 Hz 0,27 dB über dem Original.
  Bewusst so gelassen (kein Eingriff in die Phase des Basses für 0,3 dB).
- Der Pegel von „Dezent“ ist beim Original +0,011 dB, hier 0.
- Das Rauschen des Originals (−105 dBFS) ist bewusst nicht nachgebaut.
- (A) Alle Eckfrequenzen der Filter um den Sättiger stehen in Hz fest; gemessen ist nur bei
  48 kHz.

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

## 7. Viele Bänder

**Befund aus Paket Q2 (vierter Schritt):** In Natürlicher Phase wurde der Ausgang mit vielen
Bändern aller Formen extrem laut. Statisch nachgestellt (ohne Dynamik, Rauschen mit Spitze
0,3 am Eingang, Spitze am Ausgang):

| Bänder | Ohne Latenz | Natürliche Phase vorher | Natürliche Phase jetzt | Lineare Phase |
|---:|---:|---:|---:|---:|
| 8 | 0,374 | 0,773 | 0,377 | 0,349 |
| 12 | 0,487 | 323 | 0,484 | 0,396 |
| 16 | 0,186 | 6352 | 0,185 | 0,196 |
| 20 | 0,130 | 288 877 | 0,128 | 0,111 |
| 24 | 0,088 | 264 427 | 0,087 | 0,073 |

**Ursache:** Dieselben Bänder alle auf Stereo waren unauffällig; es lag an den Kanalwegen.
Bänder auf Links/Rechts und Bänder auf Mitte/Seite vertauschen nicht. Dafür rechnete der Kern
die mathematisch genaue Korrektur `C = A_n ⋯ A_1 · D_1⁻¹ ⋯ D_n⁻¹` (A analog, D digital). Sie
nimmt die Dämpfung jedes Bands auf seinem Kanalweg als Verstärkung zurück (ein Tiefpass nur
auf der Seite: Faktor 1e9 in seinem Sperrbereich), und der kurze Kern (513 Abgriffe) gibt so
steile, riesige Einträge nicht wieder: Was sich genau aufheben müsste, blieb als Verstärkung
stehen. In der Aufstellung des Befunds waren es der Tiefpass auf der Seite und der Bandpass
auf Links (ohne einen der beiden: Spitze 0,72).

Zwei naheliegende Auswege reichen nicht: Den Kehrwert zu begrenzen lässt je nach Grenze
weiter +6 bis +26 dB über dem Soll zu. Das einfache Produkt der Korrekturen der einzelnen
Bänder wird ebenfalls laut (+40 dB), denn die Korrektur eines Bands darf in seinem
Sperrbereich verstärken, weil das Band dort selbst dämpft; ein späteres Band auf einem anderen
Kanalweg bringt aber ungedämpftes Signal vom anderen Kanal dazu.

**Gebaut** (`phase::NATUERLICH_NIE_LAUTER`): Sobald Bänder auf Links/Rechts **und** auf
Mitte/Seite zusammenkommen,

- ist die Korrektur jedes Bands im Betrag auf 1 begrenzt (die Phase bleibt), und
- die Korrektur der Bänder davor wird durch jedes Band mit dessen Phase hindurchgetragen;
  sein Betrag dämpft dabei das Übersprechen zwischen seinem Kanalweg und dem anderen in beide
  Richtungen, statt es in einer zu verstärken.

Jeder dieser Schritte hat Norm ≤ 1. Damit ist es eine Eigenschaft des Baus und keine Frage
der Abstimmung: **Die Leistung beider Kanäle zusammen kann in Natürlicher Phase bei keiner
Frequenz über die ohne Latenz steigen.** Bleiben die Bänder in einer Familie von Kanalwegen
(Stereo mit Links/Rechts oder Stereo mit Mitte/Seite), vertauschen sie, und die Korrektur ist
unverändert das genaue Produkt. Zusätzlich ist die Korrektur aller Bänder zusammen auf 40 dB
begrenzt (das Produkt vieler einzeln begrenzter Korrekturen wäre es sonst nicht).

**Der Preis:** Mit gemischten Kanalwegen ist die Natürliche Phase nur noch genähert das
analoge Vorbild. Die frühere Korrektur war dort bei milden Einstellungen genauer:

| Abstand der Matrix vom Soll (linear, bezogen auf 1; 20 Hz bis 22 kHz) | Ohne Latenz | Natürlich vorher | Natürlich jetzt |
|---|---:|---:|---:|
| 4 Glocken und Shelf auf Links, Rechts, Mitte, Seite (Test `kanalwege_in_beiden_modi`) | | 0,004 | 0,010 |
| feste Aufstellung, 8 Bänder | 2,00 | 0,0013 | 0,0013 |
| feste Aufstellung, 12 Bänder | 2,16 | 0,0012 | 0,19 (bei 22 kHz) |
| feste Aufstellung, 24 Bänder | 1,99 | 1022 | 0,83 (bei 8,7 kHz) |

(Der große Abstand ohne Latenz ist die Phase: Ohne Latenz stimmt der Betrag, die Phase ist
die des digitalen Filters.) In keinem Fall liegt die Natürliche Phase weiter vom Soll als
ohne Latenz. Die gemessenen Einzelfälle mit Kanalwegen (ein Band auf Mitte, Seite oder Links)
sind eine Familie und unverändert: Beide Messreihen des Kanal-EQ (234 und 102 Fälle) geben
nach der Änderung Zahl für Zahl dieselben Tabellen (`abgleich.tsv`, `abgleich2.tsv`,
`vorecho.tsv`, `aliasprofil.tsv`, `obertoene2.tsv`).

**Alle Bänder auf Stereo** (feste Aufstellung: alle elf Formen, Flanken 6 bis 96 dB/Okt,
Steilwand, Güte 0,2 bis 10, Eckfrequenzen 25 Hz bis 22 kHz) gegen `soll::gesamt_antwort`, wo
das Soll über −40 dB liegt:

| Bänder | Ohne Latenz, Betrag | Natürliche Phase, Betrag / Phase | Pegel mit Rauschen, alle Modi |
|---:|---:|---:|---:|
| 8 | 0,007 dB | 0,0008 dB / 0,003° | unter 0,3 dB |
| 12 | 0,005 dB | 0,0009 dB / 0,003° | unter 0,3 dB |
| 24 (mit Steilwand bei 8 kHz) | 3,0 dB (bilineare Flanke der Steilwand) | 0,06 dB / 1,7° (an dieser Flanke) | unter 0,3 dB |

**Lineare Phase mit 24 Bändern** (alle auf Stereo), größte Abweichung des Betrags vom Soll:

| Auflösung | 20 Hz bis 20 kHz | über 1 kHz |
|---|---:|---:|
| Niedrig | 11,5 dB (bei 240 Hz) | 0,020 dB |
| Mittel | 6,2 dB (bei 240 Hz) | 0,005 dB |
| Hoch | 3,6 dB (bei 40 Hz) | 0,001 dB |
| Sehr hoch | 1,5 dB (bei 40 Hz) | 0,000 dB |
| Maximal | 0,10 dB (bei 40 Hz) | 0,000 dB |

Die großen Zahlen stehen an einer Kerbe bei 250 Hz mit Güte 6 und einem Steilwand-Hochpass
bei 40 Hz: Das ist die Auflösung des Kerns im Bass, dieselbe wie beim einzelnen Band (und
beim Original, siehe 3.), kein Fehler der Summe. Mit gemischten Kanalwegen liegt die Lineare
Phase 0,11 bis 0,35 von der Soll-Matrix (im Bass, aus demselben Grund); ihr Pegel stimmt.

**Zufallstest** (`zufall_der_pegel_bleibt_in_jedem_phasenmodus_beim_soll`): 60 Aufstellungen
mit festem Startwert, 5 bis 24 Bänder, alle Formen, Flanken, Kanalwege, Steilwand, Güte 0,2
bis 8, Gain ±18 dB, 20 Hz bis 22 kHz; Rauschen bis 18 kHz, Effektivwert je Kanal.

| Prüfung | Grenze | gemessen |
|---|---:|---:|
| Eine Familie von Kanalwegen: Ohne Latenz / Natürlich / Linear über dem Soll | 1,5 dB | +0,59 / +0,59 / +0,52 dB |
| Gemischt: Natürlich über Ohne Latenz, beide Kanäle zusammen | 0,2 dB | +0,01 dB |
| Gemischt: Natürlich über Ohne Latenz, je Kanal | 1,0 dB | +0,04 dB |
| Gemischt: Linear über dem Soll (Matrix aus den Beträgen) | 1,5 dB | +0,73 dB |
| Gemischt: Ohne Latenz über dem, was die Kurven bei keiner Phasenlage übersteigen können | 0,5 dB | −3,3 dB |

Begründung der Grenzen: 1,5 dB decken schmale Überhöhungen im Bass, die anderthalb Sekunden
Rauschen nicht gleichmäßig treffen (gemessen bis 0,7 dB). Für die Natürliche Phase mit
gemischten Kanalwegen ist die Grenze die Garantie des Baus plus 0,2 dB für das Fenster des
Kerns. Für „Ohne Latenz“ mit gemischten Kanalwegen kann das analoge Soll nicht die Grenze
sein: Wo sich zwei Wege im Soll auslöschen, hängt das Ergebnis an der Phase, und die ist ohne
Latenz in den Höhen die des digitalen Filters (eine Aufstellung mit Hochpass bei 20,5 kHz
und zwei Kippen mit +15 dB: beide Kanäle 8,5 dB über dem analogen Soll; die Lineare Phase
liegt dort genauso hoch, die Natürliche 1,4 dB darunter). Das ist keine Eigenschaft dieses
Fehlers und nicht geändert.

Mit dem Code vor der Änderung scheitern drei dieser Tests: der Befund (8 Bänder: Spitze 0,77
statt 0,37), die feste Aufstellung mit 24 Bändern (Abstand 1022) und der Zufallstest
(Aufstellung 6: +82,5 dB über Ohne Latenz).

## Rechenzeit

Acht Bänder, 48 kHz, Blöcke von 512 Samples, Median je Block (Rechner nebenher belastet):

| Modus | Median | Maximum |
|---|---:|---:|
| Ohne Latenz | 36 µs (0,34 %) | 75 µs |
| Natürliche Phase | 78 µs (0,73 %) | 109 µs |
| Lineare Phase, Mittel | 117 µs (1,1 %) | 366 µs |
| Lineare Phase, Maximal | 191 µs (1,8 %) | 446 µs |
| Ohne Latenz, Charakter Warm (nach dem Umbau im zweiten Schritt, ganzes Signal überabgetastet) | 179 µs (1,7 %) | 265 µs (99 %) |

Nach dem dritten Schritt nicht neu gemessen. „Warm“ rechnet jetzt einen Überabtastungsweg
statt zwei, dafür sechs Filter bei vierfacher Rate und einen Tiefpass 12. Ordnung bei der
Basisrate; der Kernbau der Natürlichen Phase ist unverändert lang.

Pro-Q 4 über die Wine-Brücke: 30 µs (Zero Latency), 100 µs (Natural Phase), 50 … 140 µs
(Linear Phase).

Speicher je Gerät im Modus Lineare Phase: rund 2 MB (Mittel) bis 30 MB (Maximal bei 48 kHz;
bei 96 kHz das Doppelte), beim Anlegen reserviert.

## Offen

1. **Steilwand in Natürlicher Phase:** Flanke jetzt unter 1 dB am Original (vorher bis
   14,5 dB). Offen bleibt, nach welcher Regel das Original seinen Haltepunkt auf dem Raster
   wählt; der Kanal-EQ nimmt eine stetige Funktion durch die fünf Stützstellen. Bei 44,1 und
   96 kHz ist nur je eine Eckfrequenz gemessen. Der Sperrbereich ist hier tiefer als beim
   Original (das ist eine bewusste Abweichung).
2. **Charakter:** „Dezent“ bei 51 Hz und hohem Antrieb (2. Harmonische bis 7 dB zu stark);
   „Warm“ mit Bändern mit viel Gain (Sättigung des Originals bis 1,7 dB früher, keine Regel
   ableitbar); Hochpass 5 Hz auf dem ganzen Signal und das Rauschen fehlen mit Absicht (siehe 4.).
   Dazu: Mit Bändern auf Links/Rechts **und** auf Mitte/Seite nähert die Natürliche Phase
   das analoge Vorbild nur noch (Abschnitt 7); sie ist dort nie lauter und nie weiter vom
   Soll als ohne Latenz.
3. **Flanken außerhalb der Stufen des Modells** (15, 21, 30 dB/Okt …): Das Original kann
   jede Flanke. Für die Glocke zwischen 12 und 36 dB/Okt ist die Regel gemessen, für Hoch-
   und Tiefpass ist jede ganze Ordnung ein Butterworth-Filter; das Modell bietet die acht
   Stufen 6 … 96 dB/Okt.
4. **Bandpass mit 6 dB/Okt:** Phase bis 0,6° neben dem Original (Ende der Leiter).
5. **Gain-Q-Kopplung** des Originals (ein Schalter, kein Parameter): nicht gemessen.
