# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `bandpass_1000hz_q1_6dbokt_np_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Shape“ | Band Pass (normiert 0,6667) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Slope“ | 6 dB/oct (normiert 0,1000) |
| Parameter „Processing Mode“ | Natural Phase (normiert 0,5000) |
| Geladener Zustand | SHA-256 `31548d1111015ef02a768e5668f3538988786b967f243cf0309d99c68066edab` |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 320 Samples (6,67 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Warnungen

- Die Impulsantwort ist im Messfenster nicht abgeklungen: In den letzten 10 % stecken noch −106,2 dB der Energie (Grenze −140 dB). Die Kurve kann deshalb falsch sein; ein längeres Fenster hilft.

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −17,23 dB | +44,5° |
| 50 Hz | 49,80 Hz | −13,41 dB | +43,6° |
| 100 Hz | 100,7 Hz | −10,24 dB | +42,7° |
| 200 Hz | 198,9 Hz | −7,27 dB | +39,6° |
| 500 Hz | 500,6 Hz | −2,60 dB | +30,0° |
| 1000 Hz | 1001,2 Hz | 0,00 dB | −0,1° |
| 2000 Hz | 2002,8 Hz | −2,62 dB | −30,1° |
| 5000 Hz | 4974,2 Hz | −7,22 dB | −39,5° |
| 10000 Hz | 9948,5 Hz | −10,25 dB | −42,7° |
| 20000 Hz | 19897 Hz | −13,37 dB | −43,6° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 1001,2 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −17,23 dB bei 20,14 Hz |
| Latenz gemeldet | 320 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 320 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | −106,2 dB |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-Q 4](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-Q 4](phase.svg)

![Gruppenlaufzeit · Pro-Q 4](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-Q 4](impulsantwort.svg)
