# OSYNTH Limiter: Kennlinie

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `kennlinie-laut` |
| Kandidat | OSYNTH Limiter |
| Geöffnet als | `eigen:limiter` |
| Parameter „Verstärkung“ | 12,0 dB (normiert 0,4000) |
| Parameter „Deckel“ | −1,0 dB (normiert 0,9167) |
| Parameter „Stil“ | Laut (normiert 0,7500) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 240 Samples (5,00 ms) |
| Testsignal | Sinus 1000,0 Hz in 16 Pegelstufen |

## Warnungen

- Nicht eingeschwungen: Bei 5 von 16 Pegeln ändert sich der Ausgangspegel im Messfenster noch um mehr als 0,01 dB (am stärksten bei −6,0 dBFS am Eingang: −0,014 dB). Diese Punkte der Kennlinie sind ungenau; längeres Einschwingen hilft.

## Kennzahlen

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Schwelle | −11,40 dBFS |
| Ratio | 1000,00 : 1 |
| Knie | 4,25 dB |
| Aufholung | +10,98 dB |
| Rest der Anpassung | 0,018 dB im Mittel (RMS), höchstens 0,059 dB |
| Unterschied links/rechts | digital null |

Das Modell eines Abwärtskompressors (Schwelle, Ratio, Knie, Aufholung) passt zur gemessenen Kennlinie.

| Eingang | Ausgang | Verstärkung | Drift im Messfenster |
|---:|---:|---:|---:|
| −30,0 dBFS | −19,0 dBFS | +10,98 dB | 0 dB |
| −28,0 dBFS | −17,0 dBFS | +10,98 dB | 0 dB |
| −26,0 dBFS | −15,0 dBFS | +10,98 dB | 0 dB |
| −24,0 dBFS | −13,0 dBFS | +10,98 dB | 0 dB |
| −22,0 dBFS | −11,0 dBFS | +10,98 dB | 0 dB |
| −20,0 dBFS | −9,0 dBFS | +10,98 dB | 0 dB |
| −18,0 dBFS | −7,0 dBFS | +10,98 dB | 0 dB |
| −16,0 dBFS | −5,0 dBFS | +10,98 dB | 0 dB |
| −14,0 dBFS | −3,0 dBFS | +10,96 dB | 0 dB |
| −12,0 dBFS | −1,3 dBFS | +10,67 dB | −0,005 dB |
| −10,0 dBFS | −0,4 dBFS | +9,58 dB | −0,014 dB |
| −8,0 dBFS | −0,4 dBFS | +7,58 dB | −0,014 dB |
| −6,0 dBFS | −0,4 dBFS | +5,58 dB | −0,014 dB |
| −4,0 dBFS | −0,4 dBFS | +3,58 dB | −0,014 dB |
| −2,0 dBFS | −0,4 dBFS | +1,58 dB | −0,014 dB |
| 0,0 dBFS | −0,4 dBFS | −0,42 dB | 2,2·10⁻⁷ dB |

## Bilder

![Kennlinie · OSYNTH Limiter](kennlinie.svg)

![Verstärkung über dem Eingangspegel · OSYNTH Limiter](verstaerkung.svg)
