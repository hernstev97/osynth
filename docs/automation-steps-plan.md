# OSYNTH Meilensteine „Automation“ und „Step-Sequencer und Drummer“: Pakete und Regeln

Stand 30.11.2026 (Auftrag 0276). Grundlage für alle, die an den beiden Meilensteinen bauen, auch für Subagents. **Lies zuerst `docs/m1-plan.md` ganz** (Technische Basis, Regeln, Gestaltung nach Version F und `theme.rs`, Entscheidungen 1–23), dann `docs/arbeitsfluss-plan.md` (Entscheidungen 24–34, Regeln) und `docs/arbeitsfluss-zwischenstand.md` (Stand), dann dieses Dokument.

## Ziel

Steven hat „Arbeitsfluss“ getestet und zwei Meilensteine freigegeben:

1. **Automation:** OSY-21 Automation wie in Logic, OSY-22 Varispeed, OSY-23 Tempo- und Taktartwechsel, OSY-24 CC, Pitchbend und Sustain. **OSY-25 (Hüllkurve steuert Regler) wird nicht gebaut.**
2. **Step-Sequencer und Drummer:** OSY-26 Step-Sequencer wie in FL Studio, danach OSY-27 Drummer für elektronische Musik.

Anspruch (Steven): Logic Pro als Vorbild (einfach, clean, nah an echter Studioarbeit, nur lineares Arrangement, keine Session View), dazu der Step-Sequencer aus FL Studio. Optik: „wirklich aussehen wie mit Intention gestaltet und professionell … keine vibe-coded Smells“. Zügig, aber nichts Halbes.

## Lehre aus Arbeitsfluss (gilt für jedes Paket)

Zwei Fehler blieben seit M1 unbemerkt, weil Tests am echten Weg vorbeigingen: Plugin-Zustände kamen beim Öffnen nie im Plugin an (OSY-51), und Strg+C/V kamen in der echten App nie an. Darum:

- **Jede Funktion auch durch das echte Programm prüfen:** Bedientests mit simulierter Maus und Tastatur wie `crates/osynth/tests/startmarker.rs` (egui_kittest, echte App, Engine ohne Audio-Gerät). Ein Test, der nur eine innere Funktion aufruft, reicht nicht.
- **Über Speichern, Neu-Öffnen und Export prüfen:** Automation, Tempowechsel, CC und Step-Muster müssen nach einem Neustart (Projekt sichern, Sitzung schließen, neu öffnen) und im WAV-Export **genau so klingen wie bei der Wiedergabe**. Dafür je Paket mindestens ein Test, der Wiedergabe (offline gerendert) und Export vergleicht, und einer, der nach Neu-Öffnen dasselbe Ergebnis misst.
- Ein Test, der vor deinem Code scheitern würde und danach besteht, ist mehr wert als zehn, die immer bestehen.

## Entscheidungen von Steven zu diesen Meilensteinen

**Die Hauptkopie dieses Dokuments liegt unter `/home/stevenh/projects/daw/docs/automation-steps-plan.md`** (absoluter Pfad, nicht die Kopie in deinem Worktree). Sie wird nachgetragen, sobald Steven geantwortet hat. **Lies diesen Abschnitt dort neu, bevor du mit sichtbaren Teilen anfängst, und danach noch einmal, bevor du deinen Bericht schreibst.** 

Die Entwürfe zu den Fragen liegen unter `design/automation-steps/` (`frage-steps.png`, `frage-automation.png`, `frage-drummer.png`, jeweils oben Vorschlag A, unten Alternative B; HTML daneben).

**Steven hat am 30.11. um 22:35 alle vier Fragen entschieden, jeweils Vorschlag A.** Nichts ist mehr offen; bau das Sichtbare danach.

35. **F1 Step-Sequencer: Muster-Clips auf der Spur.** Ein Muster gehört zu einer Spur und liegt als Clip im Arrangement (wie Logics Pattern-Regionen): verschieben, kürzen, loopen, teilen, kopieren wie jeder Clip. Der Stift zeichnet auf einer Spur ein leeres Muster, Doppelklick öffnet unten im Reiter „Editor“ den Step-Sequencer im FL-Stil (Zeilen mit Step-Knöpfen in Vierergruppen; Leiste mit Schritt, Länge, Swing, Anschlag). Derselbe Clip mehrfach im Song ist dasselbe Muster (eine Änderung wirkt überall), „Eigenständig machen“ trennt eine Kopie ab. Die Leiste „Steps“ links listet die Muster des Projekts (Name, Spur) zum Hineinziehen auf eine Spur, dazu „+ Leeres Muster“. Entwurf: `design/automation-steps/frage-steps.png`, obere Hälfte.
36. **F2 Automation: Unterspuren unter der Spur.** Taste A blendet sie ein und aus (Knopf „A Automation“ in der Arrangement-Leiste, an = Bernstein). Je Parameter eine Unterspur mit eigenem Kopf: Parameterwahl als Auswahlfeld („Lautstärke ⌄“, „Serum 2 › Filter Cutoff ⌄“), aktueller Wert rechts, darunter „+ Parameter“. Der Modus (Aus, Read, Touch, Latch, Write; Farben wie Logic: Read grün, Touch/Latch/Write rötlich, Aus grau) sitzt als kleines Auswahlfeld im Spurkopf. Clips bleiben frei sichtbar und bedienbar. Bewegt man bei Touch, Latch oder Write einen Regler oder Plugin-Knopf, legt OSYNTH die Unterspur für diesen Parameter selbst an. Die Werkzeuge „Automation-Auswahl“ und „Automation-Kurve“ aus OSY-54 werden hier scharf. Entwurf: `design/automation-steps/frage-automation.png`, obere Hälfte.
37. **F3 Drummer: Drummer und Steps in einer Ansicht.** Ein Drummer-Clip ist ein Muster-Clip mit eingeschaltetem Drummer (im Clipnamen mit ◆ markiert). Im Editor stehen links das Feld (laut/leise × einfach/komplex), daneben die Regler je Instrument (Kick, Snare/Clap, Hats, Percussion, je mit Schalter) und die Drehregler Fills, Swing, Ghosts, rechts die Steps, die der Drummer gerade schreibt. Jede Bewegung schreibt die Steps neu; „Neu würfeln“ wechselt die Saat; „Von Hand weiter“ schaltet den Drummer für diesen Clip ab, danach ist es ein normales Muster. Die Leiste „Drummer“ links zeigt die Stile; ein Stil auf eine Spur gezogen legt einen Drummer-Clip an. Entwurf: `design/automation-steps/frage-drummer.png`, obere Hälfte.
38. **F4 Klang einer Zeile: Drum-Kit und Noten.** OSYNTH bekommt ein eingebautes Drum-Kit: eine Zeile = ein Sample aus der Bibliothek (hineinziehen legt eine Zeile an) mit Lautstärke, Pan, Tonhöhe. Auf Spuren mit Plugin-Instrument (Serum 2, Kontakt) sind die Zeilen Noten für dieses Instrument. OSYNTH bringt drei selbst erzeugte Elektro-Kits mit (im Charakter 808, 909 und ein modernes), erzeugt vom Crate `osynth-drummer`.

**Steven hat am 1.12. auf der Rundgang-Seite weitere Fragen beantwortet** (Kennungen aus `docs/rundgang/fragen.json`; „st-m“ = „Für Steven morgen früh“, „st-o“ und „zt-o“ = „Offene Fragen“ im Zwischenstand). Umgebaut im Auftrag 0282.

Geändert, Steven hat die Alternative gewählt:

- **st-m-02 Stift (OSY-26):** Der Stift zeichnet immer MIDI-Clips, wie in Logic. Muster kommen nur aus der Leiste „Steps“ oder über das Rechtsklick-Menü. Das ändert in Entscheidung 35 den Satz „Der Stift zeichnet auf einer Spur ein leeres Muster“.
- **st-m-04 Stop (OSY-26):** One-Shots des Drum-Kits klingen nach Stop und Springen aus, wie in Ableton. Sie werden nicht mehr abgeschnitten.
- **st-m-05 Zeilenname anklicken (OSY-26):** Der Klang spielt als Note über die Spur, so wie im Mix, in voller Spurlautstärke.
- **st-m-07 Sample auf eine vorhandene Zeile (OSY-26):** Es ersetzt den Klang der Zeile, wie in Abletons Drum Rack. Im leeren Bereich entsteht weiter eine neue Zeile.
- **st-o-03 Muster löschen (OSY-26):** nur erlaubt, wenn kein Clip das Muster benutzt.
- **st-o-04 Name eigenständiger Muster (OSY-26):** „Beat A (Kopie)“ wie bei duplizierten Spuren.
- **zt-o-06 Export-Dialog (OSY-22):** Bei eingeschaltetem Varispeed steht dort eine Zeile „Varispeed +6 % wird mitgerechnet“.

Bestätigt, bleibt wie gebaut:

- **st-m-01 Regler je Zeile:** ein Regler für die Lautstärke; Pan, Tonhöhe und Choke-Gruppe im Rechtsklick-Menü der Zeile.
- **st-m-03 Lautstärke, Pan und Tonhöhe einer Zeile:** gehören dem Klang im Kit und gelten für alle Muster der Spur; Stumm und Solo gelten je Muster.
- **st-m-06 Zeilen auf Plugin-Spuren:** Ein neues Muster bekommt vier Zeilen C1, D1, F#1, A#1, der Ton jeder Zeile ist änderbar.
- **st-o-01 Rechte Maustaste auf einem Step:** löscht den Step (FL). Ein Menü gibt es nur auf dem Zeilennamen.
- **st-o-02 Kleben:** macht aus Muster-Clips einen MIDI-Clip mit den Noten an derselben Stelle. Das Muster bleibt in der Leiste.

**Steven schläft seit 30.11. spät (Anweisung für die Nacht):** Bei jeder weiteren offenen Bedienfrage den **empfohlenen Weg** bauen, als klar getrennte, leicht änderbare Stelle, und nicht auf eine Antwort warten. Die **Alternative** zeigt der Hauptagent Steven morgens: Schreib sie deshalb in deinen Bericht unter „Fragen an Steven“ mit zwei, drei Sätzen, und leg wenn möglich ein Bild dazu (Szene im Beispiel `ansicht` oder ein kleiner HTML-Entwurf wie unter `design/automation-steps/`).

Kleinere Bediendetails, die diese Fragen nicht abdecken: **Logic- bzw. FL-Lösung als klar getrennte, leicht änderbare Stelle bauen** und die Frage mit Vorschlag in den Bericht unter „Fragen an Steven“ schreiben. Neue Fenster, Leisten oder Bereiche nie selbst erfinden.

## Pakete

| Paket | Branch | Issues | Schwerpunkt |
|---|---|---|---|
| A Automation | `feat/osy-21-automation` | OSY-21 | Modell `automation.rs`, Engine (Auswertung, Aufzeichnung, Plugin-Parameter über IPC, Latenzausgleich), Unterspuren im Arrangement, Modus im Spurkopf, Automation-Werkzeuge aus OSY-54 |
| Z Zeit | `feat/osy-23-tempo` | OSY-23, danach OSY-22 | Tempo-Karte und Taktartwechsel in Modell und Engine (`zeit.rs`), Tempo-Spur, Lineal und Raster, Varispeed |
| C MIDI-Regler | `feat/osy-24-midi-cc` | OSY-24 | CC, Pitchbend, Sustain: Modell, Aufnahme, Wiedergabe bis ins Plugin (CLAP, VST3), Bereich in der Pianoroll |
| S Steps | `feat/osy-26-steps` | OSY-26 | Modell `muster.rs`, eingebautes Drum-Kit, Engine, Step-Sequencer-Editor, Leiste „Steps“ |
| D Drummer-Kern | `feat/osy-27-drummer-kern` | OSY-27 (Teil 1) | neues Crate `osynth-drummer`: Stile, Erzeuger, Werks-Klänge. Keine Oberfläche, kein fremdes Crate anfassen |
| D2 Drummer | `feat/osy-27-drummer` | OSY-27 (Teil 2) | startet, wenn S und D auf main sind: Drummer-Clip, Editor, Leiste „Drummer“ |

Der Hauptagent führt alles lokal nach main zusammen. Mehrere Pakete ändern Modell, Engine und Arrangement gleichzeitig. Damit das glatt geht:

- **Neues in eigene Dateien.** Neue Modell-Typen in ein eigenes Modul (`crates/osynth-modell/src/automation.rs`, `tempo.rs`, `midi_regler.rs`, `muster.rs`), in `lib.rs` nur `mod`/`pub use` und einzelne neue Felder mit `#[serde(default)]` (und `skip_serializing_if`, damit alte Projekte bytegleich bleiben). Dasselbe in Engine und Oberfläche: neue Logik in neue Module, in den großen Dateien (`kern.rs`, `graph.rs`, `steuerung.rs`, `app.rs`, `arrangement.rs`, `pianoroll.rs`, `spurkopf.rs`, `tasten.rs`) nur kleine, örtliche Aufrufe. Nichts umformatieren, kein `cargo fmt` über fremde Dateien.
- **Schläge ↔ Samples nur über `Zeitachse`** (`crates/osynth-engine/src/zeit.rs`) bzw. die Helfer, die Paket Z daraus macht. Nirgends `60.0 / tempo` neu ausschreiben; Paket Z ersetzt das feste Tempo durch eine Tempo-Karte, und jede Stelle mit eigener Rechnung wäre danach falsch. Wer in der Oberfläche Takte oder Sekunden braucht, nimmt die vorhandenen Helfer (`raster.rs`, `kopf.rs`), keine eigene Formel aus `projekt.tempo` und `projekt.taktart`.
- **Punkte und Kurven:** Paket A baut das Bearbeiten von Kurvenpunkten (Klick setzt, Ziehen verschiebt, Doppelklick oder Entf löscht, Alt+Umschalt ohne Raster) als wiederverwendbares Stück in einem eigenen Modul. Paket Z baut die Tempo-Spur mit derselben Bedienung und demselben Aussehen in einem eigenen Modul; der Hauptagent vereinigt beim Zusammenführen.
- **IPC:** Ändert sich das Layout des gemeinsamen Speichers (`osynth-ipc`), Versionsnummer erhöhen und im Bericht unter „Vertragsänderungen“ nennen. A (Parameter-Automation) und C (CC, Pitchbend) fassen beide Ereignisse zum Plugin an: neue Ereignisarten **anhängen**, bestehende nicht umnummerieren.
- **Selbsttest der Pakete untereinander** ist Sache des Hauptagenten. Bau so, dass deine Funktion ohne die anderen Pakete vollständig ist.

## Regeln (zusätzlich zu `docs/m1-plan.md` und `docs/arbeitsfluss-plan.md`)

- **Worktree, eigener Branch, eigenes `target/`.** Bauen mit `cargo build -p osynth -p osynth-plugin-worker` (immer beide zusammen) bzw. `cargo test -p <crate>`, nie den ganzen Workspace.
- **Ohren schützen:** Tests rendern offline, nichts hörbar abspielen. Wenn doch nötig: Ausgang −30 dB, Ausgangsschutz an. Steven trägt oft Kopfhörer.
- **Echtzeit:** im Audio-Thread keine Speicherreservierung, keine Locks, kein I/O, belegt mit `assert_no_alloc`-Tests.
- **Keine X11-Crates** (`cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` bleibt leer). Keine Systempakete. Keine fremden Plugin-Dateien ins Repo, nichts dekompilieren. Nichts außerhalb des Repos löschen.
- **Keine echten Monitore:** Bilder nur ohne Fenster über das Beispiel `ansicht` (`cargo run --release -p osynth --example ansicht -- <ordner> <breite> <höhe> <ppp> <szene>`), neue Szenen dort ergänzen. DP-2: 2259 × 1271 bei ppp 1,7. HDMI-A-1: 1920 × 1080 bei ppp 1,0. `tools/ui_shots.sh` benutzt nur der Hauptagent. Kein `pkill`; beende nur Prozesse, die du selbst gestartet hast (per PID). **Sieh dir deine Bilder selbst an** und bessere nach, bis sie wie mit Absicht gestaltet aussehen (Abstände, Fluchten, 1-px-Linien mit `theme::snap`, Zahlen mit `theme::zahl`/`theme::db`).
- **Bibliothek:** Tests nur in Temp-Ordnern (`OSYNTH_BIBLIOTHEK`), nie in Stevens echter `~/Musik/OSYNTH/Bibliothek/`.
- **Nicht anfassen:** `packaging/`, `design/logo/`, `tools/symbol-einrichten.sh`, fremde Branches und Worktrees.
- **Selfbound:** Status und Kommentare der Issues pflegt der Hauptagent. Subagents ändern dort nichts.
- **Git:** kleine Commits mit deutschen Nachrichten, die die Issue-Nummer nennen (z. B. „OSY-21: …“), Ende mit `Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`. Kein Remote, nichts pushen, nicht nach main mergen.
- **Keine Subagents starten.** Mach die Arbeit selbst.

## Abschlussbericht jedes Pakets

`docs/automation-steps-bericht-<paket>.md` auf deinem Branch: Branch und letzter Commit, was fertig ist (je Issue), wie getestet (Befehle und Ergebnis, auch Neustart und Export), Bilder (Pfade unter `docs/bilder/automation-steps/<paket>/`, DP-2 und HDMI-A-1), was offen ist und warum, Vertragsänderungen, Fragen an Steven (mit Logic- bzw. FL-Vorschlag), Testschritte für Steven von Hand (mit Ton: leise anfangen).
