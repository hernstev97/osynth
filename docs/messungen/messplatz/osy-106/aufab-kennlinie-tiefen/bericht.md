# OSYNTH Überdreht: Kennlinie

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `aufab-kennlinie-tiefen` |
| Kandidat | OSYNTH Überdreht |
| Geöffnet als | `eigen:auf-ab` |
| Parameter „Tiefe“ | 100 % (normiert 1,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | Sinus 40,00 Hz in 36 Pegelstufen |

## Warnungen

- Die Anpassung passt nicht: Das Modell eines Abwärtskompressors weicht um bis zu 2,95 dB von der gemessenen Kennlinie ab. Schwelle, Ratio und Knie sagen dann wenig.

## Kennzahlen

| Kennzahl | Wert |
|---|---|
| Testton | 40,00 Hz |
| Schwelle | −70,00 dBFS |
| Ratio | 3,76 : 1 |
| Knie | 20,58 dB |
| Aufholung | +34,62 dB |
| Rest der Anpassung | 1,173 dB im Mittel (RMS), höchstens 2,946 dB |
| Unterschied links/rechts | digital null |

Das Modell eines Abwärtskompressors passt nicht zur gemessenen Kennlinie. Schwelle, Ratio und Knie sagen hier wenig.

| Eingang | Ausgang | Verstärkung | Drift im Messfenster |
|---:|---:|---:|---:|
| −70,0 dBFS | −36,6 dBFS | +33,37 dB | −1,2·10⁻⁹ dB |
| −68,0 dBFS | −36,0 dBFS | +32,03 dB | 0 dB |
| −66,0 dBFS | −35,3 dBFS | +30,71 dB | 0 dB |
| −64,0 dBFS | −34,6 dBFS | +29,42 dB | −5,5·10⁻¹¹ dB |
| −62,0 dBFS | −33,8 dBFS | +28,17 dB | 0 dB |
| −60,0 dBFS | −33,2 dBFS | +26,76 dB | 0 dB |
| −58,0 dBFS | −32,8 dBFS | +25,24 dB | 0 dB |
| −56,0 dBFS | −32,3 dBFS | +23,72 dB | 0 dB |
| −54,0 dBFS | −31,8 dBFS | +22,20 dB | 0 dB |
| −52,0 dBFS | −31,3 dBFS | +20,68 dB | 0 dB |
| −50,0 dBFS | −30,8 dBFS | +19,16 dB | 0 dB |
| −48,0 dBFS | −30,4 dBFS | +17,64 dB | 0 dB |
| −46,0 dBFS | −29,9 dBFS | +16,12 dB | 0 dB |
| −44,0 dBFS | −29,4 dBFS | +14,60 dB | 0 dB |
| −42,0 dBFS | −28,9 dBFS | +13,08 dB | −6,6·10⁻¹¹ dB |
| −40,0 dBFS | −28,2 dBFS | +11,83 dB | 0 dB |
| −38,0 dBFS | −26,4 dBFS | +11,55 dB | 0 dB |
| −36,0 dBFS | −24,7 dBFS | +11,31 dB | 0 dB |
| −34,0 dBFS | −22,9 dBFS | +11,11 dB | 0 dB |
| −32,0 dBFS | −22,3 dBFS | +9,67 dB | −9,2·10⁻¹⁰ dB |
| −30,0 dBFS | −22,2 dBFS | +7,76 dB | 0 dB |
| −28,0 dBFS | −22,2 dBFS | +5,85 dB | −6,6·10⁻¹¹ dB |
| −26,0 dBFS | −22,1 dBFS | +3,94 dB | −2,7·10⁻¹⁰ dB |
| −24,0 dBFS | −22,0 dBFS | +2,03 dB | 0 dB |
| −22,0 dBFS | −21,9 dBFS | +0,13 dB | −1,4·10⁻¹⁰ dB |
| −20,0 dBFS | −21,8 dBFS | −1,77 dB | −1,1·10⁻⁹ dB |
| −18,0 dBFS | −21,7 dBFS | −3,66 dB | 0 dB |
| −16,0 dBFS | −21,6 dBFS | −5,55 dB | 0 dB |
| −14,0 dBFS | −21,4 dBFS | −7,44 dB | 0 dB |
| −12,0 dBFS | −21,0 dBFS | −9,02 dB | −5,5·10⁻¹² dB |
| −10,0 dBFS | −20,5 dBFS | −10,52 dB | 0 dB |
| −8,0 dBFS | −19,9 dBFS | −11,93 dB | 0 dB |
| −6,0 dBFS | −19,2 dBFS | −13,25 dB | 0 dB |
| −4,0 dBFS | −18,5 dBFS | −14,46 dB | 0 dB |
| −2,0 dBFS | −17,7 dBFS | −15,72 dB | −2,5·10⁻¹⁰ dB |
| 0,0 dBFS | −17,7 dBFS | −17,69 dB | 0 dB |

## Bilder

![Kennlinie · OSYNTH Überdreht](kennlinie.svg)

![Verstärkung über dem Eingangspegel · OSYNTH Überdreht](verstaerkung.svg)
