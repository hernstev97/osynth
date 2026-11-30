# Kanal-EQ: FabFilter Pro-Q 4 und Stand der Technik im Filterdesign

Recherche vom 1. Dezember 2026. Grundlage sind nur öffentliche Quellen: Handbücher, Produktseiten, Tests, frei zugängliche Papers und Dokumentation offener Projekte. Kein Plugin wurde installiert, gemessen oder zerlegt.

## Wie dieses Dokument zu lesen ist

- **belegt** heißt: Die Aussage steht in der verlinkten Quelle, und ich habe die Quelle selbst gelesen.
- **Suchtreffer-Auszug** heißt: Die Aussage stammt aus dem Textauszug einer Websuche. Die Seite selbst ließ sich nicht abrufen (das FabFilter-Forum und einzelne AES-Seiten sperren automatische Abrufe). Vor einer Entscheidung, die daran hängt, im Browser nachlesen.
- **Annahme** heißt: Schlussfolgerung oder Vorschlag von mir. Nicht aus einer Quelle übernommen.
- **eigene Rechnung** heißt: aus Formeln der genannten Quelle abgeleitet, nachrechenbar.
- **nicht belegbar** heißt: Ich habe gesucht und keine öffentliche Quelle gefunden.

Alle Formeln sind aus PDF-Text und Seitenbildern abgeschrieben. Vor der Umsetzung jede Formel einmal gegen das verlinkte PDF halten und mit einem Frequenzgang-Test prüfen.

Von FabFilter übernehmen wir Verhalten und Bedienlogik, keine Grafiken, Schriften, Farben oder Namen. Wo unten Farben stehen, beschreiben sie nur, wie das Vorbild Zustände unterscheidet.

---

## Teil A: FabFilter Pro-Q 4

### A1. Bänder

| Punkt | Befund | Status |
|---|---|---|
| Anzahl | bis zu 24 Bänder | belegt ([Handbuch: About][H-Intro], [Produktseite][Produkt]) |
| Filtertypen | Bell, Low Shelf, Low Cut, High Shelf, High Cut, Notch, Band Pass, Tilt Shelf, Flat Tilt, All Pass | belegt ([Band controls][H-Band]) |
| Flanke | stufenlos von 0 bis 96 dB/Okt für jeden Typ, dazu „Brickwall“ nur für Low Cut und High Cut | belegt ([Band controls][H-Band]) |
| Kleinste Flanke je Typ | Bell und Notch 12 dB/Okt. Low Cut, High Cut und Band Pass bis 0 dB/Okt. Alle anderen 6 dB/Okt | belegt ([Band controls][H-Band]) |
| Feste Flankenstufen | Das Mausrad springt zwischen „traditional, fixed slope settings“. Die Liste der Stufen steht nicht im Handbuch | Liste 6/12/18/24/30/36/48/72/96 **nicht belegbar** |
| Brickwall | elliptisches Filter sehr hoher Ordnung, etwa 0,05 dB Welligkeit im Durchlassbereich | Suchtreffer-Auszug ([FabFilter-Forum][Forum-Brick]) |
| Frequenz | 10 Hz bis 30 kHz. Pro-Q 3 hatte 5 Hz bis 30 kHz | belegt ([Band controls][H-Band], [Pro-Q-3-Handbuch][Q3-PDF]) |
| Gain | −30 bis +30 dB. Wirkt nur bei Bell, Shelf-Typen und Flat Tilt | belegt ([Band controls][H-Band]) |
| Q | Wert 1 ist die Standardbreite. Bei 6 dB/Okt lässt sich Q nicht verstellen | belegt ([Band controls][H-Band]) |
| Q-Bereich | 0,025 bis 40 | **nicht belegbar** (weder Handbuch noch Produktseite nennen Grenzen) |

**Was „Q“ bedeutet.** FabFilter schreibt, es gebe verschiedene Deutungen von Q, deshalb entspreche der Wert 1 der Standardbandbreite. Bei den Shelf-Filtern seien die internen Q-Werte so gewählt, dass sich ein guter Bereich an Shelf-Formen ergibt. Wer Kurven eines anderen EQs nachbauen will, könne die Q-Werte nicht eins zu eins übernehmen (belegt, [Band controls][H-Band]). Ein FabFilter-Mitarbeiter nennt im Forum die Umrechnung „Pro-Q-Q = Butterworth-Q geteilt durch Wurzel 0,5“, also angezeigtes Q 1 ≙ 0,7071 (Suchtreffer-Auszug, [FabFilter-Forum][Forum-Q]). Was Q bei Cut-Filtern genau tut, steht nicht im Handbuch. Annahme: Es ist die Resonanz an der Eckfrequenz, und Q 1 ergibt den glatten Butterworth-Verlauf. Das passt zur Forum-Umrechnung und zur üblichen Definition (siehe B4).

**Gain-Q-Interaction.** Ein Schalter zwischen Gain- und Q-Regler. Eingeschaltet wird Q etwas schmaler, wenn Gain steigt, und bei sehr schmalem Q kommt etwas Gain dazu. Wirkt nur auf Bell. Das Plugin merkt sich die letzte Stellung für neue Instanzen (belegt, [Band controls][H-Band]). Die Kennlinie dahinter ist nicht veröffentlicht.

**Stereo-Platzierung.** Jedes Band wirkt auf Stereo, Left, Right, Mid oder Side. Ein „Split“-Knopf verdoppelt das Band in ein L- und ein R-Band (oder M und S). Die Anzeige fasst Kurven zusammen, die auf dieselben Kanäle wirken, und färbt sie je Kanalgruppe anders (belegt, [Stereo options][H-Stereo]). Nutzt eine Instanz L/R-Bänder und M/S-Bänder zugleich, rechnet Linear Phase in zwei Stufen, und die Latenz verdoppelt sich (belegt, [Processing mode][H-Proc]).

**Band abhören (Solo).** In der Werteanzeige am Punkt sitzt ein Kopfhörer-Knopf. Gedrückt halten schaltet Solo ein. Man hört dann nicht die Wirkung des Bandes, sondern den Teil des Spektrums, den das Band bearbeitet. Bei Low Cut und High Cut hört man das, was weggeschnitten wird. Waagerecht ziehen ändert die Frequenz, senkrecht den Abhörpegel, mit Strg ändert man Q (belegt, [Solo][H-Solo]).

**Bandnummern.** Neue Bänder heißen 1, 2, 3. Löscht man eines, rücken die anderen nicht auf, damit geschriebene Automation beim richtigen Band bleibt (belegt, [Band controls][H-Band]). Für OSYNTH ist das eine gute Regel.

### A2. Dynamische Bänder

**Stand Pro-Q 3** (belegt, [Pro-Q-3-Handbuch][Q3-PDF]):

- Jedes der 24 Bänder kann dynamisch sein, wenn es Bell oder Shelf ist, bei jeder Flanke.
- Dynamic Range von −30 bis +30 dB, begrenzt durch die Gain-Grenzen.
- Threshold automatisch oder von Hand. Im Auto-Modus passt sich die Schwelle laufend an den Pegel des bandbegrenzten Auslösesignals an.
- Attack, Release und Knee sind nicht einstellbar und hängen vom Material, vom Frequenzbereich des Bandes und von der Dynamic Range ab.
- Der Knopf für die externe Sidechain erscheint nur bei eigener Schwelle. Das interne Signal wird bandbegrenzt und je nach Band M/S-kodiert, die externe Sidechain in Pro-Q 3 ausdrücklich nicht.
- Intern arbeitet ein Soft Knee, die Regelung kann daher knapp unter der Schwelle einsetzen.

**Änderungen in Pro-Q 4** (belegt, [Dynamic EQ][H-Dyn], [About][H-Intro]):

- Ein Aufklapp-Knopf (»>>«) schaltet zwischen Auto und eigener Einstellung. Im Auto-Modus setzt das Plugin Attack und Release selbst, und die Schwelle folgt dem Pegel des bandbegrenzten Auslösesignals. Klappt man das Feld wieder zu, gilt wieder alles automatisch. FabFilter fasst das so: Sieht man die Dynamik-Optionen nicht, wirken sie nicht.
- Threshold-Schieber. Ganz oben steht er auf Auto (Anzeige „A“). Der Schieber zeigt den Pegel des Auslösesignals, damit man die Schwelle findet.
- Knopf für die externe Sidechain: Auslösen vom Plugin-Eingang oder vom Sidechain-Eingang. Anders als in Pro-Q 3 wird das Sidechain-Signal jetzt genauso bandbegrenzt wie das Eingangssignal, je nach Einstellung „Band“ oder „Free“.
- Attack- und Release-Regler. In der Mitte (50 %) verhalten sie sich wie Auto, darunter und darüber schneller oder langsamer. Sie tragen keine Millisekunden-Skala, weil die Regelung programmabhängig bleibt (belegt, [Sound On Sound][SOS]).
- Triggering-Knopf mit „Band“ und „Free“. „Band“ löst nach dem Frequenzbereich des Bandes aus. „Free“ blendet einen Low-Cut- und einen High-Cut-Regler ein, mit denen man den Auslösebereich frei legt. Ein Abhör-Knopf lässt das Auslösesignal hören.
- Eine frei verschiebbare Detektor-Mittenfrequenz mit eigenem Q nennt das Handbuch nicht. Es gibt nur die beiden Grenzen aus „Free“.
- Bypass für die Dynamik eines Bandes und „Clear dynamics“ (setzt die Range auf 0 dB, das Band ist wieder statisch).
- Neu laut FabFilter: „Improved dynamic EQ processing for less distortion and cleaner sound“. Wie, steht dort nicht.

**Wie die Erkennung arbeitet.** Das Handbuch sagt nur: Der Dynamik-Prozess löst auf einer bandbegrenzten Fassung des Plugin-Eingangs aus, passend zum Frequenzbereich des Bandes (belegt, [Dynamic EQ][H-Dyn]). Detektorfilter, Zeitkonstanten, Knee-Breite und die Regel für die Auto-Schwelle sind nicht veröffentlicht (nicht belegbar).

**Richtung.** Positive Range ist Expansion, negative ist Kompression (belegt, [Dynamic EQ][H-Dyn]). Die Range darf gegen das Gain laufen, etwa Höhen anheben und bei Pegelspitzen kurz absenken (belegt, [Sound On Sound][SOS]).

**Welche Typen.** Die Überschrift nennt Bell und Shelf. Die Seite „Dynamic EQ“ nennt zusätzlich Flat Tilt, die Seite „Band controls“ nur Bell und Shelving. Das Handbuch widerspricht sich hier (belegt, [Dynamic EQ][H-Dyn], [Band controls][H-Band]).

**Anzeige.** Die dicke Gesamtkurve zeigt Frequenzgang und dynamisches Verhalten zusammen. Am Punkt sitzt eine Marke für die Dynamic Range, die man hoch und runter ziehen kann. Im Ring um den Gain-Regler liegt die eingestellte Range in einer Farbe und darüber als Balken die Gain-Änderung, die gerade anliegt (belegt, [Display][H-Display], [Dynamic EQ][H-Dyn]).

**Anlegen.** Alt beim Ziehen der Kurve, Alt+Doppelklick oder Alt+Strg+Klick legt gleich ein dynamisches Band an. Alt+Mausrad über einem Band ändert die Range. Alt+Strg+Mausrad tauscht Gain gegen Range. Im Rechtsklick-Menü steht „Make Dynamic“ (belegt, [Dynamic EQ][H-Dyn]).

**Phasenmodi.** Dynamische Bänder arbeiten laut FabFilter „at any slope, with perfect analog matching and in Linear Phase mode“. In Linear Phase gehen sie nur bis zur Auflösung „High“. Bei „Very High“ und „Maximum“ zeigt das Plugin ein Warnzeichen. Attack und Release verhalten sich in Linear Phase etwas anders als in Zero Latency und Natural Phase (belegt, [Dynamic EQ][H-Dyn]).

### A3. Neu in Pro-Q 4 (wird später gebaut)

**Spectral Dynamics** (belegt, [Spectral dynamics][H-Spec], [Produktseite][Produkt]). Ein Band ändert nicht mehr sein ganzes Gain, sondern regelt innerhalb des Bandes nur die Frequenzen, die über die Schwelle gehen. Der Rest bleibt unberührt. Sound On Sound ordnet das als Resonanzunterdrückung nach Art von Soothe ein ([Sound On Sound][SOS]).

- Einschalten über ein Symbol oben am Gain-Ring, über Alt+Umschalt+Klick im Display oder „Make Spectral“ im Menü. Voraussetzung ist ein Bell oder Shelf mit Dynamic Range.
- Regler wie bei den dynamischen Bändern: Range, Threshold, Attack, Release, im Auto-Modus selbsttätig.
- Zusätzlich „Spectral Density“. Niedrige Werte regeln breite Bereiche, hohe Werte sehr schmale.
- „Spectral Tilt“ legt eine Neigung von 3 dB/Okt auf das Spektrum, bevor es auslöst. Bei neuen Bändern ist das an. Höhen lösen dadurch etwas eher aus.
- Ein Spectral-Band rechnet immer linearphasig, auch wenn der Rest in Zero Latency läuft. Dann erscheint der Regler für die Auflösung. „Very High“ und „Maximum“ gehen nicht.
- Auslösen von der externen Sidechain geht auch.
- Es entsteht Latenz, auch im Zero-Latency-Modus (belegt, [Sound On Sound][SOS]). Ein Forumsbeitrag nennt 5120 Samples (Suchtreffer-Auszug, [FabFilter-Forum][Forum-Lat]).

**Character-Modi** (belegt, [Character mode][H-Char]). Global, drei Stufen: Clean (Standard, unverfärbt), Subtle (leichte Sättigung nach altem Gerät, abhängig vom Material und von den Bändern) und Warm (deutlicher, röhrenartig). Die Modi wirken auch ohne ein einziges Band ([Sound On Sound][SOS]). Die Produktseite nennt die mittlere Stufe „Gentle“, das Handbuch „Subtle“ ([Produktseite][Produkt]).

**EQ Sketch** (belegt, [EQ Sketch][H-Sketch]). Man zeichnet mit gehaltener Maustaste von links nach rechts eine grobe Kurve, und das Plugin legt unterwegs Bänder an. Ein neues Band entsteht, wenn man nahe der 0-dB-Linie ist und sich weit genug entfernt. Der Typ hängt von der Position ab. Die Steilheit der Bewegung setzt Q oder Flanke. Zurückfahren löscht die zuletzt gezeichneten Bänder. Laut Sound On Sound entstehen aus einem Zug meist nur zwei oder drei Bänder ([Sound On Sound][SOS]).

**Instance List** (belegt, [Instance list][H-Inst]). Eine Übersicht aller Instanzen in der Sitzung, nach Spuren geordnet, mit Zoomstufen von „nur Spektrum“ bis „voll bedienbar“. Von dort startet EQ Match, und dort wählt man die Bezugsspur für die Kollisionsanzeige. Für OSYNTH ist das als Teil der DAW einfacher, weil wir Spurreihenfolge und Farben selbst kennen.

**Fractional slopes** (belegt, [Band controls][H-Band], [About][H-Intro]). Jede Zwischenflanke ist wählbar, zum Beispiel 3,5 dB/Okt. Mit Umschalt beim Mausrad oder über einen Schieber im Flanken-Menü. Das Verfahren ist nicht veröffentlicht.

**All Pass** (belegt, [Band controls][H-Band]). Ändert nur die Phase, nicht den Pegel. Gedacht, um die Phasenlage verwandter Spuren anzugleichen.

### A4. Sidechain und Analyzer

- Das Plugin hat einen externen Sidechain-Eingang. Er dient drei Dingen: Auslösen dynamischer Bänder, Anzeige im Analyzer, Bezug für EQ Match (belegt, [External side chaining][H-SC], [EQ Match][H-Match]).
- Der Analyzer hat drei Schalter: Pre, Post und SC/Ext (belegt, [Spectrum analyzer][H-Ana]).
- Über das Menü an SC/Ext wählt man das externe Spektrum: die eigene Sidechain oder das Post-EQ-Spektrum einer anderen Instanz. Es erscheint im Display mit einer andersfarbigen, hellen Umrisslinie, damit man es vom eigenen Spektrum unterscheidet (belegt, [Spectrum analyzer][H-Ana]). Mehr sagt das Handbuch zur Darstellung nicht: keine Angabe zu Füllung, Glättung oder Pegelbezug.
- Bei globalem Bypass bekommt das Plugin kein Audio, der Analyzer steht dann auch (belegt, [Spectrum analyzer][H-Ana]).

| Einstellung | Werte | Status |
|---|---|---|
| Range | 60, 90 (Standard) oder 120 dB | belegt ([Spectrum analyzer][H-Ana]) |
| Resolution | Low 1024, Medium 2048, High 4096, Maximum 8192 Punkte. Höher heißt genauer im Bass, aber langsamer, weil mehr Samples je Spektrum nötig sind | belegt ([Spectrum analyzer][H-Ana]) |
| Speed | Abfallgeschwindigkeit des Spektrums | belegt. Zahlen in dB/s **nicht belegbar** |
| Tilt | Neigung um 1 kHz in dB/Okt, Standard 4,5 | belegt ([Spectrum analyzer][H-Ana]) |
| Freeze | Spektrum fällt nicht mehr und baut ein Maximum auf. Knopf gedrückt halten friert nur vorübergehend ein | belegt ([Spectrum analyzer][H-Ana]) |

Die Analyzer-Einstellungen wechseln nicht mit dem Preset, werden aber mit dem Projekt gespeichert (belegt, [Spectrum analyzer][H-Ana]).

**Spectrum Grab** (belegt, [Spectrum Grab][H-Grab]). Lässt man die Maus ein paar Sekunden über dem Spektrum, friert es ein, die Bänder werden abgedunkelt, und die wichtigsten Spitzen bekommen ein Schild mit Frequenz oder Note. Zieht man an einer Spitze, entsteht ein Bell mit passend gewähltem Q. Langes Klicken hält den Modus fest, bis man auf den Hintergrund klickt.

**Kollisionsanzeige** (belegt, [Spectrum analyzer][H-Ana], [Instance list][H-Inst]). „Show Collisions“ lässt Bereiche aufleuchten, in denen das eigene Spektrum mit dem gewählten externen Spektrum zusammenfällt und Verdeckung droht. FabFilter nennt das ausdrücklich nur einen Hinweis und empfiehlt für den Bass die Auflösung High oder Maximum. Das Verfahren ist nicht veröffentlicht.

**EQ Match** (belegt, [EQ Match][H-Match]). Mittelt Eingangs- und Bezugsspektrum über die Zeit (meist unter 30 Sekunden), zeigt die Differenz als Linie und schlägt Bänder vor. Ein Schieber wählt die Zahl der Bänder. Bezug kann die Sidechain, eine andere Instanz, eine Audiodatei oder ein gespeichertes Spektrum sein. EQ Match nutzt die Auflösung des Analyzers.

### A5. Bedienung im Display

**Band anlegen** (belegt, [Display][H-Display]):

- Auf die Gesamtkurve klicken und ziehen legt ein Band an. Beim Ziehen sieht man eine kleine Vorschau des Typs.
- Beim Überfahren des leeren Displays erscheint eine dezente Kurvenvorschau. Klick oder Doppelklick legt genau diese Kurve an.
- Sind schon Bänder ausgewählt, ist die Vorschau gestrichelt, und ein einfacher Klick wählt nur ab. Doppelklick oder Strg+Klick legt trotzdem an.
- Der Typ hängt von der Stelle ab: weit unten im Display ein Notch, ganz links oder ganz rechts ein Low Cut oder High Cut, Ziehen an den Enden der Kurve ein Shelf. Dazwischen ein Bell (Annahme, das Handbuch nennt den Normalfall nicht ausdrücklich).
- Alt dazu ergibt ein dynamisches Band, Alt+Umschalt ein Spectral-Band.

**Auswählen** (belegt, [Display][H-Display]): Klick auf den Punkt oder die Fläche darum. Rechteck auf dem Hintergrund aufziehen. Strg+Klick fügt hinzu, Umschalt+Klick wählt eine Reihe. Klick auf den Hintergrund wählt ab.

**Ändern** (belegt, [Display][H-Display]):

| Geste | Wirkung |
|---|---|
| Punkt ziehen | Frequenz und Gain aller gewählten Bänder. Bei mehreren Bändern wird das Gain im Verhältnis skaliert |
| Mausrad | Q. Bei Low Cut und High Cut stattdessen die Flanke in Stufen, mit Umschalt stufenlos |
| Strg+senkrecht ziehen | Q |
| Strg+Mausrad | Gain |
| Alt+Mausrad | Dynamic Range |
| Alt+Strg+Mausrad | Gain gegen Range tauschen |
| Umschalt beim Ziehen oder Mausrad | Feineinstellung |
| Alt beim Ziehen | nur waagerecht oder nur senkrecht |
| Alt+Klick auf Punkt | Band-Bypass |
| Strg+Alt+Klick auf Punkt | nächster Filtertyp |
| Alt+Umschalt+Klick auf Punkt | nächste Flanke |
| Doppelklick auf Punkt | Werteingabe, mit Tab durch Frequenz, Gain, Q |
| Rechtsklick auf Punkt | Menü mit Bandeinstellungen (unter anderem Make Dynamic, Make Spectral, Copy, Platzierung) |
| Marke der Dynamic Range ziehen | Range |

Zurücksetzen ist kein Doppelklick, sondern Strg+Klick auf einen Regler (belegt, [Knobs][H-Knobs]). Bei der Werteingabe versteht das Plugin „100“, „2k“, „A4“, „C#2+13“, bei dB-Werten „2x“ für +6 dB und überall Prozent (belegt, [Knobs][H-Knobs]).

**Werteanzeige am Punkt** (belegt, [Display][H-Display], [Solo][H-Solo]). Neben dem Punkt stehen die Werte des Bandes, dazu Schnellknöpfe für Bypass, Löschen, Solo und Typ. Werte lassen sich dort ziehen, mit dem Mausrad ändern oder per Doppelklick eintippen. Abschaltbar.

**Schwebendes Band-Bedienfeld** (belegt, [Band controls][H-Band]). Es erscheint unter den gewählten Bändern am unteren Rand des Displays und enthält von links nach rechts: Bypass, Typ, Flanke, Frequenz, Gain mit dem Ring für die Dynamic Range, den Schalter Gain-Q-Interaction, Q, Knöpfe für voriges und nächstes Band mit der Bandnummer dazwischen, Löschen, Stereo-Platzierung mit Split. Bei dynamischen Bändern kommen der Aufklapp-Knopf und das Dynamik-Feld dazu (siehe A2). Alt beim Drehen von Gain oder Range koppelt beide gegenläufig. Klick auf den Hintergrund blendet das Feld aus.

**Kopieren.** Rechtsklick auf einen Punkt, „Copy“. Rechtsklick ins Display, „Paste“, auch in einer anderen Instanz (belegt, [Display][H-Display]).

**Anzeigebereich.** ±3, ±6, ±12 oder ±30 dB über ein Auswahlfeld oben rechts. Zieht man eine Kurve über den Rand, wächst der Bereich von selbst (abschaltbar). Zwei Skalen: eine für die EQ-Kurven, eine am rechten Rand für Analyzer und Pegelanzeige (belegt, [Display][H-Display]). FabFilter ordnet 3 und 6 dB dem Mastering zu, 12 und 30 dB dem Mischen ([About][H-Intro]).

**Frequenzachse.** Reicht bis 30 kHz, damit man Filter über 20 kHz setzen kann, deren linke Flanke noch in den Hörbereich wirkt. Ziehen an der Frequenzskala zoomt (senkrecht) und verschiebt (waagerecht), Doppelklick stellt zurück (belegt, [Display][H-Display]).

**Klaviatur** (belegt, [Piano display][H-Piano]). Ein Knopf unten links tauscht die Frequenzskala gegen eine Klaviatur von A0 (27,5 Hz) bis C8 (4186,01 Hz). Jedes Band hat dort einen Punkt. Klick rastet die Frequenz auf die Note, Ziehen ändert sie in Notenschritten. C4 ist das mittlere C.

**Ausgang** (belegt, [Output options][H-Out]):

- Auto Gain gleicht Pegeländerungen aus. Es ist eine Schätzung aus den EQ-Einstellungen, keine Messung.
- Gain Scale skaliert das Gain aller Bänder, die ein Gain haben (Bell, Shelf, Flat Tilt). Gedacht zum Automatisieren der Gesamtwirkung. Der Wertebereich steht im Handbuch von Pro-Q 4 nicht (nicht belegbar).
- Ausgangspegel von −∞ bis +36 dB. Intern unbegrenzter Headroom.
- Pan als Ring um den Pegelregler, nur auf Stereospuren, wahlweise Links/Rechts oder Mid/Side.
- Phase Invert, Pegelanzeige an oder aus.
- Global Bypass gleicht die Latenz aus und blendet weich um.

**Phasenmodi und Latenz** (belegt, [Processing mode][H-Proc]):

| Modus | Latenz bei 44,1 kHz |
|---|---|
| Zero Latency | 0 |
| Natural Phase | keine Zahl im Handbuch, nur „without introducing noticeable pre-ring or long latency“ |
| Linear Phase Low | 3072 Samples (etwa 70 ms) |
| Linear Phase Medium | 5120 Samples (etwa 116 ms) |
| Linear Phase High | 9216 Samples (etwa 209 ms) |
| Linear Phase Very High | 17408 Samples (etwa 395 ms) |
| Linear Phase Maximum | 66560 Samples (etwa 1509 ms) |

Bei anderen Abtastraten ändert sich die Latenz in Samples so, dass die Auflösung im Bass und die Latenz in Millisekunden etwa gleich bleiben. Die Latenz von Natural Phase ließ sich nicht belegen. Die Forenauszüge dazu widersprechen sich (Suchtreffer-Auszug, [FabFilter-Forum][Forum-Lat]).

Die Produktseite nennt noch „Smart Parameter Interpolation for smooth parameter transitions“ und „sample-accurate automation“ (belegt, [Produktseite][Produkt]). Details dazu gibt es nicht.

### A6. Was FabFilter über die Verarbeitungsmodi sagt

Alles belegt in [Processing mode][H-Proc], sofern nicht anders vermerkt.

- **Zero Latency** trifft den Betragsgang des analogen Vorbilds „as closely as possible“ und ist der sparsamste Modus. In FabFilters Beispiel (Bell bei 15 kHz) weicht er erst über 18 kHz leicht ab.
- **Natural Phase** trifft den analogen Betragsgang genau und kommt auch dem analogen Phasengang nahe, laut Text bis auf eine sehr kleine Abweichung über 20 kHz. Das gelte auch bei den tiefsten Frequenzen und höchsten Q-Werten.
- Zum Vergleich zeigt FabFilter „standard digital EQing, like most DAWs implement in their factory EQ plug-ins“ und nennt dessen Betragsgang „far from perfect“. Das ist das Cramping aus B1. Das Wort selbst benutzt FabFilter nicht.
- **Linear Phase** ändert nur den Betrag. FabFilter nennt es ein Werkzeug gegen Phasenauslöschung und ausdrücklich nicht „besser“ als die anderen Modi. Nachteile sind Latenz und Pre-Ringing.
- Frequenzänderungen sollen auch in Linear Phase ohne Zipper klingen.
- Neu in Version 4: „Improved analog matching in zero latency and natural phase mode“ und „Improved precision in linear phase processing“ ([About][H-Intro]). Presets alter Versionen können deshalb leicht anders klingen ([Upgrading][H-Upg]).

Wie Natural Phase arbeitet, ist nicht veröffentlicht. Annahme: ein IIR-Filter mit angepasstem Betrag plus eine kurze Phasenkorrektur mit wenig Latenz. Öffentliche Verfahren mit genau diesen Eigenschaften gibt es (B1, Abschnitt „Betrag und Phase“). Ob FabFilter eines davon nutzt, weiß ich nicht.

---

## Teil B: Stand der Technik im Filterdesign

Schreibweise in diesem Teil: Biquad `H(z) = (b0 + b1 z⁻¹ + b2 z⁻²) / (1 + a1 z⁻¹ + a2 z⁻²)`. `ω0 = 2π·f0/fs` in Radiant je Sample, Nyquist liegt bei `ω = π`. `G` ist der lineare Verstärkungsfaktor (`G = 10^(dB/20)`), `A = √G = 10^(dB/40)`.

### B1. Cramping und Gegenmittel

**Das Problem.** Die bilineare Transformation bildet die ganze analoge Frequenzachse auf den Bereich bis Nyquist ab, `w = tan(ω/2)`. Nahe Nyquist wird die Kurve gestaucht: Ein Tiefpass fällt steiler als 12 dB/Okt, eine Resonanz oder ein Bell wird schmaler (belegt, [Vicanek 2016][Vic-Biquad]). Die RBJ-Formeln beruhen auf dieser Transformation ([RBJ-Cookbook][RBJ]). Ihre Polkoeffizienten sind

```
α = sin(ω0) / (2Q)
a1 = −2·cos(ω0) / (1 + α)        a2 = (1 − α) / (1 + α)
```

(belegt, [Vicanek 2016][Vic-Biquad], Gl. 6).

**Oversampling.** Hilft, kostet aber viel Rechenzeit (belegt, [Vicanek 2016][Vic-Biquad]). Annahme: Bei 2-fachem Oversampling liegt Nyquist bei 44,1 kHz Projektrate auf 44,1 kHz, die Stauchung rückt aus dem Hörbereich. Dafür braucht man Auf- und Abwärtsfilter mit eigener Latenz oder eigenem Phasengang.

**Orfanidis (JAES 1997).** Der analoge Prototyp bekommt bei unendlicher Frequenz ein Gain `G1` ungleich 1. `G1` ist das Gain, das das analoge Filter bei Nyquist hätte. Dann bilinear transformieren. Vorgaben: `ω0` Mitte, `Δω` Bandbreite, `G0` Gain bei DC, `G1` Gain bei Nyquist, `G` Spitzengain, `GB` Gain an den Bandkanten (belegt als Zusammenfassung in [Vicanek 2016][Vic-Biquad], Gl. 13–16. Das Original liegt hinter der Bezahlschranke der [AES][Orf-AES]):

```
Ω0 = tan(ω0/2)
ΔΩ = (1 + √((GB² − G0²)/(GB² − G1²)) · √((G² − G1²)/(G² − G0²)) · Ω0²) · tan(Δω/2)
W² = √((G² − G1²)/(G² − G0²)) · Ω0²
C  = ΔΩ²·|GB² − G1²| − 2W²·(|GB² − G0·G1| − √((GB² − G0²)(GB² − G1²)))
D  = 2W²·(|G² − G0·G1| − √((G² − G0²)(G² − G1²)))
A  = √((C + D)/|G² − GB²|)
B  = √((G²·C + GB²·D)/|G² − GB²|)

b0 = (G1 + G0·W² + B)/(1 + W² + A)
b1 = −2·(G1 − G0·W²)/(1 + W² + A)
b2 = (G1 + G0·W² − B)/(1 + W² + A)
a1 = −2·(1 − W²)/(1 + W² + A)
a2 = (1 + W² − A)/(1 + W² + A)
```

Für den üblichen Bell setzt man `G0 = 1`, `Δω = ω0/Q`, `GB = √G`. `G1` folgt aus dem analogen Prototyp bei `ω = π` (eigene Rechnung aus Vicaneks Gl. 17):

```
G1² = ((ω0² − π²)² + π²·ω0²·G/Q²) / ((ω0² − π²)² + π²·ω0²/(G·Q²))
```

Einschränkung: Die Wurzeln verlangen `G0 < G1 < GB < G` beim Anheben und umgekehrt beim Absenken. Praktisch muss die Mitte mindestens eine halbe Bandbreite unter Nyquist liegen, `f0 < (1 − 1/(2Q))·fNyquist` (belegt, [Vicanek 2016][Vic-Biquad]). Das Verfahren trifft den Betrag nur an vorgegebenen Punkten (belegt, [Välimäki/Reiss 2016][VR2016]).

**Massberg (AES 2011).** Für Tiefpässe. Er geht von einem analogen Shelf aus, dessen Höhengain dem Nyquist-Gain des Tiefpasses entspricht:

```
g1 = 1 / √((1 − (π/ω0)²)² + (π/(Q·ω0))²)
```

Darauf folgen Fallunterscheidungen für `Q > √½` und `Q ≤ √½` (belegt als Zusammenfassung in [Vicanek 2016][Vic-Biquad], Gl. 20–23. Original bei der [AES][Massberg], kostenpflichtig). Die vollen Formeln gebe ich hier nicht wieder, weil der PDF-Text an der Stelle nicht sicher lesbar war. Ein Forumsstrang berichtet von einem Fehler in einer Buchfassung der Formeln erster Ordnung (Suchtreffer-Auszug, [DSPRelated][DSPRel]).

**Impulsinvarianz und Matched-Z.** Impulsinvarianz tastet die analoge Impulsantwort ab. Pole wandern nach `z = e^(s·T)`. Der Frequenzgang ist eine überlagerte (aliasierte) Fassung des analogen ([J. O. Smith][JOS-II]). Die Matched-Z-Transformation bildet Pole und Nullstellen beide so ab ([J. O. Smith][JOS-MZT]). Gunness und Chauhan (AES 2007) verbessern den Betragsgang solcher Filter durch zusätzliche Nullstellen oder verschobene Pole und Nullstellen in geschlossener Form, genannt „MZTi“. Laut Zusammenfassung stimmen Betrag und Phase gut mit dem analogen Ziel überein (Suchtreffer-Auszug, [AES][MZTi]).

**Vicanek: Matched Second Order Digital Filters (2016).** Die Pole kommen aus der Impulsinvarianz, damit die Resonanz nahe Nyquist nicht schmaler wird. Die Zählerkoeffizienten werden so gewählt, dass der Betrag bei tiefen Frequenzen und bei `ω0` zum analogen Vorbild passt. Alles belegt in [Vicanek 2016][Vic-Biquad].

Pole für den Nenner `s² + 2q·ω0·s + ω0²`, mit `q = 1/(2Q)` (Gl. 12):

```
a1 = −2·e^(−q·ω0)·cos(√(1 − q²)·ω0)     für q ≤ 1
a1 = −2·e^(−q·ω0)·cosh(√(q² − 1)·ω0)    für q > 1
a2 = e^(−2q·ω0)
```

Hilfsgrößen (Gl. 26, 27), ausgewertet bei `ω = ω0`:

```
φ1 = sin²(ω0/2)     φ0 = 1 − φ1     φ2 = 4·φ0·φ1
A0 = (1 + a1 + a2)²     A1 = (1 − a1 + a2)²     A2 = −4·a2
B0 = (b0 + b1 + b2)²    B1 = (b0 − b1 + b2)²    B2 = −4·b0·b2
|H|² = (B0·φ0 + B1·φ1 + B2·φ2) / (A0·φ0 + A1·φ1 + A2·φ2)
```

Aus `B0, B1, B2` folgen die Zählerkoeffizienten mit Nullstellen im Einheitskreis (minimalphasig, Gl. 29):

```
W  = ½·(√B0 + √B1)
b0 = ½·(W + √(W² + B2))
b1 = ½·(√B0 − √B1)
b2 = −B2 / (4·b0)
```

*Tiefpass* (Abschnitt 4.1), Vorbild `ω0² / (ω0² + s·ω0/Q + s²)`. Bedingungen: Gain 1 bei DC, Betrag `Q` bei `ω0`, `b2 = 0`.

```
B0 = A0                                (also √B0 = 1 + a1 + a2)
R1 = (A0·φ0 + A1·φ1 + A2·φ2)·Q²
B1 = (R1 − B0·φ0) / φ1
b0 = ½·(√B0 + √B1)
b1 = √B0 − b0
b2 = 0
```

*Hochpass* (4.2), Vorbild `s² / (ω0² + s·ω0/Q + s²)`. Doppelte Nullstelle bei DC, Betrag `Q` bei `ω0`.

```
b0 = √(A0·φ0 + A1·φ1 + A2·φ2)·Q / (4·φ1)
b1 = −2·b0
b2 = b0
```

*Bandpass* (4.3), Vorbild `(s·ω0/Q) / (ω0² + s·ω0/Q + s²)`. Eine Nullstelle bei DC, Maximum und Gain 1 bei `ω0`.

```
R1 = A0·φ0 + A1·φ1 + A2·φ2
R2 = −A0 + A1 + 4·(φ0 − φ1)·A2
B2 = (R1 − R2·φ1) / (4·φ1²)
B1 = R2 + 4·(φ1 − φ0)·B2
b1 = −½·√B1
b0 = ½·(√(B2 + b1²) − b1)
b2 = −b0 − b1
```

*Peaking/Bell* (4.4), Vorbild `(ω0² + s·ω0·√G/Q + s²) / (ω0² + s·ω0/(√G·Q) + s²)`. Das ist derselbe Prototyp wie im [RBJ-Cookbook][RBJ] mit `A = √G`. Bedingungen: Gain 1 bei DC, Betrag `G` bei `ω0`, dort ein Extremum.

```
B0 = A0
R1 = (A0·φ0 + A1·φ1 + A2·φ2)·G²
R2 = (−A0 + A1 + 4·(φ0 − φ1)·A2)·G²
B2 = (R1 − R2·φ1 − B0) / (4·φ1²)
B1 = R2 + B0 + 4·(φ1 − φ0)·B2
dann b0, b1, b2 nach Gl. 29
```

Eigene Rechnung aus Gl. 42 und Gl. 11: Der Nenner des Bell-Prototyps hat die Dämpfung `1/(√G·Q)`. In die Polformel gehört beim Bell deshalb `q = 1/(2·Q·√G)`, nicht `1/(2Q)`. Das Papier sagt das in 4.4 nicht ausdrücklich.

*Einfachere Fassung* (Abschnitt 5). Billiger und unempfindlicher gegen Rundung, dafür etwas ungenauer, aber immer noch besser als bilinear. Abgeglichen wird bei DC und bei Nyquist. `f0` ist die Frequenz geteilt durch Nyquist, also `f0 = ω0/π` (aus Gl. 50 und den Bildunterschriften abgeleitet). Pole wie oben.

```
Tiefpass:  r0 = 1 + a1 + a2
           r1 = (1 − a1 + a2)·f0² / √((1 − f0²)² + f0²/Q²)
           b0 = (r0 + r1)/2     b1 = r0 − b0     b2 = 0

Hochpass:  r1 = (1 − a1 + a2) / √((1 − f0²)² + f0²/Q²)
           b0 = r1/4     b1 = −2·b0     b2 = b0

Bandpass:  r0 = (1 + a1 + a2) / (π·f0·Q)
           r1 = (1 − a1 + a2)·(f0/Q) / √((1 − f0²)² + f0²/Q²)
           b1 = −r1/2     b0 = (r0 − b1)/2     b2 = −b0 − b1
```

Einen vereinfachten Bell gibt es in Abschnitt 5 nicht.

**Vicanek: Matched One-Pole Digital Shelving Filters (2019).** Für Shelf-Filter erster Ordnung (6 dB/Okt). Vorbild `H(s) = (1 + √G·s) / (1 + s/√G)` mit `s = i·f/fc`. `fc` und `f` sind auf Nyquist bezogen, `H(z) = (b0 + b1 z⁻¹)/(1 + a1 z⁻¹)`. Belegt in [Vicanek 2019][Vic-Shelf1].

```
fm = 0,9     φm = 1 − cos(π·fm)
α  = (2/π²)·(1/fm² + 1/(G·fc²)) − 1/φm
β  = (2/π²)·(1/fm² + G/fc²) − 1/φm
a1 = −α / (1 + α + √(1 + 2α))
b  = −β / (1 + β + √(1 + 2β))
b0 = (1 + a1) / (1 + b)
b1 = b·b0
```

Das ist die verbesserte Fassung mit Abgleich bei 0,9·Nyquist (Gl. 12). Mit `fm = 1` und `φm = 2` erhält man die Grundfassung (Gl. 9). Das ergibt ein High-Shelf mit Gain 1 bei DC. Laut Papier passt der Betrag über den ganzen Hörbereich, auch wenn `fc` über Nyquist liegt.

**Vicanek: Matched Two-Pole Digital Shelving Filters (2024, überarbeitet Dezember 2025).** Für Butterworth-Shelf-Filter zweiter Ordnung. Vorbild `H(s) = (1 + √2·g·s + g²s²) / (1 + √2·s/g + s²/g²)` mit `g = G^(1/4)`. Belegt in [Vicanek 2024][Vic-Shelf2], dort auch als Pseudocode. `fc` wieder auf Nyquist bezogen.

```
hNy = (fc⁴ + G) / (fc⁴ + 1/G)
f1  = fc / √(0,160 + 1,543·fc²)        f2 = fc / √(0,947 + 3,806·fc²)
h1  = (fc⁴ + f1⁴·G) / (fc⁴ + f1⁴/G)    h2 = (fc⁴ + f2⁴·G) / (fc⁴ + f2⁴/G)
φ1  = sin²(π·f1/2)                     φ2 = sin²(π·f2/2)

d1  = (h1 − 1)·(1 − φ1)       d2  = (h2 − 1)·(1 − φ2)
c11 = −φ1·d1                  c21 = −φ2·d2
c12 = φ1²·(hNy − h1)          c22 = φ2²·(hNy − h2)

α1 = (c22·d1 − c12·d2) / (c11·c22 − c12·c21)
α2 = (d1 − c11·α1) / c12
β2 = hNy·α2

A2 = ¼·(α1 − α2)      B2 = ¼·(α1 − β2)
V  = ½·(1 + √α2)      W  = ½·(1 + √β2)
a0 = ½·(V + √(V² + A2))

a1 = (1 − V)/a0                  a2 = −¼·A2/a0²
b0 = ½·(W + √(W² + B2))/a0       b1 = (1 − W)/a0       b2 = −¼·B2/(b0·a0²)
```

`b2` wie im Pseudocode der Quelle: `(−0,25·bb2/b0)·inva0·inva0`, wobei dort `b0` schon durch `a0` geteilt ist. Am besten den Pseudocode aus dem PDF übernehmen, nicht meine Kurzfassung. Bei `G = 1` setzt der Pseudocode `G = 1,00001`, um eine Division durch null zu vermeiden. Das Low-Shelf entsteht als High-Shelf mit Gain `1/G`, dessen Zähler mit `G` skaliert wird. Die Abweichung zum Vorbild bleibt laut Papier unter 1 dB bei 20 dB Shelf-Gain. Das Verfahren geht auch für Mittenfrequenzen über Nyquist.

**Bekannte Einschränkungen der Vicanek-Formeln:**

1. Sie gleichen nur den Betrag ab. Die Phase weicht vom analogen Vorbild ab. Flynn und Reiss stellen allgemein fest, dass die geschlossenen IIR-Verfahren die Phase nicht treffen (belegt als Abstract, [AES][Flynn]).
2. Die Wurzeln brauchen doppelte Genauigkeit. Das steht bei Tiefpass und Hochpass ausdrücklich da (belegt, [Vicanek 2016][Vic-Biquad]). In Rust also `f64`.
3. Abschnitt 4 stellt bei Nyquist keine Bedingung. Dort darf die Kurve also abweichen (belegt, ebenda).
4. Die Wurzeln müssen reell sein. Das Shelf-Papier nennt das „a particular challenge“ und wählt die Abgleichpunkte danach (belegt, [Vicanek 2024][Vic-Shelf2]). Für den Bell gibt das 2016er Papier keine solche Garantie. Annahme: Bei Mitte nahe Nyquist mit großem Gain kann `B1` oder `W² + B2` negativ werden. Das muss ein Test über das ganze Parameterfeld zeigen, mit Rückfall auf eine andere Formel.
5. Liegt die Polfrequenz über Nyquist, faltet der Cosinus in der Polformel zurück. Ein Bell über Nyquist geht damit nicht (eigene Rechnung aus Gl. 12, vgl. [J. O. Smith][JOS-II]). Pro-Q erlaubt 30 kHz, bei 44,1 kHz Abtastrate liegt das über Nyquist (22,05 kHz). Dafür braucht man ein anderes Verfahren, siehe Sierra unten.
6. Shelf-Filter gibt es nur in erster Ordnung und als Butterworth zweiter Ordnung, ohne Q-Parameter. Für Shelf mit Q, Notch, All Pass und Tilt fand ich keine Vicanek-Formeln.
7. Jede Neuberechnung kostet `exp`, `cos` und mehrere Wurzeln. Vicanek nennt die Formeln trotzdem tauglich für Modulation nahe der Abtastrate.

**Sierra (2019) und Darabundit/Wedelich (2020).** Sierra bleibt bei der bilinearen Transformation und verbiegt Q, Mittenfrequenz und Gain so, dass ein Bell auch bei Mittenfrequenzen über Nyquist stabil und brauchbar bleibt. Die Bilinear-Konstante wird durch `c = 2·e^(−(ω0/π)²)` ersetzt, die nie negativ wird. Unterhalb der verschobenen Mitte passen Betrag und Phase gut zum Vorbild, darüber ähnelt die Kurve wieder der bilinearen. Das Filter bleibt zweiter Ordnung, minimalphasig und ohne Latenz. Sierras Papier behandelt nur den Bell. Darabundit und Wedelich (AES Engineering Brief 631) verallgemeinern den Ansatz auf Systeme zweiter Ordnung (belegt als Zusammenfassung in der Masterarbeit von [Muranov 2025][Muranov], Abschnitt 2.3. Die Originale habe ich nicht gelesen).

**Betrag und Phase zugleich.**

- Särkkä und Huovilainen (IEEE 2011) rekonstruieren das Signal formal nach Shannon und lösen die Differentialgleichung des analogen Filters numerisch. Ergebnis ist ein diskretes Filter, dessen Frequenzgang auch nahe Nyquist passt. Der Preis ist eine Verzögerung in der Größenordnung von einigen zehn Samples, weit weniger als bei FIR-Entwurf (belegt, [Särkkä/Huovilainen][Sarkka]).
- Flynn und Reiss (AES 2018) stellen ein Verfahren vor, das auch die Phase trifft und im Bass mit viel kürzeren Filtern auskommt als Frequenzabtastung (belegt als Abstract, [AES][Flynn]). Der Volltext ist kostenpflichtig.
- Der offene ZL Equalizer 2 hat neben „Minimum Phase“ die Strukturen „Matched Phase“ (bildet Betrag und Phase des analogen Vorbilds nach) und „Mixed Phase“ (Betrag wie analog, Phase in den Höhen bereinigt). Beide haben Latenz, und das Handbuch warnt davor, in diesen Modi Filterparameter zu automatisieren (belegt, [ZL Equalizer 2][ZL2]).

„Mixed-phase-Kompensation“ heißt praktisch also, dass ein IIR mit richtigem Betrag eine kurze Korrektur mit etwas Latenz dazubekommt. Annahme: Natural Phase ist von dieser Art.

Der alte ZL Equalizer wirbt außerdem mit „64-bit floating-point processing and de-cramping technique“ (belegt, [ZL Equalizer 1][ZL1]). Ein offenes Projekt geht also denselben Weg, den die Empfehlung unten vorschlägt. Welches Verfahren ZL nutzt, steht im Handbuch nicht.

**Direkter Entwurf im Digitalen.** Reiss leitet den parametrischen EQ ohne analogen Prototyp her und zeigt, dass von mehreren Lösungen nur eine durchgehend stabil und minimalphasig ist (belegt, [Reiss 2011][Reiss2011]). Vicanek erwähnt außerdem, man könne `|H|²` nach Gl. 25 an fünf Punkten abgleichen und ein lineares Gleichungssystem lösen. Er verfolgt das nicht weiter (belegt, [Vicanek 2016][Vic-Biquad]). Annahme: Das ist der Weg für Typen ohne fertige Formel (Shelf mit Q, Notch).

### B2. Filterstrukturen für veränderliche Koeffizienten

**Zavalishin, „The Art of VA Filter Design“** (belegt, [Zavalishin 2.1.2][Zav], Spiegel, den der Autor im [KVR-Forum][Zav-KVR] nennt):

- Die „topology-preserving transform“ (TPT) ersetzt jeden analogen Integrator durch einen trapezförmigen und löst die verzögerungsfreie Rückkopplung auf. Zavalishin nennt sie eine Verallgemeinerung von bilinearer Transformation, Zero-Delay-Feedback und Trapezintegration. Sie gibt gute Betrags- und Phasengänge und gutes Verhalten bei veränderlichen Parametern.
- Zur Stabilität: Die Modulation der Grenzfrequenz kann ein zeitkontinuierliches System nicht instabil machen, wenn die Verstärkung der Grenzfrequenz vor den Integratoren sitzt und überall gleich ist. Für das diskrete System muss man das neu beweisen. Mischverstärkungen außerhalb der Rückkopplung, etwa das Gain eines Shelf-Filters, können die Stabilität nie zerstören. Für andere Parameter in der Rückkopplung gibt es kein einfaches Kriterium, und Fälle, in denen Modulation ein Filter instabil macht, kommen in der Praxis vor (Abschnitt „Time-varying stability“).
- TPT ist bilinear. Sie staucht also nahe Nyquist genauso (Abschnitt 3.8 „Cutoff prewarping“).

**Andrew Simper (Cytomic), trapezförmig integriertes SVF** (belegt, [Cytomic SVF][Cyt-SVF], Seiten 6, 18, 23, 28):

```
Setzen:   g  = tan(π·fc/fs)      k = 1/Q
          a1 = 1/(1 + g·(g + k))     a2 = g·a1     a3 = g·a2

Je Sample (v0 = Eingang, ic1eq und ic2eq = Zustände):
          v3 = v0 − ic2eq
          v1 = a1·ic1eq + a2·v3
          v2 = ic2eq + a2·ic1eq + a3·v3
          ic1eq = 2·v1 − ic1eq
          ic2eq = 2·v2 − ic2eq

Ausgänge: low = v2      band = v1      high  = v0 − k·v1 − v2
          notch = v0 − k·v1     peak = v0 − k·v1 − 2·v2     all = v0 − 2·k·v1
```

Bell, Low-Shelf und High-Shelf entstehen als Mischung `m0·v0 + m1·v1 + m2·v2`, mit `A = 10^(dB/40)`:

| Typ | g | k | m0 | m1 | m2 |
|---|---|---|---|---|---|
| Bell | tan(π·fc/fs) | 1/(Q·A) | 1 | k·(A² − 1) | 0 |
| Low-Shelf | tan(π·fc/fs)/√A | 1/Q | 1 | k·(A − 1) | A² − 1 |
| High-Shelf | tan(π·fc/fs)·√A | 1/Q | A² | k·(1 − A)·A | 1 − A² |

Simper schreibt dazu: Der Bell entsteht, indem man den Bandpass-Ausgang zum Eingang addiert. Die Shelf-Filter verschieben die Grenzfrequenz um `√A`, damit der Punkt mit dem halben Shelf-Gain an seiner Frequenz bleibt. Die Koeffizienten bleiben klein und beschränkt, wenn die Grenzfrequenz gegen null geht. Eine zweite Fassung rechnet die Koeffizienten über `sin` statt `tan` und ist bei tiefen Frequenzen etwas genauer, was bei begrenzter Rechengenauigkeit zählt (belegt, [Cytomic Sin-Fassung][Cyt-Sin]. Die Formeln dort waren im PDF-Text nicht lesbar).

Eigene Beobachtung an den Formeln: Ändert sich beim Bell nur das Gain, bleibt `g` gleich. Neu zu rechnen sind `k`, `a1`, `a2`, `a3` und `m1`, also eine Division und ein paar Multiplikationen, kein `tan`.

**Wishnick, „Time-Varying Filters for Musical Applications“ (DAFx 2014)** (belegt, [Wishnick][Wishnick]):

- Das SVF mit trapezförmigen Integratoren in TDF-II-Form bleibt stabil, wenn sich die Parameter in jedem Sample ändern. Wishnick beweist das zum ersten Mal.
- Direct Form II, Lattice und normalisierte Leiter sind bei wechselnden Koeffizienten nicht unbedingt stabil. Die gekoppelte Form (Gold und Rader) ist es.
- Koeffizienten des SVF zu interpolieren ergibt sinnvolle Zwischenkurven. Bei TDF-II-Koeffizienten sind die Zwischenkurven weniger sinnvoll.
- Das Papier leitet her, wie man gängige EQ-Kurven und jede beliebige Übertragungsfunktion in z mit dem SVF nachbildet.
- Im Hörtest schnitt das SVF gut ab, ein stabilisiertes TDF-II im Mittel noch etwas besser. Am schlechtesten war das SVF, wenn Gain oder Resonanz eines Bells sprangen. Hörbar sind vor allem Sprünge in den Mischkoeffizienten für Hochpass, Bandpass und Tiefpass, die die Nullstellen setzen. Wishnick rät, diese Koeffizienten zu glätten. Der Einschwingvorgang aus geänderten Polen klang dagegen angenehm.
- Den Einschwingvorgang ganz zu unterdrücken (Ausgänge umschalten) ist für Musik nicht erwünscht.

Der ZL Equalizer 2 schreibt in seinem Handbuch dasselbe in Kurzform: „Minimum Phase“ sei die klassische digitale Struktur und nicht geeignet für heftige Automation, „State Variable“ sei stabil und dafür geeignet (belegt, [ZL Equalizer 2][ZL2]).

**Direktformen und Rauschen bei tiefen Frequenzen:**

- Biquads sind bei tiefen Frequenzen empfindlich gegen Quantisierung, vor allem über die Rückkopplungskoeffizienten und die Zustandsspeicher. Die Auflösung der Koeffizienten ist bei hohen Frequenzen gut und bei tiefen schlecht. Für Gleitkomma gilt Transposed Direct Form II als beste Direktform, für Festkomma Direct Form I. Das SVF hat sehr gutes Verhalten bei tiefen Frequenzen (belegt, [EarLevel][Earlevel-Biquad]).
- Bei TDF-II stehen die Nullstellen in der Rechenfolge vor den Polen und dämpfen, bevor die Pole stark verstärken ([J. O. Smith][JOS-TDF2]).
- Eine Untersuchung am LIGO zeigt für Direct Form II mit Gleitkomma: Das Rauschen hängt vom Signal ab. Bei Polen nahe 1 Hz und Signalen mit viel Tiefenanteil werden die inneren Werte sehr groß, und das Rauschen steigt um Größenordnungen. Eine Zustandsraumform („Biquad Form“) vermeidet große innere Werte und verbessert das Rauschen für wenig Mehraufwand um viele Größenordnungen (belegt, [LIGO][LIGO]).
- Annahme: In `f64` liegt das Rauschen aller Direktformen für normale EQ-Einstellungen weit unter dem Hörbaren. Eng wird es bei sehr tiefen Frequenzen, hohem Q und hohen Abtastraten. Eine Messung dazu in `f64` für Audio habe ich nicht gefunden. Das SVF ist die sichere Wahl, weil es beide Fragen (Stabilität bei Modulation, Rauschen im Bass) zugleich erledigt.

### B3. Dynamischer EQ

**Gängiger Aufbau.** Ein dynamischer EQ gibt einem EQ-Band die Regelgrößen eines Kompressors: Schwelle, Attack, Release und einen Zielwert für das Gain. Das Band ändert sein Gain abhängig vom Pegel. Wise beschrieb das als „General Dynamic Parametric Equalizer“ mit vier Größen je Band: Gain, Threshold, Attack, Release (belegt, [Välimäki/Reiss 2016][VR2016], Abschnitt 5.4).

So dokumentiert es der offene ZL Equalizer 2 (belegt, [ZL Equalizer 2][ZL2]):

1. Das Auslösesignal ist das eigene Signal oder die externe Sidechain.
2. Ein Sidechain-Filter grenzt den Frequenzbereich ein. Typ Bandpass, Tiefpass oder Hochpass. Frequenz und Q lassen sich an das Band koppeln oder frei setzen.
3. Ein Pegeldetektor mit einstellbarer RMS-Länge und Glättung bildet die Hüllkurve. Optional Lookahead.
4. Liegt der Pegel über der Schwelle, fährt das Filter mit der Attack-Zeit zum Ziel-Gain. Fällt er darunter, fährt es mit der Release-Zeit zum Grund-Gain zurück. Ein Knee macht den Übergang weich.
5. Eine Lernfunktion setzt Schwelle und Knee laufend selbst, entsprechend dem Auto-Threshold.

FabFilter beschreibt für Pro-Q nur Punkt 2: Auslösen auf einer bandbegrenzten Fassung des Eingangs ([Dynamic EQ][H-Dyn]).

**Probleme:**

- Ändert sich das Gain eines Bells, ändern sich seine Koeffizienten. Rechnet man sie nur einmal je Block, hört man Stufen (Zipper). Rechnet man sie je Sample, kostet das Zeit. ZL nennt genau diesen Tausch: Die Einstellung „High Quality“ passt den Filterzustand je Sample an, glättet die Dynamik und verringert Artefakte, erhöht aber die Rechenzeit deutlich. Ohne sie beeinflusst die Puffergröße die Dynamik und die Automation leicht (belegt, [ZL Equalizer 2][ZL2], [ZL Equalizer 1][ZL1]).
- Direktformen können bei schnellen Koeffizientenwechseln instabil werden oder knacken (B2).

**Lösungen:**

*a) SVF mit Gain-Update je Sample.* Das SVF bleibt stabil (Wishnick), und beim Bell kostet ein neues Gain nur eine Division (eigene Beobachtung, siehe B2). Die Mischkoeffizienten glätten, weil ihre Sprünge hörbar sind (Wishnick).

*b) Parallelstruktur: Signal plus g·Bandpass.* Lässt man die Pole fest (`k = 1/Q`, unabhängig vom Gain) und mischt nur den Bandpass zu, liegt das Gain außerhalb der Rekursion:

```
y = x + m1·band        mit m1 = k·(G − 1)
H(s) = (s² + k·G·s + 1) / (s² + k·s + 1)        Gain in der Mitte = G
```

(eigene Rechnung aus den SVF-Gleichungen in [Cytomic SVF][Cyt-SVF].) Es gibt dann je Sample nur eine Multiplikation und keine Koeffizientenrechnung. Die Stabilität hängt nicht vom Gain ab, weil ein Mischfaktor außerhalb der Rückkopplung sie nicht zerstören kann ([Zavalishin][Zav]). Dafür sind Anheben und Absenken nicht mehr spiegelbildlich. Beim Absenken wird die Kerbe mit sinkendem `G` schmaler, bei `G = 0` ist es ein Notch (eigene Rechnung: Die Nullstellen-Dämpfung `k·G` geht gegen null). Der spiegelbildliche Bell von Simper setzt deshalb `k = 1/(Q·A)` und ändert damit doch die Pole. ZL bietet eine Struktur „Parallel“ an, die „gentle Shelf and Peak filters in parallel“ rechnet, „for efficient and natural dynamic processing“ (belegt, [ZL Equalizer 2][ZL2]).

*c) Regalia-Mitra.* Regalia und Mitra schlugen 1987 eine Struktur für Shelf- und Bell-Filter vor, die auf einem Allpass beruht ([Välimäki/Reiss 2016][VR2016], Quelle 24 dort). Die Form ist

```
H(z) = ½·(1 + A(z)) + (K/2)·(1 − A(z))  =  1 + (K − 1)·½·(1 − A(z))
```

`A(z)` ist ein Allpass, der Mittenfrequenz und Bandbreite trägt, `K` ist das Gain. `½·(1 − A)` ist ein Bandpass mit Gain 1, `½·(1 + A)` der Notch dazu. Das Gain steht außerhalb des Allpasses. Ändert man nur `K`, bleiben die Allpass-Koeffizienten gleich. Ein US-Patent beschreibt genau das als Kern der „Mitra-Regalia realization“: `A(z)` hängt nicht vom Gain ab, und für ein neues Gain rechnet man nur zwei Mischfaktoren neu (Suchtreffer-Auszug, [US 8284955][Patent-RM]. Das Patent schreibt die Formel mit anderem Vorzeichen des Allpasses). Die Umformung rechts ist eigene Rechnung. Sie zeigt, dass Regalia-Mitra und die Parallelstruktur aus b) dasselbe sind, mit derselben Unsymmetrie beim Absenken. Das Originalpapier (IEEE) habe ich nicht gelesen.

*Was FabFilter tut,* ist nicht veröffentlicht. FabFilter sagt nur, dynamische Bänder behielten „perfect analog matching“ ([Dynamic EQ][H-Dyn]).

### B4. Hohe Flankensteilheit

**Butterworth-Kaskade.** Ein Butterworth-Filter der Ordnung `n` hat seine Pole gleichmäßig auf einem Kreis, im Winkelabstand `π/n`. Man baut es aus Biquads gleicher Grenzfrequenz mit je eigenem Q, `Q = 1/(2·cos θ)` mit dem Polwinkel `θ`. Bei ungerader Ordnung kommt ein Filter erster Ordnung dazu. Zwei gleiche Butterworth-Biquads hintereinander ergeben kein Butterworth vierter Ordnung, sondern −6 dB an der Grenzfrequenz, also Linkwitz-Riley (belegt, [EarLevel][Earlevel-Cascade], dort die Werte 0,7071 für n = 2, 1,0 für n = 3 sowie 0,5412 und 1,3066 für n = 4).

Q-Werte der Biquads, berechnet nach dieser Formel (eigene Rechnung). Polwinkel bei gerader Ordnung `θk = (2k − 1)·π/(2n)`, bei ungerader Ordnung `θk = k·π/n`:

| Flanke | Ordnung | Aufbau |
|---|---|---|
| 6 dB/Okt | 1 | ein Filter erster Ordnung, kein Q |
| 12 dB/Okt | 2 | 0,7071 |
| 18 dB/Okt | 3 | erste Ordnung + 1,0000 |
| 24 dB/Okt | 4 | 0,5412 · 1,3066 |
| 30 dB/Okt | 5 | erste Ordnung + 0,6180 · 1,6180 |
| 36 dB/Okt | 6 | 0,5176 · 0,7071 · 1,9319 |
| 48 dB/Okt | 8 | 0,5098 · 0,6013 · 0,9000 · 2,5629 |
| 72 dB/Okt | 12 | 0,5043 · 0,5412 · 0,6302 · 0,8213 · 1,3066 · 3,8306 |
| 96 dB/Okt | 16 | 0,5024 · 0,5225 · 0,5669 · 0,6468 · 0,7882 · 1,0607 · 1,7224 · 5,1011 |

Gegenprobe mit der Quelle: n = 3 hat den Polwinkel π/3 und damit Q 1,0. Für n = 5 ergeben sich `1/(2·cos 36°) = 0,6180` und `1/(2·cos 72°) = 1,6180`.

**Q bei Cut-Filtern.** Im Prototyp `H(s) = 1/(s² + s/Q + 1)` ist Q die Überhöhung an der Grenzfrequenz, `|H(iω0)| = Q` ([RBJ-Cookbook][RBJ], [Vicanek 2016][Vic-Biquad]). Mit `Q = 0,7071` ist die Kurve maximal flach. Wie man ein Benutzer-Q auf eine Kaskade höherer Ordnung verteilt, ist nicht festgelegt. EarLevel schreibt, das Verhalten von Q in Filtern höherer Ordnung sei nicht genau definiert ([EarLevel][Earlevel-Cascade]). Annahme für OSYNTH: Das Benutzer-Q skaliert nur das Q des Biquads mit dem höchsten Q, sodass Q 1 genau Butterworth ergibt. Das deckt sich mit der Pro-Q-Umrechnung aus A1.

**Filter erster Ordnung** haben kein Q. Pro-Q sperrt den Q-Regler bei 6 dB/Okt ([Band controls][H-Band]).

**Steile Bell- und Shelf-Filter.** Pro-Q bietet Flanken für alle Typen. Öffentliche Grundlagen dafür: Orfanidis, „High-Order Digital Parametric Equalizer Design“ (JAES 2005), auf Basis von Butterworth, Tschebyscheff und elliptischen Filtern, und Holters und Zölzer mit Butterworth-Shelf-Filtern höherer Ordnung (belegt als Verweis in [Välimäki/Reiss 2016][VR2016]. Die Papiere selbst habe ich nicht gelesen).

**Zwischenflanken und Brickwall.** Für stufenlose Flanken fand ich kein öffentliches Verfahren (nicht belegbar). Brickwall ist laut Forum ein elliptisches Filter sehr hoher Ordnung (Suchtreffer-Auszug, [FabFilter-Forum][Forum-Brick]).

### B5. Analyzer

- **FFT-Größe.** Pro-Q bietet 1024, 2048, 4096 und 8192 Punkte. Mehr Punkte heißt mehr Genauigkeit im Bass, aber langsamere Reaktion ([Spectrum analyzer][H-Ana]). Eigene Rechnung: Bei 48 kHz liegen die Bins bei 8192 Punkten 5,9 Hz auseinander, bei 1024 Punkten 46,9 Hz. Zwischen 20 und 100 Hz gibt es bei 1024 Punkten also nur ein oder zwei Bins.
- **Fenster.** Das Hann-Fenster hat die erste Nebenkeule bei −31,5 dB, und die Nebenkeulen fallen mit etwa 18 dB/Okt ([J. O. Smith, Hann][JOS-Hann]). Die Blackman-Harris-Familie nimmt weitere Cosinus-Terme dazu ([J. O. Smith, Blackman-Harris][JOS-BH]). Annahme: Das bringt tiefere Nebenkeulen bei breiterer Hauptkeule. Für einen Analyzer mit 90 oder 120 dB Bereich reicht Hann nicht sauber, dort ist ein Blackman-Harris mit vier Termen angebracht. Dessen genaue Dämpfung habe ich nicht nachgeschlagen.
- **Überlappung.** Hann und Hamming überlappen sich bei 50 % zu einer Konstanten, die Blackman-Familie bei 2/3, ein Blackman-Harris mit L Termen bei Sprungweite etwa M/L ([J. O. Smith, COLA][JOS-COLA]). Für eine reine Anzeige ist diese Bedingung nicht zwingend (Annahme). Die Überlappung setzt dann nur, wie oft ein neues Spektrum kommt. Voxengo SPAN lässt Blockgröße und Überlappung in Prozent einstellen ([SPAN-Handbuch][SPAN]).
- **Zeitliche Glättung.** Pro-Q hat „Speed“ als Abfallgeschwindigkeit und „Freeze“ als Maximum-Halten ([Spectrum analyzer][H-Ana]). ZL hat eine wählbare „decay speed“ ([ZL Equalizer 2][ZL2]). Zahlenwerte in dB/s nennt keine der Quellen (nicht belegbar). Annahme: Sofort ansteigen, dann linear in dB fallen, mit Stufen irgendwo zwischen etwa 10 und 60 dB/s. Am Gerät nach Gehör und Auge einstellen.
- **Glättung über die Frequenz.** ZL bietet eine wählbare „frequency smoothing width“ ([ZL Equalizer 2][ZL2]). SPAN glättet in Oktavbruchteilen (Suchtreffer-Auszug aus den Änderungslisten, [SPAN-Handbuch][SPAN]). Annahme: Terzglättung als ruhige Ansicht, 1/6 oder 1/12 Oktave als genaue.
- **Tilt.** Pro-Q neigt das gemessene Spektrum um 1 kHz, Standard 4,5 dB/Okt ([Spectrum analyzer][H-Ana]). SPAN nutzt als Standard ebenfalls 4,5 dB/Okt ([SPAN-Handbuch][SPAN]). ZL hat 4,5 dB/Okt als Standardwert, „which represents perceived loudness better“, und nimmt für „Flat“ beim Abgleich eine Linie von −4,5 dB/Okt ([ZL Equalizer 2][ZL2], [ZL Equalizer 1][ZL1]). Eigene Rechnung: Anzeige-Pegel = gemessener Pegel + Tilt · log2(f / 1 kHz).
- **Log-Achse.** Annahme: Je Bildpunkt die Frequenz bestimmen. Im Bass, wo ein Bin viele Bildpunkte überdeckt, zwischen den Bins in dB glatt interpolieren (kubisch). In den Höhen, wo viele Bins auf einen Bildpunkt fallen, das Maximum oder den Leistungsmittelwert nehmen. Eine Quelle, die das für Pro-Q beschreibt, gibt es nicht.
- **Sidechain-Spektrum.** Derselbe Analyzer, mit dem Sidechain-Signal gespeist. Pro-Q und ZL zeigen es als dritte Kurve neben Pre und Post ([Spectrum analyzer][H-Ana], [ZL Equalizer 2][ZL2]).
- **Mittelung für EQ Match.** Welch-Verfahren: Leistungsspektren überlappender Fenster mitteln ([J. O. Smith, Welch][JOS-Welch]).

### B6. Parameterglättung und Denormals

**Glättung:**

- JUCE bietet dafür `SmoothedValue` mit linearer oder multiplikativer Rampe zum Zielwert, „to avoid audio glitches“ (belegt, [JUCE][JUCE-Smooth]).
- Parameter glätten oder Koeffizienten interpolieren? Beim SVF ergeben interpolierte Koeffizienten sinnvolle Zwischenkurven, bei TDF-II weniger (belegt, [Wishnick][Wishnick]). Annahme: Benutzerparameter mit einem Einpol-Filter oder einer Rampe glätten (Frequenz logarithmisch, Gain in dB), daraus in festen kurzen Abständen (8 bis 32 Samples) Koeffizienten rechnen und im SVF dazwischen linear interpolieren.
- Die Mischkoeffizienten des SVF immer glätten, ihre Sprünge sind die hörbaren (belegt, [Wishnick][Wishnick]).
- FabFilter nennt „Smart Parameter Interpolation“ und „sample-accurate automation“, ohne Details ([Produktseite][Produkt]).

**Denormals:**

- Rechnen mit subnormalen Zahlen kann je nach Prozessor stark bremsen. In Audio-Anwendungen sind solche Werte unhörbar. Üblich ist, sie auf null zu setzen oder ein extrem leises Rauschen oder einen Gleichanteil beizumischen (belegt, [Wikipedia: Subnormal number][Wiki-Sub]).
- x86: Die Flags FTZ (Flush-to-zero) und DAZ (Denormals-are-zero) im Register MXCSR. AArch64: das FZ-Bit (Bit 24) im Register FPCR (belegt, [Wikipedia: Subnormal number][Wiki-Sub]).
- Rust: `_mm_setcsr` und `_MM_SET_FLUSH_ZERO_MODE` sind seit Rust 1.75 als veraltet markiert. Die Dokumentation sagt, das Ändern der Flags für Maskierung, Rundung oder Denormals-are-zero sei sofort undefiniertes Verhalten, weil der Compiler den Standardzustand annimmt. Empfohlen wird Inline-Assembler (belegt, [Rust-Dokumentation][Rust-setcsr]).
- Das Crate `no_denormals` setzt auf x86 FTZ und DAZ und auf AArch64 das FZ-Bit, jeweils für die Dauer eines Closures, und stellt den alten Zustand wieder her. Es weist selbst auf das undefinierte Verhalten laut Rust-Dokumentation hin (belegt, [no_denormals][NoDen]).
- Annahme: Für OSYNTH die Flags einmal am Anfang des Audio-Callbacks setzen (über Inline-Assembler oder das Crate) und am Ende zurücksetzen. Zusätzlich in den Filterzuständen nichts voraussetzen. Wer das Risiko aus der Rust-Dokumentation nicht tragen will, mischt stattdessen einen winzigen Gleichanteil in die Zustände.

### B7. Lineare Phase (Ausblick)

- Frequenzabtastung: den gewünschten Frequenzgang gleichmäßig abtasten und per inverser DFT die Impulsantwort holen. Zwischen den Abtastpunkten weicht die Kurve ab, und bei zu grober Abtastung faltet die Impulsantwort zeitlich zurück. Das Ergebnis immer mit einer stark aufgefüllten FFT prüfen (belegt, [J. O. Smith, Frequency Sampling][JOS-FS]).
- Fenstermethode: die ideale, unendlich lange Impulsantwort kürzen und mit einem Fenster ausblenden statt hart abzuschneiden (belegt, [J. O. Smith, Window Method][JOS-Win]).
- Latenz und Pre-Ringing: Eine symmetrische Impulsantwort verzögert um ihre halbe Länge und klingt vor dem Ereignis an. FabFilter nennt 3072 bis 66560 Samples Latenz bei 44,1 kHz und warnt, hohe Auflösung könne Transienten durch Pre-Ringing weicher machen ([Processing mode][H-Proc]).
- Der Betragsgang für die FIR-Berechnung sollte der des analogen Vorbilds sein, nicht der des gestauchten IIR (Annahme).
- Dynamische Bänder gehen bei Pro-Q in Linear Phase nur bis „High“ ([Dynamic EQ][H-Dyn]). Annahme: Bei langen Filtern reagiert die Regelung zu träge.

---

## Empfehlung für die Basis

Alles in diesem Abschnitt ist Vorschlag (Annahme), gestützt auf die genannten Quellen.

**1. Struktur: trapezförmig integriertes SVF in `f64` für jedes Band.**
Es bleibt stabil, wenn sich Parameter in jedem Sample ändern ([Wishnick][Wishnick]). Es verhält sich im Bass gut ([EarLevel][Earlevel-Biquad]). Interpolierte Koeffizienten ergeben sinnvolle Zwischenkurven ([Wishnick][Wishnick]). Und es gibt fertige, einfache Formeln für Bell, beide Shelf-Typen, Cut, Notch, Bandpass und Allpass ([Cytomic SVF][Cyt-SVF]). Dynamik und Automation brauchen genau diese Eigenschaften. Eine Direktform würde uns zwingen, Stabilität und Knackfreiheit nachträglich zu erkämpfen. Der ZL Equalizer rät für seine Biquad-Struktur ausdrücklich von heftiger Automation ab ([ZL Equalizer 2][ZL2]).

**2. Formeln in zwei Stufen.**
Stufe 1: die Cytomic-Koeffizienten wie in B2. Das ist bilinear und staucht nahe Nyquist, ist aber sofort richtig, stabil und schnell. Damit steht der EQ mit allen Bändern, Dynamik und Analyzer.
Stufe 2: angepasste Kurven nach Vicanek. Bell, Tiefpass, Hochpass und Bandpass aus [Vicanek 2016][Vic-Biquad], Shelf erster Ordnung aus [Vicanek 2019][Vic-Shelf1], Butterworth-Shelf zweiter Ordnung aus [Vicanek 2024][Vic-Shelf2]. Die so berechnete Übertragungsfunktion wird nach Wishnicks Abbildung „beliebige Übertragungsfunktion in z auf das SVF“ in der SVF-Struktur gerechnet ([Wishnick][Wishnick]), damit die Vorteile aus Punkt 1 bleiben. Diese Verbindung muss ein Prototyp erst bestätigen: Geht die Abbildung für alle Pollagen, die Vicaneks Formeln liefern? Bleiben alle Wurzeln reell? Rückfall je Band auf Stufe 1.
Warum Vicanek und nicht Orfanidis: geschlossene Formeln für alle Grundtypen statt nur für den Bell, keine Bedingung „Mitte eine halbe Bandbreite unter Nyquist“, und der Autor hat sie für schnelle Neuberechnung ausgelegt. Für Mittenfrequenzen über Nyquist und für Shelf mit Q bleibt eine Lücke. Dort Stufe 1 behalten oder später Sierra/Darabundit ([Muranov][Muranov]) oder einen Fünf-Punkte-Abgleich nach Vicaneks Gl. 25 prüfen.
Oversampling als Gegenmittel empfehle ich nicht für die Basis. Es kostet dauerhaft Rechenzeit und bringt eigene Filter mit ([Vicanek 2016][Vic-Biquad]).

**3. Dynamische Bänder.**
- Auslösesignal: eigenes Signal oder externe Sidechain, je Band wählbar. Beide werden gleich gefiltert, wie in Pro-Q 4 ([Dynamic EQ][H-Dyn]).
- Detektorfilter: ein SVF-Bandpass auf Frequenz und Q des Bandes, bei Shelf-Bändern ein Tief- oder Hochpass an der Shelf-Frequenz. Das entspricht „Band“. „Free“ ist ein Hochpass plus Tiefpass mit eigenen Grenzen ([Dynamic EQ][H-Dyn], [ZL Equalizer 2][ZL2]).
- Hüllkurve mit Attack und Release, weiches Knee, Ziel-Gain zwischen Gain und Gain + Range.
- Stellglied: das SVF des Bandes selbst, Gain je Sample neu. Beim Bell kostet das eine Division (B2). Die Mischkoeffizienten glätten ([Wishnick][Wishnick]).
- Die Parallelstruktur „Signal + g·Bandpass“ als Sparvariante vormerken. Sie ist billiger, aber beim Absenken nicht spiegelbildlich (B3). Für ein Gegenstück zu Pro-Q zählt die symmetrische Kurve mehr.
- Auto-Threshold: FabFilters Regel ist nicht öffentlich. Als Ersatz die Schwelle aus einem langsam gemittelten Pegel des Auslösesignals ableiten, wie es ZL mit „Dynamic Learning“ tut ([ZL Equalizer 2][ZL2]). Die Abstimmung ist Hörarbeit.

**4. Flanken.** Butterworth-Kaskaden mit den Q-Werten aus B4, 6 dB/Okt als Filter erster Ordnung. Benutzer-Q skaliert das Q des schärfsten Biquads, Q 1 = Butterworth. Zwischenflanken und Brickwall später.

**5. Analyzer.** FFT mit 2048 bis 8192 Punkten, Fenster mit tiefen Nebenkeulen, hohe Überlappung für flüssige Anzeige, sofortiger Anstieg und einstellbarer Abfall, Tilt 4,5 dB/Okt um 1 kHz als Standard, Bereich 60/90/120 dB, drei Quellen Pre, Post und Sidechain ([Spectrum analyzer][H-Ana]). Die Sidechain-Kurve nur als Umriss zeichnen, damit sie das eigene Spektrum nicht verdeckt.

**6. Rahmen.** Alles in `f64`. Parameter glätten, Koeffizienten in kurzen festen Abständen rechnen und dazwischen interpolieren. Denormals über FTZ/DAZ beziehungsweise FPCR abstellen und das Risiko aus der Rust-Dokumentation bewusst entscheiden ([Rust-Dokumentation][Rust-setcsr]).

## Was nicht belegbar war

- Q-Bereich 0,025 bis 40 und die Liste der festen Flankenstufen. Beides steht in keiner der gelesenen FabFilter-Seiten.
- Latenz von Natural Phase in Samples.
- Wertebereich von Gain Scale in Pro-Q 4.
- Zahlenwerte der Analyzer-Geschwindigkeiten.
- Detektor, Zeitkonstanten, Knee und Auto-Threshold-Regel der dynamischen Bänder.
- Verfahren hinter Natural Phase, Zwischenflanken, Kollisionsanzeige, Gain-Q-Interaction und den Character-Modi.
- Das FabFilter-Forum sperrt automatische Abrufe. Die drei Forenaussagen (Q-Umrechnung, Brickwall, Latenz) kenne ich nur als Suchtreffer-Auszug.
- Nicht im Volltext gelesen: Orfanidis 1997 und 2005, Massberg 2011, Sierra 2019, Darabundit/Wedelich 2020, Gunness/Chauhan 2007, Flynn/Reiss 2018, Regalia/Mitra 1987. Ihre Inhalte stammen aus frei zugänglichen Zusammenfassungen, die jeweils an der Stelle genannt sind.

## Quellen

FabFilter:

- Pro-Q 4 Handbuch, About: https://www.fabfilter.com/help/pro-q/intro/fabfilterproq
- Overview: https://www.fabfilter.com/help/pro-q/using/overview
- Knobs: https://www.fabfilter.com/help/pro-q/using/knobs
- Display and workflow: https://www.fabfilter.com/help/pro-q/using/eqdisplay
- EQ Sketch: https://www.fabfilter.com/help/pro-q/using/eq-sketch
- Band controls: https://www.fabfilter.com/help/pro-q/using/bandcontrols
- Dynamic EQ: https://www.fabfilter.com/help/pro-q/using/dynamic-eq
- Spectral dynamics: https://www.fabfilter.com/help/pro-q/using/spectral-dynamics
- Instance list: https://www.fabfilter.com/help/pro-q/using/instance-list
- Solo: https://www.fabfilter.com/help/pro-q/using/solo
- Piano display: https://www.fabfilter.com/help/pro-q/using/pianodisplay
- Stereo options: https://www.fabfilter.com/help/pro-q/using/stereo
- Processing mode: https://www.fabfilter.com/help/pro-q/using/processingmode
- Character mode: https://www.fabfilter.com/help/pro-q/using/character-mode
- Spectrum analyzer: https://www.fabfilter.com/help/pro-q/using/analyzer
- EQ Match: https://www.fabfilter.com/help/pro-q/using/eqmatch
- Spectrum Grab: https://www.fabfilter.com/help/pro-q/using/spectrumgrab
- Output options: https://www.fabfilter.com/help/pro-q/using/output
- External side chaining: https://www.fabfilter.com/help/pro-q/support/externalsidechaining
- Upgrading: https://www.fabfilter.com/help/pro-q/support/upgrading
- Pro-Q 4 Handbuch als PDF: https://www.fabfilter.com/downloads/pdf/help/ffproq4-manual.pdf
- Pro-Q 3 Handbuch als PDF: https://www.fabfilter.com/downloads/pdf/help/ffproq3-manual.pdf
- Produktseite Pro-Q 4: https://www.fabfilter.com/products/pro-q-4-equalizer-plug-in
- Forum, Q-Umrechnung (nur Auszug): https://prod.fabfilter.com/forum/topic/7700/what-are-the-fabfilter-equivalent-q-bandwidth-settings
- Forum, Brickwall (nur Auszug): https://prod.fabfilter.com/forum/topic/5941/pro-q3-brickwall-filter-slope
- Forum, Latenz (nur Auszug): https://www.fabfilter.com/forum/topic/7873

Tests:

- Sound On Sound, FabFilter Pro-Q 4 (Sam Inglis, Februar 2025): https://www.soundonsound.com/reviews/fabfilter-pro-q-4

Filterentwurf:

- Vicanek, Matched Second Order Digital Filters (2016): https://www.vicanek.de/articles/BiquadFits.pdf
- Vicanek, Matched One-Pole Digital Shelving Filters (2019): https://www.vicanek.de/articles/ShelvingFits.pdf
- Vicanek, Matched Two-Pole Digital Shelving Filters (2024/2025): https://www.vicanek.de/articles/2poleShelvingFits.pdf
- Bristow-Johnson, Audio EQ Cookbook (W3C): https://www.w3.org/TR/audio-eq-cookbook/
- Orfanidis, Digital Parametric Equalizer Design with Prescribed Nyquist-Frequency Gain (AES, kostenpflichtig): https://aes.org/publications/elibrary-page/?id=7418
- Massberg, Digital Low-Pass Filter Design with Analog-Matched Magnitude Response (AES, kostenpflichtig): https://aes2.org/publications/elibrary-page/?id=16077
- DSPRelated, Strang zu Massberg erster Ordnung (nur Auszug): https://dsprelated.com/thread/6575/problem-with-1st-order-massberg-lpf
- Muranov, Analysis and Design of Digital Parametric Filters Without Frequency Warping (Masterarbeit UC San Diego, 2025): https://escholarship.org/uc/item/04z7p1h7
- Gunness/Chauhan, Optimizing the Magnitude Response of Matched Z-Transform Filters („MZTi“) (AES 2007, nur Auszug): https://www.aes.org/e-lib/browse.cfm?elib=14198
- Flynn/Reiss, Improving the Frequency Response Magnitude and Phase of Analogue-Matched Digital Filters (AES 2018, Abstract): https://www.aes.org/e-lib/browse.cfm?elib=19412
- Särkkä/Huovilainen, Accurate Discretization of Analog Audio Filters with Application to Parametric Equalizer Design (IEEE 2011): https://users.aalto.fi/~ssarkka/pub/eq-article.pdf
- Reiss, Design of Audio Parametric Equalizer Filters Directly in the Digital Domain (IEEE 2011): https://joshreiss.github.io/documents/2011/Reiss-2011-TASLP-ParametricEqualisers.pdf
- Välimäki/Reiss, All About Audio Equalization: Solutions and Frontiers (Applied Sciences 2016): https://www.mdpi.com/2076-3417/6/5/129
- J. O. Smith, Impulse Invariant Method: https://ccrma.stanford.edu/~jos/pasp/Impulse_Invariant_Method.html
- J. O. Smith, Matched Z Transformation: https://ccrma.stanford.edu/~jos/pasp/Matched_Z_Transformation.html

Strukturen:

- Zavalishin, The Art of VA Filter Design, rev. 2.1.2: https://www.discodsp.net/VAFilterDesign_2.1.2.pdf
- KVR-Forum, Beitrag des Autors mit dem Verweis auf diesen Spiegel: https://www.kvraudio.com/forum/viewtopic.php?p=8142520
- Simper (Cytomic), Linear Trapezoidal Integrated SVF: https://cytomic.com/files/dsp/SvfLinearTrapOptimised2.pdf
- Simper (Cytomic), Sin-Fassung: https://cytomic.com/files/dsp/SvfLinearTrapezoidalSin.pdf
- Cytomic, Übersicht der technischen Papiere: https://cytomic.com/technical-papers/
- Wishnick, Time-Varying Filters for Musical Applications (DAFx 2014): https://www.dafx14.fau.de/papers/dafx14_aaron_wishnick_time_varying_filters_for_.pdf
- EarLevel, Biquads: https://www.earlevel.com/main/2003/02/28/biquads/
- EarLevel, Cascading filters: https://www.earlevel.com/main/2016/09/29/cascading-filters/
- J. O. Smith, Numerical Robustness of TDF-II: https://ccrma.stanford.edu/~jos/filters/Numerical_Robustness_TDF_II.html
- Evans (LIGO), Digital Filter Noise: https://dcc-lho.ligo.org/public/0006/G0900928/001/G0900928-v1.pdf
- US-Patent 8284955, System and method for digital signal processing (nur Auszug): https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/8284955

Dynamischer EQ, Analyzer, Rahmen:

- ZL Equalizer 2, Handbuch: https://zl-audio.github.io/plugins/zlequalizer2/manual
- ZL Equalizer (alt), Handbuch: https://zl-audio.github.io/plugins/zlequalizer/manual
- Voxengo SPAN, Handbuch: https://www.voxengo.com/files/userguides/VoxengoSPAN_en.pdf
- J. O. Smith, Hann window: https://ccrma.stanford.edu/~jos/sasp/Hann_Hanning_Raised_Cosine.html
- J. O. Smith, Blackman-Harris Window Family: https://ccrma.stanford.edu/~jos/sasp/Blackman_Harris_Window_Family.html
- J. O. Smith, COLA Examples: https://ccrma.stanford.edu/~jos/sasp/COLA_Examples.html
- J. O. Smith, Welch's Method: https://ccrma.stanford.edu/~jos/sasp/Welch_s_Method.html
- J. O. Smith, Frequency Sampling Method: https://ccrma.stanford.edu/~jos/sasp/Frequency_Sampling_Method_FIR.html
- J. O. Smith, Window Method: https://ccrma.stanford.edu/~jos/sasp/Window_Method_FIR_Filter.html
- JUCE, SmoothedValue: https://docs.juce.com/master/classSmoothedValue.html
- Rust-Dokumentation, `_mm_setcsr`: https://doc.rust-lang.org/stable/core/arch/x86_64/fn._mm_setcsr.html
- Crate `no_denormals`: https://docs.rs/no_denormals/latest/no_denormals/
- Wikipedia, Subnormal number: https://en.wikipedia.org/wiki/Subnormal_number

[H-Intro]: https://www.fabfilter.com/help/pro-q/intro/fabfilterproq
[H-Display]: https://www.fabfilter.com/help/pro-q/using/eqdisplay
[H-Knobs]: https://www.fabfilter.com/help/pro-q/using/knobs
[H-Sketch]: https://www.fabfilter.com/help/pro-q/using/eq-sketch
[H-Band]: https://www.fabfilter.com/help/pro-q/using/bandcontrols
[H-Dyn]: https://www.fabfilter.com/help/pro-q/using/dynamic-eq
[H-Spec]: https://www.fabfilter.com/help/pro-q/using/spectral-dynamics
[H-Inst]: https://www.fabfilter.com/help/pro-q/using/instance-list
[H-Solo]: https://www.fabfilter.com/help/pro-q/using/solo
[H-Piano]: https://www.fabfilter.com/help/pro-q/using/pianodisplay
[H-Stereo]: https://www.fabfilter.com/help/pro-q/using/stereo
[H-Proc]: https://www.fabfilter.com/help/pro-q/using/processingmode
[H-Char]: https://www.fabfilter.com/help/pro-q/using/character-mode
[H-Ana]: https://www.fabfilter.com/help/pro-q/using/analyzer
[H-Match]: https://www.fabfilter.com/help/pro-q/using/eqmatch
[H-Grab]: https://www.fabfilter.com/help/pro-q/using/spectrumgrab
[H-Out]: https://www.fabfilter.com/help/pro-q/using/output
[H-SC]: https://www.fabfilter.com/help/pro-q/support/externalsidechaining
[H-Upg]: https://www.fabfilter.com/help/pro-q/support/upgrading
[Q3-PDF]: https://www.fabfilter.com/downloads/pdf/help/ffproq3-manual.pdf
[Produkt]: https://www.fabfilter.com/products/pro-q-4-equalizer-plug-in
[Forum-Q]: https://prod.fabfilter.com/forum/topic/7700/what-are-the-fabfilter-equivalent-q-bandwidth-settings
[Forum-Brick]: https://prod.fabfilter.com/forum/topic/5941/pro-q3-brickwall-filter-slope
[Forum-Lat]: https://www.fabfilter.com/forum/topic/7873
[SOS]: https://www.soundonsound.com/reviews/fabfilter-pro-q-4
[Vic-Biquad]: https://www.vicanek.de/articles/BiquadFits.pdf
[Vic-Shelf1]: https://www.vicanek.de/articles/ShelvingFits.pdf
[Vic-Shelf2]: https://www.vicanek.de/articles/2poleShelvingFits.pdf
[RBJ]: https://www.w3.org/TR/audio-eq-cookbook/
[Orf-AES]: https://aes.org/publications/elibrary-page/?id=7418
[Massberg]: https://aes2.org/publications/elibrary-page/?id=16077
[DSPRel]: https://dsprelated.com/thread/6575/problem-with-1st-order-massberg-lpf
[Muranov]: https://escholarship.org/uc/item/04z7p1h7
[MZTi]: https://www.aes.org/e-lib/browse.cfm?elib=14198
[Flynn]: https://www.aes.org/e-lib/browse.cfm?elib=19412
[Sarkka]: https://users.aalto.fi/~ssarkka/pub/eq-article.pdf
[Reiss2011]: https://joshreiss.github.io/documents/2011/Reiss-2011-TASLP-ParametricEqualisers.pdf
[VR2016]: https://www.mdpi.com/2076-3417/6/5/129
[JOS-II]: https://ccrma.stanford.edu/~jos/pasp/Impulse_Invariant_Method.html
[JOS-MZT]: https://ccrma.stanford.edu/~jos/pasp/Matched_Z_Transformation.html
[Zav]: https://www.discodsp.net/VAFilterDesign_2.1.2.pdf
[Zav-KVR]: https://www.kvraudio.com/forum/viewtopic.php?p=8142520
[Cyt-SVF]: https://cytomic.com/files/dsp/SvfLinearTrapOptimised2.pdf
[Cyt-Sin]: https://cytomic.com/files/dsp/SvfLinearTrapezoidalSin.pdf
[Wishnick]: https://www.dafx14.fau.de/papers/dafx14_aaron_wishnick_time_varying_filters_for_.pdf
[Earlevel-Biquad]: https://www.earlevel.com/main/2003/02/28/biquads/
[Earlevel-Cascade]: https://www.earlevel.com/main/2016/09/29/cascading-filters/
[JOS-TDF2]: https://ccrma.stanford.edu/~jos/filters/Numerical_Robustness_TDF_II.html
[LIGO]: https://dcc-lho.ligo.org/public/0006/G0900928/001/G0900928-v1.pdf
[Patent-RM]: https://image-ppubs.uspto.gov/dirsearch-public/print/downloadPdf/8284955
[ZL2]: https://zl-audio.github.io/plugins/zlequalizer2/manual
[ZL1]: https://zl-audio.github.io/plugins/zlequalizer/manual
[SPAN]: https://www.voxengo.com/files/userguides/VoxengoSPAN_en.pdf
[JOS-Hann]: https://ccrma.stanford.edu/~jos/sasp/Hann_Hanning_Raised_Cosine.html
[JOS-BH]: https://ccrma.stanford.edu/~jos/sasp/Blackman_Harris_Window_Family.html
[JOS-COLA]: https://ccrma.stanford.edu/~jos/sasp/COLA_Examples.html
[JOS-Welch]: https://ccrma.stanford.edu/~jos/sasp/Welch_s_Method.html
[JOS-FS]: https://ccrma.stanford.edu/~jos/sasp/Frequency_Sampling_Method_FIR.html
[JOS-Win]: https://ccrma.stanford.edu/~jos/sasp/Window_Method_FIR_Filter.html
[JUCE-Smooth]: https://docs.juce.com/master/classSmoothedValue.html
[Rust-setcsr]: https://doc.rust-lang.org/stable/core/arch/x86_64/fn._mm_setcsr.html
[NoDen]: https://docs.rs/no_denormals/latest/no_denormals/
[Wiki-Sub]: https://en.wikipedia.org/wiki/Subnormal_number
