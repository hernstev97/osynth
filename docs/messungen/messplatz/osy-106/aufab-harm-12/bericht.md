# OSYNTH Überdreht: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `aufab-harm-12` |
| Kandidat | OSYNTH Überdreht |
| Geöffnet als | `eigen:auf-ab` |
| Parameter „Tiefe“ | 100 % (normiert 1,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | 3 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −12,0 dBFS | −17,8 dBFS | −104,6 dB (0,0006 %) | −99,7 dB (0,0010 %) | −122,7 dB | 3. Ordnung −104,9 dBc; 5. Ordnung −117,8 dBc |
| 2 | 500,2 Hz | −12,0 dBFS | −21,2 dBFS | −107,3 dB (0,0004 %) | −43,8 dB (0,64 %) | −73,5 dB | 2. Ordnung −108,2 dBc; 3. Ordnung −116,4 dBc |
| 3 | 6000,7 Hz | −12,0 dBFS | −23,2 dBFS | −141,9 dB | −61,9 dB (0,0801 %) | −79,1 dB | keine |

THD zählt nur die Obertöne unter der halben Abtastrate, THD+N alles außer dem Grundton. Die Alias-Summe sind Obertöne über der halben Abtastrate, die zurückfalten. dBc heißt: bezogen auf den Grundton.

| Kennzahl | Wert |
|---|---|
| Messfenster | 65536 Samples |
| Unterschied links/rechts | digital null |

## Bilder

![Spektrum, Ton 1 (100 Hz, −12,0 dBFS) · OSYNTH Überdreht](spektrum_01.svg)

![Spektrum, Ton 2 (500 Hz, −12,0 dBFS) · OSYNTH Überdreht](spektrum_02.svg)

![Spektrum, Ton 3 (6,0 kHz, −12,0 dBFS) · OSYNTH Überdreht](spektrum_03.svg)

![THD und THD+N über der Frequenz · OSYNTH Überdreht](thd.svg)
