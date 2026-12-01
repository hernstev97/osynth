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

---

## Pflichtprüfungen vor jedem Abschluss
- `cargo test` für alle betroffenen Crates (offline, stumm; bei `osynth-stretch` mit `OSYNTH_THIRD_PARTY=...`).
- Bei Änderungen an `crates/osynth/Cargo.toml`: `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` muss leer bleiben.
- Bei Änderungen am Audio-Pfad: `assert_no_alloc`-Tests ausführen.
