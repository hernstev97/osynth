# Pro-L 2: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `prol2-harm-transparent_off` |
| Kandidat | Pro-L 2 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3` |
| Parameter „Style“ | Transparent (normiert 0,0000) |
| Parameter „Oversampling“ | Off (normiert 0,0000) |
| Parameter „Gain“ | +12.00 dB (normiert 0,4000) |
| Parameter „Output Level“ | -1.00 dBTP (normiert 0,9667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 731 Samples (15,2 ms) |
| Testsignal | 6 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −6,0 dBFS | −0,2 dBFS | −21,2 dB (8,67 %) | −21,2 dB (8,67 %) | −97,3 dB | 3. Ordnung −21,8 dBc; 5. Ordnung −31,2 dBc; 9. Ordnung −39,5 dBc |
| 2 | 100,3 Hz | 0,0 dBFS | 0,1 dBFS | −17,8 dB (12,9 %) | −17,8 dB (12,9 %) | −95,0 dB | 3. Ordnung −18,0 dBc; 7. Ordnung −33,2 dBc; 5. Ordnung −37,2 dBc |
| 3 | 999,8 Hz | −6,0 dBFS | −0,8 dBFS | −27,8 dB (4,06 %) | −27,8 dB (4,06 %) | −70,5 dB | 3. Ordnung −28,2 dBc; 5. Ordnung −38,4 dBc; 7. Ordnung −62,5 dBc |
| 4 | 999,8 Hz | 0,0 dBFS | −0,8 dBFS | −25,4 dB (5,36 %) | −25,4 dB (5,36 %) | −69,9 dB | 3. Ordnung −26,1 dBc; 5. Ordnung −33,9 dBc; 7. Ordnung −54,9 dBc |
| 5 | 5000,2 Hz | −6,0 dBFS | −1,1 dBFS | −100,5 dB (0,0009 %) | −49,8 dB (0,32 %) | −49,8 dB | 3. Ordnung −100,5 dBc; 2. Ordnung −126,8 dBc; 4. Ordnung −132,9 dBc |
| 6 | 5000,2 Hz | 0,0 dBFS | −1,1 dBFS | −100,5 dB (0,0009 %) | −49,8 dB (0,32 %) | −49,8 dB | 3. Ordnung −100,5 dBc; 2. Ordnung −126,7 dBc; 4. Ordnung −132,0 dBc |

THD zählt nur die Obertöne unter der halben Abtastrate, THD+N alles außer dem Grundton. Die Alias-Summe sind Obertöne über der halben Abtastrate, die zurückfalten. dBc heißt: bezogen auf den Grundton.

| Kennzahl | Wert |
|---|---|
| Messfenster | 65536 Samples |
| Unterschied links/rechts | digital null |

## Bilder

![Spektrum, Ton 1 (100 Hz, −6,0 dBFS) · Pro-L 2](spektrum_01.svg)

![Spektrum, Ton 2 (100 Hz, 0,0 dBFS) · Pro-L 2](spektrum_02.svg)

![Spektrum, Ton 3 (1000 Hz, −6,0 dBFS) · Pro-L 2](spektrum_03.svg)

![Spektrum, Ton 4 (1000 Hz, 0,0 dBFS) · Pro-L 2](spektrum_04.svg)

![Spektrum, Ton 5 (5,0 kHz, −6,0 dBFS) · Pro-L 2](spektrum_05.svg)

![Spektrum, Ton 6 (5,0 kHz, 0,0 dBFS) · Pro-L 2](spektrum_06.svg)

![THD und THD+N über dem Eingangspegel · Pro-L 2](thd.svg)
