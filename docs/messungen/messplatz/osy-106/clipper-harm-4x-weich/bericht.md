# OSYNTH Clipper: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `clipper-harm-4x-weich` |
| Kandidat | OSYNTH Clipper |
| Geöffnet als | `eigen:clipper` |
| Parameter „Überabtastung“ | 4× (normiert 0,4000) |
| Parameter „Eingang“ | 12,0 dB (normiert 0,7500) |
| Parameter „Weichheit“ | 100 % (normiert 1,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 160 Samples (3,33 ms) |
| Testsignal | 3 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | 0,0 dBFS | 1,9 dBFS | −10,3 dB (30,5 %) | −10,3 dB (30,5 %) | −123,5 dB | 3. Ordnung −11,1 dBc; 5. Ordnung −18,8 dBc; 7. Ordnung −27,1 dBc |
| 2 | 999,8 Hz | 0,0 dBFS | 1,9 dBFS | −10,3 dB (30,6 %) | −10,3 dB (30,6 %) | −87,9 dB | 3. Ordnung −11,1 dBc; 5. Ordnung −18,8 dBc; 7. Ordnung −27,0 dBc |
| 3 | 5000,2 Hz | 0,0 dBFS | 1,0 dBFS | −10,9 dB (28,4 %) | −10,9 dB (28,5 %) | −32,3 dB | 3. Ordnung −10,9 dBc; 4. Ordnung −115,3 dBc; 2. Ordnung −118,9 dBc |

THD zählt nur die Obertöne unter der halben Abtastrate, THD+N alles außer dem Grundton. Die Alias-Summe sind Obertöne über der halben Abtastrate, die zurückfalten. dBc heißt: bezogen auf den Grundton.

| Kennzahl | Wert |
|---|---|
| Messfenster | 65536 Samples |
| Unterschied links/rechts | digital null |

## Bilder

![Spektrum, Ton 1 (100 Hz, 0,0 dBFS) · OSYNTH Clipper](spektrum_01.svg)

![Spektrum, Ton 2 (1000 Hz, 0,0 dBFS) · OSYNTH Clipper](spektrum_02.svg)

![Spektrum, Ton 3 (5,0 kHz, 0,0 dBFS) · OSYNTH Clipper](spektrum_03.svg)

![THD und THD+N über der Frequenz · OSYNTH Clipper](thd.svg)
