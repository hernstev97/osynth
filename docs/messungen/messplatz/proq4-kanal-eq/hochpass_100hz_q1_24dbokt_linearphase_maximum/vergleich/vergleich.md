# Vergleich: Pro-Q 4 gegen OSYNTH Kanal-EQ

Frequenzgang. A ist „Pro-Q 4“, B ist „OSYNTH Kanal-EQ“. Alle Differenzen sind B − A.

**Größte Abweichung des Betrags: 3,010 dB bei 100,7 Hz.**

Die Raster sind verschieden (A hat 537 Punkte, B hat 517). Verglichen sind nur die 265 gemeinsamen Frequenzpunkte.

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Raster: gemeinsame Punkte | 265 Punkte | A hat 537, B hat 517 |
| Betrag: größte Abweichung | 3,010 dB | 100,7 Hz |
| Betrag: mittlere Abweichung (RMS) | 1,017 dB |  |
| Betrag, wo beide über −60 dB liegen: größte Abweichung | 3,010 dB | 100,7 Hz |
| Betrag, wo beide über −60 dB liegen: mittlere Abweichung (RMS) | 1,017 dB |  |
| Phase: größte Abweichung | 178,222 Grad | 100,7 Hz |
| Phase: mittlere Abweichung (RMS) | 58,108 Grad |  |
| Latenz gemeldet: B − A | −66560 Samples |  |
| Latenz gemessen: B − A | −66560 Samples |  |

## Bilder

![Betrag: beide Kurven und Differenz](betrag.svg)

![Phase: beide Kurven und Differenz](phase.svg)

![Gruppenlaufzeit](gruppenlaufzeit.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-Q 4 | Fall `hochpass_100hz_q1_24dbokt_linearphase_maximum_proq4`; geöffnet als `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3`; Band 1 Used = Used; Band 1 Shape = Low Cut; Band 1 Frequency = 100.00 Hz; Band 1 Q = 1.000; Band 1 Slope = 24 dB/oct; Processing Mode = Linear Phase; Processing Resolution = Maximum; gemeldete Latenz 66560 Samples |
| B: OSYNTH Kanal-EQ | Fall `hochpass_100hz_q1_24dbokt_linearphase_maximum_kanal_eq`; geöffnet als `eigen:kanal-eq`; Band 1 Art = Hochpass; Band 1 Frequenz = 100 Hz; Band 1 Q = 1,00; Band 1 Flanke = 24 dB/Okt; gemeldete Latenz 0 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |
