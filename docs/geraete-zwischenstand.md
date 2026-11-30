# OSYNTH Eigene Geräte (Kanal-EQ und Kompressor): Zwischenstand

Stand 1.12.2026, 3:15. Für Steven.

## Kurz

Die Basis für eigene Geräte steht, die Geräte selbst sind in Arbeit. Fünf Pakete bauen parallel auf eigenen Branches. **Auf main ist noch nichts davon**, in der App siehst du die Geräte also noch nicht.

| Paket | Issue | Branch | Stand |
|---|---|---|---|
| Vertrag: Modell, Crate `osynth-geraete`, Soll-Kurven, Nähte | OSY-29, OSY-58 | `feat/osy-29-eigene-geraete` | fertig |
| Recherche (drei Berichte) | OSY-29, OSY-58 | `feat/osy-29-eigene-geraete` | fertig |
| Engine | OSY-29 | `feat/osy-29-engine` | in Arbeit |
| EQ-DSP und Filter-Bausteine | OSY-29 | `feat/osy-29-eq-dsp` | in Arbeit |
| Kompressor-DSP | OSY-58 | `feat/osy-58-komp-dsp` | in Arbeit |
| Geräte-Fenster und EQ-Oberfläche | OSY-29 | `feat/osy-29-ui-eq` | in Arbeit |
| Kompressor-Oberfläche | OSY-58 | `feat/osy-58-ui-komp` | in Arbeit |

Plan und Regeln stehen in `docs/geraete-plan.md`.

## Was schon feststeht

- **Eigene Geräte sind Daten im Projekt.** Jede Einstellung steht lesbar in `projekt.json`. Speichern, Versionen und Undo wirken damit ohne Zutun. Der Versionsvergleich nennt jede Änderung beim Namen, zum Beispiel „Kanal-EQ auf ‚Bass‘: Band 2 Frequenz 200 Hz → 250 Hz“.
- **Jeder Regler hat eine feste Parameter-Nummer.** Darüber spricht später die Automation (OSY-21) die Geräte an, genau wie fremde Plugins.
- **Kanal-EQ:** bis zu 24 Bänder. Arten: Glocke, Tiefen-Shelf, Höhen-Shelf, Hochpass, Tiefpass, Kerbe, Bandpass, Kippe. Flanken von 6 bis 96 dB je Oktave. Jedes Band wirkt auf Stereo, Links, Rechts, Mitte oder Seite. Jedes Band kann dynamisch sein und dabei auf das eigene Signal oder die Sidechain hören.
- **Kompressor:** alle Regler des Logic-Kompressors, mit denselben Bereichen und Reglerwegen, soweit öffentliche Quellen sie belegen.
- **Soll-Kurven des EQ** stehen als Formel fest (`crates/osynth-geraete/src/eq/soll.rs`). An ihnen wird der Klang gemessen, und die Oberfläche zeichnet genau diese Kurven.
- **Denormal-Schutz** (FTZ/DAZ) als Baustein mit Test; die Engine setzt ihn je Audio-Block.

## Recherche

Drei Berichte aus öffentlichen Quellen, mit Quelle an jeder Aussage, unter `docs/geraete-recherche/`:

- `logic-kompressor.md`: Bedienelemente, die sieben Schaltungstypen, Messungen Dritter, Auto Gain, Verzerrung.
- `kompressor-design.md`: Detektoren, Kennlinie, Auto-Release, Limiter, Aliasing, Hardware-Vorbilder.
- `eq-pro-q4-und-filter.md`: Bedienung von Pro-Q 4, dynamische Bänder, Analyzer, Filter ohne Stauchung nahe Nyquist.

Was sie nicht belegen, steht dort am Ende jeder Datei. Diese Stellen baue ich als gekennzeichnete Annahme.

## Für Steven morgen früh

Gebaut ist immer der empfohlene Weg. Die Alternativen sammle ich hier, sobald die Pakete fertig sind.

1. **Namen der Schaltungstypen.** Vorgabe war: keine Namen von Apple. Gebaut sind eigene Namen in zwei Zeilen je Knopf: „Klar Digital“, „VCA Studio“, „FET Studio“, „VCA Klassik“, „VCA Bus“, „FET Vintage“, „Opto Röhre“. Alternative: die sieben Bezeichnungen wie im Vorbild. Sechs davon sind allgemeine Fachwörter (Studio VCA, Vintage FET …), nur „Platinum Digital“ ist ein Eigenname. Umstellen ist eine Zeile (`KompTyp::NAMEN_ZEILEN` in `crates/osynth-modell/src/geraete.rs`).

## Starten, Testliste, Messkurven, Bilder

Folgen, sobald die Geräte auf main sind.
