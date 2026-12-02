# OSYNTH Clipper: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `clipper-neutral-2x` |
| Kandidat | OSYNTH Clipper |
| Geöffnet als | `eigen:clipper` |
| Parameter „Überabtastung“ | 2× (normiert 0,2000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 153 Samples (3,19 ms) |
| Testsignal | Impuls der Höhe 0,250, Fenster 48000 Samples (1,00 s) |

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 19,78 Hz | 0,00 dB | 0,0° |
| 50 Hz | 49,80 Hz | 0,00 dB | 0,0° |
| 100 Hz | 99,61 Hz | 0,00 dB | 0,0° |
| 200 Hz | 201,4 Hz | 0,00 dB | 0,0° |
| 500 Hz | 501,0 Hz | 0,00 dB | −0,1° |
| 1000 Hz | 1001,2 Hz | 0,00 dB | −0,2° |
| 2000 Hz | 2002,4 Hz | 0,00 dB | −0,4° |
| 5000 Hz | 4974,6 Hz | 0,00 dB | −1,0° |
| 10000 Hz | 9948,5 Hz | −0,01 dB | −2,1° |
| 20000 Hz | 19897 Hz | −0,03 dB | −4,8° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | 0,00 dB bei 20,51 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −0,03 dB bei 19897 Hz |
| Latenz gemeldet | 153 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 153 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | digital null |
| Unterschied links/rechts | digital null |
| Größte Abweichung des Betrags von 0 dB (20 Hz bis 20 kHz) | 0,031 dB bei 19897 Hz |
| Größte Abweichung der Phase von der reinen Verzögerung (gemeldete Latenz) | 4,839° bei 19897 Hz |
| Frequenzpunkte | 482 (FFT-Länge 65536, Abtastrate 48000 Hz) |

## Bilder

![Betrag · OSYNTH Clipper](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · OSYNTH Clipper](phase.svg)

![Gruppenlaufzeit · OSYNTH Clipper](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · OSYNTH Clipper](impulsantwort.svg)
