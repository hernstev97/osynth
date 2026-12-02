# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `hochpass_1000hz_q4_48dbokt_np_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Low Cut (normiert 0,2222) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 4.000 (normiert 0,6879) |
| Parameter „Band 1 Slope“ | 48 dB/oct (normiert 0,7000) |
| Parameter „Processing Mode“ | Natural Phase (normiert 0,5000) |
| Geladener Zustand | SHA-256 `31548d1111015ef02a768e5668f3538988786b967f243cf0309d99c68066edab` |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 320 Samples (6,67 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −148,92 dB | +3,4° |
| 50 Hz | 49,80 Hz | −148,14 dB | +3,8° |
| 100 Hz | 100,7 Hz | −146,31 dB | −8,2° |
| 200 Hz | 198,9 Hz | −112,14 dB | −54,5° |
| 500 Hz | 500,6 Hz | −47,81 dB | −141,0° |
| 1000 Hz | 1001,2 Hz | +9,07 dB | −1,8° |
| 2000 Hz | 2002,8 Hz | +0,26 dB | +140,6° |
| 5000 Hz | 4974,2 Hz | +0,03 dB | +55,8° |
| 10000 Hz | 9948,5 Hz | +0,01 dB | +27,9° |
| 20000 Hz | 19897 Hz | 0,00 dB | +13,9° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +9,14 dB bei 1015,9 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −148,92 dB bei 20,14 Hz |
| Latenz gemeldet | 320 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 320 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-Q 4](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-Q 4](phase.svg)

![Gruppenlaufzeit · Pro-Q 4](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-Q 4](impulsantwort.svg)
