# OSYNTH Kanal-EQ: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `tiefpass_8000hz_q1_48dbokt_kanal_eq` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 Art“ | Tiefpass (normiert 0,5714) |
| Parameter „Band 1 Frequenz“ | 8,00 kHz (normiert 0,8349) |
| Parameter „Band 1 Q“ | 1,00 (normiert 0,5000) |
| Parameter „Band 1 Flanke“ | 48 dB/Okt (normiert 0,7143) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | 0,00 dB | −0,3° |
| 50 Hz | 49,80 Hz | 0,00 dB | −0,7° |
| 100 Hz | 100,7 Hz | 0,00 dB | −1,4° |
| 200 Hz | 198,9 Hz | 0,00 dB | −2,8° |
| 500 Hz | 500,6 Hz | +0,02 dB | −7,0° |
| 1000 Hz | 1001,2 Hz | +0,09 dB | −14,2° |
| 2000 Hz | 2002,8 Hz | +0,33 dB | −29,1° |
| 5000 Hz | 4974,2 Hz | +1,63 dB | −85,9° |
| 10000 Hz | 9948,5 Hz | −12,91 dB | +97,0° |
| 20000 Hz | 19897 Hz | −62,51 dB | −155,7° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +2,27 dB bei 6639,8 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −62,51 dB bei 19897 Hz |
| Latenz gemeldet | 0 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 3 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · OSYNTH Kanal-EQ](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · OSYNTH Kanal-EQ](phase.svg)

![Gruppenlaufzeit · OSYNTH Kanal-EQ](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · OSYNTH Kanal-EQ](impulsantwort.svg)
