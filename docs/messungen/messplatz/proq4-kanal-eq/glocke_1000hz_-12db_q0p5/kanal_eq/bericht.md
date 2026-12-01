# OSYNTH Kanal-EQ: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `glocke_1000hz_-12db_q0p5_kanal_eq` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 Art“ | Glocke (normiert 0,0000) |
| Parameter „Band 1 Frequenz“ | 1,00 kHz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 0,50 (normiert 0,4060) |
| Parameter „Band 1 Gain“ | −12,0 dB (normiert 0,3000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −0,03 dB | −3,4° |
| 50 Hz | 49,80 Hz | −0,16 dB | −8,4° |
| 100 Hz | 100,7 Hz | −0,62 dB | −16,3° |
| 200 Hz | 198,9 Hz | −2,08 dB | −27,9° |
| 500 Hz | 500,6 Hz | −7,48 dB | −35,7° |
| 1000 Hz | 1001,2 Hz | −12,00 dB | −0,1° |
| 2000 Hz | 2002,8 Hz | −7,46 dB | +35,2° |
| 5000 Hz | 4974,2 Hz | −2,11 dB | +26,9° |
| 10000 Hz | 9948,5 Hz | −0,62 dB | +13,9° |
| 20000 Hz | 19897 Hz | −0,16 dB | +3,2° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | −0,03 dB bei 20,14 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −12,00 dB bei 1001,2 Hz |
| Latenz gemeldet | 0 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 0 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · OSYNTH Kanal-EQ](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · OSYNTH Kanal-EQ](phase.svg)

![Gruppenlaufzeit · OSYNTH Kanal-EQ](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · OSYNTH Kanal-EQ](impulsantwort.svg)
