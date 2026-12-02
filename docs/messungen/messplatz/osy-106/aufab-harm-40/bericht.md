# OSYNTH Überdreht: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `aufab-harm-40` |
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
| 1 | 100,3 Hz | −40,0 dBFS | −28,2 dBFS | −107,1 dB (0,0004 %) | −106,7 dB (0,0005 %) | −138,8 dB | 3. Ordnung −107,3 dBc |
| 2 | 500,2 Hz | −40,0 dBFS | −32,2 dBFS | −141,5 dB | −113,4 dB (0,0002 %) | −131,3 dB | keine |
| 3 | 6000,7 Hz | −40,0 dBFS | −28,3 dBFS | −143,4 dB | −63,5 dB (0,0665 %) | −80,5 dB | keine |

THD zählt nur die Obertöne unter der halben Abtastrate, THD+N alles außer dem Grundton. Die Alias-Summe sind Obertöne über der halben Abtastrate, die zurückfalten. dBc heißt: bezogen auf den Grundton.

| Kennzahl | Wert |
|---|---|
| Messfenster | 65536 Samples |
| Unterschied links/rechts | digital null |

## Bilder

![Spektrum, Ton 1 (100 Hz, −40,0 dBFS) · OSYNTH Überdreht](spektrum_01.svg)

![Spektrum, Ton 2 (500 Hz, −40,0 dBFS) · OSYNTH Überdreht](spektrum_02.svg)

![Spektrum, Ton 3 (6,0 kHz, −40,0 dBFS) · OSYNTH Überdreht](spektrum_03.svg)

![THD und THD+N über der Frequenz · OSYNTH Überdreht](thd.svg)
