# Gegenprobe des Messplatzes

Zweite, unabhängige Rechnung zum Messplatz (`crates/osynth-messplatz`, OSY-63). Der Messplatz
misst Plugins offline und schreibt je Messung einen Fall-Ordner mit den Rohaufnahmen. Dieses
Programm liest dieselben Rohaufnahmen und rechnet jede Größe mit numpy und scipy noch einmal aus.
Stimmen beide Rechnungen überein, kann man den Zahlen trauen.

Gemeinsam sind nur die Rechenvorschrift (`docs/messplatz-verfahren.md`) und die Feldnamen der
JSON-Dateien. Der Rust-Code der Auswertung ist nicht die Vorlage. Wie genau beide Seiten
übereinstimmen müssen, steht in `docs/messplatz-toleranzen.md`, Abschnitt 6.

## Einrichten

```sh
tools/messplatz-gegenprobe/einrichten.sh
```

Legt `tools/messplatz-gegenprobe/.venv` an (mit `uv`, auf dem Python 3.14 des Systems) und
installiert numpy und scipy in den Versionen aus `requirements.txt`. Das Skript darf beliebig oft
laufen. Die Umgebung wird nicht eingecheckt.

## Aufrufen

```sh
tools/messplatz-gegenprobe/gegenprobe.py [--jobs N] <ordner> [<ordner> …]
```

Sucht unter den Ordnern alle Fälle (Ordner mit `fall.json`, `stimulus.wav`, `antwort.wav`; WAV
Stereo, 32 Bit Gleitkomma), rechnet sie und schreibt `gegenprobe.json` in jeden Fall-Ordner. Das
Programm startet sich selbst im Python der Umgebung neu, egal mit welchem Python es aufgerufen
wurde.

- `--jobs N` rechnet in N Prozessen. Das Ergebnis hängt nicht von N ab.
- Am Ende steht die Anzahl der Fälle je Art und jeder Fehler mit Grund.
- Ein Fall, der sich nicht rechnen lässt, bricht den Lauf nicht ab. Er wird gemeldet, eine alte
  `gegenprobe.json` in seinem Ordner wird gelöscht, und der Rückgabecode ist 1. Rückgabecode 1
  auch, wenn kein Fall gefunden wurde.
- Zwei Läufe über dieselben Aufnahmen schreiben dieselben Bytes: feste Reihenfolge der Felder,
  kein Zeitstempel, kein Pfad, keine NaN und keine unendlichen Werte (dB-Boden −400).

Etwa 150 Fälle mit zusammen 500 MB Aufnahmen brauchen 20 s in einem Prozess und 8 s mit
`--jobs 24`.

## Format von `gegenprobe.json`

```json
{ "schema": 1, "name": "<name aus fall.json>", "ergebnis": { … }, "soll": { … } }
```

`ergebnis` hat dieselben Felder wie `ergebnis` in `daten.json` des Messplatzes (Typ `Ergebnis`
in `crates/osynth-messplatz/src/ergebnis.rs`): `art` ist `frequenzgang`, `harmonische`,
`kennlinie`, `zeitverhalten` (auch für den Plan `band`), `vorecho`, `spitzen`, `lautheit`,
`aliasprofil` oder `zweiton`, danach die Felder des jeweiligen Typs mit denselben Namen,
Einheiten und Reihenfolgen.

Hat der Fall einen Kanal-Weg (`kanaele` in `fall.json`), ist `ergebnis` das des ersten Ausgangs
(links oder Mitte), und `ergebnis_zweit` steht daneben mit dem des zweiten (rechts oder Seite).
Ordner, deren `fall.json` einen `ausgang` nennt, sind die Ergebnis-Ordner des zweiten Ausgangs:
Sie haben keine Aufnahmen und werden übersprungen. Bei `spitzen` und `lautheit` gibt es kein
zweites Ergebnis. Mit `neutral: true` bekommt ein Frequenzgang das Feld `neutral`. Was im Verfahren entfällt, ist `null` (bzw. eine leere Liste bei
`impulsantwort`).

`soll` gibt es nur, wenn `fall.json` ein Prüfgerät nennt (`soll`). Die Gegenprobe rechnet den
Sollwert selbst aus der Beschreibung des Geräts:

| Plan | Prüfgerät | `soll` |
|---|---|---|
| `impuls`, `sweep` | `durch`, `verzoegerung`, `glocke`, `tiefen_shelf`, `hoehen_shelf`, `hochpass`, `tiefpass` | `{"frequenz_hz": […], "betrag_db": […], "phase_grad": […]}` auf den Frequenzpunkten des Ergebnisses. Phase nach Abzug der gemeldeten Latenz, gewickelt. |
| `ton` | `durch`, `verzoegerung`, `kubik`, `clip`, `tanh` | `{"toene": [ … ]}`, je Segment `{"bin", "amplitude", "grundton_dbfs", "harmonische": [{"ordnung", "pegel_dbfs"}], "thd_db", "thd_n_db", "alias_db", "alias": [{"ordnung", "bin", "pegel_dbfs"}]}`. Obertöne und Alias-Anteile nach denselben Regeln wie im Ergebnis (Alias-Liste ab −160 dBFS). `thd_n_db` enthält alle berechneten Anteile außer dem Grundton, also Obertöne und Aliasing, kein Rauschen. |
| `kennlinie` | `kompressor` | `{"aus_dbfs": […]}`, ein Wert je Segment |
| `sprung` | `kompressor` | `{"spruenge": [{"g_ende_db", "tau_s"}]}`, ein Eintrag je Sprung. `tau_s` ist die Attack-Zeit, wenn die Minderung zunimmt, die Release-Zeit, wenn sie abnimmt, und `null`, wenn sie gleich bleibt. |
| `impuls`, `sweep` | `lin_fir`, `weiche` | wie oben; `lin_fir` aus den eigenen Koeffizienten mit `freqz`, `weiche` aus `scipy.signal.butter` (Pole und Nullstellen), ein- oder zweimal, als Summe der Zweige |
| `spitzen` | jedes | `{"aus_genau_dbtp": …}`: wahrer Höchstwert der Antwort mit eigener Suche (ganze Aufnahme über die FFT 16-fach, am höchsten Punkt der Gipfel der Interpolation ohne Fenster); nur bis 2²⁰ Samples, sonst `null` |
| `vorecho` | `lin_fir` | `{"vor_energie_db": …}` = (E − h_mitte²)/2 gegen E aus den eigenen Koeffizienten |
| `zweiton` | `kubik` | `{"amplitude": […]}`: Amplituden je Frequenzpunkt 0 … M/2 aus der FFT der idealen Antwort im Messfenster (64 Bit) |
| `aliasprofil` | `durch`, `verzoegerung`, `kubik`, `clip`, `tanh` | `{"alias_db": […]}`, ein Wert je Ton, aus den Fourier-Koeffizienten wie bei `ton` |
| jede andere Paarung | | `null` |

So entstehen die Sollwerte:

- Hoch- und Tiefpass: `scipy.signal.butter` als Pole und Nullstellen, ausgewertet mit
  `freqz_zpk`. Über die Biquad-Koeffizienten (`sosfreqz`) ist ein Hochpass bei tiefen Frequenzen
  nur auf etwa 10⁻⁸ dB genau, weil sich im Zähler fast alles auslöscht.
- Glocke und Shelves: Koeffizienten nach dem Audio EQ Cookbook, ausgewertet mit `freqz`.
- Verzerrer: Die Kennlinie wird auf einer Periode mit 2²² Punkten ausgewertet und transformiert.
  Daraus kommen die Fourier-Koeffizienten bis Ordnung 4M, die nach der Faltungsregel des
  Verfahrens mit Vorzeichen auf die Frequenzpunkte verteilt werden. Die geschlossenen Formeln
  aus dem Verfahren benutzt die Gegenprobe absichtlich nicht; der Selbsttest vergleicht damit.
- Kompressor: Kennlinie nach der Formel.

Was die Gegenprobe bei den neuen Messarten anders macht als der Messplatz (gleiche Vorschrift,
anderer Weg):

- Band: gleitendes Fenster über `numpy.cumsum` der gemischten Antwort.
- True Peak nach BS.1770: `scipy.signal.upfirdn` mit den 48 Koeffizienten. Genauer Wert: eigene
  Suche (`scipy.signal.resample_poly` 8-fach, die 16 höchsten Stellen mit der Interpolation ohne
  Fenster nachgerechnet); deshalb gilt dort 0,001 dB statt 10⁻⁶ dB.
- Lautheit: K-Bewertung mit `scipy.signal.lfilter`, Blöcke über `numpy.cumsum`.
- Vor-Echo: Hüllkurven der Bänder über `numpy.fft`.
- Das Testsignal von `spitzen` und `lautheit` (auch das Programmsignal) kommt immer aus
  `stimulus.wav`.

## Selbsttest

```sh
tools/messplatz-gegenprobe/selbsttest.py [--jobs N] [--ordner ORDNER] [--ausfuehrlich]
```

Der Selbsttest zeigt, dass die Python-Seite stimmt, auch ohne Aufnahmen aus dem Messplatz. Er
erzeugt etwa 170 eigene Fälle nach den Plänen des Verfahrens (Testsignal, Prüfgerät im
Zeitbereich in 64 Bit, Ausgabe in 32 Bit, `fall.json` nach `aufnahme.rs`), lässt `gegenprobe.py`
darüber laufen und prüft das Ergebnis gegen die Theorie. Die Grenzen sind die aus
`docs/messplatz-toleranzen.md`, Abschnitte 1 bis 5. Wo dort keine Grenze steht, hat der
Selbsttest eine eigene; die Tabelle markiert sie mit `*`.

Geprüft wird:

- Durchleitung: Impuls, Sweep, reiner Ton (THD+N), Kennlinie.
- Verzögerung um 1, 64, 1000 und 4097 Samples, mit und ohne gemeldete Latenz: Spitze, Betrag,
  Phase, Gruppenlaufzeit.
- Glocke, Tiefen- und Höhen-Shelf, Hoch- und Tiefpass der Ordnungen 1, 2, 4 und 8, jeweils bei
  44,1, 48 und 96 kHz, mit Impuls und Sweep.
- Kubik, Clip und Tanh bei vier Frequenzen und mehreren Pegeln, einschließlich Aliasing.
- Kompressor: Kennlinie mit Anpassung (Ratio 1,5 bis 1000, weiches und hartes Knie, Schwelle auf
  und zwischen den Messpunkten) und Zeitverhalten (Attack, Release, punktweise und über den
  Träger-Verlauf).
- Ein vorgegebener Verlauf der Verstärkung mit Überschwingen.
- Fälle mit gemeldeter Latenz für jede Art (Fenster um L verschoben).
- Die Messarten 8 bis 14 (Gruppe „8 Neue Messarten“): Lautheit an Tonfolgen nach EBU Tech 3341
  und 3342 bei drei Abtastraten, mit relativem Tor, Lautheitsbereich und Urteil zum Ziel; True
  Peak an Sinustönen zwischen den Samples und an der Wechselfolge; Band-Messung an einem Messton
  mit vorgegebenem exponentiellem Verlauf der Verstärkung; Vor-Echo an einem symmetrischen FIR;
  Zweiton durch die kubische Kennlinie; Kanal-Wege „links“ und „seite“.
- Die Sollwerte der Gegenprobe gegen eine zweite Herleitung: Filter über den analogen Prototyp,
  Kubik und Clip über die geschlossenen Formeln, Tanh über eine Sinus-Transformation.
- Ablauf: zweiter Lauf mit `--jobs 1` schreibt dieselben Bytes, kaputte Fälle werden gemeldet
  und brechen nichts ab, WAV als „IEEE float“ und als „extensible“.

Ausgabe ist eine Tabelle mit dem größten Fehler je Gruppe und Größe. Mit `--ausfuehrlich` steht
sie je Filterart und Abtastrate. Der Rückgabecode ist 0, wenn alles in den Grenzen liegt.

Der Selbsttest braucht etwa 0,5 GB im temporären Ordner und räumt ihn danach auf. Mit `--ordner`
bleiben die Fälle liegen; so kann auch der Messplatz sie rechnen.

## Wo das Verfahren etwas offen lässt

Wo das Verfahren beim Bau genauer gefasst werden musste, steht jetzt in
`docs/messplatz-verfahren.md` unter „Präzisierungen aus dem Bau“. Die Gegenprobe hält sich
daran, zum Beispiel:

- THD+N und Rest werden als Summe über alle Frequenzpunkte außer dem Grundton gebildet, nicht
  als Differenz P − A[k0]². Bei einem reinen Ton verliert die Differenz alle Stellen.
- Die letzten 10 % von n Samples sind die letzten ⌊n/10⌋ Samples.
- `anpassung` ist `null` bei weniger als 5 Punkten oder wenn die Verstärkung über alle Punkte um
  weniger als 0,01 dB schwankt. Passt ein hartes Knie auf 10⁻⁵ dB (RMS) so gut wie ein freies,
  gilt W = 0.
- Sprung: Vor der ersten Stützstelle des neuen Abschnitts gilt der Punkt (t0, p = 0). Die Gerade
  für `tau_s` läuft von der ersten Stützstelle mit p ≥ 0,1 bis zur ersten mit p ≥ 0,9, beide
  eingeschlossen.
