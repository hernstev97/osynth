# Pro-L 2: Zeitverhalten

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `prol2-sprung-safe_default` |
| Kandidat | Pro-L 2 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3` |
| Parameter „Style“ | Safe (normiert 1,0000) |
| Parameter „Lookahead“ | 0.180 ms (normiert 0,0360) |
| Parameter „Gain“ | +12.00 dB (normiert 0,4000) |
| Parameter „Output Level“ | -1.00 dBTP (normiert 0,9667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 2875 Samples (59,9 ms) |
| Testsignal | Sinus 1000,0 Hz in 3 Abschnitten mit festem Pegel |

## Warnungen

- Nicht eingeschwungen oder Phase gedreht: Am Ende der Abschnitte schwankt die punktweise Verstärkung noch um 9,108 dB (Grenze 0,01 dB). Die Zeiten stammen deshalb aus dem Träger-Verlauf, der über eine Periode des Testtons mittelt.

## Kennzahlen

| Sprung | Zeitpunkt | Pegel am Eingang | Verstärkung vorher | nachher | t63 | t10–90 | tau | Überschwingen |
|---:|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | 0,200 s | −24,0 → −2,0 dBFS | +2,98 dB | +0,96 dB | 316 µs | 400 µs | – | 0,00 dB |
| 2 | 0,700 s | −2,0 → −24,0 dBFS | +0,96 dB | +9,14 dB | 261,0 ms | 563,7 ms | 270,2 ms | 0,00 dB |

t63: Zeit, bis 63 % der Änderung erreicht sind. t10–90: Zeit von 10 % bis 90 %. tau: Zeitkonstante einer angepassten Exponentialkurve.

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Verlauf für die Zeiten | Träger (über eine Periode gemittelt) |
| Schwankung am Ende der Abschnitte | 9,108 dB |
| Unterschied links/rechts | digital null |

## Bilder

![Verstärkung über der Zeit · Pro-L 2](verlauf.svg)

![Sprung 1 (−24,0 → −2,0 dBFS) · Pro-L 2](sprung_01.svg)

![Sprung 2 (−2,0 → −24,0 dBFS) · Pro-L 2](sprung_02.svg)
