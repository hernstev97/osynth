# OSYNTH Meilenstein 1: Pakete und Regeln

Stand 27.11.2026. Steven hat den Plan freigegeben. Dieses Dokument ist die gemeinsame Grundlage für alle, die an M1 bauen (auch Subagents). Lies es ganz, bevor du anfängst.

## Ziel

**Etappe 1, erste spielbare Fassung:** `osynth` startet mit der Oberfläche. Serum 2 auf einer MIDI-Spur mit Noten aus der Pianoroll, ein Audio-Loop auf einer Audiospur, Transport, Mixer mit Fadern, Speichern mit Versionen, WAV-Export.

**M1 vollständig:**
- Transport: Play, Stop, Aufnahme, Tempo, Loop, Metronom.
- Lineares Arrangement mit Audio- und MIDI-Spuren (keine Clip-/Session-Ansicht), Pianoroll.
- Plugins: CLAP und VST3, jedes fremde Plugin in einem eigenen Prozess. Serum 2 ist der erste Test. yabridge-Plugins sollen ungefähr laufen.
- Geräte-Kette unten wie in Ableton (Makroregler), Plugin-Fenster schweben (XWayland).
- Mixer mit Fadern, Pan, Sends und Bussen.
- Audioclips folgen dem Projekttempo, zwei Stretch-Modi: „Rhythmisch“ (Signalsmith Stretch), „Tonal“ (Rubber Band R3). Pitch je Clip in Halbtönen.
- Speichern und Laden mit Versionierung (`projektstand`), WAV-Export.
- **Ausgangsschutz:** schaltet bei extremen Pegeln (Standard **+18 dBFS**, in den Einstellungen änderbar; vorher +6 dBFS), NaN oder Inf sofort stumm und zeigt eine Warnung. Hintergrund: Steven hatte in Logic Ausreißer mit „700+ dB“.
- Plugin-Absturz kostet nichts: Spur spielt ohne Plugin weiter, Plugin startet mit seinem Zustand neu, Projekt bleibt unberührt.

Spätere Meilensteine, **nicht bauen, aber nicht verbauen:** Automation wie in Logic, Step-Sequencer wie in FL plus Drummer, Notenansicht, Varispeed, eigene native Plugins tief im Mixer (Channel-EQ).

## Technische Basis (freigegeben, nicht ändern)

- Rust für alles. Edition 2024, Workspace unter `crates/`.
- Oberfläche: egui 0.37 + wgpu, **nur Wayland, ohne AccessKit, null X11-Crates** im Programm `osynth`. Prüfen: `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` muss leer sein (`xkbcommon-dl` ist Wayland-Tastatur und erlaubt).
- Audio: PipeWire über die JACK-Schnittstelle (`jack`-Crate 0.14).
- Plugins: CLAP über `clack-host`, VST3 über die `vst3`-Bindings, je ein `osynth-plugin-worker`-Prozess, gemeinsamer Speicher mit Futex und Frist (`osynth-ipc`).
- Der Durchstich-Bericht `docs/durchstich-bericht.md` beschreibt, was belegt ist. `osynth-engine-probe` bleibt als Messwerkzeug unverändert stehen.

## Crates

| Crate | Inhalt | Paket |
|---|---|---|
| `osynth-modell` | Projektmodell, reine Daten. **Vertrag für alle.** | gemeinsam (Änderungen nur additiv, mit `#[serde(default)]`) |
| `osynth-engine` | Audio-Engine: Graph, Transport, Clips, MIDI, Mixer, Busse, Sends, Metronom, Ausgangsschutz, Aufnahme, Export | A Engine |
| `osynth-plugin-host` | Engine-Seite der Plugin-Prozesse: `Host` (Aufsicht), `PluginPlatz` (Echtzeit), Suche | B Plugins |
| `osynth-plugin-worker`, `osynth-ipc` | Plugin-Prozess, gemeinsamer Speicher | B Plugins |
| `osynth-stretch` | Time-Stretch und Pitch (Signalsmith, Rubber Band R3) | D Projekt |
| `projektstand` | Versionierung, auf `osynth-modell` umgestellt | D Projekt |
| `osynth` (Programm) | Oberfläche | C1 und C2, `sitzung.rs` von D |

Die öffentlichen Verträge stehen als Doc-Kommentare in `crates/osynth-engine/src/lib.rs`, `crates/osynth-plugin-host/src/{lib,host,rt}.rs`, `crates/osynth-stretch/src/lib.rs` und `crates/osynth-modell/src/lib.rs`. **Erweitern ist erlaubt, brechen nicht.** Musst du eine Signatur ändern, schreib es in deinen Abschlussbericht unter „Vertragsänderungen“.

### Vertrag `crates/osynth/src/sitzung.rs` (gebaut von D, benutzt von C1)

```rust
pub struct Sitzung { pub projekt: Projekt, /* … */ }
pub struct VersionInfo { pub nummer: u32, pub name: Option<String>, pub zeit: String /* „heute 21:14“ */, pub zusammenfassung: String, pub variante: String }
impl Sitzung {
    pub fn neu(ordner: &Path, titel: &str) -> Result<Sitzung, String>;
    pub fn oeffnen(ordner: &Path) -> Result<Sitzung, String>;
    pub fn ordner(&self) -> &Path;
    /// Version anlegen. Ok(None) = nichts geändert, keine Version.
    pub fn speichern(&mut self, name: Option<&str>) -> Result<Option<u32>, String>;
    pub fn ungespeichert(&self) -> bool;
    pub fn aktuelle_version(&self) -> Option<VersionInfo>;
    pub fn versionen(&self) -> Vec<VersionInfo>;            // neueste zuerst
    pub fn aenderungen(&self) -> Vec<String>;               // Klartext seit letzter Version
    pub fn wiederherstellen(&mut self, nummer: u32) -> Result<(), String>;
    pub fn sample_importieren(&mut self, datei: &Path) -> Result<ImportInfo, String>;
    pub fn sample_pfad(&self, s: &SampleVerweis) -> PathBuf;
    pub fn sample_quelle(&self) -> Box<dyn osynth_engine::SampleQuelle>;
    pub fn zustand_ablegen(&mut self, plugin_id: &str, bytes: &[u8]) -> Result<(), String>;
    pub fn zustand_laden(&self, inhalt: &Inhalt) -> Result<Vec<u8>, String>;
}
pub struct ImportInfo { pub sample: SampleVerweis, pub dauer_s: f64, pub abtastrate: u32, pub kanaele: u16, pub tempo_vorschlag: Option<f64>, pub modus_vorschlag: StretchModus }
```

## Gestaltung

Version F ist die Vorlage: `design/ui-vorschlaege/f-flach.html` (mit `common.js`, `icons.js`), Screenshots `design/ui-vorschlaege/screenshots/f-flach-haupt.png` und `f-flach-kette.png`. Flach wie Logic, keine Verläufe, keine Schatten, keine 3D-Effekte. Steven: „wirklich aussehen wie mit Intention gestaltet und professionell … keine vibe-coded Smells“. Farben, Maße und Schrift kommen aus `crates/osynth/src/theme.rs` (Inter liegt als feste Schnitte mit gleich breiten Ziffern bei). Zahlen mit echtem Minuszeichen und deutschem Komma (`theme::zahl`, `theme::db`).

Zwei Monitore: DP-2 mit Skalierung 1,7 (4K) und HDMI-A-1 mit 1,0. Auf beiden scharf: 1-px-Linien mit `theme::snap` aufs Pixelraster legen.

**Bedienung:** Wo eine Funktion sitzt und wie sie sich bedient, gibt Version F vor. Was F nicht zeigt, entscheidet **Steven**, nicht du. Bau in dem Fall die naheliegende Logic-Lösung als klar getrennte, leicht änderbare Stelle, und schreib die Frage mit deinem Vorschlag in den Abschlussbericht unter „Fragen an Steven“. Technische Wege ohne sichtbare Folgen wählst du selbst.

## Regeln

- **Ohren schützen.** Tests rendern offline. Kein hörbares Abspielen. Falls doch nötig: leise (Ausgang −30 dB) und mit aktivem Ausgangsschutz. Steven trägt oft Kopfhörer.
- **Echtzeit.** Im Audio-Thread keine Speicherreservierung, keine Locks, kein I/O. Belegen mit Tests (`assert_no_alloc` wie im Durchstich).
- **Git.** Kleine Commits mit deutschen Nachrichten auf deinem Branch `<typ>/<slug>` (z. B. `feat/engine-kern`). Commit-Nachrichten enden mit `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Kein Remote, nichts pushen. Nicht nach main mergen, das macht der Hauptagent.
- **Systempakete** nicht installieren. Fehlt etwas, schreib es in den Bericht. Rust-Crates aus crates.io sind in Ordnung.
- **Fremde Plugins:** keine Plugin-Dateien ins Repo, nichts dekompilieren.
- **Nichts löschen**, was außerhalb deines Pakets liegt.
- **Nur deine Dateien anfassen** (siehe Paket). Brauchst du etwas in einem fremden Crate, schreib es in den Bericht, statt es dort zu ändern. Ausnahme: additive Felder in `osynth-modell` mit `#[serde(default)]`.
- **Build-Verzeichnis:** Jeder Worktree hat sein eigenes `target/`. Nutze `cargo build -p <dein-crate>`, nicht den ganzen Workspace (die `ui-probe-*`- und `stretch-lab`-Crates brauchen Fremdquellen).
- Sprache im Code: deutsche Bezeichner wie im Bestand, wo es natürlich ist; Fachbegriffe dürfen englisch bleiben.

## Plugins auf dem Rechner

Nativ: `~/.vst3/Serum2.vst3`, Dragonfly-Reverbs (`~/.vst3`, `~/.clap`), Spectral Shift (VST3, CLAP). Über yabridge (`~/.vst3/yabridge/`, Prefix `~/.wine-audio`): Pro-Q 4, Pro-C 3, Pro-L 2, Pro-MB, Kontakt 8, Chroma.

## Abschlussbericht jedes Pakets

Am Ende: Branch-Name und letzter Commit, was fertig ist, wie getestet (Befehle und Ergebnis), was offen ist und warum, Vertragsänderungen, Fragen an Steven (mit Logic-Vorschlag).

## Entscheidungen von Steven (27.11.2026)

Zu Punkten, die Version F nicht zeigt:

1. **Stretch-Modus, Halbtöne, Originaltempo eines Audioclips:** im unteren Reiter „Editor“ wie Logics Audio-Spur-Editor. Doppelklick auf einen Audioclip öffnet den Editor mit Wellenform und einer Leiste: Modus (Rhythmisch/Tonal), Halbtöne, Originaltempo, „folgt Tempo“ an/aus.
2. **Neu, Öffnen, Zuletzt, WAV-Export:** im Projektmenü, das sich per Klick auf den Projektnamen oben links („Nachtfahrt ⌄“) öffnet. Export auch mit Strg+B (wie Logics Bounce). Export-Dialog mit Bereich, Bittiefe, Abtastrate und Fortschritt.
3. **Tastenkürzel:** Logic-Standard mit Strg statt Cmd, später in einer Einstellung änderbar. Leertaste Play/Stop, R Aufnahme, C Cycle, K Metronom, Strg+S Sichern, Strg+Z / Strg+Umschalt+Z, Strg+B Export, X Mixer, P Pianoroll, Entf Löschen, Strg+T Teilen am Playhead, Eingabe = an den Anfang.
4. **Plugin einfügen:** beides. Klick auf einen leeren Insert oder das „+“ am Ende der Kette öffnet ein kleines Suchmenü nach Hersteller und Art (Logic). Zusätzlich öffnet „Plugins“ in der Leiste links eine Liste mit Suche, aus der man Plugins auf Spuren zieht (Ableton).
5. **Sends:** ein Regler je Return-Bus wie in Ableton. Busse lassen sich als Return markieren (z. B. „Hall Return“, „Delay Return“); jeder Kanal bekommt dann automatisch einen Send-Regler für jeden Return. Keine Zielwahl.
6. **Kopfhörer-Modus & Ausgangsschutz** (Zeile im Feld Ausgangsschutz, standardmäßig an): Der Ausgang hat einen festen, einstellbaren Lautstärkedeckel (Standard −12 dB). Gilt für das Programm, nicht für das Projekt. **Geändert 1.12.2026 (ersetzt die Entscheidung vom 28.11.):** Die Schutzgrenze des Ausgangsschutzes liegt standardmäßig bei **+18 dBFS** im Mix (vorher +6 dBFS) und ist in den Einstellungen unter Audio › Schutz frei einstellbar (0 bis +36 dBFS, Doppelklick setzt auf +18 dBFS zurück). NaN- und Inf-Schutz, die sanfte Blende und der Kopfhörer-Deckel (−12 dB) bleiben unverändert.
7. Kleinere Vorschläge aus Paket C2 gelten wie gebaut, bis Steven etwas anderes sagt: neuer Send startet bei −12 dB, Vor-Fader-Send mit bernsteinfarbenem Bogen, M aktiv in Bernstein, Umgehen per Knopf beim Überfahren, Doppelklick benennt um, Rechtsklick öffnet die Farbe, Master bleibt beim Scrollen rechts stehen, Makro zuordnen per Parametersuche oder „Lernen“.
8. **Live-MIDI** spielt auf der ausgewählten Spur (Logic), auch ohne R. Aufgenommen wird auf allen Spuren mit R.
9. **Mithören** über eine Taste „I“ im Spurkopf neben M S R, nur auf Audiospuren, Standard aus (`Spur.mithoeren`).
10. **Integrierte Lautheit** zählt über mehrere Abspielvorgänge weiter; Klick auf den Wert setzt zurück.
11. **Clipkanten** bekommen standardmäßig 2 ms Blende, eigene Blenden gehen vor, abschaltbar je Clip (`AudioClip.ohne_kantenblende`).
12. Weitere Engine-Vorschläge gelten wie gebaut: Cycle-Aufnahme legt je Durchgang eine Audiodatei an und führt MIDI zusammen; Solo auf einem Bus lässt nur dessen Anteil hören; Stumm schaltet auch Vor-Fader-Sends; einfacher eigener Klick fürs Metronom.
13. **Taktstreifen** im Spurbereich wie in F behalten (abwechselnde Taktbänder).
14. **Spurhöhe:** eine feste Höhe für alle Spuren, änderbar per vertikalem Zoom und je Spur durch Ziehen am unteren Rand (Logic). Sie wechselt nicht mit dem unteren Reiter.
15. **Projektwechsel mit ungesicherten Änderungen:** still eine Version „Automatisch vor Projektwechsel“ anlegen, kein Dialog.
16. **Tempo beim ersten Import:** nachfragen wie Logic („Projekttempo auf 128 BPM setzen?“ Ja/Nein), danach folgt der Loop dem Projekttempo.
17. **Duplizieren/Wiederholen** auf Strg+R wie Logic (folgt aus Punkt 3).
18. **Wiederholte Plugin-Abstürze:** nach 3 Abstürzen in 30 s Pause, die Spur spielt ohne Plugin weiter; am Gerät erscheint der Knopf „Neu starten“ (versucht es mit dem letzten Zustand).
19. **Plugin-Fenster** bleiben immer über dem OSYNTH-Fenster (Logic).
20. **Nach einem Absturz von OSYNTH:** beim Öffnen nachfragen: „Ungesicherte Änderungen von heute 21:14 wiederherstellen?“ [Wiederherstellen] [Letzte Version]. Autosicherung alle 30 s.
21. **Tonhöhe im Modus Rhythmisch** nach Blindtest: tiefer mit Signalsmith, höher mit Rubber Band R3. Tonal: immer Rubber Band R3.
22. Paket D, Import (Vorschlag gilt): Gibt es einen Tempo-Vorschlag, folgt der Clip dem Projekttempo mit dem vorgeschlagenen Modus; ändern im Reiter „Editor“. Das Projekttempo selbst ändert sich nur nach Nachfrage (Punkt 16).

**Ab 27.11. spät: Steven schläft.** Bis er wieder da ist, entscheidet der Hauptagent Bedienfragen nach Logic-Vorbild und sammelt sie unter „Offene Fragen an Steven“ in `docs/m1-zwischenstand.md`.

23. **Startmarker (30.11.):** OSYNTH unterscheidet Playhead (weiß, zeigt, wo gerade gespielt wird) und Startmarker (graues Dreieck unten im Lineal mit feiner grauer Linie). Klick ins Lineal setzt den Startmarker; während der Wiedergabe springt sie mit. Play und Aufnahme beginnen immer am Startmarker, Stop führt den Playhead dorthin zurück (Logic „Zur letzten Startposition“). Stop im Stillstand setzt den Startmarker an den Anfang bzw. den Cycle-Anfang (Logic: zweimal Stop). Auch Takt vor/zurück, das Positionsfeld und Eingabe setzen den Startmarker. Er wird nicht im Projekt gespeichert.
