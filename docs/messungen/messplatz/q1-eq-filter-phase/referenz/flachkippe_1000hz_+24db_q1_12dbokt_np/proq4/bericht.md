# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `flachkippe_1000hz_+24db_q1_12dbokt_np_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Flat Tilt (normiert 0,8889) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Gain“ | +24.00 dB (normiert 0,9000) |
| Parameter „Band 1 Slope“ | 12 dB/oct (normiert 0,2000) |
| Parameter „Processing Mode“ | Natural Phase (normiert 0,5000) |
| Geladener Zustand | SHA-256 `31548d1111015ef02a768e5668f3538988786b967f243cf0309d99c68066edab` |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 320 Samples (6,67 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −26,95 dB | +63,9° |
| 50 Hz | 49,80 Hz | −20,75 dB | +68,9° |
| 100 Hz | 100,7 Hz | −15,88 dB | +70,0° |
| 200 Hz | 198,9 Hz | −11,22 dB | +71,0° |
| 500 Hz | 500,6 Hz | −4,76 dB | +71,1° |
| 1000 Hz | 1001,2 Hz | −0,03 dB | +71,2° |
| 2000 Hz | 2002,8 Hz | +4,84 dB | +71,0° |
| 5000 Hz | 4974,2 Hz | +11,07 dB | +69,8° |
| 10000 Hz | 9948,5 Hz | +15,91 dB | +68,2° |
| 20000 Hz | 19897 Hz | +20,63 dB | +64,1° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +20,63 dB bei 19897 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −26,95 dB bei 20,14 Hz |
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
