# OSYNTH Limiter: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `dc-an` |
| Kandidat | OSYNTH Limiter |
| Geöffnet als | `eigen:limiter` |
| Parameter „Verstärkung“ | 0,0 dB (normiert 0,0000) |
| Parameter „Deckel“ | 0,0 dB (normiert 1,0000) |
| Parameter „DC-Filter“ | An (normiert 1,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 240 Samples (5,00 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 96000 Samples (2,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | −0,02 dB | +4,1° |
| 50 Hz | 49,80 Hz | 0,00 dB | +1,7° |
| 100 Hz | 100,7 Hz | 0,00 dB | +0,8° |
| 200 Hz | 198,9 Hz | 0,00 dB | +0,4° |
| 500 Hz | 500,6 Hz | 0,00 dB | +0,2° |
| 1000 Hz | 1001,2 Hz | 0,00 dB | +0,1° |
| 2000 Hz | 2002,8 Hz | 0,00 dB | 0,0° |
| 5000 Hz | 4974,2 Hz | 0,00 dB | 0,0° |
| 10000 Hz | 9948,5 Hz | 0,00 dB | 0,0° |
| 20000 Hz | 19897 Hz | 0,00 dB | 0,0° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 19054 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −0,02 dB bei 20,14 Hz |
| Latenz gemeldet | 240 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 240 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | −183,7 dB |
| Unterschied links/rechts | digital null |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · OSYNTH Limiter](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · OSYNTH Limiter](phase.svg)

![Gruppenlaufzeit · OSYNTH Limiter](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · OSYNTH Limiter](impulsantwort.svg)
