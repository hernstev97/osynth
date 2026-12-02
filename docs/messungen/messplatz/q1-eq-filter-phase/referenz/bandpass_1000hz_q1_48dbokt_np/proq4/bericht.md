# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `bandpass_1000hz_q1_48dbokt_np_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Band Pass (normiert 0,6667) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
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
| 20 Hz | 20,14 Hz | −123,67 dB | −4,3° |
| 50 Hz | 49,80 Hz | −92,09 dB | −10,6° |
| 100 Hz | 100,7 Hz | −67,36 dB | −21,6° |
| 200 Hz | 198,9 Hz | −42,68 dB | −44,4° |
| 500 Hz | 500,6 Hz | −4,11 dB | −168,0° |
| 1000 Hz | 1001,2 Hz | 0,00 dB | −0,3° |
| 2000 Hz | 2002,8 Hz | −4,20 dB | +167,1° |
| 5000 Hz | 4974,2 Hz | −42,26 dB | +44,9° |
| 10000 Hz | 9948,5 Hz | −67,43 dB | +21,6° |
| 20000 Hz | 19897 Hz | −91,78 dB | +10,7° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 918,1 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −123,67 dB bei 20,14 Hz |
| Latenz gemeldet | 320 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 344 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-Q 4](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-Q 4](phase.svg)

![Gruppenlaufzeit · Pro-Q 4](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-Q 4](impulsantwort.svg)
