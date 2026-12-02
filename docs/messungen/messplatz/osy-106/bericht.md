# OSY-106: Messungen an Clipper, Transient-Shaper und „Überdreht“

Offline und stumm am Messplatz (`osynth-messplatz`), 48 kHz, Blöcke von 512 Samples. Nur die eigenen
Geräte, kein fremdes Plugin wurde geladen; gegen die Vorbilder ist nichts gemessen (keine Freigabe,
Auftrag 0293). Neu erzeugen: `tools/messplatz/osy106_messen.sh`, dann
`python3 tools/messplatz/osy106_bericht.py > docs/messungen/messplatz/osy-106/bericht.md`.
Jede Zeile nennt den Ordner der Messung; dort liegen `bericht.md`, `daten.json` und die Kurven.

## Clipper (OSY-108)

### Kennlinie

Ton von 1 kHz, Decke −12 dBFS, ohne Überabtastung. Der Messplatz misst den Grundton am Ausgang. Ein
abgeschnittener Ton hat einen Grundton, der über seiner Spitze liegt (bei einem Rechteck um 2,1 dB), darum
stehen hier Werte über −12 dBFS. Soll ist der Grundton, den die Formel der Kennlinie (`clip_kennlinie`) für
einen Sinus ergibt.

| Eingang | Hart | Weich 50 % | Weich 100 % |
|---:|---:|---:|---:|
| −40 dBFS | −40,00 dBFS | −40,00 dBFS | −40,07 dBFS |
| −30 dBFS | −30,00 dBFS | −30,00 dBFS | −30,24 dBFS |
| −24 dBFS | −24,00 dBFS | −24,00 dBFS | −24,48 dBFS |
| −18 dBFS | −18,00 dBFS | −18,00 dBFS | −18,98 dBFS |
| −15 dBFS | −15,00 dBFS | −15,13 dBFS | −16,41 dBFS |
| −12 dBFS | −12,00 dBFS | −12,73 dBFS | −14,07 dBFS |
| −9 dBFS | −10,72 dBFS | −11,06 dBFS | −12,09 dBFS |
| −6 dBFS | −10,28 dBFS | −10,40 dBFS | −10,78 dBFS |
| −3 dBFS | −10,09 dBFS | −10,14 dBFS | −10,30 dBFS |
| 0 dBFS | −9,99 dBFS | −10,02 dBFS | −10,09 dBFS |

- Hart: größte Abweichung vom Soll 0,0105 dB (`clipper-kennlinie-hart`)
- Weich 50 %: größte Abweichung vom Soll 0,0009 dB (`clipper-kennlinie-weich50`)
- Weich 100 %: größte Abweichung vom Soll 0,0003 dB (`clipper-kennlinie-weich100`)
- Hart mit 4× Überabtastung: größte Abweichung vom Soll 0,14 dB bei −2 dBFS am Eingang
  (`clipper-kennlinie-hart-4x`). Das abgeschnittene Signal wird auf 20 kHz bandbegrenzt, und die Wachstufe
  senkt ab, bis die Überschwinger des Filters auf der Decke liegen.

### Obertöne und Aliasing

Ton mit 0 dBFS, 12 dB in die Decke geschoben, hart. THD sind die Obertöne des Abschneidens selbst (gewollt).
„Alias gesamt“ zählt alles, was von über der halben Abtastrate zurückfaltet; „unter 20 kHz“ nur, was davon
im hörbaren Bereich landet. Der Unterschied liegt zwischen 20 und 24 kHz: Dort lässt das erste Halbband
der Überabtastung (Durchlass bis 20 kHz, Sperre ab 28 kHz) Obertöne zwischen 24 und 28 kHz noch durch.

| Überabtastung | 100 Hz: Alias unter 20 kHz | 1 kHz: Alias gesamt | 1 kHz: unter 20 kHz | 5 kHz: Alias gesamt | 5 kHz: unter 20 kHz | Ordner |
|---|---:|---:|---:|---:|---:|---|
| Aus | −73,3 dB | −41,1 dB | −41,7 dB | −15,0 dB | −20,8 dB | `clipper-harm-aus` |
| 2× | −111,8 dB | −70,3 dB | −71,6 dB | −28,1 dB | −54,0 dB | `clipper-harm-2x` |
| 4× (Werkseinstellung) | −114,2 dB | −79,7 dB | −83,1 dB | −29,8 dB | −71,5 dB | `clipper-harm-4x` |
| 8× | −115,1 dB | −80,5 dB | −84,1 dB | −30,2 dB | −72,4 dB | `clipper-harm-8x` |
| 16× | −115,2 dB | −80,7 dB | −84,4 dB | −30,3 dB | −72,0 dB | `clipper-harm-16x` |
| 32× | −115,2 dB | −80,8 dB | −84,5 dB | −30,3 dB | −71,9 dB | `clipper-harm-32x` |
| 4×, Weich 100 % | −144,2 dB | −87,9 dB | −104,9 dB | −32,3 dB | −70,2 dB | `clipper-harm-4x-weich` |

Über die Frequenz (29 Töne von 20 Hz bis 23,5 kHz, 0 dBFS, 12 dB in die Decke): größte Alias-Summe je
Bereich, **gesamt**, also mit dem unhörbaren Bereich von 20 bis 24 kHz.

| Überabtastung | Töne bis 2 kHz | Töne 2 bis 10 kHz | Töne über 10 kHz | Ordner |
|---|---:|---:|---:|---|
| Aus | −32,8 dB | −9,0 dB | −9,0 dB | `clipper-alias-aus` |
| 4× | −44,0 dB | −15,9 dB | −10,7 dB | `clipper-alias-4x` |
| 16× | −44,5 dB | −16,3 dB | −10,4 dB | `clipper-alias-16x` |

Diese Summen bestimmt fast allein, was zwischen 24 und 28 kHz entsteht und in den Bereich von 20 bis
24 kHz faltet: Ein Ton von 5 kHz hat seinen fünften Oberton bei 25 kHz. Das ist nicht hörbar, aber es ist
da, und es bleibt bei jeder Stufe gleich, weil es am ersten Halbband liegt (Sperre erst ab 28 kHz). Wer
das Signal danach tiefer stimmt, holt es in den hörbaren Bereich. Ein steileres erstes Filter (Sperre ab
24 kHz) würde es beseitigen und kostet Latenz; das ist nicht gebaut.

### Latenz und Neutralität unter der Decke

| Überabtastung | Latenz gemeldet | gemessen | Betrag 20 Hz bis 20 kHz | Phase gegen die reine Verzögerung | Ordner |
|---|---:|---:|---:|---:|---|
| Aus | 0 Samples (0,00 ms) | 0 Samples | ±0,0000 dB | 0,00° bei 0,0 kHz | `clipper-neutral-aus` |
| 2× | 153 Samples (3,19 ms) | 153 Samples | ±0,0310 dB | 4,84° bei 19,9 kHz | `clipper-neutral-2x` |
| 4× | 160 Samples (3,33 ms) | 160 Samples | ±0,0061 dB | 2,15° bei 19,9 kHz | `clipper-neutral-4x` |
| 8× | 162 Samples (3,38 ms) | 162 Samples | ±0,0016 dB | 1,05° bei 19,9 kHz | `clipper-neutral-8x` |
| 16× | 163 Samples (3,40 ms) | 163 Samples | ±0,0006 dB | 0,52° bei 19,9 kHz | `clipper-neutral-16x` |
| 32× | 164 Samples (3,42 ms) | 164 Samples | ±0,0004 dB | 0,26° bei 19,9 kHz | `clipper-neutral-32x` |

Die Phase weicht bei 20 kHz ab, weil ADAA und Ausgleich zusammen 0,056 Samples der hohen Rate Laufzeit
übrig lassen (bei 2× also 0,028 Samples der Basisrate, bei 32× 0,002).

### Decke und wahre Spitze

Programm-Material, 20 s, 12 dB in die Decke bei −1 dBFS, hart. „Genau“ misst mit einem langen Sinc-Filter.

| Überabtastung | Sample-Spitze | wahre Spitze (BS.1770-4) | wahre Spitze (genau) | Ordner |
|---|---:|---:|---:|---|
| Aus | −1,0000 dBFS | 2,73 dBTP | 3,61 dBTP | `clipper-spitzen-aus` |
| 4× | −1,0000 dBFS | −0,65 dBTP | −0,18 dBTP | `clipper-spitzen-4x` |

Kein Sample liegt über der Decke. Zwischen den Samples liegt ein abgeschnittenes Signal höher; das zeigt
das Fenster als „Spitze“ in dBTP.

Lautheit desselben Materials am Ausgang: ohne Überabtastung −10,88 LUFS, mit 4× −12,31 LUFS
(`clipper-lautheit-aus`, `clipper-lautheit-4x`). Der Unterschied von 1,43 LU ist die Absenkung der Wachstufe:
Mit Überabtastung liegen die Überschwinger des Filters auf der Decke und der Rest entsprechend darunter.

### Rechenzeit

Je Block von 512 Samples (10,67 ms); in Klammern der Anteil eines Kerns. Gemessen auf belastetem Rechner.

| Einstellung | Median | 99 % der Blöcke | Ordner |
|---|---:|---:|---|
| Clipper, ohne Überabtastung | 5,3 µs (0,05 %) | 6,6 µs (0,06 %) | `clipper-cpu-aus` |
| Clipper, 4× (Werkseinstellung) | 110,3 µs (1,03 %) | 179,1 µs (1,68 %) | `clipper-cpu-4x` |
| Clipper, 32× | 363,5 µs (3,41 %) | 414,6 µs (3,89 %) | `clipper-cpu-32x` |
| Transient-Shaper | 24,6 µs (0,23 %) | 33,4 µs (0,31 %) | `transient-cpu` |
| Überdreht, Tiefe 100 % | 95,1 µs (0,89 %) | 102,0 µs (0,96 %) | `aufab-cpu` |

## Transient-Shaper (OSY-109)

### Zeitverhalten

Ton von 1 kHz springt bei 0,5 s von −40 auf −6 dBFS (Anschlag) und bei 1,0 s zurück (Ausklang).
Pegeländerung des Tons zu den Zeiten nach dem Sprung, über eine Periode gemittelt.

| Regler | Sprung | 1 ms | 2 ms | 5 ms | 10 ms | 20 ms | 50 ms | 100 ms | 200 ms | 400 ms | Ordner |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| Anschlag +100 % | aufwärts | 12,6 dB | 11,5 dB | 8,7 dB | 5,5 dB | 2,4 dB | 0,0 dB | 0,0 dB | 0,0 dB | 0,0 dB | `transient-sprung-anschlag-plus` |
| Anschlag −100 % | aufwärts | −12,6 dB | −11,5 dB | −8,7 dB | −5,5 dB | −2,4 dB | 0,0 dB | 0,0 dB | 0,0 dB | 0,0 dB | `transient-sprung-anschlag-minus` |
| Ausklang +100 % | abwärts | 0,2 dB | 0,3 dB | 0,9 dB | 1,9 dB | 3,8 dB | 9,2 dB | 15,5 dB | 20,0 dB | 19,9 dB | `transient-sprung-ausklang-plus` |
| Ausklang −100 % | abwärts | −0,2 dB | −0,3 dB | −0,9 dB | −1,9 dB | −3,8 dB | −9,2 dB | −15,5 dB | −20,0 dB | −19,9 dB | `transient-sprung-ausklang-minus` |

Beim Sprung aufwärts wirkt nur der Anschlag, beim Sprung abwärts nur der Ausklang; der jeweils andere
Regler ändert an diesen Stellen nichts (weniger als 0,1 dB).

### Verzerrung

Stehende Töne mit vollen Reglern (Anschlag +100 %, Ausklang +100 %). Ein stehender Ton hat keinen Anschlag
und keinen Ausklang: Er bleibt unberührt.

| Ton | Pegel | Verstärkung | THD | THD+N | Ordner |
|---:|---:|---:|---:|---:|---|
| 51 Hz | −6 dBFS | 0,000 dB | −170,8 dB | −153,0 dB | `transient-harm-voll-6` |
| 100 Hz | −6 dBFS | 0,000 dB | −173,6 dB | −153,0 dB | `transient-harm-voll-6` |
| 1000 Hz | −6 dBFS | 0,000 dB | −188,3 dB | −153,0 dB | `transient-harm-voll-6` |
| 5000 Hz | −6 dBFS | 0,000 dB | −208,4 dB | −153,0 dB | `transient-harm-voll-6` |
| 51 Hz | −20 dBFS | 0,000 dB | −171,6 dB | −152,3 dB | `transient-harm-voll-20` |
| 100 Hz | −20 dBFS | 0,000 dB | −174,6 dB | −152,3 dB | `transient-harm-voll-20` |
| 1000 Hz | −20 dBFS | 0,000 dB | −183,1 dB | −152,3 dB | `transient-harm-voll-20` |
| 5000 Hz | −20 dBFS | 0,000 dB | −202,0 dB | −152,3 dB | `transient-harm-voll-20` |

Zweiton 18 kHz + 19 kHz mit je −6 dBFS, volle Regler (`transient-zweiton-voll`): Die Hüllkurve zweier gleich
lauter Töne schwebt mit 1 kHz zwischen null und der doppelten Amplitude; das Gerät hält das für 1000 Anschläge
je Sekunde und formt sie. Die Mischprodukte sind also seine Wirkung an einem Signal, das es so in Musik
nicht gibt:

- Produkte 3. Ordnung neben den Tönen, das stärkere: −70,2 dBc
- Summe der Produkte unter der halben Abtastrate: −67,1 dBc
- Summe der Faltprodukte (Aliasing): −87,2 dBc
- Differenzton bei 1 kHz: −154,8 dBc

### Latenz und Neutralität

Regler auf 0 % (`transient-neutral`): Latenz gemeldet 72 Samples (1,5 ms), gemessen 72 Samples;
Betrag ±1,9·10⁻¹⁵ dB, Phase 5,7·10⁻¹⁴° gegen die reine Verzögerung: Der Ausgang ist der
verzögerte Eingang.

## Überdreht (OSY-110)

### Summe der Bänder bei Tiefe 0

`aufab-summe-tiefe-0`: größte Abweichung des Betrags von 0 dB zwischen 20 Hz und 20 kHz 4,1·10⁻⁷ dB,
Latenz gemeldet 0 Samples, gemessen 0 Samples. Die Phase dreht an den beiden Kanten
(88,3 Hz und 2,5 kHz) um je 360°: Die Summe ist ein Allpass, wie bei jeder minimalphasigen Frequenzweiche.

### Kennlinie je Band

Stehender Ton in der Mitte des Bands, Tiefe 100 %. Verstärkung des ganzen Geräts in dB. Das Soll rechnet
mit den Gewichten der Frequenzweiche und den Kennlinien der drei Bänder (auch mit dem, was neben dem Band
durchsickert und dort angehoben wird).

| Eingang | Tiefen (40 Hz) | Mitten (500 Hz) | Höhen (6 kHz) | Mitten bei Tiefe 50 % |
|---:|---:|---:|---:|---:|
| −70 dBFS | 33,37 dB | 27,33 dB | 33,04 dB | 13,62 dB |
| −60 dBFS | 26,76 dB | 19,99 dB | 26,22 dB | 9,86 dB |
| −50 dBFS | 19,16 dB | 13,00 dB | 18,99 dB | 6,11 dB |
| −44 dBFS | 14,60 dB | 9,11 dB | 14,43 dB | 3,88 dB |
| −40 dBFS | 11,83 dB | 7,75 dB | 11,75 dB | 3,05 dB |
| −36 dBFS | 11,31 dB | 7,75 dB | 11,29 dB | 3,05 dB |
| −30 dBFS | 7,76 dB | 7,43 dB | 6,10 dB | 2,95 dB |
| −24 dBFS | 2,03 dB | 1,98 dB | 0,32 dB | 0,03 dB |
| −18 dBFS | −3,66 dB | −3,59 dB | −5,43 dB | −2,91 dB |
| −12 dBFS | −9,02 dB | −9,11 dB | −11,15 dB | −5,84 dB |
| −6 dBFS | −13,25 dB | −14,60 dB | −16,08 dB | −8,78 dB |
| 0 dBFS | −17,69 dB | −20,03 dB | −19,79 dB | −11,71 dB |

- Tiefen (40 Hz): größte Abweichung vom Soll 0,007 dB (`aufab-kennlinie-tiefen`)
- Mitten (500 Hz): größte Abweichung vom Soll 0,003 dB (`aufab-kennlinie-mitten`)
- Höhen (6000 Hz): größte Abweichung vom Soll 0,003 dB (`aufab-kennlinie-hoehen`)
- Mitten bei Tiefe 50 % (500 Hz): größte Abweichung vom Soll 0,001 dB (`aufab-kennlinie-mitten-tiefe-50`)

### Zeitverhalten

Ton von 500 Hz springt bei 1 s von −36 auf −6 dBFS und bei 2 s zurück, Tiefe 100 %, Zeit 100 %
(`aufab-sprung-mitten`). Verstärkung zu den Zeiten nach dem Sprung:

| Sprung | vorher | 10 ms | 20 ms | 50 ms | 100 ms | 200 ms | 500 ms | 1000 ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| aufwärts (Attack) | 7,8 dB | −9,8 dB | −12,1 dB | −15,1 dB | −15,7 dB | −15,7 dB | −15,4 dB | −14,9 dB |
| abwärts (Release) | −14,9 dB | 5,7 dB | −17,3 dB | −14,9 dB | −13,3 dB | −10,1 dB | −1,1 dB | 7,2 dB |

In den ersten 10 ms nach einem Sprung schwingt die Frequenzweiche auf die Kante des Testtons aus; die
Messung des Trägers ist dort nicht aussagekräftig.

### Verzerrung

Stehende Töne, Tiefe 100 %, bei Zeit 100 % und bei der kürzesten Zeit (10 %).

| Ton | Pegel | Zeit 100 %: THD | Zeit 10 %: THD | Ordner |
|---:|---:|---:|---:|---|
| 100 Hz | −12 dBFS | −104,6 dB | −84,8 dB | `aufab-harm-12`, `aufab-harm-zeit-10-12` |
| 500 Hz | −12 dBFS | −107,3 dB | −116,9 dB | `aufab-harm-12`, `aufab-harm-zeit-10-12` |
| 6001 Hz | −12 dBFS | −141,9 dB | −121,7 dB | `aufab-harm-12`, `aufab-harm-zeit-10-12` |
| 100 Hz | −40 dBFS | −107,1 dB | −87,2 dB | `aufab-harm-40`, `aufab-harm-zeit-10-40` |
| 500 Hz | −40 dBFS | −141,5 dB | −141,5 dB | `aufab-harm-40`, `aufab-harm-zeit-10-40` |
| 6001 Hz | −40 dBFS | −143,4 dB | −144,2 dB | `aufab-harm-40`, `aufab-harm-zeit-10-40` |

