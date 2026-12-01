# OSYNTH Meilenstein „Arbeitsfluss“: Pakete und Regeln

Stand 30.11.2026 (Auftrag 0275). Grundlage für alle, die am Meilenstein bauen, auch für Subagents. **Lies zuerst `docs/m1-plan.md` ganz** (Technische Basis, Regeln, Gestaltung nach Version F, Entscheidungen 1–23), dann `docs/m1-zwischenstand.md` und dieses Dokument. Die Issues stehen im Selfbound-Team OSYNTH (Schlüssel OSY); die Texte sind unten zusammengefasst, die Fundstellen im Code stehen bei jedem Paket.

## Ziel

Steven baut einen Track von der Idee bis zum Export, ohne an einer fehlenden Grundfunktion hängen zu bleiben. Anspruch (Steven, gilt für alles): „so einfach wie in Logic, aber so mächtig wie in REAPER oder Ableton.“ Optik wie in M1: „wirklich aussehen wie mit Intention gestaltet und professionell … keine vibe-coded Smells“. Zügig, aber nichts Halbes.

## Von Steven entschieden (30.11.)

24. **Arbeitsfluss kommt vor Automation.**
25. **Sidechain:** Auswahlfeld „Sidechain: Kick“ oben im Gerätekopf der Geräte-Kette wie in Logic. Darin mehrere Quellen gleichzeitig (Spuren und Busse), je Quelle der Abgriff: vor den Effekten, vor dem Fader, nach dem Fader. Für jedes Plugin mit Sidechain-Eingang (VST3 Aux-Eingangsbus, CLAP Neben-Eingangsport).
26. **Plugins per Drag & Drop (wie Ableton):** Spurkopf wirkt wie Spurfläche; der leere Bereich unter den Spuren legt eine neue Spur an (Instrument → MIDI-Spur mit dem Instrument, Effekt → Audiospur mit dem Effekt); dasselbe im Mixer im leeren Bereich neben den Kanälen; beim Ziehen zeigt eine Markierung, wo das Plugin landet.
27. **Zoom und Scroll (Logic mit Strg):** Strg+↑/↓ zoomt senkrecht, Z zoomt auf die Auswahl, ohne Auswahl auf das ganze Projekt, in der Pianoroll auf den Clip; Bildlaufleisten an Arrangement und Pianoroll; Folgen des Playheads an/aus. Alle bestehenden Kürzel bleiben.
28. **Bibliothek:** liegt unter `~/Musik/OSYNTH/Bibliothek/`. Vorgefertigte Sample-Ordner: Kicks, Snares und Claps, Hi-Hats und Becken, Percussion, Bass, Synths, Loops, FX, Vocals, Ablage. Ein Sample in einen Ordner ziehen kopiert die Datei dorthin. Ein Sample (von außen, z. B. aus Dolphin) direkt auf eine Spur ziehen legt zusätzlich eine Kopie in „Ablage“. Verschieben innerhalb der Bibliothek verschiebt die Datei auf der Platte. Plugin-Ordner sind nur Einträge zum Sortieren, Plugins bleiben, wo sie installiert sind. Projekte behalten ihre eigenen Kopien (projektstand), Umsortieren bricht kein Projekt.

## Von Steven entschieden (30.11., nach dem ersten Test)

29. **Mausrad (OSY-56):** Strg+Rad zoomt waagrecht, Strg+Alt+Rad zoomt senkrecht (Strg+Umschalt+Rad bleibt zusätzlich senkrecht), in Arrangement und Pianoroll. Gebaut, auf main.
30. **Werkzeuge (OSY-54) wie Logic:** Linksklick-Werkzeug und **Strg+Klick-Werkzeug** (Logic: Cmd-Klick), beide in Menüs oben in der Arrangement-Leiste wählbar. In den Einstellungen lässt sich die **rechte Maustaste als drittes Werkzeug** belegen (Logic: „Rechte Maustaste: Werkzeug zuweisbar“, sonst Kontextmenü). Werkzeuge: Zeiger, Stift, Schere, Kleben, Solo, Stumm, Zoom, Blende, Automation-Auswahl, Automation-Kurve, **Marquee (wichtig)**, Flex.
31. **Einrasten aufheben beim Ziehen** wechselt von Strg zu **Alt+Umschalt**, weil Strg jetzt das zweite Werkzeug ist. Alt allein kopiert weiter.
32. **Automation-Werkzeuge** stehen ausgegraut im Menü mit dem Hinweis „kommt mit Automation“, bis der Automation-Meilenstein kommt.
33. **Flex (OSY-55):** jetzt **Flex Time** (Flex-Marker an Transienten, Ziehen streckt die Nachbarbereiche, mit unseren Modi Rhythmisch/Tonal). Flex Pitch später als eigenes Issue.
34. **C mit gewählten Clips (OSY-52)** setzt den Cycle genau auf die Clips; **Spuren löschen (OSY-53)** mit Entf oder Strg+Rücktaste.

## Von Steven entschieden (1.12., Rundgang-Seite)

Antworten auf die offenen Fragen aus `docs/arbeitsfluss-zwischenstand.md`. Die Kennung steht in `docs/rundgang/fragen.json`, die Zahl darin ist die Nummer der Frage im Zwischenstand. Umgebaut im Auftrag 0282.

**Geändert, Steven hat die Alternative gewählt:**

- **af-02 Quantisieren (OSY-14):** Jede Änderung im Quantisieren-Feld wirkt sofort auf die Noten, wie in Logic. „Anwenden“ entfällt.
- **af-08 Zweites Z (OSY-3):** In der Pianoroll holt ein zweites Z den vorigen Ausschnitt zurück, wie in Logic.
- **af-09 Bildlaufleisten (OSY-3):** Sie liegen über der Fläche und blenden sich aus, wenn nicht gescrollt wird, wie in macOS. Gilt überall, wo die gemeinsame Leiste sitzt: Arrangement, Pianoroll, Step-Sequencer.
- **af-11 Spurname beim Ablegen eines Plugins (OSY-2):** Die neue Spur heißt nach dem Gerät („Serum 2“), wie in Ableton. Der Plus-Knopf legt weiter „MIDI 2“ bzw. „Audio 3“ an.
- **af-30 Beenden im Menü (OSY-16):** „OSYNTH beenden  Strg+Q“ steht ganz unten im Projektmenü.
- **af-32 Abgezogenes Keyboard (OSY-16):** Eine MIDI-Spur, deren Keyboard fehlt, hört automatisch auf alle MIDI-Eingänge. Gebaut: Die Wahl bleibt im Projekt gespeichert; steckt das Keyboard wieder, gilt wieder nur dieses.
- **af-41 Bus löschen (OSY-12):** Rückfrage, solange noch Spuren auf den Bus geleitet sind. Sonst löscht OSYNTH weiter sofort, Strg+Z holt alles zurück. Gebaut: Auch Sends mit Pegel zählen als „geleitet“.
- **af-51 Marquee-Kopie einfügen (OSY-54):** Der Zielbereich wird erst geleert, dann wird eingefügt.
- **af-52 Entf mit Marquee (OSY-54):** Entf löscht den Inhalt und hebt den Bereich mit auf.
- **af-53 Kleben mit stummen Clips (OSY-54):** Stumme Clips klingen im geklebten Clip wieder mit.
- **af-57 Blendenkurven:** Biegbare Kurven wie in Logic, als eigenes Issue (OSY-88). Im Auftrag 0282 mitgebaut: Senkrechtes Ziehen in der Blende mit dem Blende-Werkzeug biegt.
- **af-58 Überblendung (OSY-54):** Sie liegt immer mittig auf der Clipgrenze, wie Logics Vorgabe.
- **af-60 Werkzeuge merken (OSY-54):** Linksklick- und Strg+Klick-Werkzeug stehen in den Programmeinstellungen und überdauern den Neustart.

**Bestätigt, bleibt wie gebaut:**

- **af-01 Bibliothek:** Sie startet mit den vorgefertigten, leeren Ordnern. Eine vorhandene Sammlung wird nicht übernommen.
- **af-03 Quantisieren-Knopf:** Knopf und Pfeil bleiben getrennt: links quantisieren, rechts einstellen.
- **af-04 Swing:** Logic-Zählung von 50 bis 75 % (50 = gerade), bei Triolen kein Swing.
- **af-05 Knopf „Anschlag“:** Ein Klick blendet die Anschlag-Spur ein und aus, Ziehen ändert den Anschlag der gewählten Noten.
- **af-06 Linie in der Anschlag-Spur:** Sie ändert alle Noten unter der Linie, auch wenn andere gewählt sind (Ableton).
- **af-10 „Mitlaufen“:** Textknopf hinter dem Raster, standardmäßig an, ohne Kürzel.
- **af-12 Duplizierte Spur:** Sie heißt „Bass (Kopie)“, R wird nicht mitkopiert.
- **af-14 Z:** zoomt waagrecht und senkrecht, die Auswahl füllt das Bild (Logic).
- **af-18 Blendengriffe:** an den oberen Ecken des Clipkörpers, unter der Namenszeile.
- **af-19 Lautstärke-Griff:** oben in der Mitte des Clips, der Wert steht beim Ziehen daneben.
- **af-20 Loop-Griff:** rechte Clipkante, obere Hälfte zieht den Loop auf, untere ändert die Länge (Logic).
- **af-37 Neue Sidechain-Quelle:** greift zuerst vor dem Fader ab.
- **af-40 Stumm und Solo der Quellspur:** wirken auf die Sidechain nur beim Abgriff „nach dem Fader“ (Ableton).
- **af-46 Mehrmals Entf:** löscht Spur für Spur, nach dem Löschen ist die Nachbarspur gewählt.
- **af-48 Strg+Klick-Werkzeug:** Vorgabe ist Marquee (Logic).
- **af-62 Flex-Farben:** gestaucht grün, gestreckt orange, Transienten grau, Marker hell.

## Noch offen bei Steven

Diese Punkte entscheidet Steven. Die Hauptkopie dieses Dokuments unter **`/home/stevenh/projects/daw/docs/arbeitsfluss-plan.md`** (absoluter Pfad, nicht die Kopie in deinem Worktree) wird nachgetragen, sobald er geantwortet hat. Lies sie, wenn du an den Punkt kommst.

- **A. Raster (OSY-4): entschieden 30.11., Variante B „FL-nah“** (in Arrangement und Pianoroll; A und C entfallen). Dazu ein **Magnet-Knopf** als Gruppe `[Magnet | 1/16 ⌄]` in Arrangement und Pianoroll, Einrasten aus = Magnet gedimmt, **Kürzel N** schaltet das Einrasten um (beim Ziehen hebt **Alt+Umschalt** es vorübergehend auf, Entscheidung 31; vorher Strg).
- **B. Einstellungen-Dialog (OSY-16): entschieden 30.11., Variante „B Ableton“.** Dialog über dem OSYNTH-Fenster (kein eigenes Fenster), Reiter als Liste links (Allgemein, Audio, MIDI, Kürzel; Platz für später mehr Bereiche wie Plugins, Bibliothek), rechts der Inhalt mit Abschnittsüberschriften. Öffnet über „Einstellungen …“ im Projektmenü (Strg+,) und per Klick auf „48 kHz · Puffer 256“ in der Kopfzeile (dann Reiter Audio). Schließen mit ✕ oder Esc, Änderungen wirken sofort. Entwurf: `design/arbeitsfluss/frage-einstellungen.png` (rechte Hälfte), HTML `design/arbeitsfluss/einstellungen.html`.
- **C. Ordner in der Leiste links (OSY-5): entschieden 30.11., Variante „B Baum“ (Ableton).** In der Leiste „Samples“: Suche oben, darunter Abschnitt „Projekt“ (die Samples des offenen Projekts als aufklappbarer Eintrag) und Abschnitt „Bibliothek“ mit allen Ordnern untereinander; Ordner klappen an Ort und Stelle auf (Dreieck), Dateien eingerückt darunter; alle Ordner bleiben als Ziel zum Hineinziehen sichtbar (Ziel beim Ziehen bernsteinfarben umrandet, Hinweis „kopieren“ bzw. „verschieben“). „+ Ordner“ oben rechts. Unten eine Fußzeile fürs Vorhören (Projekttempo an/aus, Lautstärke). Plugin-Ordner in der Leiste „Plugins“ in derselben Form. Entwurf: `design/arbeitsfluss/frage-bibliothek.png` (rechte Hälfte), HTML `design/arbeitsfluss/bibliothek.html`.
- **D. Anschlag-Spur (OSY-13): entschieden 30.11., Variante „A mit Balken“.** Anschlag-Bereich unter den Noten, ein- und ausblendbar über den Knopf „Anschlag“ in der Editor-Leiste (Standard an), Höhe am Trenner ziehbar, Skala 127/64/1 links. Darstellung als **Balken in Notenbreite** (FL/Ableton), gewählte Noten heller; Ziehen ändert, mit dem Stift eine Linie über mehrere Noten zeichnen. Entwurf: `design/arbeitsfluss/frage-anschlag.png` (linke Hälfte für Lage und Knopf, rechte Hälfte für die Balken), HTML `design/arbeitsfluss/anschlag.html`.
- **E. Notenskala-Quantisierung im MIDI-Editor (Pianoroll): entschieden 1.12.2026 (Stevens Wunsch).** Ist im Projekt eine Tonart/Skala angegeben (`Projekt.tonart`), nutzt die Pianoroll sie als Vorgabe; zusätzlich lässt sich für den offenen **Clip** oder die **Spur** eine eigene Skala wählen (überschreibt die Projektskala). In der Kopfzeile der Pianoroll (neben „Quantisieren“, nach Logic als leicht änderbare Stelle gebaut): ein **Umschaltknopf „Skala“**, der das Skala-Einrasten für neu bewegte (Ziehen, Pfeiltasten ↑/↓) und neu gezeichnete Noten aktiviert/deaktiviert, ein **Ein-Klick-Knopf „In Skala“** (bewegt alle existierenden gewählten bzw. ohne Auswahl alle Noten des Clips mit einem Klick in die aktive Skala, voll rückgängig machbar) sowie ein **Auswahlmenü** für Grundton, Skala-Art und Geltungsbereich (Projekt / Spur / Clip).
- Ob es schon eine Sample-Sammlung gibt, die die Bibliothek zeigen soll: **nicht danach suchen, nichts von außen einsortieren.**

Kleinere Bediendetails, die Version F nicht zeigt (z. B. Blendengriffe an den oberen Clip-Ecken, Loop-Griff oben rechts): **Logic-Lösung als klar getrennte, leicht änderbare Stelle bauen** und die Frage mit Vorschlag im Bericht unter „Fragen an Steven“ aufschreiben. Neue Fenster, Leisten oder Bereiche dagegen nie selbst entscheiden (siehe B–D).

## Pakete

| Paket | Branch | Issues | Schwerpunkt-Dateien |
|---|---|---|---|
| R Routing | `feat/osy-1-sidechain` | OSY-1, OSY-12, OSY-50 | `osynth-modell`, `osynth-engine` (graph, kern, steuerung), `osynth-ipc`, `osynth-plugin-host`, `osynth-plugin-worker`, `geraete.rs`, `mixer.rs` |
| S Spuren und Zoom | `feat/osy-2-spuren-zoom` | OSY-2, OSY-3 (Arrangement und Kürzel), OSY-7 (Arrangement), OSY-8, OSY-9 | `arrangement.rs`, `spurkopf.rs`, `tasten.rs`, `dnd.rs`, `app.rs` (Ablegen), `mixer.rs` (nur Ablegen im leeren Bereich) |
| K Clips | `feat/osy-10-clips` | OSY-10, OSY-11 | `arrangement.rs` (Clip-Griffe), `audioeditor.rs`, `osynth-engine/src/clips.rs`, `osynth-modell` |
| P Pianoroll | `feat/osy-13-pianoroll` | OSY-13, OSY-14, OSY-15, OSY-3 (Pianoroll-Teil), OSY-7 (Pianoroll-Teil) | `pianoroll.rs`, `bearbeiten.rs` |
| B Bibliothek | `feat/osy-5-bibliothek` | OSY-5, OSY-19, OSY-20 | `leiste.rs`, neues Modul `bibliothek.rs`, `sitzung.rs` (Import), Engine (Vorhören) |
| E Einstellungen und Projekt | `feat/osy-16-einstellungen` | OSY-16, OSY-17, OSY-18 | neues Modul `einstellungen.rs`, `kopf.rs`, `tasten.rs` (Belegung), `lautheit.rs`, `geraete.rs` (Eingang), Engine `treiber.rs`, `app.rs` (Beenden) |
| G Raster | `feat/osy-4-raster` | OSY-4 | `raster.rs`, `theme.rs`, Rasterzeichnung in `arrangement.rs` und `pianoroll.rs` |

Mehrere Pakete berühren dieselben Dateien (`app.rs`, `arrangement.rs`, `tasten.rs`, `mixer.rs`, `osynth-modell`). Der Hauptagent führt zusammen. Damit das glatt geht: **Änderungen in fremden Schwerpunkt-Dateien klein und örtlich halten** (eine Funktion aufrufen statt Blöcke umbauen), neue Logik in eigene Funktionen oder Module, nichts umformatieren, kein `cargo fmt` über fremde Dateien. Modell nur additiv mit `#[serde(default)]`.

### Gemeinsame Absprachen zwischen Paketen

- **Kürzel:** `tasten.rs` gehört Paket S (neue Kürzel Strg+↑/↓, Z, Strg+X, Folgen). Paket E macht die Belegung später änderbar, ohne die Bedeutung zu ändern: Es führt eine Tabelle Aktion → Taste ein, die S-Kürzel kommen beim Zusammenführen dazu. Pianoroll-eigene Kürzel (Z auf den Clip, Strg+X für Noten) setzt Paket P in `pianoroll.rs`, mit derselben Bedeutung wie im Arrangement.
- **Bildlaufleisten und Folgen:** Paket S baut eine schlanke Bildlaufleiste als wiederverwendbares Element in `widgets.rs` (Aussehen aus `theme.rs`, flach, F-Stil). Paket P nutzt sie in der Pianoroll; bis sie auf main ist, baut P die Leiste mit derselben Schnittstelle in einem eigenen kleinen Modul, der Hauptagent vereinigt beim Zusammenführen.
- **Neben-Busse (Paket R):** Sidechain-Eingänge so anlegen, dass Multi-Out-Instrumente (OSY-34, später) denselben Weg nehmen: allgemeine Liste von Neben-Eingängen und Neben-Ausgängen je Plugin-Instanz in IPC und Worker, nicht ein Sonderfall „ein Sidechain“.
- **Raster (Paket G):** zeichnet die Rasterlinien über eine Funktion in `raster.rs`/`malen.rs`, die Arrangement und Pianoroll aufrufen. Andere Pakete fassen die Rasterzeichnung nicht an.

## Regeln (zusätzlich zu `docs/m1-plan.md`)

- **Worktree, eigener Branch, eigenes `target/`.** Bauen mit `cargo build -p osynth -p osynth-plugin-worker` bzw. `cargo test -p <crate>`, nie den ganzen Workspace. Nach Änderungen am Worker beide bauen.
- **Ohren schützen:** Tests rendern offline, nichts hörbar abspielen. Wenn doch nötig: Ausgang −30 dB, Ausgangsschutz an.
- **Keine echten Monitore:** Bilder nur ohne Fenster über das Beispiel `ansicht` (`cargo run --release -p osynth --example ansicht -- <ordner> <breite> <höhe> <ppp> <szene>`), neue Szenen dort ergänzen. DP-2: 2259 × 1271 bei ppp 1,7. HDMI-A-1: 1920 × 1080 bei ppp 1,0. `tools/ui_shots.sh` (verschiebt Fenster auf Stevens Monitoren) benutzt nur der Hauptagent. Kein `pkill -x osynth` oder ähnliches; beende nur Prozesse, die du selbst gestartet hast (per PID).
- **Bedientests** mit simulierter Maus und Tastatur wie `crates/osynth/tests/startmarker.rs` (egui_kittest, echte App, Engine ohne Audio-Gerät).
- **Echtzeit:** keine Reservierung, keine Locks, kein I/O im Audio-Thread, belegt mit `assert_no_alloc`-Tests.
- **Nicht anfassen:** `packaging/`, `design/logo/`, `tools/symbol-einrichten.sh` (Auftrag 0274).
- **Bibliothek:** Tests nur in Temp-Ordnern (Pfad per Umgebungsvariable `OSYNTH_BIBLIOTHEK` überschreibbar), nie in Stevens echter `~/Musik/OSYNTH/Bibliothek/`. Nichts löschen außerhalb des Repos und außerhalb der Bibliothek.
- **Keine Systempakete, keine fremden Plugin-Dateien ins Repo, nichts dekompilieren.** Eigene Test-Plugins im Repo sind erlaubt.
- **Selfbound:** Status und Kommentare der Issues pflegt der Hauptagent. Subagents ändern dort nichts.
- **Git:** kleine Commits mit deutschen Nachrichten, die die Issue-Nummer nennen (z. B. „OSY-15: …“), Ende mit `Co-Authored-By: Claude Opus 5.5 <noreply@anthropic.com>`. Kein Remote, nichts pushen, nicht nach main mergen.

## Abschlussbericht jedes Pakets

`docs/arbeitsfluss-bericht-<paket>.md` auf deinem Branch: Branch und letzter Commit, was fertig ist (je Issue), wie getestet (Befehle und Ergebnis), Bilder (Pfade unter `docs/bilder/arbeitsfluss/`), was offen ist und warum, Vertragsänderungen, Fragen an Steven (mit Logic-Vorschlag), Testschritte für Steven von Hand (mit Ton: leise anfangen).
