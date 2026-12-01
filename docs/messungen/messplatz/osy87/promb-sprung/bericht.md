# Pro-MB: Zeitverhalten

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `promb-sprung` |
| Kandidat | Pro-MB |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-MB.vst3` |
| Parameter „Band 1 State“ | Enabled (normiert 0,5000) |
| Parameter „Band 1 Low Crossover“ | 200.00 Hz (normiert 0,2746) |
| Parameter „Band 1 High Crossover“ | 2000.0 Hz (normiert 0,6080) |
| Parameter „Band 1 Threshold“ | -18.00 dB (normiert 0,7000) |
| Parameter „Band 1 Range“ | -12.00 dB (normiert 0,3000) |
| Parameter „Band 1 Ratio“ | 4.00:1 (normiert 0,6000) |
| Parameter „Band 1 Knee“ | 0.00 dB (normiert 0,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 960 Samples (20,0 ms) |
| Testsignal | Sinus 1000,0 Hz in 3 Abschnitten mit festem Pegel |

## Warnungen

- Nicht eingeschwungen oder Phase gedreht: Am Ende der Abschnitte schwankt die punktweise Verstärkung noch um 24,021 dB (Grenze 0,01 dB). Die Zeiten stammen deshalb aus dem Träger-Verlauf, der über eine Periode des Testtons mittelt.

## Kennzahlen

| Sprung | Zeitpunkt | Pegel am Eingang | Verstärkung vorher | nachher | t63 | t10–90 | tau | Überschwingen |
|---:|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | 0,200 s | −36,0 → −6,0 dBFS | −0,42 dB | −7,53 dB | 423 µs | 745 µs | 189 µs | 0,34 dB |
| 2 | 0,800 s | −6,0 → −36,0 dBFS | −7,53 dB | −0,01 dB | 168,9 ms | 326,4 ms | 134,0 ms | 0,00 dB |

t63: Zeit, bis 63 % der Änderung erreicht sind. t10–90: Zeit von 10 % bis 90 %. tau: Zeitkonstante einer angepassten Exponentialkurve.

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Verlauf für die Zeiten | Träger (über eine Periode gemittelt) |
| Schwankung am Ende der Abschnitte | 24,021 dB |
| Unterschied links/rechts | digital null |

## Bilder

![Verstärkung über der Zeit · Pro-MB](verlauf.svg)

![Sprung 1 (−36,0 → −6,0 dBFS) · Pro-MB](sprung_01.svg)

![Sprung 2 (−6,0 → −36,0 dBFS) · Pro-MB](sprung_02.svg)
