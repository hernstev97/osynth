# OSYNTH „Eigene Geräte“: Kanal-EQ und Kompressor, Pakete und Regeln

Stand 01.12.2026 (Auftrag 0277). Grundlage für alle, die an den eigenen Geräten bauen, auch für Subagents. **Lies zuerst `docs/m1-plan.md` ganz** (Technische Basis, Regeln, Gestaltung nach Version F und `theme.rs`), dann dieses Dokument.

## Ziel

OSYNTH bekommt seine ersten eigenen, nativen Geräte. Stevens Maßstab ist die FabFilter-Philosophie: „extrem einfache UI, extrem einfache benutzung, aber extrem starke features und absolut klare und saubere klangqualität.“

1. **Kanal-EQ (OSY-29):** parametrischer EQ, dessen Kurve man als Vorschau im Mixer sieht. Dynamische Bänder, die auf das eigene Signal oder die externe Sidechain reagieren, und das Spektrum der Sidechain im Analyzer, wie bei Pro-Q 4. Später wird er zum Gegenstück von Pro-Q 4 ausgebaut (OSY-59), die Basis muss das tragen.
2. **Kompressor (OSY-58):** „gerne so wie der Logic Pro kompressor … hier bitte möglichst nah nachbauen.“ Sieben Schaltungstypen, Zeiger/Kurve, Sidechain/Ausgang, Limiter, Verzerrung, Mix, Auto Gain, Auto-Release, Ein- und Ausgang. Externe Sidechain über OSY-1, dazu Sidechain-Filter und Abhören.

**Ausblick, nicht bauen, aber nicht verbauen:** Auf dieser Basis folgen Gegenstücke zu Pro-Q, Pro-L, Pro-MB (OSY-59 bis 61) und Pro-C (OSY-62). Darum entstehen wiederverwendbare Bausteine: Filter ohne Kurvenverzerrung nahe Nyquist, Pegel-Detektoren und Hüllkurven, Oversampling, später lineare Phase, Analyzer, Parameter-System mit Glättung und Automation, Sidechain-Eingänge, UI-Bausteine (Kurven-Editor, Meter, Regler).

## Von Steven entschieden (30.11.)

- **Optik des Kompressors:** „eher wie in Logic. Es darf hier gerne aussehen wie ein echtes Rack-Gerät. Wie ein analoger Kompressor.“ Bewusste Ausnahme vom flachen Stil aus Version F, **nur für dieses Gerät**: Regler, Zeigerinstrument und Frontplatte dürfen plastisch wirken. Eigene Zeichnung, keine Grafiken von Apple. Aufteilung, Regler und Anzeigen wie im Logic-Kompressor.
- **Wo eigene Geräte aufgehen:** großes, frei skalierbares Fenster wie bei FabFilter, geöffnet per Doppelklick im Insert oder in der Geräte-Kette (**Insert seit 1.12.: einfacher Klick**, siehe ge-06 unten). Unten in der Geräte-Kette eine Kurzfassung (EQ-Kurve, Pegelminderung). Im Mixer die EQ-Vorschau im Kanalzug wie bei Logic.
- **Steven schläft bis morgen früh.** Bei jeder offenen Bedienfrage den **empfohlenen Weg** bauen (Logic bzw. FabFilter), als klar getrennte, leicht änderbare Stelle, und nicht auf eine Antwort warten. Die **Alternative** in den Bericht unter „Fragen an Steven“ schreiben, zwei, drei Sätze, wenn möglich mit Bild. Keine Rückfragen stellen.

## Von Steven entschieden (1.12., Rundgang-Seite)

Antworten auf die Punkte unter „Für Steven morgen früh“ in `docs/geraete-zwischenstand.md`. Die Kennung steht in `docs/rundgang/fragen.json`, die Zahl darin ist die Nummer im Zwischenstand. Umgebaut im Auftrag 0282.

**Geändert, Steven hat die Alternative gewählt:**

- **ge-06 Klick auf den Insert:** Ein einfacher Klick öffnet das Fenster von Kanal-EQ und Kompressor, wie bei fremden Plugins. **Das ersetzt die Vorgabe vom 30.11.** („geöffnet per Doppelklick im Insert“, siehe oben).
- **ge-16 Automatische Schwelle (OSY-29):** Sie liegt einige dB unter dem Durchschnittspegel im Band, damit das Band schon bei gleichmäßigem Material arbeitet. Der Abstand ist nach Gehör zu stimmen; Steven hört den Startwert von 6 dB an (`AUTO_SCHWELLE_ABSTAND_DB` in `crates/osynth-geraete/src/eq/dynamik.rs`).
- **ge-17 Umbau eines Bands (OSY-29):** Altes und neues Filter werden über 10 ms überblendet, ohne Lücke.

**Bestätigt, bleibt wie gebaut:**

- **ge-03 Mixer auf dem kleinen Monitor:** Auf HDMI-A-1 zeigt der Kanalzug zwei Inserts, der Rest liegt hinter „+N weitere“; auf DP-2 bleiben vier.
- **ge-07 Band-Bedienfeld:** schwebend unten im Display, nur wenn ein Band gewählt ist.
- **ge-08 Klick auf das leere Feld „EQ“:** Der Kanal-EQ landet am Ende der Geräte-Kette.
- **ge-09 Doppelklick auf einen EQ-Punkt:** öffnet die Zahleneingabe, Tab springt zum nächsten Wert.
- **ge-11 Art eines neuen Bands:** unter 50 Hz Tiefen-Shelf, über 12 kHz Höhen-Shelf, ganz außen Hoch- und Tiefpass.
- **ge-12 Kürzel im Geräte-Fenster:** Nur Leertaste, Rückgängig, Wiederholen und Sichern gehen ans Hauptfenster weiter.
- **ge-13 Analyzer-Schalter „Sidechain“ ohne Quelle:** bleibt bedienbar, ein Tipp erklärt, dass oben eine Quelle fehlt.
- **ge-20 Haltezeit von „Klar Digital“:** bleibt bei 15 ms.
- **ge-27 Aufdruck „OSYNTH Kompressor“:** bleibt oben links auf der Platte.

## Rechtliche Grenze

Nur öffentliche Quellen. Kein Dekompilieren, keine Plugin-Dateien an eine KI. **Keine Grafiken, Schriften oder Namen von Apple oder FabFilter in OSYNTH** (eigene Namen wie „Kanal-EQ“, „Kompressor“; die Namen der Schaltungstypen stehen an einer Stelle: `KompTyp::NAMEN_ZEILEN` in `crates/osynth-modell/src/geraete.rs`). Das Referenzbild des Logic-Kompressors darf angesehen, aber nicht ins Repo gelegt werden: `/home/stevenh/.t3/userdata/attachments/mcp-a1812788-d35a-4234-9a3f-ae8db75b7184-cd88968a-c35d-4ef7-bef6-2b5feddb386d.png`.

Recherche (entsteht parallel, lies sie, sobald die Datei da ist, absoluter Pfad im Haupt-Worktree):
`/home/stevenh/.t3/worktrees/daw/feat-osy-29-eigene-gera-ee58556c32d6148c/docs/geraete-recherche/` mit `logic-kompressor.md`, `kompressor-design.md`, `eq-pro-q4-und-filter.md`. Was die Recherche nicht belegt, im Code und im Bericht als **Annahme** kennzeichnen.

## Der Vertrag (steht, nicht brechen; erweitern ist erlaubt)

| Was | Wo |
|---|---|
| Einstellungen als reine Daten, Parameter-IDs, Bereiche, Namen | `crates/osynth-modell/src/geraete.rs` (`EigenGeraet`, `EqEinstellung`, `EqBand`, `KompEinstellung`, `eq_param`, `komp_param`, `ParamBereich`). In der Kette: `Plugin` mit `format == PluginFormat::Eigen` und `eigen: Some(..)`; anlegen mit `Kanal::eigenes_geraet_hinzufuegen`. |
| DSP-Schnittstelle | `crates/osynth-geraete/src/lib.rs`: Trait `Geraet` (rechnet), `Geteilt` (Soll-Werte, Umgehen, `Anzeige` für die Oberfläche), `Instanz` (Gerät im Audio-Graphen: Parameter-Abgleich, Umgehen mit Blende, Pegel, Analyzer-Abgriffe). |
| Soll-Kurven des EQ (analoge Vorbilder, Vorgabe für DSP **und** Oberfläche) | `crates/osynth-geraete/src/eq/soll.rs` |
| Statische Kennlinie des Kompressors | `crates/osynth-geraete/src/kompressor/mod.rs`: `kennlinie_db`, `minderung_db` |
| Bausteine | `crates/osynth-geraete/src/bausteine/`: `denormal` (FTZ/DAZ), `abgriff` (Analyzer-Ring), `spektrum` (FFT für die Oberfläche) |
| Engine → Oberfläche | `Engine::geraet(plugin_id) -> Option<Arc<Geteilt>>`, `Status::plugins` (eigene Geräte: `Laeuft`), `Status::neben_eingaenge` (eigene Geräte: `[2]`, damit das vorhandene Sidechain-Feld erscheint) |
| Oberfläche | `crates/osynth/src/eigen/`: `mod.rs` (Fenster, Kopf, Nähte, `zeigen`/`bedient` für die Automation), `eq.rs`, `kompressor.rs` (`fenster`, `kurz`, `vorschau`) |

Wahrheit ist das Projektmodell: Die Oberfläche ändert `Plugin::eigen`, die Engine gleicht sich bei `Engine::projekt` ab (`Geteilt::abgleichen`), der Audio-Thread holt nur geänderte Werte und gleitet knackfrei dorthin. Speichern, Versionen und Undo wirken ohne Zutun. Die Automation (OSY-21, Auftrag 0276, noch nicht auf main) spricht Parameter über ID und normierten Wert an (`Instanz::parameter_normiert`).

**Vertragsänderungen** (Signatur geändert, Parameter-ID verschoben) sind nur im Notfall erlaubt und gehören in den Bericht unter „Vertragsänderungen“. Neue Felder im Modell nur additiv mit `#[serde(default)]`.

## Pakete

| Paket | Branch | Issue | Dateien (nur diese anfassen) |
|---|---|---|---|
| E Engine | `feat/osy-29-engine` | OSY-29 | `crates/osynth-engine/**` |
| Q EQ-DSP | `feat/osy-29-eq-dsp` | OSY-29 | `crates/osynth-geraete/src/eq/**`, `src/bausteine/**` (Filter, Glättung, Messhelfer), `src/messung.rs`, `examples/messung_eq.rs`, `tests/eq*.rs`, `tools/geraete_kurven.py`, `docs/messungen/geraete/eq/` |
| K Kompressor-DSP | `feat/osy-58-komp-dsp` | OSY-58 | `crates/osynth-geraete/src/kompressor/**`, `src/bausteine/**` (Detektor, Hüllkurve, Oversampling, Sättigung; neue Dateien), `examples/messung_kompressor.rs`, `tests/kompressor*.rs`, `docs/messungen/geraete/kompressor/` |
| UQ Oberfläche EQ und Fenster | `feat/osy-29-ui-eq` | OSY-29 | `crates/osynth/src/eigen/mod.rs`, `eigen/eq.rs`, weitere `eigen/*.rs` außer `kompressor.rs` und `rack.rs`; kleine, örtliche Nähte in `geraete.rs`, `mixer.rs`, `app.rs`, `leiste.rs`; `tests/eigen_eq*.rs`, `examples/eq_bild.rs` |
| UK Oberfläche Kompressor | `feat/osy-58-ui-komp` | OSY-58 | `crates/osynth/src/eigen/kompressor.rs`, `eigen/rack.rs` (plastische Regler, Zeiger, Meter), `tests/eigen_kompressor*.rs`, `examples/komp_bild.rs` |

Der Hauptagent führt die Pakete auf `feat/osy-29-eigene-geraete` zusammen und danach nach main. In `bausteine/mod.rs` trägt jedes Paket nur seine `pub mod`-Zeilen ein. In den großen Dateien (`kern.rs`, `graph.rs`, `steuerung.rs`, `app.rs`, `geraete.rs`, `mixer.rs`) nur kleine, örtliche Aufrufe, neue Logik in neue Module. Nichts umformatieren, kein `cargo fmt` über fremde Dateien. Auftrag 0276 (Automation, Steps, Drummer) ändert parallel Modell, Engine und Oberfläche; je weniger Berührung, desto glatter das Zusammenführen.

## Klangqualität belegen (Pakete Q und K)

Offline messen, als Bericht mit Kurven ablegen (`docs/messungen/geraete/<paket>/`: Zahlen als JSON oder CSV aus einem Rust-Beispiel, Bilder als PNG mit `python3` und matplotlib/numpy; scipy gibt es nicht):

- **EQ:** Frequenzgang jeder Filterart gegen die Soll-Kurve aus `eq/soll.rs`, auch nahe Nyquist, bei 44,1, 48 und 96 kHz. Durchlass bei 0 dB Gain. THD+N, Rauschen, gemeldete Latenz, Parameterfahrten ohne Zipper, Denormal-Schutz (FTZ/DAZ), dynamische Bänder (Kennlinie, Zeiten, Sidechain).
- **Kompressor:** statische Kennlinie (Schwelle, Ratio, Knie), Attack- und Release-Zeiten, Null-Test bei Ratio 1:1 ohne Make-up, Verhalten je Schaltungstyp nach Recherche, Auto Gain, Limiter, Verzerrung (Klirr und Aliasing), Mix.
- Logic läuft hier nicht (macOS), eine Vergleichsmessung mit dem Original geht nicht. Was die Recherche nicht belegt, als Annahme kennzeichnen.
- Jede Messung, die eine Eigenschaft sichert, auch als Test mit Grenzwert (`cargo test -p osynth-geraete`).
- Kein Speicher im Audio-Weg reservieren: Test mit `assert_no_alloc` um `Instanz::prozess` (Muster: `crates/osynth-engine/tests/echtzeit.rs`).

## Durch das echte Programm prüfen (Pakete E, UQ, UK)

Zwei Fehler blieben seit M1 unbemerkt, weil Tests am echten Weg vorbeigingen. Darum:

- Bedientests mit simulierter Maus und Tastatur wie `crates/osynth/tests/startmarker.rs` (egui_kittest, echte App, Engine ohne Audio-Gerät; Helfer in `crates/osynth/tests/hilfe/mod.rs`).
- Über **Speichern, Neu-Öffnen und WAV-Export** prüfen: Ein Projekt mit EQ und Kompressor klingt nach dem Neu-Öffnen und im Export genau wie bei der Wiedergabe (Muster: `crates/osynth-engine/tests/pruefung_export.rs`, `pruefung_neustart.rs`).
- Ein Test, der vor deinem Code scheitern würde und danach besteht, ist mehr wert als zehn, die immer bestehen.

## Regeln

- **Worktree, eigener Branch (siehe Tabelle), eigenes `target/`.** Bauen: `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo build -p osynth -p osynth-plugin-worker` (immer beide zusammen) bzw. `cargo test -p <crate>`, nie den ganzen Workspace. Damit der erste Bau nicht bei null beginnt, darfst du einmal `cp -a --reflink=always /home/stevenh/.t3/worktrees/daw/feat-osy-29-eigene-gera-ee58556c32d6148c/target ./target` ausführen (btrfs, kostet keinen Platz).
- **Ohren schützen:** Tests rendern offline, nichts hörbar abspielen. Falls doch nötig: Ausgang −30 dB und Ausgangsschutz an. Steven trägt oft Kopfhörer.
- **Echtzeit:** im Audio-Thread keine Speicherreservierung, keine Sperren, kein I/O, belegt mit `assert_no_alloc`.
- **Keine X11-Crates** (`cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` bleibt leer). Keine Systempakete. Nichts außerhalb des Repos und deines Worktrees löschen. Kein `pkill`; beende nur Prozesse, die du selbst gestartet hast (per PID).
- **Keine echten Monitore:** Bilder nur ohne Fenster (egui_kittest mit wgpu, Muster `crates/osynth/examples/ansicht.rs`). DP-2: 2259 × 1271 bei ppp 1,7. HDMI-A-1: 1920 × 1080 bei ppp 1,0. Ablage `docs/bilder/geraete/<paket>/`. **Sieh dir deine Bilder selbst an** und bessere nach, bis sie wie mit Absicht gestaltet aussehen (Abstände, Fluchten, 1-px-Linien mit `theme::snap`, Zahlen mit `theme::zahl`/`theme::db`). Steven: „wirklich aussehen wie mit Intention gestaltet und professionell … keine vibe-coded Smells“.
- **Bibliothek und Projekte:** Tests nur in Temp-Ordnern, nie in Stevens echten Ordnern.
- **Nicht anfassen:** `packaging/`, `design/logo/`, fremde Branches und Worktrees, das Projekt-Root `/home/stevenh/projects/daw` (dort arbeitet Auftrag 0276).
- **Selfbound:** Status und Kommentare der Issues pflegt der Hauptagent. Subagents ändern dort nichts.
- **Git:** kleine Commits mit deutschen Nachrichten, die die Issue-Nummer nennen (z. B. „OSY-29: …“), Ende mit `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`. Kein Remote, nichts pushen, nicht nach main mergen.
- **Keine Subagents starten.** Mach die Arbeit selbst.
- Sprache im Code: deutsche Bezeichner wie im Bestand; Fachbegriffe dürfen englisch bleiben. Texte der Oberfläche deutsch, Zahlen mit deutschem Komma und echtem Minuszeichen.

## Abschlussbericht jedes Pakets

`docs/geraete-bericht-<paket>.md` auf deinem Branch: Branch und letzter Commit, was fertig ist, wie getestet (Befehle und Ergebnis, auch Neustart und Export, wo es das Paket betrifft), Messkurven bzw. Bilder (Pfade), was offen ist und warum, Annahmen (was die Recherche nicht belegt), Vertragsänderungen, Fragen an Steven (empfohlener Weg gebaut, Alternative mit zwei, drei Sätzen und wenn möglich Bild), Testschritte für Steven von Hand (mit Ton: leise anfangen).
