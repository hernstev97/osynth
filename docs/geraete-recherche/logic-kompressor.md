# Recherche: Compressor von Logic Pro als Vorbild für den OSYNTH-Kompressor

Stand: 1. Dezember 2026. Ausgewertet wurden nur öffentliche Quellen: Apples Handbücher, Fachartikel, Forenbeiträge, Messungen Dritter und die Handbücher der Hardware-Vorbilder. Kein Dekompilieren, keine Plugin-Dateien, keine eigenen Messungen an Logic.

## Lesehinweise

Jede Aussage trägt eine von vier Kennzeichnungen:

- **belegt** – steht so in der verlinkten Quelle (Handbuch, Herstellerangabe, Artikel).
- **Messung Dritter** – jemand hat es am Plugin gemessen oder systematisch beobachtet und veröffentlicht.
- **Annahme** – meine Schlussfolgerung aus den Quellen, nicht selbst belegt.
- **nicht belegt** – trotz Suche keine Quelle gefunden.

Drei Quellen tragen den größten Teil der Befunde zum Verhalten:

1. Das „Cheat Sheet“ v1.9 von Holger Lagerfeldt (2023) mit dem Begleitartikel auf Logic Pro Help. Lagerfeldt hat alle sieben Typen vermessen und gegen eigene Hardware verglichen ([PDF](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf), [Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/), gelesen über die [Archivkopie](http://web.archive.org/web/20250805150029/https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/), weil die Seite automatische Abrufe sperrt).
2. Die Verzerrungsmessung von Richard Hallum an Logic 10.2.4 ([ResearchGate](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin), gelesen über eine Archivkopie). Die Tabellen im Volltext sind durch die Schrift-Einbettung verwürfelt; ich habe sie per Zeichenersetzung entschlüsselt. Wo eine Zahl nur aus einer solchen Tabelle stammt, steht das dabei.
3. Apples Handbuch für Logic Pro für Mac in der Fassung, die support.apple.com im Dezember 2026 ausliefert (Versionsauswahl bis „Logic Pro for Mac 13.0“).

Nicht abrufbar waren mehrere Forenseiten (Logic Pro Help, Gearspace) und die Volltexte einiger YouTube-Analysen. Von „Dan Worrall“, „MusicTechHelpGuy“ und „Why Logic Pro Rules“ habe ich keine Messungen als Text gefunden; von „Why Logic Pro Rules“ gibt es einen Blogartikel, der unten zitiert ist.

---

## 1. Bedienelemente und Wertebereiche

### 1.1 Was Apple dokumentiert

Apples Handbuch beschreibt die Funktion jedes Reglers, nennt aber **keinen einzigen Wertebereich**. Das gilt für die Mac-Seiten ([Hauptparameter](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac), [Output](https://support.apple.com/guide/logicpro/compressor-output-parameters-lgcec5af48de/mac), [Side Chain](https://support.apple.com/guide/logicpro/compressor-side-chain-parameters-lgce0b2501de/mac), [Use Compressor](https://support.apple.com/guide/logicpro/use-compressor-lgcef1bec9f3/mac)) und genauso für das iPad-Handbuch ([Hauptparameter](https://support.apple.com/guide/logicpro-ipad/lpip25f51558/ipados)). Bereiche stammen daher aus Drittquellen.

Aufbau laut Apple (belegt, [Übersicht](https://support.apple.com/guide/logicpro/lgcef1bec0a5/mac)): Der Hauptteil enthält Anzeigen und die Regler Threshold, Ratio, Knee, Attack usw. Die rechte Seite teilen sich zwei Gruppen, die man mit den Tasten „Side Chain“ und „Output“ umschaltet.

Apple weist auf beiden Seiten darauf hin, dass nicht jeder Parameter in jedem Modell vorhanden ist (belegt, [Hauptparameter](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac), [Side Chain](https://support.apple.com/guide/logicpro/compressor-side-chain-parameters-lgce0b2501de/mac)).

### 1.2 Hauptbereich

| Element | Funktion laut Apple (belegt) | Wertebereich | Status des Bereichs |
|---|---|---|---|
| Circuit Type | Wählt den Schaltungstyp; die Oberfläche wechselt mit ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | Platinum Digital, Studio VCA, Studio FET, Classic VCA, Vintage VCA, Vintage FET, Vintage Opto ([Apple, Final Cut](https://support.apple.com/guide/final-cut-pro-logic-effects/lgex931a1d54/mac)) | belegt |
| Input Gain | Pegel am Eingang des Kompressors ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | – | nicht belegt |
| Input-Meter, Input-Peak | Echtzeitpegel und Spitzenpegel am Eingang ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | – | nicht belegt |
| Threshold | Pegel, oberhalb dessen reduziert wird ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | 0 bis −50 dB | Messung Dritter: Hallum nennt −50 dB als Minimum im Klartext und 0 bis −50 dB in der Tabelle ([Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)); Lagerfeldt stellt „−50 dBFS“ ein ([Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)) |
| Ratio | Verhältnis der Reduktion oberhalb der Schwelle ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | 1:1 bis 30:1 | Messung Dritter: Tabelle bei [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin); MusicTech nennt 30:1 „its hardest setting“ ([MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/)) |
| Make Up | Verstärkung des komprimierten Signals ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | reicht mindestens bis +20 dB | Untergrenze belegt durch ein Bedienbeispiel ([Sound On Sound 2016](https://www.soundonsound.com/techniques/logic-compression-sessions)); die genauen Grenzen sind nicht belegt |
| Auto Gain | Off schaltet jede Kompensation ab; 0 dB und −12 dB gleichen den Pegelverlust aus ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | Off, 0 dB, −12 dB | belegt; Verhalten siehe Abschnitt 4 |
| Knee | Stärke der Kompression nahe der Schwelle; kleine Werte hart, große weich ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | 0 bis 1,0 | Endwert 1,0 und Zwischenwerte 0,1 / 0,5 / 0,9 kommen in Artikeln vor ([MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/), [Sound On Sound 2010](https://www.soundonsound.com/techniques/compressor-circuits)); Abbildung auf dB siehe Abschnitt 6 |
| Attack | Reaktionszeit nach Überschreiten der Schwelle ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | 0 bis 200 ms | Messung Dritter: „maximum attack time of 200mS“ und „minimum attack (0mS)“ im Klartext bei [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin) |
| Release | Zeit, bis die Reduktion nach Unterschreiten endet; arbeitet mit Auto Release zusammen ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | 5 ms bis 5 s | Minimum 5 ms im Klartext, Maximum 5000 ms nur aus der entschlüsselten Tabelle bei [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin) |
| Auto (Release) | Release passt sich dem Material an; das Verhalten ändert sich mit der Stellung des Release-Reglers ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | an/aus | belegt; Verhalten siehe Abschnitt 5 |
| Output Gain | Gesamtpegel am Ausgang ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | reicht mindestens bis −20 dB | Bedienbeispiel bei [Sound On Sound 2016](https://www.soundonsound.com/techniques/logic-compression-sessions); ±30 dB ist nicht belegt |
| Output-Meter, Output-Peak | Echtzeitpegel und Spitzenpegel am Ausgang ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | – | nicht belegt |
| Meter / Graph | Schaltet die Anzeige der Kompression um ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)) | zwei Ansichten | belegt; Inhalt siehe 1.5 |

Apple macht zwei Aussagen zur Verstärkungsrichtung, die für die Modellierung zählen (belegt, [Hauptparameter](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)): FET-Kompressoren können das Signal nur abschwächen, VCA-Kompressoren können abschwächen oder verstärken.

Rechenbeispiel aus dem Handbuch (belegt, [Use Compressor](https://support.apple.com/guide/logicpro/use-compressor-lgcef1bec9f3/mac)): Threshold −20 dB, Ratio 4:1, eine Spitze von −16 dB kommt mit −19 dB heraus.

### 1.3 Output-Ansicht

| Element | Funktion laut Apple (belegt) | Wertebereich | Status des Bereichs |
|---|---|---|---|
| Limiter (Taste) | Schaltet den eingebauten Limiter; er verhindert, dass der Ausgang den Schwellwert überschreitet ([Apple](https://support.apple.com/guide/logicpro/compressor-output-parameters-lgcec5af48de/mac)) | an/aus | belegt |
| Limiter Threshold | Schwelle des Limiters ([Apple](https://support.apple.com/guide/logicpro/compressor-output-parameters-lgcec5af48de/mac)) | Untergrenze −10 dB | Forenkommentar unter Lagerfeldts Artikel: mit „−10dB Threshold“ plus Input- und Output-Gain komme man tiefer als mit dem eigenständigen Limiter ([Artikel, Kommentare](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)); Obergrenze 0 dB ist nicht belegt |
| Distortion | Wählt, ob und wie oberhalb 0 dB geclippt wird ([Apple](https://support.apple.com/guide/logicpro/compressor-output-parameters-lgcec5af48de/mac)) | Off, Soft, Hard, Clip | belegt |
| Mix | Balance zwischen trockenem und bearbeitetem Signal ([Apple](https://support.apple.com/guide/logicpro/compressor-output-parameters-lgcec5af48de/mac)) | – | Skala „Input / 1:1 / Output“ ist in den Textquellen nicht belegt; 2016 beschreibt Sound On Sound eine Prozentstellung („around the 10 percent mark“, ganz links = nur trocken) ([Sound On Sound 2016](https://www.soundonsound.com/techniques/logic-compression-sessions)) |

Im iPad-Handbuch steht Output Gain bei den Output-Parametern ([iPad, Output](https://support.apple.com/guide/logicpro-ipad/lpip3266d8ab/ipados)), im Mac-Handbuch bei den Hauptparametern ([Mac](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)).

Ein „Output Stereo Link“ oder Channel-Link kommt in keinem der Apple-Texte vor (nicht belegt). Die Stereo-Kopplung läuft über Max/Sum in der Side-Chain-Ansicht.

#### Distortion: was die Stufen tun

Apple (belegt, [Output](https://support.apple.com/guide/logicpro/compressor-output-parameters-lgcec5af48de/mac)):

- **Soft** rundet das Signal ab, wenn es sich 0 dB nähert, und senkt dabei den Gesamtpegel, statt die Amplitude abrupt zu begrenzen.
- **Hard** bildet einen Transistor-Effekt nach, der die Amplitude oberhalb 0 dB abrupt begrenzt.
- **Clip** begrenzt bei 0 dB, kann je nach Material aber druckvoller klingen als Hard.

Lagerfeldt (Messung Dritter, [Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)) beschreibt den Regler als reinen Clipper:

- Soft hat ein Knie und gibt zusätzlich +3 dB Verstärkung in den Clipper.
- Hard hat ein kleines Knie und gibt +1,5 dB in den Clipper.
- Clip ist schlichtes digitales Abschneiden ohne zusätzliche Verstärkung.
- Der Regler hat mit der typabhängigen Sättigung nichts zu tun; er ist eine eigenständige Stufe.

Ein Blog nennt Soft die aggressivste und Clip die mildeste Stufe ([Why Logic Pro Rules](https://whylogicprorules.com/3-features-logic-compressor/)); das passt zu den +3 dB, die Soft in den Clipper gibt.

Schon Logic 7 hatte dieselbe Stufe als „Output Clip“ mit OFF/SOFT/HARD, die den Ausgang auf 0 dB begrenzt (belegt, [Logic 7 Plug-In Reference](https://cf3.zzounds.com/media/LogicPro7_PlugInReference-25e92e5f07cddd20f0a626405ebbf187.pdf)).

#### Signalweg der Ausgangsstufen

- Make Up liegt **vor** der Distortion, Output Gain **nach** allem anderen (belegt durch Bedienbeschreibung: Output Gain auf −20 dB senken, Make Up auf +20 dB heben, dann treibt Make Up die Distortion; [Sound On Sound 2016](https://www.soundonsound.com/techniques/logic-compression-sessions); gleichlautend [Why Logic Pro Rules](https://whylogicprorules.com/3-features-logic-compressor/)).
- Make Up liegt **vor** dem Mix-Regler, Output Gain **nach** ihm. Gleicht man den Pegelverlust mit Make Up aus, springt beim Überblenden nichts; gleicht man mit Output Gain aus, wird das trockene Signal lauter (Beobachtung eines Forennutzers, [Gearspace](https://gearspace.com/board/apple-logic-pro/1066036-compressor-difference-make-up-output-gain.html)).
- Der Limiter ist in allen Modellen derselbe und reagiert nicht auf Auto Release (Aussage von Lagerfeldt mit „AFAIK“, [Artikel, Kommentare](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Die Reihenfolge von Distortion, Mix und Limiter untereinander ist **nicht belegt**. Annahme: Kompression → Make Up → Distortion → Mix → Limiter → Output Gain. Für „Limiter vor Output Gain“ spricht der oben zitierte Forenkommentar, der Output Gain nutzt, um unter die Limiter-Schwelle von −10 dB zu kommen.
- Das Mischgesetz des Mix-Reglers (linear oder gleiche Leistung) ist **nicht belegt**. Annahme: lineare Überblendung, weil trockenes und komprimiertes Signal korreliert sind und der Forennutzer bei passendem Make Up keinen Pegelsprung hört.

### 1.4 Side-Chain-Ansicht

| Element | Funktion laut Apple (belegt, [Side Chain](https://support.apple.com/guide/logicpro/compressor-side-chain-parameters-lgce0b2501de/mac)) | Werte |
|---|---|---|
| Detection: Max | Beide Kanäle werden komprimiert, sobald einer der beiden die Schwelle über- oder unterschreitet | Taste |
| Detection: Sum | Der kombinierte Pegel beider Kanäle muss die Schwelle überschreiten | Taste |
| Peak / RMS | Zusammen mit Max/Sum: Spitzen oder Mittelwert als Messgröße; hilft gegen Klicks, abhängig von Material und Attack | zwei Tasten |
| Filter: On / Listen | Schaltet das Filter; Listen hört das Side-Chain-Signal ab | Tasten |
| Filter Mode | Filtertyp für das Side-Chain-Signal | LP, BP, HP, ParEQ, HS |
| Frequency | Mittenfrequenz des Filters | Bereich nicht belegt |
| Q | Breite des Bandes | Bereich nicht belegt |
| Gain | Verstärkung des Side-Chain-Signals | Bereich nicht belegt |

Ergänzungen:

- Gain wirkt nur in den Modi Par EQ und Hi Shelf (belegt, [iPad, Side Chain](https://support.apple.com/guide/logicpro-ipad/lpip1cc06e29/ipados)).
- Peak/RMS gibt es nur bei Platinum Digital (belegt: „When the Platinum Digital type is chosen …“, [Use Compressor](https://support.apple.com/guide/logicpro/use-compressor-lgcef1bec9f3/mac)). Die Versionshinweise zu 10.1.1 bestätigen das: Logic Remote und die Controls-Ansicht zeigen RMS/Peak nicht mehr bei Modellen, die es nicht unterstützen ([Release Notes 10.1](https://support.apple.com/en-ae/101515)).
- Voreinstellung bei Platinum Digital ist RMS (Messung Dritter, [Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Voreinstellung des Filtermodus ist LP: Drückt man Listen ohne weitere Änderung, hört man eine tiefpassgefilterte Fassung des Eingangs (belegt, [MusicTech](https://musictech.com/tutorials/logic-compressor/)).
- Beispielwerte aus einem Artikel: HP, Q 1,60, 260 Hz ([Sound On Sound 2016](https://www.soundonsound.com/techniques/logic-compression-sessions)). Daraus folgt nur, dass diese Werte einstellbar sind.
- In Logic 9 waren Filter und Abhören ein Menü „Activity“ mit Off, Listen, On (belegt, [Logic 9](https://help.apple.com/logicpro/mac/9.1.6/en/logicpro/effects/chapter_4_section_3.html)). Annahme daraus und aus den Bedienbeschreibungen in Abschnitt 7: On und Listen schließen sich aus, und Listen schaltet das Filter mit ein.

### 1.5 Meter und Graph

- Die Anzeige lässt sich zwischen Meter und Graph umschalten (belegt, [Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)).
- Die Graph-Ansicht zeigt eine Eingangs-/Ausgangs-Kennlinie; höhere Ratios knicken die Linie, ein weiches Knie rundet den Übergang (belegt, [MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/)). Schon Logic 9 hatte diese Kurve, Eingang auf der x-Achse, Ausgang auf der y-Achse ([Logic 9](https://help.apple.com/logicpro/mac/9.1.6/en/logicpro/effects/chapter_4_section_3.html)).
- Dieselbe Ansicht zeigt eine laufende Wellenform, an der man sieht, wie viel Reduktion auf welchen Schlag fällt (belegt, [Sound On Sound 2016](https://www.soundonsound.com/techniques/logic-compression-sessions)). Sound On Sound nennt das zur Einführung „histogram meter“ ([Sound On Sound, News](https://www.soundonsound.com/news/logic-pro-101-adds-new-plug-ins-midi-automation-tools)).
- Das iPad-Handbuch sagt nur, das Reduction-Meter zeige die Kompression in Dezibel ([iPad](https://support.apple.com/guide/logicpro-ipad/lpip25f51558/ipados)).
- Die Skala „0 … −50“ mit den Marken −50, −30, −20, −10, −5, 0 ist in keiner Textquelle beschrieben: **nicht belegt**. Sie passt zu Lagerfeldts Messung, dass die Typen höchstens 19 bis 48 dB reduzieren ([Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf)). Annahme: Die genannten Marken ergeben nur dann gleichmäßige Abstände, wenn die Skala oben gespreizt ist (0 bis −10 dB bekommt etwa so viel Platz wie −10 bis −50 dB).

### 1.6 Welche Elemente je Typ fehlen oder anders sind

| Typ | Attack/Release einstellbar | Knee einstellbar | Peak/RMS wählbar |
|---|---|---|---|
| Platinum Digital | ja | ja | ja |
| Studio VCA | ja | nein | nein (fest Peak) |
| Studio FET | ja | nein | nein (fest Peak) |
| Classic VCA | nein, vollautomatisch | nein | nein (fest RMS) |
| Vintage VCA | ja | ja | nein (fest Peak) |
| Vintage FET | ja | ja | nein (fest Peak) |
| Vintage Opto | ja | ja | nein („Peak-ish“) |

Quelle der Tabelle: Messung Dritter, [Lagerfeldt, Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf). Einzelne Zellen sind unabhängig bestätigt:

- Classic VCA ohne Attack und Release: [Sound On Sound 2016](https://www.soundonsound.com/techniques/logic-compression-sessions), [MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/), [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin).
- Studio VCA ohne Knee: [MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/).
- Studio FET ohne Knee, Vintage FET mit Knee: [MusicRadar](https://www.musicradar.com/how--to/stock-plugins-logic-compressor).

Ob Classic VCA die Auto-Taste zeigt, ist nicht belegt. Die Versionshinweise zu 10.1.1 erwähnen einen behobenen Fehler, bei dem der Knee-Wert von Platinum nach dem Umschalten Klang und Anzeige von Classic VCA veränderte ([Release Notes 10.1](https://support.apple.com/en-ae/101515)). Annahme daraus: Die Typen teilen sich intern einen Parametersatz, und Typen ohne Knee-Regler nutzen einen festen Wert.

### 1.7 Lookahead

Das Logic-Handbuch nennt keinen Lookahead-Regler, weder am Mac noch am iPad. Apples Handbuch für denselben Effekt in Final Cut Pro führt dagegen eine Lookahead-Taste: Sie puffert das Eingangssignal vor und soll sehr schnelle Transienten sauber komprimieren (belegt, [Final Cut Pro](https://support.apple.com/guide/final-cut-pro-logic-effects/lgex931a1d54/mac)). Mehr dazu in Abschnitt 3.7.

---

## 2. Schaltungstypen: Vorbild und Charakter

### 2.1 Was Apple sagt

Apple nennt kein Hardware-Vorbild. Das Handbuch beschreibt nur die Familien (belegt, [Hauptparameter](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)):

- **Platinum Digital**: sauber klingend, schnelles Transientenverhalten, für viele Quellen.
- **FET**: schnelles Transientenverhalten; sauber oder wärmer (vor allem Mitten), lässt sich auf Transienten zu einem „crunchy“ Ton treiben; für Drums, Gesang, Gitarren. Kann nur abschwächen.
- **VCA**: reagiert langsam oder schnell; eher sauber; gut für Bass und tieffrequente Signale. Kann abschwächen oder verstärken.
- **Opto**: sanftes Transientenverhalten, nichtlineares Attack- und Release-Verhalten; für Gesang, Bass, Gitarren, Subgruppen und Mix-Busse.

Ältere Fassungen (10.1, heute noch im Final-Cut-Text) beschreiben Opto anders: schnelles Transientenverhalten, nichtlineares Release, sehr sauber ([Logic 10.1](https://help.apple.com/logicpro-effects/mac/10.1/en.lproj/lgcead9636ef.html), [Final Cut Pro](https://support.apple.com/guide/final-cut-pro-logic-effects/lgex931a1d54/mac)). Apple hat den Text also geändert; ob auch das Verhalten, ist nicht belegt.

Geschichte: Logic 9 hatte die Typen Platinum, Class(ic) A_R, Class(ic) A_U, VCA, FET, Opto ([Logic 9](https://help.apple.com/logicpro/mac/9.1.6/en/logicpro/effects/chapter_4_section_3.html)). Logic 10.1 (Januar 2015) brachte die neue Oberfläche und sieben Modelle „including the new Classic VCA“ ([Release Notes 10.1](https://support.apple.com/en-ae/101515)).

### 2.2 Zuschreibungen in öffentlichen Quellen

| Typ | Zugeschriebenes Vorbild | Quellen |
|---|---|---|
| Platinum Digital | keins; Eigenentwicklung von Emagic/Apple | [Lagerfeldt](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf), [Sound On Sound 2010](https://www.soundonsound.com/techniques/compressor-circuits) |
| Studio VCA | Focusrite Red 3 | [Lagerfeldt](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf), [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin), [MusicRadar](https://www.musicradar.com/how--to/stock-plugins-logic-compressor), [We Rave You](https://weraveyou.com/tech/logic-pro-x-stock-compressor-emulations-explained/) |
| Studio FET | UREI 1176 „Blackface“; We Rave You nennt Rev E, Lagerfeldt „1176LN blackface“, Hallum hält C bis G oder die LN-Neuauflage für möglich | [We Rave You](https://weraveyou.com/tech/logic-pro-x-stock-compressor-emulations-explained/), [Lagerfeldt](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf), [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin) |
| Classic VCA | dbx 160; Lagerfeldt schreibt „dbx 160/165“, weil das weiche Knie vom späteren OverEasy stammt | [Sound On Sound 2016](https://www.soundonsound.com/techniques/logic-compression-sessions), [Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/), [MusicRadar](https://www.musicradar.com/how--to/stock-plugins-logic-compressor) |
| Vintage VCA | SSL G Bus Compressor (SL 4000 G) | [Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/), [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin), [MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/) |
| Vintage FET | UREI 1176 „Silverface“ (Rev H) laut drei Quellen; „Bluestripe“ (Rev A) laut zwei anderen | Silverface: [Lagerfeldt](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf), [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin), [We Rave You](https://weraveyou.com/tech/logic-pro-x-stock-compressor-emulations-explained/). Bluestripe: [MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/), [Logic Studio Training](https://logicstudiotraining.com/logic-pro-x-plugins-compressor-circuit-types/) |
| Vintage Opto | Teletronix LA-2A | alle oben genannten |

Die Zuschreibungen stützen sich auf Namen, Farbe und Knopfformen der Oberfläche; MusicRadar sagt das ausdrücklich ([MusicRadar](https://www.musicradar.com/how--to/stock-plugins-logic-compressor)). Lagerfeldt überschreibt seine Tabellenzeile mit „Inspired by, not emulation“ ([Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf)). MusicRadar ordnet den Vintage VCA dem Kanal-Kompressor der SL 4000 zu ([MusicRadar](https://www.musicradar.com/how--to/stock-plugins-logic-compressor)); das widerspricht den übrigen Quellen, die den Bus-Kompressor nennen.

### 2.3 Urteile aus Tests

Lagerfeldt hat gegen eigene Hardware verglichen (1176-Nachbauten, SSL XLogic G, zwei SSL-Nachbauten) und vergibt Noten für „Authenticity“ ([Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)):

- **Studio VCA** 3/5: „etwas rauer als das Vorbild“. Gut für parallele Kompression, weil Attack und Release schneller und linearer sind.
- **Studio FET** 3/5: Die geraden Harmonischen der Hardware (Übertrager, FET) fehlen; die Hüllkurve trifft das Vorbild besser als die Obertöne. Der „All-buttons-in“-Modus des 1176 ist weder mit Studio FET noch mit Vintage FET möglich.
- **Classic VCA** 4/5: gute Umsetzung des dbx-16X-Konzepts; als einziger Typ mit vollautomatischem Attack und Release.
- **Vintage VCA** 2/5: Das vollautomatische Release der Hardware fehlt. Neigt bei schnellem Attack und Release zu Verzerrung. Tipp für Nähe zur Hardware: weiches Knie bei 2:1, mittleres bei 4:1, hartes bei 10:1.
- **Vintage FET** 4/5: rauer und rauschender als Studio FET, für aggressives Zerdrücken.
- **Vintage Opto** 4/5: „kein echtes mehrstufiges Release, aber nicht schlecht“. Bei anhaltender Kompression recht sauber; Sättigung entsteht vor allem beim Einsetzen der Reduktion.

Weitere Stimmen:

- Sound On Sound (2010, alter Kompressor vor 10.1): Die Typen wirken wie „ausgefeilte Klangregler mit zusätzlicher Verzerrung“; alle färben hörbar, aber subtil ([Sound On Sound 2010](https://www.soundonsound.com/techniques/compressor-circuits)).
- MusicTech: Vintage Opto ist weicher und musikalischer als Platinum bei gleichen Einstellungen; die FET-Typen reagieren deutlich schneller; Studio FET sättigt etwas weniger als Vintage FET; die VCA-Typen klingen transparenter ([MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/)).
- MusicRadar: Vintage FET klingt gegenüber Studio FET im Bereich 2 bis 5 kHz farbiger, vermutlich weil er auf diese Frequenzen weniger stark reagiert (Höreindruck, keine Messung; [MusicRadar](https://www.musicradar.com/how--to/stock-plugins-logic-compressor)).
- Ein Hörvergleich mit festen Einstellungen: Platinum Digital und Classic VCA kamen bei schnellen Palm-Mutes nicht hinterher, auch mit schnellstem Attack und Release ([James Zhan](https://journal.james-zhan.com/logic-pro-11-stock-compressors/)).
- Gearspace (2016): Laut Erinnerung eines Nutzers änderte das Update auf 10.1 nur die Oberfläche, nicht den Klang; die wesentliche Neuerung war das dbx-Modell ([Gearspace](https://gearspace.com/board/apple-logic-pro/1102425-ultimate-plugin-analysis-thread-logic-compressor.html)). Das ist eine Erinnerung, keine Messung.

---

## 3. Messbare Unterschiede der Typen

### 3.1 Übersicht nach Lagerfeldt

Messung Dritter, [Cheat Sheet v1.9](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf). Das Messverfahren ist im PDF nicht beschrieben; der Artikel zeigt Spektrogramme und nennt Test-Oszillator und Sinus-Sweeps als Werkzeuge ([Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).

| Merkmal | Platinum Digital | Studio VCA | Studio FET | Classic VCA | Vintage VCA | Vintage FET | Vintage Opto |
|---|---|---|---|---|---|---|---|
| Detektion | RMS oder Peak | Peak | Peak | RMS | Peak | Peak | „Peak-ish“ |
| Topologie | Feed-forward | Feedback | Feedback | Feed-forward | Feed-forward | Feedback | Feedback |
| Stärke der Sättigung | gering | hoch | hoch | mittel | hoch | hoch | gering |
| Art der Harmonischen | nur 3. | ungerade | ungerade | ungerade, 3. betont | ungerade | ungerade | ungerade |
| Sättigung hängt ab von | – | Kompressionsmenge | Kompressionsmenge | Kompressionsmenge | fest | fest | – |
| Rauschanteil | keiner | keiner | keiner | keiner | hoch | hoch | gering |
| Knie-Kennlinie (Nennwert → Wirkung) | umgekehrte Glockenkurve | zusammengesetzte S-Kurven | sanfte Glockenkurve | sanfte Glockenkurve | linear proportional | linear proportional | linear proportional |
| Ratio-Kennlinie (Nennwert → Wirkung) | linear | sanfte umgekehrte Glockenkurve | linear | linear mit erzwungenem weichen Knie | linear | linear mit logarithmischem Knie nahe der Reduktionsgrenze | sanft logarithmisch |
| Größte Reduktion | −48 dB | −36 dB | −26 dB | −44 dB | −48 dB | −19 dB | −41 dB |
| Grenze hängt von Ratio ab | schwach | stark | mittel | schwach | nein | nein | nein |
| Versteckte Bassabhängigkeit der Detektion | keine | klein | klein | klein | mittel | mittel | stark |

Was die Zeilen bedeuten, soweit der Artikel es erklärt ([Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)):

- **Größte Reduktion**: Jeder Typ hat eine Obergrenze der Pegelreduktion, unabhängig von den übrigen Einstellungen. Beim Studio VCA hängt sie von der Ratio ab: Bei Threshold −50 dBFS und Ratio 1,3:1 bleibt die Reduktion bei etwa 5 dB stehen, egal wie laut der Testton ist. Beim Vintage VCA gibt es diese Abhängigkeit nicht.
- **Bassabhängigkeit**: Bei etwa 10 dB Reduktion und einem Sinus-Sweep von 20 Hz bis 20 kHz lösen tiefe Frequenzen je nach Typ unterschiedlich viel mehr Kompression aus. Vollständig frequenzlinear ist nur Platinum Digital.
- **Nennwerte gelten nicht typübergreifend**: Gleiche Zahlen für Attack, Release und teils Ratio führen in verschiedenen Typen zu verschiedenem Verhalten. Die tatsächlichen Zeiten ändern sich laufend mit der Reduktionsmenge und dem Signal.

Die Zeile „Topologie“ ist ein Messbefund am Plugin. Sie deckt sich nicht in allen Fällen mit der Hardware: Der SSL-Bus-Kompressor gilt in der Literatur als Feedback-Design (Abschnitt 8), Lagerfeldt stuft den Vintage VCA als Feed-forward ein.

Eine ältere Fassung des Cheat Sheets im Forum (Thema 118846) war nicht abrufbar. Laut Suchtreffer-Auszug stand dort noch „alle anderen fest Peak, Vintage Opto fest RMS-artig“. Für diese Recherche gilt die Fassung v1.9.

### 3.2 Kennlinie

- Platinum Digital: Ratio wirkt linear wie beschriftet ([Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf)).
- Vintage VCA mit Knee 1,0 und Ratio 2:1: Die Ratio steigt abgestuft, beginnt bei etwa 1,5:1 und erreicht 2:1 erst, wenn der Kompressor stark angesteuert wird (Beobachtung, [MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/)).
- Classic VCA: festes weiches Knie nach Art des „OverEasy“ späterer dbx-Geräte, obwohl das Original 160 ein hartes Knie hat ([Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/); zum harten Knie des Originals siehe Abschnitt 8).
- Vintage Opto: Ratio „sanft logarithmisch“ ([Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf)). Eine negative Ratio oder Überkompression beim Opto ist **nicht belegt**. Hallum sah beim Opto unter Extremeinstellungen „severe distortion & overshoot“ ([Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)); das beschreibt ein Zeitverhalten, keine statische Kennlinie.
- Kennlinien als Zahlenreihen oder Diagramme (Plugin Doctor, Bertom Curve Analyzer, DDMF) habe ich für keinen Typ gefunden: **nicht belegt**.

### 3.3 Zeitverhalten

- Platinum Digital hat ein vergleichsweise langsames Release; das ist ein Grund für den sauberen Klang ([Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Studio VCA: schnellere und linearere Attack- und Release-Zeiten als Vintage VCA ([Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Classic VCA: Attack und Release vollautomatisch, programmabhängig, keine Regler ([Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf)). Konkrete Zeiten: nicht belegt.
- Vintage VCA: kein vollautomatisches Release wie beim SSL ([Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Vintage Opto: kein echtes mehrstufiges Release ([Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)). Apple schreibt Opto dagegen „non-linear attack and release behavior“ zu ([Apple](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)). Beides verträgt sich: nichtlinear, aber nicht zweistufig wie die T4-Zelle.
- FET-Typen: Attack lässt sich „ultra-fast“ stellen und klemmt Transienten ab ([MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/)). Der Regler geht bei allen Typen mit Attack-Regler bis 0 ms ([Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)). Ob die FET-Typen intern den Mikrosekundenbereich des 1176 abbilden, ist nicht belegt.
- Ein Forennutzer nennt VCA „by design“ etwas langsamer als die übrigen Typen ([Logic Pro Help](https://www.logicprohelp.com/forums/topic/149042-latency-with-compressor-on-channel-strip/)); ohne Messung.
- Gemessene Zeitkonstanten (Sprungantworten in ms) gibt es für keinen Typ: **nicht belegt**.

### 3.4 Harmonische Verzerrung

Hallum, Logic 10.2.4, 40-Hz-Sinus bei −12 dB, Auswertung von 2. und 3. Harmonischer mit SPAN und FuzzMeasure (Messung Dritter, [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)). Die Zahlenwerte der Tabellen liegen im Volltext als Bilder vor; lesbar sind die Rangfolgen.

| Test | Rangfolge von wenig zu viel Verzerrung |
|---|---|
| Extremtest: Threshold −50 dB, Ratio 30:1 | Vintage FET, Platinum Digital, Classic VCA (gering) · Studio FET (mäßig, Übernahmeverzerrung) · Studio VCA (hoch) · Vintage Opto (stark, mit Überschwingen) · Vintage VCA (extrem) |
| Leicht: −20 dB, 2:1, Attack 0 ms, Release 5 ms | Platinum Digital, Classic VCA (gering) · Vintage VCA, Studio VCA, Vintage FET, Vintage Opto (mäßig) · Studio FET (hoch) |
| Leicht: −20 dB, 2:1, Attack 0 ms, Release 1000 ms | Platinum Digital (sauber) · Studio VCA (gering) · Studio FET, Vintage VCA, Vintage Opto, Vintage FET (mäßig) |
| Leicht: −20 dB, 2:1, Attack 50 ms, Release 1000 ms | Platinum Digital (sauber) · Vintage VCA, Vintage FET, Vintage Opto, Studio VCA (gering) · Studio FET (mäßig) |

Hallums Schlüsse ([Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)):

- Verzerrung wächst mit der Reduktionsmenge, also mit tieferer Schwelle und höherer Ratio, und mit kürzerem Attack oder Release.
- Die 3. Harmonische von Platinum Digital lag unter der Auflösung der Messung (besser als 56 dB unter dem Signal).
- Die Verzerrung nimmt zu tiefen Frequenzen hin zu; deshalb der Test bei 40 Hz.
- Anders als die Hardware färben die Plugin-Typen das Signal nicht, solange nicht komprimiert wird (seine Aussage, als Folgerung formuliert).
- Es gab keinen Vergleich mit echter Hardware.

Weitere Messungen und Beobachtungen:

- Sound On Sound: 100-Hz-Sinus, Threshold −30 dB, Attack und Release auf 0, Ratio 12:1, etwa 20 dB Reduktion. Die Typen erzeugen deutlich verschiedene Obertonspektren; Vintage VCA zeigt ein „besonders auffälliges“ Spektrum. Beim Studio FET nehmen die Obertöne ab, wenn man Release oder Attack verlängert ([Sound On Sound 2016](https://www.soundonsound.com/techniques/logic-compression-sessions)).
- Lagerfeldt: Beim Studio VCA entsteht die Sättigung als Intermodulation im Verhältnis zu Tempo und Menge der Kompression; je schneller Attack und Release und je mehr Reduktion, desto mehr. Die Hardware-typischen geraden Harmonischen fehlen beim Studio FET ([Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Gearspace: 1-kHz-Sinus durch alle Typen. Platinum ist „extrem sauber“, Classic VCA ohne Distortion „super sauber“. Die Ergebnisse änderten sich mit und ohne Limiter nicht. Die Diagramme hängen als Bilder an und waren nicht auswertbar ([Gearspace](https://gearspace.com/board/apple-logic-pro/1102425-ultimate-plugin-analysis-thread-logic-compressor.html)).
- HEA Music zeigt Spektren aller sieben Typen. Der Text hält nur fest: Platinum fügt kaum Obertöne hinzu; Vintage VCA erzeugt Anteile oberhalb **und unterhalb** der Grundfrequenz ([HEA Music](https://www.heamusic.com/Documents/Plugins/Harmonic_Plugins.html)). Anteile unterhalb der Grundfrequenz deuten auf Modulationsseitenbänder oder Aliasing (Annahme).

Widerspruch zwischen den Quellen: Lagerfeldt stuft die Sättigung von Vintage VCA und Vintage FET als „fest“ ein, also unabhängig von der Kompression ([Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf)). Hallum schreibt, die Plugin-Typen färbten ohne Kompression nicht. Ob Vintage VCA und Vintage FET bei 0 dB Reduktion Obertöne erzeugen, ist damit **nicht eindeutig belegt**.

### 3.5 Rauschen

Vintage VCA und Vintage FET fügen einen hohen Anteil nichtharmonischen Rauschens hinzu, Vintage Opto einen geringen, die übrigen keinen (Messung Dritter, [Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf)). Lagerfeldt nennt den Studio VCA deshalb potenziell sauberer als den Vintage VCA ([Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)). Pegel und Spektrum des Rauschens und die Frage, ob es auch ohne Eingangssignal anliegt: nicht belegt.

### 3.6 Frequenzgang und Pegel ohne Kompression

- Ein gemessener Frequenzgang des Signalwegs (Höhen- oder Bassabfall, Übertrager-Nachbildung) ist für keinen Typ veröffentlicht: **nicht belegt**. Die oben genannte Bassabhängigkeit betrifft die Detektion, nicht den Signalweg.
- Ob ein Typ den Pegel ohne Kompression verändert: **nicht belegt**. We Rave You behauptet für den Studio FET einen Eigencharakter schon ohne Kompression ([We Rave You](https://weraveyou.com/tech/logic-pro-x-stock-compressor-emulations-explained/)), ohne Messung; Hallum sagt das Gegenteil (siehe 3.4).

### 3.7 Latenz, Lookahead, Oversampling

- **Latenz in Samples: nicht belegt.** Keine Quelle nennt eine Zahl.
- Logics Compressor hat keinen einstellbaren Lookahead ([Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/); gleichlautend ein Nutzer in [Logic Pro Help](https://www.logicprohelp.com/forums/topic/149042-latency-with-compressor-on-channel-strip/)). Lagerfeldt rät bei Klicks mit schnellstem Attack beim Ducking zu einem Kompressor mit längerem Lookahead.
- Die Final-Cut-Fassung desselben Effekts hat laut Apple eine Lookahead-Taste ([Final Cut Pro](https://support.apple.com/guide/final-cut-pro-logic-effects/lgex931a1d54/mac)).
- Hallum vermutet aus den sehr niedrigen Verzerrungswerten, Platinum Digital sei als Feed-forward-VCA mit Lookahead modelliert ([Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)). Das ist seine Vermutung, keine Messung.
- **Oversampling**: Sage Audio (Mastering-Anbieter, also mit Eigeninteresse) zeigt beim Studio VCA viele hohe Obertöne und Kammfilter-Muster, deutet das als Aliasing und sagt, das Plugin arbeite ohne Oversampling ([Sage Audio](https://www.sageaudio.com/articles/compression-masterclass)). Der Gearspace-Tester von 2016 schreibt dagegen, der Logic-Kompressor zeige „größtenteils“ kein Aliasing ([Gearspace](https://gearspace.com/board/apple-logic-pro/1102425-ultimate-plugin-analysis-thread-logic-compressor.html)). Apple äußert sich nicht. Stand: widersprüchlich, nicht belegt.

---

## 4. Auto Gain

Apple heute (belegt): 0 dB und −12 dB gleichen den Pegelverlust durch Kompression aus ([Hauptparameter](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)). Zusammen mit RMS kann das Signal übersteuern; dann Auto Gain ausschalten und Make Up von Hand stellen ([Use Compressor](https://support.apple.com/guide/logicpro/use-compressor-lgcef1bec9f3/mac)).

Die Formel steht in alten Apple-Handbüchern:

- Logic 7 (belegt, [Plug-In Reference](https://cf3.zzounds.com/media/LogicPro7_PlugInReference-25e92e5f07cddd20f0a626405ebbf187.pdf)): Auto Gain setzt die Verstärkung auf „T − (T/R)“, mit T = Threshold und R = Ratio. Zweck: Ein normalisiertes Eingangssignal kommt wieder normalisiert heraus, unabhängig von Threshold und Ratio, „sofern es sich um relativ statische Signale handelt“.
- Logic 8 laut Forenzitat: dieselbe Formel, „referenced to either −12 dB or 0 dB“ ([Logic Pro Help](https://www.logicprohelp.com/forums/topic/143411-compressor-auto-gain/)). Das Logic-8-Handbuch selbst habe ich nicht eingesehen.

Auslegung durch Dritte ([ZeroHour](https://zerohour.uk.com/blog/logic-compressor-make-up-gain-auto-gain-explained)):

- Auto Gain rechnet nur mit Bezugspegel, Threshold und Ratio. Das tatsächliche Eingangssignal spielt keine Rolle.
- Beispiel 0 dB: Threshold −10 dB, Ratio 2:1 ergibt +5 dB.
- Beispiel −12 dB: Threshold −15 dB, Ratio 3:1 ergibt +2 dB.
- Liegt die Schwelle über dem Bezugspegel, gibt es keine Kompensation.

Daraus die Formel (Annahme, deckt alle drei Angaben):

```
G_auto = max(0, Bezug − Threshold) · (1 − 1/Ratio)      Bezug = 0 dB oder −12 dB
```

Für Bezug 0 dB ist das der Betrag von T − T/R aus dem Logic-7-Handbuch. Ein Faktor ½, wie er in der Aufgabenstellung als Möglichkeit genannt war, kommt in keiner Quelle vor.

Offen bleibt:

- Ob das Knie in die Rechnung eingeht: nicht belegt.
- Ob die Formel für alle sieben Typen gleich ist: nicht belegt. Die Typen haben unterschiedliche Reduktionsgrenzen (Abschnitt 3.1); eine typunabhängige Formel würde bei Typen mit niedriger Grenze überkompensieren.
- Forennutzer nennen das Ergebnis schwer vorhersagbar: Mal bringt das Umschalten zwischen 0 dB und −12 dB kaum Unterschied, mal einen großen ([Logic Pro Help](https://www.logicprohelp.com/forums/topic/143411-compressor-auto-gain/)). Lagerfeldt warnt vor Übersteuerung des Ausgangs bei heißen Eingangspegeln ([Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).

Hallum hat mit eingeschaltetem Auto Gain gemessen, Lagerfeldt empfiehlt „Auto Gain@0“ für paralleles Zerdrücken mit dem Studio VCA ([Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin), [Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf)).

---

## 5. Auto Release

- Apple (belegt): Die Release-Zeit passt sich dem Material an. Das Verhalten und das Ergebnis ändern sich mit der Stellung des Release-Reglers ([Hauptparameter](https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac)).
- Lagerfeldt (Messung Dritter, [Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)): Es ist kein vollautomatisches Release. Der Regler bleibt der Ausgangspunkt, um den die Automatik verstellt. Einzige Ausnahme ist Classic VCA mit vollautomatischem Attack und Release. Er empfiehlt, Auto Release fast immer eingeschaltet zu lassen.
- Wie die Automatik rechnet, sagt Lagerfeldt nur allgemein für „die meisten“ Auto-Release-Schaltungen: Vergleich von Spitzen- und RMS-Energie (Crest-Faktor); viel Spitze bei wenig Mittelwert verkürzt, viel Mittelwert verlängert ([Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)). Dass Logic so arbeitet, ist damit **nicht belegt**.
- Sound On Sound 2010 zum alten Kompressor: Auto „scheint vom tieffrequenten Anteil des Signals beeinflusst zu werden“ und verhält sich nicht wie das Auto-Release des SSL ([Sound On Sound 2010](https://www.soundonsound.com/techniques/compressor-circuits)).
- Der eingebaute Limiter nutzt Auto Release nicht ([Artikel, Kommentare](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Bereich der automatischen Verstellung, Zeitkonstanten, Unterschiede je Typ: **nicht belegt**.

---

## 6. Knee

- Apple (belegt, [Use Compressor](https://support.apple.com/guide/logicpro/use-compressor-lgcef1bec9f3/mac)): Bei Knee nahe 0 werden Pegel knapp unter der Schwelle nicht komprimiert, Pegel an der Schwelle mit der vollen Ratio. Ein höherer Wert verstärkt die Kompression schon bei Annäherung an die Schwelle.
- Logic 7 (belegt, [Plug-In Reference](https://cf3.zzounds.com/media/LogicPro7_PlugInReference-25e92e5f07cddd20f0a626405ebbf187.pdf)): Knee bestimmt nur die Form der Kompression, nicht ihre Stärke.
- Die Graph-Ansicht zeichnet das Knie als Rundung am Übergang ([MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/)).
- Die Wirkung des Nennwerts unterscheidet sich je Typ ([Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf)): linear proportional bei den drei Vintage-Typen, „umgekehrte Glockenkurve“ bei Platinum Digital. Studio VCA, Studio FET und Classic VCA haben ein festes, weiches Knie.
- Praxiswerte aus Artikeln: 0,1 für das harte Knie des SSL, 0,9 oder mehr für das weiche des LA-2A ([Sound On Sound 2010](https://www.soundonsound.com/techniques/compressor-circuits)); 1,0 als „weites“ Knie ([MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/)).
- **Abbildung von 0 … 1 auf eine Kniebreite in dB: nicht belegt.** Keine Quelle nennt eine Zahl oder zeigt eine vermessene Kennlinie.

Annahme für die Umsetzung: Kniebreite W = Knee · W_max, symmetrisch um die Schwelle, quadratische Interpolation im dB-Bereich. W_max muss frei gewählt werden; als Anhaltspunkt taugt nur die Beobachtung, dass der Vintage VCA bei Knee 1,0 und 2:1 über einen weiten Pegelbereich erst bei etwa 1,5:1 liegt ([MusicTech](https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/)).

---

## 7. Side-Chain-Filter, Listen, externe Quelle

- Die Side Chain ist das Steuersignal. Standard ist „Internal“: Der Kompressor hört auf die Spur, auf der er sitzt. Im Kopf des Plugin-Fensters wählt man im Einblendmenü „Side Chain“ eine andere Spur oder einen Bus (belegt, [Side Chain](https://support.apple.com/guide/logicpro/compressor-side-chain-parameters-lgce0b2501de/mac)).
- Die Side-Chain-Parameter wirken auf das Steuersignal, egal ob intern oder extern (belegt, [Side Chain](https://support.apple.com/guide/logicpro/compressor-side-chain-parameters-lgce0b2501de/mac)).
- Das externe Signal steuert nur; es läuft nicht durch den Kompressor (belegt, [Use Compressor](https://support.apple.com/guide/logicpro/use-compressor-lgcef1bec9f3/mac)).
- Die externe Quelle ersetzt die interne, sobald man im Fensterkopf eine andere Quelle wählt ([Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Das Filter formt nur die Detektion. Komprimiert wird weiter das volle Breitbandsignal; es ist keine Mehrbandkompression. Ein Filter kann zu weniger Kompression führen (Hochpass gegen Subbass) oder zu mehr (Anhebung mit ParEQ) ([Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Listen legt das gefilterte Side-Chain-Signal auf den Ausgang des Plugins. Nach dem Einstellen schaltet man auf On zurück, dann hört man wieder den Kompressor mit aktivem Filter ([MusicTech](https://musictech.com/tutorials/logic-compressor/), [Sound On Sound 2016](https://www.soundonsound.com/techniques/logic-compression-sessions)).
- Max und Sum: Bei Max löst der lautere Kanal aus. Bei Sum wird das Stereosignal in der Detektion zu Mono summiert; gegenphasige Anteile löschen sich aus und lösen keine Kompression aus. Prüfung laut Lagerfeldt: Testton, einen Kanal invertieren, dann komprimiert Sum gar nicht ([Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Platinum Digital im Peak-Modus eignet sich für sauberes Ducking über die externe Side Chain; bei schnellstem Attack können Klicks entstehen ([Lagerfeldt, Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).
- Nicht belegt: Flankensteilheit der Filter, Bereiche von Frequency, Q und Gain, ob Listen bei externer Quelle das externe Signal ausgibt (anzunehmen), ob die versteckte Bassgewichtung der Typen vor oder nach dem Filter sitzt.

---

## 8. Eckdaten der Hardware-Vorbilder

### 8.1 UREI / Universal Audio 1176LN (Vorbild der FET-Typen)

Quelle: Handbuch der UA-Neuauflage, die den Revisionen D/E folgt ([1176LN-Handbuch](https://c3.zzounds.com/media/1176LN_manual-1a90c9dff91ec30316551923e877c4d0.pdf)). Alles belegt.

- Attack 20 bis 800 Mikrosekunden; Release 50 ms bis 1,1 s. Schnellste Zeit jeweils im Uhrzeigersinn am Anschlag.
- Ratio 20:1, 12:1, 8:1, 4:1 über Tasten.
- Feste Schwelle; der Input-Regler bestimmt die relative Schwelle und die Menge der Reduktion.
- Feedback-Kompressor: Die Side Chain greift das Signal nach der Reduktionsstufe ab.
- Der FET arbeitet als spannungsgesteuerter Widerstand in einem Spannungsteiler. FETs sind nichtlinear; die LN-Schaltung hält den FET möglichst im linearen Bereich.
- Verzerrung unter 0,5 % THD von 50 Hz bis 15 kHz mit Limiting bei 1,1 s Release. Rauschabstand über 81 dB. Frequenzgang ±1 dB von 20 Hz bis 20 kHz.
- Eingangsübertrager bei D/E, ab Revision G ein Differenzverstärker; Class-A-Ausgangsstufe bei D/E, später Class AB; eigener Ausgangsübertrager.
- Rev H („Silverface“): Hallum fand keine veröffentlichten Verzerrungsdaten ([Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)).
- Detektorart Peak oder RMS: im Handbuch nicht benannt; nicht belegt.

### 8.2 Teletronix LA-2A (Vorbild des Vintage Opto)

Quelle: Handbuch der UA-Neuauflage ([LA-2A-Handbuch](https://www.adorama.com/col/productManuals/UALA2AD.pdf)). Alles belegt, soweit nicht anders vermerkt.

- Zwei Regler: Peak Reduction und Gain. Peak Reduction stellt die Verstärkung der Side Chain; die Schwelle ist fest.
- Schalter Limit/Compress ändert die Kennlinie: Compress sanfter mit niedriger Ratio, Limit mit höherer.
- Attack: „very fast“ ohne Zahl im Handbuch. Universal Audio nennt an anderer Stelle 10 ms ([UA-Hilfeseite](https://help.uaudio.com/hc/en-us/articles/206356233-Teletronix-LA-2A-Classic-Leveling-Amplifier), nur Überschriften abrufbar; die Zahl stammt aus dem Suchtreffer-Auszug).
- Release: etwa 0,06 s für 50 %, dann 0,5 bis 5 s bis zum vollständigen Rückgang, abhängig von der vorherigen Reduktion.
- T4-Zelle: Elektrolumineszenz-Folie plus Cadmiumsulfid-Fotowiderstand. Zweistufiger Abfall: in 40 bis 80 ms auf etwa den halben Dunkelwiderstand, der Rest über bis zu mehrere Sekunden. „Gedächtnis“: Das Release wird langsamer, je länger und je stärker komprimiert wurde.
- Bis 40 dB Reduktion. Verzerrung unter 0,35 % bei +10 dBm und unter 0,75 % bei +16 dBm. Frequenzgang ±0,1 dB von 30 Hz bis 15 kHz. Rauschen 75 dB unter +10 dBm.
- Side Chain mit einstellbarer Höhenanhebung (R37), ab Werk flach; aufgedreht reagiert das Gerät empfindlicher auf Höhen.
- Röhrenschaltung; das Handbuch nennt ihn „tube-based“.
- Topologie: Sekundärquellen zählen den LA-2A und fast alle optischen Designs zu den Feedback-Kompressoren ([SonicScoop](https://sonicscoop.com/feedback-vs-feed-forward-compression-differences-need-know/), [Sound On Sound, Topologie](https://www.soundonsound.com/sound-advice/compressor-topology)).
- Sound On Sound nennt die Ratio „angeblich fest 4:1“, schwankend mit der Frequenz ([Sound On Sound 2010](https://www.soundonsound.com/techniques/compressor-circuits)).
- Gemessen an Hardware: 0,2 % THD bei 0 dBu, 0,90 % bei +16 dBu (Moore et al. 2016, zitiert bei [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)). Für den 1176 nennt dieselbe Quelle 0,25 % bei +16 dBu.

### 8.3 SSL G Series Bus Compressor (Vorbild des Vintage VCA)

- Attack 0,1 / 0,3 / 1 / 3 / 10 / 30 ms; Release 0,1 / 0,3 / 0,6 / 1,2 s oder Auto. Bei Auto hängt die Release-Zeit von der Dauer der Programmspitze ab (belegt für die lizenzierte Nachbildung, [Waves-Handbuch](https://archive.org/stream/SSL_Comp_owners_manual/SSL_Comp_owners_manual_djvu.txt)).
- Ratio 2:1, 4:1, 10:1; Threshold −20 bis +20 dB (Tabelle bei [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin), dort aus dem SSL-Handbuch).
- Attack, Ratio und Release sind Stufenschalter; Threshold und Make-Up stufenlos (belegt, [SSL, 500er-Modul](http://sslweb.solidstatelogic.com.s3.amazonaws.com/content/500format/pdfs/documents/Bus-Compressor-for-500-Format-Racks-User-Guide.pdf)).
- Der Kniepunkt verschiebt sich absichtlich mit der Ratio: Eine kleinere Ratio senkt die wirksame Schwelle (belegt, [SSL, 500er-Modul](http://sslweb.solidstatelogic.com.s3.amazonaws.com/content/500format/pdfs/documents/Bus-Compressor-for-500-Format-Racks-User-Guide.pdf)).
- Detektion: Linker und rechter Kanal werden getrennt mit einem echten Spitzenwert-Vollweggleichrichter gleichgerichtet; der lautere Kanal steuert die Reduktion beider („dominant sidechain“) (belegt, [SSL, 500er-Modul](http://sslweb.solidstatelogic.com.s3.amazonaws.com/content/500format/pdfs/documents/Bus-Compressor-for-500-Format-Racks-User-Guide.pdf)). Annahme: Das entspricht „Max“ in Logic.
- Topologie: Sound On Sound und SonicScoop zählen ihn zu den Feedback-Kompressoren ([Sound On Sound, Topologie](https://www.soundonsound.com/sound-advice/compressor-topology), [SonicScoop](https://sonicscoop.com/feedback-vs-feed-forward-compression-differences-need-know/)). SSL selbst schreibt zum neueren „The Bus+“: Die Side Chain habe an sich eine Feedback-Topologie, ihr Signal komme aber aus einer Feed-forward-Position; erst der F/B-Schalter greift nach dem Haupt-VCA ab (Handbuchzitat bei [Vintage King](https://vintageking.com/blogs/gear-demos/exploring-the-ssl-the-bus-stereo-bus-compressor)). Das passt zu Lagerfeldts Einstufung des Vintage VCA als Feed-forward.
- Verzerrung laut SSL: abhängig von Attack, Release und Signalinhalt, ohne Zahl (zitiert bei [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)).

### 8.4 dbx 160 (Vorbild des Classic VCA)

Quelle: Originalhandbuch dbx 160/161 als Scan ([Archivkopie](https://web.archive.org/web/20120328113131/http://mixonline.com/online_extras/dbx_160.pdf)), per Texterkennung gelesen. Alles belegt.

- Echte RMS-Pegelerkennung und Feed-forward-Regelung. Das Handbuch begründet damit, dass hohe Ratios stabil und verzerrungsarm bleiben, während Feedback-Geräte die Ratio begrenzen müssen.
- Keine Regler für Attack und Release. Die Zeiten folgen der Hüllkurve des Signals.
- Attack (Zeit bis 63 % der Pegeländerung): 15 ms bei 10 dB über der Schwelle, 5 ms bei 20 dB, 3 ms bei 30 dB.
- Release-Rate 120 dB pro Sekunde.
- Ratio stufenlos 1:1 bis 120:1 („infinity“).
- Threshold stufenlos 10 mV (−38 dB) bis 3 V (+12 dB).
- Verzerrung: 0,075 % 2. Harmonische bei unendlicher Kompression und +4 dBm; 0,5 % 3. Harmonische typisch bei unendlicher Kompression. Die Texterkennung liest an einer Stelle „0.75%“; Hallum zitiert 0,075 % ([Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)).
- Die 3. Harmonische fällt mit steigender Frequenz um 6 dB pro Oktave (Handbuchangabe, zitiert bei [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)).
- Hartes Knie: Das Handbuch des späteren 160A stellt „OverEasy“ der „klassischen Hard-Knee-Kurve des originalen dbx 160, 161 und 162“ gegenüber (laut Suchtreffer-Auszug aus dem 160A-Handbuch; die Seite selbst habe ich nicht geöffnet). Lagerfeldt verortet das weiche Knie beim dbx 165 ([Artikel](https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/)).

### 8.5 Focusrite Red 3 (Vorbild des Studio VCA)

- Ein einzelner VCA im Signalweg, Focusrite-Eigenentwicklung, diskret und symmetrisch. Die Side Chain enthält drei VCAs in Reihe und erzeugt getrennte Steuerspannungen für Kompression und Limiting. Die Side-Chain-Elektronik ist Class A. Kompression und Limiting reagieren auf echte Spitzen, nicht auf RMS (belegt, [Focusrite, Red 3 & 7](https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/downloads/red3and72.pdf)).
- Verzerrung 0,02 % bei 0 dBu und 1 kHz, 0,006 % bei +10 dBu, 0,004 % bei +20 dBu. Rauschen besser als −80 dB unter +4 dBu. Frequenzgang 5 Hz bis 200 kHz (−3 dB) (belegt, [Focusrite, Red 3 & 7](https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/downloads/red3and72.pdf)).
- Hardware-Regelbereiche laut Hallums Tabelle: Ratio 1,5:1 bis 10:1, Threshold −24 bis +12 dB, Attack „fast to slow“, Release 0,1 bis 4 s ([Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin)).
- Auto Release: Je länger das Signal über der Schwelle liegt, desto länger das Release; kurze, wenig komprimierte Signale lösen schnell (belegt, [Focusrite, Red-Handbuch](https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/downloads/redrangemanual4.pdf)).
- Focusrites eigenes Plugin beschreibt den Red 3 als Soft-Knee-Kompressor: Schon knapp unter der Schwelle setzt leichte Reduktion ein. Plugin-Bereiche: Ratio 1,5:1 bis ∞:1, Threshold −50 bis −10 dB, Release 0,1 bis 4 s (belegt für das Plugin, [Focusrite, Red Plug-in Suite](https://fael-downloads-prod.focusrite.com/customer/prod/downloads/red_plugin_suite_v2-pdf-en.pdf)).
- Feed-forward oder Feedback: in den Focusrite-Unterlagen **nicht belegt**. Lagerfeldt misst beim Studio VCA Feedback-Verhalten ([Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf)).

---

## 9. Empfohlene Modellierung je Typ

Kennzeichnung in den Zellen: **(M)** Messung Dritter am Plugin, **(B)** belegt durch Apple oder Hardware-Handbuch, **(A)** Annahme. Quellen wie in den Abschnitten 1 bis 8; die Messangaben stammen aus dem [Cheat Sheet](https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf) und von [Hallum](https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin).

| Typ | Detektor-Topologie | Detektorart | Knieform | Zeitverhalten | Sättigung |
|---|---|---|---|---|---|
| Platinum Digital | Feed-forward (M) | Peak oder RMS umschaltbar (B), Standard RMS (M); frequenzlinear (M) | einstellbar 0 … 1 (B); Wirkung des Nennwerts nichtlinear, „umgekehrte Glocke“ (M); quadratisches Knie im dB-Bereich (A) | Attack 0 … 200 ms, Release 5 ms … 5 s (M); eher langsames Release (M); einfache einpolige Glättung (A) | praktisch keine; höchstens schwache 3. Harmonische (M); kein Rauschen (M); Reduktion bis 48 dB (M) |
| Studio VCA | Feedback (M) | Peak (M); beim Vorbild echte Spitzen (B); leichte Bassgewichtung (M) | fest, weich (M); Soft Knee beim Focusrite-Plugin (B); Ratio wirkt als sanfte umgekehrte Glocke (M) | Attack und Release einstellbar (M), schneller und linearer als Vintage VCA (M); Reduktionsgrenze 36 dB, stark von der Ratio abhängig, bei 1,3:1 etwa 5 dB (M) | ungerade Harmonische, stark, wächst mit Reduktion und kurzen Zeiten (M); kein Rauschen (M); Nachbildung als Intermodulation durch schnelle Gain-Änderung statt statischer Kennlinie (A) |
| Studio FET | Feedback (M); wie 1176 (B) | Peak (M); leichte Bassgewichtung (M) | fest, sanft (M) | Attack und Release einstellbar (M); Attack-Regler bis 0 ms (M); Reduktionsgrenze 26 dB, mittlere Ratio-Abhängigkeit (M); nur Abschwächung (B) | ungerade Harmonische, stark, wächst mit Reduktion (M); bei kurzen Zeiten der am stärksten verzerrende Typ (M); kein Rauschen (M); keine geraden Harmonischen nötig, das Plugin hat sie auch nicht (M) |
| Classic VCA | Feed-forward (M); wie dbx 160 (B) | RMS (M); wie dbx 160 (B); leichte Bassgewichtung (M) | fest, weich nach Art OverEasy (M) | keine Regler, programmabhängig (M, B); Startwerte aus dem dbx-Handbuch: Attack 15/5/3 ms für 10/20/30 dB, Release 120 dB/s (B für die Hardware, A für das Plugin); Reduktionsgrenze 44 dB (M) | ungerade mit Betonung der 3., mittlere Stärke, wächst mit Reduktion (M); bleibt auch unter Extremlast sauber (M); kein Rauschen (M) |
| Vintage VCA | Feed-forward (M); Hardware gilt als Feedback mit Feed-forward-Abgriff (B) | Peak (M); wie SSL (B); mittlere Bassgewichtung (M) | einstellbar, linear proportional (M); bei Knee 1,0 und 2:1 startet die Ratio bei etwa 1,5:1 (M) | Attack und Release stufenlos (M); kein vollautomatisches Release (M); Reduktionsgrenze 48 dB ohne Ratio-Abhängigkeit (M) | ungerade Harmonische, stark, laut Lagerfeldt fest und nicht von der Reduktion abhängig (M); unter starker Kompression und kurzen Zeiten extrem (M); hoher Rauschanteil (M); Rauschpegel frei zu wählen (A) |
| Vintage FET | Feedback (M); wie 1176 (B) | Peak (M); mittlere Bassgewichtung (M) | einstellbar, linear proportional (M); Ratio linear, mit logarithmischem Knie nahe der Reduktionsgrenze (M) | Attack und Release einstellbar (M); Reduktionsgrenze nur 19 dB (M); nur Abschwächung (B) | ungerade Harmonische, stark, fest (M); hoher Rauschanteil (M); rauer als Studio FET (M) |
| Vintage Opto | Feedback (M); wie LA-2A (B für Sekundärquellen) | „Peak-ish“ (M); starke Bassgewichtung (M) | einstellbar, linear proportional (M); Ratio sanft logarithmisch (M) | Attack und Release einstellbar (M); nichtlinear (B); kein echtes zweistufiges Release (M); Überschwingen unter Extremlast (M); Reduktionsgrenze 41 dB (M); wer näher an die Hardware will: zweistufiges Release mit 60 ms für 50 % und 0,5 … 5 s Rest, abhängig von Dauer und Tiefe der Reduktion (B für die Hardware, A als Abweichung von Logic) | gering, ungerade, vor allem beim Einsetzen der Reduktion (M); geringer Rauschanteil (M) |

Für alle Typen gleich:

- Auto Gain nach der Formel aus Abschnitt 4 (A, gestützt auf B).
- Auto Release verstellt um den Reglerwert herum, außer bei Classic VCA (M); Rechenweg frei zu wählen (A).
- Distortion als eigenständiger Clipper nach Make Up: Soft mit Knie und +3 dB Vorverstärkung, Hard mit kleinem Knie und +1,5 dB, Clip als hartes Abschneiden bei 0 dB (M).
- Limiter typunabhängig, Schwelle ab −10 dB (M für die Untergrenze); Platz im Signalweg vor Output Gain (A).
- Mix nach Make Up und vor Output Gain (M); lineare Überblendung (A).
- Kein Lookahead und keine Latenz als Ausgangspunkt (A); die Final-Cut-Fassung hat eine Lookahead-Taste (B).

---

## 10. Was nicht belegbar war

- Wertebereiche von Input Gain, Make Up, Output Gain, Limiter Threshold (Obergrenze), Mix, Side-Chain-Frequency, Q und Gain.
- Skala und Teilung des Gain-Reduction-Meters.
- Abbildung des Knee-Werts auf eine Breite in dB.
- Zeitkonstanten und Kurvenformen von Attack und Release je Typ; Zeiten des Classic VCA.
- Rechenweg und Bereich von Auto Release.
- Ob Auto Gain das Knie und den Typ berücksichtigt.
- Reihenfolge von Distortion, Mix und Limiter; Mischgesetz des Mix-Reglers.
- Latenz in Samples; ob der Logic-Compressor intern Lookahead nutzt; Oversampling.
- Frequenzgang des Signalwegs je Typ; Pegeländerung ohne Kompression; Rauschpegel.
- Negative Ratio oder Überkompression beim Opto.
- Vermessene Kennlinien aus Plugin Doctor, Bertom Curve Analyzer oder DDMF.
- Messungen aus YouTube-Analysen der genannten Kanäle.

Diese Lücken lassen sich nur an einem Rechner mit Logic schließen. Jemand mit Mac und Logic könnte in einer Stunde die Reglerbereiche ablesen und mit Testtönen Kennlinie, Sprungantwort und Latenz je Typ aufnehmen.

---

## 11. Quellen

### Apple

- Compressor in Logic Pro for Mac (Übersicht): https://support.apple.com/guide/logicpro/lgcef1bec0a5/mac
- Compressor main parameters in Logic Pro for Mac: https://support.apple.com/guide/logicpro/compressor-main-parameters-lgcead9636ef/mac
- Compressor output parameters in Logic Pro for Mac: https://support.apple.com/guide/logicpro/compressor-output-parameters-lgcec5af48de/mac
- Compressor side chain parameters in Logic Pro for Mac: https://support.apple.com/guide/logicpro/compressor-side-chain-parameters-lgce0b2501de/mac
- Use Compressor in Logic Pro for Mac: https://support.apple.com/guide/logicpro/use-compressor-lgcef1bec9f3/mac
- Logic Pro für iPad, Compressor main parameters: https://support.apple.com/guide/logicpro-ipad/lpip25f51558/ipados
- Logic Pro für iPad, Compressor output parameters: https://support.apple.com/guide/logicpro-ipad/lpip3266d8ab/ipados
- Logic Pro für iPad, Compressor side chain parameters: https://support.apple.com/guide/logicpro-ipad/lpip1cc06e29/ipados
- Compressor effect controls in Final Cut Pro for Mac: https://support.apple.com/guide/final-cut-pro-logic-effects/lgex931a1d54/mac
- Logic Pro X 10.1, Compressor main parameters (alte Fassung): https://help.apple.com/logicpro-effects/mac/10.1/en.lproj/lgcead9636ef.html
- Logic Pro 9 Effects, Compressor: https://help.apple.com/logicpro/mac/9.1.6/en/logicpro/effects/chapter_4_section_3.html
- Logic Pro 7 Plug-In Reference (PDF, Kopie bei zZounds): https://cf3.zzounds.com/media/LogicPro7_PlugInReference-25e92e5f07cddd20f0a626405ebbf187.pdf
- Logic Pro X 10.1 release notes: https://support.apple.com/en-ae/101515

### Messungen und Analysen Dritter

- Holger Lagerfeldt, Logic Pro X Compressor Circuit Types Cheat Sheet v1.9 (PDF): https://soundclass.dk/centerforlydteknik/download/pdf/logic-pro-x-compressor-circuit-type-cheat-sheet.pdf
- Holger Lagerfeldt, Logic Pro's Compressor circuit types (Artikel mit Kommentaren): https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/ – Archivkopie: http://web.archive.org/web/20250805150029/https://www.logicprohelp.com/articles/logic-pros-compressor-circuit-types-r17/
- Richard Hallum, An investigation of distortion characteristics in the Logic Pro X Compressor Plugin: https://www.researchgate.net/publication/309653477_An_investigation_of_distortion_characteristics_in_the_Logic_Pro_X_Compressor_Plugin
- Gearspace, The Ultimate Plugin Analysis Thread – Logic Compressor: https://gearspace.com/board/apple-logic-pro/1102425-ultimate-plugin-analysis-thread-logic-compressor.html
- Gearspace, Compressor: Difference Make up and Output gain: https://gearspace.com/board/apple-logic-pro/1066036-compressor-difference-make-up-output-gain.html
- HEA Music, Harmonic analysis of different plugins: https://www.heamusic.com/Documents/Plugins/Harmonic_Plugins.html
- Sage Audio, Compression Masterclass: https://www.sageaudio.com/articles/compression-masterclass

### Artikel und Foren

- Sound On Sound, Logic Compression Sessions (2016): https://www.soundonsound.com/techniques/logic-compression-sessions
- Sound On Sound, Compressor Circuits (2010): https://www.soundonsound.com/techniques/compressor-circuits
- Sound On Sound, Logic Pro 10.1 adds new plug-ins (News): https://www.soundonsound.com/news/logic-pro-101-adds-new-plug-ins-midi-automation-tools
- Sound On Sound, Feed-forward Or Feedback?: https://www.soundonsound.com/sound-advice/compressor-topology
- MusicRadar, Fantastic (stock) plugins and how to use them: Logic Pro Compressor: https://www.musicradar.com/how--to/stock-plugins-logic-compressor
- MusicTech, Understanding compressor circuit types in Logic: https://musictech.com/tutorials/logic-pro/understanding-compressor-circuit-types-in-logic/
- MusicTech, Logic Compressor (Side Chain): https://musictech.com/tutorials/logic-compressor/
- We Rave You, The 7 different emulations included in Logic Pro X stock compressor explained: https://weraveyou.com/tech/logic-pro-x-stock-compressor-emulations-explained/
- Logic Studio Training, Compressor Circuit Types Demystified: https://logicstudiotraining.com/logic-pro-x-plugins-compressor-circuit-types/
- Why Logic Pro Rules, The 3 Most Overlooked Features of the Logic Compressor: https://whylogicprorules.com/3-features-logic-compressor/
- ZeroHour, Logic Compressor: Make Up Gain & Auto Gain Explained: https://zerohour.uk.com/blog/logic-compressor-make-up-gain-auto-gain-explained
- James Zhan, Logic Pro Stock Compressors Guide: https://journal.james-zhan.com/logic-pro-11-stock-compressors/
- Logic Pro Help, Compressor: Auto Gain: https://www.logicprohelp.com/forums/topic/143411-compressor-auto-gain/
- Logic Pro Help, latency with compressor on channel strip: https://www.logicprohelp.com/forums/topic/149042-latency-with-compressor-on-channel-strip/
- SonicScoop, Feedback Vs. Feed-Forward Compression: https://sonicscoop.com/feedback-vs-feed-forward-compression-differences-need-know/
- Vintage King, Exploring the SSL THE BUS+ (mit Handbuchzitat): https://vintageking.com/blogs/gear-demos/exploring-the-ssl-the-bus-stereo-bus-compressor

### Hardware-Handbücher

- Universal Audio 1176LN, Handbuch: https://c3.zzounds.com/media/1176LN_manual-1a90c9dff91ec30316551923e877c4d0.pdf
- Universal Audio / Teletronix LA-2A, Handbuch: https://www.adorama.com/col/productManuals/UALA2AD.pdf
- Universal Audio, Teletronix LA-2A Classic Leveling Amplifier (Hilfeseite): https://help.uaudio.com/hc/en-us/articles/206356233-Teletronix-LA-2A-Classic-Leveling-Amplifier
- Solid State Logic, G Series Bus Compressor Module for 500 Format Racks, User Guide: http://sslweb.solidstatelogic.com.s3.amazonaws.com/content/500format/pdfs/documents/Bus-Compressor-for-500-Format-Racks-User-Guide.pdf
- Waves, SSL G-Master Buss Compressor, Handbuch (Volltext): https://archive.org/stream/SSL_Comp_owners_manual/SSL_Comp_owners_manual_djvu.txt
- dbx Model 160/161, Instruction Manual (Scan): https://web.archive.org/web/20120328113131/http://mixonline.com/online_extras/dbx_160.pdf
- Focusrite, Red Range – Red 3 & 7 (Datenblatt): https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/downloads/red3and72.pdf
- Focusrite, Red Range Manual: https://fael-downloads-prod.focusrite.com/customer/dev/s3fs-public/downloads/redrangemanual4.pdf
- Focusrite, Red Plug-in Suite User Guide: https://fael-downloads-prod.focusrite.com/customer/prod/downloads/red_plugin_suite_v2-pdf-en.pdf

### Gesucht, aber nicht abrufbar

- Logic Pro Help, Logic Pro X Compressor Circuit Type Cheat Sheet (Forenthema, ältere Fassung): https://www.logicprohelp.com/forums/topic/118846-logic-pro-x-compressor-circuit-type-cheat-sheet/
- Logic Pro Help, Logic's Compressor – the 0db and -12db buttons for make-up gain: https://www.logicprohelp.com/forums/topic/159375-logics-compressor-the-0db-and-12db-buttons-for-make-up-gain/
- Ask.Video, Logic Compressor Auto-Release: https://test.ask.video/forums/audio/logic-pro/thread/9166-logic-compressor-auto-release
- macProVideo, Exploring Logic Pro X's Compressor Circuit Types: https://www.macprovideo.com/article/audio-software/exploring-logic-pro-xs-compressor-circuit-types
