# Pro-L 2: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `prol2-dc-an` |
| Kandidat | Pro-L 2 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3` |
| Parameter „Style“ | Transparent (normiert 0,0000) |
| Parameter „Filter DC Offset“ | On (normiert 1,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 731 Samples (15,2 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 48000 Samples (1,00 s) |

## Warnungen

- Die Impulsantwort ist im Messfenster nicht abgeklungen: In den letzten 10 % stecken noch −114,5 dB der Energie (Grenze −140 dB). Die Kurve kann deshalb falsch sein; ein längeres Fenster hilft.

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 19,78 Hz | −0,02 dB | +4,3° |
| 50 Hz | 49,80 Hz | 0,00 dB | +1,7° |
| 100 Hz | 99,61 Hz | 0,00 dB | +0,9° |
| 200 Hz | 201,4 Hz | 0,00 dB | +0,4° |
| 500 Hz | 501,0 Hz | 0,00 dB | +0,2° |
| 1000 Hz | 1001,2 Hz | 0,00 dB | +0,1° |
| 2000 Hz | 2002,4 Hz | 0,00 dB | 0,0° |
| 5000 Hz | 4974,6 Hz | 0,00 dB | 0,0° |
| 10000 Hz | 9948,5 Hz | 0,00 dB | 0,0° |
| 20000 Hz | 19897 Hz | 0,00 dB | 0,0° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 19897 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −0,02 dB bei 20,51 Hz |
| Latenz gemeldet | 731 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 731 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | −114,5 dB |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 482 (FFT-Länge 65536, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-L 2](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-L 2](phase.svg)

![Gruppenlaufzeit · Pro-L 2](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-L 2](impulsantwort.svg)
