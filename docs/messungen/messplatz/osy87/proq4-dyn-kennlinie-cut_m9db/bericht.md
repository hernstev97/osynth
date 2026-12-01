# Pro-Q 4: Kennlinie

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `proq4-dyn-kennlinie-cut_m9db` |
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
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Sinus 1000,0 Hz in 21 Pegelstufen |

## Warnungen

- Die Anpassung passt nicht: Das Modell eines Abwärtskompressors weicht um bis zu 2,30 dB von der gemessenen Kennlinie ab. Schwelle, Ratio und Knie sagen dann wenig.

## Kennzahlen

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Schwelle | −24,91 dBFS |
| Ratio | 1,81 : 1 |
| Knie | 0,00 dB |
| Aufholung | 0,00 dB |
| Rest der Anpassung | 1,064 dB im Mittel (RMS), höchstens 2,302 dB |
| Unterschied links/rechts | digital null |

Das Modell eines Abwärtskompressors passt nicht zur gemessenen Kennlinie. Schwelle, Ratio und Knie sagen hier wenig.

| Eingang | Ausgang | Verstärkung | Drift im Messfenster |
|---:|---:|---:|---:|
| −40,0 dBFS | −40,0 dBFS | 0,00 dB | 0 dB |
| −38,0 dBFS | −38,0 dBFS | 0,00 dB | 0 dB |
| −36,0 dBFS | −36,0 dBFS | 0,00 dB | 0 dB |
| −34,0 dBFS | −34,0 dBFS | 0,00 dB | 0 dB |
| −32,0 dBFS | −32,0 dBFS | 0,00 dB | 0 dB |
| −30,0 dBFS | −30,0 dBFS | 0,00 dB | 0 dB |
| −28,0 dBFS | −28,0 dBFS | 0,00 dB | 0 dB |
| −26,0 dBFS | −26,0 dBFS | 0,00 dB | 0 dB |
| −24,0 dBFS | −24,0 dBFS | 0,00 dB | 0 dB |
| −22,0 dBFS | −22,2 dBFS | −0,22 dB | −1,2·10⁻⁵ dB |
| −20,0 dBFS | −21,0 dBFS | −0,96 dB | −3,3·10⁻⁵ dB |
| −18,0 dBFS | −20,2 dBFS | −2,22 dB | −6,2·10⁻⁵ dB |
| −16,0 dBFS | −20,0 dBFS | −3,99 dB | −9,4·10⁻⁵ dB |
| −14,0 dBFS | −20,0 dBFS | −5,99 dB | −1,1·10⁻⁴ dB |
| −12,0 dBFS | −20,0 dBFS | −7,99 dB | −1,0·10⁻⁴ dB |
| −10,0 dBFS | −19,0 dBFS | −9,00 dB | −2,2·10⁻⁵ dB |
| −8,0 dBFS | −17,0 dBFS | −9,00 dB | −1,5·10⁻⁷ dB |
| −6,0 dBFS | −15,0 dBFS | −9,00 dB | −9,8·10⁻⁸ dB |
| −4,0 dBFS | −13,0 dBFS | −9,00 dB | 0 dB |
| −2,0 dBFS | −11,0 dBFS | −9,00 dB | −1,4·10⁻⁸ dB |
| 0,0 dBFS | −9,0 dBFS | −9,00 dB | 0 dB |

## Bilder

![Kennlinie · Pro-Q 4](kennlinie.svg)

![Verstärkung über dem Eingangspegel · Pro-Q 4](verstaerkung.svg)
