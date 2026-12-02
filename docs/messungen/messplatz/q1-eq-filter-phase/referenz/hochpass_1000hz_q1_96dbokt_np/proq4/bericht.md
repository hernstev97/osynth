# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `hochpass_1000hz_q1_96dbokt_np_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Low Cut (normiert 0,2222) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Slope“ | 96 dB/oct (normiert 0,9000) |
| Parameter „Processing Mode“ | Natural Phase (normiert 0,5000) |
| Geladener Zustand | SHA-256 `31548d1111015ef02a768e5668f3538988786b967f243cf0309d99c68066edab` |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 320 Samples (6,67 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −150,96 dB | +177,8° |
| 50 Hz | 49,80 Hz | −151,07 dB | +174,6° |
| 100 Hz | 100,7 Hz | −151,45 dB | +169,4° |
| 200 Hz | 198,9 Hz | −153,25 dB | +163,2° |
| 500 Hz | 500,6 Hz | −96,16 dB | +57,9° |
| 1000 Hz | 1001,2 Hz | −2,92 dB | −2,4° |
| 2000 Hz | 2002,8 Hz | +0,01 dB | −60,7° |
| 5000 Hz | 4974,2 Hz | +0,02 dB | +113,9° |
| 10000 Hz | 9948,5 Hz | +0,02 dB | +50,3° |
| 20000 Hz | 19897 Hz | +0,02 dB | +10,5° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +0,02 dB bei 19897 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −154,46 dB bei 261,5 Hz |
| Latenz gemeldet | 320 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 321 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-Q 4](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-Q 4](phase.svg)

![Gruppenlaufzeit · Pro-Q 4](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-Q 4](impulsantwort.svg)
