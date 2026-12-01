# Pro-L 2: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `prol2-harm-aggressive_off` |
| Kandidat | Pro-L 2 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3` |
| Parameter „Style“ | Aggressive (normiert 0,5714) |
| Parameter „Oversampling“ | Off (normiert 0,0000) |
| Parameter „Gain“ | +12.00 dB (normiert 0,4000) |
| Parameter „Output Level“ | -1.00 dBTP (normiert 0,9667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 3131 Samples (65,2 ms) |
| Testsignal | 6 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −6,0 dBFS | −1,0 dBFS | −72,6 dB (0,0234 %) | −48,3 dB (0,39 %) | −66,6 dB | 2. Ordnung −75,8 dBc; 3. Ordnung −78,1 dBc; 4. Ordnung −81,4 dBc |
| 2 | 100,3 Hz | 0,0 dBFS | −1,0 dBFS | −64,9 dB (0,0571 %) | −40,7 dB (0,92 %) | −59,1 dB | 2. Ordnung −68,3 dBc; 3. Ordnung −70,2 dBc; 4. Ordnung −72,9 dBc |
| 3 | 999,8 Hz | −6,0 dBFS | −1,0 dBFS | −96,4 dB (0,0015 %) | −61,8 dB (0,0813 %) | −73,8 dB | 2. Ordnung −99,6 dBc; 3. Ordnung −102,0 dBc; 4. Ordnung −105,7 dBc |
| 4 | 999,8 Hz | 0,0 dBFS | −1,0 dBFS | −86,7 dB (0,0046 %) | −52,7 dB (0,23 %) | −69,8 dB | 2. Ordnung −90,1 dBc; 3. Ordnung −92,1 dBc; 4. Ordnung −94,9 dBc |
| 5 | 5000,2 Hz | −6,0 dBFS | −2,5 dBFS | −170,3 dB | −106,4 dB (0,0005 %) | −116,7 dB | keine |
| 6 | 5000,2 Hz | 0,0 dBFS | −1,1 dBFS | −77,5 dB (0,0133 %) | −45,9 dB (0,51 %) | −45,9 dB | 3. Ordnung −77,5 dBc; 2. Ordnung −119,3 dBc; 4. Ordnung −129,0 dBc |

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
