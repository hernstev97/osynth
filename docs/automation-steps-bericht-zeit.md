# Automation, Paket Z „Zeit“: Bericht (OSY-23 Tempo und Taktart, OSY-22 Varispeed)

Branch `feat/osy-23-tempo`, aufgesetzt auf `4789cf6`. Letzter Code-Commit `bcf4154`, danach nur noch dieser Bericht. Nicht nach main gemergt, nichts gepusht.

## Kurz

Ein Projekt hat jetzt eine Tempo-Spur mit Sprüngen und Rampen und Taktartwechsel an Taktgrenzen. Die Engine rechnet alles darüber: Noten, Clip-Grenzen, Loops, Cycle, Metronom, Einzähler, Aufnahme, gedehnte Audioclips, Export. Die Tempo-Spur liegt wie in Logic über den Spuren und geht mit G auf und zu. Das Taktart-Feld der Kopfzeile ändert Zähler und Nenner, das war der gemeldete Fehler.

Varispeed sitzt als viertes Feld in der Anzeige der Kopfzeile, mit den drei Modi aus Logic. Als Bandmaschine läuft alles mit, auch Plugin-Instrumente, auf den Cent genau.

Ein Projekt ohne Tempowechsel und ohne Varispeed klingt bitgleich wie vorher. Das belegt ein Null-Test gegen den Stand `4789cf6`.

Gehört habe ich nichts. Alles lief offline.

## Was fertig ist

### OSY-23 Tempo- und Taktartwechsel

**Modell** (`crates/osynth-modell/src/tempo.rs`, in `lib.rs` nur eingebunden)

- `Projekt.tempo_punkte: Vec<TempoPunkt { schlag, bpm, rampe }>`. Ab dem Punkt gilt sein Tempo. Ohne `rampe` springt es dort, mit `rampe` läuft es vom vorigen Punkt gleichmäßig über die Schläge auf den Wert.
- `Projekt.taktwechsel: Vec<Taktwechsel { takt, zaehler, nenner }>`. Ein Wechsel hängt an einer Taktnummer und liegt damit immer auf einer Taktgrenze.
- `Projekt.tempo` und `Projekt.taktart` gelten weiter am Songanfang. Beide neuen Felder werden nur geschrieben, wenn sie nicht leer sind. Alte Projekte laden unverändert und bleiben beim Speichern bytegleich (Test `felder_additiv`).
- `Projekt::zeitkarte()` liefert die `Zeitkarte` zum Rechnen: `sekunde(schlag)`, `schlag(sekunde)`, `tempo_bei`, `taktart_bei`, `takt_bei`, `takt(nummer)`, `position` (Takt, Zählzeit, Teil, Tick) und zurück. Rampen sind geschlossen integriert: `t = 60/m · ln(1 + m·Δb/T₀)`. Der Test vergleicht das mit einer Summe aus zwei Millionen Schritten, Abweichung unter 10⁻⁹ s.
- Der Trait `Takte` gilt für eine feste `Taktart` und für die `Zeitkarte`. Raster, Lineal und Anzeigen rechnen darüber.

**Engine**

- `Zeitachse` (`zeit.rs`) hält die Karte als Tabelle in Samples. `sample(schlag)` und `schlag(sample)` heißen und bedeuten dasselbe wie vorher. Ein Schlag liegt auf genau einem Sample, egal wie die Blöcke liegen. Der Kern bekommt eine fertige Achse über den Ring und gibt die alte zurück, im Audio-Thread wird nichts reserviert.
- Metronom und Einzähler rechnen Takt für Takt: ein Klick je Zählzeit der Taktart, die dort gilt, Betonung auf der Eins, auch nach einem Wechsel. Der Einzähler nimmt die Taktart an der Aufnahmestelle.
- Plugins bekommen Tempo, Taktart und Taktanfang an der Abspielposition.
- Audioclips mit „folgt Tempo“ (`tempoclips.rs`): Bleibt das Tempo über den Clip gleich, spielt er wie bisher. Liegt ein Wechsel oder eine Rampe im Clip, rechnet die Engine eine eigene Fassung, die in einem Zug entlang der Karte gedehnt ist, über dieselbe Zeitabbildung wie Flex. Das gilt in beiden Modi und zusammen mit Flex-Markern. Ein Loop wird je Durchgang behandelt: Durchgänge mit festem Tempo teilen sich eine Fassung, nur der Durchgang über dem Wechsel bekommt eine eigene. „Wiederholen“ wird genauso geteilt.
- Clips ohne „folgt Tempo“ laufen in Echtzeit, ihre Grenzen liegen an den Schlägen der Karte.
- Vorhören im Projekttempo nimmt das Tempo an der Abspielposition. Die Länge des Exports kommt aus der Karte.

**Oberfläche**

- Globale Spur über den Spuren, unter dem Lineal (`tempospur.rs`): oben eine schmale Taktart-Zeile, darunter die Tempo-Spur. G blendet ein und aus, dazu der Knopf „G Tempo“ in der Arrangement-Leiste, an in Bernstein wie „A Automation“ aus Entscheidung 36.
- Tempopunkte: Klick setzt, Ziehen verschiebt (waagrecht aufs Raster des Arrangements, Alt+Umschalt ohne Raster; senkrecht ganze BPM, Umschalt Zehntel), Doppelklick oder Entf löscht. Drücken und gleich Ziehen legt einen Punkt an und nimmt ihn mit. Rechtsklick auf einen Punkt: „Sprung an diesem Punkt“, „Rampe zu diesem Punkt“, „Punkt löschen“. Der Punkt am Songanfang ist das Projekttempo, er bewegt sich nur senkrecht.
- Taktart-Zeile: Klick auf einen Takt öffnet ein kleines Feld mit gängigen Taktarten, Zähler und Nenner einzeln und „Wechsel löschen“.
- Kopfzeile: Tempo und Taktart zeigen den Wert an der Abspielposition. Das Tempo-Feld ändert den Punkt, der dort gilt. Am Taktart-Feld zieht man links vom Schrägstrich den Zähler und rechts den Nenner (2, 4, 8, 16, 32). Position und Zeit rechnen über die Karte.
- Lineal, Taktnummern, Taktstreifen, Rasterlinien und Einrasten stimmen nach Wechseln in Arrangement, Pianoroll und Audio-Editor (`raster.rs`). Das Raster beginnt in jedem Takt neu, die Taktgrenze ist immer eine Rasterlinie.
- Wellenformen, Teilen, Import, Aufnahme und Kleben rechnen über die Karte.
- Rückgängig gilt für alles, der Verlauf sichert das ganze Projekt.

**Versionsvergleich** (`crates/projektstand/src/tempo_text.rs`)

„Tempowechsel bei Takt 9 neu: 140 BPM“, „Tempo-Rampe bei Takt 13 neu: auf 100 BPM“, „Tempowechsel bei Takt 9: 140 → 150,5 BPM“, „Tempowechsel bei Takt 13: jetzt als Sprung“, „Tempowechsel (150,5 BPM) verschoben: Takt 9 → Takt 10, Schlag 3“, „… entfernt (100 BPM)“, „Taktart ab Takt 5 neu: 7/8“, „Taktart ab Takt 5: 7/8 → 6/8“, „Taktartwechsel auf 6/8 verschoben: Takt 5 → 9“. Gibt es Wechsel im Song, heißt der erste Wert „Tempo am Songanfang“. Positionen anderer Einträge (Marker, Clips, Cycle) rechnen jetzt über die Karte.

**Logic-Verhalten, das Version F nicht zeigt** (gebaut, Fragen unten)

- Ein Audioclip ohne „folgt Tempo“ behält bei einer Tempoänderung seine Dauer in Sekunden. Sein Anfang bleibt am Takt, seine Länge in Takten ändert sich. Blenden und Loop-Durchgang gehen mit. Schalter: `zeitfeld::ECHTZEIT_CLIPS_BEHALTEN_DAUER`.
- Clips mit „folgt Tempo“, MIDI-Clips, Marker und der Cycle bleiben an ihren Takten, wenn man einen Tempopunkt verschiebt.

### OSY-22 Varispeed

**Modell** (`crates/osynth-modell/src/varispeed.rs`): `Projekt.varispeed { an, modus, prozent, anzeige }`, −50 % bis +100 %. Ohne Varispeed steht nichts im Projekt.

**Engine**

- **Nur Geschwindigkeit.** Die Tempo-Karte läuft mal Faktor. Clips mit „folgt Tempo“ werden entsprechend gedehnt, Clips ohne „folgt Tempo“ ebenfalls, die Tonhöhe bleibt. Instrumente spielen ihre Noten im neuen Tempo.
- **Varispeed (Geschwindigkeit und Tonhöhe).** Bandmaschine (`band.rs`): Der Kern rechnet intern unverändert, nur mehr oder weniger Samples je Block, und sein Ausgang wird bandbegrenzt auf die Blocklänge umgerechnet. Dadurch laufen Tempo und Tonhöhe gemeinsam für alles, was im Kern klingt, auch für Plugin-Instrumente und Effekte. Fester Speicher, keine Reservierung.
- **Varispeed und MIDI.** Audioclips werden wie ein Band umgerechnet (Tempo und Tonhöhe), die Noten um den nächsten ganzen Halbton versetzt, wie Logic es beschreibt. Die Instrumente selbst klingen unverändert.
- Der Export rechnet Varispeed mit, die Datei wird entsprechend kürzer oder länger.

**Oberfläche:** Feld „Varispeed“ in der Anzeige der Kopfzeile. Aus steht dort gedimmt „Aus“, an steht der Wert in Bernstein. Klick öffnet ein Menü mit „Varispeed“ (an/aus), den drei Modi, der Anzeige (Prozent, resultierendes Tempo, Verstimmung in Halbtönen) und „Zurücksetzen (0 %)“. Senkrecht ziehen ändert den Wert und schaltet ein (1 % je Raste, Umschalt 0,1 %; in der Anzeige „Verstimmung“ ein Halbton, Umschalt 10 Cent). Doppelklick: Wert eintippen. Auf 1920 Punkten Breite rückt die Anzeige etwas enger zusammen, damit das Feld passt.

**Versionsvergleich:** „Varispeed an: −6 % (Varispeed (Geschwindigkeit und Tonhöhe))“, „Varispeed −6 % → +12,5 %“, „Varispeed-Modus: … → …“, „Varispeed aus“.

## Wie getestet

Vor jedem Befehl: `export OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party`. Für Bilder mit dem Demo-Projekt zusätzlich `OSYNTH_DEMO_ORDNER=<eigener Ordner>` (die drei Zeilen aus `86cf069` sind übernommen).

| Befehl | Ergebnis |
|---|---|
| `cargo build -p osynth -p osynth-plugin-worker` | baut ohne Warnung |
| `cargo test -p osynth-modell` | 24 bestanden |
| `cargo test -p osynth-stretch` | 21 bestanden, 3 ignoriert (Messungen von Hand, wie vorher) |
| `cargo test -p osynth-engine` | 139 bestanden, 1 ignoriert (`jack_geraete`, wie vorher) |
| `cargo test -p projektstand` | 28 bestanden |
| `cargo test -p osynth` | 245 bestanden |
| `cargo tree -p osynth -e normal \| grep -iE "x11\|xcb\|xlib"` | leer |

Zusammen 457 Tests, keiner fehlgeschlagen.

**Null-Test** (`osynth-engine/tests/tempo_null.rs`). Die Datei lief zuerst auf einer Kopie von `4789cf6` (nur das Test-Instrument kam dazu), zweimal mit gleichem Ergebnis. Die zwölf Prüfsummen stehen als Referenz im Test, der neue Stand trifft alle. Das Projekt hat Clips mit und ohne „folgt Tempo“ in beiden Stretch-Modi, Versatz, Blenden, Überblendung, Loop, „Wiederholen“, Noten durch ein Instrument im eigenen Prozess, bei 100 BPM in 4/4 und 133,7 BPM in 6/8, je als Wiedergabe mit Metronom, mit Cycle, als Export des ganzen Projekts und eines Bereichs. Der ältere Null-Test `bitgleich.rs` besteht ebenfalls.

**Engine, Tempo** (`tests/tempo.rs`, 8 Tests)

- Clip-Grenzen nach Sprung und Rampe liegen auf dem Sample der Karte, bei Blockgröße 64, 1000 und 4096 bitgleich.
- Noten kommen im Plugin-Prozess auf dem berechneten Sample an. Dafür hat das Test-Plugin ein Instrument „Ton“ bekommen: ein Sinus je Note, Phase 0 genau am Note-An. Sieben Noten vor, in und hinter Sprung und Rampe, drei Blockgrößen bitgleich.
- Metronom durch den Kern: 4/4, ab Takt 2 3/4, ab Takt 4 6/8 mit 60 BPM. Jeder Klick auf seinem Sample, Betonung nur auf der Eins jedes Takts.
- Einzähler und Aufnahme nach einem Wechsel: Einzähler ein 3/4-Takt bei 90 BPM, die live gespielte Note landet bei Schlag 8,5.
- Gedehnter Klickzug über einen Sprung (120 → 90) und eine Rampe (90 → 150): größte Abweichung eines Klicks von seiner Stelle auf der Karte 0,54 ms (Rhythmisch), 1,29 ms (Tonal), mit einem verschobenen Flex-Marker 0,54 ms und 2,36 ms. Grenzen im Test: 2 ms und 3 ms.
- Loop über einen Tempowechsel: jeder der zwölf Klicks an seinem Schlag, größte Abweichung 0,50 ms.
- Export gegen Wiedergabe: Sample für Sample gleich, auch für einen Bereich mitten im Song über Rampe und Sprung. Dasselbe Projekt aus seinem JSON neu geladen klingt bitgleich.
- Karte ändern während der Wiedergabe: Die Position bleibt am selben Schlag.
- `echtzeit::tempo_karte_reserviert_nichts`: 4000 Blöcke mit Sprüngen, Rampen, Taktartwechseln, Metronom, Cycle, gedehntem Loop und Noten, die Karte ändert sich laufend. 0 Reservierungen.

**Engine, Varispeed** (`tests/varispeed.rs`, 6 Tests). Gemessen an einem Projekt mit einer Note A (440 Hz) auf dem Test-Instrument, einem 1000-Hz-Clip mit „folgt Tempo“ und einem 1500-Hz-Clip in Echtzeit:

| Modus und Wert | Instrument | folgt Tempo | Echtzeit | Dauer |
|---|---|---|---|---|
| Nur Geschwindigkeit +25 % | 440,00 Hz | 1000,00 Hz | 1500,00 Hz | × 0,8 |
| Nur Geschwindigkeit −20 % | 440,00 Hz | 1000,00 Hz | 1500,00 Hz | × 1,25 |
| Bandmaschine +25 % | 550,00 Hz | 1250,00 Hz | 1875,00 Hz | × 0,8 |
| Bandmaschine −50 % | 220,00 Hz | 500,00 Hz | 750,00 Hz | × 2 |
| Bandmaschine +100 % | 880,00 Hz | 2000,00 Hz | 3000,00 Hz | × 0,5 |
| Bandmaschine −1 Halbton | 415,30 Hz | 943,87 Hz | 1415,81 Hz | × 1,0595 |
| Varispeed und MIDI +25 % | 554,37 Hz (+4 Halbtöne) | 1250,00 Hz | 1875,00 Hz | × 0,8 |
| Varispeed und MIDI −10 % | 392,00 Hz (−2 Halbtöne) | 900,00 Hz | 1350,00 Hz | × 1,11 |

Alle Werte treffen das Soll auf zwei Nachkommastellen, Anfang und Ende jedes Tons liegen höchstens 1 ms neben der Sollstelle. Dazu: Varispeed aus oder 0 % ist bitgleich wie ohne; der Export hat die Länge ÷ Faktor und gleicht der Wiedergabe (zwei Modi bitgleich, Bandmaschine bis auf 0,002, siehe „Offen“); 3600 Blöcke mit wechselnden Modi und Werten ohne Reservierung.

**Bedientests durch die echte App** (`osynth/tests/tempo.rs`, simulierte Maus und Tastatur, Engine ohne Audio-Gerät)

- `tempopunkte_mit_der_maus`: G, Punkt per Klick, ziehen, zweiter Punkt bleibt hinter dem ersten, Rampe über das Rechtsklick-Menü, Alt+Umschalt frei, Drücken-und-Ziehen, Entf, Doppelklick, Songanfang nur senkrecht, jeder Schritt mit Strg+Z zurück.
- `taktart_zaehler_und_nenner`: Nenner 4 → 8 durch Ziehen rechts vom Schrägstrich, Zähler links, Taktart-Zeile mit „3/4“ und „Nenner +“, Feld der Kopfzeile ändert den Wechsel an der Abspielposition, „Wechsel löschen“, Rückgängig. Vor meinem Code scheitert der Test am ersten Schritt.
- `wiedergabe_folgt_dem_tempopunkt`: Mit einem Tempopunkt läuft der Transport der App mehr als doppelt so weit.
- `varispeed_schalten`: Feld ziehen bis +100 %, Wiedergabe doppelt so schnell, Modus und Anzeige über das Menü, Bandmaschine ebenfalls doppelt so schnell, aus, Rückgängig.
- `sichern_neu_oeffnen_export`: Sitzung mit Tempo-Karte und Taktartwechsel sichern, schließen, neu öffnen. Projekt gleich, Export vor und nach dem Öffnen bytegleich, Länge nach der Karte.

**Einzeltests ohne Bild:** Karte, Takte, Ausschnitt, Skalierung (Modell, 13), Zeitachse und Stücke der Clips (Engine), Raster nach Taktartwechsel, Punkt-Rechnung, Kopfzeilen-Felder, Echtzeit-Clips behalten ihre Dauer (Oberfläche), Klartext (projektstand, 2).

**Nicht geprüft**

- Kein Ton am Ohr. Wie die Dehnung über eine Rampe klingt, weiß ich nicht, nur wo die Klicks landen.
- Kein echtes Plugin. Serum 2, Kontakt und die yabridge-Plugins liefen nicht mit Tempowechseln oder Varispeed, nur das eigene Test-Instrument (CLAP). VST3 bekommt dieselbe Transport-Info, gemessen ist das nicht.
- Aufnahme von Audio über einen Tempowechsel und mit Varispeed: gebaut, ohne Test.
- JACK im Echtbetrieb mit der Bandmaschine: nur über den Prüfstand und den Leerlauf-Treiber der App.

## Bilder

`docs/bilder/automation-steps/zeit/`, je als `…-DP-2-2259x1271@1.7.png` und `…-HDMI-A-1-1920x1080@1.0.png`, aus dem Beispiel `ansicht` mit dem Demo-Projekt:

- `tempo`: globale Spur mit Sprung, Rampe und zwei Takten 7/8, Maus über einem Punkt
- `tempo-menue`: Menü am Tempopunkt
- `tempo-taktart`: Feld „Taktart ab Takt 13“
- `tempo-aus`: dasselbe Projekt ohne die globale Spur (Lineal und Taktstreifen nach dem Wechsel)
- `tempo-editor`: dazu die Pianoroll
- `varispeed`: Menü des Felds offen
- `varispeed-an`: an, Anzeige Verstimmung

Neu erzeugen: `cargo build --release -p osynth-plugin-worker`, `cargo build --release -p osynth --example ansicht`, dann `target/release/examples/ansicht <ordner> 1920 1080 1 tempo`. Der Worker muss neben dem Beispiel liegen (`ln -s ../osynth-plugin-worker target/release/examples/`), sonst zeigt die Demo Fehlermeldungen zu Serum 2.

Angesehen und nachgebessert: Knopf „G Tempo“ in Bernstein, Menü des Varispeed-Felds war 600 Punkte breit (jetzt 300), auf HDMI-A-1 verdeckte die breitere Anzeige das Schild des Ausgangsschutzes (die Anzeige rückt unter 2000 Punkten enger zusammen). Auf DP-2 sind Linien und Punkte scharf.

## Offen

- **Bandmaschine und Blockgröße.** Als Bandmaschine hängt die Stückelung der internen Blöcke an der Blockgröße des Geräts. Export (Blöcke zu 1024) und Wiedergabe unterscheiden sich um höchstens 0,002, nicht bitgleich. Die beiden anderen Modi sind bitgleich.
- **Bandmaschine nimmt alles mit**, auch Metronom, Vorhören und mitgehörte Eingänge. Eingänge für Aufnahme und Mithören rechne ich nur linear um. Für eine Aufnahme mit Bandmaschine sollte das dieselbe Güte bekommen wie der Ausgang.
- **Aufnahme mit „Varispeed und MIDI“:** Der aufgenommene Clip wird nicht zurückgerechnet. Er passt, solange Varispeed an bleibt.
- **„Varispeed und MIDI“ versetzt alle Noten**, auch auf Drum-Spuren. Logic nimmt Drum-Regionen aus. OSYNTH kennt noch keine Drum-Spuren. Sobald Paket S das Drum-Kit bringt, gehören dessen Spuren ausgenommen.
- **Bearbeiten an Clips ohne „folgt Tempo“ über einem Tempowechsel.** Teilen rechnet genau über die Karte. Der linke Rand und die Loop-Griffe rechnen mit dem Tempo am Clipanfang und stimmen damit nur, wenn im verschobenen Stück kein Wechsel liegt.
- **Pianoroll nach einem Taktartwechsel mitten im Clip.** Linien und Lineal stimmen. Noten rasten beim Ziehen aber in festen Schritten ab Clipanfang ein. In einem Takt wie 7/8 mit Raster 1/4 liegen Linie und Fangstelle dann einen Achtel auseinander.
- **Tempopunkte:** kein Zahlenfeld am Punkt (der Wert lässt sich über das Tempo-Feld der Kopfzeile eintippen, wenn der Playhead dahinter steht), keine Mehrfachauswahl, kein Kopieren, nur gerade Rampen.
- **Export-Dialog** nennt Varispeed nicht. Die Datei rechnet es mit, der Dialog sagt es nicht dazu.
- **Zeit-Anzeige mit Varispeed** zeigt die Zeit der Karte, nicht die verstrichene Zeit.
- **Viele Stücke.** Ein Loop mit sehr kurzen Durchgängen über einer langen Rampe gibt je Durchgang eine eigene Fassung, jede über das ganze Sample gerechnet. Das kostet Rechenzeit im Hintergrund und Speicher. Bei gewöhnlichen Loops (ein, zwei Takte) fällt es nicht auf.

## Vertragsänderungen

**`osynth-modell`** (additiv)

- `Projekt` hat drei neue Felder: `tempo_punkte`, `taktwechsel`, `varispeed`. Das einzige Literal steht in `Projekt::neu`. Wer woanders ein `Projekt { … }` anlegt, bekommt einen Compilerfehler.
- Neu: Module `tempo` und `varispeed`, `Zeitkarte`, `Takte`, `Takt`, `TaktPosition`, `TempoPunkt`, `Taktwechsel`, `TempoStueck`, `AudioClip::folgt()`, `Projekt::zeitkarte/taktart_setzen/taktwechsel_entfernen/tempo_punkte_ordnen`.
- `Projekt::schlaege(sekunden)` und `Projekt::sekunden(schlaege)` rechnen jetzt über die Karte, ab Songanfang.

**`osynth-engine`** (intern, wichtig fürs Zusammenführen mit A, C und S)

- `Zeitachse`: `sample()` und `schlag()` unverändert. **Das Feld `spb` gibt es nicht mehr.** Ersatz: `spb_bei(sample)` und `dauer(von_schlag, laenge)`. Wer `zeit.spb` benutzt, bekommt einen Compilerfehler statt einer still falschen Rechnung. `Zeitachse` ist nicht mehr `Copy`. `Zeitachse::neu(rate, tempo)` gibt es weiter.
- `Kern::prozess` ist jetzt eine Hülle (Nachrichten, Bandmaschine), der Block selbst steht in `prozess_innen`. Wer am Anfang von `prozess` etwas ergänzt hat, hängt es in `prozess_innen`. `nachrichten()` läuft einmal je Ausgangsblock in der Hülle.
- Neue Nachrichten `ZuKern::Zeit(Box<Zeitachse>)` und `ZuKern::Band(f64)`, neuer Müll `Muell::Zeit`. Angehängt, nichts umnummeriert.
- `ClipListe::aus_spur(spur, tempo, rate, holen)` bleibt. Neu daneben `aus_spur_bezug`, das die Steuerung benutzt. Der Audio-Zweig steht jetzt in `tempoclips::audio`, der MIDI-Zweig ist bis auf `bezug.tonhoehe(…)` unverändert.
- `RtAudioClip` hat `kopf` und `fuss`, `Gerendert` hat `warp` und `band`, `RenderSchluessel` hat `karte` und `band`. `Samples::holen` nimmt einen Schlüssel.
- Metronom: der Kern ruft `stueck_karte`, `stueck` bleibt für feste Taktarten.
- Kein Befehl der öffentlichen Engine-Schnittstelle ist neu: Varispeed und Karte kommen mit `Engine::projekt`.

**`osynth-ipc`:** unverändert, keine neue Versionsnummer.

**`osynth-stretch`:** neu `rendern_abbildung` und `rendern_abbildung_mit` (Dehnen nach einer beliebigen `FrameAbbildung`). `rendern` und `rendern_flex` unverändert.

**`osynth-testplugin`:** viertes Plugin `osynth.test.ton` (Instrument), Feature `note-ports`.

**`osynth`**

- `raster.rs`: `takt_position`, `aus_takt_position`, `takt_zu_schlaegen`, `Raster::einrasten/abrunden`, `RasterWahl::einrasten/abrunden` und `rasterlinien` nehmen statt `Taktart` ein `impl Takte`. Eine `Taktart` passt weiter hinein, alter Code kompiliert. Für richtige Takte nach Wechseln `&projekt.zeitkarte()` übergeben. Einrasten beginnt jetzt in jedem Takt neu. Neu: `schritt_bei`, `takt_vor`, `takt_zurueck`, `takt_aufrunden`, `takte_bis`, `takte_zwischen`.
- `malen::raster`, `pianoroll::editor_lineal`, `editor_raster` nehmen `&dyn Takte`. `clip_zeichnen` und `wellenform_zeichnen` nehmen `&Zeitkarte` statt `tempo: f64`. `FlexDaten.taktart` heißt `takte`.
- `bearbeiten.rs`: neu `tempo_bei`, `audio_laenge_bei`. Die Funktionen mit `tempo: f64` bleiben; Aufrufer geben das Tempo am Clipanfang (`b::tempo_bei(p, clip.position)`), nicht `p.tempo`.
- Neu: Module `tempospur`, `zeitfeld`, `Taste::GlobaleSpuren` (G), `Arrangement.tempospur`. `Arrangement::lineal_y()` berücksichtigt die globale Spur.
- `tests/hilfe`: `app_mit_schritt(dt)` für Tests mit Doppelklick (die Vorgabe der Harness von 0,25 s je Bild ist länger als die Doppelklick-Zeit).

**`projektstand`:** `text::takt` und `text::takte` nehmen `impl Takte`.

**Für Paket A:** Die Punkt-Rechnung steht ohne Bild in `tempospur.rs` (`punkt_setzen`, `punkt_verschieben`, `punkt_loeschen`, `rampe_setzen`, `bereich`). Zeichnung und Maus stehen in `Tempospur::tempo`, rund 130 Zeilen. Ein gemeinsames Punkt-Modul müsste Sprünge kennen (Tempo springt am Punkt, Automation verbindet Punkte).

## Fragen an Steven

Gebaut ist jeweils der Vorschlag. Die Alternative steht dabei.

**Tempo und Taktart**

1. **Audioclips ohne „folgt Tempo“ bei einer Tempoänderung.** Gebaut wie Logic: Der Clip behält seine Dauer in Sekunden, seine Länge in Takten ändert sich. Alternative: Die Länge in Takten bleibt, der Clip zeigt bei langsamerem Tempo mehr vom Sample. Das war das Verhalten bisher, wenn man das Projekttempo geändert hat. Umschalten: eine Konstante in `zeitfeld.rs`.
2. **Tempopunkt verschieben.** Clips, Noten, Marker und Cycle bleiben an ihren Takten (Logic), sie klingen dann früher oder später. Automation aus Paket A liegt ebenfalls in Schlägen und bleibt damit an den Takten. Alternative: einzelne Clips an ihrer Zeit festhalten, wie Logics „SMPTE-Position sperren“. Das wäre ein eigenes Issue.
3. **Taktart ändern.** Clips bleiben an ihren Schlägen, die Taktlinien wandern unter ihnen. Spätere Taktartwechsel bleiben an ihrer Taktnummer. Alternative: spätere Wechsel bleiben an ihrer Stelle im Song. Bild: `tempo-taktart-*.png`.
4. **Tempo-Feld der Kopfzeile** ändert den Punkt, der an der Abspielposition gilt (Logic). Alternative: immer das Tempo am Songanfang, Punkte nur in der Tempo-Spur.
5. **Rampe über das Rechtsklick-Menü am Punkt.** Logic zieht dafür an einem zweiten Griff an der Ecke und kann die Kurve biegen. Vorschlag: so lassen, gebogene Kurven als eigenes Issue zusammen mit den Blendenkurven (Frage 57 aus Arbeitsfluss). Bild: `tempo-menue-*.png`.
6. **Eine globale Spur für Taktart und Tempo zusammen**, ein Knopf „G Tempo“. Logic blendet Taktart, Tempo, Marker und Arrangement einzeln ein. Alternative: zwei Schalter, oder die Abschnitte aus dem Lineal ebenfalls dorthin. Bild: `tempo-*.png`.
7. **Taktart-Feld auf einfachen Klick** in die Taktart-Zeile. Logic nimmt Doppelklick oder den Stift. Vorschlag: so lassen, ein versehentlicher Klick ändert nichts, bis man eine Taktart wählt.
8. **Werte beim Ziehen:** ganze BPM, mit Umschalt Zehntel, Bereich 20 bis 400 wie das Tempo-Feld. Passt das?

**Varispeed**

9. **Im Projekt gespeichert.** Nach meinem Stand merkt sich Logic Varispeed mit dem Projekt, nachgeprüft habe ich das nicht. So gebaut: an/aus, Modus, Wert und Anzeige stehen im Projekt und im Versionsvergleich. Alternative: Varispeed gehört zum Programm und ist nach jedem Öffnen aus. Das wäre sicherer gegen ein versehentlich verstimmtes Projekt.
10. **Bandmaschine nimmt Plugin-Instrumente mit**, wie im Auftrag verlangt. Logic lässt Software-Instrumente in diesem Modus auf ihrer Tonhöhe. Wer das will, nimmt „Varispeed und MIDI“ (ganze Halbtöne) oder „Nur Geschwindigkeit“.
11. **„Varispeed und MIDI“ ohne Ausnahme für Drums** (siehe „Offen“). Vorschlag: Drum-Kit-Spuren aus Paket S ausnehmen, sobald sie da sind.
12. **Klick auf das Feld öffnet das Menü**, an/aus ist der erste Eintrag. Alternative: Klick schaltet direkt an und aus, Modus und Anzeige per Rechtsklick. Das spart einen Klick, versteckt aber die Modi. Bild: `varispeed-*.png`.
13. **Metronom und Vorhören** laufen als Bandmaschine mit (höher und schneller). Bei einer echten Bandmaschine wäre das auch so. Stört es?
14. **Hinweis im Export-Dialog**, wenn Varispeed an ist („Varispeed +6 % wird mitgerechnet“)? Vorschlag: ja, eine Zeile.

## Testschritte für Steven von Hand

Leise anfangen: Systemlautstärke runter, Kopfhörer-Modus bleibt an.

```sh
cd ~/projects/daw    # nach dem Zusammenführen; vorher im Worktree des Branches
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth
```

**Tempo-Spur**

1. `material/drums_120bpm.wav` importieren, „Ja“ bei der Tempo-Frage. Den Clip oben rechts zu einem Loop über 16 Takte aufziehen. Eine MIDI-Spur mit Serum und ein paar Noten dazu.
2. G drücken: Über den Spuren erscheinen „Taktart“ und „Tempo“. Der Knopf „G Tempo“ ist bernsteinfarben.
3. In die Tempo-Spur bei Takt 5 klicken, etwas über der Linie: Ein Punkt steht, die Linie springt dort. Abspielen: Ab Takt 5 läuft alles schneller, der Loop bleibt im Takt, das Metronom (K) auch.
4. Den Punkt nach unten ziehen: Der Wert steht neben dem Punkt. Mit Umschalt geht es in Zehnteln, mit Alt+Umschalt ohne Raster.
5. Bei Takt 9 einen zweiten Punkt setzen, tiefer. Rechtsklick darauf, „Rampe zu diesem Punkt“: Die Linie läuft schräg. Abspielen: Das Tempo gleitet, der Loop gleitet mit, ohne Sprung an den Loop-Grenzen. Bitte hier genau hinhören, das konnte ich nur messen.
6. Im Audio-Editor „Tonal“ wählen und noch einmal anhören.
7. Doppelklick auf einen Punkt löscht ihn. Strg+Z holt ihn zurück. Einen Punkt anklicken und Entf drücken.
8. Ins Lineal bei Takt 10 klicken: Die Kopfzeile zeigt Tempo und Taktart an dieser Stelle. Am Tempo-Feld ziehen: Der Punkt davor ändert sich.

**Taktart**

9. In der Kopfzeile am Feld „Taktart“ rechts vom Schrägstrich nach oben ziehen: Der Nenner wird 8. Links ziehen: der Zähler. Strg+Z.
10. In der Taktart-Zeile auf Takt 5 klicken, „7/8“ wählen: Im Lineal ist Takt 5 kürzer, die Taktnummern laufen weiter, Raster und Taktstreifen folgen. Das Metronom betont die Eins des 7/8-Takts.
11. Einen Clip an Takt 6 ziehen: Er rastet auf die neue Taktgrenze. Die Pianoroll (Doppelklick auf einen MIDI-Clip dort) zeigt dieselben Takte.
12. Wieder auf Takt 5 klicken, „Wechsel löschen“.

**Sichern und Export**

13. Strg+S. Im Versionsmenü steht „Tempowechsel bei Takt 5 neu: …“. OSYNTH schließen und neu starten: Punkte und Rampe sind da.
14. Strg+B, exportieren, anhören: Es klingt wie die Wiedergabe.

**Varispeed**

15. In der Kopfzeile am Feld „Varispeed“ (zeigt „Aus“) ein Stück nach oben ziehen: Es zeigt „+6,00 %“ in Bernstein. Abspielen: schneller, gleiche Tonhöhe.
16. Auf das Feld klicken, „Varispeed (Geschwindigkeit und Tonhöhe)“ wählen: Alles klingt höher, auch Serum, wie ein schneller laufendes Band. Mit −50 % und +100 % ausprobieren, leise.
17. „Varispeed und MIDI“: Die Drums klingen wie vom Band, Serum spielt die Noten ganze Halbtöne höher oder tiefer.
18. Im Menü „Anzeige“ auf „Verstimmung“ stellen und ziehen: Es geht in Halbtönen.
19. Im Menü „Varispeed“ abwählen: Alles läuft wieder normal, der Wert bleibt stehen.
20. Mit Varispeed an exportieren (Strg+B): Die Datei ist entsprechend kürzer oder länger und klingt wie die Wiedergabe.
