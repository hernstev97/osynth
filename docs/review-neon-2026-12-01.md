# OSYNTH: Unabhängiges Review (Bewertung, Befunde und Fix-Vorschläge)

Stand der Prüfung: `dfd951a` (Branch `docs/review-neon-2026-12-01`, 1.12.2026)  
Auftrag: `[aleister:0283]` – zweite, unabhängige Meinung für Steven  
Umfang: Alle 13 Workspace-Crates gebaut und getestet (**1 161 Tests bestanden, 0 fehlgeschlagen, 9 ignoriert**), kritische Pfade im Code gegen die Pläne (`docs/m1-plan.md`, `arbeitsfluss-*`, `automation-steps-*`, `geraete-*`, `messplatz-*`) und die Eigenprüfungen (`docs/pruefung-2026-12-01.md`, `docs/antworten-2026-12-01.md`) gegengeprüft, sowie **11 eigenständige Nachweistests** in [`review/`](../review/tests/befunde.rs) gebaut und ausgeführt (alle 11 grün, offline ohne Audio-Ausgabe).

---

## Kurzfazit

Für ein Projekt, das in vier Tagen entstanden ist, hat OSYNTH ein ungewöhnlich solides Fundament: echte Prozess-Isolation für Plugins über `memfd` + Futex + `pidfd`, sauber getrennte Echtzeit-Pfade mit `rtrb` und Epochen-Freigabe, durchdachte 64-Bit-DSP in `osynth-geraete`, ein absturzsicheres inhaltsadressiertes Speicherformat (`projektstand`) und ein eigener Messplatz mit unabhängiger Python/SciPy-Gegenprobe.

Gleichzeitig hat die unabhängige Prüfung **7 kritische** und **13 wichtige Befunde** freigelegt, die durch die 1 161 bestehenden Tests hindurchgerutscht sind – darunter eine **100 %-CPU-Endlosschleife nach dem Schließen jedes Plugin-Fensters**, ein **Ausbruch aus der Plugin-Prozess-Isolation (Host-SIGSEGV durch manipuliertes Shared-Memory-Feld)**, ein **Path-Traversal plus Panic bei `Inhalt`-Hashes**, **stiller Datenverlust bei Mehrspur-Audioaufnahmen und Symlinks in der Bibliothek** sowie eine **dauerhafte Einzelkanal-`NaN`-Vergiftung im Kompressor**. Mehrere davon betreffen genau Stellen, an denen die vorherige Eigenprüfung wegen Offline-Tests ohne X11/JACK/echte Plugins blind war oder jüngste Fixes unvollständig blieben (z. B. `af-60` Werkzeug-Merken und `einstellungen.rs`).

---

## Bewertung der neun Bereiche

| Nr. | Bereich | Note (1–10) | Begründung |
|---|---|---:|---|
| 1 | **Architektur** | **7 / 10** | Der Crate-Schnitt (`osynth-modell` rein, `osynth-ipc`, `osynth-plugin-host`, `osynth-plugin-worker`, `osynth-engine`, `osynth-geraete`, `projektstand`) trägt sehr gut, und die Wayland-only-Trennung der Haupt-App ist per `cargo tree` belegt (kein X11/XCB im Haupt-Binary). Mit weiterem Wachstum bremsen jedoch die monolithische UI-Crate (`app.rs` > 2 100 Zeilen, `steps.rs` 109 KB, über 20 versteckte Singletons in `egui::Context::data`) sowie das Modell-Vollklonen und Neuaufbauen des gesamten Audio-Graphen bei jeder kleinsten Reglerbewegung. |
| 2 | **Echtzeit-Sicherheit im Audio-Thread** | **7 / 10** | Die Audio-Schleife vermeidet Heap-Allokationen über `rtrb`, `VonKern::Muell`, atomare Epochen (`benutzung`) und schützt sich mit RAII-FTZ/DAZ (`denormal::Schutz`). Unsaubere Risse bleiben: Rust-Aliasing-UB auf `&mut Header` im gemeinsamen Speicher, falsche Fristberechnung im Bandmaschinen-Varispeed (Frist überschreitet die JACK-Periode), fehlender Denormal-Schutz im Plugin-Worker-Audio-Thread und ungeschützte Allokationen/Sortierung im Lautheits-Hintergrundpfad unter Lock. |
| 3 | **Korrektheit** | **6 / 10** | Transport, Tempo-Rampen (`Zeitachse` mit `ln_1p`/`exp_m1`), Sidechain-Topologie und Latenzausgleich sind im Normalfall präzise und durch Zufallstests gut abgesichert. Kritische Lücken klaffen bei Mehrspur-Aufnahmen mit gleichem bereinigtem Spurnamen (WAV-Überschreibung), `Varispeed::Band` (Overshoot über +6 dBFS nach dem Ausgangsschutz, fehlerhafte Aufnahme-Skalierung bei `BandUndMidi`), fehlender Latenz-Aktualisierung nach `SetState` sowie beim Projektwechsel (leaked `ExportDialog.ziel`, überschriebene gemerkte Werkzeuge). |
| 4 | **DSP-Qualität** | **8 / 10** | `osynth-geraete` ist handwerklich stark: 64-Bit-TPT-SVF mit Vicanek-Anpassung, exakt berechneter diskreter Quadratur-Hüllkurve (`eq/dynamik.rs`), elliptischer 4×-Polyphasen-Überabtastung, ADAA1 und vorbildlicher Kennzeichnung von `(B)/(M)/(A)`. Punktabzug gibt es für die umgehbare Einzelkanal-`NaN`-Prüfung im Kompressor, den periodischen Fehl-Reset des Sidechain-Filters bei DC (`still()`), einen messbaren 2,5-dB-Kammfilter in `Faerbung` bei kleinem Momentanpegel und den −0,24-dBTP-Impulsfehler im `TruePeak`-Filter. |
| 5 | **Robustheit gegen Plugins** | **5 / 10** | Prozess-Isolation per `memfd`+`pidfd` und der 3-Abstürze-in-30-s-Schutz sind der richtige Ansatz, aber die Umsetzung hat schwerwiegende Lücken: Jedes geschlossene X11-Plugin-Fenster lässt den Worker dauerhaft auf 100 % CPU laufen (`POLLNVAL`), ein fehlerhafter Worker kann den Host-Audio-Thread über `header.neben_vorrat` per `SIGSEGV` abschießen, und Multi-Out-Plugins (Kontakt 8 > 8 Busse, CLAP > 32 Kanäle) laufen in Spezifikationsverstöße bzw. Slice-Aliasing-UB. Hinzu kommen unbedingtes 1-Sekunden-`GetState`-Polling auf jedem Plugin, fehlender Write-Timeout am Steuer-Socket und Wettläufe beim Neustart. |
| 6 | **Oberfläche** | **6 / 10** | Das visuelle Design, das Culling in Arrangement und Mixer sowie die nachvollziehbare Logik-Anlehnung (`Werkzeug`, `Marquee`, `Blenden`) sind stimmig. Problematisch sind der unvollständige Zustands-Reset bei Projektwechsel (Export-Ziel zeigt weiter aufs alte Projekt; gemerkte Werkzeuge `af-60` werden sofort überschrieben), 3–4 vollständige `Projekt`-Deep-Equality-Vergleiche pro 60-FPS-Frame, ein unbegrenzt wachsender `egui::Context::data`-Zustandsmüll (u. a. 3×8192-FFT-Analyzer je EQ-ID) und fest verdrahtete Tastenkürzel in `eigen/mod.rs`. |
| 7 | **Tests** | **7 / 10** | 1 161 schnelle, deterministische Tests inklusive Zufallstests (`pruefung_durcheinander`, `pruefung_affe`) und `assert_no_alloc` sind für vier Tage Entwicklung bemerkenswert. Blinde Flecken liegen genau dort, wo Tests das echte Programm abkürzen: keine echten X11-Plugin-Fenster (`RunLoop`-Spin unentdeckt), keine echten Wayland-Viewports/DnD, keine JACK-Callback-Echtzeitprüfung, Blockgröße 1 beim Kompressor weggelassen, `NaN`-Test nur symmetrisch Mono ohne Verzerrung, und über ein Dutzend Plugin-Tests kehren ohne lokale `~/.clap`/`~/.vst3` still als `ok` zurück. |
| 8 | **Messplatz** (`osynth-messplatz`) | **7 / 10** | Kohärente Testsignale, deterministische 64-Bit-Auswertung, analytische Soll-Referenzen und die unabhängige SciPy-Gegenprobe sind methodisch vorbildlich. Ein gemeinsamer Spezifikationsfehler in Rust **und** Python macht `impulsantwort` und `abkling_db` bei Plugins mit größerer Latenz (> 2048 Samples, z. B. Linear-Phase-EQ) unbrauchbar; außerdem fehlen Farina-Zeitfensterung beim Sweep, Stereo-/Sidechain-Messung, Latenz-Update nach `--zustand` und ein realitätsnahes Lastsignal im CPU-Benchmark. |
| 9 | **Sicherheit und Daten** | **6 / 10** | `projektstand` schützt Daten auf der Platte vorbildlich (atomares `tmp -> fsync -> rename -> dir-fsync`, `0o444`-Objekte, `flock`, `.daw-sicherungsziel`, `OSY-77`-Warten beim Beenden). Schwere Gegenbeispiele mindern die Note deutlich: unvalidiertes `Inhalt`-JSON erlaubt absoluten wie relativen Path-Traversal und Panics, `Bibliothek::verschieben` löscht Original-Samples bei Symlinks dauerhaft, defekte `Plugins.json` wird ohne Backup überschrieben, `Projekt`-`NaN` erzeugt unlesbare Projektdateien, und `rechte_maustaste` zerschießt die gesamte `einstellungen.json`. |

---

## Abgleich mit den Eigenprüfungen (`pruefung-2026-12-01.md` & `antworten-2026-12-01.md`)

1. **Bestätigt:** Die Fixes OSY-75 bis OSY-79 sowie die in `pruefung-2026-12-01.md` genannten Tests bauen sauber und laufen alle grün (1 161/1 161). Die dort ehrlich benannten Prüflücken (echte X11-Fenster, Wayland-Fenster, echte Plugins, JACK) sind tatsächlich die Quellen der schwersten unentdeckten Bugs (insbesondere K1, K6, W1).
2. **Widerlegt / unvollständig umgesetzt:**
   - `antworten-2026-12-01.md` (`af-60`, „gemerkte Werkzeuge bleiben erhalten“): Beim **Projektwechsel** setzt `app.rs:817` `self.arr = Arrangement::default()` zurück und `einstellungen_abgleichen` (`app.rs:2035`) überschreibt sofort `einstellungen.json` wieder mit `Zeiger`/`Marquee` (**W2**).
   - `einstellungen.rs:39,42` (`werkzeug_nachsichtig`): Der Schutz gegen unbekannte Werkzeugnamen wurde bei `werkzeug_links` und `werkzeug_strg` eingebaut, aber bei `rechte_maustaste` (`einstellungen.rs:35`) vergessen (**W13**).
   - `antworten-2026-12-01.md` Frage 11 (Vorschlag, gleiche Spurnamen zu erlauben): Das würde den kritischen WAV-Überschreibungsfehler in `aufnahme.rs:135` (**K4**) im Alltag sofort auslösen.
   - `pruefung-2026-12-01.md` („Sichern/Wiederherstellen/Export halten“): Ein `NaN` in einem beliebigen `f64`-Feld des Projekts schreibt still JSON-`null`, das `Projekt::aus_json` anschließend dauerhaft ablehnt (**W13**); außerdem bleibt `ExportDialog.ziel` beim Projektwechsel auf dem alten Projekt stehen (**W2**).

---

## Befunde (nach Schwere sortiert)

### Kritisch

#### K1. 100 %-CPU-Endlosschleife im `osynth-plugin-worker` nach dem Schließen jedes Plugin-Fensters
- **Status:** **Belegt** (Codeanalyse + Nachweis `beleg_k1_runloop_geschlossener_fd_pollnval_spin` in [`review/tests/befunde.rs`](../review/tests/befunde.rs))
- **Wo:**
  - `crates/osynth-plugin-worker/src/runloop.rs:92-94, 108-132`
  - `crates/osynth-plugin-worker/src/clap_host.rs:527, 536-546`
  - `crates/osynth-plugin-worker/src/vst3_host.rs:1003, 1007-1009, 1021-1030`
- **Was:** Beim Öffnen eines Plugin-Fensters registriert der Worker den X11-Socket-FD über `rl.add_extra_fd(win.fd())`. `RunLoop` besitzt jedoch **keine Methode zum Entfernen** eines FDs (`remove_extra_fd` fehlt). Sobald `close_gui()` (oder ein fehlgeschlagenes `view.attached()` in `vst3_host.rs:1007`) `X11Window` droppt, wird der X11-Socket geschlossen, seine FD-Nummer bleibt aber lebenslang in `extra_fds`.
- **Warum es ein Problem ist:** `libc::poll()` auf einem geschlossenen Dateideskriptor kehrt **sofort ohne zu warten** mit `revents == POLLNVAL` zurück. Der Haupt-Thread des Plugin-Prozesses dreht ab dem ersten Schließen eines Plugin-Fensters für den Rest der Sitzung mit **100 % CPU-Last** (pro geöffnetem und wieder geschlossenem Plugin ein ganzer CPU-Kern!). Zusätzlich besteht bei späterem `open()`/`socket()` im selben Prozess (z. B. erneutes Öffnen der GUI oder Plugin-I/O) ein FD-Recycling-Risiko: `RunLoop` pollt dann fremde FDs.
- **Nachweis / Reproduktion:**
  - Automatisiert: `review/tests/befunde.rs::beleg_k1_runloop_geschlossener_fd_pollnval_spin` führt das exakte `poll(..., 100)`-Muster 50-mal aus: statt ~5 000 ms dauert es **~22 µs** bei 50× `POLLNVAL`.
  - In der App: Beliebiges CLAP- oder VST3-Plugin laden, GUI öffnen, GUI schließen → `top`/`htop` zeigt `osynth-plugin-worker` dauerhaft bei ~100 % CPU.
- **Fix-Vorschlag:** `RunLoop::remove_extra_fd(&self, fd: RawFd)` ergänzen und in `clap_host::close_gui()` sowie `vst3_host::close_gui()` (und im Fehlerpfad vor `drop(win)`) **vor** dem Schließen von `X11Window` aufrufen. Zusätzlich in `runloop.rs:117-132` defensiv FDs mit `POLLNVAL` aus `extra_fds` entfernen.
- **Geschätzter Aufwand:** Klein (~0,5 Stunden, inkl. Unit-Test für `RunLoop`).

---

#### K2. Bruch der Plugin-Prozess-Isolation (Host-`SIGSEGV` durch Worker-SHM) & Rust-Aliasing-UB in `osynth-ipc`
- **Status:** **Belegt** (Codeanalyse + Nachweis `beleg_k2_shm_neben_kanal_host_crash_durch_worker` mit `shm_oob_probe` in [`review/src/bin/shm_oob_probe.rs`](../review/src/bin/shm_oob_probe.rs))
- **Wo:**
  - `crates/osynth-ipc/src/lib.rs:326-334` (`Shm::neben_kanal`) und `lib.rs:361-367` (`Shm::header` / `header_mut`)
  - `crates/osynth-plugin-host/src/rt.rs:181, 191, 196, 210-214, 276`
  - `crates/osynth-plugin-host/src/host.rs:503`
  - `crates/osynth-plugin-worker/src/main.rs:228`, `clap_host.rs:761, 787, 803`, `vst3_host.rs:1094`, `osynth-messplatz/src/kandidat/plugin.rs:369`
- **Was:**
  1. **Vertrauensbruch über Prozessgrenze:** `Shm::neben_kanal(&self, i)` prüft die Indexgrenze gegen `self.header().neben_vorrat` – ein Feld im **gemeinsamen beschreibbaren Speicher**, das der nicht vertrauenswürdige Plugin-Prozess (C++/yabridge/Wine) jederzeit überschreiben kann –, statt gegen die prozesslokale Mapping-Größe `self.groesse`.
  2. **Rust-Aliasing-UB:** `Shm::header_mut(&self) -> &mut Header` (`#[allow(clippy::mut_from_ref)]`) erzeugt exklusive `&mut`-Referenzen aus `&self`. In `rt.rs:181-214` existiert `h: &mut Header` gleichzeitig mit `&Header` (durch `shm.neben_kanal()` auf Zeile 196) **und** gleichzeitig mit dem Aufsichts-Thread `osynth-aufsicht` (`host.rs:503`, `k.shm.header()`). In `clap_host.rs` und `vst3_host.rs` überlappen `&mut Header` aus `main.rs` und Neben-Referenzen ebenso.
- **Warum es ein Problem ist:** Das oberste Architekturziel aus `docs/m1-plan.md` lautet, dass ein fehlerhaftes Plugin niemals die DAW mitreißt. Überschreibt ein Bug (Buffer-Overflow im C++-Plugin) `header.neben_vorrat`, berechnet der **Engine-Audio-Thread** einen Zeiger hinter sein `mmap` und stürzt per `SIGSEGV` ab – die ganze DAW ist tot. Zudem darf LLVM bei verletzter `noalias`-Garantie von `&mut Header` Lese-/Schreibzugriffe über Prozesse/Threads hinweg umordnen oder wegoptimieren.
- **Nachweis / Reproduktion:** `review/tests/befunde.rs::beleg_k2_shm_neben_kanal_host_crash_durch_worker` startet `shm_oob_probe` als isolierten Prozess: `Shm::create_mit_vorrat("review-probe", 48_000, 1)`, Worker schreibt `neben_vorrat = 4096`, Host ruft `neben_kanal(2048)` auf → Prozess endet reproduzierbar mit **Signal 11 (`SIGSEGV`)**.
- **Fix-Vorschlag:**
  1. In `Shm` die lokale Kanalanzahl `vorrat: usize` aus `self.groesse` beim `map()` berechnen und speichern (`(size - size_of::<Header>()) / size_of::<[f32; MAX_FRAMES]>()`); `neben_kanal` ausschließlich gegen `self.vorrat` prüfen. Gleiches für `neben_eingaenge`/`neben_ausgaenge` (jeden `NebenBus`-Index lokal gegen `self.vorrat` kappen).
  2. `header_mut(&self) -> &mut Header` abschaffen: Header-Felder entweder atomar (`AtomicU32`/`AtomicU64`) oder über `UnsafeCell`-Hilfsmethoden mit Rohzeigern (`ptr::addr_of_mut!`) pro Feldzugriff (Audio-Puffer, Events, Transport) nur innerhalb der jeweiligen Protokollphase (`phase == 0` bzw. `1`) ansprechen, sodass niemals gleichzeitig `&mut Header` und `&Header` existieren.
- **Geschätzter Aufwand:** Mittel (~0,5–1 Tag).

---

#### K3. Path-Traversal (absolut & relativ) und Absturz-Panic beim Laden von `Inhalt`-Hashes
- **Status:** **Belegt** (Codeanalyse + Nachweis `beleg_k3_inhalt_path_traversal_und_panic` in [`review/tests/befunde.rs`](../review/tests/befunde.rs))
- **Wo:**
  - `crates/osynth-modell/src/lib.rs:50-63` (`#[derive(Deserialize)] #[serde(transparent)] pub struct Inhalt(String)`)
  - `crates/projektstand/src/inhalt.rs:60-63` (`Objektlager::pfad`)
  - `crates/projektstand/src/speicher.rs:268-271` (`Projektspeicher::sample_pfad`)
- **Was:** `Inhalt::aus_hex()` prüft sauber auf genau 64 Kleinbuchstaben-Hexzeichen – aber `#[serde(transparent)]` umgeht diese Prüfung beim JSON-Deserialisieren vollständig. `Objektlager::pfad` zerlegt den String blind mit `self.objekte().join(&h[..2]).join(&h[2..])`.
- **Warum es ein Problem ist:**
  1. **Absoluter Pfad-Ausbruch:** Beginnt `&h[2..]` mit `/` (z. B. `"00/etc/passwd"` oder `"00/home/stevenh/..."`), verwirft Rusts `Path::join` den gesamten Basis-Pfad und liefert direkt `/etc/passwd`! Über `sample_pfad()` lädt und dekodiert die Audio-Engine beliebige Dateien außerhalb des Projektordners (ohne Hash-Prüfung); `lager.hat()` wird zum Existenz-Orakel, `lager.lesen()` öffnet und liest die Fremddatei erst komplett in den RAM, bevor der Hash-Vergleich scheitert.
  2. **Relativer Traversal:** `"..../ausserhalb.txt"` (`&h[..2] = ".."`, `&h[2..] = "../ausserhalb.txt"`) entkommt ebenso aus `verlauf/objekte/`.
  3. **Garantierte Panic:** Jeder Hash mit `< 2` Bytes (`""`, `"a"`) oder Mehrbyte-UTF-8 an Byte 2 (`"aä"`) bringt DAW und `projektstand`-CLI sofort per Slice-Panic zum Absturz.
- **Nachweis / Reproduktion:** `review/tests/befunde.rs::beleg_k3_inhalt_path_traversal_und_panic` beweist absoluten Ausbruch, relativen Traversal sowie beide Panics (`byte index 2 is out of bounds` / `not a char boundary`).
- **Fix-Vorschlag:** Manuelles `impl<'de> Deserialize<'de> for Inhalt` in `osynth-modell`, das `Inhalt::aus_hex(&s)` aufruft und ungültige Werte mit `serde::de::Error::custom` ablehnt. Zusätzlich defensiv in `Objektlager::pfad` eine `debug_assert!`/Validierung (oder `Inhalt` intern als `[u8; 32]` speichern, was das Problem typmäßig unmöglich macht).
- **Geschätzter Aufwand:** Klein (~1 Stunde; Umstellung auf `[u8; 32]` ca. 2 Stunden).

---

#### K4. Mehrspur-Audioaufnahme überschreibt/beschädigt WAV-Dateien bei gleichem bereinigtem Spurnamen
- **Status:** **Belegt** (Codeanalyse + End-to-End-Nachweis `beleg_k4_aufnahme_ueberschreibt_wav_bei_gleichem_bereinigtem_namen` durch `Pruefstand` in [`review/tests/befunde.rs`](../review/tests/befunde.rs))
- **Wo:**
  - `crates/osynth-engine/src/aufnahme.rs:127-148` (Kollision) und `161-171` (Shutdown-Drain ohne `ueberspringen`)
  - `crates/osynth-engine/src/steuerung.rs:909-911` (doppelter `Befehl::Aufnahme` überschreibt laufende Aufnahme)
- **Was:**
  1. In `aufnahme.rs:127` wird `nummer += 1` einmal **vor** der Schleife `for s in &spuren` hochgezählt; alle aufnahmebereiten Spuren im selben Take bilden den Dateinamen `{dateiname(&s.name)}-{zeit}-{nummer}.wav`. Haben zwei Spuren denselben Namen (z. B. zwei Spuren „Audio“, oder nach Frage 11 aus `antworten-2026-12-01.md` zwei „Serum 2“) oder denselben bereinigten Namen (`"Audio 1"` und `"Audio_1"`, da Leerzeichen zu `_` werden), öffnen zwei `WavWriter` **exakt dieselbe Datei** gleichzeitig.
  2. Im Shutdown-Drain (`aufnahme.rs:161-171`) wird `t.ueberspringen` (Latenz-Verschnitt am Take-Anfang) ignoriert, sodass kurze Takes beim Beenden falsch verschoben gespeichert werden.
  3. Ein erneutes `Befehl::Aufnahme` während bereits laufender Aufnahme (`steuerung.rs:909-911`) schickt erneut `SchreibBefehl::Sitzung`, was `takes_offen` / `Status::aufnahme_offen` aus dem Tritt bringen kann.
- **Warum es ein Problem ist:** Stiller, unwiederbringlicher **Datenverlust bei Audioaufnahmen**: Beide Spuren melden `Ereignis::AudioAufgenommen` mit demselben Pfad; Spur 1 wird komplett von Spur 2 überschrieben (oder die WAV-Header zerhackt).
- **Nachweis / Reproduktion:** `review/tests/befunde.rs::beleg_k4_aufnahme_ueberschreibt_wav_bei_gleichem_bereinigtem_namen` nimmt gleichzeitig Spur `"Audio 1"` (+0,5 auf Eingang 0) und Spur `"Audio_1"` (−0,25 auf Eingang 1) auf → beide erhalten denselben Dateinamen `"Audio_1-<zeit>-1.wav"`, alle 10 240 Samples enthalten ausschließlich `−0.25`; die Aufnahme von Spur 1 ist verloren.
- **Fix-Vorschlag:** In `aufnahme.rs:134-135` einen eindeutigen Spur-Index oder eine verkürzte `s.id` in den Dateinamen aufnehmen (`{dateiname(&s.name)}-{i+1}-{zeit}-{nummer}.wav`) und mit `OpenOptions::new().create_new(true)` öffnen, sodass eine Kollision nie still überschreiben kann. Im Shutdown-Drain (`aufnahme.rs:161`) `t.ueberspringen` wie in der Hauptschleife berücksichtigen und `Befehl::Aufnahme` bei bereits laufender Aufnahme ignorieren.
- **Geschätzter Aufwand:** Klein (~1–2 Stunden inkl. Test).

---

#### K5. Kompressor: Einzelkanal-`NaN` vergiftet IIR-Filter dauerhaft für den Rest der Sitzung (trotz NaN-Schutz)
- **Status:** **Belegt** (Codeanalyse + Nachweis `beleg_k5_kompressor_einzelkanal_nan_vergiftet_dauerhaft` in [`review/tests/befunde.rs`](../review/tests/befunde.rs))
- **Wo:**
  - `crates/osynth-geraete/src/kompressor/kern.rs:518-521` (unvollständige NaN-Prüfung)
  - `crates/osynth-geraete/src/eq/mod.rs` (Kanal-EQ besitzt überhaupt keine NaN-Selbstheilung)
- **Was:** `Kompressor::prozess` prüft am Blockende nur `self.gr.is_finite() && self.gr_angewandt.is_finite() && self.mittel.leistung().is_finite()`. Bei der Standard-Erkennung (`Erkennung::Max`) nutzt Rusts `f64::max` die IEEE-754-Semantik `f64::NAN.max(0.25) == 0.25` – ein `NaN` auf nur **einem** Kanal (oder bei gültiger externer Sidechain) wird vom Detektor verschluckt! `gr`, `gr_angewandt` und `mittel` bleiben endlich, Zeile 518 löst nie aus. Gleichzeitig vergiftet das eine `NaN` die IIR-Zustände in `verzerrer.nass[0]`, `faerbung[0]`, `spitze.hoch[0]`, `filter` und `bass` dauerhaft.
- **Warum es ein Problem ist:** Liefert ein vorgeschaltetes Plugin oder eine externe Quelle ein einzelnes `NaN` auf dem linken Kanal, spuckt der Kompressor ab diesem Moment **endlos `NaN` auf dem linken Kanal** aus – selbst wenn danach stundenlang sauberes Audio anliegt. In der Engine löst der Ausgangsschutz permanent aus; erst Entfernen oder Transport-Reset befreit den Kanal. Der bestehende Test `kompressor.rs:576` (`nan_am_eingang_vergiftet_den_kompressor_nicht`) bemerkte das nicht, weil `Pruefling::lauf` denselben Monowert identisch auf L **und** R legt und `verzerrung = Aus` lässt.
- **Nachweis / Reproduktion:** `review/tests/befunde.rs::beleg_k5_kompressor_einzelkanal_nan_vergiftet_dauerhaft` schickt genau 1× `f32::NAN` auf L (R bleibt sauberer Sinus) bei `StudioFet` + `Verzerrung::Weich`, gefolgt von 100 sauberen Blöcken (~0,53 s): danach sind **100 % der linken Ausgangssamples weiterhin `NaN`**, während R komplett endlich bleibt.
- **Fix-Vorschlag:** Am Eingang von `Kompressor::prozess` und `KanalEq::prozess` nicht-endliche Eingangs- und Sidechain-Samples per `if !x.is_finite() { 0.0 }` abfangen **und** am Ausgang prüfen, ob `l`/`r` nicht-endlich sind (dann `self.zuruecksetzen()` + Block nullen). Testfall für einseitiges `NaN`, externe Sidechain und aktive `Verzerrung`/`Faerbung` sowie `KanalEq` ergänzen.
- **Geschätzter Aufwand:** Klein (~1–2 Stunden).

---

#### K6. Multi-Bus-/Multi-Channel-Plugins (Kontakt 8, CLAP > 32 Kanäle): Slice-Aliasing-UB & VST3-Spezifikationsverstoß
- **Status:** **Belegt** (Codeanalyse)
- **Wo:**
  - `crates/osynth-plugin-worker/src/clap_host.rs:860-938` (`(b + c).min(31)`)
  - `crates/osynth-plugin-worker/src/vst3_host.rs:731-732, 1153-1205` (`in_buses.len().min(8)`, `out_buses.len().min(8)`, ungesicherter `i32 -> usize`-Cast)
- **Was:**
  1. `clap_host.rs:860-938` legt statische Arrays mit 32 Kanalzeigern an und klemmt Indizes per `(b + c).min(31)`. Bei Plugins mit mehr als 32 Eingangskanälen oder Ausgangskanälen (z. B. Multi-Out-Sampler/Orchester-Instrumente) zeigen alle Kanäle ab Index 31 auf denselben Puffer: `std::slice::from_raw_parts_mut` erzeugt **überlappende `&mut [f32]`-Slices** (sofortiges Rust-UB und Audiokorruption).
  2. `vst3_host.rs:1157-1205` begrenzt Ein- und Ausgangsbusse hart auf maximal 8 Busse × 8 Kanäle (`self.out_buses.len().min(8)`). Kontakt 8 meldet standardmäßig bis zu 16–32 Stereo-Ausgangsbusse (`getBusCount`). Übergibt der Host in `ProcessData` weniger `AudioBusBuffers` als vom Plugin gemeldet (und aktiviert), verletzt das die VST3-Spezifikation und führt bei vielen VST3-Plugins zu OOB-Reads/Crashs im Plugin-Prozess. Zudem wird `b.channelCount` (`i32`) in Zeile 786/1161/1193 ohne `.max(0)` nach `usize` gecastet.
- **Warum es ein Problem ist:** Kontakt 8 gehört ausdrücklich zu Stevens Ziel-Plugins (`docs/m1-plan.md`). Unsaubere Bus-Übergaben provozieren genau jene schwer reproduzierbaren Abstürze im Plugin-Worker, die Nutzer als „instabiles yabridge/Kontakt“ wahrnehmen.
- **Nachweis / Reproduktion:** Statisch klar in `clap_host.rs:926, 936` und `vst3_host.rs:1157-1205` sichtbar; reproduzierbar mit jedem CLAP-Plugin mit > 32 Gesamteingangs-/-ausgangskanälen bzw. VST3-Plugin (Kontakt 8 Multi-Out) mit > 8 Bussen.
- **Fix-Vorschlag:** Vorallokierte `Vec`s in `ClapHost`/`Vst3Host` (einmalig bei `activate()`/`setupProcessing()` auf die tatsächliche Bus-/Kanalzahl dimensioniert, im Audio-Thread Null-Allokation); nicht geroutete Zusatzbusse sauber auf vorallokierte Stille-/Scratch-Puffer (einen eigenen je Kanal, niemals aliased) legen; in VST3 Busse oberhalb der genutzten Busse über `activateBus(..., false)` deaktivieren und `channelCount.max(0) as usize` absichern.
- **Geschätzter Aufwand:** Mittel (~0,5–1 Tag).

---

#### K7. `Bibliothek::verschieben` löscht Original-Sample bei Symlink dauerhaft; beschädigte `Plugins.json` geht still verloren
- **Status:** **Belegt** (Codeanalyse + Nachweis `beleg_k7_bibliothek_symlink_loescht_original_und_plugins_json_verlust` in [`review/tests/befunde.rs`](../review/tests/befunde.rs))
- **Wo:**
  - `crates/osynth/src/bibliothek.rs:272-276, 488-491` (`verschieben` + `gleicher_inhalt`)
  - `crates/osynth/src/bibliothek.rs:342-357` (`plugins_lesen` / `plugins_schreiben`)
  - `crates/osynth/src/bibliothek.rs:328-330` (`ordner_umbenennen` Case-Check)
- **Was:**
  1. `gleicher_inhalt(a, b)` prüft zuerst `fs::canonicalize(a)? == fs::canonicalize(b)?` und gibt `Ok(true)` zurück. Existiert im Zielordner ein Symlink (z. B. `Samples/Ablage/Kick.wav -> ../Kicks/Kick.wav`) und verschiebt der Nutzer `Samples/Kicks/Kick.wav` in `Ablage`, meldet `freier_name` `Platz::Gleich(link)` – worauf Zeile 275 `fs::remove_file(datei)` ausführt und **die einzige echte Audiodatei löscht**. Zurück bleibt ein toter Symlink! (Dasselbe Risiko droht bei Hardlinks, falls nur ein Link wegfällt, wäre es dort unkritisch, bei Symlinks ist es Totalverlust.)
  2. `plugins_lesen()` (`bibliothek.rs:342-344`) verschluckt jeden Lese-/JSON-Fehler mit `unwrap_or_default()`. Beim nächsten Anlegen/Ändern eines Plugin-Ordners überschreibt `plugins_schreiben()` `Plugins.json` komplett mit einer fast leeren Datei – ohne Backup (`.kaputt`), ohne Hinweis an Steven. Zudem nutzt `plugins_schreiben` einen festen Namen `.Plugins.json.tmp` ohne Verzeichnis-`fsync`.
  3. `ordner_umbenennen` (`bibliothek.rs:329`) umgeht den `neu.exists()`-Schutz bei bloßer Groß-/Kleinschreibungsänderung (`!name.eq_ignore_ascii_case(...)`). Auf Linux (ext4/btrfs, case-sensitive) können `Kicks` und `kicks` zwei verschiedene Ordner sein – `fs::rename` überschreibt einen leeren Zielordner statt abzulehnen.
- **Warum es ein Problem ist:** Verletzung der Grundregel „nichts darf Projekte oder Samples verlieren“. Symlinks in Sample-Bibliotheken sind unter Linux Alltag; eine einzige Drag-&-Drop-Aktion löscht das Sample endgültig.
- **Nachweis / Reproduktion:** `review/tests/befunde.rs::beleg_k7_bibliothek_symlink_loescht_original_und_plugins_json_verlust` beweist in einem temporären Verzeichnis sowohl das endgültige Löschen von `Samples/Kicks/Kick.wav` (mit totem Symlink als Ergebnis) als auch das spurlose Überschreiben einer beschädigten `Plugins.json`.
- **Fix-Vorschlag:**
  1. In `verschieben()` vor `fs::remove_file(datei)` per `fs::symlink_metadata(&p)` prüfen, dass `p` **kein** Symlink ist (oder bei `canonicalize(a) == canonicalize(b)` prüfen, ob `p` Symlink ist und dann umbenennen statt Quelle löschen).
  2. Bei fehlerhafter `Plugins.json` wie in `einstellungen.rs` zuerst eine Sicherungskopie (`Plugins.json.kaputt`) ablegen, einen sichtbaren Fehler/Hinweis melden und nicht still leer überschreiben; nach `rename` auch das Elternverzeichnis `fsync`en.
  3. In `ordner_umbenennen` statt `eq_ignore_ascii_case` per `same_file`/Inode-Vergleich (`dev`, `ino`) prüfen, ob `alt` und `neu` wirklich derselbe Ordner sind.
- **Geschätzter Aufwand:** Klein (~2–3 Stunden inkl. Tests).

---

### Wichtig

#### W1. Plugin-Latenzänderung nach `SetState` wird beim Laden, Exportieren und Messen nicht ausgelesen
- **Status:** **Belegt** (Codeanalyse)
- **Wo:**
  - `crates/osynth-plugin-worker/src/vst3_host.rs:952-977`
  - `crates/osynth-plugin-worker/src/clap_host.rs:481-487`
  - `crates/osynth-plugin-host/src/host.rs:431-441`
  - `crates/osynth-engine/src/export.rs:117-120`
  - `crates/osynth-messplatz/src/kandidat/plugin.rs:478-483`
- **Was:** Weder `vst3_host::set_state` noch `clap_host::set_state` fragen nach dem Laden eines Plugin-Zustands erneut `getLatencySamples()` bzw. `PluginLatency::get()` ab und schreiben das Ergebnis in `shm.header().plugin_latency`. Viele Plugins ändern ihre Latenz durch Presets (z. B. Pro-Q 4 „Linear Phase“, Oversampling an/aus, Lookahead-Limiter), ohne während `setState` einen asynchronen `restartComponent(kLatencyChanged)`-Callback zu feuern.
- **Warum es ein Problem ist:** Beim Projektöffnen, im Offline-Export (der `vorlauf` im ersten Block festsetzt!) und im Messplatz mit `--zustand` arbeitet OSYNTH mit falscher Latenz (meist 0 Samples): Spuren sind gegeneinander verschoben, der Export schneidet den Anfang nicht sauber ab, und der Messplatz berechnet die Phase (`phase_ohne_latenz`) falsch.
- **Nachweis / Reproduktion:** Plugin mit Preset laden, das Oversampling/Linear-Phase aktiviert (ohne anschließende Parameteränderung) → `header.plugin_latency` bleibt auf dem Wert vor `SetState`.
- **Fix-Vorschlag:** Am Ende von `clap_host::set_state` und `vst3_host::set_state` stets die aktuelle Latenz beim Plugin abfragen, in `shm.header().plugin_latency` speichern und bei Änderung `OUT_LATENZ` melden (bzw. zusätzlich in `Reply` zurückgeben).
- **Geschätzter Aufwand:** Klein (~1–2 Stunden).

---

#### W2. Unvollständiger Zustands-Reset bei Projektwechsel: Export überschreibt altes Projekt, gemerkte Werkzeuge (`af-60`) werden gelöscht
- **Status:** **Belegt** (Codeanalyse)
- **Wo:**
  - `crates/osynth/src/app.rs:802-832` (`projekt_wechseln_jetzt`), `app.rs:2035` (`einstellungen_abgleichen`), `app.rs:1390-1397` (`Aktion::ExportDialog`)
  - `crates/osynth/src/export.rs:62-69` (`ExportDialog::oeffnen`)
- **Was:**
  1. `projekt_wechseln_jetzt` setzt `self.export` nicht zurück. Da `ExportDialog::oeffnen` (`export.rs:65`) `self.ziel` nur füllt, `if self.ziel.is_none()`, bleibt nach einem Export in Projekt A beim Öffnen von Projekt B der alte Zielpfad `.../ProjektA/Bounces/ProjektA.wav` stehen!
  2. Zeile 817 überschreibt `self.arr = Arrangement::default()` (Zeiger / Marquee), ohne die gemerkten Werkzeuge aus `self.einst` wiederherzustellen. Im nächsten Frame ruft `app.rs:2035` `einstellungen_abgleichen()` auf und überschreibt `einstellungen.json` dauerhaft mit den Standard-Werkzeugen – direkt entgegen `af-60` (`antworten-2026-12-01.md:38`).
  3. Auch `self.automation`, `self.drummer`, `self.wellen`, `self.tempo_frage`, `self.aufnahme_start/lauf` und offene Wartezustände (`sichern_wartet`/`duplizieren_wartet`/`loeschen_wartet`) werden beim Projektwechsel nicht zurückgesetzt und können ins neue Projekt durchschlagen.
  4. Beim Öffnen des Export-Dialogs (`app.rs:1393-1396`) wird `PluginZustaendeHolen` nur angestoßen, ohne vor dem Freigeben von „Exportieren“ auf die Antworten zu warten (anders als bei Strg+S / `plugin_zustaende.rs`). Bei langsamem Plugin oder schnellem Klick exportiert OSYNTH veraltete Plugin-Zustände.
- **Warum es ein Problem ist:** Ein Export in Projekt B kann still den Bounce von Projekt A überschreiben; Nutzereinstellungen gehen bei jedem Projektwechsel verloren; geänderte Plugin-Presets landen u. U. nicht im Export.
- **Nachweis / Reproduktion:** In Projekt A `Strg+B` öffnen (setzt `ziel` auf Projekt A) → Projekt B öffnen → `Strg+B` öffnen: Zielpfad zeigt noch auf Projekt A. Werkzeuge auf z. B. Schere + Blende stellen → anderes Projekt öffnen → Werkzeuge sind wieder Zeiger + Marquee und in `einstellungen.json` überschrieben.
- **Fix-Vorschlag:** Eine zentrale Methode `App::projektzustand_leeren()` in `projekt_wechseln_jetzt` aufrufen, die `export`, `automation`, `drummer`, `wellen`, `tempo_frage`, Aufnahme- und Wartezustände leert und `arr.werkzeug` / `arr.werkzeug_strg` / `arr.werkzeug_rechts` sofort wieder aus `self.einst` übernimmt. Im Export-Dialog „Exportieren“ warten lassen (mit kurzem Timeout wie in `plugin_zustaende.rs`), bis `PluginZustaendeHolen` abgeschlossen ist.
- **Geschätzter Aufwand:** Klein bis mittel (~3 Stunden inkl. App-Tests).

---

#### W3. Bandmaschine-Varispeed & `BandUndMidi`-Aufnahme: Ausgangsschutz umgangen, falsche RT-Frist/CPU-Anzeige, Klicks am Eingang
- **Status:** **Belegt** (Codeanalyse + Nachweis `beleg_w3_w12_bandmaschine_ueberschwingen_und_true_peak_impuls` in [`review/tests/befunde.rs`](../review/tests/befunde.rs))
- **Wo:**
  - `crates/osynth-engine/src/kern.rs:220-255, 329-332, 346, 349`
  - `crates/osynth-engine/src/band.rs:173-194`
  - `crates/osynth/src/app.rs:193-195` (`aufnahme_uebernehmen`)
- **Was:** Fünf zusammenhängende Fehler im Varispeed-Pfad:
  1. **Ausgangsschutz umgangen:** `self.ausgang()` (Schutzgrenze +6 dBFS und Kopfhörer-Deckel) läuft innerhalb von `prozess_innen()` **vor** `band.ausgeben()`. Das 16-Tap-Sinc-Filter der Bandmaschine erzeugt an steilen Kanten Gibbs-Überschwingen über +6 dBFS hinaus – ohne dass `Schutz` auslöst!
  2. **RT-Frist und CPU-Anzeige um bis zu Faktor 2 falsch:** Bei +100 % Varispeed (`faktor = 2.0`) ruft `kern.prozess(256)` innen `prozess_innen(512)` auf. `frist_ende` (`kern.rs:330`) rechnet die Frist aus `m = 512` statt der realen JACK-Blockgröße `n = 256` – die Plugin-Frist übersteigt damit die gesamte JACK-Periode (6,4 ms > 5,33 ms), was Aussetzer provoziert, und `anzeige.cpu` meldet die halbe echte Auslastung.
  3. **Blockgrenzen-Klicks bei Eingang/Mithören:** `band.eingang_umrechnen()` (`band.rs:173-186`) interpoliert zustandslos je Block mit variabler Schrittweite `n / m` (bei Block 1 durch den Vorlauf `w` um mehrere Samples versetzt) → Klicks und Tonhöhen-Jitter beim Aufnehmen/Mithören.
  4. **Vorzeitiges Verwerfen von Überblendungen bei `bedarf == 0`:** Bei sehr kleinen Blöcken und langsamem Varispeed (`bedarf == 0`) läuft `prozess_innen(0)` trotzdem einmal durch und kann laufende Graph-Blenden (`self.blende`) fortschalten, ohne Samples zu blenden.
  5. **Falsche Clip-Länge/Tempo bei Aufnahme unter `BandUndMidi`:** `app.rs:193-195` skaliert die Zeitkarte nur für `VarispeedModus::NurGeschwindigkeit`, nicht für `BandUndMidi` – obwohl `steuerung.rs:515` auch bei `BandUndMidi` `band = 1.0` hält und den Transport mit `v.faktor()` skaliert! Aufgenommenes Audio bekommt falsches `quell_tempo` und falsche Clip-Länge.
- **Warum es ein Problem ist:** Überschwingen über +6 dBFS bzw. den Kopfhörer-Deckel untergräbt Stevens Gehörschutz-Garantie; fehlerhafte Fristen führen zu Xruns; Aufnahmen im Modus `BandUndMidi` sind schlicht falsch getimet.
- **Nachweis / Reproduktion:** `review/tests/befunde.rs::beleg_w3_w12_bandmaschine_ueberschwingen_und_true_peak_impuls` speist ein ±1,90-Rechteck (+5,58 dBFS, unterhalb +6 dBFS) durch `Varispeed::Band (+37 %)` → Ausgangsspitze erreicht **2,3160 (+7,29 dBFS)** bei `Schutz::Bereit`.
- **Fix-Vorschlag:**
  1. `ausgang()` (Kopfhörer-Deckel, Ausgangsschutz, Master-Pegel/Lautheit) nach `band.ausgeben()` auf dem realen Ausgangsblock `n` ausführen.
  2. `frist_ende` und `anzeige.cpu` einmalig auf äußerem `n` und `t0` in `Kern::prozess` berechnen und an `prozess_innen` durchreichen; bei `bedarf == 0` `prozess_innen` gar nicht erst aufrufen.
  3. `band.eingang_umrechnen` phasenkontinuierlich mit festem Schritt `1 / faktor` und 1-Sample-Puffer über Blockgrenzen führen.
  4. In `app.rs:194` `matches!(v.modus, VarispeedModus::NurGeschwindigkeit | VarispeedModus::BandUndMidi)` prüfen.
- **Geschätzter Aufwand:** Mittel (~0,5–1 Tag inkl. Tests).

---

#### W4. Unbedingtes `GetState`-Polling jede Sekunde auf jedem laufenden Plugin
- **Status:** **Belegt** (Codeanalyse)
- **Wo:** `crates/osynth-plugin-host/src/host.rs:94, 564-568`
- **Was:** `SICHERN_ALLE = Duration::from_secs(1)` zwingt den Aufsichts-Thread, **jede Sekunde** ein `Request::GetState` (Serialisierung im Plugin + Base64 + JSON über Unix-Socket) für **jedes einzelne laufende Plugin** anzufordern – selbst wenn der Nutzer nichts berührt hat und das Projekt stillsteht.
- **Warum es ein Problem ist:** Komplexe Synthesizer und Sampler (Serum 2, Kontakt 8) haben Zustände von mehreren Megabyte und sperren in `getState()` häufig interne Mutexe, die auch der Audio-Thread berührt. Jede Sekunde MB-weise Base64/JSON über Sockets zu pumpen, verursacht unnötige CPU-Last, Allokationen im Worker und potenzielle Audio-Aussetzer bei größeren Projekten.
- **Nachweis / Reproduktion:** Direkt ersichtlich in `host.rs:94` (`const SICHERN_ALLE: Duration = Duration::from_secs(1);`) und `564-568`. Mit 10–20 Plugins im Projekt feuert `sichern_wenn_frei()` 10–20× pro Sekunde `GetState`.
- **Fix-Vorschlag:** Periodisches `GetState`-Polling drastisch entschärfen (z. B. 30–60 s nur bei geöffnetem Plugin-Fenster, sonst ereignisgetrieben nach `OUT_PARAM`/`OUT_GESTE_ENDE`/`OUT_ZUSTAND` sowie explizit vor `Strg+S`, Autosicherung und Export über `PluginZustaendeHolen`).
- **Geschätzter Aufwand:** Klein (~2 Stunden).

---

#### W5. Fehlender Write-Timeout am Plugin-Steuer-Socket kann Host-Aufrufer blockieren
- **Status:** **Belegt** (Codeanalyse)
- **Wo:** `crates/osynth-plugin-host/src/worker.rs:120, 159-174`
- **Was:** `Worker::spawn` und `request_frist` setzen ausschließlich `set_read_timeout`, aber **niemals** `set_write_timeout`.
- **Warum es ein Problem ist:** Hängt ein Plugin-Worker im Haupt-Thread (z. B. modaler Wine-Dialog oder Deadlock in `setState`), füllt sich der Kernel-Socket-Puffer (~212 KB). Sobald ein größerer `Request::SetState` (z. B. Kontakt-/Serum-Preset) über `writeln!(self.writer, ...)` gesendet wird, blockiert der Aufrufer (Aufsichts- oder Steuer-Thread) **unbegrenzt**, bis der Worker von außen gekillt wird.
- **Nachweis / Reproduktion:** Große `SetState`-Nachricht (> 256 KB) an einen mit `SIGSTOP` angehaltenen Worker senden → `request_frist(..., 1s)` kehrt nie zurück.
- **Fix-Vorschlag:** `set_write_timeout(Some(frist))` parallel zu `set_read_timeout` setzen (Standard 10 s, in `request_frist` auf `frist`).
- **Geschätzter Aufwand:** Sehr klein (~15 Minuten).

---

#### W6. Kompressor-DSP: (a) Periodische Fehl-Kompression & Blockgrößen-Bruch durch `still()`-Reset; (b) 2,5-dB-Kammfilter in `Faerbung`
- **Status:** **Belegt** (Codeanalyse + Nachweise `beleg_w6a_kompressor_still_reset_dc_impuls_und_blockgroessen_bruch` & `beleg_w6b_kompressor_faerbung_kammfilter_bei_niedrigem_pegel` in [`review/tests/befunde.rs`](../review/tests/befunde.rs))
- **Wo:**
  - `crates/osynth-geraete/src/kompressor/kern.rs:285-287, 362-364, 372-374`
  - `crates/osynth-geraete/src/kompressor/faerbung.rs:42-61` und `crates/osynth-geraete/src/bausteine/saettigung.rs:209-215`
- **Was:**
  1. **`still()`-Reset auf Filterausgang:** Nach dem Sidechain-Filter (`self.filter`) bzw. Bass-Shelf (`self.bass`) ruft `Kompressor::prozess` `zuruecksetzen()` auf, sobald alle Ausgangssamples des aktuellen Blocks `< 1e-15` sind. Bei einem Signal mit DC-Anteil klingt der HPF-Ausgang unter `1e-15` ab, während der Filter-Integrator intern den DC-Wert hält. `zuruecksetzen()` löscht den Integrator – im nächsten Block trifft der weiter anliegende DC-Wert auf ein leeres Filter, löst einen massiven Transienten-Impuls im Detektor aus und bewirkt periodische Fehl-Kompression! Zudem hängt der Auslösezeitpunkt direkt von der Blockgröße ab.
  2. **`Faerbung`-Kammfilter bei kleinem Momentanpegel:** `ungerade(c, h3, h5)` nutzt die Tschebyschow-Polynome `T3(c) = 4c³ - 3c` und `T5(c) = 16c⁵ - 20c³ + 5c`. Deren linearer Anteil (`+(3·h3 + 5·h5)·c`) hebt sich nur für einen stationären Vollaussteuerungs-Sinus (`|x| = huelle`) gegen den Kubik-/Quintik-Grundton auf. Bei `|x| << huelle` (typisch im 200-ms-Release nach jedem Transienten oder bei perkussivem Material) verschwinden `c³` und `c⁵`, während der lineare Term als **um 4–19 Samples verzögerter Grundton** (`+15 %` bei `StudioFet` mit `h3=0.03, h5=0.012`) zum unveränderten Trockensignal addiert wird → deutlicher Kammfilter im hörbaren Grundton!
- **Warum es ein Problem ist:** (a) verletzt Blockgrößen-Invarianz (und erzeugt reproduzierbare Pump-Artefakte bei DC-Offset); der bestehende Test `blockgroesse.rs:76` prüfte den Kompressor nicht mit Blockgröße 1 und ohne DC-Offset. (b) widerspricht dem ausdrücklichen Designziel in `faerbung.rs:9-13` („Grundwelle bleibt gleich, kein Phasengang im Nutzsignal“): Auf Transienten-/Drum-Material entsteht statt reiner 3./5. Harmonischer eine hörbare ±1,3-dB-Kammfilter-Verfärbung.
- **Nachweis / Reproduktion:**
  - `beleg_w6a`: Stationäres DC `0.5` mit 500-Hz-Sidechain-HPF bricht nach > 0,5 s auf **0,0690 (−17 dB Fehl-Kompression!)** ein; Block 256 vs. 64 weicht um **0,4310** ab.
  - `beleg_w6b`: `StudioFet`-Färbung auf −40-dBFS-Sinus während des 200-ms-Releases nach einem 0-dBFS-Impuls zeigt **2,54 dB Grundton-Welligkeit (−1,33 dB bis +1,21 dB)** über 100 Hz – 10 kHz.
- **Fix-Vorschlag:**
  1. `still()`-Reset komplett entfernen und stattdessen auf den ohnehin vorhandenen FTZ/DAZ-Schutz (`denormal::Schutz::an()` – auch direkt in `Kompressor::prozess` aktivieren!) bzw. `beruhigen()` nur auf den internen Filterzuständen setzen (nur nullen, wenn Eingang **und** alle Filterzustände `< 1e-30`).
  2. In `Faerbung` entweder (a) das verzögerte Grundsignal phasenrichtig abziehen (`x_verzoegert` oder reine `c³`/`c⁵`-Terme ohne den linearen `-3c`/`+5c`-Anteil bei kleinem `|c|`, skaliert mit `c²`-Blende oder echtem `tanh`/`softclip`-Zusatz `f(x) - x` im Überabtast-Zweig), oder (b) für reinen Klirr das gesamte Signal phasenstarr durch den 4×-Zweig führen.
- **Geschätzter Aufwand:** Klein für (a) (~1 Stunde), mittel für (b) (~0,5 Tag inkl. Messplatz-Abnahme).

---

#### W7. Skalierungs-Engpass bei vielen Spuren: Mehrere volle `Projekt`-Vergleiche je 60-FPS-Frame & Voll-Klon/Graph-Neuaufbau pro Fader-Tick
- **Status:** **Belegt** (Codeanalyse)
- **Wo:**
  - `crates/osynth/src/app.rs:1688, 1695, 1980, 2056, 2061-2062`
  - `crates/osynth/src/arrangement.rs:848` (`p.busse.clone()` pro Frame)
  - `crates/osynth/src/verlauf.rs:10, 35` (bis zu 300 vollständige `Projekt`-Klone im RAM)
  - `crates/osynth-engine/src/steuerung.rs:494-558` (`Steuerung::projekt` klont `Projekt`, baut gesamten `Graph` neu, ruft `samples_aufraeumen()` auf)
- **Was:**
  1. In jedem einzelnen UI-Frame (60 Hz) vergleicht die App das gesamte `Projekt` mehrfach per strukturellem `PartialEq` (`engine.projekt`, `verlauf.bild_ende`, `sitzung.ungespeichert` in `fenstertitel` und `kopf.zeichnen`), obwohl nichts geändert wurde; `arrangement.rs:848` klont dabei auch noch `p.busse`.
  2. Jede einzelne Fader-, Pan- oder Reglerbewegung während des Ziehens schickt ein komplett geklontes `Projekt` an die Engine. `Steuerung::projekt` klont es erneut, baut `Struktur::aus()` komplett neu, allokiert alle Kanäle/Puffer, scannt alle Clips in `samples_aufraeumen()` und schiebt eine neue `Box<Struktur>` an den Audio-Thread (der die alte Struktur wieder zum Aufräumen zurückschickt).
  3. `Verlauf` hält bis zu 300 volle `Projekt`-Klone im Speicher – bei Projekten mit vielen MIDI-Noten, Automationspunkten und Step-Mustern wächst das schnell auf hunderte Megabyte.
- **Warum es ein Problem ist:** Bei 50–150 Spuren mit Automationskurven und MIDI-Noten fallen UI-Framerate und Fader-Flüssigkeit merklich ab, und beim schnellen Ziehen entsteht dauerhafte Allokations-/Müll-Last auf Steuer- und UI-Thread.
- **Nachweis / Reproduktion:** Direkt im Codepfad `app.rs:2056-2062` und `steuerung.rs:494-558` belegt; messbar mit einem 100-Spuren-Projekt + 10 000 Noten beim Fader-Ziehen (`perf`/Frame-Zeit).
- **Fix-Vorschlag:**
  1. Monotonen `aenderungs_zaehler: u64` (Generation) in `Sitzung` pflegen, der nur bei echten Mutationen inkrementiert wird → 60-Hz-Leerlauf-Vergleiche sinken auf einen `u64`-Vergleich (O(1)).
  2. Für häufige Live-Parameter (Fader, Pan, Send, Mute, Solo, eigene Geräte-Parameter) leichte inkrementelle `Befehl`-Varianten direkt an `Kern` senden, statt das ganze `Projekt` zu klonen und den `Graph` neu zu bauen.
  3. Langfristig für `Verlauf`: Copy-on-Write (`Arc<Spur>` / `Arc<Clip>`) im Modell, sodass ein Undo-Schritt nur die geänderte Spur klont.
- **Geschätzter Aufwand:** Mittel (~1–2 Tage für Generation + Live-Parameter-Befehle; `Arc`-CoW optional später).

---

#### W8. PDC-Graph-Tausch schaltet gesamte DAW beim Hinzufügen einer leeren Spur stumm; inkonsistente `MAX_LATENZ`-Kappung
- **Status:** **Belegt** (Codeanalyse)
- **Wo:**
  - `crates/osynth-engine/src/graph.rs:299-315` (`latenz_anders`) und `graph.rs:926-965` (`MAX_LATENZ`)
  - `crates/osynth-engine/src/kern.rs:383-385, 1051-1055` (`stumm_rest`)
- **Was:**
  1. Sobald ein einziges Plugin im Projekt Latenz > 0 hat, liefert `latenz_anders()` beim Hinzufügen einer neuen, völlig leeren Spur `true` (weil der neue Kanal eine Ausgleichsverzögerung `aus_verz > 0` erhält und im alten Graph nicht existiert). `kern.rs:383` setzt daraufhin `self.stumm_rest = neu.max_verz()`, was den **gesamten Master-Ausgang** für die volle Projektlatenz (bis zu 2 Sekunden!) hart stumm schaltet.
  2. `graph.rs:926-931` kappt `vor_verz` und Sidechain-`q.verz` auf `MAX_LATENZ` (96 000 Samples), aber `graph.rs:957-965` kappt `aus_verz` und Send-`s.verz` **nicht** – summieren sich serielle Latenzen über 96 000 Samples, driften Sidechain-/Send-Zweige still auseinander (und `Verzoegerung::neu` allokiert unbegrenzt große Ringpuffer).
- **Warum es ein Problem ist:** Während der Wiedergabe eine neue Spur anzulegen unterbricht die komplette Musik (bei Linear-Phase-Plugins spürbar bis zu 0,1–2 s); inkonsistente Kappung bricht den Latenzausgleich bei extremen Plugin-Ketten.
- **Nachweis / Reproduktion:** Spur mit Latenz-Plugin (z. B. 4096 Samples) abspielen → neue leere Audiospur anlegen → Master wird für 4096 Samples (~85 ms) stummgeschaltet.
- **Fix-Vorschlag:** In `latenz_anders()` nur dann global stummschalten, wenn sich die Verzögerung eines **bereits bestehenden** Kanals ändert oder das globale Maximum wächst – ein neu hinzugefügter Kanal startet einfach mit Nullen in seinem `aus_verz`-Ringpuffer ohne Master-Stummschaltung! Alle `Verzoegerung::neu(...)`-Aufrufe konsistent über eine Hilfsfunktion gegen `MAX_LATENZ` kappen.
- **Geschätzter Aufwand:** Klein (~2 Stunden inkl. Test).

---

#### W9. Messplatz (`osynth-messplatz`): `impulsantwort` & `abkling_db` versagen bei Latenz; Sweep ohne Farina-Fenster; nur linker Kanal; unscharfes `zeitverhalten`
- **Status:** **Belegt** (Codeanalyse + Nachweis `beleg_w9_messplatz_impulsantwort_und_abkling_bei_latenz` in [`review/tests/befunde.rs`](../review/tests/befunde.rs))
- **Wo:**
  - `crates/osynth-messplatz/src/analyse/frequenzgang.rs:48, 71-75` **und** `tools/messplatz-gegenprobe/gegenprobe.py:204-207`
  - `crates/osynth-messplatz/src/analyse/frequenzgang.rs:79-108` (Sweep ohne Farina-Zeitfenster)
  - `crates/osynth-messplatz/src/analyse/zeitverhalten.rs:50-56, 74, 95-106`
  - `crates/osynth-messplatz/src/messung.rs:52-100` (CPU-Benchmark)
  - `crates/osynth-messplatz/src/kandidat/plugin.rs:383` (keine Sidechain)
- **Was:**
  1. **Gemeinsamer Latenz-Bug in Rust UND Python-Gegenprobe:** `h` umfasst `antwort[vorlauf .. vorlauf + laenge + latenz]`, beginnt also mit `latenz` führenden Nullen. Dennoch nimmt Zeile 75 `h.iter().take(2048)` für `impulsantwort` und Zeilen 72–73 `h[..laenge]` für `abkling_db`! Ab `latenz >= 2048` (z. B. Linear-Phase-EQ) besteht `impulsantwort` aus **2048 Nullen**; fällt `latenz` ins letzte Zehntel von `laenge`, meldet `abkling_db` **0,0 dB** statt −400 dB! Weil `gegenprobe.py` dieselbe Formel aus `docs/messplatz-verfahren.md` nachbaut, fiel der Fehler der Gegenprobe nicht auf (blinder Fleck gemeinsamer Spezifikation).
  2. **Sweep-Verfahren ohne Farina-Zeitfensterung:** Die Division `Y(k) / X(k)` trennt harmonische Verzerrungen nicht im Zeitbereich ab; bei nichtlinearen Plugins (Kompressor, Sättigung) verfälschen Obertöne die gemessene lineare Übertragungsfunktion.
  3. **Nur linker Kanal & keine Sidechain:** Alle Analysen werten nur `antwort.l` aus (mit grober `rechts_abweichung`-Kennzahl); M/S-EQ-Bänder, L/R-Unbalance, Stereo-Link im Kompressor und externes Sidechain-Verhalten (`neben_ein_gefuellt = 0`) bleiben unmessbar.
  4. **Unscharfes `zeitverhalten` bei schnellen Attacks:** Erzwingt Phasendrehung den `traeger`-Rückfall (`zeitverhalten.rs:53`), verschmiert das 1-ms-Fenster bei 1 kHz jeden Attack < 0,5 ms (ein idealer 0-ms-Sprung meldet `t63 ≈ 0,32 ms`, `t10_90 ≈ 0,40 ms`). Die einfache Exponentialanpassung passt zudem nicht auf Hold- oder Zweistufen-Release (z. B. Auto-Release / Opto).
  5. **CPU-Messung (`messung.rs:52-100`):** Nutzt nur einen stationären 997-Hz-Sinus bei −12 dBFS (löst Limiter/Kompressoren mit hoher Schwelle gar nicht aus), wärmt nur 10 Blöcke (~50 ms, zu kurz für den CPU-Governor) auf und pinnt keinen Kern.
- **Warum es ein Problem ist:** Der Messplatz soll objektive Referenz- und Vergleichsdaten für eigene Geräte gegen Pro-Q 4 / Logic / Fremd-Plugins liefern. Bei Linear-Phase-Plugins liefert er leere Impulsantworten und falsche Abklingwerte; bei schnellen Kompressoren systematisch verzerrte Attack-Zeiten.
- **Nachweis / Reproduktion:** `review/tests/befunde.rs::beleg_w9_messplatz_impulsantwort_und_abkling_bei_latenz` zeigt: bei `Referenz::Verzoegerung { samples: 4096 }` ist `impulsantwort` 2048× `0.0`; bei `samples: 15000` (mit `laenge = 16384`) meldet `abkling_db` exakt **`+0.00 dB`** (statt −400 dB).
- **Fix-Vorschlag:**
  1. `docs/messplatz-verfahren.md`, `frequenzgang.rs:72-75` und `gegenprobe.py:204-207` synchron auf den um `latenz` verschobenen Ausschnitt `h[latenz..latenz + laenge]` (bzw. um `latenz_spitze` zentriert für lineare Phase mit Vor-Schwingen!) umstellen.
  2. Für Sweeps eine IFFT + Farina-Zeitfensterung um `t = latenz` vor der Auswertung ergänzen.
  3. Optionalen Kanal-Parameter (`links`, `rechts`, `mitte`, `seite`) und Sidechain-Plan vorsehen; im CPU-Benchmark einen 500-ms-Warmup und ein dynamisches Programmsignal (Multiton + Transienten) ergänzen.
- **Geschätzter Aufwand:** Mittel (~0,5 Tag für den Latenz-Fix + Tests; ~1–2 Tage für Farina/Stereo/CPU).

---

#### W10. Wettläufe & Protokoll-Lücken im Plugin-Host (`osynth-plugin-host` & `osynth-engine`)
- **Status:** **Belegt** (Codeanalyse)
- **Wo:**
  - `crates/osynth-plugin-host/src/host.rs:228-245` vs. `host.rs:580-638` (Neustart-Wettlauf)
  - `crates/osynth-plugin-host/src/host.rs:505-528` (Ring-Reihenfolge & ignoriertes `OUT_PARAMS_NEU`)
  - `crates/osynth-plugin-worker/src/clap_host.rs:122` / `vst3_host.rs:260`
  - `crates/osynth-engine/src/steuerung.rs:938-947, 973` (abgekoppelte `std::thread::spawn`-Aufrufe)
- **Was:**
  1. **Neustart-Wettlauf:** `Host::neu_starten` prüft den Zustand und setzt ihn unter Lock, aber `Instanz::absturz` kann gleichzeitig im Fenster vor `zustand = Neustart` ebenfalls `starten()` auslösen → zwei konkurrierende Worker-Prozesse, ein verwaister Prozess.
  2. **Ring-Reihenfolge:** `host.rs:505` leert zuerst den kompletten `ring_rt` und erst danach `ring_main`. Kommen Gesten (`OUT_GESTE_BEGINN`/`ENDE`) über `ring_main` und Parameterwerte über `ring_rt` (oder umgekehrt), kann die Reihenfolge gegenüber der zeitlichen Reihenfolge kippen – relevant für Touch/Latch-Automation.
  3. **`OUT_PARAMS_NEU` ignoriert:** Beide Worker melden Parameter-Rescans über `OUT_PARAMS_NEU`, aber `host.rs:507-526` verwirft das Ereignis im `_ => {}`-Zweig, und `clap_host` aktualisiert seine `ParamTable` nach `rescan()` nicht. Dynamische Parameter (z. B. Makros/Modulatoren in Serum/Kontakt) fehlen im Host.
  4. **Ungeordnete GUI-Threads:** `steuerung.rs:938-947` startet für jedes `PluginFensterOeffnen`/`Schliessen` und `PluginZustaendeHolen` einen neuen losgelösten `std::thread::spawn` – schnelles Öffnen/Schließen kann sich überholen.
- **Warum es ein Problem ist:** Führt zu verwaisten Plugin-Prozessen, gelegentlich verschluckten Touch/Latch-Übergängen, fehlenden dynamischen Parametern und unzuverlässigem Öffnen/Schließen bei schnellen Klicks.
- **Nachweis / Reproduktion:** Direkt im Code an den genannten Zeilen belegt; `OUT_PARAMS_NEU` hat in ganz `osynth-plugin-host` keinen einzigen Treffer.
- **Fix-Vorschlag:** Zustandsübergänge in `Instanz` über eine gemeinsame Serialisierungs-Mutex/Zustandsmaschine (`Laeuft -> Neustart`) absichern; `OUT_PARAMS_NEU` im Host durch erneutes `Params`-Abfragen behandeln (und `ParamTable` im CLAP-Worker neu füllen); GUI-/Zustands-Befehle über eine geordnete Worker-Queue statt freier `std::thread::spawn` abarbeiten.
- **Geschätzter Aufwand:** Mittel (~0,5–1 Tag).

---

#### W11. `osynth-stretch`: Unabbrechbare, unbegrenzt gecachte Klick-Latenzmessung für Rubber Band
- **Status:** **Belegt** (Codeanalyse)
- **Wo:** `crates/osynth-stretch/src/latenz.rs:26-46, 91` und `crates/osynth-stretch/src/flex.rs:133`
- **Was:** `korrektur()` ruft `klick_versatz(..., &|| false)` auf (ignoriert den Abbruch-Flag des Render-Auftrags!) und speichert jeden `(sr, faktor*1e4, halbtoene*100)`-Schlüssel für die gesamte Prozesslaufzeit in einer statischen `HashMap` ohne Obergrenze. Bei starker Dehnung berechnet Zeile 91 `abstand_s = abstand_min_s.max(0.1 / faktor)` – beim von `flex.rs:133` erlaubten Extremwert `faktor = 1/64` sind das über **150 Sekunden Audio**, die synchron im Hintergrund gerendert werden müssen, ohne dass ein neuer Tempo-/Flex-Schritt abbrechen kann!
- **Warum es ein Problem ist:** Beim Ziehen eines Tempo- oder Flex-Markers entstehen Dutzende verschiedene `faktor`-Werte: Der Render-Thread staut sich minutenlang auf nicht abbrechbare Rubber-Band-Kalibrierläufe und die statische Map wächst unbegrenzt.
- **Nachweis / Reproduktion:** Flex-Marker auf extreme Dehnung (`faktor = 0.05`) ziehen oder Tempo-Automationspunkte bei Rubber-Band-Clips ziehen → `latenz::korrektur` blockiert den Render-Thread ohne Abbruchmöglichkeit.
- **Fix-Vorschlag:** `abbrechen`-Flag bis in `klick_versatz` durchreichen, `abstand_s` sinnvoll nach oben deckeln (z. B. 0,5 s), Cache auf feste Größe (z. B. 256 Einträge, LRU/Ring) begrenzen und `faktor` auf grobe Stufen runden oder `RubberBandStretcher::getStartDelay()` direkt nutzen und nur bei Bedarf prüfen.
- **Geschätzter Aufwand:** Klein (~2 Stunden).

---

#### W12. Master-Messung (`messung.rs`): True-Peak unterschätzt 0-dBFS-Impuls um −0,24 dBTP; unbegrenztes RAM-Wachstum & Sortieren unter Lock
- **Status:** **Belegt** (Codeanalyse + Nachweis `beleg_w3_w12_bandmaschine_ueberschwingen_und_true_peak_impuls` in [`review/tests/befunde.rs`](../review/tests/befunde.rs))
- **Wo:** `crates/osynth-engine/src/messung.rs:64-96, 126-129, 194-225`
- **Was:**
  1. `TruePeak` nutzt ein geradzahliges 48-Tap-4-Phasen-Filter mit Symmetriezentrum 23,5 – damit liegt **keine** der vier Phasen auf `t = 0` (dem eigentlichen Abtastzeitpunkt), und der unveränderte Rohsample-Betrag `x.abs()` wird nicht ins Maximum einbezogen. Ein einzelner 0-dBFS-Impuls wird systematisch zu niedrig gemeldet.
  2. `bloecke: Vec<f64>` (10 Werte/Sekunde) und `kurzwerte: Vec<f64>` wachsen in langen Sitzungen ohne Obergrenze; für LRA wird alle 100 ms der komplette Vektor **unter `g.innen.lock()`** geklont und in `O(N log N)` sortiert.
- **Warum es ein Problem ist:** True-Peak darf laut ITU-R BS.1770 niemals **unter** dem Sample-Peak liegen (ein 0-dBFS-Impuls muss ≥ 0,0 dBTP zeigen). Bei mehrstündigen Sessions wächst die Mess-Latenz und Speicherbelegung unnötig.
- **Nachweis / Reproduktion:** `review/tests/befunde.rs::beleg_w3_w12_bandmaschine_ueberschwingen_und_true_peak_impuls` speist einen einzelnen 1,0-Impuls (0,0 dBFS) → `status.true_peak_db` meldet **`−0,237 dBTP`**!
- **Fix-Vorschlag:** Entweder Rohsample `x.abs()` ins True-Peak-Maximum einbeziehen (bzw. ungeradzahliges 49-Tap-Polyphasenfilter wie ITU-R BS.1770-4 mit Phase 0 = Einheitsimpuls verwenden). Für integrierte LUFS und LRA ein festes 0,1-dB-Histogramm (z. B. 1000 Buckets von −70 bis +30 LUFS) nutzen → O(1) Speicher, O(1) Update, kein Klon/Sort unter Lock.
- **Geschätzter Aufwand:** Klein (~2–3 Stunden).

---

#### W13. Projekt- & Einstellungs-Robustheit: `NaN` macht Projekte unlesbar, `rechte_maustaste` löscht Einstellungen, Panics & Endlosschleifen in `projektstand`
- **Status:** **Belegt** (Codeanalyse + Nachweis `beleg_w13_projekt_nan_unlesbar_und_einstellungen_rechte_maustaste` in [`review/tests/befunde.rs`](../review/tests/befunde.rs))
- **Wo:**
  - `crates/osynth-modell/src/lib.rs:978-987` (`Projekt::als_json` / `aus_json`)
  - `crates/osynth/src/einstellungen.rs:35` vs. `39, 42`
  - `crates/osynth/src/sitzung.rs:160-175` (`Sitzung::oeffnen`)
  - `crates/projektstand/src/speicher.rs:89-102, 346-360, 536-574`
- **Was:**
  1. **`Projekt`-`NaN` → unlesbare Datei:** `serde_json` serialisiert `f64::NAN`/`INFINITY` stillschweigend als `null`, aber `Projekt::aus_json` lehnt `null` für `f64` ab. Gelangt über ein Plugin, einen Import oder Rechenfehler ein einziges `NaN` ins Modell, lässt sich die frisch gespeicherte Projektdatei nicht mehr öffnen.
  2. **`einstellungen.rs:35`:** `rechte_maustaste` fehlt das Attribut `#[serde(deserialize_with = "werkzeug_nachsichtig")]`, das direkt darunter für `werkzeug_links` und `werkzeug_strg` steht. Ein unbekannter Werkzeugname dort verwirft die gesamte `einstellungen.json` inklusive aller Tastenkürzel.
  3. **Kein Rückfall auf letzte Version beim Öffnen:** Ist `projekt.json` beschädigt, obwohl `verlauf/versionen/` völlig intakt ist, verweigert `Sitzung::oeffnen` (`sitzung.rs:163`) das Öffnen statt die letzte intakte Version anzubieten.
  4. **`projektstand` Edge-Cases:** `speicher.rs:93, 101` nutzt `.expect("aktive Variante existiert")` (Panic bei beschädigter `varianten.json`), `zeitleiste()` (`speicher.rs:355`) gerät bei zyklischem `vorgaenger` in eine Endlosschleife, und `wiederherstellen()`/`spur_zurueckholen()` (`speicher.rs:536-574`) halten kein gemeinsames äußeres `schreibrecht` über `offenes_sichern` + Überschreiben.
- **Warum es ein Problem ist:** Unnötige Risiken für Nutzereinstellungen und Projektdateien bei Grenzfällen oder beschädigtem Zustand.
- **Nachweis / Reproduktion:** `review/tests/befunde.rs::beleg_w13_projekt_nan_unlesbar_und_einstellungen_rechte_maustaste` beweist sowohl den unlesbaren `Projekt`-NaN-Roundtrip als auch den Verlust aller `kuerzel` bei unbekannter `rechte_maustaste`.
- **Fix-Vorschlag:** (1) Vor dem Speichern/Deserialisieren nicht-endliche `f64` im `Projekt` prüfen/bereinigen (oder Fehler vor dem Überschreiben von `projekt.json` melden, niemals unlesbares JSON auf Platte schreiben). (2) `#[serde(deserialize_with = "werkzeug_nachsichtig")]` auf `rechte_maustaste` ergänzen. (3) In `Sitzung::oeffnen` bei korrupter `projekt.json` die letzte gültige Version aus `Projektspeicher` als Wiederherstellung anbieten. (4) `.expect(...)` durch `Fehler::Beschaedigt`, Besucht-Set in `zeitleiste()` und gemeinsames Lock in `wiederherstellen`/`spur_zurueckholen`.
- **Geschätzter Aufwand:** Klein (~3–4 Stunden).

---

### Klein

#### L1. CLAP- und VST3-Detailfehler im `osynth-plugin-worker`
- **Status:** **Belegt** (Codeanalyse)
- **Wo:**
  - `crates/osynth-plugin-worker/src/clap_host.rs:98-108` (`HostPosixFdImpl` ignoriert `FdFlags`, `modify_fd` ist No-Op), `584` (`exit(3)` kollidiert mit `osynth_ipc::EXIT_LAYOUT`), `732-735` (`loop_start_seconds`/`bar_number` nehmen konstantes Tempo/Taktart an), `848` (`ClapId::new(u32::MAX)` panict bei ungültiger ID).
  - `crates/osynth-plugin-worker/src/vst3_host.rs:192, 314` (Null-Pointer-/Zero-Len-UB-Risiko in `getString`/`setBinary`/`IBStream`, negativer Cast `(right - left)` in `resizeView`, `onSize` ohne `canResize`-Prüfung), `736, 1241` (immer `kRealtime`, auch bei Offline-Export und im Messplatz).
  - `crates/osynth-plugin-worker/src/main.rs:225` (nur direktes `SCHED_FIFO` ohne RTKit-Fallback – auf Stevens konfiguriertem System OK, auf Standard-Linux `EPERM`; außerdem kein `denormal::Schutz::an()` im Worker-Audio-Thread).
  - `crates/osynth-plugin-host/src/worker.rs:104, 180` (`PR_SET_PDEATHSIG` hängt an dem spawnden Thread, nicht am Prozess – stirbt ein temporärer Thread, stirbt der Worker mit; `Worker::kill()` sendet immer hart `SIGKILL` statt `Quit`/`SIGTERM`, was bei yabridge/Wine-Hilfsprozessen Waisen hinterlassen kann).
- **Fix-Vorschlag:** `EXIT_LAYOUT`-Konflikt auflösen (`exit(4)`), `ClapId::new` gegen `u32::MAX` prüfen, `ProcessModes::kOffline` für Export/Messplatz durchreichen, `denormal::Schutz::an()` im Worker-Audio-Thread setzen, beim sauberen Beenden zuerst `Request::Quit` mit kurzem Timeout (200 ms) senden und erst danach `SIGKILL`.
- **Geschätzter Aufwand:** Mittel (~0,5 Tag gesamt).

#### L2. Engine-Kleinigkeiten (Loop-Anzeige, MIDI-Aufnahme-Latenz, Sinc-Tabelle, Drum-Kit-Aliasing)
- **Status:** **Belegt** (Codeanalyse)
- **Wo:**
  - `crates/osynth-engine/src/kern.rs:624, 635-636` (`gehoert()` springt an der Loop-Grenze visuell um `self.latenz` zu früh; `s0 < le` verfehlt exakten Treffer auf `le`).
  - `crates/osynth-engine/src/steuerung.rs:1119, 1228` (`MidiTake::start` zieht Audio-Eingangslatenz `.0` statt MIDI-Latenz `.1` ab).
  - `crates/osynth-engine/src/samples.rs:170-209` (baut bei jedem Resample-Aufruf zweimal – je Stereo-Kanal – eine 16 386-Einträge Bessel-Kaiser-Sinc-Tabelle neu, statt sie einmal in `OnceLock` zu cachen).
  - `crates/osynth-engine/src/drumkit.rs:337-342` (ungefilterte Catmull-Rom-Interpolation beim Hochpitchen bis +48 Halbtöne erzeugt deutliches Aliasing).
  - `crates/osynth-engine/src/lib.rs:359` & `gemeinsam.rs:262` (veraltete Kommentare nennen 0 dBFS statt +6 dBFS).
  - `crates/osynth-engine/src/clips.rs:235` (defensiver Hinweis: bei theoretisch extrem großen Beat-Positionen `> 1e14` könnte `grenze(k+1) == grenze(k)` wegen `f64`-Genauigkeit eine Endlosschleife erzeugen; bei normalen Werten durch `MIN_DURCHGANG = 1/64` und `TEMPO_MAX = 999` nicht erreichbar).
- **Fix-Vorschlag:** Sinc-Tabelle in `OnceLock`, korrekte MIDI-Latenz in `MidiTake`, `le`-Grenze und `gehoert()` korrigieren, Kommentare angleichen, Abbruchbedingung `g <= pos` in `clips.rs`.
- **Geschätzter Aufwand:** Klein (~2–3 Stunden).

#### L3. DSP- und Stretch-Kleinigkeiten
- **Status:** **Belegt** (Codeanalyse)
- **Wo:**
  - `crates/osynth-geraete/src/lib.rs:108` (`Anzeige::neu()` allokiert 384 KB Spektrum-Ringpuffer für **jedes** eigene Gerät, auch für Kompressoren oder bei geschlossener GUI).
  - `crates/osynth-geraete/src/kompressor/kern.rs:328, 404` (kein eigenes `denormal::Schutz::an()` in `Kompressor::prozess` im Gegensatz zu `KanalEq::prozess`; `WahreSpitze`-4×-IIR läuft auch bei völliger Stille weiter).
  - `crates/osynth-geraete/src/kompressor/kennlinie.rs:135` (`auto_gain_db` rechnet mit nominaler `ratio` statt `ratio_wirksam` der gewählten Schaltung).
  - `crates/osynth-geraete/src/bausteine/spektrum.rs:13` (Kommentar behauptet, rosa Rauschen sei bei 4,5 dB/Okt flach – rosa Rauschen fällt mit 3,0 dB/Okt, 4,5 dB/Okt ist lediglich der bekannte FabFilter-Kippwinkel).
  - `crates/osynth-stretch/src/lib.rs:7-9, 105` (veralteter Doku-Kommentar vs. Zeile 79; Bypass-Pfad gibt unsaniertes `NaN` oder ungleich lange Kanäle ungeprüft weiter), `signalsmith.rs:33, 64` (ungeprüftes C++-`new`; `f32`-Positionsgenauigkeit driftet bei > 6 Min. langen Clips), `rubberband.rs:58` (ungeprüftes `available < 0`).
- **Fix-Vorschlag:** Analyzer-Puffer nur für `KanalEq` allokieren, `denormal::Schutz` im Kompressor ergänzen, `auto_gain_db` prüfen, `rubberband`/`signalsmith`-Grenzfälle absichern.
- **Geschätzter Aufwand:** Klein (~2–3 Stunden).

#### L4. Oberflächen-Architektur, versteckte Global-Singletons und fest verdrahtete Tastenkürzel
- **Status:** **Belegt** (Codeanalyse)
- **Wo:**
  - `crates/osynth/src/` (`app.rs` 2 164 Zeilen, `arrangement.rs` 1 864 Zeilen, `steps.rs` 109 KB, `pianoroll.rs` 72 KB)
  - Über 20 `ctx.data_mut`-Einträge über `eigen/eq.rs`, `eigen/kompressor.rs`, `arrangement.rs`, `flex.rs`, `geraete.rs`, `mixer.rs`
  - `crates/osynth/src/eigen/mod.rs:91` (leitet Leertaste/`Strg+Z`/`Strg+S` aus eigenen Geräte-Fenstern fest verdrahtet weiter und ignoriert benutzerdefinierte Kürzel aus `kuerzel.rs`).
- **Was:** Zustand von Analyse-Puffern (3×8192-FFT-Analyzer je EQ-ID!), Kompressor-Verlauf, Parameter-Caches und Transienten liegt in `egui::Context::data` und wird beim Löschen von Plugins/Spuren oder Projektwechsel nie freigegeben (langsames Speicherleck). Außerdem wachsen die Hauptdateien von `osynth` schnell zu Monolithen.
- **Fix-Vorschlag:** Geräte-UI-Zustände in eine explizite, beim Projektwechsel/Löschen bereinigte Struktur unter `App` verschieben; in `eigen/mod.rs:91` die konfigurierte `Kuerzel`-Tabelle statt fester Tasten verwenden.
- **Geschätzter Aufwand:** Mittel (~0,5–1 Tag).

#### L5. Tests, die still `ok` melden, wenn lokale Plugins fehlen
- **Status:** **Belegt** (Codeanalyse)
- **Wo:** u. a. `crates/osynth-engine/tests/plugins.rs`, `sidechain_vst3.rs`, `midi_regler.rs`, `echtzeit.rs`, `crates/osynth-plugin-host/tests/laden_wettlauf.rs`
- **Was:** Über ein Dutzend Tests prüfen auf lokale Plugins unter `~/.clap`/`~/.vst3` und machen bei Fehlen ein stilles `return;`. `cargo test` zählt sie als `passed` – auf einem anderen Rechner oder in CI entsteht so ein trügerisches Grün.
- **Fix-Vorschlag:** Plugin-abhängige Tests mit `#[ignore = "braucht lokales Plugin ..."]` markieren (oder gegen das eigene `osynth-testplugin` / `osynth-messplatz-pruefplugin` laufen lassen), damit `passed` nur wirklich ausgeführte Prüfungen zählt.
- **Geschätzter Aufwand:** Klein (~1–2 Stunden).

---

## Was gut ist (nicht aus Versehen kaputt reparieren)

- **Prozess-Isolation & Epochen-Freigabe (`osynth-ipc`, `osynth-plugin-host`):** `memfd` + `mlock` + prozessübergreifender Futex + `pidfd` + atomare `benutzung`-Epochen sind ein sauberer, echtzeitfähiger Entwurf – lediglich die Trust-Boundary in `neben_kanal` und `&mut Header` müssen gehärtet werden.
- **Zero-Alloc-Audio-Kern (`osynth-engine`):** Strikte Trennung zwischen `Steuerung` und `Kern`, `rtrb`-Ringpuffer, Rückgabe alter Strukturen über `VonKern::Muell`, RAII-FTZ/DAZ (`denormal::Schutz`) und der verriegelnde Ausgangsschutz (+6 dBFS / NaN / Inf mit sanfter Blende) sind richtig konstruiert.
- **Zeitachse & Automation (`osynth-modell/tempo.rs`, `osynth-engine/zeit.rs`, `automation.rs`):** Analytische Integration von Tempo-Rampen mit `ln_1p`/`exp_m1` statt stückweiser Approximation, latenzkompensierte `Zeitspur` und topologische Sidechain-Ebenen im Graph.
- **DSP-Substanz in `osynth-geraete`:** 64-Bit-TPT-SVF mit Vicanek-Anpassung und Cut-per-Inversion, 10-ms-Parallel-Überblendung beim Bandumbau, exakte diskrete Quadratur-Hüllkurve `b2² - t2·h2` im dynamischen EQ, elliptisches 4×-Polyphasen-Oversampling mit ADAA1 und die vorbildliche `(B)/(M)/(A)`-Transparenz in den Kommentaren.
- **Absturzsicheres Projektformat (`projektstand`):** Inhaltsadressiertes `0o444`-Objektlager (BLAKE3), atomares `tmp -> fsync -> rename -> dir-fsync`, `flock`-Sperre, `.daw-sicherungsziel`-Mount-Schutz und sauberes Beenden laufender Aufnahmen/Write-Automation (`OSY-77`).
- **Oberflächen-Culling & Messplatz-Disziplin:** Arrangement und Mixer zeichnen nur den sichtbaren Ausschnitt (gut für große Projekte); `osynth-messplatz` arbeitet deterministisch in 64 Bit mit kohärenten Testsignalen und analytischen Referenzen.
- **Wayland-only-Grenze im Haupt-Binary:** `cargo tree -p osynth -e normal` enthält keinerlei X11/XCB/Xlib; X11 bleibt strikt im isolierten `osynth-plugin-worker` gekapselt.

---

## Die fünf Fixes, die ich zuerst machen würde

1. **Vertrauensgrenzen & Datenintegrität schließen (`K2` + `K3`):**  
   `Inhalt` beim Deserialisieren streng über `Inhalt::aus_hex()` validieren (Path-Traversal & Panics sofort tot) und `Shm::neben_kanal` gegen die lokale Mapping-Größe `self.groesse` prüfen sowie `header_mut(&self)` durch sichere feldweise Zugriffe ersetzen. **Warum zuerst:** Schließt die zwei einzigen echten Sicherheits-/Isolationslöcher im gesamten Projekt.

2. **`RunLoop::remove_extra_fd` + Latenz-Update nach `SetState` (`K1` + `W1`):**  
   Den 100-%-CPU-Busy-Spin nach jedem geschlossenen Plugin-Fenster abstellen und nach jedem `set_state` die aktuelle Plugin-Latenz auslesen. **Warum als Zweites:** Trifft Steven im realen Alltag sofort bei der ersten echten Sitzung mit Plugins (K1 bei jedem Fenster-Schließen, W1 bei jedem Linear-Phase-/Oversampling-Preset).

3. **Datenverlust-Fallen bei Aufnahme und Bibliothek schließen (`K4` + `K7`):**  
   Eindeutige Dateinamen je Spur (`create_new`) in `aufnahme.rs` und Symlink-Prüfung + `Plugins.json`-Sicherung in `bibliothek.rs` einbauen (bevor Frage 11 aus `antworten-2026-12-01.md` zu gleichen Spurnamen umgesetzt wird!). **Warum als Drittes:** Verhindert stillen Verlust echter Aufnahmen und Samples.

4. **Kompressor-NaN/Filter-Reset & Bandmaschine-Ausgangsschutz reparieren (`K5` + `W3` + `W6a`):**  
   Einzelkanal-`NaN` am Eingang/Ausgang von Kompressor und Kanal-EQ abfangen, `still()`-Reset im Kompressor entfernen, und in `Kern::prozess` den Ausgangsschutz + RT-Frist/CPU-Messung hinter bzw. auf die echte Bandmaschinen-Ausgabe ziehen (plus `BandUndMidi`-Fix in `app.rs:194`). **Warum als Viertes:** Hält Gehörschutz-Garantie und Audio-Stabilität auch in Extremfällen dicht.

5. **Projektwechsel-Reset + `rechte_maustaste` + Messplatz-Latenz-Fix (`W2` + `W13` + `W9`):**  
   `projekt_wechseln_jetzt` sauber aufräumen (`export.ziel`, gemerkte Werkzeuge `af-60`, `automation`, `drummer`, Wartezustände), `werkzeug_nachsichtig` auf `rechte_maustaste` setzen, `Projekt`-`NaN` beim Speichern abfangen und `frequenzgang.rs` + `gegenprobe.py` bei `impulsantwort`/`abkling_db` um `latenz` korrigieren. **Warum als Fünftes:** Wenige Stunden Aufwand, behebt sofort spürbare Alltagsfehler und macht den Messplatz auch für Linear-Phase-Plugins verlässlich.

---

## Prüfnachweis & Nicht-Geprüftes

- **Ausgeführte Workspace-Tests:** `cargo build` und `cargo test --no-fail-fast` über alle 13 Crates (`osynth`: 417, `osynth-engine`: 236, `osynth-geraete`: 140, `osynth-messplatz`: 140, `osynth-drummer`: 82, `osynth-modell`: 58, `projektstand`: 40, `osynth-stretch`: 21, `osynth-messplatz-pruefplugin`: 18, `osynth-ipc`: 4, `osynth-plugin-host`: 3, `osynth-plugin-worker`: 2, `osynth-testplugin`: 0) → **1 161 bestanden, 0 fehlgeschlagen, 9 ignoriert** (alle mit `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party`).
- **Eigenständige Beleg-Suite:** `cargo test --manifest-path review/Cargo.toml -- --nocapture` → **11/11 bestanden** (`K1`, `K2`, `K3`, `K4`, `K5`, `K7`, `W3`, `W6a`, `W6b`, `W9`, `W12`, `W13`).
- **Nicht geprüft (Grenzen des Auftrags):**
  - Live-Audiowiedergabe über PipeWire/JACK, Latenz-Loopback mit realer Hardware und subjektive Klangbewertung (Auftrag: nichts hörbar abspielen).
  - Verhalten mit realen Drittanbieter-Plugins (Serum 2, Kontakt 8, Pro-Q 4, yabridge/Wine) und echte Wayland-/X11-Fenster-Interaktion (keine fremden Plugins lesen/ausführen, kein Display-Test).
  - Tiefenprüfung der einzelnen Drum-Synthese-Kits und Stil-Tabellen in `osynth-drummer/src/klang/` und `stile.rs` (Crate-Tests liefen alle 82 grün, Code wurde nur kursorisch gesichtet).
  - `packaging/`-Skripte und reale Installation auf dem Zielsystem.
