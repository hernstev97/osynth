# Messplatz: Verfahren

Stand 02.12.2026 (OSY-63; Abschnitte 8 bis 14, „Kanäle“ und „Signalquellen“ sind mit Auftrag
0291 dazugekommen, die Abschnitte 1 bis 7 sind unverändert). Dieses Dokument legt fest, **wie** der Messplatz jede Größe ausrechnet.
Der Rust-Code (`crates/osynth-messplatz`) und die zweite Rechnung in Python
(`tools/messplatz-gegenprobe`) halten sich beide daran. Weicht eine Seite ab, ist das ein Fehler.
Die Grenzen für die Prüfreihe stehen in `docs/messplatz-toleranzen.md`.

Feldnamen in `code` sind die Namen in den JSON-Dateien. Die Typen dazu stehen in
`crates/osynth-messplatz/src/aufnahme.rs` (Rohaufnahme) und `src/ergebnis.rs` (Ergebnisse).

## Grundsätze

- Der Kandidat (Plugin, eigenes Gerät, Prüfgerät) rechnet offline, Block für Block, Stereo,
  32-Bit-Gleitkomma. Es wird nichts abgespielt.
- Beide Kanäle bekommen dasselbe Testsignal. Ausgewertet wird der linke Kanal.
  `rechts_abweichung_dbfs` nennt den größten Unterschied zwischen linker und rechter Antwort.
  Das ist die Vorgabe; mit einem Kanal-Weg (Abschnitt „Kanäle“) geht das Testsignal nur auf
  einen Kanal oder gegenphasig auf beide, und beide Ausgänge werden einzeln ausgewertet.
- Die Auswertung rechnet in 64 Bit.
- Vor jeder Aufnahme startet der Kandidat frisch (`neu_starten`). Zwei Läufe sehen also denselben
  Anfangszustand.
- dB-Werte sind nach unten auf −400 begrenzt. Null wird als −400 geschrieben. Pegel in dBFS
  beziehen sich auf die Spitze: Ein Sinus mit Amplitude 1 hat 0 dBFS.
- Winkel stehen in Grad, gewickelt auf (−180, 180].
- Runden auf ganze Zahlen heißt überall ⌊x + 0,5⌋.
- L ist die Latenz, die der Kandidat meldet (`latenz_gemeldet`), in Samples.

## Ein Fall auf der Platte

Jede Aufnahme ist ein Ordner:

| Datei | Inhalt |
|---|---|
| `fall.json` | Was gemessen wurde: Art, Abtastrate, Plan des Testsignals, Kandidat, gemeldete Latenz, bei Prüfgeräten die Beschreibung des Geräts (`soll`) |
| `stimulus.wav` | Testsignal, Stereo, 32 Bit Gleitkomma |
| `antwort.wav` | Antwort des Kandidaten, gleiche Länge |
| `daten.json` | Ergebnis des Messplatzes |
| `bericht.md`, `*.svg` | Bericht und Kurven |
| `leistung.json`, `leistung.md` | CPU-Messung, wenn verlangt (schwankt von Lauf zu Lauf) |
| `abweichung*.svg` | nur mit Bezugskurve (Prüfreihe): Messung minus Soll |
| `gegenprobe.json` | Ergebnis der zweiten Rechnung in Python |
| `sidechain.wav` | Signal am Neben-Eingang, wenn der Plan eines verlangt (Abschnitt 8) |
| `rechts/`, `seite/` | bei einem Kanal-Weg: Ergebnis des zweiten Ausgangs (`fall.json`, `daten.json`, Bericht, Bilder; keine Aufnahmen) |

Ein Vergleich zweier Fälle ist ein eigener Ordner mit `vergleich.json`, `vergleich.md` und den
Bildern mit beiden Kurven und der Differenz. `uebersicht.md` im Wurzelordner einer Messreihe
listet alle Fälle.

Das Testsignal ist immer um L Samples Stille länger als der Plan, damit die Antwort eines
Kandidaten mit Latenz vollständig in der Aufnahme liegt.

## 1. Frequenzgang aus der Impulsantwort (`art: impuls`)

Plan: `vorlauf`, `hoehe`, `laenge`.

Testsignal: `vorlauf` Samples Stille, dann ein Sample mit dem Wert `hoehe`, dann Stille bis zur
Länge `vorlauf + laenge` (+ L).

Auswertung:

1. h[n] = antwort[vorlauf + n] / hoehe für n = 0 … laenge + L − 1. Die Antwort wird **nicht** um
   L verschoben.
2. N = kleinste Zweierpotenz ≥ Länge von h. H[k] = Σ h[n] · e^(−j2πkn/N) (FFT mit Auffüllen).
3. Frequenzpunkte: f_i = 10 Hz · 2^(i/48) für i = 0, 1, … solange f_i < fs/2. k_i = Runden(f_i · N / fs).
   Behalten werden 1 ≤ k_i ≤ N/2 − 1, doppelte fallen weg. Die Frequenz eines Punkts ist
   k · fs / N (`bin`, `frequenz_hz`).
4. `betrag_db` = 20 · log10 |H[k]|.
5. `phase_grad` = Winkel von H[k] · e^(+j2πkL/N), also die Phase nach Abzug der gemeldeten Latenz
   (`latenz_bezug` = L). Nicht entfaltet.
6. `gruppenlaufzeit_samples` = Re( G[k] / H[k] ) mit G = FFT von n · h[n]. Ohne Abzug von L. Wo
   |H[k]| < 10⁻¹⁰ ist, steht 0.
7. `latenz_spitze` = kleinstes n mit größtem |h[n]|.
8. `abkling_db` = 10 · log10( Σ h[L + n]² über die letzten 10 % von `laenge` / Σ h[L + n]² über alles ),
   gerechnet auf dem Fenster ab der gemeldeten Latenz L (0 ≤ n < `laenge`).
9. `impulsantwort` = die ersten 2048 Werte von h ab der gemeldeten Latenz L (h[L … L + 2048), für das Bild).

## 2. Frequenzgang aus einem Sweep (`art: sweep`)

Plan: `vorlauf`, `dauer`, `f_start`, `f_ende`, `amplitude`, `blende`, `nachlauf`.

Testsignal: `vorlauf` Stille, dann ein exponentieller Sinus-Sweep über `dauer` Samples,
x[n] = amplitude · sin( 2π · f_start · T / ln(f_ende/f_start) · (e^(n/dauer · ln(f_ende/f_start)) − 1) )
mit T = dauer / fs, am Anfang und Ende über `blende` Samples mit einer halben Cosinus-Glocke
ein- und ausgeblendet, dann `nachlauf` Stille (+ L).

Auswertung: X und Y sind die FFT des linken Kanals von Testsignal und Antwort, beide auf dieselbe
Zweierpotenz N ≥ Länge aufgefüllt. H[k] = Y[k] / X[k]. Gültig sind nur Punkte mit
|X[k]| ≥ 10⁻³ · max |X|; die anderen fallen aus dem Raster. Raster, Betrag und Phase wie beim
Impuls. Gruppenlaufzeit = Re(FFT(n·y)/Y) − Re(FFT(n·x)/X). `latenz_spitze`, `abkling_db` und
`impulsantwort` entfallen (null bzw. leer).

Die Python-Rechnung liest das Testsignal aus `stimulus.wav` und erzeugt es nicht selbst.

## 3. Obertöne, THD, Aliasing (`art: ton`)

Plan: `fenster` (M, Zweierpotenz), `segmente` mit je `start`, `einschwingen`, `bin` (k0),
`amplitude` (a), `blende`.

Testsignal je Segment: a · sin(2π · k0 · n / M) für n = 0 … einschwingen + M − 1, gezählt ab
`start`. `einschwingen` ist ein Vielfaches von M, das Messfenster beginnt also bei Phase 0. Die
ersten `blende` Samples werden mit einer halben Cosinus-Glocke eingeblendet. k0 ist ungerade,
damit hat der Ton im Fenster genau k0 Perioden und kein Oberton unter Ordnung M fällt auf einen
anderen. Die Frequenz ist k0 · fs / M. Zwischen den Segmenten liegt Stille.

Auswertung je Segment, Fenster w[n] = antwort[start + einschwingen + L + n], n = 0 … M − 1:

1. W = FFT von w, ohne Fensterfunktion. Amplitude A[j] = 2 · |W[j]| / M für 0 < j < M/2,
   A[0] = |W[0]| / M (`dc_dbfs`), A[M/2] = |W[M/2]| / M.
2. Grundton: `grundton_dbfs` = 20 log10 A[k0], `grundton_phase_grad` = Winkel(W[k0]) + 90°
   (0° heißt: in Phase mit dem Testton). `pegel_ein_dbfs` = 20 log10 a,
   `verstaerkung_db` = Grundton − Eingangspegel.
3. Obertöne: alle Ordnungen h ≥ 2 mit h · k0 < M/2. Je Oberton `ordnung`, `frequenz_hz`,
   `pegel_dbfs` = 20 log10 A[h·k0], `pegel_dbc` = Pegel − Grundton, `phase_grad` = Winkel + 90°.
4. `thd_db` = 20 log10( √(Σ A[h·k0]²) / A[k0] ) über diese Obertöne.
5. `thd_n_db` = 20 log10( √(Σ A[j]² über j = 1 … M/2, j ≠ k0) / A[k0] ).
6. `rest_db` = dieselbe Summe ohne die Punkte der Obertöne: alles, was weder Grundton noch
   Oberton ist (Rauschen und Aliasing). Beide als Summe rechnen, nicht als Differenz zur
   Gesamtleistung, sonst löscht sich bei kleinem Rauschen die Genauigkeit aus.
7. Aliasing: Für jede Ordnung m über dem letzten Oberton unter fs/2 bis m = 512 ist
   j = (m · k0) mod M, und wenn j > M/2, dann j = M − j. Ausgenommen sind j = 0, j = k0 und die
   Punkte der Obertöne aus Schritt 3; jeder Punkt zählt nur einmal (kleinste Ordnung).
   `alias_db` = 20 log10( √(Σ A[j]²) / A[k0] ). Die Liste `alias` nennt Ordnung, Punkt, Frequenz
   und Pegel aller Alias-Anteile ab −160 dBFS, aufsteigend nach Ordnung.
8. `spitzen`: die acht stärksten Punkte j ≥ 1, die weder Grundton noch Oberton sind, absteigend
   nach Pegel, bei Gleichstand aufsteigend nach j.

## 4. Statische Kennlinie (`art: kennlinie`)

Plan: `periode` (P, durch 4 teilbar), `segmente` mit je `start`, `einschwingen`, `fenster`,
`amplitude`.

Testsignal: ein durchgehender Sinus sin(2π · n / P), n gezählt ab dem ersten Segment, dessen
Amplitude von Segment zu Segment springt. Alle Segmentgrenzen sind Vielfache von P, die Sprünge
liegen also in Nulldurchgängen. Die Frequenz ist fs / P. `einschwingen` und `fenster` sind
Vielfache von 2P. Die Segmente folgen ohne Lücke aufeinander, Pegel aufsteigend.

Auswertung je Segment, Fenster ab start + einschwingen + L, Länge `fenster`:

1. c = (2 / fenster) · Σ w[n] · e^(−j2πn/P). `aus_dbfs` = 20 log10 |c|,
   `ein_dbfs` = 20 log10 amplitude, `verstaerkung_db` = aus − ein.
2. `drift_db` = dieselbe Rechnung getrennt auf der ersten und zweiten Hälfte des Fensters,
   zweite minus erste. Ein Wert über 0,01 dB heißt: nicht eingeschwungen.

Anpassung (`anpassung`): kleinste Quadrate von `aus_dbfs` gegen das Modell

- x ≤ T − W/2: y = x + M
- T − W/2 < x < T + W/2: y = x + (s − 1) · (x − T + W/2)² / (2W) + M
- x ≥ T + W/2: y = T + s · (x − T) + M

mit Schwelle T (`schwelle_db`), Steigung s = 1/Ratio (`ratio`, begrenzt auf höchstens 1000),
Kniebreite W ≥ 0 (`knie_db`), Aufholverstärkung M (`aufholung_db`). `rest_rms_db` und
`rest_max_db` sagen, wie gut das Modell passt. Die Anpassung ist nur sinnvoll, wenn der Kandidat
ein Abwärtskompressor ist; sonst sind die Reste groß und der Bericht sagt das.

## 5. Zeitverhalten bei Pegelsprüngen (`art: sprung`)

Plan: `periode` (P, durch 4 teilbar), `abschnitte` mit je `start`, `laenge`, `amplitude`.

Testsignal: durchgehender Sinus mit Periode P wie bei der Kennlinie, Amplitude je Abschnitt,
Abschnittsgrenzen bei Vielfachen von P.

Zwei Verläufe der Verstärkung:

- **Punktweise.** Für jedes n im Abschnitt mit |x[n]| ≥ 0,25 · amplitude:
  g[n] = antwort[n + L] / x[n], in dB 20 log10 |g|. Das ist exakt, solange der Kandidat nur die
  Verstärkung ändert und die Phase lässt.
- **Träger.** Fenster von P Samples, Schrittweite P/4, Zeitpunkt = Fenstermitte:
  c = (2/P) · Σ antwort[n + L] · e^(−j2πn/P), Verstärkung |c| / amplitude. Fenster, die über eine
  Abschnittsgrenze reichen, entfallen. Das verträgt Phasendrehung, mittelt aber über eine Periode.

`streuung_db` ist die größte Spanne (Maximum minus Minimum) der punktweisen Verstärkung in den
letzten 10 % jedes Abschnitts. Ist sie ≤ 0,01 dB, rechnen die Kennzahlen mit dem punktweisen
Verlauf (`verfahren: punktweise`), sonst mit dem Träger-Verlauf (`verfahren: traeger`).
`verlauf` in der Datei ist immer der Träger-Verlauf (für das Bild).

Je Sprung (Grenze zwischen zwei Abschnitten, Zeitpunkt t0):

1. `g_start_db` = Mittel der Verstärkung in dB über die letzten 2P Samples vor dem Sprung,
   `g_ende_db` = Mittel über die letzten 2P Samples des neuen Abschnitts, Δ = Ende − Start.
   Ist |Δ| < 0,1 dB, bleiben die Zeiten leer (null).
2. Fortschritt p(t) = (g(t) − Start) / Δ. `t63_s` = erster Zeitpunkt nach t0 mit
   p ≥ 1 − 1/e, linear zwischen den beiden benachbarten Stützstellen interpoliert, minus t0.
3. `t10_90_s` = Zeitpunkt für p ≥ 0,9 minus Zeitpunkt für p ≥ 0,1, genauso interpoliert.
4. `tau_s`: Gerade durch ln |g(t) − Ende| über der Zeit, kleinste Quadrate, über alle
   Stützstellen zwischen dem ersten p ≥ 0,1 und dem ersten p ≥ 0,9. tau = −1 / Steigung.
   `tau_r2` ist das Bestimmtheitsmaß der Geraden. Bei weniger als 3 Stützstellen null.
5. `ueberschwingen_db` = größter Wert von (g(t) − Ende) in Richtung von Δ nach t0, mindestens 0.

## 6. CPU-Last

Testsignal: 10 s Sinus 997 Hz bei −12 dBFS. Der Messplatz liest je Block die Rechenzeit, die der
Plugin-Prozess um den Aufruf des Plugins herum misst (`plugin_ns`), bei eigenen Geräten die Zeit
um `prozess`. Kennzahlen: Median, Mittel, 99-%-Wert und Maximum je Block, und dieselben Werte als
Anteil der Blockdauer (Last in Prozent eines Kerns bei Echtzeit). Die ersten 10 Blöcke zählen
nicht. Diese Messung ist nicht wiederholbar auf das Bit und steht deshalb in `leistung.json`.

## 7. Vergleich zweier Kandidaten

Beide Ergebnisse müssen dieselbe Art und denselben Plan haben. Ausgegeben werden überlagerte
Kurven und:

- Frequenzgang: größte und mittlere (RMS) Abweichung des Betrags in dB im Hörbereich, mit der
  Frequenz der größten Abweichung; dieselben zwei Zahlen noch einmal nur über die Punkte, an
  denen beide Beträge ≥ −60 dB sind (sonst bestimmt bei steilen Filtern der tiefe Sperrbereich
  die Zahl); dasselbe für die Phase (Differenz gewickelt), nur wo beide Beträge ≥ −60 dB sind;
  Unterschied der Latenz.
- Obertöne: Unterschied von Grundton, THD, THD+N, Alias-Summe je Ton; größter Unterschied eines
  Obertons ab −120 dBFS.
- Kennlinie: größte und mittlere Abweichung der Ausgangspegel; Unterschied von Schwelle, Ratio,
  Knie.
- Zeitverhalten: Unterschied von t63, t10–90, tau und Endwert je Sprung; größte Abweichung der
  Verläufe.

## Kanäle

`kanaele` in `fall.json` (fehlt in der Vorgabe) hat zwei Felder:

- `ein`: Weg des Testsignals x auf die Eingänge. `mitte`: links = rechts = x. `links`: links = x,
  rechts still. `rechts`: links still, rechts = x. `seite`: links = x, rechts = −x.
- `aus`: welches Paar von Ausgängen einzeln ausgewertet wird. `lr`: links und rechts. `ms`:
  Mitte = (L + R)/2 und Seite = (L − R)/2, in 64 Bit gebildet und auf 32 Bit gerundet.

Jeder der beiden Ausgänge wird so ausgewertet, als wäre er der linke Kanal einer Aufnahme ohne
Kanal-Weg: Bezugssignal ist x (der linke Kanal von `stimulus.wav`, beim Weg `rechts` der
rechte), Antwort ist der Ausgang. `rechts_abweichung_dbfs` ist dabei immer −400. Das Ergebnis
des ersten Ausgangs (links bzw. Mitte) steht in `daten.json`, das des zweiten (rechts bzw. Seite)
im Unterordner mit seinem Namen; dort nennt `fall.json` ihn in `ausgang`, und der Name des Falls
bekommt ihn angehängt. `gegenprobe.json` nennt das zweite Ergebnis als `ergebnis_zweit`.

Der Weg `seite` mit `aus: lr` zeigt rechts die Antwort mit umgekehrtem Vorzeichen (180° Phase);
gemeint ist dafür `ms`. Spitzen (10) und Lautheit (11) bewerten immer beide Kanäle gemeinsam;
dort wirkt nur `ein`, ein zweites Ergebnis gibt es nicht.

## Signalquellen

Die Messarten 10 und 11 bewerten ein ganzes Signal. Seine Quelle steht im Plan (`quelle.form`):

- `sinus`: `vorlauf`, `zaehler`, `nenner`, `phase_grad`, `blende`, `abschnitte` (je `laenge`,
  `amplitude_l`, `amplitude_r`), `nachlauf`. Nach `vorlauf` Samples Stille der Ton
  sin(2π · ((zaehler · i) mod nenner) / nenner + φ), i gezählt ab dem ersten Sample des Tons,
  Frequenz fs · zaehler / nenner. Die Amplitude je Kanal gilt abschnittsweise, die Phase läuft
  durch. Die ersten und die letzten `blende` Samples des Tons sind mit der halben Cosinus-Glocke
  ein- und ausgeblendet. Danach `nachlauf` Samples Stille.
- `wechsel`: `vorlauf`, `halb`, `amplitude`, `nachlauf`. 2 · `halb` Samples: für i < `halb` ist
  x = +a bei geradem i und −a bei ungeradem; für i ≥ `halb` umgekehrt. Die Samples `halb` − 1
  und `halb` haben also dasselbe Vorzeichen. Beide Kanäle gleich.
- `programm`: `laenge`, `pegel_db`, `saat`. Das Programmsignal (unten).
- `datei`: `name`, `laenge`, `sha256` einer WAV-Datei (Mono auf beide Kanäle, ganzzahlige
  Formate durch 2^(Bits − 1) geteilt). Die Samples stehen nur in `stimulus.wav`.

Die Python-Rechnung liest das Testsignal dieser Messarten immer aus `stimulus.wav`.

### Programmsignal

Ein festes, programmähnliches Signal: Schlagzeug mit Transienten, Bass, dichte Mitte, eine
Melodie, wechselnde Lautheit, links und rechts verschieden. Gleiche Abtastrate, Länge, Pegel und
Saat ergeben dieselben Samples (auf demselben Rechner; die Winkelfunktionen der Laufzeitbibliothek
können sich im letzten Bit unterscheiden, deshalb liest Python die Datei).

Zeitmaß: ein Schlag = ⌊fs/2⌋ Samples (120 je Minute), ein Achtel = halber Schlag, ein Takt = 4
Schläge. t_S, t_A, t_T sind die Zeit seit Beginn des laufenden Schlags, Achtels, Takts in
Sekunden. T(x, n, e) = Σ_{h=1…n} sin(2π · h · x) / h^e.

Zufall: SplitMix64 (Zustand s; s += 0x9E3779B97F4A7C15; z = s; z = (z xor (z >> 30)) ·
0xBF58476D1CE4E5B9; z = (z xor (z >> 27)) · 0x94D049BB133111EB; Ausgabe z xor (z >> 31)), alles
modulo 2⁶⁴. Gleichverteilt in [−1, 1): (Ausgabe >> 11) / 2⁵² − 1. Der Generator „Rauschen“
startet mit s = `saat` und liefert je Sample drei Werte w_a, w_b, w_h (immer, in dieser
Reihenfolge). Der Generator „Wahl“ startet mit s = `saat` xor 0x5EED000000000001 und liefert je
Achtel (ab dem ersten, ⌊laenge / Achtel⌋ + 1 Stück) einen Ton der Melodie:
440 Hz · 2^(k/12), k = (0, 3, 5, 7, 10, 12)[Ausgabe mod 6].

Je Sample die Summe von (links, rechts):

1. Bassdrum, auf jedem Schlag, solange t_S < 0,25 s: 0,6 · e^(−t_S/0,08) ·
   sin(2π · (45 · t_S + 75 · 0,03 · (1 − e^(−t_S/0,03)))); dazu für t_S < 2 ms ein Klick
   0,3 · (1 − t_S/0,002). Beide Kanäle gleich.
2. Snare, auf dem 2. und 4. Schlag des Takts, solange t_S < 0,2 s: mit m_a = w_a − 0,6 · w_a
   (davor), m_b = w_b − 0,6 · w_b (davor) und h = 0,35 · e^(−t_S/0,05): links h · (m_a + 0,5 m_b),
   rechts h · (m_a − 0,5 m_b); dazu auf beiden 0,2 · e^(−t_S/0,03) · sin(2π · 190 · t_S).
3. Hi-Hat, auf jedem Achtel, solange t_A < 0,05 s: h = 0,12 · e^(−t_A/0,012) · (w_h − w_h davor);
   Achtel mit gerader Nummer links 0,8 h und rechts 0,3 h, mit ungerader umgekehrt.
4. Bass, immer: 0,25 · min(t_S/0,005, 1) · e^(−t_S/0,6) · T(f · t_S, 6, 1) mit
   f = (55; 55; 65,406; 48,999) Hz für den 1. bis 4. Schlag. Beide Kanäle gleich.
5. Fläche, immer: Hüllkurve min(t_T/0,05; 1; (Taktdauer − t_T)/0,05), drei Töne je Takt aus
   (220; 277,18; 329,63), (196; 246,94; 293,66), (174,61; 220; 261,63), (196; 246,94; 329,63) Hz
   (Takt mod 4); je Ton links 0,07 · Hüllkurve · T(1,003 · f · t_T, 8, 1,2), rechts dasselbe
   mit 0,997 · f.
6. Melodie, immer: m = 0,1 · min(t_A/0,003, 1) · e^(−t_A/0,15) · T(f · t_A, 5, 1) mit dem Ton des
   Achtels; links 0,6 m, rechts m.

Die Summe wird mit 0,44 · 10^(`pegel_db`/20) · 10^(g/20) multipliziert; g je Takt aus
(−12, −12, −4, −4, 0, 0, −20, 0) dB (Takt mod 8). Bei `pegel_db` = 0 liegt die Sample-Spitze
bei rund −3 dBFS. „davor“ heißt: der Zufallswert des vorigen Samples, am Anfang 0.

## 8. Zeitverhalten eines dynamischen Bands (`art: band`)

Plan: `periode` (P), `amplitude` (a_m), `ausloeser` mit `periode` (P_a), `ziel` (`haupt` oder
`sidechain`) und `kanal` (`beide`, `links`, `rechts`), `fenster` (W), `abschnitte` mit je
`start`, `laenge`, `amplitude` (Amplitude des Auslösers, 0 = aus).

Testsignal: ab dem ersten Abschnitt (start₀) der Messton a_m · sin(2π · ((n − start₀) mod P)/P)
auf beiden Kanälen. Der Auslöser ist der Ton amplitude · sin(2π · ((n − start₀) mod P_a)/P_a)
mit der Amplitude des laufenden Abschnitts. Bei `ziel: haupt` wird er auf den Kanälen aus
`kanal` zum Messton addiert; bei `ziel: sidechain` liegt er auf diesen Kanälen des Neben-Eingangs
(`sidechain.wav`), und das Hauptsignal ist nur der Messton. Ein Kandidat ohne Neben-Eingang ist
dann ein Fehler. Haben beide Töne dieselbe Periode und liegt der Auslöser im Hauptsignal,
addieren sie sich zu einem Ton; mit a_m = 0 ist das ein einzelner Ton, der springt (wie Abschnitt
5, bei frei wählbarer Frequenz).

Gültig: W ist ein Vielfaches von P/2; bei `ziel: haupt` und P_a ≠ P ein Vielfaches von P und
von P_a (dann fällt der Auslöser aus dem Fenster heraus); Abschnitte ohne Lücke, jede Länge ein
Vielfaches von kgV(P, P_a) und mindestens 2W; a_m = 0 nur bei `ziel: haupt` mit P_a = P.

Auswertung (Antwort y des ausgewerteten Ausgangs):

1. Demodulation mit gleitendem Fenster, Sample für Sample: für jeden Fensteranfang n₀ von
   start₀ bis Ende − W ist c = (2/W) · Σ_{i<W} y[n₀ + i + L] · e^(−j2π · ((n₀ + i − start₀) mod P)/P).
   Gerechnet über die laufende Summe S[k] = Σ_{i<k} y[start₀ + i + L] · e^(…), c = (2/W) · |S[k + W] − S[k]|.
2. Bezug b je Abschnitt: die Amplitude des Tons mit Periode P am Eingang des ausgewerteten
   Ausgangs. Mit den Faktoren (g_l, g_r) des Kanal-Wegs (ohne Kanal-Weg 1, 1), den Anteilen
   (k_l, k_r) aus `kanal` und u = 1, wenn der Auslöser mit P_a = P im Hauptsignal liegt, sonst 0:
   e_l = g_l · (a_m + u · k_l · amplitude), e_r genauso. b = |e_l| (links), |e_r| (rechts),
   |e_l + e_r|/2 (Mitte), |e_l − e_r|/2 (Seite). Ist das 0, gilt max(|e_l|, |e_r|).
3. Stützstelle: Lage n₀ + W/2, Verstärkung 20 log10(c / b) mit dem Bezug des Abschnitts, in dem
   n₀ + ⌊W/2⌋ liegt. Sie entfällt, wenn b = 0 ist oder das Fenster einen Abschnitt mit anderem
   Bezug berührt. Sie gehört zu den Stützstellen ihres Abschnitts nur, wenn das Fenster nicht
   über dessen Ende hinausreicht (n₀ + W ≤ Ende des Abschnitts); sonst steht sie nur im Verlauf.
4. `streuung_db`: größte Spanne der Stützstellen eines Abschnitts mit Lage ≥ Ende − ⌊laenge/10⌋.
5. Je Sprung dieselben Kennzahlen wie in Abschnitt 5 (g_start, g_ende, t63, t10–90, tau,
   Überschwingen), mit den Stützstellen der beiden Abschnitte; Anfangs- und Endwert sind das
   Mittel über die Stützstellen mit Lage ≥ Grenze − W bzw. ≥ Ende − W. `von_dbfs` und `nach_dbfs`
   sind die Pegel des Auslösers (Amplitude 0 ergibt −400).
6. `verlauf`: alle Stützstellen (auch die aus Schritt 3, die keinem Abschnitt gehören) in
   zeitlicher Folge, jede r-te mit r = ⌈Anzahl/4000⌉. `verfahren` ist `demodulation`. Das
   Ergebnis hat die Form von Abschnitt 5 (`art: zeitverhalten`).

Das Fenster mittelt über W Samples: Zeiten unter W/fs lassen sich nicht auflösen, und t63 liegt
um etwa W/(2 fs) später. Liegt der Auslöser mit anderer Frequenz im Hauptsignal, löscht das
Fenster ihn nur, solange seine Amplitude am Ausgang fest ist. Während der Kandidat regelt, bleibt
ein Rest, der mit amplitude/a_m wächst: Der Messton sollte dann so laut sein, wie der Kandidat es
zulässt. Mit dem Auslöser an der Sidechain gibt es diesen Rest nicht.

## 9. Vor- und Nachschwingen (`art: vorecho`)

Plan und Testsignal wie beim Impuls (Abschnitt 1): `vorlauf`, `hoehe`, `laenge`.

h[n] = antwort[vorlauf + n] / hoehe, n = 0 … T − 1 mit T = laenge + L.

Spitze einer Folge e ≥ 0 heißt hier: die erste Stelle mit e ≥ (1 − 10⁻⁹) · max e. (Bei
symmetrischen Antworten gibt es zwei gleich hohe Stellen; ohne diese Regel entschiede die Rundung.)

Breitbandig (`breit`), mit e[n] = |h[n]| und der Hauptspitze n_p (`spitze`, `spitze_wert` = h[n_p]):

1. `vor_energie_db` = 10 log10( Σ_{n<n_p} h² / Σ h² ), `nach_energie_db` dasselbe für n > n_p.
   `vor_latenz_energie_db` = 10 log10( Σ_{n<L} h² / Σ h² ). Ist der Zähler 0, steht −400.
2. Für jede Schwelle s aus `schwellen_db` = (−60, −80, −100): n₁ = erste und n₂ = letzte Stelle
   mit e ≥ e[n_p] · 10^(s/20). `vor_s` = (n_p − n₁)/fs, `nach_s` = (n₂ − n_p)/fs. Davor und
   danach bleibt die Hüllkurve unter der Schwelle.
3. `huellkurve`: Blöcke von B = max(1, ⌈T/2048⌉) Samples; `pegel_db` = 20 log10(größtes e im
   Block / e[n_p]), `zeit_s` = (Blockanfang − n_p)/fs.

Je Oktavband (`baender`), Mitten 31,5 Hz bis 16 kHz in Oktaven, soweit fc · 2^1,5 < fs/2:

4. N = kleinste Zweierpotenz ≥ 2T, Z = FFT von h (aufgefüllt). Gewicht des Bands:
   G[k] = 2 · exp(−½ · (log2(f_k/fc)/σ)²) für 1 ≤ k < N/2 mit f_k = k · fs/N und σ = 1/3 Oktave,
   sonst 0. a = inverse FFT von Z · G (mit 1/N): das analytische Signal des Bands; seine
   Hüllkurve ist |a|. Zeit τ: Die ersten T + ⌊(N − T)/2⌋ Plätze des Puffers sind τ = 0, 1, …; die
   übrigen am Ende sind die negativen Zeiten bis τ = −1. e ist |a| in dieser Reihenfolge.
5. Das Band wird nur ausgewertet, wenn seine Spitze mindestens 10⁻⁶ der Hauptspitze erreicht
   (−120 dB); darunter steht dort nur Rundung.
6. Spitze n_b von e; `spitze_versatz` = n_b − n_p in Samples. `vor_s` und `nach_s` wie in
   Schritt 2, mit e und n_b.
7. `eigen_s`: dieselben Dauern vor der Spitze für das Bandfilter allein, also für die inverse
   FFT von G (ein einzelner Impuls). Kürzer als das kann kein Signal in diesem Band sein.
8. `vor_energie_db` = Energie von e vor n_b − d gegen die ganze Energie von e, mit d = `eigen_s`
   der Schwelle −60 dB in Samples; `nach_energie_db` genauso hinter n_b + d. Das ist der Teil,
   der außerhalb dessen liegt, was das Bandfilter selbst zeigt.
9. `pegel_db`: e auf dem Raster von Schritt 3 (τ = 0 … T − 1), relativ zu e[n_b].

Ein minimalphasiger Tiefpass hat seine Spitze nach dem Anstieg. Was davor liegt, zählt hier als
„vor der Spitze“, ist aber kein Vor-Echo: Dafür steht `vor_latenz_energie_db`.

## 10. Sample-Spitze und True Peak (`art: spitzen`)

Plan: `quelle`, `deckel_dbtp` (darf fehlen). Bewertet werden Testsignal (`ein`) und Antwort
(`aus`) in voller Länge, jeder Kanal einzeln; `ein_gesamt` und `aus_gesamt` sind der größere
der beiden Kanäle.

1. `sample_dbfs` = 20 log10 max |x[n]|, `sample_lage_s` = erste Stelle / fs.
2. `true_peak_dbtp` nach ITU-R BS.1770-5, Anhang 2: 4-fache Überabtastung mit den 48
   Koeffizienten der Empfehlung, c[p][j] für Phase p = 0 … 3 und j = 0 … 11:
   y4[4n + p] = Σ_j c[p][j] · x[n − j] für n = 0 … N + 11 (x außerhalb 0). Wert =
   20 log10 max |y4|. Die Dämpfung um 12,04 dB und ihr Ausgleich entfallen (Gleitkomma). Der
   Filter gilt für jede Abtastrate (bei 96 kHz ließe die Empfehlung 2-fach zu).
   `true_peak_lage_s` = (erste Stelle m − 23,5) / 4 / fs.
3. `genau_dbtp`: höchster Betrag der bandbegrenzten Interpolation f(t) = Σ_n x[n] · si(t − n)
   über alle Samples (si(u) = sin(πu)/(πu)), gesucht in drei Schritten:
   a) Grobe Suche auf dem 8-fachen Raster, t = m/8 für −32 ≤ t < N + 32, mit dem Kern
      si(t − n) · Kaiser((t − n)/32; β = 10) für |t − n| < 32. Kaiser(u; β) = I0(β √(1 − u²)) / I0(β).
      Stellen sind die örtlichen Höchstwerte (größer als der Punkt davor, mindestens so groß wie
      der danach) ab 0,9 des Höchstwerts; die höchsten 1024, bei Gleichstand die früheren.
   b) Jede Stelle mit dem Kern si · Kaiser(·/4096; β = 12) auf dem Raster 1/64 verfeinern:
      Gipfel(q₀, w) nimmt die 2w + 1 Punkte um q₀/64; liegt der höchste am Rand, rückt der
      Ausschnitt dorthin (höchstens achtmal); sonst gibt die Parabel durch den höchsten Punkt
      und seine Nachbarn Wert und Lage. Hier w = 8.
   c) Die 8 höchsten Stellen aus b) mit f selbst (ohne Fenster) nachrechnen: Gipfel(q₀, 4) ab
      der gerundeten Lage aus b). Der höchste Wert ist das Ergebnis, `genau_lage_s` seine Lage.
   `kandidaten` zählt die Stellen aus a), `begrenzt` sagt, ob es mehr als 1024 gab. Dann kann
   der Wert um höchstens 0,12 dB zu niedrig sein (so viel sieht die grobe Suche bei einem Ton an
   der halben Abtastrate zu wenig; in der Regel sind die Stellen gleich hoch, und es fehlt nichts).
4. `ueber` (nur mit Deckel D): `ueberschreitung_db` = True Peak der Antwort − D,
   `ueberschreitung_genau_db` dasselbe mit dem genauen Wert. Stellen: Läufe von Punkten mit
   |y4| > 10^(D/20) je Kanal der Antwort; zwei Läufe mit höchstens 4 · ⌊fs/1000⌋ Punkten
   dazwischen zählen als einer. `anzahl` über beide Kanäle, `dauer_s` = Summe der Längen / (4 fs),
   `stellen` = die ersten 32 nach Zeit (dann Kanal) mit `zeit_s` = (erster Punkt − 23,5)/4/fs,
   `dauer_s`, `spitze_dbtp`.
5. `verlauf`: je Block von 4 · ⌊fs/50⌋ Punkten von y4 der Höchstwert beider Kanäle in dBTP,
   `zeit_s` = Blocknummer · ⌊fs/50⌋ / fs.

Die zweite Rechnung sucht den genauen Wert auf eigenem Weg (8-fach mit
`scipy.signal.resample_poly`, die 16 höchsten Stellen mit f nachgerechnet). Beide Seiten müssen
auf 0,001 dB übereinstimmen.

## 11. Lautheit (`art: lautheit`)

Plan: `quelle`, `ziel` (darf fehlen) mit `lufs`, `toleranz_lu`, `deckel_dbtp`. Nach ITU-R
BS.1770-5 und EBU R 128. Bewertet werden das Testsignal ohne die angehängte Stille
(`ein`: Samples 0 … Länge des Plans − 1) und die Antwort ab der gemeldeten Latenz (`aus`:
Samples L … Ende).

1. K-Bewertung je Kanal: zwei Biquads hintereinander (transponierte Direktform II). Bei 48 kHz
   die Koeffizienten der Empfehlung (Tabellen 1 und 2). Für andere Abtastraten nennt sie keine;
   hier entstehen sie aus den analogen Kennwerten, die die Tabelle bei 48 kHz wiedergeben
   (Annahme, so rechnet auch libebur128): Stufe 1 mit f0 = 1681,974450955533 Hz,
   G = 3,999843853973347 dB, Q = 0,7071752369554196, K = tan(π f0/fs), V_h = 10^(G/20),
   V_b = V_h^0,4996667741545416, a0 = 1 + K/Q + K²: b = (V_h + V_b K/Q + K², 2(K² − V_h),
   V_h − V_b K/Q + K²)/a0, a1 = 2(K² − 1)/a0, a2 = (1 − K/Q + K²)/a0. Stufe 2 mit
   f0 = 38,13547087602444 Hz, Q = 0,5003270373238773: b = (1, −2, 1), a1 und a2 wie eben.
2. Blöcke: T = Runden(0,4 fs) Samples, alle S = Runden(0,1 fs) Samples, nur ganze Blöcke
   (j = 0 … ⌊(n − T)/S⌋). z_j = Summe über beide Kanäle des mittleren Quadrats im Block,
   l_j = −0,691 + 10 log10 z_j (z = 0 ergibt −400).
3. `momentan_max_lufs` = größtes l_j. Kurzzeit: dasselbe mit Blöcken von Runden(3 fs) Samples;
   `kurzzeit_max_lufs` = größter Wert. Fehlt bei zu kurzem Signal (null).
4. `integriert_lufs`: Blöcke mit l_j > −70; Schwelle = Lautheit des Mittels ihrer z minus 10;
   Blöcke mit l_j > Schwelle (`bloecke_im_tor`); Ergebnis = −0,691 + 10 log10 des Mittels ihrer
   z. Bleibt kein Block, null.
5. `lra_lu` nach EBU Tech 3342 aus den Kurzzeit-Werten: die mit Wert ≥ −70; Schwelle =
   10 log10 des Mittels ihrer Leistungen 10^(Wert/10) minus 20; die mit Wert ≥ Schwelle,
   aufsteigend sortiert (m Stück); LRA = Wert an der Stelle Runden((m − 1) · 0,95) minus Wert
   an der Stelle Runden((m − 1) · 0,10), Stellen ab 0 gezählt.
6. `true_peak_dbtp` wie in Abschnitt 10, Schritt 2, größerer der beiden Kanäle.
7. `urteil` (nur mit Ziel): `lautheit_abstand_lu` = integrierte Lautheit der Antwort − `lufs`,
   `lautheit_ok`, wenn der Betrag ≤ `toleranz_lu` ist; `true_peak_abstand_db` = True Peak der
   Antwort − `deckel_dbtp`, `true_peak_ok` bei ≤ 0; `eingehalten`, wenn beides gilt.
8. `verlauf`: alle l_j und Kurzzeit-Werte von Testsignal und Antwort, Zeit = Ende des Fensters.

## 12. Aliasing-Profil (`art: aliasprofil`)

Plan und Testsignal wie bei den Obertönen (Abschnitt 3): `fenster`, `segmente`. Jeder Ton wird
nach Abschnitt 3 ausgewertet. Töne mit derselben Amplitude bilden einen Pegel (`pegel`), in der
Reihenfolge des Plans; je Ton stehen dort `frequenz_hz`, `grundton_dbfs`, `thd_db`, `alias_db`,
`staerkste_dbc` (stärkster Anteil der Alias-Liste minus Grundton; bei Gleichstand die kleinste
Ordnung; ohne Anteil ab −160 dBFS −400) und `staerkste_hz` (seine Frequenz, sonst 0).

## 13. Zweiton (`art: zweiton`)

Plan: `fenster` (M), `einschwingen` (Vielfaches von M), `blende`, `bin_a`, `bin_b` (k_a ≠ k_b,
beide zwischen 1 und M/2 − 1), `amplitude_a`, `amplitude_b`.

Testsignal: a · sin(2π · ((k_a · n) mod M)/M) + b · sin(2π · ((k_b · n) mod M)/M) für
n = 0 … einschwingen + M − 1, die ersten `blende` Samples eingeblendet.

Auswertung: Fenster ab einschwingen + L, Amplituden A[j] wie in Abschnitt 3. Bezug = der
größere von A[k_a] und A[k_b].

1. Mischprodukte p · f_a + q · f_b: Ordnung |p| + |q| von 2 bis 9 aufsteigend, darin p von der
   Ordnung abwärts bis 0, q erst positiv, dann negativ (bei p = 0 oder q = 0 nur positiv).
   Punkt: r = |p · k_a + q · k_b|, j = r mod M, und wenn j > M/2, dann j = M − j. `gefaltet`
   heißt r > M/2. Jeder Punkt zählt einmal (das erste Produkt); 0 und die beiden Töne sind
   ausgenommen.
2. `produkt_summe_dbc` = √(Σ A[j]²) über die nicht gefalteten Punkte gegen den Bezug,
   `falt_summe_dbc` über die gefalteten, `rest_dbc` über alle j ≥ 1, die weder Ton noch
   Produkt sind.
3. `differenz_dbc` = A am Punkt von f_b − f_a, `imd3_dbc` = der größere von 2f_a − f_b und
   2f_b − f_a, jeweils gegen den Bezug.
4. `produkte`: alle Produkte ab −160 dBFS in der Reihenfolge von Schritt 1.

## 14. Summe mehrerer Messungen und Abweichung von „neutral“

**Neutral.** Trägt `fall.json` `neutral: true`, bekommt ein Frequenzgang (Abschnitt 1 oder 2)
das Feld `neutral`: `betrag_max_db` = größter |`betrag_db`| im Hörbereich (20 Hz bis 20 kHz)
mit seiner Frequenz, und `phase_max_grad` = größter |`phase_grad`| dort, wo der Betrag ≥ −60 dB
ist, mit seiner Frequenz; jeweils der erste Punkt mit dem größten Wert. Weil `phase_grad` die
Phase nach Abzug der gemeldeten Latenz ist, sagt das: so weit ist der Kandidat von 0 dB und von
der reinen Verzögerung entfernt.

**Summe.** Mehrere Aufnahmen desselben Kandidaten mit demselben Plan (Impuls oder Sweep),
derselben Abtastrate und demselben Kanal-Weg, zum Beispiel jedes Band einer Frequenzweiche
einzeln: Die Antworten werden Sample für Sample in 64 Bit addiert und auf 32 Bit gerundet. Das
ist die Antwort eines neuen Falls mit demselben Plan; er wird nach Abschnitt 1 oder 2
ausgewertet, mit `neutral: true`, und lässt sich nach Abschnitt 7 mit der Messung des ganzen
Geräts vergleichen. `teile` in seiner `fall.json` nennt die Namen der Teile. Melden die Teile
verschiedene Latenzen, gilt die größte; kürzere Aufnahmen werden mit Stille aufgefüllt.

## Prüfgeräte

Die Prüfreihe misst Geräte, deren Antwort man ausrechnen kann. Sie rechnen in 64 Bit und geben
32 Bit aus. `soll` in `fall.json` beschreibt das Gerät (`geraet` und seine Werte).

| `geraet` | Rechnung |
|---|---|
| `durch` | y[n] = x[n] |
| `verzoegerung` | y[n] = x[n − N], meldet N Samples Latenz (`samples`) |
| `glocke` | Biquad nach dem Audio EQ Cookbook, „peakingEQ“: A = 10^(gain_db/40), w0 = 2π·f0/fs, alpha = sin(w0)/(2·q). b = (1 + alpha·A, −2cos w0, 1 − alpha·A), a = (1 + alpha/A, −2cos w0, 1 − alpha/A) |
| `tiefen_shelf`, `hoehen_shelf` | Cookbook „lowShelf“ und „highShelf“ mit alpha = sin(w0)/(2·q) |
| `hochpass`, `tiefpass` | Butterworth der Ordnung `ordnung` (1, 2, 4, 8), bilineare Transformation mit Vorverzerrung auf f0. Gleichbedeutend mit `scipy.signal.butter(ordnung, f0, btype, fs=fs)`. Umsetzung als Kette von Biquads (und einem Abschnitt erster Ordnung bei ungerader Ordnung) |
| `kubik` | y = x − x³/3 |
| `clip` | y = min(max(x, −schwelle), schwelle) |
| `tanh` | y = tanh(drive · x) |
| `kompressor` | siehe unten |
| `bandkompressor` | siehe unten |
| `lin_fir` | linearphasiger Tiefpass mit 2N + 1 Koeffizienten (`f0`, `samples` = N), meldet N Samples Latenz: y[n] = Σ_i h[i] · x[n − i] |
| `weiche` | Zweig einer Frequenzweiche bei `f0`; `typ` 0: Butterworth 2. Ordnung, 1: Linkwitz-Riley 2. Ordnung (der Abschnitt 1. Ordnung zweimal), 2: Linkwitz-Riley 4. Ordnung (der Abschnitt 2. Ordnung zweimal); `zweig` 0: Tiefpass, 1: Hochpass, 2: −Hochpass, 3: Tiefpass + Hochpass, 4: Tiefpass − Hochpass |

Die Biquads rechnen in transponierter Direktform II.

**Kompressor.** Werte: `schwelle_db` T, `ratio` R, `knie_db` W, `attack_s`, `release_s`,
`aufholung_db` M, `periode` P. Je Sample, linker und rechter Kanal getrennt:

1. D = P/4. e² = x[n]² + x[n − D]². Pegel p = 10 · log10(e²), mindestens −200.
2. Kennlinie wie in Abschnitt 4 mit s = 1/R, ohne M: Sollminderung c = y(p) − p (≤ 0).
3. Glättung in dB: Ist c < g[n−1] (mehr Minderung), dann alpha = e^(−1/(attack_s · fs)), sonst
   alpha = e^(−1/(release_s · fs)). g[n] = alpha · g[n−1] + (1 − alpha) · c. Anfang g = 0.
4. y[n] = x[n] · 10^((g[n] + M)/20).

Für einen Sinus mit Periode P und Amplitude a ist e = a, sobald D Samples seit dem letzten
Pegelsprung vergangen sind. Dann ist c konstant, und g läuft exakt exponentiell mit der
eingestellten Zeitkonstante auf c zu.

**Bandkompressor.** Werte wie beim Kompressor ohne `aufholung_db`, dazu `kamm` (Samples) und
`sidechain`. `periode` ist die Periode P_a des Auslösers. Je Sample und Kanal:

1. Detektor-Eingang d: mit `sidechain` das Sample desselben Kanals am Neben-Eingang (ohne
   Neben-Eingang 0), sonst das Eingangs-Sample.
2. Mit `kamm` > 0: d′[n] = d[n] − d[n − kamm]. Das löscht einen Ton, dessen Periode `kamm` teilt
   (den Messton), und lässt den Auslöser mit der Verstärkung k = 2 · |sin(π · kamm/P_a)| durch.
   Ohne Kammfilter d′ = d, k = 1. `kamm` darf kein Vielfaches von P_a sein.
3. D = P_a/4. e² = (d′[n]² + d′[n − D]²)/k². Pegel, Kennlinie und Glättung wie beim Kompressor
   (Schritte 1 bis 3). y[n] = x[n] · 10^(g[n]/20).

Für einen Auslöser der Amplitude a ist e = a, sobald kamm + D Samples seit seinem letzten
Sprung vergangen sind; dann läuft g exponentiell mit der eingestellten Zeitkonstante auf die
Sollminderung zu, und der Messton am Ausgang hat genau diese Verstärkung. Am Anfang einer
Aufnahme sieht der Detektor den Messton, bis das Kammfilter gefüllt ist, und regelt kurz.

**Linearphasiger Tiefpass.** t = i − N für i = 0 … 2N, x = f0/fs:
roh[i] = 0,5 · (1 + cos(π t/(N + 1))) · 2x · si(2x · t), h[i] = roh[i] / Σ roh (Summe über i
aufsteigend).

### Sollwerte

- Filter: H(e^(jω)) aus den Koeffizienten, ω = 2πf/fs.
- `kubik` mit Sinus der Amplitude a: Grundton a − a³/4, dritter Oberton a³/12 (Vorzeichen: y
  enthält +a³/12 · sin 3θ), sonst nichts.
- `clip` mit a > schwelle S, θ0 = arcsin(S/a): nur ungerade Ordnungen m,
  b_1 = (2a/π) · (θ0 + sin θ0 · cos θ0),
  b_m = (4/π) · [ a · ( sin((m−1)θ0) / (2(m−1)) − sin((m+1)θ0) / (2(m+1)) ) + S · cos(mθ0) / m ].
  Für a ≤ S ist der Ausgang gleich dem Eingang.
- `tanh`: b_m = (2/π) · ∫₀^π tanh(drive · a · sin θ) · sin(mθ) dθ, numerisch (die Trapezregel
  konvergiert hier exponentiell).
- Abgetastet fällt Ordnung m auf den Punkt j = (m·k0) mod M. Ist j > M/2, landet der Anteil mit
  umgekehrtem Vorzeichen auf M − j. Der Sollwert eines Punkts ist die Summe aller Ordnungen, die
  dort landen (bis Ordnung 4M).
- Kompressor: Kennlinie nach der Formel; nach einem Sprung g(t) exponentiell wie oben.
- Bandkompressor: Verstärkung des Messtons = Sollminderung zum Pegel des Auslösers; Zeit bis
  63 % = Zeitkonstante, dazu die Totzeit (kamm + P_a/4 Samples) und das halbe Fenster.
- `lin_fir`: H aus den Koeffizienten. Die Impulsantwort ist um i = N symmetrisch: Spitze bei N,
  Energie davor (E − h[N]²)/2 mit E = Σ h², danach dasselbe; Vor- und Nachschwingen gleich lang.
- `weiche`: H aus den Koeffizienten der Zweige. Linkwitz-Riley 4. Ordnung, Tief + Hoch: Allpass
  (Betrag 1). Linkwitz-Riley 2. Ordnung, Tief + Hoch: Kerbe bei f0; Tief − Hoch: Allpass.
  Butterworth 2. Ordnung, Tief − Hoch: +3,01 dB bei f0; Tief + Hoch: Kerbe bei f0.
- Sinus fs · z/n mit Amplitude a durch die Durchleitung: Sample-Spitze = a · größter
  |sin(2π r/n + φ)| über r = 0 … n − 1, True Peak = a.
- `wechsel`: höchster Wert in der Mitte zwischen den beiden gleichen Samples,
  (4a/π) · Σ_{k<halb} 1/(2k + 1) (dort haben alle Glieder der Interpolation dasselbe Vorzeichen).
- Lautheit eines Sinus der Frequenz f mit den Amplituden a_l, a_r:
  −0,691 + 10 log10((a_l² + a_r²)/2) + Verstärkung der K-Bewertung bei f. Die Fälle aus EBU
  Tech 3341 (1 bis 5, 9, 12) und Tech 3342 (1 bis 4) haben die dort genannten Sollwerte.
- `kubik` mit zwei Tönen a · sin A + b · sin B: (a − a³/4 − ab²/2) · sin A,
  (b − b³/4 − a²b/2) · sin B, a³/12 · sin 3A, b³/12 · sin 3B, a²b/4 · [sin(2A + B) − sin(2A − B)],
  ab²/4 · [sin(2B + A) − sin(2B − A)], gefaltet wie oben (sin(−x) = −sin x).

## Präzisierungen aus dem Bau (01.12.2026)

**Raster des Frequenzgangs.** Die erste Fassung hatte 24 Punkte je Oktave. Nach dem ersten Lauf
der Prüfreihe sind es 48: Bei schmalen Filtern (Q 10) lagen sonst nur drei Punkte in der
Bandbreite, und die Spitze einer Glocke bei 1 kHz wurde 13 Hz daneben abgelesen. An der
Rechnung je Punkt ändert das nichts.

Beim Bau der Pakete sind Stellen aufgefallen, die der Text oben offen ließ. Diese Festlegungen
gelten für Rust und Python gleich.

**Testsignale**
- Blende: Gewicht 0,5 · (1 − cos(π · i / blende)), i = 0 … blende − 1. Beim Einblenden zählt i ab
  dem ersten Sample, beim Ausblenden des Sweeps rückwärts ab dem letzten (i = dauer − 1 − n).
- Kennlinie und Sprung: x[n] = amplitude · sin(2π · ((n − start₀) mod P) / P), start₀ = Start des
  ersten Segments; davor Stille.
- Die Länge eines Tonsignals endet mit dem letzten Messfenster.
- Gültige Pläne: Ton mit `bin` < `fenster`/2, `blende` ≤ `einschwingen`, Fenster ≥ 8; Sweep mit
  2 · `blende` ≤ `dauer`; Sprung mit Abschnitten ≥ 2P; Amplituden > 0; Segmente der Kennlinie
  und Abschnitte des Sprungs ohne Lücke.

**Auswertung**
- Impuls: Die letzten 10 % sind die letzten ⌊laenge/10⌋ Samples. Ist die Gesamtenergie 0, steht
  −400.
- Sweep: max |X| läuft über alle k. Die Gruppenlaufzeit ist 0, wo |H[k]| < 10⁻¹⁰.
- Ton: Verhältnisse in dB sind auf ±400 begrenzt; bei A[k0] = 0 steht −400, wenn auch der Zähler
  0 ist, sonst +400.
- Anpassung der Kennlinie: T liegt im Bereich der gemessenen Eingangspegel, 0 ≤ W ≤ 4 · Spanne,
  0,001 ≤ s ≤ 1 (Ratio 1 bis 1000). Ist der RMS-Rest des besten harten Knies höchstens 10⁻⁵ dB größer als der
  des besten Modells, gilt W = 0. Die Anpassung ist null bei weniger als 5 Punkten oder wenn
  `verstaerkung_db` über alle Punkte um weniger als 0,01 dB schwankt. Alle Segmente zählen
  ungewichtet. `rest_rms_db` ist die Wurzel aus dem Mittel der Quadrate von `aus_dbfs` − Modell,
  `rest_max_db` der größte Betrag.
- Sprung, Stützstellen: x[n] ist das Sample aus `stimulus.wav` (32 Bit). Die letzten 10 % eines
  Abschnitts sind n ≥ Ende − ⌊laenge/10⌋.
- Sprung, Träger: Fenster beginnen bei start + i · P/4; Zeitpunkt ist (n₀ + P/2) / fs.
- Sprung, Mittel über die letzten 2P Samples: alle Stützstellen mit Zeitpunkt ≥ Grenze − 2P/fs
  (beim Träger zählt die Fenstermitte).
- Sprung, Durchgang: Gesucht wird nur unter den Stützstellen des neuen Abschnitts. Vor dessen
  erster Stützstelle gilt (t0, p = 0) als Stützstelle.
- Sprung, tau: Stützstellen vom ersten p ≥ 0,1 bis zum ersten p ≥ 0,9, beide eingeschlossen;
  Stützstellen mit g = Ende entfallen; ist die Steigung nicht negativ, null.
  `tau_r2` = 1 − Σ Rest² / Σ (y − ȳ)².
- Sprung, Überschwingen: läuft über alle Stützstellen des neuen Abschnitts und steht auch bei
  |Δ| < 0,1 dB; bei Δ = 0 ist es 0.
- Ton: Obertöne sind die Ordnungen h = 2 … ⌊(M/2 − 1)/k0⌋. Die Alias-Ordnungen beginnen bei der
  letzten Oberton-Ordnung + 1, ohne Obertöne bei 2. `spitzen` wird nach der Amplitude sortiert.
- Frequenzgang: Für die Phase wird der Exponent ganzzahlig gebildet, e^(+j2π·((k·L) mod N)/N).
- Differenzen von dB-Werten (`verstaerkung_db`, `pegel_dbc`, `drift_db`) entstehen aus den schon
  auf −400 begrenzten Werten.
- CPU-Last: Median bei gerader Anzahl = Mittel der beiden mittleren Werte. 99-%-Wert = Wert mit
  Rang ⌈0,99 · n⌉. Ein letzter, kürzerer Block zählt nicht.

**Prüfgeräte**
- Die Cookbook-Koeffizienten werden einzeln durch a0 geteilt. Biquad: y = b0·x + z1;
  z1 = b1·x − a1·y + z2; z2 = b2·x − a2·y.
- Butterworth: K = tan(π·f0/fs); Abschnitt k = 0 … n/2−1 mit d_k = 2·sin(π(2k+1)/(2n)),
  a0 = 1 + d_k·K + K², a1 = 2(K²−1)/a0, a2 = (1 − d_k·K + K²)/a0; Tiefpass
  b = (K², 2K², K²)/a0, Hochpass b = (1, −2, 1)/a0. Erste Ordnung: a1 = (K−1)/(K+1), Tiefpass
  b = (K, K)/(K+1), Hochpass b = (1, −1)/(K+1). Reihenfolge der Abschnitte k = 0, 1, …
- `kubik`: y = x − (x·x·x)/3. `kompressor`: Sollminderung c = 0 für p ≤ T − W/2;
  (s−1)·(p − T + W/2)²/(2W) im Knie; (s−1)·(p − T) darüber. x[n−D] ist vor dem Anfang 0.
  `verzoegerung` mit samples = 0 ist die Durchleitung.
- Gültig: 0 < f0 < fs/2, q > 0, ratio ≥ 1, knie_db ≥ 0, attack_s und release_s > 0, schwelle
  (Clip) > 0, drive > 0, periode ≥ 4 und durch 4 teilbar.
- Faltung: Auf j = 0 und j = M/2 ist der abgetastete Sinus 0, der Anteil entfällt. Clip
  gleichwertig und ohne Auslöschung:
  b_m = (2a/(π·m)) · [sin((m−1)θ0)/(m−1) + sin((m+1)θ0)/(m+1)]. Tanh: Trapezregel mit K
  Stützstellen über [0, π], K = nächste Zweierpotenz ≥ 48/arsinh(π/(2·drive·a)), mindestens 64;
  Ordnungen ab K zählen als 0.
- Kompressor nach einem Sprung: Der Detektor sieht den neuen Pegel ab Sample n0 = t0 + P/4;
  g[n0−1+n] = c + (g[n0−1] − c) · e^(−n/(tau·fs)).
- Im Prüf-Plugin gibt es für die Verzögerungen 1, 64, 1000 und 4097 Samples feste Plugins
  (`osynth.messplatz.verzoegerung-<N>`), weil der Plugin-Prozess die Latenz genau einmal beim
  Laden liest. Alle anderen Geräte stellt die Prüfreihe über den Zustand von
  `osynth.messplatz.pruefgeraet` ein.

## Präzisierungen aus dem Bau der Messarten 8 bis 14 (02.12.2026)

- Kennlinie (Abschnitt 4): Ist der ausgewertete Ausgang still (alle `aus_dbfs` = −400, etwa der
  andere Kanal bei einem Kanal-Weg), gibt es keine Anpassung (null).
- Band (8): Der Auslöser im Plan der Messreihe wird über Frequenzen angegeben; die Perioden
  werden auf ein ganzzahliges Verhältnis gerundet (die längere ist ein Vielfaches der kürzeren),
  damit ein kurzes Fenster beide Töne trennt. Im Plan stehen die Perioden, die gelten.
- Band (8), Schritt 3: Die erste Fassung zählte jede Stützstelle zu dem Abschnitt, in dem ihre
  Fenstermitte liegt. Fenster am Ende eines Abschnitts reichten dann in den nächsten und sahen
  schon dessen Regelung; der Endwert lag im ersten Probelauf um bis zu 0,05 dB daneben. Seitdem
  gehört eine Stützstelle nur zu einem Abschnitt, wenn ihr Fenster vor dessen Ende aufhört.
- True Peak (10), Schritt 3: Die erste Fassung endete mit Schritt b). Bei Signalen mit Anteilen
  unmittelbar an der halben Abtastrate (Rauschen des Programmsignals) lag sie bis 0,006 dB neben
  der Interpolation ohne Fenster, weil der Fensterkern die letzten 0,05 % des Bands abschwächt.
  Schritt c) rechnet deshalb die höchsten Stellen ohne Fenster nach; die Suche in b) rückt dem
  Anstieg nach, weil die grobe Suche bei viel Höhen neben dem Gipfel liegen kann.
- Vor-Echo (9): Bänder bis fc · 2^1,5 < fs/2 (erste Fassung: fc · √2). Ein Band, das die halbe
  Abtastrate abschneidet, klingt selbst nach und zeigte für einen einzelnen Impuls −43 dB
  „Energie vor der Spitze“ statt unter −60 dB.
- Vor-Echo (9): die Regel für gleich hohe Spitzen und die Untergrenze −120 dB für ein Band. Ohne
  sie hing die Lage der Spitze in Bändern ohne Signal von der Rundung der FFT ab (Rust und
  Python fanden verschiedene).
