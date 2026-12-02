# Pro-Q 4: Frequenzgang

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `ohne_band_zl_warm_leise_proq4` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Character“ | Warm (normiert 1,0000) |
| Geladener Zustand | SHA-256 `31548d1111015ef02a768e5668f3538988786b967f243cf0309d99c68066edab` |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 3 Samples (62 µs) |
| Testsignal | Impuls der Höhe 0,010, Fenster 96000 Samples (2,00 s) |

## Warnungen

- Linker und rechter Kanal sind verschieden: Der größte Unterschied der Antworten liegt bei −94,5 dBFS. Ausgewertet ist nur der linke Kanal.

## Kennzahlen

| Frequenz | Messpunkt | Betrag | Phase |
|---:|---:|---:|---:|
| 20 Hz | 20,14 Hz | +0,28 dB | +13,6° |
| 50 Hz | 49,80 Hz | +0,62 dB | +6,1° |
| 100 Hz | 100,7 Hz | +0,46 dB | +2,0° |
| 200 Hz | 198,9 Hz | +0,55 dB | +1,8° |
| 500 Hz | 500,6 Hz | +0,59 dB | +1,4° |
| 1000 Hz | 1001,2 Hz | +0,62 dB | +0,9° |
| 2000 Hz | 2002,8 Hz | +0,56 dB | −0,3° |
| 5000 Hz | 4974,2 Hz | +0,44 dB | −2,3° |
| 10000 Hz | 9948,5 Hz | +0,67 dB | −12,9° |
| 20000 Hz | 19897 Hz | +0,33 dB | +172,9° |

Die Phase gilt nach Abzug der gemeldeten Latenz.

| Kennzahl | Wert |
|---|---|
| Größter Betrag (20 Hz bis 20 kHz) | +0,89 dB bei 668,3 Hz |
| Kleinster Betrag (20 Hz bis 20 kHz) | 0,18 dB bei 2121,8 Hz |
| Latenz gemeldet | 3 Samples |
| Latenz gemessen (Spitze der Impulsantwort) | 4 Samples |
| Abklingen (Energie in den letzten 10 % des Fensters) | −158,9 dB |
| Unterschied links/rechts | −94,5 dBFS |
| Frequenzpunkte | 517 (FFT-Länge 131072, Abtastrate 48000 Hz) |

## Bilder

![Betrag · Pro-Q 4](betrag.svg)

![Phase (nach Abzug der gemeldeten Latenz) · Pro-Q 4](phase.svg)

![Gruppenlaufzeit · Pro-Q 4](gruppenlaufzeit.svg)

![Impulsantwort (Anfang) · Pro-Q 4](impulsantwort.svg)
