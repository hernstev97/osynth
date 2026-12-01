# OSYNTH Limiter: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `harm-laut-aus` |
| Kandidat | OSYNTH Limiter |
| Geöffnet als | `eigen:limiter` |
| Parameter „Verstärkung“ | 12,0 dB (normiert 0,4000) |
| Parameter „Deckel“ | −1,0 dB (normiert 0,9167) |
| Parameter „Stil“ | Laut (normiert 0,7500) |
| Parameter „Überabtastung“ | Aus (normiert 0,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 240 Samples (5,00 ms) |
| Testsignal | 3 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −6,0 dBFS | −0,4 dBFS | −23,4 dB (6,76 %) | −23,4 dB (6,76 %) | −103,4 dB | 3. Ordnung −23,7 dBc; 5. Ordnung −35,2 dBc; 7. Ordnung −50,1 dBc |
| 2 | 999,8 Hz | −6,0 dBFS | −0,4 dBFS | −23,7 dB (6,51 %) | −23,7 dB (6,51 %) | −81,9 dB | 3. Ordnung −24,1 dBc; 5. Ordnung −35,3 dBc; 7. Ordnung −51,3 dBc |
| 3 | 5000,2 Hz | −6,0 dBFS | −0,7 dBFS | −26,8 dB (4,57 %) | −26,6 dB (4,68 %) | −40,1 dB | 3. Ordnung −26,8 dBc |

THD zählt nur die Obertöne unter der halben Abtastrate, THD+N alles außer dem Grundton. Die Alias-Summe sind Obertöne über der halben Abtastrate, die zurückfalten. dBc heißt: bezogen auf den Grundton.

| Kennzahl | Wert |
|---|---|
| Messfenster | 65536 Samples |
| Unterschied links/rechts | digital null |

## Bilder

![Spektrum, Ton 1 (100 Hz, −6,0 dBFS) · OSYNTH Limiter](spektrum_01.svg)

![Spektrum, Ton 2 (1000 Hz, −6,0 dBFS) · OSYNTH Limiter](spektrum_02.svg)

![Spektrum, Ton 3 (5,0 kHz, −6,0 dBFS) · OSYNTH Limiter](spektrum_03.svg)

![THD und THD+N über der Frequenz · OSYNTH Limiter](thd.svg)
