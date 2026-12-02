# OSYNTH Transient-Shaper: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `transient-harm-voll-20` |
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
| 1 | 50,54 Hz | −20,0 dBFS | −20,0 dBFS | −171,6 dB | −152,3 dB | −182,9 dB | keine |
| 2 | 100,3 Hz | −20,0 dBFS | −20,0 dBFS | −174,6 dB | −152,3 dB | −174,0 dB | keine |
| 3 | 999,8 Hz | −20,0 dBFS | −20,0 dBFS | −183,1 dB | −152,3 dB | −171,6 dB | keine |
| 4 | 5000,2 Hz | −20,0 dBFS | −20,0 dBFS | −202,0 dB | −152,3 dB | −171,3 dB | keine |

THD zählt nur die Obertöne unter der halben Abtastrate, THD+N alles außer dem Grundton. Die Alias-Summe sind Obertöne über der halben Abtastrate, die zurückfalten. dBc heißt: bezogen auf den Grundton.

| Kennzahl | Wert |
|---|---|
| Messfenster | 65536 Samples |
| Unterschied links/rechts | digital null |

## Bilder

![Spektrum, Ton 1 (51 Hz, −20,0 dBFS) · OSYNTH Transient-Shaper](spektrum_01.svg)

![Spektrum, Ton 2 (100 Hz, −20,0 dBFS) · OSYNTH Transient-Shaper](spektrum_02.svg)

![Spektrum, Ton 3 (1000 Hz, −20,0 dBFS) · OSYNTH Transient-Shaper](spektrum_03.svg)

![Spektrum, Ton 4 (5,0 kHz, −20,0 dBFS) · OSYNTH Transient-Shaper](spektrum_04.svg)

![THD und THD+N über der Frequenz · OSYNTH Transient-Shaper](thd.svg)
