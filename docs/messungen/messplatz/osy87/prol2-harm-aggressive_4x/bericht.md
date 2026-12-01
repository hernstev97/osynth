# Pro-L 2: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `prol2-harm-aggressive_4x` |
| Kandidat | Pro-L 2 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3` |
| Parameter „Style“ | Aggressive (normiert 0,5714) |
| Parameter „Oversampling“ | 4x (normiert 0,4000) |
| Parameter „Gain“ | +12.00 dB (normiert 0,4000) |
| Parameter „Output Level“ | -1.00 dBTP (normiert 0,9667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 2962 Samples (61,7 ms) |
| Testsignal | 6 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −6,0 dBFS | −1,0 dBFS | −72,3 dB (0,0242 %) | −48,0 dB (0,40 %) | −66,3 dB | 2. Ordnung −75,6 dBc; 3. Ordnung −77,8 dBc; 4. Ordnung −81,1 dBc |
| 2 | 100,3 Hz | 0,0 dBFS | −1,0 dBFS | −64,7 dB (0,0580 %) | −40,6 dB (0,93 %) | −59,0 dB | 2. Ordnung −68,2 dBc; 3. Ordnung −70,1 dBc; 4. Ordnung −72,8 dBc |
| 3 | 999,8 Hz | −6,0 dBFS | −1,0 dBFS | −93,0 dB (0,0022 %) | −58,7 dB (0,12 %) | −77,2 dB | 2. Ordnung −96,2 dBc; 3. Ordnung −98,5 dBc; 4. Ordnung −101,8 dBc |
| 4 | 999,8 Hz | 0,0 dBFS | −1,0 dBFS | −85,0 dB (0,0056 %) | −51,0 dB (0,28 %) | −69,4 dB | 2. Ordnung −88,5 dBc; 3. Ordnung −90,4 dBc; 4. Ordnung −93,1 dBc |
| 5 | 5000,2 Hz | −6,0 dBFS | −1,2 dBFS | −96,9 dB (0,0014 %) | −64,4 dB (0,0600 %) | −65,7 dB | 3. Ordnung −96,9 dBc; 2. Ordnung −117,2 dBc; 4. Ordnung −120,8 dBc |
| 6 | 5000,2 Hz | 0,0 dBFS | −1,2 dBFS | −94,8 dB (0,0018 %) | −59,9 dB (0,10 %) | −65,5 dB | 3. Ordnung −95,3 dBc; 2. Ordnung −106,3 dBc; 4. Ordnung −109,0 dBc |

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
