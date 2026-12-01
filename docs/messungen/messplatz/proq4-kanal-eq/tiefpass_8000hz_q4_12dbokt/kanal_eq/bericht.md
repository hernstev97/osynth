# OSYNTH Kanal-EQ: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `tiefpass_8000hz_q4_12dbokt_kanal_eq` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 Art“ | Tiefpass (normiert 0,5714) |
| Parameter „Band 1 Frequenz“ | 8,00 kHz (normiert 0,8349) |
| Parameter „Band 1 Q“ | 4,00 (normiert 0,6879) |
| Parameter „Band 1 Flanke“ | 12 dB/Okt (normiert 0,1429) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | 0,00 dB | +0,1° |
| 50 Hz | 49,80 Hz | 0,00 dB | +0,2° |
| 100 Hz | 100,7 Hz | 0,00 dB | +0,4° |
| 200 Hz | 198,9 Hz | +0,01 dB | +0,7° |
| 500 Hz | 500,6 Hz | +0,03 dB | +1,8° |
| 1000 Hz | 1001,2 Hz | +0,13 dB | +3,6° |
| 2000 Hz | 2002,8 Hz | +0,54 dB | +7,0° |
| 5000 Hz | 4974,2 Hz | +3,97 dB | +12,9° |
| 10000 Hz | 9948,5 Hz | +4,03 dB | −94,9° |
| 20000 Hz | 19897 Hz | −14,36 dB | −47,9° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +12,11 dB bei 7896,2 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −14,36 dB bei 19897 Hz |
| Latenz gemeldet | 0 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 1 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · OSYNTH Kanal-EQ](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · OSYNTH Kanal-EQ](phase.svg)

![Gruppenlaufzeit · OSYNTH Kanal-EQ](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · OSYNTH Kanal-EQ](impulsantwort.svg)
