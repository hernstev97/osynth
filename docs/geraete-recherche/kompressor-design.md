# Kompressor-Design: Stand der Technik aus öffentlicher Literatur

Recherche für den OSYNTH-Kompressor (ein digitaler Typ, sechs Typen nach Hardware-Verhalten, Limiter, Verzerrung, Mix, Auto-Gain, Auto-Release, Sidechain-Filter). Stand: 1. Dezember 2026.

## Lesehinweise

- „belegt“ heißt: Die Aussage steht so in der verlinkten Quelle, und ich habe den Volltext gelesen.
- „belegt, nur Abstract/Suchtreffer“ heißt: Ich konnte nur Abstract, Inhaltsverzeichnis oder einen Suchmaschinen-Auszug lesen. Vor der Umsetzung nachprüfen.
- „Annahme“ heißt: eigene Herleitung, eigene Rechnung oder gängige Praxis ohne gelesene Quelle. Nicht als Zitat verwenden.
- „nicht belegbar“ heißt: gesucht, nichts Öffentliches gefunden.
- Formeln in Klartext. `fs` = Abtastrate, `tau` = Zeitkonstante in Sekunden, Pegel in dB.
- Es wurde nichts dekompiliert. Quellen sind Papers, Handbücher, Herstellerseiten und öffentliche Schaltungsbeschreibungen.

Einige Originaladressen liefern heute 404 (QMUL, UA-WebZine, technicalaudio.com). Gelesen wurden dann die Kopien im Internet Archive; die Links zeigen dorthin.

---

## 1. Giannoulis, Massberg, Reiss (JAES 2012)

Quelle für den ganzen Abschnitt: [GMR12], Volltext gelesen. Die Gleichungsnummern beziehen sich auf das Paper.

### 1.1 Signalfluss und Gain-Stufe

Der ideale digitale VCA multipliziert das Eingangssignal mit einem Steuersignal: `y[n] = c[n] · x[n]`. In dB mit Make-up `M`:

```
y_dB[n] = x_dB[n] + c_dB[n] + M                       (Gl. 1)
```

(belegt: [GMR12])

### 1.2 Statische Kennlinie

Ratio ist der Kehrwert der Steigung oberhalb der Schwelle (Gl. 2). Hartes Knie (Gl. 3):

```
y_G = x_G                       für x_G <= T
y_G = T + (x_G - T) / R         für x_G >  T
```

Weiches Knie mit Kniebreite `W` in dB, je zur Hälfte unter und über der Schwelle (Gl. 4):

```
y_G = x_G                                             für 2·(x_G - T) < -W
y_G = x_G + (1/R - 1) · (x_G - T + W/2)^2 / (2·W)     für 2·|x_G - T| <= W
y_G = T + (x_G - T) / R                               für 2·(x_G - T) >  W
```

Bei `W = 0` fällt das weiche Knie mit dem harten zusammen. (belegt: [GMR12])

Die Kennlinie ist stückweise stetig, und auch ihre Steigung ist an den Knie-Grenzen stetig (1 bei `T - W/2`, `1/R` bei `T + W/2`). (Annahme: eigene Nachrechnung durch Ableiten von Gl. 4)

Mit `R = unendlich` und großem `W` deckt das weiche Knie alle Ratios ab: Die Steigung fällt linear von 1 bei `T - W/2` über 1/2 (entspricht 2:1) genau bei `T` auf 0 bei `T + W/2`. (belegt: [GMR13], Gl. 13)

Zum Paper von 2013 gibt es laut AES-Eintrag eine kleine Korrektur zu Gl. 3 auf Seite 718 (Februar 2014). Den Wortlaut der Korrektur konnte ich nicht lesen. Die Knie-Formel in der gelesenen Autorenkopie stimmt mit Gl. 4 von 2012 überein. (belegt, nur Suchtreffer: [GMR13-AES])

### 1.3 Zeitkonstanten und Koeffizienten

Einpoliges Glättungsfilter (Gl. 5) mit Sprungantwort (Gl. 6):

```
s[n] = alpha · s[n-1] + (1 - alpha) · r[n]
s[n] = 1 - alpha^n       für Einheitssprung, n >= 1
```

Die Zeitkonstante `tau` ist die Zeit, nach der das Filter `1 - 1/e` (63 %) des Endwerts erreicht. Daraus folgt (Gl. 7):

```
alpha = exp(-1 / (tau · fs))
```

Die andere gängige Definition ist die Anstiegszeit von 10 % auf 90 % (Gl. 8):

```
t_10..90 = tau · ln(9)   (= 2,197 · tau)
```

(belegt: [GMR12]; der Zahlenwert 2,197 ist nachgerechnet)

Das Paper leitet Gl. 5 und Gl. 7 aus dem RC-Glied (`tau = R·C`) per sprunginvarianter Transformation her. Vorteil gegenüber der bilinearen Transformation: Die Zustandsgröße bleibt die Kondensatorspannung, deshalb gibt es keine Klicks, wenn sich die Koeffizienten im Betrieb ändern. (belegt: [GMR12])

Hersteller definieren „Attack“ uneinheitlich. dbx gibt beim 160 die „Zeit, um das Signal um 63 % der Pegeländerung zu reduzieren“ an, Release als Rate in dB/s. (belegt: [DBX160]) Wer „Attack 10 ms“ anzeigt, muss also dazusagen, welche Definition gilt. Für OSYNTH empfehle ich: intern `tau` (63 %), in der Anzeige dieselbe Größe, in der Dokumentation der Umrechnungsfaktor 2,197 für 10–90 %. (Annahme)

### 1.4 RMS-Detektion

Echte RMS-Messung über ein Fenster von `M` Samples (Gl. 9) erzwingt `M/2` Samples Latenz und ist für Echtzeit ungeeignet. Praktisch nutzt man das quadrierte Signal durch einen einpoligen Tiefpass und zieht die Wurzel (Gl. 10):

```
y_L^2[n] = alpha · y_L^2[n-1] + (1 - alpha) · x_L^2[n]
```

Laut Abel und Berners (zitiert als [12] im Paper) verhält sich Gl. 10 „im Allgemeinen äquivalent“ zu Gl. 5, abgesehen von einer Skalierung der Zeitkonstante. Das Paper konzentriert sich deshalb auf Peak-Detektoren. (belegt: [GMR12])

RMS hängt enger mit der empfundenen Lautheit zusammen, Peak mit den Grenzen des Mediums (Clipping). (belegt: [GMR12], [BERN05])

### 1.5 Peak-Detektoren

`x_L` ist der Detektoreingang, `y_L` der Ausgang, `alpha_A` und `alpha_R` nach Gl. 7.

**Analoger Peak-Detektor** (Diode, Ladewiderstand, Entladewiderstand; Gl. 11, 12):

```
y_L[n] = alpha_R · y_L[n-1] + (1 - alpha_A) · max(x_L[n] - y_L[n-1], 0)
```

Zwei Fehler: Der eingeschwungene Wert erreicht den Peak nicht, sondern nur etwa `tau_R / (tau_R + tau_A)` (Gl. 13). Der Detektor stimmt also nur, wenn Release viel länger ist als Attack. Außerdem verkürzt ein schnelles Release den Attack. (belegt: [GMR12])

**Entkoppelt** (Gl. 14): Spitzenwerthalter mit sofortigem Attack, danach Tiefpass.

```
y_1[n] = max(x_L[n], alpha_R · y_1[n-1])
y_L[n] = alpha_A · y_L[n-1] + (1 - alpha_A) · y_1[n]
```

Kein Pegelfehler. Der Attack-Tiefpass wirkt aber auch auf das Release. Die gemessene Release-Zeit ist etwa `tau_R + tau_A`. (belegt: [GMR12])

**Verzweigt** (branching, Gl. 15):

```
y_L[n] = alpha_A · y_L[n-1] + (1 - alpha_A) · x_L[n]     wenn x_L[n] >  y_L[n-1]
y_L[n] = alpha_R · y_L[n-1]                              wenn x_L[n] <= y_L[n-1]
```

Liefert die eingestellte Release-Zeit. (belegt: [GMR12])

**Artefakt der beiden nicht geglätteten Varianten.** Sie nutzen die volle Release-Zeit nur, wenn das Signal nach dem Peak auf null fällt. Bleibt es auf einem Zwischenpegel, bricht das Release dort ab. Die Hüllkurve bekommt einen Knick, und das Release ist viel kürzer als eingestellt. (belegt: [GMR12])

**Verzweigt, geglättet** (smooth branching, Gl. 16): Im Release läuft der Zustand auf das Eingangssignal zu statt auf null.

```
y_L[n] = alpha_A · y_L[n-1] + (1 - alpha_A) · x_L[n]     wenn x_L[n] >  y_L[n-1]
y_L[n] = alpha_R · y_L[n-1] + (1 - alpha_R) · x_L[n]     wenn x_L[n] <= y_L[n-1]
```

**Entkoppelt, geglättet** (smooth decoupled, Gl. 17):

```
y_1[n] = max(x_L[n], alpha_R · y_1[n-1] + (1 - alpha_R) · x_L[n])
y_L[n] = alpha_A · y_L[n-1] + (1 - alpha_A) · y_1[n]
```

(belegt: [GMR12])

Vergleich laut Paper:

- Der geglättete verzweigte Detektor schaltet hart zwischen Attack und Release um. Das ergibt einen Knick in der Steigung der Gain-Kurve. Der geglättete entkoppelte Detektor hat ein stetiges Release.
- Klirrfaktor über der Frequenz (Sinus mit Amplitude 1, Schwelle −20 dB, Ratio 7, Attack 1 ms, Release 15 ms, hartes Knie): Glättung senkt den Klirrfaktor deutlich. Entkoppelt ist etwas besser als verzweigt, mit und ohne Glättung.
- Effektive Ratio bei amplitudenmoduliertem Sinus: Die entkoppelten Varianten liegen näher an der Ziel-Ratio 7:1.
- „Fidelity of Envelope Shape“ an Gitarre, Bass, Schlagzeug, Gesang: Die Unterschiede zwischen den Detektortypen sind klein, die geglätteten Varianten schneiden dort sogar etwas schlechter ab (die Autoren vermuten, weil das Signal immer in Attack oder Release ist). Der Unterschied zwischen Log-Domäne und linearer Domäne ist viel größer als der zwischen Detektortypen.

(belegt: [GMR12], Abb. 8–10, Tab. 1)

### 1.6 Wo der Detektor sitzt

**Linear, vor dem Gain-Computer** (Gl. 20): Der Detektor arbeitet über den ganzen Dynamikumfang, der Gain-Computer erst ab der Schwelle. Folge: Knick im Release, wenn das Signal unter die Schwelle fällt, und ein verzögerter Attack, weil der Detektor erst bis zur Schwelle aufladen muss. (belegt: [GMR12])

**Linear, auf die Schwelle vorgespannt** (Gl. 21): Man zieht `10^(T/20)` vor dem Detektor ab und addiert es danach. Das Release läuft dann glatt aus, die Methode versagt aber beim weichen Knie, weil es keine feste Schwelle mehr gibt. (belegt: [GMR12])

**Linear, nach dem Gain-Computer** (Gl. 22): Der Detektor glättet das lineare Steuersignal. (belegt: [GMR12])

Für alle drei linearen Varianten gilt: Exponentielles Entladen in der linearen Domäne ist ein lineares Entladen in dB. Die Release-Rate in dB/s ist konstant, die Release-Zeit also länger bei starker und kürzer bei schwacher Kompression. Das Ohr empfindet das nicht als glattes Release. Diese Bauart nutzt man laut Paper vor allem dort, wo Artefakte gewollt sind. (belegt: [GMR12])

**Log-Domäne, nach dem Gain-Computer** (Gl. 23), die empfohlene Variante:

```
x_G[n]  = 20 · log10(|x[n]|)
x_L[n]  = x_G[n] - y_G[n]         (Überschuss in dB, immer >= 0)
c_dB[n] = -y_L[n]
```

Der Detektor glättet direkt die Gain-Reduktion in dB. Sie geht von selbst auf 0 zurück, es gibt keine Abhängigkeit von einer festen Schwelle, das Release ist glatt, und die Release-Zeit hängt nicht von der Stärke der Kompression ab. (belegt: [GMR12])

Berners zeigt dasselbe an drei Kompressoren mit identischer statischer Kennlinie und identischer Release-Zeit: unvorgespannter Detektor, auf die Schwelle vorgespannter Detektor, Log-Detektor. Die Release-Kurven sind alle verschieden. Sein Schluss: Attack-Zeit, Release-Zeit und Kennlinie reichen nicht, um einen Kompressor zu beschreiben, selbst ohne Programmabhängigkeit. (belegt: [BERN06])

### 1.7 Feed-forward und Feedback

Feed-forward (Sidechain sieht den Eingang), für `x_L > T`, hartes Knie, ohne Zeitverhalten (Gl. 19):

```
c_dB[n] = (1/R - 1) · (x_G[n] - T)
```

Feedback (Sidechain sieht den Ausgang, Gl. 18):

```
c_dB[n] = (1 - R) · (y_G[n-1] - T)
```

Für `R -> unendlich` bräuchte der Feedback-Kompressor unendliche Verstärkung im Sidechain. Er kann deshalb nicht perfekt limitieren und kein Lookahead haben. Feed-forward kann beides und auch Überkompression (negative Ratio). (belegt: [GMR12])

Dieselbe Aussage in THAT-Schreibweise: Mit Sidechain-Verstärkung `G` ist die Ratio feed-forward `1/(1 - G)` und im Feedback `1 + G`. Unendliche Kompression braucht im Feedback unendliches `G`. (belegt: [THAT-DN01])

Digitale Feedback-Variante ohne verzögerungsfreie Schleife: Man wendet den Gain-Wert des vorigen Samples auf das aktuelle Eingangssample an und schätzt so den Ausgang. Weil sich der Gain von Sample zu Sample kaum ändert, ist die Schätzung gut. Der SSL-Buskompressor macht analog etwas Ähnliches mit einem Hilfs-VCA, der den Haupt-VCA spiegelt. (belegt: [GMR12], Abschnitt 3.1.1)

Was Feedback klanglich ausmacht:

- Ein Feedback-Kompressor lässt sich als Feed-forward-Kompressor mit pegelabhängiger Zeitkonstante schreiben. Diese Zeitkonstante verlangsamt den Übergang in die Kompression und heraus und erklärt einen großen Teil des Klangunterschieds. (belegt, nur Abstract: [AB03])
- Bei gleicher Detektor-Zeitkonstante ist die wirksame Zeitkonstante des Feedback-Kompressors um die Ratio kleiner, und sein Klirrfaktor bei höheren Frequenzen ist um die Ratio größer als beim Feed-forward-Kompressor. Floru nennt als Beispiel Ratio 20: 1,4 % bei 1 kHz im Feedback gegen 0,07 % feed-forward. Bei verstellbarer Ratio ändert sich im Feedback also das Zeitverhalten mit der Ratio. (belegt: [FLORU], Abschnitt 6 und Tab. 3)
- dbx schreibt dasselbe aus Herstellersicht: Bei herkömmlichen (Feedback-)Geräten hängen Attack und Release von der Schleifenverstärkung ab, bei hoher Ratio steigen Verzerrung und Instabilität. (belegt: [DBX160])

### 1.8 Empfohlene Topologie des Papers

Feed-forward, Detektor in der Log-Domäne nach dem Gain-Computer, geglätteter entkoppelter Peak-Detektor (Gl. 17). Alternativ der geglättete verzweigte Detektor (Gl. 16), wenn man die Zeitkonstanten genauer kennen will, mit dem Nachteil des Steigungsknicks beim Umschalten. (belegt: [GMR12], Abschnitt 5)

Vollständige Kette des Folgepapers, die genau das umsetzt:

```
x_G[n] = 20 · log10(|x[n]|)
y_G[n] = Kennlinie(x_G[n])                      (Gl. 4)
x_L[n] = x_G[n] - y_G[n]
y_1[n] = max(x_L[n], alpha_R · y_1[n-1] + (1 - alpha_R) · x_L[n])
y_L[n] = alpha_A · y_L[n-1] + (1 - alpha_A) · y_1[n]
c[n]   = 10^((M - y_L[n]) / 20)
y[n]   = c[n] · x[n]
```

Die gemessene Release-Zeit ist dabei etwa `tau_A + tau_R`. Wer die eingestellte Release-Zeit treffen will, zieht `tau_A` ab. (belegt: [GMR13], Gl. 1–6 und 8)

### 1.9 Reiss und McPherson, „Audio Effects“

Das Dynamik-Kapitel des Buchs war online nicht frei zugänglich. Ich habe es nicht gelesen und zitiere nichts daraus. (nicht belegbar)

---

## 2. Auto-Make-up und programmabhängiges Release

### 2.1 Auto-Make-up

**Statisch aus der Kennlinie.** Make-up ist das Negative des Kennlinien-Gains bei 0 dB Eingang. Ein eingeschwungenes 0-dB-Signal kommt dann mit 0 dB heraus. So beschreibt MathWorks den „Auto“-Modus seines Kompressors. (belegt, nur Suchtreffer: [MATHWORKS]; direkter Abruf scheiterte mit 403)

Für hartes Knie und `T < 0` ergibt das:

```
M = -(T + (0 - T)/R - 0) = -T · (1 - 1/R)
```

(Annahme: eigene Auswertung von Gl. 3 bei `x_G = 0`)

Diese Regel macht leise Signale deutlich lauter, weil sie für Vollaussteuerung ausgleicht. (Annahme)

**Halber Wert als Schätzung.** Giannoulis u. a. setzen als Schätzung der mittleren Gain-Reduktion `c_Est = T · (1 - 1/R) / 2`. (belegt: [GMR13], Abschnitt 2.3.1)

**Adaptiv aus der mittleren Gain-Reduktion** (Gl. 14 und 18):

```
c_Dev[n]     = alpha · c_Dev[n-1] + (1 - alpha) · (c[n] - c_Est)
c_makeup[n]  = -(c_Dev[n] + c_Est)
```

mit `tau = 2 s` für `alpha`. Der Schätzwert `c_Est` spannt das Mittelungsfilter vor, damit es nach Parameteränderungen schnell passt. Die 2 s sind so gewählt, dass das Make-up die Release-Hüllkurve nicht stört. (belegt: [GMR13])

**Lautheitsbasiert.** Zweiter Ansatz im selben Paper: Lautheit vor und nach der Kompression nach EBU-Verfahren (auf Basis ITU-R BS.1770) messen und die Differenz ausgleichen. (belegt: [GMR13], Abschnitt 2.4)

### 2.2 Zweifache Zeitkonstante („Auto-Release“ wie SSL)

Manche analogen Kompressoren kombinieren im Peak-Detektor zwei Release-Zeitkonstanten, etwa der SSL-Stereo-Buskompressor mit zwei übereinander gestapelten Release-Netzwerken. Wirkung: kurzes Release nach Transienten, längeres Release bei anhaltender Kompression. Auch dieser Detektor hat die Pegelfehler des analogen Peak-Detektors. (belegt: [GMR12], Abschnitt 2.3.2)

Bauteilwerte im SSL-Klon von Gyraf (nach den SSL-Karten 82E26/82E27 eines 4044E-Pults von 1985): Die Auto-Stellung kombiniert `91 kOhm + 6,8 µF` und `750 kOhm + 0,47 µF`. (belegt: [GYRAF])

Die RC-Produkte sind 0,62 s und 0,35 s. Wie die beiden Glieder genau zusammenwirken, hängt von der Verschaltung ab. Das habe ich nicht aus dem Schaltplan nachgerechnet. (Annahme: nur die Produkte sind nachgerechnet)

Universal Audio beschreibt programmabhängiges Release mit drei Größen: schnelle Release-Zeit (nach Transienten), langsame Release-Zeit (nach anhaltend hohem RMS-Pegel) und Übergangszeit (wie lange das Signal „in Kompression“ sein muss, bis die langsame Zeit greift). (belegt: [UA1176COLL])

Digitaler Nachbau (Annahme, eigener Vorschlag, an Messungen zu prüfen): In der Log-Domäne zwei Zustände führen. Der schnelle folgt der Gain-Reduktion mit dem eingestellten Attack und dem schnellen Release. Der langsame lädt sich mit der Übergangszeit auf die Gain-Reduktion auf und entlädt sich mit dem langsamen Release. Ausgang ist das Maximum beider. Die drei UA-Größen sind dann direkt die drei Parameter.

Weitere Auto-Release-Beschreibungen aus Handbüchern:

- Focusrite Red 3, Taste „Auto“: Je weiter das Signal über der Schwelle liegt, desto länger das Release. Kurze, schwach komprimierte Signale lösen schnell aus. (belegt: [RED])
- Berners allgemein: Release-Zeiten sinken bei hohem Verhältnis von Peak zu RMS (gegen Aussetzer nach Transienten) und steigen bei hohem RMS-Pegel (gegen Verzerrung durch Gain-Modulation). (belegt: [BERN06])

### 2.3 Adaptives Release über den Crest-Faktor (JAES 2013)

Kurzzeit-Crest-Faktor ohne Latenz aus einem Peak- und einem RMS-Detektor mit gleicher Zeitkonstante (Gl. 7):

```
y_Peak^2[n] = max(x^2[n], alpha · y_Peak^2[n-1] + (1 - alpha) · x^2[n])
y_RMS^2[n]  = alpha · y_RMS^2[n-1] + (1 - alpha) · x^2[n]
y_C[n]      = y_Peak[n] / y_RMS[n]
```

mit `tau = 200 ms` (informell bestimmt). Gleiche Zeitkonstanten garantieren gleiche Release-Hüllkurven und `y_Peak >= y_RMS`. Der Crest-Faktor hängt nicht vom Gesamtpegel ab. (belegt: [GMR13])

Zeitkonstanten daraus (Gl. 8):

```
tau_A[n] = 2 · tau_A_max / y_C^2[n]
tau_R[n] = 2 · tau_R_max / y_C^2[n] - tau_A[n]
```

mit `tau_A_max = 80 ms` und `tau_R_max = 1 s`. Der Faktor 2 sorgt dafür, dass ein Sinus (Crest-Faktor Wurzel 2) die Maximalzeiten bekommt. Der Abzug von `tau_A` gleicht die Eigenheit des entkoppelten Detektors aus (Abschnitt 1.8). (belegt: [GMR13])

Alternative im selben Paper: Spectral Flux (STFT mit N = 1024, Hop 512, Hamming-Fenster) statt Crest-Faktor. Im Hörversuch mit neun Profis und sieben Amateuren schnitt Spectral Flux insgesamt besser ab. Bei Gesang wählte die Crest-Faktor-Automatik ein deutlich langsameres Release als die Testpersonen (Median 100–150 ms). (belegt: [GMR13], Abschnitt 3.1)

Der Crest-Faktor kommt laut Paper ohne Latenz aus. Die STFT rechnet in Blöcken von 1024 Samples und ist für einen latenzfreien Kompressor ungünstiger. (erster Satz belegt: [GMR13]; zweiter Satz Annahme)

Auto-Knie aus demselben Paper: `W[n] = 2,5 · (c_Dev[n] + c_Est)`, Faktor 2,5 empirisch. (belegt: [GMR13], Gl. 14)

---

## 3. Lookahead, Limiter, True Peak, Stereo-Link

### 3.1 Lookahead

Der Sidechain bestimmt die Kompression aus dem aktuellen Pegel, angewendet wird sie auf das verzögerte Signal. Das kostet Latenz in Höhe der Lookahead-Zeit. (belegt: [GMR13], Abschnitt 1.1)

Feedback-Kompressoren können kein Lookahead haben. (belegt: [GMR12])

### 3.2 Limiter mit Lookahead (Hämäläinen, DAFx 2002)

Grundlimiter: Hüllkurve `e(n) = a·|x(n)| + (1 - a)·e(n-1)`, Gain `g(n) = min(1, Schwelle / e(n))`.

Damit der Ausgang die Schwelle nie überschreitet, muss `e(n) >= |x(n)|` gelten. Das verlangt Attack null (`a = 1`, wenn `|x(n)| > e(n-1)`). Das ergibt scharfe Gain-Sprünge, die als Klicks hörbar sind. (belegt: [HAMA])

Verzögert man das Audiosignal um `N` Samples, darf der Gain vorab fallen. Die Verzögerung allein verhindert Clipping aber nicht: Ist ein Peak kürzer als `N` Samples, beginnt der Gain schon wieder zu steigen, bevor der Peak am Ausgang ankommt. (belegt: [HAMA])

Hämäläinens Lösung: ein Max-Filter (laufendes Maximum über `N` Samples) im Sidechain vor dem Glättungsfilter, dazu ein Block, der den Detektor etwas höher zielen lässt (Clipping Control), optional danach ein gleitender Mittelwert über `M` Samples. So bleibt der Ausgang garantiert unter der Schwelle, und der Gain verläuft glatt. Er nennt als Variante auch, auf dem Gain statt auf der Hüllkurve zu arbeiten (dann Min-Filter). (belegt: [HAMA])

### 3.3 Limiter ohne Latenz: was geht

- Ein Feed-forward-Kompressor kann limitieren, die Steigung geht gegen −1. (belegt: [GMR12])
- Eine harte Garantie auf Sample-Peaks ohne Lookahead verlangt Attack null. Der Preis sind Verzerrungen, weil der Gain so schnell fällt wie das Signal steigt. (belegt: [HAMA])
- Mit Attack null und Release null ist der Limiter ein Hard-Clipper: `g = min(1, Schwelle/|x|)` ergibt `|y| = min(|x|, Schwelle)`. (Annahme: folgt direkt aus der Formel)
- Folgerung für OSYNTH (Annahme): Ein nachgeschalteter Limiter ohne Latenz ist ein Kompromiss aus sofortigem Attack, einem Release von einigen Millisekunden oder mehr und einer weichen Kennlinie kurz unter der Decke. Er hält Sample-Peaks sicher ein. Er klingt bei starkem Eingriff schlechter als ein Lookahead-Limiter, weil er den Gain nicht vorab absenken kann. Wer es sauber will, braucht die Lookahead-Variante mit gemeldeter Latenz.

### 3.4 Inter-Sample-Peaks und True Peak

Sample-Peak-Messer zeigen den wahren Spitzenwert des kontinuierlichen Signals nicht an, weil der Spitzenwert zwischen zwei Samples liegen kann. Ein ungünstig liegender Ton bei `fs/4` wird um 3 dB zu niedrig angezeigt. Bei Transienten mit viel Höhenanteil sind mehrere dB Fehler üblich. Bei höheren Abtastraten ist der Fehler kleiner. (belegt: [BS1770], Annex 2, Attachment 1)

Messverfahren nach ITU-R BS.1770-5, Annex 2 (für 48 kHz beschrieben): 12,04 dB abschwächen, 4-fach überabtasten (192 kHz), Tiefpass, Betrag, in dB umrechnen, 12,04 dB addieren. Einheit dB TP. (belegt: [BS1770])

Größter Messfehler bei Überabtastfaktor `n` und höchster normierter Frequenz `f_norm`:

```
Fehler_max [dB] = 20 · log10(cos(pi · f_norm / n))
```

| Faktor | f_norm = 0,45 | f_norm = 0,5 |
|---|---|---|
| 4 | 0,554 dB | 0,688 dB |
| 8 | 0,136 dB | 0,169 dB |
| 16 | 0,034 dB | 0,042 dB |
| 32 | 0,008 dB | 0,010 dB |

(belegt: [BS1770]; Werte für 4 und 8 nachgerechnet)

Folgerungen (Annahme):

- Ein Limiter, der nur Sample-Peaks begrenzt, kann nach der Rekonstruktion über der Decke liegen. Für eine True-Peak-Decke muss der Detektor auf dem überabgetasteten Signal arbeiten.
- Ein exakter True-Peak-Limiter ohne Latenz ist nicht möglich, weil der Wert zwischen den Samples von künftigen Samples abhängt (bandbegrenzte Interpolation ist nicht kausal). Latenzfrei geht nur eine Näherung: minimalphasige Überabtastung plus Sicherheitsabstand. Bei 4-fach sind das mindestens 0,7 dB aus der Tabelle, zuzüglich des Fehlers des kürzeren Filters.
- Auch das Clippen selbst erzeugt neue Inter-Sample-Peaks, weil die anschließende Bandbegrenzung überschwingt.

### 3.5 Stereo-Link

- Zweck: Beide Kanäle bekommen dieselbe Gain-Reduktion, sonst wandert das Stereobild. (belegt: [WIKI-DRC])
- Maximum („dominanter“ Sidechain): Beim SSL-G-Buskompressor werden laut UA-Handbuch links und rechts getrennt gleichgerichtet und verglichen, der lautere Kanal bestimmt die Gain-Reduktion für beide. (belegt: [UAD-SSL])
- Summe: Im Gyraf-Klon nach den SSL-Karten werden die beiden Eingangssignale über 47-kOhm-Widerstände summiert und auf den Sidechain-VCA gegeben. (belegt: [GYRAF]) Die beiden Quellen widersprechen sich für dasselbe Gerät. Welche Beschreibung für das Original stimmt, konnte ich nicht klären. (nicht belegbar)
- Leistungssumme: Beim dbx 160A wird beim Koppeln zweier Geräte die RMS-Energie beider Signale summiert („True RMS Power Summing“). Laut Handbuch vermeidet das Auslöschungen durch Phasenlage. (belegt: [DBX160A])
- 1176: Zwei Geräte werden über den Adapter 1176SA gekoppelt. Die Attack- und Release-Regler beeinflussen sich dann gegenseitig, und die schnellste Attack-Zeit ist doppelt so lang wie beim Einzelgerät. (belegt: [UA1176])
- Summe der Kanalsignale (L+R) löscht gegenphasige Anteile aus, das Maximum und die Leistungssumme nicht. (Annahme: folgt aus der Rechnung, deckt sich mit der dbx-Begründung)

---

## 4. Aliasing im Kompressor

### 4.1 Woher es kommt

Der Ausgang ist das Produkt aus Eingangssignal und zeitveränderlichem Gain. Nach dem Faltungssatz ist das die Faltung der beiden Spektren. Je schneller der Limiter reagiert und je breiter das Spektrum des Gain-Signals ist, desto stärker die Artefakte. (belegt: [HAMA])

Bandbreite des Produkts = Bandbreite Audio + Bandbreite Gain. Ist das Gain-Signal auf wenige hundert Hertz begrenzt, entsteht kaum Aliasing. Ist es breitbandig (Attack im Bereich von Samples), reicht das Produkt bis `fs` und faltet zurück. (Annahme: Standard-Signaltheorie, im Sinn von [HAMA] und [BERN06])

Zweite Quelle: Die Nichtlinearitäten im Sidechain selbst (Betrag, Quadrat, Logarithmus, `max`, das Umschalten zwischen Attack und Release) erzeugen Oberwellen im Steuersignal. Was davon über `fs/2` liegt, faltet schon im Sidechain zurück und moduliert den Gain mit nichtharmonischen Frequenzen. (Annahme)

Berners unterscheidet zwei Verzerrungsarten: Verzerrung durch Nichtlinearitäten im Audiopfad (bleibt, wenn die Gain-Reduktion konstant gehalten wird) und Modulationsverzerrung durch zeitveränderlichen Gain. (belegt: [BERN06])

Tiefe Töne und schnelle Zeitkonstanten: Mit schnellem Attack und Release folgt der Gain der einzelnen Schwingung, das ist Verzerrung. Moore misst an zwei 1176 bei 50 Hz und schnellen Zeitkonstanten deutlich mehr Nichtlinearität als bei 1 kHz. Die Release-Stellung hat dabei mehr Einfluss als die Attack-Stellung. (belegt: [MOORE], Abschnitt 6.7) UA beschreibt denselben Effekt als Trick: Attack und Release auf schnellste Stellung „klingt wie Verzerrung“. (belegt: [UA1176COLL]) Das ist harmonische Verzerrung und im Modell gewollt. Aliasing ist der Teil, der bei der Abtastung zusätzlich entsteht.

### 4.2 Wann Oversampling für Gain und Detektor nötig ist

Berners, Faustregeln:

- Lässt sich die Nichtlinearität als Potenzreihe N-ter Ordnung beschreiben, muss der Oversampling-Faktor größer als `N/2 + 1` sein.
- Auch gegen Modulationsverzerrung kann Oversampling nötig sein. Bei Feed-forward-Geräten kann man Gain-Signal und Audiosignal getrennt um den Faktor 2 hochtasten und dann multiplizieren.

(belegt: [BERN06])

Nachrechnung der ersten Regel (Annahme): Ein Polynom N-ter Ordnung erweitert die Bandbreite auf `N · fs/2`. Bei Faktor `M` falten Anteile oberhalb `M·fs - fs/2` ins Nutzband. Aliasfrei im Nutzband ist man ab `M >= (N + 1)/2`. Berners' Regel ist etwas strenger.

Mapes-Riordan (JAES 1999) hat eine Worst-Case-Analyse für aliasfreie digitale Dynamikprozessoren veröffentlicht, ausgehend vom Clippen eines Sinus. Laut Suchtreffer kommt er auf eine interne Abtastrate im Megahertz-Bereich (genannt werden 5 MHz) für den schlimmsten Fall. Den Volltext konnte ich nicht lesen. (belegt, nur Suchtreffer: [MAPES])

Praktische Regeln für OSYNTH (Annahme, aus dem Obigen abgeleitet):

1. Sauberer digitaler Typ mit Attack ab etwa 1 ms und geglättetem Log-Detektor: Das Gain-Signal ist schmalbandig. Kein Oversampling nötig. Per Messung bestätigen (Abschnitt 7.5).
2. Attack unter 1 ms (FET-Typen, 20–800 µs) und Limiter mit Attack null: Gain-Signal und Detektor bei 2- bis 4-facher Rate rechnen, erst nach der Multiplikation dezimieren.
3. Feedback-Typen brauchen die höhere Rate ohnehin, weil die Schleife ein Sample Verzögerung hat. Bei höherer Rate ist diese Verzögerung kürzer und die Schleife näher am analogen Vorbild.
4. Sättigungsstufen immer mit ADAA und/oder Oversampling (Abschnitt 4.3 und 4.4).

### 4.3 Oversampling für statische Nichtlinearitäten

Kahles, Esqueda, Välimäki (JAES 2019, Open Access) haben Filter für überabgetastetes Waveshaping verglichen. Testfall: Hard-Clipping von Sinustönen 27,5 Hz bis 4186 Hz bei 44,1 kHz und 8-fachem Oversampling, Maß ist das A-bewertete Noise-to-Mask-Ratio. Alle Filter mit ±1 dB im Durchlassbereich und mindestens 40 dB Sperrdämpfung.

- Halteglied (Zero-Order Hold) zum Hochtasten bringt nichts, lineare Interpolation mit Höhen-Shelf zum Ausgleich reicht.
- Beim Dezimieren verbessern Interpolated FIR, elliptisches IIR (Ordnung 3) und CIC mit Shelf alle das Ergebnis. Nur das CIC-Filter erreichte im ganzen Frequenzbereich wahrnehmungsmäßig ausreichende Unterdrückung.
- Faktor 8 wurde gewählt, weil er auch für die aggressivsten Waveshaper reicht. Bei schwächeren Nichtlinearitäten kann weniger genügen.
- Linearphasigkeit ist in der Audioverarbeitung meist nicht nötig. Linearphasige Filter können Vorschwinger und unnötige Verzögerung erzeugen, deshalb kommen minimalphasige IIR-Filter in Frage.

(belegt: [KAHLES])

Halbband-Strukturen:

- Polyphasen-IIR-Halbbandfilter bestehen aus zwei parallelen Allpass-Pfaden. Die Bibliothek HIIR von Laurent de Soras setzt das für Auf- und Abwärtstastung um. (belegt: [MUSICDSP-POLY]; [HIIR] beschreibt die Bibliothek als zweipfadiges Polyphasen-IIR)
- Die elliptische IIR-Halbband-Auslegung hat nichtlineare Phase und wenige Koeffizienten. Eine quasi-linearphasige Variante ersetzt einen Pfad durch reine Verzögerung und braucht mehr Koeffizienten. (belegt, nur Suchtreffer: [MW-HALFBAND])
- Ein linearphasiges FIR mit `N` Koeffizienten verzögert um `(N - 1)/2` Samples seiner Rate. Bei kaskadierten Halbbandstufen addieren sich die Verzögerungen, umgerechnet auf die Basisrate. Die Latenz ist konstant und lässt sich an den Host melden. (Annahme: Standardwissen, keine gelesene Quelle)
- Minimalphasige IIR-Stufen haben frequenzabhängige Gruppenlaufzeit. Für einen Parallel-Mix (Dry/Wet) ist das ein Problem: Das trockene Signal muss durch dieselben Filter laufen oder exakt gleich verzögert werden, sonst entsteht ein Kammfilter. Mit linearphasigen Filtern reicht eine reine Verzögerung des trockenen Signals. (Annahme)

### 4.4 Antiderivative Antialiasing (ADAA)

Idee nach Parker, Zavalishin, Le Bivic (DAFx 2016): Das zeitdiskrete Signal zwischen den Samples linear interpolieren, die Nichtlinearität darauf anwenden, mit einem zeitkontinuierlichen Tiefpasskern falten und wieder abtasten. Mit einem Rechteckkern der Breite eines Samples ergibt sich (Gl. 9):

```
y[n] = (F0(x[n]) - F0(x[n-1])) / (x[n] - x[n-1])
```

`F0` ist die Stammfunktion von `f`. (belegt: [PZL16])

Für `x[n]` nahe `x[n-1]` ist der Ausdruck schlecht konditioniert (0/0). Dann nimmt man (Gl. 10):

```
y[n] = f((x[n] + x[n-1]) / 2)
```

Die Integrationskonstante wählt man so, dass `F0(0) = 0`, das begrenzt den Genauigkeitsverlust im Zähler. (belegt: [PZL16]) Chowdhury nutzt in seinem Beispiel die Schwelle `1e-5` für `|x[n] - x[n-1]|`. (belegt: [CHOWDHURY])

**tanh** (Gl. 19–21):

```
f(x)  = tanh(x)
F0(x) = ln(cosh(x))
```

(belegt: [PZL16])

Numerisch stabile Form für große `|x|` (Annahme: mathematische Identität, nicht aus der Quelle): `ln(cosh(x)) = |x| + ln(1 + exp(-2·|x|)) - ln(2)`.

**Hard-Clip** (Gl. 24, 25):

```
f(x)  = x            für -1 <= x <= 1
f(x)  = sgn(x)       sonst
F0(x) = x^2 / 2      für -1 <= x <= 1
F0(x) = |x| - 1/2    sonst
```

(belegt: [PZL16])

**Kubischer Soft-Clip** (Annahme: eigene Integration, nicht aus der Quelle):

```
f(x)  = x - x^3/3              für |x| <= 1,   sonst sgn(x) · 2/3
F0(x) = x^2/2 - x^4/12         für |x| <= 1,   sonst (2/3)·|x| - 1/4
```

Eigenschaften der ersten Ordnung:

- Bei kleinen Pegeln (`f(x)` etwa `x`) wird die Formel zu `y[n] = (x[n] + x[n-1]) / 2`. Das ist eine halbe Sample Gruppenlaufzeit und ein Tiefpass mit Nullstelle bei Nyquist. Bei 44,1 kHz ist der Höhenverlust sichtbar. (belegt: [PZL16], Abschnitt 4; [VICANEK])
- Messwert für Hard-Clip mit Eingangsverstärkung 10 und Sinus-Sweep: Etwa gleicher Störabstand (rund 46 dB) mit 12-fachem Oversampling ohne ADAA, 4-fachem mit Rechteckkern und 3-fachem mit Dreieckkern. Die Methode wirkt besonders gut zusammen mit niedrigem Oversampling. (belegt: [PZL16], Tab. 1)
- Zweite Ordnung (Dreieckkern) braucht zusätzlich `F1`, die Stammfunktion von `x·f(x)`. Für tanh enthält sie den Dilogarithmus, die Autoren empfehlen dafür Tabellen. Gruppenlaufzeit 1 Sample. (belegt: [PZL16], Gl. 14, 18, 22)
- In Rückkopplungsschleifen stört die Verzögerung. Das Paper zeigt, wie man sie in einem benachbarten Integrator verrechnet. Holters hat die Methode später auf zustandsbehaftete Systeme erweitert. (belegt: [PZL16], Abschnitt 6; zur Erweiterung nur Suchtreffer: [HOLTERS19])

Bilbao, Esqueda, Parker, Välimäki (IEEE Signal Processing Letters 24(7), 2017): verallgemeinern das Verfahren auf höhere Stammfunktionen. Die erste Ordnung entspricht der Methode von Parker u. a., höhere Ordnungen verbessern den Störabstand weiter. Den Volltext konnte ich nicht abrufen (403). Die Formeln oben stammen deshalb aus dem DAFx-Paper von 2016. (belegt, nur Abstract: [BEPV17])

Vicanek schlägt eine Variante vor, die den Kern um ein halbes Sample verschiebt und so den Höhenverlust mildert:

```
y[n] = (F(m1) - F(x[n-1])) / (x[n] - x[n-1]) + (F(x[n-1]) - F(m2)) / (x[n-1] - x[n-2])
mit m1 = (x[n] + x[n-1])/2,  m2 = (x[n-1] + x[n-2])/2
```

Ersatz bei fast gleichen Nachbarsamples: der jeweilige Bruch wird `f(x[n-1]) / 2`. (belegt: [VICANEK], Gl. 4)

Für den Kompressor heißt das (Annahme): ADAA erster Ordnung bei 2-fachem Oversampling ist für tanh und Soft-Clip ein guter Mittelweg. Bei 2-facher Rate liegt die Nyquist-Nullstelle bei `fs` der Basisrate und stört das Nutzband kaum. Die halbe Sample Verzögerung bei 2-facher Rate ist ein Viertel Sample der Basisrate und muss in die Latenz- und Mix-Rechnung eingehen. Hard-Clip braucht 4-fach plus ADAA oder mehr.

---

## 5. Modelle der Hardware-Typen

### 5.1 FET: UREI/Universal Audio 1176

**Topologie.** Das 1176LN ist ein Feedback-Kompressor: Der Pegel wird hinter der Gain-Reduktion abgegriffen (am Ausgang des Vorverstärkers, vor dem Ausgangspegelregler). (belegt: [UA1176], „Theory of Operation“)

**Regelelement.** Ein FET arbeitet als spannungsgesteuerter Widerstand im unteren Zweig eines Spannungsteilers vor einer Vorverstärkerstufe. Je höher die Spannung am Gate, desto kleiner der Widerstand und desto weniger Verstärkung. FETs sind nichtlinear. Die LN-Schaltung (ab Revision C, von Brad Plunkett) hält die Drain-Source-Spannung klein und den FET so im linearen Bereich. Das Signal am FET muss deshalb klein sein, die Aufholverstärkung dahinter ist groß (Gesamtverstärkung 45 dB). (belegt: [UA1176], [UA-REV], [MOORE])

**Sidechain.** Zwei Phasenumkehrstufen mit zwei Dioden bilden einen Vollweggleichrichter. Ein Kondensator (C22) glättet. R55 bestimmt, wie schnell er lädt (Attack), R56, wie schnell er entlädt (Release). Die Ratio-Tasten legen eine Vorspannung an die Dioden, die die Schwelle bestimmt, und stellen den Pegel ein, der in den Sidechain geht. (belegt: [UA1176], „Gain Reduction Control Circuit“)

Das ist der analoge Peak-Detektor aus Abschnitt 1.5 (Gl. 12) samt seiner Fehler. (Annahme: Zuordnung der Schaltungsbeschreibung zu [GMR12])

**Daten.**

| Größe | Wert | Beleg |
|---|---|---|
| Attack | 20 bis 800 µs, schnellste Stellung am Rechtsanschlag | [UA1176] |
| Release | 50 ms bis 1,1 s | [UA1176] |
| Ratio | 4:1, 8:1, 12:1, 20:1 | [UA1176] |
| Schwelle | fest, Eingangsregler bestimmt den Abstand zur Schwelle | [UA1176] |
| Schwelle je Ratio | steigt mit der Ratio; laut Spezifikation −25 dBm bei 20:1, −32 dBm bei 4:1 | [SOS-1176] |
| Klirrfaktor | unter 0,5 % von 50 Hz bis 15 kHz mit Limiting bei 1,1 s Release | [UA1176] |
| Rauschabstand | über 81 dB bei Signal an der Schwelle | [UA1176] |

Eine Arbeit aus Huddersfield nennt 200 bis 800 µs Attack. Das Handbuch und Sound on Sound nennen 20 µs als untere Grenze. (belegt: [MOORE] gegen [UA1176], [SOS-1176])

**Kennlinie.** Das Knie wird mit steigender Ratio von weich zu hart. (belegt: [MOORE], Abschnitt 3.9.3) Laut UA sind Attack, Release und auch die Ratio programmabhängig. (belegt: [UA-0305]) Die tatsächliche Attack-Zeit variiert leicht mit der Ratio. (belegt: [UA1176COLL]) Gemessene Kennlinien mit Zahlen (Knie-Breite, effektive Ratio je Taste) habe ich nicht gefunden. (nicht belegbar)

**Bias.** Der „Q-Bias“ hält den FET knapp im leitenden Bereich. Das macht den Einsatz der Gain-Reduktion weich. Ein falsch eingestellter Bias erzeugt deutliche Verzerrung während der Gain-Reduktion. Unterschiede im Bias erklären einen Teil der Streuung zwischen Geräten. (belegt: [MOORE]; Abgleich über R59 in [UA1176])

**Mehrere Tasten („All Buttons“).** Die Ratio-Widerstände liegen in Reihe. Mehrere Tasten ändern den Widerstand im Ratio-Block und den Bias des FET. Das erhöht die Nichtlinearität stark. Der Effekt entsteht auch mit den beiden äußeren Tasten. (belegt: [MOORE])

**Programmabhängiges Release.** Siehe Abschnitt 2.2 (schnell, langsam, Übergangszeit). Die „Bluestripe“-Revisionen haben andere Werte für langsames Release und Übergangszeit als die „Blackface“-Revisionen. Konkrete Zeiten nennt UA nicht. (belegt: [UA1176COLL]; Zahlenwerte nicht belegbar)

**Verzerrung, gemessen** (Moore, Dissertation Huddersfield 2017, 1176 Rev D, 1 kHz, ohne Kompression):

| Eingangspegel | 0 dBu | +9 dBu | +16 dBu |
|---|---|---|---|
| THD | 0,01 % | 0,06 % | 0,25 % |

Weitere Befunde: Der Eingang ist sauber und wird erst bei absichtlich hohen Pegeln nichtlinear. Über +20 dBu entsteht deutliche Nichtlinearität, ab +25 dBu hartes Clipping. Das Blackface-Gerät verzerrt schon bei niedrigeren Pegeln hörbar und geht allmählicher ins Clipping als die Neuauflage. Während der Kompression entsteht nur harmonische Verzerrung, keine Seitenbänder. Die THD-Zahlen werden von der dritten Harmonischen bestimmt. Höhere Ratio bedeutet mehr Verzerrung, schnelleres Release ebenso. (belegt: [MOORE], Tab. 5-1, Abschnitte 5.3 und 6.7)

Eine Aufschlüsselung „überwiegend zweite und dritte Harmonische“ mit Zahlen je Harmonischer für das 1176 habe ich nicht gefunden. Belegt ist nur die Rolle der dritten Harmonischen. (nicht belegbar in dieser Form)

**Ausgangsübertrager.** Die Ausgangsstufe ist ein Class-A-Verstärker mit einem von Putnam entworfenen Übertrager. Zusätzliche Wicklungen liefern Gegenkopplung, der Übertrager liegt also in der Gegenkopplungsschleife. Seine Nichtlinearität wird dadurch korrigiert, die Ausgangsverzerrung ist sehr niedrig. (belegt: [UA1176], [SOS-1176], [UA-0305]) Für das Modell heißt das: Der Ausgangsübertrager des 1176 trägt wenig Sättigung bei, solange die Stufe nicht übersteuert. (Annahme)

**Revisionen E und H.**

| Merkmal | Rev E (Blackface, LN) | Rev H (Silverface) | Beleg |
|---|---|---|---|
| Frontplatte | schwarz eloxiert | gebürstetes Aluminium, roter „Off“-Knopf, blaues UREI-Logo | [UA-REV] |
| Eingang | passiver Abschwächer und Eingangsübertrager (Rev A bis F) | Differenzverstärker mit Operationsverstärker statt Übertrager (seit Rev G) | [UA1176], [UA-REV], [MIX-1176] |
| LN-Schaltung | ja (seit Rev C), auf der Hauptplatine (seit Rev D) | ja | [UA-REV] |
| Ausgangsstufe | Class A (2N3053), Übertrager mit Gegenkopplungswicklungen | Gegentakt (Class AB) seit Rev F, Übertrager B11148 mit 12 dB Verstärkung, mehr Ausgangsleistung | [UA1176], [UA-REV] |
| Programmabhängigkeit | ja (in Rev C neu abgestimmt) | laut UA in Rev G entfernt | [UA-REV] |
| Unterschied zum Vorgänger | Rev D plus Netzspannungsumschalter 110/220 V und 10-MOhm-Widerstand am Ratio-Schalter gegen Knackser | gegenüber Rev G nur Frontplatte und Anzeigeinstrument | [UA1176], [UA-REV], [MIX-1176] |

Messdaten zum Klang von Rev H (Klirrspektrum, Zeitverhalten im Vergleich zu Rev E) habe ich nicht gefunden. (nicht belegbar) Für das Modell bleiben als belegte Unterschiede: Eingangsstufe mit oder ohne Übertrager, Ausgangsstufe Class A oder Gegentakt mit anderem Übertrager, Release mit oder ohne Programmabhängigkeit.

**Vorhandene Modellierungsliteratur.** Gerat, Eichas, Zölzer: „Virtual Analog Modeling of a UREI 1176LN Dynamic Range Control System“, AES Convention 143 (2017), blockorientiertes Modell mit iterativer Optimierung. Kostenpflichtig, nicht gelesen. (belegt, nur Abstract: [GERAT]) Ein DAFx-Paper speziell zum 1176 habe ich nicht gefunden. (nicht belegbar)

### 5.2 Opto: Teletronix LA-2A mit T4-Zelle

**Regelelement.** Die T4-Zelle enthält eine Elektrolumineszenz-Platte und Cadmiumsulfid-Fotowiderstände (einen für die Gain-Reduktion, einen für das Messinstrument). Je größer das Signal an der Platte, desto heller, desto kleiner der Widerstand der Fotozelle. Die Fotozelle ist der untere Zweig eines Spannungsteilers im Signalweg. Ihr Widerstand geht nie ganz auf null. (belegt: [LA2A], [UA-LA2A])

**Topologie: widersprüchliche Angaben.**

- Blockschaltbild-Text im UA-Handbuch: Nach dem Eingangsübertrager geht das Signal in den Sidechain und in die Gain-Reduktion. Das liest sich wie Feed-forward. (belegt: [LA2A])
- Moore zitiert ein UA-Handbuch von 2000 (S. 11): Das LA-2A gilt als Feedback-Kompressor, weil das Signal, das den Sidechain treibt, vom gain-reduzierten Signal beeinflusst wird. (belegt: [MOORE]) Sound on Sound zählt optische Designs allgemein zu den Feedback-Typen. (belegt: [SOS-TOPO])
- Forum GroupDIY, Lesart des Schaltplans: Der Sidechain greift in der Mitte des Spannungsteilers ab. Mit geschlossenem Schalter (Compress) sieht der Sidechain dasselbe Signal wie die Aufholverstärkung, das ist Feedback. Mit offenem Schalter (Limit, R7 im Kreis) ist das Sidechain-Signal eine lineare Mischung aus Eingang und Ausgang, also weder rein Feedback noch rein Feed-forward. Die Schaltpläne von UREI und Teletronix beschriften den Schalter unterschiedlich. (belegt als Forenaussage, nicht am Schaltplan nachgeprüft: [GDIY])

Für das Modell (Annahme): Compress als Feedback, Limit als Mischung aus Feedback und einem Anteil Eingangssignal im Sidechain. Der Mischanteil ist ein Abstimmparameter.

**Bedienung.** Zwei Regler: „Peak Reduction“ stellt die Verstärkung des Sidechains ein (mehr Verstärkung = niedrigere Schwelle, mehr Kompression), „Gain“ den Ausgang. Schalter Compress/Limit. (belegt: [LA2A])

**Daten.**

| Größe | Wert | Beleg |
|---|---|---|
| Gain-Reduktion | bis 40 dB | [LA2A] |
| Ratio | Compress etwa 3:1, Limit etwa unendlich:1; nichtlinear und frequenzabhängig, „keine absoluten Werte“ | [UA-LA2A-COLL] |
| Attack | Handbuch: „sehr schnell“; UA-Hilfeseite: im Mittel 10 ms, fest | [LA2A], [UA-LA2A] |
| Release, erste Stufe | etwa 60 ms für 50 % (Handbuch-Text an anderer Stelle: 40–80 ms bis etwa zum halben Dunkelwiderstand) | [LA2A] |
| Release, zweite Stufe | Handbuch: 0,5 bis 5 s für vollständiges Release, je nach vorheriger Reduktion; UA-Hilfeseite: 1 bis 15 s | [LA2A], [UA-LA2A] |
| volle Erholung der Zelle | kann „einige Minuten“ dauern | [UA-LA2A-COLL] |
| Klirrfaktor | unter 0,35 % bei +10 dBm, unter 0,75 % bei +16 dBm | [LA2A] |
| Röhren | 2× 12AX7A, 12BH7A, 6AQ5 | [LA2A] |

Andere Quellen nennen für Compress 4:1 (Mix, UA-Pedal, ein Klon-Test). (belegt, nur Suchtreffer: Abweichung zu [UA-LA2A-COLL])

**Zweistufiges Release und „Memory“.** Beides kommt aus der Fotozelle und ist nicht eigens konstruiert. Wie lange die Zelle zur Erholung braucht, hängt davon ab, wie lange und wie hell sie beleuchtet war. Folge: Das Release ist langsamer, wenn das Gerät länger oder stärker komprimiert hat. Attack und Release sind am Gerät nicht einstellbar. (belegt: [LA2A], [UA-LA2A])

**Sidechain-Filter.** Poti R37 hebt die Höhen im Sidechain an (für FM-Preemphasis gedacht). Werkseinstellung ist flach. (belegt: [LA2A])

**Frequenzabhängigkeit.** Die T4-Antwort ist programm- und frequenzabhängig. (belegt: [UA-LA2A]) Moore misst, dass tiefe Frequenzen etwas stärker abgesenkt werden, der Unterschied liegt bei etwa 0,2 dB. (belegt: [MOORE], Abschnitt 5.3)

**Gemessenes Zeitverhalten** (Moore, ein Gerät, Tonburst, Gesangs-Einstellung): 63 % der Gain-Reduktion nach etwa 125 ms, volle Reduktion nach etwa 1100 ms, Release etwa 1300 ms, mehrstufiger Attack. Alte T4-Zellen haben schnellere Attack-Zeiten und zeigen Welligkeit im Release. (belegt: [MOORE]) Das passt nicht zu „10 ms Attack“. Die 10 ms beschreiben wohl den ersten schnellen Teil, die 125 ms den Großteil des Weges. (Annahme)

**Verzerrung, gemessen** (Moore, 1 kHz):

| | 0 dBu | +9 dBu | +16 dBu |
|---|---|---|---|
| THD ohne Kompression | 0,20 % | 0,50 % | 0,90 % |
| 2. Harmonische | −54 dB | | −41 dB |
| 3. Harmonische | −85 dB | | −57 dB |

Während der Kompression dominieren ungerade Harmonische: 3 kHz bei −32 dB, 5 kHz bei −45 dB unter dem Testton. Im Release geht die Nichtlinearität zurück. (belegt: [MOORE], Tab. 5-1 und Abschnitt 5.2)

Lesart für das Modell (Annahme): Die Röhrenstufe liefert im Ruhezustand vor allem die zweite Harmonische (asymmetrische Kennlinie). In der Kompression kommen ungerade Harmonische dazu, vermutlich weil die Elektrolumineszenz-Platte mit der Signalfrequenz flackert und die Fotozelle dem teilweise folgt (Gain-Modulation mit doppelter Signalfrequenz erzeugt die dritte Harmonische). Die Ursache ist nicht belegt, nur das Spektrum.

**Vorhandene Modellierungsliteratur.**

- Najnudel, Müller, Hélie, Roze (DAFx 2023): physikalisches, passives Port-Hamilton-Modell eines Vactrols (VTL5C3/2), mit programmabhängiger Dynamik, an einem einfachen optischen Kompressor simuliert. Attack deutlich schärfer als Release. Frühere Modelle (Parker und D'Angelo 2013, Eichas und Zölzer 2016) kombinieren eine gemessene statische Kennlinie mit Tiefpässen für die Dynamik des Fotowiderstands. (belegt: [VACTROL]; die beiden früheren Arbeiten nur als Zitat darin)
- Wright und Välimäki (DAFx 2022): Grey-Box-Modell aus statischem Gain-Computer, Pegeldetektor (einpolig, umschaltend oder von einem kleinen RNN moduliert) und Make-up, trainiert auf LA-2A-Aufnahmen (Datensatz SignalTrain). (belegt: [WRIGHT])
- Simionato und Fasciani (arXiv 2408.12549): neuronale Black-Box-Modelle für LA-2A und TubeTech CL 1B. Schneller Attack mit langsamem Release ist am schwersten zu treffen. (belegt: [SIMIONATO])

Ein veröffentlichtes, einfaches Formelmodell der T4-Zelle mit Zahlenwerten (Zeitkonstanten als Funktion der Beleuchtungsdauer) habe ich nicht gefunden. (nicht belegbar)

Vorschlag für den Baukasten (Annahme, an Messungen und an den Handbuchwerten abzugleichen): Gain-Reduktion als Summe zweier Zustände. Der schnelle Zustand hat Attack um 10 ms und Release um 60 ms und trägt etwa die Hälfte. Der langsame Zustand lädt langsamer (Größenordnung 100 ms bis 1 s) und entlädt mit einer Zeitkonstante zwischen 0,5 und 5 s. Ein dritter, sehr langsamer „Memory“-Zustand integriert die Gain-Reduktion über Sekunden und verlängert die Entladezeit des langsamen Zustands. Kennlinie weich (breites Knie), Compress etwa 3:1, Limit sehr hohe Ratio.

### 5.3 VCA: dbx 160

Quelle: Originalhandbuch dbx 160/161, Volltext gelesen. [DBX160]

**Topologie.** Echte RMS-Pegelerkennung und Feed-forward-Gain-Reduktion. Durch Feed-forward erreicht das Gerät stabile unendliche Kompression (etwa 120:1). (belegt: [DBX160])

**Daten.**

| Größe | Wert |
|---|---|
| Ratio | stufenlos 1:1 bis 120:1 („unendlich“) |
| Schwelle | stufenlos 10 mV (−38 dB) bis 3 V (+12 dB) |
| Attack | 15 ms für 10 dB Pegeländerung über der Schwelle, 5 ms für 20 dB, 3 ms für 30 dB; definiert als Zeit, um das Signal um 63 % der Pegeländerung zu reduzieren |
| Release | Rate 120 dB/s |
| Verzerrung | 0,075 % zweite Harmonische bei unendlicher Kompression und +4 dBm Ausgang; 0,5 % dritte Harmonische typisch bei unendlicher Ratio |
| Frequenzgang der Verzerrung | Die dritte Harmonische fällt linear mit steigender Frequenz: bei 100 Hz halb so groß wie bei 50 Hz |

Attack und Release sind nicht einstellbar und „folgen der Hüllkurve“. (belegt: [DBX160])

Hartes Knie: Das 160A-Handbuch nennt die „klassische Hard-Knee-Kurve, bekannt geworden durch die originalen dbx 160, 161 und 162“. Das 160A hat fast dieselben Zeitangaben: Attack typisch 15 ms für 10 dB, 5 ms für 20 dB, 3 ms für 30 dB; Release typisch 8 ms für 1 dB, 80 ms für 10 dB, 400 ms für 50 dB, Rate 125 dB/s. (belegt: [DBX160A])

**Warum die Zeiten vom Pegelsprung abhängen.** Der RMS-Detektor (dbx-Technik, heute THAT 2252) mittelt das Quadrat des Signals mit einem einpoligen Filter in der Log-Domäne und gibt den Logarithmus aus. Attack und Release sind dadurch fest aneinander gekoppelt, getrennte Einstellung ist bei echter RMS-Antwort nicht möglich. Das Release ist in der dB-Darstellung eine Gerade, weil der exponentielle Abfall des Mittelwerts im Logarithmus linear ist. Der Attack folgt `1 - exp(-t/tau)` im Linearen und wirkt in dB steiler. Die Zeitkonstante bestimmt auch die Welligkeit bei der doppelten Signalfrequenz. (belegt: [THAT2252])

Nachrechnung (Annahme: eigene Rechnung, deckt sich mit den Handbuchwerten): Mittelt man das Leistungssignal mit `tau`, fällt der Pegel im Release mit `10·log10(e)/tau = 4,34/tau` dB/s. 120 dB/s ergibt `tau = 36 ms`. Für einen Pegelsprung um `D` dB nach oben erreicht der Detektor 63 % von `D` (in dB) nach

```
t = -tau · ln(1 - (10^(0,63·D/10) - 1) / (10^(D/10) - 1))
```

Das ergibt 16,3 ms für 10 dB, 6,9 ms für 20 dB und 2,9 ms für 30 dB. Das Handbuch nennt 15, 5 und 3 ms. Mit 125 dB/s (160A) sind es 15,7 / 6,6 / 2,8 ms. Ein einziger Leistungsmittelwert mit etwa 35 ms Zeitkonstante bildet also das gesamte veröffentlichte Zeitverhalten des dbx 160 nach.

Die mit der Frequenz fallende dritte Harmonische passt zur Welligkeit des RMS-Detektors bei `2·f`, die den Gain moduliert. (Annahme: Verknüpfung der beiden belegten Aussagen)

### 5.4 VCA: SSL-G-Buskompressor

**Topologie.** Feedback, über einen zweiten VCA im Sidechain. Die Eingangssignale gehen auf einen Sidechain-VCA, der als mitlaufende Kopie die Gain-Reduktion der Haupt-VCAs nachbildet. So konnte das Pult dieselben Haupt-VCAs für Kompression, Fader und Automatik nutzen, ohne auf Feed-forward auszuweichen. Hinter dem Sidechain-VCA folgt ein Vollweggleichrichter. (belegt: [GYRAF]; ebenso [GMR12], Abschnitt 3.1.1, und [SOS-TOPO], das den SSL-G-Buskompressor zu den Feedback-Designs zählt)

**Sidechain.** Der Ratio-Schalter fügt nach dem Gleichrichter einen Offset hinzu und stellt die Verstärkung ein. Er verschiebt damit auch die Schwelle etwas, um Pegelunterschiede zwischen den Ratios auszugleichen. Das gleichgerichtete Signal lädt über einen Widerstand (Attack-Schalter) einen Tantal-Kondensator (Release-Schalter) mit jeweils eigenem Entladewiderstand. Die eigentliche Schwelle ist die Diodenspannung von 0,6 V zwischen Gleichrichter und Zeitglied. Der Schwellenregler addiert eine Gleichspannung auf den Sidechain-VCA, erhöht also dessen Verstärkung. (belegt: [GYRAF])

Das ist ein Peak-Detektor (Gleichrichter plus RC-Glied), kein RMS-Detektor. (Annahme: Einordnung der Schaltungsbeschreibung)

**Daten.**

| Größe | Wert | Beleg |
|---|---|---|
| Ratio | 2:1, 4:1, 10:1 | [GYRAF], [UAD-SSL] |
| Attack | 0,1 / 0,3 / 1 / 3 / 10 / 30 ms | [GYRAF], [UAD-SSL] |
| Release | 0,1 / 0,3 / 0,6 / 1,2 s und Auto | [GYRAF], [UAD-SSL] |
| Schwelle | Klon: −20 bis +20 dBm; UA-Plug-in: ±15 dB | [GYRAF], [UAD-SSL] |
| Auto-Release | zwei Zeitglieder: 91 kOhm + 6,8 µF und 750 kOhm + 0,47 µF | [GYRAF] |
| Stereo | ein Reglersatz für beide Kanäle | [UAD-SSL] |

Der spätere SSL G Comp hat andere Werte (Ratio 1,5 bis 10, Release 0,1 bis 1,6 s). (belegt, nur Suchtreffer)

**Knie.** Der Kniepunkt ändert sich absichtlich mit der Ratio: Niedrigere Ratio senkt die wirksame Schwelle, damit die empfundene Lautheit gleich bleibt. (belegt: [UAD-SSL]) Das Knie beginnt eher weich und wird mit höherer Ratio härter. (belegt, nur Suchtreffer: Bonedo-Test des G Comp) Zahlenwerte für die Kniebreite habe ich nicht gefunden. (nicht belegbar)

**Verzerrung.** Die Verzerrung der VCAs (dbx 202, 2150, THAT 2180/2181) ist laut Gyraf fast ausschließlich zweite Harmonische und hängt am Symmetrie-Abgleich. (belegt: [GYRAF])

**Sidechain-Filter.** Das Original hat keins. UA hat in seinem Plug-in einen Hochpass mit 12 dB/Oktave im Sidechain ergänzt. (belegt: [UAD-SSL])

### 5.5 VCA: Focusrite Red 3

Öffentlich ist wenig Technisches zu finden.

- Zweikanaliger Kompressor und Limiter, als zwei Mono-Kanäle oder als Stereo-Paar mit einem Reglersatz. (belegt: [RED])
- Ein einziger VCA im Signalweg, Focusrite-Eigenentwicklung, diskret und symmetrisch. Der Sidechain enthält drei VCAs in Reihe, die getrennte Steuerspannungen für Kompression und Limiting erzeugen. Ergebnis laut Focusrite: „echte Kompression gefolgt von Limiting“ statt einer Kompression, die in Limiting übergeht. Der Sidechain arbeitet in Class A. Kompression und Limiting reagieren auf Spitzenwerte, nicht auf gemittelten RMS. (belegt: [RED37])
- Regler je Kanal: Ratio, Threshold, Attack, Release, Make-up. Taste „Auto“ für das Release (Abschnitt 2.2). Key-Eingang für externen Sidechain. (belegt: [RED])
- Limiter: eigene, absolute Schwelle, unabhängig von der Kompressor-Schwelle, wirkt nach der Kompression. Liegt sie unter der Kompressor-Schwelle, arbeitet der Limiter nicht. (belegt: [RED])
- Verzerrung: 0,02 % bei 0 dBu und 1 kHz, 0,006 % bei +10 dBu, 0,004 % bei +20 dBu. Frequenzgang 5 Hz bis 200 kHz (−3 dB). Rauschen besser als −80 dB unter +4 dBu. (belegt: [RED37])
- Optisch ist das Gerät nicht, das Regelelement ist ein VCA. (belegt: [RED37])
- Limiter-Schwelle −24 bis +12 dB in 3-dB-Schritten; das Red-3-Plug-in wird als Soft-Knee-Kompressor beschrieben. (belegt, nur Suchtreffer)

Nicht gefunden: Zahlenbereiche für Ratio, Attack und Release, die Kniebreite, das Zeitgesetz der Auto-Stellung und ob das Gerät feed-forward oder im Feedback arbeitet. Die Beschreibung „Sidechain mit drei VCAs in Reihe“ könnte auf ein Feedback über VCA-Kopien hindeuten wie bei SSL, das ist aber Spekulation. (nicht belegbar)

Für das Modell (Annahme): sauberster der drei VCA-Typen, Peak-Detektor in der Log-Domäne, weiches Knie, Auto-Release proportional zum Überschuss über der Schwelle, getrennter Limiter hinter dem Kompressor, keine Sättigungsstufe oder nur eine sehr schwache. Zahlenwerte müssen aus einer Messung oder einem Handbuch mit Spezifikationsseite kommen.

### 5.6 Was ein gemeinsamer Baukasten nachbilden kann

| Baustein | Digital | Red 3 | dbx 160 | SSL G | 1176 Rev E | 1176 Rev H | LA-2A |
|---|---|---|---|---|---|---|---|
| Topologie | FF | offen, vorerst FF | FF | FB | FB | FB | FB, in Limit FB mit Eingangsanteil |
| Detektor | Peak, Log, geglättet entkoppelt | Peak | RMS (Leistungsmittel, ein tau) | Peak, linear, RC | Peak, linear, RC | Peak, linear, RC | Zelle: mehrstufig mit Memory |
| Zeitgesetz | tau_A, tau_R frei | Regler plus Auto | fest, etwa 35 ms Leistungsmittel | 6 Attack-, 4 Release-Stufen plus Auto (zwei RC) | 20–800 µs, 50 ms–1,1 s, programmabhängig | wie E, ohne Programmabhängigkeit | fest, zweistufig, pegel- und dauerabhängig |
| Kennlinie | Knie frei | weich | hart | Knie und Schwelle hängen an der Ratio | Knie mit der Ratio von weich zu hart, Schwelle hängt an der Ratio | wie E | weich; etwa 3:1 oder Limit |
| Sättigung | keine | keine | sehr gering | gering, 2. Harmonische | FET, Eingangsübertrager, Class-A-Ausgang | FET, OP-Eingang, Gegentakt-Ausgang | Röhre und Übertrager; 2. Harmonische, in Kompression 3. und 5. |

Zeilen „Topologie“, „Detektor“, „Zeitgesetz“ und „Kennlinie“ fassen die belegten Angaben aus 5.1 bis 5.5 zusammen. Die Einträge für Red 3 und die Zuordnung der Detektortypen zu den Formeln aus Abschnitt 1 sind Annahmen.

Der Baukasten braucht also diese Schalter (Annahme, Ableitung aus der Tabelle):

1. Sidechain-Abgriff: Eingang, Ausgang (mit einem Sample Verzögerung, bei höherer Rate) oder Mischung aus beiden.
2. Detektor: Peak oder Leistungsmittel (RMS). Domäne linear oder Log. Vor oder nach dem Gain-Computer.
3. Ballistik: geglättet entkoppelt (sauber), analoger Peak-Detektor nach Gl. 12 (für FET und SSL, mit seinen Pegelfehlern), dazu ein zweiter langsamer Zustand für Auto-Release und ein dritter für das Opto-Memory.
4. Kennlinie: Schwelle, Ratio, Knie, dazu eine Kopplung von Schwelle und Knie an die Ratio (1176, SSL).
5. Sättigungsstufen vor und hinter der Gain-Stufe mit wählbarer Kennlinie und Asymmetrie, optional pegelabhängig von der Gain-Reduktion.

Was der Baukasten nicht leistet: bauteilgenaue Schaltungssimulation. Berners warnt, dass man Nichtlinearitäten vor und hinter dem Detektorfilter getrennt modellieren muss, weil sie sich nicht über das Filter hinweg vertauschen lassen, und dass ein Gerät allein aus Kennlinie und Zeiten nicht zu charakterisieren ist. (belegt: [BERN06]) Bei Feedback-Typen entsteht ein Teil des Verhaltens (weiches Knie, pegelabhängige Zeiten) erst aus der Schleife selbst. Diese Typen als Feedback zu rechnen ist daher besser, als ihr Verhalten feed-forward nachzuformen. (Annahme, gestützt auf [AB03] und [FLORU])

---

## 6. Sättigungsmodelle

### 6.1 tanh und Polynome

Waveshaping: Die Form des Ausgangs hängt von der Kennlinie und von der Eingangsamplitude ab. Deshalb gehört ein Eingangspegelsteller vor die Kennlinie. (belegt: [PUCKETTE])

Ein Polynom N-ter Ordnung erzeugt Harmonische bis zur N-ten. (belegt sinngemäß: [BERN06], Oversampling-Regel) Tschebyschow-Polynome: `T_k(cos(theta)) = cos(k·theta)`, das k-te Polynom macht aus einem Sinus mit Amplitude 1 genau die k-te Harmonische. Bei anderer Amplitude entsteht ein Gemisch. (belegt, nur Suchtreffer: Lehrbuchseiten der CMU und von Puckette; die Identität selbst ist Mathematik)

Kleinsignal-Formeln für einen Sinus mit Amplitude `A` (Annahme: eigene Herleitung aus `sin^3 = (3·sin(x) - sin(3x))/4` und `sin^2 = (1 - cos(2x))/2`):

```
y = x - a3·x^3   ->  HD3 = a3·A^2 / 4                (für kleine A)
y = x + a2·x^2   ->  HD2 = a2·A / 2, dazu Gleichanteil a2·A^2/2
```

Für `tanh(x)` (Reihe `x - x^3/3 + ...`) also `HD3 = A^2 / 12`. Numerisch geprüft (FFT, kohärent abgetastet):

| A (Spitze, vor tanh) | HD3 gemessen | A²/12 | HD5 | THD |
|---|---|---|---|---|
| 0,1 | 0,083 % | 0,083 % | 0,0001 % | 0,083 % |
| 0,25 | 0,513 % | 0,521 % | 0,003 % | 0,513 % |
| 0,5 | 1,96 % | 2,08 % | 0,05 % | 1,96 % |
| 1,0 | 6,68 % | 8,33 % | 0,56 % | 6,71 % |
| 2,0 | 16,9 % | 33,3 % | 3,85 % | 17,3 % |

(Annahme: eigene Rechnung. Die Näherung gilt bis etwa `A = 0,5`.)

### 6.2 Asymmetrie für geradzahlige Harmonische

Eine punktsymmetrische Kennlinie (tanh, Hard-Clip) erzeugt nur ungerade Harmonische. Asymmetrisch geclippte Signale haben einen höheren Anteil gerader Harmonischer. (belegt: [MOORE], Abschnitt 3; für den Hard-Clip nur Suchtreffer)

Einfachste Asymmetrie: Vorspannung `b` vor der Kennlinie, Gleichanteil danach abziehen, `y = tanh(x + b) - tanh(b)`. Für kleine `A` gilt `HD2 = tanh(b) · A / 2`. Numerisch geprüft bei `A = 0,5`: `b = 0,05` ergibt 1,13 % (Formel 1,25 %), `b = 0,1` ergibt 2,26 % (2,49 %), `b = 0,2` ergibt 4,48 % (4,93 %). HD3 bleibt dabei bei etwa 1,9 %. (Annahme: eigene Herleitung und Rechnung)

Der Gleichanteil ändert sich mit dem Pegel. Dahinter gehört ein Hochpass bei wenigen Hertz. (Annahme)

### 6.3 Klirrfaktor gezielt einstellen

Vorgehen (Annahme, eigener Vorschlag):

1. Zielvorgabe als „THD in Prozent bei Referenzpegel“ und „Verhältnis zweite zu dritter Harmonischer“ festlegen, zum Beispiel aus den Messwerten in Abschnitt 5 (1176 Rev D: 0,25 % bei +16 dBu; LA-2A: 0,9 % bei +16 dBu, zweite Harmonische dominant).
2. Startwerte aus den Kleinsignal-Formeln: Für tanh ist `A = sqrt(12 · HD3)`. 0,25 % verlangen `A = 0,17`, also muss der Referenzpegel intern auf 0,17 skaliert werden. `b` aus `HD2 = tanh(b)·A/2`.
3. Offline nachregeln: Sinus mit Referenzpegel durch das Modell, FFT, `A` und `b` iterativ anpassen, bis THD und Harmonischen-Verhältnis stimmen.
4. Nach der Kennlinie um `1/A` zurückskalieren, damit die Kleinsignalverstärkung 1 bleibt.

Wahrnehmbarkeit: Berners nennt als oft zitierten Wert 0,7 % THD für Musik (bei einer Klirrverteilung wie von einer Pentode in Class A). Höhere Harmonische wiegen schwerer, die vierte ist 6 dB unter der zweiten schon wahrnehmbar. Bei Sinustönen liegen die Schwellen deutlich niedriger. Verzerrungen, die kürzer als 5 ms dauern, nimmt man schlechter wahr. (belegt: [BERN06])

Verzerrung abhängig von der Gain-Reduktion: Bei vielen Geräten hängen Menge und Art der Verzerrung mit der Gain-Reduktion zusammen. Berners empfiehlt, sie bei festgehaltener Gain-Reduktion als Funktion der Gain-Reduktion zu messen und so ins Modell zu übernehmen. (belegt: [BERN06])

### 6.4 Übertrager-Sättigung

Die Kernsättigung einer Spule oder eines Übertragers tritt vor allem bei großen Strömen und tiefen Frequenzen auf. Die magnetische Flussdichte ergibt sich aus dem Zeitintegral der Spannung, und oberhalb einer Sättigungsflussdichte steigt sie nicht weiter. Moro und McPherson modellieren das ohne Hysterese über eine zeitveränderliche Induktivität. (belegt: [MORO])

Aus dem Integral folgt: Bei gleicher Spannung ist der Fluss umgekehrt proportional zur Frequenz. Ein 50-Hz-Ton sättigt den Kern 20-mal früher als ein 1-kHz-Ton gleichen Pegels. (Annahme: direkte Folge der belegten Integralbeziehung)

Vollständiges Modell mit Hysterese: Holters und Zölzer (DAFx 2016) schreiben das Jiles-Atherton-Magnetisierungsmodell als Differentialgleichung in der Zeit und binden es in eine Schaltungssimulation ein. Anlass ist der Ausgangsübertrager von Röhrenverstärkern. (belegt: [HOLTERS-JA])

Einfaches Modell für den Baukasten (Annahme, eigener Vorschlag): Tiefen vor einer milden Kennlinie anheben und danach spiegelbildlich absenken (Low-Shelf oder leckender Integrator vorher, Gegenstück danach). Die Kleinsignalantwort bleibt flach, die Verzerrung steigt zu tiefen Frequenzen. Parameter: Eckfrequenz, Hub, Sättigungspegel.

Wie stark ein Übertrager im Modell sättigen soll, hängt vom Gerät ab. Beim 1176 liegt der Ausgangsübertrager in der Gegenkopplung und verzerrt wenig (Abschnitt 5.1). Für die Eingangsübertrager von 1176 Rev E und LA-2A habe ich keine Messdaten gefunden. (nicht belegbar)

### 6.5 Aliasingarm bleiben

- Je schärfer die Kennlinie, desto mehr hohe Harmonische. Hard-Clipping ist der schlimmste Fall. (belegt: [KAHLES])
- Milde Sättigung (tanh mit `A` unter 0,5): HD5 liegt unter 0,05 %, HD7 noch tiefer. ADAA erster Ordnung bei 2-fachem Oversampling reicht voraussichtlich. Mit Messung nach Abschnitt 7.5 bestätigen. (Annahme, gestützt auf die Tabelle in 6.1)
- Soft-Clip und Hard-Clip als Effekt: 4-fach plus ADAA, bei Hard-Clip 8-fach als Option. (Annahme, gestützt auf [PZL16], Tab. 1, und [KAHLES])
- Polynom-Kennlinien haben eine bekannte höchste Ordnung, das Oversampling lässt sich exakt auslegen (Abschnitt 4.2). Außerhalb des Arbeitsbereichs muss das Polynom in eine konstante Decke übergehen, sonst läuft es weg. (Annahme)

---

## 7. Messmethoden für den Offline-Nachweis

### 7.1 Statische Kennlinie

Die statische Kennlinie verknüpft Eingangs- und Ausgangspegel für eingeschwungene Signale, üblicherweise Sinustöne. (belegt: [BERN06])

Verfahren (Annahme): Sinus bei 1 kHz, Pegel in 1-dB-Stufen von −80 bis 0 dBFS, jede Stufe so lange, bis der Kompressor eingeschwungen ist (mindestens das Fünffache der längsten Zeitkonstante, beim Opto-Typ mehrere Sekunden wegen des Memory-Effekts), Ausgangspegel im letzten Teil der Stufe messen. Auftragen gegen Gl. 4. Aufwärts und abwärts messen, weil Opto- und Feedback-Typen Hysterese zeigen können.

Peak- und RMS-Detektor zeigen bei Sinus unterschiedliche Pegel (Faktor Wurzel 2, 3 dB). Die Schwelle muss für die Messung entsprechend definiert sein. (Annahme)

### 7.2 Attack und Release

Normen und Definitionen:

- IEC 60268-8 („Sound system equipment, Part 8: Automatic gain control devices“, erste Ausgabe 1973) enthält die Abschnitte „Attack time (gain reduction time)“, „Recovery time (gain restoring time)“ und „Attack-transient ratio“. (belegt, nur Inhaltsverzeichnis der Vorschau: [IEC-PREV]) Der Normtext ist kostenpflichtig. Den Wortlaut der Definition konnte ich nicht lesen. Eine Forenaussage nennt „Zeit bis zum Erreichen von 2 dB Abstand zum Zielwert“, das ist unbestätigt. (nicht belegbar)
- Allgemeine Definition: Attack-Zeit ist die Zeit zwischen dem Überschreiten der Ansprechschwelle am Eingang und dem Zeitpunkt, an dem das Gerät in festgelegter Weise oder festgelegtem Maß reagiert. (belegt: [WIKI-ATTACK])
- dbx: Zeit, bis das Signal um 63 % der Pegeländerung reduziert ist, angegeben für Sprünge von 10, 20 und 30 dB über der Schwelle. Release als Rate in dB/s. (belegt: [DBX160])
- Giannoulis u. a.: Zeitkonstante bei 63 %, alternativ 10 bis 90 %. (belegt: [GMR12])
- Eine AES-Norm, die Attack und Release von Kompressoren definiert, habe ich nicht gefunden. (nicht belegbar)

Verfahren (Annahme, angelehnt an die Tonburst-Messungen in [MOORE] und an die dbx-Definition): Sinus (zum Beispiel 1 kHz) springt von einem Pegel unter der Schwelle auf einen Pegel `D` dB darüber und nach dem Einschwingen zurück. Aus dem Ausgang die Gain-Kurve in dB berechnen (Ausgangshüllkurve geteilt durch Eingangshüllkurve). Ablesen: Zeit bis 63 % der endgültigen Gain-Änderung in dB und Zeit von 10 auf 90 %. Für `D` = 10, 20, 30 dB wiederholen. Programmabhängige Typen zusätzlich mit kurzer und langer Haltezeit über der Schwelle messen (50 ms und 5 s), um Auto-Release und Opto-Memory zu zeigen.

Zusätzliche Maße aus der Literatur:

- Effektive Ratio mit amplitudenmoduliertem Sinus `x[n] = (1 + m·cos(2·pi·f_m·n)) · cos(2·pi·f_c·n)`: Seitenband-Abstand zum Träger vor und nach der Kompression vergleichen, über die Modulationsfrequenz auftragen. (belegt: [GMR12], Gl. 24)
- „Fidelity of Envelope Shape“: Korrelation der Hüllkurven in dB vor und nach der Kompression. (belegt: [GMR12])

### 7.3 THD und THD+N

THD: Ein einzelner Sinus geht durchs Gerät, die Amplituden der Harmonischen werden zum Grundton ins Verhältnis gesetzt, als Wurzel der Quadratsumme. (belegt: [MOORE], Kapitel 2)

Beim Kompressor zwei Messungen trennen: Verzerrung des Audiopfads bei festgehaltener Gain-Reduktion (Sidechain abtrennen oder mit konstantem Signal treiben) und Modulationsverzerrung bei laufendem Sidechain. (belegt: [BERN06]) Im Modell geht das direkt: Gain einfrieren.

Giannoulis u. a. messen THD über der Frequenz bei festen Einstellungen (Schwelle −20 dB, Ratio 7, Attack 1 ms, Release 15 ms). Das ist ein brauchbarer Vergleichstest für Detektorvarianten. (belegt: [GMR12], Abb. 9)

AES17 definiert Vollaussteuerung über einen 997-Hz-Sinus, dessen positiver Spitzenwert die positive digitale Vollaussteuerung erreicht. Aktuelle Ausgabe AES17-2020. Den Normtext habe ich nicht gelesen. (belegt, nur Suchtreffer: [AES17])

FFT-Praxis (Annahme: Standardwissen, im Einklang mit den Suchtreffern zu TI-Applikationsschriften):

- Kohärente Abtastung: Testfrequenz `f = k · fs / N` mit ganzzahligem `k`, teilerfremd zu `N`. Grundton und Harmonische fallen dann genau auf FFT-Linien, es gibt keinen Leck-Effekt, ein Rechteckfenster reicht.
- Ohne kohärente Abtastung ein Fenster mit hoher Nebenkeulendämpfung nehmen (Blackman-Harris mit vier oder sieben Termen) und die Leistung über die Hauptkeule summieren.
- THD+N: Grundton entfernen (Linie nullen oder Sinus anpassen und abziehen), Rest über die Messbandbreite (20 Hz bis 20 kHz) aufsummieren.
- Bei kohärenter Abtastung im digitalen Modell ist alles, was nicht auf `m · k` liegt, entweder Rauschen, Aliasing oder Modulationsprodukt. Das trennt Klirr von Aliasing sauber.
- In 64-Bit-Gleitkomma rechnen und lang genug mitteln, sonst begrenzt das Rechenrauschen die Messung.

### 7.4 Null-Test

Verfahren (Annahme):

- Bypass-Äquivalenz: Bei Ratio 1:1, Sättigung aus und Mix 100 % muss Ausgang minus (um die gemeldete Latenz verzögerter) Eingang null ergeben. Mit linearphasigem Oversampling bleibt die Abweichung im Durchlassbereich der Filter, mit ADAA bleibt der Höhenabfall aus Abschnitt 4.4 als Rest.
- Mix-Test: Bei Mix 0 % muss der Ausgang dem verzögerten Eingang entsprechen. Bei 50 % darf kein Kammfilter entstehen. Das prüft die Latenzkompensation des trockenen Pfads.
- Regressions-Null: Ausgang gegen eine gespeicherte Referenzdatei subtrahieren, Restpegel protokollieren.
- Latenz: Impuls oder Kreuzkorrelation, Ergebnis mit der an den Host gemeldeten Latenz vergleichen.

### 7.5 Aliasing

- Sinus-Sweep von 0 bis 22 kHz durch die Nichtlinearität, Spektrogramm ansehen. Harmonische laufen als steigende Linien, Aliasing erscheint als gespiegelte, fallende Linien. (belegt: [PZL16], Abb. 3 und 4)
- Störabstand über eine Maske: Spektrogramm einer „idealen“ Version (bei sehr hoher Abtastrate gerechnet, im Paper 11,2 MHz) bestimmt, welche Bins zum Nutzsignal gehören. Verhältnis der Leistung innerhalb zur Leistung außerhalb der Maske. (belegt: [PZL16])
- Wahrnehmungsmaß: A-bewertetes Noise-to-Mask-Ratio, Grenze zwischen hörbar und unhörbar bei −10 dB. (belegt: [KAHLES])
- Einzelton-Variante (Annahme): Kohärent abgetasteter Sinus mit hoher Grundfrequenz (zum Beispiel nahe 5 kHz, 10 kHz und 15 kHz). Summe aller Linien, die nicht auf Vielfachen des Grundtons liegen, im Verhältnis zum Grundton. Für den Kompressor zusätzlich mit schnellstem Attack und Release und einem Testton, der die Gain-Stufe moduliert (zwei Töne oder amplitudenmodulierter Ton).
- Zielwert (Annahme): nichtharmonische Anteile unter −100 dBFS für den sauberen Typ, unter −90 dBFS mit Sättigung. Diese Zahlen sind ein Vorschlag, keine Norm.

### 7.6 Zipper-Test

Verfahren (Annahme): Sinus bei 100 Hz und bei 1 kHz, währenddessen jeden Parameter einzeln über seinen ganzen Bereich fahren (in 50 ms und in 2 s), dazu Sprünge. Den Grundton herausfiltern und den Rest als Spektrogramm und als Spitzenpegel bewerten. Treppen im Parameter zeigen sich als Seitenbänder im Abstand der Blockrate (bei 64 Samples und 48 kHz: 750 Hz). Bestanden, wenn der Rest nicht über dem liegt, was eine ideale glatte Fahrt rechnerisch erzeugt. Zusätzlich mit verschiedenen Blockgrößen wiederholen; das Ergebnis darf nicht von der Blockgröße abhängen.

---

## 8. Parameter-Glättung und Denormals

### 8.1 Glättung

Die sprunginvariant diskretisierten Einpolfilter des Detektors (Gl. 5, 7) haben die Kondensatorspannung als Zustand. Ändert man die Koeffizienten im Betrieb, entstehen keine Klicks. (belegt: [GMR12]) Attack und Release dürfen also pro Sample neu gesetzt werden. Das brauchen die adaptiven Verfahren aus Abschnitt 2.3 ohnehin.

Gängige Glätter: Einpol `y[n] = y[n-1] + k·(Ziel - y[n-1])` mit `k` aus einer Zeitkonstante, oder lineare Rampe mit festem Schritt pro Sample. Der Einpol startet schnell und nähert sich dem Ziel langsam. Umsetzungen rasten auf den Zielwert ein, wenn der Abstand sehr klein ist. (belegt, nur Suchtreffer: [MUSICDSP-SMOOTH] und Quelltexte mehrerer Rust-Crates)

Empfehlung (Annahme):

- Schwelle, Ratio, Knie, Make-up, Mix, Drive in dB oder linear über 10 bis 50 ms pro Sample glätten. Schwelle, Ratio und Knie wirken über den Gain-Computer und den Detektor, der glättet zusätzlich.
- Make-up, Mix und Ausgangspegel multiplizieren das Audiosignal direkt. Hier ist Glättung Pflicht.
- Umschalten von Typ, Topologie oder Oversampling-Faktor ändert die Struktur. Das geht nur mit kurzer Überblendung zweier Instanzen oder mit Stummschalten, nicht mit Glättung.
- Gain in dB glätten, nicht linear, wenn die Fahrt gleichmäßig klingen soll.

### 8.2 Denormals

Hüllkurven und Filterzustände, die exponentiell gegen null laufen, erreichen den Bereich der subnormalen Zahlen (unter etwa 1,18e-38 bei f32). Rechnen mit subnormalen Zahlen ist auf x86 viel langsamer. Ein Rust-Plug-in-Rahmenwerk nennt bis zu 30-fache CPU-Last im Ausklang ohne Gegenmaßnahme. (belegt: [TRUCE], Kommentar im Quelltext)

Im Kompressor betrifft das: den RMS-Mittelwert und lineare Peak-Detektoren bei Stille, den Log-Detektor (die Gain-Reduktion in dB läuft im Release exponentiell gegen 0), Sidechain-Filter, Oversampling-IIR-Filter, Parameter-Glätter und DC-Sperrfilter. (Annahme: folgt aus den Rekursionen in Abschnitt 1)

Gegenmaßnahmen:

- FTZ (Flush-to-Zero, MXCSR Bit 15) setzt subnormale Ergebnisse auf null. DAZ (Denormals-are-Zero, MXCSR Bit 6) behandelt subnormale Eingangsoperanden als null. Auf aarch64 gibt es das Bit FZ im FPCR. Üblich ist, die Bits beim Eintritt in den Audio-Callback zu setzen und beim Verlassen den alten Wert zurückzuschreiben. (belegt: [TRUCE])
- Die Einstellung gilt pro Thread. (belegt, nur Suchtreffer)
- Zusätzlich im Code (Annahme, gängige Praxis): Zustände unter einer Schwelle (zum Beispiel 1e-20) auf null setzen. Das hilft auch dort, wo der Host die Flags nicht setzt oder zurücksetzt.
- Vor dem Logarithmus den Betrag nach unten begrenzen, zum Beispiel `x_G = 20·log10(max(|x|, 1e-10))`. Sonst liefert Stille minus unendlich und der Detektorzustand wird ungültig. (Annahme)
- Im ADAA-Zweig die Division durch `x[n] - x[n-1]` absichern (Abschnitt 4.4). Bei Stille greift immer der Ersatzzweig. (belegt: [PZL16])

---

## 9. Empfehlung für den Baukasten

Alles in diesem Abschnitt ist eine Empfehlung (Annahme), gestützt auf die genannten Quellen.

**Detektor.** Standard ist Peak in der Log-Domäne nach dem Gain-Computer mit geglättetem entkoppeltem Detektor (Gl. 17, 23), Release intern um die Attack-Zeit gekürzt. Quelle: [GMR12], [GMR13]. Dazu ein RMS-Modus als Leistungsmittel (Gl. 10) vor dem Gain-Computer für den dbx-Typ mit festem `tau` von etwa 35 ms. Quelle: [DBX160], [THAT2252]. Für FET und SSL der analoge Peak-Detektor (Gl. 12) im Feedback, samt seiner Pegelfehler, weil sie zum Verhalten gehören.

**Gain-Computer.** Kennlinie nach Gl. 4 mit Schwelle, Ratio und Knie. Typ-Voreinstellungen koppeln Schwelle und Knie an die Ratio (1176: Schwelle steigt mit der Ratio, Knie wird härter; SSL: Schwelle sinkt mit sinkender Ratio). Quelle: [GMR12], [SOS-1176], [MOORE], [UAD-SSL].

**Topologie.** Feed-forward als Standard. Feedback als echte Schleife mit einem Sample Verzögerung, gerechnet bei mindestens 2-facher Rate. Für das LA-2A ein Mischregler zwischen Ausgangs- und Eingangsabgriff. Quelle: [GMR12], [FLORU], [GDIY].

**Ballistik.** Drei Zustände: schnell (Attack, Release), langsam (Auto-Release mit Übergangszeit), sehr langsam (Opto-Memory). Für den digitalen Typ optional die Crest-Faktor-Automatik nach Gl. 7 und 8 mit 80 ms und 1 s als Obergrenzen. Quelle: [GMR13], [UA1176COLL], [GYRAF], [LA2A].

**Auto-Gain.** Adaptiv aus der mittleren Gain-Reduktion mit 2 s Mittelungszeit und Vorspannung `T·(1 - 1/R)/2`. Der statische Wert bei 0 dB Eingang hebt leise Signale zu stark an. Quelle: [GMR13].

**Sättigung.** Eine Stufe vor und eine hinter der Gain-Stufe. Kennlinien tanh, kubisches Polynom und Hard-Clip, jeweils mit ADAA erster Ordnung. Asymmetrie über Vorspannung mit anschließendem Hochpass. Übertrager-Verhalten über Tiefenanhebung vor und Absenkung nach der Kennlinie. Abgleich auf Ziel-THD beim Referenzpegel per Offline-Messung. Quelle: [PZL16], [MORO], [MOORE], [BERN06].

**Oversampling.** Sauberer Typ ohne Sättigung und mit Attack ab 1 ms: 1-fach, Latenz null. Sättigung, Attack unter 1 ms oder Feedback: 2-fach mit ADAA. Soft-Clip und Hard-Clip stark ausgesteuert: 4-fach, optional 8-fach. Filter als linearphasige Halbband-FIR, wenn der Mix-Regler unter 100 % steht (konstante Latenz, trockener Pfad wird nur verzögert). Minimalphasige Polyphasen-IIR als Modus „ohne Latenz“, dann läuft der trockene Pfad durch dieselben Filter. Quelle: [BERN06], [KAHLES], [PZL16].

**Limiter.** Zwei Betriebsarten. Mit Lookahead: Max-Filter plus Glättung nach Hämäläinen, Detektor auf 4-fach überabgetastetem Signal für eine True-Peak-Decke. Ohne Latenz: Attack null, kurzes Release, weiche Kennlinie unter der Decke, begrenzt nur Sample-Peaks; das ins Handbuch schreiben. Quelle: [HAMA], [BS1770].

**Stereo-Link.** Drei Modi: Maximum beider Kanäle, Leistungssumme, unabhängig. Kein einfaches L+R als Standard. Quelle: [UAD-SSL], [DBX160A].

**Nachweis.** Testsatz nach Abschnitt 7 als automatische Offline-Tests: Kennlinie, Attack und Release bei 10, 20, 30 dB, THD bei eingefrorenem und laufendem Gain, nichtharmonische Anteile, Null-Test, Zipper-Test, Denormal-Test (Stille nach lautem Signal, Rechenzeit messen).

---

## 10. Was nicht belegbar war

1. Reiss und McPherson, „Audio Effects“, Kapitel Dynamics: nicht frei zugänglich, nicht gelesen.
2. Abel und Berners (AES 2003): nur Abstract gelesen, die Differentialgleichungen nicht.
3. Bilbao, Esqueda, Parker, Välimäki (2017): nur Abstract. Formeln stammen aus dem DAFx-Paper von 2016.
4. Mapes-Riordan (JAES 1999), Worst-Case-Analyse zu Aliasing in Dynamikprozessoren: nur Suchtreffer-Auszug.
5. IEC 60268-8: Wortlaut der Definitionen von Attack- und Erholzeit nicht gelesen (kostenpflichtig). Eine AES-Norm dazu nicht gefunden. AES17-Text nicht gelesen.
6. Focusrite Red 3: Bereiche für Ratio, Attack, Release, Knie, Zeitgesetz der Auto-Stellung und die Topologie (Feed-forward oder Feedback).
7. 1176: gemessene Kennlinien je Ratio mit Zahlen, Zeitwerte des programmabhängigen Release, Klirrspektrum je Harmonischer, alle Messdaten zu Rev H, ein DAFx-Paper zum 1176.
8. LA-2A: Sidechain-Abgriff am Originalschaltplan (nur Forenlesart), ein Formelmodell der T4-Zelle mit Zahlen, die Ursache der ungeraden Harmonischen in Kompression, Daten zu den Übertragern.
9. SSL: ob der Stereo-Sidechain im Original das Maximum oder die Summe bildet (zwei Quellen widersprechen sich), Kniebreite in Zahlen, Zusammenspiel der beiden Auto-Release-Glieder.
10. MathWorks-Seiten und Intel-Dokumentation ließen sich nicht direkt abrufen (403), nur als Suchtreffer.

---

## 11. Quellen

Gelesen im Volltext, wenn nicht anders vermerkt.

- [GMR12] D. Giannoulis, M. Massberg, J. D. Reiss: „Digital Dynamic Range Compressor Design – A Tutorial and Analysis“, J. Audio Eng. Soc. 60(6), 2012, S. 399–408. Autorenkopie (Internet Archive): https://web.archive.org/web/2016/http://www.eecs.qmul.ac.uk/~josh/documents/2012/GiannoulisMassbergReiss-dynamicrangecompression-JAES2012.pdf – AES-Eintrag: https://www.aes.org/e-lib/browse.cfm?elib=16354
- [GMR13] D. Giannoulis, M. Massberg, J. D. Reiss: „Parameter Automation in a Dynamic Range Compressor“, J. Audio Eng. Soc. 61(10), 2013, S. 716–726. Autorenkopie (Internet Archive): https://web.archive.org/web/2018/http://www.eecs.qmul.ac.uk/~josh/documents/2013/Giannoulis%20Massberg%20Reiss%20-%20dynamic%20range%20compression%20automation%20-%20JAES%202013.pdf
- [GMR13-AES] AES-Eintrag zum selben Paper mit Hinweis auf die Korrektur zu Gl. 3 (nur Suchtreffer): https://aes2.org/publications/elibrary-page/?id=16965
- [BERN06] D. Berners: „Analysis of Dynamic Range Control (DRC) Devices“, Universal Audio WebZine 4(7), September 2006 (Internet Archive): https://web.archive.org/web/2015/http://www.uaudio.com/webzine/2006/september/text/content2.html
- [BERN05] D. Berners: „Peak vs. RMS Detection“, Universal Audio WebZine 3(5), Juli 2005 (Internet Archive): https://web.archive.org/web/2015/http://www.uaudio.com/webzine/2005/july/text/content2.html
- [AB03] J. S. Abel, D. P. Berners: „On Peak-Detecting and RMS Feedback and Feedforward Compressors“, AES Convention 115, 2003, Paper 5914 (nur Abstract): https://www.aes.org/e-lib/browse.cfm?elib=12380
- [FLORU] F. Floru: „Attack and Release Time Constants in RMS-Based Feedback Compressors“, AES Convention 104, 1998, Preprint 4703: https://thatcorp.com/datashts/AES4703_Attack_and_Release_Time_Constants_I.pdf
- [THAT-DN01] THAT Corporation: Design Note 01A, „The Mathematics of Log-Based Dynamic Processors“: https://thatcorp.com/datashts/dn01A.pdf
- [THAT2252] THAT Corporation: Datenblatt THAT 2252 RMS-Level Detector: https://thatcorp.com/datashts/THAT_2252_Datasheet.pdf
- [HAMA] P. Hämäläinen: „Smoothing of the Control Signal without Clipped Output in Digital Peak Limiters“, DAFx-02: https://dafx.de/paper-archive/2002/DAFX02_Hamalainen_smoothing_peak_limiters.pdf
- [BS1770] ITU-R BS.1770-5 (11/2023): „Algorithms to measure audio programme loudness and true-peak audio level“: https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.1770-5-202311-I!!PDF-E.pdf
- [PZL16] J. D. Parker, V. Zavalishin, E. Le Bivic: „Reducing the Aliasing of Nonlinear Waveshaping Using Continuous-Time Convolution“, DAFx-16: http://dafx.de/paper-archive/2016/dafxpapers/20-DAFx-16_paper_41-PN.pdf
- [BEPV17] S. Bilbao, F. Esqueda, J. D. Parker, V. Välimäki: „Antiderivative Antialiasing for Memoryless Nonlinearities“, IEEE Signal Processing Letters 24(7), 2017, S. 1049–1053 (nur Abstract): https://aaltodoc.aalto.fi/items/470aab15-1702-4ccf-a148-24e6173079fb
- [HOLTERS19] M. Holters: Erweiterung von ADAA auf zustandsbehaftete Systeme, DAFx-19 (nur Suchtreffer): https://www.hsu-hh.de/ant/wp-content/uploads/sites/699/2020/10/DAFx2019_paper_4.pdf
- [CHOWDHURY] J. Chowdhury: „Practical Considerations for Antiderivative Anti-Aliasing“ (Notebook, CCRMA): https://ccrma.stanford.edu/~jatin/Notebooks/adaa.html
- [VICANEK] M. Vicanek: „Note on Alias Suppression in Digital Distortion“, 2023, überarbeitet 2024: https://www.vicanek.de/articles/AADistortion.pdf
- [KAHLES] J. Kahles, F. Esqueda, V. Välimäki: „Oversampling for Nonlinear Waveshaping: Choosing the Right Filters“, J. Audio Eng. Soc. 67(6), 2019, S. 440–449 (CC BY): https://acris.aalto.fi/ws/portalfiles/portal/34665796/ELEC_Kahles2019_Oversampling_JAES.pdf
- [MAPES] D. Mapes-Riordan: „A Worst-Case Analysis for Analog-Quality (Alias-Free) Digital Dynamics Processing“, J. Audio Eng. Soc. 47(11), 1999, S. 948–952 (nur Suchtreffer): https://www.aes.org/e-lib/browse.cfm?elib=8414
- [MUSICDSP-POLY] musicdsp.org: „Polyphase Filters“ mit Verweis auf HIIR: https://musicdsp.readthedocs.io/en/latest/Filters/39-polyphase-filters.html
- [HIIR] L. de Soras: HIIR, Produktseite: http://ldesoras.free.fr/prod.html
- [MW-HALFBAND] MathWorks: „IIR Halfband Interpolator“ (nur Suchtreffer): https://www.mathworks.com/help/dsp/ref/iirhalfbandinterpolator.html
- [MATHWORKS] MathWorks: „Dynamic Range Control“ (nur Suchtreffer): https://www.mathworks.com/help/audio/ug/dynamic-range-control.html
- [UA1176] Universal Audio: 1176LN Limiting Amplifier, Handbuch (Revision 1.02): https://c3.zzounds.com/media/1176LN_manual-1a90c9dff91ec30316551923e877c4d0.pdf
- [UA-REV] Universal Audio: „1176 and LA-2A Hardware Revision History“ (Internet Archive): https://web.archive.org/web/2015/http://www.uaudio.com/webzine/2003/august/text/content4.html
- [UA-0305] W. Shanks: Artikel zum 1176, Universal Audio WebZine, Mai 2003 (Internet Archive): https://web.archive.org/web/2015/http://www.uaudio.com/webzine/2003/may/text/content4.html
- [UA1176COLL] Universal Audio: „UA 1176 Classic Limiter Collection Manual“: https://help.uaudio.com/hc/en-us/articles/4419447352980-UA-1176-Classic-Limiter-Collection-Manual
- [MIX-1176] B. Rudolph: „1176 Revision History“, Mix: https://www.mixonline.com/recording/1176-revision-history-372048
- [SOS-1176] Sound on Sound: Test der 1176LN-Neuauflage („Universal Appeal“): https://www.soundonsound.com/reviews/universal-appeal
- [SOS-TOPO] Sound on Sound: „Feed-forward Or Feedback?“ (Compressor Topology): https://www.soundonsound.com/sound-advice/compressor-topology
- [MOORE] A. Moore: „An Investigation into Non-Linear Sonic Signatures with a Focus on Dynamic Range Compression and the 1176 FET Compressor“, Dissertation, University of Huddersfield, 2017: https://eprints.hud.ac.uk/id/eprint/34118/1/FINAL%20THESIS%20-%20MOORE.pdf
- [GERAT] J. Gerat, F. Eichas, U. Zölzer: „Virtual Analog Modeling of a UREI 1176LN Dynamic Range Control System“, AES Convention 143, 2017, Paper 9852 (nur Abstract): https://www.aes.org/e-lib/browse.cfm?elib=19249
- [LA2A] Universal Audio: Teletronix LA-2A Leveling Amplifier, Handbuch: https://www.adorama.com/col/productManuals/UALA2AD.pdf
- [UA-LA2A] Universal Audio, Hilfeseite zur LA-2A (Geschichte, T4-Zelle): https://help.uaudio.com/hc/en-us/articles/215779663
- [UA-LA2A-COLL] Universal Audio: Handbuch zur LA-2A-Plug-in-Sammlung: https://help.uaudio.com/hc/en-us/articles/4419496124180
- [GDIY] GroupDIY-Forum: „Student looking for help understanding how the LA-2A works“: https://groupdiy.com/threads/student-looking-for-help-understanding-how-the-la-2a-works.86194/
- [VACTROL] J. Najnudel, R. Müller, T. Hélie, D. Roze: „Power-Balanced Dynamic Modeling of Vactrols: Application to a VTL5C3/2“, DAFx23: https://www.dafx.de/paper-archive/2023/DAFx23_paper_50.pdf
- [WRIGHT] A. Wright, V. Välimäki: „Grey-Box Modelling of Dynamic Range Compression“, DAFx20in22 (CC BY): https://acris.aalto.fi/ws/portalfiles/portal/89253381/Wright_et_alii_GREY_BOX_MODELLING_OF_DYNAMIC_RANGE_COMPRESSION.pdf
- [SIMIONATO] R. Simionato, S. Fasciani: „Modeling Time-Dependent Responses of Optical Compressors with Selective State Space Models“, arXiv 2408.12549: https://arxiv.org/pdf/2408.12549
- [DBX160] dbx: Bedienungsanleitung 160/161 (Original), Kopie von technicalaudio.com im Internet Archive: https://web.archive.org/web/2020/https://www.technicalaudio.com/pdf/dbx/dbx_160.pdf
- [DBX160A] dbx: Handbuch 160A (Volltext im Internet Archive): https://archive.org/stream/DbxMODEL160AManual600dpi/dbx%20MODEL%20160A%20Manual(600dpi)_djvu.txt
- [GYRAF] J. Erland (Gyraf Audio): „The SSL Clone“, Schaltungsbeschreibung nach den SSL-Karten 82E26/82E27: https://gyraf.dk/gy_pd/ssl/ssl.htm
- [UAD-SSL] Universal Audio: „SSL 4000 G Bus Compressor Manual“: https://help.uaudio.com/hc/en-us/articles/30847649785748-SSL-4000-G-Bus-Compressor-Manual
- [RED] Focusrite: Red Range, Handbuch: https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/downloads/redrangemanual4.pdf
- [RED37] Focusrite: Red 3 und Red 7, Produktblatt: https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/downloads/red3and72.pdf
- [MORO] G. Moro, A. P. McPherson: „Approximating Non-Linear Inductors Using Time-Variant Linear Filters“, DAFx-15: https://www.ntnu.edu/documents/1001201110/1266017954/DAFx-15_submission_68.pdf/6c4dbece-fd6e-4efb-a0f4-2864dbd80a43
- [HOLTERS-JA] M. Holters, U. Zölzer: „Circuit Simulation with Inductors and Transformers Based on the Jiles-Atherton Model of Magnetization“, DAFx-16 (Abstract und Einleitung gelesen): https://www.hsu-hh.de/ant/wp-content/uploads/sites/699/2017/10/Holters_jamodel_DAFx16.pdf
- [PUCKETTE] M. Puckette: „The Theory and Technique of Electronic Music“, Abschnitt Waveshaping: https://msp.ucsd.edu/techniques/latest/book-html/node78.html
- [IEC-PREV] IEC 60268-8 (1973), Vorschau mit Inhaltsverzeichnis: https://www.technickenormy.cz/publicdoc/iec_previews/62327.pdf
- [AES17] AES17, Normvorschau (nur Suchtreffer): https://aes.org/publications/standards/preview.cfm?ID=21
- [WIKI-ATTACK] Wikipedia: „Attack time“: https://en.wikipedia.org/wiki/Attack_time
- [WIKI-DRC] Wikipedia: „Dynamic range compression“: https://en.wikipedia.org/wiki/Dynamic_range_compression
- [MUSICDSP-SMOOTH] musicdsp.org: „1 pole LPF for smooth parameter changes“ (nur Suchtreffer): https://musicdsp.readthedocs.io/en/latest/Filters/257-1-pole-lpf-for-smooth-parameter-changes.html
- [TRUCE] Rust-Crate truce-core, Quelltext `denormal.rs` (FTZ/DAZ, FPCR): https://docs.rs/truce-core/0.48.7/src/truce_core/denormal.rs.html

[GMR12]: https://web.archive.org/web/2016/http://www.eecs.qmul.ac.uk/~josh/documents/2012/GiannoulisMassbergReiss-dynamicrangecompression-JAES2012.pdf
[GMR13]: https://web.archive.org/web/2018/http://www.eecs.qmul.ac.uk/~josh/documents/2013/Giannoulis%20Massberg%20Reiss%20-%20dynamic%20range%20compression%20automation%20-%20JAES%202013.pdf
[GMR13-AES]: https://aes2.org/publications/elibrary-page/?id=16965
[BERN06]: https://web.archive.org/web/2015/http://www.uaudio.com/webzine/2006/september/text/content2.html
[BERN05]: https://web.archive.org/web/2015/http://www.uaudio.com/webzine/2005/july/text/content2.html
[AB03]: https://www.aes.org/e-lib/browse.cfm?elib=12380
[FLORU]: https://thatcorp.com/datashts/AES4703_Attack_and_Release_Time_Constants_I.pdf
[THAT-DN01]: https://thatcorp.com/datashts/dn01A.pdf
[THAT2252]: https://thatcorp.com/datashts/THAT_2252_Datasheet.pdf
[HAMA]: https://dafx.de/paper-archive/2002/DAFX02_Hamalainen_smoothing_peak_limiters.pdf
[BS1770]: https://www.itu.int/dms_pubrec/itu-r/rec/bs/R-REC-BS.1770-5-202311-I!!PDF-E.pdf
[PZL16]: http://dafx.de/paper-archive/2016/dafxpapers/20-DAFx-16_paper_41-PN.pdf
[BEPV17]: https://aaltodoc.aalto.fi/items/470aab15-1702-4ccf-a148-24e6173079fb
[HOLTERS19]: https://www.hsu-hh.de/ant/wp-content/uploads/sites/699/2020/10/DAFx2019_paper_4.pdf
[CHOWDHURY]: https://ccrma.stanford.edu/~jatin/Notebooks/adaa.html
[VICANEK]: https://www.vicanek.de/articles/AADistortion.pdf
[KAHLES]: https://acris.aalto.fi/ws/portalfiles/portal/34665796/ELEC_Kahles2019_Oversampling_JAES.pdf
[MAPES]: https://www.aes.org/e-lib/browse.cfm?elib=8414
[MUSICDSP-POLY]: https://musicdsp.readthedocs.io/en/latest/Filters/39-polyphase-filters.html
[HIIR]: http://ldesoras.free.fr/prod.html
[MW-HALFBAND]: https://www.mathworks.com/help/dsp/ref/iirhalfbandinterpolator.html
[MATHWORKS]: https://www.mathworks.com/help/audio/ug/dynamic-range-control.html
[UA1176]: https://c3.zzounds.com/media/1176LN_manual-1a90c9dff91ec30316551923e877c4d0.pdf
[UA-REV]: https://web.archive.org/web/2015/http://www.uaudio.com/webzine/2003/august/text/content4.html
[UA-0305]: https://web.archive.org/web/2015/http://www.uaudio.com/webzine/2003/may/text/content4.html
[UA1176COLL]: https://help.uaudio.com/hc/en-us/articles/4419447352980-UA-1176-Classic-Limiter-Collection-Manual
[MIX-1176]: https://www.mixonline.com/recording/1176-revision-history-372048
[SOS-1176]: https://www.soundonsound.com/reviews/universal-appeal
[SOS-TOPO]: https://www.soundonsound.com/sound-advice/compressor-topology
[MOORE]: https://eprints.hud.ac.uk/id/eprint/34118/1/FINAL%20THESIS%20-%20MOORE.pdf
[GERAT]: https://www.aes.org/e-lib/browse.cfm?elib=19249
[LA2A]: https://www.adorama.com/col/productManuals/UALA2AD.pdf
[UA-LA2A]: https://help.uaudio.com/hc/en-us/articles/215779663
[UA-LA2A-COLL]: https://help.uaudio.com/hc/en-us/articles/4419496124180
[GDIY]: https://groupdiy.com/threads/student-looking-for-help-understanding-how-the-la-2a-works.86194/
[VACTROL]: https://www.dafx.de/paper-archive/2023/DAFx23_paper_50.pdf
[WRIGHT]: https://acris.aalto.fi/ws/portalfiles/portal/89253381/Wright_et_alii_GREY_BOX_MODELLING_OF_DYNAMIC_RANGE_COMPRESSION.pdf
[SIMIONATO]: https://arxiv.org/pdf/2408.12549
[DBX160]: https://web.archive.org/web/2020/https://www.technicalaudio.com/pdf/dbx/dbx_160.pdf
[DBX160A]: https://archive.org/stream/DbxMODEL160AManual600dpi/dbx%20MODEL%20160A%20Manual(600dpi)_djvu.txt
[GYRAF]: https://gyraf.dk/gy_pd/ssl/ssl.htm
[UAD-SSL]: https://help.uaudio.com/hc/en-us/articles/30847649785748-SSL-4000-G-Bus-Compressor-Manual
[RED]: https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/downloads/redrangemanual4.pdf
[RED37]: https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/downloads/red3and72.pdf
[MORO]: https://www.ntnu.edu/documents/1001201110/1266017954/DAFx-15_submission_68.pdf/6c4dbece-fd6e-4efb-a0f4-2864dbd80a43
[HOLTERS-JA]: https://www.hsu-hh.de/ant/wp-content/uploads/sites/699/2017/10/Holters_jamodel_DAFx16.pdf
[PUCKETTE]: https://msp.ucsd.edu/techniques/latest/book-html/node78.html
[IEC-PREV]: https://www.technickenormy.cz/publicdoc/iec_previews/62327.pdf
[AES17]: https://aes.org/publications/standards/preview.cfm?ID=21
[WIKI-ATTACK]: https://en.wikipedia.org/wiki/Attack_time
[WIKI-DRC]: https://en.wikipedia.org/wiki/Dynamic_range_compression
[MUSICDSP-SMOOTH]: https://musicdsp.readthedocs.io/en/latest/Filters/257-1-pole-lpf-for-smooth-parameter-changes.html
[TRUCE]: https://docs.rs/truce-core/0.48.7/src/truce_core/denormal.rs.html
