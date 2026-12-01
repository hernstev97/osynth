# OSYNTH Kanal-EQ: Kennlinie

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `kanaleq-dyn-kennlinie-cut_m9db` |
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
| Testsignal | Sinus 1000,0 Hz in 21 Pegelstufen |

## Warnungen

- Die Anpassung passt nicht: Das Modell eines Abwärtskompressors weicht um bis zu 1,80 dB von der gemessenen Kennlinie ab. Schwelle, Ratio und Knie sagen dann wenig.

## Kennzahlen

| Kennzahl | Wert |
|---|---|
| Testton | 1000,0 Hz |
| Schwelle | −22,95 dBFS |
| Ratio | 1,89 : 1 |
| Knie | 0,00 dB |
| Aufholung | 0,00 dB |
| Rest der Anpassung | 0,723 dB im Mittel (RMS), höchstens 1,803 dB |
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
| −22,0 dBFS | −22,1 dBFS | −0,06 dB | 0 dB |
| −20,0 dBFS | −20,6 dBFS | −0,56 dB | 0 dB |
| −18,0 dBFS | −19,6 dBFS | −1,56 dB | 0 dB |
| −16,0 dBFS | −19,0 dBFS | −3,00 dB | 0 dB |
| −14,0 dBFS | −18,5 dBFS | −4,50 dB | 0 dB |
| −12,0 dBFS | −18,0 dBFS | −6,00 dB | 0 dB |
| −10,0 dBFS | −17,4 dBFS | −7,44 dB | 0 dB |
| −8,0 dBFS | −16,4 dBFS | −8,44 dB | 0 dB |
| −6,0 dBFS | −14,9 dBFS | −8,94 dB | 0 dB |
| −4,0 dBFS | −13,0 dBFS | −9,00 dB | 0 dB |
| −2,0 dBFS | −11,0 dBFS | −9,00 dB | 0 dB |
| 0,0 dBFS | −9,0 dBFS | −9,00 dB | 0 dB |

## Bilder

![Kennlinie · OSYNTH Kanal-EQ](kennlinie.svg)

![Verstärkung über dem Eingangspegel · OSYNTH Kanal-EQ](verstaerkung.svg)
