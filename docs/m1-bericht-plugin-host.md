# M1 Paket B: Plugin-Hosting, Abschlussbericht

Stand 27.11.2026. Branch `feat/plugin-host` (vom M1-Plan `619cbd1` aus). Crates: `osynth-plugin-host`, `osynth-plugin-worker`, `osynth-ipc`. `osynth-engine-probe` ist unverändert und baut weiter.

## Ergebnis in Kürze

Etappe 1 ist fertig und belegt: Laden mit Zustand, Noten an Serum, Fenster mit Skalierung 1,7, Absturz und Neustart. Der Rest (Suche, Parameter in beide Richtungen, Transport, Robustheit, Pro-Q 4) ist auch gebaut und gemessen. Offen sind drei Kleinigkeiten, siehe „Offen“.

| Prüfung | Ergebnis |
|---|---|
| `kill -9` Serum 2 (VST3) | Absturz erkannt nach 15–20 ms, wieder da nach 146–166 ms (4 Läufe), Zustand bytegleich (2229 Bytes), `Main Vol` 0,42 erhalten |
| `kill -9` Dragonfly Hall (CLAP) | erkannt nach 5 ms, wieder da nach 10 ms, Zustand bytegleich (353 Bytes), `Size` erhalten |
| andere Plätze während der Abstürze | 0 verpasste Blöcke |
| dreimal hintereinander (Dragonfly Room) | 1. sofort neu, 2. nach 1 s, 3. `InstanzZustand::Fehler`, kein Neustart |
| 8 Neustarts von Serum in Folge | 8 von 8 mit richtigem Parameterwert |
| Reservierungen im Takt-Thread (`PluginPlatz`-Pfad) und im Host-Code der Worker | 0 über den ganzen Absturzlauf (4376 Blöcke, 3 Neustarts plus Fehlerserie) |
| Blocktausch unter Last (300 Neustarts, Audio-Thread läuft durch) | grün, 20 von 20 Läufen; Gegenprobe ohne Warten: SIGSEGV in 3 von 3 |
| Laden mit Zustand | Wert und Bytes stimmen, bevor der erste Block gerechnet ist (Serum, Dragonfly) |
| Engine setzt Parameter (`Ev` kind 1) | kommt an in Dragonfly CLAP, Dragonfly VST3, Serum, mit Anzeige-Text („ 25% [-21.1 dB]“) |
| Parameter aus dem Fenster | Dragonfly CLAP (Ausgabe-Ereignisse in `process`): 10 Ereignisse bei einem Reglerzug. Serum VST3 (`performEdit`): 9 Ereignisse |
| Fenster | Serum 2 mit Faktor 1,7: 2023×1258 Pixel, Titel „Serum 2 – Bass“, Bild unten. Nutzer schließt → `FensterGeschlossen`. Absturz bei offenem Fenster → `FensterGeschlossen`, Neustart ohne Fenster |
| Suche | 18 Plugins in 17 Bundles: Serum 2 (Instrument) und Serum 2 FX, Dragonfly ×4 (CLAP und VST3, Effekt), Spectral Shift (CLAP und VST3), 6 × yabridge (Kontakt 8 als Instrument). 3,2 s ohne, 1 ms mit Zwischenspeicher |
| Robustheit | 44,1/48/96 kHz × Blöcke 16 bis 4096, je Serum, Dragonfly CLAP/VST3, Spectral Shift: 0 Ausfälle, 0 NaN/Inf |
| Pro-Q 4 über yabridge | lädt in 0,2 s (Wine schon warm), 736 Parameter, 2251 Blöcke bei 128 Samples ohne Ausfall, Rechenzeit ~55 µs |

![Serum 2, Faktor 1,7, Titel „Serum 2 – Bass“](messungen/m1-plugin-host/serum2-fenster-ausschnitt.png)

## Was gebaut ist

### 1. Aufsicht und Neustart (`host.rs`)

- Ein Aufsichts-Thread pro Instanz (`osynth-aufsicht-<id>`). Er wartet per `poll` auf den pidfd des Prozesses (10 ms Takt), liest die Rückmeldungen und sichert den Zustand. Ein Thread pro Instanz, damit ein langsamer Neustart (Wine) oder ein hängendes Plugin die anderen nicht aufhält.
- Absturz: Platz tot markieren, `Abgestuerzt` melden, neu starten, gesicherten Zustand setzen, neuen Speicherblock in **denselben** `PluginPlatz` hängen, `NeuGestartet { ms }` melden. `ms` zählt ab Erkennung.
- Sicherung: jede Sekunde und 250 ms nach einer Parameteränderung (der Worker zählt `param_seq` hoch, auch bei Änderungen der Engine) oder nach „Zustand geändert“ des Plugins. Ist der Steuerkanal gerade belegt, wartet die Sicherung eine Runde. `GetState` kostet bei Serum etwa 1 ms.
- Backoff: erster Neustart sofort, jeder weitere innerhalb von 30 s nach 1 s Pause, der dritte Absturz in 30 s setzt `Fehler` und es gibt keinen Neustart mehr.
- Hänger: Bekommt ein Prozess 3 s lang einen angeforderten Block nicht fertig oder antwortet 10 s nicht auf den Steuerkanal, wird er beendet; dann läuft der normale Neustart.
- Während Neustart oder `Fehler` liefert `zustand_holen` den zuletzt gesicherten Zustand. Speichern geht also auch dann.

### Blocktausch ohne Sperre (`rt.rs`)

`PluginPlatz` zählt `benutzung` hoch, bevor der Audio-Thread den Zeiger liest (ungerade), und noch einmal am Ende von `abholen` (gerade). `einhaengen` tauscht erst den Zeiger und liest dann den Zähler, alles `SeqCst`. Gerade heißt: Jede spätere Benutzung sieht den neuen Zeiger, der alte Block ist frei. Ungerade heißt: Der Hauptthread wartet, bis diese eine Benutzung vorbei ist (höchstens eine Blockdauer). Die ausführliche Begründung steht im Modulkommentar von `rt.rs`. Der Audio-Thread wartet nie und nimmt keine Sperre. Hält er eine Anfrage länger als 2 s fest, wird der alte Block absichtlich nie freigegeben: lieber ein kleines Leck als ein Zugriff auf freigegebenen Speicher.

Nebenbei korrigiert: `anstossen` hat den Eingang früher auch dann überschrieben, wenn der Prozess noch am vorigen Block rechnete. Jetzt prüft es das zuerst.

### 2. Zustand

`laden(plugin, Some(zustand))` setzt den Zustand über den Steuerkanal, bevor der Platz zurückkommt, also vor dem ersten Block. Ohne Zustand sichert `laden` einmal direkt nach dem Start, damit auch ein früher Absturz einen Stand hat.

### 3. Parameter in beide Richtungen

- `parameter()` liefert alle sichtbaren Parameter (versteckte nicht) mit Name, Wert und Standard (normiert 0…1), Text des Plugins, Stufen und „automatisierbar“. Serum hat 2623.
- Engine → Plugin: `Ev` kind 1 mit normiertem Wert. CLAP rechnet auf den Bereich des Plugins um, VST3 bekommt ihn direkt. Bei VST3 zieht der Worker den Controller nach (`setParamNormalized`), damit das Fenster den Wert zeigt.
- Plugin → Host: zwei Ringe im gemeinsamen Speicher (`EvRing`, ein Schreiber, ein Leser, ohne Sperre). `ring_rt` füllt der Audio-Thread des Workers (CLAP-Ausgabe-Ereignisse aus `process` und `params.flush`, VST3 `outputParameterChanges`), `ring_main` der Hauptthread (VST3 `performEdit`/`beginEdit`/`endEdit`, Fenster zu, Latenz, „Zustand geändert“). Der Steuerkanal bleibt reines Anfrage/Antwort. Die Aufsicht fasst Werte desselben Parameters pro 10-ms-Runde zusammen. Änderungen, die von der Engine kamen, meldet sie nicht zurück. Nur lesbare VST3-Parameter (Pegelanzeigen) meldet sie nicht.
- VST3-Fenster-Änderungen gehen außerdem an den Prozessor (im nächsten Block, Offset 0). Ohne das hätte Serum Reglerbewegungen im Fenster nicht gehört.
- CLAP: Kommen 200 ms keine Blöcke, ruft der Worker `stop_processing`; der nächste Block startet wieder. Im Schlaf ruft er `params.flush` auf `request_flush` hin und zusätzlich alle 50 ms.

### 4. Fenster

`fenster_oeffnen(id, skalierung)` bleibt; neu ist `fenster_oeffnen_titel(id, skalierung, titel)` und `fenstertitel(plugin, spur)` für „Serum 2 – Bass“. VST3: `setContentScaleFactor` vor `getSize`, `IPlugFrame::resizeView` passt das X11-Fenster an. CLAP: Wayland schwebend, wenn das Plugin es anbietet, sonst X11 eingebettet mit `set_scale`. `request_resize` und Größenänderung durch den Nutzer bei Plugins, die das können. Das X11-Fenster meldet sich als Dialog (`_NET_WM_WINDOW_TYPE_DIALOG`), damit KWin es schweben lässt. Ein zweites `fenster_oeffnen` holt das offene Fenster nach vorn.

### 5. Suche (`suche.rs`)

`suchen()` wie im Vertrag, dazu `suchen_mit(&SuchOptionen) -> SuchBericht` mit Zählern und Fehlerliste. VST3 mit `moduleinfo.json` wird ohne Laden gelesen (die Datei hat Kommas vor `}`, die werden entfernt). CLAP, VST3 ohne moduleinfo und yabridge untersucht `osynth-plugin-worker scan <format> <pfad>` in einem eigenen Prozess mit Frist (20 s, yabridge 90 s), bis zu vier gleichzeitig. Zwischenspeicher `~/.cache/osynth/plugins.json` (oder `$XDG_CACHE_HOME`). Ein Bundle wird neu geprüft, wenn sich Änderungszeit oder Größe von Bundle, Bibliothek, moduleinfo oder dem Windows-Ziel von yabridge ändern. Pfade unter `$HOME` werden als `~/…` abgelegt. yabridge erkennt die Suche an `Contents/x86_64-win` oder einem Ordner `yabridge` im Pfad.

### 6. Noten und Transport

- VST3: Note-On/Off mit Note-ID aus Kanal und Taste (das Off trifft sicher sein On), Poly-Pressure, CC, Kanaldruck und Pitchbend über `IMidiMapping` (beim Laden für 16 Kanäle × 130 Controller vorab abgefragt, im Audio-Thread nur nachgeschlagen). `ProcessContext` aus `Header.transport` (Tempo, Takt, Position in Samples und Schlägen, Taktanfang, Loop, Play/Record).
- CLAP: Noten im CLAP-Dialekt, wenn der Noten-Port ihn kann und MIDI nicht bevorzugt, sonst MIDI. CC, Druck und Pitchbend als MIDI. `clap_event_transport` aus `Header.transport`.
- Ereignisse werden im Worker stabil nach Offset sortiert und auf den Block begrenzt (ohne Reservierung).
- Ohne Transport der Engine (Tempo 0): eigene Uhr, 120 BPM, gestoppt.
- Latenz: beim Laden, bei VST3 `restartComponent(kLatencyChanged)`, bei CLAP `latency.changed`. Steht in `PluginPlatz.latenz` (aktualisiert in `abholen`). Spectral Shift meldet 6615/7200/14400 bei 44,1/48/96 kHz.

### 7. Robustheit

Haupt-Bus statt Bus 0 (VST3 `kMain`, CLAP `IS_MAIN`), weitere Busse bekommen Ablage-Puffer. Mono-Eingang bekommt (L+R)/2, Mono-Ausgang wird auf beide Seiten kopiert, Plugins ohne Ausgang liefern Stille. Ausgang wird vor jedem Block genullt. Instrumente ohne Eingang gehen (Serum). VST3: Bei Bundles mit mehreren Klassen (Serum2.vst3 enthält „Serum 2“ und „Serum 2 FX“) wählt `plugin_id` die Klasse.

## Wie getestet

Bauen:

```
cargo build --release -p osynth-plugin-worker -p osynth-plugin-host --features pruefstand
cargo test --release -p osynth-plugin-host          # Blocktausch unter Last, moduleinfo-Leser
```

Der Prüfstand `osynth-plugin-pruefstand` (nur mit Feature `pruefstand`, damit `assert_no_alloc` und `rtrb` nicht in den Bibliotheks-Abhängigkeiten der Engine landen) ersetzt JACK durch einen Takt-Thread mit `SCHED_FIFO`, der im Echtzeittakt (128 Samples, 48 kHz) anstößt und abholt, unter `assert_no_alloc`. Er spielt ein Achtel-Arpeggio an Instrumente und Klicks mit leisem Rauschen an Effekte. **Ausgegeben wird nichts**, gemessen wird nur der Pegel (RMS je Sekunde). Ergebnisse in `docs/messungen/m1-plugin-host/`:

| Befehl (`target/release/osynth-plugin-pruefstand …`) | Datei | Ergebnis |
|---|---|---|
| `absturz` | `absturz.json`, `absturz.txt` | siehe Tabelle oben; Serum wird nach `Main Vol` 0,42 leiser (RMS 0,081 → 0,057) und kommt nach dem Neustart mit genau diesem Pegel zurück |
| `schleife --runden 8` | `schleife.txt` | 8 von 8 |
| `zustand` | `zustand.json` | Laden mit Zustand, vor dem ersten Block geprüft |
| `parameter` | `parameter.json` | beide Richtungen, Dragonfly CLAP |
| `fenster --skalierung 1.7 --ziehen 94.2,4.5` | `fenster-serum.txt` | Serum-Fenster, `performEdit` beim Ziehen an „MAIN“ |
| `fenster --skalierung 1.7 --absturz` | `fenster-serum-absturz.txt` | Absturz bei offenem Fenster |
| `fenster --plugin hall` + `tools/kwin_close.sh` | `fenster-hall.txt` | Schließen durch den Nutzer |
| `robust` | `robust.json` | 3 Abtastraten × 9 Blockgrößen × 4 Plugins |
| `proq4` | `proq4.json` | yabridge |
| `suche --neu`, `suche` | `suche-neu.json`, `suche-cache.json`, `suche.txt` | 18 Plugins |
| `grosszustand` | – | 4 MB über den Steuerkanal (Gegenprobe mit dem alten Worker: Anfrage zerlegt) |

Bildschirmfoto: `tools/kwin_move.sh "Serum 2" DP-2 60 60` und `tools/kwin_shot.py DP-2 …` (KWin ScreenShot2 wie im Durchstich), Ausschnitt `serum2-fenster-ausschnitt.png`.

Reglerzug ohne Maus: `tools/x11_regler_ziehen.py` schickt ButtonPress/Motion/Release per `XSendEvent` an das Plugin-Fenster. `xdotool` geht nicht: XTest bewegt unter KWin/XWayland den Zeiger nicht.

Workspace: `cargo build -p osynth-engine -p osynth-engine-probe` baut; `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` ist leer.

## Offen

1. **CLAP `params.flush` ohne Blöcke ist gebaut, aber nicht belegt.** Dragonfly (DPF) übernimmt Fenster-Änderungen erst in `process` (DPF `DistrhoPluginCLAP.cpp`, die UI-Ereignisschlange wird nur dort geleert) und ruft nie `request_flush`. Hält die Engine an, ändert sich der Wert im Plugin erst mit dem nächsten Block; dann kommt auch das Ereignis. Das ist Plugin-Verhalten. Die Engine rechnet ohnehin dauernd, also fällt es im Betrieb nicht auf.
2. ~~CLAP `request_restart` liest nur die Latenz neu.~~ In Runde 2 gebaut (echte Neuaktivierung, siehe unten).
3. **Mono-Plugins und Plugins mit mehreren Ausgangsbussen** sind im Code berücksichtigt, aber nicht gemessen: Auf dem Rechner ist keines installiert.
4. Kontakt 8 (yabridge, Instrument) wird gefunden, aber nicht geladen und gerechnet; der Auftrag nannte nur Pro-Q 4.
5. ~~Wine-Kaltstart nicht gemessen.~~ In Runde 2 gemessen, siehe unten.

## Runde 2 (28.11.2026)

Stevens Entscheidungen 18 und 19 aus `docs/m1-plan.md`, dazu Offenes aus Runde 1. `main` ist nach `feat/plugin-host` gemergt.

| Punkt | Ergebnis | Beleg |
|---|---|---|
| `Host::neu_starten(plugin_id)` | Startet mit dem zuletzt gesicherten Zustand in denselben Platz und setzt den Absturzzähler zurück. Nach `Fehler` in 4 ms wieder da, `Size` 0,37 erhalten, der nächste Absturz startet sofort neu. Bei laufendem Prozess wird er beendet, ohne als Absturz zu zählen | `neustarten.txt` |
| `InstanzZustand::Laedt` | Die Instanz ist schon während `laden` sichtbar. Pro-Q 4 aus einem Hintergrund-Thread geladen: `zustand()` liefert erst `Laedt`, dann `Laeuft` | `neustarten.txt` |
| Plugin-Fenster über OSYNTH | KWin-Skript hält sie über OSYNTH, nicht über anderen Programmen (Abschnitt unten) | `plugin-fenster-ebene.png` |
| CLAP `request_restart` | Echte Neuaktivierung: deactivate/activate im Hauptthread des Workers, der Platz ist solange ohne Plugin. 5 Runden je Dragonfly Hall und Spectral Shift: 1 bis 5 Blöcke ohne Plugin (3 bis 13 ms), Parameter erhalten, andere Plätze 0 verpasst, 0 Reservierungen | `neuaktivieren.txt` |
| Wine-Kaltstart | Pro-Q 4 mit beendetem Wine-Server des Prefix `~/.wine-audio`: 1,1 bis 1,5 s, warm 0,14 s (je 3 Läufe) | `wine-kaltstart.txt` |

### Neu starten

`Host::neu_starten(plugin_id) -> Result<(), String>` blockiert bis geladen (wie `laden`), also nicht im Audio-Thread aufrufen. Er meldet `NeuGestartet { ms }`, bei Misserfolg `Fehler` und `InstanzZustand::Fehler`. War ein Fenster offen, kommt `FensterGeschlossen`; nach dem Neustart bleibt es zu, wie beim Absturz. Den Absturzzähler hält jetzt die Instanz statt der Aufsichtsschleife. Die Aufsicht erkennt einen absichtlich beendeten Prozess daran, dass sein Kanal nicht mehr der aktuelle ist, und zählt ihn nicht als Absturz.

### Plugin-Fenster über OSYNTH (Entscheidung 19)

Was unter KWin 6.8.3 mit XWayland geht:

- **„transient for“ OSYNTH**, wie Logic es macht, geht nicht. OSYNTH ist ein Wayland-Fenster, das Plugin-Fenster ein X11-Fenster in einem anderen Prozess. X11 kennt nur X11-Eltern, und das Fenster eines fremden Wayland-Clients ist für einen X11-Client unsichtbar.
- **`_NET_WM_STATE_ABOVE`** geht, hält das Plugin aber über **allen** Fenstern, auch über dem Browser.
- **Gebaut: ein KWin-Skript** (`crates/osynth-plugin-host/src/fenster_ebene.rs`). Beim ersten Plugin-Fenster lädt der Host per D-Bus (`busctl --user`, `org.kde.kwin.Scripting`) ein kleines Skript. Es setzt `keepAbove` bei Plugin-Fenstern (`WM_CLASS` osynth-plugin) nur, solange ein OSYNTH-Fenster (`app_id` osynth) oder ein Plugin-Fenster aktiv ist. Kommt ein anderes Programm nach vorn, verlieren die Plugin-Fenster `keepAbove` und liegen normal darunter. Der letzte `Host` entlädt das Skript wieder. Stürzt OSYNTH ab, bleibt das Skript geladen; es ist harmlos und wird beim nächsten Start ersetzt.
- **Ersatz:** Lässt sich das Skript nicht laden (kein KWin), setzt der Worker `_NET_WM_STATE_ABOVE` (über allem). Zum Prüfen erzwingbar mit `OSYNTH_PLUGIN_FENSTER=ueber-allem`.

Belegt durch die KWin-Werte (`keepAbove` an, wenn OSYNTH aktiv ist, aus bei einem anderen Programm, wieder an bei OSYNTH) und durch das Bild `plugin-fenster-ebene.png`. Links ist OSYNTH aktiv, sogar im Vollbild, und Serum liegt darüber. Rechts ist ein anderes Programm aktiv, und Serum ist nicht mehr oben (es liegt hinter dem Vollbild-OSYNTH). Ein sauberes Bild „fremdes Programm deckt Serum zu“ ging auf dem geteilten Desktop nicht: Stevens Kachel-Skript legte die Test-kitty immer wieder klein auf den anderen Monitor, und die Vorschau-Skripte anderer Agenten suchen Fenster über den Titel „OSYNTH“ und verschoben bzw. aktivierten dabei auch mein Testfenster. `workspace.stackingOrder` in KWin-Skripten gibt die Ebenen übrigens nicht wieder (es zeigte OSYNTH über einem sichtbar darüberliegenden Serum) und taugt nicht als Beleg.

Ein Nebenbefund aus Runde 1: Mein xdotool-Versuch hatte einen KWin-Dialog „Fernsteuerung“ (Eingabe-Emulation über libei) geöffnet, der offen blieb. Ich habe ihn geschlossen, das ist abgelehnt.

### CLAP `request_restart`

Der Hauptthread des Workers fordert den Prozessor an. Der Audio-Thread des Workers stoppt ihn (`stop_processing` gehört dorthin), setzt `Header.pausiert` und schiebt ihn über einen vorab angelegten Ring (`rtrb`, Platz für einen) zum Hauptthread. Der Hauptthread ruft `deactivate` und `activate` auf, liest die Latenz neu (`PluginPlatz.latenz`) und schickt den neuen Prozessor über einen zweiten Ring zurück. Dann weckt er den Audio-Thread. Während `pausiert` stößt `PluginPlatz::anstossen` nicht an und zählt `bloecke_ohne`; die Engine spielt den Effekt ohne Plugin bzw. das Instrument still, wie bei einem toten Plugin. Schlägt `activate` fehl, beendet sich der Worker und die Aufsicht startet ihn wie nach einem Absturz neu. Alle Echtzeit-Abschnitte des Worker-Audio-Threads (Block, Flush, Übergabe, Schlafen, Wecken) laufen jetzt unter `assert_no_alloc`. Kein installiertes Plugin ruft `request_restart`, deshalb löst der Test die Neuaktivierung über `Host::neu_aktivieren(id)` aus (Steuerbefehl `Reactivate`); danach läuft derselbe Weg.

### Wine-Kaltstart

Gemessen mit `osynth-plugin-pruefstand ladezeit`. Vor jedem Kaltlauf wurde nur der Wine-Server des Prefix `~/.wine-audio` beendet (`WINEPREFIX=~/.wine-audio wineserver -k`). Dieser Server stammte aus meinen eigenen Tests und hatte keine Clients außer Wine-Diensten; der Server des Prefix `~/.wine` lief unberührt weiter. Ergebnis: kalt 1514/1129/1131 ms, warm 142/142/150 ms. Die 7,4 s aus dem Durchstich kamen vom allerersten Start mit kaltem Plattencache; den Seitencache zu leeren braucht Root, deshalb nicht nachgestellt. Für die Geräte-Kette heißt das: „lädt…“ ist bei yabridge etwa 1 bis 1,5 s zu sehen, nach einem Neustart des Rechners länger.

### Neue Befehle und Werkzeuge

```
target/release/osynth-plugin-pruefstand neustarten      # Fehler → neu_starten, Laedt
target/release/osynth-plugin-pruefstand neuaktivieren   # CLAP request_restart
target/release/osynth-plugin-pruefstand ladezeit        # Pro-Q 4 laden (für kalt/warm)
tools/kwin_js.sh '<javascript>'                          # KWin-Skript ausführen, Zeilen „OSY: …“ ausgeben
tools/kwin_aktivieren.sh <titel>                         # Fenster aktivieren wie ein Klick
```

Regression nach Runde 2: `absturz`, `zustand` und `cargo test --release -p osynth-plugin-host` sind grün; `osynth-engine` und `osynth-engine-probe` bauen (mit `OSYNTH_THIRD_PARTY`).

## Vertragsänderungen

Nichts gebrochen; Signaturen von `Host`, `PluginPlatz`, `HostEreignis`, `InstanzZustand`, `PluginInfo`, `ParamInfo` sind unverändert. Neu (additiv):

- `Host::fenster_oeffnen_titel(id, skalierung, titel)`, `fenstertitel(plugin, spur)`, `Host::pid(id)`, `Host::info(id)`, `Host::abtastrate()`.
- `suche::{SuchOptionen, SuchBericht, suchen_mit}`; `host::suchen` gibt es weiter (Re-Export).
- `PluginPlatz::loslassen(anfrage)`, `PluginPlatz::worker_host_allocs()`, Feld `PluginPlatz::einhaengungen`.
- `worker::worker_binary()` (öffentlich, beachtet `OSYNTH_PLUGIN_WORKER`), `Worker::request_frist`.
- `osynth-ipc`: `Header` hat neue Felder (`param_seq`, `flush_req`, `ring_rt`, `ring_main`), neu sind `OutEv`, `EvRing`, `OUT_*`-Konstanten und `Request::OpenWindow { scale, title }`, `Request::Params`. Engine und Worker müssen zusammen gebaut werden (war schon so).
- Worker-Aufruf: das dritte Argument ist jetzt auch bei VST3 die Klassen-ID (32 Hex-Zeichen). Ohne bleibt es bei der ersten Audio-Klasse.

Runde 2, ebenfalls additiv:

- `InstanzZustand::Laedt` (neue Variante; die Engine hat in `steuerung.rs` einen `_`-Zweig, bricht also nicht).
- `Host::neu_starten(plugin_id)`, `Host::neu_aktivieren(plugin_id)`, `Host::fenster_ebene() -> FensterEbene` (`UeberOsynth` oder `UeberAllem`).
- `osynth-ipc`: `Header.pausiert`, `Request::Reactivate`, Feld `above` in `Request::OpenWindow` (`serde(default)`).
- Verhalten: `laden` trägt die Instanz schon vor dem Start ein; `zustand()` liefert dann `Laedt`, `entfernen` während des Ladens ist möglich.

Was die Engine (Paket A) beachten sollte:

- Zu jedem `Some(Anfrage)` aus `anstossen` gehört im selben Block `abholen` oder `loslassen`. Sonst gibt ein späterer Neustart den alten Block nicht frei (Leck statt Absturz).
- `anstossen` zählt einen Block, den der Prozess wegen des vorigen nicht annehmen kann, jetzt in `bloecke_ohne`.
- Latenz aus `PluginPlatz.latenz` lesen; sie kann sich zur Laufzeit ändern. Ein eigenes `HostEreignis` dafür gibt es nicht, weil eine neue Variante Matches in der Engine bräche.
- `Plugin.plugin_id` sollte bei VST3 die Klassen-ID aus der Suche tragen. Bei leerer ID nimmt der Worker die erste Audio-Klasse, bei Serum2.vst3 also „Serum 2“, nicht „Serum 2 FX“.
- `Plugin.umgangen` wird beim Laden in `PluginPlatz.umgangen` übernommen.
- Knopf „Neu starten“: `Host::neu_starten(plugin_id)` aus einem Hintergrund-Thread (blockiert bis geladen). Der Platz bleibt derselbe, der Graph muss nicht umgebaut werden.
- `laden` am besten auch aus einem Hintergrund-Thread aufrufen; die Geräte-Kette kann dann `Laedt` zeigen.

## Fragen an Steven

Runde 2:

5. **Plugin-Fenster, wenn OSYNTH im Hintergrund ist:** Sie verschwinden nicht, sondern liegen normal im Fensterstapel, also hinter dem Programm, das du gerade nutzt. Logic macht es auf dem Mac genauso. Passt das? Ein „Plugin-Fenster ausblenden, wenn OSYNTH nicht aktiv ist“ ginge mit demselben KWin-Skript.
6. **Das KWin-Skript** ist der einzige Teil, der Plasma voraussetzt. Auf anderen Desktops sind Plugin-Fenster „über allem“. Reicht dir das, oder soll das Verhalten in die Einstellungen?

Runde 1:

1. **Nach drei Abstürzen in 30 s gibt das Plugin auf.** Vorschlag wie Logic („Plug-in konnte nicht geladen werden“): Das Gerät in der Kette wird rot mit Hinweis „abgestürzt“ und einem Knopf „Neu starten“; die Spur spielt ohne das Plugin. Passt die Grenze (3 in 30 s), und soll der Knopf so heißen?
2. **Plugin-Fenster schweben frei neben OSYNTH** (X11-Dialogfenster, KWin kachelt es nicht). Logic hält Plugin-Fenster immer über dem Hauptfenster. Das ginge hier nur über einen Umweg, weil OSYNTH ein Wayland-Fenster ist und das Plugin-Fenster ein X11-Fenster in einem anderen Prozess (etwa eine KWin-Regel „immer oben“ für die Fensterklasse `osynth-plugin`). Vorschlag: vorerst so lassen und ansehen, ob es stört.
3. **Serum hat 2623 Parameter.** Für Makros und Automation braucht die Parameterliste eine Suche. Vorschlag wie Logic: Liste mit Suchfeld, zuletzt im Fenster bewegte Parameter oben (die Ereignisse `ParameterGeaendert` liefern das).
4. **yabridge-Plugins laden beim ersten Mal ~7 s.** Vorschlag: Das Gerät erscheint sofort in der Kette mit „lädt…“, die Spur spielt ohne es weiter. Dafür müsste die Engine `laden` in einem Hintergrund-Thread aufrufen (die Funktion blockiert).
