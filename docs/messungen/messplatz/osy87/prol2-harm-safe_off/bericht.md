# Pro-L 2: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `prol2-harm-safe_off` |
| Kandidat | Pro-L 2 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-L 2.vst3` |
| Parameter „Style“ | Safe (normiert 1,0000) |
| Parameter „Oversampling“ | Off (normiert 0,0000) |
| Parameter „Gain“ | +12.00 dB (normiert 0,4000) |
| Parameter „Output Level“ | -1.00 dBTP (normiert 0,9667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 2875 Samples (59,9 ms) |
| Testsignal | 6 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −6,0 dBFS | −1,0 dBFS | −135,4 dB | −110,6 dB (0,0003 %) | −121,4 dB | 2. Ordnung −138,6 dBc |
| 2 | 100,3 Hz | 0,0 dBFS | −1,0 dBFS | −126,9 dB | −102,7 dB (0,0007 %) | −117,7 dB | 2. Ordnung −130,4 dBc; 3. Ordnung −132,5 dBc; 4. Ordnung −135,1 dBc |
| 3 | 999,8 Hz | −6,0 dBFS | −1,0 dBFS | −159,3 dB | −89,1 dB (0,0035 %) | −94,9 dB | keine |
| 4 | 999,8 Hz | 0,0 dBFS | −1,0 dBFS | −160,3 dB | −82,2 dB (0,0077 %) | −88,1 dB | keine |
| 5 | 5000,2 Hz | −6,0 dBFS | −1,2 dBFS | −162,0 dB | −89,2 dB (0,0035 %) | −95,0 dB | keine |
| 6 | 5000,2 Hz | 0,0 dBFS | −1,2 dBFS | −161,8 dB | −80,1 dB (0,0099 %) | −86,5 dB | keine |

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
