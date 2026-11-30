# Automation, Paket C (MIDI-Regler): Bericht

Stand 1.12.2026. Branch `feat/osy-24-midi-cc`, abgezweigt von `4789cf6`, letzter Code-Commit `c9bd0d7` (dieser Bericht kommt als eigener Commit dazu). Nicht nach main gemergt, nichts gepusht.

## Kurz

OSY-24 ist gebaut. MIDI-Clips tragen Controller, Pitchbend in 14 Bit und Kanal-Aftertouch. Die Aufnahme speichert sie mit den Noten, auch im Cycle. Die Wiedergabe schickt sie auf dem Sample ins Instrument, und nach Stop, Sprung, Cycle-Sprung, Loop-Grenze und Clip-Ende stehen sie richtig. Die Pianoroll zeigt und bearbeitet sie im Bereich unter den Noten. Der Versionsvergleich nennt Änderungen im Klartext.

Gemessen mit echtem Serum 2 (VST3, offline): Pitchbend ganz oben verschiebt den Ton von 220,04 Hz auf 246,99 Hz, das sind +2,00 Halbtöne. Mit Sustain klingt eine Note, die bei Schlag 1 endet, bis zum Pedal-Aus weiter (RMS 0,115 gegen 0,000 ohne Pedal).

Nicht geprüft habe ich drei Dinge: ein echtes Keyboard durch die echte App, die hörbare Wirkung bei einem yabridge-Instrument und den Klang mit den Ohren. Einzelheiten unter „Offen“.

Der gemeinsame Speicher zu den Plugin-Prozessen (`osynth-ipc`) ist **unverändert**. Die vorhandene Ereignisart „MIDI“ trägt schon alles, auch Pitchbend in 14 Bit. Paket A kann seine Ereignisart also anhängen, ohne dass sich hier etwas beißt.

## Was fertig ist (OSY-24)

### Modell

Neues Modul `crates/osynth-modell/src/midi_regler.rs`, in `lib.rs` nur `mod`, `pub use` und ein Feld.

- `MidiClip.regler: Vec<ReglerSpur>` mit `#[serde(default, skip_serializing_if = "Vec::is_empty")]`. Alte Projekte laden unverändert und bleiben beim Speichern bytegleich (Test `altes_projekt_bytegleich`).
- `ReglerSpur { art, kanal, punkte }`, `ReglerPunkt { zeit, wert }`, `ReglerArt::{Pitchbend, Cc(nr), Aftertouch}`. Zeiten in Schlägen ab Clip-Anfang wie bei Noten, Werte roh wie im MIDI-Strom: 0 … 127, Pitchbend 0 … 16383 mit Mitte 8192.
- Verlauf zwischen den Punkten: stetige Regler als gerade Linie, Schalter (Pedale, CC 64–69) als Stufe. Ein Sprung bei einem stetigen Regler sind zwei Punkte an derselben Stelle.
- Ruhewert: Pitchbend Mitte, Modulation, Pedale und Aftertouch 0, Expression 127 (wie „Reset All Controllers“). Alle anderen CCs haben keinen Ruhewert und bleiben stehen. Ein Filter, das über CC 74 offen steht, fährt beim Stop also nicht zu, und CC 7 dreht die Lautstärke nicht auf 0.

### Wiedergabe in der Engine

Neues Modul `crates/osynth-engine/src/regler.rs`. In `clips.rs`, `kern.rs` und `steuerung.rs` stehen nur einzelne Aufrufe.

- Der Audio-Thread fragt für jeden Regler den Sollwert an einer Stelle im Song ab und sendet nur, wenn er sich vom zuletzt gesendeten Wert unterscheidet. Der Sollwert hängt allein von der Stelle ab. Dadurch braucht „Chase“ keinen Sonderfall: Start mitten im Clip, Springen, Cycle-Sprung, Loop-Grenze eines Clips und Clip-Ende ergeben von selbst den richtigen Wert.
- Beim Stop gehen Regler mit Ruhewert dorthin zurück.
- Haltepedale werden bei jedem Sprung für ein Sample gelöst. Sonst klängen die Noten vom Ende des Cycles weiter, wenn das Pedal vor und hinter dem Sprung unten ist.
- Punkte und Clip-Grenzen fallen auf ihr Sample. Linien tastet die Engine auf einem festen Raster von 64 Samples der Zeitachse ab (1,3 ms bei 48 kHz), unabhängig von der Blockgröße. Wiedergabe und Export senden deshalb dieselben Ereignisse.
- Schläge und Samples rechnet das Modul nur über `Zeitachse::sample` und `Zeitachse::schlag` um, ohne eigene Tempo-Formel.
- Echtzeit: Die Liste wird nur gelesen, der Zustand hat feste Größe (64 Regler je Spur), der Ereignispuffer wächst nie. 96 der 256 Plätze je Block bleiben für Noten frei. Passt ein Zwischenwert einer Linie nicht mehr hinein, fällt er weg, und der nächste Block holt den Wert nach.

### Bis ins Plugin

- **VST3** (auch yabridge): wie schon in M1 über `IMidiMapping` auf Parameter, zeitgenau in der Parameter-Warteschlange. Daran habe ich nichts geändert, nur gemessen.
- **CLAP mit MIDI-Dialekt:** MIDI-Ereignisse wie bisher.
- **CLAP ohne MIDI-Dialekt** (neu, `crates/osynth-plugin-worker/src/clap_regler.rs`): Pitchbend wird zur Noten-Expression Tuning (±2 Halbtöne), Aftertouch zu Pressure, CC 1 zu Vibrato, CC 7 zu Volume, CC 10 zu Pan, CC 11 zu Expression, CC 74 zu Brightness. Ein Pedal kennt der CLAP-Dialekt nicht. Der Worker bildet es nach: Solange CC 64 unten ist, hält er Note-Offs zurück. Andere Controller haben dort keine Entsprechung und entfallen.

### Live und Aufnahme

- Live-MIDI erreichte das Instrument der gewählten Spur schon vorher mit allen Kanal-Nachrichten. Neu ist ein Test, der das auf dem Sample belegt.
- Aufnahme: Die Steuerung sammelt CC, Pitchbend und Aftertouch im selben Take wie die Noten, mit denselben Kanal- und Port-Filtern und demselben Latenzausgleich. `Ereignis::MidiAufgenommen` trägt sie im neuen Feld `regler`. Ein Take nur mit Reglern ergibt jetzt auch einen Clip.
- Stand ein stetiger Regler länger als eine Achtel-Zählzeit still und springt dann, setzt die Aufnahme kurz vor dem neuen Wert einen Haltepunkt. So wird aus dem Sprung keine lange Linie.
- Cycle (Entscheidung 12): Die Durchgänge landen in einem Clip. Bewegt ein späterer Durchgang denselben Regler, ersetzt er die älteren Werte in dem Bereich, den er überstreicht. Zwei übereinandergelegte Radbewegungen ergäben sonst ein Zickzack. Siehe Frage 4.

### Pianoroll

Neues Modul `crates/osynth/src/reglerspur.rs` (Rechnung, Zeichnung, Bedienung, Auswahlmenü). In `pianoroll.rs`, `bearbeiten.rs`, `arrangement/werkzeuge.rs` und `app.rs` stehen kleine Aufrufe.

- Der Knopf „Anschlag“ in der Editor-Leiste hat einen Pfeil bekommen, gebaut wie „Quantisieren ⌄“. Er öffnet die Auswahl: Anschlag, dann unter „Im Clip“ die Regler mit Punkten, dann die übrigen aus Pitchbend, Modulation, Sustain, Expression und Aftertouch, dann „Weitere CCs …“ mit allen Controllern 0–119. Der Knopf heißt wie der gewählte Bereich. Ein Klick darauf blendet den Bereich aus und ein, wie bisher.
- Stetige Regler: Punkte und Linien in der Clip-Farbe mit heller Fläche zur Grundlinie. Beim Pitchbend ist die Grundlinie die Mitte. Skala links: +8191 / 0 / −8192 bzw. 127 / 64 / 0.
- Sustain und die anderen Pedale: Blöcke von „an“ bis „aus“ im Stil der Anschlag-Balken, Skala „an“ / „aus“.
- Zeiger: Klick ins Leere setzt einen Punkt, Ziehen verschiebt die Auswahl, Umschalt-Klick wählt dazu, Ziehen im Leeren zieht ein Gummiband, Doppelklick löscht einen Punkt, Entf löscht die Auswahl. Alt+Umschalt hebt das Einrasten auf. Das ist die Bedienung, die der Plan für die Automation-Punkte von Paket A vorgibt.
- Stift: Klick setzt einen Punkt, Ziehen zeichnet frei mit einem Punkt je Rasterschritt und ersetzt, was im überstrichenen Bereich lag. Beim Sustain heißt oben entlangziehen „Pedal unten“.
- Ein Tooltip nennt beim Ziehen den Wert, z. B. „Pitchbend +2048“ oder „Sustain an“.
- Kopieren mit den Noten: Strg+C, Strg+X, Strg+V und Strg+R nehmen gewählte Punkte mit. Der Abstand zu den Noten bleibt. Strg+A wählt Noten und Punkte.
- Rückgängig über den bestehenden Verlauf: ein Ziehen ergibt einen Schritt.
- Teilen: Beide Teile klingen wie vorher. Der rechte beginnt mit dem Wert, der am Schnitt galt, eine Linie über den Schnitt endet links auf dem Schnitt.
- Am Anfang kürzen: Punkte vor dem neuen Anfang bleiben unsichtbar erhalten und bestimmen weiter den Anfangswert. Zieht man den Rand zurück, sind sie wieder da.
- Am Ende kürzen und Loop: braucht keinen eigenen Code. Die Engine setzt am Clip-Ende zurück und beginnt an jeder Loop-Grenze mit dem Inhalt neu.
- Kleben schreibt die Regler aus, wie sie gespielt wurden, samt Rücksprung am alten Clip-Ende. Teilen und wieder Kleben ergibt die ursprüngliche Linie.
- Quantisieren verschiebt nur Noten, die Regler bleiben stehen (wie in Logic).

### Versionsvergleich

Neues Modul `crates/projektstand/src/vergleich_regler.rs`. Beispiele aus dem Test:

- „Pitchbend neu in ‚Hook‘ (Lead): 3 Punkte“
- „Pitchbend: 2 Punkte neu und 1 geändert in ‚Hook‘ (Lead)“
- „Modulation (Kanal 2) neu in ‚Hook‘ (Lead): 1 Punkt“
- „Sustain gelöscht in ‚Hook‘ (Lead)“

### Test-Plugin

`crates/osynth-testplugin/src/regler.rs` bringt sechs kleine CLAP-Instrumente. Fünf geben den zuletzt empfangenen Wert als Gleichspannung aus (Pitchbend und Aftertouch, CC 1 und CC 64, CC 11 und CC 74, dazu zwei, die nur den CLAP-Dialekt anmelden). Das sechste ist ein Sinus-Synth mit Pitchbend ±2 Halbtöne, Sustain und Expression. Damit lässt sich jedes Ereignis auf das Sample nachmessen.

## Wie getestet

Fremdquellen: gebaut mit `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party` (nur gelesen). Alles offline, nichts war hörbar.

```sh
cargo build -p osynth -p osynth-plugin-worker
cargo test -p osynth -p osynth-engine -p osynth-modell -p projektstand -p osynth-ipc -p osynth-plugin-host -p osynth-plugin-worker -p osynth-testplugin
```

Ergebnis: 72 Testprogramme grün, 429 Tests bestanden, 2 übersprungen (die yabridge-Probe unten und der schon vorhandene JACK-Test). `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` ist leer.

| Befehl | Tests | prüft |
|---|---|---|
| `cargo test -p osynth-modell` | 17, davon 6 neu | Bytegleichheit alter Projekte, Rundlauf, MIDI-Bytes, Linie und Stufe, Ruhewerte |
| `cargo test -p osynth-engine --lib regler` | 10 | Sollwert, Raster, Chase, Loop, voller Puffer, Take |
| `cargo test -p osynth-engine --test midi_regler` | 11 | durch echte Plugin-Prozesse, siehe unten |
| `cargo test -p osynth-plugin-worker` | 2 | Noten-Expression und nachgebildetes Pedal |
| `cargo test -p osynth --lib reglerspur` | 7 | Teilen, Kürzen, Kleben, Punkte, Stift, Lage, Kopieren |
| `cargo test -p osynth --test midi_regler` | 7 | Bedienung durch die echte App, Neu-Öffnen |
| `cargo test -p projektstand --test m1` | 16, davon 1 neu | Klartext |

### Engine durch echte Plugin-Prozesse (`crates/osynth-engine/tests/midi_regler.rs`)

| Test | Ergebnis |
|---|---|
| `schalter_und_linie_kommen_auf_dem_sample_an` | Sustain an bei Sample 36000 und aus bei 54000, genau. Modulation als Linie: jedes Sample hat den Wert des letzten Rasterpunkts. Blockgrößen 100, 256, 1000 und 4096 geben bitgleiche Ausgabe. |
| `pitchbend_in_voller_aufloesung_und_aftertouch` | 16383, 8193 (ein Schritt über der Mitte) und 0 kommen genau an. Am Clip-Ende steht der Pitchbend in der Mitte. |
| `chase_nach_sprung_start_und_stop` | Start mitten im Clip, Sprung zurück, Sprung auf eine Linie, Stop: Das erste Sample danach hat den Wert, der dort gilt. CC 74 bleibt beim Stop stehen, Expression geht auf 127. |
| `cycle_sprung_und_loop_grenze` | Nach jedem Cycle-Sprung wie am Anfang, auch wenn der Sprung mitten im Block liegt. Pedal über den ganzen Cycle: am Sprung ein Sample gelöst. Loop eines Clips: an jeder Grenze neu. |
| `synth_tonhoehe_sustain_und_expression` | 440,00 Hz ohne und 466,16 Hz mit einem Halbton Bend, jeweils auf 0,05 Hz. Pedal hält die Note bis zum Loslassen. Expression 64 senkt den Pegel auf 64/127. |
| `clap_dialekt_bekommt_noten_expression_und_nachgebildetes_pedal` | Plugin ohne MIDI-Dialekt bekommt Tuning, Pressure und Vibrato. Zwei Noten klingen bis zum Pedal-Aus. |
| `live_und_aufnahme_speichern_regler_mit_den_noten` | Live gespielt schaltet das Instrument auf dem Sample. Fünf Regler landen mit den Noten an der gespielten Stelle im Take. Der Clip spielt das Pedal auf demselben Sample wieder ab. |
| `cycle_aufnahme_fuehrt_regler_zusammen` | Zwei Durchgänge, ein Clip. Der zweite ersetzt das Rad nur dort, wo er es bewegt hat. |
| `keine_reservierung_im_audio_thread` | 2000 Blöcke mit Cycle, Springen, Stop und Start unter `assert_no_alloc`: 0 Reservierungen. |
| `export_wie_wiedergabe_und_nach_neu_oeffnen` | Wiedergabe in 256er-Blöcken gegen WAV-Export: Abweichung 0,0. Nach JSON-Rundlauf derselbe Export. Gegenprobe ohne Regler klingt anders. |
| `serum_vst3_pitchbend_verschiebt_die_tonhoehe` | Echtes Serum 2: 220,04 Hz → 246,99 Hz (+2,00 Halbtöne). Start bei Schlag 5 hinter dem Pitchbend-Punkt: Die Note bei Schlag 6 klingt mit 247,00 Hz, obwohl der Punkt nie abgespielt wurde. Sustain: RMS 0,115 mit Pedal, 0,000 ohne, 0,000 nach dem Loslassen. |

Von Hand, weil Wine starten muss:

```sh
cargo test -p osynth-engine --test midi_regler yabridge -- --ignored --nocapture
```

Kontakt 8 über yabridge: Der Export mit Pitchbend, Modulation, Sustain und Aftertouch lief in 11,9 s durch, das Plugin blieb am Leben. Ohne geladenes Kontakt-Instrument klingt nichts (RMS 0). Das belegt nur, dass die Ereignisse dort nichts brechen.

### Bedientests durch die echte App (`crates/osynth/tests/midi_regler.rs`)

Engine ohne Audio-Gerät. Spur, Clip und Noten entstehen über die Oberfläche.

| Test | prüft |
|---|---|
| `bereich_umschalten_ueber_das_aufklappfeld` | Auswahl öffnen, Pitchbend wählen, Knopf heißt um, Bereich aus und ein, vorhandene Regler stehen oben, „Weitere CCs …“, zurück zum Anschlag |
| `punkte_mit_der_maus_setzen_ziehen_loeschen` | Klick setzt (eingerastet), Ziehen, Überholen eines Nachbarn, Strg+Z je Ziehen, Umschalt-Klick und gemeinsames Ziehen, Doppelklick, Entf, Gummiband, Alt+Umschalt frei |
| `pitchbend_um_die_mitte_und_sustain_als_schalter` | 16383 oben, 0 unten, Mitte; Sustain wird an oder aus |
| `stift_zeichnet_linie_und_pedal` | Linie mit einem Punkt je Sechzehntel, ersetzt alte Punkte, ein Schritt im Verlauf; Pedal ziehen |
| `kopieren_ausschneiden_und_duplizieren_mit_den_noten` | Strg+C/V mit Note und Punkten, Strg+X nur Punkte, Strg+R, Klick auf eine Note hebt die Punkt-Auswahl auf, Q lässt die Regler stehen |
| `teilen_kleben_und_aufnahme_behalten_die_regler` | `clip_teilen`, `kleben`, `anfang_setzen` hin und zurück, Übernahme der Aufnahme |
| `speichern_neu_oeffnen_und_export_klingen_gleich` | Sitzung sichern, schließen, neu öffnen: Projekt gleich, WAV-Export bitgleich; Gegenprobe ohne Regler |

## Bilder

Über das Beispiel `ansicht`, vier neue Szenen, je auf DP-2 (2259 × 1271, ppp 1,7) und HDMI-A-1 (1920 × 1080, ppp 1,0). Ich habe sie mir angesehen. Linien, Punkte und Schrift sind auf beiden scharf. Nachgebessert habe ich die Breite des Aufklappfelds, es war zuerst 600 Punkte breit.

- `docs/bilder/automation-steps/midi-regler/regler-pitchbend-2259x1271@1.7.png`, `…-1920x1080@1.png`: Punkte und Linien, zwei Punkte gewählt
- `…/regler-modulation-…png`: mit dem Stift in einem Zug gezeichnet
- `…/regler-sustain-…png`: Pedal als Blöcke
- `…/regler-menue-…png`: Auswahl offen, „Im Clip“ zuerst

```sh
cargo run --release -p osynth --example ansicht -- <ordner> 2259 1271 1.7 regler-pitchbend
```

## Offen

1. **Echtes Keyboard durch die echte App: nicht geprüft.** Die Engine ohne Audio-Gerät hat keinen MIDI-Eingang. Belegt ist der Weg ab dem Kern (MIDI-Ereignisse im Prüfstand eingespeist) und die Übernahme des Takes in der App (`midi_aufnahme_uebernehmen`). Der JACK-Teil davor ist unverändert.
2. **yabridge: Wirkung nicht gemessen.** Kontakt 8 läuft mit den Ereignissen durch, klingt ohne Instrument aber nicht. Der Weg ist derselbe VST3-Code wie bei Serum 2.
3. **Andere VST3-Plugins als Serum 2: nicht geprüft.** Plugins, die `IMidiMapping` nicht anbieten, bekommen keine Regler. Das war schon in M1 so.
4. **Modulation an Serum 2: nicht gemessen.** Im Init-Preset bewirkt das Rad nichts Hörbares. Pitchbend und Sustain sind gemessen und nehmen denselben Weg.
5. **Klang mit den Ohren: nicht geprüft**, nur Messwerte.
6. **Reservierungen im Audio-Thread des Workers** für den neuen CLAP-Weg ohne MIDI-Dialekt: nicht gemessen. Der Code arbeitet mit festen Feldern. Der Zähler im gemeinsamen Speicher ist aus Integrationstests der Engine nicht erreichbar.
7. **Plugin-Absturz während der Wiedergabe:** Das neu gestartete Plugin kennt den Stand der Regler erst wieder, wenn sich einer ändert oder der Transport springt. Eine Auffrischung nach dem Neustart wäre ein kleines Folge-Issue.
8. **Mehrere MIDI-Kanäle in einem Clip:** Engine, Aufnahme und Vergleich führen Regler je Kanal. Der Editor zeigt je Regler nur die Spur mit dem kleinsten Kanal.
9. **Poly-Aftertouch und Programmwechsel** speichert die Aufnahme nicht. Der Auftrag nennt Kanal-Aftertouch. Live gehen beide weiter durch.
10. **Noten werden nicht „gechaset“.** Eine Note, die vor der Startstelle beginnt, klingt nach einem Sprung nicht. Das war schon so und gehört nicht zu OSY-24.
11. **Regler im Clip im Arrangement** sind nicht zu sehen, siehe Frage 8.

## Vertragsänderungen

- **`osynth-modell`:** `MidiClip` hat das neue Feld `regler`. Wer `MidiClip { noten }` schreibt, braucht `..Default::default()`. Alle Stellen im Repo sind angepasst. Neuer Code der anderen Pakete, der `MidiClip { noten: … }` ohne Rest schreibt, bricht nach dem Zusammenführen mit einer eindeutigen Fehlermeldung. Neu und öffentlich: `ReglerArt`, `ReglerPunkt`, `ReglerSpur`, `PITCHBEND_MITTE`, `PITCHBEND_MAX`, dazu `MidiClip::regler_spur`, `regler_index`, `regler_spur_mut`, `regler_aufraeumen`, `regler_arten`.
- **`osynth-engine`:** `Ereignis::MidiAufgenommen` hat das neue Feld `regler`. Muster ohne `..` brechen. Die beiden Stellen im Repo (`app.rs`, `tests/transport.rs`) sind angepasst. Die Engine meldet jetzt auch Takes ohne Noten, wenn sie Regler enthalten.
- **`osynth-ipc`:** unverändert, keine neue Layout-Version.
- **`osynth-plugin-worker`:** CLAP-Plugins ohne MIDI-Dialekt bekamen Controller bisher als MIDI-Ereignisse, die sie ignorierten. Jetzt bekommen sie Noten-Expression und ein nachgebildetes Pedal. Für alle anderen Plugins ändert sich nichts.
- **`osynth` (App):** neues Modul `reglerspur`. `Pianoroll` hat das neue öffentliche Feld `regler` und die Funktion `reglerflaeche()`. Neu ist `app::midi_aufnahme_uebernehmen`, der Code stand vorher in `App::ereignisse`. `clip_teilen`, `anfang_setzen` und `werkzeuge::kleben` behandeln Regler mit, ihre Signaturen sind gleich.
- **`osynth-testplugin`:** sechs weitere Plugins im Bundle. Die drei alten haben dieselben IDs.
- **`projektstand`:** neues privates Modul, öffentliche Schnittstelle gleich.

### Hinweise zum Zusammenführen

- `kern.rs`: zwei Stellen. In `quellen` gehen bei Stillstand die Regler in Ruhe, in `stueck` steht ein Aufruf hinter den Noten. Baut Paket A dort seine Parameter-Automation ein, stören sich die Zeilen nicht.
- `clips.rs`: `ClipListe` und `MidiZustand` haben je ein neues Feld. `alle_aus` löst am Ende die Haltepedale.
- `pianoroll.rs`: Die Änderungen sitzen am Knopf „Anschlag“ in `kopfleiste`, im Block der Anschlag-Spur in `zeichnen` und an drei Stellen in `taste` und `kuerzel`.
- Punkte-Bedienung: Sie folgt der Vorgabe für Paket A (Klick setzt, Ziehen verschiebt, Doppelklick oder Entf löscht, Alt+Umschalt ohne Raster), lebt aber in `reglerspur.rs`, weil die Werte hier roh und ganzzahlig sind. Ein gemeinsames Stück mit A und Z wäre beim Vereinigen möglich: `punkt_setzen`, `punkte_ziehen` und `Flaeche::treffer` sind dafür getrennt gehalten.

## Fragen an Steven (mit Vorschlag)

Gebaut ist jeweils der Vorschlag, als getrennte Stelle in `reglerspur.rs` bzw. `midi_regler.rs`. Bilder der Alternativen gibt es nicht: Jede bräuchte eigenen Code. Die gebaute Fassung zeigen die Bilder oben.

1. **Wo die Auswahl sitzt.** Gebaut: ein Pfeil am Knopf „Anschlag“ in der Editor-Leiste, der Knopf heißt wie der Bereich (Bild `regler-menue`). Logic setzt das Auswahlfeld links neben den Bereich, dort, wo bei uns die Skala steht. Die Spalte ist 64 Punkte breit, „Modulation ⌄“ passt dort nur knapp über die Zahlen. *Vorschlag: am Knopf lassen.*
2. **Linien oder Stufen.** Gebaut: Stetige Regler laufen als Linie von Punkt zu Punkt, wie Logics Region-Automation. Zwei Punkte im Abstand eines Takts ergeben also einen gleichmäßigen Anstieg. Die Alternative wäre reines MIDI: Jeder Punkt ist ein einzelnes Ereignis, dazwischen bleibt der Wert stehen, und eine Linie müsste der Stift als viele Punkte schreiben. *Vorschlag: Linien.* Aufgenommene Bewegungen klingen so etwas glatter als gespielt: Zwischen zwei gespielten Werten liegen Zwischenwerte.
3. **Zurücksetzen am Clip-Ende und beim Stop.** Gebaut: Pitchbend, Modulation, Pedale, Expression und Aftertouch gehen am Clip-Ende und beim Stop auf ihren Ruhewert, alle anderen CCs bleiben stehen. Logic setzt am Ende einer Region nichts zurück, nur bei Stop und Cycle-Sprung nach Einstellung. Dann klingt ein Clip, der mit gebogenem Ton endet, auch im nächsten Clip verstimmt. Nachteil der gebauten Fassung: Ein Ausklang, der über das Clip-Ende reicht, springt dort in der Tonhöhe zurück. *Vorschlag: so lassen.* Wer den Bend halten will, zieht den Clip länger.
4. **Cycle-Aufnahme.** Gebaut: Ein späterer Durchgang ersetzt denselben Regler in dem Bereich, den er bewegt hat. Alles andere bleibt. Die Alternative mischt alle Durchgänge roh zusammen, wie bei den Noten. Bei zwei Radbewegungen an derselben Stelle gibt das ein Zickzack. *Vorschlag: ersetzen.*
5. **Klick mit dem Zeiger setzt einen Punkt.** So gibt es der Plan für die Automation vor. In der Anschlag-Spur wählt ein Klick ins Leere dagegen nur ab. Ein versehentlicher Klick im Regler-Bereich setzt also einen Punkt, Strg+Z nimmt ihn zurück. Alternative: Punkte nur mit Stift oder Doppelklick. *Vorschlag: so lassen, damit Automation, Tempo-Spur und Regler gleich bedient werden.*
6. **Pitchbend-Skala in Rohwerten** (+8191 / 0 / −8192). Halbtöne wären lesbarer, aber den Bend-Bereich legt das Plugin fest (Serum 2 im Init-Preset ±2), und OSYNTH kennt ihn nicht. *Vorschlag: Rohwerte.* Später wäre eine Einstellung „Bend-Bereich“ je Spur denkbar.
7. **CLAP-Plugins ohne MIDI:** Pitchbend ist fest ±2 Halbtöne, weil die Noten-Expression Halbtöne verlangt. Auf dem Rechner ist kein solches Plugin installiert. *Vorschlag: so lassen, bis eines auffällt.*
8. **Regler im Arrangement.** Der Clip zeigt dort nur Noten. Logic zeichnet Region-Automation als feine Linie über den Clip, wenn man sie einblendet. *Vorschlag: mit der Automation-Ansicht (Paket A, Taste A) zusammen entscheiden, nicht jetzt.*
9. **Kopieren nimmt nur die Punkte des gezeigten Reglers mit**, weil nur dort eine Auswahl sichtbar ist. Kopiert man den ganzen Clip im Arrangement, kommen alle Regler mit. *Vorschlag: so lassen.*
10. **Quantisieren lässt die Regler stehen** (wie Logic). *Vorschlag: so lassen.* Ein Pedal, das knapp vor einer quantisierten Note getreten wurde, kann danach knapp dahinter liegen. Das korrigiert man von Hand.
11. **Höhe des Bereichs.** Er hat die Höhe der Anschlag-Spur (ein Fünftel des Editors, am Trenner ziehbar). Auf HDMI-A-1 sind das nur rund 40 Punkte für 127 Stufen, für feine Pitchbend-Arbeit zieht man ihn auf. *Vorschlag: so lassen.* Alternative: eigene, größere Standardhöhe, sobald ein Regler gewählt ist.

## Testschritte für Steven von Hand

Leise anfangen: Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist an.

1. Bauen und starten, immer beide:
   ```sh
   cargo build --release -p osynth -p osynth-plugin-worker
   ./target/release/osynth
   ```
2. MIDI-Spur mit Serum 2 anlegen, mit dem Stift einen Clip über zwei Takte zeichnen, doppelklicken. Zwei, drei lange Noten setzen.
3. **Bereich umschalten:** Rechts in der Editor-Leiste auf den Pfeil neben „Anschlag“ klicken, „Pitchbend“ wählen. Unter den Noten steht jetzt die Pitchbend-Fläche mit der Mittellinie, der Knopf heißt „Pitchbend“.
4. **Punkte:** Mit dem Zeiger in die Fläche klicken, zum Beispiel bei Takt 1.3 in der Mitte, kurz danach oben, einen Takt später wieder in der Mitte. Abspielen (leise): Der Ton biegt hoch und zurück. Einen Punkt ziehen, einen doppelklicken (weg), Strg+Z.
5. **Chase:** Den letzten Punkt (zurück in die Mitte) löschen, sodass der Bend bis zum Clip-Ende oben bleibt. Ins Lineal hinter den hohen Punkt und kurz vor eine spätere Note klicken, abspielen: Die Note klingt gleich hoch. Stop: Eine live gespielte Note klingt wieder normal.
6. **Sustain:** Pfeil, „Sustain (CC 64)“. Stift wählen und oben entlang über eine kurze Note hinaus ziehen, am Ende senkrecht nach unten. Abspielen: Die Note klingt bis zum Ende des Blocks. Den Cycle (C) über den Clip legen: Am Sprung bleibt nichts hängen.
7. **Modulation mit dem Stift:** Pfeil, „Modulation (CC 1)“, mit dem Stift eine Welle zeichnen. Im Serum-Fenster bewegt sich das Mod-Rad mit, wenn ein Preset es benutzt.
8. **Kopieren:** Zwei Punkte mit Umschalt wählen, dazu mit Umschalt eine Note, Strg+C, ins Lineal weiter hinten klicken, Strg+V. Note und Punkte stehen dort im selben Abstand.
9. **Aufnahme:** R auf der Spur an, Aufnahme (R) starten, am Keyboard spielen, Pedal treten, Pitchbend- und Mod-Rad bewegen, Stop. Den neuen Clip öffnen. Im Aufklappfeld stehen unter „Im Clip“ Pitchbend, Modulation und Sustain mit den gespielten Verläufen. Abspielen klingt wie gespielt. **Das konnte ich ohne Keyboard nicht durch die App prüfen, bitte besonders ansehen.**
10. **Cycle-Aufnahme:** Cycle über zwei Takte, aufnehmen. Im ersten Durchgang Noten mit Pedal spielen, im zweiten nur das Mod-Rad bewegen. Es entsteht ein Clip mit Noten, Pedal und Rad.
11. **Clip teilen:** Im Arrangement den Clip mitten in einer Pitchbend-Linie mit Strg+T teilen. Abspielen klingt wie vorher. Beide Teile wählen und kleben: wieder ein Clip mit der Linie.
12. **Sichern und neu starten:** Strg+S, OSYNTH schließen, starten. Die Regler sind da. Im Versionsmenü steht zum Beispiel „Pitchbend neu in ‚MIDI 1‘ (MIDI 1): 3 Punkte“.
13. **Export:** Strg+B, die WAV anhören. Sie klingt wie die Wiedergabe.
