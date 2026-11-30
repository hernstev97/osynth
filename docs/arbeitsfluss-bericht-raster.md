# Arbeitsfluss, Paket G Raster (OSY-4): Varianten zur Auswahl

Branch `feat/osy-4-raster`. Erster Lauf: drei Varianten zum Vergleichen. Wenn Steven gewählt hat, räumt ein zweiter Lauf auf die gewählte Variante auf.

Zweiter Lauf (Branch `feat/osy-4-raster-b`): siehe **Fertigstellung** am Ende. Die Abschnitte bis dahin beschreiben den ersten Lauf; `OSYNTH_RASTER`, A, C und „Heute“ gibt es nicht mehr.

## Umschalten

`OSYNTH_RASTER=a|b|c osynth` (ohne Angabe oder mit anderem Wert: das heutige Raster). Der Wert wird beim Start einmal gelesen, Neukompilieren ist nicht nötig.

## Aufbau

- `raster.rs`: `RasterStil` (Heute, A, B, C) und `rasterlinien()`, eine reine Rechnung mit Unit-Test. Sie liefert die senkrechten Linien in drei Stufen: Takt, Schlag (in der Einheit des Nenners, bei 6/8 also Achtel) und Rasterwert (1/16, 1/8 T …). Jede Lage erscheint nur in ihrer höchsten Stufe. Liegen die Linien einer Stufe zu dicht, blendet sie über eine Deckung von 0 bis 1 aus, statt plötzlich zu verschwinden: Takt ab 8 Punkten Abstand (sonst nur jeder 2., 4. … Takt), Schlag ab 6, Rasterwert ab 5, voll sichtbar jeweils ab dem doppelten Abstand. Ist der Rasterwert zu fein (z. B. 1/32 bei kleinem Zoom), zeigt die feine Stufe das nächstgröbere Vielfache. Bei Raster „Aus“ erscheinen Sechzehntel.
- `malen.rs`: `malen::raster()` zeichnet für Arrangement, Pianoroll und Audio-Editor. `malen::roll_zeile()` zeichnet die Pianoroll-Zeilen. Der Stil „Heute“ zeichnet genau wie bisher (`raster_heute`).
- `theme.rs`: `RasterFarben` je Variante und Fläche (`RASTER_A_ARR`, `RASTER_A_ROLL` usw.) sowie `TAKTSTREIFEN`. Die Linien sind Weiß mit Deckkraft und hellen damit jede Unterlage gleich stark auf: Fläche, F-Taktstreifen, gewählte Spur, Schwarztasten-Zeile. Heute liegen die Schlaglinien deckend darüber und sind im Taktstreifen sogar dunkler als der Streifen.
- Linien bleiben scharf: Sie liegen über `malen::px` auf ganzen physischen Pixeln und sind 1 physisches Pixel breit. Nur die Taktlinie in C ist auf DP-2 2 Pixel breit.
- In `arrangement.rs` und `pianoroll.rs` ist nur die Rasterzeichnung gegen Aufrufe getauscht (`malen::raster`, `malen::roll_zeile`). `editor_raster` (Audio-Editor) leitet weiter.
- Die F-Taktstreifen im Arrangement bleiben in allen Varianten (Entscheidung 13).

## Varianten

Fläche heute: `0x232325`. Die Linienfarben stehen als Deckkraft α von Weiß (0–255). Auf der Fläche hellt α 30 etwa um 26 Stufen auf.

**Vorher (heute).** Schlaglinie `0x262628` auf `0x232325`, also kaum zu sehen. Das Arrangement hat keine eigene Taktlinie, nur den Streifen. In der Pianoroll ist die Feinlinie `0x242426` auf weißen Zeilen praktisch unsichtbar, die Taktlinie ist `0x343438`.

**A, zurückhaltend.** Aufbau wie heute, nur sind die drei Stufen klar getrennt. Arrangement: Takt α 30, Schlag α 14, Fein α 7. Pianoroll: Takt α 36, Schlag α 16, Fein α 8, Zeilenlinie α 5, Oktavlinie (unter C) α 18, Schwarztasten-Zeile wie heute `0x1e1e20`.

**B, nah an FL.** Arrangement: Takt α 46, Schlag α 22, Fein α 10. Pianoroll wie FL: Schwarztasten-Zeilen dunkler `0x19191b`, weiße Zeilen `0x252528`, jeder zweite Takt mit α 8 leicht abgesetzt, Takt α 56, Schlag α 26, Fein α 13, Oktavlinie α 26.

**C, kräftig wie FL.** Arrangement: Takt α 70 (auf DP-2 2 px), Schlag α 30, Fein α 14. Pianoroll: weiße Zeilen hell `0x2a2a2e`, Schwarztasten-Zeilen `0x1b1b1d`, zweiter Takt α 12, Takt α 84 (DP-2: 2 px), Schlag α 38, Fein α 19, Oktavlinie α 40.

## Bilder

Alle Bilder liegen in `docs/bilder/arbeitsfluss/raster/`. Sie kommen aus dem Beispiel `ansicht`, Szenen `arrangement` (Demo „Nachtfahrt“), `pianoroll` (Demo mit Editor und Clip „Bass Drop“) und `magnet`.

- **Vergleich mit gleichen Ausschnitten in Originalpixeln** (vorher, A, B, C untereinander, links Arrangement, rechts Pianoroll): `raster-vergleich-DP-2.png`, `raster-vergleich-HDMI-A-1.png`
- Ganze Fenster: `raster-<vorher|a|b|c>-<arrangement|pianoroll>-<DP-2|HDMI-A-1>.png` (DP-2: 2259 × 1271 bei 1,7; HDMI-A-1: 1920 × 1080 bei 1,0)
- Einrasten-Knopf (Vorschlag): `magnet-DP-2.png`, `magnet-HDMI-A-1.png`

Neu erzeugen: `OSYNTH_RASTER=b cargo run --release -p osynth --example ansicht -- <ordner> 1920 1080 1 pianoroll`, danach `python3 tools/raster_vergleich.py <ordner mit raster-*.png> HDMI-A-1 <ziel.png>` (braucht nur Pillow).

Selbst geprüft, mit Ausschnitten in doppelter Größe:
- Auf HDMI-A-1 (1,0) sind in A, B und C alle drei Stufen unterscheidbar. Im heutigen Raster sieht man nur die Taktlinie.
- Auf DP-2 (1,7) sind alle Linien 1 Pixel scharf, ohne Halbpixel-Schleier. Die Taktlinie von C ist 2 Pixel breit.
- Der abgesetzte zweite Takt ist in B gerade sichtbar, in C deutlich.
- Beim Standard-Zoom des Arrangements (rund 11 Punkte pro Schlag) liegen Sechzehntel unter 5 Punkten und bleiben ausgeblendet. Die Schlaglinien sind dort halb bis voll deckend.

## Empfehlung: B

- B bringt die FL-Orientierung: dunkle Schwarztasten-Zeilen und jeden zweiten Takt abgesetzt, Takt, Schlag und Rasterwert sind auch auf 1,0 auf einen Blick zu trennen.
- Die Fläche bleibt dabei ruhig genug für den flachen Stil von F.
- A löst das Problem „zu schwach“, aber in der Pianoroll fehlt die FL-Führung, die Steven wollte.
- C liest sich am stärksten. Im Arrangement konkurrieren die hellen Taktlinien aber mit den Clips, auf DP-2 wegen der 2-px-Taktlinie noch stärker, und die helle Pianoroll wirkt neben dem dunklen Rest des Fensters lauter als jede andere Fläche.
- Mischen geht leicht, weil jede Variante nur ein Satz Werte in `theme.rs` ist, z. B. Arrangement aus A und Pianoroll aus B.

## Vorschlag Einrasten-Knopf

Bild: `magnet-*.png`. Heute ist Einrasten nur über „Aus“ im Rastermenü abzuschalten. Vorschlag: Die Knopfgruppe „Raster 1/16 ⌄“ wird zweiteilig, `[Magnet | 1/16 ⌄]`.

- Der Magnet schaltet Einrasten an oder aus. An ist er hinterlegt wie andere aktive Knöpfe, aus ist er gedimmt.
- Das Menü wählt nur noch den Wert. Das Raster bleibt sichtbar, wenn Einrasten aus ist.
- Gleich in Arrangement und Pianoroll.
- Das Wort „Raster“ fällt weg, weil der Magnet es schon sagt. Das spart Platz in der Werkzeugleiste.

Ohne Raster ziehen geht im Arrangement schon heute mit gehaltener Strg-Taste. Das bleibt.

Noch nicht gebaut, weil die Werkzeugleisten in `arrangement.rs` und `pianoroll.rs` gerade Paket S und Paket P gehören. Das Bild stammt aus einer eigenen Szene im Beispiel. Ein Tastenkürzel dafür entscheidet Steven.

## Fragen an Steven

1. Welche Variante (A, B, C oder eine Mischung, z. B. Arrangement A und Pianoroll B)?
2. Magnet-Knopf vor dem Rasterwert wie im Bild? Und wenn ja, mit Tastenkürzel?

## Getestet

- `cargo test -p osynth`: alle grün (Bibliothek 64 Tests, darunter der neue `raster::tests::rasterstufen`, dazu die Bedientests).
- Bilder wie oben erzeugt und angesehen.
- Hinweis zum Bauen im Worktree: `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party` setzen, weil der Worktree kein `third_party/` hat.

## Offen für den zweiten Lauf

- Gewählte Variante fest einbauen, `RasterStil`, die Umgebungsvariable und die anderen Farbsätze entfernen, ebenso `raster_heute`.
- Magnet-Knopf einbauen, falls gewünscht, nach dem Zusammenführen von S und P.
- Das Lineal der Pianoroll zeigt noch die alten Teilstriche. Wenn gewünscht, an die Stufen angleichen.

## Vertragsänderungen

Keine.

## Fertigstellung (zweiter Lauf, 30.11.)

Branch `feat/osy-4-raster-b`, aufgesetzt auf `feat/osy-4-raster`, main zweimal eingemischt (zuletzt mit Paket P Pianoroll).

### Stevens Entscheidung

Raster B „FL-nah“ in Arrangement, Pianoroll und Audio-Editor, dazu ein Magnet-Knopf `[Magnet | 1/16 ⌄]` mit Kürzel N.

### Was fertig ist

- **Raster B ist das einzige Raster.** `RasterStil`, `OSYNTH_RASTER`, die Farbsätze A und C, `raster_farben()` und `raster_heute()` sind entfernt. Die Farben stehen als benannte Werte in `theme.rs`: `RASTER_TAKT`, `RASTER_SCHLAG`, `RASTER_FEIN` (Arrangement), `ROLL_TAKT`, `ROLL_SCHLAG`, `ROLL_FEIN`, `ROLL_TAKTBAND`, `ROLL_ZEILE_WEISS`, `ROLL_ZEILE_SCHWARZ`, `ROLL_ZEILENLINIE`, `ROLL_OKTAVLINIE` (Pianoroll und Audio-Editor), dazu `TAKTSTREIFEN`. Die Werte sind die von B aus dem ersten Lauf. Die F-Taktstreifen im Arrangement bleiben. Alle Linien sind 1 physisches Pixel breit (`malen::vstrich_1px`).
- **Magnet-Knopf.** `malen::raster_knopf()` zeichnet die Gruppe und wird je Leiste an genau einer Stelle aufgerufen: in der Werkzeugleiste des Arrangements und in der Editor-Leiste der Pianoroll. Ist das Einrasten an, ist der Magnet hinterlegt; ist es aus, ist er gedimmt (`T_3`). Tooltip „Einrasten (N)“ (das Kürzel kommt aus `tasten::text`), am Wertfeld „Rasterwert“. Das Wertfeld ist so breit wie der längste Wert („1/16 T“), damit die Leiste beim Umstellen nicht springt.
- **Rastermenü ohne „Aus“.** Das Einrasten schaltet nur noch der Magnet. `raster_menue()` ist von `arrangement.rs` nach `malen.rs` umgezogen. `Raster::Aus` und `Raster::ALLE` bleiben unverändert, weil andere Stellen sie nutzen.
- **Kürzel N** (`tasten.rs`: `Taste::Einrasten`, eine Zeile in `KUERZEL`). N wirkt im Editor mit Fokus, also dort, wo zuletzt geklickt wurde, wie die anderen Editor-Kürzel. Strg+N bleibt „Neu“. `app.rs` ist unverändert: N läuft über den bestehenden Zweig `andere` zu `Arrangement::taste` bzw. `Pianoroll::taste`.
- **Getrennter Zustand je Editor.** Das Rastermenü war schon getrennt (`Arrangement::raster`, `Pianoroll::raster`), also hat jetzt auch das Einrasten je Editor einen eigenen Zustand, wie in Logic. Beides liegt in `raster::RasterWahl { wert, an }` am selben Ort wie bisher der Rasterwert. Gespeichert wird es wie bisher nicht: Beides gilt für die laufende Sitzung, ein Neustart beginnt mit 1/16 und Einrasten an.
- **Wirkung.** `RasterWahl` hat dieselben Methoden wie `Raster` (`einrasten`, `abrunden`, `schritt`, `name`), deshalb bleibt der Zugriffscode in `arrangement.rs` unverändert. Ohne Einrasten geben `einrasten` und `abrunden` die Lage unverändert zurück. `schritt` liefert weiter den Rasterwert, für Quantisieren, Länge neuer Clips und das Verschieben mit Pfeiltasten. `fang` liefert `None`, wenn das Einrasten aus ist; die Pianoroll nutzt es beim Ziehen. Die feinen Rasterlinien zeigen den Rasterwert auch ohne Einrasten. Strg beim Ziehen hebt das Einrasten weiter vorübergehend auf, an denselben Stellen wie bisher (Arrangement: Clip-Rand; Pianoroll: Verschieben, Länge, Anfang).
- **Zusammenführen mit Paket P:** Das Quantisieren-Aufklappfeld nimmt den Rasterwert aus `raster.wert`. Im Test `pianoroll_arbeitsfluss` schaltet `frei` das Einrasten jetzt über den Magnet ab (vorher „Raster 1/16“ → „Aus“). Im Beispiel `ansicht` bleibt Ps Szene `pianoroll`. Meine Demo-Szene mit dem Clip „Bass Drop“ heißt jetzt `pianoroll-demo`.

Geänderte Stellen in fremden Dateien, jeweils örtlich: `arrangement.rs` (Feldtyp, ein Aufruf `raster_knopf` statt drei Zeilen, `Taste::Einrasten` in `taste`, `raster_menue` entfernt), `pianoroll.rs` (Feldtyp, ein Aufruf `raster_knopf` statt vier Zeilen, `fang` statt `schritt` beim Ziehen, `Taste::Einrasten`, drei Mal `.wert` fürs Quantisieren, ein Import), `tasten.rs` (zwei Zeilen).

### Getestet

- `cargo test -p osynth`: alle grün, 106 Tests, davon 76 in der Bibliothek.
- Neu: `raster::tests::einrasten_an_aus` sowie `tests/einrasten.rs` mit vier Bedientests (echte App bzw. echte Editoren, simulierte Maus und Tastatur, Engine ohne Audio-Gerät):
  - `magnet_und_taste_n_schalten_um`: Demo mit offenem Editor. Ein Klick auf den Magnet des Arrangements schaltet nur dort um, ein Klick auf den der Pianoroll nur dort. N schaltet im Editor mit Fokus um, nach einem Klick ins Arrangement dort. Der Rasterwert bleibt erhalten.
  - `taste_n_und_strg_n`: N → Einrasten, Strg+N → Neu, Kürzeltext „N“.
  - `clip_ohne_einrasten_landet_zwischen_den_linien`: Magnet aus, Clip um 8,1 Schläge ziehen → landet bei 24,1 statt bei 24. Magnet an → wieder auf dem Raster.
  - `note_ohne_einrasten_landet_zwischen_den_linien`: Einrasten aus, Note um 1,1 Schläge ziehen → Start 1,1; Länge am rechten Rand frei auf 1,6.

### Bilder

In `docs/bilder/arbeitsfluss/raster/`, aus dem Beispiel `ansicht` bei 2259 × 1271 @ 1,7 (DP-2) und 1920 × 1080 @ 1,0 (HDMI-A-1). Die Bilder der Varianten aus dem ersten Lauf bleiben als Beleg liegen.

- `raster-final-arrangement-<DP-2|HDMI-A-1>.png`: Szene `arrangement` (Demo „Nachtfahrt“), Werkzeugleiste mit `[Magnet | 1/16 ⌄]`
- `raster-final-pianoroll-<DP-2|HDMI-A-1>.png`: Szene `pianoroll-demo` (gleicher Ausschnitt wie `raster-b-pianoroll-*` aus dem ersten Lauf)
- `raster-final-pianoroll-anschlag-<DP-2|HDMI-A-1>.png`: Ps Szene `pianoroll` mit Anschlag-Spur, Raster B auch dort
- `magnet-final-<DP-2|HDMI-A-1>.png`: Szene `magnet`, der echte Knopf mit Einrasten an, aus, und an mit dem Wert 1/8 T

Neu erzeugen: `cargo build --release -p osynth-plugin-worker` (sonst zeigt die Demo Fehlermeldungen zu Serum 2), dann `cargo run --release -p osynth --example ansicht -- <ordner> 1920 1080 1 <arrangement|pianoroll-demo|pianoroll|magnet>`. Den Ausschnitt für `magnet-final-*` habe ich auf 400 × 112 Punkte zugeschnitten. `tools/raster_vergleich.py` bleibt für die Vergleichsbilder des ersten Laufs.

### Offen

- Das Lineal der Pianoroll zeigt noch die alten Teilstriche (wie im ersten Lauf vermerkt). Nicht Teil der Entscheidung, deshalb nicht angefasst.
- Rasterwert und Einrasten werden nicht gespeichert, wie bisher der Rasterwert. Logic speichert beides im Projekt. Falls gewünscht: zwei Felder mit `#[serde(default)]` in `osynth-modell`.

### Fragen an Steven

1. Neue Noten mit dem Stift bei ausgeschaltetem Einrasten sind 1/16 lang (vorher bei „Aus“ ebenso). Logic nimmt die zuletzt benutzte Länge. Vorschlag: so lassen, bis die Pianoroll ohnehin „letzte Länge“ für den Stift bekommt.
2. Rasterwert und Einrasten im Projekt speichern (Logic)? Vorschlag: ja, zusammen mit dem Zoom, in einem späteren Paket.

### Testschritte für Steven von Hand

Ohne Ton möglich. Wer abspielt, fängt leise an.

1. Projekt öffnen. In der Arrangement-Leiste ist der Magnet hinterlegt. Einen Clip ziehen: Er rastet auf 1/16 ein.
2. Auf den Magnet klicken: Er wird gedimmt. Den Clip ziehen: Er folgt der Maus frei. Die Rasterlinien bleiben sichtbar.
3. N drücken: Der Magnet ist wieder hinterlegt.
4. Einen MIDI-Clip im Editor öffnen und in die Pianoroll klicken. N drücken: Nur der Magnet der Pianoroll wird gedimmt, der des Arrangements bleibt. Eine Note ziehen: Sie liegt frei.
5. Beim Ziehen am Rand eines Clips Strg halten: Das Einrasten ist vorübergehend aus, auch wenn der Magnet an ist.
6. Strg+N: fragt weiter nach einem neuen Projekt.
