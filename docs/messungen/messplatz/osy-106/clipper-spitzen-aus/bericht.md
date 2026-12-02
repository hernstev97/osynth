# OSYNTH Clipper: Spitzenpegel und True Peak

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `clipper-spitzen-aus` |
| Kandidat | OSYNTH Clipper |
| Geöffnet als | `eigen:clipper` |
| Parameter „Überabtastung“ | Aus (normiert 0,0000) |
| Parameter „Eingang“ | 12,0 dB (normiert 0,7500) |
| Parameter „Decke“ | −1,0 dB (normiert 0,9583) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Programmsignal, 20,00 s, Pegel 0,0 dB, Saat 1 |

## Kennzahlen

Der Deckel von −1,00 dBTP ist überschritten: an 473 Stellen, zusammen 806,32 ms, höchstens um 3,735 dB (BS.1770) bzw. 4,612 dB (genau).

Erste Stellen: 4,0013 s (links, −0,79 dBTP); 4,0020 s (rechts, −0,93 dBTP); 4,0163 s (rechts, −0,98 dBTP); 4,0163 s (links, −0,98 dBTP); 4,0230 s (links, −0,98 dBTP); 4,0230 s (rechts, −0,97 dBTP); 4,0921 s (rechts, −0,98 dBTP); 4,5000 s (links, 1,42 dBTP).

| Kennzahl | Wert | Wo |
|---|---:|---|
| Eingang: Sample-Spitze | −2,95 dBFS |  |
| Eingang: True Peak nach BS.1770 | −3,02 dBTP |  |
| Eingang: True Peak genau | −2,56 dBTP |  |
| Ausgang: Sample-Spitze | −1,00 dBFS |  |
| Ausgang: True Peak nach BS.1770 | 2,73 dBTP |  |
| Ausgang: True Peak genau | 3,61 dBTP |  |
| Ausgang: genauer True Peak über der Sample-Spitze | 4,61 dB |  |
| Eingang links: Sample-Spitze | −3,38 dBFS | 9,5012 s |
| Eingang links: True Peak nach BS.1770 | −3,29 dBTP | 9,5012 s |
| Eingang links: True Peak genau | −2,56 dBTP | 15,50116 s |
| Eingang rechts: Sample-Spitze | −2,95 dBFS | 8,5022 s |
| Eingang rechts: True Peak nach BS.1770 | −3,02 dBTP | 8,5022 s |
| Eingang rechts: True Peak genau | −2,94 dBTP | 8,50221 s |
| Ausgang links: Sample-Spitze | −1,00 dBFS | 4,0016 s |
| Ausgang links: True Peak nach BS.1770 | 2,73 dBTP | 10,5063 s |
| Ausgang links: True Peak genau | 3,61 dBTP | 8,50749 s |
| Ausgang rechts: Sample-Spitze | −1,00 dBFS | 4,0020 s |
| Ausgang rechts: True Peak nach BS.1770 | 2,27 dBTP | 8,5061 s |
| Ausgang rechts: True Peak genau | 3,22 dBTP | 9,50322 s |
| Deckel | −1,00 dBTP |  |
| Ausgang über dem Deckel (BS.1770) | 3,73 dB |  |
| Ausgang über dem Deckel (genau) | 4,61 dB |  |
| Stellen über dem Deckel | 473 Stellen |  |
| Dauer über dem Deckel | 806,323 ms |  |

## Bilder

![True Peak nach BS.1770 je 20 ms · OSYNTH Clipper](spitzen.svg)
