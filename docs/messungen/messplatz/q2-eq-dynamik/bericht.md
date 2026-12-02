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
  10 Hz und 20 kHz hört der Detektor alles gleich laut.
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
- **Release hat zwei Pole.** Nach langem Halten ist der Rücklauf die Antwort zweier Pole
  hintereinander (S-förmig), unabhängig von Höhe, Dynamik, Attack und (über 1 kHz) Frequenz:

  | Release | 0 % | 25 % | 50 % | 75 % | 100 % |
  |---|---|---|---|---|---|
  | langsamer / schneller Pol | 110 / 11 ms | 140 / 31 ms | 236 / 65 ms | 347 / 122 ms | 588 / 213 ms |

  Beide wachsen mit p². Unter 1 kHz ist der schnelle Pol länger (bei 100 Hz etwa 1,6-fach).
- **Wie lange die Minderung anlag, bestimmt den Rücklauf.** Nach einem Stoß von 10 ms fällt die
  Minderung zuerst schnell (6,4 dB nach 50 ms statt 11,3 dB nach langem Halten) und läuft dann
  langsam aus. Das passt zu zwei Zuständen: einem schnellen (Ausgang) und einem langsamen, der sich
  in rund 50 ms lädt und mit dem langsamen Pol fällt; der schnelle fällt mit dem schnellen Pol zum
  langsamen hin.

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
- **Trennschärfe:** Um einen Ton 30 dB über der Schwelle wird ein Bereich fast gleich stark
  mitgeregelt, dahinter abrupt nichts mehr. Halbe Breite bei 1 kHz: etwa ±150 Hz (Density 0 %),
  ±85 Hz (50 %), ±60 Hz (100 %); bei 250 Hz ±50 Hz, bei 4 kHz ±250 Hz (50 %). Auflösung „Low“:
  ±150 Hz statt ±85 Hz. Ein zweiter Ton 300 Hz daneben bleibt unberührt, auch wenn er selbst
  knapp über der Schwelle liegt (er bekommt nur, was ihm selbst zusteht).
- **Zeiten:** Attack 0 % sofort (mit Vorgriff aus der Latenz), 50 % rund 35 ms, 100 % rund 160 ms;
  Release 0 % rund 40 ms, 50 % rund 240 ms, 100 % rund 850 ms.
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
Rechnung (`eq/angleich.rs`, Abschnitt 6).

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
(Güte umgerechnet: Glocke Q/√2, Shelf 0,7071·√Q). Jeder Fall einzeln: [`abgleich.md`](abgleich.md).

### Modus „Band“

| Was | Fälle | größte Abweichung | mittlere |
|---|---|---|---|
| Kennlinie über der Dynamik, ±1 … ±30 dB (`k1`) | 18 | 0,04 dB | 0,01 dB |
| Schwelle −56 … −10 dB, Gain + Dynamik (`k2`, `k3`) | 11 | 0,01 dB | 0,01 dB |
| Knie über Güte, Dynamik, Frequenz, Shelf (`k_knie`) | 62 | 0,40 dB | 0,07 dB |
| Frequenz und Güte in der Bandmitte, Shelfs (`k4`, `k5`) | 8 | 0,25 dB | 0,07 dB |
| Kurve bei halber und voller Regelung, Kamm aus 121 Tönen (`n`) | 4 | 0,22 dB | 0,15 dB |
| Detektor Glocke, Q 0,3 / 1 / 4, 50 Hz … 12 kHz (`d_q*`, `d_dyn`) | 47 | 0,19 dB (Sonde 0,66 dB) | 0,03 dB |
| Detektor Shelf, Flanke 6 … 48 dB/Okt (`d_tief`, `d_hoch`) | 42 | 1,63 dB | 0,21 dB |
| Auslöser frei (`f_*`) | 22 | 0,52 dB | 0,15 dB |
| Attack, Verlauf über die ganze Zeit (`z1`, `z3`, `z4`) | 20 | 0,35 dB | 0,14 dB |
| Release, Verlauf (`z2`) | 6 | 0,42 dB | 0,18 dB |
| Attack-Raster: 6 Frequenzen × 6 Güten × 5 Stände und mehr (`z_att`) | 216 | 3,00 dB | 0,31 dB |
| Release-Raster (`z_rel`) | 47 | 7,65 dB | 0,49 dB |
| Frequenz 40 Hz … 12 kHz, Güte 0,3 und 10, Shelf (`z5`, `z6`, `z8`) | 16 | 0,75 dB | 0,30 dB |
| Stöße von 2 bis 250 ms (`z_stoesse`, `z10`) | 8 | 4,66 dB | 2,35 dB |
| Automatik aus der Stille (`a_aus`) | 6 | 0,22 dB | 0,11 dB |
| Automatik, Pegelfolge über 90 s (`a_folge`) | 10 | 0,68 dB | 0,25 dB |
| Automatik, kurze Abfälle um 2 … 22 dB (`a_abfall`) | 7 | 3,17 dB | 0,64 dB |

Zeiten als Zahl: Die Zeit bis 63 % beim Attack stimmt über 390 Sprünge im Median auf 0,8 %
(90 % der Fälle zwischen −4 % und +10 %), die Zeit bis zur Hälfte beim Release über 50 Sprünge im
Median auf 1,2 % (90 % zwischen −5 % und +8 %).

Die großen Zahlen in den Rastern sind Augenblickswerte im Übergang bei sehr schmalen Bändern
(Q 40: Der Bandpass des Detektors schwingt ein, die Verläufe unterscheiden sich kurz um bis zu
3 dB, die Zeit bis 63 % stimmt dabei auf 0,4 %) und im Rücklauf bei Q 40 (Ausklingen des Filters).

### Spektral

Verglichen im eingeschwungenen Zustand des lauten Abschnitts (im Übergang unterscheiden sich
Latenz und Vorgriff, der Verlauf ist dort kein Maß).

| Was | Fälle | größte Abweichung | mittlere |
|---|---|---|---|
| Kennlinie eines Tons, Dichte 0 / 50 / 100 % (`s1`) | 3 | 0,85 dB | 0,31 dB |
| Gewicht über die Frequenz, Q 0,3 / 1 / 4 und Tiefen-Shelf (`s_gewicht`) | 51 | 2,10 dB | 0,12 dB |
| Schwelle neben der Mitte, Neigung (`s_schwelle`, `s4`) | 11 | 0,59 dB | 0,38 dB |
| Ton in der Mitte bei allen Einstellungen (`s2`, `s3`, `s7`, `s_zeiten`, `s_auto`) | 35 | 5,10 dB (ein Fall, 100 Hz) | 0,17 dB |
| Nebentöne, 20 Abstände je Einstellung (`s_neben`) | 105 | 9,25 dB | 1,56 dB |
| dichtes Spektrum mit einer Spitze (`s5`) | 3 | 6,17 dB | 3,73 dB |
| THD mit regelndem Band, 100 Hz / 1 kHz / 5 kHz (`h_spektral`) | 6 | Verstärkung 0,55 dB; THD −77,8 statt −77,9 dB (1 kHz), −58,4 statt −57,3 dB (100 Hz) | |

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
| Rücklauf nach kurzen Stößen bei Attack 0 % | bis 4,7 dB für rund 100 ms (Attack und Release 0 %), bis 2,4 dB bei Release 50 % | Das Vorbild lädt seinen langsamen Zustand je nach Attack verschieden schnell; hier lädt er immer in 50 ms. Bei Attack ab 50 % stimmt der Rücklauf ab 10 ms Stoßlänge auf 0,5 dB. Dafür fehlen Messungen mit anderen Attack-Ständen und Stoßlängen. |
| Attack bei 12 kHz und breiten Bändern, Regler unter 30 % | 3,4 statt 2,0 ms (Q 0,3), 4,5 statt 3,1 ms (Q 0,1) | Nahe der halben Abtastrate wird das Vorbild schneller und sein Knie schmaler (2.2), so als sei das Band schmaler. Das Gesetz dahinter ist aus einer Frequenz nicht zu bestimmen. |
| Knie bei 12 kHz, Q 1 | 7,7 statt 6,75 dB breit, Kennlinie bis 0,12 dB daneben | derselbe Grund |
| Detektor des Höhen-Shelfs bei 12 kHz | 1,6 dB | Verzerrung der Frequenzachse nahe der halben Abtastrate im Filter des Detektors |
| Auslöser frei, mitten im Bereich | 0,5 dB empfindlicher | Zwei Filter zweiter Ordnung mit Güte 0,81 treffen die Flanken des Vorbilds (−1,8 dB an der Grenze), heben dazwischen aber um 0,45 dB an. Das Vorbild tut das nicht; sein Filter ist also nicht genau von dieser Bauart. |
| Automatik bei gemischtem Signal (`a2`, `a4`, `k6` aus dem ersten Lauf) | nicht vergleichbar | Diese Fälle begannen nicht mit Stille; das Vorbild trägt den Zustand des vorigen Falls hinein. Der zweite Lauf mit definiertem Anfang stimmt (Tabelle). |
| Automatik: wie schnell der Bezugspegel einem lauteren Pegel folgt | nicht gemessen, hier 100 ms (A) | Am Vorbild war er nach 10 s angekommen; kürzere Zeiten standen in keiner Reihe. |
| Automatik bei langsamen Reglern, kurzer Abfall | bis 3,2 dB für rund 1 s (Attack und Release 100 %) | Zusammenspiel aus langsamem Release und fallendem Bezugspegel; mit 50 % stimmt es auf 0,6 dB. |
| Spektral bei 100 Hz | Ton −11,3 statt −11,9 dB, Nachbarn bis 5 dB daneben | Bei Auflösung Mittel liegen die Linien 11,7 Hz auseinander; unter 150 Hz deckt die Hauptkeule des Fensters mehr ab als der geregelte Bereich des Vorbilds. |
| Spektral, dichtes Spektrum | neben der Bandmitte bis 1,1 dB weniger Absenkung, mit Automatik bis 6 dB an einzelnen Linien | Ein einzelner Ton neben der Mitte löst am Vorbild später aus (Dämpfung des Detektors), ein dichtes Spektrum nicht. Hier gilt die Dämpfung immer. Welche Regel das Vorbild anwendet, geben die Messungen nicht her. |
| Spektral, Zeiten | Attack 50 %: −10,0 statt −7,1 dB nach 5 ms; Release 50 %: −5,7 statt −4,1 dB nach 200 ms | Ein Spektrum alle 10,7 ms und ein Fenster von 85 ms: feiner lässt sich der Verlauf mit diesem Aufbau nicht führen. Eingeschwungen stimmt es auf 0,03 dB. |
| Spektral, Latenz | 4096 statt 5120 Samples; in linearer Phase 9216 statt 5120 | Die Stufe braucht ein Fenster. Am Vorbild teilt sich das spektrale Band die Verzögerung der linearen Phase; hier kommt sie dazu, weil die Stufe eigenständig hinter den Bändern sitzt. |
| Spektral: Gain des Bands | minimalphasig statt linearphasig | Der eingestellte Gain eines spektralen Bands bleibt ein gewöhnliches Band der Kette. |
| Kurve des Shelfs bei Güte ungleich 0,71 | bis 1,1 dB neben der Eckfrequenz, wenn man Q wie bei der Glocke umrechnet | Das Vorbild zählt die Güte des Shelfs anders (sein Q = (q/0,7071)²). Detektor und Zeiten rechnen damit; die Kurve selbst gehört zu Paket Q1. |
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
