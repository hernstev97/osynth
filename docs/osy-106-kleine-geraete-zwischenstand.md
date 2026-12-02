# OSY-106, die vier kleinen Punkte: Zwischenstand (Auftrag 0293)

Stand: 02.12.2026, abends. Branch `feat/osy-106-kleine-geraete`, abgezweigt von
`feat/osy-59-fabfilter-nachbau` (`5820ceb`). Nichts ist nach `main` oder in andere Branches
zusammengeführt, nichts gepusht.

Gebaut sind, in dieser Reihenfolge:

| Issue | Was | Stand |
|---|---|---|
| OSY-107 | Projektzeit im Projektmenü (geöffnet, gearbeitet) | fertig, In Review |
| OSY-108 | Clipper | fertig, In Review |
| OSY-109 | Transient-Shaper | fertig, In Review |
| OSY-110 | „Überdreht“: drei Bänder, die auf- und abwärts komprimieren | fertig, In Review |

Die drei Geräte stehen im Insert-Menü unter *OSYNTH*, hinter dem Sampler. Ihre Fenster sind flach
im OSYNTH-Designsystem gebaut wie Sampler und Kanal-Werkzeug; nur den Aufbau habe ich den
Vorbildern abgeschaut.

**Gegen die Vorbilder ist nichts gemessen.** StandardCLIP und OTT blieben zu (kein yabridge, kein
Wine, wie verlangt). Alle Messwerte unten stammen vom Messplatz an den eigenen Geräten.

## Startbefehl

Aus dem Worktree, ohne Installation:

```bash
cd /home/stevenh/.t3/worktrees/daw/feat-osy-106-kleine-ger-7da287bdd7148a35
OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo run --release -p osynth
```

Das Paket liegt unter `target/paket/` (Name und Commit stehen in der Übergabe). Installieren
macht Aleister.

> **Leise anfangen.** „Überdreht“ hebt Leises an und lässt Anschläge durch: Mit Tiefe 100 %
> kommen Schläge für einige Millisekunden bis 10 dB lauter heraus, als sie hineingehen. Das
> Gerät öffnet deshalb mit Tiefe 50 %. Den Clipper zuerst mit Eingang 0 dB öffnen. Kopfhörer-
> Deckel (−12 dB) und Ausgangsschutz (+18 dBFS) laufen wie immer als letzte Stufe.

## Testliste für Steven

### Projektzeit (OSY-107)

1. Projektmenü öffnen (Klick auf den Projektnamen links oben). Unter dem Projektnamen steht
   der Abschnitt **Projektzeit** mit zwei Zeilen: „Geöffnet“ und „Gearbeitet“, als
   Stunden:Minuten:Sekunden. Die Kopfzeile ist unverändert.
2. Menü offen lassen und die Maus bewegen: Beide Zeiten laufen, „Gearbeitet“ steht in heller
   Schrift.
3. Eine Minute nichts anfassen, nichts abspielen: „Gearbeitet“ bleibt stehen und wird grau,
   „Geöffnet“ läuft weiter.
4. Wiedergabe starten und die Hände wegnehmen: „Gearbeitet“ läuft weiter, solange es spielt.
5. OSYNTH beenden und neu starten: Beide Zeiten machen dort weiter, wo sie standen.
6. Eine alte Version wiederherstellen (Versionsmenü): Die Zeiten springen nicht zurück.
7. Der Punkt am Sichern-Knopf erscheint nicht, nur weil die Uhr läuft.

### Clipper (OSY-108)

1. Einfügen: Insert-Menü › OSYNTH › Clipper. Mit der Werkseinstellung (Decke 0 dB, Eingang
   0 dB) ändert er nichts Hörbares, solange nichts über 0 dBFS geht.
2. **Eingang** aufdrehen, bis im Verlauf rote Spitzen über der gelben Linie erscheinen. Rot
   ist, was abgeschnitten wird. Unten rechts steht, wie viel (dB) und die wahre Spitze am
   Ausgang (dBTP).
3. **Decke** herunterziehen: Die Linie wandert, kein Sample des Ausgangs liegt darüber.
4. **Weichheit**: von „Hart“ (Knick) bis „Weich 100 %“. Die Kennlinie rechts zeigt die Form,
   der Punkt darauf die letzte Spitze.
5. **Pegel angleichen** an: Der Ausgang nimmt weg, was der Eingang dazugibt. So hört man beim
   Drehen am Eingang nur das Abschneiden.
6. **Überabtastung**: Aus (keine Latenz, bei starkem Abschneiden rau in den Höhen), 2× bis
   32×. Werkseinstellung 4×. Die Latenz steht in der Ecke der Kennlinie; die Spur wird
   ausgeglichen.
7. Kurzfassung in der Geräte-Kette: Decke, Eingang, Form, kleiner Verlauf.

### Transient-Shaper (OSY-109)

1. Auf eine Schlagzeug-Spur legen. **Anschlag** nach rechts: Die Schläge werden knackiger,
   nach links weicher. **Ausklang** nach rechts: Raum und Fell klingen länger, nach links
   kürzer und trockener.
2. Im Verlauf steht die Pegeländerung über die Zeit: gelb nach oben (Anhebung), blau nach
   unten (Absenkung). Darunter die stärkste Anhebung und Absenkung der letzten Sekunden.
3. Leise und laute Schläge werden gleich behandelt; es gibt keine Schwelle.
4. Ein gehaltener Ton (Pad, Bass) bleibt unverändert, auch mit beiden Reglern am Anschlag.
5. **Mix** mischt das Original dazu, **Ausgang** stellt den Pegel.

### Überdreht (OSY-110)

1. Einfügen und **Tiefe** aufdrehen: Leises kommt hoch, Lautes wird gedrückt, in drei Bändern
   (unter 88 Hz, bis 2,5 kHz, darüber).
2. Je Band zeigt der Balken den Pegel (weißer Strich), die beiden festen Schwellen (graue
   Striche) und was das Band gerade tut: gelb nach rechts hebt an, blau nach links senkt ab.
   Die Zahl daneben ist die Änderung in dB.
3. **Zeit** nach links: schneller und aggressiver, nach rechts träger.
4. **Eingang** schiebt alles gegen die Schwellen (mehr Eingang, mehr Absenkung).
5. Je Band: **Aufwärts** und **Abwärts** (wie viel von beidem), **Pegel** (wirkt auch bei
   Tiefe 0).
6. Tiefe 0 und alle Pegel 0: Das Gerät ist im Frequenzgang neutral.

## Tests

Alle Läufe gedrosselt (`nice -n 19 ionice -c3`, vier Jobs, zwei Test-Threads) und in einem
Sandkasten mit eigenem HOME, ohne D-Bus, ohne Bildschirm und ohne Audio-Server: So kann kein
Test ein fremdes Plugin finden oder etwas abspielen.

| Crate | Testprogramme | bestanden | gescheitert | ausgelassen |
|---|---:|---:|---:|---:|
| `osynth-modell` | 4 | 78 | 0 | 0 |
| `osynth-geraete` | 32 | 410 | 0 | 2 |
| `projektstand` | 8 | 53 | 0 | 0 |
| `osynth-messplatz` | 24 | 188 | 0 | 0 |
| `osynth-engine` | 48 | 275 | 0 | 3 |
| `osynth` | 84 | 594 | 3 | 3 |

Die acht ausgelassenen Tests waren schon vorher `#[ignore]`. Zu den drei gescheiterten:

- `mixer_inserts::osy96_alt_kopie_fremdes_plugin_mit_laufendem_zustand` braucht Dragonfly Room
  Reverb, ein fremdes Plugin. Im Sandkasten findet er es nicht und scheitert laut. **Nicht
  gelaufen**, weil gerade kein fremdes Plugin geladen werden darf.
- `werkzeuge::clips_einfuegen_leert_das_ziel_nicht` und
  `werkzeuge::marquee_einfuegen_leert_nur_die_zielspuren` waren im Gesamtlauf rot und in zwei
  Wiederholungen des ganzen Testprogramms grün (mit einem und mit zwei Threads). Beide fügen aus
  der Zwischenablage ein; vermutlich kommen sich parallele Tests dabei in die Quere. Mit meinen
  Änderungen haben sie nichts zu tun, ich habe dort nichts angefasst. Das gehört in ein eigenes
  Issue neben OSY-105.

**Still übersprungen** haben sich im Sandkasten die Engine-Tests, die ein fremdes Plugin
brauchen und es nicht fanden: die Fälle mit Dragonfly, Serum 2, Spectral Shift, Kontakt und
Pro-C 3 in `plugins`, `automation_vst3`, `sidechain_vst3`, `midi_regler`, `steps`, `raten`,
`latenz`, `echtzeit`, `engine`, `pruefung_export`, `pruefung_neustart` und `plugin_zustand`.
Sie zählen oben als bestanden, haben aber nichts geprüft. An der Plugin-Übergabe, am
Rechenplan und an der Frist habe ich nichts geändert.

Dazu:

- `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"`: leer (keine `Cargo.toml` geändert).
- `assert_no_alloc`: neuer Test `klein_echtzeit` für alle drei Geräte in allen Stufen der
  Überabtastung, mit Reglerfahrten, Automation, Umgehen und Blockgrößen 1 bis 512.
- Latenz: Der Engine-Test `gemeldete_latenz_passt_zum_geraet` prüft jetzt auch die drei neuen
  Geräte bei 44,1, 48 und 96 kHz. Im Export liegt das Ergebnis hinter Clipper und
  Transient-Shaper Sample für Sample auf dem Original (`eigen_klein`).
- Blockgrößen 1 bis 4096: Clipper, Transient-Shaper und Überdreht liefern bitgleich dasselbe.
- NaN und Inf auf einem oder beiden Kanälen: alle drei heilen sich selbst.
- Der Limiter rechnet unverändert, obwohl seine Wachstufe einen zweiten Konstruktor bekommen
  hat: alle Limiter-Tests grün.

**Nicht gelaufen:** `osynth --leistung`. Der Lauf hängt einen Client an dein Audiogerät und
lädt Plugins, beides war untersagt, und Rechenplan, Plugin-Übergabe und Frist sind
unberührt. Auch die Prüfreihe des Messplatzes (462 Fälle) lief nicht neu: Am Messplatz habe
ich nur drei Kandidaten-Namen ergänzt.

## Messwerte

Alle Zahlen stehen mit Herkunft in
[messungen/messplatz/osy-106/bericht.md](messungen/messplatz/osy-106/bericht.md), neu erzeugt mit
`tools/messplatz/osy106_messen.sh`. 48 kHz, Blöcke von 512 Samples.

### Clipper

| Was | Wert |
|---|---|
| Kennlinie (Grundton eines Sinus gegen die Formel), Hart / Weich 50 % / Weich 100 % | 0,011 / 0,001 / 0,0003 dB daneben |
| Decke an Programm-Material, 12 dB hineingeschoben | Sample-Spitze −1,0000 dBFS bei Decke −1 dBFS, ohne und mit Überabtastung |
| Wahre Spitze dabei (BS.1770-4) | ohne Überabtastung +2,7 dBTP, mit 4× −0,65 dBTP |
| Aliasing unter 20 kHz, Ton 1 kHz, 12 dB in die Decke, hart | Aus −42 dB, 2× −72 dB, 4× −83 dB, 8× bis 32× −84 dB |
| dasselbe bei 5 kHz | Aus −21 dB, 2× −54 dB, 4× bis 32× −72 dB |
| dasselbe bei 100 Hz | Aus −73 dB, mit Überabtastung −112 bis −115 dB |
| Weich 100 %, 4×, 1 kHz | −105 dB |
| Latenz | Aus 0; 2× 153, 4× 160, 8× 162, 16× 163, 32× 164 Samples (3,2 bis 3,4 ms), gemessen wie gemeldet |
| Unter der Decke, 4× | Betrag ±0,006 dB bis 20 kHz, Phase 2,2° bei 20 kHz |
| Lautheit bei 12 dB in der Decke, dichtes Material | mit 4× um 1,4 LU leiser als ohne Überabtastung (die Wachstufe senkt ab) |
| Aliasing gesamt, also mit dem Bereich 20 bis 24 kHz, Ton 5 kHz | −30 dB bei jeder Stufe (unhörbar, siehe unten) |
| Rechenzeit je 512er-Block | Aus 0,05 %, 4× 1,0 %, 32× 3,3 % eines Kerns (Median) |

Mehr als 4× bringt kaum noch etwas (bei 1 kHz −83 gegen −84 dB): Was dann bleibt, kommt von
der Wachstufe.

### Transient-Shaper

| Was | Wert |
|---|---|
| Anschlag ±100 %, Ton springt um 34 dB nach oben | ±12,6 dB nach 1 ms, ±8,7 dB nach 5 ms, ±2,4 dB nach 20 ms, 0 nach 50 ms |
| Ausklang ±100 %, Ton fällt um 34 dB | ±1,9 dB nach 10 ms, ±9,2 dB nach 50 ms, ±15,5 dB nach 100 ms, ±20 dB nach 200 ms |
| Stehender Ton (51 Hz bis 5 kHz), volle Regler | Verstärkung 0,000 dB, THD unter −170 dB (das ist die Grenze von 32-Bit-Gleitkomma) |
| Pegelunabhängigkeit, Schläge bei 0 / −12 / −30 dBFS | Wirkung auf 0,02 dB gleich (Test) |
| Latenz | 72 Samples (1,5 ms), gemessen wie gemeldet |
| Regler auf 0 % | bitgenau der verzögerte Eingang |
| Rechenzeit | 0,23 % eines Kerns (Median) |

### Überdreht

| Was | Wert |
|---|---|
| Summe der Bänder bei Tiefe 0, Betrag 20 Hz bis 20 kHz | 4·10⁻⁷ dB neben 0 dB |
| Phase bei Tiefe 0 | dreht an den beiden Kanten (Allpass), wie jede Frequenzweiche ohne Latenz |
| Kennlinie je Band gegen die Rechnung, Tiefe 100 % | Tiefen 0,007 dB, Mitten 0,003 dB, Höhen 0,003 dB daneben |
| Mitten: Ton mit −60 / −36 / −12 / 0 dBFS | +20,0 / +7,8 / −9,1 / −20,0 dB |
| Attack der Mitten, Zeit 100 % (Sprung −36 → −6 dBFS) | −9,8 dB nach 10 ms, −15,1 dB nach 50 ms |
| Release der Mitten | zurück auf 0 dB nach rund 0,5 s, voll nach 1 s |
| Stehender Ton, Zeit 100 % | THD −105 bis −142 dB |
| Stehender Ton, kürzeste Zeit (10 %) | THD −85 dB bei 100 Hz, sonst unter −117 dB |
| Latenz | 0 |
| Rechenzeit | 0,9 % eines Kerns (Median) |

## Wie die Geräte rechnen, kurz

**Clipper.** Kennlinie mit einstellbarem Knie. Mit Überabtastung läuft sie über die
linearphasige Kaskade des Limiters und rechnet dort mit ADAA (mittelt über die Strecke zwischen
zwei Samples statt Punkte zu nehmen). Nach dem Heruntertasten schwingt das Filter an
abgeschnittenen Kanten über; damit trotzdem kein Sample über der Decke liegt, senkt die
Wachstufe des Limiters dort ab. Zwei naheliegende Wege habe ich gemessen und verworfen: hart
nachschneiden (bringt das Aliasing zurück, −28 dB) und jedem Überschwinger einzeln folgen
(Nebenlinien bei −60 dB). Jetzt klingt die Absenkung über sechs Sekunden aus und steht damit
über die Schwingung still.

**Transient-Shaper.** Zwei Paare von Hüllkurvenfolgern. Das erste Paar unterscheidet sich nur
im Attack: Ihr Abstand ist der Anschlag. Das zweite nur im Release: Ihr Abstand wächst, solange
etwas schneller abklingt als der träge Folger, das ist der Ausklang. Die Hüllkurve ist der
Betrag des analytischen Signals (Hilbert-Paar aus der Multiband-Dynamik), darum ist sie bei
einem stehenden Ton glatt und das Gerät fasst ihn nicht an. 1,5 ms Vorausschau, damit die
Anhebung schon da ist, wenn der Schlag kommt.

**Überdreht.** Die Frequenzweiche des Modus „Minimal“ der Multiband-Dynamik mit zwei Kanten
(24 dB/Okt), je Band ein Folger und eine Kennlinie, die unter der einen Schwelle anhebt und über
der anderen absenkt. Schwellen, Verhältnisse, Zeiten und Bandpegel sind die öffentlich
beschriebenen Werte der bekannten Voreinstellung; nachgemessen am Original sind sie nicht.

**Projektzeit.** Der Stand liegt in `verlauf/arbeitszeit.json` neben den Versionen, nicht im
Projektstand. Ein tickender Zähler im Projekt würde es dauernd als ungesichert zeigen, jede
Autosicherung auslösen und beim Wiederherstellen einer alten Version zurückspringen.

## Bilder

Ohne Fenster erzeugt (Beispiele `eq_bild` und `ansicht`). Die Geräte rechnen dabei wirklich,
offline und stumm, über ein erzeugtes Schlagzeug-Muster.

| Was | Bild |
|---|---|
| Projektmenü mit Projektzeit | [projekt-menue-zeit](bilder/osy-106/projekt-menue-zeit-1920x1080@1.png) |
| Clipper | [hart](bilder/osy-106/clipper-fenster-600x348@1.7.png), [weich](bilder/osy-106/clipper-fenster-weich-600x348@1.7.png), [ohne Signal](bilder/osy-106/clipper-fenster-leer-600x348@1.7.png) |
| Transient-Shaper | [im Lauf](bilder/osy-106/transient-fenster-540x314@1.7.png), [umgangen](bilder/osy-106/transient-fenster-umgangen-540x314@1.7.png) |
| Überdreht | [im Lauf](bilder/osy-106/aufab-fenster-800x266@1.7.png), [ohne Signal](bilder/osy-106/aufab-fenster-leer-800x266@1.7.png) |
| Alle drei in der Geräte-Kette | [klein-kette](bilder/osy-106/klein-kette-1920x1080@1.png) |
| Insert-Menü mit den neuen Geräten | [menue](bilder/osy-106/menue-1920x1080@1.png) |

## Offene Fragen an Steven

Bis du antwortest, gilt die genannte Vorgabe; jede ist an einer Stelle änderbar.

**Projektzeit**
1. **Schwelle für „Gearbeitet“.** Vorgabe: 60 Sekunden nach der letzten Eingabe zählt die Zeit
   noch. Hinhören und Überlegen zwischen zwei Handgriffen dauert selten länger; wer länger
   nichts anfasst und nichts hört, ist nicht am Platz. Wie FL Studio seine Schwelle legt, habe
   ich nicht nachgeschlagen. Kürzer oder länger?
2. **Ton am Master zählt als Arbeit.** Vorgabe: ja. Wer auf dem Keyboard spielt oder im
   Fenster eines Plugins einen Klang sucht, arbeitet, auch ohne Wiedergabe. Kehrseite: Ein
   Synth, der von selbst weiterdröhnt, zählt mit.
3. **Zurücksetzen.** Es gibt keinen Knopf dafür. FL Studio hat einen. Gewünscht?
4. **Anzeige.** `h:mm:ss`. Lieber „6 Std 41 Min“?

**Clipper**
5. **Decke halten oder lauter sein.** Vorgabe: Mit Überabtastung hält die Wachstufe die Decke
   an jedem Sample; das kostet bei starkem Abschneiden Pegel (gemessen 1,4 LU bei 12 dB in der
   Decke). Die Alternative wäre ein Schalter, der die Wachstufe abschaltet: lauter und ohne
   die 2,3 ms Latenz der Wachstufe, aber die Spitzen liegen dann bis rund 1,5 dB über der
   Decke. In die andere Richtung ginge auch ein Schalter „True Peak“, mit dem die Decke
   zwischen den Samples gilt (jetzt gemessen: 0,35 dB darüber). Willst du einen davon?
6. **Überabtastung ab Werk.** Vorgabe: 4× (3,3 ms Latenz, rund 1 % eines Kerns). Ohne
   Überabtastung hat der Clipper keine Latenz und kostet fast nichts, klingt bei starkem
   Abschneiden aber rau.
7. **Decke und Eingang** reichen bis ±24 dB. Reicht das?
8. **Mitte/Seite** getrennt abschneiden (kann das Vorbild) ist nicht gebaut. Gewünscht?

**Transient-Shaper**
9. **Latenz.** Vorgabe: fest 1,5 ms Vorausschau. Damit steht die Anhebung schon beim ersten
   Sample des Schlags, und Absenken fängt die erste Spitze. Ohne Vorausschau gäbe es keine
   Latenz, aber die erste halbe Millisekunde bliebe unbearbeitet. Soll es einen Schalter „ohne
   Latenz“ geben?
10. **Stärke.** Bei ±100 % ändert der Anschlag um höchstens 15 dB, der Ausklang um höchstens
    24 dB. Passt das?

**Überdreht**
11. **Name.** Vorgabe: „Überdreht“ (für „over the top“), weil die eigenen Geräte eigene Namen
    tragen. Im Insert-Menü findest du es unter diesem Namen. Soll es „OTT“ heißen?
12. **Tiefe ab Werk.** Vorgabe: 50 %. Das Vorbild öffnet nach meiner Erinnerung mit 100 %; das
    ist mir zum Einfügen in ein laufendes Projekt zu laut.
13. **Aufwärts und Abwärts je Band.** So steht es im Issue. Das Vorbild hat dafür zwei Regler
    für alle Bänder zusammen. Je Band ist mächtiger, kostet aber sechs Regler statt zwei. So
    lassen?
14. **Feste Schwellen und Trennfrequenzen.** Vorgabe: fest (88,3 Hz und 2,5 kHz), der Regler
    „Eingang“ schiebt das Signal dagegen. Im Vorbild lassen sich die Schwellen im Bild ziehen.
    Gewünscht?
15. **Werte der Voreinstellung.** Schwellen, Verhältnisse, Zeiten und Bandpegel habe ich aus
    dem Gedächtnis nach den öffentlich bekannten Werten gesetzt (`crates/osynth-geraete/src/
    aufab.rs`, Tabelle `BAENDER`). Ob das Vorbild seine Pegel als Spitze oder als Effektivwert
    misst, weiß ich nicht; hier liest ein Sinus mit Spitze 0 dBFS 0 dB. Wenn der PC frei ist,
    reicht ein gebündelter Messlauf am Original, um das zu klären.

## Was Steven und Aleister sonst wissen sollten

- **Der Clipper ist mit Überabtastung leiser als ohne.** Nach dem Heruntertasten schwingt
  das Filter über; die Wachstufe senkt ab, bis diese Überschwinger auf der Decke liegen, und
  lässt die Absenkung über sechs Sekunden ausklingen. Gemessen an dichtem Material mit 12 dB
  in der Decke: 1,4 LU leiser als ohne Überabtastung, an einem einzelnen Ton 0,14 dB. Dafür
  liegt die wahre Spitze 3,4 dB tiefer (−0,65 statt +2,7 dBTP). Das ist der Preis dafür, dass
  die Decke hält und das Aliasing wegbleibt. Frage 5 unten hängt daran.
- **Aliasing zwischen 20 und 24 kHz.** Das erste Filter der Überabtastung sperrt erst ab
  28 kHz. Obertöne zwischen 24 und 28 kHz falten deshalb in den Bereich von 20 bis 24 kHz,
  bei einem hart abgeschnittenen Ton von 5 kHz mit −30 dB. Hören kann man das nicht. Wer die
  Spur danach tiefer stimmt (Varispeed), holt es herunter. Der Limiter benutzt dieselbe
  Kaskade. Ein steileres erstes Filter wäre ein eigener kleiner Auftrag.
- **Die Projektzeit fordert kein Neuzeichnen an.** Die Oberfläche zeichnet ohnehin fünfmal je
  Sekunde; das reicht, damit die Sekunden im offenen Menü laufen.
- **Geschrieben wird die Projektzeit** mit jeder Autosicherung (alle 30 s), jeder Version und
  beim Schließen. Nach einem Absturz fehlen höchstens 30 Sekunden.
- **Zwei Bildszenen sind neu:** `eq_bild … klein-kette` und `ansicht … projekt-menue-zeit`. Beide
  laufen ohne Demo-Projekt, also ohne Serum 2.
- **Fremde Plugins:** In diesem Auftrag ist keines geladen worden, kein yabridge, kein Wine.
- **Plattenlast:** Am Anfang habe ich den Build-Cache einmal per Reflink kopiert (`target/debug`
  und `target/release`), bevor Aleisters Ergänzung kam. Danach nichts dergleichen mehr; alle
  Läufe mit `ionice -c3`, immer nur einer.
