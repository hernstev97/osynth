# Arbeitsfluss, Paket B Bibliothek: Bericht

Branch `feat/osy-5-bibliothek`, Stand 30.11.2026. Der letzte Commit steht unten in „Abschluss“.

## Fertig

### OSY-19: Nicht-WAV-Samples wurden 4 s lang (Bug)

Zog man ein FLAC, MP3, OGG oder AIFF aus der Liste „Samples“ auf eine Spur, wurde der Clip immer 4 s lang. Die Länge wurde mit `hound` gelesen, und das kann nur WAV. Jetzt liest `sitzung::audio_dauer` die Länge über denselben Decoder wie der Import (symphonia). Steht die Länge im Kopf der Datei, gilt sie; sonst werden die Pakete gezählt, ohne zu dekodieren (MP3 ohne Xing-Kopf). `app.rs` ruft an der alten Stelle nur `sitzung.sample_dauer(..)` auf.

Die Testdateien entstehen ohne ffmpeg (`crates/osynth/src/testaudio.rs`): FLAC mit unkomprimierten Rahmen samt CRC und stille MP3-Rahmen ohne Längenangabe.

### OSY-5: Bibliothek (Entscheidung 28, Ansicht nach Entscheidung C „B Baum“)

**Unterbau** in `crates/osynth/src/bibliothek.rs`:

- Ort: `~/Musik/OSYNTH/Bibliothek/`, also neben den Projekten (`sitzung::standard_ordner`). Die Umgebungsvariable `OSYNTH_BIBLIOTHEK` überschreibt den Ort.
- Aufbau: `Samples/` mit den zehn vorgefertigten Ordnern und eigenen Ordnern, daneben `Plugins.json` für die Plugin-Ordner. Samples und Plugins liegen getrennt, wie die zwei Listen der Leiste. In Dolphin sieht man unter `Samples/` nur Audio-Ordner.
- **Warum die Plugin-Ordner in der Bibliothek stehen und nicht in `~/.config/osynth/`:** Die Sortierung sind Stevens Daten, keine Programmeinstellung. Wer die Bibliothek sichert oder auf einen anderen Rechner mitnimmt, hat sie dabei. Die Einträge nennen die Plugin-ID, nicht den Pfad. Sie gelten deshalb auch, wenn ein Plugin woanders installiert ist. Plugins selbst werden nie verschoben.
- Angelegt wird sie beim ersten Start. Fehlt ein vorgefertigter Ordner, kommt er wieder dazu. Gelöscht wird nie etwas, mit einer Ausnahme (siehe Frage 4).
- Kopieren: Die Datei wird erst in eine versteckte Datei geschrieben und dann umbenannt, es bleibt also nie eine halbe Datei liegen. Vorhandene Dateien werden nie überschrieben. Ist der Inhalt gleich, entsteht keine zweite Kopie. Sonst bekommt die Datei eine Nummer wie bei Clips: „Kick (01).wav“.
- Verschieben innerhalb der Bibliothek benutzt `rename`, die Datei wandert also auf der Platte.
- Eigene Ordner kann man anlegen („Neuer Ordner“, „Neuer Ordner (01)“) und umbenennen. Die vorgefertigten Ordner behalten ihren Namen.
- Plugin-Ordner: anlegen, umbenennen, Plugin einsortieren, zwischen Ordnern verschieben, aus einem Ordner nehmen.
- Projekte behalten ihre eigenen Kopien. Ein Test belegt, dass Umsortieren und Umbenennen in der Bibliothek kein Projekt bricht.

**Leiste** (`leiste.rs`) nach dem Entwurf `design/arbeitsfluss/bibliothek.html`, rechte Hälfte:

- Oben „Samples“ bzw. „Plugins“ mit „+ Ordner“ rechts, darunter die Suche.
- Abschnitt „Projekt“: ein aufklappbarer Eintrag mit dem Projektnamen und der Anzahl der Samples.
- Abschnitt „Bibliothek“: alle Ordner untereinander, jeder mit Dreieck, Ordnersymbol und Anzahl. Dateien stehen eingerückt darunter, mit Länge („1,2 s“). Die Längen liest ein Hintergrund-Thread.
- Ziehen auf einen Ordner: Das Ziel wird bernsteinfarben umrandet und zeigt „kopieren“ (Projekt-Sample oder Datei von außen) bzw. „verschieben“ (Datei der Bibliothek). Der Name des Samples hängt am Zeiger. Nach dem Ablegen klappt der Zielordner auf.
- Ablegen aus Dolphin auf einen Ordner kopiert nur dorthin und legt keinen Clip an.
- Ein Sample von außen direkt auf eine Spur ziehen importiert es wie bisher und legt zusätzlich eine Kopie in „Ablage“. Liegt die Datei schon in der Bibliothek, gibt es keine Kopie.
- Eine Datei aus der Bibliothek auf eine Spur ziehen importiert sie wie aus dem Dateimanager (neues Ziehgut `Ziehgut::Datei`).
- „+ Ordner“ legt einen Ordner an und öffnet gleich das Namensfeld (Logic). Rechtsklick auf einen Ordner bietet „Neuer Ordner darin“ und „Umbenennen“, Rechtsklick auf die Überschrift „Bibliothek“ bietet „Neuer Ordner“. Enter übernimmt den Namen, Esc bricht ab.
- Die Suche zeigt nur Treffer und klappt die betroffenen Ordner auf.
- Die Liste „Plugins“ hat dieselbe Form. Unter „Bibliothek“ stehen die Plugin-Ordner, unter „Alle Plugins“ die aufklappbaren Gruppen „Instrumente“ und „Effekte“. Ein Plugin auf einen Plugin-Ordner ziehen sortiert es ein („hinzufügen“); kommt es aus einem anderen Plugin-Ordner, wird es verschoben. Rechtsklick auf einen Eintrag: „Aus dem Ordner nehmen“. Einträge, deren Plugin fehlt, stehen grau mit „nicht gefunden“.
- Im normalen Start öffnet OSYNTH die Bibliothek immer. In Demo, Vorführung, Tests und Bildvorschau öffnet es sie nur, wenn `OSYNTH_BIBLIOTHEK` gesetzt ist. So legt kein Test und keine Vorschau etwas in der echten Bibliothek an (geprüft: `~/Musik/OSYNTH/Bibliothek` existiert nach allen Tests nicht).

### OSY-20: Samples vorhören

- **Engine** (`crates/osynth-engine/src/vorhoeren.rs`): neue Befehle `SampleVorhoeren { pfad, quell_tempo }`, `VorhoerenStopp` und `VorhoerPegel(dB)`. `Status.vorhoeren` meldet die Datei, die gerade lädt oder klingt.
  - Ein Hintergrund-Thread dekodiert (derselbe Decoder wie für Clips), rechnet auf die Engine-Rate um und dehnt bei Bedarf mit `osynth-stretch` ins Projekttempo. Der Modus wird wie beim Import vorgeschlagen. Ein neuer Auftrag bricht den laufenden ab.
  - Der Audio-Thread spielt nur aus dem fertigen Puffer, ohne Reservierung. Das Vorhören wird **hinter dem Master und vor dem Ausgangsschutz** gemischt; Schutz, Kopfhörer-Deckel und Ausgangspegel gelten also mit. Es läuft auch bei gestopptem Transport.
  - Ein ersetztes oder gestopptes Sample wird über einen Block ausgeblendet, damit nichts knackt. Puffer gehen als Müll an die Steuerung zurück und werden dort freigegeben.
  - Eine kaputte Datei erzeugt eine Fehlermeldung und keinen Ton.
- **Bedienung:** Ein Klick auf ein Sample in der Bibliothek oder im Projekt spielt es an, die Wellenform wird grün. Ein zweiter Klick hält es an, ein anderes Sample ersetzt das laufende. Die Leertaste steuert nur den Transport und lässt das Vorhören unberührt.
- **Fußzeile** wie im Entwurf: Schalter „im Projekttempo vorhören“ (Standard aus) und Lautstärke (Standard −12 dB). Die Lautstärke ändert sich durch Ziehen nach oben oder rechts und mit dem Mausrad, Doppelklick setzt sie auf −12 dB; Bereich −48 bis 0 dB.
- Im Projekttempo gilt zuerst das Originaltempo eines vorhandenen Clips mit demselben Sample, sonst der Tempo-Vorschlag des Imports (Name, Länge). Kurze Samples ohne Tempo spielen unverändert, wie bei Ableton. Wer den Schalter umlegt, während etwas klingt, hört es gleich neu angespielt.

## Wie getestet

`OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo test -p osynth -p osynth-engine`: alles grün. Die Variable ist nötig, weil der Worktree kein `third_party/` hat; sie liest die Stretch-Header aus der Hauptkopie.

- Unit-Tests `bibliothek.rs` (7): Anlegen ohne Löschen, Kopieren mit Konflikten (gleicher Inhalt, Nummern, keine halben Dateien, Pfade außerhalb abgelehnt), Ablage, Verschieben (Nummer, inhaltsgleiches Ziel, nur innerhalb), eigene Ordner, Plugin-Ordner, **Umsortieren bricht kein Projekt**.
- `sitzung::tests::dauer_flac_und_mp3`: FLAC ist samplegenau, MP3 ohne Längenangabe stimmt auf 0,05 s.
- Engine, `tests/vorhoeren.rs` (6, offline): Pegel −12 dB bei stehendem Transport, Lautstärke ändern, Stopp, Ende gemeldet, kaputte Datei; Ersetzen; Kopfhörer-Deckel wirkt mit; zu laute Datei (+12 dBFS) löst den Schutz aus und es wird still, NaN/Inf in einer Datei kommen nie an; im Projekttempo (2-s-Loop mit 120 BPM bei Projekttempo 60 klingt 4 s); **`assert_no_alloc`** über 3000 Blöcke mit Starten, Ersetzen, Dehnen, Pegel und Stopp: 0 Reservierungen.
- Engine-Unit-Tests in `vorhoeren.rs` (3): Ersetzen mit Überblendung, Stopp, **NaN an der Dekodierung vorbei eingelegt**: Der Schutz greift, am Ausgang kommt kein NaN an.
- Bedientests `crates/osynth/tests/bibliothek.rs` (4, echte App, simulierte Maus):
  - Von außen auf eine Spur: Clip plus Kopie in der Ablage. Projekt-Sample auf „Bass“ ziehen kopiert, Datei der Bibliothek auf „Synths“ ziehen verschiebt. Von außen auf „FX“ kopiert ohne Clip. Aus der Bibliothek auf eine Spur importiert ohne Ablage-Kopie.
  - Vorhören: an, ersetzen, aus; Lautstärke ziehen; Projekttempo-Schalter.
  - „+ Ordner“ mit Namensfeld, Umbenennen per Rechtsklick.
  - OSY-19: FLAC aus der Liste auf eine Spur ergibt einen Clip mit 1,3 s statt 4 s.
- Alle vorhandenen Tests laufen weiter (Bedienung, Startmarker, Etappe 1, Engine).

## Bilder

Ohne Fenster über das Beispiel `ansicht` erzeugt (neue Szenen `bibliothek`, `bibliothek-ziehen`, `bibliothek-plugins`; sie legen eine Bibliothek mit erzeugten Samples im Ausgabeordner an):

- `docs/bilder/arbeitsfluss/bibliothek/bibliothek-DP-2.png` (2259 × 1271 bei 1,7) und `…-HDMI-A-1.png` (1920 × 1080 bei 1,0): Projekt und Bibliothek, „Kicks“ offen, „Kick_808_Long.wav“ klingt (grün).
- `bibliothek-ziehen-*.png`: „Kick_Tight.wav“ wird auf „Bass“ gezogen, das Ziel ist bernsteinfarben umrandet und zeigt „verschieben“.
- `bibliothek-plugins-*.png`: Plugin-Ordner „Synths“ offen, darunter „Alle Plugins“.

## Offen

- **Sample-Sammlung:** Ob es schon eine Sammlung gibt, die die Bibliothek zeigen soll, ist offen. Wie verlangt habe ich weder gesucht noch etwas einsortiert.
- Kopieren läuft im Bild-Thread. Bei einzelnen Samples merkt man das nicht; Hunderte große Dateien auf einmal aus Dolphin können das Bild kurz anhalten. Bei Bedarf kommt das in einen Hintergrund-Thread mit Fortschritt.
- Die Wellen-Symbole in der Liste sind Symbole wie im Entwurf, keine echten Wellenformen.
- Vorhör-Lautstärke und Projekttempo-Schalter gelten nur für die laufende Sitzung. Gespeichert werden sie, sobald Paket E (Einstellungen) einen Ort dafür hat.
- Löschen aus der Bibliothek bietet die Leiste nicht an (siehe Frage 7).

## Vertragsänderungen (alle additiv)

- `osynth_engine::Befehl`: neu `SampleVorhoeren { pfad, quell_tempo }`, `VorhoerenStopp`, `VorhoerPegel(f64)`. `Status`: neu `vorhoeren: Option<PathBuf>`. Neu `osynth_engine::VORHOER_PEGEL_DB`.
- Intern in der Engine: `ZuKern::Vorhoeren`/`VorhoerPegel`, `Muell::Vorhoeren`, `Anzeige::vorhoer_fertig`. Im Kern: ein Feld, zwei Nachrichten-Zweige und ein Aufruf in `ausgang` vor `pruefen`. In der Steuerung: ein Feld, drei `befehl`-Zweige, das Abholen in `pflegen` und die Status-Zeile. Alles örtlich gehalten, für Paket R/K beim Zusammenführen leicht zu sehen.
- `osynth::aktion::Ziehgut::Datei(PathBuf)`. In `arrangement.rs` kommt dafür ein Zweig im Ablegen hinzu (8 Zeilen).
- `Leiste::liste(ui, rect, &Sitzung, &Status, extern_pos, aktionen)` statt `(…, &Projekt, …)`. Die Kopfzeile der Sample-Liste zeigt jetzt „+ Ordner“ statt „Importieren“ (wie im Entwurf); Import geht weiter über das Projektmenü und Strg+Umschalt+I.
- `sitzung`: neu `audio_dauer(pfad)` und `Sitzung::sample_dauer(s)`.
- `App`: neu `leiste()`, `leiste_mut()` und `extern_ablegen(pfade, pos)` (für Tests und Vorschau wie ein Wayland-Drop). In `dnd()` wird zuerst auf einen Bibliotheksordner geprüft, nach dem Import kommt die Ablage-Kopie dazu. Die Hilfsfunktionen stehen in einem eigenen `impl App`-Block am Ende von `app.rs`.
- Neue Module `bibliothek`, `testaudio` (Testhilfe, `#[doc(hidden)]`). Neu in der Engine: `vorhoeren`.

## Fragen an Steven

Wo ich Bediendetails ohne Vorlage entschieden habe, steht hier jeweils mein Vorschlag nach Logic bzw. Ableton. Er ist gebaut und lässt sich leicht ändern.

1. **Ablage auch beim Import über den Dateidialog?** Gebaut wie in Entscheidung 28: nur beim Ziehen von außen auf eine Spur. Vorschlag: auch beim Dialog-Import, dann sammelt die Ablage alles, was je in ein Projekt kam.
2. **Projekt-Eintrag zu Beginn zu- oder aufgeklappt?** Wie im Entwurf zugeklappt. Vorschlag: so lassen. OSYNTH merkt sich während der Sitzung, was offen ist.
3. **Vorhören während der Wiedergabe:** Es läuft weiter, wie bei Ableton, und Play hält es nicht an. Passt das?
4. **Verschieben auf eine inhaltsgleiche Datei:** Liegt im Zielordner schon dieselbe Datei (byteweise gleich), entfernt OSYNTH die Quelle, damit keine zweite Kopie entsteht. Das ist die einzige Stelle, an der OSYNTH in der Bibliothek etwas löscht. Vorschlag: so lassen. Wenn dir das zu riskant ist, bleiben dann eben beide liegen.
5. **Vorgefertigte Ordner** lassen sich nicht umbenennen (sonst kämen sie beim nächsten Start wieder dazu). In Ordnung?
6. **Vorhör-Lautstärke:** Wert-Feld zum Ziehen, −48 bis 0 dB, Doppelklick = −12 dB. Logic hat einen kleinen Schieber, Ableton einen Drehregler am Master. Vorschlag: Feld lassen, es passt zur Fußzeile im Entwurf.
7. **Löschen aus der Bibliothek:** Bisher nicht in der Leiste. Vorschlag: Rechtsklick „In den Papierkorb“ (freedesktop-Papierkorb, nie endgültig löschen) für Dateien und eigene Ordner, wie Logic.
8. **Ort der Plugin-Ordner:** `Bibliothek/Plugins.json` (Begründung oben). Einverstanden?

## Testschritte für Steven von Hand

**Ton: leise anfangen.** Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus (−12 dB Deckel) gilt auch fürs Vorhören, dazu kommen −12 dB Vorhör-Lautstärke.

1. `cargo build --release -p osynth -p osynth-plugin-worker`, dann `./target/release/osynth`. Danach muss es `~/Musik/OSYNTH/Bibliothek/Samples/` mit den zehn Ordnern geben.
2. Links auf „Samples“ klicken: „Projekt“ und „Bibliothek“ erscheinen, die Ordner sind noch leer.
3. Eine Audiodatei aus Dolphin auf das Arrangement ziehen: Es entsteht ein Clip, und die Datei liegt zusätzlich in „Ablage“ (Zahl 1, in Dolphin prüfen).
4. Eine Datei aus Dolphin auf den Ordner „Kicks“ in der Leiste ziehen: Der Ordner leuchtet bernsteinfarben mit „kopieren“, die Datei landet nur dort und es entsteht kein Clip. **Bitte ausprobieren, das echte Wayland-Ziehen konnte ich nicht testen.**
5. Dieselbe Datei noch einmal auf „Kicks“ ziehen: Meldung „liegt schon in Kicks“, keine zweite Kopie.
6. Im Projekt-Eintrag ein Sample auf „Bass“ ziehen (Hinweis „kopieren“), dann aus „Bass“ auf „Synths“ (Hinweis „verschieben“). In Dolphin nachsehen: Die Datei liegt jetzt in „Synths“, nicht mehr in „Bass“.
7. Ein Sample anklicken: Es klingt, die Welle wird grün. Noch einmal klicken: still. Ein anderes Sample anklicken: Es ersetzt das erste.
8. Einen Loop mit Tempo im Namen (z. B. `drums_120bpm.wav` aus `material/`) bei Projekttempo 100 vorhören, dann „im Projekttempo vorhören“ einschalten: Er spielt langsamer, ohne tiefer zu klingen.
9. „−12 dB“ unten rechts nach oben ziehen bzw. Doppelklick: Die Lautstärke ändert sich bzw. springt auf −12 dB zurück.
10. „+ Ordner“: Ein neuer Ordner erscheint mit Namensfeld. Namen tippen, Enter. Rechtsklick, „Umbenennen“: Das Feld kommt wieder.
11. „Plugins“: „+ Ordner“, dann Serum 2 aus „Instrumente“ auf den neuen Ordner ziehen (Hinweis „hinzufügen“). Serum bleibt in `~/.vst3`; nur `Bibliothek/Plugins.json` ändert sich.
12. Ein Projekt mit einem Sample aus der Bibliothek sichern, die Datei danach in der Bibliothek verschieben und das Projekt neu öffnen: Der Clip klingt weiter.

## Abschluss

Branch `feat/osy-5-bibliothek`, Commits „OSY-19: …“, „OSY-5: …“, „OSY-20: …“ und die Bedientests, zuletzt dieser Bericht.
