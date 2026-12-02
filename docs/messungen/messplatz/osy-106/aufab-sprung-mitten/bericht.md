# OSYNTH Überdreht: Zeitverhalten

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `aufab-sprung-mitten` |
| Kandidat | OSYNTH Überdreht |
| Geöffnet als | `eigen:auf-ab` |
| Parameter „Tiefe“ | 100 % (normiert 1,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Sinus 500,0 Hz in 3 Abschnitten mit festem Pegel |

## Warnungen

- Nicht eingeschwungen oder Phase gedreht: Am Ende der Abschnitte schwankt die punktweise Verstärkung noch um 4,299 dB (Grenze 0,01 dB). Die Zeiten stammen deshalb aus dem Träger-Verlauf, der über eine Periode des Testtons mittelt.

## Kennzahlen

| Sprung | Zeitpunkt | Pegel am Eingang | Verstärkung vorher | nachher | t63 | t10–90 | tau | Überschwingen |
|---:|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | 1,000 s | −36,0 → −6,0 dBFS | +7,75 dB | −14,90 dB | 3,91 ms | 5,64 ms | 3,46 ms | 0,88 dB |
| 2 | 2,000 s | −6,0 → −36,0 dBFS | −14,90 dB | +7,75 dB | 518 µs | 656 µs | – | 10,74 dB |

t63: Zeit, bis 63 % der Änderung erreicht sind. t10–90: Zeit von 10 % bis 90 %. tau: Zeitkonstante einer angepassten Exponentialkurve.

| Kennzahl | Wert |
|---|---|
| Testton | 500,0 Hz |
| Verlauf für die Zeiten | Träger (über eine Periode gemittelt) |
| Schwankung am Ende der Abschnitte | 4,299 dB |
| Unterschied links/rechts | digital null |

## Bilder

![Verstärkung über der Zeit · OSYNTH Überdreht](verlauf.svg)

![Sprung 1 (−36,0 → −6,0 dBFS) · OSYNTH Überdreht](sprung_01.svg)

![Sprung 2 (−6,0 → −36,0 dBFS) · OSYNTH Überdreht](sprung_02.svg)
