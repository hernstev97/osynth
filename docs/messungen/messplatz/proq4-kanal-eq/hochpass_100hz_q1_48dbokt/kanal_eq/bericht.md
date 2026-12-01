# OSYNTH Kanal-EQ: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `hochpass_100hz_q1_48dbokt_kanal_eq` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 Art“ | Hochpass (normiert 0,4286) |
| Parameter „Band 1 Frequenz“ | 100 Hz (normiert 0,2876) |
| Parameter „Band 1 Q“ | 1,00 (normiert 0,5000) |
| Parameter „Band 1 Flanke“ | 48 dB/Okt (normiert 0,7143) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −111,10 dB | −54,5° |
| 50 Hz | 49,80 Hz | −47,29 dB | −142,6° |
| 100 Hz | 100,7 Hz | +0,24 dB | −4,0° |
| 200 Hz | 198,9 Hz | +1,17 dB | +144,2° |
| 500 Hz | 500,6 Hz | +0,21 dB | +54,3° |
| 1000 Hz | 1001,2 Hz | +0,05 dB | +26,9° |
| 2000 Hz | 2002,8 Hz | +0,01 dB | +13,4° |
| 5000 Hz | 4974,2 Hz | 0,00 dB | +5,2° |
| 10000 Hz | 9948,5 Hz | 0,00 dB | +2,3° |
| 20000 Hz | 19897 Hz | 0,00 dB | +0,5° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +2,27 dB bei 119,8 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −111,10 dB bei 20,14 Hz |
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
