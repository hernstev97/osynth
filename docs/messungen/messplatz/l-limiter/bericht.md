# Limiter (OSY-60, Unterpaket L): Abgleich mit FabFilter Pro-L 2

Stand: 02.12.2026, nach dem zweiten Schritt. Branch `feat/osy-60-limiter-dsp`. Gemessen bei
48 kHz, Blöcke von 512 Samples.

Dieser Bericht fasst zusammen, wie nah der eigene Limiter (`eigen:limiter`) dem Vorbild kommt, wo
er bewusst oder notgedrungen abweicht, und was er kostet. Alle Zahlen stammen aus zwei Messreihen
des Messplatzes. Die vollständigen Tabellen stehen in [`tabellen.md`](tabellen.md) (T1 bis T9,
erste Reihe) und [`tabellen2.md`](tabellen2.md) (U1 bis U6, zweite Reihe). Der Stand nach dem
ersten Schritt liegt zum Vergleich in [`schritt1/`](schritt1/); was der zweite Schritt geändert
hat, steht in Abschnitt 12.

## 1. Kurzfassung

| Punkt | Vorbild | eigen |
|---|---|---|
| Deckel nach BS.1770-4 Anhang 2, alle Stile, alle Stufen der Überabtastung | −1,0000 bis −1,0050 dBTP, keine Überschreitung | −1,0000 bis −1,0026 dBTP, keine Überschreitung |
| Wahre Spitze gegen ein langes Messfilter, Programm ohne Überabtastung (U1) | +0,37 bis +0,48 dBTP (Safe −0,46) | −0,52 bis +0,31 dBTP |
| Statische Kennlinie, größte Abweichung über 31 Pegel (T2) | Bezug | 0,02 bis 0,14 dB je Stil |
| Pegelminderung über die Zeit, RMS-Abweichung in der Grundeinstellung (T4) | Bezug | 0,20 dB (Transparent) bis 0,73 dB (Laut) |
| Lautheit, Programm bei +10 dB (U2) | −12,94 bis −14,53 LUFS | −13,28 bis −13,94 LUFS |
| Klirr im Bass, klirrarme Stile, 50 Hz (T5) | −59 bis −120 dB | −165 dB |
| Latenz (T1) | 487 bis 3142 Samples, je nach Stil, Überabtastung und True Peak | 412 Samples, immer |
| Messläufe am Vorbild | zwei, je ein Prozessstart | |

Das Ziel des zweiten Schritts, in jeder gemessenen Einstellung unter 0,5 dB Abweichung der
Pegelminderung zu bleiben, erreichen Transparent und Klar. Die anderen sechs Stile liegen in
einzelnen Einstellungen darüber, am weitesten bei Release 10 s (Abschnitt 4).

Nicht nachgebaut ist die Zusatzminderung hoher Dauertöne im Stil Aggressive (Abschnitt 13 mit
Belegen). Offen sind der Klirr bei 50 Hz in Wuchtig und Druckvoll und das Aliasing bei 1 kHz mit
Überabtastung im Stil Transparent.

## 2. Verfahren

- Vorbild und eigener Limiter bekommen dieselbe Fallliste, dieselben Testsignale und dieselbe
  Auswertung. Die Listen erzeugen `tools/messplatz/reihe_l_limiter.py` (345 Fälle am Vorbild, 340
  am eigenen) und `tools/messplatz/reihe_l_limiter2.py` (125 Fälle).
- Erste Reihe: Latenz, Kennlinie, Sprung, Überschreitungen von 1 ms bis 3 s über Attack, Release
  und Lookahead, Obertöne, Deckel, Überabtastung, Dither, 1:1 und Differenz abhören.
- Zweite Reihe, mit den Messarten aus Paket M: `spitzen` (wahre Spitze nach Anhang 2 und mit
  genauer Interpolation), `lautheit`, `aliasprofil`, `zweiton`, `band` für Kopplung und Sidechain.
- Das Vorbild lief zweimal, jeweils als eine Messreihe mit `"halten": true` (2:13 und 5:40
  Minuten, 0 Fehler). Danach, auch im ganzen zweiten Schritt, wurde nur gegen die gespeicherten
  Daten und ihre Rohdaten gearbeitet. WAV-Rohdaten liegen nicht im Repo.
- Den eigenen Limiter misst `tools/messplatz/l_limiter_alles.sh` mit beiden Reihen neu und
  erzeugt alle Tabellen (5:30 Minuten, lädt kein fremdes Plugin).
- **Ausgleich der Stile** (neu im zweiten Schritt): `tools/messplatz/l_limiter_ziele.py` liest aus
  den Rohdaten des Vorbilds die Punkte, an denen die langsame Stufe abzulesen ist
  (`referenz/ausgleich.txt`): nach dem Ende von Überschreitungen bei 6 kHz und an den
  Nulldurchgängen von Tönen bei 50, 100 und 200 Hz, wo das Signal selbst nichts verlangt. Das
  Beispiel `limiter_ausgleich` lässt die echte Hüllstufe über die Anforderung jedes Falls laufen
  und sucht die Zahlen der Folger.
- Wissen über das Vorbild stammt aus Handbuch, Testberichten und diesen Messungen. Keine
  Plugin-Datei wurde gelesen.

## 3. Aufbau des Rechenkerns

```
Eingang → DC-Filter → Verstärkung → [Nachbetonung] → [Überabtastung hoch] → Verzögerung → × g
        → [Überabtastung runter] → Wachstufe (zwei Durchgänge) → Deckel → Dither
        → 1:1 / Differenz → Ausgang
```

`g` ist das Minimum aus zwei Stufen, nie ihr Produkt (keine doppelte Minderung):

- **Transientenstufe** (bei der hohen Rate): hält den Deckel an jedem Sample, geglättet über die
  Vorausschau. Sie allein ist ein sauberer Vorausschau-Limiter.
- **Hüllstufe** (bei der Basisrate): bis zu drei Folger mit Attack, Halten und Release; das
  Maximum zählt. Ein Folger kann in S-Form laden (zwei Pole), und die Stufe kann bei langem
  Attack ausblenden. Anteile und Zeiten je Stil stehen in `limiter/stil.rs`.
- **Nachbetonung** (nur Druckvoll): hebt die Verstärkung 6,5 ms lang an, gleich nachdem die
  Transientenstufe eine Spitze losgelassen hat. Sie wirkt vor dem Limiter; er begrenzt auch sie.
- **Wachstufe**: setzt den Deckel nach Anhang 2 durch, was auch immer davor passiert. Der erste
  Durchgang liest zusätzlich mit 64 Stützstellen (Abschnitt 6).

Vier Stile (Klar, Laut, Gruppe, Sanft) sind „klirrarm“: Bei tiefen Tönen füllt die Hüllkurve des
Tieftonanteils die Lücken zwischen den Halbwellen, die Minderung steht dann still statt der
Schwingung zu folgen. Die vier klassischen Stile (Transparent, Wuchtig, Druckvoll, Ausgewogen)
folgen der Spitze direkt und klirren im Bass wie das Vorbild.

## 4. Stile

| Vorbild → eigen | Kennlinie, größte Abw. | Minderung, RMS (Grund) | Release t63, Vorbild / eigen | Lautheit, Vorbild / eigen | Klirr 100 Hz, Vorbild / eigen |
|---|---:|---:|---|---|---|
| Transparent → Transparent | 0,100 dB | 0,20 dB | 107 / 133 ms | −13,02 / −13,28 LUFS | −21 / −23 dB |
| Punchy → Wuchtig | 0,020 dB | 0,35 dB | 256 / 332 ms | −13,18 / −13,43 LUFS | −27 / −27 dB |
| Dynamic → Druckvoll | 0,143 dB | 0,45 dB | 57 / 57 ms | −13,12 / −13,30 LUFS | −24 / −25 dB |
| Allround → Ausgewogen | 0,076 dB | 0,36 dB | 408 / 395 ms | −13,18 / −13,40 LUFS | −22 / −22 dB |
| Aggressive → Laut | 0,022 dB | 0,73 dB | 291 / 317 ms | −12,94 / −13,64 LUFS | −73 / −170 dB |
| Modern → Klar | 0,017 dB | 0,24 dB | 385 / 379 ms | −13,16 / −13,67 LUFS | −59 / −171 dB |
| Bus → Gruppe | 0,042 dB | 0,37 dB | 183 / 227 ms | −13,49 / −13,73 LUFS | −75 / −170 dB |
| Safe → Sanft | 0,072 dB | 0,66 dB | 343 / 367 ms | −14,53 / −13,94 LUFS | −135 / −171 dB |

Spalten: T2 (1 kHz, +12 dB, 31 Pegel von −30 bis 0 dBFS); T4 (alle Zeitpunkte von 2 ms bis 3 s
nach Überschreitungen von 1 ms bis 3 s, Attack 275 ms, Release 400 ms, Lookahead 0,18 ms); T3
(Sprung −24 → −2 → −24 dBFS); U2 (Programm 30 s, Verstärkung +10 dB); T5 (Eingang −6 dBFS).

Die Namen sind eigene. Die fünf alten Namen (Klar, Transparent, Druckvoll, Laut, Sanft) laden
unverändert; neu sind Wuchtig, Ausgewogen und Gruppe.

### Abweichung der Pegelminderung in jeder gemessenen Einstellung

RMS in dB, am fertigen Limiter gemessen (T4). Fett: über dem Ziel von 0,5 dB.

| Stil | Grund | 3 dB darüber | Attack 0 / 20 ms / 2 s | Release 0 / 55 ms / 1,48 s / 10 s | Lookahead 0 / 1 / 5 ms |
|---|---:|---:|---|---|---|
| Transparent | 0,20 | 0,13 | 0,13 / 0,08 / 0,01 | 0,12 / 0,13 / 0,23 / 0,25 | 0,35 / 0,20 / 0,46 |
| Wuchtig | 0,35 | 0,19 | 0,42 / 0,48 / 0,28 | 0,31 / 0,40 / 0,33 / 0,31 | **0,81** / 0,39 / **0,60** |
| Druckvoll | 0,45 | 0,09 | 0,50 / 0,29 / 0,49 | 0,21 / 0,26 / 0,31 / 0,46 | **0,62** / 0,49 / **0,77** |
| Ausgewogen | 0,36 | 0,17 | 0,29 / 0,32 / **0,69** | 0,10 / **0,68** / **0,56** / **1,20** | **0,70** / 0,28 / 0,28 |
| Laut | **0,73** | 0,13 | **0,51** / **0,56** / 0,24 | **0,72** / **1,25** / **0,57** / **1,01** | **0,59** / **0,58** / **0,62** |
| Klar | 0,24 | 0,13 | 0,05 / 0,05 / 0,08 | 0,11 / 0,11 / 0,08 / 0,07 | 0,27 / 0,19 / 0,13 |
| Gruppe | 0,37 | 0,20 | **0,53** / 0,48 / 0,20 | 0,17 / 0,19 / 0,31 / **1,32** | 0,15 / **0,62** / **1,04** |
| Sanft | **0,66** | 0,33 | **0,52** / **0,52** / **0,53** | **0,87** / **0,95** / **1,14** / **1,44** | **0,89** / 0,44 / **0,58** |

Dazu, nur für die klassischen Stile, der Stand der langsamen Stufe **während** der Begrenzung
(Ausgleichswerkzeug, RMS in dB): 100-Hz-Stoß 0,34 / 0,23 / 0,67 / 1,07, Dauertöne bei 50 bis
200 Hz in drei Pegeln 0,31 / 0,54 / 0,60 / 0,65 (Transparent / Wuchtig / Druckvoll / Ausgewogen).

Warum sechs Stile das Ziel nicht überall halten:

- **Enden des Release-Reglers** (Laut, Gruppe, Sanft, Ausgewogen bei 10 s): Das Release der
  Vorbilder wächst am oberen Ende nicht mit dem Regler mit (Aggressive bei 10 s: halbe Minderung
  nach 1,1 s). Das Modell rechnet jede Zeit als `fest + Faktor · Regler^Exponent`; drei Folger
  treffen damit nicht zugleich die Mitte und beide Enden des Reglerwegs.
- **Laut nach langen Überschreitungen**: Das Vorbild klingt dort von 12 dB aus (die
  Zusatzminderung aus Abschnitt 13), der eigene Stil von 10 dB. Das allein sind bis 2 dB in den
  ersten 200 ms.
- **Druckvoll**: Das Vorbild trägt bei 100 Hz mehr in der langsamen Stufe (8,2 von 10 dB) als
  bei 6 kHz (6,7 dB). Das Modell kennt keinen Unterschied nach Frequenz; das Profil liegt
  dazwischen.
- **Lookahead 0 und 5 ms**: Die Vorbilder ändern mit dem Lookahead-Regler auch ihre langsame
  Stufe, das Modell nur das Halten der Anforderung.
- **Sanft und Ausgewogen** sind gegenüber dem ersten Schritt unverändert. Neue Profile aus dem
  Ausgleich waren in der Summe nicht besser (Ausgewogen: Grundeinstellung 0,69 statt 0,36 dB).

Reglerwege wie am Vorbild gemessen: Attack 10 s · n⁴, Release (19 · n)³ ms mit Ende bei 10 s,
Lookahead 0 bis 5 ms, Verstärkung 0 bis +30 dB, Deckel −30 bis 0 dB.

### Eigenheiten der Stile, die jetzt nachgebaut sind

| Eigenheit | Vorbild | eigen |
|---|---|---|
| Transparent bei Attack 2 s: die langsame Stufe arbeitet nicht | 0,01 dB nach 1 s Überschreitung; 0,00 dB im 100-Hz-Dauerton | 0,0 dB in beiden Fällen (vorher 3,72 dB nach 1 s) |
| Dynamic bei Attack 2 s: ebenso | unter der Anhebung nicht einzeln messbar | die langsame Stufe trägt nichts (vorher 3,96 dB nach 1 s) |
| Dynamic: Anhebung nach einer Spitze, Attack 2 s, 10 dB Überschreitung | 4,15 bis 4,45 dB, 1 bis 5 ms danach; 0,7 bis 0,95 dB nach 10 ms | 4,3 dB; 0,9 dB nach 10 ms |
| Dynamic: dasselbe bei Attack 275 ms | etwa 0,6 dB | 0,7 dB (aus dem Modell: 0,097 mal die 7,2 dB, die die Transientenstufe allein trägt) |
| Aggressive: S-förmiger Attack, Minderung 5 ms nach 10 ms / 100 ms Überschreitung | 0,79 / 10,02 dB | 0,83 / 8,83 dB (vorher 1,42 / 7,74 dB) |

Die Anhebung im Stil Dynamic kommt **nach** dem Ende einer Spitze (etwa 7 ms lang, dann in 4 ms
zurück), gleich ob die Überschreitung 10 ms oder 1 s dauerte; davor geschieht nichts. Ihre Stärke
wächst mit dem Attack-Regler: nichts Sichtbares bei 20 ms, 0,6 dB bei 275 ms, 4,3 dB bei 2 s.
Zwischen und über diesen drei Stellungen ist nichts gemessen; das Modell verbindet sie mit einer
Potenzkurve und begrenzt die Stärke oberhalb von 2 s.

## 5. Obertöne und Aliasing

Eingeschwungen, 6 dB Begrenzung (T5), THD in dB, Vorbild / eigen:

| Stil | 50 Hz | 100 Hz | 200 Hz | 500 Hz | 1 kHz |
|---|---|---|---|---|---|
| Transparent | −21 / −23 | −21 / −23 | −21 / −23 | −23 / −34 | −28 / −36 |
| Wuchtig | −26 / **−23** | −27 / −27 | −28 / −61 | −34 / −158 | −49 / −163 |
| Druckvoll | −24 / **−20** | −24 / −25 | −24 / −25 | −25 / −26 | −29 / −29 |
| Ausgewogen | −21 / −22 | −22 / −22 | −23 / −24 | −27 / −37 | −40 / −47 |

- Bei 100 Hz und darüber klirrt kein klassischer Stil mehr als sein Vorbild. Bei 50 Hz klirren
  Wuchtig 3 dB und Druckvoll 4 dB mehr (fett). Ein eigener Ausgleichslauf mit dreifachem Gewicht
  auf den tiefen Tönen hat daran nichts geändert: Das Vorbild klirrt bei 50, 100 und 200 Hz
  gleich, der eigene Stil bei 50 Hz mehr als bei 100 Hz, weil seine schnellen Folger (unter
  10 ms) der einzelnen Halbwelle eines 50-Hz-Tons schon folgen.
- Wuchtig ist ab 200 Hz viel sauberer als Punchy und dort 0,4 dB leiser im Grundton (−1,00 gegen
  −0,62 dBFS): Seine langsame Stufe trägt ab 200 Hz alles.
- Klirrarme Stile: von 30 bis 600 Hz THD+N −150 dB (Test, 15 Frequenzen), am Messplatz −165 dB
  bei 50 Hz. Das Vorbild liegt dort bei −59 dB (Modern), −66 dB (Aggressive, Bus) und −120 dB
  (Safe).
- Zwei Töne 18 und 19 kHz, zusammen 12 dB über dem Deckel (U4): Produkt dritter Ordnung im Stil
  Klar −111 dB (Vorbild −108 dB), Laut −102 dB (Vorbild −16 dB), Gruppe −99 dB (Vorbild −45 dB).

Überabtastung (Aus, 2×, 4×, 8×, 16×, 32×; linearphasige Halbband-Kaskade, Sperrdämpfung 110 dB):

- Beim harten Abschneiden (Lookahead 0, Attack 10 s, True Peak aus; 5-kHz-Ton 12 dB über dem
  Deckel) sinkt das Aliasing unter 20 kHz je Stufe: −21,7, −36,0, −49,3, −59,8, −72,7,
  −89,5 dB (Test `ueberabtastung_senkt_das_aliasing`).
- Aliasing-Profil, größter Wert über alle Töne von 1 bis 10 kHz (U3): eigen −57 bis −62 dB
  (Sanft −52 dB); Vorbild ohne Überabtastung −42 bis −66 dB je Stil, mit Überabtastung −45 dB.
- **Offen:** Bei 1 kHz im Stil Transparent gewinnt das Vorbild mit der Überabtastung mehr (T7):

  | | Aus | 2× | 4× | 8× | 16× | 32× |
  |---|---:|---:|---:|---:|---:|---:|
  | Vorbild | −71 | −82 | −93 | −102 | −106 | −106 |
  | eigen | −66 | −81 | −85 | −86 | −86 | −86 |

  Der Auftrag nannte die Wachstufe als Ursache. Gemessen ist es anders: Schaltet man im Versuch
  einzelne Stufen ab, bleibt bei 32× mit der Transientenstufe allein −97 dB; dazu kommen zu etwa
  gleichen Teilen die Anforderung aus der Basisrate (−83 dB), die Hüllstufe (bei der Basisrate,
  etwa −85 dB) und die Wachstufe (−89 dB). Um den Wert des Vorbilds zu erreichen, müssten alle
  drei bei der hohen Rate rechnen. Das ist ein Umbau des Rechenkerns und nicht gemacht. Zwei
  kleinere Versuche (die Verstärkung der Hüllstufe über drei Samples glätten; die Anforderung aus
  der Basisrate ab 4× weglassen) brachten nichts oder machten 5 und 12 kHz schlechter und sind
  zurückgenommen. Die Töne, um die es geht, liegen bei 21 bis 23 kHz.

## 6. Wahre Spitze

Maßstab ist BS.1770-4 Anhang 2. Daran gemessen (U1, T6):

- Programm 20 s, alle acht Stile, ohne und mit 4×; fs/4 bei 45°; Wechselfolge mit Phasensprung;
  Überabtastung 2× bis 32×; Lookahead 0; Verstärkung +24 dB; Dither: eigen überall −1,0000 dBTP
  oder darunter, 0 Stellen über dem Deckel. Vorbild −1,0000 bis −1,0050 dBTP, ebenfalls 0.
- Test `deckel_haelt_bei_jedem_stil_jeder_ueberabtastung_und_boshaften_signalen`: alle Stile,
  alle Stufen, True Peak an und aus, sechs boshafte Signale; größte wahre Spitze −0,00002 dB
  unter dem Deckel.

Gegen ein längeres Messfilter (Spalte „genau“ des Messplatzes) liest jedes Gerät mehr als nach
Anhang 2, weil zwölf Stützstellen breitbandige Signale nicht ganz sehen. Die Wachstufe liest im
ersten Durchgang deshalb zusätzlich mit 64 Stützstellen (im ersten Schritt 32):

| Signal | Vorbild | eigen, klassische Stile | eigen, klirrarme Stile |
|---|---|---|---|
| Programm, ohne Überabtastung | +0,37 bis +0,48 dBTP (Safe −0,46) | +0,06 bis +0,31 dBTP | −0,52 bis −0,22 dBTP |
| Programm, 4× | −0,32 bis −0,78 dBTP | −0,54 bis −0,64 dBTP | −0,65 bis −0,79 dBTP |
| Wechselfolge | −0,42 bis −0,56 dBTP | −0,71 dBTP | −0,74 bis −0,77 dBTP |

Damit liegt jeder eigene Stil bei jedem dieser Signale unter seinem Vorbild. Hart begrenztes
weißes Rauschen liegt gegen einen 64-Punkte-Sinc 0,03 dB über dem Deckel (Test; mit 32
Stützstellen 0,50 dB, nur mit Anhang 2 2,0 dB).

BS.1770-4 Anhang 2 liest tiefe Töne 0,014 dB höher, als sie sind. Die Hauptstufe zielt bei True
Peak um diesen Betrag tiefer, damit die Wachstufe einen tiefen Ton nicht nachregeln muss (das war
die Ursache des Klirrs von −99 dB bei 50 Hz in den klirrarmen Stilen). Ein Ton steht deshalb bei
−1,014 dBFS statt −1,000 dBFS.

True Peak aus (Sample-Deckel): Sample-Spitze −1,000 dBFS bei beiden. Die wahre Spitze darf dann
über dem Deckel liegen.

## 7. Lautheit

Der Limiter misst selbst nach BS.1770-4 und EBU R 128: momentan (400 ms), Kurzzeit (3 s),
integriert mit beiden Toren, Lautheitsbereich mit seinen beiden Grenzen, wahre Spitze. Die
Messung rechnet mit Histogrammen (1600 Klassen von 0,05 LU) und braucht im Audio-Thread keinen
Speicher. Sie lässt sich zurücksetzen und anhalten und beginnt mit der Wiedergabe neu (abschaltbar).

- Tests gegen die Prüfsignale aus EBU Tech 3341 (Fälle 1 bis 5, 9, 10, 12, 13, 15 bis 19) und
  Tech 3342 (Fälle 1 bis 4, jetzt auch die Grenzen des Bereichs): alle innerhalb der dort
  genannten Toleranzen (`tests/limiter_lautheit.rs`, 7 Tests).
- Gegenprobe der Anzeige gegen den Messplatz an denselben Signalen (U2, unten): integriert
  höchstens 0,11 LU Unterschied (klirrarme Stile 0,001 LU), Höchstwert Kurzzeit 0,01 LU,
  Lautheitsbereich 0,01 LU, wahre Spitze gleich auf vier Stellen.
- Ziele als Modelldaten: −9 LUFS (CD), −14 (Streaming, Werkseinstellung), −23 (EBU R 128),
  −24 (ATSC A/85), eigener Wert; Skalen +9 und +18; Anzeige relativ oder absolut.
- Urteil des Messplatzes für −14 LUFS ± 1 LU bei −1 dBTP: alle acht eigenen Stile
  „eingehalten“. EBU und ATSC: gleich auf 0,01 LU (−23,04 und −24,04 LUFS bei beiden).

Lautheit bei gleicher Einstellung (U2): Die klassischen Stile sind 0,18 bis 0,26 LU leiser als
das Vorbild (im ersten Schritt 0,12 bis 0,19 LU; der längere Detektor der Wachstufe und die
Korrektur für tiefe Töne kosten etwas). Klar ist 0,51 LU leiser, Laut 0,70 LU, Gruppe 0,24 LU.
Sanft ist 0,59 LU lauter als Safe. Grund bei den klirrarmen Stilen: Sie halten die Minderung
zwischen den Spitzen fest, damit der Bass sauber bleibt; das Vorbild gibt dort schneller frei und
klirrt dafür im Bass. Ob Klar, Laut und Gruppe stattdessen so laut wie ihr Vorbild sein sollen,
ist eine Frage an Steven; umzustellen wären je Stil `huellkurve` und `trans_halten_ms` in
`StilProfil`.

## 8. Kopplung, Sidechain, Abhören, Dither, DC-Filter

**Kopplung** getrennt für Transienten und Release (U5; Auslöser nur links, Messton auf beiden):

- 100 % / 100 %: beide Kanäle gleich (Klar −10,3 / −10,3 dB; Vorbild −14,9 / −10,0 dB).
- 0 % / 0 %: rechts bleibt bei 0,0 dB (beide).
- 100 % / 0 % im Stil Klar: rechts −9,0 dB im Stoß, danach 0,0 (Vorbild −8,4, danach 0,0).
- 50 % / 50 %: rechts −3,5 dB im Stoß, −5,2 dB im langen Ton (Vorbild −3,2 und −4,5).
- Klassische Stile übertragen bei Transienten die ganze Anforderung, klirrarme nur den Teil, den
  die langsame Stufe des anderen Kanals nicht trägt. So verhält sich das Vorbild.
- Zu den −14,9 dB links im Stil Modern siehe Abschnitt 13.

**Sidechain als Auslöser** (U6): Minderung im Stoß −10,0 dB bei beiden, 100 ms danach −8,2 gegen
−8,2 dB (Klar) und −4,5 gegen −4,3 dB (Transparent). Abweichung im Stil Klar 5 ms nach einem Stoß
von 10 ms: Abschnitt 13.

**1:1 Abhören** nimmt die Verstärkung am Ausgang wieder heraus, **Differenz abhören** gibt
Eingang minus Ausgang durch die Verstärkung (T9): 1:1 −12,01 dBFS über dem Deckel bei beiden;
Differenz −12,0 / −6,8 / −2,5 dBFS bei −6 / −3 / 0 dBFS Eingang, bei beiden gleich. Unter dem
Deckel ist die eigene Differenz still; das Vorbild lässt −66 bis −115 dBFS übrig. Die Latenz
ändert sich bei keinem von beiden.

**Dither** (T8): 16, 18, 20, 22 und 24 Bit; Formen Flach, Einfach, Optimiert, Gewichtet.
Rauschen bei Stille in LSB (RMS), Vorbild / eigen: 0,50 / 0,50, 0,75 / 0,75, 1,70 / 1,68,
4,16 / 4,16. Der Verlauf über die Frequenz stimmt auf etwa 0,5 dB. Alle Ausgänge liegen auf dem
Raster der Wortbreite, und der Deckel hält mit Dither. Der alte Limiter (vor OSY-60) addierte nur
Rauschen; dass der neue wirklich auf die Wortbreite rundet, ist eine gewollte Korrektur, auch für
alte Projekte.

**DC-Filter**: 1. Ordnung bei 1,46 Hz, wie in OSY-87 gemessen: −0,092 dB bei 10 Hz, −0,023 dB
bei 20 Hz, auf 0,004 dB genau (Test).

## 9. Latenz

Der Limiter meldet eine einzige Latenz, die nur von der Abtastrate abhängt. Kein Regler, kein
Stil, keine Stufe der Überabtastung, weder 1:1 noch Differenz noch Umgehen ändern sie (Test: ein
Impuls kommt in 27 Einstellungen nach genau 412 Samples an).

| Abtastrate | Samples | Zeit |
|---:|---:|---:|
| 44 100 Hz | 428 | 9,71 ms |
| 48 000 Hz | 412 | 8,58 ms |
| 88 200 Hz | 584 | 6,62 ms |
| 96 000 Hz | 620 | 6,46 ms |
| 176 400 Hz | 1020 | 5,78 ms |
| 192 000 Hz | 1096 | 5,71 ms |

Zusammensetzung bei 48 kHz: 240 (größte Vorausschau, 5 ms) + 8 (Detektor) + 54 (Überabtastung,
auf die längste Stufe aufgefüllt) + 110 (Wachstufe; 32 Samples mehr als im ersten Schritt für den
längeren Detektor).

### Braucht das Angleichen die Latenz des Vorbilds?

Das Vorbild meldet 15 ms (Transparent, Punchy, Allround), 26 ms (Dynamic) und 60 bis 65 ms
(Aggressive, Modern, Bus, Safe). Wofür es sie benutzt, zeigt die Verstärkung **vor** dem Beginn
einer Überschreitung (Träger 6 kHz, Minderung in dB, Zeit vor dem Beginn):

| Stil | −40 ms | −20 ms | −10 ms | −5 ms | −2 ms | −1 ms | eigen bei −5 / −1 ms |
|---|---:|---:|---:|---:|---:|---:|---|
| Transparent, Punchy, Dynamic, Allround | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 / 0,0 |
| Modern | 0,0 | 0,0 | 0,0 | 0,0 | 0,0 | 0,1 | 0,0 / 0,0 |
| Aggressive, vor einer Überschreitung von 10 ms | 0,0 | 0,4 | 0,5 | 0,6 | 0,7 | 0,7 | 0,0 / 0,0 |
| Aggressive, vor einer von 1 s | 0,0 | 0,7 | 1,4 | 1,9 | 2,2 | 2,4 | 0,0 / 0,0 |
| Bus | 0,0 | 0,0 | 0,5 | 1,6 | 2,3 | 2,5 | 0,0 / 0,0 |
| Safe | 0,4 | 1,1 | 1,4 | 3,2 | 7,1 | 8,6 | 0,2 / 8,6 |

- Die vier klassischen Stile und Modern mindern vorher nichts. Ihre Lücken aus Abschnitt 4
  hängen nicht an der Vorausschau.
- Aggressive, Bus und Safe beginnen 12 bis 40 ms vorher und kennen dabei schon die Dauer der
  kommenden Überschreitung (Aggressive: 0,7 dB vor einer kurzen, 2,4 dB vor einer langen). Das
  geht nur mit ihrer Vorausschau. Der eigene Limiter weicht dort um bis zu 2,5 dB ab (Safe bis
  3,6 dB in den letzten 5 ms), jeweils in den Millisekunden vor einer lauten Stelle.
- Der S-förmige Attack von Aggressive hängt ebenfalls an der Vorausschau: Die Zusatzminderung
  setzt 57 ms nach Beginn ein, aber nur, wenn die Überschreitung länger als 100 ms dauert.
- Modern zeigt mit externer Sidechain Rampen von 50 ms vor und nach einem Stoß (Abschnitt 13).

**Entscheidung:** Die Latenz bleibt fest. Die Abweichung nach dem Ende einer Überschreitung, um
die es im Auftrag ging, hängt nicht an der Vorausschau. Was an ihr hängt, sind bis 2,5 dB
Minderung in den 12 bis 40 ms vor einer Spitze in drei Stilen; dafür müssten diese Stile 60 ms
Latenz bekommen, der Stil wäre nicht mehr automatisierbar, und die Engine müsste beim Wechsel
neu bauen. Wenn Steven das für Laut, Gruppe und Sanft will, ist es ein eigener Schritt.

## 10. Rechenzeit

Median je Block von 512 Samples bei 48 kHz (10,67 ms), Stereo, True Peak an, auf einem
Leistungskern des i7-13700F.

| Überabtastung | erster Schritt, ruhiger Rechner | zweiter Schritt, Rechner unter Last | Vorbild |
|---|---:|---:|---:|
| Aus (Werkseinstellung, Stil Klar) | 120 µs | 171 µs | 153 µs |
| 2× | 168 µs | 232 µs | |
| 4× | 209 µs | 286 µs | 263 µs |
| 8× | 278 µs | 388 µs | |
| 16× | 413 µs | 571 µs | |
| 32× | 688 µs | 958 µs | |
| True Peak aus | 76 µs | 104 µs | |

Die Zahlen des zweiten Schritts sind nicht mit denen des ersten vergleichbar: Bei der Messung
liefen auf dem Rechner die Testläufe anderer Pakete (Lastmittel 27 auf 24 Kernen). Der Wert ohne
True Peak, an dem der zweite Schritt nichts geändert hat, lag in derselben Minute bei 104 statt
76 µs, also beim 1,36-Fachen. Teilt man durch diesen Faktor, kostet die Werkseinstellung etwa
126 µs (4×: 210 µs). Der Detektor mit 64 Stützstellen rechnet seine Summen in vier Teilsummen
und kostet deshalb kaum mehr als der mit 32. Eine Messung auf ruhigem Rechner steht aus.

Der größte Posten sind die vier Spitzendetektoren. Sie rechnen ihre Summen mit SSE2 oder AVX und
ohne den Verlauf je Sample zu verschieben (`limiter/spaltensumme.rs`); das Ergebnis ist auf
jedem Rechner bitgleich (Test).

## 11. Parameter, Ansicht, Anzeige

**Parameter.** Automation liegt normiert (0 bis 1) im Projekt. Damit eine Spur aus einem Projekt
vor OSY-60 dieselben Stufen und Werte trifft wie damals, haben die alten Parameter wieder
Stufenzahl und Bereich von damals; die vollen Listen und Bereiche tragen neue Parameter dahinter.
Beide schreiben dasselbe Feld der Einstellung (wie beim Kanal-EQ „Art“ und „Form“).

| alt (für Automation aus alten Projekten) | Bereich | neu (Oberfläche, Messreihen, neue Automation) | Bereich |
|---|---|---|---|
| 1 Deckel | −12 … 0 dB | 19 Deckel | −30 … 0 dB |
| 2 Stil | fünf Stile | 16 Stil | acht Stile |
| 4 Attack | 10 … 1000 ms, logarithmisch | 20 Attack | 0 … 10 s, 10 s · n⁴ |
| 5 Release | 10 … 1000 ms, logarithmisch | 21 Release | 0 … 10 s, (19 · n)³ ms |
| 8 Überabtastung | Aus, 2×, 4×, 8× | 17 Überabtastung | Aus bis 32× |
| 11 Dithering | Aus, 16 Bit, 24 Bit | 18 Dithering | Aus, 16, 18, 20, 22, 24 Bit |

Der Auftrag nannte Stil, Überabtastung und Dither. Deckel, Attack und Release hatten ihren
Bereich ebenfalls geändert und sind genauso behandelt. Unverändert: 0 Verstärkung, 3 Lookahead,
6 und 7 Kopplung, 9 True Peak, 10 DC-Filter, 12 1:1 Abhören, 13 Differenz abhören, 14
Rauschformung, 15 Sidechain löst aus. Tests mit normierten Werten des alten Stands im Modell und
am Gerät. Der Projektvergleich nennt eine Änderung einmal, nicht beim alten und beim neuen
Parameter.

**Ansicht** (im Projekt, ohne Parameter-ID, wie bei der Multiband-Dynamik):
`LimiterEinstellung::ansicht` mit Anzeigeart (Langsam bis voll, Schnell, Langsam, Alles, Aus),
Maßstab (16, 32, 48 dB, K-12, K-14, K-20, Lautheit) und TP-Messung;
`LimiterLautheit::auto_reset` für den Neubeginn der Messung mit der Wiedergabe.

**Anzeige.** Alle Werte liegen in `osynth_geraete::limiter::LimiterAnzeige`, als ein Feld
`Anzeige::limiter`. Die alten Felder (`limiter_tp_db`, `limiter_lufs_kurz`, `limiter_verlauf`)
werden weiter gefüllt.

- **Verlauf** für die laufende Wellenform: 400 Punkte je Sekunde, 8192 Punkte (20,5 s), je
  Punkt Eingangsspitze nach der Verstärkung, Ausgangsspitze, Pegelminderung in dB, Lautheit
  momentan, Kurzzeit und integriert und, neu, die Eingangsspitze vor der Verstärkung
  (`ein_roh`), zeitgleich zum Ausgang.
- **Pegel**: Spitze am Eingang und Ausgang je Kanal, wahre Spitze am Ausgang je Kanal,
  Pegelminderung je Kanal, größte Minderung, Höchstwerte seit dem Zurücksetzen.
- **Lautheit**: momentan, Kurzzeit, integriert, Lautheitsbereich und, neu, seine untere und
  obere Grenze in LUFS (`lautheitsbereich_von_lufs`, `lautheitsbereich_bis_lufs`), Höchstwerte,
  momentan je Kanal, gemessene Sekunden, Pause.
- **Zustand**: gemeldete Latenz, Faktor der Überabtastung, ob eine Sidechain anliegt.

## 12. Zweiter Schritt: vorher und nachher

| Punkt des Auftrags | erster Schritt | zweiter Schritt | Vorbild |
|---|---|---|---|
| Transparent, Attack 2 s (RMS) | 1,76 dB | 0,01 dB | Bezug |
| Druckvoll, Attack 2 s (RMS) | 2,86 dB | 0,49 dB | Bezug |
| Druckvoll, Anhebung nach einer Spitze bei Attack 2 s | keine | 4,3 dB | 4,15 bis 4,45 dB |
| Laut, Minderung 5 ms nach 100 ms Überschreitung | 7,74 dB | 8,83 dB | 10,02 dB |
| Laut, Grundeinstellung / Release 10 s (RMS) | 0,90 / 2,50 dB | 0,73 / 1,01 dB | Bezug |
| Laut, Attack 0 / 20 ms, Release 0 / 55 ms (RMS) | 0,26 / 0,22, 0,38 / 0,63 dB | 0,51 / 0,56, 0,72 / 1,25 dB | Bezug |
| Laut, Ausgang bei 5 und 10 kHz Dauerton | −1,17 / −1,02 dBFS | unverändert | −2,50 / −4,44 dBFS |
| Klar, Messton im 10-ms-Stoß | −10,3 dB | unverändert | −14,9 dB |
| Klirr 100 Hz: Transparent / Wuchtig / Druckvoll | −19 / −22 / −22 dB | −23 / −27 / −25 dB | −21 / −27 / −24 dB |
| Klirr 50 Hz: Transparent / Wuchtig / Druckvoll | −18 / −22 / −18 dB | −23 / −23 / −20 dB | −21 / −26 / −24 dB |
| Stand der langsamen Stufe im 100-Hz-Ton, 10 dB über dem Deckel, eingeschwungen: Transparent / Wuchtig / Druckvoll | 7,0 / 7,5 / 7,3 dB | 7,7 / 9,1 / 8,1 dB | 7,4 / 9,2 / 8,2 dB |
| Aliasing bei 1 kHz, Transparent, 2× / 4× / 32× | −78 / −80 / −80 dB | −81 / −85 / −86 dB | −82 / −93 / −106 dB |
| Wahre Spitze gegen das lange Messfilter, klassische Stile, Programm | +0,59 bis +0,71 dBTP | +0,06 bis +0,31 dBTP | +0,38 bis +0,47 dBTP |
| Dasselbe, Wechselfolge | +0,005 dBTP | −0,71 dBTP | −0,42 bis −0,56 dBTP |
| Sanft im Bass, THD bei 100 Hz | −107 dB | −171 dB | −135 dB |
| Lautheit der klassischen Stile gegen ihr Vorbild | 0,12 bis 0,19 LU leiser | 0,18 bis 0,26 LU leiser | Bezug |
| Latenz bei 48 kHz | 380 Samples | 412 Samples | 487 bis 3142 |
| Automation alter Projekte | traf andere Stufen und Werte | trifft die alten | |

In der ersten Fassung dieses Berichts stand in der Spalte „100 Hz“ der Wert von 50 Hz (Fehler im
Tabellen-Skript, behoben). Die Tabellen in `schritt1/` sind mit dem behobenen Skript aus den
damaligen Messdaten neu erzeugt.

## 13. Was nicht übereinstimmt

| Was | Vorbild | eigen | Grund |
|---|---|---|---|
| Aggressive: Zusatzminderung hoher Dauertöne | Ausgang −2,50 dBFS bei 5 kHz, −4,44 dBFS bei 10 kHz | −1,17 und −1,02 dBFS | Nicht nachgebaut, Belege unten. |
| Aggressive: S-förmiger Attack | 10,02 dB nach 100 ms | 8,83 dB | Zwei Pole statt der Vorausschau des Vorbilds (Abschnitt 9). |
| Modern: Messton im 10-ms-Stoß | −14,9 dB | −10,3 dB | Keine stärkere Minderung, siehe unten. |
| Modern mit Sidechain: 5 ms nach einem Stoß | −9,3 dB | −2,5 dB | Rampen von 50 ms, brauchen 50 ms Vorausschau, siehe unten. |
| Minderung vor einer Überschreitung (Aggressive, Bus, Safe) | bis 2,5 dB, 12 bis 40 ms vorher | keine (Sanft: 5 ms vorher) | Vorausschau (Abschnitt 9). |
| Klirr bei 50 Hz: Wuchtig, Druckvoll | −26, −24 dB | −23, −20 dB | Abschnitt 5. |
| Aliasing bei 1 kHz mit Überabtastung, Transparent | −82 bis −106 dB | −81 bis −86 dB | Drei Stufen rechnen bei der Basisrate (Abschnitt 5). |
| Pegelminderung über 0,5 dB RMS in einzelnen Einstellungen | Bezug | sechs Stile, bis 1,44 dB | Abschnitt 4. |
| Lautheit der klirrarmen Stile | −12,94 bis −13,49 LUFS | −13,64 bis −13,73 LUFS | 0,2 bis 0,7 LU leiser, dafür sauberer Bass. Frage an Steven. |
| Kennlinie bei 1 kHz: Transparent, Druckvoll | Grundton −0,80 / −0,77 dBFS | −0,90 / −0,83 dBFS | Die langsame Stufe trägt bei 1 kHz etwas mehr als im Vorbild; 0,10 und 0,14 dB. |
| Latenz | 487 bis 3142 Samples | 412 Samples fest | Bewusst (Abschnitt 9). |

**Aggressive, hohe Dauertöne.** Ausgangspegel eines Dauertons in dBFS (Deckel −1), aus den
Rohdaten der ersten Reihe:

| Überschreitung | 2 kHz | 5 kHz | 6 kHz | 10 kHz | 12 kHz |
|---|---:|---:|---:|---:|---:|
| 3 dB | −1,03 | −1,15 | −1,29 | −2,40 | |
| 6 dB | −1,03 | −2,50 | | −4,44 | −5,5 |
| 10 dB | | | −3,00 | | |
| 12 dB | −1,03 | −1,13 | | −1,03 | −1,09 |
| 6 dB, mit 4× Überabtastung | | −1,20 | | −1,08 | −1,37 |

- Die Absenkung setzt 55 bis 80 ms nach Tonbeginn ein und nur, wenn der Ton länger als 100 ms
  dauert.
- Sie wächst von 3 auf 6 dB Überschreitung und ist bei 12 dB wieder weg. Die Pegelminderung geht
  nie über die eingestellte Verstärkung hinaus (bei 6 kHz und 10 dB genau 12,00 dB).
- Mit Überabtastung gibt es sie nicht, unter 2 kHz auch nicht.
- In der Programm-Messung (30 s, +10 dB) liegt der Ausgang von Aggressive in den 50-ms-Fenstern
  mit mehr als 3 dB Überschreitung zwischen −1,04 und −1,12 dBFS, nie tiefer (es sind allerdings
  nur 13 solche Fenster). Aggressive ist dort der lauteste Stil.

Das sieht nach einer Eigenheit des Rechenwegs bei Dauertönen ohne Überabtastung aus, nicht nach
einem Klangmerkmal bei Musik. Ein Nachbau müsste eine Fläche aus neun Messpunkten nachzeichnen
und würde bei Musik eher vom Vorbild wegführen. Der Auftraggeber hat dem zugestimmt.

**Modern, kurze hohe Stöße.** Im Fall „Auslöser 6 kHz links, Messton 1 kHz auf beiden Kanälen“
liest der Messplatz links −14,9 dB, rechts bei voller Kopplung −10,0 dB. Die Verstärkung ist
also um 10 dB gemindert, in beiden Kanälen. Links fehlen dem Messton weitere 4,9 dB, weil Modern
in den ersten Millisekunden der Hüllkurve der Summe aus beiden Tönen folgt: Ein Limiter, der die
Spitzen der Summe einebnet, nimmt dem schwächeren Ton bis 6 dB mehr als dem stärkeren. Im langen
Stoß, wenn die langsame Stufe trägt, sind es noch 0,4 dB. Der eigene Stil Klar hält die
Verstärkung über 1,2 ms fest und unterdrückt den Messton nicht. Das ist die sauberere Wahl
(Zweiton-Messung: −111 gegen −108 dB) und so belassen; der Unterschied in der Verstärkung selbst
ist ±0,35 dB im Takt von 1 kHz.

**Modern mit externer Sidechain.** Nur in dieser Betriebsart rampt Modern die Minderung über
50 ms vor dem Stoß linear hinein (2,0 dB bei −40 ms, 6,0 bei −20 ms, 10,0 am Beginn) und danach
über 60 ms wieder hinaus (9,3 dB nach 4 ms, 6,7 nach 20 ms, 1,4 nach 60 ms). Ohne Sidechain und
bei der Kopplung der Kanäle tut es das nicht (0,1 dB bei −1 ms). Die Rampe davor braucht 50 ms
Vorausschau; nicht nachgebaut.

## 14. Offen

- **Klirr bei 50 Hz** in Wuchtig und Druckvoll (3 und 4 dB mehr als das Vorbild).
- **Aliasing bei 1 kHz mit Überabtastung** im Stil Transparent: Umbau der Hüllstufe und der
  Wachstufe auf die hohe Rate.
- **Abweichungen über 0,5 dB** in sechs Stilen an den Enden von Release und Lookahead.
- **Rechenzeit** auf ruhigem Rechner nachmessen.
- **Gegenprobe der Lautheit**: Bei den klassischen Stilen weicht die integrierte Lautheit der
  Anzeige 0,06 bis 0,11 LU vom Messplatz ab, bei den klirrarmen 0,001 LU. Die Ursache ist nicht
  gefunden.
- **Testdauer**: `tests/limiter.rs` braucht ohne Optimierung einige Minuten (alle Stile mal
  alle Stufen mal boshafte Signale), mit `--release` elf Sekunden.
