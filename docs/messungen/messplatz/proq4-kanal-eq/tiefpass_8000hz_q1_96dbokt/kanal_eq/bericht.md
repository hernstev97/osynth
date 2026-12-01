# OSYNTH Kanal-EQ: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `tiefpass_8000hz_q1_96dbokt_kanal_eq` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 Art“ | Tiefpass (normiert 0,5714) |
| Parameter „Band 1 Frequenz“ | 8,00 kHz (normiert 0,8349) |
| Parameter „Band 1 Q“ | 1,00 (normiert 0,5000) |
| Parameter „Band 1 Flanke“ | 96 dB/Okt (normiert 1,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | 0,00 dB | −0,6° |
| 50 Hz | 49,80 Hz | 0,00 dB | −1,5° |
| 100 Hz | 100,7 Hz | 0,00 dB | −3,1° |
| 200 Hz | 198,9 Hz | 0,00 dB | −6,1° |
| 500 Hz | 500,6 Hz | +0,02 dB | −15,5° |
| 1000 Hz | 1001,2 Hz | +0,09 dB | −31,1° |
| 2000 Hz | 2002,8 Hz | +0,34 dB | −63,3° |
| 5000 Hz | 4974,2 Hz | +1,66 dB | −178,0° |
| 10000 Hz | 9948,5 Hz | −27,95 dB | −168,1° |
| 20000 Hz | 19897 Hz | −125,69 dB | +51,4° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +2,57 dB bei 7137,1 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −125,69 dB bei 19897 Hz |
| Latenz gemeldet | 0 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 6 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · OSYNTH Kanal-EQ](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · OSYNTH Kanal-EQ](phase.svg)

![Gruppenlaufzeit · OSYNTH Kanal-EQ](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · OSYNTH Kanal-EQ](impulsantwort.svg)
