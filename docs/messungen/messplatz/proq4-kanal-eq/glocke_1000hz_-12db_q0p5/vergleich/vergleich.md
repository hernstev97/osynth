# Vergleich: Pro-Q 4 gegen OSYNTH Kanal-EQ

Frequenzgang. A ist „Pro-Q 4“, B ist „OSYNTH Kanal-EQ“. Alle Differenzen sind B − A.

**Größte Abweichung des Betrags: 1,790 dB bei 364,4 Hz.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Betrag: größte Abweichung | 1,790 dB | 364,4 Hz |
| Betrag: mittlere Abweichung (RMS) | 1,031 dB |  |
| Betrag, wo beide über −60 dB liegen: größte Abweichung | 1,790 dB | 364,4 Hz |
| Betrag, wo beide über −60 dB liegen: mittlere Abweichung (RMS) | 1,031 dB |  |
| Phase: größte Abweichung | 5,918 Grad | 1500,4 Hz |
| Phase: mittlere Abweichung (RMS) | 4,040 Grad |  |
| Latenz gemeldet: B − A | 0 Samples |  |
| Latenz gemessen: B − A | 0 Samples |  |

## Bilder

![Betrag: beide Kurven und Differenz](betrag.svg)

![Phase: beide Kurven und Differenz](phase.svg)

![Gruppenlaufzeit](gruppenlaufzeit.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-Q 4 | Fall `glocke_1000hz_-12db_q0p5_proq4`; geöffnet als `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3`; Band 1 Used = Used; Band 1 Shape = Bell; Band 1 Frequency = 1000.0 Hz; Band 1 Q = 0.500; Band 1 Gain = -12.00 dB; gemeldete Latenz 0 Samples |
| B: OSYNTH Kanal-EQ | Fall `glocke_1000hz_-12db_q0p5_kanal_eq`; geöffnet als `eigen:kanal-eq`; Band 1 Art = Glocke; Band 1 Frequenz = 1,00 kHz; Band 1 Q = 0,50; Band 1 Gain = −12,0 dB; gemeldete Latenz 0 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |
