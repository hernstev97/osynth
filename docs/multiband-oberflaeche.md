# Multiband: Oberfläche im Aussehen des Vorbilds (OSY-61, Auftrag 0291, Paket UI-MB)

Stand: 02.12.2026. Das Fenster der Multiband-Dynamik sieht aus und bedient sich wie sein Vorbild
Pro-MB (bewusste Ausnahme vom Designsystem, `AGENTS.md`). Alles ist im Code gezeichnet; es gibt
keine Grafik-, Schrift- oder Ressourcendatei des Vorbilds und keinen fremden Namen in der
Oberfläche. Zeichenvorlage: `docs/geraete-recherche/aussehen-multiband.md`.

Die Vergleichsbilder Vorbild neben Nachbau liegen außerhalb des Repos unter
`~/.cache/osynth-vorlagen/vergleich/multiband/`.

## Aufbau im Code

`crates/osynth/src/eigen/multiband/`:

| Datei | Inhalt |
|---|---|
| `mod.rs` | Maße, Farbwelt (`PAL`), Bandfarben, Zustand der Bedienung, Automation-Naht, Handlungen an den Bändern, Rechtsklick-Menü, `fenster()` |
| `logik.rs` | Lage der Bänder ohne egui: verschieben, stauchen, einrasten, Grenze ziehen, Breite, teilen, lösen |
| `anzeige.rs` | Display: Hintergrund, Raster, Skalen, Bandstreifen, Kurven (gemerkt), Punkte, Knöpfe im Streifen, alle Gesten |
| `feld.rs` | schwebendes Band-Bedienfeld mit Expertenteil, Linie des freien Erkennungsbereichs |
| `leisten.rs` | Kopfleiste, Fußleiste, Bereichsknopf, Analyzer- und Ausgangsfeld, Pegelanzeige |
| `analyzer.rs` | Spektren vor, nach und Sidechain auf der grauen Skala |
| `teile.rs` | Bausteine, die es in `eigen/vorbild.rs` noch nicht gibt |
| `klein.rs` | Kurzfassung in der Geräte-Kette (Designsystem von OSYNTH, vom Wächter geprüft) |

Das Fenster zeichnet seine Kopfleiste selbst (wie der Kanal-EQ); `eigen/mod.rs` reicht dafür den
ganzen Fensterinhalt durch. Vorgabe-Größe 900 × 584 (die mittlere Größe des Vorbilds), kleinste
640 × 420, frei ziehbar. Bedienfeld, Leisten und Pegelanzeige haben feste Maße, das Display
wächst mit.

## Bedienung

| Handlung | Wirkung |
|---|---|
| Klick ins leere Display | erstes Band, zwei Oktaven um die Stelle |
| `+` oben an der Maus | Band in der Lücke; über einem Band: teilt es an der Stelle |
| Doppelklick in eine freie Stelle, Ziehen an der gelben Kurve | weiteres Band; an der Kurve folgt es gleich der Maus |
| Klick in ein Band | wählen; Strg-Klick dazu oder heraus, Umschalt-Klick die Reihe, Rahmen auf dem Hintergrund |
| Punkt ziehen | waagerecht das ganze Band, senkrecht der Pegel, alle gewählten gemeinsam; zunächst eine Richtung, Alt gibt beide frei; Umschalt fein |
| Band auf einen Nachbarn oder den Rand zu | rastet ein (7 Punkte Fangweite), staucht den Nachbarn bis 0,8 Oktaven, schiebt ihn dann mit |
| Mausrad über Band oder Punkt, Strg + senkrecht ziehen | Breite um die Mitte |
| gestrichelte Linie ziehen | eine Grenze; eine gemeinsame Grenze nimmt beide Bänder mit |
| Maus an einer gemeinsamen Grenze | oben „Teilen“ (neues Band dazwischen) und „Lösen“ (kleine Lücke) |
| im überfahrenen Band | S und M (Klick schaltet, gedrückt halten nur so lange, Strg-Klick ausschließlich), Flankenknöpfe (ziehen, Mausrad; Stufen von 6 dB/Okt), Bereichslinie (ziehen) |
| Doppelklick auf Punkt, Grenze, Flankenknopf, Bereichslinie, Regler, Werte der Fußleiste | Wert eintippen; am Punkt erst der Pegel, mit Tab die Mittenfrequenz |
| Rechtsklick auf Punkt oder Streifen | Art, Flanken, Solo, Stumm, an/aus, in zwei Bänder teilen, löschen |
| Entf | löscht die gewählten Bänder |
| Frequenzachse unten | senkrecht ziehen zoomt um die gegriffene Frequenz, waagerecht verschiebt, Doppelklick zeigt alles |
| Regler | senkrecht ziehen, am Keil im Kreis führen, Mausrad, Strg-Klick = Standard, Umschalt fein |

Alles geht durch die Automation-Naht (`eigen::zeigen`, `eigen::bedient`) und ist über den
Verlauf rückgängig zu machen (ein Ziehen ist ein Schritt). Modus, Überabtastung und der
Lookahead-Schalter ändern die Latenz und gehen nicht durch die Naht.

## Eigene Namen

„Multiband“ (`osynth_modell::MB_NAME`) in der Kennfarbe des Vorbilds neben dem Zeichen von OSYNTH.
Regler: Schwelle, Bereich, Attack, Release, Pegel, Art (Kompression/Expansion), Ratio, Knie,
Lookahead. Expertenteil: Band/Frei, Eigen/Extern, Abhören, Kopplung mit Mitte/Seite. Modi:
Dynamisch, Linear, Minimal. Presets: Standard „Grundeinstellung“.

## Bausteine

Aus `eigen/vorbild.rs` benutzt: `Palette`, `lasche`, `fussleiste`, `textlink`, `symbolknopf`,
`leuchtschalter`, `aufklappen`/`aufklappfeld`, `meter` (mit Segmenten), `wertfeld`,
`regler_bedienen`, `flaeche_zwischen`, `flaeche_unter`, `linie_farbig`, `gestrichelt`, `schatten`,
`gluehen`, `abdunkeln`, `strich_ueber`, `symbol`, `linienzug`. An `vorbild.rs` ist nichts geändert.

Neu in `eigen/multiband/teile.rs` (ohne Wissen über das Gerät, Farben aus der `Palette`; der
Limiter hat dieselben Formen): `regler_grau` (grauer plastischer Regler, Kappe von oben
beleuchtet, Tropfenkeil; `regler_plastisch` aus `vorbild.rs` hat einen Kreisausschnitt bis zur
Mitte und Licht von links oben), `ring_grau`, `ring_mit_keil` (Balance-Ring), `pegelring` (Bogen
mit Farbverlauf), `zweiteiler` (Schalter mit Leuchtstreifen an der Außenkante), `schieber_flach`
(eckiger Schieber ohne Griff in den Farben der Palette), `halteknopf` (schaltet beim Halten nur
vorübergehend), `streifenknopf`, `schild_zeilen`, `verlauf_stufen`, `huelle`.

## Was fehlt oder abweicht

- **Anzeigebereich, Expertenteil offen, Zoom der Frequenzachse** stehen im Zustand des Fensters
  und gelten für die Sitzung; im Projekt stehen sie nicht (das Modell hat dafür kein Feld).
- **Kennlinie des gewählten Bands:** Das Vorbild zeigt im Fenster keine; hier auch nicht.
- **Panorama an Ein- und Ausgang** (Ringe im Ausgangsfeld): Der Rechenkern hat keines.
- **Alt am Pegel-Regler** (koppelt Pegel und Mitte/Seite-Ring) und **Alt an Ein- und Ausgang**
  (gegenläufig): nicht gebaut.
- **MIDI Learn** und die **Größenstufen** unten rechts: ohne Entsprechung; an der Stelle von MIDI
  Learn steht die Latenz.
- **Flanken** rechnen in Schritten von 6 dB/Okt; die Flankenknöpfe stellen deshalb in diesen Stufen.
- **Band-Preset** (kleines Dreieck): kopiert, fügt ein und setzt zurück; ein Speichern als
  benannte Vorlage und „Standard überschreiben“ gibt es nicht.
- **Sidechain-Spektrum:** Farbe ohne Vorlage gewählt (helles Türkis).
- Die Parameterliste der Engine nennt Modus, Überabtastung und Lookahead-Schalter als
  automatisierbar (`osynth-engine/src/eigen.rs`); die Oberfläche schreibt dafür keine Automation.

## Bilder

`docs/bilder/fabfilter-nachbau/multiband/` (Beispiel `ansicht`, Szenen `mb-*`; 900 × 584 bei
Skalierung 1,7 wie DP-2, ausgewählte auch bei 1,0 wie HDMI-A-1): `mb-leer`, `mb-drei`, `mb-band`,
`mb-experte`, `mb-luecke`, `mb-regelung`, `mb-ueber`, `mb-teilen`, `mb-mehrere`, `mb-analyzer`,
`mb-ausgang`, `mb-kontext`, `mb-umgangen`, `mb-sechs`, `mb-vorbild`, `mb-vorbild-band`; dazu
`mb-band` bei 640 × 420 und 1300 × 800, und mit der ganzen App `mb-app` und `mb-app-kette` auf
beiden Monitoren (2259 × 1271 bei 1,7 und 1920 × 1080 bei 1,0).

```
XDG_CONFIG_HOME=<tmp> XDG_DATA_HOME=<tmp> OSYNTH_DEMO_ORDNER=<tmp> \
  DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x \
  target/debug/examples/ansicht <ordner> 900 584 1.7 mb-vorbild
```

## Tests

`crates/osynth/tests/eigen_multiband.rs` (echtes Programm im Sandkasten): einfügen, anlegen,
verschieben, Grenzen, einrasten, stauchen, teilen, lösen, löschen, Auswahl, Bedienfeld,
Expertenteil, Bereichslinie, Flanken, Solo/Stumm, Mausrad, eintippen, Anzeigebereich, Zoom,
Leisten und Felder, A/B, Automation (Read), Ruhe ohne Neuzeichnen, Kurzfassung, Sichern und
Wieder-Öffnen, Export. Dazu Unit-Tests in `eigen/multiband/` (Bandlogik, Achsen, Kurven und ihr
Speicher, Lage des Bedienfelds).
