# Vergleich: Pro-Q 4 gegen OSYNTH Kanal-EQ

Zeitverhalten. A ist „Pro-Q 4“, B ist „OSYNTH Kanal-EQ“. Alle Differenzen sind B − A.

**Größte Abweichung im Verlauf der Verstärkung: 5,523 dB bei 0,2072 s.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Sprung 1 (−36,0 → −6,0 dBFS): t63 B − A | +17,523 ms |  |
| Sprung 1 (−36,0 → −6,0 dBFS): t10–90 B − A | +36,286 ms |  |
| Sprung 1 (−36,0 → −6,0 dBFS): tau B − A | +16,528 ms |  |
| Sprung 1 (−36,0 → −6,0 dBFS): Endwert B − A | +0,062 dB |  |
| Sprung 2 (−6,0 → −36,0 dBFS): t63 B − A | −0,033 ms |  |
| Sprung 2 (−6,0 → −36,0 dBFS): t10–90 B − A | −0,042 ms |  |
| Sprung 2 (−6,0 → −36,0 dBFS): Endwert B − A | +0,181 dB |  |
| Verlauf: größte Abweichung | 5,523 dB | 0,2072 s |
| Verlauf: mittlere Abweichung (RMS) | 1,243 dB |  |

## Bilder

![Verstärkung über der Zeit: beide Kurven und Differenz](verlauf.svg)

![Sprung 1 (−36,0 → −6,0 dBFS)](sprung_01.svg)

![Sprung 2 (−6,0 → −36,0 dBFS)](sprung_02.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-Q 4 | Fall `proq4-dyn-sprung-mittel`; geöffnet als `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-Q 4.vst3`; Band 1 Used = Used; Band 1 Frequency = 1000.0 Hz; Band 1 Gain = 0.00 dB; Band 1 Q = 1.000; Band 1 Dynamic Range = -9.00 dB; Band 1 Dynamics Enabled = Dynamics Enabled; Band 1 Dynamics Auto = Dynamics Auto; Band 1 Threshold = -20.0 dB; Band 1 Attack = 50.0%; Band 1 Release = 50.0%; gemeldete Latenz 0 Samples |
| B: OSYNTH Kanal-EQ | Fall `kanaleq-dyn-sprung-mittel`; geöffnet als `eigen:kanal-eq`; Band 1 angelegt = An; Band 1 an = An; Band 1 Frequenz = 1,00 kHz; Band 1 Gain = 0,0 dB; Band 1 Q = 1,00; Band 1 Dynamik = −9,0 dB; Band 1 Schwelle = −20,0 dB; Band 1 Schwelle automatisch = Aus; gemeldete Latenz 0 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Sinus 1000,0 Hz in 3 Abschnitten mit festem Pegel |
