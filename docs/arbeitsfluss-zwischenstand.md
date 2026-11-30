# OSYNTH Arbeitsfluss: Zwischenstand

Stand 30.11.2026, abends. Wird nachgetragen, sobald ein Paket auf main ist.

## Kurz

Der Meilenstein „Arbeitsfluss“ läuft in sieben Paketen parallel: Routing, Spuren und Zoom, Clips, Pianoroll, Bibliothek, Einstellungen, Raster. Plan und Regeln stehen in `docs/arbeitsfluss-plan.md`. Dort stehen auch deine Entscheidungen vom 30.11.:
- Einstellungen: Dialog nach Ableton
- Bibliothek: Ordner als Baum
- Anschlag-Spur: Logic mit Balken
- Raster: Variante B mit Magnet-Knopf (N)

Die Entwürfe liegen unter `design/arbeitsfluss/`.

**Auf main:** Pianoroll, Spuren und Zoom, Raster.

## Starten

```sh
cd ~/projects/daw
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth
```

## Stand je Paket

| Paket | Issues | Stand |
|---|---|---|
| Pianoroll | OSY-13, OSY-14, OSY-15, Pianoroll-Teil von OSY-3 und OSY-7 | **auf main**, zum Testen |
| Spuren und Zoom | OSY-2, OSY-3, OSY-7, OSY-8, OSY-9 | **auf main**, zum Testen |
| Raster | OSY-4 | **auf main** (Variante B, Magnet mit N), zum Testen |
| Routing | OSY-1, OSY-12, OSY-50 | in Arbeit |
| Clips | OSY-10, OSY-11 | in Arbeit |
| Bibliothek | OSY-5, OSY-19, OSY-20 | in Arbeit |
| Einstellungen und Projekt | OSY-16, OSY-17, OSY-18 | in Arbeit |

## Testliste für Steven

**Leise anfangen:** Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist an.

### Pianoroll (OSY-13, OSY-14, OSY-15)

1. MIDI-Spur anlegen, mit dem Stift einen Clip über zwei Takte zeichnen, doppelklicken. Unten erscheint die Anschlag-Spur.
2. Ein paar Noten zeichnen, dann den Zeiger wählen und an der **linken Kante** einer Note ziehen. Der Anfang rastet ein, das Ende bleibt stehen. Mit Strg geht es ohne Raster, Strg+Z nimmt es zurück.
3. Zwei Noten wählen (Umschalt) und Strg+X drücken: Beide sind weg. Mit Strg+V kommen sie am Playhead wieder.
4. **Strg+↓ / Strg+↑** ändern die Zeilenhöhe. Eine Note wählen und **Z** drücken: Sie füllt das Bild. Dann Esc und noch einmal Z: Der ganze Clip ist zu sehen.
5. Die Bildlaufleisten unten und rechts ziehen. Ein Klick neben den Griff blättert eine Seite weiter.
6. Noten absichtlich ungenau zeichnen (Raster „Aus“). Den Pfeil neben „Quantisieren“ öffnen und einstellen: 1/8, Stärke 50 %, Swing etwa 60 %, „Notenenden“, dann „Anwenden“. Danach Strg+Z und Q drücken: Es kommt dasselbe Ergebnis heraus.
7. Anschlag-Spur:
   - Mit dem Zeiger an einem Balken ziehen.
   - Alle Noten wählen (Strg+A) und noch einmal ziehen: Alle ändern sich gleich.
   - Den Stift wählen und eine Linie quer über die Balken ziehen.
   - Den Trenner nach oben ziehen. Ein Klick auf „Anschlag“ blendet die Spur aus.
8. Mit Serum auf der Spur leise abspielen: Lauter gezogene Noten klingen lauter.

### Spuren, Zoom und Plugins ziehen (OSY-2, OSY-3, OSY-7, OSY-8, OSY-9)

1. **Plugin ablegen:**
   - In der Leiste links „Plugins“ öffnen und Serum 2 unter die letzte Spur ziehen. Beim Ziehen steht dort „Neue MIDI-Spur mit Serum 2“, nach dem Loslassen ist die Spur mit Serum da.
   - Einen Effekt (Dragonfly) auf einen Spurkopf ziehen: Er landet in der Kette dieser Spur.
   - Serum über eine Audiospur ziehen: Der Rahmen ist grau.
2. **Mixer:**
   - Mit X den Mixer öffnen und einen Effekt in die Fläche rechts neben die Kanäle ziehen: Eine neue Audiospur erscheint.
   - Einen Effekt auf einen leeren Insert ziehen: Er landet dort. Das ging vorher nicht.
3. **Umsortieren:**
   - Eine Spur am Namen im Spurkopf nach unten ziehen. Die bernsteinfarbene Linie zeigt das Ziel. Danach Strg+Z.
   - Gegenprobe: Fader und Pan im Spurkopf ziehen sich normal, der untere Rand ändert die Höhe.
4. **Duplizieren:**
   - In Serum ein Preset wählen, die Spur auswählen und Strg+D drücken. Die Kopie „… (Kopie)“ hat dasselbe Preset.
   - Rechtsklick auf den Spurkopf, dann „Spur mit Clips duplizieren“.
5. **Ausschneiden:** Einen Clip anklicken und Strg+X drücken, dann Strg+V (fügt am Playhead ein) und Strg+Z. Bitte auch Strg+C/Strg+V prüfen, das ging in der echten App bisher nicht.
6. **Zoom:**
   - Strg+↓ zoomt senkrecht hinein, Strg+↑ heraus (wie Logic).
   - Einen Clip wählen und Z drücken: Er füllt das Bild. Noch einmal Z: zurück.
   - Ohne Auswahl (Esc) zeigt Z das ganze Projekt.
7. **Bildlauf und Mitlaufen:**
   - Hineinzoomen, dann die Leisten unten und rechts ziehen.
   - Abspielen: Die Ansicht folgt dem Playhead. „Mitlaufen“ ausschalten: Die Ansicht bleibt stehen. Das gilt auch in der Pianoroll.
   - Bitte auf beiden Monitoren schauen, ob die Leisten scharf sind.

### Raster und Einrasten (OSY-4)

1. Das Raster in Arrangement und Pianoroll auf beiden Monitoren ansehen. Erwartet: Takt-, Schlag- und feine Linien sind klar zu unterscheiden. In der Pianoroll sind die Zeilen der schwarzen Tasten dunkler, und jeder zweite Takt ist leicht abgesetzt.
2. Auf den Magnet neben „1/16“ klicken: Er wird gedimmt, und Clips lassen sich frei verschieben. N schaltet ihn wieder an.
3. In die Pianoroll klicken und N drücken: Nur das Einrasten der Pianoroll schaltet um.

## Belege

- **Pianoroll:** `cargo test -p osynth` auf main nach dem Zusammenführen grün: 74 Unit-Tests und alle Bedientests, davon 8 neue Bedientests für die Pianoroll. Bilder: `docs/bilder/arbeitsfluss/pianoroll/` (DP-2 und HDMI-A-1). Bericht: `docs/arbeitsfluss-bericht-pianoroll.md`.
- **Spuren und Zoom:** neue Bedientests in `tests/` (Ablegen, Umsortieren, Duplizieren mit echtem Dragonfly, Zoom und Bildlauf, Strg+X). Bilder: `docs/bilder/arbeitsfluss/spuren/`. Bericht: `docs/arbeitsfluss-bericht-spuren.md`.
- **Raster:** `tests/einrasten.rs` (vier Bedientests). Bilder: Varianten A/B/C und das fertige B (`raster-final-*`, `magnet-final-*`) in `docs/bilder/arbeitsfluss/raster/`. Bericht: `docs/arbeitsfluss-bericht-raster.md`.
- **Nach dem Zusammenführen von Pianoroll, Spuren und Raster:** `cargo test -p osynth` grün, 124 Tests in 13 Testprogrammen. Beim Zusammenführen vereint:
  - eine Kürzel-Weiche für Arrangement und Pianoroll
  - eine Bildlaufleiste
  - ein Schalter „Mitlaufen“
  - Strg+↓ zoomt in beiden Ansichten hinein (Logic)

## Offene Fragen an Steven

Gebaut habe ich jeweils den Vorschlag. Sag Bescheid, wo du es anders willst.

**Bibliothek**
1. Gibt es schon eine Sample-Sammlung, die die Bibliothek zeigen soll? Ich habe nicht danach gesucht und nichts einsortiert.

**Pianoroll**

2. **Quantisieren-Feld:** Die Werte wirken erst mit „Anwenden“, mit Q oder mit dem Knopf. Logic wendet eine Änderung im Inspektor sofort an. Vorschlag: so lassen, dann probierst du Werte in Ruhe aus.
3. **Knopf und Pfeil getrennt:** Links quantisiert der Knopf, der Pfeil öffnet das Feld. Vorschlag: so lassen, sonst kostet jedes Quantisieren einen Klick mehr.
4. **Swing** zählt wie in Logic von 50 bis 75 % (50 = gerade), bei Triolen gibt es keinen Swing. Die Alternative wäre Abletons 0–100 %.
5. **Knopf „Anschlag“:** Ein Klick blendet die Spur ein und aus. Senkrechtes Ziehen am Knopf ändert weiter den Anschlag der Auswahl, der Wert steht klein daneben. Vorschlag: so lassen.
6. **Linie in der Anschlag-Spur:** Sie wirkt auf alle Noten unter der Linie, auch wenn andere gewählt sind (Ableton). FL ändert nur die Auswahl. Vorschlag: Ableton.
7. **Linie mit dem Zeiger:** Linien gibt es heute nur mit dem Stift. Vorschlag: zusätzlich Strg+Ziehen mit dem Zeiger, wie in Ableton.
8. **Zweites Z:** Heute zoomt Z nur hinein. Vorschlag: Ein zweites Z holt den vorigen Ausschnitt zurück, wie in Logic.
9. **Bildlaufleisten** stehen fest neben der Fläche, statt sie zu überlagern, und sind immer sichtbar (macOS blendet sie aus). Vorschlag: so lassen, unter Linux ist das üblich, und sie sind immer greifbar.

**Spuren und Zoom**

10. **Knopf „Mitlaufen“:** Er ist heute ein Textknopf hinter dem Raster und standardmäßig an. Logic hat ein kleines Symbol (Catch). Vorschlag: so lassen, ohne Kürzel.
11. **Name einer Spur, die beim Ablegen eines Plugins entsteht:** „MIDI 2“ bzw. „Audio 3“ wie beim „+“. Ableton nennt sie nach dem Gerät („Serum 2“). Vorschlag: so lassen, das Instrument steht ohnehin im Spurkopf.
12. **Duplizierte Spur:** Sie heißt „Bass (Kopie)“, Logic übernimmt den Namen unverändert. R wird nicht übernommen, damit nichts doppelt aufgenommen wird.
13. **Ablegen im Mixer:** Der Master sitzt direkt an den Kanälen. Darum gilt die Fläche rechts vom Master als leerer Bereich, sie wird beim Ziehen abgedeckt. Die neue Spur kommt hinter die letzte Spur, vor die Busse (Logic).
14. **Z** zoomt waagrecht und senkrecht (Logic). Alternative: nur waagrecht.
15. **Zwischenablage:** Kopieren legt einen kurzen Text („OSYNTH: 2 Clips“) in die System-Zwischenablage und ersetzt, was dort vorher lag. Ohne Text dort liefert Wayland/egui kein Strg+V. Logic nutzt ein eigenes Format, das ginge nur mit einer zusätzlichen Bibliothek. Ist das so in Ordnung?
16. **Mitlaufen und Raster** werden noch nicht gespeichert: Nach einem Neustart gelten „Mitlaufen an“ und 1/16 mit Einrasten. Logic speichert das Raster im Projekt. Vorschlag: Rasterwert und Einrasten im Projekt speichern.

**Raster**

17. Das Lineal der Pianoroll zeigt noch die alten Teilstriche. Vorschlag: an die drei Stufen des Rasters angleichen.
