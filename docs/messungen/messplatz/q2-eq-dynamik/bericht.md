# Q2: Dynamische Bänder, spektrale Dynamik und EQ-Angleich des Kanal-EQ gegen Pro-Q 4

Stand 02.12.2026, Auftrag 0291, Paket Q2 (OSY-59). Branch `feat/osy-59-eq-dynamik`.

Kennzeichnung wie in `AGENTS.md`: **(M)** gemessen, **(B)** belegt (Handbuch des Vorbilds),
**(A)** angenommen. Abweichung heißt immer Kanal-EQ minus Vorbild.

## 1. Wie gemessen wurde

FabFilter Pro-Q 4 (Windows-VST3 über yabridge) lief zweimal, je **ein** Plugin-Start mit
`"halten": true`: Lauf 1 mit 239 Fällen (2 min 41 s), Lauf 2 mit 559 Fällen (1 min 36 s). Kein Fall
scheiterte, das Plugin wurde in keinem Lauf neu geladen. 48 kHz, Blöcke von 512 Samples, offline und
stumm über `osynth-messplatz`. Beide Läufe wurden vorher vollständig mit dem eigenen Gerät geprobt.

Ein Band (Band 1), Glocke 1 kHz, Q 1, Dynamik −12 dB, Schwelle −40 dBFS, Attack und Release 50 %,
wenn nichts anderes dasteht. Was je Fall anders ist, steht in der Fallbeschreibung
(`tools/messplatz/q2_reihe.py`, Funktionen `faelle` und `faelle2`).

**Zusatztöne.** Die Messarten des Messplatzes senden einen Ton. Für dynamische Bänder braucht man
mehrere zugleich: einen, der auslöst, und leise Sonden, die zeigen, welche Kurve das Band in dem
Augenblick hat. Dafür gibt es den Kandidaten `zusatz+<beschreibung>`
(`crates/osynth-messplatz/src/kandidat/zusatz.rs`): Er legt einen Kamm und bis zu vier einzelne Töne
auf den Eingang, einstellbar wie Parameter und damit je Fall, ohne das Plugin neu zu laden.

**Auswertung.** `tools/messplatz/q2_auswerten.py` baut den Eingang nach und bestimmt je Ton die
Verstärkung aus den Spektrallinien von Ausgang und Eingang in einem Fenster, in das von jedem Ton
ganze Perioden passen. Den Verlauf bei Pegelsprüngen bildet es aus zwei Samples im Abstand einer
Viertelperiode. Das Ergebnis je Fall liegt in [`referenz/`](referenz/) (798 Dateien, Rohdaten
nicht im Repo). `tools/messplatz/q2_vergleich.py` legt den Kanal-EQ darüber:
[`abgleich.md`](abgleich.md) (jeder Fall), `abgleich.json`, [`bilder/`](bilder/).

Drei Dinge, die man beim Nachmessen wissen muss:

- **ID 11 („Dynamics Auto“):** normiert 0 = das Dynamik-Feld ist aufgeklappt, die eigenen
  Einstellungen gelten; 1 = alles automatisch. Die Anzeige des Plugins nennt es umgekehrt.
- **Schwelle (ID 12):** unter −45 dB ist die Skala nicht linear. Der Fall mit „−60 dB“ stand in
  Wahrheit auf −56,0 dB (Anzeige); der Kanal-EQ wurde dort mit −56 dB gemessen.
- **Leiser Kamm als Sonde taugt im spektralen Band nicht.** Neben einem lauten Ton mischt die
  Regelung dessen Energie auf die Kammfrequenzen; die Sonden lesen dann bis +20 dB. Für die
  spektrale Dynamik wurden deshalb im zweiten Lauf Nebentöne mit −52 dBFS benutzt.

Nicht gemessen: Auslösung über den externen Sidechain-Eingang (der Messplatz konnte das erst, als
beide Läufe verbraucht waren) und EQ Match (läuft nur im Fenster des Vorbilds).

## 2. Was das Vorbild tut

### 2.1 Kennlinie (M)

Über der Schwelle wandert der Gain der Bandmitte mit **1 dB je dB Pegel**, bis die volle Dynamik
erreicht ist: bei Absenkung hält das Band den Pegel fest wie ein Begrenzer, bei Anhebung steigt der
Ausgang mit 2 dB je dB. Unten ein quadratisches Knie, oben ein harter Abschluss. Anhebung und
Absenkung sind spiegelgleich. Eingestellter Gain und Dynamik addieren sich in dB. Die Kurve hängt
nicht von der Schwelle ab und nicht von der Frequenz (30 Hz bis 6 kHz).

`Betrag = min(Knie(Pegel − Schwelle, W), |Dynamik|)` mit dem üblichen Knie der Breite W
(0 unter −W/2, Gerade ab +W/2, dazwischen `(d + W/2)² / 2W`). Der Pegel ist die Spitze des Tons.

![Kennlinie](bilder/kennlinie.png)

### 2.2 Breite des Knies (M)

Das Handbuch sagt nur, das Knie hänge vom Band und von der Dynamik ab. Gemessen (62 Kennlinien in
0,5-dB-Schritten, jede auf 0,01 dB mit einem quadratischen Knie beschrieben):

`W = A(Q) + 0,047 · Dynamik²` (dB)

| Q am Vorbild | 0,1 | 0,2 | 0,3 | 0,5 | 0,71 | 1 | 1,41 | ab 2 |
|---|---|---|---|---|---|---|---|---|
| A in dB | 18,0 | 17,0 | 13,5 | 9,25 | 6,45 | 3,9 | 2,97 | 2,95 |

Shelf bei 1 kHz: A = 11,0 dB (Tiefen) und 8,75 dB (Höhen), bei jeder Flanke und Güte. Bei
12 kHz mit Q 1 ist das Knie so schmal wie sonst ab Q 1,41 (6,75 statt 7,7 dB bei −9 dB Dynamik).

![Knie über der Güte](bilder/knie.png)

### 2.3 Wie das Band seinen Gain bewegt (M)

Das Band entwirft kein Filter mit wanderndem Gain. Es **mischt zwischen zwei festen Filtern**, dem
mit dem eingestellten Gain und dem mit Gain + Dynamik: `H = H0 + m · (H1 − H0)`. `m` ist so gewählt,
dass die Bandmitte in dB der Kennlinie folgt. Belegt durch einen Kamm aus 121 Tönen mit je
−100 dBFS neben dem auslösenden Ton:

| Fall | Glocke mit halbem Gain | Mischung | 
|---|---|---|
| halb geregelt (−6 von −12 dB) | bis 0,97 dB daneben | bis 0,11 dB |
| halb geregelt, Anhebung +12 dB | bis 1,03 dB | bis 0,22 dB |
| Gain +6 dB, Dynamik −12 dB, halb (Mitte 0 dB) | bis 0,99 dB (wäre flach) | bis 0,12 dB |

Bei halber Regelung ist die Kurve also schmaler als eine Glocke mit halbem Gain, und mit Gain +6 dB
und halber Dynamik −12 dB ist sie nicht flach (−1,0 dB eine Oktave neben der Mitte). Nebenbei:
Q 1 am Vorbild ist die Glocke des Kanal-EQ mit Q 0,7071 (Abweichung 0,02 dB über 100 Hz bis 10 kHz).

![Form bei halber Regelung](bilder/form.png)

### 2.4 Detektor (M)

Bestimmt aus dem Pegel, bei dem ein Ton der Frequenz f das Band zur Hälfte auslöst (72 Kennlinien
mit Sonde in der Bandmitte):

- **Glocke:** Bandpass zweiter Ordnung bei der Bandfrequenz, Güte **1,073 · Q**. Bei Q 1: −5,55 dB
  eine Oktave daneben, −20,5 dB bei 100 Hz, −26,6 dB bei 50 Hz (6 dB je Oktave).
- **Shelf:** Tief- bzw. Hochpass zweiter Ordnung bei der Shelf-Frequenz, gleiche Güte, **bei jeder
  Flanke des Shelfs** (6, 12, 24, 48 dB/Okt gemessen).
- **Auslöser „Free“:** Hochpass an der unteren und Tiefpass an der oberen Grenze, beide zweiter
  Ordnung (−1,8 dB an der Grenze, 12 dB je Oktave); das Bandfilter entfällt. Mit den Grenzen
  10 Hz und 20 kHz hört der Detektor alles gleich laut. Zwischen den Grenzen ist er flach
  (400 … 2500 Hz: 0,0 dB bei 800 Hz, 1 kHz und 1,5 kHz), obwohl zwei Filter mit dieser Ecke
  dort zusammen 0,45 dB anheben würden.
- Unabhängig von der Dynamik (−3, −12, +12 dB gemessen).

### 2.5 Zeiten (M)

Die Prozente des Vorbilds sind Zeitkonstanten, die von Band und Regler abhängen, nicht vom Signal:

- **Attack ist ein einzelner Pol auf dem Gain in dB.** Die Zeit hängt nicht von der Sprunghöhe ab
  (3 bis 40 dB über der Schwelle: 3,3 bis 4,1 ms bei 50 %) und nicht von der Dynamik.
  `τ = τ_kurz + p⁴ · (τ_lang − τ_kurz)` mit dem Reglerstand p (0 … 1). In 5-%-Schritten auf 2 % bestätigt:

  | Attack | 0 % | 25 % | 50 % | 75 % | 100 % |
  |---|---|---|---|---|---|
  | 1 kHz, Q 1 | 1,08 ms | 1,22 ms | 3,38 ms | 12,8 ms | 38,3 ms |

  `τ_lang` hängt von einer wirksamen Frequenz ab (Bandfrequenz mal Faktor der Güte): 110 ms unter
  30 Hz, 93 ms bei 100 Hz, 60 ms bei 300 Hz, 38 ms bei 1 kHz, 27 ms bei 3 kHz, 20 ms bei 12 kHz.
  Der Faktor ist Q bis Q 1, darüber 2,3 (Q 3), 3,1 (Q 10), 3,9 (Q 40). `τ_kurz`: 4,45 ms (Q 0,1),
  3,4 ms (Q 0,3), 1,07 ms (Q 1), 0,12 ms (Q 3). Shelf bei 1 kHz: Tiefen 2,7 / 9,2 / 106 ms, Höhen
  2,2 / 3,7 / 27 ms (0 / 50 / 100 %).
- **Vor Attack und Release hält das Ziel der Regelung kurz.** Fällt der Pegel, gibt das Ziel
  (der Betrag in dB, den die Kennlinie verlangt) nicht sofort nach, sondern mit einer festen
  Zeit von rund 11 ms bei 1 kHz (9,2 … 12,1 ms über Sprunghöhen von 3 bis 40 dB, Dynamik −3 bis
  +12 dB und alle Stände von Attack und Release). Nach oben springt es sofort. Bei tiefen
  Frequenzen hält es länger (aus dem Rücklauf: 17 ms bei 300 Hz, 28 ms bei 100 Hz, 45 ms bei
  30 Hz; ein großer Teil davon ist das Ausklingen des Detektorfilters).
- **Der Attack läuft diesem gehaltenen Ziel nach.** Nach einem Stoß von 2 ms bei Attack 100 %
  steigt die Minderung deshalb noch 15 ms weiter (von 0,7 auf 2,4 dB), bis sie das fallende Ziel
  trifft.
- **Release hat zwei Pole dahinter.** Nach langem Halten ist der Rücklauf die Antwort dreier Pole
  hintereinander (Halten, langsam, schnell; S-förmig), unabhängig von Höhe, Dynamik und Attack.
  Mit dem Haltezustand davor passt das bei jedem Reglerstand auf 0,03 dB:

  | Release | 0 % | 20 % | 30 % | 50 % | 70 % | 80 % | 100 % |
  |---|---|---|---|---|---|---|---|
  | langsamer / schneller Pol | 110 / 0,4 ms | 132 / 8 ms | 164 / 19 ms | 244 / 47 ms | 330 / 79 ms | 420 / 112 ms | 616 / 183 ms |

  Beide wachsen **stückweise linear** über dem Regler, mit Knicken bei 1/7, 5/14 und 5/7 des
  Wegs (in 5-%-Schritten gemessen), nicht mit dem Quadrat. Unter 1 kHz ist der schnelle Pol
  länger (100 Hz: 1,4-fach, 30 Hz: 1,5-fach); beim Tiefen-Shelf sind beide rund 10 % länger.
- **Wie lange die Minderung anlag und wie der Attack steht, bestimmt den Rücklauf.** Der langsame
  Zustand lädt sich aus dem gehaltenen Ziel, und zwar je nach Attack verschieden schnell: mit
  **127 ms bei Attack 0 %, 56,5 ms bei 50 % und 50,5 ms bei 100 %** (Stöße von 2, 10, 50 und
  250 ms bei sechs Paaren von Attack und Release; mit diesen drei Zahlen passen alle Rückläufe
  auf 0,5 dB, Effektivwert 0,16 dB). Bei Attack 0 % ist er nach 250 ms erst zu 88 % geladen.
  Zwischen 0 % und 50 % gibt es keine Messung.
- **Nahe der halben Abtastrate ist das Vorbild schneller und sein Knie enger.** Bei 12 kHz
  (48 kHz Abtastrate) braucht der Attack bei 0 % nur 3,1 / 2,0 / 0,8 ms (Q 0,1 / 0,3 / 1) statt
  4,4 / 3,3 / 1,0 ms bei 3 kHz, und das Knie bei Q 1 ist so breit wie sonst ab Q 1,41.

![Attack](bilder/attack.png)
![Release](bilder/release.png)
![Stöße](bilder/stoesse.png)

### 2.6 Automatische Schwelle (M)

Zugeklapptes Feld (ID 11 = 1) und Schwelle auf „Auto“ verhalten sich gleich.

- **Gleichbleibender Pegel bekommt die volle Dynamik.** Die Schwelle liegt die volle Dynamik unter
  einem Bezugspegel, der dem Pegel im Band folgt. Aus der Stille mit −20, −30 oder −40 dBFS:
  −11,99 dB von −12, und das bleibt so (20 s).
- **Wird es leiser, lässt das Band nach, bis der Bezugspegel nachgekommen ist.** 10 dB leiser:
  −3,7 dB nach 1 s, −6,3 dB nach 3 s, −8,8 dB nach 5 s, wieder −12 dB nach gut 8 s. Der Bezugspegel
  fällt mit 0,8 dB/s bei 1 dB Abstand bis 1,85 dB/s bei 18 dB Abstand und kommt genau an. Wird es
  wieder lauter, steht sofort wieder die volle Dynamik.
- **Boden:** Der Bezugspegel zählt nie tiefer als −40 dBFS. Leises Material bleibt unbearbeitet:
  aus der Stille bei −50 dBFS −2,5 dB (nur der Anfang des Knies), bei −60 dBFS nichts. Bei −24 dB
  Dynamik entsprechend −14,0 dB bei −50 dBFS: Die Regel gilt für jede Dynamik.
- Der Zustand überlebt das Zurücksetzen des Plugins zwischen den Fällen. Messungen, die nicht mit
  langer Stille beginnen (im ersten Lauf: `k6_*`, `a2_*`, `a4_*`), zeigen deshalb am Anfang den
  Rest des vorigen Falls.

![Automatische Schwelle](bilder/automatik.png)

### 2.7 Verzerrung bei aktivem Band (M)

THD eines Tons in der Mitte der Kennlinie (6 dB über der Schwelle), Attack und Release 50 % / 0 %:

| Ton | Vorbild 50 % | Vorbild 0 % | Kanal-EQ 50 % | Kanal-EQ 0 % |
|---|---|---|---|---|
| 100 Hz | −73,5 dB | −42,1 dB | −165 dB | −165 dB |
| 1 kHz | −102,6 dB | −73,3 dB | −177 dB | −177 dB |
| 5 kHz | −119,2 dB | −100,0 dB | −179 dB | −179 dB |

Der Pegel des Vorbilds hat Welligkeit mit der doppelten Tonfrequenz, die bei schnellen Zeiten in
den Gain durchschlägt. Der Kanal-EQ bildet die Hüllkurve aus Bandpass und seinen um 90° gedrehten
Ausgängen (`b² − t·h`), für einen Ton ohne Welligkeit: Hier ist er sauberer als das Vorbild, und
das soll so bleiben.

### 2.8 Spektrale Dynamik (B, M)

Handbuch (B): Ein spektrales Band regelt nur die Frequenzen im Band, die über der Schwelle liegen.
Regler wie beim dynamischen Band, dazu „Spectral Density“ (wie eng) und „Spectral Tilt“ (3 dB je
Oktave auf dem Auslöse-Spektrum). Es rechnet immer linearphasig; die Auflösung ist die der
linearen Phase, „Very High“ und „Maximum“ gehen nicht.

- **Latenz:** 3072 / 5120 / 9216 Samples bei Low / Medium / High, gleich in „Zero Latency“,
  „Natural Phase“ und „Linear Phase“ (dort teilt sich das Band die Verzögerung des Modus). Ein
  normales dynamisches Band: 0.
- **Kennlinie je Frequenz:** 1 dB je dB **ohne Knie**, Abschluss bei der vollen Dynamik. Ein Ton
  liest sich 0,65 dB unter seiner Spitze (Schwelle −40 dBFS wirkt ab −39,35 dBFS).
- **Gewicht des Bands:** Neben der Bandmitte regelt das Band weniger. Ein lauter Ton (0 dBFS)
  bekommt bei 1 kHz −12,0 dB, bei 800 Hz −9,5 dB, bei 500 Hz und 2 kHz −3,8 dB, bei 3 kHz −1,8 dB
  und unter 300 Hz oder über 4 kHz nichts. Das Gewicht hängt nur davon ab, welchen Anteil der
  vollen Dynamik die Kurve des Bands an der Stelle hat (Q 0,3, 1, 4 und Tiefen-Shelf: dieselbe
  Funktion), und endet bei einem Anteil von rund 0,2.
- **Auslöser:** Die Schwelle eines Tons neben der Mitte liegt höher, und zwar um die Dämpfung des
  Detektor-Bandpasses aus 2.4 (auf 1 dB). „Tilt“: +6,0 dB bei 250 Hz, −6,0 dB bei 4 kHz, 0 bei 1 kHz.
- **Trennschärfe:** Um einen lauten Ton wird ein Bereich mitgeregelt, dahinter abrupt nichts
  mehr. Der Bereich reicht bei 1 kHz (Mitte zwischen dem letzten mitgeregelten und dem ersten
  freien Nebenton, am Gerät nachgestellt) von −135 bis +162 Hz (Density 0 %), ±120 Hz (25 %),
  −92 bis +90 Hz (50 %), −76 bis +120 Hz (75 %), −55 bis +73 Hz (100 %): **nicht immer gleich
  weit nach beiden Seiten**. Bei 250 Hz −45 / +65 Hz, bei 4 kHz ±250 Hz (50 %); er wächst wie
  `f + 850 Hz`. Auflösung „Low“: −135 / +145 Hz. Ein Ton zählt nur ganz nah (±40 / ±20 / ±12 Hz
  bei 0 / 50 / 100 %) mit seinem vollen Pegel, im Rest des Bereichs mit **rund 3,5 dB Abschlag**:
  Ist er 20 dB oder mehr über der Schwelle, wird alles bis zum Rand gleich stark mitgeregelt;
  ist er nur 10 dB darüber, bekommen Nebentöne 50 Hz daneben 6 statt 10 dB. Ein zweiter Ton
  300 Hz daneben bleibt unberührt, auch wenn er selbst knapp über der Schwelle liegt.
- **Zeiten:** In den ersten 85 ms nach einem Sprung überlagern sich die Fenster, dort ist der
  Verlauf kein Maß. Aus den Ausläufen danach: Attack 50 % rund 16 ms, 100 % rund 150 ms (0 % in
  einem Spektrum fast da); Release 0 % rund 40 ms, 50 % rund 250 ms, 100 % rund 700 ms. Das
  Vorbild setzt 10 bis 25 ms später ein und lässt 30 ms und mehr früher los, als es ein
  Detektor mit dem Fenster der Bearbeitung täte: Sein Detektor sieht also kürzer.
- **Automatik:** wie beim dynamischen Band (gleichbleibend voll, nach 20 dB Abfall frei und dann
  langsam zurück); der Boden liegt 4 dB tiefer (−50 dBFS aus der Stille: −5,4 dB).
- **Verzerrung:** THD −78 dB bei 1 kHz, −57 dB bei 100 Hz (voll geregelt); THD+N −29 dB bzw.
  −25 dB, also deutliche Anteile neben den Obertönen.

![Spektral](bilder/spektral.png)
![Spektral: Zeiten](bilder/spektral_zeiten.png)

## 3. Was im Kanal-EQ gebaut ist

Drei Modi je Band (`EqBand::dyn_modus`):

| Modus | Was er tut |
|---|---|
| Klassisch | wie vor OSY-59 (eigener Entwurf, Attack und Release in ms). Bänder aus alten Projekten stehen hier und rechnen Bit für Bit wie vorher (Prüfsummentest `fahrten_ohne_umbau_rechnen_bitgleich_wie_vor_ge17`). |
| Band | das Verhalten aus Abschnitt 2.1 bis 2.6: `eq/dynamik.rs` (Kennlinie, Knie, Zeiten, Automatik als Tabellen aus der Messung) und `eq/bandregler.rs` (Detektor, Mischung zweier fester Filter). Neue Bänder stehen hier. |
| Spektral | Abschnitt 2.8: `eq/spektral.rs`, eine Stufe hinter den Bändern mit überlappten Spektren (Fenster 2048 / 4096 / 8192, alle Fenster/8 Samples ein neues). Sie rechnet nur die Änderung: Regelt nichts, ist der Ausgang der verzögerte Eingang Bit für Bit. |

Dazu der freie Auslöser je Band (Grenzen in Hz) in beiden neuen Modi und der EQ-Angleich als
Rechnung (`eq/angleich.rs`, Abschnitt 6). Seit dem zweiten Schritt (Abschnitt 8): „Band
abhören“ und „Auslöser abhören“ (`eq/abhoerer.rs`), „Dynamik umgehen“ je Band und die Anzeige der
Dynamik (`eq/anzeige.rs`).

### Verhalten in den drei Phasenmodi (Q1)

| Phasenmodus | Latenz ohne / mit spektralem Band (48 kHz, Auflösung Mittel) | Klassisch | Band | Spektral |
|---|---|---|---|---|
| Ohne Latenz | 0 / 4096 | wie bisher | regelt ohne Verzug (neuer Wert alle 4 Samples) | regelt mit Vorgriff aus dem eigenen Fenster |
| Natürliche Phase | 320 / 4416 | wie bisher, die Faltung korrigiert dahinter die Phase | wie „Ohne Latenz“; die Dynamik läuft mit durch die Phasenkorrektur | vor der Faltung, zeitgleich mit ihrer Quelle |
| Lineare Phase | 5120 / 9216 | der Versatz geht in den Kern, der neu gebaut wird (rund 50 ms Verzug bei Mittel) | **ohne Verzug:** Der Regler mischt vor der Faltung gegen den Durchlass (Filter mit der Dynamik als Gain); die Bandmitte hat genau Gain + Versatz. Der dynamische Anteil ist dabei minimalphasig. | vor der Faltung; ist selbst linearphasig |

Die Latenz der spektralen Stufe (ein Fenster: 2048 / 4096 / 8192 bei Niedrig / Mittel / Hoch, bei
88,2 und 96 kHz das Doppelte; über „Hoch“ bleibt es bei 8192) **kommt zur Latenz des Phasenmodus
dazu**. Am Vorbild ist das nicht so (dort 5120 in jedem Modus). Die Auflösung ist die eine
Einstellung des EQ, wie am Vorbild. Getestet: `dynamik_in_den_drei_phasenmodi`,
`latenz_gemeldet_und_gemessen` (Spitze eines Impulses liegt genau bei der gemeldeten Latenz).

## 4. Abgleich

Der Kanal-EQ lief mit denselben 798 Fällen durch denselben Messplatz und dieselbe Auswertung
(Güte umgerechnet: Q/√2 für jede Art; der Messplatz legt Bänder im aktuellen Rechenstand an).
Jeder Fall einzeln: [`abgleich.md`](abgleich.md). Stand: nach dem zweiten Schritt; was sich gegenüber
dem ersten geändert hat, steht in Abschnitt 8.

### Modus „Band“

| Was | Fälle | größte Abweichung | mittlere |
|---|---|---|---|
| Kennlinie über der Dynamik, ±1 … ±30 dB (`k1`) | 18 | 0,04 dB | 0,01 dB |
| Schwelle −56 … −10 dB, Gain + Dynamik (`k2`, `k3`) | 11 | 0,01 dB | 0,01 dB |
| Knie über Güte, Dynamik, Frequenz, Shelf (`k_knie`) | 62 | 0,19 dB | 0,06 dB |
| Frequenz und Güte in der Bandmitte, Shelfs (`k4`, `k5`) | 8 | 0,16 dB | 0,04 dB |
| Kurve bei halber und voller Regelung, Kamm aus 121 Tönen (`n`) | 4 | 0,22 dB | 0,14 dB |
| Detektor Glocke, Q 0,3 / 1 / 4, 50 Hz … 12 kHz (`d_q*`, `d_dyn`) | 47 | 0,22 dB | 0,04 dB |
| Detektor Shelf, Flanke 6 … 48 dB/Okt (`d_tief`, `d_hoch`) | 42 | 1,32 dB | 0,12 dB |
| Auslöser frei (`f_*`) | 22 | 0,52 dB | 0,09 dB |
| Attack, Verlauf über die ganze Zeit (`z1`, `z3`, `z4`) | 20 | 0,22 dB | 0,07 dB |
| Release, Verlauf (`z2`) | 6 | 0,11 dB | 0,07 dB |
| Attack-Raster: 6 Frequenzen × 6 Güten × 5 Stände und mehr (`z_att`) | 216 | 3,00 dB | 0,27 dB |
| Release-Raster (`z_rel`) | 47 | 7,65 dB | 0,31 dB |
| Frequenz 40 Hz … 12 kHz, Güte 0,3 und 10, Shelf (`z5`, `z6`, `z8`) | 16 | 0,60 dB | 0,15 dB |
| Stöße von 2 bis 250 ms (`z_stoesse`, `z10`) | 8 | 1,17 dB | 0,56 dB |
| Automatik aus der Stille (`a_aus`) | 6 | 0,22 dB | 0,10 dB |
| Automatik, Pegelfolge über 90 s (`a_folge`) | 10 | 0,68 dB | 0,25 dB |
| Automatik, kurze Abfälle um 2 … 22 dB (`a_abfall`) | 7 | 3,17 dB | 0,65 dB |

Zeiten als Zahl: Die Zeit bis 63 % beim Attack stimmt über 390 Sprünge im Median auf 0,3 %
(90 % der Fälle zwischen −4 % und +5 %), die Zeit bis zur Hälfte beim Release über 53 Sprünge im
Median auf 1,0 % (90 % zwischen −3 % und +11 %).

Die großen Zahlen in den Rastern sind Augenblickswerte im Übergang bei sehr schmalen Bändern
(Q 40: Der Bandpass des Detektors schwingt ein, die Verläufe unterscheiden sich kurz um bis zu
3 dB, die Zeit bis 63 % stimmt dabei auf 0,4 %) und im Rücklauf bei Q 40 (Ausklingen des Filters).

### Spektral

Verglichen im eingeschwungenen Zustand des lauten Abschnitts (im Übergang unterscheiden sich
Latenz und Vorgriff, der Verlauf ist dort kein Maß).

| Was | Fälle | größte Abweichung | mittlere |
|---|---|---|---|
| Kennlinie eines Tons, Dichte 0 / 50 / 100 % (`s1`) | 3 | 0,84 dB | 0,30 dB |
| Gewicht über die Frequenz, Q 0,3 / 1 / 4 und Tiefen-Shelf (`s_gewicht`) | 51 | 2,08 dB | 0,08 dB |
| Schwelle neben der Mitte, Neigung (`s_schwelle`, `s4`) | 11 | 0,65 dB | 0,38 dB |
| Ton in der Mitte bei allen Einstellungen (`s2`, `s3`, `s7`, `s_zeiten`, `s_auto`) | 35 | 5,71 dB (ein Fall, 100 Hz) | 0,18 dB |
| Nebentöne, 20 Abstände je Einstellung (`s_neben`) | 105 | 6,47 dB | 1,17 dB |
| dichtes Spektrum mit einer Spitze (`s5`) | 3 | 6,18 dB | 3,63 dB |
| THD mit regelndem Band, 100 Hz / 1 kHz / 5 kHz (`h_spektral`) | 6 | Verstärkung 0,80 dB; THD −77,8 statt −77,9 dB (1 kHz), −58,4 statt −57,3 dB (100 Hz) | |

Bei den Nebentönen ist die Tiefe der Absenkung im geregelten Bereich auf 0,3 dB gleich (1 kHz:
−10,1 gegen −10,5 dB), bei 4 kHz stimmen alle 20 Abstände auf 0,1 dB. Die großen Einzelwerte sind
Töne genau an der Kante des Bereichs, die das eine Gerät noch mitnimmt und das andere nicht mehr.

### Latenz

| Fall | Vorbild | Kanal-EQ |
|---|---|---|
| dynamisches Band, Modus „Band“ | 0 | 0 |
| spektral, Auflösung Niedrig / Mittel / Hoch | 3072 / 5120 / 9216 | 2048 / 4096 / 8192 |
| spektral in natürlicher Phase | 5120 | 4416 |
| spektral in linearer Phase, Mittel | 5120 | 9216 |

### Verzerrung im Modus „Band“

THD in der Mitte der Kennlinie: Kanal-EQ unter −160 dB bei 100 Hz, 1 kHz und 5 kHz, mit 50 % wie
mit 0 %; Vorbild −42 bis −119 dB (Tabelle in 2.7).

## 5. Was nicht angeglichen ist

| Was | Zahl | Grund |
|---|---|---|
| Rücklauf nach kurzen Stößen | bis 0,8 dB (vorher 4,7 dB) | Seit dem zweiten Schritt nachgebaut (Halten, Ladezeit je Attack). Offen: wie die Ladezeit zwischen Attack 0 % und 50 % verläuft (keine Messung; hier gleitend) und ob sie von Frequenz und Güte abhängt (nur 1 kHz, Q 1 gemessen). |
| Attack bei Q 40 unter 1 kHz | Verlauf kurz bis 3,0 dB daneben, Zeit bis 63 % auf 0,4 % gleich | Der schmale Bandpass des Detektors schwingt ein; die beiden Geräte tun das nicht im selben Takt. |
| Detektor der Shelfs weit neben der Ecke | 1,3 dB (Tiefen-Shelf 1 kHz, Ton 50 Hz), 1,0 dB (Höhen-Shelf, Ton 12 kHz) | Die Sondentöne der Messung (−80 dBFS nahe der Ecke) zählen in der Hüllkurve des Tief- und Hochpasses stärker, als es ihrer Leistung entspricht (Abschnitt 8.3); nahe der halben Abtastrate kommt die Verzerrung der Frequenzachse im Filter dazu. |
| Auslöser frei 2000 … 8000 Hz, Ton eine Oktave unter der Grenze | 0,5 dB weniger empfindlich | zwei Messpunkte für diesen Bereich; im Bereich 400 … 2500 Hz stimmen alle 13 Frequenzen auf 0,3 dB |
| Auslöser frei, obere Grenze 20 kHz, Ton 12 kHz | 2,0 dB empfindlicher | Am Vorbild fällt der offene Auslöser zu den Höhen hin ab (−0,2 dB bei 4 kHz, −1,8 dB bei 12 kHz); ein Punkt, kein Gesetz. |
| Automatik bei gemischtem Signal (`a2`, `a4`, `k6` aus dem ersten Lauf) | nicht vergleichbar | Diese Fälle begannen nicht mit Stille; das Vorbild trägt den Zustand des vorigen Falls hinein. Der zweite Lauf mit definiertem Anfang stimmt (Tabelle). |
| Automatik: wie schnell der Bezugspegel einem lauteren Pegel folgt | nicht gemessen, hier 100 ms (A) | Am Vorbild war er nach 10 s angekommen; kürzere Zeiten standen in keiner Reihe. |
| Automatik bei langsamen Reglern, kurzer Abfall | bis 3,2 dB für rund 1 s (Attack und Release 100 %) | Zusammenspiel aus langsamem Release und fallendem Bezugspegel; mit 50 % stimmt es auf 0,6 dB. |
| Spektral bei 100 Hz | Ton −11,3 statt −11,9 dB, Nachbarn bis 5 dB daneben | Bei Auflösung Mittel liegen die Linien 11,7 Hz auseinander; unter 150 Hz deckt die Hauptkeule des Fensters mehr ab als der geregelte Bereich des Vorbilds. |
| Spektral, dichtes Spektrum | neben der Bandmitte bis 1,1 dB weniger Absenkung, mit Automatik bis 6 dB an einzelnen Linien | Ein einzelner Ton neben der Mitte löst am Vorbild später aus (Dämpfung des Detektors), ein dichtes Spektrum nicht. Hier gilt die Dämpfung immer. Welche Regel das Vorbild anwendet, geben die Messungen nicht her. |
| Spektral, Zeiten | Attack 50 %: −8,6 statt −7,1 dB nach 5 ms (erster Schritt: −7,5; zwischenzeitlich mit richtiger Zeitkonstante und langem Fenster −11,1); Release 50 %: −5,5 statt −4,0 dB nach 200 ms | Der Detektor sieht jetzt mit halbem Fenster (43 ms bei Mittel); er setzt noch rund 5 bis 10 ms früher ein und lässt später los als das Vorbild. Ein noch kürzeres Fenster löst die Frequenz zu grob auf. Ein dichteres Raster der Spektren (alle 5,3 statt 10,7 ms) würde den Verlauf glätten, aber nicht verschieben; es kostet das Doppelte (Abschnitt 8.6). |
| Spektral, Rand des mitgeregelten Bereichs | einzelne Nebentöne genau am Rand bis 6,5 dB, im Mittel 1,2 dB (vorher 9,3 / 1,6 dB) | Die Nebentöne der Messung liegen 20 bis 50 Hz auseinander; genauer ist der Rand nicht bekannt. Bei 0 dBFS (40 dB über der Schwelle) reicht der Bereich am Vorbild weiter (bis +150 Hz), hier nicht. |
| Spektral, Latenz | 4096 statt 5120 Samples; in linearer Phase 9216 statt 5120 | Die Stufe braucht ein Fenster. Am Vorbild teilt sich das spektrale Band die Verzögerung der linearen Phase; hier kommt sie dazu, weil die Stufe eigenständig hinter den Bändern sitzt. |
| Spektral: Gain des Bands | minimalphasig statt linearphasig | Der eingestellte Gain eines spektralen Bands bleibt ein gewöhnliches Band der Kette. |
| Sidechain von außen | am Vorbild nicht gemessen | Der Messplatz bekam den Sidechain-Eingang erst, als beide Läufe verbraucht waren. Am Kanal-EQ ist die Sidechain in beiden neuen Modi getestet. |
| EQ Match | kein Vergleich | läuft nur im Fenster des Vorbilds |

## 6. EQ-Angleich

Reine Rechnung in `eq/angleich.rs`, kein Vorbild messbar. Ablauf wie im Handbuch (B): zwei
Langzeitspektren (Welch, Hann, 8192 Punkte), Differenz ohne Pegelunterschied (gewichteter Median),
`n` Bänder (Glocken, höchstens je ein Tiefen- und Höhen-Shelf) nach kleinstem Fehlerquadrat in dB.

| Prüfung | Ergebnis |
|---|---|
| eine Glocke zurückgewinnen (4 Fälle) | Frequenz, Gain, Q auf 0,1 %; Fehler unter 0,001 dB |
| fünf bekannte Bänder (2 Shelfs, 3 Glocken) mit n = 5 | mittlerer Fehler unter 0,05 dB, größter unter 0,2 dB |
| n = 1 … 24 auf einer Kurve aus acht Bändern | Fehler fällt nie; alle Bänder in ihren Grenzen |
| 30 s rosa Rauschen durch den EQ (4 Bänder), aus den Spektren mit n = 4 | mittlerer Fehler 0,13 dB, größter Abstand zur wahren Kurve 0,39 dB |
| flache Kurve, NaN/Inf in der Kurve, Bereich ohne Gewicht | keine Bänder bzw. endliche Bänder, die Glocke kommt trotz Störung zurück |

## 7. Nachmachen

```
# Messreihe erzeugen, Vorbild messen (je ein Plugin-Start), auswerten
python3 tools/messplatz/q2_reihe.py proq4 target/messplatz/q2/proq4
python3 tools/messplatz/q2_reihe.py proq4 target/messplatz/q2/proq4b --lauf2
DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x target/release/osynth-messplatz reihe target/messplatz/q2/proq4/reihe.json
python3 tools/messplatz/q2_auswerten.py target/messplatz/q2/proq4 docs/messungen/messplatz/q2-eq-dynamik/referenz
# dasselbe mit `eigen` statt `proq4` für den Kanal-EQ, dann
python3 tools/messplatz/q2_vergleich.py docs/messungen/messplatz/q2-eq-dynamik/referenz <eigen-ergebnisse> docs/messungen/messplatz/q2-eq-dynamik
```

Die Rohdaten eines Laufs sind rund 6,5 GB; sie liegen unter `target/` und gehören nicht ins Repo.

## 8. Zweiter Schritt (2.12.2026)

Ohne neuen Lauf am Vorbild: alles aus den Rohdaten der beiden Läufe und den Referenzdaten. Der
Kanal-EQ lief danach erneut mit allen 798 Fällen durch den Messplatz.

### 8.1 Vorher und nachher

| Was | Fälle | größte Abweichung vorher → nachher | mittlere vorher → nachher |
|---|---|---|---|
| Stöße von 2 bis 250 ms (`z_stoesse`) | 6 | 4,66 → 0,71 dB | 2,74 → 0,49 dB |
| Stöße, erster Lauf (`z10`) | 2 | 1,28 → 1,17 dB | 1,19 → 0,75 dB |
| Release nach langem Halten (`z2`) | 6 | 0,42 → 0,11 dB | 0,18 → 0,07 dB |
| Release-Raster über Frequenz und Güte (`z_rel`) | 47 | 7,65 → 7,65 dB (Ausklingen bei Q 40) | 0,49 → 0,31 dB |
| Attack-Raster (`z_att`) | 216 | 3,00 → 3,00 dB (Q 40) | 0,31 → 0,27 dB |
| darin 12 kHz, Q 0,1 / 0,3 / 1, alle Stände | 15 | 2,41 → 0,15 dB | 0,89 → 0,14 dB |
| Frequenz 40 Hz … 12 kHz (`z5`) | 10 | 0,75 → 0,21 dB | 0,33 → 0,11 dB |
| Knie, auch Shelf mit Q 0,4 und 1,2 (`k_knie`) | 62 | 0,40 → 0,19 dB | 0,07 → 0,06 dB |
| Auslöser frei 400 … 2500 Hz (`f_400`) | 13 | 0,52 → 0,18 dB | 0,17 → 0,07 dB |
| Detektor Höhen-Shelf (`d_hoch`) | 21 | 1,63 → 1,00 dB | 0,24 → 0,11 dB |
| Detektor Tiefen-Shelf (`d_tief`) | 21 | 0,58 → 1,32 dB (ein Fall, siehe 8.3) | 0,18 → 0,13 dB |
| Spektral: Nebentöne (`s_neben`) | 105 | 9,25 → 6,47 dB | 1,56 → 1,17 dB |
| Spektral: Gewicht über die Frequenz (`s_gewicht`) | 51 | 2,10 → 2,08 dB | 0,12 → 0,08 dB |

Zeit bis 63 % beim Attack über 390 Sprünge: Median des Verhältnisses 1,008 → 1,003, 90 % der
Fälle zwischen 0,96 und 1,05 (vorher bis 1,10).

### 8.2 Zeitglied nach den Stoßmessungen

`eq/dynamik.rs`, `Zeitglied`: vier Zustände hintereinander statt zwei, wie in 2.5 beschrieben
(Halten → Attack → langsamer Zustand mit Ladezeit je Attack → schneller Release). Die Zeiten:
`halten_s`, `laden_s`, `release_s` (Stützstellen statt Quadratgesetz), `attack_s` (mit eigenen
Werten bei 12 kHz). Tests mit den Zahlen der Referenz: 13 Stöße (Länge × Attack × Release) auf
0,6 dB, Rücklauf nach langem Halten bei Release 0 / 50 / 100 % auf 0,12 dB, zehn Stützstellen des
Release-Reglers.

Die Haltezeit ist bei tiefen Frequenzen kleiner eingestellt, als sie sich aus dem Rücklauf des
Vorbilds allein ergibt (16 statt 28 ms bei 100 Hz, 17 statt 45 ms bei 30 Hz): Den Rest bringt das
Ausklingen des Detektorfilters selbst mit. Am Gerät gegen die Rückläufe bei 30 … 300 Hz
abgeglichen (größte Abweichung 0,36 dB bei 30 Hz und Release 0 %, sonst höchstens 0,25 dB).

### 8.3 Hüllkurve des Detektors bei gemischtem Material (eigener Fehler aus dem ersten Schritt)

Der Detektor im Modus „Band“ bildete seine Hüllkurve aus dem Produkt von Tief- und
Hochpass-Ausgang seines Filters (`b² − t·h`). Für einen einzelnen Ton ist das genau die Spitze,
und so wurde am Messplatz gemessen. Bei breitbandigem Material multipliziert sich in `t·h` aber
alles unter dem Band mit allem darüber. Gegen die wahre Hüllkurve (Hilbert) gerechnet:

| Signal | Glocke 1 kHz, Q 1: vorher | nachher | Tiefpass 1 kHz (Shelf): vorher | nachher |
|---|---|---|---|---|
| ein Ton | 0,0 dB | 0,0 dB | 0,0 dB | 0,0 dB |
| rosa Rauschen, Mittel / 99 % | +0,8 / +1,9 dB | 0,0 / −0,1 dB | −5,0 / −3,0 dB | −0,2 / 0,0 dB |
| rosa Rauschen, Glocke mit Q 0,3 | +3,2 / +5,5 dB | 0,0 / −0,3 dB | | |
| Bass 60 Hz und Becken, keine Mitten | +10,0 / +12,2 dB | 0,0 / −0,8 dB | −7,2 / +0,6 dB | −0,1 / +4,0 dB |
| 100 Hz und 5 kHz gleich laut | +6,8 / +10,7 dB | 0,0 / +0,6 dB | −6,4 / −0,2 dB | 0,0 / +3,1 dB |

Jetzt kommt der um 90° gedrehte Anteil aus Tief- und Hochpass je für sich, über ihr geglättetes
Verhältnis geeicht (`eq/bandregler.rs`, Modulkopf „Hüllkurve“). Für einen Ton rechnet das
dasselbe wie vorher (alle Abgleichszahlen gelten weiter, THD im Modus „Band“ weiter unter
−160 dB), bei gemischtem Material stimmt der Mittelwert auf 0,2 dB. Test:
`detektor_shelf_und_frei_ohne_welligkeit` (zwei Töne, vier Filterarten; scheiterte vorher mit
−6,4 dB beim Tiefpass und +6,8 dB beim Bandpass).

Rest: Beim Tief- und Hochpass (Shelf, freier Auslöser) zählen Anteile nahe der Eckfrequenz in
den Spitzen bis rund 4 dB zu stark, wenn ein viel tieferer bzw. höherer Anteil das Signal
bestimmt. Das zeigt sich in einem Messfall (`d_tief_p960`: Ton 50 Hz, Sonden bei 500 Hz … 2 kHz,
1,3 dB). Die klassische Dynamik (alte Projekte) rechnet unverändert; sie mittelt die Leistung
über den Takt und ist davon weniger betroffen.

### 8.4 Güte des Shelfs und Rechenstand

`dynamik::guete_vorbild(typ, stand, q)` kennt jetzt den Rechenstand des Bands
(`EqGueteZaehlung::Vorbild.anzeige_band`): im aktuellen Stand √2 · q für jede Art, nur beim Shelf
aus einem alten Projekt (r521) rund (q/0,7071)². Vorher galt die zweite Regel für jedes Shelf;
bei einem neu angelegten Shelf mit Q 0,4 am Vorbild kam für den Detektor 0,16 statt 0,4 heraus.
Test `dynamisches_shelf_im_aktuellen_rechenstand` (Tiefen- und Höhen-Shelf, Q 0,4 / 0,71 / 1,2
gegen `k_knie_tief_q_*`, `k_knie_hoch_q_*`): vorher −0,01 statt −0,65 dB bei −42 dBFS, jetzt
größte Abweichung 0,19 dB über alle 40 Punkte. Alle Gesetze der Dynamik nehmen die Güte in der
Zählung des Vorbilds entgegen.

### 8.5 Abhören

`eq/abhoerer.rs`; die Oberfläche setzt `Geteilt::abhoeren` (Codes aus `eq::abhoeren_code`).

- **Band abhören:** vom Eingang des EQ der Bereich, auf den das Band wirkt. Glocke, Kerbe,
  Bandpass: Bandpass in der Breite des Bands (12 dB/Okt je Seite); Tiefen-Shelf und Hochpass
  (Low Cut): alles unter der Bandfrequenz; Höhen-Shelf und Tiefpass (High Cut): alles darüber
  (bei den Cuts also das Weggeschnittene, wie im Handbuch des Vorbilds); Kippe, Kipp-Shelf,
  Flache Kippe, Allpass: das ganze Signal. Die anderen Bänder und der Ausgang wirken nicht.
- **Auslöser abhören:** die Quelle der Dynamik (Eingang oder Sidechain; ohne anliegende
  Sidechain der Eingang) durch das Detektorfilter des Dynamik-Modus, also genau das, worauf das
  Band hört (Modus „Band“, Glocke Q 1: −5,5 dB eine Oktave neben der Mitte, wie am Vorbild
  gemessen).
- **Kanalweg:** Mitte auf beiden Kanälen gleich, Seite gegenphasig, Links nur links, Rechts nur
  rechts.
- **Latenz und Zeit:** Der EQ rechnet weiter; der Eingang läuft durch einen Verzug in der Länge
  der gemeldeten Latenz und dann durch das Abhörfilter. Die Latenz ändert sich nie, das
  Abgehörte liegt in jedem Phasenmodus zeitgleich (Test: 10 ms nach dem Einschalten steht der
  verzögerte Eingang Bit für Bit da, auch bei 9216 Samples Latenz). Umblenden in 5 ms; ein
  Wechsel des abgehörten Bands blendet aus, baut um und blendet ein. Frequenz und Güte gleiten.

Tests in `tests/eq_abhoeren.rs` (alle scheiterten ohne den Baustein): je Form, je Kanalweg,
Auslöser in den drei Modi mit und ohne Sidechain, Latenz und Zeitgleichheit in sieben
Aufstellungen (drei Phasenmodi, mit spektralem Band und Charakter), kein Knacken (größter Schritt
0,008 bei einem Ton der Spitze 0,5), neun Blockgrößen von 1 bis 511 gleich, kein Speicher im
Audio-Weg bei 24 Bändern, NaN und Inf.

### 8.6 Rechenzeit

`osynth-messplatz leistung`, 48 kHz, Blöcke von 512 Samples (10,67 ms), 10 s Ton 997 Hz bei
−12 dBFS, Median aus drei Läufen; der Rechner war nebenher belastet.

| Fall | Median je Block | Anteil | 99 % der Blöcke | Anteil |
|---|---|---|---|---|
| kein Band | 2,2 µs | 0,02 % | 2,7 µs | 0,03 % |
| 1 statisches Band | 6,9 µs | 0,06 % | 12,4 µs | 0,12 % |
| 8 statische Bänder | 11,7 µs | 0,11 % | 18,2 µs | 0,17 % |
| Klassisch: 1 dynamisches Band | 49,4 µs | 0,46 % | 84,7 µs | 0,79 % |
| Klassisch: 8 dynamische Bänder | 263,6 µs | 2,47 % | 465,8 µs | 4,37 % |
| **Band: 1 dynamisches Band** | 31,7 µs | 0,30 % | 54,2 µs | 0,51 % |
| **Band: 8 dynamische Bänder** | 214,5 µs | 2,01 % | 369,4 µs | 3,46 % |
| **Spektral Niedrig (Fenster 2048): 1 Band** | 97,8 µs | 0,92 % | 217,9 µs | 2,04 % |
| Spektral Niedrig: 4 Bänder | 144,6 µs | 1,36 % | 306,6 µs | 2,87 % |
| **Spektral Mittel (4096): 1 Band** | 211,8 µs | 1,99 % | 463,5 µs | 4,35 % |
| Spektral Mittel: 4 Bänder | 295,1 µs | 2,77 % | 642,0 µs | 6,02 % |
| **Spektral Hoch (8192): 1 Band** | 208,2 µs | 1,95 % | 472,6 µs | 4,43 % |
| Spektral Hoch: 4 Bänder | 293,7 µs | 2,75 % | 639,9 µs | 6,00 % |

Ein dynamisches Band im Modus „Band“ kostet rund 25 µs je Block mehr als ein statisches (Detektor
und zwei feste Filter). Die spektrale Stufe kostet einen festen Sockel für die Transformationen
(rund 190 µs bei Mittel) und rund 28 µs je weiterem Band; die Arbeit fällt in einem Stück an,
sooft ein neues Spektrum fällig ist (bei Mittel in jedem Block von 512 Samples einmal, bei Hoch
in jedem zweiten doppelt so viel). Ein doppelt so dichtes Raster der Spektren (alle 5,3 ms)
verdoppelt den Sockel auf rund 4 % im Median und 9 % in den Spitzen bei einem Band; die Nähe zum
Vorbild gewinnt dabei nur im Verlauf zwischen zwei Spektren, nicht in der zeitlichen Lage. Es
ist deshalb nicht eingebaut.

### 8.7 Für die Oberfläche

**Dynamik umgehen:** Parameter `eq_param::DYN_UMGEHEN` = `band_ext(platz, 7)`, Schalter, Vorgabe
aus, automatisierbar; Modellfeld `EqBand::dyn_umgehen` (steht nur gesetzt im Projekt). Der Platz
7 liegt direkt unter dem Block 8 … 15, der voll ist. Umgangen bleibt das Band mit seinem
eingestellten Gain, die Dynamik ruht in allen drei Modi (Modus „Band“: blendet in 5 ms aus;
Klassisch: gleitet in 20 ms auf 0; Spektral: über die Fenster). Die Latenz eines spektralen Bands
bleibt, `Anzeige::band_dyn_db` zeigt 0.

**Anzeige:** `osynth_geraete::Anzeige::eq` vom Typ `eq::anzeige::EqAnzeige`, gefüllt nur solange
`Anzeige::analyzer_an` gesetzt ist.

| Lesen | Bedeutung |
|---|---|
| `ausloeser_db(platz) -> f32` | Pegel, auf den die Dynamik des Bands hört, im Augenblick, dBFS; derselbe Maßstab wie die Schwelle. −200 (`KEIN_PEGEL_DB`): keine Dynamik oder umgangen |
| `ausloeser_spitze_holen(platz) -> f32` | größter Wert seit dem letzten Aufruf (setzt zurück) |
| `schwelle_db(platz) -> f32` | wirksame Schwelle in dBFS: die eingestellte oder die automatische im Augenblick |
| `spektral(platz) -> Option<&SpektralKurve>` | Regelung je Frequenz eines spektralen Bands |

`SpektralKurve`: `bereich_hz() -> (von, bis)` (`von == 0`: keine Kurve), `db[i]` für
`i = 0 … SPEKTRAL_PUNKTE − 1` (128), `stand` (zählt jedes neue Spektrum). Die Stützstelle `i`
liegt bei

```text
f(i) = von · (bis / von)^(i / 127)          SpektralKurve::frequenz(von, bis, i)
```

also gleichmäßig über den Logarithmus zwischen der tiefsten und der höchsten Frequenz, die das
Band überhaupt regeln kann. Der Wert ist die Änderung des Gains bei dieser Frequenz in dB **mit
Vorzeichen** (negativ = Absenkung, positiv = Anhebung, 0 = dort regelt gerade nichts), mit
Gain-Skalierung, ohne den eingestellten Gain. Fallen mehrere Spektrallinien auf eine Stützstelle,
zählt die stärkste. Die Kurve des Bands im Augenblick ist die statische Kurve plus dieser Wert.

```rust
let az = &geteilt.anzeige.eq;
let (pegel, schwelle) = (az.ausloeser_db(platz), az.schwelle_db(platz));
if let Some(k) = az.spektral(platz) {
    let (von, bis) = k.bereich_hz();
    if von > 0.0 {
        for i in 0..SPEKTRAL_PUNKTE {
            let (f, db) = (SpektralKurve::frequenz(von, bis, i), k.db[i].lesen());
            // Punkt bei f: statische Kurve des Bands bei f plus db
        }
    }
}
```

Unverändert: `Anzeige::band_dyn_db`, alle bisherigen Parameter-IDs, `eq/angleich.rs`.
