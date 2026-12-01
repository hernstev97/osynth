# Paket Q: EQ-DSP und Filter-Bausteine (OSY-29)

Stand 01.12.2026. Branch `feat/osy-29-eq-dsp`, abgezweigt von `feat/osy-29-eigene-geraete` (`a7da8d8`). Der letzte Commit steht in der Abschlussnachricht und in `git log`.

Meilenstein 1 (Bausteine) liegt als eigener Commit `985e2cb` vor, damit Paket K ihn früh übernehmen kann.

## Was fertig ist

**Bausteine** (`crates/osynth-geraete/src/bausteine/`, `src/messung.rs`)

- `filter.rs`: Entwurf und Rechnung aller Filterarten nach den Formeln aus `eq/soll.rs`: Glocke, Tiefen- und Höhen-Shelf, Hoch- und Tiefpass, Kerbe, Bandpass, Kippe, Ordnung 1 bis 16.
  - `Entwerfer::neu(abtastrate)`, `entwerfen(&Vorgabe, &mut Satz)` ohne Speicherreservierung; `Satz::antwort(f, abtastrate) -> Komplex` für den Vergleich mit dem Soll; `Vorgabe::soll(f)` ist das analoge Vorbild.
  - `Kaskade` (bis zu 16 Abschnitte zweiter Ordnung, Zustand in `f64`, zwei Kanäle), `Abschnitt`, `Koeffizienten`. `Kaskade::ziel(&satz, schritte)` gleitet linear zu neuen Koeffizienten, `setzen` setzt sofort.
  - `Entwerfer::ohne_korrektur` für Hilfsfilter (Detektor, Sidechain-Filter): ein Abschnitt je Teilfilter.
- `glaettung.rs`: `Rampe` (linear, feste Zeit, kommt genau an), `LogRampe` (Hz, Güte), `Einpol`, `db_zu_faktor`, `faktor_zu_db`.
- `messung.rs`: Sinus, Impuls, Effektivwert, Betrag und Phase bei einer Frequenz (`zeiger`, `uebertragung`), Frequenzgang aus einer Impulsantwort, THD+N, Zipper-Maß, Spektrum, CSV und JSON.

**Kanal-EQ** (`crates/osynth-geraete/src/eq/`: `mod.rs`, `band.rs`, `dynamik.rs`)

- 24 Bänder, alle Arten und Flanken des Modells, Kanalwege Stereo, Links, Rechts, Mitte, Seite.
- Skalierung, Ausgang, Frequenz, Gain, Q und Dynamik gleiten in 20 ms. Band an/aus, anlegen/löschen, Wechsel von Art, Flanke oder Kanal blenden in 5 ms aus und wieder ein. `einrasten` setzt alles sofort.
- Dynamische Bänder (Glocke, Shelf) auf das eigene Signal oder die Sidechain, mit Schwelle von Hand oder automatisch, Attack, Release; der Versatz steht in `Anzeige::band_dyn_db`.
- Latenz 0. Wirkt kein Band, bleibt das Signal bitgleich und der EQ kostet nichts.
- `Rechenmodus` als Naht für die lineare Phase (heute nur `MinimalPhase`).

**Messbericht**: `docs/messungen/geraete/eq/bericht.md` mit Bildern und Tabellen, erzeugt von `examples/messung_eq.rs` und `tools/geraete_kurven.py`.

## Wie die Filter die Soll-Kurven treffen

Ein einzelner Biquad kann ein analoges Vorbild nahe Nyquist grundsätzlich nur auf einige Zehntel dB treffen. Ich habe vor dem Bau die bekannten Wege durchgerechnet (Vorstudie mit numpy): mit den Polen aus der Impulsinvarianz wie bei Vicanek und frei angepasstem Zähler bleiben bei 44,1 kHz 0,2 bis 0,5 dB Fehler bis 20 kHz, der beste überhaupt mögliche Biquad liegt bei 0,05 bis 0,2 dB. Ein Filter vierter Ordnung trifft dieselbe Glocke auf unter 0,002 dB.

Gebaut ist deshalb:

1. Je analogem Teilfilter ein **Hauptabschnitt**: Pole per Impulsinvarianz, Zähler nach kleinsten relativen Fehlerquadraten an bis zu 13 Stützstellen (Gleichanteil bzw. Nullstellen bei 0 Hz exakt).
2. Ein **Korrekturabschnitt**, nur wo der Hauptabschnitt allein um mehr als 0,002 dB abweicht: zwei feste reelle Pole bei z = −0,3 und z = −0,7 und ein gemeinsamer Zähler vierten Grades. Hintergrund: `|H|²` hat als Funktion von sin²(ω/2) bei Nyquist einen Wurzel-Verzweigungspunkt; Pole und Nullstellen auf der negativen reellen Achse bilden ihn nach. Die Aufgabe bleibt linear (vier Unbekannte), danach eine Nullstellensuche vom Grad 4.
3. Absenkungen sind der exakte Kehrwert der Anhebung (Pole und Nullstellen getauscht).
4. Gerechnet wird als Zustandsvariablenfilter mit Trapez-Integratoren in `f64`; jeder Biquad lässt sich so schreiben. Die Struktur bleibt stabil, wenn sich Koeffizienten in jedem Sample ändern.

Abgeglichen wird bis `min(30 kHz, 0,907 · fs/2)`, also 20,0 kHz bei 44,1 kHz. Kein Oversampling, keine Latenz.

## Die drei wichtigsten Messergebnisse

1. **Frequenzgang:** Glocke und Shelf weichen bis 20 kHz höchstens 0,005 dB (Glocke) bzw. 0,034 dB (Höhen-Shelf 20 kHz, 96 dB/Okt, 44,1 kHz) vom Soll ab, gemessen am Gerät bei 44,1, 48 und 96 kHz mit Bändern bis 20 kHz. Ziel war 0,1 dB. Über alle Arten und Flanken liegen 488 von 495 Fällen unter 0,1 dB.
2. **Sauberkeit:** Durchlass bitgleich, THD+N −148 bis −153 dB (das ist die Grenze der `f32`-Schnittstelle), auch bei 20 Hz mit Q 30 und 192 kHz. Stille bleibt genau 0. Latenz 0.
3. **Bewegung:** Parameterfahrten ohne Zipper (−105 dB und weniger außerhalb des Tons), Umbau ohne Knacken, Ergebnis bitgleich bei jeder Blockgröße; dynamische Bänder folgen der Kennlinie auf unter 0,001 dB und regeln einen Dauerton ohne messbare Seitenbänder (−145 dB).

## Leistung

Stereo, Rauschen, Blöcke von 256 Samples, beste von fünf Messungen. Die Maschine war von anderen Aufträgen belastet.

| Fall | 48 kHz | 96 kHz |
|---|---:|---:|
| ohne Bänder oder alle aus | 3,3 ns je Sample | 3,3 ns |
| 8 Glocken (60 Hz … 12 kHz), ruhend | 58 ns (0,28 % eines Kerns) | 53 ns (0,51 %) |
| typisch (Hochpass, Shelves, 4 Glocken, Tiefpass) | 62 ns (0,29 %) | 54 ns (0,52 %) |
| 8 Glocken, alle fahren in jedem Block | 426 ns (2,0 %) | 321 ns (3,1 %) |
| 24 Bänder mit 96 dB/Okt | 915 ns (4,4 %) | 783 ns (7,5 %) |
| 24 dynamische Glocken auf Rauschen | 447 ns (2,1 %) | 426 ns (4,1 %) |

Ein Abschnitt zweiter Ordnung kostet rund 3,6 ns je Stereo-Sample. Ein Entwurf kostet 0,28 µs (ein Abschnitt), 0,9 µs (mit Korrektur), 6,5 µs (Shelf mit 96 dB/Okt, 16 Abschnitte). Kein Speicher im Audio-Weg (`tests/eq_echtzeit.rs`).

## Wie getestet

```text
cargo test -p osynth-geraete              59 Tests bestanden, 1 übersprungen (Übersicht mit --ignored)
cargo test -p osynth-geraete --release    dasselbe, rund 35 s
cargo run --release -p osynth-geraete --example messung_eq
python3 tools/geraete_kurven.py
OSYNTH_THIRD_PARTY=… cargo check -p osynth-engine    baut gegen das Paket
```

- Alle EQ-Tests unter `crates/osynth-geraete/tests/eq_*.rs` laufen über `Instanz::prozess`, also durch das echte Gerät mit Parameter-Abgleich wie in der Engine.
- `eq_echtzeit.rs`: 24 Bänder, 4000 Blöcke wechselnder Größe, Fahrten, Umbau, Anlegen und Löschen, Dynamik mit Sidechain, Automation über normierte Werte, alles unter `assert_no_alloc`. Gegenprobe gemacht: Eine absichtliche Reservierung bricht den Test ab.
- Welche Eigenschaft welcher Test mit welchem Grenzwert sichert, steht am Ende von `docs/messungen/geraete/eq/bericht.md`.
- Neustart und Export betreffen dieses Paket nicht; das prüft Paket E. Dafür wichtig: Der EQ rechnet unabhängig von der Blockgröße bitgleich (Test `blockgroesse_aendert_das_ergebnis_nicht`), Wiedergabe und Export können sich also nicht durch andere Blockgrößen unterscheiden.

## Messkurven

`docs/messungen/geraete/eq/`:

- `bericht.md`: Zusammenfassung mit allen Bildern.
- `frequenzgang_44100.png`, `frequenzgang_48000.png`, `frequenzgang_96000.png`: jede Art gegen das Soll.
- `abweichung_44100.png`, `abweichung_48000.png`, `abweichung_96000.png`: gemessen minus Soll.
- `korrektur_44100.png`: mit und ohne Korrekturabschnitt.
- `flanken.png`, `fahrten_spektrum.png`, `dynamik_kennlinie.png`, `dynamik_zeiten.png`.
- `tabellen.md`, `abweichungen.csv` (alle 495 Fälle) und die JSON-Dateien mit den Rohzahlen.

## Was offen ist und warum

1. **Hochpass mit der Eckfrequenz bei 16 bis 20 kHz:** bis 0,23 dB Abweichung bei 44,1 kHz (0,10 dB bei 48 kHz). Grund: Die Nullstellen bei 0 Hz stehen fest, der Hauptabschnitt hat nur eine freie Größe, und die Fehler von bis zu acht Teilfiltern addieren sich. Ausweg: zweite freie Größe für Pässe nahe Nyquist oder Abgleich über die ganze Kaskade. Nicht gebaut, weil ein Hochpass dort kein üblicher Fall ist.
2. **Oberhalb der Abgleichgrenze** (20 kHz bei 44,1 kHz, 30 kHz bei 96 kHz) ist die Kurve frei und weicht bis Nyquist um 0,2 bis 1,6 dB vom Soll ab (Tiefpass bis 3,5 dB im Sperrbereich). Das ist bei einem reellen digitalen Filter ohne Latenz nicht zu ändern. Die Oberfläche zeichnet das Soll bis 30 kHz; bei 44,1 und 48 kHz stimmt die Zeichnung über der Abgleichgrenze also nicht ganz.
3. **Phase nahe Nyquist:** Ein Band bei 10 kHz liegt bei 44,1 kHz an 20 kHz 12° neben dem analogen Vorbild (bei 96 kHz 2,7°). Für die analoge Phase braucht es eine Korrektur mit Latenz (OSY-59).
4. **Verteilung der Nullstellen auf Haupt- und Korrekturabschnitt** kann bei einem Band nahe Nyquist während einer Fahrt wechseln (zwei reelle Nullstellen werden ein komplexes Paar). Die Gesamtkurve bleibt dabei stetig, die beiden Abschnitte tauschen aber ihre Rollen; die Koeffizienten gleiten in 16 Samples um. In den Fahrten-Tests und in 4000 Blöcken wilder Modulation ist nichts Hörbares oder Messbares aufgetreten. Wer bei OSY-59 Bänder über 14 kHz schnell moduliert, sollte das noch einmal gezielt messen.
5. **Rechenzeit:** Keine SIMD-Fassung, kein Schlafmodus bei Stille (die Bänder rechnen dann mit rund 80 ns je Sample weiter), der Entwurf sucht die Nullstellen jedes Mal neu (ein Warmstart aus dem letzten Entwurf würde die 0,9 µs etwa halbieren). Alles nicht nötig für die genannten Zahlen.
6. **Messung der Rechenzeit** lief auf einer belasteten Maschine; die Werte schwanken um einige Prozent. Der Vergleich mit und ohne den eigenen Denormal-Schutz ist als A/B-Messung im Wechsel gemacht: Er kostet 3 % (24 Bänder mit 96 dB/Okt) bis 9 % (8 Glocken).
7. Für den Ausbau zu OSY-59 nicht gebaut: lineare Phase und eine Phasenkorrektur („Natural Phase“), Zwischenflanken, Brickwall, Allpass, flache Kippe mit Flanke, Gain-Q-Kopplung, Auto Gain, Band abhören, freie Grenzen des Detektors, spektrale Dynamik, Sättigung. Die Bausteine tragen das: Der Entwurf nimmt beliebige analoge Teilfilter erster und zweiter Ordnung (`Entwerfer::teil`), die Kaskade jede Zahl davon bis 16 Abschnitte.

## Annahmen (was die Recherche nicht belegt)

Alles zur Dynamik ist eigener Entwurf, weil FabFilter Detektor, Zeitkonstanten, Knie und die Regel der automatischen Schwelle nicht veröffentlicht. Die Stellgrößen stehen als Konstanten oben in `eq/dynamik.rs`.

- **Detektorfilter:** Glocke → Bandpass vierter Ordnung bei der Bandfrequenz, so breit wie das Band (Güte begrenzt auf 0,5 bis 12). Tiefen-Shelf → Tiefpass, Höhen-Shelf → Hochpass vierter Ordnung an der Shelf-Frequenz.
- **Quelle:** der Eingang des EQ vor allen Bändern (wie im Handbuch von Pro-Q beschrieben), bei „Sidechain“ die externe Sidechain, in beiden Fällen nach dem Kanalweg des Bands (Mitte-Band hört die Mitte). Stereo-Bänder hören das Mittel der Leistung beider Kanäle.
- **Pegel:** 0 dBFS entspricht einem Sinus mit der Spitze 1 im Band. Glättung über 1,5 Perioden der Bandfrequenz (1 bis 30 ms).
- **Kennlinie:** unter der Schwelle nichts; darüber wächst der Versatz bis zur vollen Dynamik, die 12 dB über der Schwelle erreicht ist (bei mehr als 12 dB Dynamik entsprechend später, höchstens 1 dB Versatz je dB Pegel); Knie von 6 dB an beiden Enden.
- **Zeiten:** `attack_ms` und `release_ms` sind Zeitkonstanten (63 % des Wegs). Attack gilt, wenn der Betrag des Versatzes wächst.
- **Automatische Schwelle:** der über 3 s gemittelte Pegel des Detektorsignals; Pausen unter −80 dBFS zählen nicht. Das Band reagiert also auf das, was lauter ist als der Durchschnitt, und gewöhnt sich an einen dauerhaft lauteren Pegel.
- **Skalierung:** wirkt auf Gain und Dynamik gemeinsam: wirksamer Gain = (Gain + Versatz) · Skalierung. `Anzeige::band_dyn_db` enthält den Versatz schon mit Skalierung; die Oberfläche zeichnet `soll::band_gain(e, b) + band_dyn_db[platz]`.
- **Glättungszeiten:** 20 ms für Regler, 5 ms je Blende, Takt 16 Samples. Nach Gehör zu prüfen.
- **Korrekturpole** (−0,3 und −0,7) und die Schwelle 0,002 dB sind durch Probieren über viele Einstellungen gewählt, nicht hergeleitet.
- Die Formeln aus der Recherche (Vicanek) sind nicht übernommen, nur der Gedanke der Impulsinvarianz für die Pole; der Zähler und der Korrekturabschnitt sind eigene Rechnung und durch Messung belegt.

## Vertragsänderungen

- `crates/osynth-geraete/src/lib.rs`: eine Zeile `pub mod messung;` (im Auftrag verlangt, rein additiv).
- `eq/soll.rs`: unverändert. Kein Fehler gefunden; ein Test (`eq::band::tests::vorgabe_der_bausteine_ist_die_soll_kurve`) hält die Formeln der Bausteine und `soll.rs` deckungsgleich.
- Keine Signatur geändert, keine Parameter-ID verschoben, `Cargo.toml` und das Modell unberührt.
- Neu und öffentlich: `bausteine::filter`, `bausteine::glaettung`, `messung`, `eq::band`, `eq::dynamik`, `eq::{TAKT, GLEITZEIT_S, BLENDE_S, Rechenmodus}`, `KanalEq::{modus, abschnitte}`.

Hinweise für die anderen Pakete:

- **Engine (E):** Der EQ verträgt jede Blockgröße bis `max_block` und rechnet davon unabhängig. Er schützt sich selbst vor denormalen Zahlen; `Schutz::an()` bleibt trotzdem richtig. Für zeitgenaue Automation `Instanz::parameter_normiert` an der richtigen Stelle im Block aufrufen (Block teilen); sonst gleitet der EQ ab dem Blockanfang.
- **Oberfläche (UQ):** siehe Skalierung oben. Ein Band mit 0 dB Gain und ohne Dynamik rechnet nicht; das muss die Oberfläche nicht wissen.
- **Kompressor (K):** Für ein Sidechain-Filter reicht `Entwerfer::ohne_korrektur`. `Kaskade::prozess_stereo` und `prozess_mono` nehmen `f64`. Koeffizienten im Audio-Thread neu rechnen ist erlaubt (keine Reservierung).

## Fragen an Steven

Der empfohlene Weg ist gebaut; die Alternative ist jeweils eine Konstante oder eine kleine, örtliche Änderung.

1. **Skalierung und Dynamik.** Gebaut: Die Gain-Skalierung wirkt auch auf die Dynamik, bei 0 % ist der EQ ganz flach. Alternative: Sie wirkt nur auf den eingestellten Gain, dynamische Bänder regeln dann auch bei 0 % weiter. Stelle: `Band::gain_wirksam` in `eq/band.rs`.
2. **Wie schnell die Dynamik voll greift.** Gebaut: volle Dynamik 12 dB über der Schwelle, weiches Knie. Alternative: ein eigener Regler dafür (wie eine Ratio) oder eine härtere Kennlinie, bei der die volle Dynamik schon 6 dB über der Schwelle anliegt. Bild: `docs/messungen/geraete/eq/dynamik_kennlinie.png`. Stelle: `SPANNE_MIN_DB` in `eq/dynamik.rs`.
3. **Automatische Schwelle.** Gebaut: Die Schwelle ist der Durchschnittspegel im Band; das Band greift bei allem, was lauter ist. Alternative: einige dB darunter, dann arbeitet das Band schon bei gleichmäßigem Material mit halber Dynamik. Stelle: `AUTO_VERSATZ_DB`. Pro-Q stellt im Auto-Modus auch Attack und Release selbst; hier gelten immer die eingestellten Zeiten.
4. **Umbau eines Bands.** Gebaut: aus- und wieder einblenden, zusammen 10 ms, in denen das Band kurz nicht wirkt. Alternative: altes und neues Filter 10 ms lang parallel rechnen und überblenden; ohne Lücke, kostet für diese Zeit die doppelte Rechenzeit und mehr Code. Hörbar wird der Unterschied vor allem bei einem tiefen Hochpass, dessen Flanke man umschaltet.

## Testschritte für Steven von Hand

Mit Ton, leise anfangen. Voraussetzung: Engine und Oberfläche der anderen Pakete sind zusammengeführt.

1. Kanal-EQ auf eine Spur mit vollem Mix legen, kein Band: Umgehen an und aus darf nichts ändern.
2. Glocke bei 12 kHz mit +12 dB und Q 1, dann ein Höhen-Shelf bei 16 kHz: Die Höhen sollen offen und breit klingen, nicht spitz. Zum Vergleich Pro-Q 4 mit denselben Werten im Modus „Zero Latency“ (Q-Werte lassen sich nicht eins zu eins übertragen).
3. Eine Glocke mit +18 dB greifen und schnell über das ganze Spektrum ziehen, dann Gain und Q schnell bewegen: kein Knistern, kein Knacken.
4. Bei laufender Musik ein Band an- und ausschalten, die Art und die Flanke wechseln, den Kanal auf Mitte und Seite stellen: kein Knacken.
5. Hochpass bei 30 Hz mit 96 dB/Okt auf einem Bass: Der Bass bleibt sauber, kein Rauschen, kein Brummen in Pausen.
6. Dynamik: Glocke bei 3 kHz auf einer Stimme, Dynamik −6 dB, Schwelle automatisch. Bei lauten Stellen senkt das Band ab, die Anzeige des Bands bewegt sich, in leisen Stellen nicht.
7. Sidechain: Glocke bei 80 Hz auf dem Bass, Dynamik −9 dB, Quelle Sidechain, als Sidechain die Bassdrum wählen: Der Bass weicht bei jedem Schlag.
8. Projekt sichern, neu öffnen, exportieren: klingt wie bei der Wiedergabe (prüft Paket E mit).
