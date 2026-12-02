# OSYNTH Überdreht: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `aufab-harm-zeit-10-12` |
| Kandidat | OSYNTH Überdreht |
| Geöffnet als | `eigen:auf-ab` |
| Parameter „Tiefe“ | 100 % (normiert 1,0000) |
| Parameter „Zeit“ | 10 % (normiert 0,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | 3 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −12,0 dBFS | −17,8 dBFS | −84,8 dB (0,0057 %) | −84,7 dB (0,0058 %) | −122,7 dB | 3. Ordnung −85,1 dBc; 5. Ordnung −98,0 dBc; 7. Ordnung −106,5 dBc |
| 2 | 500,2 Hz | −12,0 dBFS | −21,1 dBFS | −116,9 dB (0,0001 %) | −111,6 dB (0,0003 %) | −130,6 dB | 3. Ordnung −117,1 dBc |
| 3 | 6000,7 Hz | −12,0 dBFS | −23,1 dBFS | −121,7 dB (0,0001 %) | −91,1 dB (0,0028 %) | −91,1 dB | keine |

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
