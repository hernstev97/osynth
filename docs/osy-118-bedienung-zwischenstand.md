# Zwischenstand: Leistungstest, Merge nach `main` und sechs Bedienwünsche (OSY-118 bis OSY-123)

Stand: 02.12.2026 · Auftrag `0295` · Branch `feat/osy-118-bedienung`

---

## 1. Leistungstest und Zusammenführen nach `main`

Vor dem Zusammenführen wurde `feat/osy-106-kleine-geraete` (`744f88a8`, inkl. Kanal-EQ/Limiter/Multiband aus `0291` sowie Projektzeit, Clipper, Transient-Shaper und „Überdreht“ aus `0293`) im Release-Modus gebaut und stumm mit `osynth --leistung` auf einer Kopie von `firstsong_osynth` (5× Serum 2, Puffer 256 / 5,33 ms, 48 kHz, 20 s) gegen den letzten Kontrolllauf (`docs/messungen/leistung/ausbau-kontrolle-klein-256.json`) verglichen.

Messdaten: [`docs/messungen/leistung/osy106-kontrolle-klein-256.json`](messungen/leistung/osy106-kontrolle-klein-256.json)

| Kennzahl | Vorher (`ausbau-kontrolle-klein-256.json`) | Nachher (`osy106-kontrolle-klein-256.json`) |
| --- | ---: | ---: |
| Aussetzer (`xruns`) | 0 | **0** |
| Blöcke > 100 % | 0 | **0** |
| Verpasste Plugin-Blöcke | 0 | **0** |
| Auslastung Mittel | 51,4 % | **31,4 %** |
| Auslastung Spitze | 70,1 % (3,74 ms) | **55,0 % (2,93 ms)** |
| Takt max / spät | 0,06 ms / 0 | **0,06 ms / 0** |
| Große Seitenfehler (Audio-Threads) | 0 | **0** |
| Leistungsprofil | gehalten | **gehalten** |
| Spuren / eigene Geräte-Instanzen | 6 / 2 | **7 / 9** |

**Ergebnis:** 0 Aussetzer, 0 verpasste Plugin-Blöcke, Spitze 55,0 % (deutlich unter den 70,1 % des Vorlaufs).

- `feat/osy-106-kleine-geraete` wurde lokal im Haupt-Checkout `/home/stevenh/projects/daw` per Merge-Commit **`83b4c22d`** nach `main` zusammengeführt (nicht gepusht).
- `feat/osy-118-bedienung` wurde auf `83b4c22d` vorgespult und trägt darauf die Bedienänderungen OSY-118 bis OSY-123 sowie die README-Aktualisierung.

---

## 2. Startbefehl und Prüfliste für Steven

### Starten

Direkt aus diesem Worktree (nach dem Release-Bau):

```sh
./target/release/osynth --demo     # Demo „Nachtfahrt“ (ohne Ton)
./target/release/osynth            # letzte Sitzung oder neues Projekt
```

Alternativ über das gebaute Arch-Paket (Pfad siehe Übergabe-Block am Ende):

```sh
sudo pacman -U target/paket/osynth-*.pkg.tar.zst
```

> **Gehörschutz:** Kopfhörer-Modus (−12 dB) und Ausgangsschutz (+18 dBFS) sind aktiv; beim ersten Abspielen trotzdem leise beginnen.

### Prüfliste (OSY-118 bis OSY-123)

- [ ] **OSY-118 (Eigene Geräte im Geräte-Bereich):**
  - [ ] Ein eigenes Gerät (z. B. Kanal-EQ, Kompressor, Limiter, Clipper, Überdreht) über Mixer, Inspektor oder Plugins-Leiste einfügen → **Geräte-Reiter kommt nach vorn**, Gerät ist im Blick und direkt bedienbar, **kein schwebendes Fenster** öffnet sich.
  - [ ] Bei Kanal-EQ, Kompressor, Limiter, Multiband und OSYNTH Sampler öffnet der **Popout-Knopf** rechts im Gerätekopf das ausführliche Fenster.
  - [ ] Kanal-Werkzeug, Clipper, Transient-Shaper und Überdreht sind vollständig im Geräte-Bereich bedienbar (ohne überflüssigen Popout-Knopf).
  - [ ] Fremde CLAP-/VST3-Plugins verhalten sich beim Einfügen unverändert.
- [ ] **OSY-119 (Inspektor wie in Logic):**
  - [ ] Ganz links neben der Symbolleiste steht fest der Inspektor mit zwei Kanalzügen: links gewählte Spur, rechts deren Ziel (Bus, Summen-Stapel oder Master).
  - [ ] Klick auf einen **Send** im linken Kanalzug zeigt rechts den Return-Bus (samt „Send: …“-Zurück-Abzeichen im Inspektor-Kopf).
  - [ ] Öffnen von *Samples*, *Plugins*, *Steps* oder *Drummer* schiebt die Leiste **rechts neben den Inspektor**.
  - [ ] Ein Plugin aus *Plugins* direkt in einen Insert des Inspektors ziehen; Klick auf einen leeren Insert öffnet die durchsuchbare Plugin-Liste direkt am Platz.
  - [ ] **`B`** (sowie der Inspektor-Knopf unten in der Symbolleiste) blendet den Inspektor ein und aus; `I` bleibt Mithören.
- [ ] **OSY-120 (Inserts überall – Mixer, Inspektor, Geräte-Bereich):**
  - [ ] **`Alt+Klick`** entfernt das Plugin; **`Strg+Z`** holt es samt aktuellem Zustand zurück.
  - [ ] **`Strg+Klick`** schaltet das Plugin aus (Umgehen) und wieder an.
  - [ ] **Rechtsklick → „Ersetzen …“** öffnet die durchsuchbare Plugin-Liste am Platz und tauscht das Plugin an derselben Position aus (mit Undo).
  - [ ] **`Alt+Ziehen`** über die Ziehschwelle (4 pt) kopiert weiterhin statt zu entfernen.
- [ ] **OSY-121 (Kürzel):**
  - [ ] **`E`** öffnet bei gewähltem MIDI-Clip die Pianoroll, bei gewähltem Audioclip den Audio-Editor (wechselt bei neuem Clip direkt auf ihn; nochmal `E` auf demselben Clip schließt).
  - [ ] **`D`** öffnet und schließt den Geräte-Reiter.
  - [ ] **`P`** funktioniert weiter wie bisher.
- [ ] **OSY-122 (Mehrfachauswahl-Loop):**
  - [ ] Mehrere Clips markieren (Audio und/oder MIDI) und **`L`**, Rechtsklick **„Loop“** oder im Inspektor **„Loop“** betätigen → alle markierten Clips werden gemeinsam geloopt / entloopt.
  - [ ] Bei mehreren markierten Clips den **Loop-Griff** (oben rechts am Clip) an einem Clip ziehen → alle markierten Clips verlängern ihren Loop synchron (ein Undo nimmt alle zusammen zurück).
- [ ] **OSY-123 (Transponieren per Pfeiltasten):**
  - [ ] Gewählte Clips im Arrangement: **`Strg+↑/↓`** verschiebt um ±1 Oktave, **`Umschalt+↑/↓`** um ±1 Halbton (MIDI-Noten wandern, Audioclips ändern ihre Tonhöhe in Halbtönen).
  - [ ] Gewählte Noten in der Pianoroll: **`Strg+↑/↓`** = ±1 Oktave, **`Umschalt+↑/↓`** = ±1 Halbton (einfache `↑/↓` bleiben ±1 Halbton).
  - [ ] `Strg+↑/↓/←/→` zoomt nicht mehr; gezoomt wird über `Strg+Rad`, `Strg+Alt+Rad` und `Z`.

---

## 3. Umsetzung im Überblick mit Bildern

### OSY-118: Alle neun eigenen Geräte direkt im Geräte-Bereich

Beim Einfügen eines eigenen Geräts (über Mixer, Inspektor, Geräte-Kette, EQ-Feld, Plugins-Leiste oder Sampler-Menü) schaltet OSYNTH automatisch auf den Reiter **Geräte**, scrollt das neue Gerät in den sichtbaren Bereich und öffnet kein schwebendes Fenster mehr.

- **Mit Popout-Knopf für das ausführliche Fenster:** Kanal-EQ, Kompressor, Limiter, Multiband-Dynamik, OSYNTH Sampler.
- **Vollständig inline (ohne Popout):** Kanal-Werkzeug, Clipper, Transient-Shaper, Überdreht.

#### 1. Kanal-EQ (inline mit interaktiver Kurve, Band-Steuerzeile + Popout)
![Kanal-EQ im Geräte-Bereich](bilder/osy-118-bedienung/geraet-kanal-eq.png)

#### 2. Kompressor (inline mit Schaltung, GR-Meter, 6 Hauptreglern, Schaltern + Popout)
![Kompressor im Geräte-Bereich](bilder/osy-118-bedienung/geraet-kompressor.png)

#### 3. Kanal-Werkzeug (vollständig inline, ohne Popout)
![Kanal-Werkzeug im Geräte-Bereich](bilder/osy-118-bedienung/geraet-werkzeug.png)

#### 4. Limiter (inline mit Echtzeit-Verlauf, Verstärkung/Deckel, Stil/Überabtastung/TP/1:1 + Popout)
![Limiter im Geräte-Bereich](bilder/osy-118-bedienung/geraet-limiter.png)

#### 5. Multiband-Dynamik (inline mit Modus, + Band, Lookahead, Bandanzeige, Bandreglern + Popout)
![Multiband-Dynamik im Geräte-Bereich](bilder/osy-118-bedienung/geraet-multiband.png)

#### 6. OSYNTH Sampler (inline mit Modus-Umschalter, Sample-Laden, interaktiver Wellenform + Markern, Tonhöhe/Filter/Resonanz/Pegel/ADSR + Popout)
![OSYNTH Sampler im Geräte-Bereich](bilder/osy-118-bedienung/geraet-sampler.png)

#### 7. Clipper (vollständig inline, ohne Popout)
![Clipper im Geräte-Bereich](bilder/osy-118-bedienung/geraet-clipper.png)

#### 8. Transient-Shaper (vollständig inline, ohne Popout)
![Transient-Shaper im Geräte-Bereich](bilder/osy-118-bedienung/geraet-transient.png)

#### 9. Überdreht (vollständig inline, ohne Popout)
![Überdreht im Geräte-Bereich](bilder/osy-118-bedienung/geraet-aufab.png)

---

### OSY-119: Fester Inspektor links wie in Logic

- **Position & Aufteilung:** Der Inspektor (`204 pt` breit) sitzt fest links neben der 60-pt-Symbolleiste und zeigt zwei vollständige Kanalzüge nebeneinander (links gewählte Spur/Bus/Kit-Zeile, rechts deren Ausgangsziel – Summen-Stapel, Bus oder Master). Darüber erscheint bei ausgewählten Clips ein klappbarer Clip-/Region-Abschnitt (Stumm, Loop, Transponieren).
- **Seitenleiste rechts daneben:** *Samples*, *Plugins*, *Steps* und *Drummer* öffnen sich rechts neben dem Inspektor; Plugins lassen sich direkt aus *Plugins* auf Inspektor-Inserts ziehen.
- **Send-Klick & leeres Insert-Menü:** Klick auf einen Send im linken Kanalzug zeigt rechts den Return-Bus samt „Send: …“-Knopf zum Zurückkehren; Klick auf einen leeren Insert öffnet die durchsuchbare Plugin-Liste direkt am Platz.
- **Freie Taste:** **`B`** blendet den Inspektor ein und aus (zusätzlich zum Knopf „Inspektor“ ganz unten in der Symbolleiste). `I` bleibt unverändert Mithören.

#### Inspektor links (Bass + Music Bus) mit geöffneter Plugins-Leiste rechts daneben
![Inspektor mit Plugins-Leiste rechts daneben](bilder/osy-118-bedienung/inspektor-leiste.png)

#### Klick auf Send „Hall“ (rechts Hall Return) und durchsuchbares Plugin-Menü am leeren Insert
![Inspektor mit Send-Bus rechts und durchsuchbarem Insert-Menü](bilder/osy-118-bedienung/inspektor-send-menue.png)

---

### OSY-120: Einheitliche Insert-Bedienung in Mixer, Inspektor und Geräte-Bereich

- **`Alt+Klick`** (unterhalb der Ziehschwelle `ZIEH_SCHWELLE = 4 pt`): entfernt das Gerät. Bei laufenden fremden Plugins holt OSYNTH zuvor asynchron den aktuellen Plugin-Zustand (`Befehl::PluginZustaendeHolen`) und schreibt ihn in den vorherigen Undo-Stand, sodass `Strg+Z` das Plugin samt Zustand wiederherstellt.
- **`Strg+Klick`**: schaltet das Gerät aus (Umgehen) und wieder an.
- **Rechtsklick → „Ersetzen …“**: öffnet die durchsuchbare Plugin-Liste am Platz und ersetzt das Gerät an derselben Kettenposition (mit Undo samt Zustand).
- **`Alt+Ziehen`** (ab 4 pt Zugweg): kopiert weiterhin ohne zu entfernen – auch zwischen Inspektor und Mixer über einen gemeinsamen Zug-Sammler.

#### Insert-Kontextmenü mit „Ersetzen …“
![Insert-Kontextmenü mit Ersetzen](bilder/osy-118-bedienung/insert-kontextmenue.png)

---

### OSY-121, OSY-122 und OSY-123

- **OSY-121 (`E`, `D`, `P`):** Neue Tasten `Taste::Editor` (`E`) und `Taste::Geraete` (`D`) in `tasten.rs` / `kuerzel.rs` (frei anpassbar in den Einstellungen und in der `F1`-Übersicht sichtbar). `P` bleibt erhalten.
- **OSY-122 (Mehrfachauswahl-Loop):** `clipgriffe.rs` speichert beim Start eines Loop-Zugs alle markierten Clips (`schleifen: Vec<Clip>`) und zieht sie gemeinsam um denselben Zuwachs auf. `bearbeiten::schleife_umschalten` schaltet Loop für alle markierten Clips gemeinsam – erreichbar über **`L`**, Clip-Kontextmenü „Loop“ und den Inspektor-Knopf „Loop“.
- **OSY-123 (Transponieren per Pfeiltasten):** `bearbeiten::clips_transponieren` verschiebt markierte MIDI-Clips (Noten 0…127) und Audioclips (`halbtoene` −24…+24) per **`Strg+↑/↓`** (±12) und **`Umschalt+↑/↓`** (±1). In der Pianoroll gelten für markierte Noten dieselben Kürzel (`↑/↓` ohne Umschalttaste bleiben ±1). Der alte Pfeiltasten-Zoom (`Strg+↑/↓/←/→`) wurde vollständig entfernt; Zoom läuft über `Strg+Rad`, `Strg+Alt+Rad` und `Z`.

---

## 4. README-Aktualisierung (Schritt 3)

- `docs/bilder/readme/kanal-eq.webp` und `docs/bilder/readme/limiter.webp` wurden über `ansicht` (ohne Fenster, im Release-Modus, 3840×2161) neu erzeugt und zeigen die aktuelle Oberfläche.
- `README.md` wurde auf den aktuellen Stand gebracht: Phasenmodi/Charakter/Spektral-EQ/EQ-Angleich beim Kanal-EQ (veralteter „noch nicht enthalten“-Hinweis entfernt), **Multiband-Dynamik**, **8-Stil-Limiter bis 32×**, **Clipper**, **Transient-Shaper**, **Überdreht**, **Projektzeit**, **Inspektor (`B`)** sowie die neuen Bedienfunktionen OSY-118 bis OSY-123.

---

## 5. Prüfungen

- **Vollständige Offline-Testsuite `osynth`:** 73/73 Offline-Testziele grün (300 Unit-Tests + sämtliche Integrationstests inkl. `designsystem` 3/3 und der neuen End-to-End-Suite `crates/osynth/tests/osy118_bedienung.rs` 6/6; reine Fremdplugin-Tests mit Serum/Dragonfly wurden nach Schritt 1 bewusst ausgelassen).
- **Wayland-only-Prüfung:** `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` ist leer.
- **Sichtprüfung:** Alle 12 Berichtsbilder und beide README-WebP-Bilder wurden visuell geprüft (daraufhin wurden die Inline-Layouts von Kompressor und OSYNTH Sampler sowie die Rundungsdrift-Freiheit in `eigen/bedien.rs` nachgeschärft und erneut geprüft).

---

## 6. Offene Fragen / Entscheidungen für Steven

1. **Inspektor-Taste `B` (OSY-119):** Da `I` schon Mithören ist, liegt der Inspektor auf **`B`** (in den Einstellungen jederzeit änderbar). Passt `B` für dich, oder bevorzugst du eine andere freie Taste?
2. **Loop-Umschalt-Taste `L` (OSY-122):** `L` schaltet Loop für alle markierten Clips um (beim Einschalten wird auf 2 Durchgänge geloopt, beim Ausschalten wieder auf einen Durchgang gekürzt). Passt dieses Verhalten?
3. **Aufteilung Popout vs. Voll-Inline (OSY-118):**
   - *Mit Popout-Fenster:* Kanal-EQ, Kompressor, Limiter, Multiband-Dynamik, OSYNTH Sampler.
   - *Vollständig inline (ohne Popout):* Kanal-Werkzeug, Clipper, Transient-Shaper, Überdreht.
   Passt diese Grenze, oder soll z. B. auch Clipper/Überdreht zusätzlich ein Popout-Fenster behalten?
4. **Einfacher Klick auf einen belegten Insert im Mixer/Inspektor:** Bei Geräten mit Detailfenster (EQ, Kompressor, Limiter, Multiband, Sampler) öffnet ein Klick auf den belegten Insert weiterhin das Fenster (wie bisher nach `ge-06`); bei den vier Voll-Inline-Geräten holt er den Geräte-Reiter nach vorn. Soll das so bleiben, oder soll ein Klick auf *jedes* eigene Gerät zuerst den Geräte-Reiter zeigen (und erst Doppelklick / Popout das Fenster öffnen)?
5. **Clip-/Region-Abschnitt oben im Inspektor:** Bei ausgewählten Clips zeigt der Inspektor oben einen klappbaren Abschnitt (*Stumm*, *Loop*, *Transp. −12/−1/+1/+12*) über den beiden Kanalzügen. Soll er bleiben oder möchtest du den Inspektor rein auf die zwei Kanalzüge beschränkt?
