# Automation und Steps, Paket S (Step-Sequencer): Bericht

Stand 01.12.2026. Branch `feat/osy-26-steps` (vom Stand `4789cf6`), nicht nach main gemergt. Den letzten Commit zeigt `git log -1` auf dem Branch; dieser Bericht ist der letzte.

## Kurz

OSY-26 ist gebaut, so wie Steven es am 30.11. entschieden hat (Entscheidungen 35 und 38): Muster-Clips liegen auf der Spur wie Logics Pattern-Regionen, Doppelklick öffnet unten im Reiter „Editor“ den Step-Sequencer im FL-Stil, und OSYNTH hat ein eingebautes Drum-Kit. Auf Spuren mit Plugin-Instrument sind die Zeilen Noten für das Plugin.

Wiedergabe und WAV-Export sind bitgleich, auch nach Sichern, Schließen und Neu-Öffnen. Die Samples des Drum-Kits liegen als eigene Kopie im Projekt. Der Audio-Thread reserviert nichts.

Ich habe nichts hörbar abgespielt. Was ich nicht geprüft habe, steht unter „Offen“.

## Was fertig ist

### Modell (`crates/osynth-modell/src/muster.rs`)

- Ein Muster hat Zeilen. Je Zeile: Steps mit Anschlag, Name, Ton, Farbe, Stumm, Solo, Lautstärke. Je Muster: Schrittweite (1/8, 1/16, 1/32, 1/8 T, 1/16 T), Länge in Steps (1 bis 256, also auch über einen Takt hinaus) und Swing.
- Die Muster gehören dem Projekt (`Projekt::muster`). Ein Muster-Clip (`ClipInhalt::Muster`) trägt nur die ID seines Musters. Derselbe Clip mehrfach ist deshalb dasselbe Muster, „Eigenständig machen“ (`Projekt::muster_eigenstaendig`) trennt eine Kopie ab.
- `Muster::noten()` ist die eine reine Funktion Muster → Noten, mit Swing und Anschlag. Engine, Export, die Vorschau im Clip und das Kleben benutzen sie, der Drummer kann sie ebenso benutzen.
- Das Drum-Kit sitzt an der Spur: `Spur::drumkit: Option<DrumKit>`. Jeder Klang hat ein Sample aus dem Projekt, Ton, Lautstärke, Pan, Tonhöhe in Halbtönen und Choke-Gruppe. Die bestehende Geräte-Kette (`Kanal::geraete: Vec<Plugin>`) bleibt, wie sie ist.
- Ein Plugin-Instrument auf der Spur geht vor. Das Kit bleibt dann im Projekt liegen und klingt wieder, sobald das Plugin weg ist (`Spur::drumkit_aktiv`).
- Alle neuen Felder schreibt OSYNTH nur, wenn sie benutzt sind. Ein Projekt ohne Muster und ohne Kit bleibt beim Speichern bytegleich (Test).
- Ein Muster-Clip wiederholt sein Muster über seine ganze Länge. Dafür trägt er im vorhandenen Feld `Clip::schleife` die Länge des Musters und den Versatz. `Projekt::muster_clips_abgleichen` hält das Feld passend, die App ruft es nach jedem Bild auf. So gelten Verschieben, Kürzen, Loop-Griff, Teilen, Kopieren und Marquee ohne Sonderweg.
- Swing zählt wie im Drummer-Kern: 0 % ist gerade, 100 % ist triolisch (jeder zweite Step liegt bei zwei Dritteln statt bei der Hälfte des Paars). Bei Triolen-Schrittweiten wirkt er nicht. Er verschiebt jeden zweiten Step der eingestellten Schrittweite, bei 1/32 also die 32stel.

### Engine

- Muster-Clips spielen wie MIDI-Clips. `ClipListe::aus_spur` rollt die Noten jedes Durchgangs aus, jede Note endet spätestens an der Grenze ihres Durchgangs. Ändert sich ein Muster, bekommen die betroffenen Spuren neue Clip-Listen, ohne Neuaufbau des Graphen.
- Das Drum-Kit (`crates/osynth-engine/src/drumkit.rs`) ist das erste native Instrument. Es bekommt die Ereignisse der Spur (Clips, Vorhör-Noten, Keyboard) und schreibt vor der Geräte-Kette in den Puffer der Spur. Effekte, Fader, Sends und Sidechain-Abgriffe wirken wie bei jedem Instrument.
- 32 Stimmen je Kit, fest angelegt. Samples sind One-Shots: Note-Aus beendet nichts.
- Neuanschlag desselben Klangs und ein Anschlag in derselben Choke-Gruppe blenden die klingende Stimme in 4 ms aus. „Hat zu“ schneidet so „Hat offen“ ab; Hi-Hats bekommen die Choke-Gruppe 1 beim Anlegen von selbst.
- Stop und Springen blenden alle Klänge in 12 ms aus. Am Cycle-Sprung klingen sie aus.
- Pegel = (Anschlag / 127)². Tonhöhe wie ein Sampler (höher ist kürzer), kubisch interpoliert; ohne Tonhöhenänderung liest das Kit das Sample unverändert.
- Lautstärke, Pan, Tonhöhe und neue Klänge gehen ohne Neuaufbau an den Audio-Thread. Klingende Stimmen laufen weiter, die Lautstärke gleitet über einen Block.
- Die Samples des Kits lädt derselbe Hintergrund-Zwischenspeicher wie die Audioclips. Bis ein Sample geladen ist, bleibt sein Klang still.
- Schläge und Samples rechnet nur die vorhandene `Zeitachse` um. Das Kit kennt kein Tempo.

### Oberfläche

- **Leiste „Steps“** (links, `steps_leiste.rs`): die Muster des Projekts mit Name und Spur, dazu „+ Leeres Muster“. Ziehen auf eine MIDI-Spur legt einen Clip an, unter die Spuren eine neue Spur „Drums“ mit Drum-Kit. Doppelklick öffnet den ersten Clip des Musters, Rechtsklick: umbenennen, duplizieren, löschen.
- **Stift**: Auf einer Spur mit Drum-Kit zeichnet er ein leeres Muster (ein Takt, Zeilen für alle Klänge des Kits). Auf anderen MIDI-Spuren zeichnet er ein Muster, solange die Leiste „Steps“ offen ist, sonst wie bisher einen MIDI-Clip.
- **„+“ über den Spurköpfen** hat den neuen Eintrag „Spur mit Drum-Kit“. Der Spurkopf zeigt „Drum-Kit“ dort, wo sonst der Plugin-Name steht.
- **Clip im Arrangement**: zeigt die Steps je Zeile als kurze Striche, in jedem Durchgang. Im Kontextmenü steht „Eigenständig machen“.
- **Step-Sequencer** (`steps.rs`, Maße und Farben nach `design/automation-steps/steps.html`):
  - Zeilen mit Farbpunkt, Name, M, S, Regler und Step-Knöpfen in Vierergruppen, jede zweite Gruppe etwas heller. Bei Triolen sind es Dreiergruppen.
  - Klick setzt oder löscht einen Step. Ziehen malt; der erste Step bestimmt, ob gesetzt oder gelöscht wird, und das Malen bleibt in seiner Zeile. Die rechte Maustaste löscht (FL).
  - Leiste: Schritt, Länge (Menü mit üblichen Werten, „Ein Step mehr/weniger“, senkrecht ziehen), Swing (ziehen, Doppelklick = 0 %), „Anschlag“.
  - „Anschlag“ blendet unter den Zeilen den Anschlag der gewählten Zeile als Balken ein (FL: Graph-Editor). Ziehen ändert, schnelles Ziehen ergibt eine Linie über mehrere Steps. Leise Steps sind auch im Raster blasser.
  - Zeilenname: Klick wählt die Zeile und spielt den Klang über das Vorhören an (also durch Ausgangsschutz und Kopfhörer-Deckel, mit der Vorhör-Lautstärke). Doppelklick benennt um, senkrecht ziehen sortiert um.
  - Rechtsklick auf den Namen: umbenennen, duplizieren, löschen, jeden 2./4./8. Step füllen, nach links und rechts schieben (im Kreis), leeren; dazu Pan, Tonhöhe und Choke-Gruppe des Klangs bzw. auf Plugin-Spuren der Ton der Zeile. Das Menü bleibt offen, bis man daneben klickt.
  - „+ Zeile“: auf Spuren mit Kit ein Menü mit den Klängen, die im Muster noch fehlen; auf Plugin-Spuren eine weitere Note.
  - Ein Sample aus der Leiste „Samples“ (Projekt oder Bibliothek) oder von außen auf den Editor ziehen legt den Klang im Kit und eine Zeile an. Der Editor ist dabei bernsteinfarben umrandet und nennt das Sample.
  - Der laufende Step leuchtet bei Wiedergabe, egal welcher Clip des Musters gerade spielt.
  - Tasten mit Fokus im Step-Sequencer: Entf leert die gewählte Zeile (und löscht nicht den Clip), Strg+C/X/V kopieren ihre Steps, ↑/↓ wählen die Zeile, ←/→ schieben sie.
- **Rückgängig** läuft für alles über den vorhandenen Verlauf: Jede Geste ist ein Schritt.
- **Versionsvergleich** (`projektstand/src/vergleich_muster.rs`): „Muster ‚Beat A‘: ‚Kick‘ geändert (5 statt 4 Steps)“, dazu Schrittweite, Länge, Swing, Zeilen neu und gelöscht, Stumm, Solo; beim Kit Klänge neu und gelöscht, Sample ersetzt, Lautstärke, Pan, Tonhöhe, Choke-Gruppe; beim Clip „spielt jetzt Muster ‚Beat A 2‘“.

## Öffentliche Stellen für den Drummer (OSY-27)

**Muster von außen schreiben** (`osynth_modell`):

```rust
let mut m = Muster::neu("Beat A");              // 16 Steps in 1/16, ohne Zeilen
m.schritt = Schrittweite::Sechzehntel;
m.laenge = 32;
m.swing = 0.2;                                   // 0 = gerade, 1 = triolisch (wie im Drummer)
m.zeilen_aus_kit(&kit);                          // je Klang des Kits eine Zeile, oder:
let z = m.zeile_hinzufuegen("Kick", 36, 0);      // Name, Ton, Farbe → ID der Zeile
m.zeile_mut(&z).unwrap().setzen(4, Some(110));   // Step 4 mit Anschlag 110; None löscht
m.zeile_fuer_ton(36);                            // Zeile zu einem Ton finden

projekt.muster_setzen(m);                        // ersetzt das Muster mit derselben ID, sonst neu
projekt.muster_clip_anlegen(spur_index, &id, position, laenge);   // → ID des Clips
```

`muster_setzen` ordnet und begrenzt die Werte und zieht die Clips nach. Der Drummer kann bei jeder Bewegung dasselbe Muster mit derselben ID neu setzen; alle Clips darauf spielen sofort das neue.

**Drum-Kit mit Samples befüllen:**

```rust
// mit Datei: Sample kommt als eigene Kopie ins Projekt, Klang ins Kit der Spur
sitzung.kit_klang_importieren(spur_id, &datei, "Kick", Some(36))?;   // → Ton
sitzung.kit_klang_importieren(spur_id, &datei, "Hat zu", None)?;     // Ton nach dem Namen

// ohne Datei, wenn das Sample schon im Projekt liegt
let kit = projekt.spur_mut(id).unwrap().drumkit_mut().unwrap();      // legt das Kit bei Bedarf an
kit.klang_setzen(Klang::neu("Kick", 36, sample_verweis));            // ersetzt den Klang auf dem Ton
kit.klang_mut(36).unwrap().lautstaerke_db = -3.0;                    // dazu pan, halbtoene, choke
```

`Sitzung::kit_klang_importieren` steht in `crates/osynth/src/steps.rs`. Die Werks-Klänge des Drummers müssen als Datei vorliegen, weil `Sitzung::sample_importieren` einen Pfad nimmt; eine Temp-Datei reicht.

**Für den Drummer-Clip (Entscheidung 37):**

- Ein Drummer-Clip soll ein Muster-Clip mit eingeschaltetem Drummer sein. `MusterClip` hat heute nur das Feld `muster`; ein weiteres Feld mit `#[serde(default, skip_serializing_if …)]` passt dazu.
- `StepEditor::zeichnen(ui, rect, daten, clip_id)` füllt das Rechteck, das man ihm gibt. Für „Feld und Regler links, Steps rechts“ gibt das nächste Paket ihm den rechten Teil. `StepEditor::kopfleiste` zeichnet die Leiste.
- Nützlich aus `osynth::steps`: `drum_spur_anlegen`, `leeres_muster`, `muster_ablegen`, `klang_als_zeile`, `laufender_step`.
- Swing wirkt auf jeden zweiten Step der Schrittweite. Der Hinweis aus dem Drummer-Bericht gilt also: Bei 1/32 (Trap) würden die 32stel swingen, Swing 0 ist dort richtig.

## Wie getestet

Der Worktree hat kein `third_party/`. Gebaut habe ich mit `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party` (nur gelesen).

```sh
cargo build -p osynth -p osynth-plugin-worker
cargo test -p osynth-modell
cargo test -p osynth-engine
cargo test -p projektstand
cargo test -p osynth
cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"    # leer
```

Alle vier Läufe enden mit Exit 0, die Zahlen stehen in der Tabelle am Ende dieses Abschnitts. `cargo tree … | grep` gibt nichts aus.

Neue Tests:

| Wo | Test | prüft |
|---|---|---|
| Modell `muster.rs` (11) | `muster_zu_noten_gerade`, `swing_verschiebt_jeden_zweiten_step`, `stumm_solo_und_zeilenpegel` | die reine Funktion Muster → Noten |
| | `clip_wiederholt_das_muster`, `eigenstaendig_machen_und_entfernen` | Durchgänge, Versatz, Abgleich, Kopie des Musters |
| | `felder_additiv_und_rundlauf` | Projekt ohne Muster bytegleich, mit Muster Rundlauf |
| | `kit_klang_vorschlag_und_setzen`, `drumkit_nur_ohne_plugin_instrument` und weitere | Kit, Vorschlag für Ton und Choke, Befüllen von außen |
| Engine `drumkit.rs` (8) | Anschlag, Neuanschlag, Choke, Stopp, Pan/Tonhöhe/Lautstärke, neue Definition, Stimmen | das Kit allein, Sample für Sample |
| Engine `clips.rs` | `muster_clip_wird_zu_noten` | Durchgänge, Grenze mitten im Block (erst Aus, dann An), Versatz, gleich viele An wie Aus |
| Engine `tests/steps.rs` (9) | `steps_liegen_auf_dem_berechneten_sample` | jeder Anschlag auf `round(schlag · spb)`, bei 120, 133 und 87,5 BPM, Blockgrößen 64/256/777/4096 ergeben dasselbe |
| | `swing_schrittweite_und_versatz` | Swing 50 % = 1000 Samples, 100 % = Triole (8000), Achteltriolen, 1/32 mit Versatz über die Grenze |
| | `kit_pegel_pan_tonhoehe` | Anschlag, −6,00 dB nachgemessen, Pan (Stereo und Mono), +12 und +7 Halbtöne über die Frequenz |
| | `choke_und_neuanschlag_ohne_knacken` | Hat zu schneidet Hat offen in 4 ms ab, kein Sprung außer dem Einsatz |
| | `stop_cycle_springen_nichts_haengt` | Stop mitten im Klang: nach 12 ms still, ohne Knacken; Cycle; Springen; Muster ändern während der Wiedergabe |
| | `samples_kommen_spaeter_und_kit_ohne_instrument` | Start vor dem Laden, neuer Klang ohne Neustart, Kit weg und wieder da |
| | `export_bitgleich_mit_wiedergabe` | WAV-Export gegen die Wiedergabe, Sample für Sample gleich (Blöcke 256 und 1000), auch für einen Bereich ab Schlag 12 |
| | `echtzeit_ohne_reservierung` | 4000 Blöcke unter `assert_no_alloc` mit Änderungen an Muster und Kit, Cycle, Stop, Springen: 0 Reservierungen |
| | `muster_spielt_plugin_instrument` | echtes Serum 2: Zeilen sind Noten für das Plugin, das Kit schweigt daneben |
| App `steps.rs` (9 Unit-Tests) | Lage der Steps, Stift, Zeilen der Spur, Ablegen, Sample als Zeile, Muster-Clip wie jeder Clip (kürzen, links kürzen, Loop-Griff, teilen, kopieren, kleben) | Logik ohne Bild |
| App `tests/steps.rs` (3 Bedientests) | `stift_doppelklick_sample_ziehen_steps_malen` | echte App: „Spur mit Drum-Kit“, Stift, Doppelklick, Sample aus der Bibliothek und von außen in den Editor, Steps setzen, malen, löschen, rechte Maustaste, Strg+Z, M und S, Abspielen (Pegel der Spur, laufender Step) |
| | `muster_aus_der_leiste_ins_arrangement` | „+ Leeres Muster“, Muster unter die Spuren und auf eine Spur ziehen, „Eigenständig machen“, Stift mit offener Leiste, Schere |
| | `leiste_anschlag_und_zeilenmenue` | Länge, Swing, Schrittweite, Zeilenmenü, Umsortieren, Umbenennen, Anschlag-Bereich, Regler, Anhören, Entf |
| App `tests/steps_neustart.rs` (2) | `speichern_schliessen_oeffnen_klingt_gleich` | sichern, Quelldateien löschen, Sitzung schließen, neu öffnen: Projekt bytegleich, Samples des Kits im Projekt, Export und Wiedergabe gleich dem Export von vorher |
| | `projekt_ohne_muster_bleibt_wie_es_war` | keine neuen Felder in der Datei, Öffnen und Sichern ändert nichts |
| `projektstand/tests/muster.rs` (4) | Klartext für Muster, Zeilen, Clips, Kit; Samples des Kits im Projektspeicher | |

Gegenproben: Ich habe drei Stellen kurz kaputt gemacht und wieder hergestellt. Ohne das Ausblenden beim Stop scheitert `stop_cycle_springen_nichts_haengt`, ohne das Nachsenden bei geändertem Muster scheitern zwei Tests, ohne Choke scheitert `choke_und_neuanschlag_ohne_knacken`.

Ergebnis des Abschlusslaufs:

| Crate | Testprogramme | bestanden | fehlgeschlagen | ignoriert |
|---|---|---|---|---|
| `osynth-modell` | 2 | 22 | 0 | 0 |
| `osynth-engine` | 24 | 127 | 0 | 1 |
| `projektstand` | 6 | 30 | 0 | 0 |
| `osynth` | 34 | 246 | 0 | 0 |
| zusammen | 66 | 425 | 0 | 1 |

Der eine ignorierte Engine-Test ist `jack_geraete` (nur von Hand, gab es schon).

## Bilder

Über das Beispiel `ansicht` (neue Szenen in `crates/osynth/examples/ansicht_teile/steps.rs`), je für DP-2 (2259 × 1271 bei 1,7) und HDMI-A-1 (1920 × 1080 bei 1,0), unter `docs/bilder/automation-steps/steps/`:

| Datei | zeigt |
|---|---|
| `steps-DP-2.png`, `steps-HDMI-A-1.png` | wie der Entwurf: Leiste „Steps“, Drums mit vier Muster-Clips, Step-Sequencer mit „Beat A“ |
| `steps-anschlag-*.png` | Anschlag-Bereich offen, Zeile „Rim“ gewählt, Wiedergabe läuft (laufender Step hell) |
| `steps-ziehen-*.png` | ein Sample wird in den Step-Sequencer gezogen |
| `steps-menue-*.png` | Rechtsklick-Menü einer Zeile |
| `steps-leer-*.png` | neues Muster ohne Zeilen |
| `steps-lang-*.png` | 32 Steps mit Swing |
| `steps-drei-regler-*.png` | Alternative zu Frage 2: Lautstärke, Pan und Tonhöhe als drei Regler je Zeile |

```sh
cargo run --release -p osynth --example ansicht -- <ordner> 2259 1271 1.7 steps
cargo run --release -p osynth --example ansicht -- <ordner> 1920 1080 1.0 steps-anschlag
```

Ich habe alle Bilder angesehen. Nachgebessert habe ich die Breite des Zeilenmenüs (es war mehr als doppelt so breit wie gedacht), den Einzug des Hinweistexts in der Leiste und den Grund der gewählten Zeile, auf dem die leeren Step-Knöpfe kaum zu sehen waren.

## Offen

- **Echtes Ziehen aus Dolphin** in den Step-Sequencer habe ich nicht geprüft. Der Test geht über `App::extern_ablegen`, denselben Weg, den der Wayland-Drop nimmt.
- **Nichts hörbar geprüft.** Alle Klangbelege sind offline gemessen.
- **Plugin-Spur in der Oberfläche:** Dass Zeilen Noten für Serum 2 sind, belegt ein Engine-Test mit echtem Serum 2. Einen Bedientest und ein Bild mit geladenem Plugin gibt es nicht.
- **Muster ohne Clip** lässt sich nicht bearbeiten. Man muss es erst auf eine Spur ziehen.
- **Je Step gibt es nur den Anschlag.** FLs Graph-Editor kennt auch Pan und Tonhöhe je Step.
- **Notenlänge** ist immer ein Step. Für Drums ist das egal, für einen Bass in Serum fehlt eine Länge je Step oder je Zeile.
- **Drum-Kit:** keine Hüllkurve und kein Start- oder Endpunkt je Klang. Hochstimmen filtert nicht (wie ein einfacher Sampler, bei starkem Hochstimmen kann es spiegeln). Mehr als 32 gleichzeitige Stimmen verdrängen die älteste ohne Blende.
- **Sample auf eine vorhandene Zeile ziehen** legt eine neue Zeile an, statt das Sample zu ersetzen. Ersetzen geht nur über `DrumKit::klang_setzen`.
- **Anhören über den Zeilennamen** spielt das Sample, wie es ist, ohne Tonhöhe, Pan und Lautstärke des Klangs (siehe Frage 6).
- **Laufender Step** rechnet ohne Swing: Ein verzögerter Step leuchtet einen Augenblick zu früh.
- **Tasten im Step-Sequencer:** Entf ist durch die echte App geprüft. Strg+C/X/V, ↑/↓ und ←/→ sind gebaut, haben aber keinen Bedientest.
- **Esc** schließt das Zeilenmenü nicht, weil `tasten.rs` Esc vorher abholt (wie beim Quantisieren-Feld der Pianoroll). Ein Klick daneben schließt es.
- **Die Liste „Steps“** hat keine Suche und keine Ordner.
- `cargo clippy` habe ich nicht laufen lassen.

## Hinweise zum Zusammenführen

- **`ClipInhalt::Muster` ist eine neue Variante.** Jedes `match` über `ClipInhalt` ohne `_`-Zweig in den anderen Paketen braucht einen Zweig; der Compiler meldet jede Stelle. In meinem Stand waren es sieben: Engine `clips.rs`, `arrangement.rs` (Clip zeichnen), `bearbeiten.rs` (zweimal), `pianoroll.rs`, `werkzeuge.rs` (Kleben), `projektstand/tests/szenario.rs`.
- **Struct-Literale:** `Projekt { … }` braucht `muster: Vec::new()`, `Spur { … }` braucht `drumkit: None` (angepasst: `Projekt::neu`, `spur_hinzufuegen`, `projektstand/src/format.rs`).
- **Paket C (auf main):** `MidiClip` hat dort das Feld `regler`. Meine Literale stehen deshalb mit `..Default::default()`. Beim Kleben werden Muster-Clips zu MIDI-Clips; falls Paket C das Kleben erweitert hat, bitte den Zweig `ClipInhalt::Midi(_) | ClipInhalt::Muster(_)` in `werkzeuge.rs` ansehen.
- **Paket Z (Tempo):** Die Engine rechnet Muster nur über `Zeitachse`. In der Oberfläche benutzen `steps::laenge_text` und `steps::leeres_muster` `Taktart::schlaege_pro_takt()` für „1 Takt“ und für die Länge eines neuen Musters. Mit Taktartwechseln müssten sie die Taktart an der Stelle des Clips nehmen.
- **`Projekt::samples()`** liefert jetzt auch die Samples der Kits. `projektstand` (Sichern, Prüfen) und die Liste „Projekt“ in der Leiste „Samples“ bekommen sie dadurch von selbst.
- **Demo-Ordner:** Den Hinweis zu `OSYNTH_DEMO_ORDNER` habe ich gelesen und die Änderung nicht übernommen. Meine neuen Tests benutzen `Start::Vorfuehrung` mit Temp-Ordnern.

## Vertragsänderungen

Alles additiv, nichts umbenannt.

**`osynth-modell`**
- neu: Modul `muster` mit `Muster`, `Zeile`, `Step`, `Schrittweite`, `MusterClip`, `DrumKit`, `Klang`, `klang_vorschlag`, `clip_schleife`, `clip_abschnitte`, `anschlag_mit_pegel`
- neu: `Projekt::muster`, `Spur::drumkit`, `ClipInhalt::Muster`
- neu an `Projekt`: `muster`, `muster_mut`, `muster_von`, `muster_setzen`, `muster_anlegen`, `muster_name_frei`, `muster_clip_anlegen`, `muster_eigenstaendig`, `muster_entfernen`, `muster_clips`, `muster_spuren`, `muster_clips_abgleichen`, `clip_noten`
- neu an `Spur`: `drumkit_aktiv`, `drumkit_mut`, `plugin_instrument`
- geändert: `Projekt::samples()` liefert auch die Samples der Drum-Kits

**`osynth-engine`** (öffentliche Schnittstelle unverändert, kein neuer `Befehl`, kein neues `Ereignis`)
- intern: Modul `drumkit`; `ClipListe::aus_spur` hat den neuen Parameter `muster: &[Muster]`; `BauUmgebung::kit`; `RtKanal::kit`; `ZuKern::Kit`, `Muell::Kit`; `Kern::kit_stopp`; ein weiteres Feld im Tupel von `Struktur::spuren`
- `osynth-ipc` ist unberührt, keine neue Version.

**`osynth`**
- neue Module `steps`, `steps_leiste`, `app/steps_app.rs`
- `Aktion::Steps(StepsAktion)`, `Ziehgut::Muster(Option<String>)`, `leiste::Liste::Steps`, `Leiste::steps`
- `Arrangement::stift_muster`; `App::steps()`, `steps_mut()`, `editor_oeffnen()`
- `Sitzung::kit_klang_importieren` (steht in `steps.rs`)
- `spurkopf::instrument_name` liefert „Drum-Kit“ für Spuren, deren Kit spielt
- `bearbeiten`: `passt` lässt Muster-Clips auf MIDI-Spuren zu; `schleife_pruefen` und `durchgang_setzen` lassen Muster-Clips, wie sie sind; `clip_teilen` gleicht vorher die Muster-Clips ab
- `clipgriffe::griff_bei` bietet bei Muster-Clips keinen Griff für die Länge eines Durchgangs
- `theme`: `STEP_AUS`, `STEP_AUS_GRUPPE`, `STEP_REGLER`

**`projektstand`**
- neues Modul `vergleich_muster` (privat), vier Aufrufe in `vergleich.rs`. Das Loop-Feld eines Muster-Clips zählt im Vergleich nicht als eigene Änderung.

## Fragen an Steven

Gebaut ist jeweils der Vorschlag, als Konstante oder als getrennte Funktion in `steps.rs`.

1. **Wann zeichnet der Stift ein Muster?** Gebaut: auf Spuren mit Drum-Kit immer, auf anderen MIDI-Spuren, solange die Leiste „Steps“ offen ist; sonst ein MIDI-Clip wie bisher (`STIFT_MUSTER_AUF_KIT_SPUR`). Alternative wie in Logic: Der Stift zeichnet immer MIDI-Clips, Muster kommen nur aus der Leiste oder über einen Eintrag im Rechtsklick-Menü der Spurfläche. Dann wäre ein Muster auf der Drum-Spur immer ein Handgriff mehr.
2. **Ein Regler je Zeile oder drei?** Gebaut wie im Entwurf: ein Regler für die Lautstärke; Pan, Tonhöhe und Choke-Gruppe stehen im Rechtsklick-Menü der Zeile. Alternative: Lautstärke, Pan und Tonhöhe als drei Regler in der Zeile (`REGLER_JE_ZEILE`, Bild `steps-drei-regler-DP-2.png`). FL hat Pan und Lautstärke nebeneinander. Gebaut ist der Entwurf, den du gesehen hast. Ich selbst würde die drei Regler nehmen, weil man Kick und Snare ständig stimmt; das Umstellen ist eine Konstante.
3. **Wem gehören Lautstärke, Pan und Tonhöhe?** Gebaut: dem Klang im Kit, sie gelten für alle Muster der Spur (wie ein Kanal in FL). Stumm und Solo gelten je Muster (wie in Logic). Alternative: alles je Muster. Dann klingt die Kick in „Beat B“ anders als in „Beat A“, sobald man in einem der beiden am Regler dreht.
4. **Stop schneidet die Drums ab.** Gebaut: Stop und Springen blenden alle Klänge des Kits in 12 ms aus (FL), am Cycle-Sprung klingen sie aus. Alternative: Bei Stop klingen One-Shots aus (Ableton). Eine lange 808 läuft dann nach dem Stop noch Sekunden weiter.
5. **Rechte Maustaste auf einem Step löscht** (FL). Ein Kontextmenü gibt es auf den Steps deshalb nicht, nur auf dem Zeilennamen. Passt das?
6. **Anhören über den Zeilennamen:** Gebaut wie im Auftrag über das Vorhören, also leise und durch den Kopfhörer-Deckel, aber ohne Tonhöhe, Pan und Lautstärke des Klangs und ohne die Effekte der Spur. Alternative: als Note über die Spur, dann hört man den Klang so, wie er im Mix klingt, in voller Spurlautstärke.
7. **Zeilen auf Plugin-Spuren:** Ein neues Muster auf einer Spur mit Plugin-Instrument bekommt vier Zeilen C1, D1, F#1, A#1 (Kick, Snare, Hat zu, Hat offen in General MIDI; `STANDARD_TOENE`). Der Ton jeder Zeile lässt sich im Rechtsklick-Menü ziehen. Alternative: eine einzige Zeile auf C3, wie ein Synth-Kanal in FL.
8. **Sample auf eine vorhandene Zeile ziehen:** Gebaut: immer eine neue Zeile. Alternative wie Abletons Drum Rack: Auf einer Zeile abgelegt ersetzt das Sample den Klang dieser Zeile.
9. **Kleben macht aus Muster-Clips einen MIDI-Clip** mit den Noten an derselben Stelle (Logic verhält sich mit Pattern-Regionen ebenso). Das Muster bleibt in der Leiste.
10. **Muster löschen in der Leiste** nimmt seine Clips mit, ohne Rückfrage; Strg+Z holt beides zurück. Alternative: Löschen nur erlauben, wenn kein Clip das Muster benutzt.
11. **Name einer Kopie:** „Eigenständig machen“ nennt die Kopie von „Beat A“ „Beat A 2“. Heißt der Clip wie das Muster, heißt er danach wie die Kopie.
12. **Länge der Noten:** Jeder Step ist eine Note von einem Step Länge. Vorschlag für später: eine Länge je Zeile (Gate) im Rechtsklick-Menü, wichtig für Plugin-Spuren.

## Testschritte für Steven von Hand

**Leise anfangen:** Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist an.

1. `cargo build --release -p osynth -p osynth-plugin-worker`, dann `./target/release/osynth`.
2. **Spur mit Drum-Kit:** „+“ über den Spurköpfen, „Spur mit Drum-Kit“. Im Spurkopf steht „Drums · Drum-Kit“.
3. **Muster zeichnen:** Stift wählen, auf der Drums-Spur über zwei Takte ziehen. Es entsteht der Clip „Muster 1“.
4. **Step-Sequencer:** Zeiger wählen, Doppelklick auf den Clip. Unten steht „+ Zeile · Sample aus der Bibliothek hierher ziehen“.
5. **Samples hineinziehen:** Links „Samples“ öffnen, eine Kick aus der Bibliothek in den Step-Sequencer ziehen. Der Editor wird bernsteinfarben umrandet, nach dem Loslassen gibt es die Zeile. Dasselbe mit einer geschlossenen und einer offenen Hi-Hat und einer Snare. **Bitte auch eine Datei aus Dolphin hineinziehen, das konnte ich nicht prüfen.**
6. **Steps setzen:** Kick auf 1, 5, 9, 13 klicken. Über die Hat-Zeile ziehen: Es malt. Auf einem gesetzten Step beginnen und ziehen: Es löscht. Rechte Maustaste löscht ebenfalls.
7. **Abspielen (leise):** Leertaste. Der laufende Step leuchtet, der Clip im Arrangement zeigt die Steps und wiederholt sich im zweiten Takt.
8. **Choke:** Hat offen auf Step 3, Hat zu auf Step 5. Die offene Hat bricht ab, wenn die geschlossene kommt. Rechtsklick auf „Hat zu“, Choke-Gruppe auf „keine“ ziehen: Die offene klingt aus.
9. **Regler:** Am Regler der Kick ziehen (leiser), Doppelklick setzt 0 dB. Rechtsklick auf den Namen: Tonhöhe auf +3 HT ziehen, die Kick klingt höher. Pan ziehen.
10. **Anschlag:** „Anschlag“ in der Leiste anklicken, die Hat-Zeile anklicken, im Bereich unten quer über die Balken ziehen. Leise Steps werden blasser und klingen leiser.
11. **Swing und Länge:** Swing auf etwa 50 % ziehen: Die Hats schleppen. Länge auf 32 stellen: zwei Takte, der zweite ist leer. Schritt auf 1/8 T: Dreiergruppen.
12. **Zeilenmenü:** Rechtsklick auf einen Namen: „Jeden 4. Step füllen“, zweimal „Nach rechts schieben“, „Duplizieren“, „Leeren“. Eine Zeile am Namen nach unten ziehen. Doppelklick auf den Namen benennt um.
13. **Anhören:** Klick auf einen Zeilennamen spielt den Klang leise an.
14. **Leiste „Steps“:** Links „Steps“ öffnen. „Muster 1“ noch einmal auf die Spur ziehen: zweiter Clip, dasselbe Muster. Einen Step ändern: Beide Clips ändern sich. Rechtsklick auf den zweiten Clip, „Eigenständig machen“: Jetzt ändert sich nur noch einer.
15. **Clip wie jeder Clip:** Muster-Clip an der rechten Kante länger ziehen (wiederholt sich), mit der Schere teilen, mit Alt kopieren, mit Strg+Z zurück.
16. **Plugin-Spur:** MIDI-Spur mit Serum 2, Leiste „Steps“ offen lassen, mit dem Stift einen Clip zeichnen, doppelklicken. Die Zeilen heißen C1, D1, F#1, A#1 und spielen Serum. Rechtsklick auf eine Zeile, „Ton“ ziehen.
17. **Neustart:** Strg+S, OSYNTH schließen, neu starten: Muster, Kit und Klang sind da. Die Samples liegen im Projektordner, auch wenn die Bibliothek inzwischen umsortiert ist.
18. **Export:** Strg+B, die Datei anhören: Sie klingt wie die Wiedergabe.
19. **Versionen:** Einen Step ändern und ins Versionsmenü schauen: „Muster ‚Muster 1‘: ‚Kick‘ geändert (5 statt 4 Steps)“.
