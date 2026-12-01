# Pro-Q 4: Zeitverhalten

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `proq4-dyn-sprung-langsam` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Gain“ | 0.00 dB (normiert 0,5000) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Dynamic Range“ | -9.00 dB (normiert 0,3500) |
| Parameter „Band 1 Dynamics Enabled“ | Dynamics Enabled (normiert 1,0000) |
| Parameter „Band 1 Dynamics Auto“ | Dynamics Auto (normiert 0,0000) |
| Parameter „Band 1 Threshold“ | -20.0 dB (normiert 0,6667) |
| Parameter „Band 1 Attack“ | 90.0% (normiert 0,9000) |
| Parameter „Band 1 Release“ | 90.0% (normiert 0,9000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Sinus 1000,0 Hz in 3 Abschnitten mit festem Pegel |

## Warnungen

- Nicht eingeschwungen oder Phase gedreht: Am Ende der Abschnitte schwankt die punktweise Verstärkung noch um 0,409 dB (Grenze 0,01 dB). Die Zeiten stammen deshalb aus dem Träger-Verlauf, der über eine Periode des Testtons mittelt.

## Kennzahlen

| Sprung | Zeitpunkt | Pegel am Eingang | Verstärkung vorher | nachher | t63 | t10–90 | tau | Überschwingen |
|---:|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | 0,200 s | −36,0 → −6,0 dBFS | 0,00 dB | −9,00 dB | 25,8 ms | 56,6 ms | 25,7 ms | 0,00 dB |
| 2 | 1,000 s | −6,0 → −36,0 dBFS | −9,00 dB | −1,87 dB | 143 µs | 181 µs | – | 8,62 dB |

t63: Zeit, bis 63 % der Änderung erreicht sind. t10–90: Zeit von 10 % bis 90 %. tau: Zeitkonstante einer angepassten Exponentialkurve.

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Verlauf für die Zeiten | Träger (über eine Periode gemittelt) |
| Schwankung am Ende der Abschnitte | 0,409 dB |
| Unterschied links/rechts | digital null |

## Bilder

![Verstärkung über der Zeit · Pro-Q 4](verlauf.svg)

![Sprung 1 (−36,0 → −6,0 dBFS) · Pro-Q 4](sprung_01.svg)

![Sprung 2 (−6,0 → −36,0 dBFS) · Pro-Q 4](sprung_02.svg)
