# OSYNTH Kanal-EQ: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `glocke_1000hz_+6db_q1_linearphase_medium_kanal_eq` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 Art“ | Glocke (normiert 0,0000) |
| Parameter „Band 1 Frequenz“ | 1,00 kHz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 1,00 (normiert 0,5000) |
| Parameter „Band 1 Gain“ | 6,0 dB (normiert 0,6000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | 0,00 dB | +0,8° |
| 50 Hz | 49,80 Hz | +0,02 dB | +2,0° |
| 100 Hz | 100,7 Hz | +0,07 dB | +4,1° |
| 200 Hz | 198,9 Hz | +0,26 dB | +8,0° |
| 500 Hz | 500,6 Hz | +1,89 dB | +18,1° |
| 1000 Hz | 1001,2 Hz | +6,00 dB | 0,0° |
| 2000 Hz | 2002,8 Hz | +1,88 dB | −17,9° |
| 5000 Hz | 4974,2 Hz | +0,27 dB | −7,8° |
| 10000 Hz | 9948,5 Hz | +0,07 dB | −3,5° |
| 20000 Hz | 19897 Hz | +0,02 dB | −0,7° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +6,00 dB bei 1001,2 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 20,14 Hz |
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
