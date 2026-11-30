# OSYNTH M1: Zwischenstand Etappe 1

Stand 28.11.2026, nachts. Für Steven nach dem Aufwachen.

## Kurz

Etappe 1 läuft. `osynth` startet mit der Oberfläche aus Version F. Du kannst Serum 2 auf eine MIDI-Spur legen und Noten in der Pianoroll setzen. Ein Audio-Loop spielt im Projekttempo. Dazu kommen Transport, der Mixer mit Fadern, Pan, Sends und Bussen, Speichern mit Versionen und der WAV-Export. Das Ganze ist an einem Abend entstanden: fünf Pakete parallel, alle Teile auf main zusammengeführt.

Noch nicht von Hand ausprobiert ist das echte Abspielen über die Lautsprecher. Alle Tests rendern offline (Ohrenschutz). Darum ist der erste Punkt unten: leise anfangen.

## Starten

```sh
cd ~/projects/daw
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth            # letzte Sitzung oder neues Projekt in ~/Musik/OSYNTH
./target/release/osynth --demo     # das Projekt „Nachtfahrt“ aus Version F, ohne Ton
```

Schneller Rauchtest ohne Fenster und ohne Ton (legt ein Projekt an, importiert einen Loop, legt Serum 2 mit Akkord auf eine Spur, sichert zwei Versionen, öffnet wieder, exportiert; jede Stufe „ok“ oder „FEHLER“, Exit 0/1):

```sh
./target/release/osynth --selbsttest /tmp/osynth-selbsttest
```

Das Programm verbindet sich über PipeWire (JACK-Schnittstelle). Klappt das nicht, läuft es ohne Ton weiter, oben steht dann „Kein Audio“, und ein Klick versucht es erneut.

## Testliste (etwa 15 Minuten)

1. **Leise anfangen.** Kopfhörer ab oder Systemlautstärke runter, dann `osynth` starten. Der Kopfhörer-Modus ist von Anfang an an: Der Ausgang liegt fest 12 dB unter dem Mix. Der Schutz schaltet bei mehr als +6 dBFS im Mix, NaN oder Inf sofort stumm; am Ohr kommen also höchstens −6 dBFS an. Im Mixer-Reiter unten rechts steht im Feld „Ausgangsschutz“: „Bereit“, Grenze +6,0 dBFS, Kopfhörer-Modus an. Den Deckel kannst du dort ziehen.
2. **Audio-Loop:** `material/drums_120bpm.wav` aus Dolphin auf das Arrangement ziehen, oder über das Projektmenü (Klick auf den Projektnamen oben links) importieren. Die Frage „Projekttempo auf 120 BPM setzen?“ mit Nein beantworten und das Tempo auf 100 stellen. Leertaste: Der Loop spielt langsamer, ohne tiefer zu klingen. Das Ziehen aus Dolphin konnte ich nicht testen, bitte einmal ausprobieren.
3. **Serum 2:** Mit „+“ über den Spurköpfen eine MIDI-Spur anlegen. In der Leiste links auf „Plugins“ klicken und Serum 2 auf die Spur ziehen. Alternativ unten im Reiter „Geräte“ auf „+“ klicken.
4. **Noten:** Mit dem Stift einen Clip in die MIDI-Spur zeichnen, dann doppelklicken. Die Pianoroll öffnet sich unten im Reiter „Editor“. Doppelklick ins Raster setzt Noten, ein Klick auf die Klaviatur spielt sie vor.
5. **Plugin-Fenster:** Im Reiter „Geräte“ auf das Fenstersymbol bei Serum klicken. Das Fenster soll auf DP-2 scharf und richtig groß sein. Ein Preset wählen, dann Leertaste.
6. **Mixer:** X oder der Reiter „Mixer“. Fader ziehen (Doppelklick = 0 dB), Pan, Stumm/Solo, mit „+ Bus“ einen Return-Bus mit Dragonfly Hall anlegen und auf der Serum-Spur am Regler „Hall“ drehen.
7. **Absturz:** In einem Terminal `pkill -9 -f "osynth-plugin-worker vst3.*Serum"`. Der Loop spielt weiter, Serum ist nach rund 0,2 s wieder da, mit deinem Preset.
8. **Speichern mit Versionen:** Mit Strg+S sichern, etwas ändern und noch einmal sichern. Das Versions-Menü (v1 ▾) zeigt die Änderungen in Klartext. Eine alte Version wiederherstellen.
9. **Export:** Strg+B, Bereich und Bittiefe wählen. Die Datei landet in `<Projekt>/Bounces/`.
10. **Beide Monitore:** Das Fenster von DP-2 nach HDMI-A-1 schieben. Es muss auf beiden scharf sein.

**Wichtig nach jedem `git pull`/Update:** immer beide bauen (`-p osynth -p osynth-plugin-worker`). Ein veralteter Plugin-Prozess meldet sich jetzt laut („osynth-plugin-worker neu bauen“) statt still zu bleiben.

## Video

Vorführung (knapp 2 Minuten, mit Ton): `docs/video/osynth-m1-vorfuehrung.mp4`. Neu erzeugen: `cargo run --release -p osynth --example vorfuehrung -- <ordner>` (läuft ohne Fenster und ohne Audio-Gerät, Ton aus der Engine mitgeschnitten).

## Belege

- `osynth --selbsttest`: alle 18 Stufen ok, 0,5 s.
- `cargo test` für alle M1-Crates ist grün: Engine, Plugin-Host, Stretch, projektstand, Oberfläche, Modell.
- `crates/osynth/tests/etappe1.rs` läuft von Ende zu Ende, ohne Ton:
  - Drum-Loop importieren: Tempo 120 und Modus Rhythmisch werden erkannt.
  - Serum 2 aus der Plugin-Suche auf eine MIDI-Spur legen, Noten setzen.
  - Den Zustand von Serum holen und Version 1 speichern. Ändern und als Version 2 speichern, mit Klartext „Tempo …“ und „Drums …“.
  - Das Projekt neu öffnen: Der Serum-Zustand ist bytegleich zurück.
  - WAV-Export (24 Bit): Loop und Akkord sind drin, nirgends NaN.
- **Engine:** 6000 Blöcke unter `assert_no_alloc`, mit Graph-Tausch, Tempowechseln und Aufnahme: 0 Speicherreservierungen.
- **Engine Runde 2:** 59 Tests. Neue Pfade 4000 Blöcke unter `assert_no_alloc` mit 0 Reservierungen. RTSan-Lauf über JACK: nur die beabsichtigte Futex-Übergabe plus ein einmaliges `malloc` in PipeWires libjack im ersten Block (`docs/messungen/engine/rtsan-jack.txt`).
- **Ausgangsschutz:** greift bei absichtlichem NaN, Inf und +700 dB im selben Block und nennt die Quelle („NaN aus Serum 2 auf Lead“).
- **Plugin-Absturz:** `kill -9` auf Serum 2 und Dragonfly. Die anderen Spuren verpassen 0 Blöcke, der Zustand ist bytegleich, Serum ist nach 146–166 ms wieder da.
- **Oberfläche:** 30 Spuren mit 300 Clips laufen in 4K mit 60 Bildern/s, 2–3 ms pro Bild. Es gibt keine X11-Crates im Programm, beim Lauf 0 X11-Verbindungen.
- **Screenshots** in `docs/bilder/m1-ui/`:
  - `vergleich-f-osynth.png`: oben F, unten OSYNTH.
  - `osynth-haupt-DP-2.png`, `osynth-editor-DP-2.png`.
  - Bilder zu Ausgangsschutz, Wiederherstellen, Versionen und Export.
- **Berichte der Pakete:**
  - `docs/bericht-engine-kern.md`
  - `docs/m1-bericht-plugin-host.md`
  - `docs/bericht-c2-ui-mixer.md`
  - `docs/m1-c1-bericht.md`
  - Projektformat und Stretch: Commits auf main.

## Nachträge vom 30.11. (Stevens Antworten auf die Punkte aus dem Video)

| Punkt | jetzt |
|---|---|
| Plugin-Suchmenü am „+“ der Geräte-Kette war auf eine Zeile abgeschnitten | öffnet rechts neben dem „+“, Liste so hoch, wie das Fenster erlaubt (bis 420 Punkte) |
| Neue Projekte zeigten 32 Takte | 12 Takte; längere Projekte ganz, auf 4 Takte gerundet (Demo weiter 32 wie F) |
| Clip-Namen „MIDI 1 1“, Aufnahmen „Spur #n“ | „MIDI 1“, „MIDI 1 (01)“, „MIDI 1 (02)“ … für gezeichnete Clips, Aufnahmen und Importe; Kopien behalten ihren Namen |
| Unterer Bereich fest 506 Punkte | Anteil an der Fensterhöhe (bei 2259 × 1271 genau F: 506 bzw. 384), Ziehen ändert den Anteil. Auf HDMI-A-1 (1920 × 1080) 426 statt 506, das Arrangement zeigt 8 statt knapp 6 Spuren |
| Schmale Kopfzeile ohne Master-Pegel | schmaler Master-Pegel (64 statt 140 Punkte) mit LUFS-Wert, er entfällt nie |

Außerdem: Die Kopfzeile springt nicht mehr mit der CPU-Zahl (fester Platz). Neu ist der **Startmarker** (Plan, Entscheidung 23): Klick ins Lineal setzt ihn, Play beginnt dort, Stop kehrt dorthin zurück. Bild: `docs/bilder/m1-ui/m1-startmarker-DP-2.png`.

Bilder: `docs/bilder/m1-ui/m1-kopf-DP-2.png`, `m1-kopf-HDMI-A-1.png`, `m1-mixer-*.png`, `m1-geraete-*.png` (echte Monitore, `tools/ui_shots.sh`). Ansichten ohne Fenster: `cargo run --release -p osynth --example ansicht -- <ordner> <breite> <höhe> <ppp> plugin-menue|mixer|geraete`.

## Unabhängige Prüfung (Echtzeit, Plugin-Neustart, Ausgangsschutz, Speichern)

Ein eigener Prüf-Agent hat den Code gegengelesen und gezielt Tests dagegen geschrieben. Ergebnis: **Kein Weg, auf dem NaN, Inf oder ein zu lauter Pegel den Ausgang erreicht.** Keine Reservierung, Freigabe oder Sperre im Audio-Thread, Speichern ist absturzfest (tmp → fsync → rename).

Gefunden und behoben, jeweils mit Test, der vorher scheiterte:

| # | Befund | Folge vorher | jetzt |
|---|---|---|---|
| 1 | Plugin stürzt mitten im Export ab | Export meldete „fertig“, WAV hatte Lücken | Export bricht mit Klartext ab, keine halbe Datei |
| 2 | Loop kürzer als 1/32 Block | Wiedergabe lief aus dem Loop heraus | Loop hält |
| 3 | Plugin stirbt während eines Blocks | Export hing 20 s | Warten endet sofort (0,2 s) |
| 4 | Plugin wird entfernt, während es noch lädt | Plugin-Prozess blieb ohne Aufsicht übrig | kein verwaister Prozess |
| 5 | Fehler direkt nach dem Start eines Plugin-Prozesses | Prozess lief weiter | Prozess wird beendet und eingesammelt |
| 6 | Das offene Projekt erneut über „Zuletzt“ öffnen | Meldung „gerade in OSYNTH geöffnet“ (eigene Sperre) | Hinweis „schon geöffnet“ |
| 7 | Stop bei sehr vielen gleichzeitigen MIDI-Ereignissen | Noten konnten hängen bleiben | Notfalls „All Notes Off“ je Kanal |

Offen und unkritisch: Die Pegelanzeige kann bei gleichzeitigem Lesen einen Wert verschlucken (nur Anzeige). Denormal-Schutz (FTZ/DAZ) im Audio-Thread kommt mit den eigenen Geräten (Channel-EQ), vorher rechnet nichts rekursiv.

## Stand je Paket von M1

| Paket | Stand |
|---|---|
| Transport (Play, Stop, Aufnahme, Tempo, Loop, Metronom) | gebaut. Aufnahmen landen als Clips im Projekt („Spur“, „Spur (01)“ …), Cycle-Aufnahme legt je Durchgang einen Clip an (der neueste klingt). Einzähler und Klick-Lautstärke per Rechtsklick auf den Metronom-Knopf. Aufnahme und Metronom nur offline getestet |
| Arrangement mit Audio- und MIDI-Spuren, Pianoroll | gebaut |
| Plugins CLAP/VST3 in eigenen Prozessen, Suche, Fenster | gebaut. Serum 2, Dragonfly, Spectral Shift und Pro-Q 4 (yabridge) laufen |
| Geräte-Kette mit Makros, schwebende Fenster | gebaut. Plugin-Fenster bleiben über OSYNTH: Unter Plasma lädt OSYNTH dafür ein kleines KWin-Skript, das beim Beenden wieder entladen wird |
| Mixer: Fader, Pan, Sends je Return-Bus, Busse | gebaut |
| Stretch: Rhythmisch (Signalsmith) und Tonal (Rubber Band R3), Pitch je Clip | gebaut, Latenz auf ±0,6 ms ausgeglichen |
| Speichern und Laden mit Versionen, Sperre, Autosicherung, WAV-Export | gebaut |
| Ausgangsschutz mit Warnung | gebaut, mit Kopfhörer-Modus (Standard an, Deckel −12 dB). Grenze +6 dBFS auch im Kopfhörer-Modus (Entscheidung 28.11.) |
| Plugin-Absturz kostet nichts | gebaut und belegt. Nach drei Abstürzen in 30 s erscheint am Gerät „Neu starten“: Das Plugin kommt in 4 ms mit dem letzten Zustand zurück |
| Latenzausgleich für Plugins | gebaut, über Spuren, Sends und Busse. Spectral Shift (7200 Samples) liegt im Export sample-genau |
| Live-MIDI, Mithören (I), Lautheit fortlaufend, 2-ms-Kantenblende, Tempowechsel ohne Loch | gebaut (Engine Runde 2) |
| Aufnahme-Latenzausgleich, Mithören nur während der Aufnahme (Logic-Standard), Neu-Verbinden bei JACK-Verlust, 44,1/96 kHz | gebaut (Engine Runde 3). 44,1/96 kHz nur offline und im Export geprüft, nicht über JACK |

## Offene Fragen an Steven

Ich habe nach Logic-Vorbild entschieden. Sag Bescheid, wo du es anders willst.

**Arrangement und Pianoroll (C1):**
1. Bei ausgelöstem Ausgangsschutz: rote Fläche oben rechts mit Grund und „Freigeben“ sowie ein roter Fensterrahmen, kein zusätzlicher Dialog.
2. Weitere Kürzel: `,`/`.` springen einen Takt, Q quantisiert, Strg+Umschalt+I importiert, Strg+←/→ zoomt waagrecht, Strg+Umschalt+Mausrad zoomt senkrecht.
3. Pianoroll: Doppelklick ins Leere setzt eine Note, Doppelklick auf eine Note löscht sie. Der Anschlag wird als Helligkeit gezeigt (Logic färbt nach Anschlag).
4. Die Liste für Samples und Plugins steht links neben dem Arrangement wie bei Ableton. Lieber rechts wie Logics Browser?
5. Export nach `<Projekt>/Bounces/`. Ist Cycle an, ist der Cycle-Bereich vorgewählt.
6. Mehrere Dateien auf einmal importiert: hintereinander auf eine Spur; abgelegt unter den Spuren ergibt das eine neue Audiospur.

**Mixer und Geräte (C2):**

7. Die Taste „I“ (Mithören) leuchtet blau, weil Bernstein schon für M, Gelb für S und Rot für R vergeben ist.
8. Doppelklick auf einen Send setzt ihn auf −∞, nicht auf 0 dB.
9. Ein neuer Send startet bei −12 dB.
10. M leuchtet aktiv in Bernstein (Logic: blau).
11. Hebt man die Return-Markierung eines Busses auf, werden seine Sends gelöscht.

**Engine:**

12. Der Metronom-Klick ist ein eigener einfacher Sinus. Reicht das für M1?
13. Der Kopfhörer-Deckel ist ein fester Faktor, kein Limiter.
14. Ist keine MIDI-Spur ausgewählt, klingt das Keyboard nirgends.
15. Mithören wirkt auch bei gestopptem Transport (Logic: einstellbar). Mithören nur während der Aufnahme gibt es noch nicht.
16. Ändert sich der Latenzausgleich (z. B. Spectral Shift eingefügt), ist der Ausgang etwa 150 ms still, statt zu knacken.

**Aufnahme:**

21. Cycle-Aufnahme ohne Take-Ordner: Jeder Durchgang wird ein eigener Clip, der neueste liegt oben und klingt, ältere liegen stumm darunter. Logics Take-Ordner wäre ein späterer Schritt.
22. Aufnahme-Clips folgen dem Projekttempo (Originaltempo = Tempo bei der Aufnahme). **Geändert 30.11. (Steven):** Neue Clips heißen wie die Spur bzw. die Datei; jeder weitere mit demselben Namen bekommt eine zweistellige Nummer in Klammern: „MIDI 1“, „MIDI 1 (01)“, „MIDI 1 (02)“ … Das gilt für gezeichnete MIDI-Clips, Aufnahmen und Importe (statt „<Spur> #n“ bzw. „MIDI 1 1“). Kopien behalten ihren Namen wie in Logic.

**Plugin-Fenster:**

18. Ist OSYNTH nicht vorn, liegen die Plugin-Fenster hinter dem anderen Programm, wie bei Logic auf dem Mac. Oder sollen sie dann ausgeblendet werden?
19. Außerhalb von Plasma bleiben Plugin-Fenster „über allem“. Reicht das?

**Projekt:**

20. Ein Projekt, das schon in einem anderen OSYNTH offen ist, wird mit Hinweis abgelehnt. Schreibgeschütztes Öffnen gibt es noch nicht.

## Vorfall

Paket C1 hat bei Screenshots einmal `pkill -x osynth` benutzt. Das hat womöglich ein Vorschaufenster von Paket C2 beendet. Es ist nur Testsoftware betroffen, keine Daten.
