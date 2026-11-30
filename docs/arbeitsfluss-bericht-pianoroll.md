# Arbeitsfluss, Paket P (Pianoroll): Bericht

Stand 30.11.2026. Branch `feat/osy-13-pianoroll`, letzter Code-Commit `daadf55` (dieser Bericht kommt als eigener Commit dazu). Nicht nach main gemergt.

## Kurz

Alle fünf Issues des Pakets sind fertig, auch OSY-13: Stevens Entscheidung D („A mit Balken“) stand schon in der Hauptkopie des Plans. `cargo test -p osynth` ist grün.

## Was fertig ist

### OSY-15 Noten an der linken Kante kürzen
- Ziehen an der linken Notenkante verschiebt den Anfang, das Ende bleibt stehen. Die Griffzone ist so breit wie rechts (ein Drittel der Note, höchstens 6 Punkte), mit demselben Mauszeiger.
- Mit Raster, Strg zieht frei. Bei Mehrfachauswahl wandern alle Anfänge um denselben Betrag. Jede Note behält mindestens ein Rasterfeld (eine kürzere Note bleibt so lang, wie sie war) und rutscht nicht vor den Clipanfang.
- Rückgängig über den bestehenden Verlauf: ein Ziehen ergibt einen Schritt.
- Rechnung: `bearbeiten::noten_anfang_ziehen`.

### OSY-14 Quantisieren mit Stärke, Swing und Notenenden
- Rechnung in `bearbeiten.rs`: `Quantisierung { schritt, staerke, swing, enden }`, `rasterpunkt`, `noten_quantisieren_mit`. Die alte Funktion `noten_quantisieren` ruft jetzt die neue auf (100 %, gerade).
- Swing wie Logics Q-Swing: 50 % ist gerade, 66,7 % ein Triolen-Swing, 75 % punktiert. Jeder zweite Rasterpunkt eines Paares rückt nach hinten. Bei Triolen-Rastern gibt es keinen Swing; die Leiste zeigt dann „–“.
- Mit „Notenenden“ rückt auch das Ende auf das Raster. Fielen Anfang und Ende auf denselben Punkt, wird die Note einen Rasterschritt lang.
- Bedienung (F zeigt nur den Knopf): Rechts neben „Quantisieren“ sitzt ein kleiner Pfeil. Er öffnet ein flaches Aufklappfeld mit Raster („Editor“ = Raster der Pianoroll, 1/4 … 1/16 T), Stärke, Swing, „Notenenden“ und „Anwenden“. Q und ein Klick auf „Quantisieren“ nehmen die zuletzt gewählten Werte; der Tooltip am Knopf nennt sie. Ohne Auswahl wird der ganze Clip quantisiert (wie bisher).
- Der Code steht in `pianoroll.rs` als `QuantWerte`, `quant_feld` und `wertleiste`, getrennt vom Rest und leicht zu ändern.

### OSY-7 Strg+X und OSY-3 Zoom und Bildlauf (Pianoroll-Teil, Entscheidung 27)
- **Strg+X** schneidet die gewählten Noten aus; Strg+V fügt sie am Playhead ein wie bisher. Ohne Auswahl passiert nichts.
- **Strg+↓** macht die Zeilen höher, **Strg+↑** flacher (Logic: Cmd+↓ zoomt senkrecht hinein). Die Mitte bleibt stehen. Strg+Umschalt+Mausrad geht weiter.
- **Z** zoomt auf die gewählten Noten, waagrecht und senkrecht (zwei Zeilen Luft). Ohne Auswahl zoomt Z auf den ganzen Clip und alle seine Noten.
- **Bildlaufleisten** unter den Noten (waagrecht) und rechts daneben (senkrecht): schlank (10 Punkte), flach, 1-px-Linien über `malen`/`theme::snap`. Den Griff zieht man, ein Klick daneben blättert eine Seite weiter (wie Logic). Waagrecht reicht der Bereich bis zwei Takte hinter den Clip, senkrecht über alle 128 Töne.
- **Folgen des Playheads:** eigenes Feld `Pianoroll::folgen` (Standard an, das bisherige Verhalten). Knopf und gemeinsamer Zustand kommen von Paket S.

### OSY-13 Anschlag-Spur (Entscheidung D, „A mit Balken“)
- Logik in einem eigenen Modul `anschlagspur.rs`, ohne Zeichnung, mit Unit-Tests:
  - Lage der Balken und Umrechnung y ↔ Anschlag (1…127)
  - Treffer: Bei gleichzeitigen Noten gewinnt die nächste Spitze, bei Gleichstand die gewählte Note.
  - Balken ziehen: Die Auswahl ändert sich relativ, jede Note wird für sich begrenzt, über viele Bilder addiert sich nichts auf.
  - Linie über mehrere Noten: Akkordnoten bekommen denselben Wert, rückwärts gezogen gibt es dasselbe Ergebnis.
- In der Pianoroll:
  - Der Bereich liegt unter den Noten. Der Knopf „Anschlag“ in der Editor-Leiste blendet ihn ein und aus (Standard an); der Bereich nimmt dann den Platz der Notenfläche.
  - Die Höhe lässt sich am Trenner mit Griff ziehen. Die Standardhöhe ist ein Fünftel des Editors (höchstens 120 Punkte); bei 2259 × 1271 entspricht das dem Entwurf.
  - Skala 127/64/1 links, wo sonst die Klaviatur steht.
  - Balken in Notenbreite in der Clip-Farbe mit hellerer Oberkante; gewählte Noten sind heller.
  - Zeiger: Ein Balken wird gezogen (wählt die Note, Umschalt ergänzt die Auswahl), ein Tooltip zeigt den Wert.
  - Stift: Eine Linie über mehrere Noten zeichnen, mit bernsteinfarbener Vorschau; ein Klick setzt einen einzelnen Balken. Die Linie rastet an den Balken unter dem Zeiger ein.
- Der Knopf „Anschlag“ zeigt klein den Anschlag der Auswahl. Senkrechtes Ziehen am Knopf ändert ihn weiter, wie bisher (siehe Fragen).

## Wie getestet

Fremdquellen: Der Worktree hat kein `third_party/`. Gebaut habe ich mit `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party` (nur gelesen).

```sh
OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo test -p osynth
```

Ergebnis: alles grün. 74 Unit-Tests in der Bibliothek (neu: 4 fürs Quantisieren, 1 linke Kante, 5 Anschlag-Spur, 1 Bildlaufleiste), Bedienung 12, Bedienung C2 3, Startmarker 1, Etappe 1 1, Aufnahme 1 und neu `tests/pianoroll_arbeitsfluss.rs` mit 8 Bedientests. Die Bedientests laufen in der echten App (Engine ohne Audio-Gerät, nie hörbar). Spur, Clip und Noten entstehen dort über die Oberfläche: Stift im Arrangement, Doppelklick, Stift in der Pianoroll.

| Test | prüft |
|---|---|
| `linke_kante_kuerzt_mit_raster_und_mehrfachauswahl` | OSY-15: Raster, Mehrfachauswahl relativ, Mindestlänge, Strg frei, Rückgängig |
| `quantisieren_aufklappfeld_und_q_mit_letzten_werten` | OSY-14: Feld öffnen, 1/8, Stärke 50 %, Swing, Enden, Anwenden; Rückgängig; Q nimmt dieselben Werte |
| `strg_x_schneidet_aus_und_strg_v_fuegt_ein` | OSY-7: ausschneiden, ohne Auswahl nichts, einfügen, Rückgängig |
| `zoom_senkrecht_und_auf_auswahl` | OSY-3: Strg+↓/↑, kein Transponieren, Z mit und ohne Auswahl |
| `bildlaufleisten_verschieben_den_ausschnitt` | OSY-3: Griff ziehen, seitenweise blättern |
| `anschlag_spur_ein_aus_und_trenner` | OSY-13: Standard an, Trenner, Knopf blendet aus und ein |
| `anschlag_balken_ziehen_relativ_mit_akkord` | OSY-13: Einzelnote, Auswahl relativ mit Akkord, Rückgängig |
| `anschlag_linie_mit_dem_stift` | OSY-13: Linie über Akkord und Einzelnoten, Note außerhalb bleibt, Klick setzt Balken |

Hinweis für Bedientests: Klicks im Test brauchen etwa 0,2 s Abstand, sonst zählt egui sie als Doppel- oder Dreifachklick. Der Helfer im Test wartet deshalb nach jedem Klick 12 Bilder bei 1/60 s.

## Bilder

Über `ansicht` mit den neuen Szenen `pianoroll` (Bassfigur über vier Takte, Anschläge mit dem Stift gezeichnet, drei Noten gewählt) und `pianoroll-quantisieren` (dazu das Aufklappfeld offen):

- `docs/bilder/arbeitsfluss/pianoroll/pianoroll-2259x1271@1.7.png`
- `docs/bilder/arbeitsfluss/pianoroll/pianoroll-1920x1080@1.png`
- `docs/bilder/arbeitsfluss/pianoroll/pianoroll-quantisieren-2259x1271@1.7.png`
- `docs/bilder/arbeitsfluss/pianoroll/pianoroll-quantisieren-1920x1080@1.png`

```sh
cargo run --release -p osynth --example ansicht -- <ordner> 2259 1271 1.7 pianoroll
cargo run --release -p osynth --example ansicht -- <ordner> 1920 1080 1.0 pianoroll-quantisieren
```

## Offen und Hinweise zum Zusammenführen

- **Kürzel (Paket S):** `tasten.rs` habe ich nicht angefasst. Die Pianoroll bietet `pianoroll::RollKuerzel` (Ausschneiden, ZoomSenkrechtRein, ZoomSenkrechtRaus, ZoomAufAuswahl) und `Pianoroll::kuerzel(k, &mut Projekt)` an. Bis S die Tasten in seine Tabelle aufnimmt, holt `pianoroll::kuerzel_abholen` sie selbst ab (Tabelle `ROLL_KUERZEL`). Das passiert nur mit Editor-Fokus, über die neue kleine Funktion `App::roll_kuerzel` in `app.rs`, aufgerufen am Anfang von `App::tasten`. Nimmt S Strg+X, Strg+↑/↓ und Z in `KUERZEL` auf, ruft er bei Editor-Fokus `roll.kuerzel(…)` auf; dann können `roll_kuerzel` und `kuerzel_abholen` entfallen.
- **Bildlaufleiste:** Übergangsmodul `bildlauf.rs` mit `bildlaufleiste(ui, rect, id, Richtung, inhalt: (anfang, ende), sichtbar: (anfang, länge)) -> Option<neuer_anfang>` und den reinen Rechnungen `griff` und `versatz`. Beim Zusammenführen durch die Leiste aus `widgets.rs` ersetzen: zwei Aufrufe in `Pianoroll::zeichnen`, dazu die Konstante `bildlauf::DICKE`.
- **Folgen:** `Pianoroll::folgen` mit dem Zustand von Paket S verbinden.
- **Raster (Paket G):** `editor_raster` habe ich nicht verändert. Die Anschlag-Spur ruft es zusätzlich für ihre senkrechten Linien auf. Ändert G die Rasterzeichnung, gilt das für beide Stellen.
- **Vorführung:** `examples/vorfuehrung.rs` sucht Tooltips wie „Stift: Noten zeichnen“; die habe ich gelassen. Die Notenfläche ist aber jetzt um die Anschlag-Spur und die Leisten kleiner. Liegen dort Töne außerhalb des sichtbaren Bereichs, trifft ein Zug das Lineal. Beim nächsten Video-Lauf einmal prüfen, notfalls vorher Strg+↑ drücken wie in der Szene `pianoroll`.
- **Esc** schließt das Aufklappfeld „Quantisieren“ nicht, weil `tasten.rs` Esc als „Abbrechen“ abholt, bevor das Feld es sieht. Ein Klick daneben schließt es.

## Vertragsänderungen

Nur Erweiterungen, nichts gebrochen:

- `bearbeiten`: neu `Quantisierung`, `rasterpunkt`, `noten_quantisieren_mit`, `noten_anfang_ziehen`. `noten_quantisieren` hat dieselbe Signatur.
- `pianoroll`:
  - neue öffentliche Felder `quant`, `folgen`, `anschlag_an`, `anschlag_h`
  - neue Funktionen `quantisieren`, `kuerzel`, `zoom_senkrecht`, `zoom_auf_auswahl`, `anschlagspur()`
  - neue Typen `QuantWerte`, `RollKuerzel`, `ROLL_KUERZEL`, `kuerzel_abholen`
  - neue Konstanten `ZEILE_MIN`, `ZEILE_MAX`, `ANSCHLAG_H`, `ANSCHLAG_MIN`, `TRENNER_H`
- Neue Module `bildlauf` und `anschlagspur` (`lib.rs`).
- `app.rs`: nur die private Funktion `roll_kuerzel` und ein Aufruf.
- `osynth-modell` unverändert.

## Fragen an Steven (mit Vorschlag)

1. **Aufklappfeld Quantisieren:** Die Werte wirken erst mit „Anwenden“, Q oder dem Knopf. Logic wendet eine Änderung im Inspektor sofort auf die gewählten Noten an. *Vorschlag: so lassen.* Man probiert Werte in Ruhe aus, und Q wiederholt sie.
2. **Pfeil getrennt vom Knopf:** Der Entwurf zur Anschlag-Spur zeigt „Quantisieren ⌄“ als einen Knopf. Gebaut sind zwei Teile: Links quantisiert, der Pfeil öffnet das Feld. *Vorschlag: getrennt lassen, sonst kostet jedes Quantisieren einen Klick mehr.*
3. **Swing 50–75 %** (Logic-Zählung, 50 = gerade), bei Triolen kein Swing. *Vorschlag: so lassen.* Alternative wäre Abletons 0–100 %.
4. **Knopf „Anschlag“:** Ein Klick blendet die Spur aus und ein, senkrechtes Ziehen am Knopf ändert weiter den Anschlag der Auswahl (bzw. für neue Noten); der Wert steht klein daneben. *Vorschlag: so lassen.* Alternative: nur Ein/Aus, Wert ganz weg.
5. **Linie in der Anschlag-Spur** wirkt auf alle Noten unter der Linie, auch wenn andere gewählt sind (Ableton). FL ändert nur die Auswahl. *Vorschlag: Ableton.*
6. **Zeiger im leeren Teil der Anschlag-Spur:** Ein Klick wählt ab, Linien gibt es nur mit dem Stift (so steht es in Entscheidung D). Ableton zeichnet auch mit Strg+Ziehen. *Vorschlag: Strg+Ziehen mit dem Zeiger zusätzlich erlauben.*
7. **Z** passt nur ein; ein zweites Z springt nicht zurück wie in Logic. *Vorschlag: zweites Z stellt den vorigen Ausschnitt wieder her.* Das wäre eine kleine Ergänzung, abzustimmen mit Paket S im Arrangement.
8. **Bildlaufleisten** stehen fest neben der Fläche statt sie zu überlagern, ein Klick neben den Griff blättert seitenweise. *Vorschlag: so lassen* (unter Linux üblich und immer greifbar).

## Testschritte für Steven von Hand

Ohren schützen: Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist an; Noten klingen beim Vorhören nur, wenn ein Instrument auf der Spur liegt.

1. `cargo build --release -p osynth -p osynth-plugin-worker`, dann `./target/release/osynth`.
2. MIDI-Spur anlegen, mit dem Stift einen Clip über zwei Takte zeichnen, doppelklicken. Unten ist die Anschlag-Spur zu sehen.
3. Mit dem Stift ein paar Noten zeichnen, Zeiger wählen. An der **linken Kante** einer Note ziehen: Der Anfang rastet ein, das Ende bleibt. Mit Strg geht es frei. Strg+Z nimmt es zurück.
4. Zwei Noten wählen (Umschalt), Strg+X: beide sind weg. Strg+V: Sie kommen am Playhead wieder.
5. **Strg+↓ / Strg+↑** ändern die Zeilenhöhe. Eine Note wählen und **Z** drücken: Sie füllt das Bild. Esc, Z: Der ganze Clip ist zu sehen.
6. Bildlaufleisten unten und rechts ziehen; neben den Griff klicken blättert eine Seite.
7. Noten absichtlich ungenau zeichnen (Raster „Aus“). Den Pfeil neben „Quantisieren“ öffnen: 1/8, Stärke 50 %, Swing etwa 60 %, „Notenenden“, Anwenden. Danach Strg+Z und Q: dasselbe Ergebnis.
8. In der Anschlag-Spur mit dem Zeiger an einem Balken ziehen; dann alle wählen (Strg+A) und erneut ziehen: Alle ändern sich gleich. Stift wählen und eine Linie quer über die Balken ziehen. Den Trenner nach oben ziehen; auf „Anschlag“ klicken blendet die Spur aus.
9. Mit Serum auf der Spur leise abspielen: Lauter gezogene Noten klingen lauter.
