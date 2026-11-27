# Teil 4: Versionen für Musikprojekte

Stand: 27.11.2026 · Branch `feat/versionierung` · Crate `crates/projektstand`

## Kurz gesagt

Urteil: **geht.** Die Skizze macht, was du dir gewünscht hast: „im Grunde Git, aber für Musikproduktion“, ohne Git-Begriffe. Jedes Speichern legt eine Version an. Samples und Plugin-Zustände liegen im Projekt, eine gelöschte Originaldatei schadet nicht mehr. Ein Befehl sagt dir „Alles gesichert ✓“ oder welches Sample in welchen Versionen kaputt ist, und holt es aus der Sicherung zurück. Bevor das in die echte DAW kommt, fehlen noch ein paar Dinge (Liste ganz unten), aber an keiner Stelle habe ich gemerkt, dass der Ansatz kippt.

Was du damit konkret kannst:

- **Speichern = neue Version.** Mit Uhrzeit, auf Wunsch mit Namen („Mixdown 1“). Speichern ohne Änderung legt keine leere Version an.
- **Vergleichen in Klartext.** „Lautstärke ‚Drums‘ −6,0 dB → −3,5 dB“, „Serum 2 auf ‚Lead‘: Parameter ‚Cutoff‘ 0,40 → 0,62“, „Spur ‚Synth‘ umbenannt in ‚Lead‘“.
- **Wiederherstellen**, ohne etwas zu verlieren. Der alte Stand wird einfach die neueste Version, alles dazwischen bleibt.
- **Eine einzelne Spur zurückholen.** „In welchen Versionen gab es die Pad-Spur?“ → „Versionen 1–2“ → Spur zurückholen, Rest bleibt wie er ist.
- **Varianten.** „Remix-Idee“ ab Version 2 anlegen, darin weiterarbeiten, jederzeit zurück zu „Original“. Jede Variante hat ihre eigene Zeitleiste.
- **Prüfen** („Ist alles gesichert?“). Rechnet für jedes Sample und jeden Plugin-Zustand aller Versionen die Prüfsumme nach.
- **Sichern auf eine zweite Platte.** Kopiert nur, was dort noch fehlt, prüft danach und meldet klar, wenn die Platte nicht angeschlossen ist.

## Ausprobieren

```sh
# Vorführung (legt alles in target/projektstand-demo an, sonst nichts)
crates/projektstand/demo.sh

# Tests
cargo test -p projektstand

# Kommandozeile
cargo run -p projektstand -- hilfe
```

Die Befehle entsprechen den Knöpfen der späteren Oberfläche:

| Befehl | Was er macht |
|---|---|
| `neu <ordner> [--titel T] [--tempo 120]` | neues Projekt anlegen |
| `sample-uebernehmen <ordner> <datei> --spur Drums` | Sample ins Projekt holen, als Clip einfügen |
| `speichern <ordner> [--name "Mixdown 1"]` | neue Version (nur wenn sich etwas geändert hat) |
| `status <ordner>` | Variante, letzte Version, ungespeicherte Änderungen, letzte Sicherung |
| `verlauf <ordner> [--variante V]` | Zeitleiste, neueste zuerst |
| `vergleichen <ordner> 1 3` | Unterschiede in Klartext (ohne zweite Zahl: mit dem aktuellen Stand) |
| `wiederherstellen <ordner> 1` | Stand von Version 1 als neue Version |
| `spur-suchen <ordner> Pad` | in welchen Versionen es die Spur gibt |
| `spur-zurueckholen <ordner> 2 Pad` | Spur aus Version 2 zurückholen |
| `varianten`, `variante-anlegen <ordner> Remix-Idee --von 2`, `variante-wechseln <ordner> Original` | Varianten |
| `pruefen <ordner> [--schnell]` | Ist alles gesichert? |
| `ziel-einrichten <ordner>` | Ordner auf der Sicherungsplatte als Ziel markieren |
| `sichern <ordner> <ziel> [--gruendlich]` | Projekt auf die Platte spiegeln |
| `alle-sichern <projekte-ordner> <ziel>` | alle Projekte auf einmal (für den Timer) |
| `reparieren <ordner> <sicherungskopie>` | kaputte Teile aus der Sicherung zurückholen |

Rückgabewerte für Skripte: 0 in Ordnung, 1 Fehler, 2 Sicherungsplatte nicht angeschlossen, 3 Prüfung hat Probleme gefunden.

## So sieht ein Projekt auf der Platte aus

```text
Nachtfahrt/
  projekt.json                 aktueller Stand, lesbar (Tempo, Spuren, Plugins, Parameter)
  verlauf/
    LIESMICH.txt               „bitte nichts von Hand ändern“
    objekte/f9/8367bbe2…       Samples, Plugin-Zustände, alte Projektstände
    versionen/000003.json      ein kleiner Eintrag pro Version
    varianten.json             welche Varianten es gibt, welche aktiv ist
    letzte-sicherung.json      wann zuletzt wohin gesichert wurde
    tmp/                       halbfertige Dateien
```

Jede Datei in `objekte/` heißt so wie ihre BLAKE3-Prüfsumme. Gleicher Inhalt ergibt gleichen Namen, deshalb liegt eine Datei, die du zweimal reinziehst, nur einmal da. Ein Sample in `objekte/` ist eine ganz normale WAV-Datei, nur ohne Endung; im Notfall spielt jeder Player sie ab. Die Objekte sind schreibgeschützt, damit nichts sie aus Versehen überschreibt.

Ein Versionseintrag ist klein und lesbar:

```json
{
  "nummer": 3,
  "zeit": "2026-11-27T18:41:06.917000597+01:00",
  "variante": "Original",
  "vorgaenger": 2,
  "name": "Mixdown 1",
  "notiz": null,
  "projekt": "df58c4eeaeacb4af12b4992f135106472c892a51f2d44e298cde84a8ccda284f"
}
```

Ausschnitt aus `projekt.json`:

```json
{
  "format": 1,
  "titel": "Nachtfahrt",
  "tempo": 120.0,
  "spuren": [
    {
      "id": "spur-1afbb1a384",
      "name": "Drums",
      "art": "Audio",
      "lautstaerke_db": -6.0,
      "pan": 0.0,
      "stumm": false,
      "clips": [
        {
          "id": "clip-0bbf8016d4",
          "position_takt": 1.0,
          "laenge_takte": 4.0,
          "sample": {
            "datei": "kick.wav",
            "inhalt": "f98367bbe21af798ad0e40dc36d0ef3c604c5bb29bb6210cd69a5b617ecb8896",
            "bytes": 44144
          }
        }
      ],
      "geraete": []
    },
    {
      "id": "spur-55d4c0d099",
      "name": "Synth",
      "art": "Midi",
      "lautstaerke_db": 0.0,
      "pan": 0.0,
      "stumm": false,
      "clips": [],
      "geraete": [
        {
          "id": "plugin-1444c76b65",
          "format": "VST3",
          "plugin_id": "56535458667350736572756d20320000",
          "name": "Serum 2",
          "umgangen": false,
          "parameter": [
            {
              "id": 0,
              "name": "Cutoff",
              "wert": 0.4
            },
            {
              "id": 1,
              "name": "Resonance",
              "wert": 0.2
            }
    …
  ]
}
```

Spuren, Clips und Plugins haben eine feste ID (`spur-1afbb1a384`). Der Name ist nur Anzeige. Daran erkennt der Vergleich eine umbenannte Spur als Umbenennung und nicht als „gelöscht + neu“. Die IDs sind zufällig statt fortlaufend, damit zwei Varianten nie dieselbe ID vergeben.

## Testergebnis

`cargo test -p projektstand` am 27.11.2026, alle grün:

```text
running 1 test
test text::tests::formate ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
running 8 tests
test speichern_verweigert_fremde_samples ... ok
test vergleich_kennt_alle_aenderungsarten ... ok
test absturz_beim_speichern_hinterlaesst_keinen_schaden ... ok
test name_nachtraeglich_und_ungespeicherte_aenderungen ... ok
test gleiche_datei_wird_nur_einmal_gespeichert ... ok
test beschaedigtes_wird_nicht_gesichert ... ok
test fehlende_teile_und_alle_sichern ... ok
test ganzes_szenario ... ok
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

Was die Tests abdecken:

- `ganzes_szenario`: Projekt anlegen, Sample übernehmen, speichern, nochmal speichern (keine leere Version), Parameter ändern, Spur umbenennen und hinzufügen, speichern, Vergleich mit exaktem Text. Dann Sample ersetzen, Spur löschen, „Mixdown 1“, Wiederherstellen (Zeitleiste behält alle Versionen), Variante anlegen und hin- und herwechseln, Spur aus alter Version zurückholen (gleiche ID wird ersetzt, nicht verdoppelt), Original-Samples löschen und trotzdem „Alles gesichert ✓“. Danach Sicherung ohne Marke (verweigert, nichts geschrieben), mit Marke, zweite Sicherung kopiert nichts doppelt, Sicherung selbst ist vollständig und lesbar. Zum Schluss ein Byte im Sample umdrehen: Prüfung meldet exakt „Sample ‚kick.wav‘ ist beschädigt – betrifft Versionen 1–2, 4–6 und den aktuellen Stand“, die kaputte Datei überschreibt die gute Kopie in der Sicherung nicht, Reparatur holt sie zurück.
- `gleiche_datei_wird_nur_einmal_gespeichert`: zweimal dieselbe Datei, auch unter anderem Namen, ergibt ein Objekt.
- `vergleich_kennt_alle_aenderungsarten`: Titel, Pan, Stumm, Bypass, Parameter neu/entfällt, Plugin-Zustand, Plugin-Reihenfolge, Clip verschoben, Clip-Länge, Spur-Reihenfolge.
- `speichern_verweigert_fremde_samples`: Ein Projekt, das auf ein Sample außerhalb des Projekts zeigt, wird nicht gespeichert. So kann kein unvollständiger Stand entstehen.
- `name_nachtraeglich_und_ungespeicherte_aenderungen`: „Mixdown 1“ nachträglich vergeben; ungespeicherte Änderungen werden vor einem Variantenwechsel automatisch als Version gesichert.
- `absturz_beim_speichern_hinterlaesst_keinen_schaden`: Reste eines abgebrochenen Speicherns stören nicht, die Prüfung nennt sie als Hinweis, die nächste Version überschreibt nichts.
- `fehlende_teile_und_alle_sichern` und `beschaedigtes_wird_nicht_gesichert`: fehlende Datei mit Namen und Versionen gemeldet; ein kaputtes Sample wandert nie in die Sicherung, die Sicherung sagt dann „unvollständig ✗“.

Zusätzlich von Hand geprüft: das CLI mit relativen Pfaden (dabei einen Fehler gefunden und behoben), von Hand geändertes `projekt.json` (`status` zeigt „Tempo 95 → 97,5“ als ungespeicherte Änderung).

## Demo-Ausgabe

Echte Ausgabe von `crates/projektstand/demo.sh`. Die Plugin-IDs von Serum 2 und Pro-Q 4 sind Platzhalter, die Samples sind erzeugte Sinustöne.

```text

━━━ 1. Projekt anlegen, Samples übernehmen, speichern ━━━
Projekt „Nachtfahrt“ angelegt in target/projektstand-demo/Nachtfahrt
Sample ‚kick.wav‘ ins Projekt übernommen (44,1 kB)
Sample ‚vocal.wav‘ ins Projekt übernommen (176,4 kB)
Sample ‚kick-kopie.wav‘: gleicher Inhalt liegt schon im Projekt – kein zusätzlicher Platz
Speichern → Gespeichert als Version 1
Nochmal speichern ohne Änderung → Keine Änderungen seit Version 1 – keine neue Version angelegt

━━━ 2. Weiterarbeiten und speichern ━━━
Speichern → Gespeichert als Version 2
Was hat sich geändert? (Version 1 → Version 2)
  • Tempo 120 → 128
  • Lautstärke ‚Drums‘ −6,0 dB → −3,5 dB
  • Spur ‚Synth‘ umbenannt in ‚Lead‘
  • Serum 2 auf ‚Lead‘: Parameter ‚Cutoff‘ 0,40 → 0,62
  • Plugin ‚Pro-Q 4‘ auf ‚Vocals‘ hinzugefügt
  • Spur ‚Bass‘ neu

━━━ 3. Kick austauschen, Pad löschen, als „Mixdown 1“ speichern ━━━
Speichern als „Mixdown 1“ → Gespeichert als Version 3
Was hat sich geändert? (Version 2 → Version 3)
  • Sample ‚kick.wav‘ auf ‚Drums‘ ersetzt
  • Spur ‚Pad‘ gelöscht

━━━ 4. Original-Samples löschen – ist trotzdem alles da? ━━━
Ordner ‚Downloads‘ und ‚Neue Samples‘ gelöscht.
Ist alles gesichert?
  Alles gesichert ✓
    3 Versionen in 1 Variante
    3 Samples (264,7 kB) und 2 Plugin-Zustände – alle vorhanden und unbeschädigt
    Belegter Platz insgesamt: 272,8 kB

━━━ 5. „Wo ist meine Pad-Spur?“ – eine Spur zurückholen ━━━
Spur ‚Pad‘ gibt es in den Versionen 1–2. Im aktuellen Stand fehlt sie – mit ‚spur-zurueckholen‘ holst du sie zurück.
Spur ‚Pad‘ aus Version 2 zurückholen → Gespeichert als Version 4
Was hat sich geändert? (Version 3 → Version 4)
  • Spur ‚Pad‘ neu

━━━ 6. Variante „Remix-Idee“ von Version 2 ━━━
Variante „Remix-Idee“ von Version 2 angelegt – jetzt aktiv.
Speichern → Gespeichert als Version 5
Was ist in der Remix-Idee anders als in Version 2?
  • Tempo 128 → 140
  • Spur ‚Drums‘ stummgeschaltet
Zeitleiste „Remix-Idee“ (aktiv), neueste zuerst:
  Version 5   27.11.2026 18:41
  Version 2   27.11.2026 18:41  · aus „Original“
  Version 1   27.11.2026 18:41  · aus „Original“

Zurück zur Variante „Original“ → Stand von Version 4 (Tempo 128, Spuren: Drums, Lead, Pad, Vocals, Bass)
Version 1 wiederherstellen → Stand von Version 1 wiederhergestellt → als Version 6 gespeichert
Zeitleiste „Original“ (aktiv), neueste zuerst:
  Version 6   27.11.2026 18:41  (wiederhergestellt aus Version 1)
  Version 4   27.11.2026 18:41  (Spur ‚Pad‘ aus Version 2 zurückgeholt)
  Version 3   27.11.2026 18:41  ★ „Mixdown 1“
  Version 2   27.11.2026 18:41
  Version 1   27.11.2026 18:41
Varianten:
  ▶ Original       neueste: Version 6
    Remix-Idee     neueste: Version 5, abgezweigt von Version 2

━━━ 7. Sicherung auf die zweite Platte ━━━
‚target/projektstand-demo/Sicherungsplatte‘ als Sicherungsziel eingerichtet.
Erste Sicherung:
  Gesichert ✓  →  target/projektstand-demo/Sicherungsplatte/Nachtfahrt
    neu kopiert: 10 Teile (278,9 kB), schon vorhanden: 0, 6 neue Versionseinträge
    Prüfung der Sicherung: Alles gesichert ✓
      6 Versionen in 2 Varianten
      3 Samples (264,7 kB) und 2 Plugin-Zustände – alle vorhanden und unbeschädigt
      Belegter Platz insgesamt: 278,9 kB
Zweite Sicherung (nichts Neues):
  Gesichert ✓  →  target/projektstand-demo/Sicherungsplatte/Nachtfahrt
    neu kopiert: 0 Teile (0 Byte), schon vorhanden: 10, 0 neue Versionseinträge
    Prüfung der Sicherung: Alles gesichert ✓
      6 Versionen in 2 Varianten
      3 Samples (264,7 kB) und 2 Plugin-Zustände – alle vorhanden
      Belegter Platz insgesamt: 278,9 kB
      (Schnellprüfung: Inhalte nicht nachgerechnet)
Sicherung auf nicht angeschlossene Platte → ⚠ Sicherungsplatte nicht erreichbar: ‚target/projektstand-demo/Platte-nicht-eingesteckt‘ ist nicht angeschlossen oder nicht als Sicherungsziel eingerichtet
Projekt „Nachtfahrt“ – Variante „Original“
  Letzte Version: Version 6   27.11.2026 18:41  (wiederhergestellt aus Version 1)
  Keine ungespeicherten Änderungen
  Gesichert ✓ (zuletzt 27.11.2026 18:41 auf target/projektstand-demo/Sicherungsplatte/Nachtfahrt)

━━━ 8. Ein Sample wird auf der Platte beschädigt ━━━
(Ein Byte in ‚kick.wav‘ im Projekt verändert – wie ein Plattenfehler)
Ist alles gesichert?
  Achtung: 1 Problem gefunden ✗
    ✗ Sample ‚kick.wav‘ ist beschädigt – betrifft Versionen 1–2, 5–6 und den aktuellen Stand
    6 Versionen in 2 Varianten
    3 Samples (220,6 kB) und 2 Plugin-Zustände
    Belegter Platz insgesamt: 278,9 kB
Reparieren aus der Sicherung:
    ✓ Sample ‚kick.wav‘ aus der Sicherung zurückgeholt
Ist alles gesichert?
  Alles gesichert ✓
    6 Versionen in 2 Varianten
    3 Samples (264,7 kB) und 2 Plugin-Zustände – alle vorhanden und unbeschädigt
    Belegter Platz insgesamt: 278,9 kB

Fertig. Alles liegt in target/projektstand-demo

━━━ 9. Dasselbe Projekt über die Kommandozeile ━━━

$ projektstand status target/projektstand-demo/Nachtfahrt
Projekt „Nachtfahrt“ – Variante „Original“
  Letzte Version: Version 6   27.11.2026 18:41  (wiederhergestellt aus Version 1)
  Keine ungespeicherten Änderungen
  Gesichert ✓ (zuletzt 27.11.2026 18:41 auf target/projektstand-demo/Sicherungsplatte/Nachtfahrt)

$ projektstand verlauf target/projektstand-demo/Nachtfahrt
Zeitleiste „Original“ (aktiv), neueste zuerst:
  Version 6   27.11.2026 18:41  (wiederhergestellt aus Version 1)
  Version 4   27.11.2026 18:41  (Spur ‚Pad‘ aus Version 2 zurückgeholt)
  Version 3   27.11.2026 18:41  ★ „Mixdown 1“
  Version 2   27.11.2026 18:41
  Version 1   27.11.2026 18:41

$ projektstand vergleichen target/projektstand-demo/Nachtfahrt 1 3
Von Version 1 zu Version 3:
• Tempo 120 → 128
• Lautstärke ‚Drums‘ −6,0 dB → −3,5 dB
• Sample ‚kick.wav‘ auf ‚Drums‘ ersetzt
• Spur ‚Synth‘ umbenannt in ‚Lead‘
• Serum 2 auf ‚Lead‘: Parameter ‚Cutoff‘ 0,40 → 0,62
• Plugin ‚Pro-Q 4‘ auf ‚Vocals‘ hinzugefügt
• Spur ‚Bass‘ neu
• Spur ‚Pad‘ gelöscht

$ projektstand spur-suchen target/projektstand-demo/Nachtfahrt Pad
Spur ‚Pad‘ gibt es in den Versionen 1–2, 4–6. Im aktuellen Stand ist sie da.

$ projektstand pruefen target/projektstand-demo/Nachtfahrt
Alles gesichert ✓
  6 Versionen in 2 Varianten
  3 Samples (264,7 kB) und 2 Plugin-Zustände – alle vorhanden und unbeschädigt
  Belegter Platz insgesamt: 278,9 kB

$ projektstand sichern target/projektstand-demo/Nachtfahrt target/projektstand-demo/Sicherungsplatte
Gesichert ✓  →  target/projektstand-demo/Sicherungsplatte/Nachtfahrt
  neu kopiert: 0 Teile (0 Byte), schon vorhanden: 10, 0 neue Versionseinträge
  Prüfung der Sicherung: Alles gesichert ✓
    6 Versionen in 2 Varianten
    3 Samples (264,7 kB) und 2 Plugin-Zustände – alle vorhanden
    Belegter Platz insgesamt: 278,9 kB
    (Schnellprüfung: Inhalte nicht nachgerechnet)

$ projektstand sichern target/projektstand-demo/Nachtfahrt /run/media/nicht-angeschlossen
⚠ Sicherungsplatte nicht erreichbar: ‚/run/media/nicht-angeschlossen‘ ist nicht angeschlossen oder nicht als Sicherungsziel eingerichtet
  Bitte die Sicherungsplatte anschließen. Beim nächsten Mal wird nachgeholt, was fehlt.
(Rückgabewert 2)
```

Zu Schritt 5: Eine zurückgeholte Spur erscheint im Vergleich als „Spur ‚Pad‘ neu“. In der Zeitleiste steht dafür „Spur ‚Pad‘ aus Version 2 zurückgeholt“. Schöner wäre „Spur ‚Pad‘ wieder da“, das steht unten bei den offenen Punkten.

## Wie schnell ist das?

Gemessen mit einer 1-GB-Datei (Release-Build, Daten noch im Arbeitsspeicher, also die günstigste Lage):

| Vorgang | Zeit |
|---|---|
| Sample übernehmen (lesen, Prüfsumme, kopieren, fsync) | 2,4 s |
| Dieselbe Datei nochmal übernehmen | 0,8 s, kein zusätzlicher Platz |
| Gründliche Prüfung | 0,3 s |
| Schnellprüfung | 0,002 s |
| Erste Sicherung | 2,8 s |
| Zweite Sicherung (nichts Neues) | 0,08 s |

Von der kalten SATA-SSD liest das System eher 500 MB/s, dann dauert die gründliche Prüfung etwa 2 s pro GB. Auf eine USB-Festplatte (100–150 MB/s) braucht die erste Sicherung von 1 GB etwa 8 s. Danach wird nur noch Neues kopiert. Wichtig für die Bedienung: Die gründliche Prüfung eines 200-GB-Projekts dauert Minuten. Die DAW sollte sie im Hintergrund laufen lassen (z. B. einmal pro Woche) und sonst die Schnellprüfung nehmen.

Platzbedarf in der Demo: 3 Samples mit 264,7 kB, dazu 6 Versionen, 2 Varianten und 2 Plugin-Zustände. Insgesamt belegt das 278,9 kB, die Versionen selbst kosten also rund 14 kB.

## Warum ein eigener Speicher und nicht Git oder Restic/Borg

Ich habe drei Wege abgewogen:

**Echtes Git (git2 oder gitoxide).** Für `projekt.json` wäre Git prima. Für Samples nicht: Git packt jede Datei komprimiert ins Repository und rechnet beim Aufräumen (`gc`) Deltas über alles. Bei vielen GB WAV-Dateien ist das langsam und frisst Arbeitsspeicher, und die Komprimierung bringt bei Audio fast nichts. Die übliche Lösung heißt Git LFS, und dann haben wir wieder einen eigenen Speicher für die großen Dateien, nur mit Git drumherum. Dazu kommt das Denkmodell: Index, Checkout, Branch, Merge, „detached HEAD“. Genau das wolltest du nicht. Den Vergleich in Klartext („Cutoff 0,40 → 0,62“) müssten wir sowieso selbst bauen, Git kennt nur Textzeilen.

**Restic/Borg-artig** (Dateien in Stücke schneiden, Stücke deduplizieren, komprimieren, verschlüsseln). Das ist das stärkste Werkzeug für Backups. Es spart auch Platz, wenn sich in einer großen Datei nur ein Teil ändert. Dafür ist das Repository ohne das Programm nicht lesbar, braucht Sperrdateien und regelmäßiges `prune`, und eine Reparatur kann nur das Programm. Für den Verlauf im Projekt ist das zu viel. Für eine spätere Sicherung außer Haus (Cloud, Platte bei Freunden) ist es dagegen genau richtig. Mit `rustic` gibt es das auch in Rust.

**Eigener inhaltsadressierter Speicher** (gewählt). Die Bibliothek hat rund 2 200 Zeilen Rust (ohne Kommentare, ohne CLI und Demo). Jede Datei ist mit normalen Mitteln lesbar: JSON für Projekt, Versionen und Varianten, WAV für Samples. Das Prinzip ist dasselbe wie bei Git (Name = Prüfsumme), nur ohne das, was wir nicht brauchen. Gegen Abstürze hilft eine einfache Regel: Keine Datei wird an Ort und Stelle überschrieben. Sie entsteht in `tmp/`, wird mit `fsync` auf die Platte gezwungen, dann per `rename` an ihren Platz gelegt (unter Linux atomar), und zum Schluss bekommt der Ordner selbst ein `fsync`. Beim Speichern kommen zuerst die Inhalte, dann der Versionseintrag, dann `projekt.json`, ganz zuletzt `varianten.json`. Erst mit diesem letzten Schritt gilt die Version. Stürzt es vorher ab, bleibt höchstens ein Rest übrig, den die Prüfung als harmlos meldet.

Der Preis: Die Einheit ist die ganze Datei. Ändert ein Programm ein 1-GB-Sample um ein Byte, kostet das ein weiteres GB. In einer DAW mit nicht-destruktiver Bearbeitung ist das selten, eine neue Aufnahme ist ohnehin eine neue Datei. Projektstände werden pro Version komplett abgelegt, bei 2 MB `projekt.json` und 1 000 Versionen wären das 2 GB. Hier hilft später Komprimierung (zstd), JSON schrumpft damit etwa auf ein Zehntel.

## Deine Platten und wie die Sicherung automatisch laufen kann

`lsblk -f` und `findmnt` (nur gelesen) zeigen am 27.11.2026:

| Platte | Größe | Inhalt | frei |
|---|---|---|---|
| `sda` WD Blue SA510 (SATA-SSD) | 4 TB | System und `/home` (btrfs), also auch deine Projekte | 1 TB |
| `nvme0n1` WD_BLACK Gen4 SDCPNRY (NVMe) | 512 GB | `/mnt/games` (ext4, Label „games“) | 87,6 GB (81 % belegt) |

Eine externe Platte war nicht angeschlossen. Die btrfs-Snapshots auf `sda` helfen gegen versehentliches Löschen, aber nicht, wenn die SSD selbst stirbt.

Mein Vorschlag:

1. **Eigene Sicherungsplatte.** Eine USB-Platte mit mindestens 2 TB, formatiert als ext4 oder btrfs (nicht exFAT/FAT: dort ist `rename` nicht sicher atomar), Label `DAW-SICHERUNG`. KDE hängt sie dann unter `/run/media/stevenh/DAW-SICHERUNG` ein. Einmalig: `projektstand ziel-einrichten /run/media/stevenh/DAW-SICHERUNG`.
2. **Übergangslösung bis dahin:** `/mnt/games/DAW-Sicherung`. Das ist eine andere physische Platte, schützt also gegen einen SSD-Ausfall von `sda`. Gegen Diebstahl, Überspannung oder Feuer hilft es nicht, und 87 GB sind schnell voll.
3. **In der DAW nach jedem Speichern im Hintergrund.** Etwa 30 Sekunden nach dem letzten Speichern startet eine Sicherung mit niedriger Platten-Priorität. In der Statuszeile steht „Gesichert ✓ (vor 2 Min.)“. Ist die Platte nicht da, steht dort gelb „Sicherungsplatte nicht angeschlossen – letzte Sicherung vor 3 Tagen“. Ab einer Woche wird es rot und die DAW fragt einmal beim Öffnen nach. Die Bibliothek liefert dafür schon `sicherungsstatus()` und den Fehler `KeinSicherungsziel`.
4. **Zusätzlich ein systemd-User-Timer** für den Fall, dass die DAW zu ist, wenn du die Platte ansteckst. Ich habe ihn **nicht eingerichtet**, so würde er aussehen:

```ini
# ~/.config/systemd/user/daw-sicherung.service
[Unit]
Description=DAW-Projekte auf die Sicherungsplatte spiegeln
ConditionPathExists=/run/media/stevenh/DAW-SICHERUNG/.daw-sicherungsziel

[Service]
Type=oneshot
Nice=10
IOSchedulingClass=idle
ExecStart=%h/.local/bin/projektstand alle-sichern %h/Musik/Projekte /run/media/stevenh/DAW-SICHERUNG

# ~/.config/systemd/user/daw-sicherung.timer
[Unit]
Description=DAW-Sicherung stündlich

[Timer]
OnCalendar=hourly
Persistent=true

[Install]
WantedBy=timers.target

# ~/.config/systemd/user/daw-sicherung.path   (startet die Sicherung beim Anstecken)
[Unit]
Description=DAW-Sicherung, sobald die Platte eingehängt wird

[Path]
PathChanged=/run/media/stevenh
Unit=daw-sicherung.service

[Install]
WantedBy=default.target
```

Aktivieren wäre dann `systemctl --user enable --now daw-sicherung.timer daw-sicherung.path`. Ist die Platte nicht da, überspringt systemd den Lauf still (`ConditionPathExists`), den Hinweis zeigt die DAW. Die Marke `.daw-sicherungsziel` hat noch einen zweiten Zweck: Ist die Platte nicht eingehängt, ist der Einhängepunkt ein leerer Ordner auf der Systemplatte. Ohne Marke würde die Sicherung dorthin schreiben und „Gesichert ✓“ melden, obwohl nichts auf der zweiten Platte liegt. Mit Marke verweigert sie das. Den Pfad `~/Musik/Projekte` und die genaue Wirkung der `.path`-Unit muss man beim Einrichten einmal ausprobieren.

## Bedienkonzept für die Oberfläche

Wörter: **Version**, **Variante**, **Wiederherstellen**, **Vergleichen**, **Gesichert ✓**. Nicht: Commit, Branch, Merge, Checkout, Hash.

```text
┌─ Verlauf ─────────────────────────────────────────── Variante: [ Original ▾ ] ─┐
│                                                                                │
│  ● Version 6   heute 18:41   wiederhergestellt aus Version 1        ◀ jetzt   │
│  │                                                                             │
│  ● Version 4   heute 18:30   Spur ‚Pad‘ zurückgeholt                           │
│  │                                                                             │
│  ★ Version 3   heute 18:12   „Mixdown 1“                                       │
│  │                                                                             │
│  ● Version 2   heute 17:55  ──┐                                                │
│  │                            └─● Version 5  „Remix-Idee“  (andere Variante)   │
│  ● Version 1   heute 17:20                                                     │
│                                                                                │
├────────────────────────────────────────────────────────────────────────────────┤
│ Version 3 ausgewählt                                                           │
│   Was ist anders als Version 2?                                                │
│     • Sample ‚kick.wav‘ auf ‚Drums‘ ersetzt                                    │
│     • Spur ‚Pad‘ gelöscht                                                      │
│                                                                                │
│  [ Anhören ]  [ Wiederherstellen ]  [ Spur zurückholen … ]  [ Neue Variante ]  │
│  [ Namen geben ★ ]                                                             │
└────────────────────────────────────────────────────────────────────────────────┘

Statuszeile:   Nachtfahrt · Original · gespeichert 18:41 · Gesichert ✓ (vor 2 Min.)
               Nachtfahrt · Original · 3 ungespeicherte Änderungen · ⚠ Sicherungsplatte fehlt seit 3 Tagen
```

- **Strg+S** speichert wie gewohnt, jede Änderung wird eine Version. **Strg+Umschalt+S** fragt nach einem Namen („Mixdown 1“).
- **Wiederherstellen** fragt nicht „Bist du sicher?“, denn es geht nichts verloren. Danach steht oben „Version 7: wiederhergestellt aus Version 1 · [Rückgängig]“.
- **Spur zurückholen …** öffnet eine Liste aller Spuren, die es in dieser Version gab, mit Haken „gibt es jetzt nicht mehr“. Auf einer Spur selbst: Rechtsklick → „Ältere Fassungen dieser Spur …“.
- **Anhören** wäre der eigentliche Gewinn für dich: eine alte Version im Hintergrund laden und A/B gegen den jetzigen Stand hören. Ist noch nicht gebaut, braucht die Audio-Engine.
- **Gesichert ✓** ist ein Knopf: Klick öffnet den Prüfbericht. Bei einem Problem steht da in einem Satz, was kaputt ist und welche Versionen es betrifft, mit dem Knopf „Aus Sicherung reparieren“.

## Offene Punkte

1. **Gleichzeitiges Speichern** aus zwei Programmen (z. B. DAW und CLI) ist nicht abgesichert. Es fehlt eine Sperrdatei. Für die DAW allein reicht das, die Hintergrund-Sicherung ist schon so gebaut, dass sie parallel zum Speichern laufen darf.
2. **Versionseinträge haben keine eigene Prüfsumme.** Sie werden nur auf Lesbarkeit geprüft. Ein umgekipptes Bit darin fällt meistens auf (der Verweis zeigt ins Leere), aber nicht immer. Lösung: Einträge ebenfalls als Objekte ablegen oder verketten.
3. **Platz freigeben.** Es wird nie etwas gelöscht. Später braucht es „Alte Versionen ausdünnen“ (z. B. nach einem Monat nur noch eine pro Tag, benannte Versionen immer behalten) und danach das Aufräumen unbenutzter Objekte. Das ist die heikelste Funktion überhaupt und braucht eigene Tests.
4. **Komprimierung der Projektstände** (zstd), siehe oben.
5. **Modell ist minimal.** MIDI-Noten, Automation, Sends, Gruppen, Marker fehlen, also kennt der Vergleich sie auch nicht. Ein Plugin-Zustand ist undurchsichtig, mehr als „interner Zustand geändert“ geht da nicht. Was das Plugin als Parameter meldet, zeigt der Vergleich dagegen mit Namen und Wert.
6. **Zurückgeholte Spur** erscheint im Vergleich als „neu“ statt „wieder da“.
7. **Varianten zusammenführen** gibt es nicht. Einzelne Spuren lassen sich aber schon zwischen Varianten holen (`spur-zurueckholen` nimmt jede Versionsnummer).
8. **Sicherung außer Haus** fehlt. Dafür würde ich Restic/rustic auf den `verlauf`-Ordner ansetzen, nicht unseren Spiegel erweitern.
9. **Mehrere Rechner** auf dieselbe Sicherung: nicht vorgesehen, `varianten.json` würde einfach überschrieben.
10. **Gründliche Prüfung großer Projekte** dauert Minuten, siehe oben. Die DAW muss sie im Hintergrund laufen lassen.
11. `Cargo.lock` liegt nicht im Commit, weil `main` auch keins hat. Das sollte beim Zusammenführen der Teile einmal entschieden werden.

## Wo der Code liegt

| Datei | Inhalt |
|---|---|
| `crates/projektstand/src/modell.rs` | Projekt, Spuren, Clips, Plugins, Parameter |
| `crates/projektstand/src/inhalt.rs` | Objektlager (BLAKE3, Kopieren mit Nachrechnen) |
| `crates/projektstand/src/datei.rs` | absturzsicheres Schreiben |
| `crates/projektstand/src/speicher.rs` | Speichern, Versionen, Varianten, Wiederherstellen, Spur zurückholen |
| `crates/projektstand/src/vergleich.rs` | Klartext-Vergleich |
| `crates/projektstand/src/pruefung.rs` | „Ist alles gesichert?“, Reparatur |
| `crates/projektstand/src/sicherung.rs` | Spiegeln auf die Sicherungsplatte |
| `crates/projektstand/src/main.rs`, `demo.rs`, `demo.sh` | Kommandozeile und Vorführung |
| `crates/projektstand/tests/szenario.rs` | Szenario-Tests |
