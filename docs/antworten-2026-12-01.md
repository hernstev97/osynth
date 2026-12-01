# OSYNTH: deine Antworten vom 1.12.2026, umgesetzt

Auftrag 0282, für Steven. Du hast auf der Rundgang-Seite die ersten 53 von 157 Bedienfragen beantwortet. Bei 23 hast du die Alternative gewählt, die sind jetzt gebaut. 30 hast du bestätigt, an denen ändert sich nichts.

## Kurz

- **Alle 23 Umbauten sind gebaut**, jeder mit einem Bedientest durch die echte App, der vorher scheiterte. Dazu die gebogenen Blendenkurven (af-57), die du als eigenes Issue wolltest: OSY-88 ist angelegt und gleich mitgebaut.
- **Alle 53 Antworten stehen als Entscheidungen in den Plänen** (`docs/arbeitsfluss-plan.md`, `docs/automation-steps-plan.md`, `docs/geraete-plan.md`). Die Fragen sind aus den Zwischenständen gestrichen, die übrigen 104 behalten ihre Nummern.
- **Drei Dinge solltest du anhören**, bevor du dich darauf verlässt. Sie stehen gleich unten.
- Beim Bauen sind 22 kleine Folgefragen entstanden. Gebaut ist jeweils das Naheliegende, umstellen ist fast überall eine Konstante.

Alles lief offline. Nichts war hörbar.

## Bitte anhören

1. **Automatische Schwelle im Kanal-EQ (ge-16).** Sie liegt jetzt 6 dB unter dem Durchschnittspegel im Band. Das ist ein gerechneter Startwert, kein gehörter: Bei gleichmäßigem Material wirkt damit etwa die Hälfte des eingestellten Bereichs (Ton 50 %, rosa Rauschen 59 %; vorher 6 % und 14 %). So prüfst du es: Glocke bei 3 kHz auf eine gleichmäßige Spur (Pad, Becken), „Dynamik“ an, Bereich −6 dB, Schwelle „Auto“. Der helle Punkt soll im Mittel etwa auf halber Höhe stehen, bei lauten Stellen ganz unten, bei leisen fast oben. Wirkt das Band zu ständig, sag „Richtung 4“, wirkt es zu selten, „Richtung 8“. Ab etwa 7,5 dB steht bewegtes Material schon zeitweise am Anschlag. Messung: `docs/messungen/geraete/eq/auto_schwelle.png`.
2. **Zeilenname im Step-Sequencer anklicken (st-m-05). Das ist jetzt lauter.** Der Klang spielt über die Spur in voller Spurlautstärke. Vorher lief er über das Vorhören mit zusätzlichen −12 dB. Der Kopfhörer-Deckel am Ausgang und der Ausgangsschutz wirken weiter. Zieh beim ersten Versuch den Fader der Spur herunter.
3. **Umbau eines EQ-Bands (ge-17).** Das Loch beim Wechsel von Art oder Flanke ist weg (Ton im Band: Einbruch −0,01 dB statt −5,94 dB). Zwei Fälle bleiben hörbar möglich: Ein Ton genau auf der Eckfrequenz fällt beim Flankenwechsel für etwa 3 ms stark ab, weil altes und neues Filter dort gegenphasig sind (das war vorher genauso). Und ein sehr tiefer, steiler Hochpass (40 Hz, 48 auf 96 dB/Okt) schwingt länger ein als die 10 ms. Probier: Hochpass bei 40 Hz auf einem Mix, Flanke zwischen 12 und 48 dB/Okt schalten. Kurven: `docs/messungen/geraete/eq/umbau.png`.

## Was sich geändert hat

### Arbeitsfluss

| Kennung | Vorher | Jetzt |
|---|---|---|
| af-02 | Quantisieren-Feld wirkt erst mit „Anwenden“. | Jede Änderung im Feld wirkt sofort. Solange das Feld offen ist, rechnet OSYNTH vom Stand beim Öffnen aus, du kannst also Stärke 50 % wieder auf 30 % zurücknehmen. Ein Strg+Z nimmt die ganze Sitzung zurück. „Anwenden“ gibt es nicht mehr. |
| af-08 | Z zoomt in der Pianoroll nur hinein. | Ein zweites Z holt den vorigen Ausschnitt zurück. Hast du dazwischen gescrollt, gezoomt oder die Auswahl geändert, zoomt Z wieder hinein. |
| af-09 | Bildlaufleisten stehen fest neben der Fläche. | Sie liegen über der Fläche, erscheinen beim Scrollen und Zoomen und blenden sich nach einer Sekunde aus. Steht die Maus 0,3 s am unteren oder rechten Rand, kommen sie auch. Gilt in Arrangement, Pianoroll und Step-Sequencer. |
| af-11 | Eine Spur aus einem abgelegten Plugin heißt „MIDI 2“. | Sie heißt nach dem Gerät: „Serum 2“, „Kanal-EQ“. Der Plus-Knopf legt weiter „MIDI 2“ an. |
| af-30 | Beenden nur mit Strg+Q und über das Fenster. | „OSYNTH beenden  Strg+Q“ steht ganz unten im Projektmenü. |
| af-32 | MIDI-Spur mit abgezogenem Keyboard hört nichts. | Sie hört solange auf alle MIDI-Eingänge. Das Feld zeigt „Alle MIDI“ mit einem Punkt. Steckt das Keyboard wieder, gilt wieder nur dieses. Im Projekt wird nichts umgeschrieben. |
| af-41 | „Bus löschen“ und Entf löschen sofort. | Rückfrage, solange Spuren, Busse oder Sends mit Pegel auf den Bus gehen. Eingabe löscht, Esc bricht ab. Ein leerer Bus verschwindet weiter sofort. |
| af-51 | Eine eingefügte Marquee-Kopie liegt über dem, was am Ziel ist. | Der Zielbereich wird erst geleert, dann wird eingefügt. Ein Rückgängig-Schritt. |
| af-52 | Der Marquee-Bereich bleibt nach Entf stehen. | Entf und Rücktaste löschen den Inhalt und heben den Bereich auf. |
| af-53 | Kleben lässt stumme Clips aus. | Stumme Clips klingen im geklebten Clip wieder mit. Der geklebte Clip ist nie stumm. |
| af-57 | Blenden sind gerade Linien. | Blenden lassen sich biegen (OSY-88): Mit dem Blende-Werkzeug in der Blende drücken und nach oben (bauchig) oder unten (hohl) ziehen. Doppelklick macht gerade. Wiedergabe, Kleben und Export rechnen dieselbe Kurve. |
| af-58 | Eine Überblendung liegt so, wie gezogen. | Sie liegt immer mittig auf der Clipgrenze. Die gezogene Strecke bestimmt nur die Länge. Alte, schiefe Überblendungen in gespeicherten Projekten bleiben, bis du sie neu ziehst. |
| af-60 | Nach dem Start gelten wieder Zeiger und Marquee. | Linksklick- und Strg+Klick-Werkzeug stehen in den Programmeinstellungen und sind nach dem Neustart wieder da. |

### Automation, Steps

| Kennung | Vorher | Jetzt |
|---|---|---|
| zt-o-06 | Der Export-Dialog nennt Varispeed nicht. | Bei eingeschaltetem Varispeed steht dort „Varispeed  +6 % wird mitgerechnet“. |
| st-m-02 | Der Stift zeichnet auf Drum-Spuren Muster-Clips. | Der Stift zeichnet immer MIDI-Clips. Ein Muster legst du per Rechtsklick in die leere Spurfläche an („Leeres Muster hier anlegen“) oder ziehst es aus der Leiste „Steps“. |
| st-m-04 | Stop und Springen blenden die Drums in 12 ms aus. | One-Shots klingen aus. Choke-Gruppen wirken weiter. Mehrfaches Starten und Stoppen stapelt nichts: Je Klang klingt höchstens eine Stimme voll. |
| st-m-05 | Der Klick auf den Zeilennamen spielt leise über das Vorhören. | Er spielt als Note über die Spur, mit Fader, Pan, Tonhöhe und Effekten. Lauter als vorher, siehe oben. |
| st-m-07 | Ein Sample auf einer Zeile legt eine neue Zeile an. | Auf einer Zeile abgelegt ersetzt es deren Klang, Steps und Regler bleiben. Im leeren Bereich darunter entsteht eine neue Zeile. Die Markierung beim Ziehen zeigt, was passiert. |
| st-o-03 | Muster löschen nimmt seine Clips mit. | „Löschen“ ist gesperrt, solange Clips das Muster benutzen, und nennt ihre Zahl. |
| st-o-04 | „Eigenständig machen“ nennt die Kopie „Beat A 2“. | „Beat A (Kopie)“, danach „Beat A (Kopie 2)“. Dieselbe Regel wie bei duplizierten Spuren. |

### Eigene Geräte

| Kennung | Vorher | Jetzt |
|---|---|---|
| ge-06 | Erst der Doppelklick auf den Insert öffnet Kanal-EQ und Kompressor. | Ein Klick öffnet, wie bei fremden Plugins. Das ersetzt deine Vorgabe vom 30.11. Umgehen, Rechtsklick und Ziehen öffnen nichts. |
| ge-16 | Die automatische Schwelle liegt beim Durchschnittspegel im Band. | Sie liegt 6 dB darunter. Bitte anhören, siehe oben. |
| ge-17 | Umbau eines Bands: 10 ms aus- und einblenden. | Altes und neues Filter laufen 10 ms parallel und werden überblendet, ohne Lücke. |

## Bestätigt, nichts geändert

af-01, af-03, af-04, af-05, af-06, af-10, af-12, af-14, af-18, af-19, af-20, af-37, af-40, af-46, af-48, af-62, st-m-01, st-m-03, st-m-06, st-o-01, st-o-02, ge-03, ge-07, ge-08, ge-09, ge-11, ge-12, ge-13, ge-20, ge-27. Der Wortlaut steht in den drei Plänen unter „Bestätigt, bleibt wie gebaut“.

## Zur Kenntnis

Folgen deiner Antworten, die du vielleicht nicht erwartest:

- **Zwei ganze Samples hintereinander lassen sich nicht mehr überblenden** (af-58). Eine mittige Überblendung braucht von beiden Clips Ton über die Grenze hinaus. Der rechte Clip beginnt aber am Anfang seines Samples. Beim Ziehen passiert dann nichts. An einem geteilten Clip geht es wie gewohnt. Siehe Frage 5.
- **Ein zweites abgelegtes Serum heißt „Serum 2 2“** (af-11), weil OSYNTH überall so hochzählt. Siehe Frage 11.
- **Löschst du eine Spur, während ihr Drum-Kit noch ausklingt** (st-m-04), blendet der ganze Mix für zwei Blöcke aus und wieder ein, damit nichts knackt.
- **Auch „Duplizieren“ in der Leiste „Steps“ benennt jetzt mit „(Kopie)“** (st-o-04). Aus „Muster 1“ wird „Muster 1 (Kopie)“, früher „Muster 3“.
- **Strg+X mit Marquee lässt den Bereich stehen** (af-52), weil deine Antwort nur Entf nennt.

## Fragen an dich

Gebaut ist jeweils der Vorschlag, wenn nichts anderes dasteht.

**Werkzeuge und Blenden**

1. **Strg+X mit Marquee:** Der Bereich bleibt stehen, damit du an derselben Stelle gleich wieder einfügen kannst. Vorschlag: so lassen. Alternative: wie Entf aufheben (`AUSSCHNEIDEN_HEBT_BEREICH_AUF`).
2. **Strg+R (Wiederholen) mit Marquee:** Die Kopie landet hinter dem Bereich und liegt dort weiter über dem, was schon da ist. Vorschlag: wie Strg+V das Ziel erst leeren. Nicht gebaut, weil deine Antwort nur das Einfügen nennt.
3. **Blende biegen:** Gebaut ist senkrechtes Ziehen in der Blende mit dem Blende-Werkzeug. Logic nimmt Ctrl+Umschalt+Ziehen, Strg ist bei uns aber das zweite Werkzeug. Alternative: Umschalt+Ziehen am Blendengriff mit dem Zeiger. Der Zeiger biegt heute nicht.
4. **Überblendung biegen:** Beide Seiten bekommen dieselbe Biegung; bei 50 % bauchig ist die Leistung über die ganze Überblendung gleich. Neue Überblendungen sind gerade. Vorschlag: so lassen. Alternative: jede Seite für sich (`UEBERBLENDUNG_GEMEINSAM_BIEGEN`).
5. **Überblendung ohne Material:** Heute passiert nichts. Alternative: stattdessen eine Ausblende und eine Einblende bis zur Grenze setzen. Vorschlag: die Alternative, damit das Werkzeug immer etwas tut. Nicht gebaut.
6. **Überblendung als „X“ zeichnen:** Heute zeigt jeder Clip nur seinen Teil, zusammen ein „V“ an der Grenze. Logic zeichnet ein durchgezogenes „X“. Vorschlag: ja, als eigenes kleines Issue.

**Pianoroll und Bildlauf**

7. **Leiste am Rand:** Sie erscheint, wenn die Maus 0,3 s am Rand steht. Heikel ist der untere Rand der Pianoroll: Dort liegen sehr leise Anschläge und Sustain-„aus“-Punkte unter dem Streifen. Vorschlag: ausprobieren. Alternative wie macOS: nur beim Scrollen zeigen (eine Zeile).
8. **Wo die neue Leiste gilt:** Arrangement, Pianoroll und Step-Sequencer, weil alle dieselbe Leiste benutzen. Deine Frage stand unter „Pianoroll“. Einverstanden?
9. **Hinweis im Quantisieren-Feld**, worauf es wirkt („3 Noten“ oder „alle Noten“). Vorschlag: ergänzen. Nicht gebaut.

**Spuren, Projekt, Routing**

10. **Abgezogenes Keyboard:** Gebaut ist der Rückfall, solange das Gerät fehlt; die Wahl bleibt im Projekt. Alternative: die Wahl im Projekt dauerhaft auf „Alle MIDI-Eingänge“ umstellen. Vorschlag: so lassen, sonst spielt nach dem Einstecken jedes Keyboard jede Spur. Ein in den Einstellungen ausgeschalteter Eingang bleibt stumm.
11. **„Serum 2 2“:** Vorschlag: gleiche Namen erlauben, wie in Ableton (eine Zeile in `spurname_fuer_plugin`).
12. **Der Spurkopf zeigt „Serum 2  Serum 2“** (Name und Instrument). Vorschlag: das Instrument ausblenden, solange die Spur genauso heißt. Nicht gebaut.
13. **Rückfrage beim Bus-Löschen:** Sends mit Pegel zählen mit, Sidechain-Quellen nicht. Der Knopf „Löschen“ ist bernsteinfarben wie jeder Hauptknopf. Vorschlag: so lassen.

**Step-Sequencer**

14. **Zweites Stop im Stillstand:** Soll es alle ausklingenden Drums abschneiden, wie zweimal Stop in Logic? Vorschlag: ja. Nicht gebaut; heute setzt es nur den Startmarker zurück.
15. **Wo das Muster aus dem Rechtsklick-Menü beginnt:** an der gerasterten Klickstelle, bei 1/16 also auch mitten im Takt. Der Stift setzt einen Clip dagegen an den Taktanfang. Vorschlag: Taktanfang.
16. **Anspielen:** Die Note ist einen Step lang, Anschlag 100. Auf Plugin-Spuren mit langsamem Einschwingen ist das kurz. Alternative: Die Note klingt, solange die Maus gedrückt ist.
17. **Mehrere Dateien auf eine Zeile:** Die erste ersetzt den Klang, die übrigen werden neue Zeilen. Passt das?

**Eigene Geräte**

18. **EQ-Vorschau im Kanalzug:** Dort öffnet weiter erst der Doppelklick, direkt darunter am Insert reicht jetzt ein Klick. Vorschlag: auch dort ein Klick. Der Gerätekopf in der Kette bleibt beim Doppelklick, weil ein Klick dort auswählt und der Fenster-Knopf daneben schon mit einem Klick öffnet.
19. **Flankenwechsel gleiten statt überblenden:** Wechselt nur die Flanke, könnten die Filterwerte gleiten. Das vermeidet den kurzen Abfall durch Gegenphase, weicht aber von deiner Antwort ab. Vorschlag: erst anhören, nur bauen, wenn du es hörst.
20. **Automatische Schwelle anzeigen:** Heute steht am Regler nur „Auto“. Vorschlag: den laufenden Wert zeigen. Nicht gebaut.

**Klein**

21. **Varispeed-Zeile im Export-Dialog:** Sie steht als letzte Zeile. Alternative: direkt unter „Bereich“, weil sie die Länge betrifft.
22. **Gemerkte Werkzeuge:** Es gibt keine Zeile im Einstellungen-Dialog, die Werkzeugmenüs sind die Bedienung. Reicht das?

## Belege

Alle sechs Unterpakete zusammengeführt (Stand `3343375`, danach kamen nur noch Texte dazu), alle Läufe mit eigenem Demo-Ordner:

| Befehl | Ergebnis |
|---|---|
| `cargo test -p osynth` | 417 bestanden, 0 gescheitert, 2 ignoriert (62 Testprogramme) |
| `cargo test -p osynth-engine` | 236 bestanden, 0 gescheitert, 3 ignoriert (38) |
| `cargo test -p osynth-geraete` | 140 bestanden, 0 gescheitert, 1 ignoriert (11) |
| `cargo test -p osynth-modell` | 58 bestanden, 0 gescheitert (3) |
| `cargo test -p projektstand` | 40 bestanden, 0 gescheitert (7) |
| `cargo tree -p osynth -e normal \| grep -iE "x11\|xcb\|xlib"` | leer |

- Jeder der 23 Umbauten hat mindestens einen Bedientest mit simulierter Maus und Tastatur durch die echte App. Neue Testprogramme: `blenden.rs`, `kleben_stumm.rs`, `werkzeuge_merken.rs`, `export_varispeed.rs`, `steps_antworten.rs`, `antworten_geraete.rs`; dazu neue Tests in `werkzeuge.rs`, `pianoroll_arbeitsfluss.rs`, `zoom_bildlauf.rs`, `spuren_ablage.rs`, `beenden.rs`, `eingang.rs`, `bus_loeschen.rs`.
- Klang ist offline gemessen: Wiedergabe gleich Export für geklebte stumme Clips, gebogene Blenden, ausklingende Drums, Anspielen über die Spur und den Umbau eines EQ-Bands; nach Neu-Öffnen bitgleich.
- Echtzeit: `assert_no_alloc` deckt die Blendenkurven, Stop mit Ausklang, das Anspielen und dichte Umbauten im EQ ab, jeweils 0 Reservierungen.
- Keine X11-Crates im Programm.
- **Einschränkung af-32:** Ohne Audio-Server empfängt die echte App kein MIDI. Dass Noten bei abgezogenem Keyboard ankommen, prüft der Test im Prüfstand der Engine mit derselben Steuerung; die Anzeige läuft durch die Oberfläche. Bitte einmal mit echtem Keyboard abziehen.
- **Nicht geprüft:** echtes Ziehen einer Datei aus Dolphin auf eine Zeile (st-m-07) und das Note-Aus auf einer Plugin-Spur mit geladenem Plugin (st-m-05).

Bilder, je `-DP-2.png` (2259 × 1271, ppp 1,7) und `-HDMI-A-1.png` (1920 × 1080), ohne Fenster erzeugt:

- `docs/bilder/antworten/pianoroll/`: `pianoroll-quantisieren`, `bildlauf-arrangement`, `bildlauf-arrangement-aus`, `bildlauf-pianoroll`, `bildlauf-pianoroll-aus`
- `docs/bilder/antworten/werkzeuge/`: `marquee-einfuegen-vorher`, `marquee-einfuegen-nachher`, `marquee-entf-vorher`, `marquee-entf`, `kleben-stumm-vorher`, `kleben-stumm-nachher`, `werkzeuge-gemerkt`
- `docs/bilder/antworten/blenden/`: `ueberblendung`, `blende-kurven`, `blende-biegen`
- `docs/bilder/antworten/projekt/`: `projekt-menue-beenden`, `projekt-bus-loeschen`, `projekt-export-varispeed`, `projekt-eingang-fehlt`, `projekt-eingang-fehlt-menue`, `projekt-spur-nach-geraet`
- `docs/bilder/antworten/steps/`: `steps-flaeche-menue`, `steps-ziehen-ersetzen`, `steps-ziehen`, `steps-loeschen-gesperrt`, `steps-kopie`
- `docs/bilder/antworten/geraete/`: `insert-klick`, `insert-klick-kompressor`, `eq-auto-schwelle`

Messungen: `docs/messungen/geraete/eq/umbau.png`, `auto_schwelle.png`, Zahlen daneben als JSON, Text in `bericht.md`.

Die Testschritte von Hand stehen in den drei Zwischenständen in der „Testliste für Steven“, die geänderten Schritte tragen den Vermerk „seit 1.12.“.

## Offen

- **Ein Test wackelt unter Last (OSY-89).** `app_wiedergabe_gleicht_dem_export_als_bandmaschine` scheiterte einmal, als sechs Pakete gleichzeitig bauten, auch auf dem alten Stand. Allein und in drei vollen Läufen auf dem Endstand war er grün. Am Programm ist kein Fehler belegt.
- **Die 22 Fragen oben.** Nicht gebaut sind die Vorschläge aus den Fragen 2, 5, 6, 9, 12, 14 und 20.
- **Kleinigkeiten, nebenbei gesehen und nicht angefasst:** Im Eingangsmenü läuft ein sehr langer Portname in den Haken. Ein unbekannter Werkzeugname bei „Rechte Maustaste“ legt weiter die ganze Einstellungsdatei als beschädigt beiseite. Die alten Bilder unter `docs/bilder/automation-steps/steps/steps-ziehen-*` zeigen noch den alten Rahmen.
- **104 Fragen** der Rundgang-Seite sind noch unbeantwortet.
