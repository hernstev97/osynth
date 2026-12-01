# FabFilter Pro-Q 4 am Messplatz: Parameter und Verhalten

Stand 01.12.2026 (OSY-63, Paket Kandidaten). Gemessen mit dem Windows-VST3 über yabridge 5.1.1
und Wine 11.23, geladen wie in OSYNTH über `osynth-plugin-worker`, ohne Fenster:

```
vst3:~/.vst3/yabridge/FabFilter Pro-Q 4.vst3
```

Das Plugin meldet sich als „Pro-Q 4“ mit 736 Parametern. Alle Zahlen hier stammen aus dem Test
`proq4_ueber_wine` (`crates/osynth-messplatz/tests/kandidat_fremd.rs`) und aus Erkundungsläufen
mit demselben Kandidaten, bei 48 kHz und Blöcken von 512 Samples, wenn nichts anderes dasteht.

Die vollständige Liste (ID, Name, Stufen, Standard, Anzeige des Standardwerts) steht in
[`proq4-parameter.tsv`](proq4-parameter.tsv). Neu schreiben:

```
OSYNTH_MESSPLATZ_WINE=1 OSYNTH_MESSPLATZ_PROQ4_LISTE=<datei> \
  cargo test -p osynth-messplatz --test kandidat_fremd proq4 -- --nocapture
```

Spalten in allen Tabellen: „Stufen“ ist die Zahl der Schritte (0 = stufenlos, sonst liegt Stufe i
beim normierten Wert i / Stufen). „Standard“ ist der normierte Standardwert. „Anzeige über den
Bereich“ nennt bei gestuften Parametern alle Stufen der Reihe nach, bei stufenlosen die Anzeige
bei 0, 0,25, 0,5, 0,75 und 1.

## Ein Band einstellen, kurz

Band n (1 … 24), Parameter k: **ID = 23 · (n − 1) + k**.

```
parameter_setzen_text(23·(n−1) + 0, "Used")        // sonst wirkt das Band nicht
parameter_setzen_text(23·(n−1) + 5, "Bell")        // Art
parameter_setzen_text(23·(n−1) + 2, "1000 Hz")     // Frequenz
parameter_setzen_text(23·(n−1) + 3, "+6 dB")       // Gain
parameter_setzen_text(23·(n−1) + 4, "1")           // Q
parameter_setzen_text(23·(n−1) + 6, "24 dB/oct")   // Flanke (Cut, Shelf)
parameter_setzen_text(552, "Linear Phase")          // Phasenmodus, gilt für alle Bänder
parameter_setzen_text(553, "Medium")                // Auflösung im Modus Linear Phase
neu_starten()                                       // danach stehen Werte und Latenz
```

## Parameter eines Bands

Alle 24 Bänder sind gleich aufgebaut (Name, Stufen, Standard und Anzeige geprüft). Die Tabelle
zeigt Band 1; der Name beginnt im Plugin mit „Band n “.

| k | Name | Stufen | Standard | Anzeige Standard | Anzeige über den Bereich |
|---|---|---|---|---|---|
| 0 | Used | 1 | 0 | Unused | 2 Stufen: Unused · Used |
| 1 | Enabled | 1 | 1 | Enabled | 2 Stufen: Disabled · Enabled |
| 2 | Frequency | 0 | 0.575188 | 1000.0 Hz | stufenlos: 10.000 Hz · 74.008 Hz · 547.72 Hz · 4053.6 Hz · 30000 Hz |
| 3 | Gain | 0 | 0.5 | 0.00 dB | stufenlos: -30.00 dB · -15.00 dB · 0.00 dB · +15.00 dB · +30.00 dB |
| 4 | Q | 0 | 0.5 | 1.000 | stufenlos: 0.025 · 0.158 · 1.000 · 6.325 · 40.00 |
| 5 | Shape | 9 | 0 | Bell | 10 Stufen: Bell · Low Shelf · Low Cut · High Shelf · High Cut · Notch · Band Pass · Tilt Shelf · Flat Tilt · All Pass |
| 6 | Slope | 0 | 0.2 | 12 dB/oct | stufenlos: 0 dB/oct · 15.0 dB/oct · 30 dB/oct · 60 dB/oct · Brickwall |
| 7 | Stereo Placement | 4 | 0.5 | Stereo | 5 Stufen: Left · Right · Stereo · Mid · Side |
| 8 | Speakers | 14 | 0.071429 | All (excl. LFE) | 15 Stufen: All Speakers · All (excl. LFE) · LFE · Center · L/R (Front) · Lc/Rc (Front Center) · Lss/Rss (Surround Side) · Ls/Rs (Surround) · Lsr/Rsr (Surround Rear) · Cs or S (Center Surround) · Lts/Rts (Top Surround) · L/C/R (Front + Center) · Lw/Rw (Wide) · Ltf/Rtf (Top Surround Front) · Ltr/Rtr (Top Surround Rear) |
| 9 | Dynamic Range | 0 | 0.5 | 0.00 dB | stufenlos: -30.00 dB · -15.00 dB · 0.00 dB · +15.00 dB · +30.00 dB |
| 10 | Dynamics Enabled | 1 | 1 | Dynamics Enabled | 2 Stufen: Dynamics Disabled · Dynamics Enabled |
| 11 | Dynamics Auto | 1 | 1 | Dynamics Manual | 2 Stufen: Dynamics Auto · Dynamics Manual |
| 12 | Threshold | 0 | 0.666667 | -20.0 dB | stufenlos: -90.0 dB · -45.0 dB · -30.0 dB · -15.0 dB · Auto |
| 13 | Attack | 0 | 0.5 | 50.0% | stufenlos: 0.00% · 25.0% · 50.0% · 75.0% · 100% |
| 14 | Release | 0 | 0.5 | 50.0% | stufenlos: 0.00% · 25.0% · 50.0% · 75.0% · 100% |
| 15 | External Side Chain | 1 | 0 | Off | 2 Stufen: Off · On |
| 16 | Side Chain Filtering | 1 | 0 | Band | 2 Stufen: Band · Free |
| 17 | Side Chain Low Frequency | 0 | 0 | 10.000 Hz | stufenlos: 10.000 Hz · 66.874 Hz · 447.21 Hz · 2990.7 Hz · 20000 Hz |
| 18 | Side Chain High Frequency | 0 | 1 | 20000 Hz | stufenlos: 10.000 Hz · 66.874 Hz · 447.21 Hz · 2990.7 Hz · 20000 Hz |
| 19 | Side Chain Audition | 1 | 0 | Disabled | 2 Stufen: Disabled · Enabled |
| 20 | Spectral Enabled | 1 | 0 | Disabled | 2 Stufen: Disabled · Enabled |
| 21 | Spectral Density | 0 | 0.5 | 50.0% | stufenlos: 0.00% · 25.0% · 50.0% · 75.0% · 100% |
| 22 | Solo | 1 | 0 | Disabled | 2 Stufen: Disabled · Enabled |

Dazu je Band „Band n Spectral Tilt“ auf **ID 576 + (n − 1)**: 1 Stufe, Standard 0, Off · On.

## Globale Parameter

| ID | Name | Stufen | Standard | Anzeige Standard | Anzeige über den Bereich |
|---|---|---|---|---|---|
| 552 | Processing Mode | 2 | 0 | Zero Latency | 3 Stufen: Zero Latency · Natural Phase · Linear Phase |
| 553 | Processing Resolution | 4 | 0.25 | Medium | 5 Stufen: Low · Medium · High · Very High · Maximum |
| 554 | Character | 2 | 0 | Clean | 3 Stufen: Clean · Subtle · Warm |
| 555 | Gain Scale | 0 | 0.5 | 100.0% | stufenlos: 0.000% · 50.00% · 100.0% · 150.0% · 200.0% |
| 556 | Output Level | 0 | 0.5 | 0.00 dB | stufenlos: -INF dB · -18.00 dB · 0.00 dB · +18.00 dB · +36.00 dB |
| 557 | Output Pan | 0 | 0.5 | Left: 0 dB / Right: 0 dB | stufenlos: Left: 0 dB / Right: -INF dB · Left: 0 dB / Right: -6.02 dB · Left: 0 dB / Right: 0 dB · Left: -6.02 dB / Right: 0 dB · Left: -INF dB / Right: 0 dB |
| 558 | Output Pan Mode | 1 | 0 | Left/Right | 2 Stufen: Left/Right · Mid/Side |
| 559 | Bypass | 1 | 0 | Not Bypassed | 2 Stufen: Not Bypassed · Bypassed |
| 560 | Output Invert Phase | 1 | 0 | Normal | 2 Stufen: Normal · Inverted |
| 561 | Auto Gain | 1 | 0 | Off | 2 Stufen: Off · On |
| 562 | Analyzer Show Pre-Processing | 1 | 1 | Enabled | 2 Stufen: Disabled · Enabled |
| 563 | Analyzer Show Post-Processing | 1 | 1 | Enabled | 2 Stufen: Disabled · Enabled |
| 564 | Analyzer Show External Spectrum | 1 | 0 | Disabled | 2 Stufen: Disabled · Enabled |
| 565 | Analyzer External Spectrum | 65537 | 0 | -1 | 65538 Stufen, ganze Zahlen -1 … 65536 |
| 566 | Analyzer Range | 2 | 0.5 | 90 dB | 3 Stufen: 60 dB · 90 dB · 120 dB |
| 567 | Analyzer Resolution | 3 | 0.666667 | High | 4 Stufen: Low · Medium · High · Maximum |
| 568 | Analyzer Speed | 4 | 0.5 | Medium | 5 Stufen: Very Slow · Slow · Medium · Fast · Very Fast |
| 569 | Analyzer Tilt | 4 | 0.75 | 4.5 dB/oct | 5 Stufen: 0 dB/oct · 1.5 dB/oct · 3 dB/oct · 4.5 dB/oct · 6 dB/oct |
| 570 | Analyzer Freeze | 1 | 0 | Off | 2 Stufen: Off · On |
| 571 | Analyzer Show Collisions | 1 | 1 | Enabled | 2 Stufen: Disabled · Enabled |
| 572 | Spectrum Grab | 1 | 1 | Enabled | 2 Stufen: Disabled · Enabled |
| 573 | Display Range | 3 | 0.666667 | 12 dB | 4 Stufen: 3 dB · 6 dB · 12 dB · 30 dB |
| 574 | Receive Midi | 1 | 0 | Enabled | 2 Stufen: Enabled · Disabled |
| 575 | Solo Gain | 0 | 0.5 | 0.000 | stufenlos: -20.000 · -10.000 · 0.000 · 10.000 · 20.000 |

## Übrige IDs

Ab ID 1073741824 (0x40000000) folgen 136 Parameter, die nicht zum Klang gehören und für
Messungen nicht gesetzt werden: „Host Bypass“ (1073741824), dreimal „Internal“, „Pitch Bend“,
„Channel Pressure“ und 130 „MIDI CC“ (bis 1073741959). Ihre Anzeige ist „-“.

## Was beim Setzen gelernt wurde

### Band einschalten

- **„Used“ (k = 0) schaltet ein Band ein.** Ohne „Used“ wirkt nichts: Gain +6 dB allein ergibt
  bei 1 kHz 0,0000 dB, und „Used“ bleibt „Unused“. Das Plugin legt das Band also nicht von
  selbst an, wenn man einen seiner Parameter setzt.
- „Enabled“ (k = 1) steht schon auf „Enabled“. Mit „Disabled“ ist das Band da, aber aus
  (gemessen 0,0000 dB).
- Ein neu eingeschaltetes Band ist eine Glocke bei 1000 Hz, 0 dB, Q 1, Stereo.
- „Dynamics Enabled“ (k = 10) steht auf an, wirkt aber erst mit „Dynamic Range“ (k = 9) ungleich
  0 dB. Für statische Messungen muss man beide nicht anfassen.
- Gemessen, ein Band, Glocke 1 kHz, +6 dB, Q 1, Zero Latency: 1 kHz +6,0000 dB, 100 Hz
  +0,129 dB, 10 kHz +0,122 dB. Ohne Band kommt ein Impuls unverändert und unverzögert heraus.

### Art, Flanke, Phasenmodus

- **Art: „Shape“ (k = 5)**, 10 Stufen, normiert i / 9: Bell (0), Low Shelf (1), Low Cut (2),
  High Shelf (3), High Cut (4), Notch (5), Band Pass (6), Tilt Shelf (7), Flat Tilt (8),
  All Pass (9).
- **Flanke: „Slope“ (k = 6)**, stufenlos. Bis 0,6 linear mit 60 dB/oct je Einheit (0,1 = 6,
  0,2 = 12, 0,4 = 24, 0,6 = 36 dB/oct), danach 0,65 = 42, 0,7 = 48, 0,75 = 60, 0,8 = 72,
  0,85 = 84, 0,9 = 96 dB/oct, ab 0,95 „Brickwall“. Zwischenwerte gehen („13.5 dB/oct“).
- **Phasenmodus: „Processing Mode“ (552)**: Zero Latency (0), Natural Phase (0,5),
  Linear Phase (1). **„Processing Resolution“ (553)** wählt die Länge im Modus Linear Phase:
  Low (0), Medium (0,25), High (0,5), Very High (0,75), Maximum (1). Bei Natural Phase ändert
  sie die Latenz nicht.
- Kanal je Band: „Stereo Placement“ (k = 7): Left, Right, Stereo, Mid, Side.
- Für alle Bänder zusammen: „Gain Scale“ (555, 0 … 200 %, Standard 100 %), „Output Level“
  (556), „Auto Gain“ (561, Standard Off), „Character“ (554, Standard Clean).

### Normierte Werte

| Parameter | Zusammenhang |
|---|---|
| Frequency | logarithmisch 10 Hz … 30 kHz: normiert = ln(f / 10) / ln(3000). 1000 Hz = 0,575188 |
| Gain, Dynamic Range | linear −30 … +30 dB: normiert = 0,5 + dB / 60 |
| Q | logarithmisch 0,025 … 40: normiert = ln(Q / 0,025) / ln(1600). Q 1 = 0,5 |
| Gain Scale | linear 0 … 200 %: normiert = Prozent / 200 |
| Output Level | 0 = −INF, 0,25 = −18 dB, 0,5 = 0 dB, 1 = +36 dB; darunter nicht linear |
| Threshold | −90 dB (0) … −6 dB (0,9), stückweise linear, 1 = „Auto“ |

Die Werte sind im Plugin 32-Bit-Zahlen: Für +6 dB liefert es 0,6000000238.

### Text in Werte

Das Plugin rechnet Text selbst um (`getParamValueByString`, auch über yabridge), aber nicht
jeden:

| Text | Plugin selbst | Messplatz |
|---|---|---|
| „1000 Hz“, „1000“, „2 kHz“, „12.345 kHz“ (Frequency) | ja | übernimmt den Wert |
| „+6 dB“, „6“, „6.00 dB“ (Gain) | ja | übernimmt den Wert |
| „2.000“, „0.7071“ (Q) | ja (Anzeige danach „0.707“) | übernimmt den Wert |
| „Bell“, „bell“, „Low Shelf“, „Mid“, „Linear Phase“ (Stufen) | ja | übernimmt den Wert |
| „24“ (Slope), „-20“ (Threshold) | ja | übernimmt den Wert |
| „24 dB/oct“ (Slope), „-20 dB“ (Threshold) | nein, mit Einheit lehnt es ab | fragt noch einmal nur mit der Zahl |
| „Brickwall“ (Slope), „Auto“ (Threshold) | nein | findet das Wort am Ende des Bereichs |
| „-INF dB“ (Output Level) | ja (normiert 0,00002) | übernimmt den Wert |

Der Messplatz prüft jede Antwort an der Anzeige (`getParamStringByValue`) und merkt sich den
gesetzten Wert mit dieser Anzeige. Eine Umrechnung kostet über Wine etwa 0,1 ms.

Vorsicht bei „Shape“: Auf den Text „1“ antwortet das Plugin mit „Bell“ (Stufe 0), es zählt
also ab 1. Die Prüfung an der Anzeige lässt das nicht durch („1“ ist nicht „Bell“), und der
Messplatz meldet einen Fehler. Arten immer mit Namen setzen oder normiert mit i / 9.

### Gleiten und Einlaufzeit

Ein Parameter springt nicht: Gain von +6 auf +12 dB ohne Neustart ist nach 77 ms auf 0,01 dB
am Ziel (1-kHz-Ton). Die Einlaufzeit von 1 s nach `neu_starten` reicht also reichlich.

### Start

| Vorgang | Dauer |
|---|---|
| erster Start in einer Sitzung (Wine-Server lief schon) | 2,9 s |
| jeder weitere Prozessstart bis „bereit“ | 0,18 … 0,24 s |
| `neu_starten` mit echtem Neustart und 1 s Einlaufzeit | 0,19 … 0,28 s |
| `neu_starten` in der schnellen Betriebsart, 1 s Einlaufzeit | 4 … 7 ms |

Ein kalter Start (kein Wine-Server) wurde nicht gemessen, weil der Wine-Server während der
Arbeit durchgehend lief; nach den Angaben im Auftrag dauert er bis etwa 10 s.

### Latenz je Phasenmodus

Gemeldete Latenz in Samples. In jedem Fall liegt die Spitze der Impulsantwort genau bei der
gemeldeten Latenz.

| Modus | 44,1 kHz | 48 kHz | 88,2 kHz | 96 kHz |
|---|---|---|---|---|
| Zero Latency | 0 | 0 | 0 | 0 |
| Natural Phase (jede Auflösung) | 320 | 320 | 320 | 320 |
| Linear Phase, Low | 3072 | 3072 | 6144 | 6144 |
| Linear Phase, Medium | 5120 | 5120 | 10240 | 10240 |
| Linear Phase, High | 9216 | 9216 | 18432 | 18432 |
| Linear Phase, Very High | 17408 | 17408 | 34816 | 34816 |
| Linear Phase, Maximum | 66560 | 66560 | 133120 | 133120 |

Das Plugin meldet die neue Latenz, während der Block mit dem Parameter gerechnet wird. Der
Plugin-Prozess trägt sie beim nächsten Durchlauf seines Hauptthreads ein; `neu_starten` wartet
darauf. In 24 Wechseln stand der neue Wert jedes Mal nach der ersten Anfrage an den
Hauptthread. Direkt nach `neu_starten` stimmt `latenz()` also, auch ohne Einlaufzeit.

„Linear Phase, Maximum“ hat bei 48 kHz 1,39 s Latenz. Ein Testsignal muss um diese Länge
länger sein (das Verfahren hängt die gemeldete Latenz ohnehin an).

### Rechenzeit

Median je Block von 512 Samples bei 48 kHz, ein Band, im Plugin-Prozess gemessen (`plugin_ns`,
einschließlich des Wegs zu Wine): Zero Latency um 30 µs, Natural Phase um 100 µs, Linear Phase
50 µs (Low) bis 140 µs (Maximum). Der Block, in dem der Modus auf Linear Phase/Maximum
wechselt, braucht einmalig etwa 20 ms.

### Wiederholbarkeit

Eine Sekunde Rauschen und danach Stille für die Latenz, ein Band (Glocke +6 dB), je drei Läufe
mit echtem Neustart und drei in der schnellen Betriebsart. Angegeben ist die größte Abweichung
zweier Läufe in einem Sample.

| Modus | echter Neustart gegen echten Neustart | schnelle Betriebsart gegen echten Neustart | schnell gegen schnell |
|---|---|---|---|
| Zero Latency | bitgleich | bitgleich | bitgleich |
| Natural Phase | bitgleich | bitgleich | bitgleich |
| Linear Phase, Low | bitgleich | 3,6 · 10⁻¹⁵ | 3,6 · 10⁻¹⁵ |
| Linear Phase, Medium | bitgleich | 3,6 · 10⁻¹⁵ | 3,6 · 10⁻¹⁵ |
| Linear Phase, Maximum | bitgleich | 3,6 · 10⁻¹⁵ | 3,6 · 10⁻¹⁵ |

Mit echtem Neustart ist Pro-Q 4 in allen Modi auf das Bit wiederholbar. In der schnellen
Betriebsart bleibt im Modus Linear Phase ein Rest von 3,6 · 10⁻¹⁵ (−289 dBFS): klanglich
nichts, aber nicht mehr Byte für Byte gleich. Für die Prüfreihe gilt deshalb der echte Neustart.

Die schnelle Betriebsart rechnet Stille für die Latenz plus die Einlaufzeit. Ohne den Anteil
für die Latenz kam im Modus Linear Phase/Maximum (1,39 s Latenz, 1 s Einlaufzeit) noch Signal
des vorigen Laufs heraus.

### Zustand

`GetState`/`SetState` gehen. Der Zustand mit einem Band hat 2766 Bytes; in einem zweiten Prozess
gesetzt, zeigt das Plugin dieselben Werte und dieselbe Latenz. Der Zustand selbst liegt nicht
im Repo, nur sein SHA-256 steht in den Messdaten.

### Aufräumen

Endet der Plugin-Prozess hart (SIGKILL), lässt yabridge je Start einen Socket-Ordner
`yabridge-FabFilter Pro-Q 4-…` unter `$XDG_RUNTIME_DIR` liegen. Der Messplatz beendet den
Prozess deshalb über `Quit` (5 ms), dann räumt yabridge selbst auf.
