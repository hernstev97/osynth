# Vergleich: Pro-Q 4 gegen OSYNTH Kanal-EQ

Frequenzgang. A ist „Pro-Q 4“, B ist „OSYNTH Kanal-EQ“. Alle Differenzen sind B − A.

**Größte Abweichung des Betrags: 0,628 dB bei 6267,3 Hz.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Betrag: größte Abweichung | 0,628 dB | 6267,3 Hz |
| Betrag: mittlere Abweichung (RMS) | 0,223 dB |  |
| Betrag, wo beide über −60 dB liegen: größte Abweichung | 0,628 dB | 6267,3 Hz |
| Betrag, wo beide über −60 dB liegen: mittlere Abweichung (RMS) | 0,223 dB |  |
| Phase: größte Abweichung | 6,390 Grad | 8010,9 Hz |
| Phase: mittlere Abweichung (RMS) | 1,446 Grad |  |
| Latenz gemeldet: B − A | 0 Samples |  |
| Latenz gemessen: B − A | 0 Samples |  |

## Bilder

![Betrag: beide Kurven und Differenz](betrag.svg)

![Phase: beide Kurven und Differenz](phase.svg)

![Gruppenlaufzeit](gruppenlaufzeit.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-Q 4 | Fall `hoehenshelf_8000hz_+6db_q1_24dbokt_proq4`; geöffnet als `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3`; Band 1 Used = Used; Band 1 Shape = High Shelf; Band 1 Frequency = 8000.0 Hz; Band 1 Q = 1.000; Band 1 Gain = +6.00 dB; Band 1 Slope = 24 dB/oct; gemeldete Latenz 0 Samples |
| B: OSYNTH Kanal-EQ | Fall `hoehenshelf_8000hz_+6db_q1_24dbokt_kanal_eq`; geöffnet als `eigen:kanal-eq`; Band 1 Art = Höhen-Shelf; Band 1 Frequenz = 8,00 kHz; Band 1 Q = 1,00; Band 1 Gain = 6,0 dB; Band 1 Flanke = 24 dB/Okt; gemeldete Latenz 0 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |
