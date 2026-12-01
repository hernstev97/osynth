# Kanal-EQ: Messbericht (OSY-29, Paket Q)

Stand 01.12.2026. Gemessen wurde das echte Gerät über `Instanz::prozess`, offline, ohne etwas abzuspielen. Die Zahlen schreibt `crates/osynth-geraete/examples/messung_eq.rs` als JSON und CSV in diesen Ordner, die Bilder und `tabellen.md` zeichnet `tools/geraete_kurven.py` daraus. Dieser Bericht fasst zusammen; die Tabellen hier sind aus `tabellen.md` übernommen.

```text
cargo run --release -p osynth-geraete --example messung_eq
python3 tools/geraete_kurven.py
```

## Ergebnis in Kürze

| Eigenschaft | Ziel | Gemessen |
|---|---|---|
| Glocke und Shelf gegen das Soll, bis 20 kHz | ≤ 0,1 dB | höchstens 0,005 dB (Glocke), 0,006 dB (Tiefen-Shelf), 0,034 dB (Höhen-Shelf), bei 44,1, 48 und 96 kHz, auch mit dem Band bei 16 und 20 kHz |
| alle Arten und Flanken gegen das Soll, bis 20 kHz | so gut wie möglich | 488 von 495 Fällen unter 0,1 dB; darüber nur Hochpässe mit der Eckfrequenz bei 16 und 20 kHz (bis 0,23 dB) |
| Durchlass ohne wirkendes Band, Ausgang 0 dB | bitgleich | bitgleich (auch mit Bändern auf 0 dB Gain, ausgeschalteten Bändern, Skalierung 0 %) |
| THD+N, typische Einstellung | sauber | −148 bis −153 dB, das ist das Rundungsrauschen der `f32`-Schnittstelle (Eingang allein: −151 bis −157 dB) |
| THD+N, tiefe Frequenz mit hoher Güte (20 Hz, Q 30, 192 kHz) | kein Rundungsrauschen | −152 dB |
| Rauschen bei Stille | keines | Ausgang genau 0 |
| Latenz | 0 | 0 Samples |
| Parameterfahrten | kein Zipper | Energie außerhalb des Tons −105 dB oder weniger, wenn die Engine den Parameter alle 64 Samples setzt |
| Umbau (an/aus, Art, Flanke, Kanal) | kein Knacken | größter Sprung von Sample zu Sample gleich der steilsten Stelle des Tons selbst |
| Umbau von Art, Flanke oder Kanal (ge-17, seit 1.12.) | keine Lücke | altes und neues Filter überblenden 10 ms: Einbruch am Ton 0,01 dB statt 5,9 dB, Durchbruch hinter einem Tiefpass 0,8 dB statt 13,5 dB, ein dynamisches Band behält seinen Versatz (vorher +12 dB für die Attack-Zeit) |
| Automatische Schwelle (ge-16, seit 1.12.) | gleichmäßiges Material spürbar, nicht voll bearbeitet | Schwelle 6 dB unter dem Durchschnitt: ausgehaltener Ton 50 % der Dynamik, rosa Rauschen im Mittel 53 bis 60 %, nie am Anschlag (vorher 6 % bzw. 8 bis 18 %) |
| Stille nach Signal | Ausgang 0, Rechenzeit steigt nicht | Ausgang nach endlicher Zeit genau 0; Rechenzeit steigt nicht, mit und ohne FTZ/DAZ |
| Dynamik: Kennlinie, Zeiten, Sidechain | wie eingestellt | Kennlinie auf unter 0,001 dB, Attack auf 0,3 ms, Release 8 ms länger als eingestellt; Sidechain steuert, eigenes Signal bleibt außen vor |
| Rechenzeit, 8 Glocken, 48 kHz | klein | 58 ns je Stereo-Sample (0,3 % eines Kerns) |
| Rechenzeit, 24 Bänder mit 96 dB/Okt, 48 kHz | tragbar | 915 ns je Stereo-Sample (4,4 % eines Kerns) |

Jede Zeile ist zusätzlich als Test mit Grenzwert gesichert (letzter Abschnitt).

## Frequenzgang gegen das Soll

Gemessen mit einem Impuls der Höhe 0,5 auf beiden Kanälen, Antwort des linken Kanals, daraus der Frequenzgang an 400 Frequenzen von 20 Hz bis 0,499 · Abtastrate. Das Soll ist `eq::soll::band_antwort`. 495 Fälle: jede Art, Bandfrequenzen 30 Hz, 1, 10, 16 und 20 kHz, mehrere Gains und Güten, alle acht Flanken bei Hoch- und Tiefpass, bei 44,1, 48 und 96 kHz. Die vollständige Liste steht in `abweichungen.csv`.

![Frequenzgang bei 44,1 kHz](frequenzgang_44100.png)

![Abweichung bei 44,1 kHz](abweichung_44100.png)

![Frequenzgang bei 48 kHz](frequenzgang_48000.png)

![Abweichung bei 48 kHz](abweichung_48000.png)

![Frequenzgang bei 96 kHz](frequenzgang_96000.png)

![Abweichung bei 96 kHz](abweichung_96000.png)

Größte Abweichung bis 20 kHz je Art, über alle gemessenen Bänder der Art, wo das Soll über −80 dB liegt (Kerbe: über −30 dB, weil eine Abweichung in dB neben der Nullstelle nichts sagt):

| Art | 44,1 kHz | 48 kHz | 96 kHz |
|---|---:|---:|---:|
| Glocke | 0,005 dB | 0,004 dB | 0,001 dB |
| Tiefen-Shelf | 0,006 dB | 0,003 dB | 0,000 dB |
| Höhen-Shelf | 0,034 dB | 0,010 dB | 0,002 dB |
| Hochpass | 0,228 dB | 0,102 dB | 0,004 dB |
| Tiefpass | 0,049 dB | 0,013 dB | 0,003 dB |
| Kerbe | 0,038 dB | 0,001 dB | 0,000 dB |
| Bandpass | 0,014 dB | 0,010 dB | 0,001 dB |
| Kippe | 0,010 dB | 0,010 dB | 0,001 dB |

Glocke und Shelf im Einzelnen, je Bandfrequenz, in dB. Die letzte Spalte zeigt, was ein einzelner Biquad je Teilfilter erreichen würde (gerechnet mit demselben Entwurf ohne Korrekturabschnitt):

| Abtastrate | Art | 30 Hz | 1 kHz | 10 kHz | 16 kHz | 20 kHz | nur ein Biquad, größter Wert |
|---|---|---:|---:|---:|---:|---:|---:|
| 44,1 kHz | Glocke | 0,0000 | 0,0007 | 0,0026 | 0,0030 | 0,0049 | 0,304 |
| 44,1 kHz | Tiefen-Shelf | 0,0000 | 0,0018 | 0,0021 | 0,0056 | 0,0061 | 0,175 |
| 44,1 kHz | Höhen-Shelf | 0,0000 | 0,0019 | 0,0103 | 0,0099 | 0,0344 | 0,742 |
| 48,0 kHz | Glocke | 0,0000 | 0,0004 | 0,0030 | 0,0031 | 0,0036 | 0,245 |
| 48,0 kHz | Tiefen-Shelf | 0,0000 | 0,0006 | 0,0024 | 0,0026 | 0,0027 | 0,105 |
| 48,0 kHz | Höhen-Shelf | 0,0000 | 0,0005 | 0,0077 | 0,0103 | 0,0101 | 0,415 |
| 96,0 kHz | Glocke | 0,0000 | 0,0008 | 0,0002 | 0,0002 | 0,0003 | 0,028 |
| 96,0 kHz | Tiefen-Shelf | 0,0000 | 0,0001 | 0,0003 | 0,0002 | 0,0001 | 0,019 |
| 96,0 kHz | Höhen-Shelf | 0,0000 | 0,0003 | 0,0016 | 0,0022 | 0,0013 | 0,083 |

### Die größten Abweichungen

| Band | Abtastrate | Abweichung | bei | nur ein Biquad (gerechnet) | Abschnitte |
|---|---:|---:|---:|---:|---:|
| Hochpass 20 kHz, Q 0,71, 96 dB/Okt | 44,1 kHz | 0,228 dB | 18,79 kHz | 0,803 dB | 16 |
| Hochpass 20 kHz, Q 0,71, 72 dB/Okt | 44,1 kHz | 0,200 dB | 18,79 kHz | 1,162 dB | 12 |
| Hochpass 20 kHz, Q 0,71, 48 dB/Okt | 44,1 kHz | 0,148 dB | 18,463 kHz | 1,065 dB | 8 |
| Hochpass 20 kHz, Q 2, 12 dB/Okt | 44,1 kHz | 0,125 dB | 18,463 kHz | 1,647 dB | 2 |
| Hochpass 16 kHz, Q 0,71, 96 dB/Okt | 44,1 kHz | 0,104 dB | 18,463 kHz | 0,097 dB | 16 |
| Hochpass 20 kHz, Q 0,71, 36 dB/Okt | 44,1 kHz | 0,104 dB | 18,463 kHz | 0,841 dB | 6 |
| Hochpass 20 kHz, Q 0,71, 96 dB/Okt | 48,0 kHz | 0,102 dB | 15,363 kHz | 0,515 dB | 16 |
| Hochpass 20 kHz, Q 2, 12 dB/Okt | 48,0 kHz | 0,093 dB | 516 Hz | 1,469 dB | 2 |
| Hochpass 20 kHz, Q 0,71, 72 dB/Okt | 48,0 kHz | 0,087 dB | 15,092 kHz | 0,872 dB | 12 |
| Hochpass 16 kHz, Q 0,71, 72 dB/Okt | 44,1 kHz | 0,070 dB | 18,463 kHz | 0,468 dB | 12 |
| Hochpass 20 kHz, Q 0,71, 36 dB/Okt | 48,0 kHz | 0,068 dB | 4,352 kHz | 0,459 dB | 6 |
| Hochpass 20 kHz, Q 0,71, 48 dB/Okt | 48,0 kHz | 0,067 dB | 14,826 kHz | 0,666 dB | 8 |
| Hochpass 20 kHz, Q 0,71, 24 dB/Okt | 44,1 kHz | 0,061 dB | 18,463 kHz | 0,805 dB | 4 |
| Hochpass 16 kHz, Q 0,71, 48 dB/Okt | 44,1 kHz | 0,054 dB | 18,463 kHz | 0,326 dB | 8 |
| Hochpass 16 kHz, Q 2, 12 dB/Okt | 44,1 kHz | 0,054 dB | 479 Hz | 1,251 dB | 2 |
| Hochpass 16 kHz, Q 0,71, 96 dB/Okt | 48,0 kHz | 0,054 dB | 19,7 kHz | 0,067 dB | 16 |
| Tiefpass 1 kHz, Q 0,71, 18 dB/Okt | 44,1 kHz | 0,049 dB | 19,806 kHz | 0,870 dB | 4 |
| Hochpass 16 kHz, Q 0,71, 36 dB/Okt | 44,1 kHz | 0,045 dB | 18,463 kHz | 0,256 dB | 6 |
| Hochpass 16 kHz, Q 2, 12 dB/Okt | 48,0 kHz | 0,045 dB | 448 Hz | 0,805 dB | 2 |
| Kerbe 20 kHz, Q 4 | 44,1 kHz | 0,038 dB | 19,123 kHz | 1,351 dB | 2 |

**Was das Ziel nicht erreicht:** Hochpässe mit der Eckfrequenz bei 16 und 20 kHz, vor allem bei 44,1 kHz (bis 0,23 dB bei 96 dB/Okt, 0,10 dB bei 48 kHz). Bei einem solchen Filter liegt alles Hörbare auf der steilen Flanke; der Entwurf setzt die Nullstellen bei 0 Hz fest und hat je Teilfilter nur eine freie Größe für den Hauptabschnitt, und die Fehler von acht Teilfiltern addieren sich. Ausweg, falls es je stört: für Pässe nahe Nyquist einen zweiten freien Koeffizienten zulassen (Nullstellen knapp neben 0 Hz statt genau dort) oder den Abgleich über die ganze Kaskade statt je Teilfilter rechnen. Ein Hochpass bei 16 kHz und mehr ist im Mix kein üblicher Fall; deshalb steht das unter „offen“ und ist nicht gebaut.

Der eine Shelf-Fall über 0,02 dB ist das Höhen-Shelf bei 20 kHz mit 96 dB/Okt bei 44,1 kHz (0,034 dB).

### Oberhalb der Abgleichgrenze

Der Entwurf gleicht den Betrag bis `min(30 kHz, 0,907 · fs/2)` ab: 20,0 kHz bei 44,1 kHz, 21,8 kHz bei 48 kHz, 30 kHz bei 96 kHz. Darüber, bis Nyquist, ist die Kurve frei. Größte Abweichung bis kurz vor Nyquist:

| Art | 44,1 kHz | 48 kHz | 96 kHz |
|---|---:|---:|---:|
| Glocke | 1,52 dB | 0,69 dB | 1,62 dB |
| Tiefen-Shelf | 0,45 dB | 0,32 dB | 0,70 dB |
| Höhen-Shelf | 0,39 dB | 0,29 dB | 1,44 dB |
| Hochpass | 0,90 dB | 0,57 dB | 1,38 dB |
| Tiefpass | 3,47 dB | 3,55 dB | 2,56 dB |
| Kerbe | 1,76 dB | 0,47 dB | 0,05 dB |
| Bandpass | 0,51 dB | 0,49 dB | 2,61 dB |
| Kippe | 0,17 dB | 0,17 dB | 1,44 dB |

Das lässt sich nicht beheben: Der Betragsgang jedes reellen digitalen Filters ist um Nyquist spiegelbildlich und hat dort die Steigung 0, das analoge Vorbild nicht. Bei 44,1 kHz betrifft es den Bereich über 20 kHz, bei 96 kHz den über 30 kHz. Die Oberfläche zeichnet das Soll; zwischen 20 und 22 kHz weicht das Gerät bei 44,1 kHz also um bis zu 1,5 dB von der gezeichneten Kurve ab (Tiefpass bis 3,5 dB, dort aber schon weit im Sperrbereich). Hörbar ist das nicht.

### Was der Korrekturabschnitt bringt

Je analogem Teilfilter rechnet der EQ einen Abschnitt zweiter Ordnung mit den Polen des Vorbilds (Impulsinvarianz) und, wenn dieser allein an den Stützstellen um mehr als 0,002 dB abweicht, einen zweiten Abschnitt mit zwei festen Polen bei z = −0,3 und z = −0,7. Ohne ihn erreicht ein Biquad nahe Nyquist grundsätzlich nur einige Zehntel dB. Bänder unter etwa 1 kHz kommen ohne Korrektur aus (bei 96 kHz unter etwa 3 kHz).

![Korrekturabschnitt](korrektur_44100.png)

### Alle Flanken

![Flanken](flanken.png)

### Phase

Der EQ ist minimalphasig wie das Vorbild. Die Phase folgt ihm, solange das Band weit unter Nyquist liegt; nahe Nyquist weicht sie ab, weil der Betrag oberhalb der Abgleichgrenze anders verläuft als beim Vorbild (dessen Kurve bis ins Unendliche weiterläuft). Größte Abweichung der Phase in Grad:

| Band | Abtastrate | bis 5 kHz | bis 10 kHz | bis 20 kHz |
|---|---:|---:|---:|---:|
| Glocke 1 kHz, +6 dB, Q 1 | 44,1 kHz | 0,33° | 0,69° | 1,53° |
| Glocke 10 kHz, +6 dB, Q 1 | 44,1 kHz | 2,33° | 4,92° | 12,43° |
| Höhen-Shelf 10 kHz, +6 dB, Q 0,71, 12 dB/Okt | 44,1 kHz | 2,42° | 5,04° | 11,81° |
| Hochpass 80 Hz, Q 0,71, 24 dB/Okt | 44,1 kHz | 0,10° | 0,21° | 0,46° |
| Glocke 1 kHz, +6 dB, Q 1 | 48,0 kHz | 0,28° | 0,58° | 1,28° |
| Glocke 10 kHz, +6 dB, Q 1 | 48,0 kHz | 2,05° | 4,33° | 10,36° |
| Höhen-Shelf 10 kHz, +6 dB, Q 0,71, 12 dB/Okt | 48,0 kHz | 2,03° | 4,25° | 9,67° |
| Hochpass 80 Hz, Q 0,71, 24 dB/Okt | 48,0 kHz | 0,08° | 0,17° | 0,38° |
| Glocke 1 kHz, +6 dB, Q 1 | 96,0 kHz | 0,07° | 0,14° | 0,29° |
| Glocke 10 kHz, +6 dB, Q 1 | 96,0 kHz | 0,65° | 1,29° | 2,70° |
| Höhen-Shelf 10 kHz, +6 dB, Q 0,71, 12 dB/Okt | 96,0 kHz | 0,51° | 1,00° | 2,08° |
| Hochpass 80 Hz, Q 0,71, 24 dB/Okt | 96,0 kHz | 0,02° | 0,04° | 0,09° |

Ein Band bei 10 kHz liegt bei 44,1 kHz an 20 kHz also 12° neben dem Vorbild, bei 96 kHz 2,7°. Wer die analoge Phase auch dort will, braucht eine Phasenkorrektur mit Latenz (bei FabFilter „Natural Phase“); das ist Ausbau für OSY-59.

## Durchlass und Latenz

100 000 Samples Rauschen (±0,9) je Kanal, Ausgang Bit für Bit mit dem Eingang verglichen:

| Fall | bitgleich | größte Abweichung |
|---|---|---|
| ohne Bänder, Ausgang 0 dB | ja | keine |
| sechs Bänder mit 0 dB Gain (Glocke, Shelf, Kippe; Stereo, Mitte, Links) | ja | keine |
| Bänder angelegt, aber ausgeschaltet | ja | keine |
| Gain-Skalierung 0 % | ja | keine |
| Glocke +9 dB nur auf der Mitte, Signal nur in der Seite | ja | keine |
| Glocke +9 dB nur links: rechter Kanal | ja | keine |

Ein Band mit 0 dB Gain (Glocke, Shelf, Kippe) rechnet gar nicht. Bänder auf Mitte oder Seite geben nur die Änderung zurück, die das Filter an ihrem Anteil macht; der andere Anteil bleibt bitgleich. Ein Band, das wirkt, läuft durch `f64` und zurück nach `f32`; das ändert nichts, solange kein Filter rechnet.

Gemeldete Latenz: 0 Samples. Die Impulsantwort einer Glocke hat ihren größten Wert im ersten Sample (Test `latenz_ist_null`).

## THD+N und Rauschen

Sinus durch den EQ, eingeschwungen, Grundton herausgerechnet, Rest gemessen. „Typisch“ sind acht Bänder: Hochpass 40 Hz 24 dB/Okt, Tiefen-Shelf 120 Hz +3 dB, Glocken bei 250 Hz (−4 dB), 800 Hz (+2,5 dB), 2,4 kHz (−3 dB), 5 kHz (+4 dB), Höhen-Shelf 9 kHz +5 dB, Tiefpass 18 kHz. Die letzte Spalte ist derselbe Sinus ohne EQ, also die Grenze der Messung durch `f32`.

| Einstellung | Abtastrate | Ton | Pegel | THD+N | THD+N des Eingangs (Messgrenze) |
|---|---:|---:|---:|---:|---:|
| typisch (8 Bänder) | 44,1 kHz | 1 kHz | −1 dBFS | −148,5 dB | −153,0 dB |
| typisch (8 Bänder) | 44,1 kHz | 1 kHz | −60 dBFS | −148,0 dB | −151,9 dB |
| typisch (8 Bänder) | 44,1 kHz | 50 Hz | −1 dBFS | −148,7 dB | −153,0 dB |
| typisch (8 Bänder) | 44,1 kHz | 50 Hz | −60 dBFS | −148,2 dB | −151,9 dB |
| typisch (8 Bänder) | 48,0 kHz | 1 kHz | −1 dBFS | −153,2 dB | −156,7 dB |
| typisch (8 Bänder) | 48,0 kHz | 1 kHz | −60 dBFS | −150,0 dB | −151,2 dB |
| typisch (8 Bänder) | 48,0 kHz | 50 Hz | −1 dBFS | −148,5 dB | −152,6 dB |
| typisch (8 Bänder) | 48,0 kHz | 50 Hz | −60 dBFS | −148,8 dB | −152,1 dB |
| typisch (8 Bänder) | 96,0 kHz | 1 kHz | −1 dBFS | −148,9 dB | −152,4 dB |
| typisch (8 Bänder) | 96,0 kHz | 1 kHz | −60 dBFS | −151,3 dB | −150,7 dB |
| typisch (8 Bänder) | 96,0 kHz | 50 Hz | −1 dBFS | −149,8 dB | −152,7 dB |
| typisch (8 Bänder) | 96,0 kHz | 50 Hz | −60 dBFS | −149,2 dB | −151,6 dB |
| Glocke 30 Hz +12 dB Q 10 und Glocke 45 Hz −9 dB Q 10 | 96,0 kHz | 30 Hz | −13 dBFS | −152,4 dB | −152,9 dB |
| Glocke 30 Hz +12 dB Q 10 und Glocke 45 Hz −9 dB Q 10 | 96,0 kHz | 30 Hz | −60 dBFS | −152,8 dB | −151,7 dB |
| Glocke 20 Hz +12 dB Q 30 und Glocke 30 Hz −9 dB Q 30 | 192,0 kHz | 20 Hz | −13 dBFS | −152,8 dB | −153,0 dB |
| Glocke 20 Hz +12 dB Q 30 und Glocke 30 Hz −9 dB Q 30 | 192,0 kHz | 20 Hz | −60 dBFS | −151,8 dB | −151,8 dB |
| Glocke 50 Hz +12 dB Q 40 und Glocke 75 Hz −9 dB Q 40 | 96,0 kHz | 50 Hz | −13 dBFS | −152,7 dB | −153,1 dB |
| Glocke 50 Hz +12 dB Q 40 und Glocke 75 Hz −9 dB Q 40 | 96,0 kHz | 50 Hz | −60 dBFS | −152,2 dB | −151,6 dB |

Der EQ fügt nichts Messbares hinzu. Der kritische Fall für Rundungsrauschen (tiefe Frequenz, hohe Güte, hohe Abtastrate) liegt ebenfalls an der Messgrenze, weil die Filter als Zustandsvariablenfilter in `f64` rechnen. Bei Stille am Eingang ist der Ausgang genau 0: Der EQ erzeugt kein Rauschen und keinen Gleichanteil.

## Parameterfahrten und Umbau

Ton von −20 dBFS, die Einstellung ändert sich vor jedem Block über `Geteilt::abgleichen`, wie in der Engine. Das Maß ist die Energie außerhalb von Ton ± 300 Hz, bezogen auf die ganze Energie. Die Fahrt selbst moduliert den Ton langsam (Seitenbänder nah am Ton); was weiter weg liegt, wäre Zipper.

| Fahrt | Block | Energie außerhalb Ton ± 300 Hz | größter Sprung von Sample zu Sample |
|---|---:|---:|---:|
| Gain einer Glocke (1 kHz, Q 2) von −12 auf +12 dB und zurück in 1,4 s | 64 | −105,2 dB | 0,0492 |
| Frequenz einer Glocke (+12 dB, Q 4) von 250 Hz auf 4 kHz in 1,4 s, über den Ton hinweg | 64 | −145,1 dB | 0,0520 |
| Q einer Glocke (1,5 kHz, +12 dB) von 0,3 auf 18 in 1,4 s | 64 | −125,8 dB | 0,0470 |
| Gain eines Höhen-Shelfs (9 kHz) von −12 auf +12 dB in 1,4 s, Ton 12 kHz | 64 | −111,1 dB | 0,3763 |
| Ausgang von −18 auf +6 dB und Skalierung von 0 auf 200 % in 1,4 s | 64 | −149,6 dB | 0,1924 |
| Sprünge: Gain 0/+18/−18/+6 dB, Frequenz 200/800/100/200 Hz, Ausgang 0/−12/0/+6 dB alle 160 ms, Ton 200 Hz | 64 | −64,0 dB | 0,0261 |
| Gain einer Glocke (1 kHz, Q 2) von −12 auf +12 dB und zurück in 1,4 s | 512 | −90,2 dB | 0,0500 |
| Frequenz einer Glocke (+12 dB, Q 4) von 250 Hz auf 4 kHz in 1,4 s, über den Ton hinweg | 512 | −145,1 dB | 0,0520 |
| Q einer Glocke (1,5 kHz, +12 dB) von 0,3 auf 18 in 1,4 s | 512 | −125,8 dB | 0,0470 |
| Gain eines Höhen-Shelfs (9 kHz) von −12 auf +12 dB in 1,4 s, Ton 12 kHz | 512 | −111,0 dB | 0,3763 |
| Ausgang von −18 auf +6 dB und Skalierung von 0 auf 200 % in 1,4 s | 512 | −149,6 dB | 0,1924 |
| Sprünge: Gain 0/+18/−18/+6 dB, Frequenz 200/800/100/200 Hz, Ausgang 0/−12/0/+6 dB alle 160 ms, Ton 200 Hz | 512 | −64,0 dB | 0,0261 |

Messgrenze (derselbe Ton ohne Fahrt): −151,9 dB.

![Spektrum während der Fahrt](fahrten_spektrum.png)

Einordnung:

- Der EQ gleitet in 20 ms zu jedem neuen Wert und rechnet seine Koeffizienten alle 16 Samples neu, dazwischen gleiten sie linear von Sample zu Sample. Stufen im Abstand der Blöcke entstehen nicht.
- Bei der Gain-Fahrt mit Blöcken von 512 Samples (−90 dB) bekommt der EQ nur alle 10,7 ms einen neuen Wert. Die Folge sind Seitenbänder im Abstand von 94 Hz, weil die Fahrt dann aus kurzen Geradenstücken besteht. Mit zeitgenauer Automation (`Instanz::parameter_normiert` an der richtigen Stelle im Block) oder kleineren Blöcken verschwindet das.
- Die Zeile „Sprünge“ (−64 dB) ist kein Zipper: Dort springen Gain, Frequenz und Ausgang alle 160 ms hart, und der EQ fährt in 20 ms hinterher. Eine so schnelle Änderung hat von sich aus ein breites Spektrum. Entscheidend ist dort der größte Sprung von Sample zu Sample: 0,026, das ist die steilste Stelle des Tons selbst; es knackt nicht.

Umbau (Ton 100 Hz; alle 107 ms: Band aus, an, Art Tiefen-Shelf, Flanke 48 dB/Okt, Kanal Mitte, Art Hochpass, zurück zur Glocke): größter Sprung 0,0104 (steilste Stelle des Tons selbst: 0,0104), Energie über 1,5 kHz −76,0 dB (vor ge-17: −75,3 dB).

Band an oder aus, anlegen oder löschen: Das Band blendet in 5 ms ein bzw. aus. Wechseln Art, Flanke oder Kanal, überblendet es seit dem 1.12. vom alten auf das neue Filter (nächster Abschnitt); vorher blendete es in 5 ms aus, wurde neu aufgesetzt und blendete in 5 ms wieder ein.

### Umbau eines Bands: überblenden statt aus- und einblenden (ge-17)

Stevens Antwort vom 1.12.2026: Wechselt die Art oder die Flanke eines Bands, laufen altes und neues Filter 10 ms parallel und werden überblendet, ohne Lücke. Gebaut in `eq/band.rs` (`Band::umbauen`, `gewicht`, `UEBERBLENDE_S`); der Kanalweg geht denselben Weg.

Gemessen am Gerät: Das Band ist eingeschwungen, bei 0 ms stellt die Steuerung um (über `Geteilt::abgleichen`, wie die Oberfläche). Aufgetragen ist der Pegel des Ausgangs gegen den Eingang (Ton: Effektivwert über je eine Periode; Rauschen: mittlere Leistung über 96 Läufe in Fenstern von 0,5 ms). „Vorher“ ist mit dem Stand vor der Änderung (Commit e72f771) erzeugt und liegt als `umbau_vorher.json` bei, „nachher“ ist `umbau.json`.

![Umbau vorher und nachher](umbau.png)

| Fall | Pegel alt → neu | Einbruch vorher | nachher | Überhöhung vorher | nachher |
|---|---:|---:|---:|---:|---:|
| Art: Glocke 1 kHz, +12 dB → Höhen-Shelf 1 kHz, +12 dB; Ton 1 kHz | 12,0 → 6,0 dB | −5,94 dB | −0,01 dB | 0,00 dB | 0,00 dB |
| Flanke: Tiefpass 1 kHz, 24 → 48 dB/Okt; weißes Rauschen | −13,6 → −13,8 dB | −1,51 dB | −2,52 dB | 13,46 dB | 0,81 dB |
| Art: Tiefen-Shelf 200 Hz, +12 dB → Glocke 200 Hz, +12 dB; rosa Rauschen | 8,9 → 3,9 dB | −4,02 dB | −1,18 dB | 0,29 dB | 0,44 dB |
| Dynamische Glocke 1 kHz, −12 dB voll angesprochen, Kanal Stereo → Mitte; Ton 1 kHz | −12,0 → −12,0 dB | 0,00 dB | 0,00 dB | 11,99 dB | 0,01 dB |
| Ungünstigster Fall: Tiefpass 1 kHz, 24 → 48 dB/Okt; Ton genau auf der Eckfrequenz | −3,0 → −3,0 dB | −15,67 dB | −17,64 dB | 2,42 dB | 0,00 dB |
| Hochpass 40 Hz, 48 → 96 dB/Okt; Ton 20 Hz (unter der Eckfrequenz), Umbau im Scheitel | −48,1 → −96,3 dB | 0,00 dB | 0,00 dB | 49,32 dB | 39,12 dB |

Einbruch: tiefster Pegel in den 30 ms nach dem Umbau unter dem kleineren der beiden eingeschwungenen Pegel. Überhöhung: höchster Pegel über dem größeren. Bei den Rauschfällen streut das Maß auch im Mittel über 96 Läufe um etwa ±1 dB.

Was sich geändert hat:

- **Der Pegeleinbruch ist weg.** Früher wirkte das Band in der Mitte des Umbaus gar nicht: Ein angehobener Ton fiel auf 0 dB, hinter einem Tiefpass kam das ganze Rauschen durch (+13,5 dB), unter einem Hochpass der volle Bass. Jetzt wirkt immer eines der beiden Filter oder ihre Mischung.
- **Keine Sprungstelle.** Der größte Schritt von Sample zu Sample ist beim Umbau so groß wie im eingeschwungenen Ton (Verhältnis 1,00). Die Gewichte der Blende verlaufen weich (`3u² − 2u³`), die Hüllkurve hat keinen Knick.
- **Dynamische Bänder** behalten ihren Versatz. Früher setzte der Umbau Detektor und Regelung zurück; ein voll angesprochenes Band sprang auf 0 dB und regelte über die Attack- und Release-Zeit wieder ein (im Bild rechts in der Mitte: +12 dB, die noch nach 40 ms nicht abgeklungen sind).
- **Zweiter Umbau während der Blende:** wartet, bis sie fertig ist, und beginnt dann vom gerade erreichten Filter aus. Es rechnen nie mehr als zwei Filter je Band.

Was bleibt (ehrlich gemessen):

- **Gegenphase.** Die Blende mischt zwei minimalphasige Filter. Wo ihre Phasen weit auseinanderliegen, fehlt in der Mitte der Blende kurz Pegel: am stärksten bei einem großen Wechsel der Flanke für einen Ton genau auf der Eckfrequenz (Tiefpass 24 → 48 dB/Okt: 180° Unterschied, der Ton fällt für etwa 3 ms um bis zu 17,6 dB). Das war mit dem alten Weg nicht besser (15,7 dB, dazu +2,4 dB Überhöhung), weil auch dort ein gefilterter gegen einen ungefilterten Anteil geblendet wurde. Auf Rauschen sind es im Mittel 2,5 dB für wenige Millisekunden. Wechselt nur die Art bei ähnlicher Phase, tritt es nicht auf (erste Zeile).
- **Einschwingen tiefer, steiler Filter.** Das neue Filter beginnt mit leerem Zustand. Ein Hochpass bei 40 Hz mit 96 dB/Okt braucht länger als die 10 ms der Blende, um einzuschwingen; liegt darunter ein kräftiger Ton, bleibt ein Stoß (letzte Zeile: Spitze −12 dB gegen den Eingang statt früher −1,8 dB, im Bild unten rechts). Das ginge nur mit einem Vorlauf aus gespeichertem Signal weg (nicht gebaut: kostet Speicher je Band und eine Rechenspitze beim Umbau).

**Start des neuen Filters, begründet.** Verglichen an den Bausteinen: Das neue Filter beginnt (a) mit leerem Zustand und weicher Blende (gebaut), (b) vorgewärmt auf den Augenblickswert des Signals (`Kaskade::vorwaermen`), (c) mit leerem Zustand und gerader Blende. Größter Fehler gegen ein Filter, das schon immer mitgelaufen wäre, in dB bezogen auf die Spitze des Eingangs; die volle Tabelle steht in `tabellen.md`:

| Neues Filter | Signal | (a) von null, weiche Blende | (b) vorgewärmt | (c) von null, gerade Blende |
|---|---|---:|---:|---:|
| Hochpass 40 Hz, 96 dB/Okt | Ton 20 Hz | −12,1 dB | −31,2 dB | −12,1 dB |
| Hochpass 40 Hz, 96 dB/Okt | Ton 1 kHz | −53,4 dB | −12,5 dB | −51,3 dB |
| Hochpass 40 Hz, 96 dB/Okt | rosa Rauschen | −16,3 dB | −21,4 dB | −16,3 dB |
| Hochpass 40 Hz, 96 dB/Okt | weißes Rauschen | −31,1 dB | −24,7 dB | −32,1 dB |
| Tiefen-Shelf 80 Hz, +12 dB | Ton 1 kHz | −63,0 dB | −10,0 dB | −60,2 dB |
| Höhen-Shelf 1 kHz, +12 dB | Ton 1 kHz | −60,9 dB | −63,7 dB | −36,8 dB |
| Tiefpass 1 kHz, 48 dB/Okt | weißes Rauschen | −54,4 dB | −51,9 dB | −44,3 dB |

Vorwärmen auf den Augenblickswert hilft, wenn das Signal langsamer schwingt als das Filter (Ton 20 Hz unter einem Hochpass), macht aber bei jedem Ton über der Bandfrequenz einen Stoß von −10 bis −18 dB, wo der Start von null bei −46 bis −63 dB liegt. Ein Stoß auf einem sauberen Ton im Durchlassbereich ist der schlimmere Fehler, deshalb startet das Filter von null. Die weiche Blende ist bei schnellen Filtern 10 bis 25 dB besser als die gerade, weil das neue Filter in der ersten Millisekunde fast kein Gewicht hat.

**Ohne Umbau unverändert.** Fahrten von Gain, Frequenz, Q, Dynamik, Ausgang und Skalierung, An und Aus, Anlegen und Löschen rechnen Bit für Bit wie vorher (Prüfsumme über 96 000 Samples mit acht Bändern, mit dem alten Stand erzeugt; Test `fahrten_ohne_umbau_rechnen_bitgleich_wie_vor_ge17`). Die übrigen Messungen dieses Berichts sind mit dem neuen Stand nachgerechnet: Frequenzgänge, Durchlass, THD+N und Dynamik sind Zahl für Zahl gleich geblieben, die Rechenzeit im Rahmen der Streuung auch (8 Glocken ruhend 58,1 statt 58,3 ns, 24 Bänder mit 96 dB/Okt 905 statt 915 ns je Sample bei 48 kHz); geändert hat sich nur die Umbau-Zeile oben.

## Stille und Denormale

typisch (8 Bänder), dazu eine dynamische Glocke und eine Glocke 30 Hz +12 dB Q 10; 2 s Rauschen, dann 40 s Stille.

|  | mit Schutz (FTZ/DAZ) | ohne Schutz |
|---|---:|---:|
| Ausgang genau 0 nach | 13,67 s | 13,67 s |
| Rechenzeit mit Signal | 151,5 ns je Sample | 150,2 ns je Sample |
| Rechenzeit in der Stille, höchster Sekundenwert | 145,4 ns je Sample | 151,1 ns je Sample |
| Rechenzeit in der Stille, letzte Sekunde | 79,9 ns je Sample | 80,7 ns je Sample |

Die Filter setzen Zustände unter −600 dBFS selbst auf 0 (geprüft alle 64 Samples). Dadurch klingt der EQ in endlicher Zeit auf genau 0 aus und rechnet nie mit denormalen Zahlen, auch wenn der Aufrufer FTZ/DAZ nicht gesetzt hat. Ohne diese Vorkehrung stieg die Rechenzeit in der Stille ohne FTZ/DAZ in einer früheren Fassung auf das 35-Fache (4,8 µs je Sample). Die 13,7 s kommen von der Glocke bei 30 Hz mit Q 10 und +12 dB; ihr Pol hat die Güte 20 und klingt entsprechend lang aus. In der Stille rechnen die Bänder weiter (rund 80 ns je Sample); ein Schlafmodus bei Stille ist nicht gebaut.

## Dynamische Bänder

Statische Kennlinie: Glocke bei 1 kHz, Sinus bei 1 kHz, Pegel in Schritten von 2 dB, je 0,6 s, gemessen wird der Gain des Bands bei seiner Frequenz. Die Linie ist die Formel (`eq::dynamik::kennlinie_db`), die Punkte sind gemessen.

![Kennlinie](dynamik_kennlinie.png)

| Dynamik | Gain | größte Abweichung der gemessenen Kennlinie von der Formel |
|---:|---:|---:|
| −6 dB | 0 dB | 0,000 dB |
| 9 dB | 0 dB | 0,000 dB |
| −12 dB | 4 dB | 0,000 dB |
| −24 dB | 0 dB | 0,000 dB |

Ansprechen und Rücklauf: Ton von 0 dBFS an, nach 1,2 s aus. Aufgezeichnet ist `Anzeige::band_dyn_db`.

![Zeiten](dynamik_zeiten.png)

| Attack eingestellt | gemessen (63 %) | Release eingestellt | gemessen (63 %) |
|---:|---:|---:|---:|
| 5 ms | 5,3 ms | 50 ms | 58,0 ms |
| 20 ms | 20,3 ms | 150 ms | 158,0 ms |
| 100 ms | 100,3 ms | 400 ms | 408,0 ms |

Attack und Release sind Zeitkonstanten (63 % des Wegs). Der Rücklauf dauert 8 ms länger als eingestellt, weil der Pegel im Detektor erst abklingen muss (Bandpass und Pegelglättung), bevor der Versatz zurückläuft.

Sidechain:

| Fall (Glocke 1 kHz, Dynamik −9 dB, Schwelle −30 dBFS) | Gain bei 1 kHz | Anzeige |
|---|---:|---:|
| Quelle Sidechain: eigenes Signal −50 dBFS, Sidechain 1 kHz −6 dBFS (im Band) | −9,00 dB | −9,00 dB |
| Quelle Sidechain: eigenes Signal −50 dBFS, Sidechain 60 Hz −6 dBFS (außerhalb des Bands) | 0,00 dB | 0,00 dB |
| Quelle Sidechain: eigenes Signal −6 dBFS, Sidechain 1 kHz −60 dBFS | 0,00 dB | 0,00 dB |
| Quelle Sidechain, aber keine angeschlossen: eigenes Signal −6 dBFS | −9,00 dB | −9,00 dB |
| Quelle eigenes Signal: eigenes Signal −50 dBFS, Sidechain 1 kHz 0 dBFS | 0,00 dB | 0,00 dB |

Sauberkeit der Regelung:

| Fall | THD+N bzw. Seitenband |
|---|---:|
| Glocke 1000 Hz, Dynamik −12 dB, Dauerton −24 dBFS (halber Versatz), Attack 20 ms, Release 150 ms | −145,4 dB |
| Glocke 1000 Hz, Dynamik −12 dB, Dauerton −24 dBFS (halber Versatz), Attack 0,1 ms, Release 5 ms | −145,4 dB |
| Glocke 100 Hz, Dynamik −12 dB, Dauerton −24 dBFS (halber Versatz), Attack 20 ms, Release 150 ms | −146,2 dB |
| Glocke 5000 Hz, Dynamik −12 dB, Dauerton −24 dBFS (halber Versatz), Attack 5 ms, Release 50 ms | −146,7 dB |
| zwei Töne 980 und 1020 Hz je −30 dBFS (Schwebung 40 Hz) in einer Glocke 1 kHz, Dynamik −12 dB, Attack 20 ms, Release 150 ms: Seitenband bei 1060 Hz gegenüber dem Ton | −39,2 dB |
| zwei Töne 980 und 1020 Hz je −30 dBFS (Schwebung 40 Hz) in einer Glocke 1 kHz, Dynamik −12 dB, Attack 1 ms, Release 20 ms: Seitenband bei 1060 Hz gegenüber dem Ton | −21,8 dB |

Bei einem einzelnen Ton im Band ist die Regelung frei von Welligkeit, auch mit 0,1 ms Attack: Der Detektor bildet die Hüllkurve aus dem Bandpass und seinen beiden um 90° gedrehten Ausgängen. Bei zwei Tönen im Band schwankt die Hüllkurve wirklich (Schwebung), das Band folgt ihr, und es entstehen Seitenbänder im Abstand der Schwebung. Das ist das Wesen jeder Regelung mit kurzen Zeiten und kein Fehler; längere Zeiten verkleinern es (−39 statt −22 dB).

Detektor, Kennlinie, Zeiten und die automatische Schwelle sind eigener Entwurf, weil FabFilter dazu nichts veröffentlicht. Die Annahmen stehen in `crates/osynth-geraete/src/eq/dynamik.rs` und im Abschlussbericht.

### Automatische Schwelle (ge-16)

Stevens Antwort vom 1.12.2026: Die automatische Schwelle liegt einige dB unter dem Durchschnittspegel im Band, damit das Band schon bei gleichmäßigem Material arbeitet. Vorher lag sie auf dem Durchschnitt selbst. Der Abstand ist die Konstante `AUTO_SCHWELLE_ABSTAND_DB` in `eq/dynamik.rs`, **Startwert 6 dB, nach Gehör zu stimmen** (FabFilter veröffentlicht sein Verfahren nicht; der Wert ist eine Annahme, hergeleitet aus der eigenen Kennlinie).

Gemessen ist, wie viel der eingestellten Dynamik im Mittel wirkt, wenn die Schwelle 0 bis 12 dB unter dem Durchschnitt liegt. Gerechnet mit dem Detektor des Geräts (`eq::dynamik::Dynamik`), Dynamik −6 dB, Attack 20 ms, Release 150 ms (Werk), 12 s je Punkt nach 4 s Lernen. Die Fläche zeigt, zwischen welchen Werten das Band 80 % der Zeit pendelt.

![Automatische Schwelle](auto_schwelle.png)

| Material (Glocke 1 kHz, Q 1) | 0 dB (bisher) | 3 dB | 4,5 dB | **6 dB** | 7,5 dB | 9 dB | 12 dB |
|---|---:|---:|---:|---:|---:|---:|---:|
| ausgehaltener Ton | 6 % | 25 % | 38 % | **50 %** | 62 % | 75 % | 94 % |
| rosa Rauschen, Mittel | 14 % | 35 % | 47 % | **59 %** | 71 % | 82 % | 95 % |
| rosa Rauschen, schwillt um ±6 dB: Mittel | 20 % | 36 % | 45 % | **54 %** | 63 % | 71 % | 84 % |
| … 10 % bis 90 % der Zeit | 6 bis 36 % | 13 bis 60 % | 19 bis 72 % | **25 bis 82 %** | 33 bis 90 % | 41 bis 96 % | 60 bis 100 % |
| … Zeit am oberen Anschlag (über 90 %) | 0 % | 0 % | 0 % | **0 %** | 11 % | 29 % | 48 % |
| … Zeit fast ohne Wirkung (unter 10 %) | 28 % | 0 % | 0 % | **0 %** | 0 % | 0 % | 0 % |

Über die anderen Bänder (Glocke 100 Hz, Glocke 4 kHz mit Q 4, Tiefen-Shelf 150 Hz, Höhen-Shelf 4 kHz) liegt rosa Rauschen bei 6 dB zwischen 53 und 60 %; alle Zahlen stehen in `tabellen.md` und `auto_schwelle.json`.

Herleitung des Werts:

1. **Kennlinie.** Die volle Dynamik liegt 12 dB über der Schwelle an (`SPANNE_MIN_DB`), mit einem Knie von 6 dB an beiden Enden; dazwischen wächst der Anteil gerade. Ein ausgehaltener Ton liegt genau auf seinem Durchschnitt, sein Anteil ist deshalb Abstand / 12 dB: 25 % bei 3 dB, 50 % bei 6 dB, 75 % bei 9 dB.
2. **Detektor.** Er misst die Leistung im Band, geglättet über anderthalb Perioden der Bandfrequenz, also einen kurzen Effektivwert, keine Spitze. Die Schwelle bezieht sich auf das eigene Langzeitmittel dieses Werts. Der Scheitelfaktor des Materials kürzt sich damit heraus; es zählt nur, wie stark der Pegel im Band schwankt. Rauschen schwankt, und weil das Band schneller anspricht (20 ms), als es zurückläuft (150 ms), liegt sein Mittel 3 bis 9 Punkte über dem des Tons.
3. **Wahl.** Mit 6 dB liegt gleichmäßiges Material in der Mitte der Spanne: spürbar bearbeitet (halbe Dynamik), aber nicht voll. Nach oben und unten bleibt gleich viel Weg: 6 dB über dem Durchschnitt greift das Band voll (94 %), 6 dB darunter kaum noch (6 %). Material, das um ±6 dB an- und abschwillt, nutzt 25 bis 82 % und steht nie am Anschlag. Bei 3 dB wirkt auf einen gleichmäßigen Ton nur ein Viertel (bei −6 dB Dynamik sind das 1,5 dB, kaum hörbar). Ab 7,5 dB steht bewegtes Material einen merklichen Teil der Zeit am oberen Anschlag (11 %, bei 9 dB 29 %); das Band wird dann zum beinahe festen EQ.
4. **Große Dynamik.** Über 12 dB Dynamik wächst die Spanne mit (höchstens 1 dB Versatz je dB Pegel). Gleichmäßiges Material bekommt dann 6 dB Versatz: bei −18 dB Dynamik ein Drittel (Ton 33 %, rosa Rauschen 39 %).

Gegenprobe am Gerät mit dem eingebauten Wert (Glocke 1 kHz, Dynamik −6 dB, Schwelle automatisch): ausgehaltener Ton 50,0 % (Ausgang −3,00 dB), rosa Rauschen 58,9 %.

Die Oberfläche zeigt die automatische Schwelle nicht als Zahl oder Linie: Der Regler „Schwelle“ zeigt „Auto“, sichtbar ist der Versatz des Bands (`Anzeige::band_dyn_db`, der helle Punkt am Band). Der kommt aus der DSP und enthält den neuen Abstand; der Test prüft, dass Anzeige und gemessener Ausgang übereinstimmen.

## Rechenzeit

Beste von fünf Messungen, Stereo, Blöcke von 256 Samples, Rauschen als Signal. Die Maschine war während der Messung von anderen Aufträgen belastet; die Werte schwanken zwischen Läufen um einige Prozent.

| Fall | Abtastrate | Abschnitte 2. Ordnung | ns je Sample (Stereo) | Anteil eines Kerns |
|---|---:|---:|---:|---:|
| ohne Bänder | 48 kHz | 0 | 3,3 | 0,02 % |
| 24 Bänder angelegt, alle ausgeschaltet | 48 kHz | 0 | 3,3 | 0,02 % |
| 8 Glocken (60 Hz … 12 kHz), ruhend | 48 kHz | 12 | 58,3 | 0,28 % |
| 8 Glocken, Gain und Frequenz aller Bänder fahren in jedem Block | 48 kHz | 12 | 426,1 | 2,04 % |
| typisch (Hochpass, Shelves, 4 Glocken, Tiefpass) | 48 kHz | 13 | 61,5 | 0,29 % |
| 24 Bänder mit 96 dB/Okt (Hoch-, Tiefpass, Shelves) | 48 kHz | 251 | 914,7 | 4,39 % |
| 24 dynamische Glocken auf Rauschen | 48 kHz | 33 | 446,6 | 2,14 % |
| ohne Bänder | 96 kHz | 0 | 3,3 | 0,03 % |
| 24 Bänder angelegt, alle ausgeschaltet | 96 kHz | 0 | 3,3 | 0,03 % |
| 8 Glocken (60 Hz … 12 kHz), ruhend | 96 kHz | 11 | 53,4 | 0,51 % |
| 8 Glocken, Gain und Frequenz aller Bänder fahren in jedem Block | 96 kHz | 11 | 320,8 | 3,08 % |
| typisch (Hochpass, Shelves, 4 Glocken, Tiefpass) | 96 kHz | 11 | 53,7 | 0,52 % |
| 24 Bänder mit 96 dB/Okt (Hoch-, Tiefpass, Shelves) | 96 kHz | 215 | 782,7 | 7,51 % |
| 24 dynamische Glocken auf Rauschen | 96 kHz | 28 | 425,9 | 4,09 % |

| Entwurf (Neuberechnung der Koeffizienten) | Zeit |
|---|---:|
| Glocke 200 Hz (ein Abschnitt) | 281 ns |
| Glocke 8 kHz (mit Korrektur) | 897 ns |
| Höhen-Shelf 8 kHz 96 dB/Okt (16 Abschnitte) | 6521 ns |

- Ein Abschnitt zweiter Ordnung kostet rund 3,6 ns je Stereo-Sample.
- Bänder, die nicht angelegt oder ausgeschaltet sind, kosten nichts (die 3,3 ns sind die Pegelmessung der `Instanz`).
- Fährt ein Parameter, entwirft das Band alle 16 Samples neu. Das kostet für ein Band mit Korrekturabschnitt rund 0,9 µs je Entwurf, also etwa 56 ns je Sample, solange die Fahrt dauert.
- 24 dynamische Glocken auf Rauschen (alle regeln ständig): 447 ns je Sample, 2,1 % eines Kerns bei 48 kHz.

## Welche Tests die Eigenschaften sichern

`cargo test -p osynth-geraete` (Stand 1.12. nach ge-16 und ge-17: 78 Unit-Tests und 58 Tests in den Testdateien, im Debug-Bau rund 150 s).

| Eigenschaft | Test | Grenzwert |
|---|---|---|
| Glocke und Shelf treffen das Soll bis 20 kHz, bei 44,1/48/96 kHz, Band bis 20 kHz | `tests/eq_kurven.rs::glocke_und_shelf_treffen_das_soll_auf_ein_zwanzigstel_db` | 0,05 dB |
| Pässe, Kippe, Bandpass, alle Flanken | `eq_kurven::paesse_kippe_bandpass_und_alle_flanken` | 0,15 dB bzw. 0,1 dB |
| Kerbe löscht ihre Frequenz | `eq_kurven::kerbe_loescht_ihre_frequenz` | unter −90 dB |
| viele Bänder, Skalierung, Ausgang, Band aus | `eq_kurven::viele_baender_skalierung_und_ausgang` | 0,05 dB |
| Links, Rechts, Mitte, Seite | `eq_kurven::kanal_links_rechts_mitte_seite` | 0,01 dB, anderer Anteil bitgleich |
| Durchlass bitgleich | `eq_kurven::durchlass_ist_bitgleich` | bitgleich |
| Latenz 0 | `eq_kurven::latenz_ist_null` | 0 |
| Phase folgt dem Vorbild unter fs/4 | `eq_kurven::phase_ist_minimalphasig_wie_das_vorbild` | 2° |
| Fahrten ohne Zipper | `tests/eq_fahrten.rs::gain_frequenz_und_q_fahren_ohne_zipper` | −100 dB |
| Reglersprünge und Umbau knacken nicht | `eq_fahrten::spruenge_der_regler_knacken_nicht`, `umbau_blendet_ohne_knacken` | Sprung kaum größer als der Ton selbst |
| Ergebnis hängt nicht von der Blockgröße ab | `eq_fahrten::blockgroesse_aendert_das_ergebnis_nicht` | bitgleich bei 1, 7, 16, 64, 100, 333, 512 |
| `einrasten` und Automation | `eq_fahrten::einrasten_setzt_alles_sofort_und_die_automation_greift` | 0,01 dB |
| Kennlinie, Zeiten, Sidechain, Shelf, Kanalwege | `tests/eq_dynamik.rs` | 0,1 dB, Zeiten ±25 % |
| Automatische Schwelle: gleichmäßiges Material spürbar, nicht voll (ge-16) | `eq_dynamik::auto_schwelle_bearbeitet_gleichmaessiges_material_zur_haelfte`, `automatische_schwelle_gewoehnt_sich_an_einen_neuen_pegel`, `eq::dynamik::tests::automatische_schwelle_liegt_unter_dem_mittleren_pegel` | Abstand 3 bis 9 dB; Ton 40 bis 60 % der Dynamik; rosa Rauschen im Mittel 35 bis 65 %, unter 10 % der Zeit am Anschlag; 10 dB lauter über 90 %, 10 dB leiser unter 10 % |
| Umbau ohne Pegeleinbruch (ge-17) | `tests/eq_umbau.rs::wechsel_der_art_ohne_pegeleinbruch`, `wechsel_der_art_am_rauschen_ohne_einbruch` | Ton: nie mehr als 0,3 dB unter dem kleineren Pegel; Rauschen 2,5 dB |
| Umbau lässt nichts durch (ge-17) | `eq_umbau::wechsel_der_flanke_laesst_nichts_durch` | höchstens 1,5 dB über dem Pegel vorher (vorher 13 dB) |
| Kanalwechsel überblendet beide Kanäle | `eq_umbau::kanalwechsel_ueberblendet_beide_kanaele` | Stereo → Mitte: durchgehend +12 dB ± 0,2 dB |
| dynamisches Band behält seinen Versatz | `eq_umbau::dynamisches_band_behaelt_seinen_versatz` | Versatz bleibt unter −11,5 dB von −12 dB, auch mit Sidechain |
| zweiter Umbau während der Blende, Umbau beim Ausblenden | `eq_umbau::zweiter_umbau_waehrend_der_ueberblendung_bleibt_sauber`, `umbau_waehrend_das_band_ausblendet_und_wieder_an`, `eq::band::tests::umbau_rechnet_mit_zwei_filtern_nur_waehrend_der_ueberblendung` | Sprung höchstens 1,05 des Tons, Pegel zwischen den beteiligten Filtern, nie mehr als zwei Filter, nach 2 · 10 ms am Ziel |
| ohne Umbau bitgleich wie vor ge-17 | `eq_umbau::fahrten_ohne_umbau_rechnen_bitgleich_wie_vor_ge17` | Prüfsumme gleich |
| Regelung ohne Seitenbänder beim Dauerton | `eq_dynamik::regelung_ist_sauber_ohne_seitenbaender` | −80 dB |
| kein Speicher im Audio-Weg | `tests/eq_echtzeit.rs` (24 Bänder, Fahrten, Umbau, Dynamik, Sidechain) | jede Reservierung bricht ab |
| THD+N | `tests/eq_qualitaet.rs::thd_n_liegt_an_der_grenze_der_schnittstelle` | −138 dB, tiefe Bänder −140 dB |
| Stille bleibt Stille, Ausklingen auf 0, ohne FTZ/DAZ keine denormalen Werte | `eq_qualitaet::stille_…`, `auch_ohne_denormal_schutz_…` | genau 0 |
| extreme Einstellungen bleiben endlich | `eq_qualitaet::extreme_einstellungen_bleiben_endlich` | endlich |
| Entwurf: jede Art gegen das Soll, Stabilität über 30 000 zufällige Vorgaben, Kehrwert, Kaskade rechnet den Entwurf | `bausteine::filter::tests` | 0,02 bis 0,3 dB, 1e-9 |
