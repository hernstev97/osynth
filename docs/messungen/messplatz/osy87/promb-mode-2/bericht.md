# Pro-MB: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `promb-mode-2` |
| Kandidat | Pro-MB |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-MB.vst3` |
| Parameter „Processing Mode“ | Minimum Phase (normiert 1,0000) |
| Parameter „Band 1 State“ | Enabled (normiert 0,5000) |
| Parameter „Band 1 Low Crossover“ | 200.00 Hz (normiert 0,2746) |
| Parameter „Band 1 High Crossover“ | 2000.0 Hz (normiert 0,6080) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 960 Samples (20,0 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 24000 Samples (500,0 ms) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,51 Hz | 0,00 dB | −18,3° |
| 50 Hz | 49,80 Hz | 0,00 dB | −45,2° |
| 100 Hz | 99,61 Hz | 0,00 dB | −94,3° |
| 200 Hz | 199,2 Hz | 0,00 dB | +164,5° |
| 500 Hz | 501,0 Hz | 0,00 dB | +26,6° |
| 1000 Hz | 1002,0 Hz | 0,00 dB | −53,7° |
| 2000 Hz | 2002,4 Hz | 0,00 dB | −164,1° |
| 5000 Hz | 4974,6 Hz | 0,00 dB | +72,4° |
| 10000 Hz | 9949,2 Hz | 0,00 dB | +31,1° |
| 20000 Hz | 19897 Hz | 0,00 dB | +6,5° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 145,0 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 334,0 Hz |
| Latenz gemeldet | 960 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 960 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 441 (FFT-Länge 32768, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-MB](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-MB](phase.svg)

![Gruppenlaufzeit · Pro-MB](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-MB](impulsantwort.svg)
