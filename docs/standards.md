# OSYNTH: Unverhandelbare Architektur- und Qualitätsziele

Dieses Dokument definiert die **verbindlichen Ziele und Invarianten** von OSYNTH. Sie gelten für jede Änderung, jedes neue Feature und jeden Agenten. Kein Fix, kein Umbau und keine Optimierung darf eine dieser Eigenschaften still aufweichen oder kaputt reparieren.

---

## 1. Prozess-Isolation & Sicherheitsgrenzen für Plugins (`osynth-ipc`, `osynth-plugin-host`, `osynth-plugin-worker`)

- **Plugins laufen immer im eigenen Prozess (`osynth-plugin-worker`)**, kommunizieren über `memfd` + `mlock` + prozessübergreifende Futexe und werden per `pidfd` überwacht. Ein Plugin-Absturz oder -Hänger darf **niemals** die DAW oder andere Spuren mitreißen.
- **Null Vertrauen über die Prozessgrenze:** Der Host darf niemals Offsets, Indizes oder Längen aus dem gemeinsamen beschreibbaren Shared Memory (`Header`) unvalidiert für Pointer-Arithmetik verwenden. Alle Grenzen (z. B. `Shm::neben_kanal`) werden ausschließlich gegen die prozesslokale Mapping-Größe geprüft.
- **Kein Rust-Aliasing-UB:** Auf Shared Memory dürfen niemals gleichzeitig `&mut Header` und `&Header` (auch nicht über Threads hinweg) existieren.
- **Saubere Ressourcenführung im Worker:** Jeder in `RunLoop` eingetragene Dateideskriptor (insbesondere X11-Fenster-FDs) muss vor dem Schließen wieder ausgetragen werden (`remove_extra_fd`), damit `poll()` niemals in eine `POLLNVAL`-Endlosschleife gerät.
- **Atomare Epochen-Freigabe (`benutzung`):** Der Audio-Thread sperrt nicht auf Plugin-Slots; Speicherfreigaben laufen über atomare Epochen und `VonKern::Muell`.

## 2. Echtzeit-Sicherheit & Gehörschutz im Audio-Thread (`osynth-engine`)

- **Null Heap-Allokationen, keine Locks, kein I/O im Audio-Callback:** `Steuerung` und `Kern` kommunizieren ausschließlich lockfrei über `rtrb`; abgelöste Strukturen wandern per `VonKern::Muell` zurück zur Freigabe außerhalb des Audio-Threads.
- **FTZ/DAZ aktiv:** Sowohl im Engine-Audio-Thread als auch im Plugin-Worker-Audio-Thread und in den eigenen DSP-Geräten ist der RAII-Denormal-Schutz (`osynth_geraete::bausteine::denormal::Schutz::an()`) aktiv.
- **Ausgangsschutz immer als allerletzte Stufe vor dem Audio-Ausgang:** Der verriegelnde Ausgangsschutz (NaN, Inf, Überschreiten der konfigurierten Schutzgrenze – Standard **+18 dBFS**, in den Einstellungen konfigurierbar – plus optionaler Kopfhörer-Deckel) läuft **nach** allen Resamplern (inklusive Bandmaschinen-Varispeed) und schaltet mit sanfter Blende stumm, bis der Nutzer explizit freigibt.
- **Echtzeit-Nachweis bleibt Pflicht:** Änderungen im Audio-Pfad müssen weiterhin unter `assert_no_alloc` bestehen.

## 3. Exakte Zeitachse, Automation & Latenzausgleich (`osynth-modell`, `osynth-engine`)

- **Analytische Tempo-Integration:** Tempo-Rampen werden analytisch mit `ln_1p`/`exp_m1` (`Zeitachse`) integriert, nicht durch grobe Stückelung.
- **Topologischer Signalgraph mit Latenzausgleich (PDC):** Sidechain-Ebenen, Send-Verzögerungen und latenzkompensierte `Zeitspur`-Automation bleiben samplegenau synchron; `MAX_LATENZ` wird konsistent an allen Verzögerungen eingehalten.
- **Wiedergabe und Offline-Export teilen denselben Kern** (`Kern::prozess`), sodass Export und Echtzeit-Wiedergabe (außerhalb bekannter Blockphasen-Grenzen der Bandmaschine) bit- bzw. samplegenau übereinstimmen.

## 4. DSP-Qualität in `osynth-geraete` und `osynth-stretch`

- **64-Bit-Internrechnung & erstklassige Filter-Topologie:** Kanal-EQ nutzt 64-Bit-TPT-SVF mit Vicanek-Anpassung, Cut-per-Inversion, 10-ms-Parallel-Überblendung bei Bandumbau (keine Pegellöcher) und die exakte diskrete Quadratur-Hüllkurve `b2² - t2·h2` im dynamischen EQ.
- **Aliasing- und Stabilitätsdisziplin:** Nichtlineare Stufen im Kompressor nutzen elliptische 4×-Polyphasen-Überabtastung und ADAA1. Jedes eigene Gerät muss gegen einseitiges wie beidseitiges `NaN`/`Inf` selbstheilend sein (kein dauerhaftes Vergiften von IIR-Zuständen) und blockgrößen-invariant bleiben (inklusive Blockgröße 1).
- **Transparente Annahmen `(B)` / `(M)` / `(A)`:** Belegtes, Gemessenes und Angenommenes werden im DSP-Code weiterhin explizit gekennzeichnet.

## 5. Absturzsichere Daten, Projekte & Bibliothek (`projektstand`, `osynth`)

- **Nichts darf Projekte, Aufnahmen oder Samples verlieren:**
  - `projektstand` schreibt ausschließlich atomar (`tmp -> fsync -> rename -> dir-fsync`), hält Audio/Zustände inhaltsadressiert und schreibgeschützt (`0o444`, BLAKE3), sperrt aktive Sitzungen per `flock` und sichert externe Ziele nur mit `.daw-sicherungsziel`.
  - Laufende Aufnahmen und aktive Write-Automation werden vor dem Beenden oder Projektwechsel sauber abgeschlossen (`OSY-77`).
  - Mehrspur-Aufnahmen verwenden eindeutige Dateinamen je Spur (`create_new`), niemals stilles Überschreiben.
  - Datei-Hashes (`Inhalt`) werden bereits beim Deserialisieren streng validiert (64 Hex-Zeichen) – kein Path-Traversal, keine Slice-Panics.
  - `Projekt`-JSON darf niemals unlesbare `NaN`/`Inf`-Werte auf Platte schreiben; Einstellungs- und Bibliotheksdateien (`einstellungen.json`, `Plugins.json`) werden bei Defekt gesichert (`.kaputt`) statt still verworfen.
  - `Bibliothek::verschieben` darf durch Symlinks niemals echte Audiodateien löschen.

## 6. Oberfläche & Wayland-Grenze (`osynth`)

- **Haupt-Binary ist strikt Wayland-only:** `cargo tree -p osynth -e normal` darf **kein** `x11`, `xcb` oder `xlib` enthalten. X11 existiert ausschließlich im isolierten `osynth-plugin-worker`.
- **Sichtbereichs-Culling erhalten:** Arrangement und Mixer zeichnen nur sichtbare Spuren, Clips und Kanalzüge, damit auch große Projekte flüssig bleiben.
- **Sauberer Projektwechsel:** Beim Wechseln eines Projekts werden alle projektbezogenen UI-Zustände (insbesondere Export-Ziel, Automation, Drummer, offene Wartezustände) zurückgesetzt, während globale Programmeinstellungen (z. B. gemerkte Werkzeuge `af-60`, Gehörschutz-Grenze) erhalten bleiben.
- **Rückgängig/Wiederholen:** Jede musikalische Bearbeitung (Clips, Noten, Skala-Quantisierung, Automation, Routing) bleibt über `Verlauf` vollständig rückgängig machbar.

## 7. Messplatz & Prüfdisziplin (`osynth-messplatz`)

- **Deterministische, reproduzierbare 64-Bit-Analyse:** Kohärente Testsignale, analytische Soll-Referenzen und unabhängige Gegenprobe (`tools/messplatz-gegenprobe/gegenprobe.py`) müssen bei jeder Verfahrensänderung synchron mit `docs/messplatz-verfahren.md` gehalten werden.
- **Echte Tests statt Scheinabdeckung:** Tests dürfen bei fehlenden lokalen Drittanbieter-Plugins nicht still als `passed` durchgehen; neue Fixes erhalten gezielte Regressionstests im jeweiligen Crate.
- **Kein hörbares Audio in Tests:** Alle automatisierten Tests laufen offline und stumm.

## 8. Leistung & Aussetzer (`osynth-engine`, `osynth-plugin-host`, `osynth`)

Beleg und Messwerte: [leistung-knistern-2026-12-01.md](leistung-knistern-2026-12-01.md) (OSY-90).

- **Budget je Block:** Ein Block ist gerechnet, bevor seine Dauer um ist. Plugin-Prozesse haben bis 85 % der Blockdauer (`Konfig::frist_anteil`); danach spielt die Spur diesen Block ohne das Plugin. Jeder solche Block wird gezählt (`Status::plugin_verpasst`) und in der Kopfzeile gezeigt, ebenso Blöcke über 100 % (`ueberlast`) und Aussetzer des Audio-Servers (`aussetzer`).
- **Plugin-Prozesse rechnen gleichzeitig:** Alle fremden Plugins einer Stufe werden angestoßen, bevor der Audio-Thread eigene Geräte rechnet oder wartet. Das erste Plugin einer Spur in einer späteren Ebene des Rechenplans wird vorab angestoßen (`Kern::vorab_anstossen`). Rechenzeiten unabhängiger Plugins dürfen sich nie addieren.
- **Erst messen, dann ändern:** `osynth --leistung ORDNER` ist der Messlauf (stumm, Kopie des Projekts, echte Engine über JACK/PipeWire). Höchstwerte und Zähler entscheiden, nicht Mittelwerte. Jede Leistungsänderung bekommt einen Lauf vorher und nachher.
- **Prozessortakt:** OSYNTH hält das Leistungsprofil des Systems, solange es läuft (abschaltbar). Nichts wird dauerhaft verstellt; Demo, Vorführung und Tests halten nichts.
- **CPU-Anzeige:** Mittel über 0,3 s und eine Spitze, die 2 s stehen bleibt, beide aus der Engine. Die Oberfläche fordert dafür kein Neuzeichnen an.
