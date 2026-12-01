# Vergleich: Pro-Q 4 gegen OSYNTH Kanal-EQ

Frequenzgang. A ist „Pro-Q 4“, B ist „OSYNTH Kanal-EQ“. Alle Differenzen sind B − A.

**Größte Abweichung des Betrags: 1,6·10⁻⁵ dB bei 19897 Hz.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Betrag: größte Abweichung | 1,6·10⁻⁵ dB | 19897 Hz |
| Betrag: mittlere Abweichung (RMS) | 7,2·10⁻⁶ dB |  |
| Betrag, wo beide über −60 dB liegen: größte Abweichung | 1,6·10⁻⁵ dB | 19897 Hz |
| Betrag, wo beide über −60 dB liegen: mittlere Abweichung (RMS) | 7,2·10⁻⁶ dB |  |
| Phase: größte Abweichung | 1,6·10⁻⁴ Grad | 19897 Hz |
| Phase: mittlere Abweichung (RMS) | 3,8·10⁻⁵ Grad |  |
| Latenz gemeldet: B − A | 0 Samples |  |
| Latenz gemessen: B − A | 0 Samples |  |

## Bilder

![Betrag: beide Kurven und Differenz](betrag.svg)

![Phase: beide Kurven und Differenz](phase.svg)

![Gruppenlaufzeit](gruppenlaufzeit.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-Q 4 | Fall `hochpass_100hz_q1_6dbokt_proq4`; geöffnet als `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3`; Band 1 Used = Used; Band 1 Shape = Low Cut; Band 1 Frequency = 100.00 Hz; Band 1 Q = 1.000; Band 1 Slope = 6 dB/oct; gemeldete Latenz 0 Samples |
| B: OSYNTH Kanal-EQ | Fall `hochpass_100hz_q1_6dbokt_kanal_eq`; geöffnet als `eigen:kanal-eq`; Band 1 Art = Hochpass; Band 1 Frequenz = 100 Hz; Band 1 Q = 1,00; Band 1 Flanke = 6 dB/Okt; gemeldete Latenz 0 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |
