# Teil 3: Time-Stretch und Pitch

Frage dieses Durchstichs: Klingen fertige Stretch-Bibliotheken gut genug für die DAW, und lassen sie sich sauber aus Rust ansprechen? Die Technik-Frage beantwortet dieser Bericht. Die Klang-Frage beantwortest du mit dem Blindtest.

> **Nachtrag 27.11.2026, 19:15:** Steven hat den Blindtest gemacht. Ergebnis und Urteil stehen in [durchstich-bericht.md, Abschnitt 3](durchstich-bericht.md#3-time-stretch-und-pitch): **geht mit zwei Modi** – Signalsmith für Drum-Tempo, Rubber Band R3 für Melodisches und Pitch. Das vorläufige Urteil in Abschnitt 7 unten ist damit überholt.

## Kurzfassung

- Alle vier Verfahren laufen aus Rust heraus im Streaming-Betrieb, so wie die DAW sie beim Abspielen nutzen würde: Rubber Band v4 (R3), Signalsmith Stretch, Bungee und ein eigener Beats-Modus. Dazu SoundTouch als untere Messlatte. Der FFI-Weg ist belegt: `build.rs` baut Bungee und die C++-Header mit `cc`, Rubber Band hängt über `pkg-config` dran.
- Rechenzeit: Signalsmith braucht 12 ms und Bungee 6–8 ms pro Sekunde Stereo-Audio auf einem Kern. Rubber Band R3 braucht 62–89 ms. Ein Kern schafft also rund 80 Spuren mit Signalsmith, rund 130 mit Bungee und nur etwa 11 mit Rubber Band R3.
- Latenz: Beats 0 ms, Rubber Band 43 ms, Bungee 53 ms, SoundTouch 92 ms, Signalsmith 120 ms. Beim Abspielen von Clips kann die DAW das ausgleichen, indem sie vorausliest. Bei Live-Eingang zählt es.
- Vorläufiges Urteil: **geht mit Einschränkung**. Begründung und Einschränkungen stehen in Abschnitt 7. Das endgültige Urteil hängt am Blindtest.

## 1. Material

Zwei Loops, beide 120 BPM, 2 Takte, 4,000 s, 48 kHz Stereo:

- `material/drums_120bpm.wav`: Bassdrum, Snare mit Ghost-Notes, Clap, Hi-Hats in Achteln und Sechzehnteln, offene Hat, Shaker.
- `material/keys_120bpm.wav`: Klavierakkorde (Am9 – Fmaj7 – Cadd9 – G6) mit Nachschlag und eine Vibraphon-Melodie.

Ich habe beide aus echten Aufnahmen der CC0-Bibliothek VCSL zusammengesetzt. Quelle, Dateien und jeder Bearbeitungsschritt stehen in [`SOUNDS.md`](../SOUNDS.md).

Weil die Loops sequenziert sind, kann das Werkzeug sie auch im Zieltempo (144 bzw. 96 BPM) oder um ±5 Halbtöne versetzt neu spielen. Diese Fassung heißt hier „Ideal“. So würde der Loop klingen, wenn man ihn mit denselben Samples neu einspielt. Sie dient als Maßstab für die Messungen und läuft im Blindtest als versteckter Kandidat mit. Wenn das Ideal im Test nicht oben landet, ist das auch eine Information.

## 2. Verfahren und Einstellungen

Alle Verfahren laufen mit Standardeinstellungen, ohne Feintuning. Die DAW-Engine fordert Blöcke zu 512 Frames an, das Verfahren holt sich dafür so viel Eingang, wie es braucht. Der Clip liegt im Speicher.

| Verfahren | Version | Einbindung | Einstellungen |
|---|---|---|---|
| Rubber Band | 4.0.0 (System) | C-API direkt aus Rust, `pkg-config rubberband` | `ProcessRealTime`, `EngineFiner` (R3), `ThreadingNever`, `PitchHighQuality`, `TransientsCrisp`. Vorlauf nach `getPreferredStartPad()`, Ausgleich nach `getStartDelay()` |
| Signalsmith Stretch | 1.4.0 (+ Signalsmith Linear 0.6.6) | header-only, kleine C-Schicht `cpp/shims.cpp` | `presetDefault` (Block 120 ms, Intervall 30 ms), fester Zufalls-Seed |
| Bungee | Basic 2.4.39 | aus Quellen mit `cc` gebaut (Eigen, PFFFT), C-Funktionstabelle aus `Bungee.h` direkt aus Rust | granulare API, Standard-Korngröße, `resampleMode autoOut` |
| Beats-Modus | eigen (`beats.rs`) | Rust | siehe unten |
| SoundTouch | 2.4.1 (System) | C-Schicht | Standard (WSOLA, Anti-Alias-Filter an). **Nur Anker:** zeigt, wie „deutlich hörbar schlechter“ klingt |

### Beats-Modus

Nach dem Vorbild von Abletons Warp-Modus „Beats“:

1. **Transienten finden.** Spektraler Fluss (FFT 1024, Hop 128), danach samplegenau auf den Anfang des steilsten Pegelanstiegs verfeinert, 0,5 ms davor geschnitten.
2. **Schneiden.** Jeder Slice reicht bis zur nächsten Transiente.
3. **Tempo.** Jeder Slice startet zu seiner neuen Zeit und spielt im Originaltempo. Wird der Loop schneller, schneidet der nächste Slice den vorigen ab (3 ms Ausblende, 0,5 ms Einblende).
4. **Lücken beim Verlangsamen.** Ich habe drei Varianten abgewogen. Stille (Gate) klingt bei Becken, Raumanteil und gehaltenen Tönen abgehackt. Ein einfacher Loop des Slice-Endes brummt und stottert. Gewählt habe ich deshalb einen Loop der letzten 10–80 ms des Slices mit Überblendung, der mit der gemessenen Abklingrate des Slices weiter leiser wird. Das kommt dem natürlichen Ausklingen am nächsten und entspricht in Ableton ungefähr „Loop Forward“ mit Hüllkurve.
5. **Pitch.** Jeder Slice wird resampelt (höher heißt kürzer, tiefer heißt länger) und an seiner Originalposition gestartet. Ist er danach zu kurz, wird er wie in Schritt 4 verlängert. Ist er zu lang, schneidet ihn der nächste Slice ab.

Die Analyse passiert einmal beim Anlegen, in der DAW also beim Import oder Warpen. Abspielen ist danach nur Mischen fertiger Slices.

### Blindtest-Dateien

Jede Variante wird zirkulär gerendert: Der Loop läuft viermal hintereinander in das Verfahren, die dritte Runde wird ausgeschnitten. Man hört also den eingeschwungenen Zustand, und der Loop bleibt nahtlos. Danach richtet das Werkzeug jede Datei am Ideal aus (Kreuzkorrelation am Drum-Loop, derselbe Versatz gilt für den Melodie-Loop) und bringt alle Dateien eines Loops auf dieselbe integrierte Lautheit nach EBU R128: −18,5 LUFS beim Drum-Loop, −16 LUFS beim Melodie-Loop. Keine Datei geht dabei über −1 dBFS.

## 3. Messung: Latenz und Rechenzeit

Rechner: Intel Core i7-13700F (24 Threads), CachyOS. Release-Build, Prozess an einen Kern gebunden (Kern 5, ein P-Kern), ein Thread. Stereo, 48 kHz, Blöcke zu 512 Frames. Je Variante 20 s Ausgang, drei Läufe, Median, gemittelt über beide Loops. „CPU“ heißt: Millisekunden Rechenzeit pro 1 s Audio.

| Verfahren | Latenz (ms) | CPU Tempo +20 % | CPU Tempo −20 % | CPU Pitch +5 | CPU Pitch −5 | Echtzeitfaktor (schlechtester Fall) | längster Block (ms, Budget 10,7) | Anlegen 20-s-Clip, Tempo / Pitch (ms) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Rubber Band 4.0.0 (R3 „finer“) | 42,7 | 67,6 ms | 61,8 ms | 89,3 ms | 83,4 ms | 11× | 5,08 | 1,1 / 1,1 |
| Signalsmith Stretch 1.4.0 | 120,0 | 11,8 ms | 11,7 ms | 12,0 ms | 11,6 ms | 84× | 0,64 | 0,3 / 0,3 |
| Bungee Basic 2.4.39 | 53,3 | 7,1 ms | 7,0 ms | 7,6 ms | 5,5 ms | 131× | 0,36 | 2,0 / 1,9 |
| Beats-Modus (eigen) | 0,0 | 0,1 ms | 0,1 ms | 0,1 ms | 0,1 ms | > 10 000× | 0,06 | 51 / 721 |
| SoundTouch 2.4.1 (Anker) | 91,7 | 1,6 ms | 1,3 ms | 1,7 ms | 1,7 ms | 591× | 0,13 | 0,0 / 0,0 |

Herkunft der Latenzwerte (umgerechnet bei Tempo 1,0):

- Rubber Band: `getStartDelay()` = 2048 Frames (`getPreferredStartPad()` ebenfalls 2048).
- Signalsmith: `inputLatency()` 2880 + `outputLatency()` 2880 Frames.
- Bungee: Die granulare API meldet keine Latenz. Gemessen habe ich, wie weit der angeforderte Eingang (`specifyGrain`) über die gerade ausgegebene Position hinausreicht: 2560 Frames. Das entspricht `Bungee::Stream::latency()` im Push-Betrieb.
- SoundTouch: `getSetting(SETTING_INITIAL_LATENCY)` = 4401 Frames.
- Beats: keine, die Slices liegen fertig vor.

Was die Zahlen für die DAW bedeuten:

- **Rubber Band R3 ist teuer.** Mit 89 ms pro Sekunde passen etwa 11 gestretchte Stereospuren auf einen Kern. Der längste Block braucht 5 ms von 10,7 ms Budget, weil R3 in großen Schritten rechnet und dann einzelne Blöcke viel Arbeit abbekommen. Bei vielen Spuren muss die DAW das über mehrere Threads verteilen oder Clips vorab rendern.
- **Signalsmith und Bungee sind billig und gleichmäßig.** Beide bleiben unter 1 ms pro Block.
- **Latenz ist bei Clips kein Problem**, weil die DAW den Clip kennt und vorauslesen kann. Spürbar wird sie beim Starten mitten im Clip und beim Stretchen von Live-Eingang. Signalsmith liegt mit 120 ms am höchsten. `presetCheaper` oder ein kleinerer Block würde das senken, auf Kosten der Qualität. Das habe ich nicht gemessen.
- **Beats** kostet beim Abspielen praktisch nichts. Das Anlegen kostet bei Pitch-Änderungen 36 ms pro Sekunde Clip, weil mein Resampler jeden Slice neu berechnet. Das ginge schneller (kürzerer Filter, im Hintergrund), ist aber für den Durchstich egal.

Rohdaten: [`teil-3-messung.json`](teil-3-messung.json).

## 4. Eigene Einschätzung (Messung, nicht Gehör)

Erst lesen, wenn du den Blindtest abgeschickt hast.

### Transienten und Spektrum gegen das Ideal

Gemessen jeweils gegen die Ideal-Fassung, gemittelt über die vier Varianten. Pegel sind vorher angeglichen.

- **Schlag-Spitze:** Pegel der ersten 15 ms nach jeder Transiente minus Ideal. Negativ heißt: Der Schlag ist flacher.
- **Vorecho:** Energie 20 bis 2 ms vor jeder Transiente minus Ideal. Positiv heißt: Der Schlag ist nach vorne verschmiert.
- **Zeitliche Breite:** Wie breit sich die Höhen-Energie eines Schlags in der Zeit verteilt, minus Ideal. Positiv heißt: verschmiert.
- **Spektralabstand:** mittlere Abweichung in 48 Frequenzbändern. Kleiner heißt: näher am Ideal.

Drum-Loop:

| Verfahren | Schlag-Spitze (dB) | Vorecho (dB) | Zeitl. Breite (ms) | Spektralabstand (dB) |
|---|---:|---:|---:|---:|
| Rubber Band R3 | −0,6 | +2,0 | +0,31 | 4,38 |
| Signalsmith | −0,4 | +1,5 | +0,14 | 4,09 |
| Bungee | −0,6 | +0,9 | −0,31 | 4,08 |
| Beats | +0,1 | +0,4 | +0,15 | 3,28 |
| SoundTouch | −0,4 | +1,4 | +0,42 | 4,50 |

Melodie-Loop:

| Verfahren | Schlag-Spitze (dB) | Vorecho (dB) | Zeitl. Breite (ms) | Spektralabstand (dB) |
|---|---:|---:|---:|---:|
| Rubber Band R3 | −1,8 | −0,9 | +0,17 | 3,64 |
| Signalsmith | −0,3 | 0,0 | +0,22 | 3,12 |
| Bungee | −0,3 | 0,0 | +0,11 | 3,06 |
| Beats | +0,2 | +0,1 | +0,15 | 2,92 |
| SoundTouch | +0,2 | +0,1 | +0,06 | 3,83 |

Wie ich das lese:

- Beim Drum-Loop liegt der Beats-Modus erwartungsgemäß am nächsten am Ideal. Er schneidet die Schläge nur aus und setzt sie neu, verändert sie aber nicht.
- Rubber Band R3 zeigt beim Drum-Loop das meiste Vorecho (+2 dB) und beim Melodie-Loop die flachsten Anschläge (−1,8 dB). Das hat mich überrascht, weil R3 als die Referenz unter den freien Bibliotheken gilt. Möglich ist, dass der Echtzeitmodus hier schlechter abschneidet als der Offline-Modus. Den habe ich nicht gemessen, weil die DAW beim Abspielen den Echtzeitmodus braucht.
- Signalsmith und Bungee liegen in allen Werten nah beieinander und vor Rubber Band.
- Die Unterschiede sind klein (meist unter 1 dB). Diese Messgrößen sind grob und sagen nichts über Phasigkeit, Flattern oder „Hohlklang“. Genau das hört man aber. Deshalb gibt es den Blindtest.

### Spektrogramme

Drum-Loop, Tempo −20 %, erste 1,25 s. Von oben: Ideal, Rubber Band, Signalsmith, Bungee, Beats, SoundTouch.

![Spektrogramme Drum-Loop Tempo −20 %](img/spektrogramme-drums-tempo-20.jpg)

Melodie-Loop, Pitch +5 Halbtöne, erste 2 s, gleiche Reihenfolge.

![Spektrogramme Melodie-Loop Pitch +5](img/spektrogramme-keys-pitch+5.jpg)

Was ich darin sehe:

- **Beats beim Melodie-Loop:** senkrechte dunkle Kerben an jeder Slice-Grenze, also kurze Einbrüche in gehaltenen Klavierakkorden. Bei Pitch-Änderungen kommen die verlängerten Slice-Enden dazu. Das wird man als rhythmisches Zerhacken hören. Für Drums ist Beats gut, für gehaltene Klänge nicht. Bei Ableton ist das genauso.
- **SoundTouch:** senkrechte Streifen im Bassbereich, vor allem im zweiten Akkord. Das sind die Nahtstellen, an denen WSOLA Stücke aneinanderklebt. SoundTouch verschiebt die Schläge außerdem je nach Inhalt um bis zu 15 ms gegen das Raster.
- **Rubber Band, Signalsmith, Bungee:** sehen dem Ideal beim Melodie-Loop sehr ähnlich, die Obertonlinien bleiben sauber. Beim Drum-Loop füllen alle drei die Pause vor dem zweiten Schlag mit gedehntem Ausklang, wo das Ideal kurz still ist. Den Unterschied zwischen den dreien sehe ich im Spektrogramm nicht sicher.

### Genauigkeit am Raster

Nach dem Latenzausgleich laut API habe ich den restlichen Versatz gegen das Ideal gemessen (Drum-Loop, Tempo-Varianten): Rubber Band +0,3 bis +0,7 ms, Beats ±0,02 ms, Bungee −2,9 bis +2,0 ms, Signalsmith −3,6 bis +2,9 ms, SoundTouch −10,6 bis +9,0 ms. Bei Signalsmith wechselt das Vorzeichen mit der Stretch-Richtung. Vermutlich stimmt meine Umrechnung `outputLatency + inputLatency × Stretch` nicht ganz. Für die DAW heißt das: Den Latenzausgleich je Verfahren mit einem Klick-Test prüfen, bevor man ihm traut.

## 5. Blindtest

Erzeugen und starten (aus dem Repo-Verzeichnis):

```sh
python3 blindtest/generate.py        # rendert alles neu, Seed 20261127, dauert ca. 20 s
python3 blindtest/server.py          # dann http://127.0.0.1:8777 öffnen
python3 blindtest/server.py --port 9000   # anderer Port
```

- 8 Aufgaben (2 Loops × 4 Varianten), je Aufgabe das Original als Referenz und 6 Kandidaten (die 5 Verfahren plus Ideal) in zufälliger Reihenfolge, Bewertung 0–100.
- Tasten: Leertaste Play/Pause, `R` Original, `A`–`F` oder `1`–`6` Kandidat, `↑`/`↓` Bewertung ±5 (mit Umschalt ±1), `←`/`→` Aufgabe, `Pos1` an den Anfang.
- Beim Umschalten spielt der neue Kandidat an derselben Stelle im Takt weiter, mit 8 ms Überblendung. Beim Tempo sind Original und Kandidaten verschieden lang; die Seite rechnet die Position über den Anteil am Loop um.
- Abschicken speichert nach `blindtest/private/ratings-<Zeit>.json`. Erst dann zeigt die Seite, welches Verfahren hinter welchem Buchstaben steckt, mit Durchschnitt je Verfahren, je Loop und je Variante.
- Die Zuordnung liegt in `blindtest/private/key.json`. Der Server liefert aus `private/` nichts aus. Geprüft mit curl: `/private/key.json`, Pfade mit `..` und `%2e%2e` sowie `/api/result?file=key.json` geben alle 404. `/api/tasks` enthält keine Verfahrensnamen, alle Kandidatendateien einer Aufgabe sind gleich groß.
- Gleicher Seed ergibt bitgleiche Dateien und dieselben Zufallsnamen.

## 6. Lizenzen

| Teil | Lizenz | Folge für die DAW |
|---|---|---|
| Rubber Band | GPL-2.0-or-later, alternativ kommerzielle Lizenz von Particular Programs | passt zur DAW-Lizenz GPL-3.0-or-later. Für eine geschlossene Version wäre eine kommerzielle Lizenz nötig |
| Signalsmith Stretch, Signalsmith Linear | MIT | keine Auflagen außer Lizenztext |
| Bungee Basic | MPL-2.0 | Änderungen an Bungee-Dateien bleiben offen, der Rest der DAW nicht betroffen. „Bungee Pro“ ist ein kommerzielles Produkt desselben Herstellers |
| Eigen (von Bungee genutzt) | MPL-2.0 | wie Bungee |
| PFFFT (von Bungee genutzt) | BSD-artig (FFTPACK-Lizenz) | Lizenztext beilegen |
| SoundTouch | LGPL-2.1 | nur Messlatte, nicht für die DAW vorgesehen |
| VCSL-Samples | CC0 1.0 | frei |

## 7. Vorläufiges Urteil: geht mit Einschränkung

Technisch geht es. Alle Bibliotheken lassen sich aus Rust im Streaming-Betrieb ansteuern, bauen ohne Systempakete außer den bereits installierten (Rubber Band, SoundTouch) und liefern reproduzierbare Ergebnisse. Signalsmith und Bungee sind schnell genug, um sehr viele Spuren live zu stretchen.

Die Einschränkungen:

1. **Rubber Band R3 kostet fünf- bis fünfzehnmal so viel Rechenzeit** wie Signalsmith oder Bungee. Als Standard-Verfahren für alle Spuren passt es nur, wenn der Blindtest einen klaren Klangvorsprung zeigt. Sonst eignet es sich als Qualitätsstufe fürs Vorab-Rendern.
2. **Der Beats-Modus taugt nur für Drums.** Auf gehaltenem Material zerhackt er hörbar. Die DAW braucht also mindestens zwei Modi, wie Ableton.
3. **Latenzausgleich muss je Verfahren geprüft werden.** Die API-Werte stimmten bei Signalsmith und Bungee auf ±4–6 ms.
4. **Das Klangurteil fehlt noch.** Meine Messungen sehen Signalsmith und Bungee knapp vor Rubber Band. Das sind grobe Werte. Wenn du im Blindtest einen Favoriten klar vorne siehst, wird daraus „geht“. Wenn alle drei hörbar schlechter klingen als das Ideal und du das in der Praxis störend findest, heißt es „geht nicht ohne eigene Arbeit“.

## 8. Reproduzieren

```sh
tools/fetch-third-party.sh          # Signalsmith 1.4.0, Linear 0.6.6, Bungee v2.4.39 nach third_party/
tools/fetch-sounds.sh               # 23 CC0-Samples aus VCSL nach third_party/vcsl/
cargo build --release -p stretch-lab
cargo run --release -p stretch-lab -- info         # Versionen
cargo run --release -p stretch-lab -- make-loops   # baut material/*.wav neu (liegen schon im Repo)
cargo run --release -p stretch-lab -- bench --json docs/teil-3-messung.json --core 5
python3 blindtest/generate.py
python3 blindtest/server.py
tools/make-figures.sh               # Spektrogramme in docs/img/
```

Voraussetzungen: Rust, ein C++20-Compiler, `pkg-config`, Rubber Band ≥ 4 und SoundTouch als Systembibliotheken, `ffmpeg` (für `fetch-sounds.sh` und die Bilder), Python 3.

## 9. Grenzen

- Zwei kurze Loops, je zwei Tempo- und zwei Pitch-Varianten. Keine Stimme, kein Bass-Solo, keine Flächen, keine extremen Faktoren (halbes Tempo, Oktave).
- Alle Verfahren mit Standardeinstellungen. Rubber Band offline, R3-Fensteroptionen, Signalsmith `presetCheaper`, Bungee mit anderer Korngröße und „Bungee Pro“ habe ich nicht getestet. Formanterhalt ebenfalls nicht.
- Bungee und Signalsmith habe ich mit den Standard-Optimierungen von `cc` gebaut (`-O3`, ohne `-march=native`). Rubber Band und SoundTouch sind CachyOS-Pakete mit deren Compiler-Einstellungen. Die CPU-Werte sind daher nicht ganz gleich fair.
- Die CPU-Messung läuft auf einem freien P-Kern. In der echten DAW teilen sich Spuren Cache und Kerne; die Zahlen sind eine Untergrenze.
- Die Ideal-Referenz ist nicht perfekt. Bei Pitch sind die Samples resampelt, Klavier und Vibraphon also auch in der Klangfarbe verschoben. Bei Tempo sind die Notenlängen mitskaliert, der natürliche Ausklang aber nicht.
- Der Restversatz am Melodie-Loop ist nicht gemessen, sondern vom Drum-Loop übernommen.
- Ein Hörer, ein Durchgang. Für ein belastbares Urteil sollte der Test einmal mit Abstand wiederholt werden (neuer Seed: `generate.py --seed …`).
