# Vergleich: Pro-Q 4 gegen OSYNTH Kanal-EQ

Frequenzgang. A ist „Pro-Q 4“, B ist „OSYNTH Kanal-EQ“. Alle Differenzen sind B − A.

**Größte Abweichung des Betrags: 3,009 dB bei 100,7 Hz.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Betrag: größte Abweichung | 3,009 dB | 100,7 Hz |
| Betrag: mittlere Abweichung (RMS) | 1,003 dB |  |
| Betrag, wo beide über −60 dB liegen: größte Abweichung | 3,009 dB | 100,7 Hz |
| Betrag, wo beide über −60 dB liegen: mittlere Abweichung (RMS) | 1,045 dB |  |
| Phase: größte Abweichung | 8,512 Grad | 55,66 Hz |
| Phase: mittlere Abweichung (RMS) | 4,674 Grad |  |
| Latenz gemeldet: B − A | 0 Samples |  |
| Latenz gemessen: B − A | 0 Samples |  |

## Bilder

![Betrag: beide Kurven und Differenz](betrag.svg)

![Phase: beide Kurven und Differenz](phase.svg)

![Gruppenlaufzeit](gruppenlaufzeit.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-Q 4 | Fall `hochpass_100hz_q1_48dbokt_proq4`; geöffnet als `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3`; Band 1 Used = Used; Band 1 Shape = Low Cut; Band 1 Frequency = 100.00 Hz; Band 1 Q = 1.000; Band 1 Slope = 48 dB/oct; gemeldete Latenz 0 Samples |
| B: OSYNTH Kanal-EQ | Fall `hochpass_100hz_q1_48dbokt_kanal_eq`; geöffnet als `eigen:kanal-eq`; Band 1 Art = Hochpass; Band 1 Frequenz = 100 Hz; Band 1 Q = 1,00; Band 1 Flanke = 48 dB/Okt; gemeldete Latenz 0 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |
