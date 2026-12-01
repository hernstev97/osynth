# Bericht Paket UK: Oberfläche des Kompressors (OSY-58)

Stand 01.12.2026. Branch `feat/osy-58-ui-komp`, abgezweigt von `feat/osy-29-eigene-geraete`, mit `feat/osy-29-ui-eq` (Commit 27486e6, Fenster von Paket UQ) zusammengeführt. Der letzte Commit ist der, der diesen Bericht anlegt (`git log -1 feat/osy-58-ui-komp`).

## Was fertig ist

**`crates/osynth/src/eigen/rack.rs`**, die plastischen Bausteine. Alles ist im Code gezeichnet, es gibt keine Bilddatei.

- `Palette`: alle Farben an einer Stelle. `Palette::GRAPHIT` ist gebaut, `Palette::BLAUGRAU` ist die Alternative. `rack::palette_setzen` wählt für ein Bild eine andere.
- `Mass`: rechnet Grundmaße auf das Fenster um (alles mal Faktor, mittig eingepasst, Kanten aufs Pixelraster).
- `verlauf_flaeche`: konvexe Fläche mit beliebigem Farbverlauf und geglättetem Rand. Darauf bauen Kappe, Sockel, Tasten und Anzeigefeld auf. Schatten kommen aus egui (`RectShape` mit `blur_width`).
- `frontplatte` (Verlauf, gebürsteter Schimmer je Pixelzeile, Fase, vier Schlitzschrauben), `rille_v`/`rille_h`.
- `regler`: Drehregler mit Sockel, Fase, gedrehter Metallkappe, eingelassenem Zeigerstrich, Skalenstrichen und Zahlen rundum. Mit `stufen > 1` ist er ein Rastregler. Die Zahlen stehen alle gleich weit von ihren Strichen, egal wie breit sie sind (`beschriftung_ort`).
- `taste`, `umschalter`, `umschalter_anzeige` (flach in Tinte auf dem hellen Feld), `led`, `meter` (zwei Balken im Schacht, Skala +3 … −60, Spitzenmarke), `wertfeld`, `anzeigefeld`, `zeigerinstrument`.
- `Zeiger`: Ballistik als Feder mit Dämpfung, rund 0,3 s bis zum Ziel, höchstens leichtes Überschwingen.
- Ein Licht für alles: `LICHT`, von oben links.

**`crates/osynth/src/eigen/kompressor.rs`**

- `fenster`: Aufteilung wie beim Vorbild. Oben die sieben Typen und „Sidechain | Ausgang“, links Eingangs-Meter und Eingang, in der Mitte das Anzeigefeld und die Regler Schwelle, Ratio, Make-up, Knie, Attack, Release, daneben Auto Gain (Aus / 0 dB / −12 dB) und „Auto“, rechts Limiter mit LED, „An“ und Schwelle, Verzerrung mit vier Rastungen, Mix, ganz rechts Ausgangs-Meter und Ausgang.
- Seite „Sidechain“: LED „Extern“ (glimmt, wenn eine Quelle gewählt ist, leuchtet, wenn sie anliegt), Erkennung Max | Summe, Peak | RMS, Filter An und Abhören, fünf Tasten für die Filterart mit gezeichnetem Verlauf, Frequenz, Q, Gain.
- Zeiger-Ansicht: Pegelminderung auf der Bogen-Skala −50 … 0, Zeiger ruht rechts. Kurven-Ansicht: links die Kennlinie aus `kennlinie_db` mit Schwelle (gestrichelt), Knie (Band) und Arbeitspunkt (`detektor_db`), rechts der Verlauf der letzten 6 s mit dem Wert als Zahl.
- Der Inhalt skaliert im festen Seitenverhältnis von `GRUNDGROESSE` (960 × 628). Hat das Fenster ein anderes Verhältnis, steht die Platte mittig auf dunklem Grund.
- `kurz`: flach nach Version F. Auswahlfeld „Schaltung“, Balken der Pegelminderung mit Zahl, kleine Regler für Schwelle, Ratio, Make-up. Braucht 166 Punkte Höhe (`KURZ_HOEHE`). Ist weniger da, entfällt die Zeile „Schaltung“.
- Jeder Regler und Schalter mit Parameter-ID geht über `eigen::zeigen` und `eigen::bedient`.

**Wo was steht**

| Was | Wo |
|---|---|
| Beschriftungen | `kompressor::texte` |
| Namen der Typen | `KompTyp::NAMEN_ZEILEN` im Modell (unverändert) |
| Typ → verfügbare Regler | `kompressor::TYP_REGLER`, abgefragt mit `verfuegbar` |
| Lage aller Teile | `kompressor::lage` |
| Farben | `rack::Palette` |
| Skala des Zeigers | `kompressor::ZEIGER_SKALA` |

**Bedienung der Regler:** senkrecht ziehen (200 Punkte für den ganzen Weg), Umschalt fein (ein Zehntel), Mausrad (2 % je Raste, Rastregler eine Stellung), Doppelklick oder Strg-Klick setzt den Standardwert. Beim Überfahren und Ziehen steht der Wert an der Stelle des Aufdrucks („−24,0 dB“ statt „SCHWELLE“). Doppelklick auf den Aufdruck öffnet ein Feld zum Eintippen; es liest „−12,5“, „2 s“, „1,5k“, „4:1“, „50 %“. Eingabe übernimmt, Esc bricht ab. Bei „Verzerrung“ wählt auch ein Klick auf die Stellung. Die Werte landen gerundet im Modell (0,1 dB, 0,1 ms unter 100 ms).

**Anzeigen:** `kompressor::lauf` holt die Werte je Bild genau einmal, auch wenn Fenster und Kurzfassung desselben Geräts zugleich zu sehen sind, weil `tauschen(0.0)` die Spitzen verbraucht. Es fordert ein neues Bild nur an, solange sich etwas bewegt. Rechnet die Engine und alles steht still, sieht es alle 50 ms nach. Ohne `geteilt` ruht alles. Steht der Blockzähler der Engine 0,25 s lang oder ist das Gerät umgangen, gilt die letzte gemeldete Pegelminderung nicht mehr und der Zeiger läuft in Ruhe. Klick auf ein Spitzenwertfeld setzt es zurück.

**Namen für Bedientests (`widget_info`):** Regler heißen wie `komp_param::name` („Schwelle“, „Limiter Schwelle“, „Sidechain-Filter Frequenz“ …), ihr Aufdruck „… Wert“, das Eingabefeld „… eingeben“. Tasten: die Typnamen aus `KompTyp::NAMEN`, „Auto Gain Aus“ / „Auto Gain 0 dB“ / „Auto Gain −12 dB“, „Release automatisch“, „Limiter“, „Verzerrung Aus“ …, „Anzeige Zeiger“ / „Anzeige Kurve“, „Seite Sidechain“ / „Seite Ausgang“, „Erkennung Max“ / „Erkennung Summe“, „Messart Peak“ / „Messart RMS“, „Sidechain-Filter“, „Sidechain abhören“, „Filterart Tiefpass“ …, „Eingang Spitze“, „Ausgang Spitze“. In der Kette: „Kette Schwelle“, „Kette Ratio“, „Kette Make-up“, „Kette Schaltung: <Typ>“.

## Wie getestet

```
export OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party
cargo build -p osynth -p osynth-plugin-worker        # ohne Warnung aus meinen Dateien
cargo test -p osynth                                  # alle Testdateien grün, 144 Modultests
cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"   # leer
```

`tests/eigen_kompressor.rs` (9 Tests, `kompressor::fenster` in einem Panel, ohne App):

- Regler ziehen setzt das Modell über die Reglerwege: Ratio von 2:1 um ein Viertel des Wegs auf genau 5:1, Release auf 275 ms, dazu Make-up, Attack, Knie, Eingang, Ausgang, Mix, Limiter-Schwelle. Umschalt fein, Doppelklick, Strg-Klick, Mausrad.
- Rastregler Verzerrung, Klick auf eine Stellung.
- Typ-Tasten, Auto Gain, Auto, Limiter, Zeiger | Kurve.
- Seite „Sidechain“: Die Regler der Seite „Ausgang“ sind weg, alle Schalter und Regler der Sidechain wirken, Gain nur bei Glocke und Höhen-Shelf.
- Gedimmte Regler je Typ sind nicht bedienbar und öffnen kein Eingabefeld; die Tabelle `TYP_REGLER` wird Typ für Typ durchgeklickt.
- Zahl eintippen, Esc, Einheit, Anschlag.
- Skalierung: bei 1,5-facher Fenstergröße liegen elf Teile an der 1,5-fachen Stelle und sind 1,5-mal so groß. Im breiteren Fenster steht der Inhalt mittig. Auch im sehr kleinen Fenster trifft ein Klick.
- Anzeigen: ohne Engine Ruhe und kein angefordertes Bild; der Zeiger springt nicht, ist nach einer Sekunde am Ziel und schwingt kaum über; Spitzenwertfeld zurücksetzen; umgangen; Engine hält an, Verlauf läuft aus, danach kein neues Bild mehr.
- Kurzfassung: Regler, Auswahl der Schaltung.

`tests/eigen_kompressor_app.rs` (echte App, Engine ohne Audio-Gerät): Kompressor über das Plugin-Menü einfügen, Fenster per Doppelklick auf den Gerätekopf, Schwelle ziehen (−7,5 dB), Strg+Z und Strg+Umschalt+Z, Typ, Auto Gain, Limiter, Kurve, Seite „Sidechain“ mit Filter, Ratio in der Kurzfassung, Zeiger folgt den Werten des Geräts (über `eigen::anzeige_vorgeben`), Strg+S, Sitzung neu öffnen: Einstellungen gleich. App neu starten: Kurzfassung zeigt den Typ, das Fenster öffnet auf der gesicherten Seite und lässt sich weiter bedienen. Der Test läuft bei 1920 × 1200, siehe „Offen“, Punkt 3.

Dazu vier Modultests in `kompressor.rs` (Zeiger-Skala, Typ-Tabelle, Runden und Eingabe, Skala aus dem Reglerweg).

Nicht getestet: echter Ton, ein echtes Wayland-Fenster (egui_kittest bettet das Fenster ein), die Kosten je Bild. Ich habe keine Bildzeit gemessen.

## Bilder

`docs/bilder/geraete/kompressor/`, erzeugt mit `cargo run --release -p osynth --example komp_bild -- docs/bilder/geraete/kompressor alle`. Die Anzeigen füttert ein selbst angelegtes `Geteilt`. Ich habe die Bilder angesehen und nachgebessert (Abstand der Skalenzahlen, Winkel der Verzerrung, Höhe der Kurzfassung).

| Bild | Zeigt |
|---|---|
| `ausgang-960x628@1.7.png`, `@1.png` | Seite „Ausgang“, Zeiger bei 13,5 dB, Limiter-LED an |
| `kurve-960x628@1.7.png`, `@1.png` | Kennlinie mit Schwelle, Knie, Arbeitspunkt; Verlauf |
| `sidechain-960x628@1.7.png`, `@1.png` | Seite „Sidechain“ |
| `gedimmt-960x628@1.7.png`, `@1.png` | Typ „VCA Klassik“: Knie, Attack, Release, Auto gedimmt |
| `ruhe-960x628@1.7.png` | ohne Engine |
| `umgangen-960x628@1.7.png` | umgangen: Beleuchtung gedimmt, Zeiger in Ruhe |
| `wert-960x628@1.7.png` | Maus über „Schwelle“: Wert statt Aufdruck |
| `alternative-960x628@1.7.png`, `@1.png` | Farbwelt „Blaugrau“ |
| `ausgang-1440x942@1.7.png`, `kurve-1440x942@1.png` | deutlich größer |
| `ausgang-720x471@1.png`, `sidechain-720x471@1.7.png` | Mindestgröße |
| `ausgang-1100x560@1.png` | anderes Seitenverhältnis |
| `app-fenster-2259x1271@1.7.png`, `app-fenster-1920x1080@1.png` | echte App, Fenster offen (DP-2, HDMI-A-1) |
| `app-kurve-2259x1271@1.7.png`, `app-sidechain-1920x1080@1.png` | echte App, Kurve bzw. Sidechain |
| `app-kette-2259x1271@1.7.png`, `app-kette-1920x1080@1.png` | echte App, Kurzfassung in der Kette |
| `kurz-310x330@1.7.png`, `@1.png` | Kurzfassung allein, mit Zeile „Schaltung“ |

## Was offen ist und warum

1. `rack.rs` hängt über `#[path = "rack.rs"] pub mod rack;` in `kompressor.rs`, weil `eigen/mod.rs` dem Paket UQ gehört. Beim Zusammenführen: `pub mod rack;` in `eigen/mod.rs`, in `kompressor.rs` die drei Zeilen durch `use super::rack;` ersetzen, in `examples/komp_bild.rs` den Import anpassen.
2. `eigen/mod.rs` setzt die Mindestgröße des Kompressor-Fensters fest auf 640 × 420. Ich biete `kompressor::MINDESTGROESSE` (720 × 471) an; darunter sind die Skalenzahlen kleiner als 7,5 Punkte.
3. In diesem Branch fehlt Paket E. Die Engine meldet eigene Geräte als Fehler („Eigene Geräte laufen in der Engine, nicht in einem Plugin-Prozess“). Die `app-…`-Bilder zeigen deshalb zwei Fehlermeldungen und in der Kette die Zeile „Neu starten“. Diese Zeile kostet auf HDMI-A-1 so viel Höhe, dass die Kurzfassung die Zeile „Schaltung“ weglässt. Ohne die Fehlerzeile bleiben dort nach meiner Rechnung etwa 177 Punkte (nicht gemessen), die Kurzfassung braucht 166. Nach dem Zusammenführen mit E die Bilder neu erzeugen und prüfen, ob der Test auch bei 1920 × 1080 besteht.
4. Die Anzeige habe ich nur mit vorgegebenen Werten gesehen, nie mit Ton. Ob `Engine::geraet` das `Geteilt` liefert und Paket K `minderung_db`, `detektor_db` und `limiter_aktiv` schreibt, zeigt sich erst zusammen.
5. Die Kennlinie kommt aus `kennlinie_db`. Sie ist heute für alle Typen gleich. Verfeinert Paket K sie je Typ, zeichnet die Kurve das ohne Änderung mit.
6. Automation: `zeigen` und `bedient` reichen nur durch (Vertrag). Ich rufe `bedient` bei jeder Wertänderung und in jedem Bild eines Ziehens samt dem Loslassen, damit Touch den Griff erkennt.
7. Die Hinweise an gedimmten Reglern („Bei „VCA Klassik“ fest eingestellt“) habe ich in keinem Bild angesehen.

## Annahmen

- Teilung der Zeiger-Skala (`ZEIGER_SKALA`): aus dem Referenzbild abgelesen, 0 bis 10 dB bekommt die halbe Skala. Die Recherche belegt die Teilung nicht (Abschnitt 1.5).
- Skala der Pegel-Meter: +3, 0, −3, −6, −9, −12, −18, −24, −30, −40, −60 in gleichen Abständen, wie im Referenzbild.
- `TYP_REGLER` folgt der Recherche, Abschnitt 1.6. Dass „VCA Klassik“ auch keine Taste „Auto“ hat, ist nicht belegt.
- Ballistik des Zeigers (21 rad/s, Dämpfung 0,8) ist meine Wahl nach dem Bild eines VU-Zeigers. Wie schnell Logics Zeiger läuft, weiß ich nicht.
- „An“ und „Abhören“ des Sidechain-Filters sind zwei unabhängige Tasten, wie im Modell. Die Recherche nimmt an, dass Abhören das Filter mit einschaltet; das entscheidet Paket K. Die LED „Filter“ leuchtet bei beidem.
- Die Limiter-LED glimmt, wenn der Limiter an ist, und leuchtet, solange er begrenzt (0,14 s Nachleuchten).

## Vertragsänderungen

Keine. Dazugekommen sind in `kompressor`: `MINDESTGROESSE`, `KURZ_HOEHE`, `TYP_REGLER`, `verfuegbar`, `runden`, `eingabe_lesen`, `lauf`, `lauf_stand`, `zeiger_stelle`, `texte`, `lage` und das Modul `rack`. Modell, Engine und `eigen/mod.rs` habe ich nicht angefasst.

## Fragen an Steven

1. **Farbwelt.** Gebaut: Graphit mit gebürstetem Schimmer, cremefarbenes Anzeigefeld, Bernstein für alles Leuchtende (`ausgang-960x628@1.7.png`). Alternative: blaugraue Platte, silbergraues Feld, eisblaues Licht, näher am Vorbild (`alternative-960x628@1.7.png`). Der Wechsel ist eine Zeile in `rack::palette`.
2. **Wert eines Reglers.** Gebaut: Beim Überfahren und Ziehen steht der Wert an der Stelle des Aufdrucks, Doppelklick darauf öffnet das Eingabefeld (`wert-960x628@1.7.png`). So bleibt die Platte ruhig wie beim Vorbild. Alternative: unter jedem Regler ein festes Wertfeld wie bei FabFilter. Das zeigt alle Werte auf einen Blick, braucht aber je Reihe etwa 18 Punkte Höhe und nimmt dem Gerät den analogen Eindruck.
3. **Farbe der Pegel-Meter.** Gebaut: Bernstein bis 0 dBFS, darüber rot, passend zum Gerät. Alternative: grün, gelb, rot mit den Grenzen des Mixers (`theme::pegelfarbe`), damit ein Pegel überall gleich aussieht.
4. **Kurven-Ansicht.** Gebaut: links die Kennlinie, rechts daneben der Verlauf der Pegelminderung mit eigener Skala und der Zahl (`kurve-960x628@1.7.png`). Alternative wie beim Vorbild: der Verlauf über die ganze Breite hinter der Kennlinie. Das wirkt lebendiger, die Zahlen am Verlauf lassen sich dann schlechter ablesen.
5. **Filterart der Sidechain.** Gebaut: fünf kleine Tasten mit gezeichnetem Verlauf, der Name kommt beim Überfahren. Alternative: ein Auswahlfeld mit ausgeschriebenem Namen. Das ist beim ersten Mal klarer, kostet aber einen Klick mehr.
6. **Kurzfassung in der Kette.** Gebaut: waagerechter Balken von rechts (0 dB) nach links bis 20 dB mit Zahl (`kurz-310x330@1.7.png`). Alternative: ein kleiner Bogen mit Zeiger wie im großen Fenster, hübscher, aber höher und schlechter abzulesen.
7. **Aufdruck „OSYNTH Kompressor“** oben links auf der Platte. Der Fensterkopf nennt das Gerät schon. Soll der Aufdruck bleiben?

## Testschritte für Steven von Hand

Erst sinnvoll, wenn die Pakete E und K dabei sind; vorher bewegen sich Zeiger und Meter nicht. Mit Ton leise anfangen.

1. Audiospur mit einem Drum-Loop anlegen, unten „Geräte“, „+“, Gruppe „OSYNTH“, „Kompressor“. In der Kette steht die Kurzfassung.
2. Doppelklick auf den Gerätekopf: Das Fenster geht auf. Am Rand ziehen: Der Inhalt wächst mit, alles bleibt scharf, auf DP-2 und auf HDMI-A-1.
3. Wiedergabe starten. Schwelle herunterziehen, bis der Zeiger ausschlägt. Er soll träge laufen und nicht zappeln. Die Eingangs- und Ausgangs-Meter folgen, Klick auf das Zahlenfeld darüber setzt den Spitzenwert zurück.
4. „Kurve“: Kennlinie, Schwelle und Knie wandern mit den Reglern, der Punkt läuft auf der Linie, rechts läuft der Verlauf.
5. Typen durchklicken. Bei „VCA Studio“ und „FET Studio“ ist das Knie gedimmt, bei „VCA Klassik“ auch Attack, Release und „Auto“.
6. Maus über einen Regler: Der Wert steht statt des Aufdrucks. Doppelklick auf den Aufdruck, „−30“ tippen, Eingabe.
7. „Sidechain“: im Fensterkopf eine Quelle wählen, die LED „Extern“ leuchtet. Filter an, Hochpass, „Abhören“ (leise!).
8. Limiter „An“, Make-up hochdrehen: Die LED leuchtet, sobald er begrenzt.
9. Strg+S, Programm beenden, neu starten: Alle Werte, die Seite und die Ansicht sind wieder da.
