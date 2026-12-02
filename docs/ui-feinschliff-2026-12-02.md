# OSYNTH UI-Feinschliff (Auftrag 0287, OSY-94)

Stand: 2.12.2026 · Branch `feat/ui-feinschliff-2026-12-02` · Grundlage `main` (`692c3d0`, Paket „Ausbau“).  
**Nichts davon ist auf `main`, nichts wurde gepusht, kein Systempaket installiert und `/usr/bin/osynth` bleibt unberührt.** Steven sieht sich den Branch an und entscheidet.

## Kurzfassung

Die gesamte Oberfläche von OSYNTH (mit bewusster Ausnahme des Kompressors im Rack-Stil) wurde auf beiden Zielmonitoren — **DP-2** (`2259 × 1271` Punkte bei Skalierung `1,7`) und **HDMI-A-1** (`1920 × 1080` bei `1,0`) — systematisch durchgesehen und auf ein durchgängiges Designsystem (`crates/osynth/src/theme.rs`, `malen.rs`, `widgets.rs`) umgestellt:

- **Designsystem verbindlich für 100 % der Oberfläche:** Alle 31 UI-Dateien aus den Paketen K1, K2, A, E, M und G sind umgestellt. `crates/osynth/tests/designsystem_offen.txt` ist **leer**; der Quelltext-Wächter (`cargo test -p osynth --test designsystem`) meldet **0 Verstöße**.
- **Sichtbare Fehler und Unruhe beseitigt:** u. a. überlappendes Ausgangsschutz-Banner in der Kopfzeile, Kopfzeilen-Kollision auf HDMI-A-1, wackelnde LCD-/Audio-Editor-/Mixer-Pan-Werte, Text-Kollision im Gerätekopf (`Kanal-We… OSYNTH0,1 %`), Text-Überlappung im Limiter bei 620 px (`KlaTranspareDruckvolLautSanft`), Moiré-Streifen und unlesbare Skala im Limiter, abweichende Vollgelb-Pegel in Limiter und Kanal-Werkzeug, angeschnittene dB-Achse im Kanal-EQ, Fader-Kappen-Überlauf im Mixer und uneinheitliche Menüs/Hover-Zustände.
- **Bedienung unverändert im Standard:** Alles, was Funktionen verschiebt, strafft oder anders darstellt, liegt **ausgeschaltet** hinter `OSYNTH_VORSCHLAG=…` (vier konkrete Vorschläge im eigenen Abschnitt unten).

---

## So probierst du den Branch aus

Die installierte Fassung (`/usr/bin/osynth`) bleibt unberührt. Der Branch liegt im eigenen Worktree:

```bash
cd /home/stevenh/.t3/worktrees/daw/feat-ui-feinschliff-202-5c912e92c890f2ee
OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party \
  cargo build --release -p osynth -p osynth-plugin-worker
target/release/osynth            # oder: target/release/osynth --demo   (Demo „Nachtfahrt“)
```

Das Programm aus dem Worktree nutzt dieselben Einstellungen und Projekte wie das installierte; nicht beide gleichzeitig auf demselben Projekt öffnen (die Sitzungssperre verhindert es).

Optionale Bedienvorschläge lassen sich einzeln oder kombiniert (mit Komma) zuschalten:

```bash
OSYNTH_VORSCHLAG=kopf-kompakt,spurkopf-kompakt,mixer-sends-balken,eq-band-leiste \
  target/release/osynth --demo
```

> **Ohren schützen:** Ausgangsschutz (Standard `+18 dBFS`, einstellbar) und Kopfhörer-Deckel (`−12 dB`) laufen unverändert als letzte Stufe. Die einzige Änderung am Audio-Pfad betrifft das knackfreie Überblenden beim Umsortieren/Verschieben von Inserts (OSY-96, mit `assert_no_alloc` und PDC-Tests belegt).

---

## Das Designsystem in Kürze

Vor dem Feinschliff standen Maße, Radien, Schriftgrößen und Farben als lose Zahlen über die Dateien verteilt (Stand `692c3d0` in `crates/osynth/src`, ohne Kompressor):

| Was | Vorher (`692c3d0`) | Jetzt (`feat/ui-feinschliff-2026-12-02`) |
|---|---|---|
| Schriftgrößen | 19 verschiedene (`7,5` bis `30`, davon 8 halbe wie `9,5 · 10,5 · 11,5 · 12,5`) | 9 feste Stufen (`FS_MIKRO` 9 bis `FS_LOGO` 30), keine halben |
| Eckenradien | 12 verschiedene (`0 · 1 · 1,5 · 2 · 2,5 · 3 · 4 · 5 · 6 · 7 · 8 · 9`) | 4 Stufen: `0`, `RADIUS_S` (2), `RADIUS_M` (4), `RADIUS_L` (6) |
| Lose Farben außerhalb von `theme.rs` | 123 Stellen in 31 Dateien | **0** (alle als benannte Rollen in `theme.rs`) |
| Linienstärke auf DP-2 (`1,7`) | 3 verschiedene (1 px, 2 px und unscharfe 1,7 px) | 1 Gerätepixel (`theme::linie`), betont 2 (`theme::linie_stark`) |
| „Maus darüber“ vs. „an“ | sahen an Gruppen, Schaltern und Menüs gleich aus (`CTL_HI`) | klar getrennte Stufen (`CTL_HOVER` vs. `CTL_HI` / `CTL_HI_HOVER`) |
| „gedrückt“ | an 12 von ~130 Stellen mit Mausreaktion | durchgängig über `theme::knopf_farben` (`CTL_DRUCK`) |
| Menüs & Eingabefelder | gemischte egui-Standard-Popups und Eigenbauten | einheitlich (`malen::menue_*`, `malen::eingabefeld`, `widgets::kippschalter`) |
| Offene Dateien im Wächter (`designsystem_offen.txt`) | 31 | **0 (leer)** |

![Musterblatt DP-2](bilder/ui-feinschliff/musterblatt@1.7.png)

Musterblatt auf HDMI-A-1: [musterblatt@1.png](bilder/ui-feinschliff/musterblatt@1.png).  
Erzeugbar mit `cargo run --release -p osynth --example musterblatt -- <ordner>`.

Die Stufen in `crates/osynth/src/theme.rs`:

- **Abstände (`theme::abstand`):** `2 · 4 · 6 · 8 · 12 · 16 · 24 · 32` (`XXS` … `XXXL`).
- **Höhen:** `H_XS` (18: M/S/R/I, Slots, Marken) · `H_S` (22: Felder, Listen, Menütitel) · `H_M` (26: Werkzeugleisten, Dialoge, Menüzeilen) · `H_L` (32: Kopfzeile, Arrangement-Leiste).
- **Schrift:** Inter mit gleich breiten Ziffern, echtem Minus (`−`) und deutschem Komma; 9 ganze Punktgrößen (`9 · 10 · 11 · 12 · 13 · 15 · 18 · 23 · 30`), keine halben Größen mehr (damit auf HDMI-A-1 bei Skalierung `1,0` nichts verwaschen oder unterschiedlich hoch aufs Pixelraster fällt).
- **Gemeinsame Bausteine:** `malen::eingabefeld` (WELL + Fokusrahmen in Bernstein + Löschen-Kreuz), `malen::abzeichen`, `malen::taste_chip`, `malen::dialog_kopf_mit_platz`, `malen::dialog_fuss`, `malen::kreuz_knopf`, `widgets::kippschalter` / `widgets::kippschalter_zeichnen`.
- **Wächter:** `crates/osynth/tests/designsystem.rs` prüft den gesamten UI-Quelltext (ohne `eigen/kompressor.rs` und `eigen/rack.rs`) automatisch in `cargo test`.

---

## Befunde und Verbesserungen nach Bereich

Alle Vergleiche sind 1:1 in Gerätepixeln ohne Nachskalierung geschnitten — links **vorher** (`692c3d0`), rechts **nachher**. Zu jedem Vergleich liegt die DP-2-Ansicht (`1,7`) direkt eingebettet und die HDMI-A-1-Ansicht (`1,0`) als Link daneben.

### 1. Kopfzeile, Projekt-/Versionsmenü & linke Leiste (Paket K1)

- **Ausgangsschutz-Banner ohne Überlappung (`kopf.rs`):** Bei ausgelöstem Ausgangsschutz schob sich das rote Banner zuvor über die Cycle- und Metronom-Knöpfe. Jetzt schrumpft der Master-Pegel rechtzeitig auf die schmale Stufe, das Banner kürzt den Grund sauber und hält auf beiden Monitoren Abstand.
- **Kopfzeile auf HDMI-A-1 (`1920 px`):** Schild, Pegel, CPU-Anzeige und Versionsknopf überlappen sich nicht mehr.
- **Kein Wackeln im LCD:** `Tempo`, `Taktart`, `Tonart` und `Varispeed` (Aus ↔ Prozent) haben feste Mindestbreiten — weder beim Abspielen noch beim Umschalten springt die Mitte der Kopfzeile.
- **Linke Leiste & Bibliothek (`leiste.rs`):** Aktives Leisten-Label mit sauberem Kontrast; Seitenleiste mit einheitlichem `HEAD`-Kopfbalken, `malen::eingabefeld` für die Suche und einheitlicher Fußzeile.

![Kopfzeile Ausgangsschutz DP-2](bilder/ui-feinschliff/k1/schutz-banner@1.7.png)  
HDMI-A-1 (`1,0`): [schutz-banner@1.png](bilder/ui-feinschliff/k1/schutz-banner@1.png)

![Kopfzeile rechts HDMI-A-1](bilder/ui-feinschliff/k1/kopf-rechts@1.png)  
DP-2 (`1,7`): [kopf-rechts@1.7.png](bilder/ui-feinschliff/k1/kopf-rechts@1.7.png)

![Linke Leiste und Bibliothek DP-2](bilder/ui-feinschliff/k1/bibliothek-leiste@1.7.png)  
HDMI-A-1 (`1,0`): [bibliothek-leiste@1.png](bilder/ui-feinschliff/k1/bibliothek-leiste@1.png)

### 2. Dialoge, Kürzel-Übersicht & Meldungen (Paket K2)

- **Einheitlicher Dialograhmen:** Einstellungen, Export, Kürzel-Übersicht, Bus-Lösch-Rückfrage und Startmeldungen teilen sich `FENSTER_RAND`, `RADIUS_L`, `dialog_kopf` / `dialog_kopf_mit_platz` (mit `kreuz_knopf`), `dialog_fuss` und `theme::SCHLEIER`.
- **Einstellungen (`einstellungen_dialog.rs`):** Einheitliche Kippschalter (`widgets::kippschalter`), saubere Spaltenausrichtung, kein `CTL_HI`-Hover-Konflikt.
- **Export-Dialog (`export.rs`):** Stems-Chip-Raster mit einheitlichen Höhen, Eckenradien (`RADIUS_M`) und gedrückt/aktiv-Zuständen; einheitliche Fußzeile.
- **Kürzel-Übersicht (`kuerzel_overlay.rs`):** Suchfeld direkt im `HEAD`-Titelbalken (`malen::eingabefeld`), einheitliche Tastenkappen (`malen::taste_chip`) mit Bernstein-Rahmen für eigene Belegungen.

![Einstellungen DP-2](bilder/ui-feinschliff/k2/einstellungen@1.7.png)  
HDMI-A-1 (`1,0`): [einstellungen@1.png](bilder/ui-feinschliff/k2/einstellungen@1.png)

![Export Stems DP-2](bilder/ui-feinschliff/k2/export-stems@1.7.png)  
HDMI-A-1 (`1,0`): [export-stems@1.png](bilder/ui-feinschliff/k2/export-stems@1.png)

![Kürzel-Overlay DP-2](bilder/ui-feinschliff/k2/kuerzel-overlay@1.7.png)  
HDMI-A-1 (`1,0`): [kuerzel-overlay@1.png](bilder/ui-feinschliff/k2/kuerzel-overlay@1.png)

### 3. Arrangement, Spurköpfe, Ordner, Automation & Tempo (Paket A)

- **Invertierter Hover/Aktiv-Zustand behoben (`arrangement/werkzeuge.rs`):** Im Werkzeugmenü sahen Hover und aktives Werkzeug zuvor widersprüchlich aus; jetzt nutzt die Liste `theme::knopf_farben` und `malen::menue_rahmen`.
- **Spurköpfe & Stapel (`spurkopf.rs`):** Marken (`Summen · N`, `Ordner · N`, `Eingefroren`) einheitlich über `malen::abzeichen`, `H_XS` für M/S/R/I, Klappdreieck mit Hover/Druck, Farb-Kontextmenü über `malen::menue_*`, Spurfarbe/Routing-Link mit Hover-Rückmeldung.
- **Automation & Tempospur (`automation/`, `tempospur.rs`):** Parametersuche auf `malen::eingabefeld`, Auswahlfelder auf `H_S` + `knopf_farben`, alle Farben (Read, Schreibmodi, Tempo-Kurve, Ordner-Flächen, Frost-Schleier) als feste Rollen in `theme.rs`.

![Ordner und Spurköpfe DP-2](bilder/ui-feinschliff/a/ordner-spurkopf@1.7.png)  
HDMI-A-1 (`1,0`): [ordner-spurkopf@1.png](bilder/ui-feinschliff/a/ordner-spurkopf@1.png)

![Werkzeugmenü DP-2](bilder/ui-feinschliff/a/werkzeugmenue@1.7.png)  
HDMI-A-1 (`1,0`): [werkzeugmenue@1.png](bilder/ui-feinschliff/a/werkzeugmenue@1.png)

### 4. Editoren: Pianoroll, Reglerspuren, Steps, Drummer & Audio-Editor (Paket E)

- **Seitenleisten angeglichen (`steps_leiste.rs`, `drummer_leiste.rs`):** Beide Seitenleisten hatten bisher keinen `HEAD`-Kopfbalken, andere Schriftgrößen (`12,5`/`10,5`) und eckige Auswahlbalken. Jetzt passen sie 1:1 zur Bibliothek und zum Arrangement-Kopf (`HEAD` + `LINE`, `abschnittstitel`, gerundete Zeilen mit `knopf_farben`).
- **Drummer (`drummer.rs`):** Instrumenten-Schalter auf denselben `30 × 16`-Kippschalter (`widgets::kippschalter_zeichnen`) umgestellt wie in Einstellungen, Bibliothek und Ausgangsschutz; XY-Feld mit `RADIUS_L` und `malen::rahmen`.
- **Pianoroll & Reglerspuren (`pianoroll.rs`, `reglerspur.rs`):** Quantisieren- und Skala-Popups auf `abschnittstitel`, `H_M`/`ecke_m()` und `knopf_farben` gebracht; Titel links in der Leiste sauber gekürzt, damit er bei langen Namen nie gegen die rechten Bedienelemente stößt.
- **Audio-Editor (`audioeditor.rs`, `flex.rs`):** Kein Wackeln mehr beim Ziehen von `Originaltempo` und `Halbtöne` (feste Mindestbreite aus Maximalwerten `"120,00"` / `"−24"`); langer Clip-/Dateiname links sauber gekürzt, damit er auf HDMI-A-1 nie mit `Flex` kollidiert.

![Drummer-Seitenleiste DP-2](bilder/ui-feinschliff/e/drummer-leiste@1.7.png)  
HDMI-A-1 (`1,0`): [drummer-leiste@1.png](bilder/ui-feinschliff/e/drummer-leiste@1.png)

![Drummer-Bedienfeld DP-2](bilder/ui-feinschliff/e/drummer-panel@1.7.png)  
HDMI-A-1 (`1,0`): [drummer-panel@1.png](bilder/ui-feinschliff/e/drummer-panel@1.png)

![Steps-Seitenleiste DP-2](bilder/ui-feinschliff/e/steps-leiste@1.7.png)  
HDMI-A-1 (`1,0`): [steps-leiste@1.png](bilder/ui-feinschliff/e/steps-leiste@1.png)

![Pianoroll Quantisieren DP-2](bilder/ui-feinschliff/e/pianoroll-quant@1.7.png)  
HDMI-A-1 (`1,0`): [pianoroll-quant@1.png](bilder/ui-feinschliff/e/pianoroll-quant@1.png)

### 5. Mixer, Geräte-Kette, Presets, Lautheit & Eingangswahl (Paket M)

- **Gerätekopf-Kollision behoben (`geraete.rs`):** Auf schmalen Karten (`Kanal-Werkzeug`) kollidierte zuvor das Format-Tag mit der CPU-Anzeige (`Kanal-We… OSYNTH0,1 %`). Jetzt wird die echte Breite des Format-Textes gemessen und das Tag nur bei ausreichend Platz eingeblendet — der Name bleibt voll lesbar und prallt nie gegen die CPU-Zahl.
- **Plugin-Suchmenü, Sidechain-, Preset- & Kettenmenüs (`geraete.rs`, `presets.rs`, `eingangswahl.rs`):** Einheitlich auf `malen::menue_rahmen`, `malen::eingabefeld`, `malen::menue_titel`, `malen::menue_eintrag` und `malen::knopf_art` umgestellt; eigene Geräte (`eigen::menue_zeile`) und fremde Plugins teilen jetzt exakt dieselbe Zeilenhöhe, Schrift und Hover-/Druck-Zustände.
- **Mixer-Fader, Pan & Kontextmenüs (`mixer.rs`, `widgets.rs`):**
  - Fader-Kappe im Mixer überlappt bei `+6 dB` nicht mehr die obere dB-Box (Hub sauber um halbe Kappenhöhe eingegrenzt).
  - **Pan-Regler wackelt nicht mehr beim Ziehen:** Feste Textbreite (`"L100"`) verhindert, dass der Drehknopf beim Übergang `C` → `L100` seitlich springt.
  - Alle Kontextmenüs (Ausgang, `+ Bus`, Inserts, Sends, Kanalname) auf `malen::menue_*` umgestellt; Ordner-Stapel sauber mit Trennlinie gegliedert.
- **Lautheit & Ausgangsschutz (`lautheit.rs`):** Karten auf `RADIUS_L`, `−∞` in `FS_ZAHL` statt überdimensioniertem `FS_LOGO` bei fester Zeilenhöhe (kein Springen beim Start der Wiedergabe), klickbare Rücksetzung mit Hover-Fläche, `Kopfhörer-Modus` auf einheitlichen `widgets::kippschalter_zeichnen` umgestellt und veralteten Tooltip (`+6 dBFS` → aktuelle Schutzgrenze) korrigiert; `Lautstärkedeckel` mit fester Breite gegen horizontales Wackeln.

![Gerätekopf ohne Kollision DP-2](bilder/ui-feinschliff/m/geraete-kopf@1.7.png)  
HDMI-A-1 (`1,0`): [geraete-kopf@1.png](bilder/ui-feinschliff/m/geraete-kopf@1.png)

![Plugin-Suchmenü DP-2](bilder/ui-feinschliff/m/plugin-menue@1.7.png)  
HDMI-A-1 (`1,0`): [plugin-menue@1.png](bilder/ui-feinschliff/m/plugin-menue@1.png)

![Mixer, Lautheit und Ausgangsschutz DP-2](bilder/ui-feinschliff/m/mixer-lautheit@1.7.png)  
HDMI-A-1 (`1,0`): [mixer-lautheit@1.png](bilder/ui-feinschliff/m/mixer-lautheit@1.png)

### 6. Fenster der eigenen Geräte (Paket G – Kompressor bewusst im Rack-Stil)

- **Limiter (`eigen/limiter.rs`):**
  - **Überlappung in Mindestgröße (`620 px`) behoben:** `Klar | Transparent | Druckvoll | Laut | Sanft` schob sich zuvor zu `KlaTranspareDruckvolLautSanft` zusammen. Mit gestrafften Nachbarelementen und sauberem Clipping in `bedien::umschalter` bleiben alle 5 Stile auch bei `620 px` klar lesbar.
  - **Wellenform ohne Streifen & lesbare Skala:** Eingang, Ausgang und GR-Füllung werden jetzt als durchgängige Polygonflächen (`kurve::flaeche`) statt einzelner vertikaler Linien gezeichnet (beseitigt die dunklen Moiré-Streifen). Die dB-Marken (`−6 dB` … `−30 dB`) und der Live-GR-Wert sitzen über der Wellenform auf dezent hinterlegten Pillen.
  - **Pegelanzeigen angeglichen:** Ausgang L/R nutzt jetzt wie Mixer, Kette und EQ die harten grün/gelb/rot-Stufen (`widgets::pegel_senkrecht`) auf derselben dB-Skala mit Deckel-Marke und `L`/`R`/`GR`-Köpfen; GR bleibt Bernstein von oben nach unten.
  - **Ausrichtung:** `Dithering` und `Überabtastung` starten auf derselben vertikalen Achse (`+92 px`); Regler, Stil-Umschalter, `1:1` und `Erweitert` stehen auf einer gemeinsamen unteren Grundlinie.
- **Kanal-EQ (`eigen/eq.rs`):** Schwebende Bandkarte lässt rechts `32 px` für die dB-Achse (`−9` wird nicht mehr abgeschnitten) und unten die Frequenzachse (`20` … `20k`) frei; klarer `FENSTER_RAND`-Rahmen hebt die Karte vom Display ab; Kontextmenü über `malen::menue_*`; Ausgangs-Spitzenwert mit Hover-Rückmeldung.
- **Kanal-Werkzeug (`eigen/werkzeug.rs`):** Ausgangspegel L/R ebenfalls auf einheitliche grün/gelb/rot-Stufen (`widgets::pegel_senkrecht`) umgestellt; vertikaler Leerraum über der Korrelations-Trennlinie gestrafft (`GRUNDGROESSE` `456 × 214`); alle Schalter auf `H_M` + `knopf_farben`.
- **Gemeinsame Geräte-Bausteine (`eigen/mod.rs`, `eigen/bedien.rs`, `eigen/kurve.rs`):** Eingebettete Fenster mit `FENSTER_RAND` und `RADIUS_L`, Fensterkopf mit `FS_TITEL` und `malen::kreuz_knopf`, Zahlenfeld-Eingabe mit Bernstein-Fokusrahmen, alle Farben in `theme.rs`. Der **Kompressor** (`eigen/kompressor.rs`, `eigen/rack.rs`) blieb absichtlich unverändert im Rack-Stil.

![Limiter erweitert DP-2](bilder/ui-feinschliff/g/limiter-erweitert@1.7.png)  
HDMI-A-1 (`1,0`): [limiter-erweitert@1.png](bilder/ui-feinschliff/g/limiter-erweitert@1.png)

![Limiter Mindestgröße DP-2](bilder/ui-feinschliff/g/limiter-klein@1.7.png)  
HDMI-A-1 (`1,0`): [limiter-klein@1.png](bilder/ui-feinschliff/g/limiter-klein@1.png)

![Kanal-EQ Bandkarte DP-2](bilder/ui-feinschliff/g/eq-dynamik@1.7.png)  
HDMI-A-1 (`1,0`): [eq-dynamik@1.png](bilder/ui-feinschliff/g/eq-dynamik@1.png)

![Kanal-Werkzeug DP-2](bilder/ui-feinschliff/g/werkzeug@1.7.png)  
HDMI-A-1 (`1,0`): [werkzeug@1.png](bilder/ui-feinschliff/g/werkzeug@1.png)

### Gesamtansichten nach dem Feinschliff

- **Arrangement + Mixer:** [DP-2 (1,7)](bilder/ui-feinschliff/gesamt/arrangement@1.7.png) · [HDMI-A-1 (1,0)](bilder/ui-feinschliff/gesamt/arrangement@1.png)
- **Geräte-Kette:** [DP-2 (1,7)](bilder/ui-feinschliff/gesamt/geraete@1.7.png) · [HDMI-A-1 (1,0)](bilder/ui-feinschliff/gesamt/geraete@1.png)
- **Drummer:** [DP-2 (1,7)](bilder/ui-feinschliff/gesamt/drummer@1.7.png) · [HDMI-A-1 (1,0)](bilder/ui-feinschliff/gesamt/drummer@1.png)
- **Pianoroll:** [DP-2 (1,7)](bilder/ui-feinschliff/gesamt/pianoroll@1.7.png) · [HDMI-A-1 (1,0)](bilder/ui-feinschliff/gesamt/pianoroll@1.png)
- **Einstellungen:** [DP-2 (1,7)](bilder/ui-feinschliff/gesamt/einstellungen-audio@1.7.png) · [HDMI-A-1 (1,0)](bilder/ui-feinschliff/gesamt/einstellungen-audio@1.png)

---

## Vorschläge zur Bedienung (zur Entscheidung für Steven)

Alle vier Vorschläge sind im Branch fertig eingebaut, aber **standardmäßig aus** (`theme::vorschlag(…)`). Links steht jeweils der neue **Standard**, rechts der **Vorschlag**. Übernimmt Steven einen Vorschlag, wird er fest eingebaut und der Schalter entfällt.

### Vorschlag 1: `kopf-kompakt` – geraffte Status-Kapsel rechts & kurzes Audio-Format

```bash
OSYNTH_VORSCHLAG=kopf-kompakt target/release/osynth --demo
```

Fasst Ausgangsschutz (`+18 dBFS`), Master-Pegel und CPU rechts in eine ruhige, vom Kopfbalken abgesetzte Kapsel (`PANEL` mit `HAIR`-Rand, passend zum LCD) und verkürzt `48 kHz · Puffer 256` auf `48k/256`. Dadurch entsteht vor allem auf HDMI-A-1 (`1920 px`) deutlich mehr Luft rund um Transport und LCD.

![Vorschlag kopf-kompakt HDMI-A-1](bilder/ui-feinschliff/vorschlaege/kopf-kompakt@1.png)  
DP-2 (`1,7`): [kopf-kompakt@1.7.png](bilder/ui-feinschliff/vorschlaege/kopf-kompakt@1.7.png)

### Vorschlag 2: `spurkopf-kompakt` – schlankerer Spurkopf (+56 px fürs Arrangement)

```bash
OSYNTH_VORSCHLAG=spurkopf-kompakt target/release/osynth --demo
```

Verringert die Spurkopfbreite von `372 px` auf `316 px`, indem M/S/R/I enger als Gruppe zusammenrücken (`4 px` statt `8 px` Lücke, `20 px` Breite) und die Mini-Fader-Bahn etwas kürzer wird. Alle Beschriftungen, Badges, Pan, Fader, dB und Automationsfelder bleiben voll bedienbar, während das Arrangement **56 px mehr waagerechten Platz** gewinnt.

![Vorschlag spurkopf-kompakt DP-2](bilder/ui-feinschliff/vorschlaege/spurkopf-kompakt@1.7.png)  
HDMI-A-1 (`1,0`): [spurkopf-kompakt@1.png](bilder/ui-feinschliff/vorschlaege/spurkopf-kompakt@1.png)

### Vorschlag 3: `mixer-sends-balken` – Logic-Send-Balken statt kleiner Drehknöpfe

```bash
OSYNTH_VORSCHLAG=mixer-sends-balken target/release/osynth --demo
```

Stellt Return-Sends im Mixer-Kanalzug als waagerechte Pegelbalken dar (Busname links, dB-Wert rechts, Füllbalken in Grau bzw. Bernstein für Vor-Fader; Ziehen regelt den Pegel, Doppelklick setzt auf `−∞`, Rechtsklick öffnet das unveränderte Send-Menü). Deutlich besser lesbar als zwei/drei kleine Drehknöpfe nebeneinander, ohne dem Fader vertikalen Hub zu nehmen.

![Vorschlag mixer-sends-balken DP-2](bilder/ui-feinschliff/vorschlaege/mixer-sends-balken@1.7.png)  
HDMI-A-1 (`1,0`): [mixer-sends-balken@1.png](bilder/ui-feinschliff/vorschlaege/mixer-sends-balken@1.png)

### Vorschlag 4: `eq-band-leiste` – angedockte Bandleiste statt schwebender Karte im Kanal-EQ

```bash
OSYNTH_VORSCHLAG=eq-band-leiste target/release/osynth --demo
```

Dockt die Band-Parameter bei ausgewähltem Band als feste Leiste zwischen EQ-Display und Fußleiste an statt sie über das Kurvenfeld zu legen. Das Kurvenfeld schrumpft sauber mit — so verdeckt das Bedienfeld niemals Nachbarbänder, Kurven oder Achsenbeschriftungen.

![Vorschlag eq-band-leiste DP-2](bilder/ui-feinschliff/vorschlaege/eq-band-leiste@1.7.png)  
HDMI-A-1 (`1,0`): [eq-band-leiste@1.png](bilder/ui-feinschliff/vorschlaege/eq-band-leiste@1.png)

---

## Erweiterung (Auftrag 0288): OSY-95 Mehr Insert-Plätze & OSY-96 Plugin-Reihenfolge per Drag & Drop

Auf Stevens Rückmeldung zum Branch hin wurden beide Features direkt nach Logic-Vorbild umgesetzt — auf Spuren, aufgeklappten Drum-Kit-Zeilen (`KanalId::KitZeile`), Multi-Out-Neben-Ausgängen, Bussen und dem Master.

### OSY-95: Unbegrenzte Insert-Plätze mit Scrollen (Fader behält seinen Weg)

- **Keine feste Obergrenze, kein „+N weitere“:** Unter dem letzten Gerät steht immer ein leerer `+`-Platz. Die sichtbare Anzahl passt sich der Kanalzug-Höhe an (`eigen::insert_plaetze`: **4 Plätze** auf DP-2, **2 Plätze** auf HDMI-A-1; zieht man den Mixer höher, wachsen sichtbare Plätze ab `512 px` automatisch auf 5, 6 …).
- **Faderweg unverändert:** Durch gestraffte Slot-Geometrie (`H_XS = 18 px`, `abstand::XS = 4 px`, je `6 px` Hinweisstreifen oben/unten) behält der Fader seinen vollen Hub — auf DP-2 sogar `+3 px` mehr, auf HDMI-A-1 ohne Kollision der Skala (`+6` … `−40`).
- **Mausrad & dezente Hinweise:** Passen nicht alle Geräte samt leerem `+`-Platz in den Kanalzug, scrollt das Mausrad über dem Insert-Bereich genau diesen Kanal senkrecht (ohne den Mixer waagerecht wegzudrehen; über Fader, Sends oder kurzen Ketten bleibt das waagerechte Mixer-Scrollen wie gewohnt erhalten). Dezente Winkelpfeile oben/unten (`^` / `v`, auch klickbar, mit Tooltip zur Anzahl) und ein `2 px` breiter Scroll-Strich im rechten Rand zeigen ruhig an, wo man in der Kette steht.

![OSY-95 Scrollbare Inserts und leerer +-Platz auf DP-2](bilder/ui-feinschliff/m/inserts-scroll@1.7.png)  
HDMI-A-1 (`1,0`, niedriger Kanalzug mit 2 sichtbaren Plätzen und vollem Faderweg): [inserts-scroll@1.png](bilder/ui-feinschliff/m/inserts-scroll@1.png)

### OSY-96: Plugin-Reihenfolge, Kanalwechsel & Alt+Kopie per Drag & Drop

- **Verschieben im Mixer (`mixer.rs`):** Ziehen ab `4 px` Mindestweg (normale Klicks und langes Halten bleiben unberührt; Start auf dem Power-Symbol bleibt Umgehen; `Esc` bricht ab) sortiert ein Gerät innerhalb desselben Kanals um oder verschiebt es auf einen anderen Kanal (Spur, aufgeklappte Drum-Kit-Zeile, Neben-Ausgang, Bus, Master). Eine `2 px` starke Bernstein-Einfügelinie zeigt die genaue Lücke, die Quelle wird abgedunkelt (`ZIEH_SCHLEIER`), und ein flacher Zieh-Chip folgt dem Zeiger. Am oberen/unteren Rand eines scrollbaren Kanals scrollt die Liste nach kurzer Verweilzeit (`0,22 s`) mit; am linken/rechten Mixer-Rand scrollt der Mixer waagerecht mit.
- **Kopieren mit `Alt` (inkl. Zustand fremder Plugins):** Wird beim Ziehen `Alt` gehalten, entsteht eine Kopie mit eigener ID und identischen Einstellungen (Bernstein-Rahmen an der Quelle und `+`-Chip am Zeiger). Bei laufenden fremden CLAP-/VST3-Plugins holt `App` vor dem Anlegen automatisch den aktuellen Live-Zustand über `Befehl::PluginZustaendeHolen`, auch wenn noch nie mit `Strg+S` gespeichert wurde — inklusive Drum-Kit-Zeilen (`Projekt::kanaele_mut` in `sitzung.rs`, `verlauf.rs`, `app.rs`, `automation/mod.rs`). Auch in der **Geräte-Kette** (`geraete.rs`) erzeugt `Alt`+Ziehen am Gerätekopf konsistent eine Kopie.
- **Audio-Engine knackfrei, Zero-Alloc & PDC (`osynth-engine`):** `Graph::kette_anders` erkennt geänderte Reihenfolge oder gewechselte Kanäle allokationsfrei; `Kern::nachrichten` blendet über einen Block weich aus und ein (ohne unnötige Stille-Wartezeit, wenn die Latenz gleich bleibt). Der Latenzausgleich (PDC) wird sofort nachgeführt und laufende Plugin-Prozesse beim Kanalwechsel ohne Neustart weiterverwendet (`crates/osynth-engine/tests/umsortieren.rs` mit `assert_no_alloc` und CLAP-Verzögerungs-Plugin).
- **Rückgängig/Wiederholen & Regeln:** Jeder Schritt (Umsortieren, Kanalwechsel, Alt-Kopie — auch asynchron bei fremden Plugins) ist genau ein `Strg+Z`-Schritt. Instrumente lassen sich nur auf freie MIDI-Spuren verschieben/kopieren; eingefrorene Spuren sperren Quelle und Ziel; ungültige Sidechain-Schleifen werden beim Kanalwechsel sauber bereinigt.

![OSY-96 Insert verschieben auf Drum-Kit-Zeile DP-2](bilder/ui-feinschliff/m/inserts-drag@1.7.png)  
HDMI-A-1 (`1,0`): [inserts-drag@1.png](bilder/ui-feinschliff/m/inserts-drag@1.png)

![OSY-96 Alt+Ziehen Kopie auf Drum-Kit-Zeile DP-2](bilder/ui-feinschliff/m/inserts-alt-kopie@1.7.png)  
HDMI-A-1 (`1,0`, inkl. Auto-Scroll in die Lücke unter Kompressor): [inserts-alt-kopie@1.png](bilder/ui-feinschliff/m/inserts-alt-kopie@1.png)

### Bedienfragen zu OSY-95 / OSY-96 (leicht änderbar nach Logic gebaut)

1. **Auto-Scroll beim Einfügen (`mixer::INSERT_AUTO_SCROLL = true`):** Fügt man über den untersten sichtbaren `+`-Platz ein neues Gerät ein, scrollt der Kanalzug einen Platz weiter, damit darunter sofort wieder der leere `+`-Platz sichtbar bleibt (wie in Logic). Lieber stehen lassen (`false`)?
2. **Effekte immer hinter dem Instrument (`mixer::EFFEKTE_HINTER_INSTRUMENT = true`):** Audio-Effekte lassen sich nicht vor das Instrument an Platz 0 ziehen (wie in Logic, wo der Instrument-Slot über den Audio-FX liegt). Soll das so bleiben?
3. **Scroll-Hinweise (Pfeile `^`/`v` + `2 px`-Randstrich):** Siehe `inserts-scroll@1.7.png` und `inserts-scroll@1.png`. Reichen die beiden Winkelpfeile allein ohne Randstrich, oder ist die Kombination genau richtig?
4. **`Alt`+Ziehen auch in der Geräte-Kette:** Wurde analog zum Mixer in `geraete.rs` mitgebaut, damit beide Ansichten gleich reagieren. Beibehalten?

---

## Prüfungen und Tests

- **Quelltext-Wächter:** `cargo test -p osynth --test designsystem` — grün, `designsystem_offen.txt` leer (0 Verstöße).
- **Neue Tests (Auftrag 0287 & 0288):**
  - `kopf::tests_ruhig::kopfzeile_springt_nicht` & `kopfzeile_ohne_ueberlappung_bei_schutz_und_hdmi`
  - `crates/osynth-engine/tests/umsortieren.rs` (3 Tests: knackfreies Umsortieren/Verschieben + `assert_no_alloc`, PDC über Spuren/Busse/Drum-Kit-Zeilen, echtes CLAP-Verzögerungs-Plugin ohne Worker-Neustart)
  - `crates/osynth/src/mixer.rs` (`insert_verschieben_und_kopieren_ueber_alle_kanaele`)
  - `crates/osynth/tests/mixer_inserts.rs` (4 echte App-Bedientests über `pruefhilfe` auf DP-2 und HDMI-A-1: unbegrenzte Inserts + Mausrad + Faderweg + Master/Drum-Kit, Drag & Drop + Kanalwechsel + Drum-Kit-Zeilen + Esc + Undo/Redo, Alt+Kopie eines laufenden `Dragonfly Room Reverb` CLAP-Plugins mit Live-Parameterzustand auf eine Drum-Kit-Zeile, Trennung Insert-/Mixer-Mausrad + Geräte-Kette Alt-Kopie)
- **Anpassungen an bestehenden Tests (transparent vermerkt):**
  - `crates/osynth/tests/bus_loeschen.rs:192` und `crates/osynth/tests/pruefung_absturzwege.rs:117`: Klickpunkt zum Auswählen des Busses von `zug.top() - 100.0` auf `zug.top() - 115.0` (Behebung des `17 px`-Fader-Kappen-Überlaufs).
  - `crates/osynth/tests/antworten_geraete.rs:110-126` (`ge06_umgehen_rechtsklick_und_ziehen_oeffnen_nichts`): Prüft weiter, dass kein Ziehen (und kein langes Halten) das Fenster öffnet und Ziehen neben den Kanal die Kette unverändert lässt; Ziehen direkt auf den Nachbar-Insert prüft nun das neue Umsortieren aus OSY-96 (weiterhin ohne Fenster zu öffnen).
- **Gesamt-Testlauf (offline und stumm):**
  - `osynth-modell` + `osynth-engine` (`--skip jack_geraete`, inkl. `echtzeit`, `latenz`, `leistung`, `umsortieren`): **50 Suiten, 329 bestanden, 0 fehlgeschlagen** (3 vorbestehend ignoriert).
  - `osynth` (`OSYNTH_DEMO_ORDNER=$(mktemp -d) DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x cargo test -p osynth`): **79 Suiten, 459 bestanden, 0 fehlgeschlagen** (2 vorbestehend ignoriert: Live-PipeWire-`probe` und 1 Doc-Beispiel).
- **Wayland-only-Prüfung:** `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` — leer.
- **Release-Bau:** `cargo build --release -p osynth -p osynth-plugin-worker` — sauber gebaut.

---

## Offen

- **Entscheidung von Steven über die 4 Bedienvorschläge (`OSYNTH_VORSCHLAG`)** und die **4 Detailfragen zu OSY-95/OSY-96** oben.
- **Offene Bedienfragen aus `docs/ausbau-zwischenstand.md`:** Unberührt gelassen (nicht vorweggenommen).
- **Selfbound `OSY-94`, `OSY-95`, `OSY-96`:** Issue-Tracker war aus dieser Umgebung nicht angebunden (`Project ... has no issue tracker`); bitte nach Durchsicht auf *In Review* setzen.
