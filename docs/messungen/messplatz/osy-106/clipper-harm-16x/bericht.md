# OSYNTH Clipper: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `clipper-harm-16x` |
| Kandidat | OSYNTH Clipper |
| Geöffnet als | `eigen:clipper` |
| Parameter „Überabtastung“ | 16× (normiert 0,8000) |
| Parameter „Eingang“ | 12,0 dB (normiert 0,7500) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 163 Samples (3,40 ms) |
| Testsignal | 3 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | 0,0 dBFS | 2,0 dBFS | −9,0 dB (35,4 %) | −9,0 dB (35,4 %) | −87,7 dB | 3. Ordnung −10,3 dBc; 5. Ordnung −16,3 dBc; 7. Ordnung −21,9 dBc |
| 2 | 999,8 Hz | 0,0 dBFS | 1,9 dBFS | −9,0 dB (35,4 %) | −9,0 dB (35,4 %) | −80,7 dB | 3. Ordnung −10,3 dBc; 5. Ordnung −16,3 dBc; 7. Ordnung −21,9 dBc |
| 3 | 5000,2 Hz | 0,0 dBFS | 0,9 dBFS | −10,3 dB (30,6 %) | −10,2 dB (30,7 %) | −30,3 dB | 3. Ordnung −10,3 dBc; 4. Ordnung −113,1 dBc; 2. Ordnung −117,2 dBc |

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
