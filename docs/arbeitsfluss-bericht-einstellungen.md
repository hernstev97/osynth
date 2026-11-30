# Arbeitsfluss, Paket E: Einstellungen und Projekt (OSY-16, OSY-17, OSY-18)

Branch `feat/osy-16-einstellungen`. Der letzte Commit steht in der Antwort an den Hauptagenten; die Liste unten führt alle Commits mit „OSY-1x:“.

## Kurz

- **OSY-18:** Beenden mit ungesicherten Änderungen legt still eine Version „Automatisch beim Beenden“ an, ohne Dialog. Das gilt für Fenster schließen, Strg+Q und Signale (Abmelden, Strg+C). Nach einem sauberen Beenden kommt keine Wiederherstellen-Frage.
- **OSY-17:** Im Kanalzug des Reiters „Geräte“ ist „Eingang“ jetzt ein Auswahlfeld:
  - Audiospur: alle Aufnahme-Eingänge, nach Gerät gruppiert, als Stereopaare und einzeln.
  - MIDI-Spur: alle Eingänge oder ein Port, dazu ein Kanal.
  - Ohne Audio-Server steht „Kein Audio“ im Feld.
  - Die Engine nimmt MIDI jetzt je Quelle getrennt an.
- **OSY-16:** Die Programmeinstellungen liegen in einer Datei. Der Dialog folgt deiner Entscheidung B (Ableton):
  - Audio: Ausgang, Puffer, Abtastrate, Eingangsgerät, Kopfhörer.
  - MIDI: Eingänge einzeln an/aus.
  - Kürzel: änderbar, mit Nachfrage bei Doppelbelegung und Zurücksetzen.
- **Wichtiger Fund:** Bisher hing „Eingang 1–2“ auf deinem Rechner am Onboard-Audio („Internes Audio Pro“), nicht am Komplete Audio 6. JACK listet das Onboard-Audio zuerst. Jetzt kommt das Gerät zuerst, das wie dein Ausgang heißt: Eingang 1–6 ist das Komplete Audio 6, danach folgt das Onboard-Audio. Das ist live gegen PipeWire geprüft, ohne Ausgang und ohne Ton.

## Was fertig ist

### OSY-18 Beenden absichern

- **Ein Weg für alle Auslöser** (`app.rs`: `beenden_anstossen`, `beenden_schritt`; neues Modul `beenden.rs`):
  1. Plugin-Zustände holen wie bei Strg+S (höchstens 2 s).
  2. Bei Änderungen die Version „Automatisch beim Beenden“ anlegen, ohne Änderung keine.
  3. Fenster schließen.
- **Fenster schließen:** Den Close-Request von eframe hält `CancelClose` auf, bis gesichert ist. Danach schließt OSYNTH selbst. Das läuft in `eframe::App::logic`, also auch bei verdecktem oder minimiertem Fenster.
- **Strg+Q:** neues Kürzel `Taste::Beenden`.
- **SIGTERM, SIGINT, SIGHUP:** Ein eigener Thread (signal-hook) nimmt die Signale an und weckt die Oberfläche; der Signal-Handler selbst schreibt nur in eine Pipe. Ein **zweites Signal beendet sofort**. Dann bleibt der letzte automatische Stand (höchstens 30 s alt) beim nächsten Start wiederherstellbar.
- **Letztes Netz:** `on_exit` sichert noch einmal, ohne Plugin-Zustände.
- **Keine Frage nach sauberem Beenden** (`Sitzung::beim_beenden`): Ohne Änderung wird `projekt.json` auf den aktuellen Stand gebracht. Sonst gäbe es nach „ändern → Autosicherung → Rückgängig“ beim nächsten Start eine Frage. Ein noch nicht entschiedener Absturz-Stand bleibt unangetastet, die Frage kommt dann wieder.
- **Sichern schlägt fehl:** Das Fenster bleibt offen, mit Meldung. Der Arbeitsstand wird trotzdem geschrieben. Noch einmal schließen beendet trotzdem.
- Die Einstellungsdatei wird beim Beenden ebenfalls geschrieben.

### OSY-17 Audio-Eingang je Spur

**Engine** (`treiber.rs`, `steuerung.rs`, `kern.rs`, `lib.rs`):

- Je MIDI-Quelle gibt es einen eigenen JACK-Port (`midi_in_1` … `8`), und `MidiEin` kennt seine `quelle`. Bisher liefen alle Quellen in einen Port.
- Eine Spur mit `Eingang::Midi { port }` hört und nimmt nur diese Quelle auf. Ein abgezogener Port liefert nichts, statt auf „alle“ zurückzufallen. Dieselbe Taste auf zwei Geräten ergibt zwei getrennte Noten.
- Bei mehreren Quellen im selben Block sortiert der Audio-Thread nach Zeit: stabil, ohne Reservierung, geprüft unter `assert_no_alloc`.
- **Audio:** So viele `in_n`, wie das System Aufnahme-Eingänge hat (mindestens 2, höchstens 16, bisher fest 2). Reihenfolge: zuerst das Eingangsgerät, dann die übrigen. Das Eingangsgerät ist die Einstellung, sonst das Gerät mit dem ähnlichsten Namen wie der Ausgang.
- **Ein- und Ausstecken:** Der Pflege-Thread prüft jede Sekunde, ob sich die Geräte geändert haben, und verkabelt nur dann neu. Verbindungen, die du von Hand in qpwgraph ziehst, bleiben stehen.
- `Engine::geraete()`, `verkabelung_setzen()` (wirkt ohne Neustart), `puffer_setzen()`, `port_lesbar()`.

**Oberfläche** (`eingangswahl.rs`; in `geraete.rs` nur örtlich: Feld klickbar, Menü, Wert zurückschreiben):

- **Audiospur:** Gerätegruppen mit Stereopaaren „Eingang 1–2“ und einzelnen Eingängen „Eingang 3“, rechts der Kanal (FL, AUX0 …).
- **MIDI-Spur:** „Alle MIDI-Eingänge“ oder ein Port. In den Einstellungen ausgeschaltete Ports sind grau mit „aus“. Darunter das Kanalraster „Alle, 1–16“.
- Fehlende Eingänge heißen im Feld „(fehlt)“, ausgeschaltete „(aus)“.
- Ohne Audio-Server zeigt das Feld „Kein Audio“, und das Menü erklärt, warum.
- Die Geräteliste wird höchstens einmal je Sekunde abgefragt.

### OSY-16 Einstellungen: Audio, MIDI und Kürzel

**Unterbau** (`einstellungen.rs`):

- **Datei:** `~/.config/osynth/einstellungen.json` (XDG).
  - Tests setzen den Pfad mit `OSYNTH_EINSTELLUNGEN`.
  - Geschrieben wird atomar: Temp-Datei, fsync, umbenennen, Ordner fsync.
  - Eine kaputte Datei wird als `….kaputt` aufgehoben, OSYNTH startet mit Standard und meldet das.
- **Demo, Vorführung und Tests schreiben nie nach `~/.config`.**
- Inhalt: Kopfhörer-Modus und Deckel, Ausgangsziel, Eingangsgerät, Puffer, ausgeschaltete MIDI-Eingänge, eigene Kürzel (nur geänderte).
- **Übernahme aus dem alten Fensterspeicher:** Der Kopfhörer-Modus lag nur im egui-Speicher der laufenden Sitzung. eframe läuft hier ohne „persistence“, auf der Platte gab es also nichts zu übernehmen; bisher galt bei jedem Start der Standard (an, −12 dB). Jetzt merkt sich OSYNTH die Einstellung. Das Feld im Mixer bleibt und schreibt in dieselbe Einstellung.

**Puffergröße:**

- `jack_set_buffer_size` setzt unter PipeWire `node.force-quantum` **nur am Knoten von OSYNTH**. Belegt ist das über `jack.global-buffer-size = false` in `/usr/share/pipewire/jack.conf`; nur `jack_bufsize` setzt global.
- Die Größe gilt, solange OSYNTH läuft, und für alles am selben Gerät (ein Gerät hat einen Takt). Nichts wird dauerhaft verstellt.
- Auswahl 64 … 2048 (PipeWire: `clock.max-quantum` 2048). „Vorgabe von PipeWire“ wirkt ab dem nächsten Start.
- Live habe ich das nicht umgeschaltet: Bei dir lief gerade ein Stream.

**Abtastrate:** Wird angezeigt mit „vom Audio-Server (PipeWire)“. JACK kann sie nicht setzen.

**Kürzel** (`kuerzel.rs`):

- Die Vorgabe bleibt `tasten::KUERZEL` (Logic-Standard, Entscheidung 3). Gültig ist die Vorgabe plus deine eigenen Kürzel.
- `tasten.rs` liest nur noch daraus: `abholen` und `text`. Das ist der einzige Eingriff dort, plus zwei neue Einträge.
- Konflikte werden erkannt. Bei belegter Taste fragt der Dialog: „„C“ gehört schon zu „Cycle an/aus“.“ [Ersetzen] [Abbrechen].
- Zurücksetzen je Aktion („Vorgabe“) oder alle.
- Neu: Strg+, öffnet die Einstellungen, Strg+Q beendet.
- **Für den Hauptagenten beim Zusammenführen mit Paket S:** Neue Kürzel brauchen einen Eintrag in `tasten::KUERZEL` und einen Namen in `kuerzel::AKTIONEN`. Der Test `kuerzel::tests::jede_aktion_hat_einen_namen` schlägt sonst an.

**Dialog** (`einstellungen_dialog.rs`) genau nach Entscheidung B:

- Dialog über dem Fenster, 660 breit, Titelzeile mit ✕.
- Reiter als Liste links: Allgemein, Audio, MIDI, Kürzel. Plugins und Bibliothek kommen später dazu.
- Rechts Abschnitte mit Überschriften:
  - Ausgabe: Ausgang, Puffergröße mit ms, Abtastrate.
  - Eingabe: Eingangsgerät.
  - Schutz: Kopfhörer-Schalter mit Deckel, Ausgangsschutz +6,0 dBFS „fest“.
- MIDI: Schalter je Eingang.
- Kürzel: Liste nach Gruppen. Klick, dann Taste drücken, Esc bricht ab.
- Allgemein: Projektordner, Autosicherung, Beim Beenden, Pfad der Einstellungsdatei. Das sind nur Anzeigen.
- **Öffnen:** „Einstellungen …“ im Projektmenü (Strg+,) und Klick auf „48 kHz · Puffer 256“ in der Kopfzeile (dann Reiter Audio).
- **Schließen:** ✕ oder Esc. Änderungen wirken sofort.
- Ohne Audio-Server: „Nicht verbunden“ mit „Neu verbinden“ statt leerer Listen.

## Wie getestet

`cargo test -p osynth -p osynth-engine`: **174 bestanden, 0 fehlgeschlagen.**

**Neue Tests:**

| Test | prüft |
|---|---|
| `osynth/tests/beenden.rs` | Strg+Q; Close-Request (erst `CancelClose`, dann `Close`); ohne Änderung keine Version. Danach neu öffnen: Version „Automatisch beim Beenden“ mit der Änderung, keine Wiederherstellen-Frage |
| `osynth/tests/beenden_signal.rs` | echtes SIGTERM an den Testprozess sichert und schließt |
| `osynth/src/sitzung.rs` `beim_beenden_sichern` | neues Projekt, keine Änderung, Autosicherung mit Rückgängig, unentschiedener Absturz-Stand |
| `osynth/tests/eingang.rs` | Eingangsfeld mit simulierter Maus: ohne Audio „Kein Audio“; Audio „Eingang 3“, „Eingang 7–8“; MIDI-Port, Kanal 10, ausgeschalteter Port nicht wählbar |
| `osynth/tests/einstellungen.rs` | Dialog mit Maus und Tastatur: Strg+, und Kopfzeile öffnen, Esc und ✕ schließen, Leertaste spielt im Dialog nicht ab, Kopfhörer aus (Engine und Datei), Kürzel umbelegen mit Konflikt und Ersetzen, neues Kürzel schaltet das Metronom, Neustart liest die Datei, Alle zurücksetzen, MIDI an/aus, Ausgang, Eingangsgerät, Puffer |
| `osynth/src/kuerzel.rs`, `einstellungen.rs`, `eingangswahl.rs`, `einstellungen_dialog.rs` | Logic-Standard, Text hin und zurück, Konflikte, alte und kaputte Dateien, atomares Schreiben, Texte im Feld, Ausgangspaare |
| `osynth-engine/tests/eingang.rs` | MIDI-Aufnahme nach Port im Prüfstand: zwei Geräte, zwei Spuren, Standard hört alle, abgezogener Port nimmt nichts auf |
| `osynth-engine/src/tests_intern.rs` | Live-MIDI nach Port (auch nach Umstecken auf einen anderen Platz); Portnamen, Eingangsreihenfolge mit deinen echten Gerätenamen, MIDI-Plätze; Sortierung ohne Reservierung |
| `osynth-engine/tests/jack_geraete.rs` (`#[ignore]`, von Hand) | gegen den echten Audio-Server, Ausgang unverbunden, −30 dB: Liste, Reihenfolge, MIDI an/aus und Eingangsgerät ohne Neustart. Lief einmal grün, Ausgabe siehe oben |

Außerdem geprüft:

- `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"`: leer (signal-hook bringt nichts davon mit).
- Bilder mit Maus und Tastatur über das Beispiel `ansicht` erzeugt.

## Bilder

`docs/bilder/arbeitsfluss/einstellungen/`, je `-2259x1271@1.7.png` (DP-2) und `-1920x1080@1.png` (HDMI-A-1):

- `einstellungen-audio`, `einstellungen-ausgang` (Menü offen), `einstellungen-midi`, `einstellungen-kuerzel` (wartet auf Taste), `einstellungen-allgemein`, `einstellungen-kein-audio`
- `eingang-audio`, `eingang-midi`, `eingang-kein-audio`

Die Geräteliste in den Bildern ist die deines Rechners (Komplete Audio 6, Onboard, MIDI), fest vorgegeben, denn `ansicht` läuft ohne Audio-Gerät. Neu erzeugen: `cargo run --release -p osynth --example ansicht -- <ordner> <b> <h> <ppp> einstellungen-audio`.

## Offen und warum

- **Plugin-Zustände beim Beenden:** Der Weg ist derselbe wie bei Strg+S, mit echtem Plugin aber nicht automatisch getestet. Die Tests laufen ohne Plugins.
- **Close-Request auf dem echten Fenster unter KWin:** Ich habe kein Fenster geöffnet (Regel: keine echten Monitore). Geprüft ist es über die egui-Schnittstelle. Bitte einmal von Hand: siehe unten.
- **Puffer und Ein- und Ausstecken live:** Den Puffer habe ich nicht umgeschaltet, weil bei dir ein Stream lief. Ein- und Ausstecken ist nur über die reinen Funktionen geprüft.
- **Projektwechsel (Entscheidung 15) holt keine Plugin-Zustände,** bevor er „Automatisch vor Projektwechsel“ sichert. Ein Preset-Wechsel in Serum ohne Strg+S geht beim Wechsel verloren; beim Beenden nicht mehr. Ich habe es nicht angefasst, weil es nicht zu diesem Paket gehört. Vorschlag: denselben Ablauf wie beim Beenden nutzen.
- **Aufnahmeeingänge:** Die Zählung entsteht beim Verbinden. Stecken während einer Sitzung zusätzliche Geräte an, verschieben sich die Nummern der hinteren Geräte. Das Eingangsgerät bleibt vorne.

## Vertragsänderungen

**Engine:**

- `osynth_engine::MidiEin` hat ein neues Feld `quelle: u8`. Struct-Literale brauchen es jetzt; dazu gibt es `MidiEin::neu(offset, daten)`. Die Tests der Engine sind umgestellt.
- `Konfig.verkabelung` ist neu. `Konfig.eingaenge` heißt jetzt „Mindestanzahl“: Mit `eingaenge_verbinden` legt die Engine so viele an, wie das System hat, bis 16 (`MAX_EINGAENGE` 8 → 16).
- JACK-Ports: `midi_in` heißt jetzt `midi_in_1` … `midi_in_8`. Gespeicherte Verbindungen in qpwgraph zu `OSYNTH:midi_in` greifen nicht mehr.
- Neu: `Engine::geraete`, `verkabelung_setzen`, `puffer_setzen`, `osynth_engine::{Verkabelung, Geraete, GeraetePort, port_lesbar}`, `Pruefstand::midi_quellen_setzen`.

**Oberfläche:**

- `Taste::Beenden`, `Taste::Einstellungen`, `Aktion::Einstellungen(Option<Reiter>)`.
- `tasten::text` zeigt Pfeile als ↑ ↓ ← →, Backspace als „Rücktaste“, Escape als „Esc“.
- Neue Module: `beenden`, `eingangswahl`, `einstellungen`, `einstellungen_dialog`, `kuerzel`.
- `Sitzung::beim_beenden` (additiv).
- `App`: `darf_schliessen`, `einstellungen`, `einstellungen_dialog` (für Tests).

**Fremde Dateien, nur örtlich:**

- `geraete.rs`: Eingangsfeld und Menü. `kanal_kurz` gibt die Antwort des Feldes zurück. Paket R baut dort das Sidechain-Feld; die Stellen überschneiden sich nicht.
- `tasten.rs`: liest die Belegung, zwei neue Einträge.
- `kopf.rs`: Klick auf Abtastrate/Puffer, Menüeintrag.
- `aktion.rs`, `lib.rs`: je ein Eintrag.

## Fragen an Steven (mit Logic-Vorschlag)

1. **„Beenden“ im Menü:** Strg+Q und Fenster schließen gehen, ein Menüeintrag fehlt. Vorschlag (Logic: Programmmenü → Beenden): „OSYNTH beenden Strg+Q“ ganz unten im Projektmenü.
2. **Zählung der Eingänge:** Logic zeigt nur die Eingänge des gewählten Geräts. OSYNTH zeigt alle Geräte: zuerst das Eingangsgerät (Eingang 1–6, Komplete), dann weitere (Eingang 7–8, Onboard). Gruppiert ist im Menü nach Gerät. Vorschlag: so lassen, dann kannst du ohne Umstellen auch vom Onboard-Mikro aufnehmen.
3. **MIDI-Spur mit abgezogenem Keyboard:** Die Spur hört dann nichts, und das Feld zeigt „(fehlt)“. Logic verhält sich ähnlich. Alternative: automatisch auf „Alle“ zurückfallen.
4. **Kürzel:** Beim Umbelegen bekommt eine Aktion genau eine Taste (die Vorgabe „Löschen“ hat zwei: Entf und Rücktaste). Alt-Kombinationen nimmt OSYNTH nicht an. Logic erlaubt mehrere Tasten je Aktion. Vorschlag: reicht für jetzt.
5. **Puffer „Vorgabe von PipeWire“** wirkt erst beim nächsten Start. Alternative: sofort neu verbinden; dann starten aber die Plugins neu (rund 0,2 s Stille).
6. **Reiter „Allgemein“** zeigt nur Informationen. Vorschlag für später: „Neue Projekte in …“ wählbar machen.

## Testschritte für dich von Hand (leise anfangen)

1. **Leise:** Kopfhörer ab oder Systemlautstärke runter. `cargo build --release -p osynth -p osynth-plugin-worker`, dann `./target/release/osynth`.
2. **Einstellungen:** Klick auf „48 kHz · Puffer …“ oben → Reiter Audio. Ausgang zeigt „Komplete Audio 6 MK2 · 1–2“, Eingangsgerät „Wie Ausgang = Komplete Audio 6 MK2“. Puffergröße auf 256: Die Kopfzeile zeigt danach „Puffer 256“. Andere Programme am selben Gerät laufen dann auch mit 256, bis OSYNTH beendet ist.
3. **Kopfhörer:** Schalter im Dialog aus und wieder an. Die Zeile im Mixer-Feld „Ausgangsschutz“ folgt. OSYNTH beenden und neu starten: Der Zustand ist geblieben.
4. **Eingang:** Audiospur anlegen, R an, Reiter „Geräte“ → Feld „Eingang“: „Eingang 1–2“ ist Input 1/2 am Komplete. Leise ein Signal anlegen, I an: Du hörst den Eingang.
5. **MIDI:** MIDI-Spur, Feld „Eingang“ → „Komplete Audio 6 MK2 · MIDI 1“ und Kanal wählen. Ein Keyboard an einem anderen Port spielt die Spur dann nicht.
6. **Kürzel:** Strg+, → Kürzel → Metronom → Strg+M drücken. Dialog zu, Strg+M schaltet das Metronom. „Alle zurücksetzen“.
7. **Beenden:**
   - Etwas ändern (z. B. Tempo) und das Fenster mit ✕ schließen. Neu starten: keine Frage. Im Versionsmenü steht „Automatisch beim Beenden“ mit der Änderung.
   - Dasselbe mit Strg+Q.
   - Dasselbe im Terminal mit `kill <PID>`. Die PID zeigt `pgrep -n osynth`; bitte nur diese eine beenden, kein `pkill`.
