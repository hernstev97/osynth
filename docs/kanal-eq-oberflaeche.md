# Kanal-EQ: Oberfläche im Aussehen des Vorbilds (OSY-59, Auftrag 0291, Paket UI-Q)

Stand: 02.12.2026. Branch `feat/osy-59-eq-oberflaeche`.

Das große Fenster des Kanal-EQ sieht jetzt aus wie sein Vorbild Pro-Q 4 und lässt sich so bedienen. Die Vorlage ist [geraete-recherche/aussehen-eq.md](geraete-recherche/aussehen-eq.md). Alles ist im Code gezeichnet. Im Fenster steht kein fremder Name.

Kurzfassung in der Geräte-Kette und Vorschau im Mixer sehen aus wie vorher (`eigen/eq/klein.rs`, im Designsystem).

![Vier Bänder](bilder/fabfilter-nachbau/eq/eq-vier-1149x690@1.png)

## Aufbau im Code

| Datei | Inhalt |
|---|---|
| `crates/osynth/src/eigen/vorbild.rs` | Bausteine im Aussehen der Vorbilder, für alle drei Geräte |
| `eigen/eq/mod.rs` | Maße, Achsen, Zustand, Zugriff auf das Modell, Auswahl, Zwischenablage, Q-Zählung |
| `eigen/eq/anzeige.rs` | Display: Hintergrund, Raster, Skalen, Kurven, Punkte, Parameteranzeige, Gesten |
| `eigen/eq/feld.rs` | schwebendes Band-Bedienfeld |
| `eigen/eq/leisten.rs` | Kopfzone, Fußleiste, Analyzer-Feld, Ausgangsfeld, Pegelanzeige |
| `eigen/eq/analyzer.rs` | Spektren, Spitzen greifen, Kollisionen |
| `eigen/eq/instanzen.rs` | Liste aller Kanal-EQs des Projekts |
| `eigen/eq/angleich.rs` | EQ-Angleich: aufnehmen, Differenz, Bänder vorschlagen |
| `eigen/eq/klavier.rs` | Klaviatur, Notennamen |
| `eigen/eq/klein.rs` | Kurzfassung und Mixer-Vorschau |

`eigen/mod.rs` hält die Fenster. Neu dort: Der Kanal-EQ zeichnet seine Kopfzone selbst, `eigen::instanzen` sammelt alle Kanal-EQs des Projekts, und ein Fenster kann über `eigen::Auftrag` etwas anstoßen, das über sein Gerät hinausgeht (auf eine andere Instanz wechseln, eine andere Instanz umgehen, Rückgängig im Hauptfenster). Die App meldet je Bild über `eigen::verlauf_melden`, ob es etwas zurückzunehmen oder zu wiederholen gibt.

## Bedienung

| Geste | Wirkung |
|---|---|
| Klick ins Leere, nichts gewählt | legt das Band an, das die dünne Vorschau zeigt |
| Klick ins Leere, etwas gewählt | wählt ab (die Vorschau ist dann gestrichelt) |
| Doppelklick oder Strg-Klick ins Leere | legt immer an |
| Alt dazu | legt gleich ein dynamisches Band an |
| Ziehen an der gelben Kurve | legt ein Band an und zieht es |
| Rahmen auf dem Hintergrund | wählt alle Bänder darin |
| Punkt ziehen | Frequenz und Gain aller gewählten Bänder, Gain im Verhältnis; Umschalt fein, Alt sperrt eine Achse, Strg zieht Q |
| Mausrad über dem Punkt | Q; bei Hoch- und Tiefpass die Flanke bis zur Steilwand; Strg: Gain; Alt: Dynamik |
| Strg-Klick, Umschalt-Klick auf Punkt | dazu oder heraus; Reihe bis dorthin |
| Alt-Klick, Strg+Alt-Klick, Alt+Umschalt-Klick | Band aus und ein; nächste Art; nächste Flanke |
| Doppelklick auf Punkt | Werte tippen, Tab geht weiter. Versteht „2k“, „A4“, „C#2+13“, bei dB „2x“ |
| Rechtsklick auf Punkt | Art, Flanke, Kanal, dynamisch, teilen, kopieren, einfügen, löschen |
| Rechtsklick ins Leere | einfügen, alle kopieren (auch in eine andere Instanz) |
| Regler im Bedienfeld | senkrecht ziehen, Mausrad, Strg-Klick = Standardwert, Doppelklick = tippen |
| Ring um GAIN ziehen | Dynamik-Bereich; die Dreiecke im Display tun dasselbe |
| Balken-Symbol im Buckel | Band regelt spektral (nur die Frequenzen über der Schwelle) |
| Doppelpfeil im Buckel | klappt den Dynamikteil auf; Zuklappen stellt Schwelle, Attack und Release wieder auf Automatik |
| Knopf „Band/Frei“ im Dynamikteil | Auslöser folgt dem Band oder einem eigenen Bereich; die Linie über dem Feld hat zwei Griffe, das Stück dazwischen verschiebt beide |
| Kopfhörer halten (Parameteranzeige, Dynamikteil) | hört das Band oder seinen Auslöser ab, solange die Maustaste gedrückt ist |
| Formknopf in der Parameteranzeige | klappt die Leiste mit den Formsymbolen aus |
| Menü an einer Kachel der Instanzliste, Rechtsklick ins Leere › „Angleichen …“ | öffnet den EQ-Angleich |
| Maus ruht 1,5 s über dem Spektrum | Spektrum friert ein, Spitzen bekommen Schilder; Ziehen an einer Spitze legt dort eine Glocke an |
| Maustaste im eingefrorenen Spektrum 0,7 s halten | bleibt eingefroren, bis man auf den Hintergrund klickt |
| „Analyzer“ oder Ausgangswerte in der Fußleiste überfahren | Feld klappt auf, ein Klick hält es offen |
| Lasche mit dem Spurnamen | Liste aller Kanal-EQs; Klick auf eine Kachel wechselt das Fenster dorthin |
| Klaviatur-Knopf unten links | Klaviatur statt Frequenzzahlen; Klick auf den Punkt eines Bands rastet auf den Ton, Ziehen geht in Halbtönen |

Der Punkt eines Shelfs liegt wie im Vorbild auf der Kurve, also auf halbem Gain. Vorher lag er auf vollem Gain. Wer ihn zieht, stellt deshalb den doppelten Weg als Gain ein.

## Gemeinsame Bausteine (`eigen/vorbild.rs`)

Limiter und Multiband-Dynamik bauen mit denselben Teilen. Jedes Gerät legt seine Farben als `Palette` neben `Palette::EQ` an und gibt sie an jeden Aufruf mit.

| Baustein | Aufruf |
|---|---|
| Farben | `hex(0xRRGGBB)`, `deck(farbe, 0…1)`, `misch(a, b, t)`, `heller(farbe, n)` |
| Hintergrund mit Verlauf | `grund(p, &pal, rect, y_hell)` |
| Fläche zwischen zwei Kurven | `flaeche_zwischen(p, &oben, &unten, |i| farbe, |i| farbe)` |
| Fläche unter einer Kurve mit Verlauf | `flaeche_unter(p, &kurve, y_unten, oben, unten)` |
| Linie mit Farbe je Stützstelle, gestrichelte Linie | `linie_farbig`, `gestrichelt` |
| Glühen, Schatten, Abdunkeln | `gluehen(p, mitte, radius, weite, farbe)`, `schatten`, `abdunkeln` |
| Flacher Regler mit Wertbogen | `regler_flach(ui, &pal, id, &ReglerBild::neu(mitte, d, farbe), name, wert, wert01, standard01)` |
| Plastischer Regler mit Keil und Ring | `regler_plastisch(ui, &pal, id, &bild, ring_d, name, wert, wert01, standard01)`; lässt sich auch am Keil im Kreis führen |
| Nur bedienen, selbst zeichnen | `regler_bedienen(ui, id, flaeche, name, wert, wert01, standard01)` |
| Ring mit zwei Lagen | `bereichsring(p, &pal, mitte, aussen_d, breite, Some((von, bis)), Some(jetzt))` |
| Helles Wertfeld beim Überfahren | `wertfeld(ui, &pal, anker, &[name, wert])` |
| Knöpfe | `symbolknopf`, `textknopf` (mit `Vorsatz`), `textlink` |
| Schalter | `leuchtschalter` (Leuchtstreifen links), `schaltfeld` (eines von mehreren nebeneinander) |
| Schieber | `schieber` (waagerecht, die gefüllte Länge ist der Wert; Farbe aus der Palette über `schieber_bahn`), dazu auf Wunsch `schieber_knauf` (`Knauf::Dreieck` unter der Bahn, `Knauf::Griff` auf der Bahn); `schieber_senkrecht` (mit Verlauf und Pegel) |
| Bildzeichen für Anstieg und Abfall | `zeitzeichen(p, mitte, groesse, steigend, farbe)` |
| Ziehweg ab dem Drücken | `zieh_weg(ui, &resp)` statt `resp.drag_delta()` |
| Fußleiste, Lasche, Zustandsstrich | `fussleiste`, `lasche(p, &pal, rect, LaschenArt::Haengend oder Stehend, auslauf)`, `strich_ueber` |
| Schwebendes Feld mit Buckel | `buckelfeld(p, &pal, &Buckelfeld { rect, buckel_x, halb, oben, unten, radius }, kante)` |
| Aufklappfeld über der Fußleiste | `aufklappen(ui, id, &knopf, feld)` liefert „offen“, `aufklappfeld(ui, &pal, id, rect, radius)` zeichnet es |
| Pegelanzeige | `meter(p, &pal, rect, anteil, spitze, None)`; mit `Some((3.0, 1.0))` in Segmenten |
| Schild mit Spitze | `schild(p, &pal, spitze, text, betont)` |
| Symbole | `symbol(p, Symbol::…, mitte, groesse, farbe)`, eigene Zeichen mit `linienzug` |

Das Musterblatt zeigt alle auf einem Bild:

![Bausteine](bilder/fabfilter-nachbau/eq/eq-bausteine-1149x690@1.png)

Vier Dinge, die beim Bauen Zeit gekostet haben:

- egui erkennt ein Ziehen erst nach rund 6 Punkten Weg. `Response::drag_delta` liefert im ersten Bild nur den letzten Schritt; der Regler bliebe um diese 6 Punkte hinter der Maus. `regler_bedienen` und `schieber` rechnen deshalb mit `zieh_weg`, das im ersten Bild den ganzen Weg seit dem Drücken liefert. Wer ein eigenes Element relativ zieht, nimmt dieselbe Funktion.
- Eine Fläche, die Klicks abfangen soll (Feld, Leiste, Aufklappfeld), braucht `Sense::click_and_drag()`. Mit `Sense::click()` reicht egui das Ziehen an eine ziehbare Fläche darunter durch.
- Ein Aufklappfeld öffnet sich, sobald die Maus über seinem Knopf steht. Das passiert auch, wenn sie nach einer Menüwahl zufällig dort liegt. Tests fahren die Maus danach weg und warten 30 Bilder.
- Die Hilfeblase eines Symbolknopfs trägt denselben Text wie seine Beschriftung. In Tests die Maus nicht auf dem Knopf stehen lassen, bevor man ihn per Namen sucht.

`tests/designsystem.rs` nimmt `eigen/vorbild.rs` und den Ordner `eigen/eq/` aus (außer `klein.rs`). Für Limiter und Multiband kommt dort je eine Zeile dazu.

## Was von Q1 eingehängt ist

- Form über `band_ext(p, FORM)`: elf Arten. Das Menü zeigt Kipp-Shelf und Flache Kippe statt der alten Kippe; ein altes Band mit Kippe zeigt weiter seinen Namen.
- Flanke je Art aus `EqTyp::flanken()`. Hoch- und Tiefpass haben als letzte Stufe die Steilwand, auch per Mausrad.
- Q-Zählung als Programmeinstellung (Einstellungen › Allgemein › Kanal-EQ), Vorgabe wie das Vorbild. Sie gilt für Parameteranzeige, Wertfeld und Eingabe, und für den Wert in der Unterspur der Automation (`automation::eigen_bereich_gezeigt` fragt `eq::bereich_gezeigt`; das ist die einzige Stelle außerhalb des Fensters, an der ein Q als Text steht). Im Projekt steht immer die eigene Zählung. Umgerechnet wird je Band über `EqGueteZaehlung::anzeige_band` und `innen_band` (in `eq::guete_zeigen`, `guete_innen`, `guete_bereich`): Ein Shelf aus einem alten Projekt (Rechenstand r521) hat in der Zählung des Vorbilds andere Zahlen als alle anderen Bänder.
- Fußleiste: Phasenmodus, bei linearer Phase die Auflösung, dahinter die Latenz in Millisekunden. Charakter mit orangem Strich.
- Ausgangsfeld: Balance als Ring um den Ausgangsregler mit Knopf für die Art, Phase drehen, Auto Gain (das Wertfeld zeigt den Ausgleich), Gain-Skalierung.

## Was von Q2 eingehängt ist

### Dynamik-Modi

![Dynamisches Band](bilder/fabfilter-nachbau/eq/eq-dynamik-1149x690@1.png)

Jedes Band hat einen Modus (`band_ext(p, DYN_MODUS)`): „Klassisch“, „Band“ oder „Spektral“.

- Wird ein statisches Band dynamisch (Dynamik von 0 auf einen Wert), bekommt es „Band“. Das gilt auch, wenn es aus einem alten Projekt als „Klassisch“ geladen ist. Stelle: `eq::dynamik_setzen`.
- Ein Band, das schon dynamisch und „Klassisch“ ist, bleibt es. Im Buckel steht dann statt des Spektral-Schalters die Wahl des Modus, mit dem Eintrag „Klassisch (alt)“. Andere Bänder zeigen „Klassisch“ nirgends.
- In „Band“ und „Spektral“ stehen Attack und Release in Prozent (`DYN_ATTACK`, `DYN_RELEASE`), 50 % heißt: Das Gerät wählt die Zeiten selbst. Die Regler in Millisekunden gibt es nur für „Klassisch“.
- Zugeklappt gilt die Automatik: Schwelle automatisch, Attack und Release 50 %. Zuklappen stellt das wieder her, dazu Quelle, Auslöser, Dichte und Neigung.

![Band im alten Modus](bilder/fabfilter-nachbau/eq/eq-klassisch-1149x690@1.png)

Der Modus lässt sich nicht automatisieren. `eq::aendern` setzt solche Parameter direkt ins Modell.

**Dynamik umgehen** (`DYN_UMGEHEN`) ist das Ein/Aus-Zeichen im Buckel neben dem Kreuz. Umgangen bleibt das Band dynamisch eingestellt, regelt aber nicht; der Bereich im Display wird blass, das Zeichen rot. Wird ein Band statisch und später wieder dynamisch, ist „umgehen“ aus.

Der Dynamikteil bleibt offen, bis man ihn zuklappt. Vorher klappte er unter der Maus zu, wenn man bei einem Band mit Schwelle von Hand auf „A“ (automatisch) klickte.

**Schwellen-Schieber:** Er zeigt den laufenden Pegel am Auslöser (`Anzeige::eq.ausloeser_db`, steigt sofort auf die Spitze seit dem letzten Bild, fällt mit 40 dB je Sekunde). Bei automatischer Schwelle steht die Marke dort, wo die Schwelle gerade liegt (`Anzeige::eq.schwelle_db`). Ohne Signal zeigt er nichts und fordert kein neues Bild an.

Auf den Kappen von Attack und Release (in Prozent) stehen kleine Bildzeichen für Anstieg und Abfall.

### Spektrales Band

![Spektrales Band](bilder/fabfilter-nachbau/eq/eq-spektral-1149x690@1.png)

Der Schalter sitzt im Buckel (`BUCKEL_X[2]`). Aufgeklappt kommen der Schieber für die Dichte (`SPEKTRAL_DICHTE`) und der Schalter für die Neigung (`SPEKTRAL_NEIGUNG`) dazu. Der Hinweis am Schalter nennt die Latenz: vor dem Einschalten, auf wie viele Samples sie wächst, danach, wie viele es sind. Die Fußleiste zeigt sie in Millisekunden.

Die gelbe Kurve ist im spektralen Band gezackt wie im Vorbild: je Frequenz so weit bewegt, wie dort gerade geregelt wird. Die Werte kommen aus `Anzeige::eq.spektral(platz)` (128 Stützstellen, Änderung des Gains in dB mit Vorzeichen); die Kurve des Bands ist seine statische Kurve plus dieser Wert (`anzeige::spektral_regelung`). Was gerade geregelt wird, liegt als kräftigere Fläche im Band. Neu gerechnet wird nur, wenn der Zähler `stand` der Kurve sich ändert. Meldet der Kern keine Kurve, bewegt sich das Band wie bisher als Ganzes um `Anzeige::band_dyn_db`.

### Auslöser

![Freier Auslöser](bilder/fabfilter-nachbau/eq/eq-ausloeser-1149x690@1.png)

Der Knopf „Band/Frei“ (`DYN_AUSLOESER`) steht im Dynamikteil. Bei „Frei“ liegt über dem Feld eine Linie mit zwei halbrunden Griffen (`AUSLOESER_TIEF`, `AUSLOESER_HOCH`). Die Griffe ziehen die Grenzen und kreuzen sich nicht (mindestens eine Sechstel-Oktave Abstand). Das Stück dazwischen verschiebt beide Grenzen und hält ihr Verhältnis. Die Quelle (eigenes Signal oder Sidechain) ist der Knopf daneben, wie bisher.

### Abhören

Zwei Kopfhörer-Knöpfe: „Band abhören“ in der Parameteranzeige und „Auslöser abhören“ im Dynamikteil. Solange die Maustaste auf dem Knopf gedrückt ist, steht in `Geteilt::abhoeren` der Code aus `osynth_geraete::eq::abhoeren_code(platz, Abhoeren::Band | Abhoeren::Ausloeser)`. Beim Loslassen steht dort 0, ebenso wenn das Programmfenster die Eingabe verliert oder das Geräte-Fenster schließt. Abhören ändert das Projekt nicht und ist kein Schritt für Rückgängig.

Ablauf im Code: Der Knopf meldet den Wunsch je Bild (`eq::abhoeren_wuenschen`), `eq::fenster` reicht ihn am Ende des Bilds an die Engine. Bleibt die Meldung aus, steht 0. Der Rechenkern rechnet das Abhören seit dem dritten Schritt von Q2; ein Test misst es am Ausgang des echten Kerns.

### EQ-Angleich

Start über das Menü an einer Kachel der Instanzliste (wie im Vorbild) oder über Rechtsklick ins Leere › „Angleichen …“. Solange der Angleich offen ist, zeigt das Display statt der Bandpunkte die beiden Langzeitspektren.

| Schritt | Bild |
|---|---|
| 1. Aufnehmen: Eingang und Bezug, je mit Knopf zum Anhalten und einem Fortschrittsstrich (voll nach 30 s). Bezug: Sidechain, Ausgang einer anderen Instanz, der eigene Eingang an anderer Stelle oder ein gespeichertes Spektrum. | ![Angleich 1](bilder/fabfilter-nachbau/eq/eq-angleich-1-1149x690@1.png) |
| 2. Sobald beide mindestens 1 s haben, steht die Differenz als dicke weiße Linie. „Angleichen ›“ rechnet die Bänder. | ![Angleich 2](bilder/fabfilter-nachbau/eq/eq-angleich-2-1149x690@1.png) |
| 3. Der Schieber wählt die Zahl der Bänder, Startwert ist `anzahl_vorschlagen()` mit 0,5 dB Toleranz. Die Vorschau zeigt Summe und Punkte. „Fertig“ legt die Bänder an: ein Schritt für Rückgängig. | ![Angleich 3](bilder/fabfilter-nachbau/eq/eq-angleich-3-1149x690@1.png) |

Die Rechnung (`osynth_geraete::eq::angleich`) läuft in einem eigenen Thread. Das Fenster fragt das Ergebnis je Bild ab und bleibt bedienbar. Verlangt der Schieber während einer Rechnung eine andere Zahl, wird sie danach gerechnet.

Solange aufgenommen wird, holt das Fenster alle 50 ms neue Samples aus den Abgriffen. Ist beides angehalten oder die Rechnung fertig, fordert es kein neues Bild an.

Gespeicherte Bezugsspektren liegen im Projekt beim Gerät: `EqEinstellung::bezugsspektren` (`serde(default)`, fehlt im JSON, wenn leer; Pegel begrenzt und gerundet, nie `NaN` oder `Inf`). „Eingang als Bezugsspektrum sichern“ im Bezug-Menü legt eines an, der Name ist der Spurname mit laufender Nummer. Jeder Kanal-EQ des Projekts bietet die Spektren aller Instanzen zur Wahl. Ist ein gespeichertes Spektrum gewählt, bietet das Menü „umbenennen …“ (Textfeld an der Stelle des Knopfs, Enter übernimmt, Esc bricht ab) und „löschen“. Beides geht nur bei dem Gerät, bei dem das Spektrum liegt; der Name muss im Projekt frei sein und ist höchstens 40 Zeichen lang. Grund für diese Stelle: Das Spektrum gehört zum Stück, wandert mit dem Projekt und mit Rückgängig, und es braucht keinen zweiten Speicherort.

### Kleineres

- **Formleiste:** Der Formknopf in der Parameteranzeige klappt eine Leiste mit den Symbolen der Formen aus, die das Band haben kann. Vorher öffnete er ein Menü.
- **Rückgängig und Wiederholen** sind grau und nicht bedienbar, wenn es nichts gibt.
- **A/B:** Nimmt Strg+Z einen Wechsel zurück, steht wieder der andere Zustand im Gerät. Der Buchstabe folgt.
- **Instanzliste:** Spurname links neben der Kachel, die gewählte Instanz groß (236 Punkte hoch), die anderen 92.

![Instanzliste](bilder/fabfilter-nachbau/eq/eq-instanzen-1149x690@1.png)

![Formleiste](bilder/fabfilter-nachbau/eq/eq-formleiste-1149x690@1.png)

## Was fehlt

| Was | Grund |
|---|---|
| Kopplung von Gain und Q | der Rechenkern hat sie nicht; der Schalter ist deshalb weggelassen |
| Bezugsspektrum aus einer Audiodatei | nicht gebaut; der Bezug kommt aus Sidechain, anderer Instanz, Eingang oder einem gespeicherten Spektrum |
| Bezugsspektrum einer anderen Instanz umbenennen oder löschen | geht nur im Fenster der Instanz, bei der es liegt |
| Q-Regler wie im Vorbild | bleibt, wie er ist (OSY-83) |
| Angleich-Feld an der Kachel der Instanzliste | im Vorbild bleibt die Liste über dem Display stehen und das Feld hängt an der Kachel; hier steht es oben in der Mitte des Displays, die Liste ist zu |
| Zeichnen (EQ Sketch) | nicht Teil dieses Pakets |
| Zoom an der Frequenzachse | nicht Teil dieses Pakets |
| MIDI Learn | OSYNTH automatisiert über die Spur |
| Fenstergrößen als Menü | das Fenster ist frei ziehbar; feste Stufen fehlen |
| Vollbild | der Knopf schickt den Befehl an das echte Fenster; ohne Bildschirm ist das nicht geprüft |
| Externes Spektrum im Projekt gespeichert | die Wahl der anderen Instanz gilt für die Sitzung |
| Presets in einem eigenen Browser | es öffnet sich das Preset-Menü von OSYNTH |

## Bilder

Alle Bilder liegen unter `docs/bilder/fabfilter-nachbau/eq/`. Neu erzeugen, ohne Fenster:

```sh
nice -n 19 env CARGO_BUILD_JOBS=3 OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party \
  XDG_CONFIG_HOME=$(mktemp -d) XDG_DATA_HOME=$(mktemp -d) OSYNTH_DEMO_ORDNER=$(mktemp -d) \
  cargo run -p osynth --example ansicht -- <ordner> 1149 690 1 eq-band
```

In den Szenen mit Dynamik (`eq-dynamik`, `eq-spektral`, `eq-ausloeser`, `eq-klassisch`) rechnet der echte Rechenkern das erzeugte Material offline; Pegel, Schwelle und gezackte Kurve im Bild sind seine Werte.

Szenen mit dem Fenster allein (Breite × Höhe ist die Fenstergröße): `eq-leer`, `eq-vier`, `eq-band`, `eq-dynamik`, `eq-mehrere`, `eq-punkt`, `eq-analyzer`, `eq-ausgang`, `eq-greifen`, `eq-kollision`, `eq-instanzen`, `eq-klaviatur`, `eq-kanal`, `eq-kontext`, `eq-umgangen`, `eq-vorbild`, `eq-vorbild-band`, `eq-bausteine`, `eq-spektral`, `eq-ausloeser`, `eq-klassisch`, `eq-formleiste`, `eq-angleich-1`, `eq-angleich-2`, `eq-angleich-3`. Mit der ganzen App: `eq-app`, `eq-app-kette`, `eq-app-mixer` (2259 × 1271 bei 1,7 und 1920 × 1080 bei 1,0).

Die Vergleichsbilder Vorbild neben Nachbau liegen außerhalb des Repos unter `~/.cache/osynth-vorlagen/vergleich/eq/`.

Die Abbildungen im Handbuch des Vorbilds haben verschiedene Maßstäbe. Gemessen an der Breite bekannter Texte: `b-012` und `b-043` zeigen 2 Pixel je Punkt, `b-009` 1,45, `b-050` 1,49, `b-028` 1,87, `b-053` 2,6. Die Beschreibung in `aussehen-eq.md` rechnet überall mit 2. Deshalb weichen dort drei Maße ab: Die Parameteranzeige ist etwa 119 × 46 Punkte groß (nicht 87 × 34), die Klaviatur etwa 24 Punkte hoch (nicht 18), das Schild einer Spitze etwa 17 Punkte hoch.

## Tests

- `crates/osynth/tests/eigen_eq_vorbild.rs`: 20 Tests durch das echte Programm im Sandkasten. Sechs gehören zum zweiten Schritt: Dynamik-Modi, spektrales Band, freier Auslöser, Abhören, EQ-Angleich, und einer für Formleiste, Rückgängig-Knöpfe, A/B und Instanzliste. Zwei gehören zum dritten: Im einen rechnet der echte Rechenkern offline (`osynth_geraete::Instanz`, nie hörbar) und füllt die Anzeige; geprüft werden die gezackte Kurve gegen die Werte des Kerns, Pegel und Schwelle im Schieber, Abhören am Ausgang und „Dynamik umgehen“. Der andere benennt Bezugsspektren um und löscht sie. Der Ruhe-Test lässt den Kern Ton und dann Stille rechnen.
- `crates/osynth/tests/eigen_eq.rs`: die fünf bisherigen, an das neue Fenster und an die Dynamik-Modi angepasst (Begründung steht im Test).
- `crates/osynth/tests/antworten_geraete.rs`: `ge16` stellt sein Band ausdrücklich auf „Klassisch“. Die Antwort galt dem alten Detektor; ein neues Band regelt im Modus „Band“ bei gleichmäßigem Ton mit der vollen Dynamik, wie am Vorbild gemessen.
- `crates/osynth-modell`: `bezugsspektren_ohne_nan_und_alte_projekte_laden`.
- Unit-Tests in `eigen/vorbild.rs`, `eigen/eq/mod.rs`, `angleich.rs`, `analyzer.rs`, `klavier.rs`, `instanzen.rs`, `bedien.rs`, `einstellungen.rs`, `automation/mod.rs` (Q in der Zählung des Programms).
- `tests/designsystem.rs` prüft zusätzlich, dass die Ausnahmen eng bleiben.
