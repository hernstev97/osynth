# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `flachkippe_1000hz_+12db_q1_12dbokt_np_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Flat Tilt (normiert 0,8889) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Gain“ | +12.00 dB (normiert 0,7000) |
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
| 20 Hz | 20,14 Hz | −13,49 dB | +31,9° |
| 50 Hz | 49,80 Hz | −10,37 dB | +34,8° |
| 100 Hz | 100,7 Hz | −7,92 dB | +34,8° |
| 200 Hz | 198,9 Hz | −5,64 dB | +35,6° |
| 500 Hz | 500,6 Hz | −2,35 dB | +35,4° |
| 1000 Hz | 1001,2 Hz | −0,05 dB | +35,6° |
| 2000 Hz | 2002,8 Hz | +2,45 dB | +35,7° |
| 5000 Hz | 4974,2 Hz | +5,50 dB | +34,8° |
| 10000 Hz | 9948,5 Hz | +7,97 dB | +34,4° |
| 20000 Hz | 19897 Hz | +10,33 dB | +32,0° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +10,33 dB bei 19897 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −13,49 dB bei 20,14 Hz |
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
