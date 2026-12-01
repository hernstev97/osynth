# Vergleich: Pro-Q 4 gegen OSYNTH Kanal-EQ

Frequenzgang. A ist „Pro-Q 4“, B ist „OSYNTH Kanal-EQ“. Alle Differenzen sind B − A.

**Größte Abweichung des Betrags: 3,010 dB bei 8011,0 Hz.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Betrag: größte Abweichung | 3,010 dB | 8011,0 Hz |
| Betrag: mittlere Abweichung (RMS) | 1,168 dB |  |
| Betrag, wo beide über −60 dB liegen: größte Abweichung | 3,010 dB | 8011,0 Hz |
| Betrag, wo beide über −60 dB liegen: mittlere Abweichung (RMS) | 1,168 dB |  |
| Phase: größte Abweichung | 11,964 Grad | 5269,9 Hz |
| Phase: mittlere Abweichung (RMS) | 4,870 Grad |  |
| Latenz gemeldet: B − A | 0 Samples |  |
| Latenz gemessen: B − A | 0 Samples |  |

## Bilder

![Betrag: beide Kurven und Differenz](betrag.svg)

![Phase: beide Kurven und Differenz](phase.svg)

![Gruppenlaufzeit](gruppenlaufzeit.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-Q 4 | Fall `tiefpass_8000hz_q1_24dbokt_44100_proq4`; geöffnet als `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3`; Band 1 Used = Used; Band 1 Shape = High Cut; Band 1 Frequency = 8000.0 Hz; Band 1 Q = 1.000; Band 1 Slope = 24 dB/oct; gemeldete Latenz 0 Samples |
| B: OSYNTH Kanal-EQ | Fall `tiefpass_8000hz_q1_24dbokt_44100_kanal_eq`; geöffnet als `eigen:kanal-eq`; Band 1 Art = Tiefpass; Band 1 Frequenz = 8,00 kHz; Band 1 Q = 1,00; Band 1 Flanke = 24 dB/Okt; gemeldete Latenz 0 Samples |
| Abtastrate | 44100 Hz |
| Testsignal | Impuls der Höhe 0,250, Fenster 88200 Samples (2,00 s) |
