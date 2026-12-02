# OSYNTH Clipper: Aliasing-Profil

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `clipper-alias-aus` |
| Kandidat | OSYNTH Clipper |
| Geöffnet als | `eigen:clipper` |
| Parameter „Überabtastung“ | Aus (normiert 0,0000) |
| Parameter „Eingang“ | 12,0 dB (normiert 0,7500) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 0 Samples (0 µs) |
| Testsignal | 29 Töne, Messfenster je 16384 Samples (341,3 ms) |

## Kennzahlen

Alias-Summe: alle Obertöne über der halben Abtastrate, die zurückfalten, zusammen und bezogen auf den Grundton. THD zählt nur die Obertöne unter der halben Abtastrate.

| Kennzahl | Wert | Wo |
|---|---:|---|
| 0,0 dBFS: größte Alias-Summe | −9,03 dB | 8,98 kHz |
| 0,0 dBFS: stärkste Alias-Linie | −10,30 dBc | Ton 14,25 kHz, Linie bei 5,24 kHz |
| 0,0 dBFS: höchster THD | −9,03 dB | 999,0 Hz |
| Unterschied links/rechts | digital null |  |

## Bilder

![Alias-Summe relativ zum Grundton · OSYNTH Clipper](alias_summe.svg)

![Stärkste Alias-Linie relativ zum Grundton · OSYNTH Clipper](alias_linie.svg)

![THD · OSYNTH Clipper](thd.svg)
