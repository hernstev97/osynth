# OSYNTH Transient-Shaper: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `transient-harm-voll-6` |
| Kandidat | OSYNTH Transient-Shaper |
| Geöffnet als | `eigen:transient` |
| Parameter „Anschlag“ | 100 % (normiert 1,0000) |
| Parameter „Ausklang“ | 100 % (normiert 1,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 72 Samples (1,50 ms) |
| Testsignal | 4 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 50,54 Hz | −6,0 dBFS | −6,0 dBFS | −170,8 dB | −153,0 dB | −183,0 dB | keine |
| 2 | 100,3 Hz | −6,0 dBFS | −6,0 dBFS | −173,6 dB | −153,0 dB | −173,6 dB | keine |
| 3 | 999,8 Hz | −6,0 dBFS | −6,0 dBFS | −188,3 dB | −153,0 dB | −170,7 dB | keine |
| 4 | 5000,2 Hz | −6,0 dBFS | −6,0 dBFS | −208,4 dB | −153,0 dB | −170,6 dB | keine |

THD zählt nur die Obertöne unter der halben Abtastrate, THD+N alles außer dem Grundton. Die Alias-Summe sind Obertöne über der halben Abtastrate, die zurückfalten. dBc heißt: bezogen auf den Grundton.

| Kennzahl | Wert |
|---|---|
| Messfenster | 65536 Samples |
| Unterschied links/rechts | digital null |

## Bilder

![Spektrum, Ton 1 (51 Hz, −6,0 dBFS) · OSYNTH Transient-Shaper](spektrum_01.svg)

![Spektrum, Ton 2 (100 Hz, −6,0 dBFS) · OSYNTH Transient-Shaper](spektrum_02.svg)

![Spektrum, Ton 3 (1000 Hz, −6,0 dBFS) · OSYNTH Transient-Shaper](spektrum_03.svg)

![Spektrum, Ton 4 (5,0 kHz, −6,0 dBFS) · OSYNTH Transient-Shaper](spektrum_04.svg)

![THD und THD+N über der Frequenz · OSYNTH Transient-Shaper](thd.svg)
