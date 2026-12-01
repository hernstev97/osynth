# OSYNTH Kanal-EQ: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `glocke_10000hz_+6db_q1_96000_kanal_eq` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 Art“ | Glocke (normiert 0,0000) |
| Parameter „Band 1 Frequenz“ | 10,0 kHz (normiert 0,8628) |
| Parameter „Band 1 Q“ | 1,00 (normiert 0,5000) |
| Parameter „Band 1 Gain“ | 6,0 dB (normiert 0,6000) |
| Abtastrate | 96000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 192000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | 0,00 dB | +0,1° |
| 50 Hz | 49,80 Hz | 0,00 dB | +0,2° |
| 100 Hz | 100,7 Hz | 0,00 dB | +0,4° |
| 200 Hz | 198,9 Hz | 0,00 dB | +0,8° |
| 500 Hz | 500,6 Hz | +0,02 dB | +2,1° |
| 1000 Hz | 1001,2 Hz | +0,07 dB | +4,2° |
| 2000 Hz | 2002,8 Hz | +0,27 dB | +8,3° |
| 5000 Hz | 4974,2 Hz | +1,86 dB | +18,6° |
| 10000 Hz | 9948,5 Hz | +6,00 dB | +1,7° |
| 20000 Hz | 19897 Hz | +1,91 dB | −15,4° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +6,00 dB bei 9948,5 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 20,14 Hz |
| Latenz gemeldet | 0 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 0 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 565 (FFT-Länge 262144, Abtastrate 96000 Hz) |

## Bilder

![Betrag · OSYNTH Kanal-EQ](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · OSYNTH Kanal-EQ](phase.svg)

![Gruppenlaufzeit · OSYNTH Kanal-EQ](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · OSYNTH Kanal-EQ](impulsantwort.svg)
