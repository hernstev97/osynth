**A. Reine Kosten der Trennung** (Echo-Prozess ohne Plugin: Block hin, kopieren, zurück)

| Puffer (Blockdauer) | Tiefschlaf-Sperre | Rundlauf Median | p99 | Maximum | verpasste Blöcke | Aussetzer (xruns) |
|---|---|---|---|---|---|---|
| 64 (1.33 ms) | nein | 4.5 µs | 24 µs | 92 µs | 0 von 8251 | 0 |
| 64 (1.33 ms) | ja (20 µs) | 4.9 µs | 16 µs | 86 µs | 0 von 8247 | 0 |
| 128 (2.67 ms) | nein | 6.1 µs | 112 µs | 182 µs | 0 von 4124 | 0 |
| 128 (2.67 ms) | ja (20 µs) | 8.3 µs | 18 µs | 56 µs | 0 von 4123 | 0 |
| 256 (5.33 ms) | nein | 10.2 µs | 94 µs | 146 µs | 0 von 2062 | 0 |
| 256 (5.33 ms) | ja (20 µs) | 9.0 µs | 21 µs | 59 µs | 0 von 2062 | 0 |

**B. Serum 2 (VST3) und Dragonfly Hall (CLAP), je eigener Prozess, parallel angestoßen**

| Puffer | Tiefschlaf-Sperre | Serum Rechenzeit Median / max | Dragonfly Rechenzeit Median / max | ganzer Audio-Block p99 / max | Anteil an Blockdauer (max) | verpasst | xruns | CPU Engine / Serum / Dragonfly (% eines Kerns) |
|---|---|---|---|---|---|---|---|---|
| 64 | nein | 17 / 276 µs | 27 / 129 µs | 122 / 294 µs | 22 % | 0 | 0 | 3.4 / 2.5 / 3.5 |
| 64 | ja | 39 / 456 µs | 50 / 133 µs | 140 / 503 µs | 38 % | 0 | 0 | 4.0 / 3.9 / 4.3 |
| 128 | nein | 33 / 320 µs | 47 / 122 µs | 260 / 426 µs | 16 % | 0 | 0 | 2.2 / 2.6 / 2.5 |
| 128 | ja | 56 / 481 µs | 105 / 209 µs | 249 / 523 µs | 20 % | 0 | 0 | 2.7 / 2.9 / 4.4 |
| 256 | nein | 132 / 681 µs | 237 / 402 µs | 477 / 829 µs | 16 % | 0 | 0 | 1.8 / 3.5 / 4.7 |
| 256 | ja | 120 / 711 µs | 220 / 352 µs | 617 / 810 µs | 15 % | 0 | 0 | 2.2 / 2.9 / 4.1 |

**C. Acht Plugin-Prozesse gleichzeitig** (je 50 µs künstliche Last, parallel angestoßen; nacheinander wären es mindestens 400 µs)

| Puffer | Tiefschlaf-Sperre | ganzer Audio-Block Median / p99 / max | Anteil an Blockdauer (max) | verpasst | xruns |
|---|---|---|---|---|---|
| 64 | nein | 72 / 140 / 196 µs | 15 % | 0 | 0 |
| 64 | ja | 69 / 94 / 200 µs | 15 % | 0 | 0 |
| 128 | nein | 102 / 208 / 350 µs | 13 % | 0 | 0 |
| 128 | ja | 109 / 155 / 256 µs | 10 % | 0 | 0 |
| 256 | nein | 164 / 247 / 336 µs | 6 % | 0 | 0 |
| 256 | ja | 132 / 181 / 242 µs | 5 % | 0 | 0 |
