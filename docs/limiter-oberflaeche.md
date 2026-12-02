# Limiter: Oberfläche im Aussehen des Vorbilds (OSY-60, Auftrag 0291, Paket UI-L)

Stand: 02.12.2026. Das Fenster des Limiters sieht aus und bedient sich wie sein Vorbild
Pro-L 2 (bewusste Ausnahme vom Designsystem, `AGENTS.md`). Alles ist im Code gezeichnet; es
gibt keine Grafik-, Schrift- oder Ressourcendatei des Vorbilds und keinen fremden Namen in der
Oberfläche. Zeichenvorlage: `docs/geraete-recherche/aussehen-limiter.md`.

Die Vergleichsbilder Vorbild neben Nachbau liegen außerhalb des Repos unter
`~/.cache/osynth-vorlagen/vergleich/limiter/`. Eigene Bilder: `docs/bilder/fabfilter-nachbau/limiter/`
(neu erzeugen mit `tools/limiter_bilder.sh`).

![Limiter mit Erweitert-Feld](bilder/fabfilter-nachbau/limiter/lim-vorbild-950x570@1.7.png)

## Aufbau im Code

`crates/osynth/src/eigen/limiter/`:

| Datei | Inhalt |
|---|---|
| `mod.rs` | Maße, Farbwelt (`PAL`), Maßstäbe (`Massstab`, `Skala`), Anzeigearten, Messwerte der Meter, Zustand der Bedienung, Automation-Naht, `fenster()` |
| `verlauf.rs` | Speicher der laufenden Anzeige ohne egui: Punkte aus dem Rechenkern holen, Spalten an der Zeit ausrichten, geglätteter Kopf, Zacken der Pegelminderung, Auswahl der Schilder, Anzeigeart „Alles“ |
| `anzeige.rs` | laufende Pegelanzeige (Hintergrund, Raster, Eingang, Ausgang, Pegelminderung, Lautheitslinie, Schilder, dB-Skala), Verstärkungsregler, Knopfgruppe TP / Anzeigeart / Maßstab |
| `meter.rs` | Ausgangspegel und Pegelminderung in Segmenten, Lautheitsfeld |
| `feld.rs` | Erweitert-Feld, plastischer Regler mit Keil, Stil-Knopf |
| `leisten.rs` | Kopfleiste, Fußleiste, Dither-Feld, Ausgangsfeld mit Sidechain-Quelle |
| `klein.rs` | Kurzfassung in der Geräte-Kette (Designsystem von OSYNTH, vom Wächter geprüft) |

Das Fenster zeichnet seine Kopfleiste selbst (wie Kanal-EQ und Multiband); `eigen/mod.rs`
reicht dafür den ganzen Fensterinhalt durch. Vorgabe-Größe 950 × 570 (die mittlere Größe des
Vorbilds), kleinste 720 × 430, frei ziehbar. Leisten, Meter, Lautheitsfeld und Erweitert-Feld
haben feste Maße; die laufende Pegelanzeige nimmt alle zusätzliche Breite und Höhe.

Gemeinsame Bausteine kommen aus `eigen/vorbild.rs` (Lasche, Aufklappfeld, Symbolknopf,
Textknopf, Wertfeld, Bedienung der Regler) und aus `eigen/multiband/teile.rs`
(`verlauf_stufen`, `huelle`).

## Aufteilung des Fensters (Punkte bei 950 × 570)

| Bereich | Lage |
|---|---|
| Kopfleiste | y 0 … 33; Lasche mit „OSYNTH“ und dem Gerätenamen in `#d4283b` bis x 320 |
| Laufende Pegelanzeige | x 0 … 686, y 33 … 545; 0-dB-Linie bei y 57 |
| Verstärkungsregler | Schacht x 18 … 70, y 37 … 386 |
| Erweitert-Feld | x 0 … 533, y 421 … 525; fährt in 150 ms seitlich heraus, zugeklappt bleibt die Lasche |
| Knopfgruppe TP / Anzeigeart / Maßstab | x 569 … 685, y 517 … 535 |
| Ausgangspegel, Pegelminderung | x 689 … 752 |
| Lautheitsfeld | x 752 … 950 (nur beim Maßstab „Lautheit“; sonst reicht der Verlauf bis an die Meter) |
| Fußleiste | y 545 … 570, als Lasche; links und rechts läuft der Verlauf daneben aus |

## Laufende Pegelanzeige

Quelle ist `osynth_geraete::limiter::LimiterAnzeige`: ein Ring mit 400 Punkten je Sekunde
(Eingangsspitze nach und vor der Verstärkung, Ausgangsspitze, Pegelminderung, Lautheit momentan,
Kurzzeit, integriert). Die
Oberfläche liest je Bild nur das Neue und hält 120 s selbst vor, weil die langsamen Arten auf
einem breiten Fenster weiter zurückreichen als der Ring.

- **Eingang** (hell, vorn) steht wie im Vorbild **vor** der Verstärkung, also um sie tiefer als
  der **Ausgang** (dunkelblau, hinten). Der Rechenkern liefert diesen Wert je Punkt mit
  (`VerlaufPunkt::ein_roh`), zeitgleich zum Ausgang. Dreht man an der Verstärkung, bleibt der
  schon gezeichnete Eingang stehen.
- **Pegelminderung** hängt rot von der 0-dB-Linie, auf derselben Skala.
- **Lautheitslinie**: die Lautheit der gewählten Zeitskala, auf der dB-Skala bei ihrem Wert.
  Unter dem Ziel gelb, darüber innerhalb von 1 LU orange bis rot (wie das Lautheitsmeter).
- **Spitzenschilder** an den tiefsten Zacken der Pegelminderung: Eine Zacke ist eine Spitze,
  die 75 ms lang nicht übertroffen wird; auf der fallenden Flanke danach entsteht keine. Das
  Schild bekommt die tiefste Zacke zuerst, jede weitere nur mit 150 Punkten Abstand zu allen
  gewählten. Die Auswahl hängt nur von den Zacken ab, nicht vom Bildschirm: Die Schilder laufen
  mit, ohne zu springen.

**Fließend und ohne Flimmern:**

- Die Spalten sind an der Zeit ausgerichtet: Spalte `k` fasst immer die Punkte `k·m … (k+1)·m − 1`
  mit dem Größtwert zusammen, `m` so, dass eine Spalte mindestens ein Gerätepixel breit ist.
  Eine Spitze steckt in jedem Bild in derselben Spalte und behält ihre Höhe; beim Laufen wird
  das fertige Bild nur verschoben (Tests `spalten_sind_an_der_zeit_ausgerichtet_…`).
- Der Kopf der Anzeige läuft mit der Uhr des Bildschirms und wird nur sanft an den Stand des
  Rechenkerns herangeführt (80 ms Vorrat). Der Rechenkern liefert blockweise; ohne das ruckte
  das Bild im Takt der Blöcke (Test `kopf_laeuft_gleichmaessig_…`: Schwankung unter 1,2 Punkten
  des Verlaufs je Bild, roh wären es 0 bis 17).
- Die Kanten der Flächen sind geglättet (ein Strich in der Farbe der Fläche an ihrer Oberkante).

**Ruhe:** Das Fenster fordert nur ein neues Bild an, solange im sichtbaren Bereich etwas läuft
oder ein Meter noch ausklingt. Steht die Wiedergabe, bleibt das Bild stehen. Läuft der
Rechenkern mit Stille weiter, läuft der Rest aus dem Bild; danach ist Ruhe (Test
`ruhe_ohne_neuzeichnen_und_laufende_anzeige`). Je Bild: einige Dutzend Atomics lesen, die
sichtbaren Punkte zu Spalten zusammenfassen (höchstens einige tausend Vergleiche), drei Netze.

### Anzeigearten

Knopf in der Mitte der Gruppe unten rechts; er klappt eine Reihe mit fünf Symbolen auf.

| Art (Vorbild) | Verhalten | Geschwindigkeit |
|---|---|---|
| Langsam bis voll (Slow Down) | Das Bild läuft langsam; das Signal schreibt sich nach rechts vor. Am rechten Rand springt das Bild in 0,3 s so weit zurück, dass der Schreibkopf bei 40 % der Breite steht | Zeitmaßstab wie „Schnell“, das Bild läuft mit einem Viertel davon |
| Schnell (Fast) | gleichmäßig | 110 Punkte je Sekunde (6,2 s auf 686 Punkten) |
| Langsam (Slow) | gleichmäßig, mehr Vergangenheit | 37 Punkte je Sekunde (18,5 s) |
| Alles (Infinite) | alles, seit die Art gewählt wurde; 2048 Spalten, bei jedem Füllen werden je zwei zusammengelegt (10 s, 20 s, 41 s …). Nach 2 s Stille ruht die Sammlung, bis wieder Signal kommt | |
| Aus (Off) | keine laufende Anzeige, kein Neuzeichnen | |

Die Geschwindigkeiten nennt das Handbuch des Vorbilds nicht; sie sind aus der großen
Herstelleransicht geschätzt und stehen als Konstanten in `mod.rs` (`TEMPO_SCHNELL`,
`TEMPO_LANGSAM`, `LANGSAM_ANTEIL`, `RUECKSPRUNG_AUF`). Auch die genaue Bewegung von „Slow Down“
ist aus dem Handbuchtext gedeutet.

### Maßstäbe

Rechter Knopf der Gruppe (Menü). Der Maßstab gilt für Verlauf und Meter.

| Maßstab | Skala |
|---|---|
| 16 dB, 32 dB, 48 dB | die obersten 5, 10, 15 dB gedehnt auf 65 % der Höhe, darunter gestaucht (gemessen an der Handbuchabbildung des Maßstabs 32 dB; für 16 und 48 dB angenommen) |
| K-12, K-14, K-20 | linear, beschriftet ab der 0 des K-Systems (oben die Aussteuerungsreserve), bis 40 dB darunter; im Ausgangsmeter ist die laute Zone ab +4 rötlich (angenommen, eine Vorlage fehlt) |
| Lautheit | linear von 0 dB bis 6 dB unter das Ende der Lautheitsskala (Ziel −14, Skala +9: bis −38 dB, 12,8 Punkte je dB); beschriftet im Raster der Lautheitsskala; rechts das Lautheitsfeld |

## Meter und Lautheit

- **Ausgangspegel** je Kanal in Segmenten (3 Punkte, 1 Punkt Lücke, auf Gerätepixel gerundet):
  unten hell der K-bewertete Pegel über 400 ms, darüber gedämpft bis zur Spitze, ein helles
  Segment hält die höchste Spitze, eine Marke über beide Kanäle zeigt die momentane Lautheit.
  „TP“ in der Gruppe schaltet die Messung wahrer Spitzen (Zahl grün; orange über dem Deckel,
  rot über 0 dBTP). Bei 1:1 Abhören ist das Meter gelb.
- **Pegelminderung**: rot von oben, mit Haltemarke.
- **Zahlen** über den Metern: höchster Pegel, größte Minderung; Klick setzt zurück.
- **Lautheitsfeld**: drei Balken (breit die gewählte Zeitskala, schmal die beiden anderen),
  Skala +9 oder +18 LU über dem Ziel, absolut (LUFS) oder relativ (LU). Der Zielknopf sitzt auf
  Höhe des Ziels (−9 CD, −14 Streaming, −23 EBU R 128, −24 ATSC A/85, eigener Wert); über dem
  Ziel wird das Meter orange bis rot. Verbindungslinien führen jede Zahl der dB-Skala auf
  dieselbe Zahl der Lautheitsskala. Bei „Integriert“ steht links die Klammer des
  Lautheitsbereichs (LRA): Sie reicht von seiner unteren zu seiner oberen Grenze (10. und 95.
  Perzentil der Kurzzeitwerte, `LimiterAnzeige::lautheitsbereich_von_lufs` und `_bis_lufs`).
  Über dem Meter wählbar die höchste momentane oder die höchste Kurzzeit-Lautheit. Darunter die
  große Zahl, Anhalten, Zeitskala, Zurücksetzen.
- Die Messung beginnt mit jedem Start der Wiedergabe neu (im Menü der Zeitskala abschaltbar:
  „Beim Start der Wiedergabe zurücksetzen“, `LimiterLautheit::auto_reset`). Der Rechenkern
  sieht den Transport nicht; die Anwendung setzt beim Start den Zähler, den sein Audio-Thread
  je Block liest (`limiter::messungen_bei_start_zuruecksetzen`).
- Alles davon steht im Projekt: Ziel, Skala, Zeitskala und Auto-Reset in `LimiterLautheit`;
  Anzeigeart, Maßstab und True-Peak-Messung als Ansicht in `LimiterEinstellung::ansicht`
  (ohne Parameter-ID, wie die Ansicht der Multiband-Dynamik; der Projektvergleich nennt eine
  Änderung „Ansicht geändert“).
- Stil, Überabtastung, Dithering, Deckel, Attack und Release laufen über die Parameter 16 bis
  21 (volle Listen und Bereiche). Die Parameter 1, 2, 4, 5, 8 und 11 gibt es weiter mit
  Stufenzahl und Bereich von vor OSY-60, damit Automation aus alten Projekten dieselben Werte
  trifft; das Fenster benutzt sie nicht.

## Bedienung

| Handlung | Wirkung |
|---|---|
| Im Schacht links senkrecht ziehen | Verstärkung (329 Punkte für 30 dB, rastet auf 0,1 dB); Umschalt: fein (0,01 dB) |
| Alt beim Ziehen der Verstärkung | Der Deckel sinkt um denselben Betrag (gleich laut vergleichen); mit Alt am Deckel steigt umgekehrt die Verstärkung |
| Mausrad über dem Schacht | 0,5 dB je Raste, mit Umschalt 0,1 dB |
| Strg-Klick | Standardwert |
| Doppelklick auf Schacht, Regler oder Deckel | Wert eintippen („10,5“, „0,4 s“, „2x“ für +6 dB; Enter übernimmt, Esc bricht ab) |
| Lasche „ERWEITERT“ oder `»` | Erweitert-Feld fährt heraus; `«` oder die Lasche klappt es zu |
| Stil-Knopf | Liste der acht Stile in der Reihenfolge des Vorbilds; die Namen stehen im Modell (`LimiterStil::NAMEN`) |
| Regler im Erweitert-Feld | senkrecht ziehen (200 Punkte für den ganzen Weg, Umschalt: zehnfach fein) oder am Keil greifen und im Kreis führen; Mausrad; beim Überfahren Name und Wert |
| „TP“ unten rechts | True-Peak-Messung im Ausgangsmeter an oder aus |
| Symbol daneben | Reihe der fünf Anzeigearten; Klick wählt, Klick daneben schließt |
| Maßstab | Menü: 16, 32, 48 dB, K-12, K-14, K-20, Lautheit |
| Klick auf eine Zahl über den Metern | Höchstwert zurücksetzen |
| Zielknopf, Skalenknopf, Zeitskala | jeweiliges Menü; „Eigenes Ziel …“ lässt den Wert gleich eintippen |
| Anhalten, Zurücksetzen | Lautheitsmessung anhalten; integrierte Lautheit, Lautheitsbereich und alle Höchstwerte löschen |
| „True Peak begrenzen“ | True-Peak-Begrenzung an oder aus (an: grüner Strich; der Deckel steht dann in dBTP) |
| „Überabtastung:“ | Menü Aus, 2× … 32× |
| „Dither:“ überfahren | Feld mit Wortbreite (Aus, 24 … 16 Bit) und Rauschformung (Flach, Einfach, Optimiert, Gewichtet); Klick auf den Knopf hält es offen |
| „Deckel: …“ senkrecht ziehen | Deckel (0,1 dB je Punkt, Umschalt: 0,01 dB) |
| „Deckel: …“ überfahren | Ausgangsfeld: Regler für den Deckel, DC-Filter, Sidechain löst aus, 1:1 Abhören, Differenz abhören, Sidechain-Quelle |
| Umgehen-Symbol | Gerät umgehen: Anzeige und Meter dunkeln ab, roter Strich über dem Symbol |
| Kopf: Rückgängig, Wiederholen | die Aktionen des Hauptfensters |
| Kopf: A/B, Kopieren | zwei Einstellungen vergleichen |
| Kopf: Presets | voriges, Menü, nächstes |
| Kopf: Schloss | Ausgang festhalten: Verstärkung, Deckel, DC-Filter, 1:1 Abhören, True Peak, Überabtastung und Dither bleiben beim Presetwechsel |

Alle 16 Parameter gehen durch die Automation-Naht (`eigen::zeigen`, `eigen::bedient`): Read
bewegt die Regler, Touch, Latch und Write zeichnen auf. Jede Bearbeitung ist ein Schritt im
Verlauf (Strg+Z).

## Sidechain als Auslöser

Der Limiter bietet das Sidechain-Feld wie Kanal-EQ, Kompressor und Multiband
(`geraete::sidechain_feld`): in der Geräte-Kette und im Ausgangsfeld des Fensters („SC: …“,
öffnet dasselbe Menü). Der Schalter „Sidechain löst aus“ (Parameter 15) sitzt wie im Vorbild
als zweiter der vier Schalter unter dem Regler des Deckels. Löst die Sidechain gerade aus,
leuchtet ein grüner Punkt am Schalter.

## Kurzfassung in der Geräte-Kette

Im Designsystem von OSYNTH: oben Stil, True Peak, Überabtastung und die Verstärkung; darunter
die letzten vier Sekunden als kleine Wellenform (Eingang, Ausgang, die Pegelminderung hängt von
oben) mit der Deckel-Linie; unten rechts die Pegelminderung im Augenblick. Sie benutzt denselben
Speicher wie das Fenster und ruht ohne Signal.

## Was vom Vorbild abweicht

| Stelle | Vorbild | OSYNTH | Grund |
|---|---|---|---|
| Fußleiste links | MIDI Learn | Latenz | OSYNTH automatisiert über die Spur |
| Fußleiste rechts | Fenstergröße (Compact, Small, Medium, Large) | fehlt | das Fenster ist frei ziehbar; die kompakte Ansicht ohne Verlauf gibt es nicht |
| Menüs | Menüs des Betriebssystems, hell | dunkle Menüs von OSYNTH | Auftrag |
| Beschriftung | englisch | deutsch (STIL, KOPPLUNG, VERSTÄRKUNG, Deckel) | wie die anderen eigenen Geräte |
| Surround (+C, +LFE, Meter je Kanal) | vorhanden | fehlt | OSYNTH rechnet Stereo |
| Verstärkung langsam ziehen = feiner | vorhanden | Umschalt = fein | einheitlich mit den anderen Reglern |
| Anzeigeart „Alles“ | sammelt immer | ruht nach 2 s Stille | sonst zeichnete das Fenster bei stehender Wiedergabe ohne Ende neu |

## Offen

- **Spitze und RMS je Punkt**: Der Verlauf kennt nur Spitzen. Für einen Verlauf mit zweiter
  Hüllkurve bräuchte es einen weiteren Wert je Punkt.

## Tests

- `crates/osynth/tests/eigen_limiter.rs` (echte App im Sandkasten): Einfügen, Größe des
  Vorbilds, Verstärkung (ziehen, Mausrad, Strg-Klick, eintippen, mit Alt gekoppelt), Stil in
  der Reihenfolge des Vorbilds, Erweitert-Feld und seine Regler (auch im Kreis geführt),
  Fußleiste, Dither- und Ausgangsfeld, Umgehen, A/B, Rückgängig nach jedem Schritt, Sichern und
  Wieder-Öffnen; Lautheit (Ziel, eigenes Ziel, Skala, relativ, Zeitskala, Höchstwert, Anhalten,
  Zurücksetzen, Auto-Reset, Klammer des Lautheitsbereichs an seinen Grenzen), Maßstab, alle
  Anzeigearten, True-Peak-Messung (alle drei stehen danach im Projekt), Ansicht aus dem Projekt,
  Start der Wiedergabe setzt die Messung zurück, Sidechain-Quelle; Automation
  Read; Ruhe ohne Neuzeichnen, laufende Anzeige und Auslaufen bei Stille; jede Anzeigeart;
  Kurzfassung; Export hält den Deckel.
- Unit-Tests in `eigen/limiter/`: Speicher, Spalten, Kopf, Zacken, Schilder, „Alles“, Lage der
  laufenden Arten, Maßstäbe gegen die Maße des Vorbilds, Aufteilung, Messwerte, Farben.
- `crates/osynth/tests/designsystem.rs`: `eigen/limiter/` ist ausgenommen, `klein.rs` wird geprüft.
