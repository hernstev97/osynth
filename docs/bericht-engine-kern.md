# Paket A „Engine“: Abschlussbericht

Runde 1: Stand 27.11.2026. Runde 2 steht am Ende. Branch `feat/engine-kern`, Crate `crates/osynth-engine`. In `osynth-modell` habe ich nichts geändert.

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

---

# Runde 2

Branch `feat/engine-kern`, main zweimal hereingeholt (zuletzt mit den Paketen B und D). Alle acht Punkte sind gebaut, 59 Tests grün.

## Stand

| Punkt | Umsetzung |
|---|---|
| 1 Kopfhörer-Modus | `Konfig.kopfhoerer` (an) und `kopfhoerer_deckel_db` (−12). An: Der Schutz löst ab 0 dBFS aus (sonst +6). Dahinter liegt der Deckel als fester Ausgangsfaktor, also kommt höchstens −12 dBFS heraus. Änderungen laufen in 50 ms weich. `Status.kopfhoerer`, `kopfhoerer_deckel_db`, `schutz_grenze_db` und `schutz_ausloesungen` (zählt der Kern) sind gefüllt. Der Export ist nicht betroffen (gilt fürs Programm). |
| 2 Live-MIDI | Spielt auf der Spur aus `SpurAusgewaehlt`, auch ohne R, nur auf MIDI-Spuren. Der MIDI-Kanal-Filter der Spur (`Eingang::Midi { kanal }`) gilt weiter. Aufgenommen wird auf allen Spuren mit R. Wechselt die Auswahl, bekommt die alte Spur Note-Off für alle gehaltenen Tasten und Pedal-Aus. Die Auswahl übersteht den Neuaufbau des Graphen. |
| 3 Mithören | Audiospur mit `mithoeren`: Der Eingang (laut `Eingang`, mono oder stereo) läuft im selben Block durch ihre Kette, Fader, Sends. Unabhängig von Transport und Aufnahme. Zusätzliche Latenz: keine außer JACK und der der Plugins. |
| 4 Lautheit | Integriert und True Peak zählen über Stop und Start weiter, nur `LautheitZuruecksetzen` beginnt neu. LRA nach EBU Tech 3342 (Kurzzeitwerte alle 100 ms, Gates −70 LUFS und −20 LU, 10. bis 95. Perzentil) in `Status.lra`. Test mit dem Signal aus Tech 3342 (20 s −20, 20 s −30): 10 LU. |
| 5 Kantenblende | 2 ms an Anfang und Ende jedes Audioclips, auch wenn der Anfang durch Versatz mitten im Sample liegt. Eigene Blenden gehen vor, `ohne_kantenblende` schaltet ab. Der Sprung an der Loop-Grenze eines wiederholten Samples bekommt keine Blende (Loops sollen nahtlos sein). |
| 6 Tempo ohne Stille | Rendert ein Clip nach Tempo- oder Tonhöhenwechsel neu, spielt bis dahin die zuletzt fertige Fassung desselben Samples weiter (bevorzugt mit gleicher Tonhöhe und gleichem Modus), danach Überblendung über einen Block. Gegenprobe im Test: ohne Ersatzfassung ist ab dem ersten Block Stille. |
| 7 Latenzausgleich | Latenz je Gerät aus `PluginPlatz.latenz`, beim Bau gelesen und alle 10 ms auf Änderungen geprüft. Je Kanal: späteste Ankunft seiner Eingänge plus Kette. Jeder Weg (Hauptausgang, jeder Send) wird auf die späteste Ankunft im Ziel verzögert, bis zum Master. Fehlt ein Effekt mit Latenz in einem Block (umgangen, zu spät, Neustart), läuft das trockene Signal über einen Umweg mit derselben Latenz, die Zeit verschiebt sich also nicht. Ändert sich der Ausgleich, blendet der Kern einen Block aus, tauscht, bleibt still, bis die neuen Verzögerungen gefüllt sind, und blendet dann ein. Die Anzeige zeigt die Position, die gerade zu hören ist; Stop hält dort. Die Aufnahme wird um die Latenz zurückversetzt. Der Export wirft den Vorlauf weg und ist damit sample-genau. |
| 8 RTSan | Lauf des JACK-Pfads, 6 s, Projekt mit Loop, Noten, Mithören, Send und Dragonfly Hall auf dem Bus, Ausgang unverbunden, −30 dB, Kopfhörer-Modus an. Ergebnis unten. |

Dazu aus den Nachträgen:

- **Vertrag Plugin-Host (B):** Zu jeder Anfrage aus `anstossen` gehört `abholen`. Wird ein Kanal zwischen Anstoßen und Abholen stumm geschaltet, gibt der Kern die Anfrage mit `loslassen` frei. Plugin-Fenster öffnen mit `fenster_oeffnen_titel` und dem Titel „<Plugin> – <Spur>“. Alle `HostEreignis`-Varianten werden übersetzt. Die Engine reicht `Plugin.plugin_id` unverändert an den Host; für VST3 muss die Oberfläche die Klassen-ID aus der Suche eintragen.
- **`Befehl::PluginNeuStarten`:** vorläufig über `entfernen` und `laden` mit dem letzten Zustand. Das ist entweder der aktuelle, falls der Prozess noch antwortet, oder der zuletzt geladene bzw. per `PluginZustaendeHolen` geholte. Bis das Laden fertig ist, steht das Plugin auf `Laedt`, und die Spur spielt ohne es. Die Stelle ist im Code markiert (`AUSTAUSCHEN gegen Host::neu_starten`).
- **AIFF (Hinweis von D):** Die Länge kommt jetzt aus dem COMM-Block. Bei den mit ffmpeg erzeugten Testdateien lieferte symphonia schon die richtige Länge; der Abgleich greift für D's Fall, ein Test prüft die Länge.

## Tests

```
cargo build -p osynth-plugin-worker
cargo test -p osynth-engine                         # 59 Tests, alle grün
OSYNTH_JACK_TEST=1 cargo test -p osynth-engine --test engine jack -- --nocapture
# RTSan (ohne die C++-Stretch-Bibliotheken, siehe unten):
RTSAN_ENABLE=1 RTSAN_LIB_PATH=/usr/lib/clang/23/lib/linux/libclang_rt.rtsan-x86_64.a CARGO_TARGET_DIR=target/rtsan \
  cargo test --release -p osynth-engine --no-default-features --test engine --no-run
OSYNTH_JACK_TEST=1 OSYNTH_JACK_SEK=6 RTSAN_OPTIONS=halt_on_error=false target/rtsan/release/…/engine-… jack --nocapture
```

Neu in Runde 2:

| Datei | Prüft |
|---|---|
| `src/tests_intern.rs` | Live-MIDI nur auf der ausgewählten Spur (nicht auf der mit R), Note-Off beim Wechsel, Auswahl übersteht Neuaufbau. Kopfhörer-Modus: Deckel −12 dB, Deckeländerung ohne Sprung, Auslösung ab 0 dBFS mit Zählung, ohne Kopfhörer-Modus wieder +6 dBFS |
| `src/messung.rs` | LRA mit dem Tech-3342-Signal (10 ± 1 LU), gleichmäßiges Signal ≈ 0 |
| `src/samples.rs` | AIFF-Länge |
| `tests/transport.rs` | Mithören: Eingang 2 mono, ohne Transport, im selben Block, Fader und −3 dB Mono-Pan |
| `tests/mixer.rs` | integrierte Lautheit bleibt über Stop, zweimal Stop und Start gleich; Zurücksetzen |
| `tests/clips.rs` | Kantenblende an Anfang (mit Versatz) und Ende, eigene Blende geht vor; Tempowechsel mit Rubber Band R3 ohne Loch (drei Wechsel, jeder Block hörbar); FLAC/AIFF genau so lang wie das Original |
| `tests/latenz.rs` | Ausgleich über Spur, Send und Bus sample-genau (Impulse liegen alle auf demselben Sample), Anzeige-Position, Bus wird zum spätesten Weg; vier Latenzwechsel bei laufendem Signal ohne Sprung (größter Schritt < 0,01); **Spectral Shift (7200 Samples) im Export: Spitze genau auf Sample 25000 wie die trockene Spur** |
| `tests/echtzeit.rs` | Runde 2 unter `assert_no_alloc`: 4000 Blöcke mit Latenzwechseln (Graph-Tausch mit Ausblenden), Kopfhörer-Deckel, Auswahlwechsel, Mithören, Live-MIDI, Tempowechsel mit Ersatzfassung: **0 Reservierungen** |
| `tests/engine.rs` | JACK-Test jetzt mit echtem Projekt und Wertänderungen während des Laufs: 48 kHz, Puffer 512, 0 Aussetzer |

### RTSan-Ergebnis

Protokoll: `docs/messungen/engine/rtsan-jack.txt`. Drei Meldungen in 6 s, keine aus dem Code der Engine:

```
2 × syscall   osynth_ipc::futex_wake ← engine_send ← PluginPlatz::anstossen ← Kern::ketten
              osynth_ipc::futex_wait ← engine_wait ← PluginPlatz::abholen  ← Kern::ketten
1 × malloc    glibc allocate_dtv_entry ← __tls_get_addr ← libjack.so (jack_port_get_buffer für den MIDI-Port)
```

Die beiden Futexe sind die beabsichtigte Übergabe an den Plugin-Prozess mit Frist, wie im Durchstich. Das `malloc` macht glibc einmal je Thread beim ersten Zugriff auf das Thread-lokale von PipeWires `libjack` (dynamische TLS), im allerersten Block, wenn noch nichts klingt. `assert_no_alloc` sieht es nicht, weil es nicht über den Rust-Allokator geht. Keine Meldung zu Mutex, Datei oder Ausgabe.

**Wichtig für den Lauf:** Seit D's Stretch (Signalsmith, Rubber Band) mit libstdc++ gelinkt ist, stürzt ein RTSan-Build schon beim Laden ab: libstdc++ ruft beim Start `pthread_once`, bevor RTSan seine Abfangfunktionen eingerichtet hat (Speicherauszug in `pthread_once` aus `std::locale`). Deshalb ist `osynth-stretch` in der Engine jetzt das Standard-Feature `stretch`. Ohne das Feature (`--no-default-features`) wird linear umgerechnet, nur für solche Diagnose-Builds. Das Programm baut wie bisher mit Stretch.

## Offen

- Verzögerungen für den Latenzausgleich gehen bis 2 s je Gerät (`MAX_LATENZ`). Der Ausgleich gilt für Plugin-Latenz, nicht für die Ein- und Ausgangslatenz von JACK bei der Aufnahme (das wäre ein eigener Versatz in den Einstellungen, wie Logics „Recording Delay“).
- Beim Wechsel des Latenzausgleichs ist der Ausgang kurz still (Ausblenden, bis die längste neue Verzögerung gefüllt ist, Einblenden). Bei Spectral Shift sind das etwa 150 ms. Logic macht das ähnlich.
- Mithören wirkt sofort und auch bei laufender Aufnahme; „Auto-Input-Monitoring“ (nur während der Aufnahme mithören) gibt es nicht.
- `PluginNeuStarten` wartet auf `Host::neu_starten` von Paket B.
- `Ereignis::PluginZustand` kommt weiterhin nur auf `PluginZustaendeHolen`; B's Aufsicht sichert selbst jede Sekunde.

## Vertragsänderungen Runde 2

Additiv:

- `Konfig.kopfhoerer`, `Konfig.kopfhoerer_deckel_db`.
- `PruefOptionen.kopfhoerer`, `deckel_db`, `Pruefstand::latenz_vorgeben`.
- Cargo-Feature `stretch` (Standard an).
- Die vom Hauptagenten angelegten Befehle und Status-Felder sind gefüllt; Befehle und Felder selbst sind unverändert.

Verhalten:

- Die Position in `Status` ist bei Latenz die gehörte Position. Stop hält dort.
- Integrierte Lautheit und True Peak setzen sich beim Start nicht mehr zurück.

## Bedienfragen, nach Logic entschieden (zum Gegenlesen)

1. **Deckel im Kopfhörer-Modus** als fester Ausgangsfaktor hinter dem Schutz (−12 dB leiser), nicht als Limiter. Zusammen mit der Grenze 0 dBFS kommt nie mehr als −12 dBFS heraus.
2. **Live-MIDI ohne ausgewählte MIDI-Spur** (oder Audiospur ausgewählt): Es klingt nichts, wie in Logic bei einer Audiospur.
3. **MIDI-Kanal-Filter** der Spur gilt auch beim Live-Spielen.
4. **Mithören** auch bei gestopptem Transport und unabhängig von R, wie Logics „I“-Taste.
5. **Kantenblende nicht an Loop-Wiederholungen** innerhalb eines Clips.
6. **Ersatzfassung bei Tonhöhenwechsel:** Bis die neue Fassung fertig ist, spielt die alte Tonhöhe. Ein Loch wäre störender als die kurze falsche Tonhöhe.
7. **Position bei Latenz:** Die Anzeige läuft um die Latenz verzögert an; Stop hält an der gehörten Stelle.

---

# Runde 3

Branch `feat/engine-kern`, main dreimal hereingeholt (Runde 2 der Engine, Plugin-Hosting Runde 2, C1 mit `aufnahme_ordner_setzen`). 66 Engine-Tests grün, `cargo test -p osynth` 74 grün, keine X11-Crates.

## Stand

| Punkt | Umsetzung |
|---|---|
| 1 Aufnahme-Latenzausgleich | Automatisch wie Logics „Recording Delay“. Der Pflege-Thread liest jede Sekunde die Latenzen aus JACK (`get_latency_range`: `in_1` Capture, `out_L` Playback, `midi_in` Capture). Audio-Aufnahmen werden um Eingang + Ausgang + Plugin-Latenz (PDC) + `Konfig.aufnahme_korrektur_samples` früher gelegt, MIDI-Aufnahmen um MIDI-Eingang + Ausgang + PDC. MIDI-Zeitstempel kommen sample-genau aus dem Frame-Offset von JACK. Würde der Anfang dadurch vor Schlag 0 rutschen, schneidet die Schreib-Seite die überzähligen Frames ab und legt die Aufnahme auf 0; MIDI-Noten ebenso. |
| 2 Aufnahme-Ordner | `Engine::aufnahme_ordner_setzen(&self, PathBuf)`, Signatur wie bei C1, eine Fassung. Gilt ab der nächsten Aufnahme und bleibt beim Neu-Verbinden erhalten. |
| 3 Auto-Input-Monitoring | `Konfig.auto_mithoeren` (an) und `Befehl::AutoMithoeren(bool)`. An: Eine Spur mit R und ohne I hört ihren Eingang nur während der Aufnahme (ab dem Einzähler). Aus: Spuren mit R hören immer mit. I hört immer mit. |
| 4 Robustheit | `Engine::neu_verbinden()` baut Steuerung und Kern für die Rate von JACK neu und übernimmt Projekt, Transport (Position, spielt), Kopfhörer-Modus, Auswahl, Auto-Mithören, Aufnahme-Ordner und Korrektur. Plugins laden neu (in eigenen Prozessen, mit ihrem Zustand), Samples rendern für die neue Rate. Ohne Erfolg läuft die Engine im Leerlauf weiter. `Konfig.neu_verbinden_s` (Standard 3 s): Ohne JACK oder nach Verlust (JACK-`shutdown`) oder bei neuer Abtastrate (JACK-`sample_rate`) verbindet der Pflege-Thread selbst neu. Puffergröße: `buffer_size` von JACK wird nur gemeldet; der Kern rechnet jede Blockgröße, größer als 4096 in Stücken. |
| 5 `Host::neu_starten` | Ist auf main und ersetzt die Markierung. `PluginNeuStarten` ruft es in einem der dauerhaften Lade-Threads auf, denn der Prozess stirbt mit seinem startenden Thread. Derselbe Platz bleibt im Graphen. War das erste Laden misslungen (keine Instanz beim Host), lädt die Engine neu wie bisher. `InstanzZustand::Laedt` wird zu `PluginZustand::Laedt`. `Host::neu_aktivieren` braucht die Engine nicht; B ruft es selbst, wenn ein Plugin `request_restart` meldet, und die neue Latenz kommt über `PluginPlatz.latenz` in den Ausgleich. |

## Tests

```
cargo build -p osynth-plugin-worker        # nach jedem Merge, der osynth-ipc ändert (siehe unten)
cargo test -p osynth-engine                # 66 Tests
cargo test -p osynth                       # 74 Tests
OSYNTH_JACK_TEST=1 cargo test -p osynth-engine --test engine jack -- --nocapture --test-threads=1
```

Neu:

| Datei | Prüft |
|---|---|
| `tests/transport.rs` | **Loopback:** Ausgang über eine künstliche Gerätelatenz von 500 Samples zurück in den Eingang, aufnehmen. Ohne Angabe liegt der Klick 500 Samples zu spät (25500). Mit gemeldeter Latenz (300 + 200) liegt er genau auf 25000, der Beginn vor Schlag 0 wird abgeschnitten. Mit zu wenig gemeldeter Latenz (wirklich 564) und Korrektur 64 ebenfalls auf 25000. MIDI-Note um die Ausgangslatenz früher, Länge exakt. **Auto-Input-Monitoring:** gestoppt still, Aufnahme hörbar, Abspielen still; aus: immer hörbar; ohne R still. |
| `tests/raten.rs` | 44,1 und 96 kHz durchgängig im Prüfstand: Metronom auf den Schlägen, Clip mit Stretch ab der richtigen Stelle, Frequenz bleibt 300 Hz, Position stimmt. Wechselnde Blockgrößen (32, 2048, 77, 1024, 5, 256, 4096, 333) ergeben dasselbe Signal wie feste 128er-Blöcke (Abweichung < 1e-6). Export bei 48, 44,1 und 96 kHz mit Serum 2 und Dragonfly Hall: richtige Länge, Serum klingt, Hall-Fahne da. |
| `tests/engine.rs` | `aufnahme_ordner_setzen` zur Laufzeit (Datei landet im neuen Ordner). Mit JACK: ohne Audio starten und abspielen, dann `neu_verbinden`: verbunden, Transport läuft weiter (Position 0,80 → 1,82), Kopfhörer-Deckel −20 dB erhalten, Dragonfly läuft. Noch einmal `neu_verbinden`, während verbunden: läuft weiter, 0 Aussetzer, alle Plugins `Laeuft`. Unverbunden, −30 dB. |
| `tests/echtzeit.rs` | Runde 3 im Nachweis unter `assert_no_alloc`: Aufnahme mit Gerätelatenz und Korrektur, Auto-Mithören an/aus, dazu alles aus Runde 2: **0 Reservierungen**. |

**Wichtig beim Testen:** Nach dem Merge von Plugin-Hosting Runde 2 war die Worker-Binärdatei veraltet (neues Speicherlayout in `osynth-ipc`). Serum blieb dann im Export einfach still, ohne Fehlermeldung. Nach `cargo build -p osynth-plugin-worker` spielte es wieder. Vorschlag an B: eine Versionsnummer im `Header`, die `Shm::from_fd` prüft, damit ein alter Worker laut scheitert.

## Offen

- Abtastraten 44,1/96 kHz live über JACK habe ich nicht gefahren: Das hieße, die PipeWire-Rate des Systems umzustellen. Der Prüfstand, der Export und der Weg über `sample_rate` → Neu-Verbinden sind abgedeckt.
- Eine Änderung der Puffergröße habe ich nur im Prüfstand mit wechselnden Blockgrößen belegt, nicht durch Umschalten des PipeWire-Quantums.
- Beim Neu-Verbinden ist der Ton kurz weg, bis die Plugins neu geladen sind (Dragonfly einige ms, yabridge bis Sekunden). Plugin-Fenster sind danach zu.
- Die Gerätelatenz aus JACK gilt für den ersten Eingang. Hat ein anderer Eingang eine andere Latenz, hilft die Korrektur.

## Vertragsänderungen Runde 3

Additiv:

- `Konfig.aufnahme_korrektur_samples`, `Konfig.auto_mithoeren`, `Konfig.neu_verbinden_s`.
- `Befehl::AutoMithoeren(bool)`, `Engine::neu_verbinden()`, `Engine::aufnahme_ordner_setzen(PathBuf)` (Signatur von C1).
- `PruefOptionen.auto_mithoeren`, `geraet_latenz`, `aufnahme_korrektur`.

Intern: `Engine` hält ihren Zustand jetzt in einer geteilten Struktur, damit Pflege-Thread und Neu-Verbinden darauf zugreifen. `Engine` bleibt `Send + Sync`.

## Bedienfragen, nach Logic entschieden

1. **Auto-Input-Monitoring an** (Logic-Standard): R ohne I hört nur während der Aufnahme mit, schon ab dem Einzähler. Ist es aus, hört R immer mit (Logic).
2. **MIDI-Aufnahme** wird um die Ausgangslatenz früher gelegt (man spielt zu dem, was man hört), nicht um die Audio-Eingangslatenz. Die manuelle Korrektur gilt nur für Audio, wie Logics „Recording Delay“.
3. **Korrektur positiv = Aufnahme früher legen.**
4. **Aufnahme, die durch den Ausgleich vor Schlag 0 läge,** beginnt bei 0; der Rest davor wird verworfen (Logic verhält sich am Projektanfang genauso).
5. **Automatisch neu verbinden** alle 3 s, solange JACK fehlt. Beim Neu-Verbinden läuft der Transport an derselben Stelle weiter.
