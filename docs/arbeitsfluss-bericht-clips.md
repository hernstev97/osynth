# Arbeitsfluss, Paket K Clips: Bericht

Branch `feat/osy-10-clips` (vom Stand `7577f2f`). Letzter Commit: siehe `git log -1` auf dem Branch. Nicht nach main gemergt.

## Kurz

Audioclips haben jetzt Blendengriffe an den oberen Ecken und einen Lautstärke-Griff oben in der Mitte. Die Lautstärke gibt es zusätzlich als Feld im Reiter „Editor“. Audio- und MIDI-Clips lassen sich an der oberen rechten Ecke zu einem Loop aufziehen, ohne kopiert zu werden. Die Engine spielt MIDI-Loops ohne hängende Noten, der Export klingt bitgleich wie die Wiedergabe. Alles lässt sich rückgängig machen, und die Wellenform folgt live.

## Fertig

### OSY-10 Blenden und Clip-Lautstärke

- **Blenden:** runde Griffe an den oberen Ecken des Clipkörpers (unter der Namenszeile). Sie erscheinen beim Überfahren (Logic 11).
  - Ziehen nach innen erzeugt die Blende; der Griff wandert dabei mit.
  - Doppelklick auf den Griff entfernt die Blende.
  - Ein- und Ausblende zusammen sind höchstens so lang wie der Clip.
  - Blenden folgen der Maus frei, ohne Raster (Logic).
  - Gezeichnet wird eine flache Linie mit dem echten, linearen Verlauf der Engine; die Fläche darüber ist abgedunkelt. Die Wellenform wird mit der Blende kleiner.
- **Clip-Lautstärke am Clip:** ein flacher Griff oben in der Mitte (siehe Fragen).
  - Senkrecht ziehen: 0,25 dB je Punkt, mit Umschalt 0,025 dB.
  - Beim Überfahren und Ziehen steht der Wert daneben („−4,5 dB“, echtes Minus über `theme::db`).
  - Doppelklick setzt 0 dB.
  - Bereich −60 bis +12 dB, gerundet auf 0,1 dB.
- **Mehrfachauswahl:** Ziehen am Griff ändert alle gewählten Audioclips relativ, jeder von seinem eigenen Wert aus (−4 dB und 0 dB werden −10 dB und −6 dB). MIDI-Clips in der Auswahl werden übergangen.
- **Feld im Reiter „Editor“:** „Lautstärke“ in der Leiste mit Modus, Halbtönen und Originaltempo.
  - Ziehen: 0,5 dB je Schritt, mit Umschalt 0,1 dB.
  - Doppelklick setzt 0 dB.
  - Das Feld wirkt ebenfalls relativ auf alle gewählten Audioclips.
- **Wellenform** im Arrangement und im Editor folgt Pegel und Blenden live.
- Die vorhandenen Griffe bleiben: Länge an der rechten Kante unten, linker Rand, Verschieben in der Mitte, Alt-Kopieren und Doppelklick in die Mitte (öffnet den Editor). Die alten Bedientests in `bedienung.rs` laufen unverändert.

### OSY-11 Clips wiederholen (Loop)

- **Modell:** neues Feld `Clip.schleife: Option<Schleife { laenge, versatz }>`, additiv mit `#[serde(default, skip_serializing_if = "Option::is_none")]`. Es gilt für Audio und MIDI gleich.
  - `laenge` ist ein Durchgang in Schlägen. `Clip.laenge` bleibt die ganze Länge im Arrangement; Überlappung, Auswahl und Projektende stimmen dadurch weiter.
  - `versatz` entsteht nur beim Teilen oder Kürzen am Anfang: Der Inhalt bleibt dabei an seiner Stelle im Song.
  - Helfer: `Clip::loop_werte()`, `durchgang()`, `inhalt_bei(t)` und `abschnitte()` (ein Iterator ohne Reservierung).
  - Ohne Loop wird nichts Neues geschrieben. Alte Projekte laden unverändert; das prüft ein Test.
  - `AudioClip.wiederholen` bleibt mit seiner alten Bedeutung (Sample innerhalb des Clips wiederholen). Begründung unter „Vertragsänderungen“.
- **Engine:**
  - **MIDI:** Die Steuerung (nicht der Audio-Thread) rollt die Noten jedes Durchgangs zu eigenen Noten aus. Jede Note endet spätestens an der Grenze ihres Durchgangs, so bleibt nichts hängen. Dieselbe Note an der Grenze bekommt erst Noten-Aus, dann Noten-An im selben Sample. Noten hinter dem Ende des Inhalts klingen nicht.
  - **Audio:** spielt sample-genau je Durchgang auf dem Schlagraster; die Grenze darf mitten im Block liegen, ohne Drift über viele Durchgänge. Ist ein Durchgang länger als das Sample, bleibt der Rest still und der nächste Durchgang spielt wieder.
  - Blenden gelten für den ganzen Clip: Einblende am Anfang des ersten Durchgangs, Ausblende am Ende des letzten.
  - An den Loop-Grenzen gibt es keine zusätzliche 2-ms-Blende (wie beim bisherigen `wiederholen` und in Logic).
- **Bedienung:**
  - **Loop ziehen:** obere Hälfte der rechten Kante. Gezogen wird auf das Raster, mit Strg frei. Zurück bis an das Ende des ersten Durchgangs hebt den Loop auf. Die untere Hälfte bleibt die Längenänderung; sie schneidet Wiederholungen ab und lässt den Loop stehen.
  - **Länge eines Durchgangs:** untere Hälfte der ersten Loop-Grenze (Logic: Ende der Region). Das Clipende bleibt dabei stehen.
  - **Teilen** (Schere, Strg+T) und **linker Rand** behalten den Loop. Bleibt keine Wiederholung übrig, wird der Clip wieder ein gewöhnlicher Clip; der Inhalt bleibt an seiner Stelle.
- **Zeichnung:** Wiederholungen sind etwas heller und haben eine feine dunkle Trennkante (Logic). Bei sehr kurzen Durchgängen gibt es eine helle Fläche statt vieler Striche. MIDI-Vorschau und Wellenform zeigen den Inhalt in jedem Durchgang. Der Audio-Editor zeigt Loop-Grenzen und Blenden ebenfalls.
- **Pianoroll** (nur das Nötigste, örtlich; die Pianoroll gehört Paket P):
  - Sie zeigt und bearbeitet nur den Inhalt eines Durchgangs. Der helle Bereich und das Lineal enden am Ende des Inhalts.
  - Bei einem Loop-Clip wächst der Clip nicht mehr mit, wenn Noten hinten herausragen.
  - Änderung: drei Zeilen über `clipgriffe::inhalt_bereich`.
- **Versionen:** Klartext „Clip ‚Hook‘ auf ‚Bass‘ wird wiederholt (Loop 1 Takt)“, „Loop 1 Takt → 2 Schläge“, „… wird nicht mehr wiederholt“.

### Aufbau

- `crates/osynth/src/clipgriffe.rs` (neu): Lage, Fangbereiche, Zeiger, Zeichnung und Ziehverhalten aller Griffe an einer Stelle. Die Konstanten oben (`FANG`, `ECKE`, `KANTE`, `DB_PRO_PUNKT`, `MIN_BREITE`) machen Änderungen leicht.
- `bearbeiten.rs`: `schleife_ziehen`, `durchgang_setzen`, `schleife_pruefen`, `einblenden_setzen`, `ausblenden_setzen`, `pegel_relativ`, `pegel_ausgang`; `clip_teilen` und `anfang_setzen` kennen den Loop.
- `arrangement.rs`: nur örtliche Aufrufe.
  - Eine Variante `Ziehen::Griff`.
  - Je ein Aufruf beim Überfahren, beim Ziehbeginn, beim Ziehen und beim Doppelklick.
  - Ein `schleife_pruefen` nach der Längenänderung.
  - Loop und Blenden in `wellenform_zeichnen` und `noten_vorschau`.
  - Rasterzeichnung, Spurköpfe und Ablegen sind nicht angefasst.
- `app.rs`: zwei Zeilen. `kopfleiste` bekommt die Auswahl, dazu kommt `sitzung_mut()` für das Beispiel `ansicht`.

## Wie getestet

`cargo test -p osynth-modell -p osynth-engine -p osynth -p projektstand`: **alle grün** (200 Tests, 0 Fehler). Die Fremdquellen für `osynth-stretch` liegen per Verweis unter `third_party/` (gitignored) aus dem Hauptcheckout.

Neue Tests:

| Bereich | Test | prüft |
|---|---|---|
| Modell | `loop_abschnitte`, `loop_feld_additiv` | Durchgänge mit/ohne Versatz, Unsinnswerte, alte JSON ohne Feld, Rundlauf |
| Engine (intern) | `midi_loop_noten_an_richtiger_stelle` | Noten je Durchgang an richtiger Stelle, Abschneiden an der Grenze, Noten hinter dem Inhalt stumm, Clip ab Mitte des Durchgangs |
| Engine (intern) | `midi_loop_grenze_mitten_im_block` | Blockgrößen 64/77/1000/4096 ergeben dieselben Ereignisse; Noten-Aus vor Noten-An an der Grenze; gleich viele An wie Aus |
| Engine | `audio_loop_wiederholt_den_durchgang` | sample-genau, Grenze mitten im Block, Versatz im Sample, Clip ab Mitte des Durchgangs, Durchgang länger als das Sample |
| Engine | `audio_loop_mit_blenden_und_pegel` | Blenden nur am Anfang und Ende des ganzen Clips, Pegel in jedem Durchgang |
| Engine | `echtzeit::loops_und_blenden_reservieren_nichts` | 3000 Blöcke mit Audio- und MIDI-Loops, Blenden, Pegel, Änderungen während der Wiedergabe, Cycle und Springen unter `assert_no_alloc`: 0 Reservierungen |
| Engine | `export::export_blenden_pegel_loop` | WAV-Export offline: Pegel nachgemessen −6,00 dB (±0,01), Blendenmitte halb, Durchgänge auf dem Schlag, Ende still; bitgleich mit der Wiedergabe im Prüfstand |
| Bearbeiten | `loop_griff_zieht_und_hebt_auf`, `durchgang_aendern`, `loop_teilen_und_linker_rand`, `blenden_und_pegel` | Modelländerungen |
| Bedienung | `tests/clipgriffe.rs` (7 Tests, simulierte Maus) | Ausblende ziehen und rückgängig, Einblende ziehen und per Doppelklick entfernen, Pegel mit Mehrfachauswahl relativ, MIDI-Clip ohne Pegelgriff verschiebt weiter, Loop oben rechts und Länge unten rechts, Durchgang ändern, Loop aufheben, Audio-Loop mit Blende, Doppelklick in die Mitte öffnet den Editor, Lautstärke-Feld im Editor (relativ, echtes Minus, Doppelklick 0 dB). Jedes Ziehen ist ein Undo-Schritt |
| projektstand | `klartext_loop` | Klartext der Versionen |

Hinweis zu den Bedientests: egui_kittest rechnet standardmäßig 0,25 s je Schritt. Damit erkennt egui keinen Doppelklick. Die neuen Tests und das Beispiel `ansicht` laufen darum mit `with_step_dt(1/60)`.

## Bilder

Neue Szene im Beispiel `ansicht`: `cargo run --release -p osynth --example ansicht -- <ordner> <breite> <höhe> <ppp> clips`. Sie zeigt Drums mit Einblende, Ausblende, −4,5 dB und drei Durchgängen, Keys mit Blenden und +2 dB sowie den Bass als MIDI-Loop. Der Editor ist offen, die Maus steht auf dem Lautstärke-Griff.

- `docs/bilder/arbeitsfluss/clips/clips-DP-2-2259x1271@1.7.png`
- `docs/bilder/arbeitsfluss/clips/clips-HDMI-A-1-1920x1080@1.0.png`

## Offen

- **Linker Rand bei einem Loop:** Das Fenster gleitet über den Loop (Inhalt bleibt im Song stehen, wie REAPER/Ableton). Logic ändert stattdessen den Inhalt des Durchgangs. Den Anfang des Durchgangs selbst kann man noch nicht verschieben, nur seine Länge (siehe Fragen).
- **Kein eigener Loop-Mauszeiger:** egui kennt keinen Kreispfeil. Es erscheint „Alias“ (Pfeil mit gebogenem Pfeil), dazu ein kleiner Kreispfeil und eine helle Kante am Griff.
- **Blendenform:** nur linear (wie die Engine). Kurvenformen (Logic: Krümmung per Ziehen mit Ctrl-Option) gibt es noch nicht.
- **MIDI-Clips** haben keinen Pegel- und keinen Blendengriff, nur den Loop.

## Vertragsänderungen

- **`osynth_modell::Clip` hat das neue Feld `schleife`.** Additiv für Dateien. **Aber:** Jedes `Clip { … }`-Literal im Code braucht jetzt `schleife: None`. Angepasst sind `app.rs` (2 Stellen), der Test in `bearbeiten.rs`, `projektstand/src/format.rs` und `Spur::clip_hinzufuegen`. Legen andere Pakete (S: Ablegen, B: Import) neue Literale an, fehlt beim Zusammenführen dort `schleife: None`. Der Compiler meldet das.
- **Warum nicht `AudioClip.wiederholen`:** Das Feld wiederholt das ganze Sample ab Sample-Anfang. Bei einem gekürzten oder geteilten Clip würde ein Loop dann nicht den sichtbaren Inhalt wiederholen. Für MIDI gibt es das Feld gar nicht. Ein Feld für beide Arten am Clip ist einfacher und richtig.
- **Engine-intern:** `RtAudioClip` hat zwei neue Felder, `schleife` und `schleife_anker` (crate-intern).
- **`AudioEditor::kopfleiste`** hat einen neuen Parameter `auswahl: &[String]`.
- **`App::sitzung_mut()`** ist neu (für Vorschauen).
- **`pianoroll.rs`:** drei Zeilen, nutzt `clipgriffe::inhalt_bereich`.

## Fragen an Steven

Version F zeigt diese Griffe nicht. Gebaut ist jeweils die Logic-Lösung bzw. die naheliegendste, alles in `clipgriffe.rs` leicht änderbar.

1. **Blendengriffe:** an den oberen Ecken des Clipkörpers (unter der Namenszeile), erscheinen beim Überfahren, Doppelklick entfernt die Blende. *Vorschlag: so lassen.* Alternative: Griffe ganz oben auf der Namenszeile wie in Logic 11. Dort würden sie den Namen verdecken.
2. **Clip-Lautstärke am Clip:** flacher Griff oben in der Mitte, senkrecht ziehen, Wert daneben. Logic hat dafür nur den Region-Inspector; der Griff kommt aus Cubase und Studio One. *Begründung:* ohne Taste auffindbar, kein Konflikt mit Strg/Alt (Raster aus, Kopieren). „Strg+Ziehen senkrecht“ hätte mit Strg = Raster aus kollidiert. *Vorschlag: so lassen.* Doppelklick setzt 0 dB.
3. **Loop-Griff:** obere Hälfte der rechten Kante, untere Hälfte bleibt Länge (wie Logic). *Vorschlag: so lassen.*
4. **Länge eines Durchgangs:** untere Hälfte der ersten Loop-Grenze (wie Logics Regionsende). *Vorschlag: so lassen.*
5. **Linker Rand bei Loop:** Der Inhalt bleibt im Song stehen, das Fenster gleitet (auch nach links über den Anfang hinaus). *Vorschlag: so lassen*, weil es zum Teilen passt. Logic würde den Inhalt des Durchgangs mitkürzen.
6. **Keine 2-ms-Kantenblende an Loop-Grenzen** (nahtlose Loops bleiben nahtlos; ein hart geschnittener Durchgang kann knacken). *Vorschlag: so lassen*, wie Logic.
7. **Zeigerform am Loop-Griff:** „Alias“-Zeiger plus kleiner Kreispfeil im Clip. Reicht das?

## Testschritte für Steven von Hand (mit Ton: leise anfangen)

1. **Leise anfangen:** Systemlautstärke runter, Kopfhörer-Modus bleibt an. Dann `cargo build --release -p osynth -p osynth-plugin-worker && ./target/release/osynth`.
2. `material/drums_120bpm.wav` importieren. Mit der Maus über den Clip fahren: Oben links und rechts erscheinen runde Griffe, oben in der Mitte ein flacher.
3. Rechten runden Griff nach links ziehen: Die Ausblende erscheint, die Wellenform wird zum Ende hin kleiner. Leertaste: Der Loop blendet aus. Doppelklick auf den Griff: Die Blende ist weg. Strg+Z bringt sie zurück.
4. Flachen Griff in der Mitte nach unten ziehen: Der Wert steht daneben („−6,0 dB“), die Wellenform wird kleiner, es wird leiser. Doppelklick: 0 dB.
5. Zwei Clips mit Umschalt wählen, am Griff des einen ziehen: Beide ändern sich um gleich viel.
6. Doppelklick in die Clipmitte: Im Reiter „Editor“ steht „Lautstärke“. Ziehen ändert den Wert, Umschalt fein.
7. Obere Hälfte der rechten Clipkante nach rechts ziehen: Der Clip wiederholt sich (hellere Durchgänge mit feiner Kante). Abspielen: lückenlos. Untere Hälfte der Kante: Die Länge ändert sich wie bisher.
8. MIDI-Clip mit Serum zeichnen, ein paar Noten setzen, auch eine lange über das Ende hinaus. Oben rechts aufziehen und abspielen: Die Noten wiederholen sich, keine Note hängt. Stop während einer Note: Alles ist aus.
9. Strg+B exportieren und die Datei anhören: Sie klingt wie die Wiedergabe.
