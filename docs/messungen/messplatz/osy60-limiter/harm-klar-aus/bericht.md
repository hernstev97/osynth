# OSYNTH Limiter: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `harm-klar-aus` |
| Kandidat | OSYNTH Limiter |
| Geöffnet als | `eigen:limiter` |
| Parameter „Verstärkung“ | 12,0 dB (normiert 0,4000) |
| Parameter „Deckel“ | −1,0 dB (normiert 0,9167) |
| Parameter „Stil“ | Klar (normiert 0,0000) |
| Parameter „Überabtastung“ | Aus (normiert 0,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 240 Samples (5,00 ms) |
| Testsignal | 3 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −6,0 dBFS | −1,0 dBFS | −67,0 dB (0,0446 %) | −59,5 dB (0,11 %) | −92,9 dB | 3. Ordnung −67,5 dBc; 5. Ordnung −77,5 dBc; 9. Ordnung −92,6 dBc |
| 2 | 999,8 Hz | −6,0 dBFS | −1,0 dBFS | −180,7 dB | −129,8 dB | −129,9 dB | keine |
| 3 | 5000,2 Hz | −6,0 dBFS | −1,0 dBFS | −196,3 dB | −126,4 dB | −126,4 dB | keine |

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
