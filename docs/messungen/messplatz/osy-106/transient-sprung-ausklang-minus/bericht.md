# OSYNTH Transient-Shaper: Zeitverhalten

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `transient-sprung-ausklang-minus` |
| Kandidat | OSYNTH Transient-Shaper |
| Geöffnet als | `eigen:transient` |
| Parameter „Ausklang“ | −100 % (normiert 0,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 72 Samples (1,50 ms) |
| Testsignal | Sinus 1000,0 Hz in 3 Abschnitten mit festem Pegel |

## Warnungen

- Nicht eingeschwungen oder Phase gedreht: Am Ende der Abschnitte schwankt die punktweise Verstärkung noch um 1,248 dB (Grenze 0,01 dB). Die Zeiten stammen deshalb aus dem Träger-Verlauf, der über eine Periode des Testtons mittelt.
- Bei 1 von 2 Sprüngen ändert sich die Verstärkung um weniger als 0,1 dB. Dort gibt es keine Zeiten.

## Kennzahlen

| Sprung | Zeitpunkt | Pegel am Eingang | Verstärkung vorher | nachher | t63 | t10–90 | tau | Überschwingen |
|---:|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | 0,500 s | −40,0 → −6,0 dBFS | 0,00 dB | 0,00 dB | – | – | – | 0,17 dB |
| 2 | 1,000 s | −6,0 → −40,0 dBFS | 0,00 dB | −12,55 dB | 42,6 ms | 57,4 ms | 28,9 ms | 7,71 dB |

t63: Zeit, bis 63 % der Änderung erreicht sind. t10–90: Zeit von 10 % bis 90 %. tau: Zeitkonstante einer angepassten Exponentialkurve.

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Verlauf für die Zeiten | Träger (über eine Periode gemittelt) |
| Schwankung am Ende der Abschnitte | 1,248 dB |
| Unterschied links/rechts | digital null |

## Bilder

![Verstärkung über der Zeit · OSYNTH Transient-Shaper](verlauf.svg)

![Sprung 2 (−6,0 → −40,0 dBFS) · OSYNTH Transient-Shaper](sprung_02.svg)
