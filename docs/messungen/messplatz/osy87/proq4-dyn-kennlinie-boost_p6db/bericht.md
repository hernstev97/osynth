# Pro-Q 4: Kennlinie

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `proq4-dyn-kennlinie-boost_p6db` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Gain“ | 0.00 dB (normiert 0,5000) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Dynamic Range“ | +6.00 dB (normiert 0,6000) |
| Parameter „Band 1 Dynamics Enabled“ | Dynamics Enabled (normiert 1,0000) |
| Parameter „Band 1 Dynamics Auto“ | Dynamics Auto (normiert 0,0000) |
| Parameter „Band 1 Threshold“ | -20.0 dB (normiert 0,6667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Sinus 1000,0 Hz in 21 Pegelstufen |

## Warnungen

- Die Anpassung passt nicht: Das Modell eines Abwärtskompressors weicht um bis zu 3,39 dB von der gemessenen Kennlinie ab. Schwelle, Ratio und Knie sagen dann wenig.

## Kennzahlen

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Schwelle | −40,00 dBFS |
| Ratio | 1,00 : 1 |
| Knie | 0,00 dB |
| Aufholung | +2,61 dB |
| Rest der Anpassung | 2,808 dB im Mittel (RMS), höchstens 3,391 dB |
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
| −22,0 dBFS | −21,9 dBFS | +0,06 dB | 3,2·10⁻⁶ dB |
| −20,0 dBFS | −19,3 dBFS | +0,70 dB | 3,0·10⁻⁵ dB |
| −18,0 dBFS | −15,9 dBFS | +2,05 dB | 6,4·10⁻⁵ dB |
| −16,0 dBFS | −12,0 dBFS | +3,99 dB | 1,0·10⁻⁴ dB |
| −14,0 dBFS | −8,0 dBFS | +5,99 dB | 1,1·10⁻⁴ dB |
| −12,0 dBFS | −6,0 dBFS | +6,00 dB | 6,3·10⁻⁷ dB |
| −10,0 dBFS | −4,0 dBFS | +6,00 dB | 1,6·10⁻⁸ dB |
| −8,0 dBFS | −2,0 dBFS | +6,00 dB | 9,5·10⁻⁸ dB |
| −6,0 dBFS | 0,0 dBFS | +6,00 dB | 0 dB |
| −4,0 dBFS | 2,0 dBFS | +6,00 dB | 0 dB |
| −2,0 dBFS | 4,0 dBFS | +6,00 dB | 0 dB |
| 0,0 dBFS | 6,0 dBFS | +6,00 dB | 0 dB |

## Bilder

![Kennlinie · Pro-Q 4](kennlinie.svg)

![Verstärkung über dem Eingangspegel · Pro-Q 4](verstaerkung.svg)
