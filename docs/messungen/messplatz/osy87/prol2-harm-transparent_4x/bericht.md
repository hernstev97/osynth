# Pro-L 2: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `prol2-harm-transparent_4x` |
| Kandidat | Pro-L 2 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3` |
| Parameter „Style“ | Transparent (normiert 0,0000) |
| Parameter „Oversampling“ | 4x (normiert 0,4000) |
| Parameter „Gain“ | +12.00 dB (normiert 0,4000) |
| Parameter „Output Level“ | -1.00 dBTP (normiert 0,9667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 562 Samples (11,7 ms) |
| Testsignal | 6 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −6,0 dBFS | −0,2 dBFS | −21,2 dB (8,75 %) | −21,2 dB (8,75 %) | −136,0 dB | 3. Ordnung −21,7 dBc; 5. Ordnung −31,1 dBc; 9. Ordnung −39,4 dBc |
| 2 | 100,3 Hz | 0,0 dBFS | 0,1 dBFS | −17,7 dB (13,1 %) | −17,7 dB (13,1 %) | −135,4 dB | 3. Ordnung −17,9 dBc; 7. Ordnung −33,1 dBc; 5. Ordnung −37,3 dBc |
| 3 | 999,8 Hz | −6,0 dBFS | −0,8 dBFS | −27,1 dB (4,44 %) | −27,1 dB (4,44 %) | −92,5 dB | 3. Ordnung −27,6 dBc; 5. Ordnung −36,7 dBc; 9. Ordnung −65,7 dBc |
| 4 | 999,8 Hz | 0,0 dBFS | −0,7 dBFS | −24,7 dB (5,80 %) | −24,7 dB (5,80 %) | −91,6 dB | 3. Ordnung −25,5 dBc; 5. Ordnung −32,5 dBc; 7. Ordnung −49,6 dBc |
| 5 | 5000,2 Hz | −6,0 dBFS | −1,2 dBFS | −115,1 dB (0,0002 %) | −64,3 dB (0,0613 %) | −64,4 dB | 3. Ordnung −115,7 dBc; 2. Ordnung −126,9 dBc; 4. Ordnung −128,3 dBc |
| 6 | 5000,2 Hz | 0,0 dBFS | −1,2 dBFS | −115,0 dB (0,0002 %) | −64,2 dB (0,0613 %) | −64,4 dB | 3. Ordnung −115,5 dBc; 2. Ordnung −126,9 dBc; 4. Ordnung −128,4 dBc |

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
