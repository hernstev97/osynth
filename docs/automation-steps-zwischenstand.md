# OSYNTH Automation und Step-Sequencer: Zwischenstand

Stand 1.12.2026, 0:45. Für Steven.

## Kurz

Beide Meilensteine sind gestartet. Fünf Pakete bauen parallel auf eigenen Branches; **auf main ist bisher nur der Drummer-Kern** (Stile, Erzeuger und Werks-Klänge ohne Oberfläche, in der App noch nicht zu sehen oder zu hören).

| Paket | Issues | Branch | Stand |
|---|---|---|---|
| Automation | OSY-21 | `feat/osy-21-automation` | in Arbeit |
| Tempo und Varispeed | OSY-23, danach OSY-22 | `feat/osy-23-tempo` | in Arbeit |
| CC, Pitchbend, Sustain | OSY-24 | `feat/osy-24-midi-cc` | in Arbeit |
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

Du hast gesagt: Rückfragen in der Nacht mit dem empfohlenen Weg lösen und dir morgens die Alternative zeigen. Hier sammle ich jede solche Stelle mit der Alternative als Bild oder kurzer Beschreibung.

Noch keine.

## Starten

```sh
cd ~/projects/daw
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth
```

Immer beide bauen. Auf main ist bis jetzt der Stand von „Arbeitsfluss“.

## Testliste für Steven

Kommt, sobald das erste Paket auf main ist. Leise anfangen.

## Belege

- **Drummer-Kern (OSY-27, Teil 1):** `cargo test -p osynth-drummer` auf main: 82 Tests grün (Determinismus, Merkmale je Stil, Feld, Gruppen, Fills, Stetigkeit, Klangmessungen). Acht Stile, drei Kits aus eigener Drum-Synthese mit je zwölf Klängen, keine Audiodatei im Repo. **Die Klänge hat noch niemand gehört,** nur gemessen. Bericht: `docs/automation-steps-bericht-drummer-kern.md`.

## Offene Fragen an Steven

Noch keine. Kleinere Bediendetails baue ich nach Logic bzw. FL und sammle sie hier mit Vorschlag.
