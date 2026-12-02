# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `tiefpass_8000hz_q1_steilwand_np_96000_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | High Cut (normiert 0,4444) |
| Parameter „Band 1 Frequency“ | 8000.0 Hz (normiert 0,8349) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Slope“ | Brickwall (normiert 1,0000) |
| Parameter „Processing Mode“ | Natural Phase (normiert 0,5000) |
| Abtastrate | 96000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 320 Samples (3,33 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 192000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | 0,00 dB | −0,9° |
| 50 Hz | 49,80 Hz | 0,00 dB | −2,3° |
| 100 Hz | 100,7 Hz | 0,00 dB | −4,7° |
| 200 Hz | 198,9 Hz | 0,00 dB | −9,2° |
| 500 Hz | 500,6 Hz | +0,01 dB | −23,2° |
| 1000 Hz | 1001,2 Hz | +0,02 dB | −46,7° |
| 2000 Hz | 2002,8 Hz | +0,02 dB | −94,9° |
| 5000 Hz | 4974,2 Hz | 0,00 dB | +96,4° |
| 10000 Hz | 9948,5 Hz | −92,91 dB | +134,3° |
| 20000 Hz | 19897 Hz | −95,97 dB | −128,8° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +0,14 dB bei 8010,9 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −144,85 dB bei 17984 Hz |
| Latenz gemeldet | 320 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 335 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 565 (FFT-Länge 262144, Abtastrate 96000 Hz) |

## Bilder

![Betrag · Pro-Q 4](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-Q 4](phase.svg)

![Gruppenlaufzeit · Pro-Q 4](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-Q 4](impulsantwort.svg)
