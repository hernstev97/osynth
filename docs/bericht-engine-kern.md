# Paket A „Engine“: Abschlussbericht

Stand 27.11.2026. Branch `feat/engine-kern`, Crate `crates/osynth-engine`. In `osynth-modell` habe ich nichts geändert.

## Stand

Etappe 1 läuft im Offline-Export mit echten Plugins: Serum 2 spielt die Noten eines MIDI-Clips, ein Audio-Loop (120 BPM) spielt im Projekttempo (100 BPM), der Fader wirkt (−12 dB gemessen als 12,0 dB), die WAV-Datei wird geschrieben. Live über JACK/PipeWire läuft die Engine auch (48 kHz, Puffer 512, 0 Aussetzer im Test, Ausgang nicht verbunden).

Gebaut:

| Punkt | Umsetzung |
|---|---|
| Audio-Kern | `kern.rs`: `Kern::prozess(n, eingänge, midi, aus_l, aus_r)`. Ihn benutzen der JACK-Callback, ein Leerlauf-Thread ohne Audio-Gerät, der Export und der `Pruefstand` für Tests. Keine Reservierung, keine Sperre, kein I/O. |
| JACK | `treiber.rs`: `out_L/out_R`, `in_1…in_N` (Konfig, Standard 2), `midi_in`. Verbinden mit System-Ausgängen und -Eingängen je nach Konfig. Ohne Server gibt `Engine::starten` einen Fehler mit Text für die Oberfläche zurück; `Engine::ohne_audio` läuft dann ohne Ton weiter. `assert_no_alloc` und `rtsan` im Callback wie im Durchstich. PM-QoS (`/dev/cpu_dma_latency`, 20 µs) nur solange abgespielt wird. |
| Abgleich | `steuerung.rs`: `projekt()` vergleicht mit dem letzten Stand. Werte (Fader, Pan, Stumm, Solo, Send-Pegel, Umgehen) gehen über Atomics, Clips als neue Clip-Liste je Spur, Tempo/Loop/Metronom als Nachricht. Erst wenn sich der Aufbau ändert (Spuren, Busse, Geräte, Routing), wird ein neuer Graph gebaut und über einen `rtrb`-Ring getauscht; der alte kommt über einen zweiten Ring zurück und wird außerhalb freigegeben. Klingende Noten, Rampen und ausstehende Parameter gehen beim Tausch auf den neuen Graphen über. |
| Graph | `graph.rs`: Spuren → Kette → Sends vor dem Fader → Fader/Pan → Sends nach dem Fader → Master oder Bus. Busse topologisch in Ebenen, Schleifen werden verworfen und gemeldet (`routing_pruefen` für die Oberfläche). Master-Kette, Master-Fader, Metronom, Ausgangsschutz. |
| Pan | Mono-Quelle (Audiospur mit nur Mono-Samples oder Mono-Eingang): gleiche Leistung, Mitte −3 dB. Sonst Balance wie in Logic: Mitte 0 dB, Drehen dämpft nur die Gegenseite (Sinus, halb gedreht −3 dB). So bleibt ein Stereo-Signal in der Mitte gleich laut, und ein Plugin in der Kette ändert den Pegel einer Mono-Spur nicht. |
| Solo | Wie Logic: Solo einer Spur lässt die Busse dahinter hörbar (Ausgang und Sends, auch über weitere Busse). Solo eines Busses macht alles hörbar, was über den Ausgang hineinläuft; reine Send-Quellen bleiben trocken stumm, ihr Send läuft. |
| Plugins | Laden über `Host::laden` in drei dauerhaften Lade-Threads. Im Audio-Thread werden die Plugins aller Spuren einer Stufe parallel angestoßen und dann eingesammelt, Ketten Stufe für Stufe, Busse Ebene für Ebene. Die Frist (60 %) gilt für den ganzen Block. Fehlt ein Plugin: Effekt reicht durch, Instrument ist still. Transport und MIDI/Parameter (`Ev`) pro Block. Host-Ereignisse werden zu `Ereignis`, `Status.plugins` und `Status.plugin_cpu` sind gefüllt. |
| Audioclips | `samples.rs`: WAV über `hound`, FLAC/MP3/OGG/AIFF über `symphonia` (alle vier getestet), NaN/Inf werden beim Laden zu 0. Umrechnung auf die Engine-Rate mit eigenem Kaiser-Sinc (32 Nullstellen); `rubato` 5 hat eine neue API, daher ohne. Dehnen/Pitch über `osynth_stretch::rendern` im Hintergrund, Cache nach (Inhalt, Zeitfaktor, Halbtöne, Modus, Rate), nicht mehr gebrauchte Aufträge werden abgebrochen. Bis zum Ende des Renderns ist der Clip still. Getauschte Clip-Listen werden über einen Block übergeblendet (kein Knacken). Versatz, Länge, Wiederholen, Pegel, Ein-/Ausblenden sample-genau. |
| MIDI-Clips | Noten mit eindeutigem Sample über einen Anker (`zeit.rs`), identisch bei jeder Blockgröße. Loop-Sprung, Stop und Springen beenden alle klingenden Noten. Gleiche Note neu angeschlagen: erst Aus, dann An. `NoteVorhoeren`. |
| Transport | Abspielen, Stop (zweimal → Anfang bzw. Loop-Anfang), Aufnahme, Springen, Loop. Metronom mit eigenem Klick (Akzent 1760 Hz, sonst 1320 Hz, 30 ms), Pegel aus dem Modell, Zählzeit nach Taktart, Einzähler vor der Aufnahme. |
| Aufnahme | Eingänge über einen Ring an einen Schreib-Thread (WAV 32 float), eine Datei je Spur und Durchgang in `Konfig.aufnahme_ordner`. MIDI-Aufnahme wird zu Noten. Danach `AudioAufgenommen` bzw. `MidiAufgenommen`. |
| Ausgangsschutz | Am Master: NaN, Inf oder über +6 dBFS → der ganze Block wird null, Zustand `Ausgeloest { grund }` bis `SchutzZuruecksetzen`, `Ereignis::SchutzAusgeloest`. Geprüft wird auch nach jedem Gerät und jedem Kanal. Ein Kanal mit NaN, Inf oder über +60 dBFS wird selbst stumm geschaltet, damit nichts in Busse und Hall-Fahnen läuft. Gründe sehen so aus: „NaN aus Serum 2 auf Lead“, „Pegel +700,0 dBFS auf Lead“, „Pegel +9,5 dBFS am Master“. Beim Start und nach dem Zurücksetzen 50 ms Einblendung. |
| Anzeige | Peak/RMS je Kanal (Spur-ID, Bus-ID, `"master"`), CPU (Höchstwert seit der letzten Abfrage), Aussetzer, LUFS kurz/integriert (K-Filter, Gating) und True Peak (4×) am Master, außerhalb des Audio-Threads über einen Ring. |
| Export | `export.rs`: dieselben Bausteine offline, Plugins in eigenen Prozessen mit 20 s Frist je Block, WAV 16 (TPDF-Dither)/24/32f, Bereich oder ganzes Projekt plus Ausklang, Fortschritt. Schreibt erst in `….teil` und benennt am Ende um. Löst der Schutz aus, gibt es `Err` mit Grund und keine Datei. Kein Metronom im Export. |

Platz für später: Werte laufen über Atomics und eine Rampe je Block. Automation setzt dort an und wertet pro Block bzw. Stück die Kurve aus. `GeraetArt` hat neben `Extern` Platz für eigene Geräte.

## Tests

Alle offline, nichts hörbar.

```
cargo build -p osynth-plugin-worker          # für die Plugin-Tests
cargo test -p osynth-engine                  # 47 Tests, alle grün
OSYNTH_JACK_TEST=1 cargo test -p osynth-engine --test engine jack -- --nocapture
cargo clippy -p osynth-engine --all-targets  # zwei kleine Stil-Hinweise
cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"   # leer
```

| Datei | Prüft |
|---|---|
| `src/*` (Unit) | Zeitachse, Pan-Gesetze, Routing-Schleifen, Solo-Regeln, Noten über Blockgrenzen, Klick-Raster, LUFS (−20 LUFS bei 44,1/48/96 kHz), Gating, True Peak zwischen den Samples, Sinc-Umrechnung, WAV 24 Bit |
| `src/tests_intern.rs` | Noten über Loop- und Blockgrenzen (Blockgrößen 37, 64, 100, 3001, 4096 ergeben dieselben Samples), Stop und Springen beenden Noten, Vorhören, Ausgangsschutz mit **NaN, Inf und +700 dB** (ganzer Block still, Kanal stumm, Grund, bleibt stumm, Zurücksetzen), Pegel am Master, Einblendung ohne Sprung, Graph-Tausch mit klingender Note |
| `tests/mixer.rs` | Fader, Rampe statt Sprung, Pan mono/stereo, Stumm, Master-Fader, Sends vor/nach dem Fader, Send aus, Bus in Bus, Schleife abgelehnt, Solo in fünf Fällen, Pegel je Kanal, LUFS/True Peak in `Status` |
| `tests/clips.rs` | Clip-Lage bit-genau bei drei Blockgrößen, Versatz, Wiederholen, Länge, Pegel, Blenden, Projekttempo, 44,1 → 48 kHz, FLAC/MP3/OGG/AIFF (mit ffmpeg erzeugt), Verschieben ohne Neuaufbau, Überblenden bei Änderung |
| `tests/transport.rs` | Metronom mit Akzent (4/4 und 3/4), zweimal Stop, Loop, Einzähler (vier Klicks, Aufnahme ab Schlag 4), Aufnahme Audio (bit-genau) und MIDI (Note, Länge) |
| `tests/export.rs` | Export 32f bit-gleich mit dem Prüfstand, 24 und 16 Bit innerhalb 1–2 LSB, Bereich, 44,1 kHz, Fehlerfälle, Schutz bricht ab und hinterlässt keine Datei |
| `tests/echtzeit.rs` | 6000 Blöcke unter `assert_no_alloc` mit Abgleich, 12 Graph-Tauschen, Tempo-Wechseln, Springen, Aufnahme, Live-MIDI: **0 Reservierungen**. Gegenprobe zählt. Dazu 1500 Blöcke mit echtem Dragonfly-Prozess im Echtzeit-Takt und 60 %-Frist: 0 Reservierungen, Dragonfly 4,3 % der Blockdauer |
| `tests/plugins.rs` | Dragonfly Hall (CLAP) auf einem Bus: Hall-Fahne da, ohne Plugin still. Serum 2 (VST3): Akkord klingt (RMS 0,20), vorher still, Fader −12 dB = 12,0 dB, Audio-Loop dazu im Projekttempo. Fehlt Plugin oder Worker, endet der Test still mit Hinweis |
| `tests/engine.rs` | Engine ohne Audio (Transport läuft), JACK über PipeWire (mit `OSYNTH_JACK_TEST=1`), `Engine` ist `Send + Sync` |

## Offen

- **Latenzausgleich** für Plugins (Spectral Shift meldet 7200 Samples) ist nicht gebaut. Die gemeldete Latenz liegt in `PluginPlatz.latenz` bereit.
- **Plugin-Zustand:** Die Engine gibt die Bytes aus `SampleQuelle::zustand` an `Host::laden` und holt sie mit `Befehl::PluginZustaendeHolen` über `Host::zustand_holen`. Beides baut Paket B noch; die Sitzung (Paket D) muss `SampleQuelle::zustand` umsetzen.
- **Parameter aus dem Modell** gleicht die Engine bewusst nicht ab, nur `Befehl::PluginParameter`. Sonst liefe jede Änderung im Plugin-Fenster als Rückkopplung zurück ins Plugin.
- **Mithören** des Eingangs auf aufnahmebereiten Audiospuren gibt es noch nicht (siehe Fragen).
- **Tempo ändern:** Clips, die dem Tempo folgen, sind still, bis sie neu gerendert sind (mit Überblendung). Mit der Platzhalter-Dehnung dauert das Millisekunden; mit Rubber Band R3 länger.
- **rtsan** steckt im JACK-Callback, ich habe es aber nicht mit `RTSAN_ENABLE=1` laufen lassen. `assert_no_alloc` ist belegt.
- Die Plugin-Tests legen einen Verweis auf `target/debug/osynth-plugin-worker` neben die Test-Binärdatei, weil `Worker::spawn` den Worker neben `current_exe()` sucht.

### Für die anderen Pakete

- **B (Plugin-Host):** `PR_SET_PDEATHSIG` gilt für den *Thread*, der den Prozess startet. Endet der Thread, stirbt das Plugin. Die Engine lädt deshalb aus dauerhaften Threads. Der Neustart in der Aufsicht muss das genauso machen.
- **D (Sitzung):** `SampleQuelle::zustand(&Inhalt)` umsetzen (Standard: `None`).
- **D (Stretch):** Der Test `folgt_dem_projekttempo` prüft nur Anfang und Länge (±2 %). Er sollte mit der echten Umsetzung weiter passen.

## Vertragsänderungen

Alles additiv, keine Signatur geändert:

- `Konfig`: neue Felder `eingaenge`, `eingaenge_verbinden`, `aufnahme_ordner`, `pm_qos_us`, `frist_anteil`. Wer `Konfig { … }` ohne `..Default::default()` baut, muss sie ergänzen.
- `Status.plugin_cpu: Vec<(String, f32)>` (Wunsch von C2).
- `Befehl::PluginZustaendeHolen`, `Ereignis::PluginFensterGeschlossen { plugin_id }`. Ein `match` ohne `_` braucht die neuen Arme.
- `SampleQuelle::zustand` mit Standard-Umsetzung.
- Neu: `Engine::ohne_audio`, `Engine::plugin_parameter` (Wunsch von C2, über `Host::parameter`, zwischengespeichert), `routing_pruefen`, `MidiEin`, `Pruefstand`, `PruefOptionen`.
- IDs wie gewünscht: Plugins überall über `Plugin.id`, Pegel über Spur-ID, Bus-ID und `"master"`.

## Fragen an Steven

Jede Stelle ist im Code einzeln und leicht zu ändern.

1. **Live-MIDI:** Jetzt bekommen alle aufnahmebereiten MIDI-Spuren die gespielten Noten. In Logic spielt die *ausgewählte* Spur. Vorschlag: wie Logic. Dafür bräuchte die Engine einen Befehl „Spur ausgewählt“ von der Oberfläche.
2. **Mithören beim Aufnehmen:** Logic hat dafür die Taste „I“ (Input Monitoring) je Spur. Vorschlag: genauso, Standard aus (keine Rückkopplung, kein doppelter Ton im Kopfhörer).
3. **Integrierte Lautheit:** Sie startet jetzt bei jedem Abspielen aus dem Stillstand neu. Im Loudness Meter von Logic setzt man sie von Hand zurück. Vorschlag: zurücksetzen per Klick auf die Anzeige, sonst weiterzählen.
4. **Cycle-Aufnahme Audio:** Jetzt ein Take (eine Datei) je Durchgang, MIDI wird über alle Durchgänge zusammengeführt. Das ist Logics Standard (Take-Ordner bzw. Merge). Passt das?
5. **Solo auf einem Hall-Bus:** Jetzt hört man nur den Hall-Anteil; die Spuren, die nur per Send hineingehen, bleiben trocken stumm. Vorschlag: so lassen.
6. **Stumm und Pre-Fader-Sends:** Stumm schaltet jetzt auch die Sends vor dem Fader. Das ist die sichere Wahl. Logic lässt Pre-Fader-Sends je nach Einstellung weiterlaufen. Vorschlag: so lassen.
7. **Klick-Klang:** Eigener kurzer Sinus-Klick (hoch auf der Eins). Logic nutzt „Klopfgeist“. Reicht dir der einfache Klick für M1?
8. **Kanten von Audioclips:** Ohne eingestellte Blende werden Clips hart geschnitten. Logic setzt optional eine kurze Standard-Blende. Vorschlag: 2 ms Standard-Blende an geschnittenen Kanten, abschaltbar.
