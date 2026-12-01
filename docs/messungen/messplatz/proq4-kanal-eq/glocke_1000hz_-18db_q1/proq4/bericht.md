# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `glocke_1000hz_-18db_q1_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Bell (normiert 0,0000) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Gain“ | -18.00 dB (normiert 0,2000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −0,03 dB | −4,0° |
| 50 Hz | 49,80 Hz | −0,17 dB | −9,8° |
| 100 Hz | 100,7 Hz | −0,65 dB | −19,2° |
| 200 Hz | 198,9 Hz | −2,21 dB | −33,6° |
| 500 Hz | 500,6 Hz | −8,62 dB | −51,0° |
| 1000 Hz | 1001,2 Hz | −18,00 dB | 0,0° |
| 2000 Hz | 2002,8 Hz | −8,58 dB | +50,4° |
| 5000 Hz | 4974,2 Hz | −2,22 dB | +32,6° |
| 10000 Hz | 9948,5 Hz | −0,61 dB | +16,3° |
| 20000 Hz | 19897 Hz | −0,17 dB | +3,5° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | −0,03 dB bei 20,14 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −18,00 dB bei 1001,2 Hz |
| Latenz gemeldet | 0 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 0 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-Q 4](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-Q 4](phase.svg)

![Gruppenlaufzeit · Pro-Q 4](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-Q 4](impulsantwort.svg)
