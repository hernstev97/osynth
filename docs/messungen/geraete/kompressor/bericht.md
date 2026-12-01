# Messbericht Kompressor (OSY-58)

Stand 1. Dezember 2026, Branch `feat/osy-58-komp-dsp`. Alle Messungen laufen offline bei 48 kHz, nichts wird abgespielt.

**Neu erzeugen:**

```
cargo run --release -p osynth-geraete --example messung_kompressor   # Zahlen (CSV, ergebnisse.json), etwa 70 s
python3 tools/geraete_kurven_kompressor.py                           # Bilder (PNG)
cargo test -p osynth-geraete                                         # jede Zusicherung mit Grenzwert
```

Logic läuft hier nicht, einen Vergleich mit dem Vorbild gibt es deshalb nicht. Gemessen wird, ob der Kompressor tut, was die Recherche belegt und was die Anzeige verspricht. Was die Recherche nicht belegt, steht in der Tabelle am Ende als Annahme.

## Messverfahren in Kürze

- **Testtöne** liegen genau auf einer FFT-Linie (65 536 Punkte, ungerade Liniennummer). Dann fällt jede Harmonische auf ein Vielfaches dieser Linie. Alles andere im Spektrum ist Aliasing, Modulation oder Rauschen und heißt hier **Fremdanteil**.
- **THD** ist die Summe aller Harmonischen unter der halben Abtastrate, bezogen auf die Grundwelle. 0 dB = 100 %, −40 dB = 1 %, −60 dB = 0,1 %.
- **Pegelminderung** im Zeitverlauf wird aus Ausgang geteilt durch Eingang gelesen (5-kHz-Ton, an jedem Sample mit genügend großem Eingang).
- Die Messgrenze liegt bei etwa −150 dB (Ein- und Ausgang sind `f32`, gerechnet wird intern in `f64`).

## Die drei wichtigsten Ergebnisse

1. **Null-Test:** Bei Ratio 1:1 ohne Make-up ist der Ausgang bei allen sieben Typen **Bit für Bit** der Eingang, auch mit Mix 50 %, mit RMS und mit eingeschaltetem Limiter unter seiner Schwelle. Dasselbe gilt für jedes Signal unterhalb des Knies. Kein Typ färbt, solange er nicht komprimiert.
2. **Kennlinie:** Der eingeschwungene Ausgangspegel weicht bei allen Typen und Einstellungen höchstens **0,002 dB** von `kennlinie_db` ab. Die Kurve in der Oberfläche zeigt also, was der Klang tut.
3. **Sauberkeit des Digital-Typs:** THD unter **−163 dB** und Fremdanteile unter **−112 dB** in allen gemessenen Fällen, auch bei 40 Hz mit Attack 0 ms und Release 5 ms. Die gefärbten Typen bleiben bei schnellsten Zeiten unter **−74 dB** Fremdanteil.

## 1. Statische Kennlinie

Stufensinus 1 kHz, jede Stufe eingeschwungen, Attack 5 ms, Release 200 ms. Linien sind `kennlinie_db`, Punkte die Messung. Bei den RMS-Typen (Klassik-VCA, Digital mit RMS) misst der Detektor einen Sinus 3,01 dB unter seiner Spitze.

![Kennlinie je Typ](kennlinie.png)

Größte Abweichung über 553 Messpunkte: **0,002 dB** (`kennlinie.csv`). Test: `statische_kennlinie_entspricht_der_anzeige` (Grenze 0,05 dB).

Die gepunktete Kurve (−50 dB, 30:1) zeigt die **Reduktionsgrenze** jedes Typs: Über ihr läuft die Kennlinie wieder mit Steigung 1. Gemessen mit tiefster Schwelle, 30:1 und einem Ton 20 dB über Vollaussteuerung am Detektor (`reduktionsgrenze.csv`):

| Typ | Grenze laut Messung am Vorbild | gebaut, gemessen |
|---|---|---|
| Klar Digital | 48 dB | 47,97 dB |
| VCA Studio | 36 dB (bei 1,3:1 etwa 5 dB) | 35,97 dB (bei 1,3:1: 5,21 dB) |
| FET Studio | 26 dB | 26,00 dB |
| VCA Klassik | 44 dB | 43,99 dB |
| VCA Bus | 48 dB | 47,97 dB |
| FET Vintage | 19 dB | 18,98 dB |
| Opto Röhre | 41 dB | 40,42 dB (weicher Einlauf in die Grenze) |

Test: `reduktionsgrenzen_je_typ`.

## 2. Attack und Release

**Definition:** Attack ist die Zeit, bis die Pegelminderung (in dB) nach einem Pegelsprung 63 % ihres Endwerts erreicht hat. Release ist die Zeit, bis sie nach dem Sprung zurück auf 37 % gefallen ist. Zusätzlich steht in den CSV-Dateien die Zeit von 10 % auf 90 %; für ein einpoliges Glied ist sie das 2,2-Fache.

### Digital-Typ: Nennwert gegen Messwert

| Regler Attack / Release | Attack gemessen (63 %) | Release gemessen (37 %) |
|---|---|---|
| 1 / 20 ms | 1,02 ms | 35,1 ms |
| 5 / 50 ms | 4,92 ms | 65,3 ms |
| 10 / 100 ms | 9,81 ms | 115,6 ms |
| 20 / 200 ms | 19,6 ms | 216,1 ms |
| 50 / 500 ms | 49,2 ms | 517,6 ms |
| 100 / 1000 ms | 98,4 ms | 1020 ms |
| 200 / 2000 ms | 196,9 ms | 2026 ms |

Der Attack trifft den Regler auf 2 %. Das Release ist der Reglerwert **plus 15 ms Haltezeit**: So lange bleibt die Pegelminderung nach der letzten Spitze stehen, bevor sie löst (Grund in Abschnitt 4). Mit Attack 0 ms liegt die volle Minderung nach 0,02 ms an (ein Sample). Test: `zeiten_des_digital_typs_entsprechen_den_reglern`.

![Nennwert gegen Messwert](zeiten_digital.png)

### Alle Typen bei gleichen Reglern

Attack 10 ms, Release 100 ms, Schwelle −40 dB, Pegelsprung auf 20 dB über die Schwelle (`zeiten.csv`):

| Typ | Topologie | Attack 4:1 | Attack 20:1 | Release 4:1 | Überschwingen |
|---|---|---|---|---|---|
| Klar Digital | vorwärts | 9,8 ms | 9,8 ms | 115,6 ms | 0,1 dB |
| VCA Studio | rückwärts | 3,2 ms | 0,85 ms | 76,1 ms | 0,6 dB |
| FET Studio | rückwärts | 1,2 ms | 0,23 ms | 53,1 ms | 0,8 dB |
| VCA Klassik | vorwärts, RMS | 9,5 ms | 9,5 ms | 86,8 ms | 0,0 dB |
| VCA Bus | vorwärts | 9,5 ms | 9,5 ms | 87,6 ms | 0,3 dB |
| FET Vintage | rückwärts | 1,0 ms | 0,21 ms | 60,6 ms | 0,5 dB |
| Opto Röhre | rückwärts | 7,2 ms | 1,9 ms | 110,5 ms, danach langsam | 0,6 dB |

![Sprungantwort je Typ](sprung.png)

Zu sehen ist, was die Messung am Vorbild qualitativ beschreibt: Gleiche Nennwerte wirken je Typ verschieden. Die Feedback-Typen regeln umso schneller ein, je höher die Ratio ist (die Schleife verkürzt die wirksame Zeitkonstante), die Feed-forward-Typen nicht. Die FET-Typen sind deutlich schneller als die VCA-Typen. Der Opto-Typ löst zweistufig: zwei Drittel mit dem Reglerwert, der Rest fünfmal langsamer (90 % → 10 % dauert 572 ms statt 200 ms). Das Überschwingen von bis zu 1 dB bei den schnellen Typen kommt vom harten Einsatz des Testtons. Tests: `feedback_typen_regeln_mit_hoeherer_ratio_schneller_ein`.

### Klassik-VCA: Zeiten aus dem Detektor

Dieser Typ hat keine Zeitregler. Ein Leistungsmittel mit 35 ms ist Detektor und Ballistik zugleich. Vergleich mit dem Handbuch der Hardware (dbx 160):

| Pegelsprung über der Schwelle | Handbuch der Hardware | gemessen |
|---|---|---|
| 10 dB | 15 ms | 15,7 ms |
| 20 dB | 5 ms | 6,7 ms |
| 30 dB | 3 ms | 2,8 ms |
| Release-Rate | 120 dB/s (160A: 125 dB/s) | 124 dB/s |

Test: `klassik_vca_hat_die_zeiten_des_leistungsmittels`. Im Bild oben wirkt sein Attack langsam, weil der Ton dort 20 dB unter der Schwelle beginnt und das Leistungsmittel erst bis zur Schwelle laufen muss.

## 3. Null-Test

Musikähnliches Signal (tiefer Ton, Akkord, Schläge mit Rauschen), 5,5 s, Spitze −1 dBFS (`nulltest.csv`, 35 Fälle):

| Fall | alle sieben Typen |
|---|---|
| Ratio 1:1, kein Make-up | bitgleich |
| Ratio 1:1, Mix 50 % | bitgleich |
| Ratio 1:1, Messart RMS | bitgleich |
| Ratio 1:1, Limiter an, Signal unter dessen Knie | bitgleich |
| Ratio 8:1, Signal unter dem Knie | bitgleich |

Rest in dB: keiner, die Bits sind gleich. Test: `null_test_bei_ratio_1_ist_bitgleich`. Möglich ist das, weil das Nutzsignal durch kein Filter läuft und nur mit Faktoren multipliziert wird, die in Ruhe genau 1 sind.

## 4. Klirr und Spektrum je Typ

1-kHz-Sinus, statisch 10 dB Pegelminderung, Attack 10 ms, Release 100 ms:

![Spektrum je Typ](spektrum.png)

| Typ | THD | 3. Harmonische | 5. Harmonische | gerade Harmonische | Fremdanteile | Vorgabe der Tabelle `SCHALTUNGEN` |
|---|---|---|---|---|---|---|
| Klar Digital | −180 dB | unter −190 dB | unter −190 dB | keine | −135 dB | keine Färbung |
| VCA Studio | −44,1 dB | −44,5 dB (0,60 %) | −54,8 dB | keine | −98 dB | 0,06 % je dB Minderung |
| FET Studio | −41,3 dB | −42,0 dB (0,80 %) | −49,8 dB | keine | −96 dB | 0,08 % je dB |
| VCA Klassik | −56,5 dB | −56,5 dB (0,15 %) | −111 dB | keine | −108 dB | 0,01 % je dB, dazu die Welligkeit des RMS-Detektors |
| VCA Bus | −45,7 dB | −46,0 dB (0,50 %) | −56,4 dB | keine | −99 dB | 0,5 % fest |
| FET Vintage | −42,5 dB | −43,1 dB (0,70 %) | −51,0 dB | keine | −97 dB | 0,7 % fest |
| Opto Röhre | −65,9 dB | −66,0 dB (0,05 %) | −79,9 dB | keine | −117 dB | 0,05 % fest, mehr beim Einsetzen |

Die gemessene 3. Harmonische trifft die Vorgabe der Tabelle auf 0,1 dB (Klassik-VCA: Vorgabe plus Detektor-Welligkeit). Die Färbung ist ein Zusatz aus genau der 3. und 5. Harmonischen und hängt nicht vom Pegel ab, nur von der Pegelminderung. Test: `faerbung_je_typ_ungerade_harmonische_nach_tabelle`.

### Tiefe Töne und schnelle Zeiten

Die veröffentlichte Messung am Vorbild (Hallum) nutzt 40 Hz bei −12 dB. Dieselben Einstellungen hier:

![Klirr je Typ](klirr.png)

| THD bei 40 Hz | −20 dB, 2:1, Attack 0, Release 5 ms | Attack 0, Release 1000 ms | Attack 50, Release 1000 ms | −50 dB, 30:1, Attack 0, Release 5 ms |
|---|---|---|---|---|
| Klar Digital | −165 dB | −166 dB | −166 dB | −163 dB |
| VCA Studio | −28,8 dB | −49,6 dB | −49,4 dB | −31,1 dB |
| FET Studio | −23,3 dB | −48,1 dB | −48,9 dB | −31,1 dB |
| VCA Klassik | −43,0 dB | −43,0 dB | −43,0 dB | −37,2 dB |
| VCA Bus | −31,9 dB | −46,0 dB | −45,9 dB | −25,4 dB |
| FET Vintage | −27,6 dB | −42,9 dB | −42,8 dB | −40,3 dB |
| Opto Röhre | −60,6 dB | −66,0 dB | −66,0 dB | −62,5 dB |

Vergleich mit den Rangfolgen am Vorbild (Zahlen sind dort nicht lesbar veröffentlicht):

- Trifft zu: Digital und Klassik-VCA verzerren am wenigsten, Studio-FET bei schnellen Zeiten am meisten; Verzerrung wächst mit kürzerem Release und mit mehr Pegelminderung; der Digital-Typ liegt weit unter der dort genannten Messgrenze von −56 dB.
- Trifft nicht zu: Der Opto-Typ ist hier sauberer als die dort genannte Stufe „mäßig“, und unter Extremlast sind am Vorbild Opto und Bus-VCA am stärksten verzerrt, hier Bus-VCA, Studio-VCA und Studio-FET. Die Stärke jedes Typs steht als eine Zahl in der Tabelle `SCHALTUNGEN` (Haltezeit, Klirranteil) und lässt sich nachstellen, sobald Messwerte vorliegen.

**Warum der Digital-Typ bei 40 Hz nicht klirrt:** Ein Kompressor ohne Haltezeit lässt die Pegelminderung zwischen zwei Halbwellen nach. Der Faktor folgt dann der Schwingung, das ist Verzerrung. Der Digital-Typ hält die Minderung 15 ms über ein gleitendes Maximum. Für jeden Ton über 33 Hz ist sie damit konstant. Die anderen Typen haben kürzere Haltezeiten (2 bis 10 ms) und verzerren Bässe bei schnellen Zeiten deshalb gestaffelt, wie es die Messung am Vorbild beschreibt.

## 5. Aliasing

### Regelung

Sinus bei 1, 5, 10 und 15 kHz mit −6 dBFS, Schwelle −30 dB, 8:1 (18 dB Minderung). Fremdanteile über das ganze Band bis 24 kHz:

![Aliasing der Regelung](aliasing_regelung.png)

| Fremdanteile, Attack 0 ms, Release 5 ms | 1 kHz | 5 kHz | 10 kHz | 15 kHz |
|---|---|---|---|---|
| Klar Digital | −123 dB | −120 dB | −113 dB | −118 dB |
| VCA Studio | −92 dB | −80 dB | −81 dB | −75 dB |
| FET Studio | −89 dB | −76 dB | −81 dB | −74 dB |
| VCA Klassik | −103 dB | −101 dB | −85 dB | −83 dB |
| VCA Bus | −99 dB | −88 dB | −89 dB | −82 dB |
| FET Vintage | −97 dB | −83 dB | −89 dB | −82 dB |
| Opto Röhre | −115 dB | −110 dB | −105 dB | −99 dB |

Zwei Maßnahmen tragen das Ergebnis:

- **Der Spitzendetektor misst auch zwischen den Samples** (4-fach überabgetastet, ohne Latenz, mit sofortigem Weg für Einsätze). Ein Detektor, der nur Samples ansieht, misst einen hohen Ton je nach Lage der Samples verschieden hoch. Die Pegelminderung schwebt dann mit, das sind nichtharmonische Seitenbänder. Vor dieser Maßnahme lagen die Fremdanteile bei 1 kHz bei −67 dB.
- **Die Haltezeit** nimmt dem Faktor die Welligkeit bei hohen Tönen. Vorher faltete deren Oberwelle zurück (10 kHz, Attack 0, Release 5 ms: −52 dB bei den gefärbten Typen).

Was bei den gefärbten Typen bleibt, sind vor allem Anteile der 5. Harmonischen der Färbung zwischen 20 und 24 kHz (Übergangsband des Halbband-Filters) und eine Schwebung von wenigen tausendstel dB bei sehr hohen Tönen. Test: `regelung_erzeugt_kaum_aliasing` (hörbares Band bis 20 kHz; Grenze −100 dB für Digital, −72 dB für die anderen).

Sweep von 20 Hz bis 20 kHz durch den Digital-Typ mit Attack 0 ms (nur der Ton ist zu sehen) und durch FET Studio (Ton und Oberwellen der Färbung, keine fallenden Linien):

![Sweep Digital](sweep_digital_a0.png)

![Sweep FET Studio](sweep_studio_fet_a0.png)

**Grenze:** Die Regelung selbst läuft bei der einfachen Abtastrate. Bei Tönen unterhalb der Haltegrenze eines Typs (zum Beispiel 100 Hz bei FET Studio mit Release 5 ms) entstehen kräftige Oberwellen; deren Anteile über 24 kHz falten zurück. Bei tiefen Grundtönen sind diese Anteile sehr klein (Fremdanteile bei 40 Hz und schnellsten Zeiten: −100 bis −122 dB).

### Verzerrung

Sinus 12 dB über der Decke, Fremdanteile im hörbaren Band bis 20 kHz, verglichen mit naivem Abschneiden desselben Tons:

![Aliasing der Verzerrung](aliasing_verzerrung.png)

| Testton | Weich | Hart | Clip | naives Abschneiden |
|---|---|---|---|---|
| 1 kHz | −136 dB | −126 dB | −111 dB | −42 dB |
| 3 kHz | −115 dB | −110 dB | −101 dB | −32 dB |
| 5 kHz | −108 dB | −106 dB | −94 dB | −21 dB |
| 10 kHz | −103 dB | −80 dB | −94 dB | −9 dB |

Die Stufe rechnet bei 8-facher Abtastrate mit ADAA erster Ordnung. Im Sweep steigen die Oberwellen als Linien nach oben; fallende Linien (Aliasing) fehlen bis auf kleine Haken oberhalb von 22 kHz:

![Sweep durch Clip](sweep_clip.png)

Test: `verzerrung_pegel_decke_und_sauberkeit` (unter −90 dB und mindestens 55 dB besser als naiv).

## 6. Auto Gain

Formel: `G = max(0, Bezug − Schwelle) · (1 − 1/Ratio)`, Bezug 0 dB oder −12 dB, begrenzt auf die Reduktionsgrenze des Typs. Gemessen als Pegelgewinn eines leisen Tons unter der Schwelle (`autogain.csv`):

| Typ | Bezug | Schwelle | Ratio | Formel | gemessen | Ton am Bezugspegel kommt heraus mit |
|---|---|---|---|---|---|---|
| Digital | 0 dB | −10 dB | 2:1 | 5,0 dB | 5,000 dB | 0,00 dBFS |
| Digital | −12 dB | −15 dB | 3:1 | 2,0 dB | 2,000 dB | −12,00 dBFS |
| Digital | 0 dB | −24 dB | 4:1 | 18,0 dB | 18,000 dB | 0,00 dBFS |
| Digital | −12 dB | −6 dB | 4:1 | 0 dB | 0,000 dB | −12,00 dBFS |
| VCA Studio | 0 dB | −30 dB | 8:1 | 26,25 dB | 26,250 dB | +0,77 dBFS |
| FET Vintage | 0 dB | −50 dB | 30:1 | 48,3 dB, begrenzt auf 19 dB | 19,000 dB | +0,16 dBFS |
| Opto | −12 dB | −30 dB | 4:1 | 13,5 dB | 13,500 dB | −11,76 dBFS |

Die ersten beiden Zeilen sind die veröffentlichten Rechenbeispiele. Beim Digital-Typ mit hartem Knie kommt ein Ton am Bezugspegel genau mit dem Bezugspegel heraus. Bei Typen mit festem Knie oder eigenem Ratio-Gesetz weicht das um Bruchteile eines dB ab, weil die Formel nur Schwelle und Ratio kennt. Test: `auto_gain_nach_der_formel`.

## 7. Release automatisch

Regler 100 ms, Attack 1 ms. Der laute Ton dauert 20 ms, 200 ms oder 2 s; gemessen ist die Zeit bis 37 % (`autorelease.csv`):

| Typ | fest, nach 20 ms / 2 s | Automatik nach 20 ms | Automatik nach 200 ms | Automatik nach 2 s |
|---|---|---|---|---|
| Klar Digital | 120 / 115 ms | 67 ms | 148 ms | 415 ms |
| VCA Studio | 76 / 76 ms | 40 ms | 89 ms | 289 ms |
| VCA Bus | 90 / 87 ms | 47 ms | 107 ms | 332 ms |
| Opto Röhre | 113 / 110 ms | 62 ms | 132 ms | 411 ms |

![Release automatisch](autorelease.png)

Die Automatik verstellt um den Reglerwert herum: Nach kurzen Spitzen löst der Kompressor etwa doppelt so schnell, nach anhaltender Kompression drei- bis viermal so langsam. Der Klassik-VCA kennt den Schalter nicht. Test: `auto_release_loest_nach_kurzen_spitzen_schneller_und_nach_langen_langsamer`.

## 8. Limiter

Ohne Latenz. Sofortiger Attack, 10 ms Haltezeit, danach programmabhängiges Release (40 ms nach einer Spitze, 250 ms nach anhaltendem Begrenzen), Knie von 2 dB um die Schwelle. Schwelle −10 … 0 dB (`limiter.csv`, gleiche Ergebnisse bei 0, −3 und −10 dB):

| Signal | Spitze am Eingang über der Schwelle | größtes Sample am Ausgang über der Schwelle | wahre Spitze (8-fach überabgetastet) | THD | Fremdanteile |
|---|---|---|---|---|---|
| Musik | +9,2 dB | 0,0000 dB | +2,2 dB | | |
| Rauschen | +12 dB | 0,0000 dB | +1,3 dB | | |
| Sinus 1 kHz | +6 dB | 0,0000 dB | +0,4 dB | −174 dB | −128 dB |
| Sinus 100 Hz | +6 dB | 0,0000 dB | 0,0 dB | −171 dB | −150 dB |
| Sinus 50 Hz | +6 dB | 0,0000 dB | 0,0 dB | −168 dB | −150 dB |
| Sinus 11 kHz | +6 dB | 0,0000 dB | +1,1 dB | −200 dB | −149 dB |

![Limiter im Zeitverlauf](limiter.png)

**Zugesichert:** Kein Sample liegt über der Schwelle (Überschwinger 0 dB, Test `limiter_haelt_jedes_sample_unter_der_schwelle`). Ein anhaltender Ton wird geregelt, ohne zu verzerren. Unter dem Knie ist der Limiter bitgenau durchlässig.

**Grenze ohne Vorausschau:**

- Zwischen den Samples kann das rekonstruierte Signal über der Schwelle liegen: gemessen bis +2,2 dB bei Musik mit harten Einsätzen. Der Detektor schätzt die Spitzen zwischen den Samples, sieht sie bei einem Einsatz aber etwa 2 Samples zu spät. Eine garantierte True-Peak-Decke braucht Vorausschau und damit Latenz.
- Der Attack ist ein Sprung des Faktors im Sample der Spitze (im Bild bei 200 ms). Das ist kurz hörbare Verzerrung, wenn stark begrenzt wird.

## 9. Verzerrung

Clipper mit der Decke 0 dBFS hinter Make-up. „Weich“ gibt 3 dB mehr Pegel in den Clipper und hat ein breites Knie, „Hart“ 1,5 dB und ein kleines Knie, „Clip“ schneidet ohne Zusatzpegel ab.

![Kennlinie der Verzerrung](verzerrung_kennlinie.png)

| Stufe | Pegel weit unter der Decke | Abweichung des Frequenzgangs 20 Hz … 20 kHz | THD bei −10 dBFS | THD bei 0 dBFS | THD bei +6 dBFS | größtes Sample bei Musik 12 dB über der Decke |
|---|---|---|---|---|---|---|
| Weich | +3,000 dB | 0,0015 dB | −184 dB | −19,3 dB | −10,9 dB | +3,2 dBFS |
| Hart | +1,500 dB | 0,0015 dB | −183 dB | −23,6 dB | −11,4 dB | +2,7 dBFS |
| Clip | 0,000 dB | 0,0015 dB | −181 dB | −183 dB | −12,7 dB | +2,3 dBFS |

Nur ungerade Harmonische. Unter dem Knie ist jede Stufe linear.

**Grenze: die Decke.** Die Decke gilt bei der 8-fachen Rate. Das bandbegrenzte Abbild eines abgeschnittenen Signals schwingt an den Kanten über, darum liegen nach dem Heruntertasten einzelne Samples über 0 dBFS (letzte Spalte). Ein hartes Nachschneiden würde die Decke festmachen, bringt aber das Aliasing zurück: gemessen −20 bis −50 dB statt −94 bis −136 dB. Wer eine feste Decke braucht, schaltet den Limiter ein; er sitzt hinter der Verzerrung.

## 10. Mix

Lineare Überblendung zwischen dem Signal hinter dem Eingangspegel und dem komprimierten Signal hinter Make-up und Verzerrung (`mix.csv`):

| Prüfung | Verzerrung aus | Verzerrung an |
|---|---|---|
| Mix 50 % gegen die halbe Summe aus getrenntem Lauf mit Mix 0 % und 100 % (alle Typen) | Rest −150,5 dBFS | Rest −150,5 dBFS |
| Mix 0 % gegen den Eingang | bitgleich | Betrag gleich, Phase der Filter (siehe unten) |
| Frequenzgang bei Ratio 1:1 und Mix 50 %, 50 Hz … 20 kHz | 0,0000 dB Abweichung | 0,0015 dB Abweichung |

Der Rest von −150,5 dBFS ist die Rundung auf `f32`. Es gibt keinen Kammfilter. Ist die Verzerrung an, läuft das Signal durch die Überabtastfilter; der trockene Weg läuft dann durch genau dieselbe lineare Kette, damit beide Wege phasengleich bleiben. Test: `mix_ist_phasenstarr`.

## 11. Sidechain

| Prüfung | Ergebnis |
|---|---|
| Externe Sidechain still, eigenes Signal laut | Ausgang bitgleich zum Eingang |
| Externe Sidechain −6 dBFS, Schwelle −20 dB, 4:1 | 10,500 dB Minderung (Soll 10,5 dB) |
| Bass (60 Hz, −6 dB) und Mitten (1 kHz, −26 dB), Filter aus | Mitten um 11,1 dB gedrückt |
| dasselbe mit Hochpass 300 Hz | 0,000 dB Minderung; der Bass im Ausgang bleibt unverändert |
| Tiefpass 300 Hz | 10,6 dB |
| Bandpass 1 kHz | 0,0 dB (die Mitten allein liegen unter der Schwelle) |
| Glocke 1 kHz +12 dB / Höhen-Shelf 500 Hz +12 dB | 12,7 dB / 12,5 dB |
| Abhören mit Hochpass 300 Hz | Bass −27,7 dB, Mitten −0,03 dB: Am Ausgang liegt das gefilterte Detektorsignal |
| Abhören mit externer Sidechain | zu hören ist die Sidechain |
| Erkennung Max / Summe, Mono | 10,5 dB / 10,5 dB |
| Erkennung Max / Summe, gegenphasig | 10,5 dB / 0,0 dB |
| Erkennung Max / Summe, nur ein Kanal | 10,5 dB / 6,0 dB |

Die fünf Filterarten nutzen den Filter-Baustein von Paket Q (analog angepasst bis 20 kHz). Tests: `sidechain_extern_filter_und_abhoeren`, `erkennung_max_und_summe`.

### Bassgewichtung der Typen

Gleicher Pegel bei jeder Frequenz, bei 1 kHz auf 10 dB Minderung eingestellt:

![Bassgewichtung](bassgewichtung.png)

Digital ist frequenzlinear (10,000 dB bei jeder Frequenz). Bei 30 Hz mindern VCA Studio, FET Studio und VCA Klassik 0,6 bis 0,7 dB mehr, VCA Bus 1,5 dB, FET Vintage 1,3 dB, Opto 2,9 dB.

## 12. Parameterfahrten

Jeder Regler fährt über seinen ganzen Bereich, ein neuer Wert je Block von 64 Samples. Eingang ist ein Gleichsignal, damit der Faktor in jedem Sample ablesbar ist. Verglichen wird der größte Sprung von einem Sample zum nächsten mit dem Sprung, den eine ungeglättete Fahrt an jeder Blockgrenze hätte (Fahrt in 0,5 s, `fahrten.csv`):

| Regler | größter Sprung je Sample | Sprung je Block ohne Glättung | Zipper-Maß mit 1-kHz-Ton |
|---|---|---|---|
| Schwelle | 0,0016 dB | 0,076 dB | −152 dB |
| Ratio | 0,0016 dB | 0,046 dB | −115 dB |
| Knie | 0,0002 dB | 0,008 dB | −113 dB |
| Make-up (70 dB Weg) | 0,0046 dB | 0,187 dB | −81 dB |
| Mix | 0,0001 dB | 0,004 dB | −118 dB |
| Eingang (60 dB Weg) | 0,0022 dB | 0,064 dB | −85 dB |
| Ausgang (60 dB Weg) | 0,0025 dB | 0,160 dB | −86 dB |

![Parameterfahrten](fahrten.png)

Das Zipper-Maß ist der Messhelfer von Paket Q: Energie weiter als 300 Hz vom Ton entfernt, bezogen auf die ganze Energie. Die Messgrenze ohne Fahrt liegt bei −152 dB. Die Werte um −81 bis −86 dB gehören zu Fahrten von 60 bis 70 dB in einer halben Sekunde.

**Umschalten:** Knack-Maß ist die größte Änderung des Ausgangs zwischen zwei Samples in den 100 ms nach dem Umschalten, bezogen auf die größte Änderung des eingeschwungenen Signals. 0 dB heißt: nichts zu hören. Gemessen mit einem 100-Hz-Ton in laufender Kompression (`schalter.csv`): Typwechsel höchstens **+0,21 dB**, alle Schalter (Limiter, Verzerrung, Messart, Auto Gain, Release automatisch, Erkennung, Sidechain-Filter, Abhören) höchstens **+0,08 dB**. Tests: `parameterfahrten_ohne_zipper`, `umschalten_ohne_knacken`.

Die Blockgröße ändert das Ergebnis nicht: Mit Blöcken von 1, 64, 333 und 1024 Samples ist der Ausgang bitgleich (Test `einrasten_zuruecksetzen_und_blockgroesse`).

## 13. Denormal-Schutz

Eine Sekunde lautes Signal, dann 20 s Stille, mit Limiter, Verzerrung und Sidechain-Filter an (`denormal.csv`):

| | mit FTZ/DAZ | ohne FTZ/DAZ |
|---|---|---|
| Rechenzeit in Stille, Mittel (Digital) | 231 ns je Sample | 232 ns je Sample |
| langsamster einzelner Block in Stille (Digital) | 279 ns je Sample | 654 ns je Sample |
| Rechenzeit in Stille, Mittel (FET Studio) | 242 ns | 242 ns |
| Ausgang exakt 0 nach | 31 bis 32 ms | 32 bis 35 ms |

Alle Hüllkurven, Filter und Überabtaster rasten unter der Hörbarkeit auf 0 ein, darum kostet Stille auch ohne den Schutz des Aufrufers im Mittel nicht mehr. Ohne den Schutz ist ein einzelner Block während des Ausklingens gut doppelt so langsam; die Engine setzt FTZ/DAZ laut Vertrag ohnehin je Block. Ein NaN am Eingang vergiftet den Kompressor nicht dauerhaft. Tests: `stille_laesst_nichts_zurueck`, `nan_am_eingang_vergiftet_den_kompressor_nicht`.

## 14. Latenz

| Einstellung | gemeldet (`Geraet::latenz`, `osynth_geraete::latenz`) | Impuls kommt an bei Sample | Laufzeit tiefer Frequenzen |
|---|---|---|---|
| alle Typen, Verzerrung aus | 0 | 0 | 0,000 Samples |
| alle Typen, Verzerrung an | 0 | 5 | 4,71 Samples |

Der Kompressor meldet in jeder Einstellung 0 Samples. Mit Verzerrung läuft das Signal durch die Überabtastfilter ohne feste Verzögerung, aber mit einer frequenzabhängigen Laufzeit: 4,7 Samples bei tiefen Frequenzen, 5,6 bei 10 kHz, 13 bei 20 kHz (0,1 bis 0,27 ms). Der Betrag bleibt auf 0,0015 dB flach. Der interne Mix ist davon nicht betroffen. Wer ein Signal mit eingeschalteter Verzerrung außerhalb des Geräts mit einer unbearbeiteten Kopie mischt, bekommt in den Höhen eine Auslöschung. Test: `latenz_ist_null`.

## 15. Rechenzeit und Echtzeit

Release-Build, 48 kHz, Blöcke von 512 Samples, Stereo, bester von fünf Läufen (`leistung.csv`; die Werte schwanken von Lauf zu Lauf um wenige ns):

| Typ | nur Kompression | mit Limiter | mit Verzerrung und Mix 50 % |
|---|---|---|---|
| Klar Digital | 64 ns je Sample (0,31 % eines Kerns) | 107 ns | 335 ns (1,6 %) |
| Klar Digital, RMS | 52 ns | | |
| VCA Studio | 149 ns (0,71 %) | 191 ns | 418 ns |
| FET Studio | 148 ns | 191 ns | 418 ns |
| VCA Klassik | 126 ns | 171 ns | 387 ns |
| VCA Bus | 139 ns | 181 ns | 408 ns |
| FET Vintage | 164 ns | 207 ns | 433 ns |
| Opto Röhre | 149 ns | 192 ns | 417 ns |

![Rechenzeit](leistung.png)

Kein Speicher im Audio-Weg: `tests/kompressor_echtzeit.rs` rechnet 4200 Blöcke über alle Typen mit Parameterfahrten, Typwechseln, Automation, externer Sidechain, Umgehen und Zurücksetzen unter `assert_no_alloc`. Eine Reservierung bräche den Testlauf ab (geprüft mit einer Gegenprobe).

## 16. Typ, Vorbild-Eigenschaft, Quelle, gebaut, gemessen

Quellen: **Cheat Sheet** = H. Lagerfeldt, Messung aller sieben Typen am Vorbild; **Hallum** = R. Hallum, Verzerrungsmessung am Vorbild; **Apple** = Handbuch; **Hardware** = Handbuch des Hardware-Vorbilds. Einzelnachweise in `docs/geraete-recherche/logic-kompressor.md`. Status: **B** belegt, **M** Messung Dritter, **A** Annahme (Zahl frei gewählt).

| Typ | Eigenschaft des Vorbilds | Quelle | gebaut | gemessen |
|---|---|---|---|---|
| alle | Signalweg Make-up → Verzerrung → Mix → Limiter → Ausgangspegel | Make-up vor Verzerrung und Mix, Ausgangspegel zuletzt: B/M; Rest: A | wie links | Abschnitte 9 bis 11 |
| alle | Auto Gain „T − T/R“, bezogen auf 0 dB oder −12 dB | B (Logic 7) und Beispiele Dritter; Begrenzung auf die Reduktionsgrenze: A | Formel | trifft die Beispiele auf 0,001 dB |
| alle | Auto-Release verstellt um den Reglerwert | M; Rechenweg: A | zweistufig: halbe Zeit nach Spitzen, vierfache nach Dauerkompression | 67 ms / 415 ms bei Regler 100 ms |
| alle | Limiter, Schwelle ab −10 dB, bei allen Typen gleich | M; Zeiten und Knie: A | Attack 0, halten 10 ms, Release 40/250 ms | kein Sample über der Schwelle |
| alle | Verzerrung Soft +3 dB mit Knie, Hard +1,5 dB mit kleinem Knie, Clip | M; Kniebreiten: A | wie links, 8-fach überabgetastet | +3,000 / +1,500 / 0,000 dB |
| alle | Kein Typ färbt ohne Kompression | M (Hallum) | Färbung nur bei Pegelminderung | bitgleich unter der Schwelle |
| alle | Rauschen der Vintage-Typen | M | **nicht gebaut** (Vorgabe: sauber) | kein Rauschen |
| Klar Digital | Feed-forward, Peak oder RMS, frequenzlinear | M, B | wie links | Bassgewichtung 0,000 dB |
| Klar Digital | praktisch kein Klirr (3. Harmonische unter −56 dB) | M | keine Färbung; Haltezeit 15 ms: A | THD unter −163 dB |
| Klar Digital | Ratio wie beschriftet; Knie-Regler wirkt als „umgekehrte Glocke“ | M; Form der Glocke und größte Kniebreite 30 dB: A | wie links | Kennlinie auf 0,002 dB |
| Klar Digital | Reduktion bis 48 dB, schwach von der Ratio abhängig | M; Exponent: A | 48 dB | 47,97 dB |
| Klar Digital | „vergleichsweise langsames Release“ | M | Release = Regler + 15 ms Haltezeit | 115,6 ms bei Regler 100 ms |
| VCA Studio | Feedback, Peak | M | Schleife über den geregelten Pegel | Attack 3,2 ms bei 4:1, 0,85 ms bei 20:1 |
| VCA Studio | festes weiches Knie; Ratio als „sanfte umgekehrte Glocke“ | M; 12 dB und Form: A | wie links | Kennlinie auf 0,002 dB |
| VCA Studio | Reduktion bis 36 dB, stark von der Ratio abhängig (1,3:1: etwa 5 dB) | M | Exponent 1,35 | 35,97 dB und 5,21 dB |
| VCA Studio | Klirr hoch, ungerade, wächst mit der Kompression | M; Betrag: A | 0,06 % je dB | 0,60 % bei 10 dB |
| FET Studio | Feedback, Peak, festes sanftes Knie | M, B; 6 dB: A | wie links | Kennlinie auf 0,002 dB |
| FET Studio | Reduktion bis 26 dB, mittlere Ratio-Abhängigkeit | M; Exponent: A | 26 dB | 26,00 dB |
| FET Studio | deutlich schneller; bei kurzen Zeiten der am stärksten verzerrende Typ | M; Faktoren: A | Zeiten × 0,5, Haltezeit 2 ms | Attack 1,2 ms; THD bei 40 Hz −23 dB (höchster Wert) |
| FET Studio | Klirr hoch, ungerade, wächst mit der Kompression | M; Betrag: A | 0,08 % je dB | 0,80 % bei 10 dB |
| VCA Klassik | Feed-forward, RMS, keine Zeitregler | M, B (Hardware) | Leistungsmittel 35 ms | 15,7 / 6,7 / 2,8 ms, 124 dB/s (Handbuch: 15 / 5 / 3 ms, 120 dB/s) |
| VCA Klassik | festes weiches Knie | M; 10 dB: A | wie links | Kennlinie auf 0,002 dB |
| VCA Klassik | Reduktion bis 44 dB | M | 44 dB | 43,99 dB |
| VCA Klassik | Klirr mittel, 3. Harmonische betont, bleibt unter Last sauber | M; Betrag: A | Welligkeit des Detektors plus 0,01 % je dB | −56,5 dB bei 1 kHz, −46 dB bei 100 Hz, nur 3. Harmonische |
| VCA Bus | Feed-forward, Peak; Knie einstellbar, linear | M | wie links | Kennlinie auf 0,002 dB |
| VCA Bus | Reduktion bis 48 dB ohne Ratio-Abhängigkeit | M | 48 dB | 47,97 dB |
| VCA Bus | Klirr hoch, fest; bei schnellen Zeiten viel Verzerrung | M; Betrag: A | 0,5 % fest, Haltezeit 5 ms | 0,50 %; THD bei 40 Hz und Extremlast −25 dB |
| VCA Bus | mittlere Bassgewichtung | M; 2 dB bei 150 Hz: A | Tiefen-Shelf im Detektor | +1,5 dB Minderung bei 30 Hz |
| FET Vintage | Feedback, Peak; Knie einstellbar, linear | M, B | wie links | Kennlinie auf 0,002 dB |
| FET Vintage | Reduktion nur 19 dB, weicher Einlauf in die Grenze | M; Weichheit: A | 19 dB, Hälfte weich | 18,98 dB |
| FET Vintage | Klirr hoch, fest, rauer als FET Studio | M; Betrag: A | 0,7 % fest, 5. Harmonische stärker | 0,70 %, 5. Harmonische −51 dB |
| Opto Röhre | Feedback, „Peak-ish“; Ratio sanft logarithmisch | M; Form: A | 30:1 wirkt wie 19:1 | Kennlinie auf 0,002 dB |
| Opto Röhre | Reduktion bis 41 dB | M | 41 dB, weicher Einlauf | 40,42 dB |
| Opto Röhre | sanftes Transientenverhalten, nichtlineares Release, nicht echt zweistufig | B, M; Zahlen: A | Attack × 3, ein Drittel löst fünfmal langsamer | Attack 7,2 ms; 90 → 10 % in 572 ms |
| Opto Röhre | Klirr gering, vor allem beim Einsetzen | M; Betrag: A | 0,05 % fest plus Anteil beim Einsetzen | 0,05 % |
| Opto Röhre | starke Bassgewichtung | M; 4 dB bei 150 Hz: A | Tiefen-Shelf im Detektor | +2,9 dB Minderung bei 30 Hz |

## Dateien

| Datei | Inhalt |
|---|---|
| `ergebnisse.json` | Kennzahlen aller Abschnitte |
| `kennlinie.csv`, `reduktionsgrenze.csv`, `zeiten.csv`, `zeiten_digital.csv`, `sprung.csv` | Kennlinie und Zeitverhalten |
| `nulltest.csv` | Null-Test |
| `klirr.csv`, `spektrum.csv` | Klirr und Spektren |
| `aliasing_regelung.csv`, `aliasing_verzerrung.csv`, `sweep_*.csv` | Aliasing |
| `autogain.csv`, `autorelease.csv`, `autorelease_verlauf.csv` | Auto Gain, Release automatisch |
| `limiter.csv`, `limiter_verlauf.csv`, `verzerrung_kennlinie.csv`, `verzerrung_klirr.csv`, `mix.csv` | Ausgangsstufen |
| `sidechain.csv`, `bassgewichtung.csv`, `erkennung.csv` | Sidechain |
| `fahrten.csv`, `fahrten_verlauf.csv`, `schalter.csv` | Parameterfahrten und Umschalten |
| `denormal.csv`, `latenz.csv`, `leistung.csv` | Denormal-Schutz, Latenz, Rechenzeit |
