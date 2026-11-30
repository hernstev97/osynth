# Arbeitsfluss, OSY-55 Flex Time: Bericht

Branch `feat/osy-55-flex` (vom Stand `906eaea`). Nicht nach main gemergt.

## Kurz

Audioclips haben jetzt Flex Time wie in Logic. Im Reiter „Editor“ schaltet der Knopf „Flex“ es für den Clip ein. Dann zeigt der Clip die erkannten Transienten als feine graue Linien. Ein Klick in die obere Hälfte an einer Transiente setzt dort einen Marker und Anker an die Nachbartransienten, ein Klick in die untere Hälfte setzt einen einzelnen Marker. Zieht man einen Marker, wandert der Schlag mit, die Bereiche bis zu den Nachbarmarkern werden gestreckt (orange) oder gestaucht (grün). Doppelklick entfernt einen Marker. Alles lässt sich rückgängig machen.

Die Engine rechnet das im Hintergrund in einem Zug, ohne Nähte. Bis der neue Stand fertig ist, spielt der bisherige weiter. Der Export ist bitgleich mit der Wiedergabe. Im Audio-Thread hat sich nichts geändert.

Das Werkzeug „Flex“ im Arrangement baut OSY-54. Der Zweig ist noch nicht auf main, deshalb steht unten genau, wo der Hauptagent die Funktion aufrufen muss.

## Was Flex Time kann

### Modell (`osynth-modell`)

- `AudioClip.flex: bool` und `AudioClip.flex_marker: Vec<FlexMarker { quelle_s, ziel_s }>`. Beide additiv mit `#[serde(default)]` und `skip_serializing_if`: Ein Projekt ohne Flex schreibt kein neues Feld, alte Projekte laden unverändert (Test `flex_feld_additiv`).
- `quelle_s` ist die Stelle im Original (Sekunden ab Sample-Anfang), `ziel_s` die Stelle im Clipinhalt (Sekunden, dieselbe Einheit wie `versatz_s`, also vor dem Dehnen aufs Projekttempo). Ein Marker mit `quelle_s == ziel_s` ist ein Anker.
- `FlexAbbildung` ist die Zeitabbildung dazu: stückweise linear, fester Punkt (0, 0) am Sample-Anfang, hinter dem letzten Marker Steigung 1. Unbrauchbare Marker (NaN, nicht steigend, dichter als 5 ms) fallen weg. `quelle()`, `ziel()` und `dehnung_bei()` nutzen Engine, Wellenform und Bedienung gemeinsam, es gibt also nur eine Wahrheit.
- Flex aus heißt: Die Marker bleiben gespeichert, wirken aber nicht (wie in Logic beim Abschalten).
- **Flex je Clip, nicht je Spur.** In Logic schaltet ein Menü je Spur Flex an und wählt zugleich den Modus. Bei OSYNTH sitzt der Modus (Rhythmisch/Tonal) seit M1 am Clip. An/aus gehört deshalb dorthin, wo der Modus steht: Spur-Flex mit Clip-Modus ergäbe zwei Schalter an zwei Orten für eine Sache. Der Audio-Editor zeigt ohnehin einen Clip. Siehe Frage 1.

### Versionsvergleich (`projektstand`)

Klartext je Clip: „Clip ‚Beat‘ auf ‚Drums‘: Flex an“, „… 3 Flex-Marker gesetzt“, „… 1 Flex-Marker verschoben“, „… 1 Flex-Marker entfernt“, „… Flex aus“. Marker haben keine IDs; derselbe Punkt im Original mit anderem Ziel gilt als verschoben.

### Transienten (`osynth-stretch/src/transienten.rs`)

- Spektraler Fluss wie im Beats-Modus des Durchstichs (FFT 1024, Hop 128). Die genaue Lage sucht die Erkennung auf der Energie der ersten Differenz: Anfang des steilsten Anstiegs über 1 ms, davor 0,5 ms Luft. Die erste Differenz wirkt als Hochpass. So zählt der Ausklang eines Kicks nicht als Anschlag; mit der rohen Energie lagen Hi-Hats unter einem Kick bis 9 ms daneben.
- Im Drum-Loop findet sie 28 Einsätze auf dem Sechzehntel-Raster. Kick und Snare liegen 0,5 bis 2 ms vor ihrer Sechzehntel. Leise Sechzehntel-Hats unter einem Ausklang liegen bis 4 ms danach, weil ihr Hochton-Anschlag später kommt. Die Eins bei 0 s ist der Sample-Anfang und hat keine eigene Transiente (wie in Logic).
- Die Oberfläche erkennt sie in einem Hintergrund-Thread, sobald ein Clip mit Flex zum ersten Mal sichtbar ist, und merkt sie sich je Sample-Inhalt (`flex::transienten`, liegt im egui-Speicher, braucht also kein neues Feld in `App`). Dekodiert wird mit `osynth_engine::sample_lesen`, genau wie für die Wiedergabe.

### Bedienung (`crates/osynth/src/flex.rs`)

Eine Funktion für Editor und Arrangement: `flex::bedienen(ui, koerper, &FlexDaten { clip, tempo, taktart, px_pro_schlag, raster, sample_pfad }) -> Option<Aenderung>`. Sie zeichnet und wertet die Maus aus; `Aenderung::anwenden(&mut AudioClip)` übernimmt das Ergebnis. Die Konstanten oben im Modul (`FANG_MARKER` 5 pt, `FANG_TRANSIENTE` 10 pt, Griffgröße, Farben) machen Änderungen leicht.

- **Obere Hälfte** nahe einer Transiente (10 pt): Marker an der Transiente, Anker an der vorigen und nächsten Transiente. Steht dazwischen schon ein Marker, kommt auf dieser Seite kein Anker dazu. Ohne Transiente in der Nähe wirkt die obere Hälfte wie die untere.
- **Untere Hälfte:** ein Marker an der Maus.
- Drücken und gleich ziehen legt an und zieht in einem Zug.
- **Ziehen** rastet auf das Raster ein (im Editor 1/16), Alt+Umschalt zieht frei (Entscheidung 31). Ein Marker bleibt 5 ms vor seinen Nachbarn stehen.
- **Randanker:** Hat der gezogene Marker links oder rechts keinen Nachbarn, setzt das erste Bewegen einen Anker an den Anfang bzw. das Ende des sichtbaren Clipinhalts. Das ist Logics Verhalten (der Regionsrand wirkt als Anker). Ohne ihn würde der ganze Rest des Samples mitwandern. Ein bloßer Klick setzt keinen Randanker.
- **Doppelklick** auf einen Marker entfernt ihn. Ein Doppelklick auf eine leere Stelle oben nimmt den gerade angelegten Marker samt seinen beiden Ankern wieder weg, es bleibt nichts zurück.
- **Beim Überfahren** zeigt eine Vorschau (helle Linien mit hohlem Griff), wo ein Klick Marker und Anker anlegen würde. Über einem Marker wird der Zeiger zum Doppelpfeil.
- **Zeichnung:** Transienten fein grau (kräftigere heller), Marker als helle 2-px-Linie mit Griff oben, der gezogene oder überfahrene Marker bernsteinfarben. Ein 3-px-Streifen am unteren Rand zeigt gestauchte Bereiche grün und gestreckte orange.
- **Loops:** Marker und Transienten erscheinen in jedem Durchgang; man kann in jedem ziehen.
- Die **Wellenform** im Arrangement und im Editor folgt den Markern (`wellenform_zeichnen` schlägt über `FlexAbbildung::quelle` nach, drei Zeilen in `arrangement.rs`).

### Audio-Editor (`audioeditor.rs`)

- Knopf „Flex“ in der Leiste links neben „Lautstärke“.
- Mit Flex an legt ein Klick in den Clip Marker an und setzt die Abspielposition nicht mehr (Logic verhält sich mit Flex im Editor genauso). Neben dem Clip springt ein Klick weiter.
- Neu: `AudioEditor.raster` (Standard 1/16, Einrasten an), `clip_rect()` und `letzte_flaeche` für Tests und Bilder.

### Klang und Engine

**Weg:** Rendern im Hintergrund in den bestehenden Zwischenspeicher, nicht in Echtzeit. Die Flex-Marker gehören zum Render-Schlüssel (`RenderSchluessel.flex`, Mikrosekunden). Der Audio-Thread spielt das fertige Sample genau wie bisher. Darum wirken Projekttempo, Halbtöne, Modus, Blenden, Clip-Lautstärke, Loops und `wiederholen` ohne Sonderweg mit Flex zusammen. `versatz_s` gilt im Clipinhalt, deshalb ändert Flex nie, wo ein gekürzter Clip beginnt. Während ein neuer Stand rendert, spielt die vorige Fassung desselben Samples weiter (der vorhandene Ersatz-Mechanismus). Der Export wartet wie bisher auf alle Renders und benutzt genau diese.

Gerechnet wird in einem Zug (`osynth-stretch/src/flex.rs`). Ein erster Gedanke war, jeden Bereich getrennt zu dehnen und an den Markern überzublenden. Das habe ich verworfen: Zwei getrennt gedehnte Fassungen haben an der Naht verschiedene Phasen, bei gehaltenen Tönen gäbe das ein kurzes Loch.

- **Rhythmisch (Signalsmith):** wechselnde Rate in Stücken zu 128 Frames. Damit Ausgang `o` die Stelle `g(o)` des Originals zeigt, steht der Lesekopf nach Ausgang `t` bei `g(t + outputLatency) + inputLatency`.
- **Tonal (Rubber Band R3):** derselbe Echtzeitbetrieb und dieselben Einstellungen wie beim gewöhnlichen Dehnen, der Faktor wird vor jedem Stück auf die Steigung der Abbildung gesetzt. R3 läuft dem Faktor um rund 1664 Frames (48 kHz) nach; der Wert ist mit dem Klick-Test gemessen (`vorhalt_messen`). Rubber Bands eigene Keyframe-Map im Offline-Betrieb lag im Klick-Test bis 17 ms daneben und kam deshalb nicht in Frage.
- Entscheidung 21 gilt unverändert: Rhythmisch mit Höherstimmen rechnet Rubber Band.
- Ohne wirksame Marker (Flex aus oder nur Anker) rendert die Engine genau wie vorher; bei Faktor 1 und 0 Halbtönen ist das bitgleich das Original.

## Wie es klingt (gemessen, nicht gehört)

- **Zielstelle, Klick-Test** (Klicks, Zeitfaktor 0,8 bis 1,25, −3 bis +4 Halbtöne): Bei gewöhnlichen Verschiebungen (60 bis 80 ms, Faktor 0,7 bis 1,3) landet jeder Klick höchstens 1,5 ms neben seiner Zielstelle, meist unter 1 ms. Bei starkem Stauchen (Faktor 0,48) sind es bis 4,2 ms (Signalsmith) bzw. 2,5 ms (Rubber Band). Der Stretcher verschmiert dort einen Schlag über seinen Block.
- **Drum-Loop in der Engine** (100 BPM, Loop von 120 BPM, Snare 30 ms nach hinten, zwei Loop-Durchgänge, −6 dB, Einblende): Die verschobene Snare liegt 1,2 ms (Rhythmisch) bzw. 0,8 ms (Tonal) neben ihrer Zielstelle. Gegenüber demselben Clip ohne Flex verschiebt Flex die kräftigen Schläge höchstens 1,2 bzw. 2,0 ms. Die Snare-Spitze liegt bei −7 dB zum Original (Clip −6 dB, der Rest ist das Dehnen).
- **Toleranzen:** 2 ms für Rhythmisch und 3 ms für Tonal bei kräftigen Schlägen, 4 ms für leise Hats unter einem Ausklang (die misst schon das gewöhnliche Dehnen nur auf etwa ±2,5 ms genau). Alles liegt unter der Schwelle, ab der zwei Schläge als „Flam“ hörbar werden (etwa 10 ms), und weit unter jedem Rasterschritt (1/64 bei 120 BPM = 31 ms).
- **Keine Lücken, kein Knacks:** Ein Sinus mit stark verschobenem Marker schwankt im Pegel höchstens ±0,04 dB (Signalsmith) bzw. ±0,54 dB (Rubber Band); kein Schritt zwischen zwei Samples ist größer als beim Original. Im Drum-Loop springt der Pegel zwischen zwei 1-ms-Fenstern um die Marker höchstens 3,2 dB stärker als im Original (Rubber Band schärft die Hi-Hat-Anschläge etwas). Ein Knacks im Ausklang bei −40 dB gäbe über 20 dB.
- Gehört habe ich nichts; alles lief offline.

## Wie getestet

`OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo test -p osynth -p osynth-engine -p osynth-stretch -p osynth-modell -p projektstand`: **alle grün**, 345 Tests bestanden, 0 fehlgeschlagen, 4 ignoriert (Messungen von Hand wie `vorhalt_messen` und `latenz_messen`).

Neue Tests:

| Bereich | Test | prüft |
|---|---|---|
| Modell | `flex_abbildung_hin_und_zurueck`, `flex_unsinn_faellt_weg`, `flex_aus_wirkt_nicht`, `flex_feld_additiv` | Zeitabbildung und Umkehrung, Unsinn im Modell, Flex aus, alte Projekte |
| projektstand | `klartext_flex` | Klartext an/aus, gesetzt, verschoben, entfernt |
| osynth-stretch | `tests/flex.rs`: `frame_abbildung`, `ohne_marker_wie_bisher`, `klicks_landen_an_der_zielstelle`, `drum_loop_marker_verschoben`, `keine_luecke_im_gehaltenen_ton`, `abbrechen`, `transienten_synthetisch`, `transienten_drum_loop` | Abbildung in Frames, bitgleich ohne Marker, Zielstelle (beide Verfahren, Tempo, Tonhöhe), Drum-Loop mit Einsatz- und Pegelprüfung, Sinus ohne Loch, Abbrechen, Transientenerkennung |
| osynth-stretch | `vorhalt_messen` (ignoriert, von Hand) | misst den Nachlauf von Rubber Band neu |
| Engine | `tests/flex.rs`: `verschobener_marker_spielt_an_der_zielstelle_und_export_ist_bitgleich` | Drum-Loop mit Tempo, Loop, Pegel, Blende in beiden Modi; jeder Schlag an seiner Zielstelle; Export Sample für Sample gleich der Wiedergabe |
| Engine | `flex_aus_und_anker_aendern_nichts`, `bisheriger_stand_spielt_waehrend_des_renderns` | Flex aus und reine Anker bitgleich; während des Renderns spielt der alte Stand |
| Engine | `echtzeit::flex_reserviert_nichts` | 3000 Blöcke mit Flex, Loop, Tempo, Blende, Pegel; Marker ändern sich, neue Renders werden getauscht, Flex aus und an, alles unter `assert_no_alloc`: 0 Reservierungen |
| osynth (Einheit) | `flex::tests` (3) | Lage im Clip, Randanker, Anlegen oben/unten |
| Bedienung | `tests/flex.rs` (4, simulierte Maus, Alt+Umschalt per `Event::ModifiersChanged`) | Schalter Flex; Klick oben setzt Marker plus Anker; Ziehen rastet auf 1/16; jeder Schritt rückgängig; unten ein Marker, frei gezogen mit Randankern; Grenze am Nachbarn; Doppelklick entfernt, auch frisch angelegte samt Ankern; ohne Flex keine Marker |

## Bilder

Neue Szenen im Beispiel `ansicht`: `flex` (Drum-Loop mit Flex, Snare 40 ms nach hinten, Maus in der oberen Hälfte zeigt die Vorschau) und `flex-ziehen` (der Snare-Marker wird auf die nächste Sechzehntel gezogen).

- `docs/bilder/arbeitsfluss/flex/flex-DP-2-2259x1271@1.7.png`
- `docs/bilder/arbeitsfluss/flex/flex-HDMI-A-1-1920x1080@1.0.png`
- `docs/bilder/arbeitsfluss/flex/flex-ziehen-DP-2-2259x1271@1.7.png`
- `docs/bilder/arbeitsfluss/flex/flex-ziehen-HDMI-A-1-1920x1080@1.0.png`

## Werkzeug „Flex“ im Arrangement (für den Hauptagenten)

`feat/osy-54-werkzeuge` ist noch nicht auf main (`git log main --oneline | grep OSY-54` ist leer). So wird der Eintrag beim Zusammenführen angeschlossen:

1. `crates/osynth/src/arrangement/werkzeuge.rs`, `Werkzeug::gesperrt()`: die Zeile `Werkzeug::Flex => Some("kommt gleich"),` streichen.
2. `geste_anfang`: `Werkzeug::Flex => None` bleibt so. Flex braucht keine Geste, weil `flex::arrangement_bedienen` selbst Drücken, Ziehen und Doppelklick auswertet.
3. Dort, wo das Arrangement die Audioclips zeichnet (nach Wellenform und Clipgriffen, damit die Flex-Fläche oben liegt), für jeden sichtbaren Audioclip, solange das wirksame Linksklick-Werkzeug `Werkzeug::Flex` ist:

   ```rust
   let d = crate::flex::FlexDaten {
       clip: &clip,                       // Kopie des Clips
       tempo: p.tempo,
       taktart: p.taktart,
       px_pro_schlag: self.achse.px_pro_schlag,
       raster: self.raster,               // Raster des Arrangements, Alt+Umschalt frei
       sample_pfad,                        // wie bei wellenform_zeichnen
   };
   // koerper = Clipkörper unter der Namenszeile (cr mit min.y + clipgriffe::kopf_h(cr))
   if let Some(a) = crate::flex::arrangement_bedienen(ui, koerper, &d)
       && let Some(ClipInhalt::Audio(x)) = b::clip_mut(p, &clip.id).map(|c| &mut c.inhalt)
   {
       a.anwenden(x); // schaltet Flex am Clip ein (Logic: das Flex-Werkzeug schaltet Flex ein)
   }
   ```

   Die Flex-Fläche registriert ihr `interact` nach der Spurfläche und bekommt dadurch Klicks im Clip zuerst. Mit Flex als Werkzeug wählt ein Klick in den Clip also nicht aus und verschiebt nicht. Das entspricht Logic.
4. Optional: Clips mit Flex an auch ohne Werkzeug mit `crate::flex::zeichnen(ui, koerper, &d)` zeigen (Logic: Flex-Ansicht). Das habe ich nicht entschieden, siehe Frage 4.

## Offen

- **Arrangement:** Der Werkzeug-Eintrag fehlt, bis OSY-54 zusammengeführt ist (siehe oben). Im Arrangement folgt die Wellenform den Markern schon jetzt.
- **Raster im Editor:** fest 1/16 ohne eigenen Magnet-Knopf (siehe Frage 3).
- **Rubber Band beim Ziehen:** Jeder neue Faktor bei „Tonal“ misst einmal die Restkorrektur (rund 0,3 s Rechenzeit, im Hintergrund). Während eines langen Ziehens hängt der hörbare Stand deshalb etwas hinterher; das Bild folgt sofort.
- **Genauigkeit bei starkem Stauchen:** bis 4,2 ms (siehe oben). Besser ginge es mit einem zweiten Durchgang, der die Lage misst und nachstellt; das kostet doppelte Rechenzeit.
- **Kein Logic-Flex-Zeiger:** egui hat kein eigenes Symbol; es erscheinen Fadenkreuz und Doppelpfeil.

## Vertragsänderungen

- **`osynth_modell::AudioClip` hat zwei neue Felder** (`flex`, `flex_marker`), additiv für Dateien. Literale gibt es im Bestand nur in `AudioClip::neu`; legt ein anderes Paket ein `AudioClip { … }`-Literal an, meldet der Compiler die fehlenden Felder.
- Neu in `osynth-modell`: `FlexMarker`, `FlexAbbildung`, `FLEX_MIN_ABSTAND_S`, `AudioClip::flex_abbildung/flex_quelle/flex_ziel`.
- Neu in `osynth-stretch`: `rendern_flex`, `rendern_flex_mit`, `FrameAbbildung`, `transienten`, `Transiente`, `EMPFINDLICHKEIT`; versteckt für Tests `einsatz_bei`, `rubberband_vorhalt`. `rendern` ist unverändert.
- Neu in `osynth-engine`: `sample_lesen(pfad)` (dekodiert wie für die Wiedergabe). Engine-intern: `RenderSchluessel.flex`.
- `osynth`: neues Modul `flex`; `AudioEditor` hat die Felder `raster` und `letzte_flaeche` und die Methode `clip_rect`; `App::audio_editor()` (für Vorschaubilder); `wellenform_zeichnen` in `arrangement.rs` beachtet Flex (drei Zeilen).

## Fragen an Steven

Version F zeigt Flex nicht. Gebaut ist jeweils die Logic-Lösung, leicht änderbar in `flex.rs` bzw. `audioeditor.rs`.

1. **Flex je Clip statt je Spur.** Logic schaltet Flex und den Modus je Spur. Bei uns sitzt der Modus am Clip, deshalb sitzt auch Flex an/aus am Clip. *Vorschlag: so lassen.* Alternative: ein Flex-Knopf im Spurkopf, der Flex für alle Audioclips der Spur schaltet.
2. **Farben:** gestauchte Bereiche grün, gestreckte orange als schmaler Streifen am unteren Cliprand, Transienten grau, Marker hell mit Griff. *Vorschlag: so lassen.* Logic färbt auf dieselbe Weise.
3. **Raster im Editor:** Flex-Marker rasten im Editor auf 1/16, Alt+Umschalt frei. Ein eigener Magnet-Knopf `[Magnet | 1/16 ⌄]` in der Editor-Leiste fehlt. *Vorschlag:* denselben Knopf wie in Arrangement und Pianoroll in die Leiste des Audio-Editors setzen (das wäre eine neue Stelle in der Leiste, deshalb habe ich es nicht selbst entschieden).
4. **Flex-Marker im Arrangement ohne Werkzeug:** Logic zeigt Marker nur in der Flex-Ansicht (Knopf in der Arrangement-Leiste). *Vorschlag:* Clips mit Flex an zeigen ihre Marker im Arrangement immer, Transienten nur mit dem Flex-Werkzeug. Bisher zeigt das Arrangement nur die gedehnte Wellenform.
5. **Randanker:** Fehlt beim Ziehen ein Nachbar, setzt OSYNTH sichtbare Anker an den Clipanfang bzw. das Clipende. Logic benutzt den Regionsrand als unsichtbaren Anker. *Vorschlag: so lassen*, weil man den Anker so sieht und auch ziehen kann.
6. **Klick in den Clip im Editor mit Flex an** legt Marker an und setzt die Abspielposition nicht mehr (Logic genauso). Die Abspielposition setzt man dann über das Lineal oder neben dem Clip. *Vorschlag: so lassen.*

## Testschritte für Steven von Hand (mit Ton: leise anfangen)

1. **Leise anfangen:** Systemlautstärke runter, Kopfhörer-Modus bleibt an. Dann `cargo build --release -p osynth -p osynth-plugin-worker && ./target/release/osynth`.
2. `material/drums_120bpm.wav` importieren, Doppelklick in den Clip: Der Reiter „Editor“ öffnet sich. Oben rechts in der Leiste „Flex“ anklicken: Nach einem Augenblick erscheinen feine graue Linien an jedem Schlag.
3. Mit der Maus in der oberen Hälfte über die Snare auf Schlag 2 fahren: Drei helle Vorschaulinien zeigen Marker und Anker. Klicken: Drei Marker stehen.
4. Den mittleren Marker eine Sechzehntel nach rechts ziehen: Er rastet ein, links erscheint ein oranger, rechts ein grüner Streifen, die Wellenform folgt. Leertaste: Die Snare kommt hörbar später, der Rest des Loops bleibt im Takt. Mit Alt+Umschalt lässt sich frei ziehen.
5. Strg+Z nimmt das Ziehen zurück, noch einmal Strg+Z die Marker.
6. In der unteren Hälfte klicken und ziehen: ein einzelner Marker, an Clipanfang und -ende erscheinen Anker.
7. Doppelklick auf einen Marker: Er verschwindet.
8. „Tonal“ wählen und abspielen: Die Verschiebung bleibt, der Klang wechselt auf Rubber Band. Projekttempo auf 100 stellen: Der Loop folgt, die Snare bleibt verschoben.
9. Den Clip oben rechts zu einem Loop aufziehen, −6 dB Lautstärke, Einblende: Jeder Durchgang hat die verschobene Snare.
10. Strg+B exportieren und anhören: Es klingt wie die Wiedergabe.
11. „Flex“ wieder ausschalten: Der Loop klingt wie vorher, die Marker bleiben gespeichert und kommen mit „Flex“ zurück.

## Für Flex Pitch später nötig

- **Tonhöhenerkennung** je Note (monophon, z. B. YIN oder pYIN) samt Notenanfang und -ende, im Hintergrund wie die Transienten. Daraus Notenblöcke für die Anzeige.
- **Modell:** je Clip eine Liste von Noten-Korrekturen (Bereich im Original, Halbtöne, Feinstimmung, Formant, Vibrato-Stärke, Übergänge), additiv wie `flex_marker`.
- **Engine:** Tonhöhe, die sich über die Zeit ändert. Rubber Band R3 kann im Echtzeitbetrieb die Tonhöhe je Stück setzen (wie hier den Faktor). Dafür braucht es denselben Nachlauf-Ausgleich und einen Klick- bzw. Sinus-Test für die Lage der Übergänge. Formanterhalt (Rubber Band `OptionFormantPreserved`) gehört dazu.
- **Bedienung:** eigene Ansicht mit Notenblöcken auf einer Tonhöhenachse wie Logics Flex Pitch, Werkzeug „Flex“ mit Modus-Unterscheidung.
- Der Render-Schlüssel bekommt die Korrekturen dazu; Wiedergabe, Ersatz während des Renderns und Export bleiben wie bei Flex Time.
