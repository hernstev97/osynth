# Bericht OSY-54: Werkzeuge wie in Logic

Branch `feat/osy-54-werkzeuge`. Den letzten Commit nennt die letzte Zeile.

## Kurz

Die Werkzeugleiste im Arrangement hat jetzt zwei Werkzeugmenüs wie in Logic:

- links das **Linksklick-Werkzeug**,
- daneben das **Strg+Klick-Werkzeug**, Standard Marquee wie Logics Cmd-Klick.

Jedes Menü zeigt Symbol, Name und Buchstabe. **T** öffnet dieselbe Liste an der Maus. In den Einstellungen (Allgemein › Bearbeiten) lässt sich die **rechte Maustaste** als drittes Werkzeug belegen. Einrasten hebt beim Ziehen jetzt überall **Alt+Umschalt** auf statt Strg. Alt allein kopiert weiter.

Alles ist offline getestet, nichts davon habe ich hörbar abgespielt.

## Die Werkzeuge

| Werkzeug | Buchstabe | Was es tut |
|---|---|---|
| Zeiger | T | wie bisher: auswählen, verschieben, Länge, Griffe, Alt kopiert. Ein Klick in einen Marquee-Bereich teilt dort und wählt die Stücke (Logic). |
| Stift | P | zeichnet MIDI-Clips wie bisher |
| Schere | I | Klick teilt wie bisher. **Alt+Klick** teilt in gleich lange Stücke (Länge = Clipanfang bis Klick, Logic). Klick in einen Marquee-Bereich teilt an dessen Grenzen. |
| Kleben | G | Klick auf einen gewählten Clip fügt alle gewählten Clips je Spur zusammen (ab zwei auf einer Spur). Ein Klick auf einen nicht gewählten Clip wählt ihn (Umschalt fügt hinzu), Ziehen im Leeren wählt mit dem Gummiband. |
| Solo | S | Maus auf einem Clip gedrückt halten: Nur dieser Clip spielt ab der Klickstelle, über Ausgangsschutz und Kopfhörer-Deckel wie jede Wiedergabe. Waagrecht ziehen springt mit. Loslassen stoppt, der Playhead kehrt zum Startmarker zurück, der Startmarker selbst bleibt unberührt. |
| Stumm | M | Klick schaltet `Clip.stumm` um. Ziehen über mehrere Clips schaltet alle gleich wie den ersten. Stumme Clips waren schon grau. |
| Zoom | Z | Rechteck ziehen zoomt auf den Bereich (waagrecht und senkrecht). Ein Klick geht einen Schritt zurück; ist nichts mehr zurück, zeigt er das ganze Projekt. |
| Blende | A | Am Anfang eines Audioclips ziehen setzt die Einblende, am Ende die Ausblende. Über die Grenze zweier angrenzender Audioclips ziehen ergibt eine **echte Überblendung**. Alt+Klick entfernt die Blende auf der Seite des Clips, bei einer Überblendung auf beiden Seiten. |
| Automation-Auswahl, Automation-Kurve | U, W | ausgegraut, Hinweis „kommt mit Automation“ |
| Marquee | R | siehe unten |
| Flex | F | ausgegraut, Hinweis „kommt gleich“ (siehe „Für das Zusammenführen“) |

Beim Überfahren der Spuren zeigt der Mauszeiger das Werkzeug an: Fadenkreuz beim Marquee, Lupe beim Zoom, Doppelpfeil bei der Blende, Hand bei Stumm, Solo und Kleben.

### Marquee

- **Ziehen** wählt einen Zeitbereich über eine oder mehrere Spuren. Er rastet ein, mit Alt+Umschalt frei. Gezeichnet wird er als heller Bereich mit feiner Kante über den Clips.
- **Klick** setzt den Startmarker und Playhead an die Stelle (eingerastet) und hebt den Bereich auf. Der Klick wählt auch die Spur.
- **Umschalt** erweitert den Bereich: Klick oder Ziehen verschiebt die nähere Kante, die Spuren kommen dazu.
- **Entf** löscht den Inhalt im Bereich, Clips an den Grenzen werden dafür geteilt.
- **Strg+C** und **Strg+X** kopieren bzw. schneiden aus. Lücken bleiben dabei erhalten, auch über mehrere Spuren.
- **Strg+V** fügt so ein, dass der Bereichsanfang am Playhead liegt. Die oberste Spur des Bereichs landet auf der gewählten Spur.
- **Strg+T** teilt an den Bereichsgrenzen und wählt die Stücke.
- **Strg+R** wiederholt den Bereich direkt dahinter, und der Bereich wandert mit.
- **C** setzt den Cycle auf den Bereich.
- **Leertaste** spielt den Bereich und stoppt an seinem Ende. Der Playhead steht danach wieder am Anfang, weil Play den Startmarker dorthin setzt.
- **Z** zoomt auf den Bereich, ein zweites Z zurück.
- **Esc** hebt den Bereich auf.
- Ein Druck mit einem anderen Werkzeug neben den Bereich hebt ihn ebenfalls auf. Ein Werkzeugwechsel lässt ihn stehen.

Geteilt wird mit derselben Funktion wie beim Teilen am Playhead. Loops (`Clip.schleife`) laufen deshalb im Song an ihrer Stelle weiter. Blenden bleiben an den Außenkanten, an den Schnitten gibt es keine. Das gilt für Audio- und MIDI-Clips und ist alles mit Strg+Z rückgängig.

### Kleben

- **MIDI:** Die Noten aller Durchgänge kommen so in den neuen Clip, wie die Engine sie spielt. Bei Loops heißt das: jeder Durchgang einzeln, Noten am Durchgangs- bzw. Clipende gekürzt.
- **Audio ohne Rendern:** Liegen die Clips lückenlos hintereinander im selben Sample, mit gleichen Einstellungen und ohne Blende dazwischen (z. B. nach dem Teilen), wird nur der erste verlängert.
- **Audio mit Rendern:** Sonst rendert OSYNTH die Clips offline mit derselben Engine wie Export und Wiedergabe in eine neue Datei im Projekt, wie Logic. Blenden, Clip-Lautstärke, Stretch, Tonhöhe und Loops stecken dann in der Datei. Der neue Clip folgt dem Projekttempo. Spur-Fader, Pan und Effekte wirken weiter auf der Spur.
- Rückgängig geht in allen Fällen mit Strg+Z.

### Überblendung (Blende-Werkzeug)

Eine echte Überblendung war möglich und ist gebaut. Dafür gibt es zwei neue Felder im Modell, `AudioClip.ueber_ende` und `ueber_anfang`, beide additiv mit `serde(default)` und nur gespeichert, wenn sie nicht 0 sind.

- Der linke Clip spielt über sein Ende hinaus weiter, der rechte setzt vor seinem Anfang ein. Dafür liest die Engine Audio aus dem Sample vor dem Versatz.
- Die Überblendung ist linear. Bei gleichem Signal bleibt der Pegel über die Grenze gleich (im Test nachgemessen).
- Sie wirkt nur, solange die Clips direkt aneinander grenzen. Schiebt man einen weg, ist sie still aus.
- Vorne geht sie nur so weit, wie das Sample vor dem Versatz Ton hat.
- Am Clip endet die Blendenlinie an der Grenze auf halber Höhe, und die Wellenform folgt dem echten Verlauf.

## Für das Zusammenführen

- **Flex (OSY-55):**
  - `Werkzeug::Flex` steht im Menü, `Werkzeug::gesperrt()` liefert „kommt gleich“.
  - Zum Freigeben dort `None` liefern und in `Arrangement::geste_anfang` (`crates/osynth/src/arrangement/werkzeuge.rs`, Arm `Werkzeug::Flex`) `crate::flex::arrangement_bedienen(…)` für Audioclips aufrufen. Beide Stellen sind kommentiert.
  - Außerdem muss `Werkzeug::ueber_geste()` für Flex `true` bleiben (ist so), damit es nicht über den Zeiger-Pfad läuft.
- **C mit gewählten Clips (OSY-52):**
  - In `app.rs` habe ich vor `Taste::Cycle` einen Arm für den Marquee-Bereich eingefügt.
  - OSY-52 kommt dazu. Vorschlag für die Reihenfolge: Marquee vor gewählten Clips vor Umschalten.
- **Neues Kürzel:** **T** (`Taste::Werkzeugmenue`) steht in `tasten::KUERZEL` und mit Namen in `kuerzel::AKTIONEN` („Werkzeugmenü an der Maus“).
- **Änderungen in `app.rs`, alle örtlich:**
  - ein Feld `werkzeug_lauf`,
  - drei Aktionen,
  - Leertaste, C und Esc mit Marquee,
  - Sperre der Kürzel bei offenem Werkzeugmenü,
  - eine Zeile, die die Einstellung der rechten Maustaste ans Arrangement gibt.
- **Test-Helfer:** `tests/hilfe/mod.rs` hat jetzt `werkzeug("Stift")` und `strg_werkzeug(…)`. Die alten Tooltip-Namen „Stift: neuen MIDI-Clip zeichnen“ und „Zeiger: …“ gibt es nicht mehr. Ich habe sie in `pianoroll_arbeitsfluss.rs`, `vorfuehrung.rs` und `ansicht.rs` umgestellt. Tests aus anderen Branches, die sie benutzen, müssen beim Zusammenführen ebenso umgestellt werden.

## Vertragsänderungen

Alle sind additiv:

- `osynth_engine::Befehl::ClipSolo { clip_id }`, `osynth_engine::clip_solo_projekt()`
- `AudioClip.ueber_ende`, `AudioClip.ueber_anfang`
- `Einstellungen.rechte_maustaste`
- `Aktion::ClipSolo`, `ClipSoloSpringen`, `AudioKleben`

`arrangement::Werkzeug` liegt jetzt in `arrangement/werkzeuge.rs` und wird von `arrangement` wieder ausgeführt.

## Wie getestet

- `cargo test -p osynth -p osynth-engine -p osynth-modell -p projektstand`: grün, 337 Tests in 53 Testprogrammen.
- **Bedientests** (`crates/osynth/tests/werkzeuge.rs`, 16 Stück, echte App, simulierte Maus und Tastatur):
  - Menüs links und Strg wählen, gesperrte Einträge wählen nichts, Buchstabe im offenen Menü.
  - T-Menü: R wählt Marquee und nimmt nicht auf, Esc, Klick.
  - Strg+Klick benutzt das zweite Werkzeug.
  - Rechte Maustaste über die Einstellungen als Stumm-Werkzeug belegt, Strg+Rechtsklick öffnet weiter das Kontextmenü.
  - Marquee: Ziehen über drei Spuren, Umschalt, Esc, Alt+Umschalt, Klick setzt den Startmarker, Strg+Ziehen mit dem Zeiger.
  - Marquee: Entf mit Strg+Z, Kopieren und Einfügen mit Lücke, Strg+T, Strg+X.
  - Marquee: Zeiger-Klick in den Bereich, C, Leertaste bis zum Ende, Audio mit Loop und Blenden.
  - Kleben MIDI, Stumm (Klick und Ziehen), Zoom (Rechteck und Klick zurück), Solo (halten und loslassen).
  - Blende mit Überblendung und Alt+Klick.
  - Einrasten mit Alt+Umschalt (Rand und Verschieben, Alt kopiert weiter).
- **Pianoroll:** Der Test zum Kürzen an der linken Kante prüft jetzt Alt+Umschalt frei und Strg eingerastet.
- **Engine** (`crates/osynth-engine/tests/werkzeuge.rs`):
  - Clip-Solo: nur dieser Clip klingt (0,25 statt 1,0), danach wieder alles.
  - Überblendung: gleichmäßiger Pegel über die Grenze, ohne Überblendung ein Loch, auseinandergeschoben still.
  - Beides während der Wiedergabe unter `assert_no_alloc` mit 0 Reservierungen.
- **Kleben-Render** (`crates/osynth/tests/kleben_render.rs`):
  - Zwei Clips mit Stretch (Tempo 100 → 120), −3 dB, Einblende, Loop und Ausblende kleben.
  - Den Export vorher und nachher vergleichen: größte Abweichung unter 1e−4 (ohne die 2-ms-Kantenblende ganz außen).
  - Die Temp-Datei ist danach weg.
- **Unit-Tests:** für Marquee (Teilen mit Loop und Blenden, Kopieren mit Lücke, nur gewählte Spuren), Kleben, Blende, Schere in gleichen Stücken und die Zuordnung der Tasten.
- `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` ist leer.

## Bilder

Je DP-2 (2259 × 1271 @ 1,7) und HDMI-A-1 (1920 × 1080 @ 1,0), erzeugt mit `ansicht`, unter `docs/bilder/arbeitsfluss/werkzeuge/`:

- `werkzeugmenue-*`: Menü des Linksklick-Werkzeugs offen, Maus auf Marquee
- `werkzeugmenue-t-*`: T-Menü an der Maus
- `marquee-*`: Bereich über drei Spuren (Drums, Keys, Bass-Loop)
- `blende-*`: Einblende, Überblendung zweier Drums-Clips, Ausblende, Einblende an den Keys
- `einstellungen-rechte-maus-*`: Allgemein › Bearbeiten › Rechte Maustaste, Auswahl offen

## Offen

- **Automation-Werkzeuge:** nur im Menü (Entscheidung 32).
- **Flex:** baut OSY-55.
- **Kleben über eine äußere Überblendung:** Ist der erste geklebte Clip mit einem nicht gewählten Nachbarn überblendet, fehlt dem neuen Clip das Audio vor seinem Anfang. Die Überblendung wird dann zu einer normalen Einblende. Selten, darum nicht gebaut.
- **Werkzeuge werden nicht gespeichert:** Nach einem Neustart gelten Zeiger und Marquee. Logic speichert sie je Fenster im Projekt.

## Fragen an Steven

Gebaut habe ich jeweils den Vorschlag (Logic). Alles steht in `arrangement/werkzeuge.rs` bzw. `marquee.rs` und ist leicht änderbar.

1. **Strg+Klick-Werkzeug Standard Marquee** wie in Logic. Einverstanden?
2. **Rechte Maustaste mit Werkzeug:** Strg+Rechtsklick öffnet weiter das Kontextmenü. Logic hat dafür die Variante „Werkzeug und Kontextmenü“. Vorschlag: so lassen.
3. **Gesperrte Einträge** stehen grau mit dem Hinweis rechts statt des Buchstabens. Ein Klick darauf lässt das Menü offen. Passt das?
4. **Strg+V nach Marquee-Kopie:** Die oberste Spur des Bereichs landet auf der gewählten Spur, der Bereichsanfang am Playhead. Der Inhalt am Ziel wird nicht vorher geleert, Clips liegen dann übereinander (Logic überlagert ebenso). Vorschlag: so lassen.
5. **Entf mit Marquee** lässt den Bereich stehen (Logic), damit man gleich noch etwas damit tun kann. Oder lieber aufheben?
6. **Kleben mit stummen Clips:** Stumme Clips tragen nichts zum geklebten Clip bei, weil sie ja nicht klingen. Logic verhält sich beim Bounce ähnlich. Vorschlag: so lassen.
7. **Kleben eines nicht gewählten Clips:** Der erste Klick wählt ihn, erst der Klick auf einen gewählten klebt. Logic klebt bei einem Klick die Auswahl. Vorschlag: so lassen, dann klebt man nichts aus Versehen.
8. **Solo-Werkzeug:** Loslassen bringt den Playhead zum Startmarker zurück (wie Stop), der Startmarker wird nicht verschoben. Waagrechtes Ziehen springt mit, ein Scrubben mit Tonhöhe wie Logic gibt es nicht. Reicht das?
9. **Zoom-Werkzeug:** Ein Klick ohne früheren Zoomschritt zeigt das ganze Projekt. Logic macht dann nichts. Vorschlag: so lassen.
10. **Blende-Werkzeug:** Ziehen setzt die Blende vom Clipanfang bis zur Maus (bzw. von der Maus bis zum Ende). Die Kurvenform (Logic: Ziehen bei gedrückter Taste biegt die Kurve) gibt es noch nicht, die Blenden sind linear wie bisher. Kurven als eigenes Issue?
11. **Überblendung:** Sie liegt so, wie gezogen, auch asymmetrisch. Logic legt sie standardmäßig mittig auf die Grenze. Vorschlag: so lassen.
12. **Schere mit Alt:** höchstens 256 Stücke, damit ein Fehlklick nicht tausende Clips anlegt. Einverstanden?
13. **Werkzeuge merken:** Sollen Linksklick- und Strg+Klick-Werkzeug nach einem Neustart erhalten bleiben (Logic: im Projekt)? Vorschlag: in den Programmeinstellungen.

## Testschritte für Steven

**Leise anfangen:** Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist an.

1. Zwei Audiospuren mit `material/drums_120bpm.wav` und `keys_120bpm.wav` und eine MIDI-Spur mit Serum und ein paar Noten anlegen.
2. **Menüs:**
   - Oben neben „Arrangement“ das erste Symbol mit ⌄ öffnen: Die Liste zeigt die Werkzeuge mit Buchstaben, Automation und Flex grau.
   - Das zweite ⌄ ist das Strg+Klick-Werkzeug (Marquee).
   - Über den Spuren T drücken: Die Liste erscheint an der Maus. R wählt Marquee, Esc schließt.
3. **Marquee:**
   - Mit Strg über alle drei Spuren ziehen: heller Bereich.
   - Leertaste: Nur der Bereich spielt, dann stoppt es.
   - C: Der Cycle liegt auf dem Bereich.
   - Entf: Der Inhalt ist weg, die Clips sind an den Grenzen geteilt. Strg+Z.
   - Strg+C, ins Lineal weiter hinten klicken, Strg+V: Der Bereich steht dort, Lücken inklusive.
   - Strg+T teilt an den Grenzen.
   - Mit dem Zeiger in den Bereich klicken: Die Stücke sind gewählt.
   - Esc hebt den Bereich auf.
4. **Kleben:**
   - Einen Audioclip mit der Schere teilen, beide Teile wählen, Kleben wählen und auf einen klicken: wieder ein Clip, keine neue Datei.
   - Jetzt an einem Teil vorher eine Blende setzen und kleben: Es entsteht eine neue Datei (im Projekt unter Samples). Abspielen, es klingt wie vorher.
5. **Solo:** Solo wählen und die Maus auf dem Keys-Clip gedrückt halten (leise!): Nur die Keys spielen ab der Stelle. Waagrecht ziehen springt mit, Loslassen stoppt.
6. **Stumm:** Stumm wählen und über alle Clips ziehen: alle grau. Noch einmal klicken schaltet einzeln zurück.
7. **Zoom:** Zoom wählen, ein Rechteck um zwei Takte auf zwei Spuren ziehen: hineingezoomt. Ein Klick: zurück.
8. **Blende:**
   - Zwei Drums-Clips direkt hintereinander legen. Blende wählen und über die Grenze ziehen: Eine Überblendung erscheint, die Linien enden an der Grenze auf halber Höhe.
   - Leise abspielen: kein Loch an der Grenze.
   - Alt+Klick auf den zweiten Clip links entfernt sie.
9. **Rechte Maustaste:**
   - Strg+, › Allgemein › „Rechte Maustaste“ auf „Stumm“ stellen: Rechtsklick auf einen Clip schaltet ihn stumm.
   - Strg+Rechtsklick öffnet das Kontextmenü.
   - Wieder auf „Kontextmenü“ stellen.
10. **Einrasten:** Einen Clip am Rand ziehen: Er rastet ein. Mit Alt+Umschalt geht es frei, auch in der Pianoroll. Strg allein ist jetzt das Marquee.
