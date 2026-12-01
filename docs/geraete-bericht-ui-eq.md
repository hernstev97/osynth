# Bericht Paket UQ: Geräte-Fenster und Oberfläche des Kanal-EQ (OSY-29)

Stand 01.12.2026. Branch `feat/osy-29-ui-eq`, abgezweigt von `feat/osy-29-eigene-geraete` (a7da8d8). Letzter Commit mit Code: `fd5e555`, danach nur noch dieser Bericht und die Bilder.

## Was fertig ist

**Eigene Geräte im Programm**

- „Kanal-EQ“ und „Kompressor“ stehen im Plugin-Suchmenü und in der Leiste „Plugins“ als Gruppe „OSYNTH“ ganz oben. Sie sind da, bevor die Suche auf der Platte etwas gefunden hat, und auch wenn sie nichts findet.
- Einfügen legt das Gerät mit `eigen: Some(..)` an. Das gilt für jeden Weg: Menü, Ziehen aus der Leiste auf eine Spur, auf einen Insert, ins Leere (neue Spur). Dafür ruft die App am Ende jedes Bildes `eigen::pflegen` auf, bevor Engine und Undo-Verlauf das Projekt sehen. Strg+Z nimmt das Einfügen in einem Schritt zurück.
- Großes Fenster je Gerät als echtes eigenes Fenster (`Context::show_viewport_immediate`), frei in der Größe, Titel „Kanal-EQ – Bass“. Mehrere Fenster gleichzeitig. Öffnen per Doppelklick auf den Insert im Mixer, per Doppelklick auf den Gerätekopf, über den Fenster-Knopf im Gerätekopf und über „Fenster öffnen“ im Kontextmenü. Schließen per Fensterknopf und Esc. Verschwindet das Gerät aus dem Projekt (Entfernen, Undo, Projektwechsel), schließt sich das Fenster.
- Wo es keine Viewports gibt (egui_kittest, Bilder), liegt derselbe Inhalt als eingebettetes Fenster über der Oberfläche, mit Schließen-Knopf im Kopf.
- Fensterkopf für alle eigenen Geräte: Ein/Aus, Name des Geräts, Name der Spur, rechts das Sidechain-Feld aus der Geräte-Kette (`geraete::sidechain_zeile`, wiederverwendet).
- Solange ein Fenster offen ist, steht `anzeige.analyzer_an` auf wahr, danach wieder auf falsch.
- Die Fenstergröße merkt sich das Programm je Geräteart für die Sitzung.
- Tastatur: Entf, Rücktaste und Esc gehören im Geräte-Fenster dem Gerät. Leertaste, Strg+Z, Strg+Umschalt+Z und Strg+S reicht ein echtes Fenster an das Hauptfenster weiter (`eigen::WEITERGEREICHT`).
- Undo: Ein Ziehen im Geräte-Fenster ist ein Schritt, auch im eigenen Viewport (`eigen::haelt`).
- Geräte-Kette: Ein eigenes Gerät zeigt unter Kopf und Sidechain-Feld seine Kurzfassung statt der Makroregler.
- Mixer: EQ-Feld oben im Kanalzug mit der Kurve des ersten Kanal-EQ. Leer steht „EQ“ darin. Klick fügt einen Kanal-EQ ein, Doppelklick öffnet das Fenster. Ein Plugin aus der Leiste lässt sich darauf ablegen.
- Automation-Naht: Jeder Regler liest seinen Wert über `eigen::zeigen` und meldet Bewegungen über `eigen::bedient`, normiert über `ParamBereich::normiert`. Auch das Display zeichnet aus den gezeigten Werten.

**Kanal-EQ**

- Display über fast das ganze Fenster: Frequenzachse 10 Hz bis 30 kHz, beschriftet bei 20, 50, 100, 200, 500, 1k, 2k, 5k, 10k, 20k. dB-Achse nach `bereich_db` (±3, ±6, ±12, ±30). Rasterlinien ein physisches Pixel breit auf dem Pixelraster.
- Summenkurve hell, je Band eine Fläche in der Bandfarbe, Punkte mit Nummer. Kurven aus `eq::soll` mit `skalierung`. Ausgeschaltete Bänder als dünne Linie mit hohlem Punkt.
- Dynamische Bänder: Marke am Punkt für den Dynamik-Bereich (ziehbar), heller kleiner Punkt für den Gain im Augenblick aus `anzeige.band_dyn_db`. Die Summenkurve folgt der Dynamik.
- Analyzer im Hintergrund: vor dem EQ als Fläche, nach dem EQ als Fläche mit Linie, Sidechain als blaugrüne Umrisslinie. Je Bild `Spektrum::aktualisieren`, je zwei Punkte eine Stütze aus `db_bereich`, über die Spalten geglättet. Neu gezeichnet wird, solange Samples kommen oder das Spektrum noch abfällt. Ohne Daten bleibt der Hintergrund leer.
- Bedienung im Display: siehe Kopf von `crates/osynth/src/eigen/eq.rs`. Doppelklick legt an (unter 20 Hz Hochpass, über 20 kHz Tiefpass, unter 50 Hz Tiefen-Shelf, über 12 kHz Höhen-Shelf, sonst Glocke; mit Alt dynamisch). Ziehen ändert Frequenz und Gain, bei Hochpass, Tiefpass, Kerbe und Bandpass Frequenz und Q. Umschalt ist fein, Alt sperrt eine Achse, Strg + senkrecht ziehen ändert Q. Mausrad ändert Q, bei Hoch- und Tiefpass die Flanke; Strg + Mausrad den Gain, Alt + Mausrad den Dynamik-Bereich. Klick wählt, Entf löscht, Alt + Klick schaltet aus und ein. Rechtsklick: Art, Flanke, Kanal, dynamisch, eingeschaltet, löschen.
- Doppelklick auf einen Punkt öffnet die Werteingabe der Frequenz, Tab geht weiter zu Gain und Q (wie im Vorbild). Der alte Wert ist markiert. Die Eingabe versteht „1,2k“, „80 Hz“, „−3,5 dB“, „120 ms“, „0,2 s“, „150 %“.
- Band-Bedienfeld, schwebend unten im Display unter dem gewählten Punkt: Ein/Aus, Nummer, Art, Flanke, Kanal, Regler mit Zahlenfeld für Frequenz, Gain, Q, Schalter „Dynamik“, Löschen. Bei dynamischen Bändern eine zweite Zeile: Bereich, Schwelle mit „Auto“, Attack, Release, „Eigenes Signal | Sidechain“. Den Schalter „Dynamik“ gibt es nur bei Arten mit `EqTyp::kann_dynamik`. Liegt der Punkt selbst unten, weicht das Feld nach oben aus.
- Fußleiste: Analyzer Vor, Nach, Sidechain; Anzeigebereich; Gain-Skalierung; Ausgang; Pegel des Ausgangs mit Spitzenhaltung und höchstem Wert (Klick setzt zurück).
- Kurzfassung in der Kette (`eq::kurz`): Kurve mit Punkten, Punkte ziehbar, Mausrad und Rechtsklick wie im Fenster. Doppelklick öffnet das Fenster.
- Mixer-Vorschau (`eq::vorschau`): Summenkurve von 20 Hz bis 20 kHz, gedimmt, wenn umgangen.
- Bandfarben: die Reihe `theme::MAKROFARBEN`, nach Platz. Sieben helle, gleich kräftige Töne, die das Projekt schon für Makros nutzt.
- `widget_info` an allen bedienbaren Flächen: „Kanal-EQ Display“, „Kanal-EQ Kurve“, „Band 1“, „Band 1 Dynamik-Bereich“, „Band 1 Frequenz“, „Band 1 Frequenz: 1,00 kHz“ (Zahlenfeld), „Art: Glocke“, „Band dynamisch“, „Anzeigebereich: ±12 dB“, „Kanal-EQ einfügen“, „Kanal-EQ öffnen“, „Fenster schließen“.

**Dateien**

| Datei | Inhalt |
|---|---|
| `eigen/mod.rs` | Fenster, Fensterkopf, Nähte, EQ-Feld im Mixer, `plugin_infos`, `pflegen` |
| `eigen/eq.rs` | Display, Analyzer, Band-Bedienfeld, Fußleiste, `kurz`, `vorschau` |
| `eigen/kurve.rs` | Achsen, Raster, Kurve als Linie und Fläche (ohne Wissen über den EQ) |
| `eigen/bedien.rs` | Regler mit Zahlenfeld, Auswahlfeld, Schalter, Werteingabe |
| `eigen/ebene.rs` | KWin-Skript, das Geräte-Fenster über OSYNTH hält |
| `examples/eq_bild.rs` | Bilder ohne Fenster |
| `examples/eq_fenster.rs` | Rauchtest der echten Fenster |
| `tests/eigen_eq.rs` | Bedientests durch die echte App |

Nähte im Bestand: `app.rs` 3 Zeilen (`fenster_zeigen` vor den Kürzeln, `pflegen` vor dem Abgleich, `haelt` für den Verlauf). `geraete.rs`: Gruppe „OSYNTH“ im Suchmenü, `fenster_oeffnen_von`, Kurzfassung statt Makros, Breite, Sidechain-Feld. `mixer.rs`: EQ-Feld, Doppelklick im Insert, Zahl der Insert-Plätze. `leiste.rs`: Abschnitt „OSYNTH“.

## Wie getestet

Alle Befehle mit `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party`.

| Befehl | Ergebnis |
|---|---|
| `cargo build -p osynth -p osynth-plugin-worker` | baut, keine Warnung aus meinen Dateien |
| `cargo test -p osynth` (ganzes Programm) | alles grün: 140 Unit-Tests und 30 Testdateien, darunter `bedienung` 12, `bedienung_c2` 3, `sidechain` 1, `mixer_master` 1, `plugin_zustand_bedienung` 4, `spuren_ablage` 3 |
| `cargo test -p osynth --test eigen_eq` | 5 bestanden |
| `cargo clippy -p osynth --lib` | keine Hinweise in `eigen/`, `geraete.rs`, `mixer.rs`, `leiste.rs` |
| `cargo tree -p osynth -e normal \| grep -iE "x11\|xcb\|xlib"` | leer |
| `examples/eq_fenster` in `kwin_wayland --virtual` | „eq_fenster: ok (höchstens 3 Fenster zugleich)“ |

`tests/eigen_eq.rs`, echte App, Engine ohne Audio-Gerät, simulierte Maus und Tastatur:

1. `kanal_eq_im_fenster_bedienen`: Kanal-EQ über das Plugin-Menü einfügen, Doppelklick auf den Gerätekopf öffnet das Fenster, Doppelklick im Display legt eine Glocke bei 1 kHz und +6 dB an, Punkt ziehen, Mausrad, Strg+Z in zwei Schritten zurück, Strg+Umschalt+Z, Werteingabe nach Doppelklick auf den Punkt mit Tab, Zahlenfeld im Bedienfeld, Hochpass ganz links mit Flanke per Mausrad, Entf löscht nur das Band (die Spur bleibt), Strg+Z holt es zurück, Esc schließt.
2. `eq_uebersteht_sichern_und_neu_oeffnen`: drei Bänder über die Oberfläche, eines dynamisch, Anzeigebereich ±30, Strg+S. Danach `Sitzung::oeffnen` und ein zweiter Programmstart auf demselben Ordner: gleiche Einstellungen, Kurve im Mixer, alle drei Punkte im Fenster.
3. `mixer_eq_feld_und_insert`: Klick auf das leere EQ-Feld fügt ein, einfacher Klick auf Feld und Insert öffnet nicht, Doppelklick öffnet, „Umgehen“ im Fensterkopf, Strg+Z entfernt den EQ und das Fenster schließt sich.
4. `kompressor_einfuegen_und_oeffnen`: Kompressor einfügen und öffnen, Sidechain-Feld in Kette und Fensterkopf, zwei Fenster gleichzeitig, Gerät entfernt schließt nur sein Fenster.
5. `eigene_geraete_aus_der_leiste_ziehen`: aus der Leiste auf den Spurkopf, Einstellungen sind da, Strg+Z nimmt es in einem Schritt zurück.

Der Test zur Werteingabe hat einen Fehler gefunden, den ich im Bild nie gesehen hätte: Tab lief in einem Bild durch alle drei Felder und landete wieder bei der Frequenz. Die Zahlenfelder verbrauchen Tab, Enter und Esc jetzt selbst.

**Mit dem Engine-Paket zusammen.** Ich habe `feat/osy-29-engine` (e5cff40) in einen Wegwerf-Branch gemergt (ohne Konflikt, `app.rs` automatisch). Dort bestanden die 5 Tests ebenfalls, und dort sind die Bilder entstanden. Der Branch ist wieder gelöscht.

**Echte Fenster.** `examples/eq_fenster.rs` startet die Demo unter einem KWin ohne Bildschirm in einer eigenen D-Bus-Sitzung, fügt beide Geräte ein, öffnet beide Fenster, schließt eines und nimmt das Gerät aus dem Projekt. Die Zahl der Viewports stimmt in jedem Schritt (2, 3, 2, 1). Auf den echten Monitoren ging dabei nichts auf, zu hören war nichts.

WAV-Export und Klang nach dem Neustart gehören zu den Paketen E und Q; dieses Paket prüft, dass die Einstellungen Sichern und Neu-Öffnen überstehen.

## Bilder

`docs/bilder/geraete/eq/`, je Szene `…-DP-2.png` (ppp 1,7) und `…-HDMI-A-1.png` (ppp 1,0). Erzeugt mit `cargo run -p osynth --example eq_bild -- <ordner> <breite> <höhe> <ppp> <szene>`.

| Bild | Zeigt |
|---|---|
| `fenster` | Fenster allein (980 × 604): Hochpass, Tiefen-Shelf, zwei Glocken (eine dynamisch an der Sidechain), Höhen-Shelf, ausgeschaltete Kerbe, Spektrum vor, nach, Sidechain |
| `fenster-band` | Glocke gewählt, Band-Bedienfeld offen |
| `fenster-band-gross` | dasselbe bei 1500 × 900: Das Display wächst, die Bedienelemente behalten ihre Größe |
| `fenster-dynamik` | dynamisches Band gewählt, zweite Zeile des Bedienfelds |
| `fenster-leer` | neu eingefügt, ohne Daten aus der Engine |
| `fenster-umgangen` | Gerät umgangen, alles gedimmt |
| `app-fenster` | ganze App, Fenster eingebettet über dem Arrangement |
| `kette` | Geräte-Kette mit Kurzfassung des EQ, daneben der Kompressor (Platzhalter von UK) |
| `mixer` | EQ-Vorschau im Kanalzug, leere Felder „EQ“, umgangener EQ auf „Lead“ |
| `mixer-viele` | 17 Spuren, 2 Busse, Master |
| `menue` | Plugin-Menü mit der Gruppe „OSYNTH“ |
| `leiste` | Leiste „Plugins“ mit dem Abschnitt „OSYNTH“ |

Das Spektrum in den Bildern kommt nicht aus der Engine. `eq_bild` legt ein eigenes `Geteilt` an und füllt dessen Abgriffe mit erzeugtem Material. In der App reicht `eigen::anzeige_vorgeben` dieses `Geteilt` an das Fenster (Test-Naht, im Programm ruft sie niemand auf).

Ich habe jedes Bild angesehen und nachgebessert: Rand im Fenster-Bild (kittest lässt 8 Punkte frei), Bandlinien färbten die 0-dB-Linie über die ganze Breite, Einträge im Plugin-Menü standen mittig statt links, Skala am Fader auf dem kleinen Monitor zu eng.

## Was offen ist

- **Fenster bleibt über OSYNTH (Entscheidung 19): gebaut, am Bildschirm ungeprüft.** winit kann unter Wayland weder „immer oben“ noch ein Elternfenster. Ich nehme denselben Weg wie die Plugin-Fenster: ein KWin-Skript (`eigen/ebene.rs`), das Fenster mit der `app_id` `osynth-geraet` oben hält, solange OSYNTH, ein Geräte-Fenster oder ein Plugin-Fenster aktiv ist. Das Skript ist syntaktisch geprüft (`node --check`). Ob es am echten KWin greift, konnte ich nicht sehen, weil hier keine Fenster auf den Monitoren aufgehen dürfen. Bitte einmal von Hand prüfen. `OSYNTH_GERAETE_FENSTER=normal` schaltet es ab.
- **Echte Fenster sind nur im Rauchtest gelaufen.** Anlegen, zwei gleichzeitig, Schließen, Verschwinden des Geräts sind belegt. Maus und Tastatur im echten Fenster hat niemand bedient. Der Inhalt ist derselbe Code wie im eingebetteten Fenster, das die Tests bedienen; nur das Weiterreichen der Kürzel und `eigen::haelt` laufen ausschließlich im echten Fenster.
- **Taskleiste.** Die Geräte-Fenster haben die `app_id` `osynth-geraet`, damit das Skript sie erkennt. Ohne passende `.desktop`-Datei zeigt KDE dafür kein OSYNTH-Symbol. `packaging/` ist tabu, das muss der Hauptagent entscheiden.
- **Fenstergröße über den Neustart hinaus.** Gemerkt wird für die Sitzung (egui-Speicher). Dauerhaft gehört sie in die Einstellungen, die nicht zu diesem Paket gehören.
- **Kosten der sofort gezeichneten Viewports.** Malt ein Geräte-Fenster neu, malt auch das Hauptfenster neu. Beim Abspielen malt das Hauptfenster ohnehin jedes Bild. Die Alternative `show_viewport_deferred` braucht ein Projekt hinter einem `Arc<Mutex>` und greift damit tief in `app.rs`.
- **Auf diesem Branch ohne Paket E:** Die Engine meldet eigene Geräte als Fehler („laufen in der Engine, nicht in einem Plugin-Prozess“), also roter Punkt im Insert und eine Meldung. Mit E gemergt ist das weg (so sind die Bilder entstanden).
- **Nicht gebaut, vom Vorbild bekannt:** mehrere Bänder zugleich auswählen, Solo eines Bands, Kopieren und Einfügen von Bändern, EQ Sketch, Klaviatur, Spectrum Grab, Anzeigebereich wächst von selbst, Einstellungen des Analyzers (Bereich, Tempo, Neigung, Einfrieren), Zoom der Frequenzachse. Das ist OSY-59.
- **Kanäle Links, Rechts, Mitte, Seite:** Der Punkt trägt den Buchstaben, die Kurve zeichnet alle Bänder zusammen, weil `soll::gesamt_db` den Kanal nicht unterscheidet.
- **Inhalt des Kompressor-Fensters** ist der Platzhalter von UK. Die kleinste Fenstergröße des Kompressors steht fest in `eigen/mod.rs` (640 × 464); UK kann dort eine eigene Konstante eintragen.
- **Automation:** `zeigen` und `bedient` reichen nur durch. Band anlegen und löschen meldet nichts an `bedient` (kein Regler).

## Annahmen (von der Recherche nicht belegt)

- Der Punkt eines Shelfs und einer Kippe steht auf der Höhe seines Gains, nicht auf der Kurve. Die Kurve hat bei der Bandfrequenz den halben Gain bzw. 0 dB.
- `anzeige.band_dyn_db` zählt unskaliert zum skalierten Gain (`gain_db · skalierung + band_dyn_db`). Rechnet Paket Q anders, ist das eine Zeile in `eq.rs`.
- Grenzen für die Art eines neuen Bands (20 Hz, 50 Hz, 12 kHz, 20 kHz). Das Handbuch sagt nur „ganz links“, „ganz rechts“ und „an den Enden der Kurve“. Sie stehen als Konstanten oben in `eq.rs`.
- Wechselt die Art zwischen „mit Flanke“ und „ohne“, beginnt Q beim Standard der neuen Art (0,707 bzw. 1), weil Q dort etwas anderes bedeutet.
- Analyzer: oberer Rand −10 dB, unterer −100 dB (mit der Neigung aus `Spektrum`), FFT 8192. Das Vorbild nennt 90 dB Bereich als Standard, aber keinen Bezugspegel.
- Mausrad: eine Raste ändert Q um den Faktor 2^(1/8), mit Umschalt 2^(1/40). Im Handbuch steht keine Zahl.

## Vertragsänderungen

- `eq::KURZ_BREITE` ist 410 statt 294 (Signatur gleich, Wert geändert). Bei 294 bleiben für die Kurve 274 Punkte, das ist für ziehbare Punkte zu eng. 410 ist die Breite eines Geräts mit vier Makrospalten aus Version F. Der Wert des Kompressors bleibt, wie UK ihn setzt.
- `Umfeld`, `zeigen`, `bedient`, `fenster`, `kurz`, `vorschau`, `GRUNDGROESSE` unverändert.
- Dazugekommen in `eigen` (alles additiv): `oeffnen`, `schliessen`, `ist_offen`, `fenster_zeigen`, `pflegen`, `einrichten`, `plugin_infos`, `haelt`, `tastatur_hier`, `anzeige_vorgeben`, `inhalt` mit `Inhalt`, `kurz`, `kurz_breite`, `eq_feld`, `eq_feld_hoehe`, `eq_feld_sichtbar`, `insert_plaetze`, `menue_zeile`, die Konstanten `INSERT_EINFACHKLICK_OEFFNET`, `EQ_FELD_IMMER`, `WEITERGEREICHT`, `KOPF_H`, `FENSTER_APP_ID`.
- Bestand: `geraete::sidechain_zeile` ist `pub(crate)`. `geraete::sidechain_feld` liefert für eigene Geräte immer (sichtbar, bedienbar), auch bevor die Engine den Neben-Eingang meldet. Neu `geraete::fenster_oeffnen_von`. `mixer::insert_slot` hat einen Parameter mehr (privat).
- Verhalten im Mixer: Kanalzüge unter 440 Punkten Höhe zeigen drei Insert-Plätze statt vier (siehe Frage 4).
- Keine Änderung an `osynth-modell`, `osynth-geraete`, `osynth-engine`.

## Fragen an Steven

Gebaut ist jeweils der erste Weg. Jede Entscheidung steht als Konstante oder getrennte Funktion an einer Stelle.

1. **Band-Bedienfeld schwebend oder als feste Leiste?** Gebaut: schwebend unten im Display unter dem gewählten Punkt, wie im Vorbild. Ohne Auswahl gehört das ganze Fenster der Kurve (`fenster-DP-2.png` gegen `fenster-band-DP-2.png`). Alternative: eine feste Leiste zwischen Display und Fußleiste, immer sichtbar. Dann verdeckt nichts den unteren Teil der Kurve, aber das Display verliert dauerhaft 54 bis 96 Punkte Höhe.
2. **Einfacher Klick auf den Insert eines eigenen Geräts.** Gebaut: tut nichts, erst der Doppelklick öffnet (deine Vorgabe). Fremde Plugins öffnen weiter beim ersten Klick. Alternative: `INSERT_EINFACHKLICK_OEFFNET = true`, dann verhalten sich beide gleich wie in Logic.
3. **EQ-Feld im Mixer immer oder nur mit EQ?** Gebaut: immer, leer mit „EQ“ beschriftet, Klick fügt ein (Logic). Alternative: `EQ_FELD_IMMER = false` zeigt es nur auf Kanälen mit Kanal-EQ. Dann stehen die Fader benachbarter Kanäle nicht mehr auf einer Höhe; dafür müsste der Mixer das Feld überall freihalten, sobald ein Kanal einen EQ hat.
4. **Kleiner Monitor: drei Inserts und EQ-Feld.** Auf HDMI-A-1 ist der Kanalzug im Ausgangszustand 384 Punkte hoch. Mit vier Inserts und EQ-Feld blieben dem Fader 67 Punkte, die Skala lief ineinander. Gebaut: Unter 440 Punkten zeigt der Kanalzug drei Inserts (weitere hinter „+N weitere“) und ein flacheres EQ-Feld, der Fader behält 91 von vorher 98 Punkten (`mixer-HDMI-A-1.png`). Auf DP-2 bleiben vier Inserts. Alternative: immer vier Inserts und ein kürzerer Fader, oder das EQ-Feld auf niedrigen Kanalzügen weglassen.
5. **Wo landet der Kanal-EQ beim Klick auf das leere Feld?** Gebaut: am Ende der Kette. Alternative: an erster Stelle hinter dem Instrument, wie viele es von Hand ordnen.
6. **Doppelklick auf einen Punkt.** Gebaut: Wert eintippen, Tab geht weiter (Vorbild). Zurücksetzen ist Doppelklick oder Strg-Klick auf den Regler im Bedienfeld, wie bei allen Reglern in OSYNTH. Alternative: Doppelklick auf den Punkt setzt den Gain auf 0 dB.
7. **Mausrad bei Hoch- und Tiefpass.** Gebaut: schaltet die Flanke in Stufen (Vorbild), Q liegt dort auf dem senkrechten Ziehen. Alternative: Mausrad ist überall Q, wie der Auftrag es wörtlich sagt.
8. **Art eines neuen Bands nach Frequenz.** Gebaut: unter 50 Hz Tiefen-Shelf, über 12 kHz Höhen-Shelf, ganz außen die Pässe. Wer bei 40 Hz eine Glocke will, stellt die Art im Bedienfeld um. Alternative: Shelf erst unter 30 Hz und über 16 kHz.
9. **Welche Kürzel reicht das Geräte-Fenster weiter?** Gebaut: Leertaste, Strg+Z, Strg+Umschalt+Z, Strg+S. Alternative: alle Kürzel außer Entf und Esc, wie in Logic. Dann schaltet ein versehentliches R im EQ-Fenster die Aufnahme ein.
10. **Sidechain-Schalter des Analyzers ohne Quelle.** Gebaut: bleibt bedienbar, der Tipp erklärt, dass oben eine Quelle fehlt. Alternative: ausgegraut, solange keine gewählt ist.

## Testschritte für Steven von Hand

Ohne Ton, außer in Schritt 9.

1. `osynth` starten, Audiospur anlegen. Im Mixer steht oben im Kanalzug das Feld „EQ“. Klick darauf: Im Insert darunter steht „Kanal-EQ“, das Feld zeigt eine flache Linie.
2. Doppelklick auf das Feld oder auf den Insert: Ein eigenes Fenster „Kanal-EQ – Audio 1“ geht auf. Größe ändern: Das Display wächst mit, Regler und Schrift bleiben gleich groß.
3. Doppelklick ins Display bei 1 kHz, etwas über der Mitte: Glocke mit Punkt „1“, unten erscheint das Bedienfeld. Punkt ziehen, mit Umschalt, mit Alt, mit Strg. Mausrad über dem Punkt.
4. Doppelklick ganz links und ganz rechts: Hochpass und Tiefpass. Bei 30 Hz und bei 15 kHz: Shelfs.
5. Rechtsklick auf einen Punkt: Art, Flanke, Kanal, „Dynamisch machen“. Am dynamischen Band die Marke unter dem Punkt ziehen.
6. Doppelklick auf einen Punkt, „250“ tippen, Tab, „−3“, Enter.
7. Entf löscht das gewählte Band. Strg+Z holt es zurück, auch wenn das EQ-Fenster den Fokus hat. Die Leertaste startet dort die Wiedergabe.
8. Liegt das EQ-Fenster über dem OSYNTH-Fenster, auch nach einem Klick ins Hauptfenster? Bleibt ein Plugin-Fenster (z. B. Pro-Q 4) über beiden? Das ist der ungeprüfte Punkt aus „Was offen ist“.
9. Mit Ton, leise anfangen (mit Paket E und Q): Loop abspielen, im Fenster laufen die Spektren vor und nach dem EQ. Am Gerät oben „Sidechain“ auf eine andere Spur stellen: Deren Spektrum erscheint als blaugrüne Linie. Schalter „Vor“, „Nach“, „Sidechain“ in der Fußleiste.
10. Reiter „Geräte“: Der Kanal-EQ zeigt seine Kurve, Punkte lassen sich dort ziehen, Doppelklick öffnet das Fenster. „+“ am Ende der Kette: Gruppe „OSYNTH“ steht oben.
11. Leiste „Plugins“: Abschnitt „OSYNTH“. „Kompressor“ auf eine Spur ziehen.
12. Strg+S, Programm beenden, neu starten: EQ und Bänder sind da, der Mixer zeigt die Kurve.
13. Gerät entfernen (Rechtsklick auf den Insert), solange sein Fenster offen ist: Das Fenster schließt sich.
