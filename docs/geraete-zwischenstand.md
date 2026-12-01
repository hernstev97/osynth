# OSYNTH Eigene Geräte (Kanal-EQ und Kompressor): Zwischenstand

Stand 1.12.2026, früher Morgen. Für Steven.

## Kurz

Kanal-EQ (OSY-29) und Kompressor (OSY-58) sind gebaut und auf main, zum Testen. Beide rechnen in der Engine selbst, hängen an der Sidechain (OSY-1) und an der Automation (OSY-21). Gemessen ist alles offline; mit Ton gehört hat sie noch niemand. Das ist dein Teil.

| Paket | Issue | Branch | Stand |
|---|---|---|---|
| Vertrag: Modell, Crate `osynth-geraete`, Soll-Kurven | OSY-29, OSY-58 | `feat/osy-29-eigene-geraete` | auf main |
| Engine | OSY-29 | `feat/osy-29-engine` | auf main |
| EQ-DSP und Filter-Bausteine | OSY-29 | `feat/osy-29-eq-dsp` | auf main |
| Kompressor-DSP | OSY-58 | `feat/osy-58-komp-dsp` | auf main |
| Geräte-Fenster und EQ-Oberfläche | OSY-29 | `feat/osy-29-ui-eq` | auf main |
| Kompressor-Oberfläche im Rack-Stil | OSY-58 | `feat/osy-58-ui-komp` | auf main |
| Automation für eigene Geräte | OSY-29, OSY-58 | `feat/osy-29-eigene-geraete` | auf main |

Plan und Regeln: `docs/geraete-plan.md`. Berichte der Pakete: `docs/geraete-bericht-engine.md`, `-eq-dsp.md`, `-komp-dsp.md`, `-ui-eq.md`, `-ui-komp.md`.

## Was du bekommst

**Kanal-EQ**
- Bis zu 24 Bänder: Glocke, Tiefen-Shelf, Höhen-Shelf, Hochpass, Tiefpass, Kerbe, Bandpass, Kippe. Flanken von 6 bis 96 dB je Oktave. Jedes Band wirkt auf Stereo, Links, Rechts, Mitte oder Seite.
- Dynamische Bänder (Glocke und Shelf) mit Bereich, Schwelle (auch automatisch), Attack und Release. Sie hören auf das eigene Signal oder auf die Sidechain.
- Analyzer mit drei Spektren: vor dem EQ, nach dem EQ und Sidechain.
- Großes Fenster per Doppelklick, frei skalierbar. In der Geräte-Kette steht die Kurve in klein, im Mixer oben im Kanalzug die EQ-Vorschau. Ein Klick auf das leere Feld „EQ“ fügt den Kanal-EQ ein.

**Kompressor**
- Aufteilung und Regler wie im Logic-Kompressor: sieben Schaltungstypen, Schwelle, Ratio, Make-up, Knie, Attack, Release mit Auto, Auto Gain (Aus, 0 dB, −12 dB), Limiter, Verzerrung (Aus, Weich, Hart, Clip), Mix, Ein- und Ausgang, Zeiger oder Kurve.
- Seite „Sidechain“: Erkennung Max oder Summe, Peak oder RMS (nur „Klar Digital“), Filter mit fünf Arten, Abhören.
- Optik als Rack-Gerät, im Code gezeichnet. Der Inhalt skaliert mit dem Fenster.

**Beide**
- Einfügen über das Plugin-Menü oder die Leiste „Plugins“, Gruppe „OSYNTH“ ganz oben.
- Die Einstellungen stehen lesbar im Projekt. Speichern, Versionen und Undo wirken ohne Zutun. Der Versionsvergleich nennt jede Änderung, zum Beispiel „Kompressor auf ‚Ton‘: Ratio 4,0:1 → 8,0:1“.
- Jeder Regler ist automatisierbar. Bei Read bewegt sich der Regler mit der Kurve, Touch, Latch und Write zeichnen auf. Die Unterspur zeigt Werte in ihrer Einheit („1,80 kHz“).

## Starten

```sh
cd ~/projects/daw
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth
```

Immer beide bauen.

## Testliste für Steven

**Leise anfangen:** Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist an.

### Kanal-EQ (OSY-29)

1. **Einfügen:** Audiospur mit einem Loop. Im Mixer steht oben im Kanalzug das Feld „EQ“. Klick darauf: Im Insert steht „Kanal-EQ“, das Feld zeigt eine flache Linie.
2. **Fenster:** Doppelklick auf das Feld oder den Insert. Es öffnet sich ein eigenes Fenster „Kanal-EQ – <Spur>“. Größe ändern: Das Display wächst mit, Regler und Schrift bleiben gleich groß.
3. **Band anlegen:** Doppelklick ins Display bei 1 kHz, etwas über der Mitte. Es entsteht eine Glocke mit Punkt „1“, unten erscheint das Bedienfeld. Punkt ziehen, Mausrad über dem Punkt für Q, Umschalt für fein.
4. **Arten:** Doppelklick ganz links und ganz rechts ergibt Hochpass und Tiefpass, bei 30 Hz und 15 kHz Shelfs. Rechtsklick auf einen Punkt: Art, Flanke, Kanal, „Dynamisch machen“, Löschen.
5. **Zahl eintippen:** Doppelklick auf einen Punkt, „250“ tippen, Tab, „−3“, Enter.
6. **Abspielen (leise):** Im Fenster laufen die Spektren vor und nach dem EQ. Hörst du die Bänder so, wie die Kurve sie zeigt? Achte auf Höhen-Shelf und Glocken über 10 kHz: Dort stauchen einfache digitale EQs die Kurve, dieser laut Messung nicht.
7. **Fahrten:** Bei laufendem Ton einen Punkt schnell hin und her ziehen, auch mit hohem Q. Es darf nicht knistern.
8. **Dynamisches Band:** Glocke bei etwa 200 Hz, „Dynamik“ an, Bereich −9 dB. Die bewegte Kurve senkt sich, wenn es dort laut wird.
9. **Sidechain:** Oben im Fenster „Sidechain“ auf die Kick stellen. Ihr Spektrum erscheint als blaugrüne Linie. Im Bedienfeld des dynamischen Bands die Quelle auf „Sidechain“ stellen: Das Band duckt jetzt im Takt der Kick.
10. **Umgehen:** Ein/Aus oben links im Fenster. Der Wechsel blendet in 10 ms über, ohne Knacken.
11. **Fenster-Ebene (ungeprüft):** Bleibt das EQ-Fenster über dem OSYNTH-Fenster, auch nach einem Klick ins Hauptfenster? Bleibt ein Plugin-Fenster wie Pro-Q 4 über beiden? Das Skript dafür konnte in der Nacht niemand auf einem echten Monitor ansehen.

### Kompressor (OSY-58)

1. **Einfügen:** Reiter „Geräte“, „+“ am Ende der Kette, „Kompressor“. In der Kette steht die Kurzfassung mit Pegelminderung, Schwelle, Ratio und Make-up.
2. **Fenster:** Doppelklick auf den Gerätekopf. Fenster größer und kleiner ziehen: Die Frontplatte skaliert als Ganzes und bleibt scharf.
3. **Komprimieren (leise):** Schwelle herunterdrehen, bis der Zeiger ausschlägt. Ratio, Attack und Release ausprobieren. Stimmt der Zeiger mit dem überein, was du hörst?
4. **Schaltungstypen:** der Reihe nach durchschalten, bei gleicher Einstellung. „Klar Digital“ soll neutral sein, die anderen färben erst, wenn sie komprimieren. Bei „VCA Klassik“ sind Knie, Attack, Release und Auto gedimmt (feste Zeiten wie beim Vorbild). Die Typen sind nach Recherche gebaut, nicht nach dem Original gemessen: Sag, welche dir falsch vorkommen.
5. **Kurve:** Umschalter „Zeiger | Kurve“. Links die Kennlinie mit Arbeitspunkt, rechts der Verlauf der Pegelminderung.
6. **Auto Gain:** „0 dB“ und „−12 dB“. Die Lautstärke springt um den Betrag aus der Formel (Bezug − Schwelle) · (1 − 1/Ratio). Vorher leiser stellen.
7. **Limiter und Verzerrung:** Limiter „An“, Schwelle −6 dB, die LED leuchtet beim Begrenzen. Verzerrung auf Weich, Hart, Clip. „Weich“ hebt den Pegel um 3 dB wie beim Vorbild.
8. **Mix:** auf 1:1 stellen. Parallelkompression ohne hohlen Klang.
9. **Sidechain:** Im Fensterkopf „Sidechain“ auf die Kick stellen, Kompressor auf dem Bass: Der Bass duckt. Seite „Sidechain“: Filter an, Hochpass, „Abhören“ lässt dich das Detektorsignal hören.
10. **Regler:** senkrecht ziehen, Umschalt fein, Doppelklick oder Strg-Klick setzt zurück, Mausrad. Beim Überfahren steht der Wert an der Stelle des Aufdrucks; Doppelklick darauf öffnet die Eingabe.

### Beide

1. **Automation:** Taste A, bei der Spur „+ Parameter“, „Kompressor › Schwelle“ wählen, zwei Punkte setzen, abspielen: Der Regler im Fenster fährt mit. Modus auf Touch, abspielen, den Regler ziehen und loslassen: Die Kurve ist aufgezeichnet.
2. **Sichern und Neu-Öffnen:** Strg+S, beenden, neu starten. EQ, Bänder und Kompressor sind da, der Mixer zeigt die Kurve.
3. **Export:** Strg+B. Der Export klingt wie die Wiedergabe.
4. **Undo:** Strg+Z nimmt ein Ziehen als einen Schritt zurück, auch wenn das Geräte-Fenster den Fokus hat.
5. **Entfernen:** Rechtsklick auf den Insert, „Entfernen“, solange das Fenster offen ist: Das Fenster schließt sich.

## Messkurven und Belege

### Kanal-EQ

Messbericht: `docs/messungen/geraete/eq/bericht.md`, Kurven im selben Ordner. Gemessen am echten Gerät, offline.

| Eigenschaft | Gemessen |
|---|---|
| Glocke und Shelf gegen die Soll-Kurve bis 20 kHz | höchstens 0,034 dB Abweichung bei 44,1, 48 und 96 kHz, auch mit dem Band bei 16 und 20 kHz (Ziel 0,1 dB) |
| alle Arten und Flanken | 488 von 495 Fällen unter 0,1 dB; darüber nur Hochpässe mit Eckfrequenz bei 16 bis 20 kHz (bis 0,23 dB bei 44,1 kHz) |
| Durchlass ohne wirkendes Band | bitgleich |
| THD+N | −148 bis −153 dB, das ist die Grenze der 32-Bit-Schnittstelle |
| Latenz | 0 Samples |
| Parameterfahrten | Energie außerhalb des Tons −105 dB oder weniger |
| Stille nach Signal | Ausgang genau 0, Rechenzeit steigt nicht |
| Rechenzeit bei 48 kHz | 8 Glocken 0,3 % eines Kerns, 24 Bänder mit 96 dB/Okt 4,4 % |

Bilder: `frequenzgang_44100.png`, `abweichung_44100.png` (auch für 48000 und 96000), `flanken.png`, `fahrten_spektrum.png`, `dynamik_kennlinie.png`, `dynamik_zeiten.png`.

### Kompressor

Messbericht: `docs/messungen/geraete/kompressor/bericht.md`, 16 Bilder im selben Ordner.

| Eigenschaft | Gemessen |
|---|---|
| Null-Test, Ratio 1:1 ohne Make-up | Ausgang Bit für Bit gleich dem Eingang, bei allen sieben Typen |
| Kennlinie gegen die Anzeige | höchstens 0,002 dB Abweichung über 553 Messpunkte |
| „Klar Digital“ | THD unter −163 dB, Fremdanteile unter −112 dB, auch bei 40 Hz mit Attack 0 ms und Release 5 ms |
| gefärbte Typen bei schnellsten Zeiten | Fremdanteile unter −74 dB |
| „Clip“ 12 dB über der Decke | Aliasing im hörbaren Band −94 bis −111 dB (naives Abschneiden: −9 bis −42 dB) |
| Limiter | kein Sample über der Schwelle; zwischen den Samples bis +2,2 dB, weil er ohne Vorausschau arbeitet |
| Latenz | 0 Samples |
| Rechenzeit | 64 ns je Stereo-Sample („Klar Digital“), 126 bis 164 ns bei den anderen |

Die Reduktionsgrenzen je Typ treffen die am Vorbild gemessenen Werte (zum Beispiel „FET Vintage“ 19 dB). **Alle übrigen Zahlen der Typen sind Annahmen**, weil öffentliche Quellen für das Vorbild nur Rangfolgen nennen: Zeitfaktoren, Klirranteile, Kniebreiten. Der Bericht `docs/geraete-bericht-komp-dsp.md` listet 28 Annahmen einzeln. Sie stehen in einer Tabelle (`SCHALTUNGEN` in `crates/osynth-geraete/src/kompressor/schaltung.rs`) und lassen sich nachstellen, sobald der Messplatz mit Plugin Doctor (OSY-63) da ist.

### Durch das echte Programm

| Was | Test | Ergebnis |
|---|---|---|
| EQ senkt im Export so viel wie die Kurve sagt, Kompressor trifft die Kennlinie, Export nach Neu-Öffnen bitgleich | `crates/osynth/tests/eigen_neustart.rs` | EQ auf 0,05 dB, Kompressor auf 1 dB, Neustart bitgleich |
| Automation: Read bewegt den Regler, Touch zeichnet auf | `crates/osynth/tests/eigen_automation.rs` | grün |
| Kurve fährt den Ausgang des EQ, Export = Wiedergabe | `crates/osynth-engine/tests/eigene_geraete_automation.rs` | Abweichung unter 0,0001 |
| Ergebnis hängt nicht an der Blockgröße (Wiedergabe gegen Export) | `crates/osynth-geraete/tests/blockgroesse.rs` | Abweichung unter 0,000001 |
| EQ und Kompressor bedienen, sichern, neu öffnen, Undo | `eigen_eq.rs`, `eigen_kompressor_app.rs`, `eigen_sichern.rs` | grün |
| Kein Speicher im Audio-Thread | `assert_no_alloc` in `osynth-engine/tests/eigene_geraete.rs` und in `osynth-geraete` | grün |
| Denormal-Schutz im Audio-Block | `denormal_schutz_im_audio_block` | grün |

Testläufe nach dem letzten Merge mit main: `osynth-modell` 54, `osynth-geraete` 127, `projektstand` 39, `osynth-engine` 214, `osynth` 346 bestanden, keiner gescheitert. `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` ist leer.

## Bilder

Je DP-2 (2259 × 1271, ppp 1,7) und HDMI-A-1 (1920 × 1080, ppp 1,0), ohne Fenster erzeugt.

- **EQ**, `docs/bilder/geraete/eq/`: `fenster`, `fenster-band`, `fenster-dynamik`, `fenster-leer`, `fenster-umgangen`, `app-fenster`, `kette`, `mixer`, `mixer-viele`, `menue`, `leiste`, je `…-DP-2.png` und `…-HDMI-A-1.png`.
- **Kompressor**, `docs/bilder/geraete/kompressor/`: `ausgang`, `kurve`, `sidechain`, `gedimmt`, `ruhe`, `umgangen`, `wert`, `alternative` (Farbwelt Blaugrau), `kurz`, `app-fenster`, `app-kurve`, `app-sidechain`, `app-kette`, dazu das Fenster in 1440 × 942 und 720 × 471.

Die Spektren und Zeigerausschläge in den Bildern stammen aus erzeugtem Material, nicht aus laufendem Ton.

## Für Steven morgen früh

Gebaut ist überall der empfohlene Weg. Jede Stelle ist eine Konstante oder eine kleine Funktion.

### Zuerst ansehen

1. **Namen der Schaltungstypen.** Vorgabe war: keine Namen von Apple. Gebaut: „Klar Digital“, „VCA Studio“, „FET Studio“, „VCA Klassik“, „VCA Bus“, „FET Vintage“, „Opto Röhre“. Alternative: die sieben Bezeichnungen des Vorbilds; sechs davon sind allgemeine Fachwörter, nur „Platinum Digital“ ist ein Eigenname. „Opto Röhre“ hat keine Röhrenstufe im Signal, „Opto“ allein wäre genauer. Stelle: `KompTyp::NAMEN_ZEILEN` in `crates/osynth-modell/src/geraete.rs`.
2. **Farbwelt des Kompressors.** Gebaut: Graphit mit gebürstetem Schimmer, cremefarbenes Anzeigefeld, Bernstein für alles Leuchtende (`ausgang-960x628@1.7.png`). Alternative: blaugraue Platte, silbergraues Feld, eisblaues Licht, näher am Vorbild (`alternative-960x628@1.7.png`). Stelle: `rack::palette`.
3. **Mixer auf dem kleinen Monitor.** Auf HDMI-A-1 ist der Kanalzug 384 Punkte hoch. Mit EQ-Feld und Automationsmodus blieben dem Fader bei vier Inserts unter 50 Punkte. Gebaut: Dort zeigt der Kanalzug zwei Inserts, der Rest liegt hinter „+N weitere“ (`mixer-HDMI-A-1.png`); auf DP-2 bleiben vier. Alternative: mehr Inserts und ein kürzerer Fader, oder das EQ-Feld nur auf Kanälen mit EQ. Stelle: `insert_plaetze` und `EQ_FELD_IMMER` in `crates/osynth/src/eigen/mod.rs`.
4. **Rauschen der Vintage-Typen.** Am Vorbild rauschen „VCA Bus“ und „FET Vintage“ deutlich. Gebaut: kein Rauschen. Alternative: ein schaltbares, sehr leises Rauschen je Typ. Näher am Vorbild, hebt aber den Rauschteppich jeder Mischung.
5. **Peak oder RMS ab Werk.** Am Vorbild steht der digitale Typ laut einer Messung Dritter ab Werk auf RMS. Gebaut: Peak. Mit RMS setzt ein frisch eingefügter Kompressor etwa 3 dB später ein. Umstellen ist eine Zeile im Modell, danach müssen neun Tests und der Messbericht auf RMS nachgezogen werden.
6. **Einfacher Klick auf den Insert.** Gebaut nach deiner Vorgabe: Erst der Doppelklick öffnet das Fenster eines eigenen Geräts. Fremde Plugins öffnen weiter beim ersten Klick. Alternative: beide gleich (`INSERT_EINFACHKLICK_OEFFNET`).

### Kanal-EQ, Bedienung

7. **Band-Bedienfeld.** Gebaut: schwebend unten im Display, nur wenn ein Band gewählt ist (`fenster-band-DP-2.png`). Alternative: feste Leiste unter dem Display; verdeckt nichts, kostet aber dauerhaft 54 bis 96 Punkte Höhe.
8. **Wo der EQ beim Klick auf das leere Feld landet.** Gebaut: am Ende der Kette. Alternative: an erster Stelle hinter dem Instrument.
9. **Doppelklick auf einen Punkt.** Gebaut: Wert eintippen, Tab geht weiter. Alternative: Doppelklick setzt den Gain auf 0 dB.
10. **Mausrad bei Hoch- und Tiefpass.** Gebaut: schaltet die Flanke in Stufen, Q liegt auf dem senkrechten Ziehen. Alternative: Mausrad ist überall Q.
11. **Art eines neuen Bands.** Gebaut: unter 50 Hz Tiefen-Shelf, über 12 kHz Höhen-Shelf, ganz außen die Pässe. Alternative: Shelf erst unter 30 Hz und über 16 kHz.
12. **Kürzel im Geräte-Fenster.** Gebaut: Es reicht Leertaste, Strg+Z, Strg+Umschalt+Z und Strg+S an das Hauptfenster weiter. Alternative: alle außer Entf und Esc; dann schaltet ein versehentliches R im EQ-Fenster die Aufnahme ein.
13. **Sidechain-Schalter des Analyzers ohne Quelle.** Gebaut: bedienbar, der Tipp erklärt, dass oben eine Quelle fehlt. Alternative: ausgegraut.

### Kanal-EQ, Klang

14. **Gain-Skalierung und Dynamik.** Gebaut: Die Skalierung wirkt auch auf die Dynamik, bei 0 % ist der EQ flach. Alternative: nur auf den eingestellten Gain.
15. **Wie schnell die Dynamik voll greift.** Gebaut: volle Dynamik 12 dB über der Schwelle, weiches Knie (`docs/messungen/geraete/eq/dynamik_kennlinie.png`). Alternative: härter, schon nach 6 dB, oder ein eigener Regler.
16. **Automatische Schwelle.** Gebaut: der Durchschnittspegel im Band. Alternative: einige dB darunter, dann arbeitet das Band schon bei gleichmäßigem Material. FabFilter veröffentlicht sein Verfahren nicht; das ist nach Gehör zu stimmen.
17. **Umbau eines Bands** (Art oder Flanke wechseln). Gebaut: 10 ms aus- und einblenden. Alternative: altes und neues Filter überblenden, ohne Lücke, mit doppelter Rechenzeit für diese 10 ms.

### Kompressor

18. **Reduktionsgrenzen.** Gebaut: jeder Typ mindert höchstens so viel wie am Vorbild gemessen („FET Vintage“ 19 dB, „FET Studio“ 26 dB). Alternative: alle bis 48 dB frei.
19. **Decke der Verzerrung.** Gebaut: sauber, aber nicht fest; bei stark übersteuertem Material liegen einzelne Samples 2 bis 3 dB über 0 dBFS, für eine feste Decke schaltest du den Limiter dahinter ein. Alternative: feste Decke bei 0 dBFS; dann kommt das Aliasing eines einfachen Clippers zurück (−20 bis −50 dB statt −94 dB und besser).
20. **Haltezeit von „Klar Digital“ (15 ms).** Gebaut: mit Haltezeit, dadurch klirrt der Typ auch bei Bässen mit schnellstem Release nicht; das kürzeste Release wirkt wie 20 ms statt 5 ms. Alternative: ohne, dann stimmt das Release genau, und schnelle Zeiten verzerren Bässe hörbar.
21. **Zusatzpegel der Verzerrung.** Gebaut wie am Vorbild: „Weich“ +3 dB, „Hart“ +1,5 dB. Alternative: Pegel ausgleichen, damit das Einschalten nicht lauter macht.
22. **Wert eines Reglers.** Gebaut: beim Überfahren und Ziehen an der Stelle des Aufdrucks (`wert-960x628@1.7.png`). Alternative: festes Wertfeld unter jedem Regler; zeigt alles auf einen Blick, nimmt dem Gerät aber den analogen Eindruck.
23. **Farbe der Pegel-Meter.** Gebaut: Bernstein, über 0 dBFS rot. Alternative: grün, gelb, rot wie im Mixer.
24. **Kurven-Ansicht.** Gebaut: links die Kennlinie, rechts der Verlauf (`kurve-960x628@1.7.png`). Alternative: der Verlauf über die ganze Breite hinter der Kennlinie.
25. **Filterart der Sidechain.** Gebaut: fünf kleine Tasten mit gezeichnetem Verlauf. Alternative: Auswahlfeld mit ausgeschriebenem Namen.
26. **Kurzfassung in der Kette.** Gebaut: waagerechter Balken mit Zahl (`kurz-310x330@1.7.png`). Alternative: kleiner Bogen mit Zeiger.
27. **Aufdruck „OSYNTH Kompressor“** oben links auf der Platte. Der Fensterkopf nennt das Gerät schon. Soll er bleiben?

## Was offen ist

- **Kein Vergleich mit dem Original.** Logic läuft hier nicht. Zwei veröffentlichte Rangfolgen trifft der Kompressor nicht: „Opto“ ist hier sauberer als am Vorbild, und unter Extremlast verzerren andere Typen am stärksten. Nachstellen nach Messung mit Plugin Doctor: OSY-72.
- **Fenster über OSYNTH:** siehe Testliste EQ, Schritt 11 (OSY-71).
- **Taskleiste:** Die Geräte-Fenster haben unter KDE kein OSYNTH-Symbol. Das braucht eine `.desktop`-Datei in `packaging/` (OSY-71).
- **Fenstergröße** wird nur für die Sitzung gemerkt, nicht über den Neustart (OSY-71).
- **EQ:** Hochpass mit Eckfrequenz bei 16 bis 20 kHz weicht bei 44,1 kHz bis 0,23 dB ab. Oberhalb von 20 kHz weicht die Kurve bis Nyquist um 0,2 bis 1,6 dB vom Vorbild ab; ohne Latenz geht das nicht besser. Lineare Phase, Zwischenflanken, Brickwall und Allpass sind nicht gebaut (OSY-59).
- **Kompressor:** Der Limiter hält keine True-Peak-Grenze (ohne Vorausschau bis +2,2 dB zwischen den Samples). Mit eingeschalteter Verzerrung hat das Signal 0,1 bis 0,27 ms frequenzabhängige Laufzeit, die nicht als Latenz gemeldet wird; der Mix im Gerät bleibt davon unberührt (OSY-73).
- **Engine:** Ein Sprung im Transport setzt die Geräte nicht zurück. Sobald ein Gerät Latenz meldet (lineare Phase), muss das Umgehen den trockenen Weg verzögern (OSY-73).
- **Demo-Projekt:** „Nachtfahrt“ enthält die neuen Geräte noch nicht.
