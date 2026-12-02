# Vergleich: Pro-MB gegen Summe von 3 Messungen: Pro-MB

Frequenzgang. A ist „Pro-MB“, B ist „Summe von 3 Messungen: Pro-MB“. Alle Differenzen sind B − A.

**Größte Abweichung des Betrags: 4,6·10⁻⁵ dB bei 508,3 Hz.**

## Kennzahlen

| Kennzahl | Wert | Wo |
|---|---:|---|
| Betrag: größte Abweichung | 4,6·10⁻⁵ dB | 508,3 Hz |
| Betrag: mittlere Abweichung (RMS) | 1,6·10⁻⁵ dB |  |
| Betrag, wo beide über −60 dB liegen: größte Abweichung | 4,6·10⁻⁵ dB | 508,3 Hz |
| Betrag, wo beide über −60 dB liegen: mittlere Abweichung (RMS) | 1,6·10⁻⁵ dB |  |
| Phase: größte Abweichung | 179,763 Grad | 3272,5 Hz |
| Phase: mittlere Abweichung (RMS) | 88,849 Grad |  |
| Latenz gemeldet: B − A | 0 Samples |  |
| Latenz gemessen: B − A | +1 Samples |  |

## Bilder

![Betrag: beide Kurven und Differenz](betrag.svg)

![Phase: beide Kurven und Differenz](phase.svg)

![Gruppenlaufzeit](gruppenlaufzeit.svg)

## Was verglichen wurde

| Was | Wert |
|---|---|
| A: Pro-MB | Fall `summe_dyn_promb`; geöffnet als `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-MB.vst3`; Processing Mode = Dynamic Phase; Oversampling = Off; Lookahead Enabled = On; Band 1 Low Crossover = 30.000 Hz; Band 1 High Crossover = 300.00 Hz; Band 1 State = Enabled; Band 2 Low Crossover = 300.00 Hz; Band 2 High Crossover = 3000.0 Hz; Band 2 State = Enabled; Band 3 Low Crossover = 3000.0 Hz; Band 3 High Crossover = 30000 Hz; Band 3 State = Enabled; gemeldete Latenz 960 Samples |
| B: Summe von 3 Messungen: Pro-MB | Fall `summe_dyn_promb_summe`; geöffnet als `summe`; gemeldete Latenz 960 Samples |
| Abtastrate | 48000 Hz |
| Testsignal | Impuls der Höhe 0,250, Fenster 48000 Samples (1,00 s) |
