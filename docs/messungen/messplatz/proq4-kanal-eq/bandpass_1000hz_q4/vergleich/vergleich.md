# Vergleich: Pro-Q 4 gegen OSYNTH Kanal-EQ

Frequenzgang. A ist „Pro-Q 4“, B ist „OSYNTH Kanal-EQ“. Alle Differenzen sind B − A.

**Größte Abweichung des Betrags: 3,348 dB bei 19897 Hz.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Betrag: größte Abweichung | 3,348 dB | 19897 Hz |
| Betrag: mittlere Abweichung (RMS) | 2,850 dB |  |
| Betrag, wo beide über −60 dB liegen: größte Abweichung | 3,348 dB | 19897 Hz |
| Betrag, wo beide über −60 dB liegen: mittlere Abweichung (RMS) | 2,850 dB |  |
| Phase: größte Abweichung | 9,904 Grad | 866,8 Hz |
| Phase: mittlere Abweichung (RMS) | 3,437 Grad |  |
| Latenz gemeldet: B − A | 0 Samples |  |
| Latenz gemessen: B − A | 0 Samples |  |

## Bilder

![Betrag: beide Kurven und Differenz](betrag.svg)

![Phase: beide Kurven und Differenz](phase.svg)

![Gruppenlaufzeit](gruppenlaufzeit.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-Q 4 | Fall `bandpass_1000hz_q4_proq4`; geöffnet als `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3`; Band 1 Used = Used; Band 1 Shape = Band Pass; Band 1 Frequency = 1000.0 Hz; Band 1 Q = 4.000; gemeldete Latenz 0 Samples |
| B: OSYNTH Kanal-EQ | Fall `bandpass_1000hz_q4_kanal_eq`; geöffnet als `eigen:kanal-eq`; Band 1 Art = Bandpass; Band 1 Frequenz = 1,00 kHz; Band 1 Q = 4,00; gemeldete Latenz 0 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |
