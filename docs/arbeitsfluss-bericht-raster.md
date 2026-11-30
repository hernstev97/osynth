# Arbeitsfluss, Paket G Raster (OSY-4): Varianten zur Auswahl

Branch `feat/osy-4-raster`. Erster Lauf: drei Varianten zum Vergleichen. Wenn Steven gewählt hat, räumt ein zweiter Lauf auf die gewählte Variante auf.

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
