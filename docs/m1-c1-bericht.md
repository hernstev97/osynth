# M1, Paket C1: Oberfläche – Rahmen, Transport, Arrangement, Pianoroll

Stand 27.11.2026. Branch `feat/ui-arrangement` (auf main `f22372f`).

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

## Fragen an Steven (jeweils als Logic-Lösung gebaut, leicht änderbar)

1. **Taktstreifen im Arrangement:** F zeigt an jedem Takt einen 20 px breiten helleren Streifen. Er entsteht in F durch einen CSS-Zufall: die Klasse `.bar` ist doppelt belegt. Ich habe ihn übernommen. Behalten, oder nur 1-px-Taktlinien wie Logic?
2. **Spurhöhe:** In F sind die Spuren beim Mixer 68 hoch und bei der Geräte-Kette 80. Gebaut wie F (Mixer 68, sonst 80). Oder eine feste Höhe mit senkrechtem Zoom wie Logic?
3. **Ausgangsschutz:** rote Fläche oben rechts mit Grund und „Freigeben“, roter Fensterrahmen, Meldung. Reicht das, oder zusätzlich ein Dialog?
4. **Kürzel über deine Liste hinaus:** `,`/`.` Takt zurück/vor, Strg+D Duplizieren (Logic: Cmd+R „Wiederholen“; lieber Strg+R?), Q Quantisieren, Strg+Umschalt+I Import, Strg+O/N, Strg+←/→ Zoom, Pfeile = Spur wählen bzw. Noten bewegen, Esc = Auswahl aufheben. X und P blenden den unteren Bereich aus und ein (Logic), der Reiterkopf bleibt stehen.
5. **Pianoroll-Werkzeuge:** Zeiger, Stift, Anschlag. Doppelklick ins Leere legt eine Note an, Doppelklick auf eine Note löscht sie (wie Ableton; Logic nimmt dafür den Radiergummi). Rechtsklick = Menü. Noten in Spurfarbe, Anschlag als Helligkeit und Strich (Logic färbt nach Anschlag rot bis blau).
6. **Neue Projekte:** Start ohne letzte Sitzung legt `~/Musik/OSYNTH/Unbenannt` an. „Neues Projekt …“ fragt per Speichern-Dialog nach Ort und Namen (Logic).
7. **Projektwechsel mit ungesicherten Änderungen:** wird automatisch als Version gesichert statt nachzufragen (mit Versionen geht so nichts verloren).
8. **Import:** Das Tempo aus dem Dateinamen übernimmt das Projekt beim ersten Import automatisch (Logic fragt). Mehrere Dateien landen hintereinander auf einer Spur (Logic fragt: nacheinander oder neue Spuren). Ablage unter den Spuren legt eine neue Audiospur an.
9. **Samples- und Plugins-Liste:** klappt 280 px breit zwischen Leiste und Arrangement aus (Ableton-Browser). Samples = Samples des Projekts plus „Importieren“. Oder lieber rechts wie Logics Browser?
10. **Export:** Ziel vorgeschlagen als `<Projektordner>/Bounces/<Titel>.wav` (Logic), Bereich „Cycle“ ist vorgewählt, wenn Cycle an ist; Ausklang 0/2/5 s.
11. **Rechtsklick-Menüs:** Clip (Name, Im Editor öffnen, Stumm, Am Playhead teilen, Duplizieren, Löschen), Spur (Name, Farbe, Löschen), Lineal (Abschnitt anlegen/umbenennen/löschen, Cycle 1 Takt). Abschnitte umbenennen auch per Doppelklick.
12. **Loop bei Cycle aus:** ausgeblendet wie Logic. Klick in den Loop-Streifen schaltet Cycle, Ziehen legt einen neuen Bereich an.
13. **Meldungen** (Import, Sichern, Plugin-Absturz): unten rechts im Arrangement, 4 s, Fehler 10 s, Klick schließt.
14. **Halbtöne ≠ 0** stellt den Modus auf „Tonal“, weil nur Rubber Band die Tonhöhe ändert. Einverstanden?
