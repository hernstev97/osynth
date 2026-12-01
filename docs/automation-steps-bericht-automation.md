# Bericht Paket A: Automation wie in Logic (OSY-21)

Branch `feat/osy-21-automation`. Letzter Code-Commit ist `8004ff0`, danach kommt nur noch der Commit dieses Berichts.

## Kurz

Automation ist durchgehend gebaut: Modell, Engine, Aufzeichnen, Bearbeiten und die Unterspuren nach Entscheidung 36.

- **Ziele:** Lautstärke, Pan, Stumm, jeder Send und jeder Plugin-Parameter, auf Spuren, Bussen und dem Master.
- **Modi:** Aus, Read, Touch, Latch, Write, je Kanal. Das Feld sitzt im Spurkopf und im Kanalzug des Mixers.
- **Unterspuren:** Taste A bzw. der Knopf „A  Automation“ blendet sie ein. Je Kurve eine Unterspur mit Parameterwahl und aktuellem Wert, darunter „+ Parameter“.
- **Bearbeiten:** Punkte setzen, ziehen, löschen, Gummiband, Linien mit dem Stift, gebogene Strecken. Die Werkzeuge „Automation-Auswahl“ und „Automation-Kurve“ sind wählbar.
- **Aufzeichnen:** mit Fader, Pan, Sends und Stumm in Spurkopf und Mixer, mit Makroreglern und mit den Reglern im Fenster des Plugins.
- **Latenzausgleich:** Die Engine liest jede Kurve an der Stelle der Zeitachse, zu der das Signal gehört, das gerade am Fader oder am Plugin anliegt.

Alles ist offline getestet, nichts davon habe ich hörbar abgespielt.

## Was fertig ist

### Modell (`crates/osynth-modell/src/automation.rs`)

- `Kanal.automation` mit `modus` und `kurven`. Eine Kurve hat ein Ziel (`Lautstaerke`, `Pan`, `Stumm`, `Send { send }`, `Parameter { plugin, param }`) und Punkte.
- Ein Punkt hat `schlag`, `wert` und `form`. Die Form beschreibt die Strecke bis zum nächsten Punkt: gerade, Sprung (Wert halten), Bogen, S-Bogen. Zwei Punkte auf demselben Schlag sind ein Sprung.
- Werte sind normiert 0…1 auf der Skala des Ziels. Für Lautstärke und Sends ist das der Weg des Faders (dieselbe Kennlinie wie in `widgets.rs`, ein Test vergleicht beide). Eine gerade Linie in der Unterspur ist damit eine gerade Fahrt des Faders, wie in Logic.
- Standard ist Read. Ohne Kurven im Modus Read steht nichts in `projekt.json`. Alte Projekte laden unverändert und bleiben beim Sichern bytegleich (Test `feld_additiv`).
- Eine Kurve ohne Punkte ist eine leere Unterspur und wirkt nicht.
- `Kurve::ausduennen` (Ramer-Douglas-Peucker) für aufgezeichnete Fahrten.

### Engine (`crates/osynth-engine/src/automation.rs`)

- Die Steuerung übersetzt die Kurven je Kanal und gibt sie wie eine Clip-Liste an den Audio-Thread. Der Audio-Thread schlägt nur nach, er reserviert nichts und nimmt keine Sperre.
- **Lautstärke, Pan, Stumm, Sends:** Mit Automation rechnet der Kern den Kanal in Stücken von 16 Samples und fährt dazwischen eine Rampe. Kurven folgen ohne Zipper. Ein Sprung oder ein Stumm ist nach höchstens 16 Samples (0,33 ms bei 48 kHz) vollzogen und knackt nicht. Ohne Automation bleibt es bei einem Stück je Block, der Bitgleich-Test aus dem Routing-Paket ist unverändert grün.
- **Plugin-Parameter:** Ereignisse mit Sample-Versatz im Block an CLAP und VST3, auf einem Raster von 64 Samples und nur bei geändertem Wert. Ein Sprung bekommt ein eigenes Ereignis genau auf seinem Sample. Die IPC und der Worker konnten Parameter mit Versatz schon, ich musste dort nichts umbauen.
- **Latenzausgleich:** Der Graph merkt sich je Kanal und je Gerät, wie alt das Signal dort ist. Eine Zeitspur im Kern weiß, welche Stelle der Zeitachse wann aus den Quellen kam, auch über Start, Stop, Sprünge und den Cycle. Schläge und Samples rechnet nur `Zeitachse` um, eine eigene Tempo-Formel gibt es nicht.
- **Halten:** `Befehl::AutomationHalten` nennt die Ziele, die gerade von Hand geführt werden. Deren Kurven wirken so lange nicht.
- **Stumm per Kurve** schaltet wie die Taste auch die Sends des Kanals. Die Solo-Regeln gelten weiter.

### Aufzeichnen (`crates/osynth/src/automation/aufzeichnung.rs`)

- **Read:** Ein gehaltener Regler gilt, solange du ihn hältst. Danach gilt wieder die Kurve. Geschrieben wird nichts.
- **Touch:** schreibt, solange gehalten wird. Beim Loslassen springt die Kurve zurück auf das, was vorher dort stand.
- **Latch:** schreibt nach dem Loslassen mit dem letzten Wert weiter bis Stop.
- **Write:** überschreibt bei laufender Wiedergabe jede Kurve des Kanals, auch ohne Berührung. Nach Stop wechselt der Kanal auf Touch (Logic-Vorgabe).
- Gibt es für einen bewegten Regler noch keine Kurve, legt OSYNTH die Unterspur an (Entscheidung 36).
- Am Ende eines Durchgangs wird ausgedünnt. Im Bedientest werden aus einer Fahrt über 0,9 s höchstens 14 Punkte, in den Unit-Tests aus 61 Bildern höchstens 6.
- Eine Aufzeichnung ist ein Rückgängig-Schritt.
- Quellen: Fader, Pan und M im Spurkopf, Fader, Pan, M und Sends im Mixer, der Fader in der Geräte-Kette, die Makroregler, und die Regler im Fenster des Plugins. Für das Plugin-Fenster reicht der Host jetzt die Gesten durch (CLAP gesture begin/end, VST3 beginEdit/endEdit) als `Ereignis::ParameterGeste`.
- Bei Read bewegen sich Fader, Pan, M, Sends und Makroregler mit.

### Bearbeiten (`crates/osynth/src/automation/kurvenpunkte.rs`)

Das Modul ist für sich benutzbar: Es bekommt eine Fläche, die Zeitachse, das Raster, ein Werkzeug und eine Liste von Punkten. Paket Z kann die Tempo-Spur damit bauen oder beim Zusammenführen vereinen.

| Werkzeug | Was es in einer Unterspur tut |
|---|---|
| Zeiger | Klick setzt einen Punkt (auf der Linie genau auf ihr). Ziehen verschiebt die gewählten Punkte gemeinsam. Ziehen im Leeren wählt mit dem Gummiband, Umschalt fügt hinzu. Doppelklick löscht. |
| Stift | Klick setzt einen Punkt, Ziehen zeichnet frei, Umschalt+Ziehen zieht eine Gerade. |
| Automation-Auswahl | Ziehen wählt alle Punkte eines Zeitbereichs. Ziehen an einem gewählten Punkt verschiebt sie. |
| Automation-Kurve | Eine Strecke senkrecht ziehen biegt sie, waagrecht ziehen macht ein S. Doppelklick macht sie gerade. |

Dazu: Alt+Umschalt hebt das Raster beim Ziehen auf. Entf löscht die Auswahl, Strg+A wählt alle Punkte der Unterspur. Rechtsklick öffnet ein Menü (Punkt löschen, Form der Strecke). Ein Punkt überholt seine Nachbarn nicht. Alles geht mit Strg+Z zurück. Auf Clips wirken die beiden Automation-Werkzeuge wie der Zeiger.

### Sichtbar (Entscheidung 36)

- Knopf „A  Automation“ in der Arrangement-Leiste, an = Bernstein, und Taste A (im Reiter Kürzel als „Automation ein/aus“ änderbar).
- Unterspuren unter den Clips der Spur. Die Clips behalten ihre Höhe und bleiben bedienbar.
- Kopf der Unterspur: Parameterwahl als Auswahlfeld, rechts der aktuelle Wert. Im Menü stehen Lautstärke, Pan, Stumm, die Sends und die Parameter der Plugins mit Suche. Unten „Alle Punkte löschen“ und „Unterspur entfernen“.
- „+ Parameter“ steht unter Spuren mit Unterspur und unter der ausgewählten Spur.
- Modusfeld im Spurkopf rechts in der zweiten Zeile, Farben wie Logic: Read grün, Touch, Latch und Write rötlich, Aus grau. Dasselbe Feld sitzt im Kanalzug des Mixers unter dem Ausgang.
- Clips verschieben lässt die Automation stehen (Logic-Vorgabe, siehe Frage 1).

### Klartext im Versionsvergleich (`crates/projektstand/src/vergleich/automation.rs`)

Beispiele aus den Tests:

- „Automation Lautstärke auf ‚Lead‘ neu (2 Punkte)“
- „Automation Lautstärke auf ‚Lead‘ geändert (3 Punkte statt 2)“
- „Automation ‚Serum 2‘ › Filter Cutoff auf ‚Lead‘: Unterspur angelegt“
- „Automation auf ‚Lead‘: Modus Read → Touch“
- „Automation Send → ‚Hall‘ auf ‚Lead‘ neu (1 Punkt)“
- „Automation Lautstärke auf ‚Lead‘ gelöscht“

## Wie getestet

Fremdquellen für `osynth-stretch` liegen nur in der Hauptkopie. Ich habe überall mit `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party` gebaut.

```sh
cargo build -p osynth -p osynth-plugin-worker
cargo test --no-fail-fast -p osynth -p osynth-engine -p osynth-modell -p projektstand \
  -p osynth-ipc -p osynth-plugin-host -p osynth-plugin-worker -p osynth-testplugin
cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"   # leer
```

Ergebnis des letzten Laufs: **427 bestanden, 0 fehlgeschlagen, 2 ignoriert, 74 Testprogramme.** Ignoriert sind `geraete_und_verkabelung` (braucht PipeWire) und ein Code-Beispiel im Doc-Kommentar. Je Crate: osynth 252, osynth-engine 124, projektstand 27, osynth-modell 17, osynth-ipc 4, osynth-plugin-host 3.

Ein früherer Gesamtlauf hatte einen Fehlschlag. Laut Hauptagent war das die geteilte Sperre des Demo-Ordners zwischen den Worktrees. Ich habe `OSYNTH_DEMO_ORDNER` wie in `86cf069` übernommen und danach zwei Gesamtläufe ohne Fehlschlag gehabt.

### Engine (`crates/osynth-engine/tests/automation.rs`, 10 Tests)

| Test | misst |
|---|---|
| `lautstaerke_folgt_der_kurve_ohne_zipper` | Fahrt 0 dB → −12 dB über einen Schlag. Größte Abweichung von der Kurve unter 1e−4, am Ende jedes 16-Sample-Stücks unter 2e−6. Kein Schritt größer als das 1,5-fache der Kurvensteigung. Modus Aus: fester Fader. |
| `gebogene_kurve_und_sprung_form` | Bogen, Sprung-Form und S-Bogen liegen auf der Kurve. |
| `stumm_und_sprung_ohne_knacken` | Stumm beginnt im Stück vor Schlag 1, größter Schritt 1/16. Der Send vor dem Fader ist mit stumm. |
| `pan_und_send_folgen` | Pan springt auf links, der Send fährt aus dem Nichts auf −6 dB. |
| `halten_gibt_den_regler_frei` | Gehalten gilt der Fader, losgelassen wieder die Kurve, ohne Knacken. Neue Punkte wirken ohne Neuaufbau. |
| `cycle_springt_mit` | Jeder Durchgang des Cycle beginnt wieder oben. |
| `latenzausgleich_am_fader` | Gerät mit 1000 Samples Latenz vor dem Fader, daneben eine Spur ohne Latenz. Der Klang wechselt an derselben Stelle wie die Kurve. Liegt die Kurve falsch, stünde 1000 Samples lang ein falscher Wert da. |
| `plugin_parameter_zeitgenau_mit_latenz` | Test-Plugin „Pegel“ hinter „Verzögerung 64“: Der Parameter wechselt auf das Sample genau mit dem Klang (Vergleich mit `assert_eq!` je Sample). Ebenso, wenn die Latenz auf einer anderen Spur liegt. Eine Fahrt kommt als Treppe mit 64 Samples an. |
| `automation_reserviert_nichts` | 1200 Blöcke mit allen fünf Zielen, neuen Kurven und Halten zwischen den Blöcken unter `assert_no_alloc`: 0 Reservierungen. |
| `export_wie_wiedergabe_und_nach_dem_laden` | WAV-Export gegen offline gerenderte Wiedergabe: Abweichung unter 1e−6. Nach JSON hin und zurück derselbe Klang. |

**Gegenprobe:** Mit abgeklemmtem Ausgleich (`auto_verz = 0` im Graphen) scheitern `latenzausgleich_am_fader` und `plugin_parameter_zeitgenau_mit_latenz`, die anderen acht bestehen. Danach wiederhergestellt.

**VST3:** `tests/automation_vst3.rs` automatisiert „Dry Level“ von Dragonfly Hall Reverb (VST3). Vor dem Sprung klingt es wie mit vollem Dry, danach wie mit Dry 0, beide Male ohne messbaren Unterschied zu den Vergleichsläufen.

Dazu vier Unit-Tests im Modul (Zeitspur über Start, Sprung und Stop, Ring-Überlauf, Ereignisse zeitgenau, viele Parameter bleiben im Budget).

### Neustart und Export (`crates/osynth/tests/automation_neustart.rs`)

- `sichern_neu_oeffnen_export_gleich`: Sitzung mit Kurven auf Spur, Bus und Master sichern, schließen, neu öffnen. Das Projekt ist gleich, der Export ist Sample für Sample gleich, ein zweites Sichern ändert nichts. Ohne Automation steht nichts davon in der Datei.
- `regler_im_plugin_fenster_wird_aufgezeichnet`: Das Test-Plugin fährt seinen Regler selbst und meldet Geste Anfang, Werte, Geste Ende. Im Modus Touch entsteht daraus die Kurve, die Unterspur legt sich an, nach der Geste gilt der alte Wert.

Dieser Test hat einen echten Fehler gefunden: Kamen der letzte Wert und das Loslassen im selben Bild an, fehlte der letzte Wert in der Kurve. Behoben.

### Bedientests (`crates/osynth/tests/automation.rs`, 6 Tests, echte App, simulierte Maus und Tastatur)

- `taste_a_knopf_und_unterspur`: Taste A, Knopf, „+ Parameter“ → Pan, Parameterwahl im Kopf, Unterspur entfernen, Strg+Z, Clips bleiben bedienbar.
- `punkt_setzen_ziehen_loeschen_rueckgaengig`: Klick setzt eingerastet, Ziehen verschiebt, Nachbar wird nicht überholt, Strg+Z, Alt+Umschalt frei, Gummiband, Entf, Doppelklick, Klick auf die Linie.
- `modus_im_spurkopf_und_im_mixer`: Modus im Spurkopf, Strg+Z, Modus des Masters im Mixer, Kurven im Mixer löschen.
- `werkzeuge_stift_auswahl_kurve`: Stift frei und als Gerade, Kurve biegen und begradigen, Zeitbereich wählen und verschieben.
- `read_bewegt_den_fader_und_halten_gibt_ihn_frei`: Der Fader zeigt −12 dB aus der Kurve bei festem Wert 0 dB. Anfassen meldet der Engine das Halten.
- `touch_aufzeichnung_mit_gezogenem_fader`: Wiedergabe läuft, Fader im Spurkopf ziehen und halten, loslassen, Stop. Kurve davor 0 dB, während des Haltens der gezogene Wert, danach zurück. Ein Strg+Z nimmt alles zurück.

### Nicht geprüft

- **Kein Hörtest.** Wie in den anderen Paketen ist nichts hörbar abgespielt worden.
- **Echtes Plugin-Fenster:** Gesten sind nur mit dem eigenen CLAP-Test-Plugin geprüft. Mit Serum 2 oder einem anderen Fenster habe ich nicht aufgezeichnet. Der VST3-Weg für Gesten (beginEdit/endEdit) ist gebaut, aber ungetestet.
- **Makroregler, Pan, Send-Regler und M:** Aufzeichnen und Mitbewegen bei Read laufen über denselben Weg wie beim Fader und sind in den Unit-Tests der Aufzeichnung abgedeckt, haben aber keinen eigenen Bedientest.
- **Latch und Write durch die echte App:** nur als Unit-Tests der Aufzeichnung.
- **Rechenzeit:** nicht gemessen. Mit Automation rechnet ein Kanal je 16 Samples einen Kurvenwert.
- **Tempowechsel während der Wiedergabe:** nicht mit Automation geprüft. Die Engine fragt nur `Zeitachse`, das Ergebnis hängt von Paket Z ab.

## Bilder

Unter `docs/bilder/automation-steps/automation/`, je `-DP-2.png` (2259 × 1271 bei 1,7) und `-HDMI-A-1.png` (1920 × 1080 bei 1,0), erzeugt mit `ansicht` und dem Demo-Projekt:

- `automation`: Unterspuren unter „Bass“ (Lautstärke, Serum 2 › Filter Cutoff mit Bögen), „Pad“ auf Touch, „Kick“ auf Aus
- `automation-parameter`: Menü „+ Parameter“ mit der Parameterliste von Serum 2
- `automation-modus`: Modus-Menü im Spurkopf
- `automation-mixer`: Mixer mit dem Modusfeld je Kanal
- `automation-plus-alternative`: Alternative zu Frage 2

Ich habe sie angesehen und nachgebessert: Der Knopf zeigte erst „Automation A“ statt „A  Automation“, das Modus-Menü war 600 Punkte breit, die Parameterliste zeigte nur zwei Zeilen, die Unterspuren hatten zu viele Rasterlinien.

Neu erzeugen:

```sh
cargo build --release -p osynth -p osynth-plugin-worker
cargo run --release -p osynth --example ansicht -- <ordner> 2259 1271 1.7 automation
```

## Offen und warum

- **Busse und Master haben keine Unterspur.** Sie haben keine Zeile im Arrangement, und einen neuen Bereich erfinde ich nicht. Ihre Automation entsteht durch Aufzeichnen im Mixer. Das Menü des Modusfelds im Mixer zeigt, wie viele Kurven der Kanal hat, und löscht sie. Punkte bearbeiten geht dort nicht. Siehe Frage 3.
- **Zeitpunkte aus dem Plugin-Fenster streuen um 10 bis 25 ms.** Die Aufsicht liest die Meldungen des Plugins alle 10 ms, die App stempelt sie beim nächsten Bild. Für eine Reglerfahrt reicht das, ein hart gesetzter Sprung liegt entsprechend ungenau. Genauer ginge es nur mit Zeitstempeln in der IPC.
- **Wert vor der Geste:** Kennt das Modell den Parameter noch nicht, gilt als alter Wert der erste, den das Plugin meldet. Die Kurve kehrt nach Touch dann auf diesen Wert zurück.
- **Spur duplizieren:** Kurven für Lautstärke, Pan und Stumm kommen mit. Kurven für Sends und Plugin-Parameter fallen in der Kopie weg, weil Sends und Plugins dort neue IDs bekommen.
- **Parameterwert innerhalb des Plugins:** Die Engine legt das Ereignis auf das Sample am Eingang des Plugins. Wie ein Plugin mit eigener Latenz den Parameter intern einordnet, entscheidet das Plugin.
- **Lange Dezimalbrüche in JSON:** `serde_json` liest sie ohne `float_roundtrip` nicht immer auf das letzte Bit zurück. Die Oberfläche rundet Schläge und Werte deshalb auf sechs Stellen, damit ist das Sichern stabil. Von Hand eingetragene Werte mit mehr Stellen können sich beim ersten Laden im letzten Bit ändern, hörbar ist das nicht.

## Vertragsänderungen

Alle additiv, bis auf den Namen eines Felds in der IPC.

- **`osynth-modell`:** `Kanal.automation`, Modul `automation` mit `Automation`, `AutomationsModus`, `AutomationsZiel`, `Kurve`, `Punkt`, `Kurvenform`, `Skala`, `wert_bei`, `sprung_in`.
- **`osynth-ipc`:** Das Füllbyte `Ev::_pad` heißt jetzt `Ev::flags`. Neu sind `EV_MIDI`, `EV_PARAM` und `EV_FLAG_AUTOMATION`. **Das Layout ist unverändert**, eine neue Ereignisart gibt es nicht, deshalb auch keine neue Layout-Version. Der Worker zählt Ereignisse mit dem Bit nicht als Zustandsänderung, sonst würde die Aufsicht bei laufender Automation ständig den Plugin-Zustand sichern. Paket C: Wer `Ev` mit allen Feldern baut, muss `_pad` in `flags` umbenennen.
- **`osynth-plugin-host`:** `HostEreignis::ParameterGeste`. Die Aufsicht meldet Werte und Gesten jetzt in der Reihenfolge des Plugins.
- **`osynth-engine`:** `Befehl::AutomationHalten`, `Ereignis::ParameterGeste`. Intern: `RtKanal.auto`, `RtKanal.auto_verz`, `RtGeraet.auto_verz`, `Layout.sends`, `Stummschaltung::neu_mit`, `ZuKern::Automation`, `Muell::Automation`. `kern::mischen` nimmt jetzt einen Bereich `a..b` und die Lesestelle der Automation.
- **`osynth-testplugin`:** viertes Plugin `osynth.test.pegel` mit den Parametern „Pegel“ (ID 1) und „Fahrt“ (ID 2).
- **`osynth`:**
  - neues Modul `automation` (`regler`, `aufzeichnung`, `kurvenpunkte`, `unterspuren`, `mitnehmen`), neues `arrangement/automation.rs`
  - `Taste::Automation` (A), `Werkzeug::gesperrt()` liefert für kein Werkzeug mehr einen Hinweis
  - `Zeilen::mit_unterspuren`, `Zeilen::h` ist die Höhe der Spur ohne Unterspuren
  - `App::automation`, `App::arrangement_mut`, `Arrangement::automation` und `automation_mut`
  - Test-Helfer `hilfe::app_mit_schritt` für Doppelklicks
  - `demo_ordner()` liest `OSYNTH_DEMO_ORDNER` wie auf main

### Für das Zusammenführen

- Änderungen in den großen Dateien sind örtlich: `kern.rs` (Nachricht, Zeitspur, zwei Aufrufe, `mischen` mit Bereich), `graph.rs` (Felder, `Stummschaltung::neu_mit`), `steuerung.rs` (vier Stellen), `app.rs` (fünf Stellen), `arrangement.rs` (`Zeilen`, vier Aufrufe), `spurkopf.rs` (zweite Zeile), `mixer.rs` (Pan, Fader, M, Send, Modusfeld), `geraete.rs` (Fader, Makroregler), `tasten.rs` und `kuerzel.rs` (je ein Eintrag).
- **Spurkopf:** Das Modusfeld nimmt rechts 54 Punkte, der Mini-Fader ist entsprechend kürzer. Wer dort auch etwas einbaut (Paket S oder C), muss die zweite Zeile abstimmen.
- **Mixer:** Der Kanalzug hat unter „Ausgang“ eine Zeile mehr (18 + 5 Punkte), die Fader-Zone ist um so viel kürzer.
- **Taste A:** Im Werkzeugmenü ist A weiter der Buchstabe für „Blende“. Das stört nicht, weil Buchstaben nur bei offenem Menü Werkzeuge wählen.
- **Paket Z:** `kurvenpunkte::Editor` arbeitet auf `Vec<Punkt>` mit Werten 0…1. Für die Tempo-Spur reicht eine Umrechnung BPM ↔ 0…1.

## Fragen an Steven

Gebaut ist jeweils der empfohlene Weg, alle Stellen sind einzelne Konstanten.

1. **Automation mit Clips bewegen.** Logic hat dafür die Einstellung Nie, Immer oder Fragen. Gebaut ist „Nie“: Clips verschieben lässt die Kurven stehen. „Immer“ ist fertig und getestet (`automation/mitnehmen.rs`, Konstante `MITNEHMEN`): Dann wandern die Punkte unter dem Clip mit, davor und dahinter bleibt der Verlauf. Ich bin mir nicht sicher, dass „Nie“ wirklich Logics Auslieferungszustand ist, ich konnte es nicht nachschlagen. Mein Vorschlag: „Immer“ ausprobieren und als Einstellung unter Allgemein anbieten.
2. **Wo „+ Parameter“ steht.** Gebaut wie im Entwurf: unter Spuren mit Unterspur, dazu unter der ausgewählten Spur, damit man die erste Unterspur anlegen kann. Nachteil: Beim Wechsel der Auswahl springt das Arrangement um 24 Punkte. Alternative: „+ Parameter“ unter jeder Spur, dann springt nichts, aber acht Spuren haben acht Zeilen mehr. Bild: `automation-plus-alternative-DP-2.png` gegen `automation-DP-2.png`. Umschalten über `unterspuren::PLUS_ZEILE`.
3. **Busse und Master.** Sie haben keine Unterspur, weil sie im Arrangement keine Zeile haben. Logic zeigt Busse und den Master auf Wunsch als Spuren im Arrangement („Spur für Kanalzug erzeugen“). Alternative: Unterspuren für den gewählten Bus unten im Reiter „Editor“. Mein Vorschlag: wie Logic, als eigenes Issue.
4. **Parameterwahl bei einer Unterspur mit Punkten.** Wählst du im Kopf einen anderen Parameter, behält die Unterspur ihre Punkte und steuert danach den neuen Parameter. Logic zeigt stattdessen nur eine andere Kurve an, die alte bleibt unsichtbar bestehen. Bei uns ist jede Kurve eine Unterspur, deshalb gibt es keine unsichtbaren. Alternative: Die Wahl ist bei Unterspuren mit Punkten gesperrt, man legt mit „+ Parameter“ eine neue an.
5. **Fader anfassen bei Read.** Der feste Wert des Faders übernimmt beim Anfassen den Stand der Kurve, damit nichts springt. Nach dem Loslassen gilt wieder die Kurve. Das ist Logics Verhalten. Ableton schaltet die Automation stattdessen ab, bis man sie wieder einschaltet. Vorschlag: so lassen.
6. **Touch und die Stumm-Taste.** Ein Klick hat keine Dauer, deshalb schreibt Stumm in Touch bis Stop weiter, wie in Latch. Alternative: nur einen Punkt setzen. Konstante `SCHALTER_TOUCH_WIE_LATCH`.
7. **Nach Write.** Der Kanal wechselt nach dem Durchgang auf Touch, wie Logics Vorgabe. Alternative: Write bleibt stehen, mit der Gefahr, beim nächsten Play alles zu überschreiben. Konstante `NACH_WRITE`.
8. **Ausdünnen.** Toleranz 1,2 % des Reglerwegs (am Fader um 0 dB rund 0,5 dB), bei Plugin-Parametern 3 %. Logic hat dafür keinen festen Wert, Ableton bietet eine Einstellung. Vorschlag: so lassen, bis es beim Mischen stört.
9. **Rückkehr nach Touch.** Die Kurve springt beim Loslassen sofort zurück. Logic hat dafür eine „Ramp Time“. Vorschlag: eine feste Rampe von 200 ms, falls dir der Sprung auffällt.
10. **Standard-Modus.** Jeder Kanal steht auf Read wie in Logic. Im Entwurf steht „Kick“ auf Aus, das habe ich als Beispiel gelesen.
11. **Unterspuren merken.** Ob A an ist, wird nicht gespeichert. Nach einem Neustart sind die Unterspuren ausgeblendet. Logic speichert das im Projekt. Vorschlag: zusammen mit Raster und Mitlaufen im Projekt speichern (Frage 16 aus dem Arbeitsfluss).
12. **Rechte Maustaste in Unterspuren** öffnet immer das Menü der Kurve, auch wenn sie in den Einstellungen als Werkzeug belegt ist.

## Testschritte für Steven

**Leise anfangen:** Kopfhörer ab oder Systemlautstärke runter. Der Kopfhörer-Modus ist an.

```sh
cargo build --release -p osynth -p osynth-plugin-worker
./target/release/osynth
```

1. **Unterspur anlegen:** Eine MIDI-Spur mit Serum 2 und einem Clip über vier Takte mit ein paar Noten. A drücken. Unter der Spur steht „+ Parameter“. Anklicken, „Lautstärke“ wählen.
2. **Punkte:**
   - In die Unterspur klicken: Ein Punkt sitzt auf dem Raster. Zwei weitere setzen.
   - Einen Punkt ziehen, die kleine Marke zeigt den Wert in dB. Mit Alt+Umschalt geht es ohne Raster.
   - Mit dem Gummiband zwei Punkte wählen und gemeinsam ziehen.
   - Doppelklick löscht einen Punkt, Entf die Auswahl. Strg+Z holt alles zurück.
3. **Hören:** Eine Fahrt von 0 dB nach unten zeichnen, leise abspielen. Der Fader im Spurkopf und im Mixer fährt mit, es wird leiser, ohne Stufen oder Knacken.
4. **Werkzeuge:** Über den Spuren T drücken, dann W (Automation-Kurve). Eine Strecke nach oben ziehen: Sie wölbt sich. U (Automation-Auswahl): einen Zeitbereich aufziehen, die Punkte darin verschieben. P (Stift): eine Linie frei zeichnen.
5. **Plugin-Parameter:** „+ Parameter“, im Suchfeld „vol“ tippen und „Main Vol“ wählen (oder einen Filter-Parameter). Eine Rampe zeichnen und abspielen: Serum wird lauter bzw. leiser, im Fenster von Serum bewegt sich der Regler.
6. **Touch:**
   - Im Spurkopf rechts „Read“ anklicken und „Touch“ wählen.
   - Abspielen. Den Fader ziehen, ein paar Sekunden halten, loslassen: Er springt zurück. Stop.
   - In der Unterspur steht die Fahrt mit wenigen Punkten. Noch einmal abspielen: Der Fader fährt sie nach.
   - Strg+Z nimmt die ganze Aufzeichnung zurück.
7. **Regler im Plugin-Fenster:** Modus Touch, abspielen, in Serum einen Regler drehen. Unter der Spur erscheint die Unterspur für diesen Parameter. **Bitte ausprobieren, mit einem echten Fenster konnte ich das nicht testen.**
8. **Latch und Write:** Latch: Fader bewegen und loslassen, der Wert bleibt bis Stop geschrieben. Write: abspielen, ohne etwas anzufassen. Die Kurve hinter dem Start wird flach, nach Stop steht der Modus auf Touch.
9. **Latenz:** Hinter Serum Spectral Shift einfügen (meldet 7200 Samples Latenz). In einer Unterspur „Stumm“ genau auf einen Taktanfang einen Punkt oben setzen: Der Ton endet auf dem Schlag, nicht früher oder später.
10. **Neustart:** Strg+S, OSYNTH schließen und neu starten, A drücken. Die Kurven stehen wie vorher. Strg+B exportieren und anhören: Es klingt wie die Wiedergabe.
11. **Versionen:** Im Versionsmenü steht „Automation Lautstärke auf ‚…‘ neu (… Punkte)“.
12. **Mixer:** X öffnen. Unter „Ausgang“ steht das Modusfeld. Den Master auf Touch stellen, abspielen, den Master-Fader ziehen. Danach im Modusfeld des Masters „1 Kurve löschen“.
