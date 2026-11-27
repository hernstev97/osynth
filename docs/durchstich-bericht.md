# OSYNTH: Durchstich-Bericht

Stand 27.11.2026. Rechner: Intel Core i7-13700F, RTX 4070 Ti, CachyOS mit Kernel 7.3, KDE Plasma 6.8.3 unter Wayland, PipeWire 1.6.11 mit `pipewire-jack`.

Die Frage war, ob deine fünf harten Anforderungen auf einer eigenen Engine in Rust tragen, bevor wir die DAW bauen. Kurz: Ja. Vier Punkte habe ich mit echten Plugins, echten Monitoren und Messwerten belegt. Den Time-Stretch hast du blind bewertet. Kein Verfahren gewinnt überall, zwei zusammen erreichen aber das Niveau der neu eingespielten Fassung. Eine Grenze bleibt auf jedem Weg bestehen: Fremde Plugins zeigen ihre Fenster unter Linux über X11 und damit über XWayland. Die OSYNTH-Oberfläche selbst braucht kein X11.

## Übersicht

| # | Anforderung | Urteil | Wichtigster Beleg |
|---|---|---|---|
| 1 | Kein X11, scharf bei Skalierung 1,7 und 1 | **geht** | egui-Fenster ohne `DISPLAY` gestartet, keine X11-Bibliothek im Programm. 1-Pixel-Streifen bleiben auf DP-2 und HDMI-A-1 zu 100 % reines Schwarz/Weiß |
| 2 | CLAP und VST3 | **geht** | Serum 2 (VST3), Dragonfly Hall und Spectral Shift (CLAP), Pro-Q 4 (VST3 über yabridge) laufen in OSYNTH-Plugin-Prozessen |
| 3 | Time-Stretch und Pitch in guter Qualität | **geht** (mit zwei Modi) | Blindtest: Signalsmith für Drum-Tempo, Rubber Band R3 für Melodisches und Pitch, zusammen Ø 80 von 100, die neu eingespielte Fassung kommt auf Ø 76 |
| 4 | Plugin-Absturz kostet nichts | **geht** | `kill -9` auf Serum 2 und Dragonfly: Drums laufen durch, kein Aussetzer, Neustart mit bytegleichem Zustand |
| 5 | Versionierung, einfach wie „Git für Musik“ | **geht** | Skizze mit 9 bestandenen Tests, Vergleich in Klartext, Varianten, Prüfung, Sicherung |
| + | Echtzeit: Audio-Thread reserviert nichts, blockiert nicht | **geht** | 0 Reservierungen in allen Läufen, Gegenprobe schlägt an. RealtimeSanitizer findet nur die beabsichtigte, befristete Übergabe an den Plugin-Prozess |
| | Plugin-Fenster unter Wayland | **geht mit Einschränkung** | Serum 2 öffnet über XWayland. Mit Skalierungsfaktor 1,7 auf DP-2 scharf, auf HDMI-A-1 von KWin verkleinert und etwas weicher |

---

## 1. Wayland und Schärfe

### Was ich gebaut habe

Drei kleine Testfenster mit demselben Testbild: Text in 10 bis 18 px, Umlaute, dazu Streifen, die genau **ein physisches Pixel** breit sind. Die Streifen sind der eigentliche Test. Zeichnet ein Programm in voller Auflösung, sieht man sauberes Schwarz/Weiß. Rechnet der Compositor ein kleineres Bild hoch, wird daraus eine graue Fläche.

- `crates/ui-probe-egui`: egui 0.37 mit wgpu (Vulkan). Gebaut **ohne** das X11-Feature, also nur mit Wayland. Dazu eine kleine DAW-Attrappe mit Lineal, Spuren, Wellenformen und Fader.
- `crates/ui-probe-slint`: Slint 1.19 mit winit (nur Wayland) und femtovg.
- `crates/ui-probe-gtk`: GTK 4.24 über gtk4-rs, Zeichenfläche mit Cairo.

Jedes Fenster habe ich ohne `DISPLAY` gestartet. Ein Programm, das X11 bräuchte, könnte so gar nicht laufen. Danach hat ein KWin-Skript das Fenster auf DP-2 und dann auf HDMI-A-1 in den Vollbildmodus geschaltet. Die Screenshots kommen über KWins ScreenShot2-Schnittstelle in nativer Auflösung (3840×2160 bzw. 1920×1080), also ohne Umrechnung.

### Ergebnis

| Toolkit | X11-Verbindungen | Skalierung laut Wayland | 1-px-Streifen DP-2 (1,7) | 1-px-Streifen HDMI-A-1 (1,0) |
|---|---|---|---|---|
| egui 0.37 + wgpu | 0 | `preferred_scale(204)` = 1,7 und `(120)` = 1,0 | **100 % rein** | **100 % rein** |
| Slint 1.19 + femtovg | 0 | dasselbe | **100 % rein** | rein, Kanten minimal geglättet |
| GTK 4.24, Cairo | 0 | dasselbe | **nur 45 % rein, 40 % mittelgrau (Moiré)** | 100 % rein |

Alle drei nutzen die Wayland-Protokolle für fraktionale Skalierung (`wp_fractional_scale_v1` und `wp_viewporter`) und liefern auf DP-2 ein Bild mit 3840×2160 Pixeln. Text ist bei allen dreien scharf. Den Unterschied machen eigene Zeichnungen wie Wellenformen, Raster und Fader: egui und Slint treffen das Pixelraster exakt, GTKs Cairo-Fläche bei 1,7 nicht.

![Vergleich der Toolkits auf DP-2, 2-fach vergrößert](bilder/ui/vergleich-dp2-zoom.png)

Ganze Screenshots: [egui DP-2](bilder/ui/egui-DP-2.png), [egui HDMI-A-1](bilder/ui/egui-HDMI-A-1.png), [Slint DP-2](bilder/ui/slint-DP-2.png), [GTK DP-2](bilder/ui/gtk-DP-2.png).

![egui auf DP-2, Skalierung 1,7, Vollbild](bilder/ui/egui-DP-2.png)

### Ein Haken bei egui, gelöst

Mit der Barrierefreiheits-Schnittstelle AccessKit zieht egui über `accesskit_winit` die X11-Teile von winit mit ins Programm. Sie bleiben ungenutzt, sind aber da. Ohne AccessKit enthält das Programm **null** X11-Crates (`cargo tree`) und keine X11-Bibliothek (`ldd`, `strings`). Für dich als einzigen Nutzer ist AccessKit verzichtbar. Später lässt sich das auch upstream sauber trennen.

### Warum egui

- Eine DAW besteht zum großen Teil aus selbst gezeichneten Flächen: Arrangement, Pianoroll, Wellenformen, Automationskurven, Mixer. In egui ist das der Normalfall. Für sehr viele Wellenformen kann man an einzelnen Stellen direkt mit wgpu auf der Grafikkarte zeichnen.
- Slint ist ebenso scharf und hat die hübschere, deklarative Oberflächensprache. Freies Zeichnen mit tausenden Linien pro Bild ist dort aber umständlich (nur `Path`-Elemente, kein Zeichen-Canvas). Für Dialoge und Einstellungen wäre Slint angenehmer, für das Arrangement egui.
- GTK fällt wegen der unscharfen Zeichenfläche bei 1,7 heraus. Qt habe ich nicht gebaut. Es kann Wayland gut, bringt aber C++ und eine zweite Welt neben Rust mit.

Der Preis für egui: Es sieht von Haus aus nach Entwicklerwerkzeug aus. Den cleanen Logic-Look müssen wir selbst gestalten (Farben, Schrift, eigene Widgets). Das ist Arbeit, aber kein Risiko.

**Urteil: geht.**

---

## 2. Plugins in eigenen Prozessen

### Aufbau

```
OSYNTH-Engine (Rust, JACK über PipeWire)
 ├─ Audio-Thread: mischt Spuren, stößt Plugin-Prozesse an
 ├─ Aufsicht: erkennt Abstürze, startet neu, setzt Zustand
 │
 ├── osynth-plugin-worker  ← Serum 2 (VST3)        ┐ je ein eigener Prozess,
 ├── osynth-plugin-worker  ← Dragonfly Hall (CLAP) │ Audio über gemeinsamen
 └── osynth-plugin-worker  ← Pro-Q 4 (yabridge)    ┘ Speicher (memfd)
```

- `crates/osynth-ipc`: gemeinsamer Speicherblock pro Plugin mit Audio-Ein- und -Ausgang, MIDI und Parameteränderungen. Engine und Plugin-Prozess wecken sich über prozessübergreifende Futexe. Die Engine wartet höchstens 60 % der Blockdauer. Ist das Plugin bis dahin nicht fertig oder tot, spielt die Spur diesen Block ohne das Plugin. Die Engine bleibt nie hängen.
- `crates/osynth-plugin-worker`: lädt genau ein Plugin.
  - **VST3** über die Rust-Bindings `vst3` 0.3, die aus den offiziellen SDK-Headern erzeugt sind. Selbst gebaut: Host-Kontext, Komponente und Controller verbinden, Busse, Noten, Parameteränderungen, Zustand, Editor mit Linux-`IRunLoop`. Serum 2 bricht übrigens ab, wenn der Host-Kontext keine globale `IRunLoop` anbietet („Serum 2 cannot function because no global IRunLoop was provided“). Jetzt bietet er eine an.
  - **CLAP** über `clack-host` 0.2, eine sichere Rust-Hülle um CLAP.
  - Der Audio-Thread im Plugin-Prozess läuft mit `SCHED_FIFO` 80.
- `crates/osynth-engine-probe`: die Engine. Interne Drum-Spur (damit man hört, dass andere Spuren weiterlaufen), ein Achtel-Arpeggio für Serum, Dragonfly als Hall auf den Drums. Alle Plugin-Prozesse werden **gleichzeitig** angestoßen und dann eingesammelt. So rechnen sie parallel auf verschiedenen Kernen.

### Latenz

Die Übergabe ist synchron: Block raus, Plugin rechnet, Block zurück, alles innerhalb desselben Audio-Blocks. **Die Trennung kostet also 0 Samples zusätzliche Latenz.** Sie kostet nur Zeit im Block, und die habe ich gemessen. Die Gesamtlatenz bleibt die von PipeWire (Puffer) plus das, was ein Plugin selbst meldet: Serum 2, Dragonfly und Pro-Q 4 melden 0. Spectral Shift meldet 7200 Samples (150 ms), das liegt am Verfahren des Plugins.

Gemessen mit `tools/messreihe.sh`, je 12 s pro Lauf, Puffergröße über `PIPEWIRE_LATENCY=<n>/48000` (`pw-jack -p` setzt sie bei laufendem PipeWire nicht durch). Rohdaten: `docs/messungen/plugins/*.json`.

**A. Reine Kosten der Trennung** (Echo-Prozess ohne Plugin: Block hin, kopieren, zurück)

| Puffer (Blockdauer) | Tiefschlaf-Sperre | Rundlauf Median | p99 | Maximum | verpasste Blöcke | Aussetzer (xruns) |
|---|---|---|---|---|---|---|
| 64 (1,33 ms) | nein | 4,5 µs | 24 µs | 92 µs | 0 von 8251 | 0 |
| 64 (1,33 ms) | ja (20 µs) | 4,9 µs | 16 µs | 86 µs | 0 von 8247 | 0 |
| 128 (2,67 ms) | nein | 6,1 µs | 112 µs | 182 µs | 0 von 4124 | 0 |
| 128 (2,67 ms) | ja (20 µs) | 8,3 µs | 18 µs | 56 µs | 0 von 4123 | 0 |
| 256 (5,33 ms) | nein | 10,2 µs | 94 µs | 146 µs | 0 von 2062 | 0 |
| 256 (5,33 ms) | ja (20 µs) | 9,0 µs | 21 µs | 59 µs | 0 von 2062 | 0 |

**B. Serum 2 (VST3) und Dragonfly Hall (CLAP), je eigener Prozess**

| Puffer | Tiefschlaf-Sperre | Serum Rechenzeit Median / max | Dragonfly Median / max | ganzer Audio-Block p99 / max | Anteil an Blockdauer (max) | verpasst | xruns | CPU Engine / Serum / Dragonfly (% eines Kerns) |
|---|---|---|---|---|---|---|---|---|
| 64 | nein | 17 / 276 µs | 27 / 129 µs | 122 / 294 µs | 22 % | 0 | 0 | 3,4 / 2,5 / 3,5 |
| 64 | ja | 39 / 456 µs | 50 / 133 µs | 140 / 503 µs | 38 % | 0 | 0 | 4,0 / 3,9 / 4,3 |
| 128 | nein | 33 / 320 µs | 47 / 122 µs | 260 / 426 µs | 16 % | 0 | 0 | 2,2 / 2,6 / 2,5 |
| 128 | ja | 56 / 481 µs | 105 / 209 µs | 249 / 523 µs | 20 % | 0 | 0 | 2,7 / 2,9 / 4,4 |
| 256 | nein | 132 / 681 µs | 237 / 402 µs | 477 / 829 µs | 16 % | 0 | 0 | 1,8 / 3,5 / 4,7 |
| 256 | ja | 120 / 711 µs | 220 / 352 µs | 617 / 810 µs | 15 % | 0 | 0 | 2,2 / 2,9 / 4,1 |

**C. Acht Plugin-Prozesse gleichzeitig** (je 50 µs künstliche Last. Nacheinander wären es mindestens 400 µs pro Block.)

| Puffer | Tiefschlaf-Sperre | ganzer Audio-Block Median / p99 / max | Anteil an Blockdauer (max) | verpasst | xruns |
|---|---|---|---|---|---|
| 64 | nein | 72 / 140 / 196 µs | 15 % | 0 | 0 |
| 64 | ja | 69 / 94 / 200 µs | 15 % | 0 | 0 |
| 128 | nein | 102 / 208 / 350 µs | 13 % | 0 | 0 |
| 128 | ja | 109 / 155 / 256 µs | 10 % | 0 | 0 |
| 256 | nein | 164 / 247 / 336 µs | 6 % | 0 | 0 |
| 256 | ja | 132 / 181 / 242 µs | 5 % | 0 | 0 |

Was die Zahlen sagen:

- Die Trennung kostet im Mittel **5 bis 10 µs pro Block**. Bei 64 Samples sind das unter 1 % der Blockdauer. In keinem Lauf ging ein Block verloren, in keinem gab es einen Aussetzer.
- Die Ausreißer bis 180 µs kommen nicht von der Trennung, sondern vom Stromsparen der CPU. Dein i7 kennt den Schlafzustand C3 mit **1048 µs** Aufwachzeit, das ist fast ein ganzer 64er-Block. Wartet ein Plugin-Prozess auf den nächsten Block und der Kern schläft tief, dauert das Wecken. Gegenmittel: Solange OSYNTH spielt, hält die Engine `/dev/cpu_dma_latency` offen und erlaubt höchstens 20 µs Aufwachzeit. Du bist in der Gruppe `audio` und darfst das ohne Root. Damit sinkt das p99 bei 128 Samples von 112 auf 18 µs. Die echte DAW sollte das beim Abspielen immer tun.
- Serum 2 mit dem Init-Patch ist leicht. Mit dicken Patches steigt die Rechenzeit. Das ist dann die Rechenzeit des Plugins und keine Frage der Trennung.
- Parallel anstoßen ist wichtig: Acht Plugins mit je 50 µs brauchen zusammen etwa 70 bis 110 µs statt 400 µs.

### Absturztest

Ablauf (`osynth-engine-probe run --plugins serum,dragonfly --crash`, Puffer 128, Bericht in `docs/messungen/absturz/bericht.json`):

```
[  2.00 s] Parameter geändert: Dragonfly Hall Reverb (CLAP) · 'Size' (id 3) auf 46.500
[  2.00 s] Parameter geändert: Serum 2 (VST3) · 'Main Vol' (id 0) auf 0.420
[  3.00 s] Projekt gesichert (target/osynth-probe/projekt.json), Plugin-Zustände: 2
[  5.01 s] >> kill -9 597779 (Serum 2 (VST3)) – Absturz simulieren
[  5.03 s] !! Serum 2 (VST3) (pid 597779) ist abgestürzt. Spur wird ohne Plugin weitergespielt.
[  6.18 s]    Serum 2 (VST3) neu gestartet (pid 597853) in 146 ms, Zustand gesetzt: true,
              Zustand bytegleich: true, Parameterprüfung: Main Vol soll 0.42, ist 0.42
[  9.01 s] >> kill -9 597782 (Dragonfly Hall Reverb (CLAP)) – Absturz simulieren
[  9.02 s] !! Dragonfly Hall Reverb (CLAP) (pid 597782) ist abgestürzt. ...
[ 10.03 s]    Dragonfly Hall Reverb (CLAP) neu gestartet (pid 597973) in 6 ms, Zustand gesetzt: true,
              Zustand bytegleich: true, Parameterprüfung: Size soll 46.5, ist 46.5
```

- **Die Engine läuft weiter.** 0 Aussetzer im ganzen Lauf.
- **Der Ton der anderen Spuren läuft weiter.** Die Aufnahme mit getrennten Spuren zeigt es. Nach dem Absturz von Serum liegen die Drums unverändert bei −42 dB im Mittel. Nach dem Absturz von Dragonfly spielt Serum ohne Unterbrechung bei −22 dB weiter.
- **Erkennung nach 10 bis 20 ms.** Der sterbende Serum-Prozess kostete seine eigene Spur 7 Blöcke (etwa 19 ms), danach war die Spur bis zum Neustart still.
- **Der Projektstand bleibt erhalten.** Die Engine sichert die Plugin-Zustände jede Sekunde atomar in die Projektdatei. Beim Neustart setzt sie den letzten Zustand. Er ist bytegleich, und der zuvor geänderte Parameter hat seinen Wert. Im Pegelverlauf sieht man das: Serum kommt nach dem Neustart mit der leiseren Lautstärke von 2,0 s zurück.
- Die Pause von etwa 1 s vor dem Neustart habe ich absichtlich eingebaut, damit man sie im Bild sieht. Ohne sie ist Serum nach 150 ms wieder da.

![Pegel je Spur beim Absturztest](bilder/absturztest-pegel.png)

### Plugin-Fenster unter Wayland

Ich habe das Fenster von Serum 2 aus seinem Plugin-Prozess geöffnet. Serum bietet nur `X11EmbedWindowID` an. Den Wayland-Typ `WaylandSurfaceID`, den neuere VST3-SDKs kennen, lehnt es ab. Das Fenster ist also ein X11-Fenster über XWayland: ein eigenes, schwebendes Fenster neben OSYNTH.

Dein KWin steht für X11-Programme auf „Skalierung durch die Anwendung“ (`[Xwayland] Scale=1.7`, `Xft.dpi 163`). X11-Fenster bekommen dann echte Pixel, müssen aber selbst groß genug zeichnen:

| Fall | Größe | Schärfe |
|---|---|---|
| DP-2, ohne Skalierungsfaktor | 1190×740 Pixel, nur 59 % der gewohnten Größe | scharf, aber winzig |
| DP-2, OSYNTH sagt Serum `setContentScaleFactor(1.7)` | 2027×1314 Pixel | **scharf und richtig groß** |
| HDMI-A-1, dasselbe Fenster | KWin verkleinert auf 1192×775 | richtig groß, **etwas weicher** |

![Serum 2 Ausschnitte im Vergleich](bilder/plugins/serum2-schaerfe-vergleich.png)

Ganze Fenster: [DP-2 mit Faktor 1,7](bilder/plugins/serum2-dp2-scale1_7.png), [HDMI-A-1](bilder/plugins/serum2-hdmi.png), [DP-2 ohne Faktor](bilder/plugins/serum2-dp2-ohne-skalierung.png).

Für OSYNTH heißt das: Die Engine gibt jedem Plugin den Skalierungsfaktor des Monitors, auf dem das Plugin-Fenster öffnet. Wechselst du das Fenster auf den anderen Monitor, wird es auf HDMI-A-1 etwas weicher. Das liegt an XWayland, das nur einen Faktor für alle Monitore kennt. Verschwommen ist es nirgends.

Zwei Kleinigkeiten aus dem Test: Dein Tiling-Skript in KWin hat das Plugin-Fenster zuerst auf Monitorgröße aufgezogen. Seit der Plugin-Prozess eine feste Fenstergröße meldet (`WM_NORMAL_HINTS`), lässt es das Fenster in Ruhe. Und die rote Meldung „DAW suspended processing“ oben links in Serum erscheint, weil beim reinen Fenstertest kein Audio lief.

### Was CLAP für Wayland vorsieht

Aus `include/clap/ext/gui.h`, CLAP 1.2.10 (aktueller Stand auf GitHub):

> `// uses physical size`
> `// embed is currently not supported, use floating windows`
> `static const CLAP_CONSTEXPR char CLAP_WINDOW_API_WAYLAND[] = "wayland";`

CLAP sieht Wayland also vor, aber nur als **schwebendes** Fenster, eingebettet geht nicht. In der Praxis fragt OSYNTH jedes Plugin, was es kann. Dragonfly Hall kann X11 eingebettet und schwebend, Spectral Shift nur X11 eingebettet. **Keines der beiden kann Wayland.** OSYNTH öffnet ein Wayland-Fenster, sobald ein Plugin es anbietet. Den Code dafür gibt es schon, nur hat ihn noch kein Plugin genutzt. Der CLAP-Ordner `draft/` enthält außerdem eine Erweiterung `webview.h` für Oberflächen als Webseite. Die würde Wayland umgehen, ich habe sie aber nicht weiter geprüft.

### yabridge (optional)

FabFilter Pro-Q 4 läuft über yabridge (dein Prefix `~/.wine-audio`, nur benutzt) als VST3 im OSYNTH-Plugin-Prozess:

- Laden beim ersten Mal 7,4 s (Wine startet), danach 0,2 s.
- Bei 128 Samples: Rechenzeit Median 57 µs, max 229 µs, 0 verpasste Blöcke, 0 Aussetzer, zusammen mit Serum 2 (`docs/messungen/plugins/yabridge-q128-qos20-serum+proq4.json`).
- yabridge bringt seine eigene Übergabe an den Wine-Prozess mit, die in diesen 57 µs schon steckt. Als Platzhalter reicht das gut.

**Urteil Trennung: geht. Urteil CLAP und VST3: geht. Urteil Plugin-Fenster: geht mit Einschränkung** (XWayland, auf HDMI-A-1 etwas weicher).

---

## 3. Time-Stretch und Pitch

### Dein Blindtest (27.11.2026, 19:15, AirPods)

Bewertung 0 bis 100, je Zelle ein Durchgang. HT = Halbtöne. Fett ist das beste echte Verfahren pro Spalte. Rohdaten: `blindtest/private/ratings-20261127-191507.json`.

| Verfahren | Drums −20 % | Drums +20 % | Drums −5 HT | Drums +5 HT | Melodie −20 % | Melodie +20 % | Melodie −5 HT | Melodie +5 HT | Drums Ø | Melodie Ø |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| Ideal (neu eingespielt, versteckt) | 93 | 36 | 70 | 89 | 100 | 81 | 43 | 97 | 72 | 80 |
| Signalsmith Stretch | **89** | **85** | **89** | 32 | **91** | 68 | 13 | 63 | **74** | 59 |
| Rubber Band R3 | 8 | 12 | 71 | 72 | 60 | **87** | **90** | **82** | 41 | **80** |
| Bungee | 81 | 26 | 74 | **77** | 44 | 12 | 42 | 54 | 64 | 38 |
| Beats (eigen) | 39 | 34 | 14 | 40 | 0 | 0 | 0 | 0 | 32 | 0 |
| SoundTouch (Anker) | 0 | 9 | 9 | 9 | 7 | 8 | 7 | 0 | 7 | 6 |

Was ich daraus lese:

- **Du hast konsequent gehört.** Die Messlatte SoundTouch landet in jeder Aufgabe bei 0 bis 9. Die Bewertungen sind also kein Zufall.
- **Kein Verfahren gewinnt überall.** Signalsmith ist bei Tempoänderungen am Drum-Loop klar vorn (89 und 85) und beim Melodie-Loop langsamer auch (91). Beim Tieferstimmen der Melodie fällt es auf 13. Rubber Band R3 ist beim Melodie-Loop und bei Pitch stark (82 bis 90), zerlegt aber Drums im Tempo (8 und 12).
- **Zwei Modi wie in Logic reichen.** „Rhythmisch“ mit Signalsmith für Drum-Tempo, „Tonal“ mit Rubber Band R3 für Melodisches und jede Pitch-Änderung. Diese Regel kommt in deinem Test auf **Ø 80**. Die neu eingespielte Fassung liegt bei Ø 76, weil sie bei Drums +20 % und Melodie −5 Halbtönen selbst Schwächen hat. Ein eigener Algorithmus ist damit **nicht nötig**.
- **Bungee** war nie klar vorn und fällt raus. Den **Beats-Modus** in meiner Fassung mochtest du nicht, auch nicht bei Drums (Ø 32). Den würde ich erst später und nur mit Vergleich wieder anfassen.
- **Rechenzeit:** Rubber Band R3 braucht pro Spur etwa 9 % eines Kerns. Für Clips ist das kein Problem, weil OSYNTH sie im Hintergrund vorab rendern kann. Signalsmith reicht für Echtzeit auf vielen Spuren.

Grenzen: ein Hörer, ein Durchgang, zwei kurze Loops. Rubber Band lief mit Standardeinstellungen. Gegen das Verschmieren bei Drums hilft dort vielleicht die Option für kurze Fenster (`OptionWindowShort`). Das ist nicht getestet. Sinnvoll ist ein zweiter Durchgang in ein paar Tagen mit neuem Seed (`python3 blindtest/generate.py --seed 7`).

### Technik

Den ausführlichen Bericht hat ein Unteragent geschrieben: [teil-3-stretch.md](teil-3-stretch.md). Das Wichtigste:

- **Material:** ein Drum-Loop und ein Klavier-Vibraphon-Loop, je 120 BPM und 4 s, zusammengesetzt aus echten Aufnahmen der CC0-Bibliothek VCSL. Quelle und Bearbeitung stehen in [SOUNDS.md](../SOUNDS.md).
- **Varianten:** Tempo +20 % und −20 %, Pitch +5 und −5 Halbtöne.
- **Verfahren:** Rubber Band 4 mit R3-Engine, Signalsmith Stretch 1.4, Bungee 2.4, ein eigener Beats-Modus, der an Transienten schneidet, und SoundTouch als untere Messlatte. Dazu kommt eine „ideale“ Fassung: der Loop mit denselben Samples im neuen Tempo bzw. in der neuen Tonhöhe neu gespielt.
- **Blindtest:** 8 Aufgaben mit je Original und 6 Kandidaten, alle Kandidaten einer Aufgabe gleich laut (EBU R128). Die Zuordnung liegt getrennt in `blindtest/private/key.json`, der Server liefert sie nie aus (geprüft: `/private/key.json` und Pfade mit `..` geben 404).
- **Aus Rust heraus:** Alle Bibliotheken laufen im Streaming-Betrieb aus `crates/stretch-lab`. Rubber Band über `pkg-config`, Bungee und Signalsmith mit `cc` aus den Quellen.

Latenz und Rechenzeit, ein Kern, Stereo, 48 kHz, Blöcke zu 512 Frames (die Zahlen sagen nichts über den Klang):

| Verfahren | Latenz | Rechenzeit pro 1 s Audio (schlechteste Variante) | Stereospuren pro Kern, grob | längster Block (Budget 10,7 ms) | Lizenz |
|---|---:|---:|---:|---:|---|
| Rubber Band 4.0.0, R3 | 42,7 ms | 89 ms | ≈ 11 | 5,08 ms | GPL-2.0+ oder kommerziell |
| Signalsmith Stretch 1.4.0 | 120,0 ms | 12 ms | ≈ 80 | 0,64 ms | MIT |
| Bungee Basic 2.4.39 | 53,3 ms | 7,6 ms | ≈ 130 | 0,36 ms | MPL-2.0 |
| Beats (eigen) | 0 ms | 0,1 ms | sehr viele | 0,06 ms | eigen |
| SoundTouch 2.4.1 (Messlatte) | 91,7 ms | 1,7 ms | | 0,13 ms | LGPL-2.1 |

Die Latenz stört beim Abspielen von Clips nicht, weil die DAW vorausliest. Sie zählt nur beim Stretchen von Live-Eingang.

**Urteil: geht, mit zwei Modi** (Signalsmith für Drum-Tempo, Rubber Band R3 für Melodisches und Pitch). Was noch zu tun bleibt:

- Rubber Band R3 braucht fünf- bis fünfzehnmal so viel Rechenzeit wie Signalsmith. Clips rendert OSYNTH deshalb im Hintergrund vorab.
- Den Latenzausgleich muss die DAW je Verfahren nachmessen, die Angaben der Bibliotheken lagen bis zu 6 ms daneben.
- Welcher Modus für einen Clip gilt, kann OSYNTH beim Import vorschlagen (Drums erkennt man an den Transienten). Entscheiden sollst aber du, wie bei Logics Flex-Modi.

---

## 4. Versionierung

Auch diesen Teil hat ein Unteragent gebaut: [teil-4-versionierung.md](teil-4-versionierung.md), Code in `crates/projektstand`. Ergebnis von `cargo test -p projektstand`: 9 Tests bestanden, 0 fehlgeschlagen.

- **Jedes Speichern legt eine Version an**, auf Wunsch mit Namen („Mixdown 1“). Speichern ohne Änderung legt keine leere Version an.
- **Samples** landen beim ersten Benutzen im Projekt und werden nach Inhalt abgelegt (BLAKE3). Dieselbe Datei zweimal belegt einmal Platz. Ist das Original danach weg, bleibt das Projekt vollständig. Plugin-Zustände liegen genauso.
- **Vergleich in Klartext**, echte Ausgabe der Demo:

  ```
  Was hat sich geändert? (Version 1 → Version 2)
    • Tempo 120 → 128
    • Lautstärke ‚Drums‘ −6,0 dB → −3,5 dB
    • Spur ‚Synth‘ umbenannt in ‚Lead‘
    • Serum 2 auf ‚Lead‘: Parameter ‚Cutoff‘ 0,40 → 0,62
    • Plugin ‚Pro-Q 4‘ auf ‚Vocals‘ hinzugefügt
    • Spur ‚Bass‘ neu
  ```

- **Wiederherstellen** macht den alten Stand zur neuesten Version, dazwischen geht nichts verloren. **Varianten** funktionieren wie Branches, jede mit eigener Zeitleiste. Eine **einzelne Spur** lässt sich aus jeder alten Version zurückholen („Spur ‚Pad‘ gibt es in den Versionen 1–2“).
- **„Ist alles gesichert?“** rechnet alle Prüfsummen nach und nennt beschädigte Samples samt betroffener Versionen. Eine Reparatur holt sie aus der Sicherung.
- **Sicherung auf eine zweite Platte:** kopiert nur Neues, schreibt absturzsicher (`fsync`, dann `rename`), prüft danach. Bei 1 GB: erste Sicherung 2,8 s, jede weitere 0,08 s.

Vorschlag für die automatische Sicherung: Am Rechner hängt zurzeit keine externe Platte. Am besten eine USB-Platte mit ext4 oder btrfs und dem Namen `DAW-SICHERUNG`. OSYNTH sichert etwa 30 s nach jedem Speichern im Hintergrund und zeigt in der Statuszeile „Gesichert ✓ (vor 2 Min.)“. Fehlt die Platte, steht dort gelb „Sicherungsplatte nicht angeschlossen, letzte Sicherung vor 3 Tagen“, nach einer Woche rot. Bis zur eigenen Platte ginge `/mnt/games` (andere NVMe, 87 GB frei) als Übergang. Ein systemd-Timer für den Fall, dass OSYNTH zu ist, steht im Teilbericht. Eingerichtet ist er nicht.

Warum kein echtes Git: Git kommt mit vielen GB WAV schlecht zurecht und braucht dann doch Git LFS, also wieder einen eigenen Speicher. Dazu kommen Begriffe wie Index, Checkout und Merge, die du nicht willst. Den Klartext-Vergleich müssten wir ohnehin selbst bauen. Der eigene Speicher hat rund 2200 Zeilen Rust und bleibt mit normalen Mitteln lesbar: JSON für Projekt und Versionen, WAV für Samples.

**Urteil: geht.** Offen sind eine Sperrdatei gegen gleichzeitiges Speichern aus zwei Programmen, das Freigeben von Platz und das Komprimieren alter Projektstände. Außerdem kennt das Modell noch keine MIDI-Noten und keine Automation.

---

## 5. Echtzeit

Die Regel: Der Audio-Thread darf keinen Speicher reservieren, keine Sperre nehmen, keine Datei anfassen und nicht unbegrenzt warten. Zwei unabhängige Prüfungen:

**assert_no_alloc** (zählt jede Reservierung in markierten Abschnitten):

| Wo | Ergebnis über alle 18 Messläufe, den Absturztest und den yabridge-Lauf |
|---|---|
| Audio-Callback der Engine | **0** |
| Host-Code im Plugin-Prozess (VST3- und CLAP-Anbindung) | **0** |
| im Plugin selbst (Serum 2, Dragonfly, Pro-Q 4) | **0** |
| Gegenprobe: Engine reserviert absichtlich einmal (`--alloc-test`) | **2** (Reservieren und Freigeben). Die Prüfung schlägt also wirklich an |

**RealtimeSanitizer** aus Clang 23 (`/usr/lib/clang/23/.../libclang_rt.rtsan-x86_64.a`, eingebunden über `rtsan-standalone`). Er meldet jeden Aufruf einer Funktion, die blockieren oder reservieren kann. Über 6 s mit Serum 2 und Dragonfly fand er genau **zwei Stellen**:

```
#1 osynth_ipc::futex_wake   ← engine_send   (Plugin-Prozess wecken)
#1 osynth_ipc::futex_wait   ← engine_wait   (auf den Plugin-Prozess warten)
```

Beides ist die beabsichtigte Übergabe an den Plugin-Prozess. `futex_wake` blockiert nie. `futex_wait` ist eine Wartezeit mit fester Frist (60 % der Blockdauer), nach der die Engine ohne das Plugin weiterspielt. Ohne diese Wartezeit geht Plugin-Trennung nicht, das hat jeder Host mit getrennten Plugins. Keine Meldung zu `malloc`, Mutexen, Datei-Zugriffen oder Ausgaben.

Zusätzlich: Die Engine spricht mit dem Hauptthread nur über Atomics und lock-freie Ringpuffer (`rtrb`). Audio läuft über PipeWire mit der JACK-Schnittstelle (`pw-jack`), die Plugin-Audio-Threads laufen mit `SCHED_FIFO`. Die Seiten des gemeinsamen Speichers sind gesperrt (`mlock`), damit kein Seitenfehler im Audio-Thread passiert.

**Urteil: geht.**

---

## 6. Empfehlung für die technische Basis

| Baustein | Empfehlung | Warum |
|---|---|---|
| Sprache | **Rust** für Engine, Oberfläche, Plugin-Prozess, Projektformat | Alle fünf Punkte ließen sich in Rust belegen, auch das VST3-Hosting ohne C++-Zwischenschicht. Speichersicherheit hilft bei einer Engine, die nie abstürzen darf. Die C++-Bibliotheken (Bungee, Signalsmith) binden sich über `cc` problemlos ein |
| Oberfläche | **egui + wgpu**, nur Wayland, ohne AccessKit | pixelgenau bei 1,7 und 1,0, freies Zeichnen ist der Normalfall. Den Look gestalten wir selbst |
| Audio | **PipeWire über die JACK-Schnittstelle** (`jack`-Crate), PM-QoS beim Abspielen | läuft, 0 Aussetzer bei 64 Samples |
| Plugin-Hosting | **eigener Plugin-Prozess pro Plugin**, gemeinsamer Speicher, Futex mit Frist, parallel anstoßen. **CLAP über clack-host, VST3 über die `vst3`-Bindings** | Absturztest bestanden, 5 bis 10 µs pro Block. Später als Option: mehrere Plugins einer Spur in einem Prozess, wenn du viele Plugins pro Spur hast |
| Plugin-Fenster | X11 über XWayland für fremde Plugins, Wayland schwebend, sobald ein CLAP-Plugin es anbietet. Skalierungsfaktor immer mitgeben | anders geht es unter Linux heute nicht, für keine DAW |
| Time-Stretch | **Zwei Modi:** „Rhythmisch“ mit Signalsmith Stretch (MIT) für Drum-Tempo, „Tonal“ mit Rubber Band R3 (GPL) für Melodisches und jede Pitch-Änderung. Kein Bungee, vorerst kein Beats-Modus | dein Blindtest: zusammen Ø 80, besser als jedes Verfahren allein (Signalsmith 66, Rubber Band 60) |
| Versionierung | **eigener inhaltsadressierter Speicher** (`projektstand`), Sicherung auf eine zweite Platte | einfach, robust, ohne Git-Begriffe |

**Ehrlich zum Tracktion-Vergleich:** Tracktion hätte viel fertig mitgebracht (Automation, Latenzausgleich, Comping, Rendern). Das bauen wir jetzt selbst. Dafür sind X11, fehlendes CLAP und Plugins im selben Prozess hier nicht nur umgangen, sondern belegt gelöst.

## 7. Schätzung bis zur ersten Fassung von Meilenstein 1

M1 laut Plan: Transport, lineares Arrangement mit Audio- und MIDI-Spuren, Pianoroll, Plugins, Geräte-Kette, Mixer mit Fadern, Pan, Sends und Bussen, Speichern und Laden, WAV-Export und die Sicherheitsstufe am Ausgang. Dazu kommen deine harten Anforderungen: Plugin-Trennung und Versionierung von Anfang an.

Annahme: Agenten bauen, mehrere Teile laufen parallel, du testest etwa einmal pro Woche.

| Paket | Aufwand |
|---|---|
| Engine-Kern: Audio-Graph, Transport, Clips abspielen, MIDI, Busse und Sends, Export, Sicherheitsstufe | 3–4 Wochen |
| Plugin-Hosting fertig machen: Plugin-Suche, Parameter in beide Richtungen, Fenster-Verwaltung, Zustand im Projekt, Latenzausgleich | 2–3 Wochen |
| Oberfläche: Arrangement, Pianoroll, Mixer, Geräte-Kette im cleanen Look | 4–6 Wochen |
| Projektformat und Versionierung in der Oberfläche | 1–2 Wochen |
| Tests, Fehlersuche, deine Rückmeldungen einarbeiten | 2–3 Wochen |

Einiges davon läuft gleichzeitig. Meine Schätzung:

- **Erste spielbare Fassung nach 6–8 Wochen:** Serum und ein Audio-Loop im Arrangement, Mixer, Speichern mit Versionen, WAV-Export. Noch rau.
- **M1 so, dass du damit Songs anfängst: 3–4 Monate.**

Die größten Unsicherheiten: wie viel Feinschliff die Oberfläche braucht, bis sie sich wie Logic anfühlt, und wie viele Sonderfälle fremde Plugins mitbringen. Serum 2 hatte schon einen (die globale `IRunLoop`). Bei Kontakt 8 über yabridge rechne ich mit weiteren.

## 8. Was nicht belegt ist

- **Time-Stretch:** ein Hörer, ein Durchgang. Ein zweiter Blindtest mit neuem Seed würde das Ergebnis absichern.
- **Dicke Plugin-Last:** Serum lief mit dem Init-Patch. Presets lassen sich über die VST3-Schnittstelle nicht einfach laden. Der Plugin-Prozess ändert aber nichts an der Rechenzeit des Plugins selbst.
- **Plugin-Fenster in die OSYNTH-Oberfläche einbetten:** geht unter Wayland nicht und ist nicht versucht. Plugin-Fenster schweben.
- **Kontakt 8 und Chroma** habe ich nicht geladen, Pro-Q 4 schon.
- **Viele Plugins pro Spur in Reihe:** gemessen sind parallele Plugins. Eine Kette aus fünf Plugins in fünf Prozessen kostet fünf Rundläufe nacheinander, also bei 128 Samples und Tiefschlaf-Sperre grob 5 × 18 µs im p99. Das sollte gehen, gemessen ist es nicht.
- **Oberfläche und Engine zusammen:** Die Testfenster und die Engine sind noch getrennte Programme. Dass die Oberfläche beim Plugin-Absturz weiterläuft, folgt aus dem Aufbau (der Plugin-Prozess ist ein anderer Prozess), ist aber nicht mit Bild belegt.
- **Abstürze im Plugin-Fenster:** Ein abstürzendes Fenster nimmt seinen Plugin-Prozess mit. Das ist derselbe Fall wie im Absturztest, nur nicht eigens ausprobiert.

## 9. Selbst nachmachen

```sh
cd ~/projects/daw
cargo build --release --workspace

# 1. Wayland-Testfenster (startet ohne DISPLAY, schaltet auf beide Monitore, Screenshots)
tools/ui_shots.sh ./target/release/ui-probe-egui "OSYNTH · Durchstich egui" egui /tmp/osynth-ui
python3 tools/stripe_check.py /tmp/osynth-ui/egui-DP-2.png /tmp/osynth-ui/zoom.png

# 2. Plugins: Info, Fenster, Messreihe, Absturztest
./target/release/osynth-engine-probe info serum
./target/release/osynth-engine-probe info dragonfly
OSYNTH_PLUGIN_SCALE=1.7 ./target/release/osynth-engine-probe gui serum 30
tools/messreihe.sh && python3 tools/messreihe_tabelle.py
PIPEWIRE_LATENCY=128/48000 pw-jack ./target/release/osynth-engine-probe run \
    --plugins serum,dragonfly --secs 14 --crash --pm-qos 20 --wav /tmp/absturz.wav
#   zum Mithören zusätzlich: --hoeren

# 3. Blindtest
python3 blindtest/server.py --port 8777      # http://127.0.0.1:8777

# 4. Versionierung
crates/projektstand/demo.sh
cargo test -p projektstand

# 5. Echtzeit
PIPEWIRE_LATENCY=128/48000 pw-jack ./target/release/osynth-engine-probe run --plugins serum,dragonfly --secs 6 --alloc-test
RTSAN_ENABLE=1 RTSAN_LIB_PATH=/usr/lib/clang/23/lib/linux/libclang_rt.rtsan-x86_64.a \
  CARGO_TARGET_DIR=target/rtsan cargo build --release -p osynth-engine-probe -p osynth-plugin-worker
PIPEWIRE_LATENCY=128/48000 RTSAN_OPTIONS=halt_on_error=false pw-jack \
  ./target/rtsan/release/osynth-engine-probe run --plugins serum,dragonfly --secs 6
```
