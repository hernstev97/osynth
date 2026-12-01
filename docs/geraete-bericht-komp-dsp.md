# Abschlussbericht Paket K: Kompressor-DSP (OSY-58)

Stand 1. Dezember 2026.

- **Branch:** `feat/osy-58-komp-dsp` (abgezweigt von `feat/osy-29-eigene-geraete`, enthält per Merge den Stand von `feat/osy-29-eq-dsp` bis `b102c8d`)
- **Letzter Commit:** siehe `git log -1 feat/osy-58-komp-dsp` (dieser Bericht ist Teil des letzten Commits)
- **Messbericht mit Kurven:** [`docs/messungen/geraete/kompressor/bericht.md`](messungen/geraete/kompressor/bericht.md)

## Was fertig ist

Der Platzhalter ist ersetzt. `osynth_geraete::kompressor::Kompressor` rechnet den ganzen Signalweg:

Eingangspegel → Detektor (eigenes Signal oder externe Sidechain, Sidechain-Filter, Max/Summe, Peak/RMS beim Digital-Typ) → Kennlinie (Schwelle, Ratio, Knie, Reduktionsgrenze) → Ballistik (Attack, Release, Haltezeit, Release automatisch) → Faktor → Färbung des Typs → Make-up und Auto Gain → Verzerrung (Aus, Weich, Hart, Clip) → Mix → Limiter → Ausgangspegel. „Abhören“ legt das gefilterte Detektorsignal an den Ausgang.

### Bausteine (`crates/osynth-geraete/src/bausteine/`, jeder mit eigenen Tests)

| Datei | Inhalt |
|---|---|
| `huellkurve.rs` | Zeitkonstanten (63 %, sauber definiert), Peak- und RMS-Detektor, Stereo-Verknüpfung Max/Summe, geglätteter verzweigter und entkoppelter Detektor nach Giannoulis/Massberg/Reiss, programmabhängiges bzw. zweistufiges Release (`ZweiStufen`), Haltezeit als gleitendes Maximum (`GleitMaximum`), Spitzendetektor ohne Latenz, der auch zwischen den Samples misst (`WahreSpitze`) |
| `ueberabtastung.rs` | 2×, 4×, 8× mit Polyphasen-IIR-Halbbändern ohne Latenz (Sperrdämpfung über 100 dB, gemessen), dazu ein linearphasiges Halbband-FIR mit fester Latenz für spätere Geräte. Laufzeiten und die Wahl minimalphasig/linearphasig sind im Kopf der Datei begründet |
| `saettigung.rs` | Clipper mit einstellbarem Knie, tanh, kubischer Soft-Clip, jeweils mit Stammfunktion; ADAA erster Ordnung samt Ausgleich des Höhenabfalls; Erzeuger für genau die 3. und 5. Harmonische mit vorgebbarem Anteil; Antrieb für einen Ziel-Klirr bei tanh |

### Kompressor (`crates/osynth-geraete/src/kompressor/`)

| Datei | Inhalt |
|---|---|
| `schaltung.rs` | Die sieben Typen als **eine Tabelle** `SCHALTUNGEN` (Topologie, Detektor, Knie, Ratio-Gesetz, Reduktionsgrenze, Zeitfaktoren, Release-Form, Haltezeit, Bassgewichtung, Klirr). Hier wird ein Typ nachjustiert, wenn Messungen mit Plugin Doctor kommen. Jede Zeile ist mit B/M/A gekennzeichnet. Dazu `regler_verfuegbar(typ, param_id)` |
| `kennlinie.rs` | Statische Kennlinie vorwärts und „von hinten“ für die Feedback-Typen (gleiche Ruhelage), Reduktionsgrenze, `auto_gain_db` |
| `kern.rs` | Der Signalweg, in `f64`, ohne Speicherreservierung |
| `faerbung.rs` | Ungerade Harmonische als Zusatz zum unveränderten Signal (4-fach überabgetastet) |
| `verzerrung.rs` | Clipper Weich/Hart/Clip, 8-fach überabgetastet mit ADAA, trockener Weg durch dieselbe lineare Kette |
| `limiter.rs` | Limiter ohne Latenz |
| `naht.rs` | Zuschnitt der Bausteine von Paket Q (`glaettung::Rampe`, `filter::Kaskade`) auf den Kompressor. Keine eigene Filter- oder Glättungs-Bibliothek |

### Für die Oberfläche (Paket UK)

- `kompressor::kennlinie_db(e, ein_db)` und `minderung_db(e, ein_db)`: Signatur wie im Vertrag, rechnet jetzt je Typ (Knie fest oder vom Regler, wirksame Ratio, Reduktionsgrenze). Gemessene Abweichung zum Klang: höchstens 0,002 dB.
- `kompressor::regler_verfuegbar(typ, param_id) -> bool`: Knie nur bei Digital, Bus-VCA, Vintage-FET, Opto; Attack, Release und „Release automatisch“ bei allen außer Klassik-VCA; Messart nur bei Digital.
- `kompressor::auto_gain_db(e)`: der Wert, den Auto Gain gerade addiert (für eine Anzeige am Regler).
- `kompressor::Schaltung::von(typ)`: alle Eigenschaften eines Typs zum Nachlesen.
- Anzeige: `minderung_db` (Augenblick), `minderung_max_db` (Höchstwert bis zum Lesen), `detektor_db` (höchster Detektorpegel des Blocks; bei RMS der Effektivwert, bei externer Sidechain deren Pegel), `limiter_aktiv`.

## Die drei wichtigsten Messergebnisse

1. **Null-Test:** Ratio 1:1 ohne Make-up ergibt bei allen sieben Typen den Eingang **Bit für Bit**, auch mit Mix 50 % und Limiter unter seiner Schwelle. Kein Typ färbt, solange er nicht komprimiert.
2. **Kennlinie:** Messung und Anzeige (`kennlinie_db`) stimmen auf **0,002 dB** überein (553 Messpunkte, alle Typen).
3. **Sauberkeit:** Digital-Typ mit THD unter **−163 dB** und nichtharmonischen Anteilen unter **−112 dB** in allen Messfällen, auch 40 Hz mit Attack 0 ms und Release 5 ms. Gefärbte Typen: nichtharmonische Anteile unter **−74 dB** bei schnellsten Zeiten. Verzerrung „Clip“ 12 dB über der Decke: Aliasing im hörbaren Band **−94 bis −111 dB** (naives Abschneiden: −9 bis −42 dB).

Weitere Zahlen: Limiter ohne ein einziges Sample über der Schwelle; Mix 50 % weicht um −150 dBFS von der Summe ab (kein Kammfilter); Latenz 0; 64 ns je Stereo-Sample beim Digital-Typ, 126 bis 164 ns bei den gefärbten Typen.

## Wie getestet

```
cargo test -p osynth-geraete                    # 125 Tests, alle grün (davon Kompressor und meine Bausteine: 67)
cargo test -p osynth-geraete --release           # dasselbe, schneller
OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo check -p osynth-engine   # die Engine baut gegen das Crate
cargo clippy -p osynth-geraete --lib --test kompressor --test kompressor_echtzeit --example messung_kompressor   # keine Warnung in meinen Dateien
cargo run --release -p osynth-geraete --example messung_kompressor && python3 tools/geraete_kurven_kompressor.py
```

- `tests/kompressor.rs`: 25 Tests, je eine zugesicherte Eigenschaft mit Grenzwert (Null-Test, Kennlinie, Reduktionsgrenzen, Zeiten, Feedback-Verhalten, Sauberkeit, Färbung nach Tabelle, Aliasing, Auto Gain, Release automatisch, Limiter, Verzerrung, Mix, Sidechain, Max/Summe, Parameterfahrten, Umschalten, Stille, NaN, Latenz, Anzeige, Einrasten/Zurücksetzen/Blockgröße, 44,1 und 96 kHz, Regler ohne Wirkung).
- `tests/kompressor_echtzeit.rs`: `assert_no_alloc` um `Instanz::prozess` für alle Typen mit Parameterfahrten, Typwechseln, Automation, externer Sidechain, Umgehen. Eine Reservierung bricht den Testlauf ab (mit einer Gegenprobe geprüft, die nicht im Repo liegt, weil sie den Lauf abbricht).
- Tests in den Modulen: Bausteine (Hüllkurve 12, Überabtastung 6, Sättigung 7), Kompressor (Schaltung 5, Kennlinie 4, Limiter 2, Naht 3, Modul 2).
- Neustart und Export betreffen dieses Paket nicht (reine DSP, kein Zustand außerhalb des Modells).

**Bilder und Zahlen:** `docs/messungen/geraete/kompressor/` (16 PNG, 30 CSV, `ergebnisse.json`, `bericht.md`). Ich habe die Bilder angesehen: Kennlinie, Sprungantwort, Klirr, Aliasing und Sweep sind lesbar und zeigen, was der Text sagt.

## Was offen ist und warum

1. **Kein Vergleich mit dem Vorbild.** Logic läuft hier nicht. Kennlinien, Zeitkonstanten und Klirrwerte des Vorbilds sind nirgends veröffentlicht; belegt sind nur Rangfolgen und die Reduktionsgrenzen. Sobald jemand mit Mac und Plugin Doctor misst, lassen sich die Zahlen in `SCHALTUNGEN` in Minuten nachstellen.
2. **Zwei Rangfolgen der veröffentlichten Messung treffe ich nicht:** Der Opto-Typ ist hier bei 40 Hz und schnellsten Zeiten sauberer als dort („mäßig“), und unter Extremlast verzerren hier Bus-VCA, Studio-VCA und Studio-FET am stärksten, dort Opto und Bus-VCA. Grund: keine Zahlen, nur Stufen; ich habe nicht geraten, sondern die Stellschrauben in die Tabelle gelegt (Haltezeit, Klirranteil).
3. **Regelung ohne Überabtastung des Nutzsignals.** Der Faktor wird bei der einfachen Rate angewendet, damit das Signal durch kein Filter läuft (Latenz 0, bitgenauer Durchgang). Für stehende Töne oberhalb der Haltegrenze eines Typs entsteht dadurch nichts. Bei tiefen Tönen mit schnellsten Zeiten falten die sehr hohen Oberwellen der Regelung zurück (gemessen −100 bis −122 dB bei 40 Hz). Für Material mit harten Einsätzen habe ich kein eigenes Aliasing-Maß; die Messungen nutzen Sinustöne und Sweeps.
4. **Limiter ohne True-Peak-Garantie** (Grenze dessen, was ohne Vorausschau geht; im Messbericht mit Zahlen: bis +2,2 dB zwischen den Samples bei Musik mit harten Einsätzen).
5. **Decke der Verzerrung:** einzelne Samples bis +2,3 dB („Clip“) bzw. +3,2 dB („Weich“) über 0 dBFS bei stark übersteuertem Material. Siehe Frage 3.
6. **Messhelfer:** Mein Klirr-Maß (Harmonische und Fremdanteile getrennt, Ton genau auf einer FFT-Linie) liegt in `tests/kompressor_hilfe/mod.rs`, weil das gefensterte Spektrum in `messung.rs` von Paket Q diese Trennung nicht hergibt. Aus `messung.rs` nutze ich `Json` und `zipper_db`. Wenn der Hauptagent möchte, kann das Maß später nach `messung.rs` wandern (fremde Datei, darum nicht angefasst).
7. **`tools/geraete_kurven.py`** von Paket Q kam erst mit dessen letztem Commit; ich habe deshalb, wie im Auftrag erlaubt, `tools/geraete_kurven_kompressor.py` angelegt.

## Annahmen (was die Recherche nicht belegt)

Im Code stehen sie an der jeweiligen Stelle als „Annahme“ bzw. „(A)“. Alle Zahlen der Typen außer den Reduktionsgrenzen sind Annahmen.

**Signalweg**

1. Reihenfolge Verzerrung → Mix → Limiter (belegt ist nur: Make-up davor, Ausgangspegel zuletzt).
2. Der trockene Weg des Mix liegt hinter dem Eingangspegel. Mix ist eine lineare Überblendung.
3. Der Eingangspegel wirkt nicht auf die externe Sidechain.
4. Abhören schaltet das Sidechain-Filter mit ein, läuft durch den Ausgangspegel, aber nicht durch Limiter und Mix. Bei externer Sidechain hört man diese.
5. Die Bassgewichtung der Typen sitzt hinter dem Sidechain-Filter und ist beim Abhören nicht zu hören.
6. Feedback-Typen mit externer Sidechain regeln auf den um die eigene Pegelminderung gesenkten Sidechain-Pegel.
7. „Summe“ ist `(L + R) / 2`: Mono misst dann wie bei „Max“.
8. Die Aussage „FET kann nur abschwächen“ aus dem Handbuch hat keine Folge für die Rechnung (Make-up wirkt bei allen Typen).

**Kennlinie**

9. Größte Kniebreite 30 dB (Regler 1,0); quadratisches Knie nach Giannoulis u. a.
10. Feste Knie: Studio-VCA 12 dB, Studio-FET 6 dB, Klassik-VCA 10 dB.
11. „Umgekehrte Glockenkurve“ (Knie-Regler bei Digital, Ratio bei Studio-VCA): Der Regler wirkt an den Enden stärker als in der Mitte (`n + 0,5 · sin(2πn) / 2π`).
12. „Sanft logarithmisch“ (Ratio bei Opto): `R' = 1 + 20 · ln(1 + (R − 1) / 20)`; 30:1 wirkt wie 19:1.
13. Ratio-Abhängigkeit der Reduktionsgrenze als Potenzgesetz; Exponent 1,35 beim Studio-VCA aus dem einen gemessenen Punkt (1,3:1 → 5 dB), 0,6 beim Studio-FET („mittel“), 0,15 bei Digital und Klassik-VCA („schwach“).
14. Wie weich die Kennlinie in die Grenze läuft (hart bei den VCA-Typen, zur Hälfte weich bei Vintage-FET, zu 30 % bei Opto).

**Zeitverhalten**

15. Nennwert = Zeitkonstante bis 63 % beim Digital-Typ. Faktoren der anderen Typen: Studio-VCA Attack × 1,5 und Release × 0,7; FET-Typen × 0,5; Bus-VCA Release × 0,8; Opto Attack × 3.
16. **Haltezeit** je Typ (Digital 15 ms, Opto 10 ms, Studio- und Bus-VCA 5 ms, Vintage-FET 4 ms, Studio-FET 2 ms). Beim Digital-Typ stützt sie sich auf zwei Messungen am Vorbild (kaum Klirr bei 40 Hz mit schnellsten Zeiten; „vergleichsweise langsames Release“); belegt ist sie nicht.
17. Feedback als Schleife über den geschätzten geregelten Pegel mit dem Spitzenwerthalter davor (so bleibt die Ruhelage genau die angezeigte Kennlinie).
18. Klassik-VCA: Leistungsmittel 35 ms nach dem Handbuch der Hardware (für das Vorbild selbst nicht belegt). RMS-Zeit des Digital-Typs: 20 ms.
19. Release automatisch: nach Spitzen halbe Zeit, nach Dauerkompression vierfache Zeit, Übergang nach dem Dreifachen des Reglerwerts (100 ms bis 2 s). Beim Klassik-VCA ohne Wirkung.
20. Opto: Ein Drittel der Pegelminderung löst fünfmal langsamer als eingestellt (nichtlinear, aber nicht das zweistufige Release der Hardware).

**Färbung**

21. Beträge: Studio-VCA 0,06 % und Studio-FET 0,08 % je dB Pegelminderung, Bus-VCA 0,5 % und Vintage-FET 0,7 % fest, Opto 0,05 % plus Anteil beim Einsetzen, Klassik-VCA 0,01 % je dB zusätzlich zur Welligkeit seines Detektors. Anteil der 5. Harmonischen je Typ.
22. „Fest“ heißt hier: fester Anteil, sobald mindestens 1 dB gemindert wird. Das verbindet zwei Quellen, die sich widersprechen (Lagerfeldt: unabhängig von der Kompression; Hallum: ohne Kompression keine Färbung).
23. Die Färbung hängt nicht vom Pegel ab (das Signal wird auf seine Hüllkurve bezogen). Echte Schaltungen verzerren laute Signale stärker.
24. Bassgewichtung als Tiefen-Shelf bei 150 Hz im Detektor: 1 dB („klein“), 2 dB („mittel“), 4 dB („stark“).

**Ausgangsstufen**

25. Auto Gain wird auf die Reduktionsgrenze des Typs begrenzt (sonst überkompensiert die Formel bei Typen mit niedriger Grenze). Das Knie geht nicht ein.
26. Verzerrung: Kniebreiten von „Weich“ (−6 dB bis +3,5 dB) und „Hart“ (−1,4 dB bis +1,2 dB); der Zusatzpegel von 3 dB bzw. 1,5 dB wird hinter dem Clipper nicht zurückgenommen.
27. Limiter: Knie 2 dB, Haltezeit 10 ms, Release 40 ms nach einer Spitze und 250 ms nach anhaltendem Begrenzen.
28. Sidechain-Filter: 12 dB je Oktave bei Tief-, Hoch- und Bandpass.

## Vertragsänderungen

**Keine.** Keine Signatur geändert, keine Parameter-ID verschoben, kein Feld im Modell ergänzt. `lib.rs`, `osynth-modell` und `Cargo.toml` sind von mir unberührt.

- `Geraet::latenz` und `osynth_geraete::latenz` bleiben bei 0 für jede Einstellung. Die Engine muss wegen des Kompressors nie neu bauen.
- Erweiterungen (additiv): `kompressor::{regler_verfuegbar, auto_gain_db, Kennlinie, Schaltung, schaltung::*, limiter, verzerrung, faerbung}`, `bausteine::{huellkurve, ueberabtastung, saettigung}`. `KNIE_MAX_DB` gibt es weiter (jetzt in `schaltung.rs`, aus `kompressor` wieder exportiert).
- `kennlinie_db` rechnet jetzt je Typ. Wer die alte, typunabhängige Formel nachgebaut hat, sieht bei den Typen mit festem Knie oder Reduktionsgrenze andere Werte; das ist gewollt (Anzeige = Klang).

**Hinweis für Paket E (Engine):** Der Kompressor kommt auch ohne FTZ/DAZ zurecht (gemessen: Stille kostet im Mittel gleich viel, nur ein einzelner Block beim Ausklingen ist gut doppelt so langsam). Der Schutz je Block, wie im Vertrag vorgesehen, bleibt sinnvoll.

**Hinweis zum Modell (nicht geändert):** Die Voreinstellung der Messart ist im Modell „Peak“. Am Vorbild ist für den digitalen Typ „RMS“ als Voreinstellung gemessen. Ob das Modell folgen soll, entscheidet der Hauptagent bzw. Steven (Frage 6).

## Fragen an Steven

Gebaut ist jeweils der empfohlene Weg. Jede Alternative ist eine Zahl oder ein Schalter an einer Stelle.

1. **Rauschen der Vintage-Typen.** Am Vorbild rauschen Bus-VCA und Vintage-FET deutlich, Opto leicht. **Gebaut: kein Rauschen** (saubere Klangqualität). Alternative: ein schaltbares, sehr leises Rauschen je Typ (etwa −90 dBFS) als „Vintage“-Schalter. Das wäre näher am Vorbild, aber jeder Kanal mit diesem Kompressor hebt dann den Rauschteppich der Mischung.

2. **Reduktionsgrenzen wie beim Vorbild.** Jeder Typ kann höchstens so viel mindern wie am Vorbild gemessen (Vintage-FET nur 19 dB, Studio-FET 26 dB). **Gebaut: Grenzen wie beim Vorbild**, die Kurven-Anzeige zeigt sie. Alternative: alle Typen bis 48 dB frei. Dann klingen die Typen bei starker Kompression weniger eigen, aber niemand wundert sich, warum bei 30:1 „nichts mehr passiert“. Stelle: `Grenze::db` in `schaltung.rs`.

3. **Decke der Verzerrung.** **Gebaut: sauber, aber nicht fest.** Der Clipper erzeugt praktisch kein Aliasing, dafür liegen bei stark übersteuertem Material einzelne Samples bis 2 bis 3 dB über 0 dBFS; für eine feste Decke schaltet man den Limiter dahinter ein. Alternative: feste Decke bei 0 dBFS wie beim Vorbild (`DECKE_FEST = true` in `verzerrung.rs`); gemessen kommt dann fast das ganze Aliasing eines naiven Clippers zurück (−20 bis −50 dB statt −94 bis −136 dB). Dritte Möglichkeit, später: linearphasige Überabtastung mit gemeldeter Latenz (Größenordnung 2 ms).

4. **Haltezeit des Digital-Typs (15 ms).** **Gebaut: mit Haltezeit.** Damit klirrt der Digital-Typ auch bei Bässen mit schnellstem Release nicht (THD −165 dB bei 40 Hz; der Bus-VCA lag in derselben Messung ohne Haltezeit bei −23 dB), und das kürzeste Release wirkt wie 20 ms statt 5 ms. Alternative: ohne Haltezeit (`halten_ms: 0.0`); dann stimmt das Release auch bei 5 ms genau mit dem Regler, und schnelle Zeiten verzerren Bässe hörbar.

5. **Zusatzpegel der Verzerrung.** Am Vorbild hebt „Soft“ den Pegel um 3 dB und „Hard“ um 1,5 dB, auch für leise Signale. **Gebaut: wie am Vorbild.** Alternative: Pegel hinter dem Clipper wieder zurücknehmen, sodass das Einschalten nicht lauter macht. Das wäre angenehmer beim Vergleichen, weicht aber vom Vorbild ab.

6. **Voreinstellung der Messart.** Am Vorbild steht der digitale Typ ab Werk auf RMS, unser Modell auf Peak. **Unverändert gelassen** (Modell ist Vertrag). Alternative: Voreinstellung RMS; dann reagiert ein frisch eingefügter Kompressor etwa 3 dB später und etwas träger.

7. **Eigene Typnamen.** Die Namen stehen in `KompTyp::NAMEN_ZEILEN` („Klar Digital“, „VCA Studio“, „FET Studio“, „VCA Klassik“, „VCA Bus“, „FET Vintage“, „Opto Röhre“) und sind nicht meine Sache. Aus Sicht der DSP passen sie: Sie benennen die Bauart, nicht das fremde Gerät. Einziger Hinweis: „Opto Röhre“ hat hier keine Röhrenstufe im Signal (keine geraden Harmonischen, wie am Vorbild gemessen); „Opto“ allein wäre genauer.

8. **Verzerrung und Parallelmischen außerhalb des Geräts.** Mit eingeschalteter Verzerrung hat das Signal eine kleine, frequenzabhängige Laufzeit (0,1 bis 0,27 ms), die nicht als Latenz gemeldet wird. Der Mix-Regler im Gerät ist davon nicht betroffen. **Gebaut: 0 Samples Latenz in jeder Einstellung.** Alternative: linearphasig mit gemeldeter Latenz, sobald die Verzerrung an ist; dann baut die Engine beim Ein- und Ausschalten der Verzerrung neu, und `Instanz` müsste das umgangene Gerät verzögern (Vertragsänderung).

## Testschritte für Steven von Hand

Erst wenn Engine und Oberfläche zusammengeführt sind. **Leise anfangen** (Ausgang −30 dB, Ausgangsschutz an); Verzerrung und Make-up können laut werden.

1. Kompressor auf eine Schlagzeug-Spur. Schwelle −30 dB, Ratio 4:1. Der Zeiger schlägt aus; „Umgehen“ blendet ohne Knacken.
2. Ratio auf 1:1 drehen: Der Klang ist genau der der umgangenen Spur.
3. Nacheinander die sieben Typen wählen, bei laufender Musik. Kein Knacken beim Umschalten. Die FET-Typen packen Anschläge sichtbar schneller. Beim VCA Klassik bewirken Attack, Release und Knie nichts (die Oberfläche sollte sie sperren).
4. Ansicht „Kurve“: Schwelle, Ratio und Knie verändern die Kurve; der Punkt des Detektors liegt auf der Kurve. Beim FET Vintage knickt die Kurve nach 19 dB Minderung wieder nach oben.
5. Bass-Spur, Typ Klar Digital, Attack 0 ms, Release 5 ms: Der Bass bleibt sauber. Dasselbe mit FET Studio: Der Bass knurrt (gewollt).
6. Auto Gain 0 dB bei Schwelle −20 dB und 4:1: wird um 15 dB lauter. Vorher den Ausgang zurücknehmen.
7. Mix auf 50 %: klingt wie parallel gemischt, ohne hohlen Klang. Mix 0 %: wie umgangen.
8. Limiter an, Schwelle −6 dB, Make-up hochdrehen: Der Ausgangspegel bleibt bei −6 dB stehen, die Limiter-Lampe leuchtet.
9. Verzerrung „Weich“, „Hart“, „Clip“ mit hohem Make-up: zunehmend hart, ohne das scharfe Sirren eines digitalen Clippers bei Becken.
10. Sidechain: Bassdrum als externe Quelle auf eine Fläche. Die Fläche duckt sich im Takt. Sidechain-Filter Hochpass 300 Hz: Das Ducken wird schwächer. „Abhören“: Man hört die gefilterte Bassdrum statt der Fläche.
11. Schwelle, Make-up und Mix bei laufender Musik schnell bewegen: kein Zipper-Geräusch.
