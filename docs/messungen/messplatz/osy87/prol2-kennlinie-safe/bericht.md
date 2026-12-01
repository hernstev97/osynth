# Pro-L 2: Kennlinie

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `prol2-kennlinie-safe` |
| Kandidat | Pro-L 2 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3` |
| Parameter „Style“ | Safe (normiert 1,0000) |
| Parameter „Gain“ | +12.00 dB (normiert 0,4000) |
| Parameter „Output Level“ | -1.00 dBTP (normiert 0,9667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 2875 Samples (59,9 ms) |
| Testsignal | Sinus 1000,0 Hz in 16 Pegelstufen |

## Warnungen

- Nicht eingeschwungen: Bei 6 von 16 Pegeln ändert sich der Ausgangspegel im Messfenster noch um mehr als 0,01 dB (am stärksten bei −12,0 dBFS am Eingang: −0,275 dB). Diese Punkte der Kennlinie sind ungenau; längeres Einschwingen hilft.

## Kennzahlen

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Schwelle | −12,18 dBFS |
| Ratio | 136,31 : 1 |
| Knie | 0,00 dB |
| Aufholung | +11,00 dB |
| Rest der Anpassung | 0,020 dB im Mittel (RMS), höchstens 0,059 dB |
| Unterschied links/rechts | digital null |

Das Modell eines Abwärtskompressors (Schwelle, Ratio, Knie, Aufholung) passt zur gemessenen Kennlinie.

| Eingang | Ausgang | Verstärkung | Drift im Messfenster |
|---:|---:|---:|---:|
| −30,0 dBFS | −19,0 dBFS | +11,00 dB | 0 dB |
| −28,0 dBFS | −17,0 dBFS | +11,00 dB | 0 dB |
| −26,0 dBFS | −15,0 dBFS | +11,00 dB | 0 dB |
| −24,0 dBFS | −13,0 dBFS | +11,00 dB | 0 dB |
| −22,0 dBFS | −11,0 dBFS | +11,00 dB | 0 dB |
| −20,0 dBFS | −9,0 dBFS | +11,00 dB | 0 dB |
| −18,0 dBFS | −7,0 dBFS | +11,00 dB | 0 dB |
| −16,0 dBFS | −5,0 dBFS | +11,00 dB | 0 dB |
| −14,0 dBFS | −3,0 dBFS | +11,00 dB | −0,005 dB |
| −12,0 dBFS | −1,2 dBFS | +10,83 dB | −0,275 dB |
| −10,0 dBFS | −1,2 dBFS | +8,85 dB | −0,236 dB |
| −8,0 dBFS | −1,2 dBFS | +6,85 dB | −0,234 dB |
| −6,0 dBFS | −1,2 dBFS | +4,85 dB | −0,234 dB |
| −4,0 dBFS | −1,2 dBFS | +2,85 dB | −0,234 dB |
| −2,0 dBFS | −1,2 dBFS | +0,85 dB | −0,234 dB |
| 0,0 dBFS | −1,0 dBFS | −1,04 dB | 1,5·10⁻⁷ dB |

## Bilder

![Kennlinie · Pro-L 2](kennlinie.svg)

![Verstärkung über dem Eingangspegel · Pro-L 2](verstaerkung.svg)
