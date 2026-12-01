# OSYNTH Kanal-EQ: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `glocke_1000hz_-18db_q1_kanal_eq` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 Art“ | Glocke (normiert 0,0000) |
| Parameter „Band 1 Frequenz“ | 1,00 kHz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 1,00 (normiert 0,5000) |
| Parameter „Band 1 Gain“ | −18,0 dB (normiert 0,2000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −0,01 dB | −2,8° |
| 50 Hz | 49,80 Hz | −0,08 dB | −7,0° |
| 100 Hz | 100,7 Hz | −0,34 dB | −14,0° |
| 200 Hz | 198,9 Hz | −1,25 dB | −26,1° |
| 500 Hz | 500,6 Hz | −6,34 dB | −48,8° |
| 1000 Hz | 1001,2 Hz | −18,00 dB | +0,2° |
| 2000 Hz | 2002,8 Hz | −6,31 dB | +48,3° |
| 5000 Hz | 4974,2 Hz | −1,27 dB | +25,3° |
| 10000 Hz | 9948,5 Hz | −0,34 dB | +11,9° |
| 20000 Hz | 19897 Hz | −0,09 dB | +2,6° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | −0,01 dB bei 20,14 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −18,00 dB bei 1001,2 Hz |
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
