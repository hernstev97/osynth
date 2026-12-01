# Vergleich: Pro-L 2 gegen OSYNTH Limiter

Kennlinie. A ist „Pro-L 2“, B ist „OSYNTH Limiter“. Alle Differenzen sind B − A.

**Größte Abweichung des Ausgangspegels: 0,034 dB bei −2,0 dBFS am Eingang.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Ausgangspegel: größte Abweichung | 0,034 dB | −2,0 dBFS am Eingang |
| Ausgangspegel: mittlere Abweichung (RMS) | 0,020 dB |  |
| Schwelle B − A | −0,032 dB |  |
| Ratio B − A | 0 |  |
| Knie B − A | −0,151 dB |  |
| Aufholung B − A | +0,001 dB |  |

## Bilder

![Kennlinie: beide Kurven und Differenz](kennlinie.svg)

![Verstärkung über dem Eingangspegel](verstaerkung.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-L 2 | Fall `prol2-kennlinie-modern`; geöffnet als `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3`; Style = Modern; Gain = +12.00 dB; Output Level = -1.00 dBTP; gemeldete Latenz 3115 Samples |
| B: OSYNTH Limiter | Fall `kennlinie-klar`; geöffnet als `eigen:limiter`; Verstärkung = 12,0 dB; Deckel = −1,0 dB; Stil = Klar; gemeldete Latenz 240 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Sinus 1000,0 Hz in 16 Pegelstufen |
