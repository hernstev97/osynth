# Bericht Paket C2: Bedienelemente, Spurkopf, Mixer, Geräte-Kette, Lautheit

Branch `feat/ui-mixer`. Stand 27.11.2026.

## Fertig

- `crates/osynth/src/widgets.rs`: Drehregler ein- und zweipolig wie `DAW.knob` (Bögen mit runden Enden, Kappe, Zeiger), vertikaler Fader mit Skala +6 … −40 und Kappe 26 × 38 (Strich weiß, bei Auswahl bernstein), Kappe 24 × 12 für die Kette, waagerechter Mini-Fader für den Spurkopf, Pegel senkrecht und waagerecht mit harten Grenzen (grün bis 74 %, gelb bis 90 %, rot darüber) und Spitzenmarke, M/S/R-Knöpfe, Knopfgruppen `.grp`, Auswahlfelder `.out`, Icons, Umbenennen an Ort und Stelle, Farbwahl.
- Umrechnungen: Faderweg wie `dbPos` in F (((dB + 60) / 66)^1,8, unten −∞). Pegelanzeige so gekrümmt, dass −6 dBFS genau bei 74 % (gelb) und 0 dBFS bei 90 % (rot) liegen. Spitzenhaltung: hält 1,5 s und fällt dann mit 20 dB/s; die Anzeige selbst fällt mit 26 dB/s. Beides wird pro Kanal einmal je Bild gerechnet, auch wenn der Kanal im Spurkopf und im Mixer zugleich zu sehen ist.
- `spurkopf.rs`: Signatur wie vereinbart. Name, Instrument, „→ Bus“ (Klick wählt den Ausgang), M/S/R, Pan, Mini-Fader mit Pegel, dB-Wert. Doppelklick auf den Namen benennt um, Rechtsklick auf den Farbbalken öffnet Farbe und Umbenennen.
- `mixer.rs`: Signatur wie vereinbart. Kanalzüge (Spuren, dann Busse) in einem waagerecht scrollenden Bereich. Das Mausrad scrollt dort waagerecht, über Fadern und Reglern ändert es den Wert. Der Master steht fest rechts, daneben die Felder „Lautheit“ und „Ausgangsschutz“.
  - Inserts: Klick öffnet das Fenster. Beim Überfahren erscheint links ein Umgehen-Knopf. Rechtsklick: Fenster, Umgehen, Entfernen. Ein Klick auf den leeren Slot öffnet das Plugin-Suchmenü. Ab fünf Geräten zeigt der vierte Slot „+N weitere“.
  - Sends: zwei Regler je Kanal. Ein Klick auf einen leeren Send wählt das Ziel. Rechtsklick: Ziel, vor/nach Fader, Aus, Entfernen.
  - Ausgang: Master, Busse oder „Neuer Bus“; Schleifen sind gesperrt.
  - Pan, Faderwert und Spitzenwert (Klick setzt den Spitzenwert zurück), M/S, Name in Spurfarbe (Klick wählt aus, Doppelklick benennt um, Rechtsklick öffnet Farbe).
  - Busse, auf die gesendet wird (Returns), zeigen wie in F keine eigenen Sends. Leerfläche, Rechtsklick: „Bus hinzufügen“.
  - Zusatzfunktionen für die Kopfzeile von C1: `mixer::kopf_info`, `mixer::kopf_rechts` („+ Bus“), `geraete::kopf_info`.
- `geraete.rs`: Signatur wie vereinbart.
  - Links die Kurzform des Kanalzugs: Eingang, Ausgang (wählbar), Fader mit Pegeln, dB.
  - Geräte mit Kopf: Ein/Aus, Name, Format, Zustand, Fenster-Knopf. Ein Doppelklick auf den Kopf öffnet das Fenster ebenfalls.
  - Den Kopf ziehen ordnet die Geräte neu (bernsteinfarbene Einfügemarke). Rechtsklick: Fenster, Umgehen, Entfernen.
  - Preset-Zeile bei Instrumenten.
  - Bis zu 8 Makros. „+ Makro“ ordnet einen Parameter per Suche oder „Lernen“ zu (im Plugin-Fenster einen Regler bewegen). Werte gehen über `Befehl::PluginParameter` und ins Modell (`Plugin.parameter`).
  - Das „+“ am Ende öffnet das Plugin-Suchmenü. `PluginInfo` lässt sich per egui-Drag&Drop in die Kette oder auf Insert-Slots ziehen.
- Plugin-Suchmenü nach Stevens Entscheidung: Suchfeld oben, darunter Instrumente/Effekte, nach Hersteller gruppiert, Enter nimmt den ersten Treffer. Die Liste kommt einmal im Hintergrund aus `osynth_plugin_host::suchen()`. Die Vorschau setzt eine feste Liste mit `geraete::plugin_liste_setzen`.
- Plugin-Zustände: Im Insert zeigt ein Punkt den Zustand (bernstein = Neustart, rot = Fehler, grau = lädt), der Text steht im Tooltip. Im Gerät steht der Zustand im Kopf, dazu eine Warnzeile („Abgestürzt, startet neu. Spur spielt ohne.“ bzw. die Fehlermeldung).
- `lautheit.rs`:
  - Lautheit: großer integrierter LUFS-Wert und ein Verlauf der Kurzzeit-Lautheit über 30 s, den die Oberfläche alle 0,25 s sammelt, solange abgespielt wird. Die gestrichelte Linie zeigt den integrierten Wert. Dazu Kurzzeit, True Peak und Dynamik (LRA). Die LRA rechnet die Oberfläche aus dem Verlauf (EBU R 128 vereinfacht).
  - Ausgangsschutz: Bereit/Ausgelöst mit Grund, Knopf „Ausgang freigeben“ (`Befehl::SchutzZuruecksetzen`), Grenze +6,0 dBFS, Reaktion < 1 ms, Zähler der Auslösungen.
- `examples/vorschau_mixer.rs`: Demo-Projekt mit den Daten aus `common.js`, ohne den Rest der App.
  - `VORSCHAU=kette` startet im Reiter Geräte. `VORSCHAU_ZUSTAND=1` zeigt Neustart, Fehler und einen ausgelösten Schutz. `VORSCHAU_SPUREN=40` misst die CPU-Zeit je Bild.
  - Tasten: F1 Reiter, F2 Zustände, F4 40 Spuren.

## Tests

- `cargo test -p osynth`: 19 Unit-Tests plus 3 Bedien-Tests, alle grün.
  - Unit-Tests: dB ↔ Faderweg, Rundung und Text, Pan-Text, Reglerwinkel, Pegel-Farbgrenzen, Spitzenhaltung, Rücklauf, Pixelraster, Schleifenerkennung, Auswahl, Einfügen/Verschieben, Suche, Makrospalten, LRA.
  - Bedien-Tests (`tests/bedienung_c2.rs`, egui ohne Bildschirm): Mini-Fader ziehen, Doppelklick auf den Mixer-Fader setzt 0 dB, Mixer und Kette mit 40 Spuren, Klick auf den Namen wählt aus.
- `cargo clippy -p osynth --lib --examples`: ohne Warnungen in `osynth`.
- `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"`: leer. Beim Fotografieren hatte der Prozess 0 X11-Verbindungen.
- Leistung mit 40 Kanalzügen (Release, DP-2, voller Bildschirm): CPU je Bild im Median 2,0–2,4 ms, 95 % unter 3 ms, höchstens 3,7 ms.
- Screenshots in `docs/bilder/m1-ui/`:
  - `c2-mixer-*`, `c2-kette-*`: DP-2 bei 1,7 und HDMI-A-1 bei 1,0
  - `c2-zustaende-*`: Plugin-Neustart, Plugin-Fehler, Schutz ausgelöst
  - `c2-40-spuren-DP-2`
  - `c2-vergleich-mixer.png`, `c2-vergleich-kette.png`, `c2-vergleich-haupt-gesamt.png`: oben F, unten die Vorschau
- Aufgenommen mit dem Ablauf von `tools/ui_shots.sh` (kwin_move + kwin_shot), aber mit längerer Wartezeit, damit sich der Lautheitsverlauf füllt.

## Abweichungen von F, die bleiben

- Makrowerte stehen in Prozent da („62 %“) statt im Plugin-Format („1,8 kHz“). Das Modell kennt den Anzeigetext nicht (`ParamInfo.text` gibt es nur im Host).
- Ohne CPU-Anteil je Gerät und in der Kopfzeile: `Status` liefert ihn nicht.
- In der Preset-Zeile steht „—“: Den Preset-Namen meldet noch niemand. Die Pfeile ◂ ▸ fehlen, weil es noch keinen Befehl zum Preset-Wechsel gibt.
- Kanal-EQ mit Kurve und Kompressor mit Gain-Reduction aus F sind interne Geräte und gehören nicht zu M1; hier sehen alle Geräte gleich aus (Makros).
- Makrofarben laufen der Reihe nach durch, F wählt sie je Makro.
- „Kopfhörer-Modus an“ aus F fehlt im Schutz-Feld: Diese Einstellung steht in keinem Vertrag.

## Offen

- Die Inter-Schnitte in `crates/osynth/fonts` haben kein `→` (U+2192), kein `∞` (U+221E) und kein `◂`. Den Pfeil zeichne ich als Icon. `−∞` fällt auf Ubuntu Light aus egui zurück und ist dünner als der Rest. Vorschlag: die Inter-Schnitte mit diesen Zeichen neu erzeugen (gemeinsame Datei, nicht meine).
- Den Ausgang wählt man per Menü. Den Eingang zeige ich nur an: Eine Liste der Eingänge (JACK-Ports) gibt es im Vertrag noch nicht.
- Fader und Pan nehmen noch keine Zahleneingabe an (Doppelklick setzt auf 0 dB zurück, wie gefordert).
- Der Scrollbalken des Mixers erscheint erst beim Überfahren (egui-Standard).

## Vertragsänderungen

- `theme::pan` rechnet jetzt wie `fmtPan` in F in Prozent (±100: 0,18 → „R18“, −0,1 → „L10“). Vorher ±50; das widersprach dem eigenen Doc-Kommentar und F.
- Keine Änderungen an Modell, Engine oder Host. Neue öffentliche Helfer für C1: `mixer::{KanalId, kanal, kanal_mut, bus_anlegen, ausgang_menue, kopf_info, kopf_rechts}`, `geraete::{kopf_info, plugin_liste, plugin_liste_setzen, plugin_einfuegen, plugin_auswahl, fenster_oeffnen}`, `widgets::*`.
- Auswahl: Ein Klick auf einen Bus setzt `auswahl.bus = Some(id)` und `auswahl.spur = None`. Der Master setzt `auswahl.bus = Some("master")`. Die Geräte-Kette zeigt die Spur, sonst den Bus bzw. den Master.
- `Befehl::PluginFensterOeffnen.plugin_id` und `Status.plugins` benutze ich mit der Instanz-ID (`Plugin.id`).
- Wünsche an die Verträge:
  - `Status`: CPU je Plugin
  - Modell oder Ereignis: Anzeigetext und Standardwert eines Parameters
  - Preset-Name und Befehl zum Preset-Wechsel
  - Liste der Eingänge

## Fragen an Steven (jeweils mit Vorschlag)

1. **Makro zuordnen:** Gebaut ist ein Klick auf „+ Makro“ mit Parametersuche oder „Lernen“ (Regler im Plugin-Fenster bewegen). Ableton macht das per „Map“-Modus, Logic per Smart Controls mit „Learn“. Vorschlag: so lassen, später zusätzlich ein Rechtsklick auf den Parameter im Plugin-Fenster, sobald das Hosting das meldet.
2. **Sends:** Gebaut sind zwei Send-Plätze je Kanal mit frei wählbarem Ziel (Logic). F legt eher nahe, dass jeder Return-Bus auf jedem Kanal einen Regler hat (Ableton: „Hall“/„Delay“ überall). Vorschlag: Ableton-Weise, denn sie passt zu F und braucht keine Zielwahl. Welche Variante?
3. **Pegel eines neuen Sends:** −12 dB (Logic nimmt 0 dB). Vorschlag: −12 dB lassen.
4. **Vor-Fader-Send:** Bernsteinfarbener Bogen. Vorschlag: so lassen.
5. **Farbe von M aktiv:** Bernstein (F: „Amber für aktive Zustände“), S gelb, R rot. Logic nimmt für M Blau. Vorschlag: Bernstein.
6. **Umgehen im Mixer:** Beim Überfahren erscheint links im Slot ein Ein/Aus-Knopf (Logic). Umgangene Plugins stehen grau. Vorschlag: so lassen.
7. **Kanal umbenennen und Farbe:** Doppelklick auf den Namen, Rechtsklick für Farbe (Logic). Vorschlag: so lassen.
8. **Rechtsklick-Menüs:** Insert (Fenster, Umgehen, Entfernen), Send (Ziel, vor/nach Fader, Aus, Entfernen), Gerätekopf (Fenster, Umgehen, Entfernen), Makro (Umbenennen, Zuordnung lösen), Mixer-Fläche (Bus hinzufügen). Fehlt etwas?
9. **Master im Mixer:** Bleibt beim Scrollen fest rechts stehen (die Busse scrollen mit). Vorschlag: so lassen.
10. **Kopfhörer-Modus:** F zeigt ihn im Schutz-Feld. Was soll er tun? Vorschlag: eine niedrigere Grenze (z. B. 0 dBFS) und ein Lautstärkedeckel am Ausgang. Das bräuchte einen Engine-Befehl.
11. **Lautheitsverlauf:** 30 s, Skala 0 bis −24 LUFS, die gestrichelte Linie ist der integrierte Wert. Lieber ein festes Ziel (z. B. −14 LUFS für Streaming)?
12. **Mehr als vier Inserts im Mixer:** Der vierte Slot zeigt „+N weitere“ mit Liste. Logic lässt die Slots wachsen. Vorschlag: so lassen, die ganze Kette steht im Reiter Geräte.

---

# Runde 2 (27.11.2026, nach Merge von main bis 76d4145)

## Fertig

- **Sends je Return-Bus (Entscheidung 5):**
  - Busse mit `Bus.ist_return` bekommen auf jeder Spur und jedem Gruppen-Bus automatisch einen Send-Regler mit dem ersten Wort des Busnamens („Hall Return“ → „Hall“).
  - Einen `Send` im Modell gibt es erst, wenn der Regler bewegt wird; bis dahin steht er auf −∞. Doppelklick/Strg-Klick setzt auf −∞ zurück (wie Ableton).
  - Rechtsklick am Regler: Vor dem Fader, Aus, Zurücksetzen (−∞). Ein Eintrag entsteht nur, wenn wirklich etwas umgestellt wird.
  - Zielwahl gibt es nicht mehr. Returns selbst und der Master zeigen keine Sends (wie F).
  - Würde ein Gruppen-Bus mit seinem Send eine Schleife bilden, ist der Regler gedimmt und zeigt den Grund beim Überfahren.
  - Raster: bis 2 Returns zwei Regler je Reihe (wie F), ab 3 Returns drei je Reihe, höchstens zwei Reihen. Weitere Returns liegen hinter „+N“ in einem kleinen Menü mit denselben Reglern. Alle Kanalzüge reservieren dieselbe Höhe, damit die Fader fluchten.
  - Bus als Return: Rechtsklick auf den Busnamen öffnet „Return-Bus“ zum Anhaken. Wird die Markierung aufgehoben, verschwinden die Sends aller Kanäle auf diesen Bus.
  - „+ Bus“ in der Kopfzeile und Rechtsklick auf die freie Mixer-Fläche fragen „Return-Bus“ (heißt „Return 1“ …) oder „Gruppen-Bus“ („Bus 1“ …).
  - Neue Helfer: `mixer::{returns, BusArt, bus_anlegen_als, return_setzen, send_raster}`.
- **Taste „I“ (Mithören, Entscheidung 9):**
  - Nur auf Audiospuren. Im Spurkopf als vierte Taste rechts von R (M S R I wie Logic); bei MIDI-Spuren bleibt der Platz frei, damit M/S/R untereinander fluchten.
  - Im Kanalzug: M S I, drei schmalere Tasten.
  - Aktiv in Blau `#4a87d3` (Spurpalette, `widgets::MITHOEREN_AN`) mit weißer Schrift: Bernstein ist schon M aktiv, Gelb S, Rot R. Logics Orange wäre neben dem Bernstein von M kaum zu unterscheiden.
- **Lautheit:**
  - Klick auf den großen Wert sendet `Befehl::LautheitZuruecksetzen`. Beim Überfahren erscheinen eine Hand und der Hinweis „Klicken: integrierte Lautheit neu beginnen“.
  - LRA kommt aus `Status.lra`, solange der Wert > 0 ist, sonst aus dem eigenen Verlauf.
  - `lautheit::lautheit` hat dafür `engine` als vierten Parameter bekommen; nur der Mixer ruft die Funktion auf.
- **Kopfhörer-Modus (Entscheidung 6):**
  - Zeile „Kopfhörer-Modus an/aus“ (Klick auf den Wert) und „Lautstärkedeckel −12,0 dB“: Ziehen ändert ihn, Umschalt fein, Mausrad ±0,5 dB, Doppelklick −12 dB, Bereich −40 … 0 dB. Bei „aus“ ist der Deckel gedimmt.
  - Jede Änderung geht als `Befehl::KopfhoererModus`, beim ersten Bild einmal der Standard (an, −12 dB).
  - Der Zustand liegt als Programmeinstellung in `lautheit::Kopfhoerer`, gelesen und gesetzt mit `lautheit::kopfhoerer(ctx)` / `lautheit::kopfhoerer_setzen(ctx, engine, k)`, vorerst im egui-Speicher. Die App-Einstellungen sollen ihn beim Start setzen und beim Beenden sichern.
  - Grenze kommt aus `Status.schutz_grenze_db`, der Zähler aus `Status.schutz_ausloesungen`; der eigene Zähler ist entfallen.
- **CPU je Gerät:**
  - Aus `Status.plugin_cpu`, im Gerätekopf vor dem Fenster-Knopf („4,1 %“).
  - Die Summe gibt es über `geraete::kopf_info_mit_cpu(projekt, auswahl, status)` („Bass · 4 Geräte · CPU 6,0 %“). `kopf_info` bleibt unverändert für C1.
- **Makros aus `Engine::plugin_parameter`:**
  - Anzeigetext des Plugins („1,8 kHz“; ein Bindestrich vor Ziffern wird zum Minuszeichen). Beim Ziehen und solange der Text noch nicht zum Wert passt, stehen Prozent da.
  - Doppelklick/Strg-Klick setzt auf `ParamInfo.standard`.
  - Die Parameterliste beim Zuordnen kommt aus dem Plugin, sonst aus dem Modell.
  - Abgefragt wird zwischengespeichert: alle 0,5 s, nach einer Makroänderung nach 0,1 s, nur für Geräte mit Makros und nur im Reiter Geräte.
  - Fehlt der Parameter im Modell, legt das erste Bewegen ihn in `Plugin.parameter` an.
- **Neu starten (Entscheidung 18):**
  - Bei `PluginZustand::Fehler` zeigt das Gerät in der Warnzeile einen Knopf „Neu starten“ (`Befehl::PluginNeuStarten`), ebenso der Rechtsklick auf den Gerätekopf und auf den Insert im Mixer.
  - Der Tooltip am Insert nennt „Rechtsklick: Neu starten“.
  - `PluginZustand::Laedt` zeigt ruhig „lädt …“ in Grau im Gerätekopf und einen grauen Punkt im Insert.

## Tests und Belege

- `cargo test -p osynth`: 34 Tests in der Bibliothek (davon 25 aus C2, neu: Return-Busse, Send-Raster, Kopfhörer-Deckel, Makrotexte und CPU-Text) und 3 Bedien-Tests, alle grün.
  - Seit dem Merge braucht `osynth` die Fremdquellen von `osynth-stretch`. Im Worktree fehlen sie; mit `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party` baut alles.
- `cargo clippy -p osynth --lib --examples --tests`: keine Hinweise in `crates/osynth`. Die übrigen Hinweise liegen in Engine, Stretch, Plugin-Host und Projektstand.
- Screenshots in `docs/bilder/m1-ui/` neu aufgenommen:
  - `c2-mixer-*`, `c2-kette-*`, `c2-vergleich-*`
  - `c2-zustaende-mixer-DP-2.png`: I aktiv bei Vocal Chop, Neustart/Fehler-Punkte, Schutz ausgelöst mit 1 ×, Grenze 0,0 dBFS im Kopfhörer-Modus
  - `c2-zustaende-kette-DP-2.png`: „lädt …“, „Fehler“ mit „Neu starten“, CPU je Gerät
  - Beim Fotografieren: 0 X11-Verbindungen.
- Die Vorschau zeigt die Makrotexte weiter in Prozent: Die Engine ohne Audio hat keine laufenden Plugins und liefert keine Parameter. Der Weg über `plugin_parameter` ist mit einem Unit-Test für die Textaufbereitung belegt.

## Offen

- `Befehl::PluginNeuStarten`, `KopfhoererModus` und `LautheitZuruecksetzen` sind laut Engine-Vertrag „noch ohne Wirkung“. Die Oberfläche sendet sie; die Wirkung kommt mit Paket A.
- Beim Wechsel der ausgewählten Spur `Befehl::SpurAusgewaehlt` zu senden, überlasse ich C1 (App/Auswahl). Der Mixer ändert nur `Auswahl`.
- Preset-Name und Preset-Wechsel stehen weiter aus (Preset-Zeile zeigt „—“).

## Bedienentscheidungen dieser Runde (nach Logic, Steven schläft, bitte bestätigen)

1. Neuer Bus: Auswahl „Return-Bus“ (Name „Return N“) oder „Gruppen-Bus“ („Bus N“). Logic nennt beides „Aux“; die Wörter folgen Logics Sprachgebrauch für Send-Ziele und Summen.
2. Send-Regler zurücksetzen per Doppelklick auf −∞ (Ableton) statt auf 0 dB (Logic: Wahl-Klick 0 dB). So wird nie aus Versehen voll auf den Hall geschickt.
3. Hebt man die Return-Markierung auf, löscht das die Sends auf diesen Bus, damit nichts unsichtbar weiterklingt.
4. Mehr als 6 Returns: „+N“ öffnet ein kleines Menü mit den übrigen Send-Reglern.
5. I aktiv in Blau statt Logic-Orange (Abgrenzung zu M in Bernstein). I steht rechts von R, bei MIDI-Spuren bleibt der Platz frei.
6. Kopfhörer-Deckel: Ziehen/Mausrad in 0,5-dB-Schritten, Bereich −40 … 0 dB.
7. „Neu starten“ als Knopf in der Warnzeile des Geräts und im Rechtsklick-Menü von Gerätekopf und Insert. Logic hat dafür keinen eigenen Ort; die Warnzeile ist der sichtbarste ruhige Platz.
8. Makro-Doppelklick setzt auf den Standardwert des Plugins (Logic: Wahl-Klick).

## Hinweise für C1 / Hauptagent

- Kopfzeile Geräte: besser `geraete::kopf_info_mit_cpu(projekt, auswahl, &status)` statt `kopf_info` (zeigt CPU wie F).
- Kopfzeile Mixer: `mixer::kopf_rechts` öffnet jetzt das Menü Return/Gruppe und gibt die ID des neuen Busses zurück, wenn einer angelegt wurde. Die Signatur ist gleich geblieben.
- Programmeinstellungen: `lautheit::kopfhoerer` / `kopfhoerer_setzen` beim Start und Beenden benutzen.
