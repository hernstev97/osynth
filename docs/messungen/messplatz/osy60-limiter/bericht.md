# OSY-60: Messbericht OSYNTH Limiter im Vergleich zu FabFilter Pro-L 2

Stand: 01.12.2026. Alle Messungen offline und stumm mit `osynth-messplatz` (48 kHz, Blockgröße 512 Samples).
Referenzdaten Pro-L 2 aus OSY-87 (`docs/messungen/messplatz/osy87-bericht.md`).

## 1. Statische Kennlinie (`Verstärkung +12 dB`, `Deckel −1,0 dBTP`, 1 kHz)

Direkter Messplatz-Vergleich (`vergleich-kennlinie-prol2-modern/vergleich.md`) gegen Pro-L 2 `Modern`:

| Kennzahl | Abweichung OSYNTH Limiter `Klar` − Pro-L 2 `Modern` |
|---|---:|
| Größte Abweichung (−30…0 dBFS) | **0,034 dB** (bei −2,0 dBFS) |
| Mittlere Abweichung (RMS) | **0,020 dB** |
| Ratio-Abweichung | **0,000000** |
| Aufholung (linearer Bereich) | **+0,001 dB** |

## 2. Obertöne & Aliasing bei 6 dB Begrenzung (`Eingang −6 dBFS`, `Verstärkung +12 dB`, `Deckel −1,0 dBTP`)

| Kandidat & Einstellung | 100 Hz THD | 1 kHz THD | 1 kHz Alias | 5 kHz THD | 5 kHz Alias |
|---|---:|---:|---:|---:|---:|
| **OSYNTH Limiter · Klar (Aus)** | −67,0 dB | **−180,7 dB** | **−129,9 dB** | **−196,3 dB** | **−126,4 dB** |
| Pro-L 2 · Modern (Off) *(Ref. OSY-87)* | – | −115,0 dB | −89,7 dB | −135,6 dB | −61,4 dB |
| **OSYNTH Limiter · Laut (Aus)** | −23,4 dB | −23,7 dB | −81,9 dB | −26,8 dB | −40,1 dB |
| **OSYNTH Limiter · Laut (4×)** | −23,4 dB | −23,6 dB | **−112,1 dB** *(−30,2 dB)* | −23,6 dB | −41,1 dB |

## 3. Latenz, True Peak & CPU-Last

- **Latenz (PDC):** Fest **240 Samples (5,00 ms)** bei 48 kHz (Verstellen von `Lookahead` 0…5 ms verändert die Latenz nicht, knackfrei; Umgehen ist latenzgleich ausgerichtet).
- **True Peak:** 4×-Intersample-Peak-Detektor (`WahreSpitze`) + Brickwall-Deckel hält auch 12-kHz-Intersample-Bursts (+3,01 dBTP) und plötzliche Vollpegel-Impulse bei +18 dB Gain unter dem eingestellten Deckel.
- **CPU-Last (512 Samples @ 48 kHz):** Median **62,5 µs (0,59 %)**, 99 % 81,7 µs (0,77 %) — rund **2,4× schneller** als Pro-L 2 (`153,2 µs`, 1,44 %).
- **Echtzeit:** Vollständig mit `assert_no_alloc`, Blockgröße 1 und ein-/beidseitiger NaN/Inf-Selbstheilung geprüft (`crates/osynth-geraete/tests/limiter.rs`).
