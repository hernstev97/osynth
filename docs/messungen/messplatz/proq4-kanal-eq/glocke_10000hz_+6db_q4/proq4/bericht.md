# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `glocke_10000hz_+6db_q4_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Bell (normiert 0,0000) |
| Parameter „Band 1 Frequency“ | 10000 Hz (normiert 0,8628) |
| Parameter „Band 1 Q“ | 4.000 (normiert 0,6879) |
| Parameter „Band 1 Gain“ | +6.00 dB (normiert 0,6000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | 0,00 dB | 0,0° |
| 50 Hz | 49,80 Hz | 0,00 dB | +0,1° |
| 100 Hz | 100,7 Hz | 0,00 dB | +0,2° |
| 200 Hz | 198,9 Hz | 0,00 dB | +0,3° |
| 500 Hz | 500,6 Hz | 0,00 dB | +0,8° |
| 1000 Hz | 1001,2 Hz | +0,01 dB | +1,6° |
| 2000 Hz | 2002,8 Hz | +0,04 dB | +3,3° |
| 5000 Hz | 4974,2 Hz | +0,34 dB | +9,8° |
| 10000 Hz | 9948,5 Hz | +5,99 dB | +2,9° |
| 20000 Hz | 19897 Hz | +0,34 dB | −3,8° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +5,99 dB bei 9948,5 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 20,14 Hz |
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
