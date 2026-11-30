# Bericht OSY-52 und OSY-53: Cycle auf die Auswahl, Spuren löschen

Branch `feat/osy-52-cycle-spuren`, Stand 30.11.2026. Nicht nach main gemergt.

## Fertig

### OSY-52: C setzt den Cycle auf die gewählten Clips

- **Clips gewählt:** C setzt den Cycle vom Anfang des ersten bis zum Ende des letzten gewählten Clips und schaltet ihn an. Das gilt für MIDI- und Audioclips. Loop-Clips zählen mit ihrer ganzen Länge im Arrangement, nicht nur mit einem Durchgang.
- **Noch einmal C** auf genau diesem Bereich bei laufendem Cycle: Der Cycle geht aus, der Bereich bleibt stehen. So bleibt C ein Schalter. Die Stelle lässt sich leicht ändern (siehe Fragen).
- **Ohne Auswahl:** C schaltet wie bisher an und aus, der Bereich bleibt.
- **Editor unten mit Fokus:** C setzt den Cycle auf die gewählten Noten (Logic „Locators by Selection“). Ohne Notenauswahl nimmt C den Clip im Editor, im Audio-Editor ebenso.
- **Rückgängig:** Der Cycle liegt im Projekt, jede Änderung landet also im Verlauf. Strg+Z holt den vorigen Cycle zurück.
- Code: neues Modul `crates/osynth/src/cycle.rs` (reine Funktionen und Unit-Tests). In `app.rs` ruft der Zweig `Taste::Cycle` sie auf, `App::cycle_bereich` sucht den Bereich aus.

### OSY-53: Spuren löschen

- **Strg+Rücktaste** löscht die ausgewählte Spur, auch wenn Clips gewählt sind (Logic: Cmd+Rücktaste). Neue Aktion `Taste::SpurLoeschen` in `tasten.rs`, Name „Spur löschen“ in `kuerzel.rs`; die Taste ist in den Einstellungen änderbar.
- **Entf** (und Rücktaste ohne Strg) löscht die Spur nur unter drei Bedingungen: Zuletzt wurde in ihren Spurkopf geklickt, es sind keine Clips gewählt, und der Fokus liegt im Arrangement. Jeder neue Mausdruck hebt das „zuletzt im Spurkopf“ auf. Sind Clips gewählt, löscht Entf wie bisher die Clips. Ein zweites Entf danach löscht nicht die Spur. Mit Fokus im Mixer löscht Entf wie bisher Busse, im Editor Noten.
- **Klick in den Spurkopf** hebt jetzt die Clip-Auswahl auf, damit Entf danach die Spur löscht und keine Clips auf einer anderen Spur. Die Stelle lässt sich leicht ändern (siehe Fragen).
- **Kontextmenü des Spurkopfs:** „Spur löschen“ gab es schon, es löschte aber direkt, ohne Plugin-Zustand und ohne Sidechain-Quellen zu bereinigen. Jetzt läuft es über denselben Weg wie die Kürzel und zeigt „Strg+Rücktaste“ an.
- **Plugins:** Vor dem Löschen holt OSYNTH die aktuellen Zustände der laufenden Plugins der Spur, wie beim Duplizieren (höchstens 2 s warten). Damit diese Zustände selbst keinen eigenen Rückgängig-Schritt erzeugen, übernimmt `Verlauf::plugin_zustand_uebernehmen` sie in den festen Stand. Strg+Z bringt die Plugins also mit dem Zustand von eben zurück. Die Engine beendet die Plugin-Prozesse der gelöschten Spur beim nächsten Abgleich; nach Strg+Z startet sie sie mit diesem Zustand neu.
- **Sidechain-Quellen**, die auf die Spur zeigen, fallen auf allen Kanälen weg (Spuren, Busse, Master) und kommen mit Strg+Z zurück. Sends zeigen nur auf Busse und sind nicht betroffen.
- **Danach** ist die Nachbarspur ausgewählt, wie in Logic die darunter, bei der letzten Spur die darüber.
- Code: `spuren::spur_loeschen` und `spuren::LoeschenWartet` in `spuren.rs`, Ablauf in `app.rs` (`spur_loeschen_anstossen`, `loeschen_pruefen`, `entf_loescht_spur`), Merker `Arrangement::kopf_geklickt` in `arrangement.rs`.

## Wie getestet

`OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo test -p osynth`: alles grün (115 Unit-Tests, alle Bedientests).

Neu:
- Unit-Tests: `cycle::tests` (Bereich der Clips mit Loop, der Noten mit Loop-Versatz, Schalterverhalten), `spuren::tests::loeschen_mit_sidechain_und_nachbar`, `verlauf::tests::plugin_zustand_ohne_schritt`, Kürzeltext „Strg+Rücktaste“ in `tasten::tests`.
- `tests/cycle_auswahl.rs` mit simulierter Maus und Tastatur. MIDI-Clip wählen, C setzt den Cycle genau auf 4–12, noch einmal C schaltet ihn aus, Strg+Z holt ihn zurück. Ein Audioclip ergibt 16–24, ein Audio-Loop-Clip die ganze Länge 32–48, zwei Clips mit Umschalt-Klick 4–48. Nach Esc schaltet C wieder nur. Im Editor setzt C den Cycle auf die Noten (Strg+A), ohne Notenauswahl auf den Clip.
- `tests/spur_loeschen.rs` mit simulierter Maus und Tastatur:
  - Entf nach Klick in den Spurkopf: Sidechain-Quellen fallen weg, der Nachbar ist gewählt, Strg+Z stellt das Projekt genau wieder her.
  - Mit gewähltem Clip löscht Entf den Clip, ein zweites Entf löscht keine Spur. Nach Esc löscht Entf keine Spur, auf der letzten Spur ist danach die darüber gewählt.
  - Strg+Rücktaste löscht auch mit gewähltem Clip. Strg+Z bringt die Spur mit Plugin, Zustand und Sidechain-Quelle zurück, Strg+Umschalt+Z löscht sie wieder.
  - Kontextmenü „Spur löschen“ mit Strg+Z.
  - Mit Fokus im Mixer löscht Entf keine Spur, im Editor löscht es die Noten.
- `tests/spur_loeschen_plugin.rs`: Das eigene CLAP-Test-Plugin läuft in einem echten Plugin-Prozess. Strg+Rücktaste beendet den Prozess (gezählt über `/proc`), Strg+Z startet ihn wieder (Status „läuft“). Fünf Läufe hintereinander waren grün.

Keine echten Monitore, nichts hörbar, Selfbound nicht angefasst.

## Offen und Hinweise

- **Plugins ohne Zustandsfunktion** (wie das Test-Plugin, das keine CLAP-state-Erweiterung hat): Das Löschen wartet dann die vollen 2 s, und die Engine meldet wie beim Sichern „Zustand von …: Plugin hat keine state-Erweiterung“. Echte Plugins (Serum, Pro-Q …) liefern ihren Zustand in Millisekunden. Läuft ein Löschen noch, zählt ein weiterer Löschbefehl nicht (doppelter Tastendruck).
- **Name des Kürzels C** in den Einstellungen bleibt „Cycle an/aus“. Ein längerer Name wie „Cycle an/aus, mit Auswahl auf die Auswahl“ hätte einen Test von Paket E (`tests/einstellungen.rs`) gebrochen, der den Namen wörtlich prüft. Wer ihn ändern will, muss den Test mitziehen.
- Die Plugin-Zustände, die fürs Löschen geholt werden, erzeugen keinen Verlauf-Schritt mehr. Beim Sichern und Duplizieren bleibt es wie bisher; dort entsteht weiter ein unsichtbarer Schritt. Das ließe sich mit demselben Aufruf angleichen. Weil parallel an Sichern und Laden gearbeitet wird, habe ich dort nichts geändert.

## Vertragsänderungen

Keine Brüche. Alle Erweiterungen sind additiv: `Taste::SpurLoeschen`, `Aktion::SpurLoeschen`, `Verlauf::plugin_zustand_uebernehmen`, das öffentliche Feld `Arrangement::kopf_geklickt`, die Konstanten `cycle::C_AUF_GLEICHEM_BEREICH_SCHALTET_AUS` und `arrangement::KOPF_KLICK_HEBT_CLIPAUSWAHL_AUF`.

## Fragen an Steven

1. **C auf demselben Bereich schaltet aus.** Ist der Cycle schon an und liegt genau auf der Auswahl, schaltet C ihn aus. Logics Befehl „Locators by Selection and Enable Cycle“ schaltet nie aus, Logics C ist aber ein reiner Schalter. Vorschlag: so lassen, dann bleibt C für dich ein Schalter und setzt bei neuer Auswahl den Bereich. Ändern: `C_AUF_GLEICHEM_BEREICH_SCHALTET_AUS = false` in `cycle.rs`.
2. **Klick in den Spurkopf hebt die Clip-Auswahl auf.** Dadurch löscht Entf danach sicher die angeklickte Spur und nicht einen Clip auf einer anderen Spur. Vorschlag: so lassen. Ändern: `KOPF_KLICK_HEBT_CLIPAUSWAHL_AUF = false` in `arrangement.rs`; dann löscht Entf nach einem Kopfklick weiter die gewählten Clips.
3. **Mehrmals Entf hintereinander.** Nach Entf im Spurkopf gilt die Nachbarspur als angeklickt, ein weiteres Entf löscht also auch sie. So verhält sich wiederholtes Cmd+Rücktaste in Logic. Vorschlag: so lassen, Strg+Z holt jede Spur einzeln zurück. Die Alternative wäre: Nach einem Löschen muss man erst wieder in einen Spurkopf klicken (eine Zeile in `App::loeschen_pruefen`).

## Testschritte für Steven von Hand

Kopfhörer: Kopfhörer-Modus an, Master leise anfangen (etwa −20 dB). Fürs Löschen und den Cycle muss nichts abspielen.

1. MIDI-Clip anklicken, **C** drücken: Der Cycle im Lineal liegt genau über dem Clip. Noch einmal **C**: Der Cycle geht aus. **Strg+Z**: Er ist wieder an.
2. Dasselbe mit einem Audioclip und mit einem Clip, den du am Loop-Griff verlängert hast: Der Cycle reicht über die ganze Länge.
3. Zwei Clips mit Umschalt-Klick wählen, **C**: Der Cycle reicht vom ersten Anfang bis zum letzten Ende. In eine leere Stelle klicken, **C**: Der Cycle schaltet nur an oder aus, der Bereich bleibt.
4. Doppelklick auf einen MIDI-Clip, im Editor ein paar Noten wählen, **C**: Der Cycle liegt über den Noten. Esc (Noten abgewählt), **C**: Der Cycle liegt über dem Clip.
5. Spur mit Plugin (z. B. Serum mit einem gewählten Preset) anlegen, in ihren **Spurkopf** klicken, **Entf**: Die Spur ist weg, die Spur darunter ist gewählt, ein offenes Serum-Fenster verschwindet mit dem Plugin-Prozess. **Strg+Z**: Die Spur ist zurück, Serum hat dasselbe Preset (Plugin-Fenster öffnen und prüfen).
6. Einen Clip auf einer Spur anklicken, **Strg+Rücktaste**: Die ganze Spur ist weg, nicht nur der Clip. Strg+Z.
7. Einen Clip anklicken, **Entf**: Nur der Clip ist weg. Noch einmal **Entf**: Nichts passiert.
8. Rechtsklick auf einen Spurkopf, „Spur löschen“, dann Strg+Z.
9. Sidechain: Kompressor auf dem Bass mit „Sidechain: Kick“, dann die Kick-Spur löschen. Das Sidechain-Feld zeigt keine Quelle mehr. Strg+Z: „Sidechain: Kick“ ist zurück.
10. In einen Spurkopf klicken, dann in den Mixer klicken, **Entf**: Keine Spur wird gelöscht (im Mixer bleibt Entf wie bisher).
