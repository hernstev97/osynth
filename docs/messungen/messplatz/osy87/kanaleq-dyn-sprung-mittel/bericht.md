# OSYNTH Kanal-EQ: Zeitverhalten

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `kanaleq-dyn-sprung-mittel` |
| Kandidat | OSYNTH Kanal-EQ |
| Geöffnet als | `eigen:kanal-eq` |
| Parameter „Band 1 angelegt“ | An (normiert 1,0000) |
| Parameter „Band 1 an“ | An (normiert 1,0000) |
| Parameter „Band 1 Frequenz“ | 1,00 kHz (normiert 0,5752) |
| Parameter „Band 1 Gain“ | 0,0 dB (normiert 0,5000) |
| Parameter „Band 1 Q“ | 1,00 (normiert 0,5000) |
| Parameter „Band 1 Dynamik“ | −9,0 dB (normiert 0,3500) |
| Parameter „Band 1 Schwelle“ | −20,0 dB (normiert 0,7500) |
| Parameter „Band 1 Schwelle automatisch“ | Aus (normiert 0,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Sinus 1000,0 Hz in 3 Abschnitten mit festem Pegel |

## Warnungen

- Nicht eingeschwungen oder Phase gedreht: Am Ende der Abschnitte schwankt die punktweise Verstärkung noch um 0,097 dB (Grenze 0,01 dB). Die Zeiten stammen deshalb aus dem Träger-Verlauf, der über eine Periode des Testtons mittelt.

## Kennzahlen

| Sprung | Zeitpunkt | Pegel am Eingang | Verstärkung vorher | nachher | t63 | t10–90 | tau | Überschwingen |
|---:|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | 0,200 s | −36,0 → −6,0 dBFS | 0,00 dB | −8,94 dB | 21,2 ms | 43,8 ms | 19,9 ms | 0,00 dB |
| 2 | 1,000 s | −6,0 → −36,0 dBFS | −8,94 dB | −0,01 dB | 144 µs | 182 µs | – | 10,68 dB |

t63: Zeit, bis 63 % der Änderung erreicht sind. t10–90: Zeit von 10 % bis 90 %. tau: Zeitkonstante einer angepassten Exponentialkurve.

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Verlauf für die Zeiten | Träger (über eine Periode gemittelt) |
| Schwankung am Ende der Abschnitte | 0,097 dB |
| Unterschied links/rechts | digital null |

## Bilder

![Verstärkung über der Zeit · OSYNTH Kanal-EQ](verlauf.svg)

![Sprung 1 (−36,0 → −6,0 dBFS) · OSYNTH Kanal-EQ](sprung_01.svg)

![Sprung 2 (−6,0 → −36,0 dBFS) · OSYNTH Kanal-EQ](sprung_02.svg)
