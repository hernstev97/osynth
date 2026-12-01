# OSYNTH Automation und Step-Sequencer: Zwischenstand

Stand 1.12.2026, 1:30 nachts. Für Steven.

## Kurz

Beide Meilensteine sind gebaut und auf main, alle sechs Issues stehen in Selfbound auf „In Review“:

- **Automation (OSY-21):** Kurven für Lautstärke, Pan, Stumm, Sends und Plugin-Parameter in Unterspuren unter der Spur (Taste A), Modi Aus, Read, Touch, Latch, Write im Spurkopf und im Mixer. Der Latenzausgleich ist mit Automation geprüft.
- **Tempo- und Taktartwechsel (OSY-23):** Tempo-Spur und Taktart-Zeile über den Spuren (Taste G), Sprünge und Rampen. Das Taktart-Feld der Kopfzeile ändert jetzt Zähler und Nenner.
- **Varispeed (OSY-22):** Feld in der Kopfzeile, drei Modi wie Logic.
- **CC, Pitchbend, Sustain (OSY-24):** Aufnahme speichert sie mit den Noten, die Pianoroll bearbeitet sie im Bereich unter den Noten.
- **Step-Sequencer (OSY-26):** Muster-Clips auf der Spur, Step-Sequencer im FL-Stil, eingebautes Drum-Kit, Leiste „Steps“.
- **Drummer (OSY-27):** acht Stile, Feld laut/leise × einfach/komplex, Regler je Instrument, Fills, Swing, Ghosts. Er schreibt seine Steps sichtbar in den Step-Sequencer. Dazu drei selbst erzeugte Elektro-Kits.

**Alles ist offline getestet, nichts davon habe ich hörbar abgespielt.** Die drei Kits und die Stile des Drummers hat noch niemand gehört, nur gemessen. Darum fängt die Testliste leise an.

Was ich bei Bediendetails nach Logic bzw. FL entschieden habe, steht unten: Stellen mit einer echten Alternative unter „Für Steven morgen früh“, der Rest unter „Offene Fragen“. Fünf Pakete liefen parallel, die Drummer-Oberfläche danach.

| Paket | Issues | Branch | Stand |
|---|---|---|---|
| Automation | OSY-21 | `feat/osy-21-automation` | **auf main** (`6640760`), zum Testen |
| Tempo und Varispeed | OSY-23, OSY-22 | `feat/osy-23-tempo` | **auf main** (`c93de99`), zum Testen |
| CC, Pitchbend, Sustain | OSY-24 | `feat/osy-24-midi-cc` | **auf main** (`bdeca12`), zum Testen |
| Step-Sequencer | OSY-26 | `feat/osy-26-steps` | **auf main** (`8663451`), zum Testen |
| Drummer, Kern (Stile, Erzeuger, Werks-Klänge) | OSY-27, Teil 1 | `feat/osy-27-drummer-kern` | **auf main** (`80ae126`) |
| Drummer, Oberfläche | OSY-27, Teil 2 | `feat/osy-27-drummer` | **auf main** (`a47c9f9`), zum Testen |

OSY-25 (Hüllkurve steuert Regler) baue ich nicht, dazu hast du noch nichts gesagt.

Plan und Regeln stehen in `docs/automation-steps-plan.md`.

## Deine Entscheidungen vom 30.11., 22:35

Du hast bei allen vier Fragen den Vorschlag gewählt. Die Entwürfe liegen unter `design/automation-steps/`.

- **Step-Sequencer:** Muster-Clips auf der Spur wie Logics Pattern-Regionen, bearbeitet unten im Step-Sequencer im FL-Stil. Die Leiste „Steps“ links listet die Muster. Bild: `design/automation-steps/frage-steps.png`, obere Hälfte.
- **Automation:** Unterspuren unter der Spur, Taste A blendet sie ein und aus, Modus im Spurkopf. Bild: `design/automation-steps/frage-automation.png`, obere Hälfte.
- **Drummer:** Drummer und Steps in einer Ansicht, „Von Hand weiter“ übergibt das Muster an dich. Bild: `design/automation-steps/frage-drummer.png`, obere Hälfte.
- **Klang einer Zeile:** eingebautes Drum-Kit (eine Zeile = ein Sample aus der Bibliothek), auf Spuren mit Serum oder Kontakt Zeilen als Noten. OSYNTH bringt drei selbst erzeugte Elektro-Kits mit.

## Für Steven morgen früh

Du hast gesagt: Rückfragen in der Nacht mit dem empfohlenen Weg lösen und dir morgens die Alternative zeigen. Hier sammle ich jede solche Stelle mit der Alternative als Bild oder kurzer Beschreibung. Gebaut ist immer der empfohlene Weg.

### Automation (OSY-21)

Bilder der gebauten Fassung: `docs/bilder/automation-steps/automation/` (`automation`, `automation-parameter`, `automation-modus`, `automation-mixer`, je DP-2 und HDMI-A-1).

1. **Wo „+ Parameter“ steht.** Gebaut wie im Entwurf: unter Spuren, die schon eine Unterspur haben, dazu unter der ausgewählten Spur. Nachteil: Wechselst du die Auswahl, springt das Arrangement um eine Zeile. Alternative mit Bild: „+ Parameter“ unter jeder Spur, `docs/bilder/automation-steps/automation/automation-plus-alternative-DP-2.png` und `-HDMI-A-1.png` gegen `automation-DP-2.png`. Dann springt nichts, aber acht Spuren haben acht Zeilen mehr. Umstellen ist eine Konstante.
2. **Automation mit Clips bewegen.** Gebaut: „Nie“, verschobene Clips lassen die Kurven stehen. Alternative: „Immer“, die Punkte unter dem Clip wandern mit. Das ist fertig gebaut und getestet, eine Konstante schaltet um. Logic bietet Nie, Immer oder Fragen als Einstellung; welche davon Logics Vorgabe ist, konnte ich nicht nachschlagen. Vorschlag für später: als Einstellung unter Allgemein.
3. **Parameter einer Unterspur wechseln.** Gebaut: Wählst du im Kopf einer Unterspur mit Punkten einen anderen Parameter, behält sie die Punkte und steuert danach den neuen Parameter. Alternative: Die Wahl ist gesperrt, sobald Punkte da sind; einen weiteren Parameter legst du mit „+ Parameter“ an.
4. **Touch und die Stumm-Taste.** Gebaut: Ein Klick hat keine Dauer, deshalb schreibt Stumm in Touch bis Stop weiter (wie Latch). Alternative: nur einen Punkt setzen.
5. **Nach Write.** Gebaut: Der Kanal wechselt nach dem Durchgang auf Touch (Logics Vorgabe). Alternative: Write bleibt stehen, mit der Gefahr, beim nächsten Play alles zu überschreiben.
6. **Rückkehr nach Touch.** Gebaut: Beim Loslassen springt der Wert sofort auf die Kurve zurück. Alternative: eine feste Rampe von 200 ms (Logic nennt das „Ramp Time“).

### Drummer (OSY-27)

Bilder der gebauten Fassung: `docs/bilder/automation-steps/drummer/` (`drummer`, `drummer-spielt`, `drummer-trap`, `drummer-aus`, `drummer-ziehen`, `drummer-kitmenue`, `drummer-kopfmenue`, `drummer-zeilenmenue`, je DP-2 und HDMI-A-1).

1. **Ein oder zwei Fill-Regler.** Gebaut: einer („aus“, „selten“, „mittel“, „oft“), mehr heißt öfter und größer. Alternative mit Bild: „Fills“ und „Größe“ getrennt, `docs/bilder/automation-steps/drummer/drummer-zwei-fills-DP-2.png` und `-HDMI-A-1.png`.
2. **Was „Neu würfeln“ wechselt.** Gebaut: Saat und Grundmuster; der Name zeigt, was gewechselt hat („Techno · Gerade“ wird „Techno · Treibend“). Alternative mit Bild: Das Grundmuster ist eine Auswahl unter dem Stil in der Leiste, Würfeln ändert nur die Verzierungen, `docs/bilder/automation-steps/drummer/drummer-grundmuster-DP-2.png` und `-HDMI-A-1.png`.
3. **Step von Hand bei eingeschaltetem Drummer.** Gebaut (Logic): Die Steps sind gesperrt, ein Klick zeigt den Hinweis auf „Von Hand weiter“. Alternative: Der erste Klick auf einen Step schaltet den Drummer ab und gilt schon; ein Handgriff weniger, aber ein versehentlicher Klick nimmt den Drummer weg.
4. **„Drummer“ und „Von Hand weiter“.** Gebaut: Beide schalten den Drummer ab, die Einstellungen ruhen im Muster, und der Schalter „Drummer“ holt denselben Drummer zurück (er überschreibt dabei, was du von Hand gesetzt hast; Strg+Z holt es zurück). Alternative: „Von Hand weiter“ wirft die Einstellungen weg.
5. **Namen der Kits.** Gebaut: „Rund“, „Druck“, „Hart“. Alternative: „808“, „909“, „Modern“. Das erkennt jeder sofort, es sind aber die Modellnummern eines anderen Herstellers.
6. **6 dB Reserve auf den Werks-Klängen (nicht beauftragt, vom Subagent ergänzt).** Gebaut: Die Klänge kommen 6 dB leiser ins Projekt, damit ein Drummer-Clip bei Fader 0 dB nie übersteuert (ohne das bis +2,6 dBFS im lautesten Eck). Alternative: volle Pegel und der Fader einer neuen Drum-Spur auf −6 dB; das schützt nicht, wenn du ein Kit in eine vorhandene Spur lädst.
7. **Länge eines neuen Drummer-Clips.** Gebaut: acht Takte wie Logic, damit bei „Fills mittel“ am Ende ein Fill zu hören ist. Alternative: vier Takte wie im Entwurf, dann hat ein neuer Clip kein Fill.
8. **Leere Zeilen.** Gebaut: Nur Zeilen mit Schlägen sind zu sehen; was einmal zu sehen war, bleibt, solange der Clip offen ist. Alternative: immer alle Zeilen des Stils, bis zu zwölf.
9. **Swing bei Trap.** Gebaut: Trap schreibt in 1/32, der Swing steht auf 0 und der Regler ruht. Alternative: Der Regler verschiebt die 32stel; das klingt nach Shuffle auf den Rolls.
10. **Stil wechseln.** Gebaut: Ein Klick auf einen Stil in der Leiste wechselt den Stil des offenen Clips; mit geschlossener Leiste geht es nicht. Alternative: ein Auswahlfeld „Stil“ im Editor.

### Tempo, Taktart und Varispeed (OSY-23, OSY-22)

Bilder der gebauten Fassung: `docs/bilder/automation-steps/zeit/` (`tempo`, `tempo-menue`, `tempo-taktart`, `tempo-editor`, `varispeed`, `varispeed-an`, je DP-2 und HDMI-A-1). Bilder der Alternativen gibt es nicht.

1. **Bandmaschine und Plugin-Instrumente (das habe ich so vorgegeben, nicht du).** Gebaut: „Varispeed (Geschwindigkeit und Tonhöhe)“ wirkt am Ausgang wie ein echtes Band und nimmt alles mit, auch Serum, Hall-Fahnen, Metronom und Vorhören. Alternative (Logic): In diesem Modus bleiben Software-Instrumente auf ihrer Tonhöhe, nur Audiospuren klingen höher oder tiefer; dafür gibt es dort „Varispeed und MIDI“. Der Modus „Varispeed und MIDI“ ist bei uns zusätzlich gebaut wie in Logic (Noten um ganze Halbtöne versetzt, Drum-Kit-Spuren ausgenommen).
2. **Varispeed im Projekt gespeichert.** Gebaut: Der Wert steht im Projekt und ist nach dem Öffnen wieder an. Alternative: Varispeed ist ein Zustand des Programms und nach jedem Öffnen aus; das schützt vor einem versehentlich verstimmten Projekt. Was Logic tut, ist nicht nachgeschlagen.
3. **Clips ohne „folgt Tempo“ bei einer Tempoänderung.** Gebaut (Logic): Sie behalten ihre Dauer in Sekunden, ihre Länge in Takten ändert sich. Alternative: Die Länge in Takten bleibt wie bisher. Umstellen ist eine Konstante in `zeitfeld.rs`.
4. **Tempo-Feld der Kopfzeile.** Gebaut (Logic): Ziehen ändert den Tempopunkt an der Abspielposition. Alternative: immer das Tempo am Songanfang.
5. **Klick aufs Varispeed-Feld.** Gebaut: Der Klick öffnet das Menü, An/Aus ist der erste Eintrag. Alternative: Der Klick schaltet direkt an und aus, den Modus wählst du per Rechtsklick.
6. **Globale Spur.** Gebaut: Taktart und Tempo zusammen, ein Knopf „G Tempo“. Alternative: beide einzeln einblendbar, dazu die Abschnitte („Intro“, „Drop“) als dritte Zeile.
7. **Taktart-Feld in der Taktart-Zeile.** Gebaut: Ein einfacher Klick öffnet es. Alternative (Logic): Doppelklick oder Stift.

### Step-Sequencer (OSY-26)

Bilder der gebauten Fassung: `docs/bilder/automation-steps/steps/` (`steps`, `steps-anschlag`, `steps-menue`, `steps-ziehen`, `steps-lang`, `steps-leer`, je DP-2 und HDMI-A-1).

1. **Ein Regler je Zeile oder drei.** Gebaut wie im Entwurf: ein Regler für die Lautstärke; Pan, Tonhöhe und Choke-Gruppe stehen im Rechtsklick-Menü der Zeile. Alternative mit Bild: Lautstärke, Pan und Tonhöhe als drei Regler in jeder Zeile, `docs/bilder/automation-steps/steps/steps-drei-regler-DP-2.png` und `-HDMI-A-1.png`. Der Subagent rät zu den drei Reglern, weil man Kick und Snare ständig stimmt. Umstellen ist eine Konstante (`REGLER_JE_ZEILE` in `steps.rs`).
2. **Wann der Stift ein Muster zeichnet.** Gebaut: auf Spuren mit Drum-Kit immer, auf anderen MIDI-Spuren nur, solange die Leiste „Steps“ offen ist; sonst ein MIDI-Clip wie bisher. Alternative (Logic): Der Stift zeichnet immer MIDI-Clips, Muster kommen nur aus der Leiste oder über das Rechtsklick-Menü. Auf der Drum-Spur wäre das jedes Mal ein Handgriff mehr.
3. **Wem Lautstärke, Pan und Tonhöhe gehören.** Gebaut: dem Klang im Kit, sie gelten für alle Muster der Spur (wie ein Kanal in FL); Stumm und Solo gelten je Muster. Alternative: alles je Muster. Dann klingt die Kick in „Beat B“ anders als in „Beat A“, sobald du in einem der beiden am Regler drehst.
4. **Stop schneidet die Drums ab.** Gebaut: Stop und Springen blenden alle Klänge des Kits in 12 ms aus (FL). Alternative (Ableton): One-Shots klingen aus; eine lange 808 läuft dann nach dem Stop noch Sekunden weiter.
5. **Anhören über den Zeilennamen.** Gebaut: über das Vorhören, also leise und durch den Kopfhörer-Deckel, aber ohne Tonhöhe, Pan und Effekte der Spur. Alternative: als Note über die Spur, dann hörst du den Klang wie im Mix, in voller Spurlautstärke.
6. **Zeilen auf Plugin-Spuren.** Gebaut: Ein neues Muster auf einer Spur mit Serum oder Kontakt bekommt vier Zeilen C1, D1, F#1, A#1 (Kick, Snare, Hat zu, Hat offen nach General MIDI), der Ton jeder Zeile ist im Rechtsklick-Menü ziehbar. Alternative: eine einzige Zeile auf C3 wie ein Synth-Kanal in FL.
7. **Sample auf eine vorhandene Zeile ziehen.** Gebaut: immer eine neue Zeile. Alternative (Abletons Drum Rack): Auf einer Zeile abgelegt ersetzt das Sample deren Klang.

### CC, Pitchbend, Sustain (OSY-24)

Bilder der gebauten Fassung: `docs/bilder/automation-steps/midi-regler/` (`regler-menue`, `regler-pitchbend`, `regler-modulation`, `regler-sustain`, je DP-2 und HDMI-A-1). Bilder der Alternativen gibt es nicht, jede bräuchte eigenen Code.

1. **Wo du den Regler wählst.** Gebaut: ein Pfeil am Knopf „Anschlag“ in der Editor-Leiste, der Knopf heißt dann wie der Bereich („Pitchbend“). Alternative (Logic): ein Auswahlfeld links neben dem Bereich, wo bei uns die Skala steht. Die Spalte ist nur 64 Punkte breit, „Modulation ⌄“ passt dort knapp über die Zahlen.
2. **Linien oder Stufen.** Gebaut: Zwischen zwei Punkten läuft der Regler als Linie (wie Logics Region-Automation). Aufgenommene Bewegungen klingen dadurch etwas glatter als gespielt. Alternative: reines MIDI, der Wert bleibt bis zum nächsten Punkt stehen, und eine Linie besteht aus vielen Einzelpunkten.
3. **Zurücksetzen am Clip-Ende.** Gebaut: Pitchbend, Modulation, Pedale, Expression und Aftertouch gehen am Clip-Ende und beim Stop auf ihren Ruhewert. Ein Ausklang über das Clip-Ende hinaus springt dort in der Tonhöhe zurück. Alternative (Logic): Am Ende einer Region wird nichts zurückgesetzt; dann klingt nach einem Clip, der gebogen endet, auch der nächste verstimmt.
4. **Cycle-Aufnahme.** Gebaut: Ein späterer Durchgang ersetzt denselben Regler nur dort, wo du ihn bewegt hast. Alternative: alle Durchgänge roh mischen wie bei den Noten; zwei Radbewegungen an derselben Stelle ergeben dann ein Zickzack.
5. **Klick setzt einen Punkt.** Gebaut: Ein Klick mit dem Zeiger in den Regler-Bereich setzt einen Punkt, wie bei der Automation. In der Anschlag-Spur wählt derselbe Klick nur ab. Alternative: Punkte nur mit Stift oder Doppelklick.

## Starten

```sh
cd ~/projects/daw
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth
```

Immer beide bauen.

## Testliste für Steven

**Leise anfangen:** Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist an.

### Automation (OSY-21)

1. **Unterspur anlegen:** Eine MIDI-Spur mit Serum 2 und einem Clip über vier Takte mit ein paar Noten. A drücken (oder „A Automation“ in der Leiste). Unter der Spur steht „+ Parameter“: anklicken, „Lautstärke“ wählen.
2. **Punkte:**
   - In die Unterspur klicken: Ein Punkt sitzt auf dem Raster. Zwei weitere setzen.
   - Einen Punkt ziehen: Die kleine Marke zeigt den Wert in dB. Mit Alt+Umschalt geht es ohne Raster.
   - Mit dem Gummiband zwei Punkte wählen und gemeinsam ziehen.
   - Doppelklick löscht einen Punkt, Entf die Auswahl, Strg+Z holt alles zurück.
3. **Hören:** Eine Fahrt von 0 dB nach unten zeichnen und leise abspielen. Der Fader im Spurkopf und im Mixer fährt mit, es wird leiser, ohne Stufen oder Knacken.
4. **Werkzeuge:** Über den Spuren T drücken.
   - W (Automation-Kurve): eine Strecke nach oben ziehen, sie wölbt sich.
   - U (Automation-Auswahl): einen Zeitbereich aufziehen und die Punkte darin verschieben.
   - P (Stift): eine Linie frei zeichnen.
5. **Plugin-Parameter:** „+ Parameter“, im Suchfeld „vol“ tippen und „Main Vol“ wählen (oder einen Filter-Parameter). Eine Rampe zeichnen und abspielen: Serum wird lauter bzw. leiser, im Fenster von Serum bewegt sich der Regler.
6. **Touch:**
   - Im Spurkopf rechts „Read“ anklicken und „Touch“ wählen.
   - Abspielen, den Fader ziehen, ein paar Sekunden halten, loslassen: Er springt zurück. Stop.
   - In der Unterspur steht die Fahrt mit wenigen Punkten. Noch einmal abspielen: Der Fader fährt sie nach.
   - Strg+Z nimmt die ganze Aufzeichnung zurück.
7. **Regler im Plugin-Fenster (bitte besonders ansehen, mit einem echten Fenster ist das nicht geprüft):** Modus Touch, abspielen, in Serum einen Regler drehen. Unter der Spur erscheint die Unterspur für diesen Parameter.
8. **Latch und Write:**
   - Latch: Fader bewegen und loslassen, der Wert bleibt bis Stop geschrieben.
   - Write: abspielen, ohne etwas anzufassen. Die Kurve hinter dem Start wird flach, nach Stop steht der Modus auf Touch.
9. **Latenz:** Hinter Serum Spectral Shift einfügen (meldet 7200 Samples Latenz). In einer Unterspur „Stumm“ genau auf einen Taktanfang einen Punkt oben setzen: Der Ton endet auf dem Schlag, nicht früher oder später.
10. **Neustart und Export:** Strg+S, OSYNTH schließen, neu starten, A drücken: Die Kurven stehen wie vorher. Strg+B und anhören: Es klingt wie die Wiedergabe.
11. **Versionen:** Im Versionsmenü steht „Automation Lautstärke auf ‚…‘ neu (… Punkte)“.
12. **Mixer:** X öffnen. Unter „Ausgang“ steht das Modusfeld. Den Master auf Touch stellen, abspielen, den Master-Fader ziehen. Danach im Modusfeld des Masters „1 Kurve löschen“.

### Tempo- und Taktartwechsel (OSY-23)

1. `material/drums_120bpm.wav` importieren, „Ja“ bei der Tempo-Frage. Den Clip oben rechts zu einem Loop über 16 Takte aufziehen. Dazu eine MIDI-Spur mit Serum und ein paar Noten.
2. G drücken: Über den Spuren erscheinen „Taktart“ und „Tempo“, der Knopf „G Tempo“ ist bernsteinfarben.
3. **Sprung:** In die Tempo-Spur bei Takt 5 klicken, etwas über der Linie: Ein Punkt steht, die Linie springt dort. Leise abspielen: Ab Takt 5 läuft alles schneller, der Loop bleibt im Takt, das Metronom (K) auch.
4. Den Punkt nach unten ziehen: Der Wert steht neben dem Punkt. Mit Umschalt geht es in Zehnteln, mit Alt+Umschalt ohne Raster.
5. **Rampe (bitte genau hinhören, das ist nur gemessen):** Bei Takt 9 einen zweiten Punkt tiefer setzen. Rechtsklick darauf, „Rampe zu diesem Punkt“: Die Linie läuft schräg. Abspielen: Das Tempo gleitet, der Loop gleitet mit, ohne Sprung an den Loop-Grenzen.
6. Im Audio-Editor „Tonal“ wählen und noch einmal anhören.
7. Doppelklick auf einen Punkt löscht ihn, Strg+Z holt ihn zurück. Einen Punkt anklicken und Entf drücken.
8. Ins Lineal bei Takt 10 klicken: Die Kopfzeile zeigt Tempo und Taktart an dieser Stelle. Am Tempo-Feld ziehen: Der Punkt davor ändert sich.
9. **Taktart in der Kopfzeile (der gemeldete Fehler):** Am Feld „Taktart“ rechts vom Schrägstrich nach oben ziehen: Der Nenner wird 8. Links ziehen: der Zähler. Strg+Z.
10. **Taktartwechsel:** In der Taktart-Zeile auf Takt 5 klicken und „7/8“ wählen. Im Lineal ist Takt 5 kürzer, die Taktnummern laufen weiter, Raster und Taktstreifen folgen. Das Metronom betont die Eins des 7/8-Takts.
11. Einen Clip an Takt 6 ziehen: Er rastet auf die neue Taktgrenze. Die Pianoroll (Doppelklick auf einen MIDI-Clip dort) zeigt dieselben Takte. Mit A die Automation einblenden: Das Raster der Unterspuren folgt ebenfalls.
12. Wieder auf Takt 5 klicken, „Wechsel löschen“.
13. **Sichern und Export:** Strg+S; im Versionsmenü steht „Tempowechsel bei Takt 5 neu: …“. OSYNTH schließen und neu starten: Punkte und Rampe sind da. Strg+B und anhören: Es klingt wie die Wiedergabe.

### Varispeed (OSY-22)

1. In der Kopfzeile am Feld „Varispeed“ (zeigt „Aus“) ein Stück nach oben ziehen: Es zeigt „+6,00 %“ in Bernstein. Leise abspielen: schneller, gleiche Tonhöhe.
2. Auf das Feld klicken und „Varispeed (Geschwindigkeit und Tonhöhe)“ wählen: Alles klingt höher, auch Serum, wie ein schneller laufendes Band. Mit −50 % und +100 % ausprobieren, leise.
3. „Varispeed und MIDI“: Die Audioclips klingen wie vom Band, Serum spielt die Noten ganze Halbtöne höher oder tiefer. Ein Drum-Kit auf einer Steps-Spur bleibt bei seinen Klängen.
4. Im Menü „Anzeige“ auf „Verstimmung“ stellen und ziehen: Es geht in Halbtönen.
5. Im Menü „Varispeed“ abwählen: Alles läuft wieder normal, der Wert bleibt stehen.
6. Mit Varispeed an exportieren (Strg+B): Die Datei ist entsprechend kürzer oder länger und klingt wie die Wiedergabe.

### Step-Sequencer (OSY-26)

Diese Schritte nehmen eigene Samples aus deiner Bibliothek. Die drei Werks-Kits stehen im Abschnitt zum Drummer.

1. **Spur mit Drum-Kit:** „+“ über den Spurköpfen, „Spur mit Drum-Kit“. Im Spurkopf steht „Drums · Drum-Kit“.
2. **Muster zeichnen:** Stift wählen und auf der Drums-Spur über zwei Takte ziehen. Es entsteht der Clip „Muster 1“.
3. **Step-Sequencer öffnen:** Zeiger wählen, Doppelklick auf den Clip. Unten steht „+ Zeile · Sample aus der Bibliothek hierher ziehen“.
4. **Samples hineinziehen:**
   - Links „Samples“ öffnen und eine Kick in den Step-Sequencer ziehen. Der Editor wird bernsteinfarben umrandet, nach dem Loslassen gibt es die Zeile.
   - Dasselbe mit einer geschlossenen und einer offenen Hi-Hat und einer Snare.
   - **Bitte auch eine Datei aus Dolphin hineinziehen, das ist nicht geprüft.**
5. **Steps setzen:**
   - Kick auf 1, 5, 9, 13 klicken.
   - Über die Hat-Zeile ziehen: Es malt. Auf einem gesetzten Step beginnen und ziehen: Es löscht. Die rechte Maustaste löscht ebenfalls.
6. **Leise abspielen:** Der laufende Step leuchtet. Der Clip im Arrangement zeigt die Steps und wiederholt sich im zweiten Takt.
7. **Choke:** Hat offen auf Step 3, Hat zu auf Step 5: Die offene Hat bricht ab, wenn die geschlossene kommt. Rechtsklick auf „Hat zu“, Choke-Gruppe auf „keine“ ziehen: Die offene klingt aus.
8. **Regler:**
   - Am Regler der Kick ziehen (leiser), Doppelklick setzt 0 dB.
   - Rechtsklick auf den Namen, Tonhöhe auf +3 HT ziehen: Die Kick klingt höher. Pan ziehen.
9. **Anschlag:** „Anschlag“ in der Leiste anklicken, die Hat-Zeile anklicken, im Bereich unten quer über die Balken ziehen. Leise Steps werden blasser und klingen leiser.
10. **Swing und Länge:**
    - Swing auf etwa 50 % ziehen: Die Hats schleppen.
    - Länge auf 32 stellen: zwei Takte, der zweite ist leer.
    - Schritt auf 1/8 T: Dreiergruppen.
11. **Zeilenmenü:** Rechtsklick auf einen Namen: „Jeden 4. Step füllen“, zweimal „Nach rechts schieben“, „Duplizieren“, „Leeren“. Eine Zeile am Namen nach unten ziehen. Doppelklick auf den Namen benennt um.
12. **Anhören:** Ein Klick auf einen Zeilennamen spielt den Klang leise an.
13. **Leiste „Steps“:**
    - Links „Steps“ öffnen und „Muster 1“ noch einmal auf die Spur ziehen: zweiter Clip, dasselbe Muster.
    - Einen Step ändern: Beide Clips ändern sich.
    - Rechtsklick auf den zweiten Clip, „Eigenständig machen“: Jetzt ändert sich nur noch einer.
14. **Clip wie jeder Clip:** An der rechten Kante länger ziehen (wiederholt sich), mit der Schere teilen, mit Alt kopieren, Strg+Z.
15. **Plugin-Spur:** MIDI-Spur mit Serum 2, die Leiste „Steps“ offen lassen, mit dem Stift einen Clip zeichnen, doppelklicken. Die Zeilen heißen C1, D1, F#1, A#1 und spielen Serum. Rechtsklick auf eine Zeile, „Ton“ ziehen.
16. **Neustart:** Strg+S, OSYNTH schließen, neu starten: Muster, Kit und Klänge sind da, auch wenn die Bibliothek inzwischen umsortiert ist.
17. **Export:** Strg+B und die Datei anhören: Sie klingt wie die Wiedergabe.
18. **Versionen:** Einen Step ändern und ins Versionsmenü schauen: „Muster ‚Muster 1‘: ‚Kick‘ geändert (5 statt 4 Steps)“.

### Drummer und Werks-Kits (OSY-27)

Die Kits hat noch niemand gehört. Bitte besonders leise anfangen.

1. **Leiste „Drummer“:** Links „Drummer“ anklicken. Die acht Stile stehen da.
2. **Stil ziehen:** „Techno“ in den leeren Bereich unter den Spuren ziehen. Es entsteht die Spur „Drums · Drum-Kit · Hart“ mit dem Clip „◆ Techno · …“ über acht Takte, unten öffnet sich der Editor. **Das Ziehen mit der echten Maus ist nicht geprüft, nur simuliert.**
3. **Leise abspielen** und langsam aufdrehen. Der laufende Step leuchtet, die Ansicht blättert mit.
4. **Feld:** Den Punkt beim Abspielen nach rechts ziehen: mehr Schläge. Nach oben: lauter, offene Hats und Becken kommen dazu. Es darf dabei nicht aussetzen oder knacken.
5. **Schalter und Regler:**
   - Hats aus: Die Hat-Zeilen werden leer und bleiben stehen. Wieder an.
   - Den Regler „Kick“ nach rechts: mehr Kicks. Doppelklick: Mitte.
6. **Drehregler:**
   - „Fills“ auf „oft“: Am Ende des vierten und achten Takts steht ein Fill.
   - „Ghosts“ hoch: leise Zwischenschläge auf der Snare.
   - „Swing“ hoch: Die Hats schleppen.
7. **Neu würfeln:** mehrmals klicken. Die Steps ändern sich, manchmal auch der Name (anderes Grundmuster). Strg+Z nimmt jede Bewegung einzeln zurück.
8. **Gesperrt:** Auf einen Step klicken: Nichts ändert sich, unten rechts steht ein Hinweis.
9. **Von Hand weiter:** anklicken. Das ◆ am Clip ist weg, der gewöhnliche Step-Sequencer ist da, ein Klick setzt jetzt einen Step. Der Schalter „Drummer“ rechts holt den Drummer zurück.
10. **Stil wechseln:** Bei offenem Drummer-Clip links „UK Garage“ anklicken. Der Clip heißt „◆ UK Garage · …“, der Swing steht auf 40 %.
11. **Clip länger ziehen:** Die rechte Kante auf 16 Takte ziehen. Die ersten acht Takte bleiben, neue kommen dazu.
12. **Zweiter Stil:** „House“ auf die Drums-Spur hinter den ersten Clip ziehen. Das Kit bleibt „Hart“.
13. **Die drei Kits anhören:**
    - „+“ über den Spurköpfen, „Drum-Kit Rund“. Auf der neuen Spur mit dem Stift ein Muster zeichnen, doppelklicken und die Zeilennamen der Reihe nach anklicken (das spielt jeden Klang leise an).
    - Rechtsklick auf den Spurkopf, „Drum-Kit Druck“, wieder durchklicken. Dasselbe mit „Drum-Kit Hart“.
    - Wo stört ein Klang (Kick zu lang, Snare zu dünn, Hats zu scharf)?
14. **Kits im Zusammenhang:** Einen Drummer-Clip abspielen und über den Spurkopf zwischen den drei Kits wechseln.
15. **Werks-Klang als Zeile:** In einem gewöhnlichen Muster „+ Zeile“, oben das Kit wählen, „Clap“ anklicken.
16. **Trap:** „Trap“ unter die Spuren ziehen: 32 Steps je Takt, „Swing“ ist grau.
17. **Plugin-Spur (nicht geprüft):** MIDI-Spur mit Kontakt (ein Drum-Kit nach General MIDI laden) oder Serum 2, „House“ darauf ziehen. Die Zeilen sind Noten für das Plugin.
18. **Neustart und Export:** Strg+S, OSYNTH schließen, neu starten: Clips, Einstellungen und Kit sind da und klingen wie vorher. Strg+B und anhören: Es klingt wie die Wiedergabe.
19. **Versionen:** Am Feld ziehen und ins Versionsmenü schauen: „Drummer ‚Techno · …‘: komplexer“.

### CC, Pitchbend, Sustain (OSY-24)

1. MIDI-Spur mit Serum 2 anlegen, mit dem Stift einen Clip über zwei Takte zeichnen, doppelklicken. Zwei, drei lange Noten setzen.
2. **Bereich umschalten:** Rechts in der Editor-Leiste auf den Pfeil neben „Anschlag“ klicken und „Pitchbend“ wählen. Unter den Noten steht die Pitchbend-Fläche mit Mittellinie, der Knopf heißt jetzt „Pitchbend“.
3. **Punkte:**
   - Mit dem Zeiger in die Fläche klicken: erst in der Mitte, kurz danach oben, einen Takt später wieder in der Mitte.
   - Leise abspielen: Der Ton biegt hoch und zurück.
   - Einen Punkt ziehen, einen doppelklicken (er ist weg), Strg+Z.
4. **Start mitten im Verlauf:** Den letzten Punkt löschen, sodass der Bend bis zum Clip-Ende oben bleibt. Ins Lineal hinter den hohen Punkt klicken, kurz vor eine spätere Note, und abspielen: Die Note klingt gleich hoch. Nach Stop klingt eine live gespielte Note wieder normal.
5. **Sustain:**
   - Pfeil, „Sustain (CC 64)“. Mit dem Stift oben entlang über eine kurze Note hinaus ziehen, am Ende senkrecht nach unten.
   - Abspielen: Die Note klingt bis zum Ende des Blocks.
   - Den Cycle (C) über den Clip legen: Am Sprung bleibt nichts hängen.
6. **Modulation:** Pfeil, „Modulation (CC 1)“, mit dem Stift eine Welle zeichnen. Im Serum-Fenster bewegt sich das Mod-Rad mit, wenn das Preset es benutzt.
7. **Kopieren:** Zwei Punkte und eine Note mit Umschalt wählen, Strg+C, ins Lineal weiter hinten klicken, Strg+V. Note und Punkte stehen dort im selben Abstand.
8. **Aufnahme mit Keyboard (bitte besonders ansehen, das konnte ich nicht durch die App prüfen):**
   - R auf der Spur an, Aufnahme starten, spielen, Pedal treten, Pitchbend- und Mod-Rad bewegen, Stop.
   - Den neuen Clip öffnen: Im Aufklappfeld stehen unter „Im Clip“ Pitchbend, Modulation und Sustain mit den gespielten Verläufen.
   - Abspielen klingt wie gespielt.
9. **Cycle-Aufnahme:** Cycle über zwei Takte, aufnehmen. Im ersten Durchgang Noten mit Pedal spielen, im zweiten nur das Mod-Rad bewegen. Es entsteht ein Clip mit Noten, Pedal und Rad.
10. **Clip teilen:** Im Arrangement den Clip mitten in einer Pitchbend-Linie mit Strg+T teilen. Abspielen klingt wie vorher. Beide Teile kleben: wieder ein Clip mit der Linie.
11. **Sichern und neu starten:** Strg+S, OSYNTH schließen, starten. Die Regler sind da, im Versionsmenü steht zum Beispiel „Pitchbend neu in ‚MIDI 1‘ (MIDI 1): 3 Punkte“.
12. **Export:** Strg+B, die WAV anhören. Sie klingt wie die Wiedergabe.

## Belege

- **Endstand auf main** (`a47c9f9`, alle Pakete zusammen): `cargo test --no-fail-fast -p osynth -p osynth-engine -p osynth-modell -p projektstand -p osynth-ipc -p osynth-plugin-host -p osynth-plugin-worker -p osynth-testplugin -p osynth-drummer -p osynth-stretch` grün, **704 Tests in 91 Testprogrammen, 0 fehlgeschlagen, 6 übersprungen** (Tests von Hand). `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` leer. `cargo build --release -p osynth -p osynth-plugin-worker` baut.
- **Echte Monitore** (`tools/ui_shots.sh`, `osynth --demo`): `docs/bilder/automation-steps/gesamt/automation-steps-DP-2.png` und `-HDMI-A-1.png`. 0 X11-Verbindungen, fractional-scale 120 und 204. Zu sehen sind die neuen Knöpfe „A Automation“ und „G Tempo“, das Feld „Varispeed“ und die Modusfelder in Spurkopf und Mixer.
- **Drummer (OSY-27):**
  - 4 Bedientests durch die echte App: Stil ziehen, Punkt im Feld ziehen, Schalter, Regler, „Neu würfeln“, gesperrte Steps, „Von Hand weiter“, Clip länger ziehen, Bewegung am Feld bei laufender Wiedergabe, jeweils mit Strg+Z.
  - Neustart und Export: Projekt bytegleich, zwölf Kit-Samples im Projekt, Export bitgleich mit dem von vorher, Wiedergabe bitgleich mit dem Export.
  - Laden und Export schreiben die Steps nicht neu: Von Hand veränderte Steps stehen und klingen nach dem Neu-Öffnen genau so.
  - Pegel je Kit nachgemessen: höchste Spitze −3,2 dBFS, leisester Takt −18,9 dBFS, über alle acht Stile und drei Feldstellungen.
  - Drummer-Kern: 82 Tests (Determinismus, Merkmale je Stil, Feld, Gruppen, Fills, Stetigkeit, Klangmessungen).
  - **Nicht geprüft:** der Klang (niemand hat Kits oder Stile gehört), echtes Ziehen mit der Maus unter Wayland, eine Plugin-Spur mit geladenem Serum 2 oder Kontakt. Fünf Alternativen hinter Konstanten sind gebaut, aber nie gelaufen.
  - **Fehlt noch:** 6/8 und 12/8 lehnt der Drummer ab. In einem Song mit Taktartwechseln rechnet er mit der Taktart am Songanfang, nicht mit der an der Stelle des Clips (OSY-70). Neben dem Drummer fehlen M, S und Lautstärke je Zeile (wie im Entwurf).
  - Bilder: `docs/bilder/automation-steps/drummer/`. Berichte: `docs/automation-steps-bericht-drummer.md` und `docs/automation-steps-bericht-drummer-kern.md`.
- **Alles zusammen auf main nach OSY-23 und OSY-22** (`46360b1`): `cargo test --no-fail-fast -p osynth -p osynth-engine -p osynth-modell -p projektstand -p osynth-ipc -p osynth-plugin-host -p osynth-plugin-worker -p osynth-testplugin -p osynth-drummer -p osynth-stretch` grün, 679 Tests in 86 Testprogrammen, 6 übersprungen (Tests von Hand), dazu der neue Test „Zusammenspiel“ mit 2 Tests. X11-Prüfung leer.
- **Zusammenführen von Tempo und Varispeed:** 45 Konflikte in 16 Dateien mit den drei anderen Paketen, alle gelöst. Dabei von mir ergänzt:
  - Automation-Unterspuren zeichnen ihr Raster und rasten entlang der Taktartwechsel (vorher feste Taktart).
  - „Varispeed und MIDI“ lässt Spuren mit Drum-Kit auf ihrer Note. Ohne das war das Kit in diesem Modus stumm (der Test scheitert ohne die Korrektur).
  - Neuer Engine-Test `zusammenspiel.rs`: Ein Muster-Clip auf dem Drum-Kit mit Lautstärke-Automation über einen Tempo-Sprung und eine Rampe. Jede Kick liegt auf dem berechneten Sample (höchstens 1 Sample daneben), der Pegel folgt der Kurve, der WAV-Export gleicht der Wiedergabe (Abweichung 0), verschiedene Blockgrößen weichen um höchstens 2e−6 ab.
  - Bild mit globaler Spur und Automation-Unterspuren zugleich angesehen (Szene `automation-tempo`): Beides fluchtet.
- **Tempo- und Taktartwechsel (OSY-23):**
  - Null-Test: 12 Prüfsummen (Wiedergabe mit Metronom, Cycle, Export) eines Projekts ohne Tempowechsel sind gleich dem Stand vor dem Umbau.
  - Noten und Clip-Grenzen liegen nach Sprung und Rampe auf dem berechneten Sample, bei drei Blockgrößen bitgleich. Das Metronom betont nach Taktartwechseln richtig.
  - Gedehnte Audioclips über Sprung und Rampe, an Klicks nachgemessen: größte Abweichung 0,54 ms (Rhythmisch) und 1,29 ms (Tonal), mit Flex 0,54 und 2,36 ms, als Loop 0,50 ms.
  - Export gleich Wiedergabe; nach Sichern und Neu-Öffnen ist der Export bytegleich. Kein Speicher im Audio-Thread.
  - Bedientests durch die echte App: Tempopunkt setzen, ziehen, löschen, Rampe; Taktart-Nenner.
  - **Nicht geprüft:** echte Plugins (Serum 2, Kontakt) mit Tempowechseln, Audio-Aufnahme über einen Tempowechsel.
  - **Fehlt noch:** In der Pianoroll rasten Noten nach einem Taktartwechsel mitten im Clip in festen Schritten ab Clipanfang (die Linien stimmen). Tempopunkte haben kein Zahlenfeld, keine Mehrfachauswahl und nur gerade Rampen. Bei Clips ohne „folgt Tempo“ über einem Wechsel rechnen linker Rand und Loop-Griffe mit dem Tempo am Clipanfang.
- **Varispeed (OSY-22):**
  - Tonhöhe trifft das Soll auf zwei Nachkommastellen in allen drei Modi (Bandmaschine +25 %: Instrument 550,00 Hz, Clips 1250,00 und 1875,00 Hz), die Dauer stimmt auf 1 ms. Aus ist bitgleich mit vorher.
  - **Einschränkung:** Als Bandmaschine sind Export und Wiedergabe nicht bitgleich, die Abweichung liegt unter 0,002 (die interne Stückelung hängt an der Blockgröße).
  - **Nicht geprüft:** echte Plugins mit Varispeed, Aufnahme mit Varispeed, der Echtbetrieb mit dem Audio-Server als Bandmaschine.
  - **Fehlt noch:** Bei „Varispeed und MIDI“ wird ein aufgenommener Clip nicht zurückgerechnet. Der Export-Dialog nennt Varispeed nicht, die Datei rechnet es aber mit.
  - Bilder: `docs/bilder/automation-steps/zeit/`. Bericht: `docs/automation-steps-bericht-zeit.md`.
- **Alles zusammen auf main nach OSY-21** (`6640760`): derselbe Befehl wie unten grün, 600 Tests in 78 Testprogrammen, 3 übersprungen. X11-Prüfung leer. Beim Zusammenführen gab es 16 Konflikte in zehn Dateien (Engine-Meldungen, Kern, Test-Plugin); Drum-Kit und Automation liegen jetzt nebeneinander am Kanal. Ein Bild mit beiden zusammen habe ich angesehen: Spurkopf mit „Drum-Kit“ und Modusfeld fluchten.
- **Automation (OSY-21):**
  - Pegelverlauf nachgemessen: größte Abweichung von der gezeichneten Kurve unter 1e−4.
  - Latenzausgleich: Mit 1000 Samples Latenz in der Kette wirkt die Kurve am Fader an der richtigen Stelle; ein Plugin-Parameter hinter einem Plugin mit 64 Samples Latenz trifft auf das Sample genau. Klemmt man den Ausgleich ab, scheitern genau diese beiden Tests.
  - Echtes VST3 (Dragonfly Hall, „Dry Level“ per Kurve): kein messbarer Unterschied zu den Vergleichsläufen mit festem Wert.
  - Wiedergabe gegen WAV-Export: Abweichung unter 1e−6. Nach Sichern, Schließen und Neu-Öffnen ist der Export Sample für Sample gleich.
  - 1200 Blöcke ohne Speicherreservierung im Audio-Thread.
  - 6 Bedientests durch die echte App (Taste A, Punkt setzen und ziehen, Modus, Werkzeuge, Read am Fader, Touch-Aufzeichnung mit gezogenem Fader bei laufender Wiedergabe), dazu Aufzeichnung aus dem Plugin-Fenster mit dem eigenen Test-Plugin. Dieser Test fand einen echten Fehler (der letzte Wert einer Geste fehlte), der behoben ist.
  - **Nicht geprüft:** Regler in einem echten Plugin-Fenster (nur das eigene CLAP-Test-Plugin; der VST3-Weg für Gesten ist gebaut, aber ungetestet). Makroregler, Pan, Send-Regler und M haben keinen eigenen Bedientest, Latch und Write nur Unit-Tests. Rechenzeit nicht gemessen.
  - **Fehlt noch:** Busse und Master haben keine Unterspur (ihre Automation entsteht durch Aufzeichnen im Mixer und lässt sich dort nur löschen). Zeitpunkte aus dem Plugin-Fenster streuen um 10 bis 25 ms.
  - **Nachgebessert** (`cd8083f`): Beim Duplizieren einer Spur gingen Kurven für Sends und Plugin-Parameter in der Kopie verloren. Jetzt steuert die Kopie ihre eigenen Plugins und Sends; der Test dazu scheitert ohne die Korrektur.
  - Bilder: `docs/bilder/automation-steps/automation/`. Bericht: `docs/automation-steps-bericht-automation.md`.
- **Alles zusammen auf main nach OSY-26** (`8663451`): derselbe Befehl wie unten grün, 558 Tests in 74 Testprogrammen, 2 übersprungen. X11-Prüfung leer. Beim Zusammenführen mit OSY-24 gab es vier kleine Konflikte (Modul-Listen, Versionsvergleich); die Pianoroll behandelt Muster-Clips jetzt wie Audioclips (keine Regler).
- **Step-Sequencer (OSY-26):**
  - Steps liegen auf dem berechneten Sample bei 120, 133 und 87,5 BPM und vier Blockgrößen; Swing 50 % ergibt den berechneten Versatz von 1000 Samples.
  - Drum-Kit nachgemessen: −6,00 dB, Pan, Tonhöhe über die Frequenz, Choke in 4 ms.
  - Wiedergabe und WAV-Export sind bitgleich. Nach Sichern, Schließen und Neu-Öffnen ist das Projekt bytegleich, die Samples des Kits liegen im Projekt, der Export gleicht dem von vorher.
  - 4000 Blöcke ohne Speicherreservierung im Audio-Thread.
  - Drei Bedientests durch die echte App (Stift, Doppelklick, Steps malen, Sample hineinziehen, Muster aus der Leiste ziehen). Ein Engine-Test mit echtem Serum 2 zeigt, dass Zeilen auf Plugin-Spuren Noten sind.
  - **Nicht geprüft:** echtes Ziehen aus Dolphin in den Step-Sequencer; Strg+C/X/V und Pfeiltasten im Step-Sequencer (gebaut, ohne Bedientest); Plugin-Spur durch die App (kein Bedientest, kein Bild).
  - **Fehlt noch:** Notenlänge je Step (immer ein Step lang), Pan und Tonhöhe je Step, Hüllkurve im Kit. Ein Muster ohne Clip lässt sich nicht bearbeiten.
  - Bilder: `docs/bilder/automation-steps/steps/`. Bericht: `docs/automation-steps-bericht-steps.md`.
- **Alles zusammen auf main nach OSY-24** (`86cf069`): `cargo test --no-fail-fast -p osynth -p osynth-engine -p osynth-modell -p projektstand -p osynth-ipc -p osynth-plugin-host -p osynth-plugin-worker -p osynth-testplugin -p osynth-drummer` grün, 511 Tests in 70 Testprogrammen, 2 übersprungen (Tests von Hand). `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` leer.
- **CC, Pitchbend, Sustain (OSY-24):**
  - Sustain schaltet im Test-Plugin genau auf dem berechneten Sample; Blockgrößen 100, 256, 1000 und 4096 geben bitgleiche Ausgabe.
  - Echtes Serum 2 (VST3), offline: Pitchbend ganz oben verschiebt 220,04 Hz auf 246,99 Hz, das sind +2,00 Halbtöne. Mit Pedal klingt die Note weiter (RMS 0,115), ohne ist sie still.
  - Wiedergabe gegen WAV-Export ohne Abweichung; nach Sichern, Schließen und Neu-Öffnen ist der Export bitgleich.
  - 2000 Blöcke mit Cycle, Springen und Stop ohne Speicherreservierung im Audio-Thread.
  - 7 Bedientests durch die echte App (Bereich umschalten, Punkte setzen und ziehen, Neu-Öffnen).
  - **Nicht geprüft:** ein echtes Keyboard durch die App (die Engine hat im Test keinen MIDI-Eingang), die hörbare Wirkung in Kontakt 8 über yabridge (lief durch, klingt ohne geladenes Instrument aber nicht), andere VST3 als Serum 2.
  - Bilder: `docs/bilder/automation-steps/midi-regler/`. Bericht: `docs/automation-steps-bericht-midi-regler.md`.
- **Testläufe nebeneinander:** Die Demo-Tests aller Worktrees teilten sich einen Ordner samt Sperre, dadurch scheiterte gelegentlich ein Test, wenn zwei Pakete gleichzeitig testeten. Der Ordner ist jetzt über `OSYNTH_DEMO_ORDNER` überschreibbar. Für dich ändert sich nichts.

## Neue Issues im Backlog

Beim Bauen aufgetaucht und in Selfbound angelegt, nicht in diesem Auftrag gebaut:

| Issue | Worum es geht |
|---|---|
| OSY-64 | Busse und Master als Spuren im Arrangement, damit ihre Automation bearbeitbar wird |
| OSY-65 | Automation aus dem Plugin-Fenster zeitgenau aufzeichnen (heute 10 bis 25 ms daneben) |
| OSY-66 | Tempo-Spur: Zahlenfeld am Punkt, Mehrfachauswahl, gebogene Rampen |
| OSY-67 | Pianoroll: Noten rasten nach einem Taktartwechsel mitten im Clip falsch ein |
| OSY-68 | Varispeed: Aufnahme zurückrechnen, Hinweis im Export-Dialog |
| OSY-69 | Step-Sequencer: Notenlänge je Zeile, Pan und Tonhöhe je Step, Hüllkurve im Drum-Kit |
| OSY-70 | Drummer: Taktart an der Stelle des Clips, 6/8 und 12/8, Lautstärke je Zeile neben dem Drummer |

## Offene Fragen an Steven

Gebaut habe ich jeweils den Vorschlag. Die Punkte mit einer echten Alternative stehen oben unter „Für Steven morgen früh“. Sag Bescheid, wo du es anders willst.

**Automation**

1. **Busse und Master im Arrangement:** Sie haben keine Unterspur, weil sie im Arrangement keine Zeile haben. Logic zeigt sie auf Wunsch als Spuren („Spur für Kanalzug erzeugen“). Vorschlag: so wie Logic, als eigenes Issue.
2. **Fader anfassen bei Read:** Der Fader übernimmt beim Anfassen den Stand der Kurve, nach dem Loslassen gilt wieder die Kurve (Logic). Ableton schaltet die Automation stattdessen ab, bis man sie wieder einschaltet. Vorschlag: so lassen.
3. **Ausdünnen beim Aufzeichnen:** Toleranz 1,2 % des Reglerwegs (am Fader um 0 dB rund 0,5 dB), bei Plugin-Parametern 3 %. Vorschlag: so lassen, bis es beim Mischen stört.
4. **Standard-Modus:** Jeder Kanal steht auf Read wie in Logic.
5. **Unterspuren merken:** Ob A an ist, wird nicht gespeichert; nach einem Neustart sind die Unterspuren ausgeblendet. Vorschlag: zusammen mit Raster und Mitlaufen im Projekt speichern (Frage 16 aus dem Arbeitsfluss).
6. **Rechte Maustaste in Unterspuren** öffnet immer das Menü der Kurve, auch wenn sie in den Einstellungen als Werkzeug belegt ist. Vorschlag: so lassen.

**Drummer**

1. **Einstellungen am Muster, nicht am Clip:** Kopien eines Drummer-Clips teilen Muster und Drummer wie jeder Muster-Clip, „Eigenständig machen“ trennt. Vorschlag: so lassen, es folgt aus deiner Entscheidung zu den Muster-Clips.
2. **Eigenes Kit und Drummer:** Hat die Spur schon eigene Klänge, füllt ein Stil nur die Töne, auf denen noch nichts liegt. Ein Stilwechsel lässt das Kit; das Kit des neuen Stils lädst du über den Spurkopf. Vorschlag: so lassen.
3. **Ganze Takte und Blättern** statt waagrechtem Bildlauf neben dem Drummer. Vorschlag: so lassen, sonst steht rechts oft ein angeschnittener Takt.
4. **Tempobereich in der Liste** („128–140“ neben „Techno“). Der Entwurf zeigt nur die Namen. Passt das?
5. **„Spur mit Drum-Kit“ (leer)** steht weiter neben den drei Werks-Kits unter „+“, für eigene Samples. Passt das?
6. **Fills in kurzen Clips:** Ein Fill steht nur am Ende von 4 oder 8 Takten ab Clip-Anfang; ein Clip mit zwei Takten bekommt nie eins. Vorschlag: so lassen.
7. **Abgestufte Pegel der Klänge:** Die Klänge sind je Rolle abgestuft, damit ein neues Muster sofort brauchbar klingt. Alternative: alle voll ausgesteuert, die Mischung über die Lautstärke der Zeilen.

**Tempo, Taktart und Varispeed**

1. **Tempopunkt verschieben:** Clips, Marker, Cycle und Automation bleiben an ihren Takten (Logic). Einzelne Clips an ihrer Zeit festhalten wäre ein eigenes Issue.
2. **Taktart ändern:** Clips bleiben an ihren Schlägen, spätere Wechsel an ihrer Taktnummer. Vorschlag: so lassen.
3. **Rampe** über das Rechtsklick-Menü. Logic nutzt einen zweiten Griff und kann die Kurve biegen. Vorschlag: so lassen, gebogene Tempokurven als eigenes Issue.
4. **Tempopunkte ziehen:** ganze BPM, mit Umschalt Zehntel, Bereich 20 bis 400. Passt das?
5. **Metronom und Vorhören** laufen als Bandmaschine höher und schneller mit. Stört das?
6. **Export-Dialog:** eine Zeile „Varispeed +6 % wird mitgerechnet“? Vorschlag: ja.

**Step-Sequencer**

1. **Rechte Maustaste auf einem Step löscht** (FL). Ein Kontextmenü gibt es deshalb nur auf dem Zeilennamen. Passt das?
2. **Kleben** macht aus Muster-Clips einen MIDI-Clip mit den Noten an derselben Stelle (wie Logic mit Pattern-Regionen). Das Muster bleibt in der Leiste.
3. **Muster löschen in der Leiste** nimmt seine Clips mit, ohne Rückfrage; Strg+Z holt beides zurück. Alternative: Löschen nur erlauben, wenn kein Clip das Muster benutzt.
4. **Name einer Kopie:** „Eigenständig machen“ nennt die Kopie von „Beat A“ „Beat A 2“.
5. **Länge der Noten:** Jeder Step ist eine Note von einem Step Länge. Vorschlag für später: eine Länge je Zeile im Rechtsklick-Menü, wichtig für Plugin-Spuren. Eigenes Issue?

**CC, Pitchbend, Sustain**

1. **Pitchbend-Skala** zeigt Rohwerte (+8191 / 0 / −8192). Halbtöne wären lesbarer, aber den Bend-Bereich legt das Plugin fest (Serum 2 im Init-Preset ±2), und OSYNTH kennt ihn nicht. Vorschlag: Rohwerte; später eine Einstellung „Bend-Bereich“ je Spur.
2. **Regler im Arrangement:** Der Clip zeigt dort nur Noten. Logic zeichnet Region-Automation als feine Linie über den Clip. Vorschlag: zusammen mit der Automation-Ansicht entscheiden.
3. **Kopieren in der Pianoroll** nimmt nur die Punkte des gezeigten Reglers mit. Kopierst du den ganzen Clip im Arrangement, kommen alle Regler mit. Vorschlag: so lassen.
4. **Quantisieren** lässt die Regler stehen (wie Logic). Ein Pedal knapp vor einer quantisierten Note kann danach knapp dahinter liegen. Vorschlag: so lassen.
5. **Höhe des Bereichs:** wie die Anschlag-Spur, ein Fünftel des Editors, am Trenner ziehbar. Auf HDMI-A-1 sind das rund 40 Punkte. Vorschlag: so lassen; Alternative wäre eine größere Standardhöhe, sobald ein Regler gewählt ist.
6. **Mehrere MIDI-Kanäle in einem Clip:** Der Editor zeigt je Regler nur den kleinsten Kanal. Vorschlag: reicht für jetzt.
7. **Plugin-Absturz während der Wiedergabe:** Das neu gestartete Plugin kennt die Regler erst wieder beim nächsten Wechsel oder Sprung. Vorschlag: als eigenes kleines Issue, wenn es dich stört.
