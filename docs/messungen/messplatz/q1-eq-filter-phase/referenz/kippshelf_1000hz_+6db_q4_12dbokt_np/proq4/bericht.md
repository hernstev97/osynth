# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `kippshelf_1000hz_+6db_q4_12dbokt_np_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Tilt Shelf (normiert 0,7778) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 4.000 (normiert 0,6879) |
| Parameter „Band 1 Gain“ | +6.00 dB (normiert 0,6000) |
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
| 20 Hz | 20,14 Hz | −6,00 dB | +0,6° |
| 50 Hz | 49,80 Hz | −6,02 dB | +1,5° |
| 100 Hz | 100,7 Hz | −6,10 dB | +3,1° |
| 200 Hz | 198,9 Hz | −6,37 dB | +6,6° |
| 500 Hz | 500,6 Hz | −8,03 dB | +29,6° |
| 1000 Hz | 1001,2 Hz | +0,03 dB | +87,4° |
| 2000 Hz | 2002,8 Hz | +8,02 dB | +29,4° |
| 5000 Hz | 4974,2 Hz | +6,38 dB | +6,7° |
| 10000 Hz | 9948,5 Hz | +6,10 dB | +3,1° |
| 20000 Hz | 19897 Hz | +6,02 dB | +1,5° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +8,20 dB bei 1758,5 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −8,19 dB bei 570,2 Hz |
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
