# Aussehen des Limiters: Vorbild Pro-L 2

Stand: 02.12.2026, Auftrag 0291, Unterpaket D. Diese Datei beschreibt Aussehen und Verhalten des Vorbilds so genau, dass das Oberflächen-Paket UI-L danach zeichnen kann. Was der Limiter rechnet, gehört zu Paket L.

Die Vorlagen liegen außerhalb des Repos unter `~/.cache/osynth-vorlagen/limiter/` (Liste in `quellen.md` dort).

## Wie die Zahlen zu lesen sind

- **Punkte (pt)** sind logische Bildpunkte. Die große Herstelleransicht `bilder/produkt-screenshot.jpg` (1900 × 1184 Pixel) zeigt das Fenster in doppelter Auflösung mit einer Titelleiste des Betriebssystems von 44 Pixeln. Das Gerät selbst misst 1900 × 1140 Pixel, also 950 × 570 pt. Alle Maße sind in pt bei dieser Größe, gezählt ab der linken oberen Ecke des Geräts (ohne Titelleiste), dazu in Prozent der Breite (B) oder Höhe (H).
- **Farben** stammen aus JPEG-Bildern: Flächen auf etwa ±4 je Kanal genau, dünne Linien und kleine Elemente auf etwa ±10.
- **(M)** gemessen im Bild, **(H)** aus dem Handbuchtext mit Seite in `pdf/handbuch.pdf`, **(S)** geschätzt oder abgeleitet.

## 1. Fenster und Aufteilung

Seitenverhältnis 5 : 3 (950 × 570 pt, M). Feste Größen laut Handbuch: Compact, Small, Medium (Standard), Large; dazu Vollbild, Skalierung und freies Ziehen am Rand (H, S. 28/29). Ich nehme an, dass 950 × 570 pt die Größe Medium ist (S).

| Bereich | Lage (pt bei 950 × 570) | Anteil | Streckt sich mit? |
|---|---|---|---|
| Kopfleiste | y 0 … 33; Logo-Lasche x 0 … 320 | 5,8 % H | Höhe fest |
| Pegelverlauf (laufende Wellenform) | x 0 … 686, y 33 … 545 | 72,2 % B, 89,8 % H | ja, nimmt alle zusätzliche Breite und Höhe |
| 0-dB-Linie | y 57 | bei 10 % H | fest unter der Kopfleiste |
| Gain-Regler (senkrechter Schacht, links im Verlauf) | x 18 … 70, y 37 … 385; darunter „GAIN“ bei y 397 | 5,5 % B, 61 % H | Höhe wächst mit |
| Erweitert-Feld (aufgeklappt, über dem Verlauf) | x 0 … 534, y 417 … 527 | 56,2 % B, 19,3 % H | Größe fest, bleibt links unten |
| dB-Zahlen des Verlaufs | rechtsbündig bei x 685 | 72,1 % B | x folgt den Metern |
| Ausgangspegel | x 689 … 721 (zwei Kanäle je 16 pt), y 57 … 545 | 3,4 % B | Höhe wächst mit |
| Pegelminderung | x 722 … 752 (zwei Spalten je 14 pt), y 57 … 545 | 3,2 % B | Höhe wächst mit |
| Verbindungslinien zwischen den Skalen | x 753 … 826 | 7,7 % B | nur bei Skala „Loudness“ |
| Lautheitsmeter | S x 827,5 … 857,5; M 859 … 866; I 867,5 … 874; y 57 … 463 | 4,9 % B | Höhe wächst mit |
| Lautheitsskala und Knöpfe rechts | Zahlen bei x 910, Knöpfe x 883 … 946 | 7 % B | |
| Lautheitszahl, Zeitskala, Pause, Zurücksetzen | y 480 … 535, x 780 … 946 | | fest unten rechts |
| Knöpfe TP, Anzeigeart, Meterskala | x 569 … 685, y 517 … 535 | | fest, links neben dem Ausgangspegel |
| Fußleiste | y 545 … 570 | 4,4 % H | Höhe fest |

Ohne die Skala „Loudness“ entfallen Verbindungslinien, Lautheitsmeter und die Spalte rechts; der Verlauf reicht dann bis an die beiden Meter am rechten Rand (`pdf/bilder/b-037.png`, M). Das Lautheitsfeld ist also ein Bereich von 198 pt Breite (20,8 % B), der sich rechts anfügt.

```
+------------------------------------------------------------------------------------------+
| [Zeichen  Gerätename]     <- ->  A/B Copy  <|   Presetname   |>   [Schloss] Help    [ ]  |  Kopf 5,8 %
|--+----+----------------------------------------------0 dB-+--+--+--------+----+--[Strm +9]|  0 dB bei 10 % H
|  |Gain|  [-0.5 dB]        [-0.3 dB]          [-1.6 dB]    |A |P |  \     |    |   -8      |
|  |    |                                             -5 dB |u |e |   \    | L  |   -11     |
|  |    |   Ausgang (dunkelblau), davor Eingang (hell) -8 dB|s |g |    '---| a  |[-14 (Strm)]|  Zielmarke
|  |[+10.5]                                           -11 dB|g |e |        | u  |   -17     |
|  |    | ------ Lautheitslinie (dünn, gelb) ------   -14 dB|a |l |        | t  |   -20     |
|  |    |                                             -17 dB|n |m |        | h  |   -23     |
|  +----+                                                   |g |. |        |    |   ...     |
|  GAIN                                                     |  |  |        |S MI|   -32     |
|<<  STYLE  LOOKAHEAD | ATTACK RELEASE | CHANNEL LINKING >>A|  |  |        -13.2  LUFS      |
|   [Modern]  (o)     |  (o)    (o)    |   (o)    (o)     D |  |  |                         |
|            0ms 5ms    0s 10s  0s 10s   0% 100% 0% 100%  V [TP|~|Loudness]  || [Short Term] o|
|  MIDI Learn v  | True Peak Limiting |  Oversampling: 8x   Dither: 16 Bits (O)  [] Out: 0.0 dBTP ⤢|  Fuß 4,4 %
+------------------------------------------------------------------------------------------+
```

**Kompakte Ansicht** (`pdf/bilder/b-043.png`, 655 × 426 pt, M): kein Pegelverlauf. Oben eine Reihe Regler: GAIN groß (88 pt) mit Wertfeld darunter, STYLE als Knopf, LOOKAHEAD, ATTACK, RELEASE (je 54 pt), CHANNEL LINKING mit zwei kleinen Reglern, OUTPUT groß mit Wertfeld. Darunter liegen die Meter waagerecht: Ausgangspegel zweizeilig mit Skala darüber, darunter die Pegelminderung in Rot von rechts nach links, darunter das Lautheitsmeter waagerecht mit S, M, I, großer Lautheitszahl links und Skala darunter. Die Fußleiste zeigt hier die vier Ausgangsoptionen als einzelne Symbole.

## 2. Farben

### Flächen und Raster

| Rolle | Farbe | Quelle |
|---|---|---|
| Kopfleiste | `#2d282f` oben, `#2c272d` unten; geht ohne Kante in den Verlauf über | M |
| Fußleiste | `#2d282f` bis `#2a252b`; Oberkante 1,5 pt `#39343b` | M |
| Hintergrund des Verlaufs | senkrechter Verlauf: `#262127` an der 0-dB-Linie, `#1c1a1f` bei −5 dB, `#171518` bei −8 dB, darunter gleichbleibend dunkel (S, dort verdeckt die Wellenform den Grund) | M |
| Rasterlinie (waagerecht, je Skalenzahl) | `#363439` auf `#1c1a1f`, also Weiß mit etwa 11 % Deckkraft, 1 Gerätepixel; über die ganze Breite des Verlaufs | M |
| 0-dB-Linie | Rot `#bf4250` (Kern), 1,5 pt | M |
| Grund der Meter | `#232126`; nicht leuchtende Segmente `#1e1c21` | M |
| Erweitert-Feld | `#46444e` oben, `#37343d` Mitte, `#35323c` unten; etwa 95 % deckend; helle Oberkante, runde Ecken rechts (8 pt) | M |
| Trennstrich im Erweitert-Feld | `#5c5b63`, 1 Pixel, senkrecht | M |
| Lasche „ADVANCED“ | `#26252a` | M |
| Feld im Fuß („True Peak Limiting“) | `#27252a` mit dunkler Kante links und rechts | M |

### Pegelverlauf

| Rolle | Farbe | Quelle |
|---|---|---|
| Ausgangspegel (hinten, reicht höher) | Dunkelblau: `#737fa7` oben, `#6c718e` unten (Verlauf über die Höhe der Fläche) | M, Spalte x 920 |
| Eingangspegel (vorn, liegt um den Gain tiefer) | helles Graublau: `#9ba1bb` oben, `#7b829c` unten | M |
| Pegelminderung | Rot, hängt von der 0-dB-Linie nach unten: Rand `#b42f3e`, innen `#802c39`; bei starker Minderung breite rote Zacken (`pdf/bilder/b-045.png`) | M |
| Lautheitslinie | dünn (1 pt), Farbe wie das Lautheitsmeter an dieser Stelle: unter dem Ziel Gelb `#e7bd6f`, am und über dem Ziel Orange bis Rot `#e36b67` | M (große Ansicht gelb, `b-045.png` rot) |
| Spitzenschild | Fläche Gelb mit Verlauf `#d3b342` nach `#c59a27`, Text `#11100e`, Ecken 4 pt, kleine Spitze nach oben zur Zacke | M |
| dB-Zahlen | `#d2d1d5` | M |
| Getönter Streifen am Gain-Regler | über dem Griff rot getönt (`#421922`), darunter halb durchsichtig dunkel (`#484654` über der Wellenform) | M |

### Meter

| Rolle | Farbe | Quelle |
|---|---|---|
| Ausgangspegel, RMS-Teil (unten) | Segmente Hellblau: `#a7b4d7` an der Oberkante des RMS-Teils, nach unten dunkler bis `#6c749a` | M |
| Ausgangspegel, Spitzenteil (über dem RMS-Teil bis zum Spitzenwert) | gedämpftes Blaugrau `#70758f` bis `#7f86a2` | M |
| Haltemarke Spitzenwert | ein helles Segment `#c6d1f0` | M |
| Pegelminderung | Segmente Rot `#ae222b`, nicht leuchtend `#2d1c22`; Haltemarke als einzelnes rotes Segment | M |
| Zahl über dem Ausgangspegel | mit True Peak Grün `#6dca01`; Orange, wenn der True Peak über dem Ausgangspegel liegt; Rot über 0 dBTP; ohne True Peak hellgrau | M, H S. 17 |
| Zahl über der Pegelminderung | `#827e84` | M |
| Lautheitsmeter, vom Ziel abwärts | 0 LU: `#fcc94d`; −2,7: `#fddf90`; −5,3: `#fff1ce`; −8: `#f0e8e0`; −10,6: `#d7daed`; −13,3: `#b3bfe1`; −16: `#8892b6`; −17,3: `#727aa0` | M, Spalte durch den Balken |
| Lautheitsmeter über dem Ziel | Rot `#df5c6c` | M, H („shown in red“) |
| Lautheitsmeter, nicht leuchtend | über dem Ziel rötlich dunkel `#2a1a1f` bis `#332228`, sonst `#1a181b` | M |
| Lautheitszahl | Farbe des Meters am Wert: hier `#e36b67` (über dem Ziel), in `b-043.png` Orange | M |
| „LUFS“, Zahlen der Lautheitsskala | `#a09ca1`, `#c9c8ca` | M |
| Verbindungslinien | `#252328` bis `#3a383d`, 1 Pixel; die Linie zum aktuellen Lautheitswert Orangerot `#c16352` | M |

Bei Unity Gain werden die Ausgangspegel gelb (H, S. 24); eine Vorlage dafür fehlt.

### Bedienelemente und Akzente

| Rolle | Farbe | Quelle |
|---|---|---|
| Reglerkappe | Verlauf `#929bba` oben nach `#535d80` unten (Blaugrau) | M, Spalte durch ATTACK |
| Reglerring außen | `#5c5f72`, innen dunkle Fuge `#191919` | M |
| Zeigerkeil | `#dfdfea`, Zeigerstrich `#2c2c31` | M |
| Stil-Knopf | Verlauf `#8f98b5` nach `#4b5471`, Text `#d7d7d8` | M |
| Griff des Gain-Reglers | Verlauf `#6e7595` nach `#495172`, Text `#f9f9fa` | M |
| Knöpfe rechts (Skala, Ziel, Zeitskala) | `#444351` oben, `#3e3d4a` unten, Text `#d6d7d7` | M |
| Knopfgruppe TP, Anzeigeart, Meterskala | `#636686`, Text `#d7d7d7`; TP an: grüner Leuchtstreifen links `#6bdb00` | M |
| Titel im Erweitert-Feld | `#ececed`; Untertitel und Skalenenden `#9c9c9d` | M |
| Text Kopf und Fuß | `#d7d7d8`; Vorsatz („Oversampling:“) `#98969a` | M |
| Akzent Grün (True Peak an) | `#63d901` (Strich über dem Knopf im Fuß) | M |
| Akzent Gelb (Schloss „Lock Output“, gewählte Anzeigeart, Unity Gain) | `#fdd423` | M |
| Akzent Rot (Gerätename im Vorbild, Bypass an, roter Bereich am Lookahead-Regler) | `#d4283b` | M |
| Akzent Blau (DC-Filter an) | `#398edd` | M (`b-035.png`) |

### Zustände

| Zustand | Aussehen | Quelle |
|---|---|---|
| Regler überfahren | „light up“: Kappe und Ring heller (S: +10 je Kanal); Wertfeld mit Name und Wert erscheint | H S. 8 |
| Erweitert-Feld zu | nur die Lasche bleibt sichtbar; das Feld fährt seitlich heraus („slide out“) | H S. 12 |
| Umgehung an | Verlauf und Meter dunkeln ab; rotes Licht oben am Bypass-Knopf | H S. 25 |
| MIDI Learn | Oberfläche abgedunkelt, oben eine helle Leiste mit „MIDI LEARN“, Hinweistext und „Close“; der gewählte Regler trägt einen roten Rahmen, alle belegbaren ein Schildchen | M (`b-045.png`), H S. 31 |
| Copy nach dem Kopieren, Redo ohne Schritt, B von A/B | Text gedimmt: Redo `#7d7b80`, B `#656368` | M, H S. 33 |

## 3. Schrift

Dieselbe Schriftart wie bei den anderen beiden Vorbildern: serifenlos, offen, breit laufend, Ziffern gleich breit. Pro-L 2 setzt die Titel im Erweitert-Feld in Großbuchstaben mit leichter Sperrung (etwa 6 % der Schriftgröße). In OSYNTH: Inter, Titel über `malen::text_gesperrt`.

| Rolle | Größe (pt bei 570 pt Höhe) | Anteil H | Gewicht, Schreibung | Farbe |
|---|---|---|---|---|
| Kopfleiste (Presetname, Copy, Help) | 11,5 | 2,0 % | Regular | `#d7d7d8` |
| Fußleiste | 11,5 | 2,0 % | Regular | Wert `#d7d7d8`, Vorsatz `#98969a` |
| dB-Zahlen am Verlauf („−5 dB“) | 11 | 1,9 % | Regular | `#d2d1d5` |
| Titel im Erweitert-Feld (STYLE, LOOKAHEAD …) | 10 | 1,75 % | Medium, Großbuchstaben, gesperrt | `#ececed` |
| Untertitel (TRANSIENTS, RELEASE) | 8,5 | 1,5 % | Regular, Großbuchstaben, gesperrt | `#9c9c9d` |
| Skalenenden unter den Reglern („0 ms“, „5 ms“) | 8,5 | 1,5 % | Regular | `#9c9c9d` |
| Spitzenschild („−0.3 dB“) | 11,5 | 2,0 % | Medium | `#11100e` auf Gelb |
| Wert im Griff des Gain-Reglers („+10.5“) | 11,5 | 2,0 % | Medium | `#f9f9fa` |
| „GAIN“ unter dem Schacht | 10 | 1,75 % | Medium, Großbuchstaben, gesperrt | `#d7d9e2` mit 60 % Deckkraft |
| Zahlen über den Metern („−1.0“, „−6.5“) | 10,5 | 1,8 % | Regular | Grün oder Grau, siehe oben |
| Lautheitsskala | 11 | 1,9 % | Regular | `#c9c8ca` |
| Lautheitszahl | 18,5 | 3,2 % | Regular | Farbe des Meters |
| „LUFS“ | 10 | 1,75 % | Regular | `#a09ca1` |
| Knöpfe (Stil, Skala, Ziel, Zeitskala, TP, Loudness) | 11 | 1,9 % | Regular | `#d6d7d7` |
| „ADVANCED“ auf der Lasche | 9, senkrecht von oben nach unten | 1,6 % | Medium, gesperrt | `#c7c6c9` |

In OSYNTH: `FS_MIKRO` (9) für 8,5, `FS_KLEIN` (10), `FS_NEBEN` (11), `FS_TEXT` (12) für 11,5, `FS_ANZEIGE` (18) für die Lautheitszahl.

## 4. Bedienelemente einzeln

### Drehregler

Plastisch, mit Verlauf auf der Kappe und einem hellen Keil als Zeiger. Sie stehen im Erweitert-Feld, im Ausgangsfeld und in der kompakten Ansicht.

| Teil | Maß und Farbe | Quelle |
|---|---|---|
| Kappe groß (LOOKAHEAD, ATTACK, RELEASE) | 54 pt Durchmesser | M |
| Ring groß | 67 pt Außendurchmesser, 6 pt breit, mit sechs kurzen Teilstrichen im Abstand von 45°, unten offen (270° Umfang, 7:30 bis 4:30 Uhr) | M |
| Kappe klein (Channel Linking) | 38 pt, Ring 49 pt | M |
| Kappe im Ausgangsfeld | 54 pt in einem oben runden Feld (`pdf/bilder/b-035.png`) | M |
| Zeiger | heller Keil in Tropfenform: ein Kreisausschnitt von etwa 28 pt Länge und 60° Breite, der vom Rand der Kappe nach innen zeigt und sie am Rand leicht überragt; darin ein dunkler Strich von 10 pt als eigentliche Marke | M (`b-007.png`, `b-013.png`) |
| Skalenenden | zwei kleine Texte unter dem Regler, links Kleinstwert, rechts Größtwert | M |
| Titel | über dem Regler, Großbuchstaben | M |
| Roter Bereich | am Lookahead-Regler ist das untere linke Ringstück dunkelrot (`#6a3741`, im Bild klein): sehr kurze Vorschauzeiten | M |
| Wertanzeige | kein Zahlenfeld; beim Überfahren ein Wertfeld mit Name und Wert | H S. 8 |

Verhalten (H, S. 8): vier Arten. Senkrecht ziehen auf der Mitte der Kappe; den Keil greifen und im Kreis führen, weiter weg vom Regler stellt feiner; Mausrad; Doppelklick für die Texteingabe. Strg+Klick setzt zurück, Umschalt stellt fein, Alt koppelt gegenläufig.

### Gain-Regler

Ein senkrechter Schacht links im Pegelverlauf, 52 pt breit, mit 1 Pixel hellem Rand links (`#a19db8`) und runden Ecken unten. Der Griff ist ein Feld von 49 × 20 pt mit dem Wert („+10.5“). Über dem Griff ist der Schacht rot getönt, je mehr Minderung anliegt, desto kräftiger (S aus den Bildern). Klick irgendwo im Schacht und senkrecht ziehen, Mausrad, Doppelklick für die Eingabe; Alt beim Ziehen senkt den Ausgangspegel um denselben Betrag (H, S. 8).

### Knöpfe, Umschalter, Menüs

| Element | Aussehen | Quelle |
|---|---|---|
| Stil-Knopf | 89 × 21 pt, Ecken 4 pt, blaugrauer Verlauf, Name mittig; Klick öffnet die Liste der acht Stile | M |
| « » am Erweitert-Feld | Doppelpfeile oben links und oben rechts im Feld; klappen das Feld zu und auf. Laut Handbuch sitzt der Knopf „Advanced“ unter dem Gain-Regler | M, H S. 12 |
| Knopfgruppe TP, Anzeigeart, Meterskala | drei Felder in einer Gruppe, 18 pt hoch, zusammen 116 pt breit: „TP“ (26 pt, grüner Streifen links wenn an), Symbol der Anzeigeart (27 pt), Name der Skala („Loudness“, „−48 dB“) | M |
| Auswahl der Anzeigeart | klappt unter dem Knopf als Reihe von fünf Symbolknöpfen aus (je 24 × 17 pt): Slow Down, Fast, Slow, Infinite, Off (rotes Kreuz); das gewählte ist gelb | M (`b-022.png`), H S. 17 |
| Knöpfe im Lautheitsfeld | 64 × 18 pt, Ecken 3 pt: Skala („Strm +9“, „EBU +9“), Ziel („−14 (Strm)“, „−23 (EBU)“), Zeitskala („Short Term“) | M |
| Pause, Zurücksetzen | zwei Symbole ohne Fläche links und rechts der Zeitskala | M |
| „True Peak Limiting“ im Fuß | Textknopf in einem leicht abgesetzten Feld; an: grüner Strich (32 × 2 pt) über dem Text | M |
| „Oversampling:“ und „Dither:“ | Vorsatz grau, Wert hell; Klick auf den Wert öffnet ein Menü (Oversampling) oder ein Feld (Dither) | M (`b-027.png`, `b-029.png`) |
| Dither-Feld | 80 × 75 pt über der Fußleiste, oben rund: „Dither:“ mit Wert, „Noise Shaping:“ mit Wert, je per Klick umschaltbar | M (`b-029.png`) |
| Ausgangsfeld | klappt über „Out: …“ auf, 82 × 135 pt, oben halbrund: Regler Ausgangspegel, darunter vier Schalter in einer Reihe: DC (an: blaue Fläche), Sidechain-Auslösung (Symbol), Unity Gain („1:1“, an: gelbes Licht), Abhören der Minderung (Kopfhörer) | M (`b-035.png`), H S. 24 |
| Schloss neben den Presets | kleines Symbol aus Balken und Schloss; gelb, wenn „Lock Output“ an ist | M, H S. 10 |
| Menüs | Menüs des Betriebssystems (hell, Haken vor dem gewählten Eintrag) | M (`b-011.png`, `b-027.png`) |

### Erweitert-Feld

Ein Feld über dem unteren linken Teil des Verlaufs, 534 × 110 pt, links bündig am Fensterrand, rechts mit runden Ecken und der senkrechten Lasche „ADVANCED“ (18 pt breit). Inhalt von links nach rechts (x in pt, M):

| x (Mitte) | Element |
|---|---|
| 9 | « (zuklappen) |
| 67 | Titel STYLE, darunter der Stil-Knopf (x 22 … 111, y Mitte 80 pt unter Feldoberkante) |
| 160 | Titel LOOKAHEAD, Regler, Skalenenden „0 ms“ und „5 ms“ |
| 207 | Trennstrich |
| 252 | Titel ATTACK, Regler, „0 s“ und „10 s“ |
| 331 | Titel RELEASE, Regler, „0 s“ und „10 s“ |
| 377 | Trennstrich |
| 446 | Titel CHANNEL LINKING über beiden kleinen Reglern |
| 415 | Untertitel TRANSIENTS, kleiner Regler, „0%“ und „100%“ |
| 476 | Untertitel RELEASE, kleiner Regler, „0%“ und „100%“ |
| 522 | » und die Lasche ADVANCED |

Senkrecht: Titel 13 pt unter der Oberkante, Untertitel bei 29 pt, Reglermitte bei 60 pt (kleine Regler 66 pt), Skalenenden bei 96 pt.

Die acht Stile heißen im Vorbild Transparent, Punchy, Dynamic, Allround, Aggressive, Modern, Bus, Safe (H, S. 12). Ob OSYNTH dieselben Wörter nimmt, entscheidet Steven (siehe Abschnitt 8).

Die Surround-Zusätze (Knöpfe „+C“, „+LFE“, erweiterter Reglerbereich) braucht OSYNTH vorerst nicht.

## 5. Anzeigen

### Laufende Wellenform

- **Richtung.** Neues Signal erscheint rechts am Rand vor den Metern und wandert nach links (M: Die Lautheitslinie und die jüngsten Zacken enden rechts an der Skala). Im Modus „Slow Down“ läuft die Anzeige langsam und springt zurück, sobald das Signal den rechten Rand erreicht (H, S. 17).
- **Modi** (H, S. 17): Slow Down (langsam, mit Rücksprung), Fast (gleichmäßig schnell, wie in Version 1), Slow (gleichmäßig langsam, passt zu Short Term), Infinite (alles seit dem Öffnen, verdichtet sich bei jedem Füllen), Off. Zahlen in Sekunden je Fensterbreite nennt das Handbuch nicht. Aus der großen Ansicht geschätzt: In „Slow Down“ sind auf 686 pt etwa 8 bis 10 Sekunden zu sehen (S, aus der Dichte der Schläge).
- **Senkrechte Skala.** Linear in dB. Bei der Skala „Loudness“ gemessen: 12,7 pt je dB, 0 dB bei y 57, unterer Rand etwa −38 dB. Beschriftet ist in 3-dB-Schritten, ausgerichtet am Lautheitsziel (Ziel −14: 0, −5, −8, −11, −14 …), bei kleinem Fenster in 6-dB-Schritten (`b-025.png`). Die Skalen 16, 32 und 48 dB zeigen den oberen Teil linear und gedehnt (bei 16 dB die obersten 5 dB), darunter gestaucht (H, S. 16). Die genaue Kennlinie steht nicht im Handbuch; Vorschlag: obere 60 % der Höhe linear für die obersten 5, 10 und 15 dB, der Rest linear für den verbleibenden Bereich (S).
- **Schichten von hinten nach vorn:** Raster, Ausgangspegel (dunkelblau, als gefüllte Fläche von unten bis zum Spitzenwert), Eingangspegel (hell), Pegelminderung (rot, von oben), Lautheitslinie, Spitzenschilder, Gain-Regler, Erweitert-Feld.
- **Spitzenschilder.** Für die deutlichsten Zacken der Pegelminderung: gelbes Schild mit dem Wert („−1.6 dB“), 44 × 19 pt, mit einer kleinen Spitze zur Zacke; es sitzt direkt unter der Zacke und läuft mit ihr nach links. Schilder überdecken sich nicht; nur die größte Zacke eines Abschnitts bekommt eines (S aus den Bildern).
- **Lautheitslinie.** Zeigt die Lautheit der gewählten Zeitskala über die Zeit. Weil die Lautheitsskala anders geteilt ist als die dB-Skala des Verlaufs, liegt die Linie auf der dB-Skala bei dem Wert, der der Lautheit entspricht, und die Verbindungslinien rechts führen zur Lautheitsskala.

### Ausgangspegel und Pegelminderung

Zwei Meter direkt rechts am Verlauf, mit derselben Skala wie der Verlauf. Beide bestehen aus waagerechten Segmenten: 3 pt hoch, 1 pt Lücke (Raster 4 pt, M).

- Ausgangspegel: zwei Kanäle. Jeder zeigt Spitzenwert und RMS zugleich. Der RMS-Wert folgt der Momentary-Zeit nach EBU R128, je Kanal und als gemeinsamer Wert (H, S. 16). Im Bild (`b-019.png`) ist der helle untere Teil der RMS-Pegel, der gedämpfte Teil darüber reicht bis zum aktuellen Spitzenwert, ein einzelnes helles Segment hält den höchsten Spitzenwert; zwei weitere Marken zeigen die Lautheit gesamt und je Kanal.
- Pegelminderung: zwei rote Spalten von oben nach unten, mit Haltemarke.
- Über den Metern stehen die Höchstwerte als Zahl; Klick setzt sie zurück (H, S. 16).
- K-Skalen (K-12, K-14, K-20): oberer Bereich des Meters rot als „laute Zone“ (H, S. 16). Vorlage fehlt.

### Lautheitsfeld

Nur bei der Meterskala „Loudness“ (H, S. 19/20).

- **Lautheitsmeter:** drei Balken nebeneinander. Der breite zeigt die gewählte Zeitskala, die beiden schmalen die anderen beiden; darunter ihre Buchstaben (S, M, I, in der Reihenfolge der Balken). Segmente wie bei den anderen Metern. 15 pt je LU bei Skala +9 (27 LU auf 406 pt).
- **Skala:** +9 oder +18 LU über dem Ziel, absolut (LUFS) oder relativ (Ziel = 0). Zahlen rechts neben dem Meter in 3-LU-Schritten mit kurzem Strich.
- **Zielmarke:** Der Zielknopf sitzt in der Skala genau auf Höhe des Ziels und zeigt den Wert („−14 (Strm)“). Vorgaben: −9, −14, −23 (EBU), −24, eigener Wert. Über dem Ziel färbt sich das Meter rot.
- **Skalenknopf** oben rechts („Strm +9“, bei Ziel −23 „EBU +9“ oder „EBU +18“).
- **Zahl über dem Meter:** höchster Momentary- oder Short-Term-Wert („Max M: −18.6“); bei Integrated per Knopf wählbar.
- **LRA:** bei Integrated links am Meter eine kleine Klammer in Orange mit „LRA“ und dem Wert (`b-025.png`).
- **Große Lautheitszahl** unter dem Meter, rechts daneben „LUFS“.
- **Zeitskala** (Momentary, Short Term, Integrated) als Knopf darunter, links Pause, rechts Zurücksetzen. Zurücksetzen löscht auch die Höchstwerte der anderen Meter. „Auto-Reset“ im Menü des Knopfs setzt beim Start der Wiedergabe zurück.
- **Verbindungslinien:** je Zahl der dB-Skala eine dünne Linie, die waagerecht aus dem Verlauf kommt, in einem S-Bogen auf die Höhe desselben Werts der Lautheitsskala steigt und waagerecht ans Meter läuft. Die Linie zum aktuellen Wert ist orange.

### True-Peak-Anzeige

Der Knopf „TP“ schaltet die True-Peak-Messung des Ausgangsmeters: grüner Leuchtstreifen im Knopf, die Zahl über dem Meter wird grün, bei Überschreiten des Ausgangspegels orange, über 0 dBTP rot (H, S. 17). Mit True Peak Limiting zeigt die Fußleiste „dBTP“ statt „dB“ (H, S. 14).

## 6. Verhalten

Alle Angaben aus `pdf/handbuch.pdf`.

| Ereignis | Wirkung | Seite |
|---|---|---|
| Gain-Regler ziehen, Mausrad, Doppelklick | Gain; langsames Ziehen stellt feiner; Alt koppelt den Ausgangspegel gegenläufig | 8 |
| Klick auf « oder » am Erweitert-Feld | Feld fährt heraus oder hinein | 12 |
| Klick auf den Stil-Knopf | Liste der Stile | 12 |
| Regler überfahren | Regler leuchtet auf, Wertfeld erscheint | 8 |
| Klick auf eine Zahl über den Metern | Höchstwert zurücksetzen | 16 |
| Klick auf den Skalenknopf | Menü: 16 dB, 32 dB, 48 dB, K-12, K-14, K-20, Loudness | 16 |
| Klick auf das Symbol der Anzeigeart | Reihe mit fünf Anzeigearten | 17 |
| Klick auf „TP“ | True-Peak-Messung an oder aus | 17 |
| Klick auf Zielknopf, Skalenknopf, Zeitskala | jeweiliges Menü | 19/20 |
| Pause, Zurücksetzen | Lautheitsmessung anhalten, alle Messwerte löschen | 20 |
| „Out: …“ überfahren | Ausgangsfeld klappt auf; senkrecht ziehen auf dem Text ändert den Pegel direkt, Doppelklick öffnet die Eingabe | 25 |
| Bypass | Anzeige dunkelt ab, rotes Licht am Knopf; Umgehung gleicht die Latenz aus und blendet weich | 25 |
| Unity Gain | gelbes Licht am Knopf, Ausgangsmeter gelb; die Meter zeigen weiter die Pegel, als wäre der normale Ausgangspegel gesetzt | 24/25 |
| Schloss an | Gain, Ausgang, DC, Unity Gain, True Peak, Oversampling, Dither bleiben beim Presetwechsel erhalten | 10 |
| Fenstergröße | Menü: Compact, Small, Medium, Large, Skalierung; Vollbild oben rechts, Escape beendet | 28/29 |
| Messeinstellungen | wechseln nicht mit dem Preset, werden mit dem Projekt gespeichert; jede Änderung wird Standard für neue Instanzen | 17 |

In der kompakten Ansicht lassen sich Gain und Ausgang auch durch Ziehen auf den Zahlenfeldern unter den Reglern ändern (S. 29).

## 7. Vollständige Liste der Bedienelemente

Lage in Prozent der Breite, gemessen an der großen Ansicht.

**Kopfleiste (Mitte bei y 3,3 % H)**

| Nr. | Element | x |
|---|---|---|
| K1 | Zeichen und Gerätename auf Lasche | 0 … 33,7 % |
| K2 | Rückgängig | 38,8 % |
| K3 | Wiederholen | 41,8 % |
| K4 | A/B | 47 % |
| K5 | Copy | 50,2 % |
| K6 | Voriges Preset ◀ | 55,9 % |
| K7 | Presetname (Klick: Presetmenü mit Ordnern, „Save As…“, „Options“) | Mitte 67,7 % |
| K8 | Nächstes Preset ▶ | 79,4 % |
| K9 | Lock Output (Schloss) | 84,6 % |
| K10 | Help | 88,9 % |
| K11 | Vollbild | 93,4 % |

**Pegelverlauf**

| Nr. | Element | Lage |
|---|---|---|
| V1 | Gain-Regler mit Wertgriff | links, x 1,9 … 7,4 % |
| V2 | Spitzenschilder | an den Zacken |
| V3 | dB-Skala | rechts im Verlauf |
| V4 | Erweitert-Feld mit «, Stil, Lookahead, Attack, Release, Channel Linking Transients, Channel Linking Release, » | unten links |
| V5 | TP | x 59,9 … 62,6 %, y 92,3 % H |
| V6 | Anzeigeart | x 62,7 … 65,6 % |
| V7 | Meterskala | x 65,7 … 72,1 % |

**Meter und Lautheitsfeld**

| Nr. | Element | Lage |
|---|---|---|
| M1 | Höchstwert Ausgang (Zahl, Klick setzt zurück) | über dem Ausgangsmeter, y 8 % H |
| M2 | Höchstwert Pegelminderung | über dem Minderungsmeter |
| M3 | Ausgangsmeter, Minderungsmeter | x 72,5 … 79,2 % |
| M4 | Höchstwert Lautheit, bei Integrated mit Knopf Max M / Max S | über dem Lautheitsmeter |
| M5 | Skalenknopf Lautheit | rechts oben, x 92,9 … 99,6 %, y 8,2 … 11,4 % H |
| M6 | Zielknopf | rechts, auf Höhe des Ziels |
| M7 | Lautheitsmeter mit S, M, I | x 87,1 … 92 % |
| M8 | LRA-Klammer | links am Meter, nur bei Integrated |
| M9 | Lautheitszahl und „LUFS“ | y 87 % H |
| M10 | Pause | x 83,2 %, y 92,3 % H |
| M11 | Zeitskala | x 85 … 92,3 % |
| M12 | Zurücksetzen | x 94,2 % |

**Fußleiste (Mitte bei y 97,8 % H)**

| Nr. | Element | x |
|---|---|---|
| F1 | MIDI Learn | 6,5 … 11,9 %, Menüpfeil bei 14 % |
| F2 | True Peak Limiting | 23,8 … 34,5 % |
| F3 | Oversampling (Off, 2x, 4x, 8x, 16x, 32x) | Vorsatz 43,2 … 50,4 %, Wert 51,8 … 53 % |
| F4 | Dither (Off, 24, 22, 20, 18, 16 Bits) und Noise Shaping (Basic, Optimized, Weighted) | Vorsatz 62,4 … 65,8 %, Wert 66,5 … 71,8 % |
| F5 | Globaler Bypass | 80,8 % |
| F6 | Ausgangspegel („Out: 0.0 dBTP“) mit Ausgangsfeld: Regler, DC, Sidechain-Auslösung, Unity Gain, Abhören | 83,6 … 90,6 % |
| F7 | Fenstergröße | 93,4 % |

## 8. Was eigene Namen braucht

| Stelle im Vorbild | Was dort steht | Vorschlag für OSYNTH |
|---|---|---|
| Lasche oben links | Herstellerzeichen, Herstellername mit Unterzeile, Produktname mit hochgestellter Versionsziffer in Rot `#d4283b` | Zeichen von OSYNTH in Grau, „Limiter“ in `#d4283b`, gleiche Form und Lage der Lasche |
| Fenstertitel | Hersteller und Produkt | „Limiter · Spurname“ |
| Presetnamen („Modern“, „Default Setting“, Ordner nach Musikrichtung) | eigene Namen des Herstellers | eigene Presets; Standard „Grundeinstellung“ |
| Namen der acht Stile | Wörter des Herstellers, aber allgemeine englische Begriffe | Entscheidung Steven: gleiche Wörter (leichter für Umsteiger) oder deutsche (Transparent, Druckvoll, Dynamisch, Allround, Aggressiv, Modern, Bus, Sicher). Im Code heißen sie ohnehin neutral |
| Help-Menü und Hilfeblasen | Produktname, Verweise auf den Hersteller | eigene Texte |
| Knopftexte „Strm +9“, „EBU +9“, „−14 (Strm)“ | Abkürzungen des Herstellers für Normen | übernehmen: Es sind Bezeichnungen der Normen, keine Marken |

Zeichen, Symbole und Schrift des Vorbilds werden nicht übernommen.

## 9. Umsetzung in OSYNTH

**Was schon da ist**

- `eigen/limiter.rs` zeichnet heute einen Verlauf (`verlauf_zeichnen`), eine Meterspalte und kennt den Zustand „erweitert“ (`ist_erweitert`). Das Gerüst für Fenster, Parameterwege und Meterwerte (`meter_lesen`) bleibt.
- `eigen/rack.rs`: `flaeche_senkrecht` für alle Verläufe (Kopf, Feld, Knöpfe, Griff), `verlauf_kreis` für die Reglerkappe, `schatten`, `innenschatten` für den Schacht, `rack::regler` als Vorlage für einen plastischen Regler mit Skalenenden und für das Verhalten (senkrecht ziehen, fein, Mausrad, zurücksetzen). `rack::meter` ist ein Segment-Meter und lässt sich für die drei Meter anpassen.
- `malen::text_gesperrt` und `rack::text` für gesperrte Titel.
- `widgets::Spitzenhaltung` für Haltemarken.

**Was neu gebraucht wird**

1. Palette des Geräts an einer Stelle; Ausnahme in `crates/osynth/tests/designsystem.rs`.
2. Laufende Wellenform als Netz: je Bildspalte Spitzenwert Eingang, Ausgang und Pegelminderung, gefüllt mit senkrechtem Verlauf. Dazu ein Ringpuffer mit fester Zeit je Spalte und die fünf Anzeigearten. Paket L muss Eingangsspitze, Ausgangsspitze, Minderung und Lautheit je Zeitschritt in seiner Anzeige liefern.
3. Spitzenschilder mit Auswahl der größten Zacken und Kollisionsvermeidung.
4. Regler mit Keil: Kappe mit Verlauf, Ring mit Teilstrichen, Tropfenkeil. Zusätzlich die zweite Bedienart „am Keil im Kreis führen“.
5. Senkrechter Schieber mit Wertgriff im Schacht.
6. Lautheitsmeter mit Farbverlauf je Segment nach Abstand zum Ziel, Zielknopf in der Skala, Verbindungslinien als S-Bögen (kubische Kurven).
7. Aufklappfelder über der Fußleiste (Ausgang, Dither), die beim Überfahren erscheinen.
8. Herausfahrendes Erweitert-Feld (Bewegung über etwa 150 ms, S).
9. Kompakte Ansicht als zweite Aufteilung.

**Reihenfolge**

1. Palette, Fenster 5 : 3, Kopf- und Fußleiste, Hintergrund und Raster des Verlaufs, dB-Skala.
2. Laufende Wellenform mit einer Anzeigeart, Pegelminderung, 0-dB-Linie.
3. Ausgangs- und Minderungsmeter mit Zahlen.
4. Gain-Regler.
5. Erweitert-Feld mit Stil-Knopf und fünf Reglern.
6. Lautheitsfeld mit Meter, Ziel, Skala, Zeitskala, Linie im Verlauf, Verbindungslinien.
7. Spitzenschilder, übrige Anzeigearten, TP-Anzeige.
8. Fußleiste: True Peak, Oversampling, Dither-Feld, Ausgangsfeld.
9. Kompakte Ansicht, MIDI Learn, Vollbild.

## 10. Belege

Alle Dateien unter `~/.cache/osynth-vorlagen/limiter/`.

| Aussage | Vorlage | Art |
|---|---|---|
| Fenstergröße, Lagen, Anteile, alle Farben der Flächen, Meter, Regler | `bilder/produkt-screenshot.jpg` (1900 × 1184) | M |
| Aufteilung ohne Lautheitsfeld | `pdf/bilder/b-037.png` | M |
| Beschriftete Übersicht | `pdf/bilder/b-005.png` | M |
| Erweitert-Feld | `pdf/bilder/b-013.png`, große Ansicht | M |
| Regler und Keil | `pdf/bilder/b-007.png`, `b-013.png` | M |
| Gain-Regler | `pdf/bilder/b-008.png`, große Ansicht | M |
| Meter mit Erklärung der Marken | `pdf/bilder/b-019.png` | M |
| Lautheitsfeld mit LRA und EBU-Ziel | `pdf/bilder/b-025.png`, `bilder/sos-3.jpg` | M |
| Knopfgruppe TP, Anzeigearten | `pdf/bilder/b-016.png`, `b-018.png`, `b-022.png`, `b-023.png` | M |
| Dither-Feld, Oversampling-Menü | `pdf/bilder/b-029.png`, `b-027.png` | M |
| Ausgangsfeld | `pdf/bilder/b-035.png` | M |
| Kompakte Ansicht | `pdf/bilder/b-043.png`, `bilder/produkt-feature-1.jpg` | M |
| MIDI Learn | `pdf/bilder/b-045.png` | M |
| Starke Pegelminderung, rote Lautheitslinie | `pdf/bilder/b-045.png` | M |
| Bedienung, Stile, Messung, Anzeigearten, Lautheit, Ausgang | `pdf/handbuch.pdf` (Text in `pdf/using.txt`) | H |
| Zeit je Fensterbreite in den Anzeigearten, Kennlinie der Skalen 16/32/48 dB, Regel für die Spitzenschilder, Aussehen bei Unity Gain und bei K-Skalen, Zustand „überfahren“, Dauer der Bewegungen | keine Vorlage | S |

Nicht ausgearbeitet: Surround-Ansicht, iOS-Ansicht.
