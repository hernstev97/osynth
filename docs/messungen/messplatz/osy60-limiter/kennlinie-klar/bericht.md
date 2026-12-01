# OSYNTH Limiter: Kennlinie

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `kennlinie-klar` |
| Kandidat | OSYNTH Limiter |
| Geöffnet als | `eigen:limiter` |
| Parameter „Verstärkung“ | 12,0 dB (normiert 0,4000) |
| Parameter „Deckel“ | −1,0 dB (normiert 0,9167) |
| Parameter „Stil“ | Klar (normiert 0,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 240 Samples (5,00 ms) |
| Testsignal | Sinus 1000,0 Hz in 16 Pegelstufen |

## Warnungen

- Nicht eingeschwungen: Bei 6 von 16 Pegeln ändert sich der Ausgangspegel im Messfenster noch um mehr als 0,01 dB (am stärksten bei −12,0 dBFS am Eingang: −0,023 dB). Diese Punkte der Kennlinie sind ungenau; längeres Einschwingen hilft.

## Kennzahlen

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Schwelle | −12,05 dBFS |
| Ratio | 1000,00 : 1 |
| Knie | 0,00 dB |
| Aufholung | +11,00 dB |
| Rest der Anpassung | 0,002 dB im Mittel (RMS), höchstens 0,006 dB |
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
| −14,0 dBFS | −3,0 dBFS | +11,00 dB | −3,9·10⁻⁴ dB |
| −12,0 dBFS | −1,0 dBFS | +10,95 dB | −0,023 dB |
| −10,0 dBFS | −1,0 dBFS | +8,95 dB | −0,023 dB |
| −8,0 dBFS | −1,0 dBFS | +6,95 dB | −0,023 dB |
| −6,0 dBFS | −1,0 dBFS | +4,95 dB | −0,023 dB |
| −4,0 dBFS | −1,0 dBFS | +2,95 dB | −0,023 dB |
| −2,0 dBFS | −1,0 dBFS | +0,95 dB | −0,023 dB |
| 0,0 dBFS | −1,0 dBFS | −1,03 dB | 9,1·10⁻⁷ dB |

## Bilder

![Kennlinie · OSYNTH Limiter](kennlinie.svg)

![Verstärkung über dem Eingangspegel · OSYNTH Limiter](verstaerkung.svg)
