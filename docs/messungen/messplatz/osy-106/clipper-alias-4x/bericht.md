# OSYNTH Clipper: Aliasing-Profil

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `clipper-alias-4x` |
| Kandidat | OSYNTH Clipper |
| Geöffnet als | `eigen:clipper` |
| Parameter „Überabtastung“ | 4× (normiert 0,4000) |
| Parameter „Eingang“ | 12,0 dB (normiert 0,7500) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 160 Samples (3,33 ms) |
| Testsignal | 29 Töne, Messfenster je 16384 Samples (341,3 ms) |

## Kennzahlen

Alias-Summe: alle Obertöne über der halben Abtastrate, die zurückfalten, zusammen und bezogen auf den Grundton. THD zählt nur die Obertöne unter der halben Abtastrate.

| Kennzahl | Wert | Wo |
|---|---:|---|
| 0,0 dBFS: größte Alias-Summe | −10,74 dB | 23,52 kHz |
| 0,0 dBFS: stärkste Alias-Linie | −11,43 dBc | Ton 23,52 kHz, Linie bei 22,57 kHz |
| 0,0 dBFS: höchster THD | −9,00 dB | 2,52 kHz |
| Unterschied links/rechts | digital null |  |

## Bilder

![Alias-Summe relativ zum Grundton · OSYNTH Clipper](alias_summe.svg)

![Stärkste Alias-Linie relativ zum Grundton · OSYNTH Clipper](alias_linie.svg)

![THD · OSYNTH Clipper](thd.svg)
