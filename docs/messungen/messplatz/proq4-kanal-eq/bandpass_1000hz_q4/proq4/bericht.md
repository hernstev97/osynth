# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `bandpass_1000hz_q4_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Band Pass (normiert 0,6667) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 4.000 (normiert 0,6879) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −42,95 dB | +89,6° |
| 50 Hz | 49,80 Hz | −35,07 dB | +89,1° |
| 100 Hz | 100,7 Hz | −28,89 dB | +88,2° |
| 200 Hz | 198,9 Hz | −22,73 dB | +86,4° |
| 500 Hz | 500,6 Hz | −12,77 dB | +78,1° |
| 1000 Hz | 1001,2 Hz | 0,00 dB | +2,4° |
| 2000 Hz | 2002,8 Hz | −12,81 dB | −71,2° |
| 5000 Hz | 4974,2 Hz | −22,68 dB | −71,7° |
| 10000 Hz | 9948,5 Hz | −29,04 dB | −58,5° |
| 20000 Hz | 19897 Hz | −34,65 dB | −19,8° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 1001,2 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −42,95 dB bei 20,14 Hz |
| Latenz gemeldet | 0 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 1 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-Q 4](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-Q 4](phase.svg)

![Gruppenlaufzeit · Pro-Q 4](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-Q 4](impulsantwort.svg)
