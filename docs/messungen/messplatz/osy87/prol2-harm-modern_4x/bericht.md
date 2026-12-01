# Pro-L 2: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `prol2-harm-modern_4x` |
| Kandidat | Pro-L 2 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3` |
| Parameter „Style“ | Modern (normiert 0,7143) |
| Parameter „Oversampling“ | 4x (normiert 0,4000) |
| Parameter „Gain“ | +12.00 dB (normiert 0,4000) |
| Parameter „Output Level“ | -1.00 dBTP (normiert 0,9667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 3138 Samples (65,4 ms) |
| Testsignal | 6 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −6,0 dBFS | −1,0 dBFS | −59,4 dB (0,11 %) | −59,4 dB (0,11 %) | −99,7 dB | 3. Ordnung −60,1 dBc; 5. Ordnung −68,0 dBc; 9. Ordnung −84,0 dBc |
| 2 | 100,3 Hz | 0,0 dBFS | −1,0 dBFS | −59,4 dB (0,11 %) | −59,4 dB (0,11 %) | −101,5 dB | 3. Ordnung −60,1 dBc; 5. Ordnung −68,0 dBc; 9. Ordnung −84,1 dBc |
| 3 | 999,8 Hz | −6,0 dBFS | −1,0 dBFS | −113,0 dB (0,0002 %) | −86,5 dB (0,0047 %) | −87,8 dB | 3. Ordnung −114,3 dBc; 5. Ordnung −122,5 dBc; 7. Ordnung −126,2 dBc |
| 4 | 999,8 Hz | 0,0 dBFS | −1,0 dBFS | −112,1 dB (0,0002 %) | −71,7 dB (0,0261 %) | −72,1 dB | 3. Ordnung −113,4 dBc; 5. Ordnung −121,7 dBc; 7. Ordnung −125,1 dBc |
| 5 | 5000,2 Hz | −6,0 dBFS | −1,2 dBFS | −128,0 dB | −66,9 dB (0,0454 %) | −67,0 dB | 4. Ordnung −129,1 dBc; 3. Ordnung −137,0 dBc; 2. Ordnung −138,1 dBc |
| 6 | 5000,2 Hz | 0,0 dBFS | −1,2 dBFS | −127,9 dB | −66,9 dB (0,0454 %) | −67,0 dB | 4. Ordnung −129,1 dBc; 3. Ordnung −136,4 dBc; 2. Ordnung −138,2 dBc |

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
