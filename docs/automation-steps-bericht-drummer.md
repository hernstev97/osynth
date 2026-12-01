# Automation und Steps, Paket D2 (Drummer): Bericht

Stand 01.12.2026. Branch `feat/osy-27-drummer` (vom Stand `8663451` auf main), nicht nach main gemergt. Den letzten Commit zeigt `git log -1` auf dem Branch; dieser Bericht ist der letzte.

## Kurz

OSY-27 Teil 2 ist gebaut, so wie Steven es am 30.11. entschieden hat (Entscheidung 37): Drummer und Steps stehen in einer Ansicht. Ein Stil aus der Leiste „Drummer“ auf eine Spur gezogen legt einen Drummer-Clip an. Im Editor stehen links das Feld und die Regler, rechts der vorhandene Step-Sequencer mit den Steps, die der Drummer schreibt. Die drei Werks-Kits stehen überall zur Wahl, wo ein Drum-Kit entsteht.

Die geschriebenen Steps liegen im Muster. Laden, Abspielen und Exportieren erzeugen nichts neu; das belegt ein eigener Test. Wiedergabe und WAV-Export sind bitgleich, auch nach Sichern, Schließen und Neu-Öffnen. Am Audio-Thread habe ich nichts geändert.

Ich habe nichts hörbar abgespielt. **Niemand hat die Kits oder einen Drummer-Clip bisher gehört.** Was ich nicht geprüft habe, steht unter „Offen“.

## Was fertig ist

### Drummer-Clip (Modell)

- Die Einstellungen liegen am **Muster**: `Muster::drummer: Option<MusterDrummer>` mit `an` und `einstellungen` (`DrummerEinstellungen` aus dem Kern). Ein Clip, dessen Muster einen eingeschalteten Drummer hat, ist ein Drummer-Clip. Im Arrangement steht ◆ vor seinem Namen; die Marke wird beim Zeichnen gesetzt und steht nicht im gespeicherten Namen.
- Warum am Muster und nicht am Clip: Der Drummer schreibt die Steps des Musters, und derselbe Clip mehrfach ist dasselbe Muster (Entscheidung 35). Lägen die Einstellungen am Clip, hätten zwei Kopien verschiedene Einstellungen für dieselben Steps. „Eigenständig machen“ nimmt den Drummer in die Kopie mit. Siehe Frage 3.
- Additiv: Beide neuen Felder (`Muster::drummer`, `DrumKit::werk`) schreibt OSYNTH nur, wenn sie benutzt sind. Ein Projekt ohne Drummer und ohne Werks-Kit bleibt bytegleich (Tests in Modell und App).
- `osynth-modell` hängt dafür am Crate `osynth-drummer` (das selbst nur an `serde` hängt) und reicht dessen Typen unter `osynth_modell::drummer` weiter.

### Wann der Drummer schreibt (`crates/osynth/src/drummer.rs`)

- Neu geschrieben wird nur in `drummer::schreiben`, aus zwei Anlässen: Jemand bewegt den Drummer (Feld, Regler, Schalter, Drehregler, „Neu würfeln“, Stil, Einschalten), dann alle Steps. Oder ein Drummer-Clip wird länger, dann nur die neuen Takte; die vorhandenen bleiben Step für Step stehen.
- Die Länge des Musters folgt dem Clip (`laengen_abgleichen`, nach jedem Bild). Wird der Clip kürzer, endet das Muster früher. Benutzen mehrere Clips das Muster, zählt der längste. Passt die Länge schon, passiert nichts, also auch nichts beim Laden.
- Fills stehen nach den Regeln des Kerns am Ende von 4 und 8 Takten, gezählt ab Clip-Anfang.
- Je Rolle eine Zeile auf dem Ton nach General MIDI (Kick C1, Snare D1, Clap D#1, Hat zu F#1, Hat offen A#1 und so weiter). Auf einer Spur mit Drum-Kit ist das der Klang, auf einer Spur mit Plugin-Instrument die Note.
- Zeilen entstehen, sobald ihre Rolle einen Schlag hat. Vorhandene Zeilen behalten ID, Farbe, Stumm und Solo und werden höchstens leer. Zeilen auf anderen Tönen rührt der Drummer nicht an.
- Das Muster heißt nach Stil und Grundmuster („Techno · Treibend“). Wechselt eines davon, heißen Muster und gleichnamige Clips neu, solange niemand sie von Hand benannt hat. Ein zweiter Clip desselben Namens bekommt eine Nummer.
- Grenze des Step-Sequencers: 256 Steps, also 16 Takte in 1/16 und 8 Takte bei Trap (1/32). Ein längerer Clip wiederholt das Muster.

### Editor im Reiter „Editor“

- Links das **Feld** (184 × 150 wie im Entwurf): Klick oder Ziehen setzt den Punkt, nach oben lauter, nach rechts komplexer, Doppelklick = Mitte.
- Daneben **Instrumente**: Kick, Snare/Clap, Hats, Percussion, je mit Schieberegler (Mitte folgt dem Feld) und Schalter. Darunter die **Drehregler** Fills, Swing, Ghosts mit Wort bzw. Prozent darunter.
- Rechts die **Steps**: der vorhandene `StepEditor`, nicht nachgebaut. Er hat dafür eine einstellbare Darstellung bekommen (`steps::Ansicht`): kompakte Maße wie im Entwurf (Zeile 27, Name 86, Step 22 × 17, ohne M, S und Regler), Schreibschutz, Zeilenfilter und ein Fenster ganzer Takte.
- Die Überschriften der drei Spalten stehen auf einer Linie, darunter beginnen Feld, erste Reglerzeile und erste Step-Zeile auf derselben Höhe.
- **Mehrtaktige Muster:** Zu sehen sind so viele ganze Takte, wie nebeneinander passen (HDMI-A-1: zwei, DP-2: drei). Die Überschrift sagt „Takt 1–2 von 8“, rechts blättern zwei Knöpfe. Beim Abspielen blättert die Ansicht mit, der laufende Step leuchtet.
- Die Step-Knöpfe werden schmaler, wenn sonst kein ganzer Takt passt (mindestens 12 Punkte).
- **Leiste:** „Drummer“ (Bernstein, wenn an), „Neu würfeln“, „Von Hand weiter“. An einem gewöhnlichen Muster-Clip steht rechts neben Schritt, Länge, Swing und Anschlag der Schalter „Drummer“.
- **Rückgängig:** Jede Bewegung ist ein Schritt, auch das Ziehen am Feld über viele Bilder und das Längerziehen eines Clips samt neuer Takte.
- **Während der Wiedergabe:** Jede Bewegung geht wie jede Änderung an einem Muster ohne Neuaufbau des Graphen an die Engine.

### Leiste „Drummer“ (`drummer_leiste.rs`)

- Die acht Stile mit ihrem Tempobereich. Ziehen auf eine MIDI-Spur legt dort einen Drummer-Clip an (acht Takte, kürzer bei weniger Platz bis zum nächsten Clip), unter die Spuren eine neue Spur „Drums“ mit Drum-Kit. Auf Audiospuren wird abgelehnt.
- Der neue Clip ist gewählt und im Editor offen.
- Ist ein Drummer-Clip im Editor offen, ist sein Stil markiert. Ein Klick auf einen anderen Stil wechselt ihn; Feld, Regler und Saat bleiben, der Swing kommt vom Stil.
- Hat die Spur kein Kit oder ein leeres, bekommt sie das Werks-Kit des Stils. Hat sie eigene Klänge, kommen nur die Töne dazu, auf denen noch nichts liegt. Spuren mit Plugin-Instrument bleiben ohne Kit.

### Werks-Kits (`werkskit.rs`)

- Jeder Klang wird gerechnet, als WAV in den Temp-Ordner geschrieben, wie jedes Sample ins Projekt importiert und die Temp-Datei wieder gelöscht. Im Projekt heißen die Dateien „Hart Kick.wav“. Im Repo liegt keine Audiodatei.
- „+“ über den Spurköpfen: unter „Spur mit Drum-Kit“ (leer, wie bisher) der Abschnitt „Spur mit Werks-Kit“ mit „Drum-Kit Rund“, „Druck“, „Hart“.
- Rechtsklick auf den Spurkopf einer MIDI-Spur ohne Plugin-Instrument: „Werks-Kit laden“. Das wechselt das Kit: Die zwölf Klänge werden ersetzt, behalten ID, Lautstärke, Pan und Choke-Gruppe, die Tonhöhe geht auf 0. Klänge auf anderen Tönen bleiben.
- „+ Zeile“ im Step-Sequencer: Abschnitt „Werks-Klang“ mit der Wahl des Kits und den zwölf Rollen. Gibt es den Namen im Kit schon, heißt der neue Klang „Clap Hart“.
- Der Spurkopf zeigt „Drum-Kit · Hart“.
- **Aussteuerungsreserve:** Beim Laden senkt OSYNTH die Klänge um 6 dB (`WERKS_PEGEL_DB`). Ohne sie lag ein Drummer-Clip im lautesten Eck des Felds bei Fader 0 dB bis +2,6 dBFS. Siehe Messung und Frage 11.
- `SOUNDS.md` hat einen Abschnitt zu den Kits.

### Offene Fragen aus den beiden Berichten

Gebaut ist jeweils der empfohlene Weg, als Konstante in `drummer.rs` bzw. `werkskit.rs`:

| Frage | Gebaut | Stelle |
|---|---|---|
| Namen der Kits | „Rund“, „Druck“, „Hart“ | `werkskit::KIT_NAMEN` |
| Ein oder zwei Fill-Regler | einer | `drummer::FILL_REGLER` |
| Was „Neu würfeln“ wechselt | Saat und Grundmuster | `drummer::WUERFELN_WECHSELT_GRUNDMUSTER` |
| Leere Zeilen | ausgeblendet; was zu sehen war, bleibt, solange der Clip offen ist | `drummer::LEERE_ZEILEN` |
| Swing bei Trap (1/32) | kein Swing, der Regler ruht | `drummer::SWING_BEI_32STEL` |
| Step von Hand bei eingeschaltetem Drummer | gesperrt, mit Hinweis | `drummer::HAND_BEI_DRUMMER` |

Die Alternativen stehen unter „Fragen an Steven“.

### Versionsvergleich (`projektstand/src/vergleich_drummer.rs`)

- „Drummer ‚Techno · Aufbau‘: komplexer, Hats aus“. Dazu lauter und leiser, mehr und weniger je Gruppe, Fills, Swing, Ghosts, Stil, „neu gewürfelt“, Länge in Takten.
- Hat der Drummer geschrieben, steht dort seine Bewegung und nicht jede geänderte Zeile.
- „Muster ‚…‘: Drummer abgeschaltet, von Hand weiter“, „Drummer wieder eingeschaltet (Techno)“, „Drummer ‚…‘ neu (Techno)“.
- Ein Werks-Kit geladen oder gewechselt ist ein Satz statt zwölf: „Drum-Kit auf ‚Drums‘: Werks-Kit ‚Rund‘ statt ‚Hart‘“.

## Wie getestet

Der Worktree hat kein `third_party/`. Gebaut habe ich mit `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party` (nur gelesen), getestet mit `OSYNTH_DEMO_ORDNER` und `OSYNTH_BIBLIOTHEK` auf Temp-Ordnern.

```sh
cargo build -p osynth -p osynth-plugin-worker
cargo test -p osynth-modell
cargo test -p osynth-drummer
cargo test -p projektstand
cargo test -p osynth-engine
cargo test -p osynth
cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"    # leer
```

Ergebnis des Abschlusslaufs über den Endstand, alle mit Exit 0:

| Crate | Testprogramme | bestanden | fehlgeschlagen | ignoriert | davon neu |
|---|---|---|---|---|---|
| `osynth-modell` | 2 | 30 | 0 | 0 | 2 |
| `osynth-drummer` | 6 | 82 | 0 | 0 | 0 |
| `projektstand` | 7 | 34 | 0 | 0 | 3 |
| `osynth-engine` | 25 | 148 | 0 | 2 | 0 |
| `osynth` | 38 | 278 | 0 | 0 | 18 |
| zusammen | 78 | 572 | 0 | 2 | 23 |

`cargo tree … | grep` gibt nichts aus. Die zwei ignorierten Engine-Tests gab es schon. `cargo clippy` ist in den neuen Dateien ohne Meldung, bis auf „redundant closure“ beim Aufbau des Test-Harness, das alle Bedientests gleich schreiben.

Neue Tests:

| Wo | Test | prüft |
|---|---|---|
| Modell `drummer.rs` | `felder_additiv_und_rundlauf` | ohne Drummer nichts Neues in der Datei; mit Drummer bytegleicher Rundlauf, auch ruhend |
| | `eigenstaendig_behaelt_den_drummer` | die Kopie des Musters nimmt den Drummer mit |
| App `drummer.rs` (8 Unit-Tests) | `clip_anlegen_schreibt_das_muster` | Muster, Clip, Zeilen auf den Tönen der Rollen, Techno mit Kick auf jeder Zählzeit |
| | `bewegung_schreibt_neu` | mehr „komplex“ nimmt keinen Schlag weg; Gruppe aus leert Zeilen, Stumm bleibt; gleiche Einstellungen ändern nichts |
| | `wuerfeln_und_namen` | Würfeln ändert Steps und Grundmuster, Namen folgen, ein Name von Hand bleibt |
| | `laenge_folgt_dem_clip` | kürzen, verlängern (alte Takte bleiben auch dann, wenn sie von Hand verändert sind), Grenze 256 Steps, Trap in 1/32 |
| | `von_hand_weiter_und_zurueck` | Steps bleiben, leere Zeilen fallen weg, danach schreibt nichts mehr; Einschalten bringt denselben Drummer |
| | `taktart_ohne_drummer`, `neuer_clip_nimmt_den_freien_platz`, `saat_ist_jedes_mal_neu` | 6/8 mit Klartext abgelehnt und nichts halb angelegt, 3/4 geht; Länge bis zum nächsten Clip; Saat |
| App `tests/drummer.rs` (4 Bedientests, echte App) | `stil_ziehen_feld_schalter_wuerfeln_von_hand` | Stil unter die Spuren und auf die Spur ziehen, Kit und Samples im Projekt, Punkt im Feld ziehen und die Steps ändern sich, Schalter der Hats, Regler, Drehregler, „Neu würfeln“, Blättern, gesperrte Steps, „Von Hand weiter“, Schalter „Drummer“, Stilwechsel, Clip an der Kante länger ziehen, Abspielen und dabei am Feld ziehen; nach jedem Schritt Strg+Z |
| | `werkskits_und_schalter_drummer` | „Drum-Kit Rund“ über „+“, Kit wechseln über den Spurkopf, Werks-Klang über „+ Zeile“, Schalter „Drummer“ an einem Muster von Hand |
| | `stil_auf_plugin_spur` | Audiospur lehnt ab; Spur mit Plugin-Instrument bekommt Noten und kein Kit |
| | `klartext_im_versionsvergleich` | `Sitzung::aenderungen` nach Bewegungen in der App |
| App `tests/drummer_neustart.rs` (5) | `speichern_schliessen_oeffnen_klingt_gleich` | sichern, schließen, öffnen: Projekt und Datei bytegleich, zwölf Samples im Projekt, Export gleich dem von vorher, Wiedergabe (offline) gleich dem Export; nichts bleibt im Temp-Ordner |
| | `laden_und_export_erzeugen_nichts_neu` | siehe unten |
| | `bewegung_waehrend_der_wiedergabe` | 20 kleine Bewegungen mitten im Takt: Die Kick kommt weiter auf jeder Zählzeit, kein größerer Sprung von Sample zu Sample als sonst |
| | `projekt_ohne_drummer_bleibt_wie_es_war` | keine neuen Felder, der Abgleich ändert nichts, ein gewöhnliches Muster folgt nicht der Clip-Länge |
| | `plugin_spur_bekommt_noten` | Noten nach General MIDI, House mit Kick auf jeder Zählzeit |
| App `tests/drummer_pegel.rs` (1) | `pegel_je_kit` | siehe Messung |
| `projektstand/tests/drummer.rs` (3) | Klartext für Bewegungen, „Von Hand weiter“ und zurück, neuer Drummer-Clip, Werks-Kit | |

**Laden und Export schreiben nichts neu** (`laden_und_export_erzeugen_nichts_neu`): Der Test verändert die Steps eines Drummer-Musters von Hand, als hätte eine frühere Fassung des Stils sie geschrieben, und lässt den Drummer an. Er zeigt zuerst, dass der Drummer heute etwas anderes schriebe und dass das anders klänge. Nach Sichern und Neu-Öffnen über die Sitzung und über die echte App (Projekt öffnen, Clip im Editor, zehn Bilder) steht das Projekt unverändert da, und der Export ist Sample für Sample der von vorher. Erst eine Bewegung am Drummer schreibt neu.

**Gegenproben:** Vier Stellen habe ich kurz kaputt gemacht und wieder hergestellt.

| Eingriff | schlägt an |
|---|---|
| der Abgleich schreibt bei jedem Bild alles neu | `laden_und_export_erzeugen_nichts_neu`, `laenge_folgt_dem_clip` |
| Verlängern schreibt auch die alten Takte neu | `laenge_folgt_dem_clip` |
| ohne Aussteuerungsreserve | `pegel_je_kit` |
| Steps neben dem Drummer nicht gesperrt | `stil_ziehen_feld_schalter_wuerfeln_von_hand` |

Für `bewegung_waehrend_der_wiedergabe` habe ich keine Gegenprobe gemacht.

### Messung der Pegel

`cargo test -p osynth --test drummer_pegel -- --nocapture` gibt die Tabelle aus: WAV-Export in 32 Bit Gleitkomma, acht Takte im typischen Tempo des Stils, Fader der Spur auf 0 dB, alle acht Stile. Das lauteste Eck ist mit vier Saaten gemessen. Spitze in dBFS:

| Kit | Stile | Feld in der Mitte | laut und komplex | leise und einfach |
|---|---|---|---|---|
| Rund | Hip-Hop, Trap, Electro | −11,4 bis −9,1 | −7,0 bis −5,4 | −16,9 bis −14,2 |
| Druck | House, Tech House, UK Garage | −11,4 bis −7,7 | −8,0 bis −3,4 | −17,4 bis −14,8 |
| Hart | Techno, Drum & Bass | −10,2 bis −9,5 | −5,9 bis −3,2 | −16,5 bis −16,4 |

Nichts übersteuert (höchste Spitze −3,2 dBFS), nichts ist still (leisester Takt −18,9 dBFS, kleinster RMS −32,3 dBFS). Ohne die Reserve von 6 dB lagen dieselben Messungen um 6 dB höher, House im lautesten Eck bei +2,6 dBFS.

## Bilder

Über das Beispiel `ansicht` (neue Szenen in `crates/osynth/examples/ansicht_teile/drummer.rs`), je für DP-2 (2259 × 1271 bei 1,7) und HDMI-A-1 (1920 × 1080 bei 1,0), unter `docs/bilder/automation-steps/drummer/`:

| Datei | zeigt |
|---|---|
| `drummer-DP-2.png`, `drummer-HDMI-A-1.png` | wie der Entwurf: Leiste „Drummer“, Drums mit zwei Drummer-Clips, Editor mit Feld, Reglern und Steps |
| `drummer-spielt-*.png` | Wiedergabe läuft, die Ansicht ist mitgeblättert, der laufende Step leuchtet |
| `drummer-trap-*.png` | Stil in 1/32: 32 Steps je Takt, Swing ruht |
| `drummer-aus-*.png` | nach „Von Hand weiter“: der gewöhnliche Step-Sequencer mit dem Schalter „Drummer“ |
| `drummer-ziehen-*.png` | ein Stil wird unter die Spuren gezogen |
| `drummer-kitmenue-*.png` | „+“ über den Spurköpfen mit den Werks-Kits |
| `drummer-kopfmenue-*.png` | Rechtsklick auf den Spurkopf: „Werks-Kit laden“ |
| `drummer-zeilenmenue-*.png` | „+ Zeile“ mit den Werks-Klängen |
| `drummer-zwei-fills-*.png` | Alternative zu Frage 5: zwei Drehregler für die Fills |
| `drummer-grundmuster-*.png` | Alternative zu Frage 6: Grundmuster als Auswahl unter dem Stil |

```sh
cargo run --release -p osynth --example ansicht -- <ordner> 2259 1271 1.7 drummer
cargo run --release -p osynth --example ansicht -- <ordner> 1920 1080 1.0 drummer-spielt
```

Ich habe die Bilder angesehen und dreimal nachgebessert:

- Zuerst lief rechts ein dritter Takt angeschnitten aus dem Bild, darunter eine Bildlaufleiste. Jetzt zeigt die Ansicht nur ganze Takte und blättert.
- Das Menü „+ Zeile“ wäre mit zwölf weiteren Einträgen höher geworden als der Platz darüber. Die Werks-Klänge stehen jetzt in zwei Spalten.
- Das Spurmenü und das Menü unter „+“ waren rund 600 Punkte breit (das war schon vor diesem Paket so, siehe `docs/bilder/arbeitsfluss/spuren/spuren-spurmenue-HDMI-A-1.png`). Beide haben jetzt eine feste Breite von 260.

## Offen

- **Nichts gehört.** Alle Klangbelege sind offline gemessen. Ob ein Stil nach dem Stil klingt und ob die Kits gefallen, muss Steven hören.
- **Echtes Ziehen unter Wayland** habe ich nicht geprüft. Die Bedientests ziehen mit simulierter Maus durch die echte App.
- **Plugin-Spur mit geladenem Plugin:** Dass der Drummer dort Noten schreibt, belegen ein Test am Modell und ein Bedientest mit einem Plugin-Eintrag, hinter dem kein Plugin geladen ist. Mit Serum 2 oder Kontakt habe ich es nicht laufen lassen. Ob ein Kontakt-Instrument die Belegung nach General MIDI hat, hängt vom geladenen Instrument ab.
- **Kein `assert_no_alloc`-Test dazugekommen**, weil ich am Audio-Thread nichts geändert habe. Die Wege (Muster ändern, Klänge im Kit ersetzen) sind die von Paket S und dort belegt.
- **Die Alternativen hinter den Konstanten sind nicht getestet.** `FillRegler::Zwei` und die wählbaren Grundmuster habe ich in den Bildern gesehen. `HandBeiDrummer::SchaltetAb`, `LeereZeilen::Zeigen`, `SwingBei32::Zweiunddreissigstel`, `KitNamen::Modellnummern` und `WUERFELN_WECHSELT_GRUNDMUSTER = false` sind gebaut, aber nie gelaufen.
- **Der Hinweis „Der Drummer schreibt diese Steps …“** ist gebaut; der Bedientest prüft nur, dass ein Klick nichts ändert, nicht den Text der Meldung.
- **Rechenzeit:** Das erste Laden eines Kits rechnet es auf dem Oberflächen-Thread (laut Kern etwa 55 ms in der Release-Fassung) und importiert zwölf Dateien. In der App habe ich das nicht gemessen.
- **Lautstärke einer Zeile bei eingeschaltetem Drummer:** Die kompakte Ansicht hat wie im Entwurf kein M, S und keinen Regler. Wer die Kick leiser will, muss „Von Hand weiter“ wählen oder einen anderen Muster-Clip der Spur öffnen. Siehe Frage 14.
- **Taktarten:** 6/8 und 12/8 lehnt der Drummer mit Klartext ab. 2/4 bis 7/4 spielt er vereinfacht (Kern).
- **Taktartwechsel:** `drummer::takt_schlaege` nimmt die Taktart des Projekts. Mit Paket Z gehört dort die Taktart an der Stelle des Clips hin.
- **Ein Drummer-Muster ohne Clip** behält seine Länge und lässt sich nicht bearbeiten (wie jedes Muster ohne Clip).
- **Der Stilwechsel lässt das Kit, wie es ist.** Techno auf dem Kit „Rund“ bleibt auf „Rund“.
- **„Drum-Kit · Hart“ im Spurkopf** bleibt stehen, auch wenn man danach einzelne Klänge ersetzt.
- **Pfeiltasten ↑/↓** wählen im Step-Sequencer auch Zeilen, die neben dem Drummer ausgeblendet sind.
- **Der Versionsvergleich** nennt die Kits mit den Namen des Kerns. Wer `KIT_NAMEN` umstellt, muss `vergleich_drummer.rs` mitziehen.
- Vom Kern übernommen: Klänge sind Mono; Trap-Rolls nur in 32steln; der laufende Step rechnet ohne Swing (Paket S).

## Hinweise zum Zusammenführen

- **Neue Varianten:** `Ziehgut::Stil`, `Aktion::Drummer`, `Aktion::Kit`, `leiste::Liste::Drummer`. Jedes `match` ohne `_`-Zweig in den anderen Paketen braucht einen Zweig; der Compiler meldet jede Stelle. In meinem Stand: `leiste.rs` (drei), `spuren.rs` (eine), `arrangement.rs` (vier).
- **Struct-Literale:** `Muster { … }` braucht `drummer: None`, `DrumKit { … }` braucht `werk: None`, `steps::Lage { … }` braucht `masse: Masse::NORMAL`.
- **`steps.rs`** ist am stärksten berührt: `Masse`, `Ansicht`, das Fenster, der Schreibschutz und der Aufruf für die Werks-Klänge in „+ Zeile“. Die öffentlichen Funktionen `step_versatz` und `steps_breite` gibt es weiter (gewöhnliche Maße). Der Block mit M, S und Reglern ist eine Ebene eingerückt.
- **Große Dateien** (Stellen laut `git diff`, zusammen 46 neue Zeilen): `app.rs` acht, `arrangement.rs` neun, `leiste.rs` acht, `spurkopf.rs` und `spuren.rs` je eine. `steps.rs` hat 22 Stellen mit 216 neuen Zeilen.
- **`arrangement.rs`, zwei Zeilen außerhalb meines Auftrags:** `ui.set_max_width(260.0)` im Spurmenü und im Menü unter „+“. Wer dort ebenfalls Einträge ergänzt hat, bekommt sie in derselben Breite.
- **Paket A (Automation, Spurkopf):** Der Spurkopf ruft für das Instrument jetzt `werkskit::instrument_text` statt `instrument_name` auf.
- **Paket Z (Tempo):** Schläge und Samples rechne ich nirgends um. Takte misst nur `drummer::takt_schlaege` (und über sie `takte_der_clips`, `steps_je_takt`, `neue_laenge`).
- **Tests:** Meine Bedientests benutzen `Start::Vorfuehrung` mit Temp-Ordnern und brauchen `OSYNTH_DEMO_ORDNER` nicht.

## Vertragsänderungen

Alles additiv, nichts umbenannt.

**`osynth-modell`**
- neue Abhängigkeit `osynth-drummer`
- neu: Modul `drummer` mit `MusterDrummer`; weitergereicht `DrummerEinstellungen`, `Fills`, `Gruppe`, `GruppenRegler`, `KitArt`, `Phrase`, `Rolle`, `Stil`
- neu: `Muster::drummer`, `DrumKit::werk`, `Muster::drummer_an`, `Projekt::drummer_clip`

**`osynth-engine`, `osynth-ipc`, `osynth-plugin-host`, `osynth-drummer`:** unberührt.

**`osynth`**
- neue Abhängigkeit `osynth-drummer`
- neue Module `drummer`, `drummer_leiste`, `werkskit`, `app/drummer_app.rs`
- `Aktion::Drummer(DrummerAktion)`, `Aktion::Kit(KitAktion)`, `Ziehgut::Stil(Stil)`, `leiste::Liste::Drummer`, `Leiste::drummer`
- `App::drummer()`, `App::drummer_mut()`
- `Sitzung::werksklang_importieren`, `Sitzung::werkskit_laden` (stehen in `werkskit.rs`)
- `steps`: `Masse`, `Ansicht`, `Lage::masse`, `StepEditor::ansicht`, `StepEditor::werk`, `StepEditor::hand_nehmen`, `bildlauf_x`, `bildlauf_x_setzen`
- Das Menü „+ Zeile“ bleibt jetzt offen, bis ein Eintrag gewählt oder daneben geklickt ist.

**`projektstand`**
- neues Modul `vergleich_drummer` (privat), drei Aufrufe in `vergleich_muster.rs`. Für ein Muster, das der Drummer neu geschrieben hat, und für ein geladenes Werks-Kit entfallen die Sätze je Zeile bzw. je Klang.

## Fragen an Steven

Gebaut ist jeweils der Vorschlag, als Konstante oder getrennte Funktion.

1. **Step von Hand bei eingeschaltetem Drummer.** Gebaut wie Logic: Die Steps sind gesperrt, ein Klick zeigt „Der Drummer schreibt diese Steps. ‚Von Hand weiter‘ schaltet ihn ab, dann gehört das Muster dir.“ Alternative (`HandBeiDrummer::SchaltetAb`): Der erste Klick auf einen Step schaltet den Drummer ab und gilt schon. Das ist ein Handgriff weniger, aber ein versehentlicher Klick nimmt den Drummer weg.
2. **„Drummer“ und „Von Hand weiter“.** Gebaut: Beide schalten den Drummer für das Muster ab. Die Einstellungen ruhen im Muster, und der Schalter „Drummer“ holt denselben Drummer zurück; dabei überschreibt er, was man inzwischen von Hand gesetzt hat (ein Strg+Z holt es zurück). Alternative: „Von Hand weiter“ wirft die Einstellungen weg, dann beginnt „Drummer“ jedes Mal mit den Vorgaben des Stils.
3. **Einstellungen am Muster, nicht am Clip.** Gebaut: Kopiert man einen Drummer-Clip, teilen beide Clips Muster und Drummer, wie bei jedem Muster-Clip; „Eigenständig machen“ trennt. Alternative: Einstellungen je Clip. Dann müsste jede Kopie sofort ein eigenes Muster bekommen, und Entscheidung 35 („derselbe Clip mehrfach ist dasselbe Muster“) gälte für Drummer-Clips nicht.
4. **Namen der Kits.** Gebaut: „Rund“, „Druck“, „Hart“. Alternative (`KitNamen::Modellnummern`): „808“, „909“, „Modern“. Das erkennt jeder Produzent sofort, es sind aber die Modellnummern eines anderen Herstellers.
5. **Ein oder zwei Fill-Regler.** Gebaut: einer („aus“, „selten“, „mittel“, „oft“), mehr heißt öfter und größer. Alternative: „Fills“ und „Größe“ getrennt, Bild `drummer-zwei-fills-DP-2.png`.
6. **Was „Neu würfeln“ wechselt.** Gebaut: Saat und Grundmuster; der Name zeigt, was gewechselt hat („Techno · Gerade“ wird „Techno · Treibend“). Alternative: Das Grundmuster ist eine Auswahl unter dem Stil in der Leiste, Würfeln ändert nur die Verzierungen, Bild `drummer-grundmuster-DP-2.png`.
7. **Leere Zeilen.** Gebaut: Nur Zeilen mit Schlägen; was einmal zu sehen war, bleibt stehen, solange der Clip offen ist, damit beim Ziehen nichts springt. Alternative (`LeereZeilen::Zeigen`): immer alle Zeilen, die der Stil kennt, bis zu zwölf.
8. **Swing bei Trap.** Gebaut: Trap schreibt in 1/32, der Swing steht auf 0 und der Regler ruht mit einem Hinweis. Alternative: Der Regler wirkt und verschiebt die 32stel, was nach Shuffle auf den Rolls klingt und nicht nach dem Swing der anderen Stile.
9. **Länge eines neuen Drummer-Clips.** Gebaut: acht Takte wie in Logic (`NEUER_CLIP_TAKTE`), kürzer bei weniger Platz. Der Entwurf zeigt einen Clip mit vier Takten. Mit acht hört man bei der Vorgabe „Fills mittel“ ein Fill am Ende; mit vier käme in einem neuen Clip keins.
10. **Eigenes Kit und Drummer.** Gebaut: Hat die Spur eigene Klänge, füllt ein Stil nur die Töne, auf denen noch nichts liegt (`KIT_ERGAENZEN`). Sonst blieben Zeilen des Drummers still. Alternative: Das Kit bleibt, wie es ist. Dazu: Ein Stilwechsel lässt das Kit; wer das Kit des neuen Stils will, lädt es über den Spurkopf.
11. **6 dB Reserve auf den Werks-Klängen.** Gebaut: Die Klänge kommen 6 dB leiser ins Projekt, als der Kern sie rechnet, damit ein Drummer-Clip bei Fader 0 dB nie übersteuert. Alternative: volle Pegel und stattdessen den Fader einer neuen Drum-Spur auf −6 dB. Das schützt aber nicht, wenn man ein Kit in eine vorhandene Spur lädt.
12. **Klick auf einen Stil in der Leiste** wechselt den Stil des Clips, der im Editor offen ist (der Entwurf markiert dort „Techno“). Alternative: ein Auswahlfeld „Stil“ im Editor wie in Variante B. Mit geschlossener Leiste lässt sich der Stil heute nicht wechseln.
13. **Ganze Takte und Blättern** statt waagrechtem Bildlauf neben dem Drummer. Alternative: Bildlauf wie im Step-Sequencer; dann steht rechts oft ein angeschnittener Takt.
14. **M, S und Lautstärke je Zeile** fehlen neben dem Drummer wie im Entwurf. Vorschlag für später: der Lautstärke-Regler je Zeile auch dort, weil man Kick und Hats gegeneinander mischen will, ohne den Drummer abzuschalten.
15. **Tempobereich in der Liste** („128–140“ neben „Techno“). Der Entwurf zeigt nur die Namen. Passt das?
16. **„Spur mit Drum-Kit“ (leer)** steht weiter neben den drei Werks-Kits unter „+“, für eigene Samples. Alternative: Der Eintrag entfällt, und ein leeres Kit entsteht nur über die Leiste „Steps“.

## Testschritte für Steven von Hand

**Leise anfangen:** Kopfhörer ab oder Systemlautstärke weit herunter. Der Kopfhörer-Modus ist an. Die Kits hat noch niemand gehört.

1. `cargo build --release -p osynth -p osynth-plugin-worker`, dann `./target/release/osynth`.
2. **Leiste „Drummer“:** Links „Drummer“ anklicken. Die acht Stile stehen da.
3. **Stil ziehen:** „Techno“ in den leeren Bereich unter den Spuren ziehen. Es entsteht die Spur „Drums · Drum-Kit · Hart“ mit dem Clip „◆ Techno · …“ über acht Takte, und unten öffnet sich der Editor.
4. **Abspielen (leise):** Leertaste. Langsam aufdrehen. Der laufende Step leuchtet, die Ansicht blättert mit.
5. **Feld:** Den Punkt beim Abspielen nach rechts ziehen: mehr Schläge. Nach oben: lauter, offene Hats und Ride kommen dazu. Es darf dabei nicht aussetzen oder knacken.
6. **Schalter:** Hats aus: Die Hat-Zeilen werden leer und bleiben stehen. Wieder an.
7. **Regler:** Den Regler „Kick“ nach rechts: mehr Kicks. Doppelklick: Mitte.
8. **Drehregler:** „Fills“ auf „oft“: Am Ende des vierten und achten Takts steht ein Fill. „Ghosts“ hoch: leise Zwischenschläge auf der Snare. „Swing“ hoch: Die Hats schleppen.
9. **Neu würfeln:** mehrmals klicken. Die Steps ändern sich, manchmal auch der Name (anderes Grundmuster).
10. **Rückgängig:** Strg+Z mehrmals. Jede Bewegung geht einzeln zurück.
11. **Gesperrt:** Auf einen Step klicken. Nichts ändert sich, unten rechts steht der Hinweis.
12. **Von Hand weiter:** anklicken. Das ◆ am Clip ist weg, der gewöhnliche Step-Sequencer ist da, ein Klick setzt jetzt einen Step. Der Schalter „Drummer“ rechts holt den Drummer zurück.
13. **Stil wechseln:** Bei offenem Drummer-Clip links „UK Garage“ anklicken. Der Clip heißt „◆ UK Garage · …“, der Swing steht auf 40 %.
14. **Clip länger ziehen:** Die rechte Kante des Clips auf 16 Takte ziehen. Die ersten acht Takte bleiben, neue kommen dazu.
15. **Zweiter Stil:** „House“ auf die Drums-Spur hinter den ersten Clip ziehen. Das Kit bleibt „Hart“.
16. **Die drei Kits anhören:** „+“ über den Spurköpfen, „Drum-Kit Rund“. Auf der neuen Spur mit dem Stift ein Muster zeichnen, doppelklicken, die Zeilennamen der Reihe nach anklicken (das spielt jeden Klang leise an). Dann Rechtsklick auf den Spurkopf, „Drum-Kit Druck“, wieder durchklicken; dasselbe mit „Drum-Kit Hart“. Wo stört ein Klang (Kick zu lang, Snare zu dünn, Hats zu scharf)?
17. **Kits im Zusammenhang:** Einen Drummer-Clip abspielen und über den Spurkopf zwischen den drei Kits wechseln.
18. **Werks-Klang als Zeile:** In einem gewöhnlichen Muster „+ Zeile“, oben das Kit wählen, „Clap“ anklicken.
19. **Trap:** „Trap“ unter die Spuren ziehen. 32 Steps je Takt, „Swing“ ist grau.
20. **Plugin-Spur:** MIDI-Spur mit Kontakt (ein Drum-Kit nach General MIDI laden) oder Serum 2, „House“ darauf ziehen. Die Zeilen sind Noten für das Plugin. **Das konnte ich nicht prüfen.**
21. **Bitte auch mit der Maus aus der Leiste ziehen**, wie oben; unter Wayland habe ich das nur simuliert.
22. **Neustart:** Strg+S, OSYNTH schließen, neu starten. Clips, Einstellungen und Kit sind da und klingen wie vorher.
23. **Export:** Strg+B, die Datei anhören: Sie klingt wie die Wiedergabe.
24. **Versionen:** Am Feld ziehen und ins Versionsmenü schauen: „Drummer ‚Techno · …‘: komplexer“.
