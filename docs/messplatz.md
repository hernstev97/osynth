# Messplatz: Bedienung

`osynth-messplatz` misst Plugins und die eigenen Geräte offline: Frequenzgang und Phase, Latenz,
Obertöne und Aliasing, Kennlinie und Zeitverhalten von Kompressoren, CPU-Last. Er legt zwei
Kandidaten übereinander und nennt die Abweichung. Er ersetzt Plugin Doctor, das es für Linux
nicht gibt (OSY-63). Abgespielt wird dabei nichts.

Wie gerechnet wird, steht in [messplatz-verfahren.md](messplatz-verfahren.md). Dass die Zahlen
stimmen, belegt die Prüfreihe: [messplatz-pruefung.md](messplatz-pruefung.md), Grenzen in
[messplatz-toleranzen.md](messplatz-toleranzen.md).

## Bauen

```
OSYNTH_THIRD_PARTY=$PWD/third_party cargo build --release \
    -p osynth-messplatz -p osynth-plugin-worker -p osynth-messplatz-pruefplugin
```

Das Programm liegt danach unter `target/release/osynth-messplatz`. `--hilfe` zeigt alle Befehle.

## Kandidaten

| Beschreibung | Was |
|---|---|
| `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` | VST3, auch Windows-Plugins über yabridge |
| `clap:~/.clap/DragonflyHallReverb.clap` | CLAP |
| `eigen:kanal-eq`, `eigen:kompressor`, `eigen:limiter`, `eigen:multiband` | die eigenen Geräte |
| `echo`, `echo:500` | Plugin-Prozess ohne Plugin, mit künstlicher Last in µs |

## Parameter ansehen und setzen

```
target/release/osynth-messplatz parameter "vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3"
```

listet ID, Name, Wert und Anzeige. Gesetzt wird mit `--setze '<ID oder Name>=<Anzeige>'`
(„1000 Hz“, „+6 dB“, „Bell“) oder `--normiert '<ID oder Name>=<0…1>'`, in der Reihenfolge der
Kommandozeile. Ein gespeicherter Plugin-Zustand lässt sich mit `--zustand <datei>` laden.

Für Pro-Q 4 steht in
[messungen/messplatz/proq4-parameter.md](messungen/messplatz/proq4-parameter.md), welche IDs ein
Band einschalten und einstellen. Für den Kanal-EQ steht es oben in
`crates/osynth-messplatz/src/kandidat/eigen.rs`.

## Messen

```
# Frequenzgang einer Glocke in Pro-Q 4 (Band 1: IDs 0 bis 22)
target/release/osynth-messplatz messen frequenzgang \
    --kandidat "vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3" \
    --setze '0=Used' --setze '2=1000 Hz' --setze '3=6 dB' --setze '4=1' \
    --aus target/messplatz/proq4-glocke

# dieselbe Glocke im Kanal-EQ (Band 1: IDs 16 bis 31)
target/release/osynth-messplatz messen frequenzgang --kandidat eigen:kanal-eq \
    --setze '19=1000' --setze '20=6' --setze '21=1' --aus target/messplatz/eq-glocke

# beide übereinander
target/release/osynth-messplatz vergleichen target/messplatz/proq4-glocke \
    target/messplatz/eq-glocke --aus target/messplatz/glocke-vergleich
```

Weitere Arten:

```
# Obertöne, THD, Aliasing: jede Frequenz bei jedem Pegel
… messen harmonische --kandidat eigen:kompressor --frequenzen 100,1000,5000 --pegel -20,-10,0 --aus …

# statische Kennlinie
… messen kennlinie --kandidat eigen:kompressor --von -60 --bis 0 --schritt 1 --einschwingen 1.0 --aus …

# Pegelsprünge: Attack und Release
… messen sprung --kandidat eigen:kompressor --pegel -40,-6,-40 --dauer 0.2,1,2 --aus …

# CPU-Last je Block
… leistung --kandidat "vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3"
```

Jede Messung legt in ihren Ordner: `bericht.md`, die Kurven als SVG, `daten.json` und
`fall.json`. Mit `--rohdaten` bleiben auch Testsignal und Antwort als WAV liegen.

Worauf man achten muss:

- Der Bericht warnt, wenn die Impulsantwort im Messfenster nicht abgeklungen ist. Dann mit
  `--laenge` verlängern (schmale, tiefe Filter brauchen mehrere Sekunden).
- Bei Kompressoren muss `--einschwingen` länger sein als die längste Zeitkonstante; der Bericht
  zeigt die Drift je Messpunkt.
- Kennlinie und Sprung messen mit einem Sinus von rund 1 kHz (`--periode` in Samples ändert das).

## Viele Fälle auf einmal

Eine Messreihe ist eine JSON-Datei mit Kandidaten, Fällen und Einstellungen je Fall. Das Format
steht oben in `crates/osynth-messplatz/src/messreihe.rs`, ein Beispiel ist
`docs/messungen/messplatz/proq4-kanal-eq/reihe.json` (erzeugt von
`tools/messplatz/reihe_proq4_kanal_eq.py`).

```
target/release/osynth-messplatz reihe docs/messungen/messplatz/proq4-kanal-eq/reihe.json
```

Ohne weitere Angabe startet jeder Fall seinen Plugin-Prozess zweimal (Öffnen, Neustart vor der
Aufnahme). Bei Plugins über yabridge ist das je Start ein Wine-Prozess und eine Meldung auf dem
Bildschirm. Mit `"halten": true` am Kandidaten startet die Reihe das Plugin **einmal** und setzt
es vor jedem Fall auf den Stand nach dem Öffnen zurück (Zustand, sonst die gesetzten Parameter).
Für Reihen mit fremden Plugins ist das die Regel; Fälle mit eigener Abtastrate öffnen weiterhin
neu. Dazu beim Aufruf `DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x` setzen, dann erreicht
yabridge den Benachrichtigungsdienst nicht.

## Prüfreihe

```
tools/messplatz-gegenprobe/einrichten.sh        # einmal: venv mit numpy und scipy
target/release/osynth-messplatz pruefreihe --aus target/messplatz/pruefreihe \
    --stand "<Datum>" --bericht docs/messplatz-pruefung.md \
    --anmerkung docs/messungen/messplatz/pruefreihe-anmerkung.md
```

Nach jeder Änderung an Auswertung, Testsignalen oder Plugin-Host laufen lassen. Der Rückgabecode
ist 0 nur, wenn alles besteht.
