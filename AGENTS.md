# AGENTS.md – Verbindliche Regeln und Qualitätsziele für OSYNTH

Dieses Dokument gilt für **jeden Agenten** (Claude, Codex, Antigravity usw.). Die folgenden Regeln und Qualitätsziele sind **unverhandelbar** – kein Fix, kein neues Feature und keine Optimierung darf sie aufweichen oder kaputt reparieren. Details stehen in [docs/standards.md](docs/standards.md) und [docs/m1-plan.md](docs/m1-plan.md).

---

## Feste Grundregeln (aus `docs/m1-plan.md`)

- **Ohren schützen:** Tests rendern offline, **nichts hörbar abspielen**. Der Ausgangsschutz (NaN, Inf, Schutzgrenze mit Standard **+18 dBFS**, einstellbar in den Einstellungen; sanfte Blende) und der Kopfhörer-Deckel (Standard **−12 dB**) sind verbindlich.
- **Echtzeit im Audio-Thread:** Keine Speicherreservierung (Heap), keine Locks, kein I/O im Audio-Callback. Mit Tests (`assert_no_alloc`) belegen.
- **Haupt-Binary strikt Wayland-only:** Keine `x11`-, `xcb`- oder `xlib`-Crates in `crates/osynth` (`cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` muss leer bleiben). X11 existiert ausschließlich im isolierten `osynth-plugin-worker`.
- **Jedes fremde Plugin im eigenen Prozess:** CLAP- und VST3-Plugins laufen immer isoliert in `osynth-plugin-worker`. Ein Plugin-Absturz oder -Hänger darf niemals die DAW oder andere Spuren mitreißen.
- **Keine fremden Plugin-Dateien in die KI:** Keine fremden Plugin-Binärdateien ins Repo legen, lesen oder dekompilieren.
- **Bedienung entscheidet Steven:** Wo die Gestaltung nicht vorgegeben ist, die naheliegende Logic-Lösung sauber getrennt und leicht änderbar bauen und im Bericht zur Entscheidung stellen.
- **Bewusste Ausnahme vom Designsystem (Steven, 02.12.2026):** Die Fenster von Kanal-EQ, Limiter und Multiband-Dynamik (OSY-59, OSY-60, OSY-61) sehen so nah wie möglich aus wie ihre Vorbilder Pro-Q 4, Pro-L 2 und Pro-MB: Aufteilung, Proportionen, Farbstimmung, Kurven- und Analyzer-Darstellung, Regler, Knöpfe, Schriftgrößen, Abstände, Verhalten beim Überfahren und Ziehen. Das ist gewollt, wie der Kompressor im Rack-Stil, und kein Verstoß gegen `theme.rs`. Dabei gilt: alles selbst gezeichnet; keine Grafik-, Schrift- oder Ressourcendateien der Vorbilder; eigene Namen und Logos, kein „FabFilter“, „Pro-Q“ usw. in der Oberfläche; Vorlagen (Screenshots, Videos) nur ansehen, nie ins Repo legen.
- **Systempakete nicht installieren.** Kein Remote, nichts pushen.

---

## Unverhandelbare Qualitätsziele („Was gut ist“ – halten und verteidigen)

1. **Prozess-Isolation & Null-Vertrauen-IPC (`osynth-ipc`, `osynth-plugin-host`, `osynth-plugin-worker`):**
   - `memfd` + `mlock` + prozessübergreifender Futex + `pidfd` + atomare Epochen-Freigabe (`benutzung`).
   - Host prüft alle Shared-Memory-Grenzen (insbesondere `Shm::neben_kanal`) ausschließlich gegen seine prozesslokale Mapping-Größe, niemals gegen beschreibbare Header-Felder aus dem Worker.
   - Kein Rust-Aliasing-UB auf Shared Memory (niemals gleichzeitig `&mut Header` und `&Header`).
   - Geschlossene FDs (insbesondere X11-Fenster-FDs) immer vor `drop` aus `RunLoop` austragen (`remove_extra_fd`), damit `poll()` niemals in `POLLNVAL` spinnt.
2. **Zero-Alloc-Audio-Kern & Gehörschutz (`osynth-engine`):**
   - Lockfreie Kommunikation zwischen `Steuerung` und `Kern` über `rtrb`, Speicherfreigabe alter Strukturen ausschließlich über `VonKern::Muell` außerhalb des Audio-Threads.
   - RAII-Denormal-Schutz (`denormal::Schutz::an()`) im Engine-Audio-Thread, im Worker-Audio-Thread und in den eigenen DSP-Geräten aktiv.
   - Ausgangsschutz (Standard **+18 dBFS**, einstellbar in den Einstellungen, + NaN/Inf + Kopfhörer-Deckel) läuft **immer als letzte Stufe** vor der Ausgabe, auch hinter Bandmaschinen-Varispeed.
3. **Zeitachse, PDC & Export-Parität (`osynth-modell`, `osynth-engine`):**
   - Tempo-Rampen analytisch mit `ln_1p`/`exp_m1` (`Zeitachse`) integrieren.
   - Topologischer Signalgraph mit Sidechain-Ebenen, latenzkompensierter `Zeitspur`-Automation und konsistenter `MAX_LATENZ`-Kappung an allen Verzögerungen.
   - Wiedergabe und Offline-Export nutzen denselben Audio-Kern (`Kern::prozess`).
4. **DSP-Qualität (`osynth-geraete`, `osynth-stretch`):**
   - 64-Bit-TPT-SVF mit Vicanek-Anpassung, Cut-per-Inversion, 10-ms-Parallel-Überblendung beim Bandumbau und exakter diskreter Quadratur-Hüllkurve `b2² - t2·h2` im dynamischen EQ.
   - Elliptische 4×-Polyphasen-Überabtastung + ADAA1, transparente `(B)/(M)/(A)`-Kennzeichnung im Code, Selbstheilung gegen einseitiges wie beidseitiges `NaN`/`Inf`, Blockgrößen-Invarianz (inklusive Blockgröße 1).
5. **Absturzsicheres Speichern & Datensicherheit (`projektstand`, `bibliothek`, `aufnahme`):**
   - Atomares Schreiben (`tmp -> fsync -> rename -> dir-fsync`), schreibgeschütztes BLAKE3-Objektlager (`0o444`), `flock`-Sitzungssperre, `.daw-sicherungsziel`-Prüfung, sauberes Beenden laufender Aufnahmen/Write-Automation (`OSY-77`).
   - Strenge `Inhalt`-Hex-Validierung beim Deserialisieren (kein Path-Traversal, keine Panics), keine unlesbaren `NaN`/`Inf`-Werte im Projekt-JSON, eindeutige Aufnahme-Dateinamen je Spur (`create_new`), Symlink-Schutz in `Bibliothek::verschieben`, Backup (`.kaputt`) statt stillem Überschreiben bei defekter `einstellungen.json` oder `Plugins.json`.
6. **Oberfläche (`osynth`):**
   - Sichtbereichs-Culling in Arrangement und Mixer erhalten (flüssig auch bei vielen Spuren).
   - Projektwechsel setzt alle projektgebundenen Zustände (Export-Ziel, Automation, Drummer, Wartezustände) sauber zurück und behält Programmeinstellungen (Werkzeuge `af-60`, Gehörschutz-Grenze) unverändert bei.
   - Rückgängig/Wiederholen deckt alle musikalischen Bearbeitungen ab.
7. **Messplatz & Prüfdisziplin (`osynth-messplatz`, Tests):**
   - Deterministische 64-Bit-Analyse, kohärente Testsignale, analytische Referenzen; `docs/messplatz-verfahren.md`, Rust-Code und `tools/messplatz-gegenprobe/gegenprobe.py` bleiben immer synchron.
   - Jeder Fix bekommt einen Test, der vorher scheitert und danach grün ist; Plugin-abhängige Tests werden nicht still als `passed` übersprungen.

8. **Leistung & Aussetzer (`osynth-engine`, `osynth-plugin-host`, `osynth`; OSY-90, `docs/leistung-knistern-2026-12-01.md`):**
   - **Budget je Block:** Ein Block ist gerechnet, bevor seine Dauer um ist. Plugin-Prozesse haben dafür bis **85 %** der Blockdauer (`Konfig::frist_anteil`). Was später kommt, fehlt der Spur für einen Block und ist als Knacken zu hören. Jeder solche Block wird gezählt (`Status::plugin_verpasst`, dazu `ueberlast` und `aussetzer`) und in der Kopfzeile gezeigt; nie still verwerfen.
   - **Plugin-Prozesse rechnen gleichzeitig, nie nacheinander:** Alle fremden Plugins einer Stufe werden angestoßen, bevor der Audio-Thread eigene Geräte rechnet oder wartet. Das erste Plugin einer Spur in einer späteren Ebene des Rechenplans (Sidechain) wird vorab angestoßen (`Kern::vorab_anstossen`). Keine Änderung am Rechenplan darf die Rechenzeiten unabhängiger Plugins addieren (Test `crates/osynth-engine/tests/leistung.rs`).
   - **Erst messen, dann ändern:** `osynth --leistung ORDNER` rechnet eine Kopie des Projekts über die echte Engine, stumm (kein Ausgang verbunden), und zählt Aussetzer des Audio-Servers, Blöcke über 100 %, verpasste Plugin-Blöcke und die Spitzen je Plugin-Prozess. Entscheidend sind Höchstwerte und Zähler, nicht Mittelwerte. Jede Leistungsänderung bekommt einen Lauf vorher und nachher (`docs/messungen/leistung/`).
   - **Prozessortakt:** OSYNTH hält das Leistungsprofil des Systems, solange es läuft (`leistungsprofil.rs`, abschaltbar in den Einstellungen). Ohne das rechnen Plugins auf diesem Rechner bis zu 2,5-mal so lange. Systemeinstellungen werden nie dauerhaft verstellt; Demo, Vorführung und Tests halten nichts.
   - **CPU-Anzeige:** Mittel über 0,3 s und eine Spitze, die 2 s stehen bleibt, beide aus der Engine (`last.rs`). Die Oberfläche fordert dafür kein Neuzeichnen an.

---

## Pflichtprüfungen vor jedem Abschluss
- `cargo test` für alle betroffenen Crates (offline, stumm; bei `osynth-stretch` mit `OSYNTH_THIRD_PARTY=...`).
- Bei Änderungen an `crates/osynth/Cargo.toml`: `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` muss leer bleiben.
- Bei Änderungen am Audio-Pfad: `assert_no_alloc`-Tests ausführen.
- Bei Änderungen am Rechenplan, an der Plugin-Übergabe oder an der Frist: `cargo test -p osynth-engine --test leistung` und ein Messlauf `osynth --leistung` (vorher/nachher).
