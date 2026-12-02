# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `glocke_1000hz_+12db_q0p25_12dbokt_zl_autogain_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Bell (normiert 0,0000) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 0.250 (normiert 0,3121) |
| Parameter „Band 1 Gain“ | +12.00 dB (normiert 0,7000) |
| Parameter „Band 1 Slope“ | 12 dB/oct (normiert 0,2000) |
| Parameter „Auto Gain“ | On (normiert 1,0000) |
| Geladener Zustand | SHA-256 `31548d1111015ef02a768e5668f3538988786b967f243cf0309d99c68066edab` |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −7,79 dB | +9,6° |
| 50 Hz | 49,80 Hz | −6,88 dB | +21,4° |
| 100 Hz | 100,7 Hz | −4,68 dB | +32,9° |
| 200 Hz | 198,9 Hz | −1,17 dB | +36,5° |
| 500 Hz | 500,6 Hz | +3,02 dB | +20,5° |
| 1000 Hz | 1001,2 Hz | +4,01 dB | +0,4° |
| 2000 Hz | 2002,8 Hz | +3,01 dB | −19,4° |
| 5000 Hz | 4974,2 Hz | −1,16 dB | −34,0° |
| 10000 Hz | 9948,5 Hz | −4,82 dB | −27,2° |
| 20000 Hz | 19897 Hz | −6,88 dB | −7,3° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +4,01 dB bei 1001,2 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −7,79 dB bei 20,14 Hz |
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
