# OSYNTH Kanal-EQ: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `tiefenshelf_100hz_-6db_q1_12dbokt_kanal_eq` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 Art“ | Tiefen-Shelf (normiert 0,1429) |
| Parameter „Band 1 Frequenz“ | 100 Hz (normiert 0,2876) |
| Parameter „Band 1 Q“ | 1,00 (normiert 0,5000) |
| Parameter „Band 1 Gain“ | −6,0 dB (normiert 0,4000) |
| Parameter „Band 1 Flanke“ | 12 dB/Okt (normiert 0,1429) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −6,12 dB | +4,4° |
| 50 Hz | 49,80 Hz | −6,44 dB | +15,4° |
| 100 Hz | 100,7 Hz | −2,92 dB | +38,3° |
| 200 Hz | 198,9 Hz | +0,44 dB | +15,7° |
| 500 Hz | 500,6 Hz | +0,12 dB | +4,3° |
| 1000 Hz | 1001,2 Hz | +0,03 dB | +2,0° |
| 2000 Hz | 2002,8 Hz | +0,01 dB | +1,0° |
| 5000 Hz | 4974,2 Hz | 0,00 dB | +0,4° |
| 10000 Hz | 9948,5 Hz | 0,00 dB | +0,2° |
| 20000 Hz | 19897 Hz | 0,00 dB | 0,0° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +0,44 dB bei 198,9 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −6,44 dB bei 49,80 Hz |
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
