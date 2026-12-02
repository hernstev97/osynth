# Messplatz: Toleranzen der Prüfreihe

Stand 02.12.2026. Die Abschnitte 1 bis 9 sind vom 01.12.2026, festgelegt vor dem Bau (OSY-63).
Die Abschnitte 10 bis 16 gehören zu den Messarten aus Auftrag 0291; wie ihre Grenzen entstanden
sind, steht ehrlich unter „Änderungen“. Der Messplatz gilt erst als brauchbar, wenn die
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

Für die Messarten 8 bis 14 kommen elf dazu (02.12.2026): Bandkompressor mit Attack 10,1 statt
10 ms (Auslöser an der Sidechain) und mit Schwelle −30,02 statt −30 dB (Auslöser im
Hauptsignal), linearphasiger Tiefpass bei 201 statt 200 Hz und mit 1499 statt 1500 Samples,
Weiche bei 1005 statt 1000 Hz und Butterworth statt Linkwitz-Riley, Clip bei 0,5002 statt 0,5
(True Peak) und bei 0,502 statt 0,5 (Aliasing-Profil), +0,2 dB bei 1 kHz statt Durchleitung
(Lautheit), Tanh statt Kubik (Zweiton).

## 10. Zeitverhalten dynamischer Bänder

Prüfgerät ist der Bandkompressor (Schwelle −30 dB, Ratio 4, Knie 6 dB): Sein Detektor hört nur
auf den Auslöser, am Haupt- oder am Neben-Eingang, und regelt die Verstärkung des ganzen
Signals. Gemessen wird bei 44,1, 48 und 96 kHz: Auslöser mit anderer Frequenz im Hauptsignal
(Messton rund 1 kHz, Auslöser ein Viertel davon), Auslöser mit gleicher Frequenz an der
Sidechain (durch das Prüf-Plugin und im selben Programm), ein einzelner Ton bei 50 Hz, der springt.

| Größe | Grenze | Begründung |
|---|---|---|
| Verstärkung des Messtons am Ende eines Abschnitts gegen die Kennlinie | ≤ 0,001 dB | wie beim Kompressor; das Fenster löscht den Auslöser im eingeschwungenen Zustand exakt |
| Zeitkonstante Attack und Release (Exponential-Anpassung) | ± 0,5 % | Das Fenster mittelt die Verstärkung über W Samples. Das verschiebt die Anpassung um etwa (W/(τ·fs))²/24, bei W = 20 ms und τ = 100 ms sind das 0,17 %. Dazu kommt bei einem Auslöser im Hauptsignal der Rest, den das Fenster von ihm lässt, solange das Gerät regelt. |
| Zeit bis 63 % | ± (Kammfilter + ¼ Periode des Auslösers + ½ Fenster + 2 Samples + 1 % der Zeitkonstante) | Totzeit des Detektors und halbe Breite des Fensters |
| Kanal ohne Auslöser | Verstärkung ≤ 10⁻⁶ dB von 0, keine Zeiten | Das Gerät regelt je Kanal. |

## 11. Kanäle

Glocke (Impuls) mit den Wegen links, rechts, Mitte und Seite und beiden Paaren von Ausgängen,
Kompressor (Kennlinie und Sprung) nur rechts, Bandkompressor mit Auslöser nur links. Für den
Ausgang, an dem das Gerät rechnet, gelten die Grenzen der Abschnitte 3, 5 und 10 unverändert.

| Größe | Grenze | Begründung |
|---|---|---|
| der andere Ausgang | exakt still (kein Sample ungleich 0) | Das Prüfgerät rechnet beide Kanäle gleich und getrennt; aus x und −x wird exakt y und −y, die Mitte davon ist 0. |

## 12. True Peak

Sinustöne aus EBU Tech 3341 (Fälle 15 bis 19: fs/4 mit 0° und 45°, fs/6 mit 60°, fs/8 mit 67,5°,
Amplitude 0,5 und 1,41) und zwei weitere (fs · 3/16 mit 30°, fs · 5/12 mit 17°), die Folge
„Wechsel“, ein hart begrenzter Sinus und das Programmsignal, bei 44,1, 48 und 96 kHz.

| Größe | Grenze | Begründung |
|---|---|---|
| Sample-Spitze eines Sinus gegen den größten Abtastwert | ≤ 10⁻⁶ dB | Rundung auf 32 Bit |
| genauer True Peak eines Sinus gegen seine Amplitude | ≤ 0,001 dB | Ziel aus dem Auftrag. Die Interpolation ohne Fenster ist für ein endliches Signal exakt; es bleiben die Ein- und Ausblendung (10 ms) und das Raster 1/64 mit Parabel. |
| genauer True Peak der Folge „Wechsel“ gegen die Formel | ≤ 0,001 dB | dieselbe Summe, einmal gerechnet und einmal hingeschrieben |
| True Peak nach BS.1770 der Fälle 15 bis 19 | +0,2 / −0,4 dB um den Nennwert (−6,0 bzw. +3,0 dBTP) | Toleranz aus EBU Tech 3341 |
| Clip: Sample-Spitze gleich der Clip-Grenze; genauer True Peak mindestens 0,1 dB darüber | ≤ 10⁻⁶ dB; ja | Das Gerät begrenzt Samples, nicht das Signal dazwischen. |
| Stellen über dem Deckel | genau dann, wenn der True Peak nach BS.1770 über dem Deckel liegt | beide stammen aus demselben überabgetasteten Signal |

## 13. Lautheit

Die Fälle 1 bis 5, 9 und 12 aus EBU Tech 3341 und 1 bis 4 aus EBU Tech 3342 (Ausgabe 2023), als
Sinusfolgen im Messplatz erzeugt und durch das Prüf-Plugin „Durchleitung“ gemessen; geprüft
werden Testsignal und Antwort. Alle Fälle bei 48 kHz, Fall 1 beider Dokumente auch bei 44,1 und
96 kHz (dort gilt die K-Bewertung aus den analogen Kennwerten).

| Größe | Grenze | Begründung |
|---|---|---|
| M, S, I (Tech 3341, Fälle 1 und 2); I (Fälle 3 bis 5); S in jedem Fenster (Fall 9); M in jedem Fenster ab 1 s (Fall 12) | ± 0,1 LU um −23 bzw. −33 LUFS | Toleranz aus EBU Tech 3341 |
| LRA (Tech 3342, Fälle 1 bis 4) | ± 1 LU um 10, 5, 20, 15 LU | Toleranz aus EBU Tech 3342 |
| integrierte Lautheit eines Sinus gegen die Formel (Pegel + K-Bewertung bei der Frequenz) | ≤ 0,01 LU | Der Anfang des ersten Blocks enthält das Einschwingen der K-Bewertung. |
| Durchleitung und Verzögerung: Antwort gegen Testsignal | ≤ 10⁻⁹ LU | dieselben Samples, um die Latenz verschoben |
| Urteil zum Ziel | passt zu den Zahlen; Abstand zum Ziel −14 LUFS: −9 ± 0,1 LU | folgt aus der Lautheit |

Die Fälle 6 (5.0-Kanäle), 7 und 8 (Programm-Aufnahmen der EBU), 10, 11, 13, 14 (je 20 Teile für
Datei- und Echtzeit-Messer) und 20 bis 23 (bei 4 · fs erzeugte und heruntergerechnete Signale)
sind nicht dabei.

## 14. Vor- und Nachschwingen

Linearphasiger Tiefpass (200 Hz, 3001 Koeffizienten; durch das Prüf-Plugin und im selben
Programm), Glocke 100 Hz (minimalphasig), Verzögerung um 1000 Samples, Butterworth-Tiefpass
100 Hz, bei 44,1, 48 und 96 kHz.

| Größe | Grenze | Begründung |
|---|---|---|
| Lage der Hauptspitze, gemeldete Latenz | genau | ganzzahlig |
| Energie vor und nach der Spitze des linearphasigen Filters gegen (E − h_mitte²)/2 | ≤ 10⁻⁴ dB | Rundung der Koeffizienten auf 32 Bit |
| Vorschwingen bis −60 / −80 / −100 dB gegen die Koeffizienten; Vor- gegen Nachschwingen | ± 1 Sample | Ein Wert genau auf der Schwelle kann durch die Rundung kippen. |
| Bänder im Durchlassbereich: Spitze auf der Hauptspitze, Vor- gleich Nachschwingen, Energie davor gleich Energie danach | 0 Samples, ± 1 Sample, ≤ 10⁻⁶ dB | Symmetrie |
| Glocke, Verzögerung: Energie vor der Spitze | digital null | Vor der Spitze steht kein Sample ungleich 0. |
| Verzögerung, je Band: Vorschwingen gegen das des Bandfilters allein | ± 1 Sample | dieselbe Hüllkurve, verschoben |
| Verzögerung, je Band: Energie vor der Spitze außerhalb des Bandfilters | ≤ −60 dB | gemessen −66,9 dB; das ist der Boden dieser Kennzahl |
| Latenz 0: Energie vor der gemeldeten Latenz | digital null | |

## 15. Summe der Frequenzweichen

Linkwitz-Riley 4. Ordnung (alle drei Abtastraten), Linkwitz-Riley 2. Ordnung mit und ohne
gedrehten Hochpass, Butterworth 2. Ordnung mit und ohne gedrehten Hochpass (48 kHz). Jede Weiche
einmal als ein Gerät („ganz“) und einmal als Summe von Tief- und Hochpass, die einzeln gemessen
sind. Für beide gelten die Grenzen aus Abschnitt 3 gegen die Sollkurve der Summe.

| Größe | Grenze | Begründung |
|---|---|---|
| größte Abweichung des Betrags von 0 dB gegen dieselbe Zahl der Sollkurve | ≤ 0,001 dB | Allpass: Soll 0 dB; Butterworth gedreht: Soll 3,0103 dB bei f0 |
| Kerbe | Betrag fällt um mindestens 100 dB, bei f0 | Die Sollkurve geht auf null; die Messung kommt so tief, wie 32 Bit es lassen. |
| größte Abweichung der Phase von der reinen Verzögerung gegen die Sollkurve | ≤ 0,01 ° | wie Abschnitt 3 |
| Summe der Teile gegen das ganze Gerät: Betrag (wo beide ≥ −60 dB), Phase | ≤ 10⁻⁴ dB, ≤ 0,001 ° | zweimal auf 32 Bit gerundet (je Teil und nach der Summe) |

## 16. Aliasing-Profil und Zweiton

Kubik und Clip über Sechstel-Oktaven von 1 kHz bis 0,49 · fs bei −12 und 0 dBFS; zwei Töne bei
18 und 19 kHz durch Kubik und durch die Durchleitung; drei Abtastraten.

| Größe | Grenze | Begründung |
|---|---|---|
| Grundton, THD, stärkste Alias-Linie je Ton gegen Soll | ≤ 0,001 dB (Soll ≥ −100 dB) | wie Abschnitt 4 |
| Alias-Summe je Ton gegen Soll | ≤ 0,01 dB (Soll ≥ −100 dB) | wie Abschnitt 4 |
| Zweiton: beide Töne gegen Soll | ≤ 0,001 dB | |
| Zweiton: jedes Mischprodukt | absoluter Fehler ≤ 10⁻⁸ | wie Abschnitt 4 |
| Zweiton: Summe der Faltprodukte und der Produkte unter fs/2 gegen Soll | ≤ 0,01 dB | |
| Zweiton: was die Formel nicht erwartet (Rest; alle Produkte der Durchleitung) | ≤ −140 dBc | Rundung des Testsignals: zwei Töne mit je 0,5 |

Ein Prüfgerät mit derselben Kennlinie ohne Aliasing („ideal bandbegrenzt“) gibt es nicht; siehe
`docs/messplatz-pruefung.md`.

## 17. Zweite Rechnung in Python für die Messarten 8 bis 14

Die Band-Messung hat die Form des Zeitverhaltens; für sie gelten die Grenzen aus Abschnitt 6.
Für die übrigen neuen Arten vergleicht die Prüfreihe Kennzahl für Kennzahl und Kurve für Kurve.

| Größe | Grenze Rust gegen Python | Begründung |
|---|---|---|
| Kennzahlen in dB, dBFS, dBTP, dBc, LUFS, LU | ≤ 10⁻⁶ (unter −100 dB: absoluter Unterschied ≤ 10⁻¹²) | wie Abschnitt 6 |
| Zeiten | ≤ 10⁻⁶ relativ | Lagen sind ganze Samples |
| Zählwerte, Lagen in Samples | gleich | |
| Kurven | ≤ 10⁻⁶ dB; wo der Unterschied linear unter 10⁻⁹ der Spitze der Kurve liegt, zählt er nicht | Tief unter der Spitze bestimmt die Rundung der FFT den Wert (Hüllkurven der Bänder). |
| genauer True Peak | ≤ 0,001 dB | Beide Seiten suchen auf eigenem Weg (Abschnitt 10 des Verfahrens); bei vielen gleich hohen Spitzen finden sie verschiedene, die sich um die Ein- und Ausblendung unterscheiden. |
| genauer True Peak (Rust) gegen die Suche über die FFT der ganzen Aufnahme (Python) | ≤ 0,001 dB | dritter Weg zur selben Zahl |
| Sollwerte: Energie vor der Spitze des linearphasigen Filters | ≤ 10⁻⁹ dB | dieselbe Formel, zweimal hingeschrieben |
| Sollwerte: Spektrum zweier Töne (Formel gegen FFT der Kennlinie) | absoluter Unterschied ≤ 10⁻⁹ | |
| Sollwerte: Alias-Summe (Formel gegen numerische Fourier-Reihe) | ≤ 10⁻⁷ dB | |
| Sollkurven der Weichen und des linearphasigen Filters (Rust gegen scipy) | wie Abschnitt 6 | |

## Änderungen

**01.12.2026, vor dem ersten Lauf der Prüfreihe.** Sollkurven Rust gegen scipy von 10⁻⁹ auf
10⁻⁷ (dB und Grad). Grund: Bei sehr tiefen Eckfrequenzen sind die Koeffizienten in 64 Bit
schlecht konditioniert. Mit K = tan(π · f0 / fs) verschiebt die Rundung eines Koeffizienten die
Kurve um etwa 5 · 10⁻¹⁷ / K². Bei 30 Hz und 96 kHz sind das schon einige 10⁻⁹ Grad, und zwei
verschiedene Herleitungen runden verschieden. Die neue Grenze liegt immer noch vier
Größenordnungen unter der Grenze für die Messung (0,001 dB). Die zwei Zeilen zu den
Sollspektren der Verzerrer und zur Sollkennlinie sind neu; die Fassung davor nannte nur die
Filter.

**02.12.2026, Messarten aus Auftrag 0291 (Abschnitte 10 bis 17).** Diese Grenzen standen nicht
alle vor dem ersten Lauf fest; so sind sie entstanden:

- Vor dem ersten Probelauf festgelegt und gehalten: alle Grenzen, die aus EBU Tech 3341 und 3342
  stammen; 0,001 dB für den genauen True Peak und für die Verstärkung des Messtons; 0,5 % und die
  Totzeit für die Zeiten der Band-Messung; alle Grenzen, die aus den Abschnitten 3 bis 5
  übernommen sind; „exakt still“ und „digital null“.
- Nach dem ersten Probelauf geändert wurde nicht eine Grenze, sondern viermal das Verfahren
  (siehe „Präzisierungen aus dem Bau der Messarten 8 bis 14“ in `messplatz-verfahren.md`): die
  Zuordnung der Stützstellen am Ende eines Abschnitts, der dritte Schritt des genauen True Peak,
  die Auswahl der Oktavbänder, die Regel für gleich hohe Spitzen.
- Erst nach dem Probelauf festgelegt (vorher gab es keine Zahl): „Energie vor der Spitze
  außerhalb des Bandfilters“ ≤ −60 dB (gemessen −66,9 dB) und der ganze Abschnitt 17. Dort
  stand zuerst 10⁻⁶ dB für alles. Für den genauen True Peak sind es 0,001 dB geworden, weil
  beide Seiten bei gleich hohen Spitzen verschiedene finden (gemessen bis 1,8 · 10⁻⁴ dB); für
  Kurven zählt tief unter ihrer Spitze der lineare Unterschied (gemessen bis 7 · 10⁻⁴ dB bei
  −150 dB unter der Spitze, das ist die Rundung der FFT).
- Im Prüfgerät geändert: Der Messton der Band-Messung mit Auslöser im Hauptsignal ist 0,5
  (erst 0,2) und der Auslöser höchstens −16 dBFS (erst −10). Mit dem leiseren Messton lag die
  Zeitkonstante um 1,1 % daneben, weil das Fenster den Auslöser nicht ganz löscht, solange das
  Gerät regelt. Das ist eine Grenze des Verfahrens, keine der Rechnung; sie steht im Verfahren
  (Abschnitt 8, letzter Absatz).
