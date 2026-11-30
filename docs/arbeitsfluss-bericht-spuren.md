# Arbeitsfluss, Paket S „Spuren und Zoom“: Bericht

Stand 30.11.2026. Branch `feat/osy-2-spuren-zoom` (vom Stand `7577f2f`). Den letzten Commit nennt die Übergabe. Nicht nach main gemergt.

## Kurz

Alle fünf Issues sind gebaut und mit Bedientests belegt (echte App, Engine ohne Audio-Gerät, simulierte Maus und Tastatur):

- **OSY-2 Plugins per Drag & Drop:** Spurkopf wirkt wie die Spurfläche. Der leere Bereich unter den Spuren und im Mixer neben den Kanälen legt eine Spur an. Beim Ziehen zeigt eine Markierung, wo das Plugin landet.
- **OSY-3 Zoom und Scroll:** Strg+↑/↓ zoomt senkrecht. Z zoomt auf die Auswahl, ohne Auswahl aufs ganze Projekt; nochmal Z führt zurück. Dazu Bildlaufleisten und ein Knopf „Mitlaufen“.
- **OSY-7:** Ausschneiden mit Strg+X.
- **OSY-8:** Spuren lassen sich am Spurkopf ziehen und umsortieren.
- **OSY-9:** Spuren duplizieren (Strg+D und Rechtsklickmenü), mit dem aktuellen Plugin-Zustand.

Unterwegs habe ich zwei Fehler gefunden, die es schon auf main gibt. Beide sind behoben:

1. **Strg+C/V gingen in der echten App nicht.** egui-winit meldet Strg+C/X/V als Ereignisse `Copy`/`Cut`/`Paste`, nicht als Tasten. Strg+V kommt außerdem nur an, wenn Text in der System-Zwischenablage liegt. Die bisherigen Tests schickten Tasten und merkten das darum nicht.
2. **Plugins aus der Leiste ließen sich nicht auf einen Insert im Mixer und nicht in die Geräte-Kette ablegen.** Beide warteten auf eine nackte `PluginInfo`, die Leiste zieht aber `Ziehgut::Plugin`. `dnd_release_payload` hat die Nutzlast dabei sogar verworfen. Gegenprobe: Mit dem alten Code scheitert der neue Test (Insert bleibt leer).

## Je Issue

### OSY-2 Plugins per Drag & Drop (Entscheidung 26)

- **Spurkopf:** Ein Plugin auf dem Kopf landet wie auf der Spurfläche in der Kette der Spur. Ein Instrument ersetzt das vorhandene, ein Instrument auf einer Audiospur wird abgelehnt (Meldung wie bisher). Ein Sample auf dem Kopf landet am Startmarker.
- **Leerer Bereich unter den Spuren** (Fläche und Köpfe): legt eine neue Spur an. Instrument → MIDI-Spur, Effekt → Audiospur, Sample → Audiospur. Name wie beim „+“: „MIDI 2“, „Audio 3“. Die neue Spur wird ausgewählt.
- **Mixer:** Der leere Bereich rechts neben den Kanälen legt ebenso eine Spur an. Er liegt rechts vom Master und umfasst die Felder Lautheit und Ausgangsschutz. Sonst ist dort kein freier Platz, weil der Master direkt an den Kanälen sitzt. Eine senkrechte Bernsteinlinie hinter der letzten Spur zeigt, wo der neue Kanal erscheint.
- **Markierung beim Ziehen:**
  - Passt das Plugin auf die Spur unter der Maus, bekommt sie einen Bernsteinrahmen über Kopf und Fläche. Bei Samples kommt eine Linie an der Einfügeposition dazu.
  - Passt es nicht, wird der Rahmen grau und der Zeiger zeigt „nicht erlaubt“.
  - Unter den Spuren erscheint eine flach getönte Fläche mit Einfügelinie oben und Text „Neue MIDI-Spur mit Serum 2“ bzw. „Neue Audiospur mit Pro-Q 4“.
  - Im Mixer deckt die Fläche die Felder ab, damit der Text lesbar bleibt.
  - Die Ablage von Dateien von außen (Dolphin) nutzt dieselbe Fläche.
- **Code:** Neues Modul `spuren.rs` (`gezogen`, `plugin_hover`, `plugin_release`, `spur_mit_plugin`, `mixer_ablage`, `ablageflaeche`). Im Arrangement prüft `Arrangement::ablage_leiste` die Ablage einmal nach Rechtecken für Köpfe und Fläche, unabhängig davon, welches Bedienelement unter der Maus liegt. Im Mixer ist es ein Aufruf am Ende von `mixer()`. Dazu kommen zwei Zeilen für die Lage der Einfügelinie und je zwei Zeilen in Insert und Geräte-Kette für den Fehler oben.

### OSY-3 Zoom und Scroll (Entscheidung 27, Arrangement und Kürzel)

- Alle bestehenden Kürzel bleiben.
- **Strg+↑/↓** zoomt senkrecht (×1,25 bzw. ×0,8, Grenzen 0,5 bis 3,0 wie das Mausrad).
- **Z** zoomt auf die ausgewählten Clips: waagrecht mit 2 % Rand je Seite, senkrecht füllen die betroffenen Spuren die Höhe. Ohne Auswahl zoomt Z auf das ganze Projekt (Takt 1 bis zum Ende des letzten Clips, auf Takte gerundet, alle Spuren). **Noch einmal Z** kehrt zur Ansicht davor zurück (Logic), solange man die Ansicht inzwischen nicht verändert hat.
- **Bildlaufleisten** unten (Zeit) und rechts (Spuren):
  - Wiederverwendbar als `widgets::bildlaufleiste(ui, rect, id, Richtung, inhalt, sichtbar, versatz) -> Option<f64>`, alle Größen in derselben Einheit. Paket P kann sie für die Pianoroll so übernehmen.
  - Aussehen: 10 Punkte breiter Streifen in Panelfarbe mit 1-px-Trennlinie, Griff 6 Punkte stark, abgerundet, Kanten auf das Pixelraster gelegt (scharf bei 1,0 und 1,7).
  - Bedienung: Griff ziehen; Klick daneben blättert eine Seite.
  - Hilfsfunktionen `griff_lage`/`griff_zu_versatz` sind getestet.
- **Mitlaufen:** Knopf „Mitlaufen“ in der Arrangement-Werkzeugleiste hinter „Raster“, standardmäßig an. Aus = die Ansicht bleibt beim Abspielen stehen. Der Zustand liegt in `Arrangement::mitlaufen`, also beim Fenster, nicht im Projekt (siehe Fragen).
- **Weiche Arrangement/Editor:** `tasten::weiche(editor_fokus, editor_midi)` in `tasten.rs`. Hat der Editor unten den Fokus (zuletzt dort geklickt, Reiter Editor offen, MIDI-Clip), gehen Z, Strg+↑/↓, Strg+X usw. an `Pianoroll::taste`, das sie heute ignoriert. **Paket P füllt dort** `Taste::ZoomAuswahl` (auf den Clip), `ZoomSenkrechtRein/Raus` und `Ausschneiden` (Noten). Der Test `z_im_editor_geht_an_die_pianoroll` belegt, dass das Arrangement bei Editor-Fokus unberührt bleibt.

### OSY-7 Ausschneiden mit Strg+X

- Strg+X kopiert die ausgewählten Clips in die Ablage und löscht sie. Strg+V fügt sie am Playhead ein, Strg+Z holt sie zurück. X allein bleibt der Mixer.
- `tasten::abholen` macht aus den egui-Ereignissen `Copy`/`Cut`/`Paste` wieder die Kürzel Kopieren/Ausschneiden/Einfügen (Fehler 1 oben). Damit Strg+V auch bei leerer System-Zwischenablage ankommt, legt Kopieren/Ausschneiden im Arrangement einen kurzen Text „OSYNTH: 2 Clips“ dort ab.

### OSY-8 Spuren per Ziehen umsortieren

- Ziehen auf einer freien Stelle des Spurkopfs (Name, Instrument, Ränder) verschiebt die Spur. Zwischen den Spuren erscheint eine Bernsteinlinie (Logic), die gezogene Zeile ist leicht aufgehellt, am oberen und unteren Rand scrollt die Ansicht mit. Ein Ziehen ist ein Schritt im Verlauf.
- Fader, Pan, M/S/R/I, Ausgang und Namensfeld stören sich nicht mit dem Verschieben. `spurkopf::spurkopf_mit_griff` meldet, ob der Druckpunkt auf einem dieser Elemente lag; dann bleibt das Ziehen dort. Der untere Rand ändert weiter die Höhe. Beides ist im Test als Gegenprobe drin.
- Die Mixer-Reihenfolge folgt dem Projekt, also dem Arrangement.
- Mehrfachauswahl von Spuren gibt es noch nicht, darum wird je eine Spur gezogen.

### OSY-9 Spuren duplizieren

- **Strg+D** (Logic „Neue Spur mit gleichen Einstellungen“) dupliziert ohne Clips. Das **Rechtsklickmenü des Spurkopfs** hat jetzt „Spur duplizieren“ und „Spur mit Clips duplizieren“. Das Menü gab es schon („Höhe zurücksetzen“, „Spur löschen“); die Farbe sitzt weiter auf dem Farbbalken.
- Die Kopie liegt direkt unter der Spur und wird ausgewählt. Name „Bass (Kopie)“, dann „Bass (Kopie 2)“. Neue IDs für Spur, Plugins, Sends und Clips. Übernommen werden Farbe, Lautstärke, Pan, M/S, Ausgang, Sends, Höhe, Eingang, Mithören, Parameter und Makros. R wird nicht übernommen, sonst nähme die Kopie doppelt auf.
- **Aktueller Plugin-Zustand:** Vor dem Kopieren holt die App die Zustände der laufenden Plugins der Spur, wie beim Sichern (`Befehl::PluginZustaendeHolen`, höchstens 2 s). Die Kopie verweist auf denselben Inhalt im Projektspeicher, die Engine lädt ihn für die neue Instanz. Belegt mit echtem Dragonfly Room Reverb: Das Plugin wurde vorher nie gesichert, die Kopie hat trotzdem einen Zustand und läuft.

## Wie getestet

Bauen mit `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party`, weil der Worktree kein `third_party/` hat.

```sh
cargo build -p osynth -p osynth-plugin-worker
cargo test -p osynth                 # alles grün: 70 Unit-Tests + 30 Bedien-/Ablauftests
```

Neue Tests:

| Datei | Test | prüft |
|---|---|---|
| `tests/spuren_bearbeiten.rs` | `ausschneiden_mit_strg_x` | Cut-Ereignis, Strg+X als Taste, Einfügen, Rückgängig, X allein schneidet nicht |
| | `spur_duplizieren` | Strg+D, Rechtsklickmenü mit Clips, Lage, Namen, neue IDs, Rückgängig |
| | `spuren_umsortieren` | Ziehen am Kopf, Rückgängig, Fader-Ziehen und Höhen-Ziehen verschieben nicht |
| `tests/spuren_ablage.rs` | `plugins_im_arrangement_ablegen` | unter den Spuren (Fläche und Köpfe), auf den Kopf, Instrument ersetzt, Instrument auf Audiospur abgelehnt |
| | `plugins_im_mixer_ablegen` | leerer Bereich legt Spur an, Insert nimmt Plugin aus der Leiste an |
| | `duplizieren_mit_laufendem_plugin` | echtes Dragonfly (übersprungen, wenn nicht da), Kopie mit aktuellem Zustand startet |
| `tests/zoom_bildlauf.rs` | `senkrecht_zoomen_mit_strg_pfeil` | Strg+↑/↓, Grenzen, ↑ ohne Strg zoomt nicht |
| | `z_zoomt_auf_auswahl_und_zurueck` | Z auf Clip, Z zurück, Z aufs ganze Projekt |
| | `z_im_editor_geht_an_die_pianoroll` | Weiche: bei Editor-Fokus bleibt das Arrangement unberührt |
| | `bildlaufleisten` | Griff ziehen (waagerecht/senkrecht), Seite blättern |
| | `mitlaufen_an_und_aus` | Ansicht folgt beim Abspielen, mit „Mitlaufen“ aus nicht |
| `src/spuren.rs`, `src/tasten.rs`, `src/widgets.rs` | Unit-Tests | Kopie-Namen, IDs, Verschieben, neue Spur je Plugin-Art, Zwischenablage-Ereignisse, Weiche, Griff-Rechnung |

`cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` ist weiter leer.

## Bilder

Ohne Fenster aus dem Beispiel `ansicht`, je 2259 × 1271 @ 1,7 (`-DP-2`) und 1920 × 1080 @ 1,0 (`-HDMI-A-1`), unter `docs/bilder/arbeitsfluss/spuren/`:

- `spuren-ablage-spur-*`: Serum 2 über dem Kopf einer MIDI-Spur, Bernsteinrahmen über Kopf und Fläche
- `spuren-ablage-neu-*`: Fläche „Neue MIDI-Spur mit Serum 2“ unter den Spuren
- `spuren-ablage-mixer-*`: Ablage im Mixer neben den Kanälen, Linie hinter der letzten Spur
- `spuren-umsortieren-*`: Spur am Kopf gezogen, Einfügelinie
- `spuren-bildlauf-*`: hineingezoomt, Bildlaufleisten mit Griffen, Knopf „Mitlaufen“
- `spuren-spurmenue-*`: Rechtsklickmenü des Spurkopfs mit „Spur duplizieren“ / „Spur mit Clips duplizieren“

Neu erzeugen: `cargo run --release -p osynth --example ansicht -- <ordner> <b> <h> <ppp> <szene>` mit den Szenen `ablage-spur`, `ablage-neu`, `ablage-mixer`, `umsortieren`, `bildlauf`, `spurmenue`.

## Vertragsänderungen und Hinweise für andere Pakete

Alle Änderungen sind additiv. Nichts Bestehendes ist gebrochen, nichts umformatiert.

- **Neue Tasten** `tasten::Taste`: `Ausschneiden` (Strg+X), `ZoomSenkrechtRein`/`ZoomSenkrechtRaus` (Strg+↑/↓), `ZoomAuswahl` (Z), `SpurDuplizieren` (Strg+D). Dazu `tasten::Weiche` und `tasten::weiche`. `tasten::text` zeigt Pfeile als „↑ ↓ ← →“. Paket E nimmt die Zeilen beim Zusammenführen in die Tabelle Aktion → Taste auf.
- `Aktion::SpurDuplizieren { spur, mit_clips }`.
- `spurkopf::spurkopf_mit_griff` ist neu; `spurkopf` bleibt und ruft sie auf.
- `widgets::bildlaufleiste`, `widgets::Richtung`, `widgets::BILDLAUF_B`, `griff_lage`, `griff_zu_versatz`: Schnittstelle für Paket P.
- `Arrangement`, neu öffentlich: `mitlaufen`, `v_zoom_setzen`, `zoom_auf_auswahl`, `kopf_lage`, `bildlauf_lage`, `V_ZOOM_MIN/MAX`.
- **Für Paket K und G (Arrangement):** Die Spurfläche (`spuren_rect`) ist rechts und unten um 10 Punkte schmaler (Bildlaufleisten); die Spurköpfe enden auf derselben Höhe. Die Ablage aus der Leiste ist aus `spuren()` in die eigene Methode `ablage_leiste()` gezogen. Die Rasterzeichnung und die Clip-Griffe habe ich nicht angefasst.
- **Für Paket R (Mixer, Geräte):** In `mixer.rs` und `geraete.rs` sind nur die DnD-Zeilen auf `spuren::plugin_hover/plugin_release` umgestellt, dazu in `mixer()` die Lage `neu_x` und ein Aufruf `spuren::mixer_ablage`. Ein Instrument, das auf einen Insert oder in die Geräte-Kette fällt, ersetzt das vorhandene Instrument dort nicht, anders als im Arrangement. Das gehört zu R, sollte aber gleich sein.
- **Für Paket P:** `Pianoroll::taste` bekommt bei Editor-Fokus jetzt auch `ZoomAuswahl`, `ZoomSenkrechtRein/Raus` und `Ausschneiden`. Kopieren/Einfügen der Noten kommt dank des Fehlers 1 jetzt auch in der echten App an.
- **Bauen im Worktree:** `third_party/` fehlt; `OSYNTH_THIRD_PARTY` auf die Hauptkopie setzen.

## Offen

- Mehrfachauswahl von Spuren gibt es nicht. Umsortieren und Duplizieren wirken auf eine Spur.
- „Mitlaufen“ übersteht keinen Neustart des Programms. Einen Speicher für Fensterzustände hat OSYNTH noch nicht (eframe läuft ohne `persistence`). Sinnvoll wäre die Einstellungsdatei von Paket E.
- Logic schaltet „Mitlaufen“ vorübergehend ab, wenn man während der Wiedergabe selbst scrollt. Das ist nicht gebaut.
- Die Pianoroll-Seite von Z, Strg+↑/↓ und Strg+X baut Paket P.

## Fragen an Steven (gebaut ist jeweils der Logic-nahe Vorschlag, leicht zu ändern)

1. **„Mitlaufen“-Knopf:** als Textknopf „Mitlaufen“ hinter „Raster“ in der Arrangement-Werkzeugleiste, standardmäßig an. Logic hat dafür ein kleines Symbol (Catch). Lieber ein Symbol, oder ein Kürzel dazu? Logic ohne Standardkürzel; Vorschlag: so lassen.
2. **Name einer Spur, die beim Ablegen eines Plugins entsteht:** „MIDI 2“ / „Audio 3“ wie beim „+“. Ableton benennt die Spur nach dem Gerät („Serum 2“). Im Spurkopf steht das Instrument ohnehin neben dem Namen. Vorschlag: so lassen.
3. **Name der duplizierten Spur:** „Bass (Kopie)“, „Bass (Kopie 2)“. Logic übernimmt den Namen unverändert. Vorschlag: „(Kopie)“, damit man die Spuren im Mixer auseinanderhält.
4. **R bei der Kopie:** nicht übernommen, damit nicht doppelt aufgenommen wird. Einverstanden?
5. **Ablage im Mixer:** Weil der Master direkt an den Kanälen sitzt, gilt die Fläche rechts vom Master (mit Lautheit und Ausgangsschutz) als „leerer Bereich“. Während des Ziehens wird sie abgedeckt. Die neue Spur erscheint hinter der letzten Spur, vor den Bussen (Logic). Passt das so?
6. **Sample auf den Spurkopf:** landet am Startmarker. Logic legt am Playhead ab; bei uns ist das im Stillstand dasselbe.
7. **Z zoomt waagrecht und senkrecht** (Logic). Nur waagrecht wäre die Alternative.
8. **Bildlaufleisten immer sichtbar** als schmaler Streifen. macOS/Logic blendet sie aus, wenn nicht gescrollt wird. Vorschlag: sichtbar lassen, weil man sie so auch ohne Trackpad findet.
9. **Kopieren legt einen Hinweistext in die System-Zwischenablage** („OSYNTH: 2 Clips“), damit Strg+V unter Wayland sicher ankommt. Logic legt Regionen ebenfalls in die Zwischenablage, aber in einem eigenen Format. Das gleiche ginge hier nur mit einer zusätzlichen Zwischenablage-Bibliothek.

## Testschritte für Steven von Hand

Leise anfangen: Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist standardmäßig an.

```sh
cd <worktree> && OSYNTH_THIRD_PARTY=~/projects/daw/third_party cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth
```

1. **Plugin ablegen:** In der Leiste links „Plugins“ öffnen, Serum 2 unter die letzte Spur ziehen. Beim Ziehen steht dort „Neue MIDI-Spur mit Serum 2“; nach dem Loslassen ist die Spur mit Serum da. Einen Effekt (Dragonfly) auf einen Spurkopf ziehen: Er landet in der Kette dieser Spur. Serum über eine Audiospur ziehen: Der Rahmen ist grau.
2. **Mixer:** Mit X den Mixer öffnen und einen Effekt rechts neben die Kanäle ziehen: Eine neue Audiospur erscheint. Einen Effekt auf einen leeren Insert ziehen: Er landet dort (das ging vorher nicht).
3. **Umsortieren:** Eine Spur am Namen im Spurkopf nach unten ziehen; die Bernsteinlinie zeigt das Ziel. Danach Strg+Z. Gegenprobe: Fader und Pan im Spurkopf ziehen sich normal, der untere Rand ändert die Höhe.
4. **Duplizieren:** In Serum ein Preset wählen, die Spur auswählen, Strg+D. Die Kopie „… (Kopie)“ hat dasselbe Preset. Rechtsklick auf den Spurkopf, „Spur mit Clips duplizieren“.
5. **Ausschneiden:** Einen Clip anklicken, Strg+X, dann Strg+V (fügt am Playhead ein) und Strg+Z. Bitte auch Strg+C/Strg+V prüfen; das ging in der echten App bisher nicht.
6. **Zoom:** Strg+↑/↓ zoomt senkrecht. Einen Clip wählen und Z drücken: Er füllt das Bild. Nochmal Z: zurück. Ohne Auswahl (Esc) zeigt Z das ganze Projekt.
7. **Bildlauf und Mitlaufen:** Hineinzoomen, die Leisten unten und rechts ziehen. Abspielen: Die Ansicht folgt dem Playhead. „Mitlaufen“ ausschalten: Die Ansicht bleibt stehen. Bitte auf beiden Monitoren schauen, ob die Leisten scharf sind.
8. **Pianoroll-Fokus:** Einen MIDI-Clip doppelklicken und in die Pianoroll klicken. Z und Strg+↑/↓ verändern dann das Arrangement nicht; die Pianoroll-Seite baut Paket P.
