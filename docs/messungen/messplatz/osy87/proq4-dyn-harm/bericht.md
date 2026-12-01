# Pro-Q 4: Obertöne

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `proq4-dyn-harm` |
| Kandidat | Pro-Q 4 |
| Geöffnet als | `vst3:/home/stevenh/.vst3/yabridge/FabFilter Pro-Q 4.vst3` |
| Parameter „Band 1 Used“ | Used (normiert 1,0000) |
| Parameter „Band 1 Frequency“ | 1000.0 Hz (normiert 0,5752) |
| Parameter „Band 1 Gain“ | 0.00 dB (normiert 0,5000) |
| Parameter „Band 1 Q“ | 1.000 (normiert 0,5000) |
| Parameter „Band 1 Dynamic Range“ | -9.00 dB (normiert 0,3500) |
| Parameter „Band 1 Dynamics Enabled“ | Dynamics Enabled (normiert 1,0000) |
| Parameter „Band 1 Dynamics Auto“ | Dynamics Auto (normiert 0,0000) |
| Parameter „Band 1 Threshold“ | -20.0 dB (normiert 0,6667) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | 6 Töne, Messfenster je 65536 Samples (1,37 s) |

## Kennzahlen

| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |
|---:|---:|---:|---:|---:|---:|---:|---|
| 1 | 100,3 Hz | −12,0 dBFS | −12,0 dBFS | −173,5 dB | −152,7 dB | −172,3 dB | keine |
| 2 | 100,3 Hz | −6,0 dBFS | −6,0 dBFS | −173,6 dB | −153,0 dB | −173,6 dB | keine |
| 3 | 999,8 Hz | −12,0 dBFS | −20,0 dBFS | −101,0 dB (0,0009 %) | −68,4 dB (0,0382 %) | −68,4 dB | 3. Ordnung −101,6 dBc; 5. Ordnung −110,5 dBc; 7. Ordnung −118,5 dBc |
| 4 | 999,8 Hz | −6,0 dBFS | −15,0 dBFS | −126,4 dB | −120,3 dB (0,0001 %) | −121,6 dB | keine |
| 5 | 5000,2 Hz | −12,0 dBFS | −12,0 dBFS | −165,6 dB | −90,4 dB (0,0030 %) | −113,1 dB | keine |
| 6 | 5000,2 Hz | −6,0 dBFS | −6,1 dBFS | −146,3 dB | −88,6 dB (0,0037 %) | −88,6 dB | keine |

THD zählt nur die Obertöne unter der halben Abtastrate, THD+N alles außer dem Grundton. Die Alias-Summe sind Obertöne über der halben Abtastrate, die zurückfalten. dBc heißt: bezogen auf den Grundton.

| Kennzahl | Wert |
|---|---|
| Messfenster | 65536 Samples |
| Unterschied links/rechts | digital null |

## Bilder

![Spektrum, Ton 1 (100 Hz, −12,0 dBFS) · Pro-Q 4](spektrum_01.svg)

![Spektrum, Ton 2 (100 Hz, −6,0 dBFS) · Pro-Q 4](spektrum_02.svg)

![Spektrum, Ton 3 (1000 Hz, −12,0 dBFS) · Pro-Q 4](spektrum_03.svg)

![Spektrum, Ton 4 (1000 Hz, −6,0 dBFS) · Pro-Q 4](spektrum_04.svg)

![Spektrum, Ton 5 (5,0 kHz, −12,0 dBFS) · Pro-Q 4](spektrum_05.svg)

![Spektrum, Ton 6 (5,0 kHz, −6,0 dBFS) · Pro-Q 4](spektrum_06.svg)

![THD und THD+N über dem Eingangspegel · Pro-Q 4](thd.svg)
