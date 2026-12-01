# Knistern schon bei kleinem Projekt (OSY-90)

Stand 1.12.2026, Auftrag 0284. Rechner: Intel Core i7-13700F (8 schnelle Kerne mit je zwei Threads, 8 sparsame Kerne), CachyOS mit Kernel 7.3, PipeWire mit `pipewire-jack`, Ausgang HyperX Cloud III Wireless, 48 kHz.

Steven am 1.12. abends, Fassung r472: Im Projekt `firstsong_osynth` (Serum 2 mit Kanal-EQ und Kompressor, Drum-Kit mit Muster-Clip, ein zweites Serum 2, ein Takt im Cycle) knistert die Wiedergabe. Außerdem springt die CPU-Zahl in der Kopfzeile zu schnell.

## Kurz

Das Knistern kam nicht vom Audio-Server. PipeWire zählte keinen einzigen Aussetzer. OSYNTH selbst hat Spuren für einzelne Blöcke stumm geschaltet, weil ein Serum-Prozess nicht innerhalb von 60 % der Blockdauer fertig war. Im Messlauf mit Stevens Projekt waren das bis zu 731 Blöcke in 30 Sekunden. Kein Zähler hat das gezeigt.

Drei Dinge kamen zusammen:

1. **Der Prozessor taktet im Profil „Ausgewogen“ bei Audio-Last nicht hoch.** Serum 2 braucht für denselben Block bis zu 4,5 ms statt 1,8 ms. Das ist der größte Anteil.
2. **Die beiden Serum liefen nacheinander.** Der Kompressor auf „MIDI 1“ hört per Sidechain auf „Drums“. Die Spur liegt deshalb im Rechenplan eine Ebene später, und ihr Serum wurde erst angestoßen, als das andere fertig war. Die Rechenzeiten haben sich addiert.
3. **Die Frist von 60 %** hat Plugins verworfen, die bei 61 % fertig gewesen wären, obwohl noch 2 ms Zeit waren.

Behoben ist alles drei. Nach den Änderungen läuft Stevens Projekt bei 256 und 128 Samples ohne verpassten Block, mit höchstens 41 % Auslastung. Ein viermal so großes Projekt (8 Serum, 4 Drum-Kits mit 16 Zeilen, Kanal-EQ und Kompressor auf jeder der 12 Spuren) läuft in allen Läufen ebenfalls ohne Aussetzer. Sein teuerster Block schwankt aber von Lauf zu Lauf: 44 bis 57 % bei 256 Samples, 48 bis 91 % bei 128.

## Wie gemessen wurde

`osynth --leistung ORDNER` ist neu. Der Lauf öffnet eine Kopie des Projekts, startet die echte Engine über JACK/PipeWire und lässt den Cycle 30 Sekunden spielen. Kein Ausgang ist verbunden, es ist nichts zu hören. Der JACK-Client heißt „OSYNTH-Messung“ und hängt am selben Gerät wie das Programm (PipeWire taktet ihn mit dem HyperX-Dongle).

Gezählt wird im Audio-Thread, ohne Speicherreservierung:

- Rechenzeit jedes Blocks, als Verteilung und Höchstwert
- Blöcke über 100 % der Blockdauer
- Plugin-Blöcke ohne Ergebnis (Frist gerissen oder Plugin hing noch am vorigen Block)
- Aussetzer, die der Audio-Server meldet
- je Plugin-Prozess: längste Rechenzeit, längste Weckzeit (Anstoßen bis Rechenbeginn), längster Rundlauf
- Seitenfehler in den Audio-Threads

Für den Stand vorher gibt es zwei Arten von Läufen. `r472-*.json` sind mit dem unveränderten Rechenweg von r472 gemessen (nur die Zähler waren eingebaut). Die Läufe `*-vorher.json` der Abschlussreihe stellen den alten Rechenweg mit `--frist 0.6 --ohne-vorab` nach.

Rohdaten: [messungen/leistung/](messungen/leistung/).

## Ergebnis

Abschlussreihe, je 30 Sekunden. „klein“ ist Stevens Projekt, „groß“ dasselbe Material viermal mit EQ und Kompressor auf jeder Spur und 16 Drum-Zeilen.

| Lauf | Plugin-Prozesse | Puffer | Auslastung Mittel | 99 % der Blöcke unter | Höchstwert | verpasste Plugin-Blöcke | Blöcke über 100 % | Aussetzer Audio-Server |
|---|---|---|---|---|---|---|---|---|
| klein, vorher | 2 | 256 | 40 % | 80 % | 63 % | **94** | 0 | 0 |
| klein, nachher | 2 | 256 | 19 % | 40 % | 35 % | **0** | 0 | 0 |
| klein, vorher | 2 | 128 | 43 % | 80 % | 64 % | **260** | 0 | 0 |
| klein, nachher | 2 | 128 | 15 % | 40 % | 41 % | **0** | 0 | 0 |
| groß, vorher | 8 | 256 | 56 % | 80 % | 82 % | **7620** | 0 | 0 |
| groß, nachher | 8 | 256 | 26 % | 40 % | 44 % | **0** | 0 | 0 |
| groß, vorher | 8 | 128 | 53 % | 80 % | 85 % | **8597** | 0 | 0 |
| groß, nachher | 8 | 128 | 24 % | 40 % | 48 % | **0** | 0 | 0 |

Der Höchstwert „vorher“ wirkt niedrig, weil die alte Frist jeden Block bei gut 60 % abgeschnitten hat. Die Spur war dann still.

Kontrollläufe mit der Endfassung (`kontrolle-*.json`) und ein früherer Lauf zeigen die Streuung des Höchstwerts. Aussetzer hatte keiner.

| Lauf | Puffer | Auslastung Mittel | Höchstwert | verpasste Plugin-Blöcke |
|---|---|---|---|---|
| klein, vorher (Kontrolle) | 256 | 40 % | 63 % | 272 |
| klein, nachher (Kontrolle) | 256 | 15 % | 38 % | 0 |
| groß, nachher (Kontrolle) | 256 | 29 % | 57 % | 0 |
| groß, nachher (Kontrolle) | 128 | 28 % | 68 % | 0 |
| groß, nachher (früher Lauf, `kerne`-Reihe) | 128 | 35 % | 91 % | 0 |

Den Höchstwert bestimmt die längste Rechenzeit eines Serum in einem Block. Sie lag beim großen Projekt mit 128 Samples je nach Lauf zwischen 1,1 und 2,0 ms, abhängig davon, auf welchen Kernen die acht Prozesse gerade rechnen. Bei 128 Samples ist die Reserve des großen Projekts also klein.

Die beiden Läufe mit dem unveränderten r472 auf Stevens Projekt (256 Samples) zeigen, wie stark es schwankt: 731 verpasste Blöcke von 5626 im ersten, 80 von 3751 im zweiten. Das hängt davon ab, auf welchen Kernen und mit welchem Takt die Threads gerade landen.

## Die Ursachen im Einzelnen

### 1. Prozessortakt

Audio ist stoßweise Arbeit. Ein Thread rechnet zwei Millisekunden, dann wartet er drei. Für die Taktregelung des Prozessors (`intel_pstate`, Einstellung „balance_performance“ im Profil „Ausgewogen“) sieht das nach 40 % Last aus, und sie bleibt bei mittlerem Takt. Dazu wandern die Threads zwischen den Kernen. Abgelesen während eines Laufs: 900 bis 3800 MHz, nie die möglichen 5100.

Derselbe Lauf mit dem Leistungsprofil des Systems, alles andere gleich (schon mit Änderung 2 und Frist 85 %):

| | Auslastung Mittel | Höchstwert | Serum „Serum 2“ Rechenzeit max |
|---|---|---|---|
| Profil „Ausgewogen“ | 39 % | 88 % | 4,46 ms |
| Profil „Leistung“ | 16 % | 35 % | 1,79 ms |

Die Kernwahl spielt dagegen kaum eine Rolle. Mit dem Leistungsprofil kam der Lauf nur auf den acht sparsamen Kernen auf 37 % Höchstwert, fast wie auf allen Kernen. Ohne Leistungsprofil brachte das Festlegen auf die schnellen Kerne 76 % statt 88 %. Feste Kernbindung habe ich deshalb nicht eingebaut.

**Änderung:** OSYNTH hält das Leistungsprofil des Systems, solange es läuft (`crates/osynth/src/leistungsprofil.rs`). Das geht über den `power-profiles-daemon`, denselben Weg wie bei Spielen. Ein gehaltenes Profil endet mit dem Programm, auch nach einem Absturz. Es wird nichts dauerhaft verstellt. Die Energieanzeige von Plasma zeigt, dass OSYNTH das Profil hält. Abschalten lässt es sich unter Einstellungen → Audio → „Leistungsprofil“. Demo, Vorführung und Tests halten nichts.

Ohne das Halten (Schalter aus) reicht es für Stevens Projekt knapp: 2 verpasste Blöcke in 30 Sekunden bei 256 Samples, Höchstwert 87 %. Das große Projekt hat dann einzelne Blöcke über 100 %.

### 2. Plugin-Prozesse nacheinander statt gleichzeitig

Der Rechenplan teilt die Kanäle in Ebenen, damit eine Sidechain-Quelle fertig ist, bevor das Gerät rechnet, das auf sie hört. Der Kern hat jede Ebene komplett abgearbeitet, bevor er die nächste anfing. Das Serum auf „MIDI 1“ hängt aber gar nicht von „Drums“ ab, nur der Kompressor zwei Geräte dahinter.

**Änderung:** Das erste Gerät einer Spur in einer späteren Ebene wird vor dem Rechenplan angestoßen, wenn es ein fremdes Plugin ohne eigene Sidechain ist (`Kern::vorab_anstossen`). Sein Eingang steht zu diesem Zeitpunkt fest, denn in eine Spur fließt vor ihrem ersten Gerät kein anderer Kanal. Es ist derselbe Rechenschritt, nur früher. Am Klang ändert sich nichts. Innerhalb einer Stufe stößt der Kern jetzt außerdem erst alle fremden Plugins an und rechnet dann die eigenen Geräte.

Wirkung auf Stevens Projekt, 256 Samples, Profil „Ausgewogen“, Frist noch 60 %: Das Serum auf „MIDI 1“ verpasste vorher 631 Blöcke, danach keinen.

### 3. Frist

Der Audio-Thread wartete höchstens 60 % der Blockdauer auf Plugins. Der Audio-Server braucht das Ergebnis aber erst zum Ende des Blocks.

**Änderung:** 85 % (`Konfig::frist_anteil`). Die restlichen 15 % reichen für Mischen und eigene Geräte hinter dem letzten Plugin. Gemessen kosten die 24 eigenen Geräte und 4 Drum-Kits des großen Projekts zusammen unter 8 % der Blockdauer.

### Was es nicht war

- **Weckzeit der Plugin-Prozesse.** Höchstens 0,27 ms, meist unter 0,1 ms.
- **Speicherreservierung oder Sperren im Audio-Thread.** Die Tests dafür sind grün, und kein Block lag über 100 %.
- **Eigene Geräte.** Kompressor (4-fach überabgetastet) 0,4 bis 0,9 % der Blockdauer, Kanal-EQ 0,1 %.
- **Oberfläche und Zustandsabfragen.** In Stevens laufender Instanz brauchte der Haupt-Thread im Schnitt 0,9 % eines Kerns, die Aufsichts-Threads je 0,1 %. Der Messlauf fragt die Engine 141-mal je Sekunde ab wie die Oberfläche, ohne Wirkung.
- **Der Funk-Dongle bei 256 Samples.** Die Aufrufe kamen im Takt, größte Verspätung 0,1 bis 0,4 ms. Später kamen sie nur in Läufen, in denen OSYNTH selbst einen Block über 100 % hatte, und einmal, als Stevens OSYNTH sich beendete und PipeWire den Graphen umbaute.
- **Die Sperrgrenze für Speicher (memlock 8 MB).** In den Läufen gab es in den Audio-Threads von Engine und Plugin-Prozessen keinen großen Seitenfehler. Siehe unten.

## Sperrgrenze für Speicher (memlock)

Stevens Sitzung hat `ulimit -l` = 8 MB. Er ist in der Gruppe `audio` (Echtzeit-Priorität 99), aber nicht in `realtime` (dort wäre memlock unbegrenzt). yabridge warnt deshalb bei jedem Windows-Plugin.

OSYNTH sperrt den gemeinsamen Speicherblock je Plugin mit `mlock` (etwa 237 KB je Plugin, in der Engine und im Plugin-Prozess). Mit 8 MB gelingt das für etwa 35 Plugin-Instanzen. Darüber scheiterte `mlock` bisher still.

Zum Knistern hat das nicht beigetragen. In den Kontrollläufen gab es in den Audio-Threads keinen großen Seitenfehler, auch nicht im Lauf „vorher“ mit 272 verpassten Blöcken. Kleine Seitenfehler: 0 beim kleinen Projekt, 72 im Engine-Thread beim großen (zusammen unter 0,1 ms in 30 Sekunden). Das System lagert aber fleißig aus (zram, `swappiness` 150, 20 GB belegt). Liegt ein Plugin lange still, können seine Seiten ausgelagert sein, und die ersten Blöcke danach holen sie zurück. Gemessen habe ich diesen Fall nicht.

**Änderung:** `Shm::gesperrt()` meldet, ob das Sperren gelungen ist. Scheitert es, sagt OSYNTH es einmal mit Grenze und Abhilfe, statt still weiterzulaufen.

**Empfohlener Schritt für Steven** (einmalig, danach neu anmelden):

```
sudo usermod -aG realtime stevenh
```

Damit ist memlock unbegrenzt, und die Meldungen von yabridge hören auf.

## CPU-Anzeige

Vorher zeigte die Kopfzeile den höchsten Block seit dem letzten Bild. Bei laufender Wiedergabe gab es also mit jedem Bild eine neue Zahl.

Jetzt rechnet die Engine (`crates/osynth-engine/src/last.rs`):

- links den Mittelwert über 0,3 Sekunden, also etwa drei neue Werte je Sekunde
- rechts kleiner „max“, den höchsten Block der letzten 2 Sekunden. Er springt sofort hoch und bleibt 2 Sekunden stehen.

Im Messlauf wechselten beide Werte zusammen 4,4-mal je Sekunde bei 141 Abfragen je Sekunde. Die Oberfläche zeichnet dafür nicht öfter als vorher.

Nach einem Aussetzer färbt sich die Anzeige 3 Sekunden rot. Der Tooltip nennt die Zähler seit Programmstart: Aussetzer des Audio-Servers, Blöcke über 100 %, zu späte Plugin-Blöcke.

![Kopfzeile rechts](bilder/leistung/kopf-rechts.png)

![Einstellungen, Audio](bilder/leistung/einstellungen-audio.png)

## Tests

- `crates/osynth-engine/tests/leistung.rs`: zwei Instrumente in eigenen Prozessen, jedes rechnet 10 ms je Block (`osynth.test.last`, neu im Test-Plugin), der Kompressor der einen Spur hört auf die andere. Ohne das Vorab-Anstoßen dauert ein Block 20,5 ms und 30 von 60 Plugin-Blöcken reißen die Frist. Mit ihm 10 ms und keiner. Dazu: Ein Plugin, das die Frist reißt, wird gezählt.
- `crates/osynth-engine/src/last.rs`: Mittel wechselt nur wenige Male je Sekunde, Spitze bleibt 2 Sekunden stehen, die Diagnose zählt.
- `crates/osynth/src/leistungsprofil.rs`: Der Halter endet mit dem Objekt, ein abgelehntes oder fehlendes Kommando ist „nicht verfügbar“.
- `crates/osynth/src/kopf.rs`: Die Kopfzeile bewegt sich nicht, wenn Mittel, Spitze und Zähler wechseln.
- `crates/osynth-ipc`: `mlock`-Ergebnis wird gemeldet, auch bei erschöpfter Grenze.

## Zur Entscheidung für Steven

1. **Leistungsprofil halten, Standard an.** OSYNTH stellt das System auf „Leistung“, solange es läuft, auch im Stillstand und im Hintergrund. Auf dem Desktop kostet das etwas Strom. Alternative: nur während der Wiedergabe halten. Dann fehlt es beim Spielen auf dem Keyboard im Stillstand.
2. **Anzeige „CPU 19 %  max 35“.** Mittelwert und gehaltene Spitze als Zahlen, rot nach einem Aussetzer. Alternative: ein Balken wie in Logic.
3. **Frist 85 %** ist fest. Sie ließe sich in die Einstellungen legen, ich sehe dafür keinen Grund.

## Nicht gemacht

- Die Reserve des großen Projekts bei 128 Samples habe ich nicht weiter vergrößert. Feste Kerne je Plugin-Prozess (ein Thread je Kern statt zwei) brachten in zwei Vergleichsläufen kein klares Ergebnis: einmal besser, einmal schlechter.

- Mit offenem Serum-Fenster habe ich nicht gemessen. Das Fenster wäre auf Stevens Bildschirm aufgegangen.
- Spielen im Stillstand (Live-MIDI ohne Transport) ist nicht eigens gemessen. Die Sperre gegen CPU-Tiefschlaf gilt weiter nur während der Wiedergabe. Die Weckzeiten im Leerlauf lagen bei höchstens 0,17 ms.
- Kontakt, Pro-Q und andere Windows-Plugins über yabridge waren nicht Teil der Messläufe.
