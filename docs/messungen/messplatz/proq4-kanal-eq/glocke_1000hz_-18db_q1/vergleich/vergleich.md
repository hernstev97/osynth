# Vergleich: Pro-Q 4 gegen OSYNTH Kanal-EQ

Frequenzgang. A ist „Pro-Q 4“, B ist „OSYNTH Kanal-EQ“. Alle Differenzen sind B − A.

**Größte Abweichung des Betrags: 2,327 dB bei 570,2 Hz.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Betrag: größte Abweichung | 2,327 dB | 570,2 Hz |
| Betrag: mittlere Abweichung (RMS) | 1,241 dB |  |
| Betrag, wo beide über −60 dB liegen: größte Abweichung | 2,327 dB | 570,2 Hz |
| Betrag, wo beide über −60 dB liegen: mittlere Abweichung (RMS) | 1,241 dB |  |
| Phase: größte Abweichung | 7,660 Grad | 1190,9 Hz |
| Phase: mittlere Abweichung (RMS) | 5,078 Grad |  |
| Latenz gemeldet: B − A | 0 Samples |  |
| Latenz gemessen: B − A | 0 Samples |  |

## Bilder

![Betrag: beide Kurven und Differenz](betrag.svg)

![Phase: beide Kurven und Differenz](phase.svg)

![Gruppenlaufzeit](gruppenlaufzeit.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-Q 4 | Fall `glocke_1000hz_-18db_q1_proq4`; geöffnet als `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3`; Band 1 Used = Used; Band 1 Shape = Bell; Band 1 Frequency = 1000.0 Hz; Band 1 Q = 1.000; Band 1 Gain = -18.00 dB; gemeldete Latenz 0 Samples |
| B: OSYNTH Kanal-EQ | Fall `glocke_1000hz_-18db_q1_kanal_eq`; geöffnet als `eigen:kanal-eq`; Band 1 Art = Glocke; Band 1 Frequenz = 1,00 kHz; Band 1 Q = 1,00; Band 1 Gain = −18,0 dB; gemeldete Latenz 0 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |
