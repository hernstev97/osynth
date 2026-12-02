# Aussehen der Multiband-Dynamik: Vorbild Pro-MB

Stand: 02.12.2026, Auftrag 0291, Unterpaket D. Diese Datei beschreibt Aussehen und Verhalten des Vorbilds so genau, dass das Oberflächen-Paket UI-MB danach zeichnen kann. Was das Gerät rechnet, gehört zu Paket MB.

Die Vorlagen liegen außerhalb des Repos unter `~/.cache/osynth-vorlagen/multiband/` (Liste in `quellen.md` dort).

## Wie die Zahlen zu lesen sind

- **Punkte (pt)** sind logische Bildpunkte. Die große Herstelleransicht `bilder/produkt-screenshot.jpg` (1801 × 1212 Pixel) zeigt das Fenster in doppelter Auflösung mit einer Titelleiste des Betriebssystems von 44 Pixeln. Das Gerät selbst misst 1801 × 1168 Pixel, also 900 × 584 pt. Alle Maße sind in pt bei dieser Größe, gezählt ab der linken oberen Ecke des Geräts, dazu in Prozent der Breite (B) oder Höhe (H).
- **Farben** stammen aus JPEG-Bildern: Flächen auf etwa ±4 je Kanal genau, dünne Linien und kleine Elemente auf etwa ±10.
- **(M)** gemessen im Bild, **(H)** aus dem Handbuchtext mit Seite in `pdf/handbuch.pdf`, **(S)** geschätzt oder abgeleitet.

Pro-MB ist das älteste der drei Vorbilder. Es ist neutral grau statt violett getönt, die Regler sind plastisch wie bei Pro-L 2, und die Bandfarben sind greller als bei Pro-Q 4.

## 1. Fenster und Aufteilung

Seitenverhältnis 1,54 : 1 (900 × 584 pt, M), also etwas höher als die beiden anderen. Feste Größen laut Handbuch: Medium (die ursprüngliche Größe), Large, Extra Large; dazu Vollbild, Skalierung und freies Ziehen am Rand (H, S. 18/19). Ich nehme an, dass 900 × 584 pt Medium ist (S).

| Bereich | Lage (pt bei 900 × 584) | Anteil | Streckt sich mit? |
|---|---|---|---|
| Kopfleiste | y 0 … 33; Logo-Lasche x 0 … 280 | 5,7 % H | Höhe fest |
| Display (Bänder, Kurven, Analyzer) | x 0 … 873, y 33 … 559 | 97 % B, 90 % H | ja, in beide Richtungen |
| Kurvenbereich von +Bereich bis −Bereich | y 50 … 338 (bei ±12 dB: 12 pt je dB), Nulllinie y 194 | 49,3 % H | wächst mit der Höhe |
| Raum unter −Bereich | y 338 … 532 (graue Skala −60 … −100 dB) | 33 % H | wächst mit |
| Frequenzachse (Zahlen) | Grundlinie y 553 | bei 94,7 % H | Höhe fest |
| Gelbe dB-Skala | Zahlen rechtsbündig bei x 845 | 93,8 % B | x folgt dem rechten Rand |
| Graue dB-Skala | Zahlen rechtsbündig bei x 868 | 96,4 % B | x folgt dem rechten Rand |
| Ausgangspegel | zwei Balken x 875 … 887 und 888,5 … 900, y 55 … 559 | 2,9 % B | Höhe wächst mit |
| Linie des freien Auslösebereichs | y 356, x 20 … 860 | bei 61 % H | nur im Expertenteil bei „Free“ |
| Schwebendes Band-Bedienfeld | x 78,5 … 661,5 breit (583 pt mit Expertenteil, 450 pt ohne), y 377 … 537 (160 pt) | 64,7 % B, 27,4 % H | Größe fest, wandert waagerecht mit dem Band |
| Fußleiste | y 559 … 584 | 4,3 % H | Höhe fest |

```
+------------------------------------------------------------------------------------+
| [Zeichen  Gerätename]      <- ->  A/B Copy   <|   Presetname   |>      Help    [ ] |  Kopf 5,7 %
|:      :                 :     :              :              :        [12 dB] 0 -2.2|
|: Band :                 : Band:              :    Band      :           +9  -10  ||
|:  1   :                 :  2  :              :      3       :           +6  -20  ||
|:      :      ___________:_____:______________:______________:___        +3       ||
|---o---:-----/-----------:--O--:--------------:--------------:---\------- 0  -30  ||  Nulllinie bei 33,2 % H
|:      :    Summenkurve (gelb) :              :              :           -3  -40  ||
|:      :                 :\___/:              :      o       :           -6  -50  ||
|:      :                 :     :              :              :          -12  -60  ||  −Bereich bei 57,9 % H
|   ----------------<|=========|>------------------------------------------   -70  ||  freier Auslösebereich
|      .------------------^-----------------------------.--------------.      -80  ||
|      |(o) (o)   (o)    (o)     (o)     (o)        v x | [Band|Free]  |E     -90  ||
|      | THRESH  RANGE  ATTACK  RELEASE  OUTPUT        | [In|Ext]     |X          ||  Band-Bedienfeld
|      | [COMPRESS|EXPAND] [RATIO] [KNEE] [LOOKAHEAD]   | [Audition]   |P    -100  ||
|      '------------------------------------------------'--------------'           ||
|     50      100     200       500     1k      2k       5k     10k     20k         |  Frequenzachse
| o MIDI Learn v   Dynamic Phase   Oversampling: Off   Lookahead: On   Analyzer: Pre+Post   100% 0.0 dB 0.0 dB ⤢|
+------------------------------------------------------------------------------------+
```

**Waagerechte Achse (M).** Logarithmisch, 279 pt je Dekade (31 % B). 100 Hz liegt bei x 162,5, 1 kHz bei 441,5, 10 kHz bei 720,5, 20 kHz bei 804,5. Der linke Rand entspricht etwa 26 Hz. Rasterlinien bei 30, 40 … 90, 100, 200 … 900, 1k … 9k, 10k, 20k Hz; beschriftet sind 50, 100, 200, 500, 1k, 2k, 5k, 10k, 20k. Ziehen an der Achse zoomt und verschiebt, Doppelklick stellt zurück (H, S. 10).

**Senkrechte Aufteilung (M, H).** Die gelbe Skala gehört zu Bandkurven, Bereich und Summenkurve; die graue zu Analyzer und Ausgangspegel und reicht fest von 0 bis −100 dB (H, S. 20/21). Gelb +Bereich liegt auf der Höhe von Grau 0 dB, Gelb −Bereich auf der Höhe von Grau −60 dB. Der gelbe Bereich belegt also immer die oberen 60 % des Kurvenfelds, die unteren 40 % gehören dem Analyzer und dem Bedienfeld. Bei ±12 dB sind das 12 pt je dB (gelb) und 4,8 pt je dB (grau). Bereich wählbar: ±3, ±6, ±12, ±30 dB, mit selbsttätiger Erweiterung beim Ziehen über den Rand (H, S. 10).

## 2. Farben

### Flächen und Raster

| Rolle | Farbe | Quelle |
|---|---|---|
| Kopfleiste | Verlauf `#2e2e2e` oben nach `#424242` unten; Logo-Lasche fast schwarz mit runder rechter Kante | M |
| Hintergrund Display | senkrechter Verlauf, rein grau: `#373737` (oben), `#313131` (y 100), `#2a2a2a` (Nulllinie), `#212121` (y 250), `#1a1a1a` (y 300), `#161616` (y 350) | M, Hauptfarbe je Zeile |
| Rasterlinie | `#5a5a5a` auf `#373737`, also Weiß mit etwa 17 % Deckkraft, 1 Gerätepixel; waagerecht alle 3 dB der gelben Skala | M |
| Fußleiste | `#2e2e2e` | M |
| Feld des Bereichsknopfs („12 dB“) | `#494949`, Ecken 4 pt | M |
| Schacht des Ausgangspegels | `#141414`; nicht leuchtende Segmente `#303030` bis `#3f3f3f` | M |

### Kurven, Bänder, Füllungen

| Rolle | Farbe und Deckkraft | Quelle |
|---|---|---|
| Summenkurve (aktueller Frequenzgang mit Dynamik) | Gelb `#fbcc2a`, 2 pt, deckend | M |
| Bandstreifen (Fläche zwischen den Übergangsfrequenzen, ganze Displayhöhe) | Bandfarbe mit etwa 8 % Deckkraft: Magenta ergibt `#3a2e3a`, Blau `#32363e`, Grün `#353d32` auf Grund `#353535` | M |
| Übergangslinie | senkrecht, gestrichelt (3 pt Strich, 1 pt Lücke), 1 Pixel, Bandfarbe zu Weiß gemischt (`#877b85` bei Magenta, `#828692` bei Blau) | M |
| Bandkurven | zwei dünne Kurven (1 pt) in kräftiger Bandfarbe (`#ba28be` Magenta, `#2682e5` Blau, `#3ed110` Grün): eine auf dem Ausgangspegel des Bands, eine bei Pegel plus Bereich. Außerhalb des Bands laufen beide auf die Nulllinie zurück | M |
| Fläche zwischen beiden Bandkurven (möglicher Regelbereich) | Bandfarbe mit 20 bis 25 % Deckkraft (`#3d0e3d` Magenta, `#313e61` Blau, `#2d5225` Grün) | M |
| Bereichslinie | kurze waagerechte Linie im Bandstreifen auf Höhe Pegel plus Bereich, Bandfarbe matt (`#695069` bei Magenta) mit weichem Schein; zum Ziehen | M (`pdf/bilder/b-011.png`), H S. 10 |

### Bandfarben

Belegt ist die Nummer für drei Bänder: Im Testbericht trägt das grüne Band die 3 (`bilder/sos-1.jpg`), im Herstellerbild das violette die 4 (`bilder/produkt-feature-1.jpg`) und das rote die 5 (`bilder/produkt-feature-2.jpg`). Die Bänder 1, 2 und 6 sind aus der Reihenfolge von links nach rechts in der großen Ansicht abgeleitet (S). Pro-MB hat höchstens sechs Bänder.

| Band | Farbton | Hex (Punktmitte) | Quelle |
|---|---|---|---|
| 1 (S) | Magenta | `#ff39fe` | große Ansicht |
| 2 (S) | Blau | `#67a5fd` | große Ansicht |
| 3 | Hellgrün | `#95f76b` | große Ansicht, `sos-1.jpg` |
| 4 | Violett | etwa `#a070ff` (S); Fläche gemessen `#7e3acd` | `produkt-feature-1.jpg` |
| 5 | Rot | `#ef4e60` | `produkt-feature-2.jpg` |
| 6 (S) | Türkis | `#41eefb` | `produkt-feature-2.jpg` |

### Analyzer, Pegel, Akzente

| Rolle | Farbe | Quelle |
|---|---|---|
| Spektrum nach der Bearbeitung | Linie `#82857f`, 1 pt, darunter Fläche Weiß mit etwa 8 % (`#363833`) | M |
| Spektrum vor der Bearbeitung | nur Fläche, Weiß mit etwa 3 % (`#2d2d2d` auf `#292929`), mit schwacher heller Kante | M |
| Spektrum der Sidechain | Vorlage fehlt; Vorschlag wie im heutigen EQ `theme::EQ_SIDECHAIN` | S |
| Ausgangspegel, Segmente | unten Grün `#629f01`, Mitte `#97c901`, oben Gelbgrün `#c2eb31` bis `#e6f134` | M |
| Haltemarke am Pegel | gelber Strich `#f9e105` | M |
| Zahl über dem Pegel | `#7b7b7b`; daneben ein Übersteuerungszeichen, Klick setzt zurück | M, H S. 22 |
| Gelbe Skala | `#eab82d` | M |
| Graue Skala, Frequenzzahlen | `#939393` | M |
| Akzent Gelb (gewählte Schalterhälfte, Bereichsknopf-Text, A von A/B) | Leuchtstreifen `#f7cd01`, Text `#facb2a` | M |
| Akzent Rot (Bypass an) | rotes Licht im Knopf; Oberkante des Ausgangsknopfs rot bei globalem Bypass | H S. 11, 22 |
| Akzent Blau (Freeze) | blauer Strich über dem Analyzer-Knopf | H S. 20 |
| Pegelring am Threshold-Regler | Grün `#87b701`, Gelb `#ceba02`, Orange `#e79601` im Verlauf | M |

### Bedienfeld und Regler

| Rolle | Farbe | Quelle |
|---|---|---|
| Fläche des Bedienfelds | Verlauf `#2e2e2e` oben nach `#393939` unten, deckend; helle Oberkante `#4c4a4d`, dunkle Fuge außen, weicher Schatten nach unten | M |
| Reglerkappe | Verlauf `#82817d` oben nach `#60605e` unten | M |
| Reglerring | `#5a5a5a`, dunkle Fuge `#101010` | M |
| Zeigerkeil | `#f1f1f1` bis `#e3e3e3`, dunkler Strich | M |
| Zweiteilige Schalter (COMPRESS/EXPAND, Band/Free, In/Ext) | Verlauf `#5b5b59` nach `#424141`, Text `#f6f6f6` (aktiv) oder `#cacaca`; an der Außenkante der aktiven Hälfte ein gelber Leuchtstreifen | M |
| Schieber (RATIO, KNEE, LOOKAHEAD, STEREO LINK) | Bahn `#3d3d3d`, gefüllter Teil `#515151` bis `#5a5a59` | M |
| Kleine Knöpfe (Bypass, Löschen, Audition) | `#3a3a3a` bis `#5e5e5e`, Symbol hell | M |
| Lasche „EXPERT“ | fast schwarz, Text `#7f7f7f`, senkrecht | M |
| Griffe am freien Auslösebereich | hellgraue Dreiecke `#b8b8b8`; Linie dazwischen Blau `#1b3dd2` mit hellerem Rand `#3a69dd` (Farbe des gewählten Bands, in `produkt-feature-2.jpg` rot) | M |
| Knöpfe im Bandstreifen (S, M, Flanke) | Grau mit Bandfarbe getönt (`#5a425a`, `#493e49` bei Magenta), Zeichen hell `#ad9aad` | M (`b-011.png`) |

### Zustände

| Zustand | Aussehen | Quelle |
|---|---|---|
| Band nicht gewählt | Punkt ohne Ring; Streifen, Kurven und Fläche wie oben | M |
| Maus über Band | im Streifen erscheinen S und M (oben links), die Flankenknöpfe an beiden Übergängen, die Bereichslinie; die Übergangslinien lassen sich ziehen | H S. 10, M (`b-011.png`) |
| Band gewählt | weißer Ring um den Punkt, Bedienfeld erscheint; der Pfeil oben am Feld hat einen Schein in Bandfarbe, bei mehreren Bändern in Gelb | H S. 11, M |
| Band umgangen | Band im Display gedimmt, Bypass-Knopf leuchtet rot | H S. 11 |
| Band stumm oder solo | S oder M hervorgehoben (S: gelb für Solo, rot für Stumm) | H S. 10, Farbe S |
| Regler überfahren | leuchtet auf, Wertfeld mit Name und Wert | H S. 8 |
| Band wird gezogen | helles Schild am Punkt mit Bandname, Pegel und Mittenfrequenz („Band 4 / +2.44 dB / 994.91 Hz“) | M (`produkt-feature-1.jpg`) |
| Globaler Bypass | Display dunkelt ab, rotes Licht im Bypass-Knopf, rote Oberkante am Ausgangsknopf | H S. 22 |

## 3. Schrift

Dieselbe Schriftart wie bei den beiden anderen Vorbildern: serifenlos, offen, breit, Ziffern gleich breit. Wie Pro-L 2 setzt Pro-MB die Namen der Regler in Großbuchstaben mit leichter Sperrung. In OSYNTH: Inter, Namen über `malen::text_gesperrt`.

| Rolle | Größe (pt bei 584 pt Höhe) | Anteil H | Gewicht, Schreibung | Farbe |
|---|---|---|---|---|
| Kopfleiste | 11,5 | 2,0 % | Regular | `#e4e4e4` |
| Fußleiste | 11,5 | 2,0 % | Regular | Wert `#e4e4e4`, Vorsatz `#909090` |
| Gelbe Skala | 10,5 | 1,8 % | Medium | `#eab82d` |
| Graue Skala, Frequenzachse | 10,5 | 1,8 % | Regular | `#939393` |
| Bereichsknopf | 11 | 1,9 % | Medium | `#facb2a` |
| Reglername (THRESHOLD, RANGE, MODE …) | 9,5 | 1,6 % | Medium, Großbuchstaben, gesperrt | `#b8b8b8` |
| Skalenenden („−90 dB“, „0 dB“, „1:1“, „HARD“) | 8,5 | 1,5 % | Regular | `#717171` |
| Schaltertext (COMPRESS, EXPAND) | 9,5 | 1,6 % | Medium, Großbuchstaben, gesperrt | `#f6f6f6` |
| Schaltertext (Band, Free, In, Ext, Audition) | 11 | 1,9 % | Regular | `#cacaca` |
| „EXPERT“ auf der Lasche | 9, senkrecht | 1,5 % | Medium, gesperrt | `#7f7f7f` |
| Schild am Punkt | Name 10 Semibold, Werte 10 Regular | 1,7 % | | dunkel auf `#e0e0e0` |

In OSYNTH: `FS_MIKRO` (9) für 8,5, `FS_KLEIN` (10) für 9,5, `FS_NEBEN` (11), `FS_TEXT` (12) für 11,5.

## 4. Bedienelemente einzeln

### Drehregler

Plastisch wie bei Pro-L 2, aber grau. Fünf Stück in der oberen Reihe des Bedienfelds.

| Teil | Maß und Farbe | Quelle |
|---|---|---|
| Kappe (THRESHOLD, RANGE, ATTACK, RELEASE) | 54 pt Durchmesser, Verlauf von oben hell nach unten dunkel | M |
| Ring | 66 pt Außendurchmesser, 6 pt breit, mit kurzen Teilstrichen, unten offen (270° von 7:30 bis 4:30 Uhr); oben in der Mitte ein Strich als Nullmarke | M |
| Zeiger | heller Keil in Tropfenform am Kappenrand mit dunklem Strich, wie bei Pro-L 2 | M |
| THRESHOLD | statt des grauen Rings ein Pegelring: zeigt den Pegel des Auslösesignals als Bogen von Grün über Gelb nach Orange | M, H S. 11 |
| OUTPUT | kleinere Kappe (38 pt) für den Pegel, darum ein eigener Ring (54 pt) für das Mitte/Seite-Verhältnis mit eigenem Keil; Skalenenden „M −30 dB“ und „+30 dB S“ | M, H S. 11 |
| Skalenenden | direkt unter dem Regler, links Kleinstwert, rechts Größtwert | M |
| Name | unter den Skalenenden (bei Pro-L 2 steht er über dem Regler) | M |

Wertebereiche aus den Skalenenden: THRESHOLD −90 … 0 dB, RANGE −30 … +30 dB, ATTACK 0 … 100 %, RELEASE 0 … 100 %, OUTPUT −30 … +30 dB (M). Attack und Release tragen Prozent, weil die wirklichen Zeiten vom Material und von der Lage des Bands abhängen (H, S. 11).

Verhalten (H, S. 8): senkrecht ziehen auf der Kappe; am Keil greifen und im Kreis führen; Mausrad, auch über dem Pan-Ring; Doppelklick für die Texteingabe; Strg+Klick setzt zurück; Umschalt stellt fein; Alt koppelt (am OUTPUT-Regler: Pegel und Mitte/Seite-Ring so, dass bei Nur-Mitte-Bearbeitung die Seite unverändert bleibt, S. 12).

### Schalter und Schieber

| Element | Aussehen | Quelle |
|---|---|---|
| MODE | zweiteiliger Schalter COMPRESS und EXPAND, 137 × 24 pt, Ecken 4 pt; die aktive Hälfte trägt außen einen gelben Leuchtstreifen (3 pt breit) und helleren Text | M |
| RATIO | waagerechter Schieber 76 × 16 pt; der gefüllte Teil ist der Wert, kein eigener Griff; darunter „1:1“ und „∞:1“ | M |
| KNEE | Schieber, „HARD“ und „SOFT“ | M |
| LOOKAHEAD | Schieber, „0 ms“ und „20 ms“ | M |
| Bypass des Bands | oben links im Feld, 15 pt, Ein-Symbol; gedrückt halten umgeht nur vorübergehend | M, H S. 11 |
| Band-Preset | kleines Dreieck oben rechts im Hauptteil: Menü zum Speichern und Laden von Bandeinstellungen; „Default“ überschreiben ändert die Vorgabe für neue Bänder | M, H S. 12 |
| Löschen | ✕ oben rechts, 15 pt | M |
| EXPERT | senkrechte Lasche am rechten Rand des Felds mit Doppelpfeil; klappt den Expertenteil auf und zu, für alle Bänder gemeinsam | M, H S. 12 |

### Expertenteil

Rechts am Bedienfeld, 133 pt breit, mit eigener, etwas dunklerer Fläche (M, `pdf/bilder/b-019.png`):

- **Band / Free**: zweiteiliger Schalter (90 × 20 pt). „Free“ blendet über dem Feld die Linie des freien Auslösebereichs ein.
- **In / Ext**: zweiteiliger Schalter, interne oder externe Sidechain.
- **Audition**: Knopf über die volle Breite; einmal klicken schaltet um, gedrückt halten hört nur vorübergehend ab.
- Darunter der Name **SIDE CHAIN**.
- **STEREO LINK**: Schieber 90 × 16 pt mit „0%“ und „100%“ darunter und einem kleinen Knopf „MID“ oder „SIDE“ rechts. Die erste Hälfte des Schiebers stellt die Kopplung von 0 bis 100 %, die zweite blendet zur Bearbeitung nur der Mitte oder nur der Seite (H, S. 14).

**Linie des freien Auslösebereichs:** eine waagerechte graue Linie (2 pt, `#525252`) knapp über dem Bedienfeld über fast die ganze Displaybreite. Zwei dreieckige Griffe (12 pt) begrenzen den Bereich; das Stück dazwischen ist 4 pt dick in der Farbe des Bands. Ein dünner senkrechter Strich verbindet die Linie mit dem Schalter Band/Free.

### Punkte und Knöpfe im Display

| Element | Maß und Aussehen | Quelle |
|---|---|---|
| Bandpunkt, nicht gewählt | Scheibe 12 pt in Bandfarbe, dunkle Kontur 1 pt | M |
| Bandpunkt, gewählt | Scheibe 13 pt, grauer Schatten 1 pt, weißer Ring 2 pt, dunkle Kontur; gesamt 20 pt | M |
| Lage des Punkts | waagerecht auf der Mittenfrequenz des Bands, senkrecht auf seinem Ausgangspegel | H S. 9 |
| S und M | zwei Quadrate übereinander, je 11 pt, oben links im Bandstreifen, 10 pt von der linken Übergangslinie | M (`b-011.png`) |
| Flankenknopf | 16 pt Quadrat mit runden Ecken an jeder Übergangslinie auf Höhe des Punkts, zeigt die Form der Flanke; Flanke 6 bis 48 dB/Okt je Seite | M, H S. 10 |
| Teilen und Lösen | an einer gemeinsamen Übergangslinie zweier Bänder oben zwei Knöpfe übereinander (je 16 pt): `+` legt ein Band dazwischen an, das zweite löst die Bänder voneinander | M (`b-010.png`), H S. 9 |
| `+` zum Anlegen | erscheint oben im Display beim Überfahren einer freien Stelle oder eines Bands | H S. 9 |

### Schwebendes Band-Bedienfeld

**Lage.** Unten im Display, unter den gewählten Bändern (H, S. 11). Oben an der Kante sitzt ein kleiner Pfeil (15 pt breit, 8 pt hoch), der auf das Band zeigt, mit einem Schein in Bandfarbe.

**Form.** Rechteck mit runden Ecken (8 pt), 450 × 160 pt, mit Expertenteil 583 pt.

**Inhalt** (x und y in pt ab linker oberer Ecke des Felds; M):

| x (Mitte) | y (Mitte) | Element |
|---|---|---|
| 18 | 11 | Bypass des Bands |
| 56 | 45 | Regler THRESHOLD mit Pegelring |
| 141 | 45 | Regler RANGE |
| 230 | 45 | Regler ATTACK |
| 314 | 45 | Regler RELEASE |
| 403 | 45 | Regler OUTPUT mit Mitte/Seite-Ring |
| je Regler | 83 | Skalenenden |
| je Regler | 95 | Name |
| 439 | 11 | Band-Preset (Dreieck) |
| 91 | 125 | Schalter COMPRESS / EXPAND (x 23 … 160), Name MODE bei y 147 |
| 216 | 120 | Schieber RATIO (x 178 … 254), Enden bei y 136, Name bei y 147 |
| 308 | 120 | Schieber KNEE (x 270 … 345) |
| 400 | 120 | Schieber LOOKAHEAD (x 362 … 437) |
| 510 | 22 | Schalter Band / Free (x 465 … 555, im Expertenteil) |
| 510 | 48 | Schalter In / Ext |
| 510 | 74 | Knopf Audition |
| 510 | 95 | Name SIDE CHAIN |
| 510 | 120 | Schieber STEREO LINK mit „MID“-Knopf, Name bei y 147 |
| 571 | 11 | Löschen |
| 575 | 80 | Lasche EXPERT (x 567 … 583, y 38 … 122) |

### Analyzer-Feld und Ausgangsfeld

Beide klappen beim Überfahren ihres Knopfs in der Fußleiste nach oben auf; ein Klick hält sie offen (H, S. 21/22).

**Analyzer-Feld** (`pdf/bilder/b-031.png`, 126 × 110 pt): oben die Schalter Pre, Post, SC (gelber Leuchtstreifen links, wenn an) und Freeze (Schneeflocke); darunter drei Zeilen Name und Wert: Resolution (Low 1024, Medium 2048, High 4096, Maximum 8192), Speed, Tilt (Standard 4,5 dB/Oktave).

**Ausgangsfeld** (`pdf/bilder/b-034.png`, 120 × 100 pt, oben mit zwei Bögen): zwei Regler nebeneinander, links Eingangspegel mit Pan-Ring, rechts Ausgangspegel mit Pan-Ring (je 38 pt Kappe); darunter links der globale Bypass als kleiner Knopf, rechts der Mix-Schieber (0 bis 200 %); in der Fußleiste die drei Werte Mix, Eingang, Ausgang („75%“, „−7.0 dB“, „+6.0 dB“).

## 5. Anzeigen

**Bänder im Spektrum.** Jedes Band ist ein senkrechter Streifen über die ganze Displayhöhe zwischen seinen beiden Übergangsfrequenzen, leicht in Bandfarbe getönt, begrenzt von gestrichelten Linien. Zwischen zwei Bändern darf das Spektrum frei bleiben; dort ist der Grund ungetönt (H, S. 9). Liegen zwei Bänder aneinander, teilen sie eine Übergangslinie.

**Kurven je Band.** Zwei Kurven in Bandfarbe: die Pegelkurve (Ausgangspegel des Bands über die Frequenz, mit den Flanken an den Übergängen) und die Bereichskurve (Pegel plus Range). Die Fläche dazwischen ist gefüllt und zeigt, wie weit das Band regeln kann. Bei negativem Bereich liegt sie unter der Pegelkurve, bei positivem darüber. Die Flankensteilheit an den Übergängen ist an der Form zu sehen (M, große Ansicht).

**Summenkurve.** Gelb und dick, zeigt den Frequenzgang im Augenblick, also mit der gerade anliegenden Regelung. Sie bewegt sich zwischen Pegelkurve und Bereichskurve (H, S. 9). Das ist zugleich die Anzeige der Pegelminderung je Band; ein eigenes Meter je Band gibt es im Display nicht.

**Pegel des Auslösesignals.** Als Ring um den THRESHOLD-Regler (H, S. 11).

**Analyzer.** Vor, nach und Sidechain einzeln schaltbar. Darstellung als geglättete Fläche bis zum unteren Rand, nach der Bearbeitung zusätzlich mit heller Linie. Skala grau, 0 bis −100 dB. Abfallgeschwindigkeit über „Speed“, ohne Zahlenangabe; Freeze hält das Maximum (H, S. 20).

**Ausgangspegel.** Zwei Balken ganz rechts aus waagerechten Segmenten (3 pt hoch, 1 pt Lücke, je 12,5 pt breit), graue Skala. Darüber der Höchstwert als Zahl mit Übersteuerungszeichen; Klick setzt zurück (H, S. 22).

**Achsen.** Frequenzzahlen unten im Display ohne Einheit („50“, „1k“), 6 pt über der Fußleiste. Gelbe Skala mit Vorzeichen in 3-dB-Schritten bei ±12 dB (für ±30 dB 10-dB-Schritte, `produkt-feature-3.jpg`), graue in 10-dB-Schritten.

## 6. Verhalten

Alle Angaben aus `pdf/handbuch.pdf`.

| Ereignis | Wirkung | Seite |
|---|---|---|
| Klick ins leere Display | erstes Band mit Standardbreite; Mausrad ändert die Breite | 9 |
| Maus über freier Stelle oder Band, Klick auf `+` oben | weiteres Band | 9 |
| Gelbe Summenkurve ziehen oder Doppelklick auf freie Stelle | weiteres Band; man kann sofort weiterziehen | 9 |
| Klick in ein Band | Band gewählt | 9 |
| Rechteck auf dem Hintergrund | benachbarte Bänder gewählt | 9 |
| Strg+Klick, Umschalt+Klick | Band dazu wählen, Reihe wählen | 9 |
| Klick auf freie Stelle | Auswahl aufgehoben | 9 |
| Punkt ziehen | senkrecht Pegel, waagerecht Mittenfrequenz; alle gewählten Bänder gemeinsam. Andere Bänder werden erst zusammengeschoben, dann mitgeschoben | 9 |
| Ziehen ist zunächst auf eine Richtung beschränkt | Alt hebt die Beschränkung auf (umgekehrt wie bei Pro-Q 4) | 9 |
| Mausrad oder Strg+senkrecht ziehen | Breite des Bands | 9 |
| Umschalt beim Ziehen | fein | 9 |
| Band nah an ein anderes oder an den Rand schieben | rastet ein; die Bänder teilen dann eine Übergangslinie | 9 |
| Maus über gemeinsamer Übergangslinie | Knöpfe Teilen und Lösen | 9 |
| Übergangslinie ziehen | nur dieser Übergang | 10 |
| Flankenknopf | Flanke 6 … 48 dB/Okt; mehrere Flankenknöpfe per Rechteck wählen und gemeinsam ändern | 10 |
| Bereichslinie ziehen | Range | 10 |
| S oder M klicken, halten, Strg+Klick | Solo oder Stumm; nur solange gedrückt; ausschließlich | 10 |
| Doppelklick auf Übergangslinie, Flankenknopf, Bereichslinie | Texteingabe | 10 |
| Doppelklick auf den Punkt | Eingabe des Pegels; Tab wechselt zur Mittenfrequenz | 10 |
| Bypass-Knopf im Feld halten | Band nur vorübergehend umgangen | 11 |
| Mehrere Bänder gewählt | das Bedienfeld stellt alle gemeinsam | 12 |
| Analyzer- oder Ausgangsknopf überfahren | Feld klappt auf; Klick hält es offen | 21/22 |
| Text der Ausgangswerte ziehen, Doppelklick | Wert direkt ändern, eintippen; Alt koppelt Eingang und Ausgang gegenläufig | 22 |
| MIDI Learn | Oberfläche dunkelt ab, belegbare Regler hervorgehoben, Schildchen mit Controller-Nummer, roter Rahmen am gewählten | 23 |

Bänder verschwinden über ✕ im Bedienfeld; Rückgängig stellt sie wieder her (S. 11).

## 7. Vollständige Liste der Bedienelemente

Lage in Prozent der Breite, gemessen an der großen Ansicht.

**Kopfleiste (Mitte bei y 3,3 % H)**

| Nr. | Element | x |
|---|---|---|
| K1 | Zeichen und Gerätename auf Lasche | 0 … 31 % |
| K2 | Rückgängig | 36,9 % |
| K3 | Wiederholen | 40,1 % |
| K4 | A/B | 45,5 % |
| K5 | Copy | 49,3 % |
| K6 | Voriges Preset ◀ | 56 % |
| K7 | Presetname | Mitte 70 % |
| K8 | Nächstes Preset ▶ | 84 % |
| K9 | Help (unter anderem „Auto-Adjust Display Range“) | 92 % |
| K10 | Vollbild | 97,8 % |

**Display**

| Nr. | Element | Lage |
|---|---|---|
| D1 | Bereichsknopf (±3/6/12/30 dB) | rechts oben, x 89,7 … 94,6 %, y 7,2 … 10,1 % H |
| D2 | Höchstwert des Ausgangspegels mit Übersteuerungszeichen | über dem Pegel, y 7,3 % H |
| D3 | Gelbe und graue Skala | rechts |
| D4 | Ausgangspegel | ganz rechts |
| D5 | Frequenzachse (ziehen zum Zoomen) | unten |
| D6 | `+` zum Anlegen | oben im Display, an der Mausstelle |
| D7 | Je Band: Punkt, zwei Übergangslinien, zwei Flankenknöpfe, Bereichslinie, S, M | im Bandstreifen |
| D8 | Je gemeinsamer Übergangslinie: Teilen, Lösen | oben an der Linie |
| D9 | Band-Bedienfeld: Bypass, THRESHOLD, RANGE, ATTACK, RELEASE, OUTPUT mit Mitte/Seite-Ring, MODE, RATIO, KNEE, LOOKAHEAD, Band-Preset, Löschen, EXPERT | unten |
| D10 | Expertenteil: Band/Free, In/Ext, Audition, STEREO LINK mit MID/SIDE | rechts am Feld |
| D11 | Linie des freien Auslösebereichs mit zwei Griffen | über dem Feld |

**Fußleiste (Mitte bei y 97,8 % H)**

| Nr. | Element | x |
|---|---|---|
| F1 | MIDI-Licht (zeigt, ob MIDI an ist) | 1,4 % |
| F2 | MIDI Learn | 3,3 … 9 %, Menüpfeil bei 11,2 % |
| F3 | Verarbeitungsmodus (Linear Phase, Dynamic Phase, Minimum Phase) | 18 … 26 % |
| F4 | Oversampling (Off, 2x, 4x) | Vorsatz 31,7 … 39,4 %, Wert 40,6 … 42,2 % |
| F5 | Lookahead (On, Off; global) | Vorsatz 47,9 … 54 %, Wert 55,1 … 56,6 % |
| F6 | Analyzer | Vorsatz 61,8 … 66,8 %, Wert 69,5 … 74,3 % |
| F7 | Mix | 82,5 … 85,3 % |
| F8 | Eingangspegel | 86,8 … 90,1 % |
| F9 | Ausgangspegel | 91,6 … 95 % |
| F10 | Fenstergröße (Medium, Large, Extra Large, Skalierung) | 98,3 % |

F7 bis F9 bilden zusammen den Ausgangsknopf, über dem das Ausgangsfeld aufklappt; der globale Bypass sitzt im Ausgangsfeld (H, S. 22).

## 8. Was eigene Namen braucht

| Stelle im Vorbild | Was dort steht | Vorschlag für OSYNTH |
|---|---|---|
| Lasche oben links | Herstellerzeichen, Herstellername mit Unterzeile, Produktname in Gelb `#fdcc25` | Zeichen von OSYNTH in Grau, „Multiband-Dynamik“ in `#fdcc25`, gleiche Form und Lage |
| Fenstertitel | Hersteller und Produkt | „Multiband-Dynamik · Spurname“ |
| Presetnamen („Enhance“, „Default Setting“) | eigene Namen des Herstellers | eigene Presets; Standard „Grundeinstellung“ |
| Schild am Punkt | „Band 4“ | „Band 4“ ist neutral und kann bleiben |
| Verarbeitungsmodus „Dynamic Phase“ | Name des Herstellers für sein eigenes Verfahren | eigener Name für das Verfahren von Paket MB; „Linear Phase“ und „Minimum Phase“ sind Fachbegriffe |
| Help-Menü, Hilfeblasen | Produktname | eigene Texte |

Zeichen, Symbole und Schrift des Vorbilds werden nicht übernommen.

## 9. Umsetzung in OSYNTH

Das Gerät ist neu; es gibt noch keine Oberfläche dafür.

**Was schon da ist**

- `eigen/kurve.rs`: `Achsen`, `raster`, `punkte`, `flaeche`, `glaetten` für Kurvenfeld und Analyzer. Wie beim EQ fehlt die zweite Skala und die feste Teilung „oberer Bereich gelb, darunter weiter grau“.
- `eigen/rack.rs`: `flaeche_senkrecht` (Verläufe von Kopf, Feld, Schaltern), `verlauf_kreis` (Kappe), `schatten`, `rack::regler` und `rack::umschalter` als Vorlage für plastische Regler und zweiteilige Schalter, `rack::meter` für das Segment-Meter.
- `eigen/eq.rs`: Auswahl mehrerer Bänder, Rechteckauswahl, Ziehen mit Zusatztasten, Texteingabe. Das Verhalten lässt sich übernehmen.
- `widgets::bogen` für den Pegelring am THRESHOLD-Regler und den Mitte/Seite-Ring.

**Was neu gebraucht wird**

1. Palette des Geräts an einer Stelle; Ausnahme in `crates/osynth/tests/designsystem.rs`.
2. Bandstreifen mit gestrichelten Übergangslinien und die Logik „Bänder schieben, einrasten, teilen, lösen“. Das Modell von Paket MB muss dafür freie Lücken zwischen Bändern kennen.
3. Fläche zwischen zwei Kurven (Pegel und Bereich) als Streifen-Netz.
4. Regler mit Tropfenkeil und Skalenenden (gemeinsam mit UI-L bauen), dazu der Doppelregler OUTPUT mit zwei Ringen.
5. Bogen mit Farbverlauf (Pegelring).
6. Schieber ohne Griff, zweiteiliger Schalter mit Leuchtstreifen.
7. Knöpfe, die nur beim Überfahren eines Bands erscheinen (S, M, Flanke, Teilen, Lösen, `+`).
8. Linie des freien Auslösebereichs mit zwei Griffen.
9. Aufklappfelder über der Fußleiste (gemeinsam mit UI-Q und UI-L).

**Reihenfolge**

1. Palette, Fenster, Kopf- und Fußleiste, Hintergrund, Raster, beide Skalen, Frequenzachse.
2. Bandstreifen, Punkte, Pegel- und Bereichskurven mit Fläche, Summenkurve.
3. Anlegen, Wählen, Ziehen, Einrasten, Teilen, Lösen, Löschen.
4. Band-Bedienfeld mit fünf Reglern, MODE und drei Schiebern.
5. Knöpfe im Streifen: Flanke, Bereichslinie, S, M.
6. Expertenteil und Linie des freien Auslösebereichs.
7. Analyzer mit Feld, Ausgangspegel, Ausgangsfeld.
8. MIDI Learn, Vollbild.

## 10. Belege

Alle Dateien unter `~/.cache/osynth-vorlagen/multiband/`.

| Aussage | Vorlage | Art |
|---|---|---|
| Fenstergröße, Lagen, Anteile, Achsen, alle Farben der Flächen, Bänder, Regler, Pegel | `bilder/produkt-screenshot.jpg` (1801 × 1212) | M |
| Beschriftete Übersicht | `pdf/bilder/b-005.png` | M |
| Band-Bedienfeld | `pdf/bilder/b-013.png`, große Ansicht | M |
| Expertenteil, Linie des freien Auslösebereichs | `pdf/bilder/b-019.png`, große Ansicht, `bilder/produkt-feature-2.jpg` | M |
| Knöpfe im Bandstreifen, Bereichslinie | `pdf/bilder/b-011.png` | M |
| Teilen und Lösen | `pdf/bilder/b-010.png` | M |
| Regler und Keil | `pdf/bilder/b-007.png`, `b-013.png` | M |
| Bandfarben 3, 4, 5 mit Nummer | `bilder/sos-1.jpg`, `bilder/produkt-feature-1.jpg`, `bilder/produkt-feature-2.jpg` | M |
| Aneinanderliegende Bänder | `pdf/bilder/b-030.png`, `bilder/sos-1.jpg`, `bilder/sos-2.jpg` | M |
| Analyzer-Feld | `pdf/bilder/b-031.png` | M |
| Ausgangsfeld | `pdf/bilder/b-034.png` | M |
| MIDI Learn | `pdf/bilder/b-036.png` | M |
| Kennlinien der vier Dynamikarten (Schaubilder) | `pdf/bilder/b-014.png` bis `b-017.png` | M |
| Bedienung, Anlegen, Einrasten, Expertenteil, Analyzer, Ausgang | `pdf/handbuch.pdf` (Text in `pdf/using.txt`) | H |
| Nummern der Bänder 1, 2, 6; Farbe des violetten Punkts; Farben von Solo und Stumm; Farbe des Sidechain-Spektrums; Zustand „überfahren“; Dauer der Bewegungen | keine Vorlage | S |

Nicht ausgearbeitet: iOS-Ansicht.
