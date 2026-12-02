# OSYNTH Clipper: Spitzenpegel und True Peak

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `clipper-spitzen-4x` |
| Kandidat | OSYNTH Clipper |
| Geöffnet als | `eigen:clipper` |
| Parameter „Überabtastung“ | 4× (normiert 0,4000) |
| Parameter „Eingang“ | 12,0 dB (normiert 0,7500) |
| Parameter „Decke“ | −1,0 dB (normiert 0,9583) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 160 Samples (3,33 ms) |
| Testsignal | Programmsignal, 20,00 s, Pegel 0,0 dB, Saat 1 |

## Kennzahlen

Der Deckel von −1,00 dBTP ist überschritten: an 37 Stellen, zusammen 4,90 ms, höchstens um 0,351 dB (BS.1770) bzw. 0,823 dB (genau).

Erste Stellen: 4,0049 s (links, −0,95 dBTP); 4,0054 s (rechts, −0,97 dBTP); 4,5037 s (links, −0,92 dBTP); 4,5037 s (rechts, −0,93 dBTP); 4,5050 s (links, −0,98 dBTP); 4,5153 s (rechts, −0,91 dBTP); 4,5185 s (rechts, −0,91 dBTP); 5,5036 s (rechts, −0,99 dBTP).

| Kennzahl | Wert | Wo |
|---|---:|---|
| Eingang: Sample-Spitze | −2,95 dBFS |  |
| Eingang: True Peak nach BS.1770 | −3,02 dBTP |  |
| Eingang: True Peak genau | −2,56 dBTP |  |
| Ausgang: Sample-Spitze | −1,00 dBFS |  |
| Ausgang: True Peak nach BS.1770 | −0,65 dBTP |  |
| Ausgang: True Peak genau | −0,18 dBTP |  |
| Ausgang: genauer True Peak über der Sample-Spitze | 0,82 dB |  |
| Eingang links: Sample-Spitze | −3,38 dBFS | 9,5012 s |
| Eingang links: True Peak nach BS.1770 | −3,29 dBTP | 9,5012 s |
| Eingang links: True Peak genau | −2,56 dBTP | 15,50116 s |
| Eingang rechts: Sample-Spitze | −2,95 dBFS | 8,5022 s |
| Eingang rechts: True Peak nach BS.1770 | −3,02 dBTP | 8,5022 s |
| Eingang rechts: True Peak genau | −2,94 dBTP | 8,50221 s |
| Ausgang links: Sample-Spitze | −1,00 dBFS | 4,0057 s |
| Ausgang links: True Peak nach BS.1770 | −0,67 dBTP | 5,5061 s |
| Ausgang links: True Peak genau | −0,21 dBTP | 7,50628 s |
| Ausgang rechts: Sample-Spitze | −1,00 dBFS | 4,0054 s |
| Ausgang rechts: True Peak nach BS.1770 | −0,65 dBTP | 10,5098 s |
| Ausgang rechts: True Peak genau | −0,18 dBTP | 5,51447 s |
| Deckel | −1,00 dBTP |  |
| Ausgang über dem Deckel (BS.1770) | 0,35 dB |  |
| Ausgang über dem Deckel (genau) | 0,82 dB |  |
| Stellen über dem Deckel | 37 Stellen |  |
| Dauer über dem Deckel | 4,896 ms |  |

## Bilder

![True Peak nach BS.1770 je 20 ms · OSYNTH Clipper](spitzen.svg)
