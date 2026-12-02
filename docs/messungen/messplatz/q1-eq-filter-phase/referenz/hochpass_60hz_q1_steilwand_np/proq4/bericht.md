# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `hochpass_60hz_q1_steilwand_np_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Low Cut (normiert 0,2222) |
| Parameter „Band 1 Frequency“ | 60.000 Hz (normiert 0,2238) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Slope“ | Brickwall (normiert 1,0000) |
| Parameter „Processing Mode“ | Natural Phase (normiert 0,5000) |
| Geladener Zustand | SHA-256 `31548d1111015ef02a768e5668f3538988786b967f243cf0309d99c68066edab` |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 320 Samples (6,67 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 192000 Samples (4,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 19,96 Hz | −90,23 dB | +138,5° |
| 50 Hz | 50,35 Hz | −96,10 dB | −147,8° |
| 100 Hz | 99,43 Hz | 0,00 dB | −106,5° |
| 200 Hz | 198,7 Hz | +0,01 dB | +115,5° |
| 500 Hz | 500,6 Hz | +0,02 dB | +44,7° |
| 1000 Hz | 1001,4 Hz | +0,01 dB | +22,2° |
| 2000 Hz | 2002,8 Hz | 0,00 dB | +11,1° |
| 5000 Hz | 4974,2 Hz | 0,00 dB | +4,5° |
| 10000 Hz | 9948,5 Hz | 0,00 dB | +2,2° |
| 20000 Hz | 19897 Hz | 0,00 dB | +1,1° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +0,02 dB bei 329,4 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −132,46 dB bei 26,73 Hz |
| Latenz gemeldet | 320 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 320 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | −210,0 dB |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 537 (FFT-Länge 262144, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-Q 4](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-Q 4](phase.svg)

![Gruppenlaufzeit · Pro-Q 4](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-Q 4](impulsantwort.svg)
