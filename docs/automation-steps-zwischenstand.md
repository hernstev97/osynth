# OSYNTH Automation und Step-Sequencer: Zwischenstand

Stand 1.12.2026, 1:30. Für Steven.

## Kurz

Beide Meilensteine sind gestartet. Fünf Pakete bauen parallel auf eigenen Branches. **Auf main sind bisher zwei:** CC, Pitchbend und Sustain (OSY-24, zum Testen) und der Drummer-Kern (Stile, Erzeuger und Werks-Klänge ohne Oberfläche, in der App noch nicht zu sehen oder zu hören).

| Paket | Issues | Branch | Stand |
|---|---|---|---|
| Automation | OSY-21 | `feat/osy-21-automation` | in Arbeit |
| Tempo und Varispeed | OSY-23, danach OSY-22 | `feat/osy-23-tempo` | in Arbeit |
| CC, Pitchbend, Sustain | OSY-24 | `feat/osy-24-midi-cc` | **auf main** (`bdeca12`), zum Testen |
| Step-Sequencer | OSY-26 | `feat/osy-26-steps` | in Arbeit |
| Drummer, Kern (Stile, Erzeuger, Werks-Klänge) | OSY-27, Teil 1 | `feat/osy-27-drummer-kern` | **auf main** (`80ae126`), noch ohne Oberfläche |
| Drummer, Oberfläche | OSY-27, Teil 2 | `feat/osy-27-drummer` | startet, wenn Step-Sequencer und Drummer-Kern auf main sind |

OSY-25 (Hüllkurve steuert Regler) baue ich nicht, dazu hast du noch nichts gesagt.

Plan und Regeln stehen in `docs/automation-steps-plan.md`.

## Deine Entscheidungen vom 30.11., 22:50

Du hast bei allen vier Fragen den Vorschlag gewählt. Die Entwürfe liegen unter `design/automation-steps/`.

- **Step-Sequencer:** Muster-Clips auf der Spur wie Logics Pattern-Regionen, bearbeitet unten im Step-Sequencer im FL-Stil. Die Leiste „Steps“ links listet die Muster. Bild: `design/automation-steps/frage-steps.png`, obere Hälfte.
- **Automation:** Unterspuren unter der Spur, Taste A blendet sie ein und aus, Modus im Spurkopf. Bild: `design/automation-steps/frage-automation.png`, obere Hälfte.
- **Drummer:** Drummer und Steps in einer Ansicht, „Von Hand weiter“ übergibt das Muster an dich. Bild: `design/automation-steps/frage-drummer.png`, obere Hälfte.
- **Klang einer Zeile:** eingebautes Drum-Kit (eine Zeile = ein Sample aus der Bibliothek), auf Spuren mit Serum oder Kontakt Zeilen als Noten. OSYNTH bringt drei selbst erzeugte Elektro-Kits mit.

## Für Steven morgen früh

Du hast gesagt: Rückfragen in der Nacht mit dem empfohlenen Weg lösen und dir morgens die Alternative zeigen. Hier sammle ich jede solche Stelle mit der Alternative als Bild oder kurzer Beschreibung. Gebaut ist immer der empfohlene Weg.

### CC, Pitchbend, Sustain (OSY-24)

Bilder der gebauten Fassung: `docs/bilder/automation-steps/midi-regler/` (`regler-menue`, `regler-pitchbend`, `regler-modulation`, `regler-sustain`, je DP-2 und HDMI-A-1). Bilder der Alternativen gibt es nicht, jede bräuchte eigenen Code.

1. **Wo du den Regler wählst.** Gebaut: ein Pfeil am Knopf „Anschlag“ in der Editor-Leiste, der Knopf heißt dann wie der Bereich („Pitchbend“). Alternative (Logic): ein Auswahlfeld links neben dem Bereich, wo bei uns die Skala steht. Die Spalte ist nur 64 Punkte breit, „Modulation ⌄“ passt dort knapp über die Zahlen.
2. **Linien oder Stufen.** Gebaut: Zwischen zwei Punkten läuft der Regler als Linie (wie Logics Region-Automation). Aufgenommene Bewegungen klingen dadurch etwas glatter als gespielt. Alternative: reines MIDI, der Wert bleibt bis zum nächsten Punkt stehen, und eine Linie besteht aus vielen Einzelpunkten.
3. **Zurücksetzen am Clip-Ende.** Gebaut: Pitchbend, Modulation, Pedale, Expression und Aftertouch gehen am Clip-Ende und beim Stop auf ihren Ruhewert. Ein Ausklang über das Clip-Ende hinaus springt dort in der Tonhöhe zurück. Alternative (Logic): Am Ende einer Region wird nichts zurückgesetzt; dann klingt nach einem Clip, der gebogen endet, auch der nächste verstimmt.
4. **Cycle-Aufnahme.** Gebaut: Ein späterer Durchgang ersetzt denselben Regler nur dort, wo du ihn bewegt hast. Alternative: alle Durchgänge roh mischen wie bei den Noten; zwei Radbewegungen an derselben Stelle ergeben dann ein Zickzack.
5. **Klick setzt einen Punkt.** Gebaut: Ein Klick mit dem Zeiger in den Regler-Bereich setzt einen Punkt, wie bei der Automation. In der Anschlag-Spur wählt derselbe Klick nur ab. Alternative: Punkte nur mit Stift oder Doppelklick.

## Starten

```sh
cd ~/projects/daw
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth
```

Immer beide bauen. Auf main ist bis jetzt der Stand von „Arbeitsfluss“.

## Testliste für Steven

**Leise anfangen:** Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist an.

### CC, Pitchbend, Sustain (OSY-24)

1. MIDI-Spur mit Serum 2 anlegen, mit dem Stift einen Clip über zwei Takte zeichnen, doppelklicken. Zwei, drei lange Noten setzen.
2. **Bereich umschalten:** Rechts in der Editor-Leiste auf den Pfeil neben „Anschlag“ klicken und „Pitchbend“ wählen. Unter den Noten steht die Pitchbend-Fläche mit Mittellinie, der Knopf heißt jetzt „Pitchbend“.
3. **Punkte:**
   - Mit dem Zeiger in die Fläche klicken: erst in der Mitte, kurz danach oben, einen Takt später wieder in der Mitte.
   - Leise abspielen: Der Ton biegt hoch und zurück.
   - Einen Punkt ziehen, einen doppelklicken (er ist weg), Strg+Z.
4. **Start mitten im Verlauf:** Den letzten Punkt löschen, sodass der Bend bis zum Clip-Ende oben bleibt. Ins Lineal hinter den hohen Punkt klicken, kurz vor eine spätere Note, und abspielen: Die Note klingt gleich hoch. Nach Stop klingt eine live gespielte Note wieder normal.
5. **Sustain:**
   - Pfeil, „Sustain (CC 64)“. Mit dem Stift oben entlang über eine kurze Note hinaus ziehen, am Ende senkrecht nach unten.
   - Abspielen: Die Note klingt bis zum Ende des Blocks.
   - Den Cycle (C) über den Clip legen: Am Sprung bleibt nichts hängen.
6. **Modulation:** Pfeil, „Modulation (CC 1)“, mit dem Stift eine Welle zeichnen. Im Serum-Fenster bewegt sich das Mod-Rad mit, wenn das Preset es benutzt.
7. **Kopieren:** Zwei Punkte und eine Note mit Umschalt wählen, Strg+C, ins Lineal weiter hinten klicken, Strg+V. Note und Punkte stehen dort im selben Abstand.
8. **Aufnahme mit Keyboard (bitte besonders ansehen, das konnte ich nicht durch die App prüfen):**
   - R auf der Spur an, Aufnahme starten, spielen, Pedal treten, Pitchbend- und Mod-Rad bewegen, Stop.
   - Den neuen Clip öffnen: Im Aufklappfeld stehen unter „Im Clip“ Pitchbend, Modulation und Sustain mit den gespielten Verläufen.
   - Abspielen klingt wie gespielt.
9. **Cycle-Aufnahme:** Cycle über zwei Takte, aufnehmen. Im ersten Durchgang Noten mit Pedal spielen, im zweiten nur das Mod-Rad bewegen. Es entsteht ein Clip mit Noten, Pedal und Rad.
10. **Clip teilen:** Im Arrangement den Clip mitten in einer Pitchbend-Linie mit Strg+T teilen. Abspielen klingt wie vorher. Beide Teile kleben: wieder ein Clip mit der Linie.
11. **Sichern und neu starten:** Strg+S, OSYNTH schließen, starten. Die Regler sind da, im Versionsmenü steht zum Beispiel „Pitchbend neu in ‚MIDI 1‘ (MIDI 1): 3 Punkte“.
12. **Export:** Strg+B, die WAV anhören. Sie klingt wie die Wiedergabe.

## Belege

- **Alles zusammen auf main nach OSY-24** (`86cf069`): `cargo test --no-fail-fast -p osynth -p osynth-engine -p osynth-modell -p projektstand -p osynth-ipc -p osynth-plugin-host -p osynth-plugin-worker -p osynth-testplugin -p osynth-drummer` grün, 511 Tests in 70 Testprogrammen, 2 übersprungen (Tests von Hand). `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` leer.
- **CC, Pitchbend, Sustain (OSY-24):**
  - Sustain schaltet im Test-Plugin genau auf dem berechneten Sample; Blockgrößen 100, 256, 1000 und 4096 geben bitgleiche Ausgabe.
  - Echtes Serum 2 (VST3), offline: Pitchbend ganz oben verschiebt 220,04 Hz auf 246,99 Hz, das sind +2,00 Halbtöne. Mit Pedal klingt die Note weiter (RMS 0,115), ohne ist sie still.
  - Wiedergabe gegen WAV-Export ohne Abweichung; nach Sichern, Schließen und Neu-Öffnen ist der Export bitgleich.
  - 2000 Blöcke mit Cycle, Springen und Stop ohne Speicherreservierung im Audio-Thread.
  - 7 Bedientests durch die echte App (Bereich umschalten, Punkte setzen und ziehen, Neu-Öffnen).
  - **Nicht geprüft:** ein echtes Keyboard durch die App (die Engine hat im Test keinen MIDI-Eingang), die hörbare Wirkung in Kontakt 8 über yabridge (lief durch, klingt ohne geladenes Instrument aber nicht), andere VST3 als Serum 2.
  - Bilder: `docs/bilder/automation-steps/midi-regler/`. Bericht: `docs/automation-steps-bericht-midi-regler.md`.
- **Testläufe nebeneinander:** Die Demo-Tests aller Worktrees teilten sich einen Ordner samt Sperre, dadurch scheiterte gelegentlich ein Test, wenn zwei Pakete gleichzeitig testeten. Der Ordner ist jetzt über `OSYNTH_DEMO_ORDNER` überschreibbar. Für dich ändert sich nichts.
- **Drummer-Kern (OSY-27, Teil 1):** `cargo test -p osynth-drummer` auf main: 82 Tests grün (Determinismus, Merkmale je Stil, Feld, Gruppen, Fills, Stetigkeit, Klangmessungen). Acht Stile, drei Kits aus eigener Drum-Synthese mit je zwölf Klängen, keine Audiodatei im Repo. **Die Klänge hat noch niemand gehört,** nur gemessen. Bericht: `docs/automation-steps-bericht-drummer-kern.md`.

## Offene Fragen an Steven

Gebaut habe ich jeweils den Vorschlag. Die Punkte mit einer echten Alternative stehen oben unter „Für Steven morgen früh“. Sag Bescheid, wo du es anders willst.

**CC, Pitchbend, Sustain**

1. **Pitchbend-Skala** zeigt Rohwerte (+8191 / 0 / −8192). Halbtöne wären lesbarer, aber den Bend-Bereich legt das Plugin fest (Serum 2 im Init-Preset ±2), und OSYNTH kennt ihn nicht. Vorschlag: Rohwerte; später eine Einstellung „Bend-Bereich“ je Spur.
2. **Regler im Arrangement:** Der Clip zeigt dort nur Noten. Logic zeichnet Region-Automation als feine Linie über den Clip. Vorschlag: zusammen mit der Automation-Ansicht entscheiden.
3. **Kopieren in der Pianoroll** nimmt nur die Punkte des gezeigten Reglers mit. Kopierst du den ganzen Clip im Arrangement, kommen alle Regler mit. Vorschlag: so lassen.
4. **Quantisieren** lässt die Regler stehen (wie Logic). Ein Pedal knapp vor einer quantisierten Note kann danach knapp dahinter liegen. Vorschlag: so lassen.
5. **Höhe des Bereichs:** wie die Anschlag-Spur, ein Fünftel des Editors, am Trenner ziehbar. Auf HDMI-A-1 sind das rund 40 Punkte. Vorschlag: so lassen; Alternative wäre eine größere Standardhöhe, sobald ein Regler gewählt ist.
6. **Mehrere MIDI-Kanäle in einem Clip:** Der Editor zeigt je Regler nur den kleinsten Kanal. Vorschlag: reicht für jetzt.
7. **Plugin-Absturz während der Wiedergabe:** Das neu gestartete Plugin kennt die Regler erst wieder beim nächsten Wechsel oder Sprung. Vorschlag: als eigenes kleines Issue, wenn es dich stört.
