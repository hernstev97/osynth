# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `hochpass_100hz_q1_24dbokt_naturalphase_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Low Cut (normiert 0,2222) |
| Parameter „Band 1 Frequency“ | 100.00 Hz (normiert 0,2876) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Slope“ | 24 dB/oct (normiert 0,4000) |
| Parameter „Processing Mode“ | Natural Phase (normiert 0,5000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 320 Samples (6,67 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −55,67 dB | −30,3° |
| 50 Hz | 49,80 Hz | −24,23 dB | −77,6° |
| 100 Hz | 100,7 Hz | −2,89 dB | +178,5° |
| 200 Hz | 198,9 Hz | −0,02 dB | +78,5° |
| 500 Hz | 500,6 Hz | 0,00 dB | +30,1° |
| 1000 Hz | 1001,2 Hz | 0,00 dB | +15,0° |
| 2000 Hz | 2002,8 Hz | 0,00 dB | +7,5° |
| 5000 Hz | 4974,2 Hz | 0,00 dB | +3,0° |
| 10000 Hz | 9948,5 Hz | 0,00 dB | +1,5° |
| 20000 Hz | 19897 Hz | 0,00 dB | +0,8° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 5830,4 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −55,67 dB bei 20,14 Hz |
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
