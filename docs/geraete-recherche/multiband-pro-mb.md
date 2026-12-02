# Multiband-Dynamik: Funktionsumfang des Vorbilds (FabFilter Pro-MB)

Stand: 02.12.2026, für OSY-61. Quellen sind das öffentliche Handbuch (alle 28 Seiten unter
`https://www.fabfilter.com/help/pro-mb/`), die Produktseite
(`https://www.fabfilter.com/products/pro-mb-multiband-compressor-plug-in`), die Parameterliste,
die das Plugin dem Host meldet (`docs/messungen/messplatz/osy87/promb-parameter.txt`) und
Messungen am Messplatz (`docs/messungen/messplatz/mb-multiband/`, drei Läufe). Keine Plugin-Datei wurde
gelesen oder zerlegt.

Kennzeichnung: **(B)** belegt durch Handbuch oder Parameterliste, **(M)** am Messplatz
gemessen, **(A)** angenommen.

## 1. Bänder

| Thema | Vorbild | Quelle |
|---|---|---|
| Anzahl | bis zu sechs, frei im Spektrum gesetzt | (B) `intro/about`, Produktseite |
| Lücken | Was kein Band abdeckt, bleibt unbearbeitet | (B) `using/display` |
| Bereich der Grenzen | 30 Hz bis 30 kHz, logarithmisch | (B) Parameterliste, (M) |
| Grenze am Rand | Ein Band ab 30 Hz hat unten keine Kante, eines bis 30 kHz oben keine | (M) |
| Mindestbreite | 0,8 Oktaven: 1000–1500 Hz eingestellt rechnet 1000–1741 Hz, die obere Grenze weicht | (M) |
| Flanken | je Grenze 6 bis 48 dB/Okt, stufenlos (Reglerweg: erstes Viertel 6–12, Rest 12–48); stufenlos gerechnet in Linear und Dynamic Phase, in Minimum Phase in Stufen von 12 dB/Okt | (B) `using/display`, (M) |
| Aneinanderstoßen | Bänder rasten aneinander ein und teilen sich die Kante; „Split“ und „Unsnap“ | (B) `using/display` |
| Zustand | je Band Enabled, Disabled (umgangen), Unused | (B) Parameterliste |
| Solo, Stumm | je Band, im Bild beim Überfahren | (B) `using/display` |

## 2. Regler je Band

| Regler | Bereich am Vorbild | Quelle |
|---|---|---|
| Art | Compress / Expand; mit dem Vorzeichen des Bereichs vier Arbeitsweisen (abwärts und aufwärts) | (B) `using/basicbandcontrols` |
| Schwelle | −90 … 0 dB (erstes Viertel −90 … −45, Rest 6 dB je Zehntel) | (M) Reglerweg |
| Bereich (Range) | −30 … +30 dB; begrenzt die Pegeländerung, das Vorzeichen wählt die Richtung | (B), (M) |
| Ratio | 1:1 … 100:1 (Reglerweg 1 · 1,1 · 1,38 · 2 · 2,75 · 4 · 7 · 10 · 100) | (M) |
| Knie | 0 … 48 dB; wirksam bis 30 dB | (M) |
| Attack, Release | 0 … 100 %; die Zeiten hängen vom Programm und von der Lage des Bands ab | (B) `using/basicbandcontrols`, (M) siehe Bericht |
| Lookahead | 0 … 20 ms je Band, dazu ein Schalter für alle | (B), (M) |
| Pegel | −30 … +30 dB | (M) |
| Balance | Pegel des Bands zwischen Mitte und Seite (nicht Links/Rechts) | (B) `using/basicbandcontrols`, (M) Reglerweg |
| Stereo-Kopplung | 0 … 100 %, darüber „nur Mitte“ bzw. „nur Seite“ 0 … 100 %; mischt die Amplituden der Kanäle am Detektor | (B) `using/expertbandcontrols`, (M) |
| Erkennung | Band oder frei (eigener Bereich 30 Hz … 30 kHz); frei und an der Sidechain mit −3 dB an der Grenze, sonst der Bandzweig der Weiche mit −6 dB | (B) `using/expertbandcontrols`, (M) |
| Quelle | eigenes Signal oder externe Sidechain | (B) `using/expertbandcontrols` |
| Abhören | das gefilterte, gekoppelte Signal, auf das das Band hört | (B) `using/expertbandcontrols` |

## 3. Regler für das ganze Gerät

| Regler | Vorbild | Quelle |
|---|---|---|
| Verarbeitungsmodus | Dynamic Phase (Vorgabe), Linear Phase, Minimum Phase | (B) `using/processingmode` |
| Überabtastung | Aus, 2×, 4×, linearphasig | (B) `using/oversampling`, Produktseite |
| Lookahead-Schalter | aus: keine Latenz in Dynamic und Minimum Phase | (B) `using/basicbandcontrols`, (M) |
| Mix | 0 … 200 %: skaliert die Pegeländerung (in dB), über 100 % verstärkt er sie | (B) `using/outputoptions`, (M) |
| Eingang, Ausgang | Pegel −∞ … +36 dB, dazu Panorama | (B), (M) Reglerweg |
| Analyzer | vor, nach, Sidechain; Auflösung, Tempo, Neigung 4,5 dB/Okt, Einfrieren | (B) `using/analyzer` |
| Anzeigebereich | ±3, ±6, ±12, ±30 dB | (B) `using/display` |

Zu den Modi sagt das Handbuch (B): Dynamic Phase teilt das Signal nicht auf, sondern
bearbeitet es mit dynamischen Filtern, hat keine Latenz, kein Vorschwingen und ändert die
Phase nur, solange der Pegel geändert wird; „alle Bänder stumm“ und Bänder Seite an Seite
verhalten sich dort etwas anders als bei einer echten Aufteilung. Linear Phase hat an jeder
Frequenz dieselbe Laufzeit, kostet aber Latenz und kann vorschwingen. Minimum Phase ist die
herkömmliche Weiche mit festen Phasendrehungen an den Grenzen, außer bei durchgehend
6 dB/Okt.

## 4. Was die Messung dazu ergeben hat

Die Zahlen und Kurven stehen im Abgleichsbericht
(`docs/messungen/messplatz/mb-multiband/bericht.md`). Die Befunde, die den Entwurf bestimmt
haben:

1. **Das Gesetz des Betrags.** Für ein Band mit dem Gain `g` gilt im linearphasigen Modus
   `|H| = 1 + (g − 1) · H(untere Kante) · T(obere Kante)` mit `T = 1 / (1 + (f/fc)^(Flanke/6))`
   und `H = 1 − T`, für jede Flanke, auch eine gebrochene, auf 0,02 dB. Minimum Phase folgt
   dem bei 12, 24, 36 und 48 dB/Okt auf 0,03 dB und rechnet jede andere Flanke wie die nächste
   davon (unter 9 dB/Okt wie 6). Dynamic Phase folgt dem Gesetz nur in der Bandmitte.
2. **Minimum Phase ist eine Linkwitz-Riley-Weiche** mit Phasenausgleich: Die Summe ist ein
   Allpass, je Kante 180° je 12 dB/Okt. 18 dB/Okt rechnet dort wie 24. 6 dB/Okt ist die Weiche
   erster Ordnung (Summe 1).
3. **Dynamic Phase arbeitet die Bänder nacheinander ab:** Zwei aneinanderstoßende Bänder mit
   je −6 dB ergeben an der gemeinsamen Kante −4,96 dB statt −5,99 dB. Jedes Band ist ein
   minimalphasiges Filter aus zwei Stufen, dessen Pole mit dem Gain nach außen wandern, bis
   die Bandmitte den Wert des Gesetzes hat; das Plateau ist nie tiefer als ein Viertel dieses
   Werts, stumm heißt −60 dB. Ein stummes Band von 200 Hz bis 2 kHz hat darum in der Mitte
   −33,8 dB und an den Grenzen −9,1 statt −6,0 dB (Bericht, Abschnitt 9.1).
4. **Der Detektor hört das Bandsignal** und misst die Spitze (ein Sinus mit 0 dBFS Spitze
   liest 0 dBFS). Das Knie ist quadratisch; der Bereich wird über der Schwelle weich
   erreicht (Knie von 12 dB), unter der Schwelle hart. Unter der Schwelle (Gate, Kompression
   aufwärts) ist der volle Bereich nach `36 / (Ratio − 1)` dB erreicht.
5. **Attack hat einen Pol, Release zwei**; nach einer kurzen Spitze fällt der zweite weg.
   Unter der Schwelle (Gate, Kompression aufwärts) schließt es rund 40 ms später. Mit
   eingeschaltetem Lookahead setzt die Regelung 0,4 bis 0,6 ms früher ein als ohne.
6. **Latenz bei 48 kHz:** Lookahead 960 Samples (20 ms), Linear Phase zusätzlich 3072 (64 ms),
   Überabtastung 34 (2×) bzw. 40 (4×).

## 5. Was die eigene Multiband-Dynamik davon hat

Gebaut ist alles aus Abschnitt 1 bis 3 außer: Panorama an Ein- und Ausgang, „Split“ und
„Unsnap“ als Bedienhandlung, die Einstellungen des Analyzers (Auflösung, Tempo, Neigung,
Einfrieren) und der Anzeigebereich. Das gehört in die Oberfläche im Aussehen des Vorbilds
(eigenes Paket); die Abgriffe für den Analyzer liefert das Gerät schon.

Abweichungen im Verhalten, jeweils mit Zahl, stehen im Abgleichsbericht, Abschnitt „Was
abweicht“. Die wichtigsten: Im Modus „Dynamisch“ treffen gebrochene und ungerade Flanken das
Vorbild bei −12 dB Bandpegel, bei anderen Pegeln auf 0,2 bis 1,3 dB; ein Band mit zwei
verschieden steilen Kanten weicht ab, wenn es tiefer als rund 20 dB abgesenkt wird.

## 6. Name

Im Programm heißt das Gerät „Multiband“ (`osynth_modell::MB_NAME`, eine Stelle). Alternativen
für Steven: „Multiband-Dynamik“ (genauer, aber lang für den Insert-Platz im Mixer),
„Band-Kompressor“, „Bänder“. Die Modi heißen „Dynamisch“, „Linear“ und „Minimal“.
