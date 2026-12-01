# OSYNTH Kanal-EQ: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `kerbe_1000hz_q4_kanal_eq` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 Art“ | Kerbe (normiert 0,7143) |
| Parameter „Band 1 Frequenz“ | 1,00 kHz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 4,00 (normiert 0,6879) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | 0,00 dB | −0,3° |
| 50 Hz | 49,80 Hz | 0,00 dB | −0,7° |
| 100 Hz | 100,7 Hz | 0,00 dB | −1,5° |
| 200 Hz | 198,9 Hz | −0,01 dB | −3,0° |
| 500 Hz | 500,6 Hz | −0,12 dB | −9,5° |
| 1000 Hz | 1001,2 Hz | −40,21 dB | +89,4° |
| 2000 Hz | 2002,8 Hz | −0,12 dB | +9,4° |
| 5000 Hz | 4974,2 Hz | −0,01 dB | +2,9° |
| 10000 Hz | 9948,5 Hz | 0,00 dB | +1,2° |
| 20000 Hz | 19897 Hz | 0,00 dB | +0,3° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 20,14 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −40,21 dB bei 1001,2 Hz |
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
