# Nachbau von Pro-Q 4, Pro-L 2 und Pro-MB: Zwischenstand (Auftrag 0291)

Stand: 02.12.2026, Beginn. Branch `feat/osy-59-fabfilter-nachbau`, abgezweigt vom UI-Branch
`feat/ui-feinschliff-2026-12-02` (r521).

Drei eigene Geräte entstehen aus den vorhandenen: der Kanal-EQ wird zum Gegenstück von Pro-Q 4
(OSY-59), der Limiter zum Gegenstück von Pro-L 2 (OSY-60), dazu kommt eine neue
Multiband-Dynamik nach dem Vorbild von Pro-MB (OSY-61). Alles wird am Messplatz gegen das
Original gemessen.

## Stand der Unterpakete

| Paket | Branch | Inhalt | Stand |
|---|---|---|---|
| M | `feat/osy-63-messarten` | Messplatz: Vor-Echo, Zeitverhalten dynamischer Bänder (auch über die Sidechain), Summe der Crossover, True Peak, Aliasing über die Frequenz, Lautheit, kanalgetrennte Auswertung | fertig, zusammengeführt; Prüfreihe bestanden (462 Fälle, 6030 Prüfungen), `docs/messplatz-pruefung.md` |
| Q1 | `feat/osy-59-eq-filter-phase` | Kanal-EQ: Bandformen (Tilt, Brickwall, Allpass), Phasenmodi, Charakter, Auto Gain, Q-Zählung | drei Schritte zusammengeführt (`25b6c0e`), Bericht `docs/messungen/messplatz/q1-eq-filter-phase/bericht.md`; **vierter Schritt läuft: Fehler beheben, Natürliche Phase wird mit zwölf und mehr Bändern extrem laut** |
| Q2 | `feat/osy-59-eq-dynamik` | Kanal-EQ: dynamische Bänder nach Messung, spektrale Dynamik, EQ-Match, Abhören | fertig, zwei Schritte zusammengeführt (`00f1b6a`), Bericht `docs/messungen/messplatz/q2-eq-dynamik/bericht.md` (798 Fälle in `abgleich.md`) |
| L | `feat/osy-60-limiter-dsp` | Limiter: acht Stile nach Messung, Oversampling bis 32×, True Peak, Lautheit mit Zielen, Dither mit Noise Shaping, Audition | erster Schritt zusammengeführt (`fd1e519`), Bericht `docs/messungen/messplatz/l-limiter/bericht.md`; zweiter Schritt läuft (Eigenheiten der Stile, Bass-Klirr, Aliasing, Automation alter Projekte) |
| MB | `feat/osy-61-multiband-dsp` | Multiband-Dynamik: neues Gerät, Rechenkern, Modell, Engine, Messplatz-Kandidat | fertig, zusammengeführt (`4153af3`), Bericht `docs/messungen/messplatz/mb-multiband/bericht.md` (349 Fälle in `abgleich.md`) |
| D | `docs/osy-59-aussehen` | Aussehen der drei Vorbilder als Beschreibung (Maße, Farben, Verhalten) für die Oberflächen | fertig, zusammengeführt (`2c9475b`): `docs/geraete-recherche/aussehen-{eq,limiter,multiband,aufnahmeweg}.md` |
| UI-Q | `feat/osy-59-eq-oberflaeche` | Fenster des Kanal-EQ im Aussehen des Vorbilds, gemeinsame Bausteine, Analyzer mit Kollisionsanzeige und Spectrum Grab, Instanzliste, Klaviatur, EQ-Angleich | zwei Schritte zusammengeführt (`44187be`): 41 Bilder in `docs/bilder/fabfilter-nachbau/eq/`, Beschreibung `docs/kanal-eq-oberflaeche.md`; ein kleiner dritter Schritt folgt nach Q2 (gezackte Kurve des spektralen Bands, Pegel im Schwellen-Schieber) |
| UI-MB | `feat/osy-61-multiband-oberflaeche` | Fenster der Multiband-Dynamik im Aussehen des Vorbilds, Bänder im Spektrum ziehen | fertig, zwei Schritte zusammengeführt (`b41242a`): 29 Bilder in `docs/bilder/fabfilter-nachbau/multiband/`, Beschreibung `docs/multiband-oberflaeche.md` |
| UI-L | `feat/osy-60-limiter-oberflaeche` | Fenster des Limiters im Aussehen des Vorbilds mit laufender Wellenform und Lautheitsanzeige | fertig, zusammengeführt (`ee1b2cd`): 36 Bilder in `docs/bilder/fabfilter-nachbau/limiter/`, Beschreibung `docs/limiter-oberflaeche.md`; Paket L hängt im zweiten Schritt die neuen Parameter-IDs und die Ansicht im Projekt um |

## Startbefehl, Testliste, Abgleichsberichte, Bilder

Folgen, sobald die ersten Pakete zusammengeführt sind.

## Offene Fragen an Steven

Bis Steven antwortet, gilt jeweils die genannte Vorgabe; jede ist an einer Stelle änderbar.

1. **Namen von Stilen und Modi.** Vorgabe: eigene deutsche Namen (der Auftrag verlangt eigene
   Namen). Die Stilnamen des Limiter-Vorbilds (Transparent, Punchy, Modern …) sind allgemeine
   Wörter; „Natural Phase“ und „Dynamic Phase“ sind Namen des Herstellers für seine Verfahren.
   Sollen Stile die englischen Wörter tragen, damit du sie wiedererkennst?
2. **Kennfarbe des Gerätenamens** oben links wie im Vorbild (EQ `#f5af2b`, Limiter `#d4283b`,
   Multiband `#fdcc25`), daneben das Zeichen von OSYNTH. Vorgabe: ja.
3. **Menüs.** Die Vorbilder nutzen die hellen Menüs des Betriebssystems. Vorgabe: die dunklen
   Menüs von OSYNTH.
4. **Fenstergrößen.** Vorgabe: frei ziehbar, Startgröße wie die mittlere Größe des Vorbilds;
   keine festen Größenstufen, keine kompakte Ansicht des Limiters.
5. **Eigene Bilder der laufenden Vorbilder.** Der unsichtbare Aufnahmeweg steht
   (`docs/geraete-recherche/aussehen-aufnahmeweg.md`, verschachtelter KWin ohne Verbindung zu
   deinem Bildschirm, mit einem Testfenster geprüft). Mit den Plugins selbst ist er nicht
   gelaufen: Ist bei dir gerade ein yabridge-Plugin offen, hängt sich der Lauf an denselben
   `wineserver`. Wann darf das einmal gebündelt laufen?
6. **Q-Zählung (OSY-83).** Umschaltbar gebaut; welche soll die Vorgabe sein?

Die Vergleichsbilder Vorbild/Nachbau liegen außerhalb des Repos unter
`~/.cache/osynth-vorlagen/vergleich/`, weil die Vorlagen nicht ins Repo sollen.

---

## Regeln für alle Unterpakete

`AGENTS.md` gilt vollständig. Dazu:

**Rücksicht auf Stevens Rechner (er macht parallel Audio):**
- Jeder Bau, Test und Messlauf: `nice -n 19 env CARGO_BUILD_JOBS=3 cargo …`, Tests mit
  `-- --test-threads=4`. Mehrere Pakete bauen gleichzeitig, deshalb nur 3 Jobs je Paket.
- Immer `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party` setzen. Nie den ganzen
  Workspace bauen, nur die betroffenen Crates (`-p …`).
- Frischer Worktree ohne `target/`: einmal
  `cp -a --reflink=always /home/stevenh/.t3/worktrees/daw/feat-osy-59-fabfilter-n-852ad9191c9d212d/target/debug target/debug`
  (und `target/release` genauso, wenn der Messplatz als Release gebraucht wird). Kostet keinen Platz.
- Keine Fenster öffnen, nichts hörbar abspielen, nichts an PipeWire, Wine oder yabridge ändern,
  keine Systempakete. Tests, die das Programm bedienen, nur im Sandkasten
  (`crates/osynth/tests/pruefhilfe/`). Je Testlauf `OSYNTH_DEMO_ORDNER=<eigener Temp-Ordner>`.
- Bei jedem Lauf, der Plugins sucht oder lädt: `DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x`.

**FabFilter-Plugins messen (jede Ladung stört Steven):**
- Nur über `osynth-messplatz`, nur als Messreihe mit `"halten": true` am Kandidaten (ein
  Prozessstart für die ganze Reihe, siehe `docs/messplatz.md`). Je Paket höchstens **zwei**
  solche Läufe: die Reihe vorher vollständig planen, mit eigenen Geräten oder `echo` trocken
  proben, dann einmal laufen lassen. Danach nur noch gegen die gespeicherten `daten.json`
  arbeiten (`osynth-messplatz vergleichen`).
- Referenzdaten des Originals nach `docs/messungen/messplatz/<paket>/referenz/`, WAV-Rohdaten
  nicht ins Repo.
- Keine Plugin-Datei lesen, öffnen, dekompilieren. Was die Vorbilder können, kommt aus
  öffentlichen Quellen (Handbuch, Herstellerseite, Testberichte) und aus Messwerten.
- Im Code, in der Oberfläche und in Parameternamen keine Namen von FabFilter; in Berichten
  und Kommentaren darf das Vorbild genannt werden.

**Git:**
- Eigener Branch wie in der Tabelle, abgezweigt vom Stand des Auftrags. Kleine, benannte
  Commits. Nichts pushen, nichts in andere Branches zusammenführen, kein `git stash` ohne Marke.
- Nur das eigene Gebiet anfassen (steht im Auftrag des Pakets). Was woanders nötig wäre, im
  Abschlussbericht nennen.

**Qualität:**
- Jede Funktion mit Test. Audio-Pfad: `assert_no_alloc`, Blockgrößen 1 bis `max_block`,
  Selbstheilung bei `NaN`/`Inf`, Denormal-Schutz. Belegtes (B), Gemessenes (M) und
  Angenommenes (A) im DSP-Code kennzeichnen.
- Alte Projekte (r521) müssen weiter laden und gleich klingen: neue Felder mit
  `#[serde(default)]`, bestehende Parameter-IDs und Serde-Namen bleiben.
- Was sich nicht angleichen lässt, ehrlich benennen, mit Zahl.

**Parameter-IDs (damit die Pakete nicht kollidieren):**
- Kanal-EQ, global: ID 2 bis 9 gehören Q1, ID 10 bis 15 gehören Q2.
- Kanal-EQ, je Band: Die 16 Plätze je Band ab ID 16 sind bis auf k = 15 belegt. Weitere
  Band-Parameter liegen in einem zweiten Block ab `EXT_BASIS = 400`:
  `band_ext(platz, k) = 400 + 16 · platz + k`. k 0 bis 7 gehören Q1, k 8 bis 15 gehören Q2.
- Anzeige: Jedes Gerät bündelt seine neuen Anzeigewerte in **einem** eigenen Typ im eigenen
  Modul und hängt genau ein Feld an `osynth_geraete::Anzeige`.
