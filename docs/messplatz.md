# Messplatz: Bedienung

`osynth-messplatz` misst Plugins und die eigenen Geräte offline: Frequenzgang und Phase, Latenz,
Obertöne und Aliasing, Kennlinie und Zeitverhalten von Kompressoren, CPU-Last; dazu (seit
Auftrag 0291) das Zeitverhalten dynamischer Bänder auch mit externer Sidechain, Vor-Echo,
True Peak, Lautheit, die Summe von Frequenzweichen und beide Kanäle einzeln. Er legt zwei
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
| `eigen:kanal-eq`, `eigen:kompressor`, `eigen:limiter`, `eigen:werkzeug`, `eigen:multiband`, `eigen:sampler`, `eigen:clipper`, `eigen:transient`, `eigen:auf-ab` | die eigenen Geräte (`auf-ab` ist der Dreiband-Kompressor „Überdreht“) |
| `referenz:{"geraet":"glocke","f0":1000,"q":1,"gain_db":6}` | Prüfgerät mit bekannter Antwort, im selben Programm |
| `echo`, `echo:500` | Plugin-Prozess ohne Plugin, mit künstlicher Last in µs |
| `zusatz+<beschreibung>` | jeder Kandidat oben mit Zusatztönen auf dem Eingang (ein Kamm, bis zu vier einzelne Töne), einstellbar wie Parameter mit den IDs ab 2 000 000 000; für dynamische und spektrale Bänder. Tabelle der Parameter in `crates/osynth-messplatz/src/kandidat/zusatz.rs`, Beispiel `tools/messplatz/q2_reihe.py` |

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

## Weitere Messarten (Auftrag 0291)

Die Verfahren stehen in [messplatz-verfahren.md](messplatz-verfahren.md), Abschnitte 8 bis 14.

```
# Zeitverhalten eines dynamischen Bands: Messton 1 kHz mit −20 dBFS, Auslöser 250 Hz springt.
# Ergebnis: Verstärkung des Messtons über der Zeit, t63, t10–90, Endwert, Überschwingen.
… messen band --kandidat eigen:kanal-eq --setze … --f-mess 1000 --pegel-mess -20 \
    --f-ausloeser 250 --pegel -60,-10,-60 --dauer 0.5,1,2 --aus …
#   Auslöser an der externen Sidechain (der Kandidat braucht einen Neben-Eingang):
…   --ziel sidechain          nur auf einem Kanal: --ausloeser-kanal links
#   ein Ton, der selbst springt, z. B. bei 50 Hz (wie „sprung“, bei freier Frequenz):
… messen band --kandidat … --f-mess 50 --pegel -40,-6,-40 --dauer 0.5,2,4 --aus …

# Vor- und Nachschwingen (Linear Phase): Energie vor der Spitze, Dauer bis −60/−80/−100 dB,
# Hüllkurve, alles auch je Oktavband
… messen vorecho --kandidat … --laenge 2 --aus …

# Sample-Spitze, True Peak nach BS.1770 und genau, Stellen über einem Deckel
… messen spitzen --kandidat eigen:limiter --quelle programm --dauer 30 --deckel -1 --aus …
… messen spitzen --kandidat … --quelle sinus --frequenz 12000 --phase 45 --pegel -6 --dauer 1 --aus …

# Lautheit (M, S, I, LRA, True Peak) von Testsignal und Antwort, mit Urteil zum Ziel
… messen lautheit --kandidat eigen:limiter --quelle programm --dauer 60 --ziel -14 --toleranz 1 --deckel -1 --aus …
#   eigenes Material statt des Programmsignals (Mono oder Stereo, Abtastrate wie --rate):
…   --stimulus ~/musik/ausschnitt.wav

# Aliasing über Frequenz und Pegel; zwei Töne mit Differenz- und Faltprodukten
… messen aliasprofil --kandidat … --pegel -12,-6,0 --aus …
… messen zweiton --kandidat … --f-a 18000 --f-b 19000 --pegel -6 --aus …
```

**Kanäle.** `--kanaele links|rechts|mitte|seite` legt das Testsignal nur auf einen Kanal, gleich
auf beide oder gegenphasig. Dann werden beide Ausgänge einzeln ausgewertet: links und rechts,
bei `mitte` und `seite` Mitte und Seite (`--ausgaenge lr|ms` wählt ausdrücklich). Der erste
steht im Ordner der Messung, der zweite im Unterordner `rechts` bzw. `seite`. Ohne die Angabe
bleibt es wie bisher: beide Kanäle gleich, ausgewertet wird links.

```
# Kopplung der Kanäle: Auslöser nur links, Verstärkung des Messtons links und rechts
… messen band --kandidat … --f-mess 1000 --pegel-mess -20 --ausloeser-kanal links \
    --pegel -60,-6,-60 --dauer 0.5,1,2 --kanaele mitte --ausgaenge lr --aus …
# Frequenzgang der Seite
… messen frequenzgang --kandidat … --kanaele seite --aus …
```

**Summe der Frequenzweichen.** `--neutral` meldet beim Frequenzgang, wie weit Betrag und Phase
von 0 dB und von der reinen Verzögerung (gemeldete Latenz) entfernt sind. `summe` addiert die
Antworten mehrerer Messungen (jede mit `--rohdaten`), zum Beispiel jedes Band solo, wertet die
Summe wie eine Messung aus und vergleicht sie mit dem ganzen Gerät:

```
… summe target/messplatz/mb-band1 target/messplatz/mb-band2 target/messplatz/mb-band3 \
    --aus target/messplatz/mb-summe --ganz target/messplatz/mb-alle
```

Worauf man achten muss:

- Band-Messung: Das Fenster der Demodulation steht im Bericht. Kürzere Zeiten löst es nicht
  auf. Liegt der Auslöser mit anderer Frequenz im Hauptsignal, den Messton so laut wie möglich
  wählen; an der Sidechain gibt es diese Grenze nicht.
- Vor-Echo: Bei einem Tiefpass ohne Vor-Echo liegt der Anstieg „vor der Spitze“. Was zählt,
  ist die Energie vor der gemeldeten Latenz und der Vergleich mit dem Vorbild.
- True Peak: „genau“ ist der Wert der bandbegrenzten Interpolation. BS.1770 liest bei hohen
  Frequenzen bis etwa 0,5 dB weniger.
- Lautheit: Die integrierte Lautheit braucht mindestens 0,4 s, der Lautheitsbereich einige
  Sekunden mit wechselndem Pegel. Für andere Abtastraten als 48 kHz ist die K-Bewertung
  umgerechnet (Verfahren, Abschnitt 11).

## Viele Fälle auf einmal

Eine Messreihe ist eine JSON-Datei mit Kandidaten, Fällen und Einstellungen je Fall. Das Format
steht oben in `crates/osynth-messplatz/src/messreihe.rs` (auch die neuen Arten, `"kanaele"`,
`"neutral"` und `"summe"` für mehrere Einstellungen eines Kandidaten), ein Beispiel ist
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

## Multimodale PNG-Plots, EDC/RT60, MR-STFT & Abnahme-Gate

Für die objektive Vorab-Prüfung eigener DSP-Geräte (inkl. maschinenlesbarer Gates und direkt inspizierbarer PNG-Plots ohne externe Systemabhängigkeiten) stehen zusätzlich bereit (Details in [crates/osynth-messplatz/README.md](../crates/osynth-messplatz/README.md)):

```
# Zentrales Sammel-Gate über 44,1 / 48 / 96 kHz und Blockgrößen 64 / 256 / 512
# (Zero NaN/Inf/Denormals, DC < −80 dBFS, HF-Aliasing 5–15 kHz, Zipper-Noise, Latenz-Konsistenz)
target/release/osynth-messplatz abnahme eigen:clipper --aus target/messplatz/abnahme-clipper

# ISO-3382 Energy Decay Curve & RT60 (T20/T30 breitbandig + Oktavbänder, edc.png + spektrogramm.png)
target/release/osynth-messplatz edc eigen:raumhall --laenge 4 --aus target/messplatz/edc-raumhall

# 2D-Spektrogramm-PNG direkt aus einer WAV-Datei (Magma-Skala, log oder linear)
target/release/osynth-messplatz spektrogramm antwort.wav --aus spektrum.png --skala linear

# WAV-Referenz-Matching mit sample-genauer Latenz-Ausrichtung & MR-STFT (64..2048)
target/release/osynth-messplatz vergleichen-wav referenz.wav kandidat.wav --aus target/messplatz/mrstft
```

Zusätzlich unterstützt `--quelle rosa` deterministisches Rosa Rauschen (−3 dB/Oktave), und `vergleichen` ergänzt bei Oberton-Messungen automatisch die kompakte `H2..H5`-Tabelle (inkl. `H2/H3`-Verhältnis) sowie bei vorhandenen `antwort.wav`-Dateien den Multi-Resolution STFT Loss.
