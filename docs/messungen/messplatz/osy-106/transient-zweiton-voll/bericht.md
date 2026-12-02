# OSYNTH Transient-Shaper: Zweiton

## Was gemessen wurde

| Was | Wert |
|---|---|
| Fall | `transient-zweiton-voll` |
| Kandidat | OSYNTH Transient-Shaper |
| Geöffnet als | `eigen:transient` |
| Parameter „Anschlag“ | 100 % (normiert 1,0000) |
| Parameter „Ausklang“ | 100 % (normiert 1,0000) |
| Abtastrate | 48000 Hz |
| Blockgröße | 512 Samples |
| Gemeldete Latenz | 72 Samples (1,50 ms) |
| Testsignal | zwei Töne: 18000 Hz mit −6,0 dBFS und 19000 Hz mit −6,0 dBFS, Messfenster 65536 Samples |

## Kennzahlen

dBc heißt: bezogen auf den stärkeren der beiden Töne am Ausgang. Faltprodukte liegen rechnerisch über der halben Abtastrate und erscheinen gespiegelt darunter.

| Kennzahl | Wert | Wo |
|---|---:|---|
| Ton A am Ausgang | −3,44 dBFS | 18,00 kHz, Eingang −6,0 dBFS |
| Ton B am Ausgang | −3,44 dBFS | 19,00 kHz, Eingang −6,0 dBFS |
| Differenzton f_B − f_A | −154,79 dBc | 999,8 Hz |
| Produkte 3. Ordnung neben den Tönen (2f_A − f_B, 2f_B − f_A), das stärkere | −70,22 dBc |  |
| Summe der Produkte unter der halben Abtastrate | −67,10 dBc |  |
| Summe der Faltprodukte (Aliasing) | −87,18 dBc |  |
| Stärkstes Faltprodukt | −87,81 dBc | 4·f_A + 3·f_B bei 15,00 kHz |
| Rest (weder Ton noch Produkt) | −56,90 dBc |  |
| Unterschied links/rechts | digital null |  |

## Bilder

![Töne und Mischprodukte · OSYNTH Transient-Shaper](produkte.svg)
