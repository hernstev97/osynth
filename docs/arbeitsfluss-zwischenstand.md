# OSYNTH Arbeitsfluss: Zwischenstand

Stand 30.11.2026, nachts, mit deinem Nachtrag (OSY-51 bis OSY-56). Für Steven.

## Kurz

Der Meilenstein „Arbeitsfluss“ ist gebaut: alle 21 Issues aus der Liste, in sieben Paketen parallel, alles auf main zusammengeführt. Neu ist:

- **Sidechain** für jedes Plugin mit Sidechain-Eingang, wie in Logic oben im Gerät: mehrere Quellen, je Quelle vor den Effekten, vor dem Fader oder nach dem Fader. Mit echtem Pro-C 3 getestet.
- **Plugins ziehen** wie in Ableton: auf den Spurkopf, unter die Spuren (neue Spur) und in den Mixer.
- **Spuren** umsortieren und duplizieren. Ausschneiden mit Strg+X, Zoom mit Strg+↓/↑ und Z, Bildlaufleisten, „Mitlaufen“.
- **Raster B** im FL-Stil, dazu der Magnet-Knopf mit N.
- **Clips:** Blenden und Lautstärke direkt am Clip, Loops für Audio- und MIDI-Clips.
- **Pianoroll:** Anschlag-Spur, Quantisieren mit Stärke, Swing und Notenenden, Kürzen an der linken Kante.
- **Bibliothek** unter `~/Musik/OSYNTH/Bibliothek/` als Baum, mit Vorhören. FLAC und MP3 bekommen die richtige Länge.
- **Einstellungen** (Audio, MIDI, Kürzel änderbar), Eingang je Spur, Beenden ohne Datenverlust.

Dazu deine Punkte vom 30.11. nachts, ebenfalls auf main:

- **Plugin-Einstellungen bleiben erhalten (OSY-51):** Gesicherte Zustände kamen seit M1 beim Öffnen und im Export nie im Plugin an. Jetzt behebt das, mit Neustart-Tests mit echtem Serum 2.
- **Werkzeuge wie Logic (OSY-54):**
  - Linksklick- und Strg+Klick-Menü, T an der Maus, rechte Maustaste in den Einstellungen.
  - **Marquee**, Kleben, Solo, Stumm, Zoom, Blende mit echter Überblendung.
  - Automation steht ausgegraut im Menü.
  - Einrasten aufheben jetzt mit Alt+Umschalt.
- **Flex Time (OSY-55)** im Arrangement und im Audio-Editor.
- **Weitere Punkte:** C setzt den Cycle auf die Auswahl (OSY-52), Spuren löschen mit Entf/Strg+Rücktaste (OSY-53), Mausrad mit Strg/Strg+Alt (OSY-56; über der Spurfläche kam das Rad bisher gar nicht an).

Plan, Regeln und deine Entscheidungen vom 30.11. stehen in `docs/arbeitsfluss-plan.md`:
- Einstellungen: Dialog nach Ableton
- Bibliothek: Ordner als Baum
- Anschlag-Spur: Logic mit Balken
- Raster: Variante B mit Magnet-Knopf (N)

Die Entwürfe liegen unter `design/arbeitsfluss/`. Alle 26 Issues (OSY-1 bis OSY-20 ohne OSY-6, dazu OSY-50 bis OSY-56) stehen in Selfbound auf „In Review“, „Erledigt“ setzt du. Flex Pitch steht als OSY-57 im Backlog.

Alles ist offline getestet, nichts davon habe ich hörbar abgespielt. Darum fängt die Testliste unten leise an. Was ich bei Bediendetails nach Logic entschieden habe, steht unten als Fragen mit Vorschlag.

## Starten

```sh
cd ~/projects/daw
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth
```

**Wichtig:** Immer beide bauen. Für die Sidechain hat der gemeinsame Speicher zwischen OSYNTH und den Plugin-Prozessen ein neues Layout; ein alter `osynth-plugin-worker` meldet sich laut.

## Stand je Paket

| Paket | Issues | Stand |
|---|---|---|
| Pianoroll | OSY-13, OSY-14, OSY-15, Pianoroll-Teil von OSY-3 und OSY-7 | **auf main**, zum Testen |
| Spuren und Zoom | OSY-2, OSY-3, OSY-7, OSY-8, OSY-9 | **auf main**, zum Testen |
| Raster | OSY-4 | **auf main** (Variante B, Magnet mit N), zum Testen |
| Clips | OSY-10, OSY-11 | **auf main**, zum Testen |
| Bibliothek | OSY-5, OSY-19, OSY-20 | **auf main**, zum Testen |
| Einstellungen und Projekt | OSY-16, OSY-17, OSY-18 | **auf main**, zum Testen |
| Routing | OSY-1, OSY-12, OSY-50 | **auf main**, zum Testen |

## Testliste für Steven

**Leise anfangen:** Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist an.

### Pianoroll (OSY-13, OSY-14, OSY-15)

1. MIDI-Spur anlegen, mit dem Stift einen Clip über zwei Takte zeichnen, doppelklicken. Unten erscheint die Anschlag-Spur.
2. Ein paar Noten zeichnen, dann den Zeiger wählen und an der **linken Kante** einer Note ziehen. Der Anfang rastet ein, das Ende bleibt stehen. Mit Alt+Umschalt geht es ohne Raster (seit OSY-54, vorher Strg), Strg+Z nimmt es zurück.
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

### Clips: Blenden, Lautstärke, Loop (OSY-10, OSY-11)

1. `material/drums_120bpm.wav` importieren und mit der Maus über den Clip fahren. Oben links und rechts erscheinen runde Griffe, oben in der Mitte ein flacher.
2. **Blende:**
   - Den rechten runden Griff nach links ziehen: Die Ausblende erscheint, die Wellenform wird zum Ende hin kleiner.
   - Leertaste: Der Loop blendet aus.
   - Doppelklick auf den Griff: Die Blende ist weg. Strg+Z bringt sie zurück.
3. **Lautstärke am Clip:**
   - Den flachen Griff in der Mitte nach unten ziehen. Daneben steht der Wert („−6,0 dB“), die Wellenform wird kleiner, es wird leiser. Doppelklick setzt 0 dB.
   - Zwei Clips mit Umschalt wählen und am Griff des einen ziehen: Beide ändern sich um gleich viel.
4. **Lautstärke im Editor:** Doppelklick in die Clipmitte. Im Reiter „Editor“ steht „Lautstärke“, Ziehen ändert den Wert.
5. **Loop:**
   - Die obere Hälfte der rechten Clipkante nach rechts ziehen: Der Clip wiederholt sich, die Durchgänge sind heller und haben eine feine Kante. Abspielen: Es läuft lückenlos.
   - Die untere Hälfte der Kante ändert die Länge wie bisher.
6. **MIDI-Loop:**
   - Einen MIDI-Clip mit Serum zeichnen und ein paar Noten setzen, eine davon lang über das Ende hinaus.
   - Oben rechts aufziehen und abspielen: Die Noten wiederholen sich, keine Note hängt.
   - Stop während einer Note: Alles ist aus.
7. Mit Strg+B exportieren und anhören: Die Datei klingt wie die Wiedergabe.

### Bibliothek und Vorhören (OSY-5, OSY-19, OSY-20)

Das Vorhören läuft durch den Kopfhörer-Deckel (−12 dB), dazu kommt die eigene Vorhör-Lautstärke (−12 dB).

1. Nach dem ersten Start gibt es `~/Musik/OSYNTH/Bibliothek/Samples/` mit den zehn Ordnern. Links auf „Samples“ klicken: „Projekt“ und „Bibliothek“ erscheinen als Baum.
2. **Aus Dolphin auf das Arrangement ziehen:** Eine Audiodatei ziehen. Es entsteht ein Clip, und die Datei liegt zusätzlich in „Ablage“.
3. **Aus Dolphin auf einen Ordner ziehen:** Eine Datei auf „Kicks“ in der Leiste ziehen. Der Ordner leuchtet bernsteinfarben mit „kopieren“, die Datei landet nur dort, ein Clip entsteht nicht. **Bitte ausprobieren, das echte Wayland-Ziehen aus Dolphin konnte ich nicht testen.**
4. Dieselbe Datei noch einmal auf „Kicks“ ziehen: Die Meldung lautet „liegt schon in Kicks“, eine zweite Kopie entsteht nicht.
5. **Kopieren und Verschieben in der Leiste:**
   - Ein Sample aus dem Projekt auf „Bass“ ziehen (Hinweis „kopieren“).
   - Dann aus „Bass“ auf „Synths“ ziehen (Hinweis „verschieben“).
   - In Dolphin prüfen: Die Datei liegt jetzt in „Synths“.
6. **Vorhören:**
   - Ein Sample anklicken: Es klingt, die Welle wird grün. Noch einmal klicken: still. Ein anderes Sample ersetzt das erste.
   - `drums_120bpm.wav` bei Tempo 100 vorhören und „im Projekttempo vorhören“ einschalten: Es spielt langsamer, ohne tiefer zu klingen.
7. **Ordner:**
   - „+ Ordner“: Den Namen tippen und Enter drücken.
   - Rechtsklick, dann „Umbenennen“.
   - Unter „Plugins“ Serum 2 auf einen eigenen Ordner ziehen. Serum bleibt in `~/.vst3`, nur `Bibliothek/Plugins.json` ändert sich.
8. **Projekt bleibt heil:** Ein Projekt mit einem Sample aus der Bibliothek sichern, die Datei in der Bibliothek verschieben und das Projekt neu öffnen. Der Clip klingt weiter.
9. Eine FLAC- oder MP3-Datei aus der Liste auf eine Spur ziehen: Der Clip hat die echte Länge, nicht 4 s.

### Einstellungen, Eingang, Beenden (OSY-16, OSY-17, OSY-18)

1. **Einstellungen:**
   - Oben auf „48 kHz · Puffer …“ klicken: Der Reiter Audio geht auf. Auch Strg+, oder „Einstellungen …“ im Projektmenü öffnen den Dialog.
   - Ausgang zeigt „Komplete Audio 6 MK2 · 1–2“.
   - Puffergröße 256 wählen: Die Kopfzeile zeigt danach „Puffer 256“. Solange OSYNTH läuft, gilt der Puffer auch für andere Programme am selben Gerät. Nach dem Beenden ist alles wie vorher.
2. **Kopfhörer:** Den Schalter im Dialog aus- und wieder einschalten. Die Zeile im Mixer-Feld „Ausgangsschutz“ folgt. Nach Beenden und Neustart ist der Zustand geblieben.
3. **Eingang Audio:**
   - Eine Audiospur anlegen, R einschalten, im Reiter „Geräte“ das Feld „Eingang“ öffnen. „Eingang 1–2“ ist Input 1/2 am Komplete; bisher hing er versehentlich am Onboard-Audio.
   - Leise ein Signal anlegen und I einschalten: Du hörst den Eingang.
4. **Eingang MIDI:** Auf einer MIDI-Spur im Feld „Eingang“ „Komplete Audio 6 MK2 · MIDI 1“ und einen Kanal wählen. Ein Keyboard an einem anderen Port spielt die Spur dann nicht. Achtung: Gespeicherte qpwgraph-Verbindungen zu `OSYNTH:midi_in` gibt es nicht mehr, die Ports heißen jetzt `midi_in_1` … `midi_in_8`.
5. **Kürzel:** Strg+, öffnen, Reiter Kürzel. Bei „Metronom“ klicken und Strg+M drücken, Dialog schließen: Strg+M schaltet das Metronom. Danach „Alle zurücksetzen“.
6. **Beenden:**
   - Etwas ändern (z. B. das Tempo) und das Fenster mit ✕ schließen. Neu starten: Es kommt keine Frage, im Versionsmenü steht „Automatisch beim Beenden“ mit der Änderung.
   - Dasselbe mit Strg+Q.
   - Dasselbe mit `kill $(pgrep -n osynth)` im Terminal. Bitte nur diese eine PID, kein `pkill`.

### Sidechain, Busse löschen, Mixer (OSY-1, OSY-12, OSY-50)

1. Eine Spur „Kick“ mit einem Kick-Loop anlegen und eine Spur „Bass“ mit einem Bass-Loop oder Serum 2.
2. Auf „Bass“ Pro-C 3 einfügen (Reiter „Geräte“, „+“). Nach dem Laden steht im Gerät die Zeile „Sidechain  Keine“.
3. Die Zeile anklicken und „Kick“ wählen: Das Feld zeigt „Sidechain  Kick“. Im Fenster von Pro-C „Side Chain Input“ auf External stellen.
4. **Abspielen:**
   - Der Bass duckt auf die Kick.
   - Die Kick stumm schalten: Der Bass duckt weiter, weil die Quelle vor dem Fader abgegriffen wird.
   - Den Abgriff auf „nach dem Fader“ stellen: Mit stummer Kick duckt nichts mehr.
   - Eine zweite Quelle dazunehmen: Das Feld zeigt „Kick + 1“.
5. **Bus löschen:** Einen Bus anlegen und eine Spur darauf leiten. Rechtsklick auf den Busnamen, „Bus löschen“: Die Spur geht auf den Master. Strg+Z holt den Bus zurück. Entf löscht einen ausgewählten Bus im Mixer ebenso.
6. **Mixer auf HDMI-A-1:** Alle Kanalzüge bis „Delay Return“ sind ganz sichtbar, der Master verdeckt nichts mehr.

### Deine Punkte vom 30.11. nachts (OSY-51 bis OSY-56)

| Issue | Stand |
|---|---|
| OSY-56 Mausrad: Strg+Rad waagrecht, Strg+Alt+Rad senkrecht zoomen | **auf main** |
| OSY-52 C setzt den Cycle auf die gewählten Clips | **auf main** |
| OSY-53 Spuren löschen mit Entf oder Strg+Rücktaste | **auf main** |
| OSY-51 Plugins vergessen ihre Einstellungen (Serum auf Init) | **auf main**, Ursache gefunden |
| OSY-54 Werkzeugmenü wie Logic mit Marquee | **auf main** |
| OSY-55 Flex Time | **auf main** (Flex Pitch später: OSY-57) |

1. **Mausrad:**
   - Über der Spurfläche Strg+Rad: zoomt waagrecht. Strg+Alt+Rad: zoomt senkrecht. Ohne Taste scrollt das Rad.
   - Dasselbe in der Pianoroll.
   - Über der Spurfläche kam das Rad bisher gar nicht an; das war der eigentliche Fehler.
2. **Cycle aus Clip:**
   - Einen MIDI-Clip wählen und C drücken: Der Cycle liegt genau auf dem Clip. Noch einmal C: aus.
   - Dasselbe mit einem Audioclip und mit zwei Clips.
   - In der Pianoroll mit gewählten Noten: C setzt den Cycle auf die Noten.
3. **Plugin-Einstellungen (OSY-51):**
   - **Ursache:** Gesicherte Plugin-Zustände kamen beim Öffnen nie im Plugin an, seit M1. Jedes Plugin startete nach jedem Neustart im Init-Zustand, auch nach Strg+S, und der WAV-Export rechnete mit Init-Presets.
   - **Neustart:** Serum 2 mit einem auffälligen Preset (nicht Init) laden, OSYNTH schließen und neu starten: Das Preset ist da.
   - **Ohne Strg+S:** Das Preset wechseln, sofort schließen, neu starten: Das neue Preset ist da.
   - **Absturz:** Das Preset wechseln und mindestens 35 s warten (Autosicherung). Dann `kill -9 $(pgrep -n osynth)`, neu starten und „Wiederherstellen“ wählen: Serum hat das zuletzt gewählte Preset.
   - **Version wiederherstellen:** Version A sichern, das Preset wechseln, Version B sichern, dann A wiederherstellen: Serum springt auf das Preset von A, ein offenes Fenster bleibt offen.
   - **Export:** Das Preset wechseln und ohne Sichern Strg+B drücken: Die WAV klingt mit dem neuen Preset.
4. **Spuren löschen:**
   - Auf einen Spurkopf klicken und Entf drücken: Die Spur ist weg, die Nachbarspur ist gewählt.
   - Strg+Rücktaste löscht die gewählte Spur auch dann, wenn Clips gewählt sind.
   - Strg+Z bringt die Spur mit Plugins und Preset zurück.

### Werkzeuge mit Marquee (OSY-54)

Einrasten hebst du beim Ziehen jetzt mit **Alt+Umschalt** auf statt mit Strg, weil Strg das zweite Werkzeug ist.

1. Zwei Audiospuren mit `material/drums_120bpm.wav` und `keys_120bpm.wav` und eine MIDI-Spur mit Serum und ein paar Noten anlegen.
2. **Menüs:**
   - Oben neben „Arrangement“ das erste Symbol mit ⌄ öffnen: Die Liste zeigt die Werkzeuge mit Buchstaben, Automation und Flex grau.
   - Das zweite ⌄ ist das Strg+Klick-Werkzeug (Marquee).
   - Über den Spuren T drücken: Die Liste erscheint an der Maus. R wählt Marquee, Esc schließt.
3. **Marquee:**
   - Mit Strg über alle drei Spuren ziehen: heller Bereich.
   - Leertaste: Nur der Bereich spielt, dann stoppt es.
   - C: Der Cycle liegt auf dem Bereich.
   - Entf: Der Inhalt ist weg, die Clips sind an den Grenzen geteilt. Strg+Z.
   - Strg+C, ins Lineal weiter hinten klicken, Strg+V: Der Bereich steht dort, Lücken inklusive.
   - Strg+T teilt an den Grenzen.
   - Mit dem Zeiger in den Bereich klicken: Die Stücke sind gewählt.
   - Esc hebt den Bereich auf.
4. **Kleben:**
   - Einen Audioclip mit der Schere teilen, beide Teile wählen, Kleben wählen und auf einen klicken: wieder ein Clip, keine neue Datei.
   - Jetzt an einem Teil vorher eine Blende setzen und kleben: Es entsteht eine neue Datei (im Projekt unter Samples). Abspielen, es klingt wie vorher.
5. **Solo:** Solo wählen und die Maus auf dem Keys-Clip gedrückt halten (leise!): Nur die Keys spielen ab der Stelle. Waagrecht ziehen springt mit, Loslassen stoppt.
6. **Stumm:** Stumm wählen und über alle Clips ziehen: alle grau. Noch einmal klicken schaltet einzeln zurück.
7. **Zoom:** Zoom wählen, ein Rechteck um zwei Takte auf zwei Spuren ziehen: hineingezoomt. Ein Klick: zurück.
8. **Blende:**
   - Zwei Drums-Clips direkt hintereinander legen. Blende wählen und über die Grenze ziehen: Eine Überblendung erscheint, die Linien enden an der Grenze auf halber Höhe.
   - Leise abspielen: kein Loch an der Grenze.
   - Alt+Klick auf den zweiten Clip links entfernt sie.
9. **Rechte Maustaste:**
   - Strg+, › Allgemein › „Rechte Maustaste“ auf „Stumm“ stellen: Rechtsklick auf einen Clip schaltet ihn stumm.
   - Strg+Rechtsklick öffnet das Kontextmenü.
   - Wieder auf „Kontextmenü“ stellen.
10. **Einrasten:** Einen Clip am Rand ziehen: Er rastet ein. Mit Alt+Umschalt geht es frei, auch in der Pianoroll. Strg allein ist jetzt das Marquee.

### Flex Time (OSY-55)

Im Arrangement: Werkzeug „Flex“ wählen (Linksklick-Menü oder T, dann F) und in einen Audioclip klicken. Im Audio-Editor geht es über den Schalter „Flex“:

1. `material/drums_120bpm.wav` importieren, Doppelklick in den Clip: Der Reiter „Editor“ öffnet sich. Oben rechts in der Leiste „Flex“ anklicken: Nach einem Augenblick erscheinen feine graue Linien an jedem Schlag.
2. Mit der Maus in der oberen Hälfte über die Snare auf Schlag 2 fahren: Drei helle Vorschaulinien zeigen Marker und Anker. Klicken: Drei Marker stehen.
3. Den mittleren Marker eine Sechzehntel nach rechts ziehen: Er rastet ein, links erscheint ein oranger, rechts ein grüner Streifen, die Wellenform folgt. Leertaste: Die Snare kommt hörbar später, der Rest des Loops bleibt im Takt. Mit Alt+Umschalt lässt sich frei ziehen.
4. Strg+Z nimmt das Ziehen zurück, noch einmal Strg+Z die Marker.
5. In der unteren Hälfte klicken und ziehen: ein einzelner Marker, an Clipanfang und -ende erscheinen Anker.
6. Doppelklick auf einen Marker: Er verschwindet.
7. „Tonal“ wählen und abspielen: Die Verschiebung bleibt, der Klang wechselt auf Rubber Band. Projekttempo auf 100 stellen: Der Loop folgt, die Snare bleibt verschoben.
8. Den Clip oben rechts zu einem Loop aufziehen, −6 dB Lautstärke, Einblende: Jeder Durchgang hat die verschobene Snare.
9. Strg+B exportieren und anhören: Es klingt wie die Wiedergabe.
10. „Flex“ wieder ausschalten: Der Loop klingt wie vorher, die Marker bleiben gespeichert und kommen mit „Flex“ zurück.


## Belege

- **Pianoroll:** `cargo test -p osynth` auf main nach dem Zusammenführen grün: 74 Unit-Tests und alle Bedientests, davon 8 neue Bedientests für die Pianoroll. Bilder: `docs/bilder/arbeitsfluss/pianoroll/` (DP-2 und HDMI-A-1). Bericht: `docs/arbeitsfluss-bericht-pianoroll.md`.
- **Spuren und Zoom:** neue Bedientests in `tests/` (Ablegen, Umsortieren, Duplizieren mit echtem Dragonfly, Zoom und Bildlauf, Strg+X). Bilder: `docs/bilder/arbeitsfluss/spuren/`. Bericht: `docs/arbeitsfluss-bericht-spuren.md`.
- **Raster:** `tests/einrasten.rs` (vier Bedientests). Bilder: Varianten A/B/C und das fertige B (`raster-final-*`, `magnet-final-*`) in `docs/bilder/arbeitsfluss/raster/`. Bericht: `docs/arbeitsfluss-bericht-raster.md`.
- **Clips:** Engine-Tests für MIDI- und Audio-Loops (Loop-Grenze mitten im Block, Noten-Aus, `assert_no_alloc` mit 0 Reservierungen), Export mit nachgemessenem Pegel (−6,00 dB, bitgleich mit der Wiedergabe), Bedientests für die Griffe. Bilder: `docs/bilder/arbeitsfluss/clips/`. Bericht: `docs/arbeitsfluss-bericht-clips.md`.
- **Bibliothek:** 7 Unit-Tests für die Bibliothek, 6 Engine-Tests fürs Vorhören (Pegel, Deckel, Schutz bei NaN und zu lauten Dateien, `assert_no_alloc`), 4 Bedientests. Alles läuft in Temp-Ordnern, deine echte Bibliothek wurde nicht angelegt. Bilder: `docs/bilder/arbeitsfluss/bibliothek/`. Bericht: `docs/arbeitsfluss-bericht-bibliothek.md`.
- **Einstellungen:** Bedientests für Dialog, Kürzel, Eingangswahl und Beenden (Tastatur, Close-Request, echtes SIGTERM an den Testprozess). Die Gerätereihenfolge ist einmal gegen den echten Audio-Server geprüft, ohne Ton (`osynth-engine/tests/jack_geraete.rs`, nur von Hand). Bilder: `docs/bilder/arbeitsfluss/einstellungen/`. Bericht: `docs/arbeitsfluss-bericht-einstellungen.md`.
- **Routing:**
  - Null-Test: Ein Projekt ohne Sidechain klingt bitgleich zum Stand vor dem Umbau.
  - Offline-Tests mit eigenem CLAP-Test-Plugin (`crates/osynth-testplugin`). Klemmt man den Sidechain-Weg ab, scheitern 4 der 7 Tests.
  - `assert_no_alloc` ohne Reservierung.
  - Echtes Pro-C 3 über yabridge offline: Es duckt den Bass auf 0,043 im Kick gegenüber 0,770 dazwischen.
  - Bedientests für Sidechain-Feld und Bus löschen.
  - Bilder: `docs/bilder/arbeitsfluss/routing/`. Bericht: `docs/arbeitsfluss-bericht-routing.md`.
- **Nachtrag 30.11. nachts:**
  - OSY-51: Neustart-Tests mit echtem Serum 2 und Dragonfly. Vor dem Fix scheiterten sie, jetzt kommt der Zustand bytegleich zurück.
  - OSY-52 und OSY-53: Bedientests.
  - OSY-54: 16 Bedientests, Engine-Tests mit `assert_no_alloc`, Render-Test fürs Kleben. Bilder: `docs/bilder/arbeitsfluss/werkzeuge/`.
  - OSY-55: Eine um 30 ms verschobene Snare liegt 1,2 ms (Rhythmisch) bzw. 0,8 ms (Tonal) neben ihrer Zielstelle. Export bitgleich mit der Wiedergabe. Bilder: `docs/bilder/arbeitsfluss/flex/`.
  - OSY-56: Rad-Test, der vor dem Fix scheiterte.
  - Danach ist alles zusammen grün: 406 Tests in 75 Testprogrammen (osynth, Engine, Modell, projektstand, Stretch, IPC, Plugin-Host, Worker, Test-Plugin).
- **Alles zusammen auf main:** `cargo test -p osynth -p osynth-engine -p osynth-modell -p projektstand -p osynth-ipc -p osynth-plugin-host -p osynth-plugin-worker -p osynth-testplugin` grün, 312 Tests in 57 Testprogrammen. `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` leer.
- **Echte Monitore** (`tools/ui_shots.sh`, `osynth --demo editor`): `docs/bilder/arbeitsfluss/gesamt/arbeitsfluss-editor-DP-2.png` und `-HDMI-A-1.png`. Dabei gab es 0 X11-Verbindungen, fractional-scale 120 und 204.
- **Audio-Auslastung:** Das Bild auf HDMI-A-1 zeigt oben „CPU 77 %“. Die Anzeige nennt die Spitze seit dem letzten Bild. Gemessen mit dem Demo-Projekt (zwei Serum 2, Stillstand, ohne Audio-Gerät, je 15 s):
  - Stand M1 (`a9cd9b3`): Median 20,8 %, Spitze 71,5 %.
  - Jetzt: Median 17,1 %, Spitze 54,4 %.

  Ein Rückschritt ist das also nicht.
- **Nach dem Zusammenführen von Einstellungen:** `cargo test -p osynth -p osynth-engine -p osynth-modell -p projektstand` grün, 286 Tests in 43 Testprogrammen. Die neuen Kürzel aus Spuren und Raster (Strg+X, Strg+D, Z, Strg+↑/↓, N) stehen in der änderbaren Belegung.
- **Nach dem Zusammenführen von Clips und Bibliothek:** `cargo test -p osynth -p osynth-engine -p osynth-modell -p projektstand` grün, 264 Tests in 37 Testprogrammen.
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

**Clips** (alle Griffe in `clipgriffe.rs`, leicht änderbar)

18. **Blendengriffe** sitzen an den oberen Ecken des Clipkörpers, unter der Namenszeile. Logic 11 setzt sie auf die Namenszeile, dort würden sie den Namen verdecken. Vorschlag: so lassen.
19. **Lautstärke-Griff** oben in der Mitte (wie Cubase und Studio One; Logic hat dafür nur den Inspector). Strg+Ziehen wäre mit „Strg = Raster aus“ kollidiert. Vorschlag: so lassen.
20. **Loop-Griff:** Die obere Hälfte der rechten Kante zieht den Loop auf, die untere ändert die Länge, wie in Logic. Die Länge eines Durchgangs ändert man unten an der ersten Loop-Grenze.
21. **Linker Rand bei einem Loop:** Der Inhalt bleibt im Song stehen, das Fenster gleitet darüber. Logic würde den Durchgang mitkürzen. Vorschlag: so lassen, weil es zum Teilen passt.
22. **An Loop-Grenzen gibt es keine 2-ms-Blende**, damit nahtlose Loops nahtlos bleiben. Ein hart geschnittener Durchgang kann dadurch knacken (wie in Logic).
23. **Mauszeiger am Loop-Griff:** egui hat keinen eigenen Loop-Zeiger. Gezeigt werden der „Alias“-Zeiger und ein kleiner Kreispfeil. Reicht das?

**Bibliothek**

24. **Ablage auch beim Import über den Dateidialog?** Heute kommt nur beim Ziehen von außen auf eine Spur eine Kopie in die Ablage (Entscheidung 28). Vorschlag: auch beim Dialog-Import.
25. **Vorhören während der Wiedergabe** läuft weiter, Play hält es nicht an (Ableton). Passt das?
26. **Verschieben auf eine inhaltsgleiche Datei:** Liegt im Zielordner schon dieselbe Datei (byteweise gleich), entfernt OSYNTH die Quelle, damit keine zweite Kopie entsteht. Das ist die einzige Stelle, an der OSYNTH in der Bibliothek etwas löscht. Wenn dir das zu riskant ist, bleiben eben beide liegen.
27. **Vorgefertigte Ordner** lassen sich nicht umbenennen, sonst kämen sie beim nächsten Start wieder dazu.
28. **Löschen aus der Bibliothek** gibt es in der Leiste noch nicht. Vorschlag: Rechtsklick „In den Papierkorb“ (freedesktop-Papierkorb, nie endgültig löschen), wie in Logic.
29. **Plugin-Ordner** liegen in `Bibliothek/Plugins.json`, damit sie mit der Bibliothek mitwandern. Einverstanden?

**Einstellungen**

30. **„OSYNTH beenden“ als Menüeintrag:** Strg+Q und Fenster schließen gehen, ein Eintrag im Menü fehlt. Vorschlag: „OSYNTH beenden Strg+Q“ ganz unten im Projektmenü.
31. **Eingänge:** OSYNTH zeigt die Eingänge aller Geräte, zuerst das Komplete (1–6), dann das Onboard-Audio (7–8). Logic zeigt nur das gewählte Gerät. Vorschlag: so lassen, dann nimmst du ohne Umstellen auch vom Onboard-Mikro auf.
32. **Abgezogenes Keyboard:** Die MIDI-Spur hört dann nichts, das Feld zeigt „(fehlt)“. Alternative: automatisch auf „Alle“ zurückfallen.
33. **Kürzel:** Eine Aktion bekommt beim Umbelegen genau eine Taste, Alt-Kombinationen gehen nicht. Logic erlaubt mehrere Tasten je Aktion. Vorschlag: reicht für jetzt.
34. **Puffer „Vorgabe von PipeWire“** wirkt erst beim nächsten Start. Alternative: sofort neu verbinden, dann starten die Plugins neu (rund 0,2 s Stille).
35. **Projektwechsel (behoben):** Vor dem automatischen Sichern beim Projektwechsel holt OSYNTH jetzt wie beim Beenden erst die Plugin-Zustände (höchstens 2 s). Ein Preset-Wechsel ohne Strg+S geht nicht mehr verloren. Keine Frage offen.

**Routing**

36. **Plugins ohne Sidechain-Eingang** zeigen das Feld nicht. Die Alternative wäre ein ausgegrautes Feld „Kein Sidechain-Eingang“, umschaltbar über eine Konstante. Vorschlag: ausblenden.
37. **Eine neue Quelle greift vor dem Fader ab**, damit eine stumme Geisterspur (z. B. eine Kick nur als Auslöser) funktioniert. Vorschlag: so lassen.
38. **Lage des Felds:** Es steht als eigene Zeile unter der Kopfleiste des Geräts, weil die Kopfleiste schon voll ist. Passt das?
39. **Das Menü bleibt nach jedem Klick offen**, damit man mehrere Quellen wählen kann. Logic schließt es. Vorschlag: offen lassen.
40. **Stumm und Solo** wirken nur auf den Abgriff „nach dem Fader“ (wie Ableton).
41. **Bus löschen** geht ohne Rückfrage, mit Strg+Z zurückholbar. Entf löscht einen ausgewählten Bus im Mixer ebenfalls. Passt das?
42. **Mixer rechts:** Die Felder Lautheit und Ausgangsschutz sind etwas schmaler (220 statt 250 Punkte), damit auf HDMI-A-1 alle Kanäle ohne Scrollen passen. Oder lieber scrollen?
43. **VST3-Plugins** bekommen ihren Sidechain-Eingang jetzt immer aktiviert (ohne Quelle mit Stille). Bei Pro-C 3 ändert das nichts, andere VST3 sind nicht einzeln geprüft. Fällt dir ein Plugin auf, das sich anders verhält, sag Bescheid.

**Nachtrag 30.11. nachts**

44. **C auf demselben Bereich:** Liegt der Cycle schon genau auf den gewählten Clips, schaltet C ihn aus (so bleibt C ein Schalter). Abschaltbar über eine Konstante in `cycle.rs`.
45. **Klick in den Spurkopf** hebt jetzt die Clip-Auswahl auf, damit Entf danach eindeutig die Spur löscht. Vorschlag: so lassen.
46. **Mehrmals Entf:** Ein weiteres Entf löscht danach die nächste gewählte Spur, wie mehrmaliges Cmd+Rücktaste in Logic. Vorschlag: so lassen.
47. **Rückgängig und Plugins:** Strg+Z nimmt nie einen Plugin-Zustand zurück (vorher sah es so aus, das Plugin blieb aber unverändert). Logic kann einzelne Plugin-Parameter rückgängig machen. Vorschlag: so lassen; Plugin-Rückgängig wäre ein eigenes Issue.

**Werkzeuge** (gebaut ist jeweils der Logic-Vorschlag, alles in `arrangement/werkzeuge.rs` und `marquee.rs`)

48. **Strg+Klick-Werkzeug:** Standard ist Marquee, wie in Logic.
49. **Rechte Maustaste mit Werkzeug:** Strg+Rechtsklick öffnet weiter das Kontextmenü. Vorschlag: so lassen.
50. **Gesperrte Einträge** (Automation, Flex bis zum Zusammenführen) stehen grau mit Hinweis. Ein Klick darauf lässt das Menü offen.
51. **Strg+V nach einer Marquee-Kopie:** Der Inhalt am Ziel wird nicht vorher geleert, Clips liegen dann übereinander, wie in Logic.
52. **Entf mit Marquee** lässt den Bereich stehen (Logic). Oder lieber aufheben?
53. **Kleben mit stummen Clips:** Stumme Clips tragen nichts zum Ergebnis bei.
54. **Kleben** braucht einen Klick auf einen schon gewählten Clip. Ein nicht gewählter Clip wird erst gewählt, damit nichts aus Versehen klebt.
55. **Solo-Werkzeug:** Loslassen bringt den Playhead zum Startmarker zurück. Scrubben mit Tonhöhe wie in Logic gibt es nicht.
56. **Zoom-Werkzeug:** Ein Klick ohne vorherigen Zoomschritt zeigt das ganze Projekt.
57. **Blendenkurven:** Die Blenden sind linear. Kurvenformen (Logic: Ziehen mit gedrückter Taste biegt die Kurve) als eigenes Issue?
58. **Überblendung** liegt so, wie gezogen, auch asymmetrisch. Logic legt sie standardmäßig mittig auf die Grenze.
59. **Schere mit Alt** teilt in höchstens 256 Stücke, damit ein Fehlklick nicht Tausende Clips anlegt.
60. **Werkzeuge merken:** Sollen Linksklick- und Strg+Klick-Werkzeug einen Neustart überdauern? Vorschlag: in den Programmeinstellungen.

**Flex** (gebaut ist jeweils die Logic-Lösung, in `flex.rs` und `audioeditor.rs`)

61. **Flex je Clip statt je Spur:** Der Modus Rhythmisch/Tonal sitzt bei uns am Clip, deshalb auch Flex an/aus. Alternative: ein Flex-Knopf im Spurkopf für alle Audioclips der Spur.
62. **Farben:** Gestauchte Bereiche sind grün, gestreckte orange (schmaler Streifen unten), Transienten grau, Marker hell. Logic färbt auf dieselbe Weise.
63. **Magnet im Audio-Editor:** Flex-Marker rasten dort fest auf 1/16. Vorschlag: denselben Magnet-Knopf `[Magnet | 1/16 ⌄]` wie in Arrangement und Pianoroll in die Leiste des Audio-Editors setzen.
64. **Flex-Marker im Arrangement:** Sollen Clips mit Flex ihre Marker auch ohne Flex-Werkzeug zeigen? Vorschlag: ja, Transienten nur mit dem Werkzeug.
65. **Randanker:** Fehlt beim Ziehen ein Nachbar, setzt OSYNTH sichtbare Anker an Clipanfang bzw. -ende (Logic: unsichtbar). Vorschlag: so lassen.
66. **Klick mit Flex an** setzt Marker statt der Abspielposition (wie Logic).
