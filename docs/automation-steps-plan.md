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

**Die Hauptkopie dieses Dokuments liegt unter `/home/stevenh/projects/daw/docs/automation-steps-plan.md`** (absoluter Pfad, nicht die Kopie in deinem Worktree). Sie wird nachgetragen, sobald Steven geantwortet hat. **Lies diesen Abschnitt dort neu, bevor du mit sichtbaren Teilen anfängst, und danach noch einmal, bevor du deinen Bericht schreibst.** Solange unter einem Punkt „offen“ steht: zuerst alles ohne sichtbare Folgen bauen (Modell, Engine, Tests). Ist dann immer noch „offen“, bau den Vorschlag als klar getrennte, leicht änderbare Stelle und schreib das in deinen Bericht.

Die Entwürfe zu den Fragen liegen unter `design/automation-steps/` (`frage-steps.png`, `frage-automation.png`, `frage-drummer.png`, jeweils oben Vorschlag A, unten Alternative B; HTML daneben).

- **F1. Wie der Step-Sequencer im Arrangement lebt: offen.** Vorschlag A: Muster-Clips auf einer Spur (wie Logics Pattern-Regionen), bearbeitet unten im Reiter „Editor“ als Step-Sequencer im FL-Stil. Die Leiste „Steps“ links listet die Muster des Projekts zum Hineinziehen. Alternative B: globale Muster wie in FL, die alle Spuren steuern.
- **F2. Wo die Automation sitzt: offen.** Vorschlag A: Unterspuren unter der Spur, Modus im Spurkopf, Taste A blendet ein und aus, Parameterwahl im Kopf der Unterspur. Alternative B: genau wie Logic über den Clips.
- **F3. Wie der Drummer aussieht: offen.** Vorschlag A: Drummer und Steps in einer Ansicht (Drummer-Clip = Muster-Clip mit eingeschaltetem Drummer; Feld, Regler und die geschriebenen Steps nebeneinander). Alternative B: eigener Editor wie Logic Drummer ohne Steps.
- **F4. Was in einer Zeile des Step-Sequencers klingt: offen.** Vorschlag: eingebautes Drum-Kit (eine Zeile = ein Sample aus der Bibliothek mit Lautstärke, Pan, Tonhöhe), dazu auf Spuren mit Plugin-Instrument Zeilen als Noten.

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
