# OSYNTH Transient-Shaper: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `transient-neutral` |
| Kandidat | OSYNTH Transient-Shaper |
| Geöffnet als | `eigen:transient` |
| Gesetzte Parameter | keine |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 72 Samples (1,50 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 48000 Samples (1,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 19,78 Hz | 0,00 dB | 0,0° |
| 50 Hz | 49,80 Hz | 0,00 dB | 0,0° |
| 100 Hz | 99,61 Hz | 0,00 dB | 0,0° |
| 200 Hz | 201,4 Hz | 0,00 dB | 0,0° |
| 500 Hz | 501,0 Hz | 0,00 dB | 0,0° |
| 1000 Hz | 1001,2 Hz | 0,00 dB | 0,0° |
| 2000 Hz | 2002,4 Hz | 0,00 dB | 0,0° |
| 5000 Hz | 4974,6 Hz | 0,00 dB | 0,0° |
| 10000 Hz | 9948,5 Hz | 0,00 dB | 0,0° |
| 20000 Hz | 19897 Hz | 0,00 dB | 0,0° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 101,1 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 162,6 Hz |
| Latenz gemeldet | 72 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 72 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Größte Abweichung des Betrags von 0 dB (20 Hz bis 20 kHz) | 1,9·10⁻¹⁵ dB bei 162,6 Hz |
| Größte Abweichung der Phase von der reinen Verzögerung (gemeldete Latenz) | 5,7·10⁻¹⁴° bei 613,0 Hz |
| Frequenzpunkte | 482 (FFT-Länge 65536, Abtastrate 48000 Hz) |

## Bilder

![Betrag · OSYNTH Transient-Shaper](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · OSYNTH Transient-Shaper](phase.svg)

![Gruppenlaufzeit · OSYNTH Transient-Shaper](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · OSYNTH Transient-Shaper](impulsantwort.svg)
