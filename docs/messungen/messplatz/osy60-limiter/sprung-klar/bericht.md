# OSYNTH Limiter: Zeitverhalten

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `sprung-klar` |
| Kandidat | OSYNTH Limiter |
| Geöffnet als | `eigen:limiter` |
| Parameter „Verstärkung“ | 12,0 dB (normiert 0,4000) |
| Parameter „Deckel“ | −1,0 dB (normiert 0,9167) |
| Parameter „Stil“ | Klar (normiert 0,0000) |
| Parameter „Release“ | 400 ms (normiert 0,8010) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 240 Samples (5,00 ms) |
| Testsignal | Sinus 1000,0 Hz in 3 Abschnitten mit festem Pegel |

## Warnungen

- Nicht eingeschwungen oder Phase gedreht: Am Ende der Abschnitte schwankt die punktweise Verstärkung noch um 9,403 dB (Grenze 0,01 dB). Die Zeiten stammen deshalb aus dem Träger-Verlauf, der über eine Periode des Testtons mittelt.

## Kennzahlen

| Sprung | Zeitpunkt | Pegel am Eingang | Verstärkung vorher | nachher | t63 | t10–90 | tau | Überschwingen |
|---:|---:|---|---:|---:|---:|---:|---:|---:|
| 1 | 0,300 s | −24,0 → −2,0 dBFS | +8,79 dB | +0,96 dB | 316 µs | 400 µs | – | 0,01 dB |
| 2 | 0,700 s | −2,0 → −24,0 dBFS | +0,96 dB | +9,77 dB | 374,4 ms | 833,2 ms | 420,1 ms | 0,00 dB |

t63: Zeit, bis 63 % der Änderung erreicht sind. t10–90: Zeit von 10 % bis 90 %. tau: Zeitkonstante einer angepassten Exponentialkurve.

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Verlauf für die Zeiten | Träger (über eine Periode gemittelt) |
| Schwankung am Ende der Abschnitte | 9,403 dB |
| Unterschied links/rechts | digital null |

## Bilder

![Verstärkung über der Zeit · OSYNTH Limiter](verlauf.svg)

![Sprung 1 (−24,0 → −2,0 dBFS) · OSYNTH Limiter](sprung_01.svg)

![Sprung 2 (−2,0 → −24,0 dBFS) · OSYNTH Limiter](sprung_02.svg)
