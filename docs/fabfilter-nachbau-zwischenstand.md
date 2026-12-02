# Nachbau von Pro-Q 4, Pro-L 2 und Pro-MB: Zwischenstand (Auftrag 0291)

Stand: 02.12.2026, 20 Uhr. Branch `feat/osy-59-fabfilter-nachbau`, abgezweigt vom UI-Branch
`feat/ui-feinschliff-2026-12-02` (r521). Nichts ist nach `main` oder in den UI-Branch
zusammengeführt.

Drei eigene Geräte sind zu Gegenstücken der Vorbilder ausgebaut: der **Kanal-EQ** (Pro-Q 4,
OSY-59), der **Limiter** (Pro-L 2, OSY-60) und neu die **Multiband-Dynamik** (Pro-MB, OSY-61).
Jedes ist am Messplatz gegen sein Original gemessen, und jedes hat ein Fenster im Aussehen
seines Vorbilds, alles selbst gezeichnet und mit eigenen Namen.

Alle Unterpakete sind abgeschlossen und zusammengeführt, der UI-Branch mit dem Sampler
(Auftrag 0290, `041cfd2`) ist hereingeholt.

## Tests auf dem Endstand

| Was | Ergebnis |
|---|---|
| `cargo test` für `osynth-modell`, `osynth-geraete`, `osynth-engine`, `osynth-messplatz`, `osynth-messplatz-pruefplugin`, `projektstand`, `osynth-ipc`, `osynth-plugin-host`, `osynth` | 203 Testprogramme, 1562 Tests bestanden, 0 gescheitert, 8 ausgelassen (alle schon vorher `#[ignore]`: PipeWire/JACK, Hardware-Probe, yabridge-Kontakt, zwei Übersichten, zwei Doc-Beispiele) |
| darin der Engine-Test `pro_c3_mit_sidechain` (lädt Pro-C 3 über yabridge) | bestanden, einmal gelaufen |
| `cargo tree -p osynth -e normal \| grep -iE "x11\|xcb\|xlib"` | leer |
| Prüfreihe des Messplatzes mit Python-Gegenprobe | bestanden: 462 Fälle, 6030 Prüfungen |
| `assert_no_alloc` | in den Echtzeit-Tests aller drei Geräte, in allen Modi |

Ein Test der Liste der eigenen Geräte war nach dem Hereinholen des Samplers rot (er erwartete
fünf Geräte) und ist angepasst. Ein Test ist wackelig und gehört nicht zu diesem Auftrag:
`pruefung_wiedergabe_export::app_wiedergabe_gleicht_dem_export_als_bandmaschine` scheiterte in
einem von sechs Läufen um ein Sample Versatz (OSY-105).

**Nicht gelaufen:** ein Leistungs-Messlauf über die echte Engine (`osynth --leistung`). Er hängt
einen stummen Client an Stevens Audiogerät und startet fünf Serum-2-Prozesse; Rechenplan,
Plugin-Übergabe und Frist sind in diesem Auftrag unberührt. Der hereingeholte Sampler ändert
`kern.rs` und `steuerung.rs` und bringt seine eigenen Läufe mit
(`docs/messungen/leistung/sampler-64-stimmen*.json`). Vor dem Zusammenführen nach `main`
sollte ein Kontrolllauf stehen, wenn Steven gerade nicht aufnimmt.

## Rechenzeit der Geräte

Offline am Messplatz, 48 kHz, Blöcke von 512 Samples, Anteil eines Kerns (Median / 99 % /
Höchstwert):

| Gerät und Einstellung | Median | 99 % | Höchstwert |
|---|---:|---:|---:|
| Kanal-EQ, 8 Bänder, Ohne Latenz | 0,28 % | 0,30 % | 0,34 % |
| Kanal-EQ, 8 Bänder, Natürliche Phase | 0,59 % | 0,79 % | 1,42 % |
| Kanal-EQ, 8 Bänder, Lineare Phase (Mittel) | 0,84 % | 0,96 % | 1,75 % |
| Kanal-EQ, 8 dynamische Bänder (Paketmessung auf belastetem Rechner) | 2,0 % | 3,5 % | |
| Kanal-EQ, 1 spektrales Band, Auflösung Mittel (Paketmessung) | 2,0 % | 4,4 % | |
| Limiter, Werkseinstellung | 1,19 % | 1,70 % | 4,24 % |
| Multiband, 6 Bänder, Dynamisch / Linear / Minimal | 4,27 % / 3,71 % / 4,26 % | 5,70 % / 4,48 % / 4,74 % | 8,84 % / 6,93 % / 5,38 % |

Zum Vergleich aus OSY-87: Pro-L 2 1,44 %, Pro-MB mit einem Band 0,44 %, Pro-Q 4 mit einem
Band 0,24 %. **Die Multiband-Dynamik ist mit sechs Bändern teuer** (rund 0,7 % je Band); das
steht als OSY-100.

## Startbefehl

Aus dem Worktree, ohne Installation:

```bash
cd /home/stevenh/.t3/worktrees/daw/feat-osy-59-fabfilter-n-852ad9191c9d212d
OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party cargo run --release -p osynth
```

Das Paket baut `tools/paket-arch.sh` (im Worktree mit `OSYNTH_THIRD_PARTY`); es liegt unter
`target/paket/osynth-0.1.0.r<Commits>.g<Commit>-1-x86_64.pkg.tar.zst`. Installieren macht
Aleister.

> **Leise anfangen.** Kopfhörer oder Interface vor dem ersten Abspielen leise drehen. Der
> Kopfhörer-Deckel (−12 dB) und der Ausgangsschutz (+18 dBFS) laufen wie immer als letzte
> Stufe. Den Limiter zuerst mit Verstärkung 0 dB öffnen, die Multiband-Dynamik zuerst ohne
> Bänder.

## Testliste für Steven

Die drei Geräte stehen wie bisher unter *OSYNTH* im Insert-Menü. Die Fenster sehen aus wie
die Vorbilder und werden so bedient. Was vom Vorbild abweicht, steht je Gerät unter „Was
abweicht“.

### Kanal-EQ (OSY-59)

1. **Bänder:** Klick oder Doppelklick ins Display legt ein Band an, Ziehen stellt Frequenz
   und Gain, Mausrad das Q. Im schwebenden Feld: Form (elf Formen als Leiste mit Symbolen,
   neu Kipp-Shelf, Flache Kippe, Allpass), Flanke (6 bis 96 dB/Okt, bei Hoch- und Tiefpass
   danach „Steilwand“), Kanal (Stereo, Links, Rechts, Mitte, Seite).
2. **Mehrere Bänder:** Rahmen ziehen oder Strg-Klick, gemeinsam ziehen; Rechtsklick für
   Kopieren, Einfügen (auch in eine andere Instanz), Teilen, Löschen.
3. **Dynamisches Band:** am Ring um den Gain-Regler ziehen oder im Menü „dynamisch“. Schwelle
   automatisch (der Schieber zeigt den laufenden Pegel und die wirksame Schwelle),
   aufgeklappt Attack und Release in Prozent, Auslöser „Band/Frei“ (bei „Frei“ die Linie
   mit zwei Griffen über dem Feld), Sidechain als Quelle. Kopfhörer-Knopf: Band bzw.
   Auslöser abhören, solange gehalten. Das Ein/Aus-Zeichen im Buckel umgeht nur die Dynamik.
4. **Spektrale Dynamik:** Schalter im Buckel des Felds; die gelbe Kurve zackt dann je
   Frequenz mit. Kostet Latenz (Fußleiste zeigt sie).
5. **Phasenmodus** in der Fußleiste: Ohne Latenz, Natürliche Phase, Lineare Phase (mit
   Auflösung). Die Latenz steht daneben; die Spur wird ausgeglichen.
6. **Charakter** (Sauber, Dezent, Warm), **Auto Gain**, Gain-Skalierung, Balance und Phase
   drehen im Ausgangsfeld unten rechts.
7. **Analyzer:** Vor/Nach/Sidechain. Maus 1,5 s über dem Spektrum ruhen lassen: Es friert
   ein, die Spitzen bekommen Griffe, an denen man ein Band herauszieht. Im Analyzer-Feld
   eine andere EQ-Instanz wählen: Ihr Spektrum erscheint, Überdeckungen werden rot.
8. **Instanzliste:** Knopf oben, alle Kanal-EQs des Projekts mit Spurname und kleiner Kurve;
   Klick wechselt das Fenster.
9. **Klaviatur** am unteren Rand: Klick rastet ein Band auf den Ton.
10. **EQ-Angleich:** Rechtsklick ins Leere oder Menü an einer Kachel der Instanzliste. Bezug
    wählen (Sidechain, andere Instanz, gespeichertes Spektrum), aufnehmen, Zahl der Bänder
    am Schieber, „Fertig“.
11. **Q-Zählung:** Einstellungen › Allgemein › Kanal-EQ (Vorgabe: wie das Vorbild, OSY-83).
12. **Altes Projekt laden:** Ein Projekt aus r521 mit EQ muss klingen wie vorher.

### Limiter (OSY-60)

1. **Verstärkung** am großen Regler links hochziehen, bis die rote Pegelminderung erscheint;
   der Deckel steht unten rechts („Deckel: −1,0 dBTP“).
2. **Stil:** Knopf im Erweitert-Feld (der Doppelpfeil klappt es auf). Acht Stile; ihre
   Vorbilder: Klar (Modern), Transparent, Druckvoll (Dynamic), Laut (Aggressive), Sanft
   (Safe), Wuchtig (Punchy), Ausgewogen (Allround), Gruppe (Bus).
3. **Erweitert:** Lookahead, Attack, Release, Kopplung für Transienten und Release.
4. **Fußleiste:** True Peak begrenzen, Überabtastung (Aus bis 32×), Dither (16 bis 24 Bit,
   vier Rauschformen), DC-Filter, 1:1 Abhören, Differenz abhören.
5. **Lautheit** rechts: momentan, Kurzzeit, integriert; Ziel wählen (−9, −14, −23, −24 LUFS
   oder eigener Wert). Über dem Ziel wird die Anzeige orange bis rot. Pause und Zurücksetzen
   darunter; beim Start der Wiedergabe setzt sie sich selbst zurück (abschaltbar).
6. **Anzeigeart und Maßstab** der Wellenform über die Knopfgruppe unten rechts im Display.
7. **Sidechain löst aus:** Schalter unter dem Deckel-Regler, Quelle im Ausgangsfeld.

### Multiband (OSY-61)

1. **Band anlegen:** Klick ins leere Display; als Ganzes am Punkt verschieben, die Grenzen
   an den gestrichelten Linien ziehen. Nachbarn rasten ein; an einer gemeinsamen Grenze
   erscheinen Teilen und Lösen.
2. **Im Streifen:** Bereich direkt ziehen, Flankenknöpfe (stufenlos ziehen, Klick für die
   üblichen Stufen), S und M für Solo und Stumm.
3. **Bedienfeld:** Schwelle, Bereich, Attack, Release, Pegel; Kompression/Expansion, Ratio,
   Knie, Lookahead.
4. **Experte** (Lasche rechts am Feld): Erkennung Band/Frei, Eigen/Extern (Sidechain),
   Abhören, Kopplung und „nur Mitte/Seite“.
5. **Fußleiste:** Modus Dynamisch, Linear, Minimal; Überabtastung; Lookahead; Mix; Ein- und
   Ausgang.

## Abgleich gegen die Originale

Je Gerät ein Bericht mit Kurven und jedem Fall einzeln. Hier nur das Wichtigste.

### Kanal-EQ gegen Pro-Q 4

Berichte: [Bandformen und Phase](messungen/messplatz/q1-eq-filter-phase/bericht.md),
[Dynamik und Spektral](messungen/messplatz/q2-eq-dynamik/bericht.md). Vier Messläufe am
Original (234, 102, 239 und 559 Fälle).

| Was | Abweichung |
|---|---|
| Glocke, Kerbe, Bandpass, Shelf, Kipp-Shelf, Flache Kippe, alle Flanken | 0,0001 bis 0,002 dB |
| Hoch- und Tiefpass 6 bis 96 dB/Okt | bis 0,02 dB |
| Allpass | Betrag 0,0002 dB, Phase 0,09° |
| Steilwand: ohne Latenz / Lineare Phase / Natürliche Phase | 0,0007 dB / 0,0004 dB / Flanke bis 0,8 dB |
| Latenz der Phasenmodi bei 48 kHz | wie das Original: 0, 320, 3072 bis 66 560 Samples |
| Natürliche Phase: Betrag / Phase | 0,0001 dB / 0,002° |
| Lineare Phase: Betrag, Vor-Echo | 0,008 dB; Vor-Echo in allen fünf Auflösungen gleich |
| Charakter: Aliasing bei 0 dBFS | Dezent −91,8 dBc (Original −90,8), Warm −89,8 dBc (Original −31,6) |
| Auto Gain | im Mittel 0,09 dB, schlechtester Fall 0,19 dB |
| Dynamisches Band: Kennlinie | 0,04 dB |
| Dynamisches Band: Attack und Release bis 63 % | im Median 0,8 % und 1,2 % |
| Dynamisches Band: Verzerrung beim Regeln | unter −160 dB (Original −42 bis −119 dB) |
| Spektrale Dynamik: Kennlinie eines Tons / Nebentöne | 0,85 dB / im Mittel 1,17 dB, am Rand bis 6,5 dB |

### Limiter gegen Pro-L 2

Bericht: [Limiter](messungen/messplatz/l-limiter/bericht.md). Zwei Messläufe (345 und 125
Fälle).

| Was | Limiter | Pro-L 2 |
|---|---|---|
| Kennlinie je Stil, größte Abweichung | 0,024 bis 0,079 dB | Bezug |
| Pegelminderung über die Zeit, größte RMS-Abweichung über alle Einstellungen | Transparent 0,46 dB, Klar 0,27 dB; die anderen 0,77 bis 1,44 dB | Bezug |
| Wahre Spitze nach BS.1770-4, Deckel −1 dBTP | −1,0000 bis −1,0026 dBTP, keine Überschreitung | −1,0000 bis −1,0050 |
| Wahre Spitze gegen ein längeres Messfilter, klassische Stile | +0,06 bis +0,31 dBTP | +0,38 bis +0,47 |
| Klirr im Bass bei 100 Hz, klassische Stile | −23 / −27 / −25 dB | −21 / −27 / −24 dB |
| Klirr im Bass, klirrarme Stile | bis −171 dB | −59 bis −135 dB |
| Lautheit bei gleichem Material | klassische Stile 0,18 bis 0,26 LU leiser, klirrarme 0,2 bis 0,7 LU leiser | Bezug |
| Dither-Rauschen je Form (LSB) | 0,50 / 0,75 / 1,68 / 4,16 | 0,50 / 0,75 / 1,70 / 4,16 |
| Latenz bei 48 kHz | 412 Samples, immer | 487 bis 3142 je Stil |
| Rechenzeit je 512er-Block ohne Überabtastung | rund 126 µs (auf belastetem Rechner gemessen und umgerechnet) | 153 µs |

### Multiband gegen Pro-MB

Bericht: [Multiband](messungen/messplatz/mb-multiband/bericht.md), 349 Fälle in
`abgleich.md`. Drei Messläufe (203, 22 und 133 Fälle).

| Was | Abweichung |
|---|---|
| Summe der Bänder neutral, Dynamisch und Linear | 0,000 dB und 0,00° |
| Summe neutral, Minimal | Allpass wie das Original, Betrag 0,0006 dB, Phase auf 0,009° gleich |
| Flanken, Linear und Minimal | 0,02 dB |
| Modus Dynamisch: verschiedene Kanten, Stumm, 6 und 18 dB/Okt bei −12 dB | 0,01 bis 0,07 dB |
| Kennlinie (35 Fälle) | meist unter 0,1 dB, bis 0,44 dB bei Absenkungen über 20 dB |
| Attack 0 % / 20 % | 0,48 / 0,81 ms (Original 0,48 / 0,83) |
| Sidechain, freier Erkennungsbereich, Kopplung, nur Mitte/Seite | 0,03 bis 0,5 dB |
| Latenz bei 48 kHz | wie das Original: 960 mit Lookahead, in Linear 3072 dazu |

## Was abweicht

Ehrlich und mit Zahl; die Berichte nennen mehr.

**Kanal-EQ**
- Natürliche Phase mit Bändern auf gemischten Kanalwegen (Links/Rechts zusammen mit
  Mitte/Seite): Hier ist sie nur eine Näherung an das analoge Vorbild und nie lauter als
  „Ohne Latenz“. Ein Fehler, bei dem sie in diesem Fall extrem laut wurde, ist behoben und
  mit einem Zufallstest über 60 Aufstellungen abgesichert.
- Lineare Phase mit vielen Bändern: im Bass so genau, wie die Auflösung es hergibt (24 Bänder
  mit Kerbe bei 250 Hz: 11,5 dB daneben in „Niedrig“, 0,10 dB in „Maximal“), über 1 kHz
  höchstens 0,02 dB. Das ist beim Original genauso.
- Steilwand in Natürlicher Phase bleibt stetig; das Original springt beim Durchfahren
  vermutlich auf einem Raster von 93,75 Hz.
- Charakter: Das Rauschen des Originals (−105 dBFS) fehlt mit Absicht. „Dezent“ hat bei
  51 Hz und hohem Antrieb eine 5 bis 7 dB zu starke zweite Harmonische. Bänder mit viel Gain
  sättigen in „Warm“ beim Original bis 1,7 dB früher.
- Spektrale Dynamik: 4096 Samples Latenz zusätzlich zum Phasenmodus (in Linearer Phase 9216
  statt 5120 gesamt); Einsatz 5 bis 10 ms früher als das Original.
- Neue dynamische Bänder regeln einen gleichmäßigen Ton mit der vollen Dynamik wie das
  Original. Die Einstellung aus ge-16 (halbe Dynamik) gilt nur noch für Bänder aus alten
  Projekten („Klassisch“).
- Sidechain-Auslösung der dynamischen Bänder ist am Original nicht gemessen.
- Nicht gebaut: Kopplung von Gain und Q, Zeichnen von Kurven, MIDI Learn, Fenstergrößen als
  Menü, Abhörlautstärke.

**Limiter**
- Feste Latenz 8,6 ms. Aggressive, Bus und Safe mindern beim Original schon 12 bis 40 ms vor
  einer Spitze um bis zu 2,5 dB; das ginge nur mit deren 60 ms.
- Die Höhen-Minderung von Aggressive ist nicht nachgebaut: Sie tritt am Original nur bei
  Dauertönen von 5 bis 12 kHz auf, nicht bei Programm.
- Wuchtig und Druckvoll klirren bei 50 Hz 3 und 4 dB mehr als ihr Vorbild.
- Aliasing bei 1 kHz mit Überabtastung, Transparent: −81 bis −86 dB, Original −82 bis −106 dB.
- Dither rundet jetzt wirklich auf die Wortbreite; der alte Limiter addierte nur Rauschen.
- Geschätzt, weil das Handbuch nichts nennt: Geschwindigkeiten der Anzeigearten, „Slow
  Down“, Kennlinie der Maßstäbe 16 und 48 dB.
- Nicht gebaut: kompakte Ansicht, Surround, MIDI Learn.

**Multiband**
- Modus Dynamisch bei anderen Pegeln als −12 dB: Zwischenflanken bis 1,27 dB, verschieden
  steile Kanten bei tiefer Absenkung bis 3,26 dB, 6 dB/Okt an nur einer Kante bis 4,5 dB.
- Ohne Lookahead gibt das Original rund 10 % schneller frei.
- Nicht gebaut: Panorama an Ein- und Ausgang, MIDI Learn.

## Messplatz: was dazugekommen ist

Verfahren in `docs/messplatz-verfahren.md`, Bedienung in `docs/messplatz.md`, Prüfbericht in
`docs/messplatz-pruefung.md` (462 Fälle, 6030 Prüfungen, bestanden; jede neue Messart mit
Prüfgerät bekannter Antwort und zweiter Rechnung in Python).

| Messart | Befehl |
|---|---|
| Vor-Echo bei Linear Phase | `messen vorecho` |
| Zeitverhalten dynamischer Bänder, Auslöser auch an der Sidechain | `messen band` |
| Summe der Crossover | `--neutral`, `summe` |
| True Peak und Werte zwischen den Samples | `messen spitzen` |
| Aliasing über die Frequenz, Zweiton | `messen aliasprofil`, `messen zweiton` |
| Lautheit und Einhaltung von Zielen | `messen lautheit` |
| Kanäle einzeln, Mitte/Seite | `--kanaele`, `--ausgaenge` |
| Plugin über die ganze Messreihe geladen halten | `"halten": true` in der Messreihe |

## Bilder

Eigene Bilder (ohne Fenster über das Beispiel `ansicht` erzeugt):

| Gerät | Ordner | Zum Einstieg |
|---|---|---|
| Kanal-EQ | `bilder/fabfilter-nachbau/eq/` (41) | [Band gewählt](bilder/fabfilter-nachbau/eq/eq-band-1149x690@1.png), [dynamisch](bilder/fabfilter-nachbau/eq/eq-dynamik-1149x690@1.png), [spektral](bilder/fabfilter-nachbau/eq/eq-spektral-1149x690@1.png), [Angleich](bilder/fabfilter-nachbau/eq/eq-angleich-3-1149x690@1.png), [Instanzliste](bilder/fabfilter-nachbau/eq/eq-instanzen-1149x690@1.png), [Spitzen greifen](bilder/fabfilter-nachbau/eq/eq-greifen-1149x690@1.png) |
| Limiter | `bilder/fabfilter-nachbau/limiter/` (36) | [im Lauf](bilder/fabfilter-nachbau/limiter/lim-lauf-950x570@1.7.png), [Erweitert](bilder/fabfilter-nachbau/limiter/lim-erweitert-950x570@1.7.png), [über dem Ziel](bilder/fabfilter-nachbau/limiter/lim-ueber-950x570@1.7.png), [in der App](bilder/fabfilter-nachbau/limiter/lim-app-2259x1271@1.7.png) |
| Multiband | `bilder/fabfilter-nachbau/multiband/` (29) | [Band gewählt](bilder/fabfilter-nachbau/multiband/mb-band-900x584@1.7.png), [Experte](bilder/fabfilter-nachbau/multiband/mb-experte-900x584@1.7.png), [Regelung](bilder/fabfilter-nachbau/multiband/mb-regelung-900x584@1.7.png), [in der App](bilder/fabfilter-nachbau/multiband/mb-app-2259x1271@1.7.png) |

**Vergleichsbilder Vorbild neben Nachbau** liegen außerhalb des Repos, weil die Vorlagen
nicht ins Repo sollen:

- `/home/stevenh/.cache/osynth-vorlagen/vergleich/eq/` (01 bis 15)
- `/home/stevenh/.cache/osynth-vorlagen/vergleich/limiter/` (01 bis 12)
- `/home/stevenh/.cache/osynth-vorlagen/vergleich/multiband/` (01 bis 09)

Jeweils `01-gesamt.png` zeigt das ganze Fenster. Was je Bild noch abweicht, steht in
`docs/kanal-eq-oberflaeche.md`, `docs/limiter-oberflaeche.md` und
`docs/multiband-oberflaeche.md`. Die Vorlagen sind öffentliche Bilder des Herstellers und aus
Testberichten; eigene Bilder der laufenden Vorbilder gibt es noch nicht (Frage 3).

## Offene Fragen an Steven

Bis du antwortest, gilt die genannte Vorgabe; jede ist an einer Stelle änderbar.

**Alle drei Geräte**
1. **Namen.** Vorgabe: eigene deutsche Namen. Limiter-Stile: Klar (Modern), Transparent,
   Druckvoll (Dynamic), Laut (Aggressive), Sanft (Safe), Wuchtig (Punchy), Ausgewogen
   (Allround), Gruppe (Bus). EQ: Ohne Latenz, Natürliche Phase, Lineare Phase; Sauber,
   Dezent, Warm. Multiband: Dynamisch, Linear, Minimal. Die Stilnamen des Limiter-Vorbilds
   sind allgemeine englische Wörter; sollen sie so heißen, damit du sie wiedererkennst?
   Dasselbe gilt für die Beschriftungen (SCHWELLE oder THRESHOLD, VERSTÄRKUNG oder GAIN):
   Deutsch macht einige Felder breiter als im Vorbild.
2. **Menüs.** Vorgabe: die dunklen Menüs von OSYNTH; die Vorbilder nutzen die hellen des
   Betriebssystems.
3. **Eigene Bilder der laufenden Vorbilder.** Der unsichtbare Aufnahmeweg steht
   (`docs/geraete-recherche/aussehen-aufnahmeweg.md`), ist aber nur mit einem Testfenster
   geprüft. Ist bei dir ein yabridge-Plugin offen, hängt sich der Lauf an denselben
   `wineserver`. Wann darf das einmal gebündelt laufen?
4. **Fenster.** Vorgabe: frei ziehbar, Startgröße wie die mittlere des Vorbilds, keine festen
   Größenstufen.
5. **Ansicht und Rückgängig.** Anzeigebereich, Zoom und Anzeigeart stehen im Projekt; jede
   Änderung daran ist ein Schritt für Strg+Z. Soll die Ansicht am Verlauf vorbeigehen?

**Kanal-EQ**
6. **Q-Zählung (OSY-83).** Vorgabe: wie das Vorbild. Eine neue Glocke zeigt dann „1,41“,
   weil die Mitte des Reglerwegs innen Q 1 ist; im Vorbild steht dort „1“. Soll der
   Reglerweg angepasst werden?
7. **Automatische Schwelle (ge-16).** Neue dynamische Bänder regeln einen gleichmäßigen Ton
   mit der vollen Dynamik wie das Vorbild, nicht mit der halben wie in deiner Einstellung
   vom 1.12. Gewollt?
8. **Sauberer als das Vorbild.** Dynamische Bänder verzerren bei schnellen Zeiten nicht
   (Vorbild bis −42 dB THD), „Warm“ erzeugt kein Aliasing (Vorbild −31,6 dBc), das Rauschen
   des Charakters fehlt. Vorgabe: so lassen.
9. **Spektrale Dynamik in Linearer Phase:** 9216 statt 5120 Samples Latenz. Reicht das, oder
   soll sie mit dem Kern der Linearen Phase zusammengelegt werden (größerer Umbau)?
10. **Ein Klick ins Leere legt ein Band an** (wie im Vorbild). Bleibt das, oder nur
    Doppelklick?
11. **EQ-Angleich:** Das Feld steht oben in der Mitte. Im Vorbild hängt es an der
    Instanzliste, die dabei offen bleibt und die halbe Höhe kostet. Welche Lage? Sollen
    gespeicherte Bezugsspektren beim Sichern einen Namen bekommen?
12. **Abhörfilter** (eigener Entwurf): Bandpass mit 12 dB/Okt je Seite, Shelf und Cut mit
    24 dB/Okt. Passt das nach Gehör? Abhörlautstärke gewünscht?
13. **Bandfarben:** Die Kurzfassung in der Geräte-Kette nutzt die Makrofarben, das Fenster
    die Farben des Vorbilds. Angleichen?

**Limiter**
14. **Klirrarme Stile** (Klar, Laut, Gruppe): im Bass 33 bis 40 dB sauberer als ihr Vorbild,
    dafür 0,2 bis 0,7 LU leiser. So lassen (Vorgabe) oder so laut wie das Vorbild mit dessen
    Klirr? Das ist je Stil eine Umstellung.
15. **Latenz:** fest 8,6 ms. Sollen Laut, Gruppe und Sanft die 60 ms ihres Vorbilds
    bekommen, damit sie schon vor einer Spitze mindern? Der Stil wäre dann nicht mehr
    automatisierbar.
16. **Beim Öffnen:** Anzeigeart „Schnell“ und Maßstab „Lautheit“. Lieber „Langsam bis voll“
    wie im Vorbild? Stimmt „Slow Down“ mit deiner Erinnerung (Bild
    `lim-art-langsam-bis-voll-950x570@1.7.png`)?

**Multiband**
17. **Name:** „Multiband“ oder „Multiband-Dynamik“?
18. **Breite eines neuen Bands:** zwei Oktaven um den Klick. Passt das? Und: Ein `+` über
    einem bestehenden Band teilt es an der Maus. Verhält sich das Vorbild so?
19. **Band ohne Platz** (Bild `mb-ohne-platz`): „Platz schaffen“ kürzt das Band darunter.
    Soll stattdessen das Band ohne Platz ausweichen?
20. **Flanke im Modus „Minimal“:** Das Schild zeigt „24 dB/Okt, gestellt 21 dB/Okt“, weil
    dort wie im Vorbild in 12er-Stufen gerechnet wird. Reicht das?

## Was Steven und Aleister sonst wissen sollten

- **Geladene fremde Plugins.** Für die Messungen liefen neun gebündelte Läufe an den
  Originalen (Pro-Q 4 viermal, Pro-L 2 zweimal, Pro-MB dreimal), je ein Prozessstart. Dazu
  einmal Pro-C 3 über einen vorhandenen Engine-Test und zweimal Serum 2 über die Demo bei
  frühen Bildläufen. Ob `DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x` die
  yabridge-Meldungen ganz unterdrückt, ist nicht nachgeprüft.
- **Alte Projekte.** Bänder, Stile und Automation aus r521 laden und klingen wie vorher: Der
  EQ führt je Band einen Rechenstand, die Dynamik den Modus „Klassisch“, der Limiter behält
  die alten Parameter-IDs mit ihren alten Bereichen. Eine Ausnahme mit Absicht: der Dither
  des Limiters.
- **Gemeinsame Bausteine der drei Fenster** liegen in `crates/osynth/src/eigen/vorbild.rs`,
  einige noch in `eigen/multiband/teile.rs` und `eigen/limiter/`; zusammenlegen wäre ein
  Aufräumschritt ohne Wirkung nach außen.
- **Im Limiter** steckt erstmals handgeschriebener SSE2/AVX-Code
  (`limiter/spaltensumme.rs`), laut Test bitgleich zur einfachen Schleife.

## Neue Issues aus diesem Auftrag

| Issue | Inhalt |
|---|---|
| OSY-100 | Multiband: Rechenzeit senken (sechs Bänder kosten 4,3 % eines Kerns) |
| OSY-101 | Limiter: Reste gegen Pro-L 2 (Aliasing mit Überabtastung, Bass-Klirr bei 50 Hz, Enden von Release und Lookahead) |
| OSY-102 | Kanal-EQ: Reste gegen Pro-Q 4 (spektrale Dynamik in Linearer Phase, Sidechain messen, Kopplung Gain–Q) |
| OSY-103 | Multiband: Modus „Dynamisch“ bei tiefen Absenkungen und Zwischenflanken |
| OSY-104 | Gemeinsame Bausteine der drei Fenster zusammenlegen |
| OSY-105 | Wackeliger Test: Wiedergabe gegen Export als Bandmaschine |

## Stand der Unterpakete

| Paket | Branch | Inhalt | Stand |
|---|---|---|---|
| M | `feat/osy-63-messarten` | Messplatz: neue Messarten | fertig |
| Q1 | `feat/osy-59-eq-filter-phase` | Kanal-EQ: Bandformen, Phasenmodi, Charakter, Auto Gain, Q-Zählung | fertig, vier Schritte zusammengeführt (`b36a8a5`) |
| Q2 | `feat/osy-59-eq-dynamik` | Kanal-EQ: dynamische und spektrale Bänder, EQ-Angleich, Abhören | fertig |
| L | `feat/osy-60-limiter-dsp` | Limiter: Rechenkern | fertig |
| MB | `feat/osy-61-multiband-dsp` | Multiband: Rechenkern, Modell, Einbindung | fertig |
| D | `docs/osy-59-aussehen` | Aussehen der Vorbilder als Beschreibung | fertig |
| UI-Q | `feat/osy-59-eq-oberflaeche` | Fenster des Kanal-EQ, gemeinsame Bausteine | fertig, drei Schritte zusammengeführt (`a053114`) |
| UI-L | `feat/osy-60-limiter-oberflaeche` | Fenster des Limiters | fertig |
| UI-MB | `feat/osy-61-multiband-oberflaeche` | Fenster der Multiband-Dynamik | fertig |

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
