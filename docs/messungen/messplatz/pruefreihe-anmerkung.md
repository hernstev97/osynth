## Verlauf der Abnahme

**Erster voller Lauf, 01.12.2026: nicht bestanden.** 12 von 4598 Prüfungen lagen außerhalb der
Grenzen, alle bei einem Filter: Glocke 30 Hz, Q 10, +18 dB, bei allen drei Abtastraten (Betrag
bis 0,0092 dB neben dem Soll, Phase 0,055°). Ursache war die Prüfreihe, nicht die Auswertung:
Diese Glocke klingt mit einer Zeitkonstante von 0,3 s aus (Güte der Pole = Q · 10^(gain/40) =
28), das Messfenster war 2 s lang, die Impulsantwort also abgeschnitten. Der Messplatz hat das
selbst gemeldet: „Abklingen im Messfenster −78 dB“ statt höchstens −140 dB.

Änderung danach: Das Fenster für Glocken richtet sich nach ihrer Zeitkonstante (20
Zeitkonstanten, mindestens 2 s; für diese Glocke 6 s). Grenzen und Auswertung blieben
unverändert. Der Bericht oben ist der Lauf nach dieser Änderung.

Für echte Messungen heißt das: Bei schmalen, tiefen Filtern muss das Fenster lang genug sein.
Der Bericht jeder Messung warnt, wenn die Antwort im Fenster nicht abgeklungen ist.

**Erweiterung, 02.12.2026 (Auftrag 0291).** Sieben Messarten sind dazugekommen: Zeitverhalten
dynamischer Bänder (auch mit Auslöser an der Sidechain), Kanäle, True Peak, Lautheit, Vor- und
Nachschwingen, Summe der Frequenzweichen, Aliasing-Profil mit Zweiton (Abschnitte 10 bis 16
oben). Die Fälle der Abschnitte 1 bis 5 sind unverändert: Alle 3932 Dateien, die der Lauf vom
01.12. dafür schrieb (Rohaufnahmen, JSON, Bilder, Berichte, Ergebnisse der Python-Rechnung),
sind nach dem Umbau Byte für Byte dieselben.

Der erste Probelauf der neuen Fälle (kleine Auswahl, ohne Python) bestand 589 von 598
Prüfungen. Die neun Ausreißer hatten vier Ursachen im Verfahren, keine in den Grenzen; was
geändert wurde, steht in `messplatz-verfahren.md` unter „Präzisierungen aus dem Bau der
Messarten 8 bis 14“ und in `messplatz-toleranzen.md` unter „Änderungen“.

Was es nicht gibt: ein Prüfgerät „dieselbe Kennlinie, ideal bandbegrenzt“ (ohne Aliasing). Dafür
bräuchte das Prüfgerät eine eigene Überabtastung, deren Filter selbst Grenzen hat; die
Aliasing-Messung ist stattdessen an Kubik und Clip gegen die Formel und an der Durchleitung
(keine Produkte) geprüft. Schmalbandiges Rauschen als Auslöser der Band-Messung gibt es ebenfalls
nicht, nur Töne. Von den Fällen aus EBU Tech 3341 fehlen 6 (5.0), 7 und 8 (Aufnahmen der EBU),
10, 11, 13, 14 und 20 bis 23.

## Beispiele

Bilder aus dem Lauf. Die ersten sechs zeigen Messung und Sollwert übereinander.

Glocke 1 kHz, Q 4, +18 dB bei 48 kHz, und die Abweichung vom Soll:

![Glocke, Betrag](messungen/messplatz/pruefreihe/glocke_betrag.svg)

![Glocke, Abweichung vom Soll](messungen/messplatz/pruefreihe/glocke_abweichung.svg)

Hochpass 200 Hz, 48 dB je Oktave:

![Hochpass, Betrag](messungen/messplatz/pruefreihe/hochpass_betrag.svg)

Harter Clip bei ±0,5, Ton 5 kHz mit 0 dBFS: Obertöne und die Anteile, die über der halben
Abtastrate liegen und zurückfalten:

![Clip, Spektrum](messungen/messplatz/pruefreihe/clip_spektrum.svg)

Kompressor-Prüfgerät, Schwelle −30 dB, Ratio 4, Knie 6 dB: Kennlinie und Pegelsprünge.

![Kompressor, Kennlinie](messungen/messplatz/pruefreihe/kompressor_kennlinie.svg)

![Kompressor, Verstärkung über der Zeit](messungen/messplatz/pruefreihe/kompressor_verlauf.svg)

Vergleich zweier Glocken mit 6,0 und 6,5 dB:

![Vergleich](messungen/messplatz/pruefreihe/vergleich_betrag.svg)

Aus den Messarten von Auftrag 0291. Bandkompressor, Auslöser an der Sidechain: Verstärkung des
Messtons über der Zeit.

![Band, Verlauf](messungen/messplatz/pruefreihe/band_verlauf.svg)

Linearphasiger Tiefpass 200 Hz: Hüllkurve je Oktavband, Zeit 0 ist die Hauptspitze. Das
Vorschwingen liegt links davon.

![Vor-Echo je Band](messungen/messplatz/pruefreihe/vorecho_baender.svg)

Programmsignal: Momentan-Lautheit (Testsignal und Antwort der Durchleitung liegen übereinander).

![Lautheit](messungen/messplatz/pruefreihe/lautheit_momentan.svg)

Harter Clip bei ±0,5: True Peak je 20 ms; der Ausgang liegt über der Clip-Grenze von −6,02 dBFS.

![True Peak](messungen/messplatz/pruefreihe/spitzen_clip.svg)

## Nachstellen

```
tools/messplatz-gegenprobe/einrichten.sh
OSYNTH_THIRD_PARTY=$PWD/third_party cargo build --release \
    -p osynth-messplatz -p osynth-messplatz-pruefplugin -p osynth-plugin-worker
target/release/osynth-messplatz pruefreihe --aus target/messplatz/pruefreihe \
    --stand "<Datum>" --bericht docs/messplatz-pruefung.md \
    --anmerkung docs/messungen/messplatz/pruefreihe-anmerkung.md
```

Der Lauf dauert etwa drei Minuten (zwei Läufe mit Vergleich) und legt je Lauf rund 3 GB Rohaufnahmen unter
`target/` ab (nicht im Repo). Jeder Fall hat dort seinen Ordner mit Bericht, Bildern,
`daten.json` und `gegenprobe.json`.
