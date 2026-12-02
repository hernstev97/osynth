# Aussehen des Kanal-EQ: Vorbild Pro-Q 4

Stand: 02.12.2026, Auftrag 0291, Unterpaket D. Diese Datei beschreibt, wie das Vorbild aussieht und sich anfühlt, so genau, dass das Oberflächen-Paket UI-Q danach zeichnen kann. Was der EQ rechnet, steht in [eq-pro-q4-und-filter.md](eq-pro-q4-und-filter.md); die Bedienung im Display ist dort in Teil A5 schon belegt und wird hier nur ergänzt.

Die Vorlagen liegen außerhalb des Repos unter `~/.cache/osynth-vorlagen/eq/` (Liste in `quellen.md` dort). Ins Repo kommt davon nichts.

## Wie die Zahlen zu lesen sind

- **Punkte (pt)** sind logische Bildpunkte. Die große Herstelleransicht `bilder/produkt-screenshot.jpg` ist 2298 × 1380 Pixel groß und zeigt das Fenster in doppelter Auflösung, also 1149 × 690 pt. Das beschriftete Handbuchbild `pdf/bilder/b-005.png` zeigt dasselbe Fenster in einfacher Auflösung mit 1150 × 690 Pixeln. Alle Maße unten sind in pt bei dieser Größe und zusätzlich in Prozent der Fensterbreite (B) oder Fensterhöhe (H).
- **Farben** sind aus JPEG-Bildern abgegriffen. Flächen stimmen auf etwa ±4 je Kanal, dünne Linien und kleine farbige Punkte auf etwa ±10. Wo ich aus mehreren Bildern gemittelt habe, steht die Zahl der Bilder dabei.
- **(M)** gemessen im Bild, **(H)** aus dem Handbuchtext, **(S)** geschätzt oder abgeleitet.

## 1. Fenster und Aufteilung

Das Fenster hat das Seitenverhältnis 5 : 3 (1149 × 690 pt, M). Laut Handbuch gibt es die festen Größen Mini, Small, Medium (Standard), Large und Extra Large, dazu Vollbild und freies Ziehen am Fensterrand (H, S. 24/25). Welche feste Größe 1149 × 690 pt ist, sagt das Handbuch nicht; ich nehme Medium an (S).

Das Display füllt das ganze Fenster. Kopfleiste, Skalen, Pegelanzeige und das Band-Bedienfeld liegen darauf; nur die Fußleiste ist eine eigene Fläche.

| Bereich | Lage (pt bei 1149 × 690) | Anteil | Streckt sich mit? |
|---|---|---|---|
| Kopfzone (Logo, Rückgängig, A/B, Presets, Hilfe, Vollbild) | y 0 … 38, ohne eigene Fläche; nur das Logo sitzt auf einer Lasche (x 102 … 425, y 0 … 38) | 5,4 % H | Höhe fest, Abstände der Knöpfe wachsen mit der Breite |
| Display (Kurven, Analyzer) | x 0 … 1118, y 0 … 667 | 97 % B, 96,7 % H | ja, in beide Richtungen |
| Kurvenbereich von +Bereich bis −Bereich | y 54,5 … 480,5 (bei ±12 dB: 17,75 pt je dB) | 61,7 % H | siehe „Senkrechte Aufteilung“ |
| Raum unter −Bereich bis zur Frequenzachse | y 480,5 … 645 | 23,8 % H | siehe unten |
| Frequenzachse (Zahlen) | Grundlinie y 660 | bei 95,6 % H | Höhe fest |
| Gelbe dB-Skala (EQ) | Zahlen rechtsbündig bei x 1095 | 95,3 % B | x folgt dem rechten Rand |
| Graue dB-Skala (Analyzer, Pegel) | Zahlen rechtsbündig bei x 1120 | 97,5 % B | x folgt dem rechten Rand |
| Ausgangspegel | zwei Balken x 1125 … 1131 und 1137 … 1143, y 85 … 650 | 2,7 % B | Höhe wächst mit |
| Fußleiste | y 667 … 690 | 3,3 % H | Höhe fest |
| Schwebendes Band-Bedienfeld | 441 pt breit, 91 pt hoch plus Buckel (oben 25, unten 7); Unterkante 32 pt über der Fußleiste | 38,4 % B, 18 % H | Größe fest, wandert waagerecht mit dem Band |

```
+--------------------------------------------------------------------------------------+
|      [ Zeichen  Gerätename ]    <- ->   A/B Copy   <   Presetname   >   Help      [ ]|  Kopfzone 5 %
|                                                                        [12 dB]  0 -12|
|                 o                                                          +9  -10 ||||
|   ~~~~~ Summenkurve (gelb, dick) ~~~~~                                     +6  -20 ||||
|          farbige Bandflächen, dahinter Analyzer grau                       +3  -30 ||||
|---------o-----------------o---------------------------------------- 0 ----- 0  -45 ||||  Nulllinie bei 38,8 % H
|                                                                            -3  -50 ||||
|                                                                            -6  -70 ||||
|                                                                           -12  -90 ||||  −Bereich bei 69,6 % H
|                     .-----------^^^^^-----------.                              -100||||
|                     | (o) Form  FREQ GAIN  Q  < 2 > x |                        -110||||  Band-Bedienfeld
|                     '-----------------------------'                            -120||||
| /  (Zeichnen)                                                                        |
| ||| (Klaviatur)  20    50   100   200    500   1k    2k     5k    10k   20k          |  Frequenzachse
|    MIDI Learn v   Natural Phase  High  [ o Instanz ]  Analyzer: Pre+Post+SC  [] [] 100% 0.0 dB  ⤢|  Fußleiste 3,3 %
+--------------------------------------------------------------------------------------+
```

**Waagerechte Achse (M).** Logarithmisch, 313,5 pt je Dekade bei 1149 pt Breite (27,3 % B). Die Linie für 100 Hz liegt bei x 329, 1 kHz bei 642,5, 10 kHz bei 956. Der linke Fensterrand entspricht etwa 8,9 Hz, 30 kHz liegt bei x 1105, die Kurven laufen unter den Skalen weiter bis an den Pegelbalken. Rasterlinien stehen bei 15, 20, 30, 40 … 90, 100, 200 … 900, 1k, 2k … 9k, 10k, 20k Hz. Beschriftet sind 20, 50, 100, 200, 500, 1k, 2k, 5k, 10k, 20k.

**Senkrechte Aufteilung (M, mit offener Frage).** Die gelbe Skala läuft linear. In der großen Ansicht liegt +12 dB bei y 54,5, 0 dB bei y 267,5 und −12 dB bei y 480,5. Die graue Skala beginnt mit 0 dB auf derselben Höhe wie der obere gelbe Rand, und −90 dB liegt auf der Höhe des unteren gelben Rands. Darunter laufen beide Skalen mit gleicher Teilung weiter bis zur Frequenzachse, grau bis etwa −125 dB, gelb rechnerisch bis etwa −21 dB. In diesem Streifen schwebt das Band-Bedienfeld.

In einem niedrigen, breiten Fenster (Testbericht, `bilder/sos-2.jpg`, kein Band gewählt) füllt der gelbe Bereich dagegen die ganze Höhe zwischen Kopfzone und Frequenzachse, und Grau reicht dort von 0 bis −120 dB. In einem dritten Bild (`bilder/sos-4.jpg`, höheres Fenster, Band gewählt) nimmt der gelbe Bereich 68 % der Höhe ein. Was den Anteil bestimmt (Fensterform, gewähltes Band oder die Analyzer-Einstellung „Range“), lässt sich aus drei Bildern nicht sicher sagen. Vorschlag für OSYNTH: Bei 5 : 3 belegt der gelbe Bereich die oberen 72 % des Kurvenfelds, unter 400 pt Fensterhöhe die ganze Höhe. Mit eigenen Aufnahmen (siehe [aussehen-aufnahmeweg.md](aussehen-aufnahmeweg.md)) lässt sich das klären.

Waagerechte Rasterlinien stehen alle 3 dB der gelben Skala (bei ±12 dB), also alle 53,25 pt.

## 2. Farben

### Flächen und Raster

| Rolle | Farbe | Quelle |
|---|---|---|
| Hintergrund Display, oben | `#0e0c0f` (y 0) über `#100f14` (y 65) | M, Hauptfarbe je Zeile |
| Hintergrund Display, Mitte | `#19161d` bis `#1b191e` (y 215 … 280) | M |
| Hintergrund Display, unten | `#121013` (y 635) | M |
| Verlauf | senkrecht: oben fast schwarz, hellste Stelle auf Höhe der Nulllinie, nach unten wieder dunkler. Dazu leicht zur Mitte hin aufgehellt (bei y 75: Rand `#111015`, Mitte `#151517`). Leichter Violettstich, Blau liegt immer 3 bis 5 über Rot. | M |
| Rasterlinie senkrecht und waagerecht | `#28272c` auf `#141318`, also Weiß mit etwa 8 % Deckkraft; 1 Gerätepixel breit | M |
| Fußleiste | `#101012`, Oberkante 1 Pixel `#2c262d` | M |
| Lasche des Instanzknopfs in der Fußleiste | `#100f14`, heller Rand `#2c262d` | M |
| Logo-Lasche in der Kopfzone | `#1a191e`, unten rund auslaufend | M |
| Feld des Bereichsknopfs („12 dB“) | `#1a181d`, Ecken 4 pt | M |
| Schacht der Pegelbalken | `#1a181d`, Innenkante `#030301` | M |

### Kurven und Füllungen

| Rolle | Farbe und Deckkraft | Quelle |
|---|---|---|
| Summenkurve | `#ffc81a` (gemessen `#fec618`, `#ffc617`, `#fec922`), 2,5 pt breit, deckend, runde Verbindungen | M, 3 Stellen |
| Kurve eines gewählten Bands | Bandfarbe, 1 pt, deckend | M |
| Kurve eines nicht gewählten Bands | Bandfarbe, 1 pt, etwa 60 % Deckkraft, keine Füllung | M (`pdf/bilder/b-009.png`), Deckkraft S |
| Fläche zwischen Nulllinie und Bandkurve, Band gewählt | Bandfarbe mit 13 bis 15 % Deckkraft (Pink `#2f2036` auf `#18161b`, Blau `#262e3e` auf `#1c1a1f`) | M, 2 Bänder |
| Fläche des dynamischen Bereichs (zwischen Bandkurve und Bereichskurve), Band gewählt | Bandfarbe mit etwa 50 % Deckkraft (`#712486` bei Pink), am Rand durch die Kurven begrenzt | M |
| Fläche des dynamischen Bereichs, Band nicht gewählt | Bandfarbe mit etwa 22 bis 30 % (`#0d4939` bei Mint) | M |
| Nulllinie | 1 pt, in der Farbe des Bands, das dort liegt; ohne Band `#ffc81a` (die Summenkurve liegt dann darauf) | M |
| Senkrechte Hilfslinie vom gewählten Punkt nach unten (Cut, Notch) | Bandfarbe, 1 pt | M |
| Marke des dynamischen Bereichs | zwei kleine Dreiecke übereinander (je 7 pt breit, 5 pt hoch, 3 pt Abstand), Bandfarbe zu Weiß gemischt (`#bc61cd` bei Pink), auf der Bereichskurve über der Bandfrequenz | M |
| Solo-Hervorhebung | Bereich des Bands hell, links und rechts davon mit etwa 45 % Schwarz abgedunkelt; alle anderen Bänder und die Summenkurve gedimmt | M (`pdf/bilder/b-022.png`), H S. 23 |
| Vorschau beim Überfahren des leeren Displays | „subtle curve preview“: dünne Kurve in Gelb mit geringer Deckkraft; gestrichelt, wenn Bänder gewählt sind | H S. 9, Aussehen S |

### Bandfarben

Die Reihenfolge ist für die Bänder 1 bis 4 belegt: Im Handbuch trägt das blaue Band die Nummer 2 (`b-012.png`), das magentafarbene die 3 (`b-015.png`, `b-028.png`), das grüne die 1 (`b-018.png`); im Testbericht sind vier nacheinander angelegte Bänder grün, blau, magenta, gelbgrün. Ab Band 5 kenne ich nur die Farbtöne, nicht die Reihenfolge (S).

| Band | Farbton | Hex (Mittel) | Einzelwerte |
|---|---|---|---|
| 1 | Grün | `#62e24c` | `#5cde41`, `#60e34b`, `#63e54e`, `#64e54d` (4 Bilder) |
| 2 | Blau | `#3f9be3` | `#339ee7`, `#4393d8`, `#4ca1e7` (3 Bilder) |
| 3 | Magenta | `#cc42e8` | `#ce38e9`, `#cd4be7`, `#c948e3` (3 Bilder) |
| 4 | Gelbgrün | `#d0fb30` | `#c8ff0b`, `#cbfb40`, `#dcfa44` (3 Bilder) |
| 5 (S) | Rot | `#f23a3a` | `#f71e25`, `#ef4b4a` (2 Bilder) |
| 6 (S) | Violett | `#6a3ff0` | `#5d2bf7`, `#7448ef` (2 Bilder) |
| 7 (S) | Mint | `#1cf5b0` | `#0cffb8` (1 Bild) |

Für die Bänder 8 bis 24 gibt es keine Vorlage. Vorschlag: die sieben Farbtöne wiederholen.

Kanalgruppen (H, S. 27): Summenkurve nur links weiß, nur rechts rot, Mitte grün, Seite blau, alle Kanäle gelb. Im Menü der Stereo-Platzierung tragen die Einträge einen Punkt in dieser Farbe: Left weiß `#f7f6f9`, Right rot `#e54b4d`, Stereo gelb `#ecc631`, Mid grün `#64d865`, Side hellblau `#49c7e6` (M, `b-031.png`).

### Analyzer, Pegel, Akzente

| Rolle | Farbe | Quelle |
|---|---|---|
| Spektrum nach dem EQ | helle Linie, 1 pt, Weiß mit etwa 55 % Deckkraft (wirkt `#8f8a96`), darunter Füllung Weiß mit etwa 7 % (`#262127` auf `#161419`) | M |
| Spektrum vor dem EQ | nur Fläche, Weiß mit etwa 5 %, weiche obere Kante ohne helle Linie | M, Deckkraft S |
| Externes Spektrum (Sidechain oder andere Instanz) | hellrote Umrisslinie, keine Füllung | H S. 34; Farbton S `#e07a7a` |
| Kollisionen | rotes Glühen in den betroffenen Frequenzbereichen; dunkles Rot, mit „Use Accessible Colors“ heller | H S. 34/35 |
| Spectrum Grab: Füllung | Magenta-Violett, oben `#61306f`, unten `#2e1c32`, also Bandfarbe 3 mit etwa 40 % oben und 10 % unten | M (`b-050.png`) |
| Spectrum Grab: Linie | Weiß `#fff5ff`, 1,5 pt | M |
| Spectrum Grab: Schild | Fläche `#f6c11e` bis `#f0b417`, Text `#1d0e00`, 4 pt Eckenradius, kleiner Punkt in Schildfarbe auf der Spitze | M (`b-050.png`, `bilder/produkt-feature-2.jpg`) |
| Pegelbalken | unten `#195307`, Mitte `#81ac04`, oben `#c1be19`; fließender Verlauf über die Höhe, ohne Segmente | M |
| Spitzenmarke am Pegel | 1 pt hoher Strich `#d5c220` über dem Balken | M |
| Gelbe Skalenzahlen | `#f6bf19` | M |
| Graue Skalenzahlen, Frequenzzahlen | `#4e4c51` | M |
| Akzent Gelb (Bereichsknopf-Text, gewählte Schalter, A von A/B, Punkt „Stereo“) | `#fdc616` | M |
| Akzent Rot (Bypass an, Solo an, Bereichsring) | `#a90d27` (Ring im Bedienfeld, M); Solo-Knopf etwa `#ee3038` (S, zu klein zum Messen) | M, S |
| Akzent Blau (Phase gedreht, Freeze, dauerhafter Spectrum Grab) | Schalterfläche `#3a9ee9`, Strich in der Fußleiste `#049dfb` | M (`b-053.png`, große Ansicht) |
| Akzent Orange (Strich über dem Charakter-Knopf, wenn nicht Clean) | `#ee5807` | M |

### Zustände

| Zustand | Aussehen | Quelle |
|---|---|---|
| Band aus (Bypass) | Punkt, Kurve und Fläche gedimmt (etwa 35 % Deckkraft, S); im Bedienfeld leuchtet im Bypass-Knopf ein rotes Licht | H S. 13 |
| Band nicht gewählt | Punkt ohne Ring, dünne Kurve, keine Fläche | M |
| Maus über Band | Parameteranzeige erscheint neben dem Punkt; Fläche des Bands wird sichtbar (S: mit halber Deckkraft der gewählten Fläche) | H S. 23, Aussehen S |
| Band gewählt | weißer Ring um den Punkt, Glühen in Bandfarbe, Fläche mit 14 %, Bedienfeld erscheint | M |
| Band wird gezogen | wie gewählt; die Achsenzahl unter der Maus zeigt die Frequenz in Weiß (`bilder/sos-2.jpg`: „1474 Hz“) | M |
| Knopf überfahren | Regler „light up“: Kappe und Rand werden heller (S: Kappe +8 je Kanal, Rand +30); ein Wertfeld mit Namen und Wert erscheint | H S. 8 |
| Text nicht bedienbar (Redo ohne Schritt, B von A/B) | `#4e4d50` statt `#cccbcd` | M |

## 3. Schrift

Eine serifenlose Schrift mit offenen Formen, runden Bögen, großer Mittellänge und eher breiten Buchstaben; die Ziffern sind gleich breit und stehen ruhig in Spalten. Sie wirkt freundlicher und etwas weiter als Inter, aber von derselben Art. Die in OSYNTH vorhandene Inter kommt nahe genug: Regular für Werte und Achsen, Medium für Namen an Reglern. Keine Versalien-Sperrung in Pro-Q 4, nur die Reglernamen FREQ, GAIN, Q stehen in Großbuchstaben.

| Rolle | Größe (pt bei 690 pt Höhe) | Anteil H | Gewicht | Farbe |
|---|---|---|---|---|
| Kopfzone: Presetname, Copy, Help, A/B | 12 (Versalhöhe 8,5) | 1,7 % | Regular | `#cccbcd`; aus `#4e4d50` |
| Fußleiste | 12 | 1,7 % | Regular | Wert `#cbcbcc`, Vorsatz „Analyzer:“ `#868587` |
| Gelbe Skala | 11 (Versalhöhe 8) | 1,6 % | Medium | `#f6bf19` |
| Graue Skala, Frequenzachse | 11 | 1,6 % | Regular | `#4e4c51` |
| Bereichsknopf „12 dB“ | 11 | 1,6 % | Medium | `#fdc616` |
| Reglername (FREQ, GAIN, Q) | 11,5, Großbuchstaben | 1,7 % | Medium | `#d6d5d9` |
| Formknopf, Stereo-Knopf | 12 | 1,7 % | Regular | `#7e7c83`, überfahren und in Menüs `#d2cfd8` |
| Flanke unter dem Formknopf („12 dB/oct“, „(multiple)“) | 11 | 1,6 % | Medium | `#908e92` |
| Kleine Zahl über einem Regler („1“ über Q, „0 dB“ über GAIN), `#` zwischen den Pfeilen | 8,5 | 1,2 % | Regular | `#58585a` (am `#` gemessen) |
| Parameteranzeige am Punkt | 11 | 1,6 % | Medium | Wert `#d2cfd8`, Zusatz („Cmd“, „Ctrl“) `#80818d` |
| Schild Spectrum Grab | 11 | 1,6 % | Semibold | `#1d0e00` auf Gelb |
| Wertfeld beim Überfahren eines Reglers | Name 11 Semibold, Wert 11 Regular | 1,6 % | | `#1c1c1c` auf `#e0e0e0` |

In OSYNTH passen dafür `theme::FS_NEBEN` (11) und `FS_TEXT` (12); 8,5 gibt es nicht, dort `FS_MIKRO` (9) nehmen. Die Schrift wächst mit dem Fenster nicht mit (S): Zwischen den festen Größen ändert sich die Skalierung der ganzen Oberfläche, beim freien Ziehen nur die Displayfläche.

## 4. Bedienelemente einzeln

### Drehregler

Flach, ohne Lichtkante und ohne Zeigerstrich. Der Wert steht als farbiger Bogen auf dem Rand.

| Teil | Maß und Farbe | Quelle |
|---|---|---|
| Durchmesser FREQ und Q | 54 pt | M |
| Durchmesser GAIN | 64 pt, darum der Ring für den dynamischen Bereich mit 86 pt Außendurchmesser | M |
| Durchmesser Attack und Release im Dynamikteil | 33 pt | M (`b-015.png`) |
| Kappe | `#232126`, kaum sichtbarer Verlauf von `#1d1d1e` (oben) nach `#252127` (unten) | M |
| Rand | 1 pt, `#555263`; rechts unten etwas heller `#5a5866` | M |
| Wertbogen | 3 pt breit, liegt innen am Rand; 270° Umfang von 7:30 Uhr bis 4:30 Uhr; an beiden Enden ein kurzer Strich `#555263` | M |
| Farbe des Wertbogens | Bandfarbe; bei mehreren gewählten Bändern Gelb `#c09112` | M (`b-012.png` blau, große Ansicht gelb) |
| Richtung | FREQ: Bogen vom linken Ende bis zum Wert. GAIN und Q: Bogen von der Mitte (12 Uhr) zum Wert, also nach links bei Absenkung | M |
| Schatten | weicher dunkler Hof, 4 pt, Schwarz mit etwa 35 % | M, grob |
| Wertanzeige | kein fester Zahlenwert am Regler. Beim Überfahren erscheint ein helles Feld mit Name und Wert (`b-028.png`: „Band 3 Frequency / 392.00 Hz / G4 +00“) | M, H S. 8 |

Verhalten (H, S. 8): senkrecht ziehen dreht, langsames Ziehen ist feiner; Mausrad über dem Regler; Doppelklick öffnet die Texteingabe; Strg+Klick setzt auf den Standardwert; Umschalt beim Ziehen oder Mausrad stellt fein; Alt beim Ziehen bewegt gekoppelte Regler gegenläufig (Gain gegen Bereich). Drehen am Zeiger wie bei Pro-L 2 gibt es hier nicht, das Handbuch nennt nur drei Arten.

Der **Ring für den dynamischen Bereich** um GAIN ist 9 pt breit. Ohne Dynamik ist er eine dunkle Bahn `#151219` mit Rand `#322f36`. Mit Dynamik zeigt er den eingestellten Bereich in Rot (`#a90d27` bis `#e0343c`) als Bogen ab der Gain-Stellung und darüber in Gelb `#f9d433` die Änderung, die gerade anliegt (H S. 16, M `b-015.png`). Im spektralen Modus füllt Gelb den Bogen fast ganz (`b-018.png`).

### Knöpfe und Umschalter

| Element | Aussehen | Quelle |
|---|---|---|
| Kleiner Symbolknopf (Bypass im Bedienfeld, Löschen) | 17 … 20 pt Quadrat, Ecken 4 pt, Fläche `#191621`, Symbol `#9c99a0`; Bypass an: rotes Licht im Symbol | M |
| Textknopf mit Auswahl (Form, Stereo, Free/Band) | 23 pt hoch, Ecken 6 pt, Fläche `#1c1a21` (im Dynamikteil `#2d2a35`), Symbol links, Text rechts | M |
| Schalter der Analyzer-Leiste (Pre, Post, SC) | 22 pt hoch, Fläche oben `#38363f`, unten `#322c36`, links ein 3 pt breiter Leuchtstreifen: Gelb `#edb809` an, dunkel aus | M (`b-043.png`) |
| Schalter im Ausgangsfeld (Phase, Auto Gain, Pegelanzeige) | drei gleich breite Felder, 19 × 14 pt; an: Phase Blau `#3a9ee9`, Auto Gain Gelb `#e1c16e`; aus `#665e69` | M (`b-053.png`) |
| Text ohne Fläche (Kopfzone, Fußleiste) | nur Text, beim Überfahren heller und mit Feld `#1a181d` | M, Hover S |
| Auswahlmenü | helles Menü `#c8c6c7` mit dunklem Text `#1c1c1c`, Ecken 6 pt, Haken vor dem gewählten Eintrag, gewählte Zeile blau mit weißem Text (es sind die Menüs des Betriebssystems, in OSYNTH also `malen::menue_rahmen`) | M (`b-035.png`, `b-043.png`) |
| Menü der Stereo-Platzierung | dunkel: Fläche `#28272f`, Zeilen 22 pt, Trennlinien `#1c1b23`, Text `#939199`, gewählter Eintrag mit weißem Text | M (`b-031.png`) |
| Schieber Gain Scale | 58 × 8 pt, Bahn `#463e49`, Griff ohne Knopf: die gefüllte Länge ist der Wert | M (`b-053.png`) |

### Bandpunkte

| Zustand | Maß | Quelle |
|---|---|---|
| Nicht gewählt | Scheibe 11 pt in Bandfarbe, dunkle Kontur 1 pt (`#0d0d0f`), Mitte etwas heller als der Rand | M |
| Gewählt | Scheibe 12 pt, darum 1 pt grauer Schatten `#7b7b7b`, darum weißer Ring 2,25 pt, darum dunkle Kontur 1 pt; Gesamtdurchmesser 19 pt. Außen ein Glühen in Bandfarbe, etwa 5 pt weit, Deckkraft von 45 % auf 0 | M, Zeile durch den Punkt |
| Beschriftung | keine Zahl am Punkt. Die Bandnummer steht im Bedienfeld zwischen den Pfeilen | M |
| Auf der Klaviatur | je Band ein Punkt 10 pt in Bandfarbe auf der Taste der Bandfrequenz | M (`b-028.png`) |

Lage des Punkts: bei Glocke und Shelf auf (Frequenz, Gain), bei Cut, Notch und Bandpass auf der Nulllinie oder am Kurvenknick (große Ansicht: Low Shelf bei 20 Hz auf halber Flankenhöhe).

### Parameteranzeige am Punkt

Ein kleines dunkles Feld direkt am Punkt, darüber oder darunter, mit einer Spitze zum Punkt (M, `b-009.png`, `b-022.png`, `b-020.png`).

- Größe 87 × 34 pt, Ecken 5 pt, Fläche `#26242d` mit etwa 92 % Deckkraft, 1 pt Rand `#37363c`.
- Inhalt in drei Zeilen, mittig: Frequenz („176.14 Hz“), Gain („+2.48 dB“), Güte („Q: 1.000“) mit dem Hinweis auf die Zusatztaste in Grau („Cmd“ oder „Ctrl“).
- Links oben der Bypass-Knopf (gelbes Ein-Symbol), darunter der Formknopf mit dem Symbol der Bandform. Rechts oben der Solo-Knopf (Kopfhörer; gedrückt kräftig rote Fläche, etwa `#ee3038`, S), daneben abgesetzt Löschen (✕). Rechts unten ein Dreieck für das Bandmenü.
- Ein Klick auf den Formknopf klappt darunter eine Leiste mit zehn Formsymbolen aus (171 × 15 pt, Fläche `#332d35`): Bell, Low Shelf, Low Cut, High Shelf, High Cut, Notch, Band Pass, Tilt Shelf, Flat Tilt, All Pass. Die gewählte Form ist gelb.
- Werte lassen sich dort ziehen, mit dem Mausrad ändern und per Doppelklick tippen (H S. 10). Abschaltbar über „Show EQ Parameter Display“.

### Schwebendes Band-Bedienfeld

**Lage.** Unten im Display, waagerecht unter den gewählten Bändern, Unterkante 32 pt über der Fußleiste (H S. 13, M). Zieht man das Band, wandert das Feld mit und bleibt im Fenster. Bei mehreren Bändern liegt es unter deren Mitte (S).

**Form.** Ein flaches Rechteck mit runden Ecken (12 pt) und geschwungenen Kanten: Die Oberkante wölbt sich über dem GAIN-Regler um 25 pt nach oben, die Unterkante um 7 pt nach unten. 441 × 91 pt ohne Buckel. Fläche oben `#1b1823`, unten `#1a181d`, etwa 92 % deckend (die Kurven scheinen schwach durch). Oben eine 1 pt helle Kante `#29262f`, die im Buckel die Bandfarbe annimmt (`b-012.png`: blau, große Ansicht: gelb für mehrere). Um das Feld ein weicher Schatten, 10 pt, Schwarz 50 %.

**Inhalt von links nach rechts** (x in pt ab linker Feldkante, y ab flacher Oberkante; M aus der großen Ansicht und `b-012.png`):

| x | y | Element |
|---|---|---|
| 14 | 12 | Bypass-Knopf des Bands (17 pt) |
| 4 … 85 | 35 … 58 | Formknopf mit Symbol und Name („Bell“) |
| 45 (Mitte) | 71 | Flanke als Text („12 dB/oct“), öffnet beim Klick ein Menü mit festen Stufen und einem Schieber für Zwischenwerte |
| 132 (Mitte) | 40 | Regler FREQ (54 pt), darunter „FREQ“ bei y 81 |
| 221 (Mitte) | 37 | Regler GAIN (64 pt) mit Bereichsring (86 pt), darunter „GAIN“ bei y 85 |
| 168, 192, 220, 248 | −5 … −14 (im Buckel) | vier kleine Symbole über dem GAIN-Regler: ✕ Dynamik löschen, Ein-Symbol Dynamik umgehen, Spektral-Symbol (fünf Balken), » Dynamikteil aufklappen. Rechts endet der Buckel in einer Pfeilspitze |
| 275 | 16 | Schalter Gain-Q-Kopplung (zwei Zahnräder) |
| 310 (Mitte) | 40 | Regler Q (54 pt), darüber die kleine Zahl „1“ als Mittenmarke, darunter „Q“ |
| 368 … 397 | 12 | voriges Band `<`, Bandnummer (oder `#` bei mehreren), nächstes Band `>` |
| 428 | 12 | Löschen (✕, 20 pt) |
| 356 … 441 | 35 … 58 | Stereo-Platzierung: Symbol zweier Kreise, Farbpunkt, Name („Stereo“) |
| 399 | 73 | Teilen (Schere): macht aus dem Band ein L- und ein R-Band |

**Dynamikteil** (aufgeklappt, `b-015.png`, `b-018.png`): Das Feld wird 575 pt breit. Zwischen GAIN und Q schiebt sich ein Abschnitt mit leicht anderer Fläche (`#1c1b23`), links und rechts durch eine geschwungene Linie abgesetzt:

- oben « (zuklappen, stellt alles zurück auf Automatik)
- Schwellen-Schieber, senkrecht, 7 × 100 pt, Verlauf von Grün `#638e06` (unten) nach Orange (oben), eine helle Marke zeigt die Schwelle; obenauf ein kleines Feld mit „A“ für Automatik (`#4a454e`). Im Schieber läuft der Pegel des Auslösesignals mit.
- daneben oben zwei Symbole: externe Sidechain, Abhören (Kopfhörer); im spektralen Modus ein drittes für Spectral Tilt
- Knopf „Band“/„Free“ (57 × 17 pt)
- im spektralen Modus ein waagerechter Schieber Spectral Density (70 pt lang, Griff ein Dreieck, an den Enden Symbole für wenige und viele Linien)
- zwei kleine Regler Attack und Release (33 pt), darunter „A“ und „R“; ihr Bild zeigt eine kleine Hüllkurve statt eines Bogens

Bei „Free“ erscheint über dem Feld eine waagerechte Linie mit zwei halbrunden Griffen (je 10 × 15 pt, `#797681`); das Stück dazwischen ist 3 pt dick in Bandfarbe (`#d245e2` bei Magenta). Es legt den Frequenzbereich fest, auf den das Band reagiert. Ein dünner senkrechter Strich verbindet die Linie mit dem Feld.

### Ausgangsfeld und Analyzer-Feld

Beide klappen beim Überfahren ihres Knopfs in der Fußleiste nach oben auf und bleiben nach einem Klick stehen (H S. 34/35, 41).

**Ausgangsfeld** (`b-053.png`, 76 × 150 pt, oben halbrund): großer Regler Ausgangspegel (38 pt) mit Pan-Ring darum (Punkt `#ebae04` zeigt die Stellung), rechts unten am Regler ein kleiner Knopf „L/R“ für die Pan-Art, darunter der Schieber Gain Scale, darunter die drei Schalter Phase (Ø), Auto Gain (A), Pegelanzeige (drei Reihen Punkte), ganz unten in der Fußleiste die Werte „100%“ und „0.0 dB“.

**Analyzer-Feld** (`b-043.png`, 190 × 150 pt): oben die Schalter Pre, Post, SC mit Auswahlpfeil für die externe Quelle; darunter vier Zeilen Name und Wert (Range, Resolution, Speed, Tilt), Name grau `#9f9da4` links, Wert `#dddce1` rechts; unten drei Knöpfe: Spectrum Grab (violetter Leuchtstreifen), Kollisionen (roter Leuchtstreifen), Freeze (Schneeflocke und Text).

## 5. Anzeigen

**Summenkurve.** Gelb, 2,5 pt, immer oben. Sie zeigt Frequenzgang und Dynamik zusammen: Bei dynamischen und spektralen Bändern bewegt sie sich mit dem Signal und bekommt im spektralen Modus die gezackte Form des Spektrums (`b-018.png`, H S. 9).

**Bandflächen.** Siehe Abschnitt 2. Die Fläche reicht immer von der Nulllinie bis zur Bandkurve. Bei dynamischen Bändern kommt die zweite Kurve dazu (Gain plus Bereich); die Fläche zwischen beiden ist kräftiger gefüllt, und auf der zweiten Kurve sitzt die Dreiecksmarke zum Ziehen.

**Achsen.** Frequenzzahlen stehen unten im Display, linksbündig rechts neben ihrer Linie versetzt um 4 pt, ohne Einheit („20“, „1k“). Fährt die Maus über das Display, zeigt die Achse an der Mausstelle die Frequenz in Weiß („279.6 Hz“, `b-050.png`); benachbarte Zahlen blenden dafür aus. Die gelbe Skala hat Vorzeichen („+9“, „−3“), die Null steht ohne Vorzeichen auf der Nulllinie. Die Schrittweite richtet sich nach dem Bereich: 3 dB bei ±12, 10 dB bei ±30 (`b-018.png`); für ±3 und ±6 nehme ich 1 und 2 dB an (S). Die graue Skala steht in 10-dB-Schritten daneben.

**Bereichsknopf.** Oben rechts über der gelben Skala, zeigt „12 dB“; Auswahl ±3, ±6, ±12, ±30 dB. Zieht man eine Kurve über den Rand, wächst der Bereich von selbst (H S. 10).

**Analyzer.** Drei Quellen, einzeln schaltbar: Pre, Post, SC/Ext. Die Fläche reicht von der Linie bis zum unteren Rand des Displays. Die Kurve ist stark geglättet und wirkt wie eine weiche Hüllkurve, keine Balken. Abfallgeschwindigkeit über „Speed“, Zahlen nennt das Handbuch nicht; „Freeze“ hält das Maximum (H S. 34). Die Auflösung reicht von 1024 bis 8192 Punkten.

**Spectrum Grab.** Nach ein paar Sekunden Mausruhe über dem Spektrum friert es ein: Das Spektrum füllt sich violett, die Linie wird weiß und dicker, alle Bänder werden gedimmt, die wichtigsten Spitzen bekommen gelbe Schilder mit Frequenz oder Note. Eine waagerechte dünne Linie in Gelbbraun zeigt die Nulllinie (`b-050.png`). Hält man die Maustaste lange gedrückt, wird die Hervorhebung blau und der Modus bleibt, bis man auf den Hintergrund klickt (H S. 39).

**Kollisionsanzeige.** Rotes Glühen im Spektrum, wo das eigene und das gewählte externe Spektrum zusammenfallen (H S. 34). Eine Vorlage in guter Auflösung habe ich nicht; in `b-046.png` sind es senkrechte rote Schleier über die Höhe des Spektrums mit weichen Rändern.

**Klaviatur.** Der Knopf unten links (drei Tasten als Symbol, an: gelb `#b39637`) tauscht die Frequenzzahlen gegen eine Klaviatur, 18 pt hoch, über die ganze Displaybreite. Die 88 Tasten von A0 bis C8 sind hervorgehoben, Tasten außerhalb gedimmt. Weiße Tasten sind dunkle Felder mit hellen Trennstrichen (`#686d7c`), schwarze Tasten kurze hellere Balken von oben; im Bild sind es 10 pt je weißer Taste bei der Standardbreite. Unter der Maus leuchtet die Taste auf, und ein Schildchen zeigt die Note (H S. 26, M `b-028.png`).

**Ausgangspegel.** Zwei schmale Balken ganz rechts, je 6 pt breit, 6 pt Abstand, über fast die ganze Displayhöhe; sie nutzen die graue Skala. Darüber steht der Höchstwert als Zahl („−12“), Klick setzt ihn zurück (S, wie bei Pro-MB belegt). Abschaltbar im Ausgangsfeld. Bei Surround entsprechend mehr Balken mit Buchstaben darunter (`b-033.png`).

## 6. Verhalten

Die Gesten im Display stehen vollständig in [eq-pro-q4-und-filter.md](eq-pro-q4-und-filter.md), Teil A5, mit Quellen. Hier die Punkte, die das Aussehen betreffen (alle H, Seitenzahl aus `pdf/handbuch.pdf`):

| Ereignis | Was man sieht | Seite |
|---|---|---|
| Maus über leerem Display | dezente Kurvenvorschau an der Stelle; gestrichelt, wenn schon Bänder gewählt sind | 9 |
| Klick auf die Summenkurve und Ziehen | neues Band; während des Ziehens eine kleine Vorschau der Form | 9 |
| Maus nahe an einem Band | Parameteranzeige am Punkt erscheint | 23 |
| Klick auf Punkt oder Fläche | Band gewählt: Ring, Fläche, Bedienfeld | 9, 13 |
| Rechteck auf dem Hintergrund aufziehen | Auswahlrahmen; alle Bänder darin gewählt | 9 |
| Klick auf den Hintergrund | Auswahl aufgehoben, Bedienfeld verschwindet | 9, 14 |
| Solo-Knopf halten | andere Bänder und Summenkurve gedimmt, Bereich des Bands hervorgehoben; waagerecht ziehen ändert die Frequenz, senkrecht den Abhörpegel | 23 |
| Maus ruht über dem Spektrum | Spectrum Grab (siehe oben) | 39 |
| Ziehen an der Frequenzachse | senkrecht zoomt um die angeklickte Frequenz, waagerecht verschiebt, Doppelklick stellt zurück | 10 |
| Knopf „Zeichnen“ unten links | EQ Sketch: Mit gehaltener Taste von links nach rechts zeichnen legt Bänder an | 12 |
| Analyzer- oder Ausgangsknopf überfahren | Feld klappt auf; Klick hält es offen | 35, 41 |
| MIDI Learn | Oberfläche dunkelt ab, belegbare Regler sind hervorgehoben, jeder trägt ein Schildchen mit der Controller-Nummer, der gewählte ein rotes Quadrat; oben eine Leiste mit Hinweistext und „Close“ | 43 |
| Globaler Bypass | Display dunkelt ab, über dem Bypass-Knopf erscheint ein roter Strich | 41 |
| Vollbild | Knopf oben rechts oder Escape zum Verlassen; alle Bedienelemente werden etwas größer | 24 |

Bänder verschwinden über den Löschen-Knopf im Bedienfeld oder in der Parameteranzeige; die Nummern der übrigen bleiben (S. 14). Zurücksetzen eines Reglers ist Strg+Klick, nicht Doppelklick (S. 8).

Übergänge: Das Handbuch nennt keine Zeiten. In den Herstellervideos (`video/spectral/`, `video/eqsketch/`) blenden Bedienfeld und Parameteranzeige weich ein, geschätzt 100 bis 150 ms (S).

## 7. Vollständige Liste der Bedienelemente

Lage in Prozent der Fensterbreite, gemessen an der großen Ansicht.

**Kopfzone (y bei 2,8 % H)**

| Nr. | Element | x | Anmerkung |
|---|---|---|---|
| K1 | Zeichen und Gerätename auf Lasche | 9 … 37 % | siehe Abschnitt 8 |
| K2 | Rückgängig | 40,9 % | Pfeilsymbol, aus wenn nichts rückgängig zu machen ist |
| K3 | Wiederholen | 43,4 % | |
| K4 | A/B | 47,9 % | der aktive Buchstabe ist hell |
| K5 | Copy | 50,6 % | kopiert den aktiven Zustand in den anderen; danach aus |
| K6 | Voriges Preset `<` | 55,7 % | |
| K7 | Presetname | Mitte bei 66,2 % | Klick öffnet den Preset-Browser |
| K8 | Nächstes Preset `>` | 76,8 % | |
| K9 | Help | 83,1 % | Menü, siehe unten |
| K10 | Vollbild | 98,9 % | vier Eckwinkel als Symbol |

Der **Preset-Browser** (`b-063.png`) legt sich über das Display: oben Einstellungen (Zahnrad), Suchfeld, Favoriten (Stern); links die Liste auf `#1d1c22`, die gewählte Zeile blau `#175294`; rechts Name, Autor, Schlagworte als graue Pillen, Beschreibung.

Das **Help-Menü** enthält laut Handbuch unter anderem: Show EQ Parameter Display, Auto-EQ Sketch, Auto-Adjust Display Range, Show Frequency On Hover, Use Accessible Colors, dazu Hilfe und Versionsangaben (S. 10, 11, 26, 35).

**Display**

| Nr. | Element | Lage |
|---|---|---|
| D1 | Bereichsknopf (±3/6/12/30 dB) | rechts oben, x 92,3 … 96 %, y 6,5 … 9,3 % H |
| D2 | Höchstwert des Ausgangspegels | über den Pegelbalken, y 5,8 % H |
| D3 | Gelbe und graue Skala | rechts |
| D4 | Ausgangspegel | ganz rechts |
| D5 | Knopf Zeichnen (EQ Sketch) | links unten, x 1,7 %, y 91,5 % H |
| D6 | Knopf Klaviatur | links unten, x 1,7 %, y 95,1 % H |
| D7 | Frequenzachse (ziehen zum Zoomen) | unten |
| D8 | Bandpunkte, Bereichsmarken, Parameteranzeige | im Kurvenfeld |
| D9 | Schwebendes Band-Bedienfeld mit allen Teilen aus Abschnitt 4 | unten |
| D10 | Linie des freien Auslösebereichs | über dem Bedienfeld, nur bei „Free“ |
| D11 | Rechtsklick-Menü am Punkt (Bandeinstellungen, Make Dynamic, Make Spectral, Copy, Platzierung, Reset Placement/Speakers) und im leeren Display (Paste, Copy für alle) | |

**Fußleiste (y bei 98,3 % H)**

| Nr. | Element | x | Anmerkung |
|---|---|---|---|
| F1 | MIDI Learn | 13,4 … 17,8 % | daneben bei 19,6 % ein Pfeil für das Menü (Enable MIDI, Clear, Revert, Save) |
| F2 | Verarbeitungsmodus | 23,5 … 29,3 % | Zero Latency, Natural Phase, Linear Phase |
| F3 | Auflösung der linearen Phase | 30,9 … 34,6 % | Symbol mit Balken und Name (Low … Maximum); nur bei Linear Phase oder spektralen Bändern sichtbar; Warnzeichen bei unzulässiger Kombination |
| F4 | Instanzknopf | 40 … 55,7 %, als Lasche abgesetzt | Farbpunkt der Spur und Spurname; öffnet die Instanzliste |
| F5 | Analyzer | 60,4 … 70,6 % | „Analyzer:“ grau, Wert hell („Pre+Post+SC“); blauer Strich darüber bei Freeze |
| F6 | Charakter | 76,2 % | Symbol; Clean, Subtle, Warm; oranger Strich darüber, wenn nicht Clean |
| F7 | Globaler Bypass | 79,2 % | roter Strich darüber, wenn an |
| F8 | Gain Scale | 82 % („100%“) | blauer Strich darüber, wenn Phase gedreht |
| F9 | Ausgangspegel | 85,3 % („0.0 dB“) | gelber Strich darüber bei Auto Gain; senkrecht ziehen ändert den Wert |
| F10 | Fenstergröße | 99 % | Menü mit Größen und Skalierung |

## 8. Was eigene Namen braucht

| Stelle im Vorbild | Was dort steht | Vorschlag für OSYNTH |
|---|---|---|
| Lasche oben links | Herstellerzeichen (Raster aus Strichen und Kreisen), Herstellername mit Unterzeile, Produktname mit hochgestellter Versionsziffer in Gelborange `#f5af2b` | Zeichen von OSYNTH in Grau, daneben „Kanal-EQ“ in `#f5af2b`. Keine Versionsziffer. Lasche in gleicher Form und Lage |
| Fenstertitel | Hersteller und Produkt | „Kanal-EQ · Spurname“ wie bei den anderen eigenen Geräten |
| Instanzknopf ohne Spurnamen | Produktname mit laufender Nummer („Pro-Q (2)“) | Spurname aus dem Projekt; OSYNTH kennt ihn immer |
| Presetnamen des Herstellers („Equalize 4“, „Default Setting“) | eigene Namen | eigene Presets mit eigenen Namen; Standard „Grundeinstellung“ |
| Preset-Browser, Autorzeile | Herstellername | „OSYNTH“ oder leer |
| Help-Menü | Versionsangabe, Verweise auf den Hersteller | eigener Eintrag „Über“ ohne fremde Namen |
| Hilfeblasen | nennen das Produkt („… all Pro-Q 4 instances …“) | eigene Texte auf Deutsch |
| Namen der Verarbeitungsmodi („Natural Phase“) | womöglich als Marke geführt | Entscheidung Steven: gleiche Wörter oder eigene („Natürliche Phase“); siehe Fragen im Bericht |
| „EQ Sketch“, „Spectrum Grab“, „EQ Match“, „Instance List“ | Funktionsnamen des Herstellers | eigene Namen: „Zeichnen“, „Spitze greifen“, „Angleichen“, „Instanzen“ |

Logos, Symbole und Schrift des Vorbilds werden nicht übernommen. Die Symbole (Ein/Aus, Kopfhörer, Schere, Formen der Filter) sind allgemein übliche Zeichen und werden in `malen.rs` selbst gezeichnet.

## 9. Umsetzung in OSYNTH

**Was schon da ist**

- `eigen/kurve.rs`: `Achsen` (logarithmische Frequenz, lineare dB), `raster`, `punkte`, `flaeche`, `glaetten`, `auf_pixel`. Das trägt Kurvenfeld, Raster und Analyzer. Die zweite, graue Skala und der Streifen unter −Bereich fehlen; `Achsen::neu` kennt bisher nur einen symmetrischen Bereich mit Rändern.
- `eigen/rack.rs`: `verlauf_flaeche`, `flaeche_senkrecht`, `verlauf_kreis`, `schatten` (weicher Schatten über `with_blur_width`), `Mass::einpassen`. Damit gehen der Hintergrundverlauf, die Pegelbalken mit Verlauf, der Schatten unter dem Bedienfeld und das Glühen um gewählte Punkte (ein `schatten`-Kreis in Bandfarbe).
- `widgets::bogen` für Wertbögen und den Bereichsring.
- `eigen/bedien.rs`: Texteingabe an Reglern (`eingabe_starten`, `wert_lesen`), Auswahlmenüs. Die Eingabe versteht „2k“ und Noten noch nicht; das gehört zu UI-Q.
- `eigen/eq.rs`: Auswahl, Ziehen, Bandmenü und Bandkarte sind als Verhalten vorhanden und lassen sich auf das neue Aussehen umstellen.

**Was neu gebraucht wird**

1. Farbwelt des Geräts als eigene Palette an einer Stelle (wie `rack::Palette`), mit allen Werten aus Abschnitt 2. `crates/osynth/tests/designsystem.rs` braucht eine Ausnahme für die neuen Dateien, wie beim Kompressor.
2. Fläche mit geschwungenem Umriss für das Bedienfeld: Ober- und Unterkante als Kurve über x, als Streifen-Netz gefüllt (der Umriss ist nicht konvex, `verlauf_flaeche` reicht dafür nicht).
3. Kurvenfläche mit senkrechtem Deckkraft-Verlauf (Spectrum Grab) und Flächen zwischen zwei Kurven (dynamischer Bereich): ein Netz aus Streifen mit Farbe je Stützstelle.
4. Dicke Kurve mit runden Verbindungen in 2,5 pt (die Summenkurve); prüfen, ob `egui::Shape::line` bei spitzen Zacken im spektralen Modus sauber bleibt, sonst als eigenes Netz.
5. Gestrichelte Linie (Vorschau bei bestehender Auswahl).
6. Flacher Drehregler mit Wertbogen ab Mitte oder ab Anfang und der Ring mit zwei Lagen (Rot und Gelb).
7. Felder, die beim Überfahren aufklappen und per Klick stehen bleiben (Analyzer, Ausgang).
8. Klaviatur am unteren Rand.
9. Abdunkeln der ganzen Oberfläche mit Ausnahmen (MIDI Learn, Solo, Spectrum Grab).

**Reihenfolge**

1. Palette, Fenster 5 : 3, Hintergrundverlauf, Raster, beide Skalen, Frequenzachse, Fußleiste und Kopfzone als Flächen und Text.
2. Summenkurve, Bandpunkte in allen Zuständen, Bandflächen.
3. Schwebendes Bedienfeld mit den drei Reglern, Form, Flanke, Stereo, Löschen.
4. Parameteranzeige am Punkt mit Formleiste.
5. Dynamik: Bereichskurve, Marke, Ring, Dynamikteil des Bedienfelds, Linie des freien Bereichs.
6. Analyzer mit drei Quellen, Analyzer-Feld, Pegelbalken, Ausgangsfeld.
7. Spectrum Grab, Kollisionen, Klaviatur, Zeichnen.
8. Preset-Browser, MIDI Learn, Vollbild.

## 10. Belege

Alle Dateien unter `~/.cache/osynth-vorlagen/eq/`.

| Aussage | Vorlage | Art |
|---|---|---|
| Fenstergröße, alle Lagen und Anteile, Achsen, Raster | `bilder/produkt-screenshot.jpg` (2298 × 1380), gleiche Ansicht in `bilder/hilfe-titel@2x.jpg` und `pdf/bilder/b-005.png` | M |
| Hintergrundverlauf, Rasterfarbe, Fußleiste, Kopfzone | `bilder/produkt-screenshot.jpg` | M |
| Senkrechte Aufteilung in anderen Fensterformen | `bilder/sos-2.jpg`, `bilder/sos-4.jpg` | M, verkleinerte Bilder |
| Bandfarben | `bilder/produkt-screenshot.jpg`, `pdf/bilder/b-009.png`, `b-014.png`, `b-018.png`, `b-020.png`, `bilder/sos-2.jpg`, `bilder/sos-4.jpg` | M, gemittelt |
| Zuordnung Bandnummer zu Farbe | `pdf/bilder/b-012.png` (2), `b-015.png` (3), `b-018.png` (1), `b-028.png` (3), `bilder/sos-2.jpg` (Reihenfolge 1 bis 4) | M |
| Bandpunkt gewählt und nicht gewählt | `bilder/produkt-screenshot.jpg`, Zeile durch den Punkt bei y 197 | M |
| Bedienfeld: Form, Maße, Inhalt | `bilder/produkt-screenshot.jpg`, `pdf/bilder/b-012.png` | M |
| Dynamikteil, freier Auslösebereich | `pdf/bilder/b-015.png`, `b-018.png`, `bilder/sos-4.jpg` | M |
| Parameteranzeige, Formleiste, Solo | `pdf/bilder/b-009.png`, `b-022.png`, `b-020.png`, `bilder/produkt-feature-1.jpg` | M |
| Stereo-Menü und Farben der Kanalgruppen | `pdf/bilder/b-031.png`, `b-030.png`; Handbuch S. 27 | M, H |
| Analyzer-Feld | `pdf/bilder/b-043.png` | M |
| Ausgangsfeld | `pdf/bilder/b-053.png` | M |
| Spectrum Grab | `pdf/bilder/b-050.png`, `bilder/produkt-feature-2.jpg` | M |
| Klaviatur, Wertfeld beim Überfahren | `pdf/bilder/b-028.png` | M |
| Preset-Browser | `pdf/bilder/b-063.png` | M |
| Instanzliste | `pdf/bilder/b-019.png`, `b-020.png`, `bilder/highlight-instancelist-poster.jpg` | M, hier nicht ausgearbeitet |
| Bedienung der Regler, Gesten, Menüs, Größen, MIDI Learn | `pdf/handbuch.pdf` (Text in `pdf/using.txt`) | H |
| Zustand „überfahren“ an Reglern und Knöpfen, Deckkraft gedimmter Bänder, Blendzeiten, Schrittweite der Skala bei ±3 und ±6, Farben der Bänder ab 5 in ihrer Reihenfolge, Aussehen der Kurvenvorschau | keine Vorlage in ausreichender Auflösung | S |

Nicht ausgearbeitet, weil OSYNTH es anders löst oder später baut: Instanzliste, EQ Match, Surround-Feld, iOS-Ansicht.
