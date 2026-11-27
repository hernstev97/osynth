# OSYNTH: UI-Vorschläge

Drei Gestaltungsrichtungen und eine Mischung als statische HTML-Attrappen, jeweils als Hauptansicht und mit der Geräte-Kette der Bass-Spur (Serum 2 → EQ → Kompressor → Hall).

| Richtung | Hauptansicht | Geräte-Kette |
|---|---|---|
| A Studio | `screenshots/a-studio-haupt.png` | `screenshots/a-studio-kette.png` |
| B Hell | `screenshots/b-hell-haupt.png` | `screenshots/b-hell-kette.png` |
| C Nacht (verworfen) | `screenshots/c-nacht-haupt.png` | `screenshots/c-nacht-kette.png` |
| D Mischung A+B, Selfbound-Farben | `screenshots/d-mix-haupt.png` | `screenshots/d-mix-kette.png` |
| E Mischung A+B, Logic-Farben | `screenshots/e-mix-logic-haupt.png` | `screenshots/e-mix-logic-kette.png` |
| **F flach (aktuell)** | `screenshots/f-flach-haupt.png` | `screenshots/f-flach-kette.png` |

- **A Studio:** dunkles, warmes Grafit mit klassischer Konsole unten (Inserts, Sends, Panorama, Fader) und einem eigenen Feld für Lautheit und Ausgangsschutz. Steht Logic und echter Studioarbeit am nächsten. Bei offener Geräte-Kette bleiben links der Kanalzug der Spur und der Master sichtbar.
- **B Hell:** helle, luftige Oberfläche. Der Mixer sitzt direkt in den Spurköpfen (Fader, Pegel, Panorama), die Busse und der Master sind eigene Spuren wie in REAPER. Die Geräte-Kette mit farbigen Makrofeldern liegt am nächsten an Ableton.
- **C Nacht:** fast schwarz mit Neonfarben und abgerundeten Karten. Der Mixer steht in voller Höhe rechts, mit LED-Pegeln. Am stärksten auf elektronische Musik und Arbeit im Dunkeln zugeschnitten.
- **D Mischung A+B:** Dark Mode als Standard, Farben nach Selfbound (fast neutrales Schwarz, schwebende Panels mit 12 px Radius, feine Kanten, Indigo-Akzent, Inter). Aus A: Konsole unten mit Inserts, Sends und Fadern, Lautheit und Ausgangsschutz, Automationsspur. Aus B: Fader und Pegel direkt im Spurkopf, Ansichtsleiste links, Versionsverlauf als Punkte, Geräte-Kette mit farbigen Makrofeldern.
- **E Mischung A+B, Logic-Farben:** gleicher Aufbau wie D. Steven fand das Violett von D zu beliebig, deshalb neutrales Graphit statt Schwarz, kein Violett, Amber nur für Cycle und aktive Zustände, grüner Play-Knopf, Regionen in Spurfarbe gefüllt mit heller Wellenform, kleinere Radien.
- **F flach:** E konsequent flach. Keine Verläufe, Schatten oder Leuchteffekte, keine gestrichelten Platzhalter, keine Deko-Punkte. Zusammengehörige Bedienelemente als gruppierte Leisten mit feinen Trennlinien, durchgehend Inter mit gleich breiten Ziffern, echte Minuszeichen, kurze sachliche Beschriftungen, Pegel mit harten Farbgrenzen.

Allen gemeinsam: Transport mit Position, Tempo, Taktart und Tonart, ein Versionsknopf („git für Musik“), eine sichtbare Anzeige für den Ausgangsschutz (stumm ab +6 dBFS), dezente Plätze für Step-Sequencer, Drummer und Noten („bald“).

## Neu rendern

```sh
./render.sh            # alle
./render.sh b-hell     # nur eine Richtung
```

Headless Chrome, Fenster 2259×1271 (logisch), Pixelverhältnis 1,7, ergibt 3840×2161 PNG. `#chain` an der URL zeigt die Geräte-Kette.

Schrift in D: Inter (OFL, Lizenz in `fonts/`).
