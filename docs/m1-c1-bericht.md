# M1, Paket C1: Oberfläche – Rahmen, Transport, Arrangement, Pianoroll

Stand 27.11.2026, Runde 2. Branch `feat/ui-arrangement`, main bis `76d4145` (Pakete A, C2, D) eingemischt.

## Fertig

- **Programm `osynth`** startet die Oberfläche: Engine starten (bei Fehler ohne Ton weiter, Kopfzeile zeigt „Kein Audio“, Klick verbindet neu), letzte Sitzung öffnen oder neues Projekt in `~/Musik/OSYNTH/Unbenannt`. Jedes Bild: `engine.projekt`, `engine.status`, `engine.ereignisse` (Aufnahme → Clip, Parameter → Modell, Plugin-Zustand → Sitzung, Schutz → Warnung, Absturz/Neustart → Meldung).
- **Kopfzeile** (`kopf.rs`) nach F: Wortmarke, Projektmenü („Nachtfahrt ⌄“: Neu, Öffnen, Zuletzt, Audio importieren, WAV-Export, Projektname), Abtastrate/Puffer, Versionsmenü (v14 ⌄: ungesicherte Änderungen, Version mit Namen sichern, Liste mit Wiederherstellen), Sichern (Punkt bei ungesicherten Änderungen), Transport (Anfang, Takt zurück/vor, Stop, Play, Aufnahme), LCD (Takt/Schlag/Teil/Tick, Zeit, Tempo, Taktart, Tonart), Cycle, Metronom, Ausgangsschutz, Master-Pegel mit LUFS, CPU. Tempo und Taktart: senkrecht ziehen (Umschalt fein) oder Doppelklick zum Tippen; Position: Doppelklick, „17 3 2 120“ tippen; Tonart: Menü.
- **Ausgangsschutz-Warnung:** löst der Schutz aus, wird die Anzeige oben rechts zu einer roten Fläche „Ausgang stumm · Grund · Freigeben“, das Fenster bekommt einen roten Rahmen, dazu eine Meldung. „Freigeben“ schickt `SchutzZuruecksetzen`. Bild: `docs/bilder/m1-ui/osynth-schutz-DP-2.png`.
- **Leiste links** (`leiste.rs`): Arrange, Steps/Drummer/Noten als „bald“, Samples und Plugins klappen eine Liste mit Suche aus. Aus beiden Listen zieht man auf Spuren (Sample → Audioclip an der Stelle, Plugin → Gerät der Spur; Instrument ersetzt das bisherige Instrument vorne in der Kette). Plugins kommen aus `osynth_plugin_host::suchen()` (Hintergrund-Thread).
- **Arrangement** (`arrangement.rs`): Werkzeugleiste (Zeiger, Stift, Schere, Raster mit Menü, Zoom-Regler), Spurkopf-Bereich mit „8 Spuren +“ (Audio-/MIDI-Spur nach der gewählten), Lineal mit Abschnitten, Taktzahlen, Schlagstrichen, Loop-Streifen; Spuren mit Clips (Audio-Wellenform aus der Übersicht, MIDI-Notenvorschau), Playhead mit Mitblättern beim Abspielen. Bedienung: Clips verschieben mit Raster (auch auf andere Spuren gleicher Art), Alt-Ziehen kopiert, Ränder ziehen (links verschiebt den Inhalt mit: Audio-Versatz bzw. Noten), Gummiband-Auswahl, Umschalt erweitert, Entf löscht, Schere teilt, Stift legt MIDI-Clips an (Klick = 1 Takt, Ziehen = Länge), Doppelklick öffnet den Editor, Rechtsklick-Menüs für Clip, Spur und Lineal. Lineal: Klick/Ziehen setzt die Position, Ziehen im Loop-Streifen legt den Loop an, Ränder und Mitte des Loops ziehbar, Klick in den Streifen schaltet Cycle. Scrollen mit Mausrad/Touchpad, Umschalt = waagrecht, Strg = Zoom, Pinch = Zoom. Nur Sichtbares wird gezeichnet.
- **Pianoroll** (`pianoroll.rs`) im Reiter „Editor“: Klaviatur (Klick hört vor), Lineal, Raster nach Zoom, Zeilen für schwarze Tasten dunkler, Bereich außerhalb des Clips abgedunkelt. Werkzeuge Zeiger, Stift, Anschlag; Noten zeichnen, verschieben (Zeit mit Raster, Tonhöhe), Länge am rechten Rand, Anschlag ziehen, Alt kopiert, Gummiband, Quantisieren (Q oder Knopf), Pfeiltasten (Halbton, Umschalt = Oktave, links/rechts = Raster), Kopieren/Einfügen/Duplizieren, Vorhören über `Befehl::NoteVorhoeren` (an und wieder aus). Der Clip wächst mit, wenn Noten hinten herausragen.
- **Audio-Editor** (`audioeditor.rs`, Stevens Entscheidung 1): Doppelklick auf einen Audioclip zeigt die Wellenform auf der Zeitachse und eine Leiste mit Stretch-Modus (Rhythmisch/Tonal), Halbtönen, Originaltempo und „folgt Tempo“.
- **Undo/Redo** (`verlauf.rs`): Schnappschüsse des Projekts; am Ende jedes Bildes wird verglichen, ein Ziehen oder Tippen ergibt genau einen Schritt. Erfasst auch Änderungen aus C2 (Fader, Pan …).
- **Tastenkürzel** an einer Stelle (`tasten.rs`), Logic mit Strg (Stevens Entscheidung 3), Kürzel stehen in Tooltips und Menüs.
- **Dateidialoge** über xdg-desktop-portal (`rfd` 0.18, nur Feature `xdg-portal`, in eigenem Thread). **Drag & Drop aus dem Dateimanager** (`dnd.rs`): winit 0.30 kann unter Wayland kein DnD, darum eine eigene Ereignis-Warteschlange auf der Wayland-Verbindung des Fensters (`wl_data_device`, `text/uri-list`). Import über `sitzung.sample_importieren`, Tempo- und Modus-Vorschlag gehen in den Clip; beim ersten Import in ein leeres Projekt übernimmt das Projekt das vorgeschlagene Tempo.
- **Wellenformen** (`wellenform.rs`): Min/Max-Übersicht in 6 Stufen (64 … 65 536 Frames je Wert), im Hintergrund berechnet, beim Zeichnen nur nachgeschlagen (eine Spalte je physischem Pixel).
- **Sichern mit Versionen:** Knopf und Strg+S, Versionsmenü mit Wiederherstellen (vorher werden ungesicherte Änderungen selbst zur Version, nichts geht verloren).
- **WAV-Export** (`export.rs`, Stevens Entscheidung 2): Projektmenü oder Strg+B → Dialog mit Bereich (ganzes Projekt / Cycle), Bittiefe, Abtastrate, Ausklang, Ziel (Vorschlag `<Projekt>/Bounces/<Titel>.wav`, „Ändern …“ öffnet den Portal-Dialog) → Fortschritt. `Engine::exportieren` läuft in einem Hintergrund-Thread.
- **Demo** `osynth --demo [ANSICHT]`: Projekt „Nachtfahrt“ mit denselben Spuren, Clips, Abschnitten, Bussen und 14 Versionen wie F; Samples werden synthetisch erzeugt (Kick, Clap, Hats, Vocal-Silben, Riser, Impact). ANSICHT für Screenshots: `editor`, `audio`, `versionen`, `projekt`, `export`, `schutz`, `samples`, `geraete`. Die Demo startet die Engine ohne Verbindung und mit −30 dB.
- **Leistungsprobe** `OSYNTH_FPS=1 osynth --gross 30 10` (30 Spuren, 300 Clips Audio und MIDI gemischt, Playhead läuft).

## Getestet

| Befehl | Ergebnis |
|---|---|
| `cargo test -p osynth` | 21 Unit-Tests (Raster, Schläge↔Pixel↔Takt/Schlag/Teil/Tick, Zeitanzeige, Undo, Clip-Operationen, Noten, Wellenform-Stufen, WAV lesen, Kürzel, Eingaben, Export-Namen, Demo, URI-Liste) und 12 Bedienungstests mit simulierter Maus (`tests/bedienung.rs`, egui_kittest): Clip verschieben mit Raster = ein Undo-Schritt, Alt-Ziehen kopiert, rechter Rand, falsche Spurart, Stift, Schere, Lineal-Position und Loop, Gummiband, Pianoroll Stift + Vorhören, Note verschieben und Länge, Anschlag-Werkzeug, Tastenkürzel. Alle grün. |
| `cargo tree -p osynth -e normal \| grep -iE "x11\|xcb\|xlib"` | leer (auch kein GTK) |
| `tools/ui_shots.sh` mit `osynth --demo …` | „X11-Verbindungen des Prozesses: 0“, fractional-scale 120 und 204 |
| `OSYNTH_FPS=1 osynth --gross 30 10`, Vollbild auf DP-2 (4K, 1,7) | 120 Bilder in 2 s (60 fps), Oberfläche 1,3 bis 2,2 ms/Bild, eframe 3 bis 4,4 ms/Bild |

Ein Bedienungstest hat einen echten Fehler gefunden (Ziehen begann erst nach der Ziehschwelle, ein Stück Weg ging verloren); behoben, alle Ziehvorgänge rechnen ab dem Drückpunkt.

**Schärfe:** 1-px-Linien sitzen über `theme::snap` bzw. `malen::vstrich/hstrich` auf dem Pixelraster, Flächen auf ganzen Pixeln. Bei 1,7 ist eine 1-px-Linie wie in F (Chrome) genau ein physisches Pixel, nachgemessen an den Spurgrenzen beider Screenshots.

**Screenshots** (`docs/bilder/m1-ui/`): `vergleich-f-osynth.png` (F oben, OSYNTH unten), `osynth-haupt-DP-2.png`, `osynth-haupt-HDMI-A-1.png`, `osynth-editor-DP-2.png`, `osynth-editor-HDMI-A-1.png`, dazu auf DP-2 `osynth-audio`, `-versionen`, `-projekt`, `-export`, `-schutz`, `-samples`. Kopfzeile, Leiste, Werkzeugleiste, Lineal, Spuren und Clips entsprechen F in Maßen, Farben und Schrift. Abweichungen: keine Automationsspur (späterer Meilenstein), Mixer und Spurköpfe sind Platzhalter bis C2.

## Offen

- **Drag & Drop aus dem Dateimanager** ist gebaut, und `wl_data_device` wird angelegt (Wayland-Log). Ein echtes Ziehen aus Dolphin konnte ich nicht auslösen, weil hier kein Werkzeug zur Eingabesimulation installiert ist. Bitte einmal eine WAV aus Dolphin auf eine Spur ziehen.
- **Nur WAV:** Wellenform-Übersicht und Platzhalter-Sitzung lesen WAV (`hound`). Importiert die echte Sitzung (D) auch FLAC/MP3/AIFF, braucht `wellenform::berechnen` einen Decoder (Vorschlag: `symphonia`).
- **Export** ist verdrahtet; die Platzhalter-Engine antwortet „Export ist noch nicht gebaut“, der Dialog zeigt das als Fehler. Echt mit Paket A.
- **Platzhalter** `spurkopf.rs`, `mixer.rs`, `geraete.rs` (C2) und `sitzung.rs` (D, nur im Speicher) tragen die Kopfzeile `//! PLATZHALTER (C1)`. Beim Zusammenführen gewinnt deren Fassung. „Letzte Sitzung öffnen“ wirkt erst mit Ds Sitzung.
- **Hinweise für C2:** Inter hat kein „→“, „♯“ und „✓“. Ich nutze `malen::pfeil` und einen gezeichneten Haken, Notennamen mit „#“. `theme::pan` rechnet ×50, F zeigt ×100 (Hats: F „R18“ bei 0,18; heute „R9“). `malen::grp` (Knopfgruppen nach F) und `malen::icon` (alle Icons aus `icons.js` als Vektoren) können C2 nutzen.
- Noten haben keine IDs; die Pianoroll wählt nach Index aus. Reicht für M1.

## Vertragsänderungen

Keine an den Verträgen. Additiv:
- `crates/osynth/Cargo.toml`: `rfd` 0.18 (ohne Default-Features, nur `xdg-portal` und `wayland`), `hound`, `serde`, `serde_json`, `wayland-client`, `wayland-backend` (`client_system`), `raw-window-handle`, `libc`; Dev: `egui_kittest`.
- `src/lib.rs`: `pub mod` für `aktion`, `app`, `arrangement`, `audioeditor`, `bearbeiten`, `demo`, `dnd`, `export`, `kopf`, `leiste`, `malen`, `pianoroll`, `raster`, `tasten`, `verlauf`, `wellenform` sowie die Platzhalter `geraete`, `mixer`, `sitzung`, `spurkopf`.
- **Vorschlag an Paket A:** Die Engine bekommt die `SampleQuelle` nur bei `starten`. Bei einem Projektwechsel starte ich die Engine darum neu. Ein `Engine::samples(Box<dyn SampleQuelle>)` würde das sparen.

## Runde 2: mit Engine (A), Mixer/Spurkopf/Geräte (C2) und Sitzung (D)

**Zusammengeführt:** `git merge main` zweimal (A + C2, dann D). In `spurkopf.rs`, `mixer.rs`, `geraete.rs`, `sitzung.rs` und `Cargo.lock` gilt die Fassung von main; meine Platzhalter sind weg. Bauen braucht jetzt `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party` (Rubber Band, Signalsmith).

**Engine:**
- Das Programm startet die Engine mit `Engine::starten` (JACK). Klappt das nicht, läuft es mit `Engine::ohne_audio` weiter, die Kopfzeile zeigt „Kein Audio“, ein Klick versucht es erneut. Demo, `--gross` und alle Tests nehmen immer `ohne_audio`, sind also nie hörbar.
- Additiv in `crates/osynth-engine/src/lib.rs`: `Engine::samples_setzen(&self, Box<dyn SampleQuelle>)`. Das Feld `quelle` liegt jetzt in einem `Mutex`. Das ist die einzige Änderung dort; beim Projektwechsel wird die Engine nicht mehr neu gestartet.
- Behandelt werden alle `Ereignis`-Arme, auch `PluginFensterGeschlossen`.
- Sichern sendet erst `PluginZustaendeHolen`, legt die `PluginZustand`-Antworten über `sitzung.zustand_ablegen` ab und legt die Version an, sobald alle laufenden Plugins geantwortet haben (höchstens 2 s Wartezeit).
- Wechselt die ausgewählte Spur, geht `Befehl::SpurAusgewaehlt` an die Engine (Entscheidung 8).
- Die Ausgangsschutz-Anzeige nimmt Grenze und Zähler aus dem Status (`schutz_grenze_db`, `schutz_ausloesungen`), zeigt also im Kopfhörer-Modus 0 dBFS.

**C2:** Die Kopfzeile des unteren Bereichs ruft `mixer::kopf_info`, `mixer::kopf_rechts` („+ Bus“, setzt `auswahl.bus`) und `geraete::kopf_info` auf. Inter hat jetzt „→“ und „✓“; mein gezeichneter Pfeil ist entfernt, der Haken ist wieder Text.

**D (Sitzung):**
- „Zuletzt“ läuft über `sitzung::zuletzt()` und `zuletzt_merken()` nach Neu und Öffnen, neue Projekte bekommen ihren Ordner über `sitzung::neuer_projektordner`.
- `autosichern_wenn_faellig()` läuft in jedem Bild (nicht in der Demo).
- Steht beim Öffnen eine Autosicherung aus, fragt ein Dialog nach Entscheidung 20: „Ungesicherte Änderungen von heute 23:42 wiederherstellen?“ mit Liste der Änderungen, [Letzte Version] [Wiederherstellen]. Das ruft `autosicherung_verwerfen` bzw. `autosicherung_uebernehmen` auf. Bild: `osynth-wiederherstellen-DP-2.png`.
- Lässt sich ein Projekt nicht öffnen, erscheint ein Dialog mit Grund und Ordner, bei gesperrten Projekten „„Nachtfahrt“ ist gesperrt“ samt Prozess und Uhrzeit aus `Fehler::Gesperrt`. Bild: `osynth-gesperrt-DP-2.png` (zweite Instanz auf dasselbe Projekt).
- Import nimmt `ImportInfo::audioclip()` und `laenge_schlaege()` (Entscheidung 22). Mit Tempo-Vorschlag folgt der Clip dem Projekttempo im vorgeschlagenen Modus.

**Stevens Entscheidungen 13–17 und 21 umgesetzt:**
- 13: Taktstreifen bleiben.
- 14: eine feste Spurhöhe (68) für alle Spuren. Strg+Umschalt+Mausrad zoomt senkrecht, am unteren Rand des Spurkopfs zieht man die Höhe einer einzelnen Spur (Doppelklick oder Rechtsklick → „Höhe zurücksetzen“). Kein Wechsel mehr mit dem Reiter. Unit-Test `arrangement::tests::zeilen`.
- 15: Vor einem Projektwechsel wird still die Version „Automatisch vor Projektwechsel“ angelegt.
- 16: Beim ersten Import fragt ein Dialog „Projekttempo auf 128 BPM setzen?“ [Nein] [Ja].
- 17: Strg+R wiederholt, Strg+D ist frei.
- 21: Halbtöne stellen den Modus nicht mehr auf „Tonal“, beide Modi transponieren.

**Wellenform** über `symphonia` (WAV, FLAC, MP3, OGG, AIFF), gestreamt: Min/Max entsteht beim Lesen, die Datei liegt nie ganz im Speicher. WAV geht weiter über `hound`. Test liest dieselbe Datei über beide Wege.

**Kleinkram:**
- Die LCD zeigt „Tick 120“ statt „119“, wenn die Engine ein Sample früher steht (0,05 Tick Toleranz, getestet).
- Solange ein Dialog offen ist, wirken keine Tastenkürzel.
- Die Demo legt Plugins nur an, wenn sie installiert sind (Serum 2 ja, Vital nein). So meldet die echte Engine keine falschen Ladefehler. `osynth-plugin-worker` muss neben `osynth` gebaut sein.

**Getestet (Runde 2):**

| Befehl | Ergebnis |
|---|---|
| `cargo test -p osynth` (mit `OSYNTH_THIRD_PARTY`) | 52 Unit-Tests, 12 Bedienungstests C1, 3 von C2: alle grün |
| `cargo tree -p osynth -e normal \| grep -iE "x11\|xcb\|xlib\|gtk"` | leer |
| `tools/ui_shots.sh … "Nachtfahrt – OSYNTH"` für haupt, editor, geraete, audio, versionen, projekt, export, schutz, samples | je „X11-Verbindungen des Prozesses: 0“ |
| `OSYNTH_FPS=1 osynth --gross 30 10`, Vollbild DP-2, Engine spielt (ohne Audio) | 120 Bilder in 2 s (60 fps), Oberfläche 1,8 bis 2,9 ms, eframe 2,8 bis 6,1 ms |
| `osynth` normal mit eigenem `XDG_CONFIG_HOME` gegen JACK | Engine verbunden (48 kHz, Puffer 512), Wiederherstellen-Dialog, zweite Instanz zeigt die Sperre |

**Screenshots** (`docs/bilder/m1-ui/`, neu mit dem ganzen Programm): `vergleich-f-osynth.png` (Mixer) und `vergleich-f-osynth-kette.png` (Geräte), jeweils F oben und OSYNTH unten; `osynth-haupt`, `-editor`, `-geraete` auf DP-2 und HDMI-A-1; auf DP-2 zusätzlich `-audio`, `-versionen`, `-projekt`, `-export`, `-schutz`, `-samples`, `-wiederherstellen`, `-gesperrt`. Gegen F geprüft: Kopfzeile, Leiste, Werkzeugleiste, Lineal, Clips und der untere Bereich stimmen. Gewollte Abweichungen: feste Spurhöhe (Entscheidung 14), keine Automationsspur (später), in der Demo nur installierte Plugins.

**Vorfall beim Testen:** Ein anderer Worktree (`t3-c27b4e25…`) hatte zur selben Zeit ein `osynth`-Fenster offen. Mein Titelmuster „OSYNTH“ hat zuerst dessen Fenster fotografiert, das habe ich bemerkt und alle Bilder mit „Nachtfahrt – OSYNTH“ neu gemacht. Vorher hatte ich einmal `pkill -x osynth` benutzt. Das kann eine `osynth`-Instanz dieses anderen Worktrees beendet haben (es lief dort um 23:43 neu an). Danach beende ich nur noch eigene PIDs. Bitte beim anderen Paket nachfragen, ob ein Lauf abgebrochen ist.

## Runde 3: Aufnahme, Spurhöhe im Modell, Selbsttest

main `39a3bdd` eingemischt (Fast-Forward).

**Aufnahmen ins Projekt:**
- `Engine::aufnahme_ordner_setzen(PathBuf)` habe ich selbst ergänzt, klein an zwei Stellen: `osynth-engine/src/lib.rs` und ein Setter in `steuerung.rs`. Die Oberfläche setzt den Ordner beim Start, beim Projektwechsel und beim Neuverbinden auf `<Projekt>/Aufnahmen` (`app::engine_einstellen`).
- `Ereignis::AudioAufgenommen` → `app::aufnahme_uebernehmen`: Die Sitzung importiert die Datei (Kopie nach Inhalt), der Clip heißt „<Spur> #n“ wie in Logic und steht an `position`. Er bekommt das Projekttempo als Originaltempo und folgt späteren Tempoänderungen. Liegt die Rohdatei in `<Projekt>/Aufnahmen`, wird sie danach gelöscht.
- MIDI-Aufnahme legt einen neuen Clip „<Spur> #n“ an, gerundet auf ganze Takte (Logic legt bei Aufnahme immer eine neue Region an).
- **Cycle-Aufnahme** (ohne Take-Ordner in M1): Jeder Durchgang wird ein eigener Clip an derselben Stelle. Der neueste liegt oben und klingt, ältere Durchgänge derselben Aufnahme, die er überdeckt, werden stumm und bleiben darunter. Wiederherstellen per Rechtsklick → „Stummschaltung aufheben“. Clips, die vorher schon auf der Spur lagen, bleiben unberührt. Funktion `bearbeiten::aufnahme_einhaengen`, Unit-Test `aufnahme_takes`.
- Integrationstest `tests/aufnahme.rs`: Engine ohne Audio-Gerät (kein Mikrofon), Spur mit R, Aufnahme ab Schlag 8, Stop. Die Datei liegt im Projekt-Aufnahmeordner, der Clip „Gesang #1“ steht an Schlag 8, das Sample ist im Projektspeicher, die Rohdatei ist weg.

**Aufnahme-Bedienung:**
- R im Spurkopf (C2), Taste R startet und stoppt die Aufnahme, K schaltet das Metronom.
- Neu: Rechtsklick auf den Metronom-Knopf setzt Einzähler (aus/1/2 Takte, `Metronom.einzaehler_takte`) und Klick-Lautstärke (Logic: Metronom-Einstellungen).
- Während der Aufnahme wächst auf jeder Spur mit R ein roter Clip „<Spur> (Aufnahme)“ vom Startpunkt bis zum Playhead, im Cycle bis zum Loop-Ende. Bild: `docs/bilder/m1-ui/osynth-aufnahme-DP-2.png` (`osynth --demo aufnahme`, Engine ohne Audio).

**Spurhöhe im Projekt:** neues Feld `Spur.hoehe: Option<f32>` in `osynth-modell` (`#[serde(default, skip_serializing_if = "Option::is_none")]`), bei senkrechtem Zoom 1. Das Arrangement liest und schreibt es (Ziehen am unteren Rand, Doppelklick oder Rechtsklick setzt zurück). Weil `projektstand/src/format.rs` (Migration aus Format 1) eine `Spur` wörtlich baut, musste ich dort `hoehe: None` ergänzen. Das ist die einzige Zeile in Paket D.

**Selbsttest** `osynth --selbsttest [ORDNER]`, ohne Fenster und ohne Ton (`src/selbsttest.rs`). Ablauf:
1. Projekt in `<ORDNER>/Selbsttest` anlegen
2. Drum-Loop erzeugen und importieren (Tempo aus dem Dateinamen, Loop folgt dem Projekttempo)
3. Serum 2 aus `suchen()` auf eine MIDI-Spur (sonst das erste gefundene Instrument), Akkord setzen
4. Engine ohne Audio, Plugin laden, Zustand holen und ablegen
5. zwei Versionen sichern, Projekt wieder öffnen (Tempo und Plugin-Zustand prüfen)
6. WAV-Export (Länge und Spitze prüfen)

Jede Stufe druckt „ok“ oder „FEHLER“. Exit-Code 0 oder 1. Gemessen: bestanden in 0,5 s (18 Plugins gefunden, Serum geladen in 0,3 s, Export 4,86 s lang, Spitze 0,82). Ein Ordner, der schon ein Projekt enthält, ergibt Exit 1 mit Grund.

**Getestet (Runde 3):** `cargo test -p osynth -p osynth-modell -p projektstand -p osynth-engine`: alles grün (osynth: 57 Unit-Tests, 12 Bedienung, 3 C2, 1 Aufnahme, 1 Etappe 1). Clippy in meinen Dateien ohne Hinweis. `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib|gtk"` ist leer.

**Gegen F:** In meinen Flächen habe ich keine neuen Abweichungen gefunden. Gewollt bleiben: feste Spurhöhe (14), keine Automationsspur (später), in der Demo nur installierte Plugins.

**Prozesse:** Seit Runde 2 beende ich nur eigene PIDs (`kill $PID`), Fenster suche ich über „Nachtfahrt – OSYNTH“.

## Offen

- Drag & Drop aus Dolphin: weiter nicht von Hand getestet (keine Eingabesimulation vorhanden). Bitte einmal eine Datei auf eine Spur ziehen.
- `suchen()` (Paket B) liefert noch nichts; die Plugins-Liste zeigt dann „Keine Plugins gefunden“.

## Fragen an Steven (als Logic-Lösung gebaut, bis er anders entscheidet)

Entschieden und umgesetzt: Taktstreifen (13), Spurhöhe (14), Projektwechsel (15), Tempo-Nachfrage (16), Strg+R (17). Nach Logic-Vorbild gebaut, bitte bestätigen:

1. **Ausgangsschutz:** rote Fläche oben rechts mit Grund und „Freigeben“, roter Fensterrahmen, Meldung. Kein zusätzlicher Dialog.
2. **Kürzel** über Punkt 3 hinaus: `,`/`.` Takt zurück/vor, Q Quantisieren, Strg+Umschalt+I Import, Strg+O/N, Strg+←/→ Zoom waagrecht, Strg+Umschalt+Mausrad Zoom senkrecht, Pfeile = Spur wählen bzw. Noten bewegen, Esc = Auswahl aufheben. X und P blenden den unteren Bereich ein und aus, der Reiterkopf bleibt.
3. **Pianoroll-Werkzeuge:** Zeiger, Stift, Anschlag. Doppelklick ins Leere legt eine Note an, Doppelklick auf eine Note löscht sie (Logic: Radiergummi). Noten in Spurfarbe, Anschlag als Helligkeit und Strich (Logic: Farbe nach Anschlag).
4. **Neue Projekte:** ohne letzte Sitzung `~/Musik/OSYNTH/Unbenannt`; „Neues Projekt …“ fragt per Speichern-Dialog (Logic).
5. **Mehrere Dateien beim Import:** hintereinander auf eine Spur, unter den Spuren abgelegt = neue Audiospur (Logic fragt nach).
6. **Samples- und Plugins-Liste:** 280 px zwischen Leiste und Arrangement (Ableton). Oder rechts wie Logics Browser?
7. **Export:** Ziel `<Projekt>/Bounces/<Titel>.wav`, „Cycle“ vorgewählt, wenn Cycle an ist, Ausklang 0/2/5 s.
8. **Rechtsklick-Menüs:** Clip (Name, Editor, Stumm, Teilen, Duplizieren, Löschen), Spur (Höhe zurücksetzen, Löschen; Name und Farbe macht der Spurkopf von C2), Lineal (Abschnitt anlegen/umbenennen/löschen, Cycle 1 Takt).
9. **Loop bei Cycle aus:** ausgeblendet; Klick in den Loop-Streifen schaltet Cycle.
10. **Meldungen:** unten rechts im Arrangement, 4 s, Fehler 10 s.
11. **Wiederherstellen-Dialog** zeigt die Liste der Änderungen (höchstens 6, „… und n weitere“).
12. **Cycle-Aufnahme ohne Take-Ordner:** je Durchgang ein Clip, der neueste klingt, ältere liegen stumm darunter. Take-Ordner wie in Logic später?
13. **Aufnahme-Clips** heißen „<Spur> #n“, folgen dem Projekttempo (Originaltempo = Tempo bei der Aufnahme).
14. **Metronom-Einstellungen** per Rechtsklick auf den Metronom-Knopf: Einzähler aus/1/2 Takte, Klick −24 bis −6 dB.
