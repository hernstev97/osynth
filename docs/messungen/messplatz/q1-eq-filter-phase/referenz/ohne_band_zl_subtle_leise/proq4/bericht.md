# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `ohne_band_zl_subtle_leise_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Character“ | Subtle (normiert 0,5000) |
| Geladener Zustand | SHA-256 `31548d1111015ef02a768e5668f3538988786b967f243cf0309d99c68066edab` |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 3 Samples (62 µs) |
| Testsignal | Impuls der Höhe 0,010, Fenster 96000 Samples (2,00 s) |

## Warnungen

- Linker und rechter Kanal sind verschieden: Der größte Unterschied der Antworten liegt bei −95,3 dBFS. Ausgewertet ist nur der linke Kanal.

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | +0,02 dB | −0,2° |
| 50 Hz | 49,80 Hz | +0,04 dB | +0,1° |
| 100 Hz | 100,7 Hz | −0,06 dB | 0,0° |
| 200 Hz | 198,9 Hz | +0,10 dB | +0,3° |
| 500 Hz | 500,6 Hz | +0,32 dB | +0,4° |
| 1000 Hz | 1001,2 Hz | +0,02 dB | +0,5° |
| 2000 Hz | 2002,8 Hz | −0,12 dB | −0,9° |
| 5000 Hz | 4974,2 Hz | −0,11 dB | −0,8° |
| 10000 Hz | 9948,5 Hz | −0,18 dB | −13,8° |
| 20000 Hz | 19897 Hz | +0,06 dB | +172,4° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +0,40 dB bei 1917,8 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | −0,47 dB bei 182,4 Hz |
| Latenz gemeldet | 3 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 4 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | −158,9 dB |
| Unterschied links/rechts | −95,3 dBFS |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-Q 4](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-Q 4](phase.svg)

![Gruppenlaufzeit · Pro-Q 4](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-Q 4](impulsantwort.svg)
