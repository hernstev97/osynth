# Messplatz: Toleranzen der Prüfreihe

Stand 01.12.2026, festgelegt vor dem Bau (OSY-63). Der Messplatz gilt erst als brauchbar, wenn die
Prüfreihe diese Grenzen einhält. Wer eine Grenze später ändert, schreibt Datum und Grund hier dazu.
Die Verfahren, auf die sich die Zahlen beziehen, stehen in `docs/messplatz-verfahren.md`.

## Woher die Zahlen kommen

Zwei Dinge begrenzen die Genauigkeit, sonst nichts:

1. **Der Plugin-Host rechnet mit 32-Bit-Gleitkomma.** Jedes Sample, das aus einem Plugin kommt, ist
   auf 24 Bit Mantisse gerundet. Der Rundungsfehler je Sample ist höchstens 2⁻²⁵ ≈ 3 · 10⁻⁸ des
   Werts. Für einen Sinus bei Vollaussteuerung ergibt das ein Rundungsrauschen von etwa −155 dB
   unter dem Ton, verteilt auf alle Frequenzen. In einem einzelnen von 32 768 Frequenzpunkten
   bleiben davon etwa −200 dBFS.
2. **Die Auswertung rechnet mit 64-Bit-Gleitkomma.** Ihr eigener Fehler liegt bei 10⁻¹² und spielt
   keine Rolle.

Alle Prüfgeräte sind digital und rauschfrei. Es gibt also kein Messrauschen, das man wegmitteln
müsste. Was übrig bleibt, ist Rundung, und die lässt sich ausrechnen. Die Grenzen unten liegen
jeweils etwa eine Größenordnung über dem Fehler, den die Rundung erwarten lässt. So fällt ein
echter Fehler im Messplatz auf, und eine harmlose Rundung löst keinen falschen Alarm aus.

Die Vorgabe aus dem Auftrag ist 0,01 dB im Hörbereich. Die Grenzen hier sind zehnmal enger
(0,001 dB), weil die Rechnung das hergibt. Plugin Doctor zeigt Kurven auf 0,01 dB bis 0,1 dB
genau an; mehr braucht der Nachbau der FabFilter-Geräte nicht.

Hörbereich heißt in diesem Dokument 20 Hz bis 20 kHz.

## 1. Durchleitung

Gemessen wird dreimal: über den Plugin-Prozess ohne Plugin (`echo`), über das Prüf-Plugin
„Durchleitung“ (CLAP) und ohne Prozess im selben Programm.

| Größe | Grenze | Begründung |
|---|---|---|
| Ausgang gegen Eingang | bitgleich, jedes Sample | Der Weg kopiert nur. Jede Abweichung wäre ein Fehler im Host. |
| Betrag (Impulsverfahren) | \|Abweichung\| ≤ 10⁻⁹ dB | Die Fourier-Transformierte eines einzelnen Samples ist exakt. |
| Phase (Impulsverfahren) | \|Abweichung\| ≤ 10⁻⁹ ° | wie oben |
| Betrag und Phase (Sweep-Verfahren) | ≤ 10⁻⁶ dB, ≤ 10⁻⁶ ° | Ausgang gleich Eingang, die Division der Spektren ergibt bis auf Rundung 1. |
| Rauschboden des Wegs (Ausgang minus Eingang) | exakt 0, im Bericht als „digital null“ | folgt aus bitgleich |
| THD+N eines Sinus 997 Hz bei 0 dBFS | ≤ −150 dB | Das ist der Boden der Auswertung. Erwartet werden etwa −155 dB aus der 32-Bit-Rundung des Testtons selbst. |

Der Bericht dokumentiert dazu den Boden der Auswertung: THD+N des Testtons bei 0, −20, −40 und
−60 dBFS und den höchsten Einzelwert im Spektrum außerhalb des Tons.

## 2. Reine Verzögerung

Verzögerungen von 1, 64, 1000 und 4097 Samples (4097 ist länger als der größte Block des Hosts),
bei 44,1, 48 und 96 kHz.

| Größe | Grenze | Begründung |
|---|---|---|
| gemeldete Latenz | genau N | Das Prüf-Plugin meldet N; der Messplatz muss den Wert unverändert durchreichen. |
| gemessene Latenz (Lage der Spitze der Impulsantwort) | genau N | ganzzahlig, kein Spielraum |
| Betrag | \|Abweichung\| ≤ 10⁻⁹ dB | Impulsantwort ist ein einzelnes Sample |
| Phase nach Abzug von N Samples | \|Abweichung\| ≤ 10⁻⁶ ° im Hörbereich | exakt 0 bis auf Rundung im Winkel |
| Phase ohne Abzug: Abweichung von der Geraden −360° · f · N / fs | ≤ 10⁻⁶ ° | dieselbe Aussage, ausdrücklich als „Phase linear“ geprüft |
| Gruppenlaufzeit | N ± 10⁻⁶ Samples im Hörbereich | exakte Formel, keine Differenzbildung |

## 3. Filter mit geschlossener Formel

Glocke und Shelves nach dem Audio EQ Cookbook (Bristow-Johnson), Hoch- und Tiefpass als
Butterworth mit 6, 12, 24 und 48 dB je Oktave, jeweils bei 44,1, 48 und 96 kHz. Die Sollkurve ist
die Übertragungsfunktion der Koeffizienten auf dem Einheitskreis, in 64 Bit ausgerechnet.

| Größe | Grenze | Gilt wo | Begründung |
|---|---|---|---|
| Betrag gegen Sollkurve | ≤ 0,001 dB | Hörbereich, Soll ≥ −40 dB | Rundung der Impulsantwort ergibt einen absoluten Fehler um 10⁻⁸. Bei −40 dB sind das 10⁻⁵ dB. Faktor 100 Reserve. |
| Phase gegen Sollkurve | ≤ 0,01 ° | Hörbereich, Soll ≥ −40 dB | derselbe Fehler als Winkel: 10⁻⁶ rad ≈ 6 · 10⁻⁵ ° |
| absoluter Fehler \|H_gemessen − H_soll\| | ≤ 10⁻⁶ (−120 dB) | Hörbereich, überall | Tief im Sperrbereich sagt eine Abweichung in dB nichts mehr, dort zählt der absolute Fehler. |
| Abklingen der Impulsantwort im Messfenster | letzte 10 % des Fensters ≤ −140 dB der Gesamtenergie | jeder Fall | Sonst ist die Antwort abgeschnitten und die Kurve falsch. Ein Fall, der das nicht schafft, gilt als nicht bestanden. |

Vorgabe aus dem Auftrag: unter 0,01 dB. Die Prüfreihe meldet den größten gefundenen Fehler je
Filterart und Abtastrate.

## 4. Statische Verzerrer

y = x − x³/3, harter Clip bei ±0,5, tanh(g · x). Testtöne bei rund 100 Hz, 1 kHz, 5 kHz und
10 kHz, drei Pegel, drei Abtastraten. Die Sollwerte sind die Fourier-Koeffizienten der Kennlinie,
einschließlich der Anteile, die über der halben Abtastrate liegen und zurückfalten (Aliasing).

| Größe | Grenze | Gilt wo | Begründung |
|---|---|---|---|
| Amplitude von Grundton und Obertönen | ≤ 0,001 dB | Anteile ≥ −100 dBFS | Boden je Frequenzpunkt etwa −200 dBFS, das sind bei −100 dBFS 10⁻⁵ relativ, also 10⁻⁴ dB. |
| Amplitude aller berechneten Anteile, auch der gefalteten | absoluter Fehler ≤ 10⁻⁸ (−160 dBFS) | alle | 40 dB über dem erwarteten Boden |
| THD | ≤ 0,001 dB | THD ≥ −100 dB | folgt aus den Obertönen |
| THD+N | ≤ 0,01 dB | THD+N ≥ −100 dB | enthält zusätzlich das Rundungsrauschen aller Frequenzpunkte |
| Summe der Alias-Anteile | ≤ 0,01 dB | Summe ≥ −100 dB | wie THD+N |
| Clip unter der Schwelle, Kubik ohne Obertöne über der 3. | alle nicht erwarteten Anteile ≤ −150 dBFS | | Der Messplatz darf keine Obertöne erfinden. |

## 5. Kompressor

Prüfgerät mit exakter Kennlinie (Schwelle, Ratio, quadratisches Knie) und exponentieller Glättung
der Pegelminderung in dB. Sein Detektor bildet den Betrag aus dem Sample und dem um eine
Viertelperiode verzögerten Sample, deshalb ist die Hüllkurve eines Sinus der Prüffrequenz exakt
konstant und die Formeln gelten ohne Welligkeit.

| Größe | Grenze | Begründung |
|---|---|---|
| jeder Punkt der statischen Kennlinie (Ausgangspegel) | ≤ 0,001 dB | Rundung bei −60 dBFS liegt bei 10⁻⁶ dB |
| Schwelle aus der Anpassung | ± 0,01 dB | Die Punkte sind auf 10⁻⁵ dB genau, die Anpassung hat 0,5 dB Raster. |
| Ratio aus der Anpassung | ± 0,1 % | Steigung über 20 dB auf 10⁻⁶ genau; bei Ratio 20 ergibt das 2 · 10⁻⁵ relativ |
| Kniebreite aus der Anpassung | ± 0,05 dB | Das Knie ist die am schwächsten bestimmte Größe der Anpassung. |
| Aufholverstärkung | ± 0,001 dB | Punkte unter der Schwelle sind reine Verstärkung |
| Zeitkonstante Attack und Release aus der Exponential-Anpassung | ± 0,1 % | Die Pegelminderung wird Sample für Sample exakt bestimmt; Fehlerquelle ist nur der Endwert, der nach 15 Zeitkonstanten auf 3 · 10⁻⁷ erreicht ist. |
| Zeit bis 63 % der Pegeländerung | ± (¼ Periode des Testtons + 2 Samples + 1 % der Zeitkonstante) | Der Detektor braucht eine Viertelperiode, bis er den neuen Pegel sieht; dazu kommt die Interpolation zwischen den Stützstellen. |
| Pegelminderung im eingeschwungenen Zustand nach einem Sprung | ≤ 0,001 dB gegen die Kennlinie | wie statische Kennlinie |

## 6. Zweite Rechnung in Python

Das Python-Skript liest dieselben Rohaufnahmen (Testsignal und Antwort als WAV, 32 Bit
Gleitkomma) und rechnet jede Größe nach derselben Definition mit numpy und scipy aus, ohne Code
des Messplatzes. Für die Filter rechnet es zusätzlich die Sollkurve selbst aus
(`scipy.signal.butter`, Cookbook-Formeln neu geschrieben).

| Größe | Grenze Rust gegen Python | Begründung |
|---|---|---|
| Betrag, Pegel, Obertöne, Kennlinienpunkte | ≤ 10⁻⁶ dB (Anteile ≥ −100 dBFS bzw. Soll ≥ −40 dB) | gleiche Daten, gleiche Definition, beide 64 Bit; Unterschied nur durch die Reihenfolge der Additionen |
| Phase | ≤ 10⁻⁶ ° (Soll ≥ −40 dB) | wie oben |
| sehr kleine Anteile | absoluter Unterschied ≤ 10⁻¹² | relative Angaben sind dort sinnlos |
| THD, THD+N, Alias-Summe | ≤ 10⁻⁶ dB | wie oben |
| Latenz | gleich | ganzzahlig |
| Zeitkonstanten (Exponential-Anpassung, 63 %, 10–90 %) | ≤ 10⁻⁶ relativ | lineare Ausgleichsrechnung, eindeutig |
| Schwelle, Ratio, Knie aus der Anpassung | ≤ 0,001 dB, ≤ 0,01 %, ≤ 0,005 dB | Die Anpassung ist iterativ; beide Programme suchen dasselbe Minimum auf verschiedenen Wegen. |
| Sollkurven der Filter (Rust gegen scipy) | ≤ 10⁻⁷ dB, ≤ 10⁻⁷ ° (Soll ≥ −200 dB) | zwei Herleitungen derselben Formel in 64 Bit; siehe Änderung unten |
| Sollspektren der Verzerrer (Formel in Rust gegen numerische Fourier-Reihe in Python) | absoluter Unterschied ≤ 10⁻⁹ | zwei Wege zum selben Koeffizienten; die Reihe bis Ordnung 4M lässt rechnerisch bis 2 · 10⁻¹⁰ liegen |
| Sollkennlinie des Kompressors (Rust gegen Python) | ≤ 10⁻⁹ dB | dieselbe Formel, zweimal hingeschrieben |

## 7. Wiederholbarkeit

Zwei vollständige Läufe der Prüfreihe, jeder mit frisch gestarteten Plugin-Prozessen. Alle
Ergebnisdateien (Rohaufnahmen, JSON, Bilder, Berichte) müssen Byte für Byte gleich sein. Der
Vergleich läuft über SHA-256 je Datei.

Ausgenommen ist nur die CPU-Messung (`leistung.json` und ihr Abschnitt im Bericht), weil
Rechenzeiten von Lauf zu Lauf schwanken. Zeitstempel und Rechnernamen stehen deshalb in keiner
Ergebnisdatei.

## 8. Was keine exakte Antwort hat

**CPU-Last.** Geprüft wird gegen den Plugin-Prozess mit künstlicher Last (`echo` mit 100 µs und
500 µs je Block). Grenze: Der Median der gemessenen Blockzeit liegt zwischen der eingestellten
Last und Last + 5 µs + 1 %. Das zeigt, dass die Zeit richtig abgelesen wird; die Schwankung der
Messung steht im Bericht.

**Vergleich zweier Kandidaten.** Geprüft mit zwei Glocken, deren Gain sich um genau 0,5 dB
unterscheidet: Die gemeldete größte Abweichung muss 0,5 dB ± 0,001 dB sein und bei der
Mittenfrequenz liegen (nächster Frequenzpunkt). Ein Kandidat gegen sich selbst muss überall
exakt 0 ergeben.

## 9. Gegenkontrolle

Eine Prüfreihe, die alles durchwinkt, beweist nichts. Deshalb misst sie zum Schluss neun
Geräte, die absichtlich knapp neben ihrer Beschreibung liegen, und jedes muss an der passenden
Prüfung scheitern: Glocke mit 6,002 statt 6 dB, Glocke bei 1000,5 statt 1000 Hz, Tiefpass bei
2001 statt 2000 Hz, Verzögerung 65 statt 64 Samples, Clip bei 0,5002 statt 0,5, Tanh mit drive
1,0005 statt 1, Kompressor mit Ratio 4,01 statt 4, mit Schwelle −30,02 statt −30 dB und mit
Attack 10,05 statt 10 ms. Wird eines davon nicht erkannt, gilt die Prüfreihe als nicht
bestanden. (Ergänzt am 01.12.2026 vor dem ersten vollen Lauf.)

## Änderungen

**01.12.2026, vor dem ersten Lauf der Prüfreihe.** Sollkurven Rust gegen scipy von 10⁻⁹ auf
10⁻⁷ (dB und Grad). Grund: Bei sehr tiefen Eckfrequenzen sind die Koeffizienten in 64 Bit
schlecht konditioniert. Mit K = tan(π · f0 / fs) verschiebt die Rundung eines Koeffizienten die
Kurve um etwa 5 · 10⁻¹⁷ / K². Bei 30 Hz und 96 kHz sind das schon einige 10⁻⁹ Grad, und zwei
verschiedene Herleitungen runden verschieden. Die neue Grenze liegt immer noch vier
Größenordnungen unter der Grenze für die Messung (0,001 dB). Die zwei Zeilen zu den
Sollspektren der Verzerrer und zur Sollkennlinie sind neu; die Fassung davor nannte nur die
Filter.
