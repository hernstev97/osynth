# OSYNTH Clipper: Aliasing-Profil

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `clipper-alias-16x` |
| Kandidat | OSYNTH Clipper |
| Geöffnet als | `eigen:clipper` |
| Parameter „Überabtastung“ | 16× (normiert 0,8000) |
| Parameter „Eingang“ | 12,0 dB (normiert 0,7500) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 163 Samples (3,40 ms) |
| Testsignal | 29 Töne, Messfenster je 16384 Samples (341,3 ms) |

## Kennzahlen

Alias-Summe: alle Obertöne über der halben Abtastrate, die zurückfalten, zusammen und bezogen auf den Grundton. THD zählt nur die Obertöne unter der halben Abtastrate.

| Kennzahl | Wert | Wo |
|---|---:|---|
| 0,0 dBFS: größte Alias-Summe | −10,44 dB | 23,52 kHz |
| 0,0 dBFS: stärkste Alias-Linie | −11,14 dBc | Ton 23,52 kHz, Linie bei 22,57 kHz |
| 0,0 dBFS: höchster THD | −9,03 dB | 999,0 Hz |
| Unterschied links/rechts | digital null |  |

## Bilder

![Alias-Summe relativ zum Grundton · OSYNTH Clipper](alias_summe.svg)

![Stärkste Alias-Linie relativ zum Grundton · OSYNTH Clipper](alias_linie.svg)

![THD · OSYNTH Clipper](thd.svg)
