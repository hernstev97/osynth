# Pro-L 2: Kennlinie

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `prol2-kennlinie-aggressive` |
| Kandidat | Pro-L 2 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3` |
| Parameter „Style“ | Aggressive (normiert 0,5714) |
| Parameter „Gain“ | +12.00 dB (normiert 0,4000) |
| Parameter „Output Level“ | -1.00 dBTP (normiert 0,9667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 3131 Samples (65,2 ms) |
| Testsignal | Sinus 1000,0 Hz in 16 Pegelstufen |

## Warnungen

- Nicht eingeschwungen: Bei 1 von 16 Pegeln ändert sich der Ausgangspegel im Messfenster noch um mehr als 0,01 dB (am stärksten bei −12,0 dBFS am Eingang: −0,014 dB). Diese Punkte der Kennlinie sind ungenau; längeres Einschwingen hilft.

## Kennzahlen

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Schwelle | −12,04 dBFS |
| Ratio | 1000,00 : 1 |
| Knie | 0,00 dB |
| Aufholung | +11,00 dB |
| Rest der Anpassung | 0,002 dB im Mittel (RMS), höchstens 0,004 dB |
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
| −14,0 dBFS | −3,0 dBFS | +11,00 dB | −2,9·10⁻⁵ dB |
| −12,0 dBFS | −1,0 dBFS | +10,96 dB | −0,014 dB |
| −10,0 dBFS | −1,0 dBFS | +8,96 dB | −0,001 dB |
| −8,0 dBFS | −1,0 dBFS | +6,96 dB | −0,001 dB |
| −6,0 dBFS | −1,0 dBFS | +4,96 dB | −0,001 dB |
| −4,0 dBFS | −1,0 dBFS | +2,96 dB | −0,001 dB |
| −2,0 dBFS | −1,0 dBFS | +0,96 dB | −0,001 dB |
| 0,0 dBFS | −1,0 dBFS | −1,03 dB | 0,005 dB |

## Bilder

![Kennlinie · Pro-L 2](kennlinie.svg)

![Verstärkung über dem Eingangspegel · Pro-L 2](verstaerkung.svg)
