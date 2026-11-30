# OSYNTH Arbeitsfluss: Zwischenstand

Stand 30.11.2026, abends. Wird nachgetragen, sobald ein Paket auf main ist.

## Kurz

Der Meilenstein „Arbeitsfluss“ läuft in sieben Paketen parallel: Routing, Spuren und Zoom, Clips, Pianoroll, Bibliothek, Einstellungen, Raster. Plan und Regeln stehen in `docs/arbeitsfluss-plan.md`. Dort stehen auch deine Entscheidungen vom 30.11.:
- Einstellungen: Dialog nach Ableton
- Bibliothek: Ordner als Baum
- Anschlag-Spur: Logic mit Balken
- Raster: Variante B mit Magnet-Knopf (N)

Die Entwürfe liegen unter `design/arbeitsfluss/`.

**Auf main:** Pianoroll.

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
| Routing | OSY-1, OSY-12, OSY-50 | in Arbeit |
| Spuren und Zoom | OSY-2, OSY-3, OSY-7, OSY-8, OSY-9 | in Arbeit |
| Clips | OSY-10, OSY-11 | in Arbeit |
| Bibliothek | OSY-5, OSY-19, OSY-20 | in Arbeit |
| Einstellungen und Projekt | OSY-16, OSY-17, OSY-18 | in Arbeit |
| Raster | OSY-4 | du hast B gewählt; Fertigstellung mit Magnet-Knopf läuft |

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

## Belege

- **Pianoroll:** `cargo test -p osynth` auf main nach dem Zusammenführen grün: 74 Unit-Tests und alle Bedientests, davon 8 neue Bedientests für die Pianoroll. Bilder: `docs/bilder/arbeitsfluss/pianoroll/` (DP-2 und HDMI-A-1). Bericht: `docs/arbeitsfluss-bericht-pianoroll.md`.
- **Raster:** Varianten A, B und C als Vergleichsbilder auf beiden Skalierungen in `docs/bilder/arbeitsfluss/raster/` (Branch `feat/osy-4-raster`).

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
9. **Bildlaufleisten** stehen fest neben der Fläche, statt sie zu überlagern. Vorschlag: so lassen, unter Linux ist das üblich, und sie sind immer greifbar.
