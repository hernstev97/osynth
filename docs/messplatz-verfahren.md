# Messplatz: Verfahren

Stand 01.12.2026 (OSY-63). Dieses Dokument legt fest, **wie** der Messplatz jede Größe ausrechnet.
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
