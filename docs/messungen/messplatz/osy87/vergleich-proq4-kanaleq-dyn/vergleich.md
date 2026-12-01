# Vergleich: Pro-Q 4 gegen OSYNTH Kanal-EQ

Kennlinie. A ist „Pro-Q 4“, B ist „OSYNTH Kanal-EQ“. Alle Differenzen sind B − A.

**Größte Abweichung des Ausgangspegels: 1,990 dB bei −12,0 dBFS am Eingang.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Ausgangspegel: größte Abweichung | 1,990 dB | −12,0 dBFS am Eingang |
| Ausgangspegel: mittlere Abweichung (RMS) | 0,708 dB |  |
| Schwelle B − A | +1,964 dB |  |
| Ratio B − A | +0,075 |  |
| Knie B − A | 0 dB |  |
| Aufholung B − A | −2,4·10⁻⁸ dB |  |

## Bilder

![Kennlinie: beide Kurven und Differenz](kennlinie.svg)

![Verstärkung über dem Eingangspegel](verstaerkung.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-Q 4 | Fall `proq4-dyn-kennlinie-cut_m9db`; geöffnet als `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-Q 4.vst3`; Band 1 Used = Used; Band 1 Frequency = 1000.0 Hz; Band 1 Gain = 0.00 dB; Band 1 Q = 1.000; Band 1 Dynamic Range = -9.00 dB; Band 1 Dynamics Enabled = Dynamics Enabled; Band 1 Dynamics Auto = Dynamics Auto; Band 1 Threshold = -20.0 dB; gemeldete Latenz 0 Samples |
| B: OSYNTH Kanal-EQ | Fall `kanaleq-dyn-kennlinie-cut_m9db`; geöffnet als `eigen:kanal-eq`; Band 1 angelegt = An; Band 1 an = An; Band 1 Frequenz = 1,00 kHz; Band 1 Gain = 0,0 dB; Band 1 Q = 1,00; Band 1 Dynamik = −9,0 dB; Band 1 Schwelle = −20,0 dB; Band 1 Schwelle automatisch = Aus; gemeldete Latenz 0 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Sinus 1000,0 Hz in 21 Pegelstufen |
