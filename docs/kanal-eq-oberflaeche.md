# Kanal-EQ: Oberfläche im Aussehen des Vorbilds (OSY-59, Auftrag 0291, Paket UI-Q)

Stand: 02.12.2026. Branch `feat/osy-59-eq-oberflaeche`.

Das große Fenster des Kanal-EQ sieht jetzt aus wie sein Vorbild Pro-Q 4 und lässt sich so bedienen. Die Vorlage ist [geraete-recherche/aussehen-eq.md](geraete-recherche/aussehen-eq.md). Alles ist im Code gezeichnet. Im Fenster steht kein fremder Name.

Kurzfassung in der Geräte-Kette und Vorschau im Mixer sehen aus wie vorher (`eigen/eq/klein.rs`, im Designsystem).

![Vier Bänder](bilder/fabfilter-nachbau/eq/eq-vier-1149x690@1.png)

## Aufbau im Code

| Datei | Inhalt |
|---|---|
| `crates/osynth/src/eigen/vorbild.rs` | Bausteine im Aussehen der Vorbilder, für alle drei Geräte |
| `eigen/eq/mod.rs` | Maße, Achsen, Zustand, Zugriff auf das Modell, Auswahl, Zwischenablage, Q-Zählung |
| `eigen/eq/anzeige.rs` | Display: Hintergrund, Raster, Skalen, Kurven, Punkte, Parameteranzeige, Gesten |
| `eigen/eq/feld.rs` | schwebendes Band-Bedienfeld |
| `eigen/eq/leisten.rs` | Kopfzone, Fußleiste, Analyzer-Feld, Ausgangsfeld, Pegelanzeige |
| `eigen/eq/analyzer.rs` | Spektren, Spitzen greifen, Kollisionen |
| `eigen/eq/instanzen.rs` | Liste aller Kanal-EQs des Projekts |
| `eigen/eq/klavier.rs` | Klaviatur, Notennamen |
| `eigen/eq/klein.rs` | Kurzfassung und Mixer-Vorschau |

`eigen/mod.rs` hält die Fenster. Neu dort: Der Kanal-EQ zeichnet seine Kopfzone selbst, `eigen::instanzen` sammelt alle Kanal-EQs des Projekts, und ein Fenster kann über `eigen::Auftrag` etwas anstoßen, das über sein Gerät hinausgeht (auf eine andere Instanz wechseln, eine andere Instanz umgehen, Rückgängig im Hauptfenster).

## Bedienung

| Geste | Wirkung |
|---|---|
| Klick ins Leere, nichts gewählt | legt das Band an, das die dünne Vorschau zeigt |
| Klick ins Leere, etwas gewählt | wählt ab (die Vorschau ist dann gestrichelt) |
| Doppelklick oder Strg-Klick ins Leere | legt immer an |
| Alt dazu | legt gleich ein dynamisches Band an |
| Ziehen an der gelben Kurve | legt ein Band an und zieht es |
| Rahmen auf dem Hintergrund | wählt alle Bänder darin |
| Punkt ziehen | Frequenz und Gain aller gewählten Bänder, Gain im Verhältnis; Umschalt fein, Alt sperrt eine Achse, Strg zieht Q |
| Mausrad über dem Punkt | Q; bei Hoch- und Tiefpass die Flanke bis zur Steilwand; Strg: Gain; Alt: Dynamik |
| Strg-Klick, Umschalt-Klick auf Punkt | dazu oder heraus; Reihe bis dorthin |
| Alt-Klick, Strg+Alt-Klick, Alt+Umschalt-Klick | Band aus und ein; nächste Art; nächste Flanke |
| Doppelklick auf Punkt | Werte tippen, Tab geht weiter. Versteht „2k“, „A4“, „C#2+13“, bei dB „2x“ |
| Rechtsklick auf Punkt | Art, Flanke, Kanal, dynamisch, teilen, kopieren, einfügen, löschen |
| Rechtsklick ins Leere | einfügen, alle kopieren (auch in eine andere Instanz) |
| Regler im Bedienfeld | senkrecht ziehen, Mausrad, Strg-Klick = Standardwert, Doppelklick = tippen |
| Ring um GAIN ziehen | Dynamik-Bereich; die Dreiecke im Display tun dasselbe |
| Maus ruht 1,5 s über dem Spektrum | Spektrum friert ein, Spitzen bekommen Schilder; Ziehen an einer Spitze legt dort eine Glocke an |
| Maustaste im eingefrorenen Spektrum 0,7 s halten | bleibt eingefroren, bis man auf den Hintergrund klickt |
| „Analyzer“ oder Ausgangswerte in der Fußleiste überfahren | Feld klappt auf, ein Klick hält es offen |
| Lasche mit dem Spurnamen | Liste aller Kanal-EQs; Klick auf eine Kachel wechselt das Fenster dorthin |
| Klaviatur-Knopf unten links | Klaviatur statt Frequenzzahlen; Klick auf den Punkt eines Bands rastet auf den Ton, Ziehen geht in Halbtönen |

Der Punkt eines Shelfs liegt wie im Vorbild auf der Kurve, also auf halbem Gain. Vorher lag er auf vollem Gain. Wer ihn zieht, stellt deshalb den doppelten Weg als Gain ein.

## Gemeinsame Bausteine (`eigen/vorbild.rs`)

Limiter und Multiband-Dynamik bauen mit denselben Teilen. Jedes Gerät legt seine Farben als `Palette` neben `Palette::EQ` an und gibt sie an jeden Aufruf mit.

| Baustein | Aufruf |
|---|---|
| Farben | `hex(0xRRGGBB)`, `deck(farbe, 0…1)`, `misch(a, b, t)`, `heller(farbe, n)` |
| Hintergrund mit Verlauf | `grund(p, &pal, rect, y_hell)` |
| Fläche zwischen zwei Kurven | `flaeche_zwischen(p, &oben, &unten, |i| farbe, |i| farbe)` |
| Fläche unter einer Kurve mit Verlauf | `flaeche_unter(p, &kurve, y_unten, oben, unten)` |
| Linie mit Farbe je Stützstelle, gestrichelte Linie | `linie_farbig`, `gestrichelt` |
| Glühen, Schatten, Abdunkeln | `gluehen(p, mitte, radius, weite, farbe)`, `schatten`, `abdunkeln` |
| Flacher Regler mit Wertbogen | `regler_flach(ui, &pal, id, &ReglerBild::neu(mitte, d, farbe), name, wert, wert01, standard01)` |
| Plastischer Regler mit Keil und Ring | `regler_plastisch(ui, &pal, id, &bild, ring_d, name, wert, wert01, standard01)`; lässt sich auch am Keil im Kreis führen |
| Nur bedienen, selbst zeichnen | `regler_bedienen(ui, id, flaeche, name, wert, wert01, standard01)` |
| Ring mit zwei Lagen | `bereichsring(p, &pal, mitte, aussen_d, breite, Some((von, bis)), Some(jetzt))` |
| Helles Wertfeld beim Überfahren | `wertfeld(ui, &pal, anker, &[name, wert])` |
| Knöpfe | `symbolknopf`, `textknopf` (mit `Vorsatz`), `textlink` |
| Schalter | `leuchtschalter` (Leuchtstreifen links), `schaltfeld` (eines von mehreren nebeneinander) |
| Schieber | `schieber` (waagerecht, die gefüllte Länge ist der Wert), `schieber_senkrecht` (mit Verlauf und Pegel) |
| Fußleiste, Lasche, Zustandsstrich | `fussleiste`, `lasche(p, &pal, rect, LaschenArt::Haengend oder Stehend, auslauf)`, `strich_ueber` |
| Schwebendes Feld mit Buckel | `buckelfeld(p, &pal, &Buckelfeld { rect, buckel_x, halb, oben, unten, radius }, kante)` |
| Aufklappfeld über der Fußleiste | `aufklappen(ui, id, &knopf, feld)` liefert „offen“, `aufklappfeld(ui, &pal, id, rect, radius)` zeichnet es |
| Pegelanzeige | `meter(p, &pal, rect, anteil, spitze, None)`; mit `Some((3.0, 1.0))` in Segmenten |
| Schild mit Spitze | `schild(p, &pal, spitze, text, betont)` |
| Symbole | `symbol(p, Symbol::…, mitte, groesse, farbe)`, eigene Zeichen mit `linienzug` |

Das Musterblatt zeigt alle auf einem Bild:

![Bausteine](bilder/fabfilter-nachbau/eq/eq-bausteine-1149x690@1.png)

Drei Dinge, die beim Bauen Zeit gekostet haben:

- Eine Fläche, die Klicks abfangen soll (Feld, Leiste, Aufklappfeld), braucht `Sense::click_and_drag()`. Mit `Sense::click()` reicht egui das Ziehen an eine ziehbare Fläche darunter durch.
- Ein Aufklappfeld öffnet sich, sobald die Maus über seinem Knopf steht. Das passiert auch, wenn sie nach einer Menüwahl zufällig dort liegt. Tests fahren die Maus danach weg und warten 30 Bilder.
- Die Hilfeblase eines Symbolknopfs trägt denselben Text wie seine Beschriftung. In Tests die Maus nicht auf dem Knopf stehen lassen, bevor man ihn per Namen sucht.

`tests/designsystem.rs` nimmt `eigen/vorbild.rs` und den Ordner `eigen/eq/` aus (außer `klein.rs`). Für Limiter und Multiband kommt dort je eine Zeile dazu.

## Was von Q1 eingehängt ist

- Form über `band_ext(p, FORM)`: elf Arten. Das Menü zeigt Kipp-Shelf und Flache Kippe statt der alten Kippe; ein altes Band mit Kippe zeigt weiter seinen Namen.
- Flanke je Art aus `EqTyp::flanken()`. Hoch- und Tiefpass haben als letzte Stufe die Steilwand, auch per Mausrad.
- Q-Zählung als Programmeinstellung (Einstellungen › Allgemein › Kanal-EQ), Vorgabe wie das Vorbild. Sie gilt für Parameteranzeige, Wertfeld und Eingabe. Im Projekt steht immer die eigene Zählung.
- Fußleiste: Phasenmodus, bei linearer Phase die Auflösung, dahinter die Latenz in Millisekunden. Charakter mit orangem Strich.
- Ausgangsfeld: Balance als Ring um den Ausgangsregler mit Knopf für die Art, Phase drehen, Auto Gain (das Wertfeld zeigt den Ausgleich), Gain-Skalierung.

## Vorbereitete Stellen für Q2

Lage in Punkten ab der linken oberen Ecke des Bedienfelds, Konstanten in `eigen/eq/feld.rs`.

| Funktion | Stelle |
|---|---|
| Spektrale Dynamik | Symbol im Buckel bei x 220 (`BUCKEL_X[2]`), `Symbol::Balken` ist schon gezeichnet |
| Dynamik umgehen | Symbol im Buckel bei x 192 (`BUCKEL_X[1]`) |
| Auslösebereich „Band/Frei“ | Knopf im Dynamikteil bei (309 … 366, 10 … 27), darüber die Linie mit zwei Griffen |
| Abhören des Auslösesignals | Kopfhörer im Dynamikteil bei (342, −12) |
| Pegel des Auslösesignals | `schieber_senkrecht` nimmt ihn schon entgegen (heute `None`) |
| Dichte und Neigung der spektralen Dynamik | Dynamikteil, unter dem Knopf „Band/Frei“ |
| EQ-Match | Instanzliste: Menü an der Kachel (`eigen/eq/instanzen.rs`) |
| Kopplung von Gain und Q | Schalter bei (275, 16), `KOPPLUNG` |

## Was fehlt

| Was | Grund |
|---|---|
| Band abhören (Solo) | der Rechenkern hat keinen Abhörweg für ein einzelnes Band |
| Zeichnen (EQ Sketch) | nicht Teil dieses Pakets |
| Zoom an der Frequenzachse | nicht Teil dieses Pakets |
| MIDI Learn | OSYNTH automatisiert über die Spur |
| Fenstergrößen als Menü | das Fenster ist frei ziehbar; feste Stufen fehlen |
| Vollbild | der Knopf schickt den Befehl an das echte Fenster; ohne Bildschirm ist das nicht geprüft |
| Formleiste mit zehn Symbolen unter der Parameteranzeige | dort öffnet der Formknopf das Menü |
| Rückgängig und Wiederholen grau, wenn nichts da ist | das Fenster kennt den Verlauf des Hauptfensters nicht |
| Externes Spektrum im Projekt gespeichert | die Wahl der anderen Instanz gilt für die Sitzung |
| Presets in einem eigenen Browser | es öffnet sich das Preset-Menü von OSYNTH |

## Bilder

Alle Bilder liegen unter `docs/bilder/fabfilter-nachbau/eq/`. Neu erzeugen, ohne Fenster:

```sh
nice -n 19 env CARGO_BUILD_JOBS=3 OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party \
  XDG_CONFIG_HOME=$(mktemp -d) XDG_DATA_HOME=$(mktemp -d) OSYNTH_DEMO_ORDNER=$(mktemp -d) \
  cargo run -p osynth --example ansicht -- <ordner> 1149 690 1 eq-band
```

Szenen mit dem Fenster allein (Breite × Höhe ist die Fenstergröße): `eq-leer`, `eq-vier`, `eq-band`, `eq-dynamik`, `eq-mehrere`, `eq-punkt`, `eq-analyzer`, `eq-ausgang`, `eq-greifen`, `eq-kollision`, `eq-instanzen`, `eq-klaviatur`, `eq-kanal`, `eq-kontext`, `eq-umgangen`, `eq-vorbild`, `eq-vorbild-band`, `eq-bausteine`. Mit der ganzen App: `eq-app`, `eq-app-kette`, `eq-app-mixer` (2259 × 1271 bei 1,7 und 1920 × 1080 bei 1,0).

Die Vergleichsbilder Vorbild neben Nachbau liegen außerhalb des Repos unter `~/.cache/osynth-vorlagen/vergleich/eq/`.

Die Abbildungen im Handbuch des Vorbilds haben verschiedene Maßstäbe. Gemessen an der Breite bekannter Texte: `b-012` und `b-043` zeigen 2 Pixel je Punkt, `b-009` 1,45, `b-050` 1,49, `b-028` 1,87, `b-053` 2,6. Die Beschreibung in `aussehen-eq.md` rechnet überall mit 2. Deshalb weichen dort drei Maße ab: Die Parameteranzeige ist etwa 119 × 46 Punkte groß (nicht 87 × 34), die Klaviatur etwa 24 Punkte hoch (nicht 18), das Schild einer Spitze etwa 17 Punkte hoch.

## Tests

- `crates/osynth/tests/eigen_eq_vorbild.rs`: elf Tests durch das echte Programm im Sandkasten.
- `crates/osynth/tests/eigen_eq.rs`: die fünf bisherigen, zwei davon angepasst (Begründung steht im Test).
- Unit-Tests in `eigen/vorbild.rs`, `eigen/eq/mod.rs`, `analyzer.rs`, `klavier.rs`, `instanzen.rs`, `bedien.rs`, `einstellungen.rs`.
- `tests/designsystem.rs` prüft zusätzlich, dass die Ausnahmen eng bleiben.
