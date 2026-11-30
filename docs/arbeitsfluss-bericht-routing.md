# Arbeitsfluss, Paket R Routing: Bericht

Branch `feat/osy-1-sidechain`, Stand 30.11.2026. Die Commits beginnen mit „OSY-1“, „OSY-12“ oder „OSY-50“; der letzte ist der Commit dieses Berichts.

## Kurz

- **OSY-1 Sidechain:** fertig. Jedes Plugin mit Sidechain-Eingang zeigt oben im Gerät das Feld „Sidechain  Kick ⌄“. Man kann mehrere Spuren und Busse gleichzeitig wählen und je Quelle den Abgriff einstellen: vor den Effekten, vor dem Fader oder nach dem Fader. Das läuft bei CLAP und VST3. FabFilter Pro-C 3 über yabridge duckt im Test hörbar (offline gemessen).
- **OSY-12 Busse löschen:** fertig. „Bus löschen“ steht im Kontextmenü des Busnamens, dazu löscht Entf einen ausgewählten Bus. Was auf den Bus zeigt, fällt sauber zurück. Strg+Z holt alles zurück.
- **OSY-50 Master verdeckt Kanal:** fertig. Auf HDMI-A-1 passt das Demo-Projekt jetzt ganz in den Mixer. Wird gescrollt, steht nie ein halber Kanalzug am Master.

## OSY-1 Sidechain

### Bedienung (Entscheidung 25)

- Das Feld ist eine Zeile oben im Gerät, direkt unter der Kopfleiste, im Stil der Preset-Zeile aus Version F: „Sidechain“ in Grau, dann die Quelle, rechts ein Pfeil. Ohne Quelle steht dort „Keine“, bei mehreren Quellen „Kick + 2“.
- Ein Klick öffnet die Liste mit „Spuren“ und „Busse“. Ein Klick auf eine Quelle schaltet sie an (Haken in Bernstein) oder aus. Das Menü bleibt dabei offen, damit man mehrere Quellen wählen kann.
- Rechts neben jeder gewählten Quelle steht ihr Abgriff (z. B. „vor Fader ▸“). Das Untermenü bietet „vor den Effekten“, „vor dem Fader“ und „nach dem Fader“.
- Eine neue Quelle greift **vor dem Fader** ab. So funktioniert eine Geisterspur: Man schaltet die Kick stumm, die Sidechain hört sie trotzdem (wie „Post FX“ in Ableton).
- Quellen, die eine Schleife bilden würden, sind ausgegraut. Beim Überfahren steht der Grund da, z. B. „Würde eine Schleife bilden: ‚Bass‘ fließt in ‚Music Bus‘“. Der eigene Kanal ist ebenfalls gesperrt.
- Unten im Menü steht „Kein Sidechain“. Alle Änderungen lassen sich mit Strg+Z zurücknehmen.
- Plugins ohne Sidechain-Eingang zeigen das Feld nicht; siehe Frage 1. Hat ein Plugin schon Quellen, bleibt das Feld sichtbar, auch während es lädt oder nach einem Ladefehler. So sieht man die Quellen und kann sie entfernen.

### Was die Abgriffe bedeuten

| Abgriff | Stelle in der Quelle | Stumm/Solo der Quelle |
|---|---|---|
| vor den Effekten | Clips und Eingang; bei MIDI-Spuren hinter dem Instrument | wirken nicht |
| vor dem Fader (Standard) | hinter der Geräte-Kette, vor Fader und Pan | wirken nicht |
| nach dem Fader | hinter Fader, Pan und Stumm | wirken |

Mehrere Quellen werden summiert und gehen in den ersten Sidechain-Eingang des Plugins.

### Technik

- **Modell** (`osynth-modell`, nur additiv): `Plugin.sidechain: Vec<SidechainQuelle { kanal, abgriff }>` mit `#[serde(default, skip_serializing_if = "Vec::is_empty")]`. Ohne Sidechain bleibt `projekt.json` byte-gleich. Der Versionsvergleich nennt die Änderungen in Klartext: „Plugin ‚Pro-C 3‘ auf ‚Bass‘: Sidechain von ‚Kick‘ (vor dem Fader) hinzugefügt“, „… jetzt nach dem Fader“, „… entfernt“.
- **Gemeinsamer Speicher** (`osynth-ipc`): Neben-Busse sind allgemein angelegt, kein Sonderfall. Hinter dem Header liegt ein Kanal-Vorrat, standardmäßig 8 Kanäle. Beim Laden schreibt der Worker eine Liste von Neben-Eingängen und Neben-Ausgängen hinein (Kanalzahl, erster Vorrats-Kanal). Erst kommen die Eingänge, dann die Ausgänge. Ein Bit je Block zeigt, welche Neben-Eingänge die Engine gefüllt hat; alle anderen bekommt das Plugin als Stille. Multi-Out (OSY-34) nimmt denselben Weg: Der CLAP-Worker schreibt Neben-Ausgänge schon in den Vorrat, gelesen werden sie noch nicht.
- **Worker:**
  - CLAP: alle Ports außer dem Haupt-Port gelten als Neben-Busse.
  - VST3: Aux-Eingangsbusse werden jetzt aktiviert. Aux-Ausgänge bleiben aus, bis Multi-Out kommt.
  - Die Info-Antwort enthält `neben_eingaenge` und `neben_ausgaenge`.
- **Plugin-Host:** `PluginPlatz::anstossen_neben` füllt die Sidechain. Mono-Busse bekommen die Mitte aus L und R. `PluginPlatz::neben_eingaenge()` liefert die Kanalzahlen.
- **Engine:** Der Graph rechnet jetzt nach einem **Rechenplan in Ebenen**: längster Weg über Ausgänge, Sends und Sidechains. Spuren beginnen bei Ebene 0, Busse bei 1, der Master kommt zuletzt.
  - Ohne Sidechain ergibt das genau die alte Reihenfolge. Der Null-Test belegt, dass der Ausgang bitgleich zum Stand vor dem Umbau ist.
  - Ein Bus kann Quelle für eine Spur sein; das Signal kommt im selben Block an.
  - Je Quelle und Stelle gibt es einen Abgriff-Puffer, der beim Bau des Graphen reserviert wird.
  - Latenzausgleich: Kommt eine Quelle später an als das eigene Signal, wird das eigene Signal vor dem Gerät verzögert; frühere Quellen werden auf dieselbe Zeit verzögert. Der Rest des Graphen gleicht wie bisher aus.
  - Eine Sidechain-Kante, die eine Schleife schließen würde, verwirft die Engine mit der Meldung „Sidechain von „Drums“ für „Ducker“ auf „Kick“ ignoriert: würde eine Schleife bilden“.
  - `osynth_engine::sidechain_quellen(projekt, plugin_id)` liefert der Oberfläche die Liste samt Sperrgrund.
  - `Status::neben_eingaenge` meldet, welche Plugins einen Sidechain-Eingang haben.
- **Test-Plugin** `crates/osynth-testplugin` (CLAP, clack-plugin) enthält drei Plugins: „Sidechain durch“ (Ausgang = Sidechain), „Ducker“ (Haupt × (1 − |Sidechain|), ohne Sidechain bitgleich) und „Verzögerung 64“ (meldet 64 Samples Latenz).

## OSY-12 Busse löschen

- Ein Rechtsklick auf den Busnamen öffnet weiterhin Farbe, Umbenennen und Return-Bus (Entscheidung 7). Darunter steht jetzt „Bus löschen“.
- Entf löscht einen ausgewählten Bus, wenn der Mixer-Reiter den Fokus hat. Den Schalter dafür (`mixer::ENTF_LOESCHT_BUS`) kann man leicht ändern.
- Was auf den Bus zeigt, fällt zurück (`Projekt::bus_entfernen`): Ausgänge von Spuren und Bussen gehen auf den Master, Sends auf den Bus verschwinden, Sidechain-Quellen auf den Bus ebenso.
- Strg+Z stellt den Bus mit allen Verbindungen wieder her (Bedientest).
- Es gibt keine Rückfrage, siehe Frage 6.

## OSY-50 Master verdeckt Kanal

Ursache: Bei 1920 × 1080 war der Bereich der Kanalzüge 1196 Punkte breit, die 12 Züge des Demo-Projekts brauchen 1248. Im Ausgangszustand stand „Delay Return“ deshalb halb hinter dem Master (Bild „vorher“). Scrollen ging nur, wenn das Mausrad nicht über einem Regler lag; Regler verbrauchen das Mausrad.

Jetzt (`mixer::zuege_breite`):

1. Passen alle Kanalzüge, wenn die Felder „Lautheit“ und „Ausgangsschutz“ von 250 auf höchstens 220 Punkte schrumpfen, wird nicht gescrollt. Auf HDMI-A-1 ist das Demo-Projekt so ganz sichtbar.
2. Sonst umfasst der sichtbare Bereich ganze Kanalzüge, und der übrige Platz geht an die Felder. Am Master steht nie ein halber Zug; ganz nach rechts gescrollt ist der letzte Zug ganz sichtbar.

DP-2 (2259 × 1271 bei 1,7) war nicht betroffen, dort passt alles.

## Tests

Gemeinsamer Lauf (alle grün: 204 bestanden, 0 fehlgeschlagen):

```sh
cargo test -p osynth-modell -p osynth-engine -p osynth-ipc -p osynth-plugin-host -p osynth -p projektstand
cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"   # leer
```

Neue oder erweiterte Tests:

| Test | prüft |
|---|---|
| `osynth-engine/tests/bitgleich.rs` | Null-Test: Projekt ohne Sidechain (5 Spuren, 3 Busse in zwei Ebenen, Sends vor/nach Fader, Stumm, Pan, Latenzausgleich) ergibt dieselbe Prüfsumme wie Commit 7577f2f (dort mit derselben Datei ermittelt) |
| `osynth-engine/tests/sidechain.rs` | mit dem Test-Plugin in echten Plugin-Prozessen: Neben-Eingang gemeldet; Kick (stumm, vor dem Fader) duckt den Bass sample-genau; ohne Sidechain bitgleich; Abgriffe vor Effekten, vor Fader, nach Fader (Stumm/Solo); Summe zweier Quellen; Bus als Quelle einer Spur im selben Block; Latenzausgleich über den Sidechain-Weg für alle drei Abgriffe (64 Samples); Schleife abgelehnt mit Klartext, Sperrgrund in der Auswahl; 1500 Blöcke mit Graph-Wechseln unter `assert_no_alloc`: 0 Reservierungen |
| Gegenprobe | Sidechain im Kern absichtlich abgeklemmt: 4 der 7 Tests scheitern wie erwartet |
| `osynth-engine/tests/sidechain_vst3.rs` | **FabFilter Pro-C 3 (VST3 über yabridge)**: meldet einen Stereo-Sidechain; Parameter „Side Chain Input“ auf External, Schwelle −42 dB. Bass-Pegel im Kick 0,043 gegenüber 0,770 dazwischen; ohne Quelle kein Unterschied (0,834 / 0,834). Offline, nicht hörbar; ohne Pro-C 3 übersprungen |
| `osynth-ipc` | Aufteilen der Neben-Busse, Vorrat im Speicherblock, veralteter Worker scheitert laut |
| `osynth-modell` | JSON ohne Sidechain unverändert, Abgriff-Standard, `bus_entfernen` mit Rückfall |
| `projektstand/tests/m1.rs` | Klartext für Sidechain hinzugefügt, geändert, entfernt |
| `osynth/tests/sidechain.rs` | Bedientest mit simulierter Maus, echte App, Test-Plugin im eigenen Prozess: Feld öffnen, Kick wählen, Snare dazu, Abgriff auf „nach dem Fader“, gesperrte Quelle lässt sich nicht wählen, Snare aus, „Kein Sidechain“, Strg+Z |
| `osynth/tests/bus_loeschen.rs` | Rechtsklick → „Bus löschen“ mit Rückfall von Ausgängen, Sends, Sidechain; Entf und Strg+Z in der echten App |
| `osynth/tests/mixer_master.rs` | Demo-Projekt bei 1920 × 1080, 2259 × 1271 und 1500 × 1080: kein Kanalzug halb unter dem Master, ganz rechts „Delay Return“ ganz sichtbar. Gegenprobe mit der alten Rechnung scheitert genau am gemeldeten Fall |

## Bilder

Alle Bilder entstehen ohne Fenster über `ansicht`. Die Szenen `sidechain-zu`, `sidechain-offen` und `mixer-demo` sind neu; die Sidechain-Bilder zeigen Pro-C 3, echt geladen über yabridge.

- `docs/bilder/arbeitsfluss/routing/sidechain-zu-DP-2.png`, `…-HDMI-A-1.png`: Pro-C 3 hinter Serum 2 auf „Bass“, Feld „Sidechain  Kick“.
- `docs/bilder/arbeitsfluss/routing/sidechain-offen-DP-2.png`, `…-HDMI-A-1.png`: Menü offen. Kick (vor Fader) und Snare & Clap (nach Fader) sind gewählt, „Kick + 1“ steht im Feld. Bass, Music Bus, Hall Return und Delay Return sind gesperrt, weil Bass in sie fließt.
- `docs/bilder/arbeitsfluss/routing/mixer-master-vorher-HDMI-A-1.png` und `…-nachher-HDMI-A-1.png`, dazu dieselben für DP-2 (dort ohne Unterschied).

Neu erzeugen:

```sh
cargo build --release -p osynth-plugin-worker -p osynth-testplugin
cargo run --release -p osynth --example ansicht -- <ordner> 2259 1271 1.7 sidechain-offen
```

## Offen und warum

- **Multi-Out (OSY-34)** ist nicht gebaut, wie im Auftrag. Vorbereitet sind Neben-Ausgänge in IPC und Worker. Bei VST3 sind Aux-Ausgänge noch nicht aktiviert, und die Engine liest Neben-Ausgänge noch nicht.
- **Nur der erste Sidechain-Eingang** wird gefüllt. Plugins mit mehreren Neben-Eingängen sind selten; Modell und IPC könnten später einen Bus je Quelle tragen.
- **Instrument mit Sidechain** (z. B. ein Vocoder): Kommt die Quelle später als das Instrument, gleicht die Engine nur die früheren Quellen an. Noten lassen sich nicht nach hinten schieben.
- **Der Master ist keine Quelle**, wie in Logic.
- **Bei VST3 sind Aux-Eingänge jetzt immer aktiv**, auch ohne Quelle; sie bekommen dann Stille. Pro-C 3 bleibt so bitgleich zu „Internal“. Bei anderen Plugins habe ich das nicht einzeln geprüft.

## Vertragsänderungen

- **`osynth-ipc`:** Das Layout ändert sich: `Header` hat neue Felder, und der Speicherblock ist Header plus Vorrat. Deshalb **beide neu bauen** (`-p osynth -p osynth-plugin-worker`); ein alter Worker meldet sich laut. Neu sind:
  - `Shm::create_mit_vorrat`, `Shm::neben_kanal`, `neben_eingaenge`, `neben_ausgaenge`, `neben_beschreiben`
  - `NebenBus`, `MAX_NEBEN_BUSSE`, `NEBEN_VORRAT_STANDARD`, `block_groesse`, `neben_aufteilen`
- **`osynth-plugin-host`:** neu sind `PluginPlatz::anstossen_neben`, `neben_eingaenge` und `neben_ausgaenge`. `anstossen` bleibt unverändert.
- **`osynth-engine`:**
  - neu: `Status::neben_eingaenge`, `sidechain_quellen`, `SidechainWahl`, `Pruefstand::plugin_parameter`
  - intern: `Graph.plan` und `Graph.ebenen` (jetzt Bereiche in `plan`), `BauUmgebung.neben`
- **`osynth-modell`** (additiv): `Plugin.sidechain`, `SidechainQuelle`, `Abgriff`, `Projekt::bus_entfernen`, `Projekt::plugins`.
- **`osynth`:**
  - `App::einstellen` (für Tests und Bilder)
  - `mixer::bus_loeschen`, `ausgewaehlten_bus_loeschen`, `zuege_breite`, `ENTF_LOESCHT_BUS`
  - in `geraete`: Sidechain-Funktionen, `OHNE_NEBEN_EINGANG`
  - In `app.rs` kommt ein `match`-Zweig für Entf im Mixer dazu (vor dem allgemeinen Zweig für Tasten). Das ist die einzige Änderung in den Tasten von `app.rs`.
- **Neuer Crate `osynth-testplugin`:** Er fällt unter `crates/*` und gehört damit automatisch zum Workspace.

## Fragen an Steven (mit Vorschlag nach Logic)

1. **Plugins ohne Sidechain-Eingang:** Gebaut ist, dass sie kein Feld zeigen (wie Logic, ruhiger im Stil von Version F). Die Alternative wäre ein ausgegrautes Feld „Kein Sidechain-Eingang“; dafür reicht die Einstellung `geraete::OHNE_NEBEN_EINGANG = Gesperrt`. Mein Vorschlag: ausblenden.
2. **Standard-Abgriff einer neuen Quelle:** vor dem Fader, damit stumme Geisterspuren funktionieren. Mein Vorschlag: so lassen.
3. **Lage des Felds:** eine eigene Zeile oben im Gerät statt in der 30 Punkte hohen Kopfleiste, die mit Name, CPU und Fenster-Knopf voll ist. Logic hat das Menü im Kopf des Plugin-Fensters. Passt dir die Zeile?
4. **Menü bleibt offen** nach jedem Klick, damit man mehrere Quellen wählen kann. Logic schließt nach jeder Wahl. Mein Vorschlag: offen lassen.
5. **Stumm und Solo:** wirken nur auf „nach dem Fader“. Mein Vorschlag: so lassen, wie Ableton.
6. **Bus löschen ohne Rückfrage**, mit Strg+Z, wie Logic beim Löschen von Kanälen. Zusätzlich löscht Entf einen ausgewählten Bus im Mixer. Soll Entf das tun, oder nur das Kontextmenü?
7. **Mixer auf HDMI-A-1:** Die Felder Lautheit und Ausgangsschutz werden etwas schmaler (220 statt 250 Punkte), damit alle Kanalzüge ohne Scrollen passen. Ist dir das recht, oder soll lieber gescrollt werden?

## Testschritte für Steven von Hand (leise anfangen)

1. Beide bauen: `cargo build --release -p osynth -p osynth-plugin-worker`. Das ist nötig, weil der gemeinsame Speicher ein neues Layout hat.
2. **Leise anfangen:** Kopfhörer ab oder Systemlautstärke runter, der Kopfhörer-Modus bleibt an. Dann `osynth` starten.
3. Eine Spur „Kick“ mit einem Kick-Loop anlegen und eine Spur „Bass“ mit einem Bass-Loop oder Serum 2.
4. Auf „Bass“ Pro-C 3 einfügen (Reiter „Geräte“, „+“). Nach dem Laden erscheint im Gerät die Zeile „Sidechain  Keine“.
5. Die Zeile anklicken, „Kick“ wählen; das Feld zeigt „Sidechain  Kick“. Im Pro-C-Fenster „Side Chain Input“ auf External stellen.
6. Play: Der Bass duckt auf die Kick. Kick stumm schalten: Der Bass duckt weiter (vor dem Fader). Abgriff auf „nach dem Fader“ stellen: Mit stummer Kick duckt nichts mehr.
7. Einen Bus anlegen, eine Spur darauf leiten, mit Rechtsklick auf den Busnamen „Bus löschen“ wählen. Die Spur geht auf den Master; Strg+Z holt den Bus zurück.
8. Den Mixer auf HDMI-A-1 öffnen: Alle Kanalzüge inklusive „Delay Return“ sind ganz sichtbar, der Master verdeckt nichts.
