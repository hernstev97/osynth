# Limiter (OSY-60, Unterpaket L): Abgleich mit FabFilter Pro-L 2

Stand: 02.12.2026, Branch `feat/osy-60-limiter-dsp`. Gemessen bei 48 kHz, Blöcke von 512 Samples.

Dieser Bericht fasst zusammen, wie nah der eigene Limiter (`eigen:limiter`) dem Vorbild kommt, wo
er bewusst oder notgedrungen abweicht, und was er kostet. Alle Zahlen stammen aus zwei Messreihen
des Messplatzes. Die vollständigen Tabellen stehen in [`tabellen.md`](tabellen.md) (T1 bis T9,
erste Reihe) und [`tabellen2.md`](tabellen2.md) (U1 bis U6, zweite Reihe); auf sie wird hier
verwiesen.

## 1. Kurzfassung

| Punkt | Vorbild | eigen |
|---|---|---|
| Deckel nach BS.1770-4 Anhang 2, alle Stile, alle Stufen der Überabtastung | −1,0000 bis −1,0050 dBTP, keine Überschreitung | −1,0000 dBTP, keine Überschreitung |
| Statische Kennlinie, größte Abweichung über 31 Pegel (T2) | Bezug | 0,024 bis 0,079 dB je Stil |
| Pegelminderung über die Zeit, RMS-Abweichung in der Grundeinstellung (T4) | Bezug | 0,14 dB (Klar) bis 0,90 dB (Laut) |
| Lautheit, Programm bei +10 dB (U2) | −12,94 bis −14,53 LUFS | −13,18 bis −13,92 LUFS |
| Latenz (T1) | 487 bis 3142 Samples, je nach Stil, Überabtastung und True Peak | 380 Samples, immer |
| Rechenzeit je Block, Werkseinstellung / 4× | 153 µs / 263 µs | 120 µs / 209 µs |
| Messläufe am Vorbild | zwei, je ein Prozessstart | |

Nicht nachgebaut sind drei Eigenheiten des Vorbilds (Abschnitt 12): die Überminderung hoher Töne
im Stil Aggressive, die Transientenbetonung im Stil Dynamic und der Stillstand der langsamen
Stufe bei Attack 2 s im Stil Transparent.

## 2. Verfahren

- Vorbild und eigener Limiter bekommen dieselbe Fallliste, dieselben Testsignale und dieselbe
  Auswertung. Die Listen erzeugen `tools/messplatz/reihe_l_limiter.py` (345 Fälle am Vorbild, 340
  am eigenen) und `tools/messplatz/reihe_l_limiter2.py` (125 Fälle).
- Erste Reihe: Latenz, Kennlinie, Sprung, Überschreitungen von 1 ms bis 3 s über Attack, Release
  und Lookahead, Obertöne, Deckel, Überabtastung, Dither, 1:1 und Differenz abhören.
- Zweite Reihe, mit den Messarten aus Paket M: `spitzen` (wahre Spitze nach Anhang 2 und mit
  genauer Interpolation), `lautheit`, `aliasprofil`, `zweiton`, `band` für Kopplung und Sidechain.
- Das Vorbild lief zweimal, jeweils als eine Messreihe mit `"halten": true` (2:13 und 5:40
  Minuten, 0 Fehler). Danach wurde nur noch gegen die gespeicherten Daten gearbeitet:
  `referenz/` und `referenz2/`. WAV-Rohdaten liegen nicht im Repo.
- Den eigenen Limiter misst `tools/messplatz/l_limiter_alles.sh` mit beiden Reihen neu und
  erzeugt alle Tabellen (4:30 Minuten, lädt kein fremdes Plugin).
- Wissen über das Vorbild stammt aus Handbuch, Testberichten und diesen Messungen. Keine
  Plugin-Datei wurde gelesen.

## 3. Aufbau des Rechenkerns

```
Eingang → DC-Filter → Verstärkung → [Überabtastung hoch] → Verzögerung → × g
        → [Überabtastung runter] → Wachstufe (zwei Durchgänge) → Deckel → Dither
        → 1:1 / Differenz → Ausgang
```

`g` ist das Minimum aus zwei Stufen, nie ihr Produkt (keine doppelte Minderung):

- **Transientenstufe** (bei der hohen Rate): hält den Deckel an jedem Sample, geglättet über die
  Vorausschau. Sie allein ist ein sauberer Vorausschau-Limiter.
- **Hüllstufe** (bei der Basisrate): bis zu drei Folger mit Attack, Halten und Release. Ihre
  Anteile und Zeiten je Stil sind an die gemessenen Verläufe des Vorbilds angepasst
  (`tools/messplatz/l_limiter_stile.py`, Ergebnis in `limiter/stil.rs`).
- **Wachstufe**: setzt den Deckel nach Anhang 2 durch, was auch immer davor passiert. Der erste
  Durchgang liest zusätzlich mit 32 Stützstellen (Abschnitt 6).

Vier Stile (Klar, Laut, Gruppe, Sanft) sind „klirrarm“: Bei tiefen Tönen füllt die Hüllkurve des
Tieftonanteils die Lücken zwischen den Halbwellen, die Minderung steht dann still statt der
Schwingung zu folgen. Die vier klassischen Stile (Transparent, Wuchtig, Druckvoll, Ausgewogen)
folgen der Spitze direkt und klirren im Bass wie das Vorbild.

## 4. Stile

| Vorbild → eigen | Kennlinie, größte Abw. | Minderung, RMS (Grund) | Release t63, Vorbild / eigen | Lautheit, Vorbild / eigen | Klirr 100 Hz, Vorbild / eigen |
|---|---:|---:|---|---|---|
| Transparent → Transparent | 0,024 dB | 0,31 dB | 107 / 120 ms | −13,02 / −13,18 LUFS | −21 / −18 dB |
| Punchy → Wuchtig | 0,053 dB | 0,37 dB | 256 / 322 ms | −13,18 / −13,37 LUFS | −26 / −22 dB |
| Dynamic → Druckvoll | 0,060 dB | 0,40 dB | 57 / 60 ms | −13,12 / −13,24 LUFS | −24 / −18 dB |
| Allround → Ausgewogen | 0,070 dB | 0,36 dB | 408 / 395 ms | −13,18 / −13,37 LUFS | −21 / −22 dB |
| Aggressive → Laut | 0,029 dB | 0,90 dB | 291 / 308 ms | −12,94 / −13,65 LUFS | −66 / −99 dB |
| Modern → Klar | 0,024 dB | 0,14 dB | 385 / 371 ms | −13,16 / −13,64 LUFS | −59 / −99 dB |
| Bus → Gruppe | 0,050 dB | 0,23 dB | 183 / 229 ms | −13,49 / −13,69 LUFS | −66 / −99 dB |
| Safe → Sanft | 0,079 dB | 0,66 dB | 343 / 367 ms | −14,53 / −13,92 LUFS | −120 / −99 dB |

Spalten: T2 (1 kHz, +12 dB, 31 Pegel von −30 bis 0 dBFS); T4 (alle Zeitpunkte von 2 ms bis 3 s
nach Überschreitungen von 1 ms bis 3 s, Attack 275 ms, Release 400 ms, Lookahead 0,18 ms); T3
(Sprung −24 → −2 → −24 dBFS); U2 (Programm 30 s, Verstärkung +10 dB); T5 (Eingang −6 dBFS).

Die Namen sind eigene. Die fünf alten Namen (Klar, Transparent, Druckvoll, Laut, Sanft) laden
unverändert; neu sind Wuchtig, Ausgewogen und Gruppe.

Über die Regler (T4, RMS-Abweichung der Minderung in dB):

- **Release** 0 ms bis 1,48 s: 0,04 bis 1,14 dB. Bei 10 s: bis 2,50 dB (Laut) und 1,76 dB
  (Gruppe), weil deren Release im Vorbild am oberen Ende nicht weiter wächst (t50 bei 10 s:
  1124 ms im Stil Aggressive).
- **Attack** 0 und 20 ms: 0,05 bis 0,70 dB. Bei 2 s: 2,86 dB (Druckvoll) und 1,76 dB
  (Transparent), siehe Abschnitt 12.
- **Lookahead** 0, 1 und 5 ms: 0,10 bis 0,89 dB.
- **Reglerwege** wie am Vorbild gemessen: Attack 10 s · n⁴, Release (19 · n)³ ms mit Ende bei
  10 s, Lookahead 0 bis 5 ms, Verstärkung 0 bis +30 dB, Deckel −30 bis 0 dB.

## 5. Obertöne und Aliasing

Eingeschwungen, 6 dB Begrenzung (T5):

- Klassische Stile im Bass: Das Muster stimmt (Klirr fällt mit der Frequenz, Transparent bei
  1 kHz −29 gegen −28 dB). Bei 50 und 100 Hz klirren Transparent, Wuchtig und Druckvoll 3 bis
  6 dB mehr als ihr Vorbild (Druckvoll −18 gegen −24 dB), Ausgewogen 1 dB weniger. Bei 2 kHz
  ist Transparent sauberer (−59 gegen −48 dB).
- Klirrarme Stile: von 30 Hz bis 10 kHz THD+N unter −93 dB (Test, 15 Frequenzen). Das Vorbild
  liegt bei 50 bis 100 Hz bei −59 dB (Modern) und −66 dB (Aggressive, Bus); nur Safe ist mit
  −120 dB sauberer als der eigene Stil Sanft (−99 dB).
- Zwei Töne 18 und 19 kHz, zusammen 12 dB über dem Deckel (U4): Produkt dritter Ordnung im Stil
  Klar −96 dB (Vorbild −108 dB), Laut −102 dB (Vorbild −16 dB), Gruppe −97 dB (Vorbild −45 dB).

Überabtastung (Aus, 2×, 4×, 8×, 16×, 32×; linearphasige Halbband-Kaskade, Sperrdämpfung 110 dB):

- Beim harten Abschneiden (Lookahead 0, Attack 10 s, True Peak aus; 5-kHz-Ton 12 dB über dem
  Deckel) sinkt das Aliasing unter 20 kHz je Stufe: −21,7, −36,0, −49,3, −59,8, −72,7,
  −89,5 dB (Test `ueberabtastung_senkt_das_aliasing`).
- Aliasing-Profil, größter Wert über alle Töne von 1 bis 10 kHz (U3): eigen −61 dB in jeder
  Stufe (Sanft −53 dB); Vorbild ohne Überabtastung −42 bis −66 dB je Stil, mit Überabtastung
  −45 dB. Bis 20 kHz: eigen −46 bis −61 dB, Vorbild −34 bis −54 dB ohne und −45 dB mit
  Überabtastung.
- Abweichung: Bei 1 kHz im Stil Transparent gewinnt das Vorbild mit der Überabtastung mehr
  (−82 bis −106 dB), der eigene bleibt bei −78 bis −81 dB (T7). Grund: Die Wachstufe arbeitet
  bei der Basisrate und gleicht dort aus, was Anhang 2 mehr liest als der Detektor der
  Hauptstufe.

## 6. Wahre Spitze

Maßstab ist BS.1770-4 Anhang 2. Daran gemessen (U1, T6):

- Programm 20 s, alle acht Stile, ohne und mit 4×; fs/4 bei 45°; Wechselfolge mit Phasensprung;
  Überabtastung 2× bis 32×; Lookahead 0; Verstärkung +24 dB; Dither: eigen überall −1,0000 dBTP
  oder darunter, 0 Stellen über dem Deckel. Vorbild −1,0000 bis −1,0050 dBTP, ebenfalls 0.
- Ton bei 11 999 Hz, Eingang 0 dBFS: eigen −1,000 dBTP, Vorbild −1,001 dBTP.
- Test `deckel_haelt_bei_jedem_stil_jeder_ueberabtastung_und_boshaften_signalen`: alle Stile,
  alle Stufen, True Peak an und aus, sechs boshafte Signale; größte wahre Spitze −0,00002 dB
  unter dem Deckel.

Gegen ein längeres Messfilter (Spalte „genau“ des Messplatzes) liest jedes Gerät mehr als nach
Anhang 2, weil zwölf Stützstellen breitbandige Signale nicht ganz sehen:

| Signal | Vorbild | eigen, klirrarme Stile | eigen, klassische Stile |
|---|---|---|---|
| Programm, ohne Überabtastung | +0,37 bis +0,48 dBTP (Safe −0,46) | −0,28 bis +0,01 dBTP | +0,59 bis +0,71 dBTP |
| Programm, 4× | −0,32 bis −0,78 dBTP | −0,62 bis −0,77 dBTP | −0,50 bis −0,58 dBTP |
| Wechselfolge | −0,42 bis −0,56 dBTP | −0,09 bis −0,17 dBTP | +0,005 dBTP |

Die Wachstufe liest im ersten Durchgang deshalb zusätzlich mit 32 Stützstellen. Ohne das lag
hart begrenztes weißes Rauschen 2,0 dB über dem Deckel, mit ihm 0,5 dB (Test). Die klassischen
Stile liegen bei Programm 0,2 bis 0,3 dB über dem Vorbild; wer das vermeiden will, schaltet 2×
ein.

True Peak aus (Sample-Deckel): Sample-Spitze −1,000 dBFS bei beiden. Die wahre Spitze darf dann
über dem Deckel liegen (11 999 Hz, Transparent: Vorbild +1,86 dBTP, eigen +0,85 dBTP).

## 7. Lautheit

Der Limiter misst selbst nach BS.1770-4 und EBU R 128: momentan (400 ms), Kurzzeit (3 s),
integriert mit beiden Toren, Lautheitsbereich, wahre Spitze. Die Messung rechnet mit Histogrammen
(1600 Klassen von 0,05 LU) und braucht im Audio-Thread keinen Speicher. Sie lässt sich
zurücksetzen und anhalten.

- Tests gegen die Prüfsignale aus EBU Tech 3341 (Fälle 1 bis 5, 9, 10, 12, 13, 15 bis 19) und
  Tech 3342 (Fälle 1 bis 4): alle innerhalb der dort genannten Toleranzen
  (`tests/limiter_lautheit.rs`, 7 Tests).
- Gegenprobe der Anzeige gegen den Messplatz an denselben Signalen (U2, unten): integriert
  höchstens 0,08 LU Unterschied, Höchstwert Kurzzeit 0,01 LU, Lautheitsbereich 0,03 LU, wahre
  Spitze gleich auf vier Stellen (bei Signalen unter dem Deckel liest die Anzeige 0,1 dB mehr,
  weil sie auf einem feineren Raster misst).
- Ziele als Modelldaten: −9 LUFS (CD), −14 (Streaming, Werkseinstellung), −23 (EBU R 128),
  −24 (ATSC A/85), eigener Wert; Skalen +9 und +18; Anzeige relativ oder absolut.
- Urteil des Messplatzes für −14 LUFS ± 1 LU bei −1 dBTP: alle acht eigenen Stile
  „eingehalten“. EBU und ATSC: gleich auf 0,01 LU (−23,04 und −24,04 LUFS bei beiden).

Lautheit bei gleicher Einstellung (U2): Die klassischen Stile sind 0,12 bis 0,19 LU leiser als
das Vorbild. Klar ist 0,48 LU leiser, Laut 0,71 LU, Gruppe 0,20 LU. Sanft ist 0,61 LU lauter als
Safe. Grund bei den klirrarmen Stilen: Sie halten die Minderung zwischen den Spitzen fest, damit
der Bass sauber bleibt; das Vorbild gibt dort schneller frei und klirrt dafür im Bass (−59 bis
−66 dB bei 100 Hz gegen −99 dB).

## 8. Kopplung, Sidechain, Abhören, Dither, DC-Filter

**Kopplung** getrennt für Transienten und Release (U5; Auslöser nur links, Messton auf beiden):

- 100 % / 100 %: beide Kanäle gleich (Klar −10,3 / −10,3 dB; Vorbild −14,9 / −10,0 dB).
- 0 % / 0 %: rechts bleibt bei 0,0 dB (beide).
- 100 % / 0 % im Stil Klar: rechts −9,0 dB im Stoß, danach 0,0 (Vorbild −8,4, danach 0,0).
- 50 % / 50 %: rechts −3,6 dB im Stoß, −5,0 dB im langen Ton (Vorbild −3,2 und −4,5).
- Klassische Stile übertragen bei Transienten die ganze Anforderung (Transparent 100 % / 0 %:
  rechts −10,3 dB, wie das Vorbild), klirrarme nur den Teil, den die langsame Stufe des anderen
  Kanals nicht trägt. So verhält sich das Vorbild.
- Abweichung: Im Stoß von 10 ms mindert Modern links um 14,9 dB, der eigene Stil um 10,3 dB
  (Abschnitt 12).

**Sidechain als Auslöser** (U6): Minderung im Stoß −10,0 dB bei beiden, 100 ms danach −8,0 gegen
−8,2 dB (Klar) und −4,5 gegen −4,3 dB (Transparent). Abweichung: 5 ms nach einem Stoß von 10 ms
hält Modern −9,3 dB, der eigene Stil −2,4 dB.

**1:1 Abhören** nimmt die Verstärkung am Ausgang wieder heraus, **Differenz abhören** gibt
Eingang minus Ausgang durch die Verstärkung (T9): 1:1 −12,01 dBFS über dem Deckel bei beiden;
Differenz −12,0 / −6,8 / −2,5 dBFS bei −6 / −3 / 0 dBFS Eingang, bei beiden gleich. Unter dem
Deckel ist die eigene Differenz still; das Vorbild lässt −66 bis −115 dBFS übrig. Die Latenz
ändert sich bei keinem von beiden.

**Dither** (T8): 16, 18, 20, 22 und 24 Bit; Formen Flach, Einfach, Optimiert, Gewichtet.
Rauschen bei Stille in LSB (RMS), Vorbild / eigen: 0,50 / 0,50, 0,75 / 0,75, 1,70 / 1,68,
4,16 / 4,16. Der Verlauf über die Frequenz stimmt auf etwa 0,5 dB. Alle Ausgänge liegen auf dem
Raster der Wortbreite, und der Deckel hält mit Dither (U1: −1,0009 bis −1,0230 dBTP).

**DC-Filter**: 1. Ordnung bei 1,46 Hz, wie in OSY-87 gemessen: −0,092 dB bei 10 Hz, −0,023 dB
bei 20 Hz, auf 0,004 dB genau (Test).

## 9. Latenz

Der Limiter meldet eine einzige Latenz, die nur von der Abtastrate abhängt. Kein Regler, kein
Stil, keine Stufe der Überabtastung, weder 1:1 noch Differenz noch Umgehen ändern sie (Test: ein
Impuls kommt in 27 Einstellungen nach genau 380 Samples an).

| Abtastrate | Samples | Zeit |
|---:|---:|---:|
| 44 100 Hz | 396 | 8,98 ms |
| 48 000 Hz | 380 | 7,92 ms |
| 88 200 Hz | 552 | 6,26 ms |
| 96 000 Hz | 588 | 6,12 ms |
| 176 400 Hz | 988 | 5,60 ms |
| 192 000 Hz | 1064 | 5,54 ms |

Zusammensetzung bei 48 kHz: 240 (größte Vorausschau, 5 ms) + 8 (Detektor) + 54 (Überabtastung,
auf die längste Stufe aufgefüllt) + 78 (Wachstufe).

Das Vorbild meldet je nach Stil, Überabtastung und True Peak 487 bis 3142 Samples (T1) und
ändert die Latenz beim Umschalten. Die feste Latenz ist eine bewusste Abweichung: Kein Griff an
einen Regler verschiebt die Spur oder löst eine neue Latenzkompensation aus.

## 10. Rechenzeit

Median je Block von 512 Samples bei 48 kHz (10,67 ms), Stereo, True Peak an, auf einem
Leistungskern des i7-13700F. Der Rechner war dabei durch andere Testläufe belastet.

| Überabtastung | Zeit | Anteil am Block | Vorbild |
|---|---:|---:|---:|
| Aus (Werkseinstellung, Stil Klar) | 120 µs | 1,1 % | 153 µs |
| 2× | 168 µs | 1,6 % | |
| 4× | 209 µs | 2,0 % | 263 µs |
| 8× | 278 µs | 2,6 % | |
| 16× | 413 µs | 3,9 % | |
| 32× | 688 µs | 6,5 % | |

Dazu: Stil Transparent ohne Überabtastung 107 µs; True Peak aus 76 µs. Der alte Limiter (fünf
Stile, eine Stufe) brauchte 62,5 µs.

Der größte Posten waren die vier Spitzendetektoren. Sie rechnen ihre Summen jetzt mit SSE2 oder
AVX und ohne den Verlauf je Sample zu verschieben (`limiter/spaltensumme.rs`); die Reihenfolge
der Additionen ist dieselbe wie zuvor, das Ergebnis auf jedem Rechner bitgleich (Test). Das
senkte die Werkseinstellung von 183 auf 120 µs.

## 11. Anzeige

Alle neuen Werte liegen in einem Typ, `osynth_geraete::limiter::LimiterAnzeige`, als ein Feld
`Anzeige::limiter`. Die alten Felder (`limiter_tp_db`, `limiter_lufs_kurz`, `limiter_verlauf`)
werden weiter gefüllt.

- **Verlauf** für die laufende Wellenform: 400 Punkte je Sekunde, 8192 Punkte (20,5 s), je
  Punkt Eingangsspitze, Ausgangsspitze, Pegelminderung in dB und die Lautheit momentan,
  Kurzzeit und integriert. Das reicht für alle Anzeigegeschwindigkeiten aus
  `docs/geraete-recherche/aussehen-limiter.md`, Abschnitt 5.
- **Pegel**: Spitze am Eingang und Ausgang je Kanal, wahre Spitze am Ausgang je Kanal,
  Pegelminderung je Kanal, größte Minderung, Höchstwerte seit dem Zurücksetzen.
- **Lautheit**: momentan, Kurzzeit, integriert, Lautheitsbereich, Höchstwerte, momentan je
  Kanal, gemessene Sekunden, Pause. Die Zielmarken kommen aus dem Modell
  (`LimiterLautheit::ziel_lufs`, `bereich_lufs`, `toleranz_lu`).
- **Zustand**: gemeldete Latenz, Faktor der Überabtastung, ob eine Sidechain anliegt.

## 12. Was nicht übereinstimmt

| Was | Vorbild | eigen | Grund |
|---|---|---|---|
| Aggressive: hohe Töne werden stärker gemindert als nötig | Ausgang −2,50 dBFS bei 5 kHz, −4,44 dBFS bei 10 kHz; 12,0 dB Minderung für 10 dB Überschreitung | −1,17 und −1,02 dBFS; 10,0 dB | Nicht nachgebaut: Der Stil Laut nutzt den Deckel ganz. Die Überminderung kostet bis 3,4 dB Pegel in den Höhen. Entscheidung für Steven. |
| Dynamic: betont Transienten vor dem Begrenzen | Minderung −4,15 dB (also Verstärkung) bei Attack 2 s | +0,61 dB | Dafür bräuchte es eine eigene Stufe vor dem Limiter. RMS-Abweichung bei Attack 2 s: 2,86 dB. |
| Transparent bei Attack 2 s | langsame Stufe greift nicht (0,01 dB nach 1 s) | 3,72 dB | Sonderfall am Ende des Reglerwegs, RMS 1,76 dB. Bei Attack 0 bis 275 ms 0,11 bis 0,31 dB. |
| Aggressive und Allround: S-förmiger Attack | 10,02 dB nach 100 ms | 7,74 dB (Laut) | Die Folger steigen exponentiell. RMS in der Grundeinstellung 0,90 dB (Laut), 0,36 dB (Ausgewogen). |
| Safe nach kurzen Überschreitungen | 6,80 dB nach 1 ms | 5,67 dB | RMS 0,66 dB. |
| Modern bei kurzen hohen Stößen (10 ms, 6 kHz) | −14,9 dB im Stoß | −10,3 dB | Wie bei Aggressive: Überminderung, nicht nachgebaut. Mit Sidechain hält Modern 5 ms danach noch −9,3 dB, der eigene Stil −2,4 dB. |
| Lautheit der klirrarmen Stile | −12,94 bis −13,49 LUFS | −13,64 bis −13,69 LUFS | 0,2 bis 0,7 LU leiser, dafür 30 bis 40 dB weniger Klirr im Bass (Abschnitt 7). |
| Klirr der klassischen Stile bei 50 und 100 Hz | −21 bis −26 dB | −18 bis −22 dB | Transparent, Wuchtig und Druckvoll 3 bis 6 dB mehr, Ausgewogen 1 dB weniger. Die Folger sind an die Verläufe bei 6 kHz angepasst, nicht an den Bass. |
| Safe im Bass | −120 dB bei 100 Hz | −99 dB | Vermutlich die Restwelligkeit des Hüllkurven-Detektors nahe seiner unteren Grenze (40 Hz); nicht weiter untersucht. |
| Aliasing bei 1 kHz mit Überabtastung, Transparent | −82 bis −106 dB | −78 bis −81 dB | Wachstufe bei der Basisrate (Abschnitt 5). |
| Wahre Spitze gegen ein langes Messfilter, klassische Stile, Programm | +0,38 bis +0,47 dBTP | +0,59 bis +0,71 dBTP | Abschnitt 6. Nach Anhang 2 halten beide. |
| Latenz | 487 bis 3142 Samples | 380 Samples fest | Bewusst (Abschnitt 9). |

## 13. Offen

- **Oberfläche**: In `crates/osynth` ist nur das Nötigste angepasst, damit das bestehende
  Fenster baut und seine Tests laufen. Die neuen Stile, Stufen, Wortbreiten und die Parameter
  13 bis 15 sind über das Modell und die Automation erreichbar; ein Fenster dafür ist das
  nächste Paket.
- **Automation alter Projekte**: Die Listen für Stil, Überabtastung und Dither sind länger
  geworden. Gespeicherte Einstellungen laden unverändert; normalisierte Automationswerte dieser
  drei Schalter treffen aber andere Stufen als zuvor.
- **Dither alter Projekte**: Der alte Limiter addierte nur Rauschen. Der neue rundet wirklich
  auf die Wortbreite, Werkseinstellung der Form ist Optimiert.
- **Sidechain**: Im Gerät getestet und am Messplatz gemessen. Ob die Oberfläche dem Limiter
  eine Sidechain zuweisen lässt, gehört zum Fenster-Paket.
- **Testdauer**: `tests/limiter.rs` braucht ohne Optimierung etwa drei Minuten (alle Stile mal
  alle Stufen mal boshafte Signale), mit `--release` zehn Sekunden.
