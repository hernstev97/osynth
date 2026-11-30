# Eigene Geräte, Paket E (Engine): Bericht

Stand 01.12.2026. Branch `feat/osy-29-engine`, abgezweigt von `feat/osy-29-eigene-geraete` (a7da8d8). Letzter Commit mit Code: siehe `git log`, der Bericht ist der Commit danach.

## Was fertig ist

Kanal-EQ und Kompressor rechnen im Audio-Thread der Engine, an ihrem Platz in der Geräte-Kette. Das gilt für JACK, den Leerlauf ohne Audio-Gerät, den Export und den Prüfstand, weil alle denselben Kern benutzen.

Die neue Logik steht in `crates/osynth-engine/src/eigen.rs`. In `steuerung.rs`, `graph.rs` und `kern.rs` stehen nur kurze Aufrufe dorthin.

**Steuerung.** Je `Plugin::id` mit `eigen` hält die Steuerung einen Platz (`EigenPlatz`: `Arc<Geteilt>` und die Rechenzeit). Er entsteht, wenn das Gerät zum ersten Mal im Projekt steht, und verschwindet mit ihm. `werte_setzen` ruft bei jedem Abgleich `EigeneGeraete::abgleichen`: das gibt die Einstellungen (`Geteilt::abgleichen`) und das Umgehen an den Audio-Thread. Ein geänderter Wert baut den Graphen nicht neu. Im Strukturschlüssel stehen Art und `osynth_geraete::latenz(..)`, eine andere Latenz baut also neu. Beim Neu-Verbinden (`Steuerung::uebernehmen`) übernimmt die neue Steuerung dieselben `Arc`.

Eigene Geräte gehen nicht an den Plugin-Host. `plugins_abgleichen` überspringt sie, `PluginZustaendeHolen` fragt sie nicht, die Fenster-Befehle und `PluginNeuStarten` tun für sie nichts und melden keinen Fehler.

**Graph.** `GeraetArt::Eigen(Box<osynth_geraete::Instanz>)`, angelegt in `bauen` mit der Abtastrate des Kerns und `MAX_BLOCK`. Die Latenz kommt aus `osynth_geraete::latenz`, einen `umweg` gibt es nicht. Eigene Geräte haben immer einen Neben-Eingang, die vorhandene Sidechain-Logik (Abgriffe, Latenzausgleich, Schleifenprüfung) gilt unverändert. In `Graph::uebernehmen` tauscht `eigen::instanz_uebernehmen` die laufende Instanz in den neuen Graphen, wenn es derselbe `Arc<Geteilt>` mit derselben Abtastrate und derselben Latenz ist. Die frisch gebaute Instanz geht mit dem alten Graphen zurück und wird in `pflegen` freigegeben.

**Kern.** In `ketten` rechnet ein eigenes Gerät synchron an seiner Stufe (`eigen::stufe_rechnen`), auch wenn die Frist für fremde Plugins schon abgelaufen ist. Danach läuft dieselbe Prüfung auf NaN, Inf und Pegel wie bei fremden Plugins. `Befehl::PluginParameter` kommt über `eigen::parameter_anwenden` als `Instanz::parameter_normiert` an. `Kern::prozess` setzt am Anfang den Denormal-Schutz. Nach `SchutzZuruecksetzen` löscht der Kern den Zustand aller eigenen Geräte (`Instanz::zuruecksetzen`), sonst bliebe ein NaN in einem rekursiven Filter hängen und löste den Schutz sofort wieder aus.

**Öffentliche Schnittstelle.** `Engine::geraet(plugin_id)` liefert den `Arc<Geteilt>`. `Status::plugins` meldet eigene Geräte als `Laeuft`, `Status::neben_eingaenge` mit `[2]`, `Status::plugin_cpu` ihre gemessene Rechenzeit (geglättet wie bei fremden Plugins). `Engine::plugin_parameter` liefert für sie die Liste aus `EigenGeraet::parameter()` als `ParamInfo`. Der Kopfkommentar in `lib.rs` hat einen Absatz „Eigene Geräte“. Für Tests neu: `Pruefstand::geraet`, `Pruefstand::generation`.

**Sichern in der App.** Die App zählte eigene Geräte als laufende Plugins mit Zustand und wartete bei jedem Strg+S die volle Frist. Gemessen im Test vor der Änderung: 2,03 s. Jetzt lässt `plugin_zustaende::laufende` sie aus. Betroffen waren sechs Stellen in `app.rs`, nicht eine, siehe „Änderungen außerhalb des Pakets“.

## Wie getestet

Alle Befehle mit `OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party`. Nichts war hörbar, alles rendert in Puffer oder läuft ohne Audio-Gerät.

| Befehl | Ergebnis |
|---|---|
| `cargo test -p osynth-engine` | 126 bestanden, 0 gescheitert, 1 ignoriert (`jack_geraete`, braucht ein Audio-Gerät) |
| `cargo test -p osynth-geraete` | 12 bestanden |
| `cargo build -p osynth -p osynth-plugin-worker` | baut |
| `cargo test -p osynth --lib --test eigen_sichern` | 130 + 1 bestanden |
| `cargo test -p osynth --test plugin_zustand --test plugin_zustand_bedienung --test beenden --test spur_loeschen_plugin --test spuren_bearbeiten --test sidechain --test etappe1` | alle bestanden |
| `cargo tree -p osynth -e normal \| grep -iE "x11\|xcb\|xlib"` | leer bis auf `xkbcommon-dl` |
| `cargo clippy -p osynth-engine --tests` | keine neue Warnung (sechs alte in `kern.rs`, `treiber.rs`, `lib.rs`) |

Die neuen Tests:

`crates/osynth-engine/tests/eigene_geraete.rs` (11 Tests)

- `eq_wirkt_in_der_kette_und_wird_gemeldet`: Ausgang −12 dB senkt den Pegel um 12 dB (±0,05 dB) ab dem ersten Sample. Status, Parameterliste, Spitzenwerte der Anzeige. Kein Ereignis vom Plugin-Host nach `PluginZustaendeHolen`, Fenster-Befehlen und `PluginNeuStarten`.
- `wertaenderung_ohne_neuaufbau_und_ohne_knacken`: Die Generation des Graphen bleibt gleich. Die Hüllkurve macht keinen Schritt über 0,01 (ein harter Sprung um 12 dB wäre 0,37). Dasselbe für `Befehl::PluginParameter`.
- `umgehen_blendet_und_ist_danach_bitgleich`: Umgehen blendet ohne Sprung. Danach ist der Ausgang Bit für Bit gleich dem Projekt ohne Gerät. Von Anfang an umgangen: bitgleich ab Sample 0.
- `kette_mit_fremdem_plugin_in_der_richtigen_reihenfolge`: Kette EQ, `osynth.test.verzoegerung` (eigener Prozess, 64 Samples), EQ. Eine Pegeländerung am hinteren EQ erscheint sofort, dieselbe am vorderen genau 64 Samples später.
- `sidechain_quelle_kommt_am_geraet_an`: Mit Quelle wird `sidechain_da` wahr, der Abgriff `Sidechain` trägt das Quellsignal, auch von einem Bus und für ein umgangenes Gerät. Schleifen werden mit Klartext verworfen.
- `umbau_bei_laufendem_ton_nimmt_die_instanz_mit`: Wert ändern und Spur hinzufügen im selben Schritt. Die Instanz gleitet weiter, kein Knacken, `anzeige.bloecke` zählt jeden Block.
- `neu_verbinden_und_entfernen`: Nach dem Neu-Aufsetzen mit 44,1 kHz ist es derselbe `Arc<Geteilt>`, die Anzeige meldet 44 100. Gerät entfernen und wieder einsetzen.
- `gemeldete_latenz_passt_zum_geraet`: `Instanz::latenz()` gleich `osynth_geraete::latenz(..)` für beide Arten bei 44,1, 48 und 96 kHz.
- `eigene_geraete_reservieren_nichts`: 4000 Blöcke unter `assert_no_alloc` mit sieben Geräten auf Spur, Bus und Master, Sidechain, Analyzer an, Wertänderungen, Umgehen, Parameter-Befehlen und über 14 Graph-Tauschen. Null Reservierungen, Gegenprobe zählt.
- `denormal_schutz_im_audio_block`: Ein Clip aus denormalen Zahlen (1e-39) kommt als exakte Null am Ausgang an. Vor und nach dem Block ist der Schutz im Test-Thread aus.
- `engine_ohne_audio_mit_eigenen_geraeten`: dieselben Auskünfte über die echte `Engine` im Leerlauf.

`crates/osynth-engine/tests/eigene_geraete_export.rs` (2 Tests)

- `export_gleich_wiedergabe_auch_nach_neustart`: Szene mit drei EQs und drei Kompressoren auf Spur, Bus und Master samt Sidechain. Der Export in 32 Bit float ist bitgleich zur Wiedergabe über den Prüfstand, 24 und 16 Bit liegen innerhalb der Quantisierung. Dann `projekt.json` schreiben, neu lesen, wieder rendern und exportieren: bitgleich.
- `export_bei_44_1_und_96_khz`: Export läuft, die Datei hat die Rate, und sie ist bitgleich zur Wiedergabe bei dieser Rate.

`crates/osynth-engine/src/tests_intern.rs`: `schutz_hinter_eigenem_geraet` (NaN, Inf und +700 dB hinter dem Gerät lösen den Schutz aus, der Grund nennt „Kanal-EQ“, nach dem Zurücksetzen spielt die Spur wieder). Dazu drei Einheitentests in `eigen.rs`.

`crates/osynth/tests/eigen_sichern.rs`: echte App mit egui_kittest. Strg+S mit EQ und Kompressor im Projekt legt die Version sofort an (unter 1 s), danach stehen die Einstellungen in `projekt.json`.

Drei Tests habe ich gegen den alten Stand laufen lassen, sie scheitern dort wie erwartet: ohne `Schutz::an` meldet der Denormal-Test denormale Zahlen am Ausgang, ohne das Tauschen der Instanz meldet der Umbau-Test einen Schritt von 0,374, mit dem alten `app.rs` wartet das Sichern 2,03 s.

Messkurven und Bilder gibt es in diesem Paket nicht.

## Was offen ist und warum

- **Latenzänderung baut neu, ist aber nur am Schlüssel geprüft.** `osynth_geraete::latenz` liefert heute immer 0. Der Einheitentest `strukturschluessel_traegt_art_und_latenz` prüft, dass die Latenz im Schlüssel steht. Ein Test durch den ganzen Kern geht erst, wenn ein Gerät Latenz meldet.
- **Umgehen mit Latenz.** Sobald ein Gerät Latenz meldet (lineare Phase, Vorausschau), muss die Instanz das trockene Signal beim Umgehen selbst um die Latenz verzögern. Die Engine legt für eigene Geräte keinen Umweg an. Heute steht in `osynth-geraete` „Latenz ist 0, also kein Umweg nötig“.
- **Parameter-Ereignisse sind blockgenau.** `parameter_anwenden` übergeht `Ev::offset`, das Gerät glättet selbst. Bei 128 Samples sind das höchstens 2,7 ms Versatz. Sample-genaue Automation bräuchte ein Teilen des Blocks an den Ereignissen.
- **`anzeige.abtastrate` im Export selbst.** Der Export legt seine eigene Steuerung an, ihr `Geteilt` ist von außen nicht erreichbar. Geprüft ist die Rate darum am Prüfstand mit derselben Rate, und der Export ist bitgleich zu dessen Wiedergabe.
- **Jeder Neuaufbau legt je Gerät eine Instanz an,** die meist ungenutzt zurückgeht. Mit den Platzhaltern kostet das nichts. Sollte `Instanz::neu` der echten Geräte teuer werden (Filtertabellen, Oversampling), merkt man es beim Hinzufügen einer Spur in großen Projekten. Dann lohnt ein Vorrat.
- **Sprung im Transport.** Die Geräte laufen bei Stop, Springen und Loop-Sprung weiter, ihr Zustand wird nicht gelöscht. `Instanz::zuruecksetzen` ruft der Kern nur nach dem Ausgangsschutz.
- **Nicht gelaufen:** der JACK-Test (`OSYNTH_JACK_TEST=1`, bewusst nicht gesetzt) und ein Lauf mit RealtimeSanitizer.

## Annahmen

Die Tests laufen mit den Platzhaltern und setzen für die echten Geräte Folgendes voraus. Bricht ein Test nach dem Zusammenführen, liegt es wahrscheinlich an einem dieser Punkte:

1. Ein Kanal-EQ ohne Bänder ist reiner Pegel: Ausgang X dB ändert beide Kanäle um X dB (±0,05 dB bei 100 Hz) und lässt Gleichspannung durch (kein DC-Filter).
2. Eine Fahrt des Ausgangs um 12 dB macht bei Amplitude 0,5 keinen Schritt über 0,01 je Sample und ist nach 0,4 s am Ziel. Das erlaubt jede Glättung, die langsamer als etwa 1 ms ist.
3. Die Geräte sind deterministisch: Zwei frische Instanzen liefern bei gleichen Blockgrößen bitgleich dasselbe. Darauf beruht „Export = Wiedergabe“ mit Toleranz 0.
4. `Geraet::parameter` und `Geraet::prozess` reservieren nichts, auch nicht beim Wechsel des Kompressor-Typs oder beim Anlegen eines EQ-Bands.
5. `Geraet::zuruecksetzen` entfernt NaN und Inf aus dem Zustand.
6. `Instanz::latenz()` ist gleich `osynth_geraete::latenz(..)`.

## Vertragsänderungen

Keine. `osynth-geraete` und `osynth-modell` sind unberührt.

In der Engine nur Ergänzungen: `Pruefstand::geraet`, `Pruefstand::generation`, und `Pruefstand::plugin_parameter` kennt jetzt eigene Geräte. `Engine::geraet` war als Platzhalter schon da.

## Änderungen außerhalb des Pakets

Punkt 5 des Auftrags ließ sich nicht an einer Stelle lösen. Die App liest die laufenden Plugins an sechs Stellen aus `status.plugins`:

- `crates/osynth/src/plugin_zustaende.rs`: neue Funktion `laufende(plugins, projekt)` mit Test.
- `crates/osynth/src/app.rs`, Zeilen 704 (Projektwechsel), 780 (Sichern), 803 (`laufende_plugins`), 897 (Beenden): derselbe Ausdruck durch `plugin_zustaende::laufende(..)` ersetzt.
- `crates/osynth/src/app.rs`, Zeilen 1170 (Spur duplizieren) und 1204 (Spur löschen): `g.eigen.is_none() &&` im Filter ergänzt.
- `crates/osynth/tests/eigen_sichern.rs`: neuer Test.

Sonst ist in `crates/osynth` nichts angefasst.

## Hinweise zum Zusammenführen

**Automation (Auftrag 0276).** In `kern.rs` sammelt der Zweig `GeraetArt::Eigen` die Parameter-Ereignisse in `ev`, wie der Zweig für fremde Plugins. Nach dem Zusammenführen fehlt dort eine Zeile vor `crate::eigen::stufe_rechnen(..)`:

```rust
if let Some(a) = k.auto.as_deref_mut() {
    a.parameter(stufe, d.auto_verz, n, &self.auto_zeit, &self.zeit, ev);
}
```

`a.parameter_verworfen(stufe)` braucht es dort nicht, ein eigenes Gerät nimmt die Ereignisse immer an.

**Oberfläche (UQ, UK).**

- Werte ändert die Oberfläche in `Plugin::eigen`. `Befehl::PluginParameter` wirkt nur im Audio-Thread, schreibt nichts ins Modell und löst kein `Ereignis::ParameterGeaendert` aus.
- `Engine::geraet(id)` liefert denselben `Arc`, solange das Gerät im Projekt steht. Nach Entfernen und Rückgängig ist es ein neuer. Den `Arc` also nicht über so einen Wechsel hinweg festhalten, sondern neu holen. Der Aufruf kostet eine Sperre und einen Blick in eine Tabelle.
- Die Abgriffe des Analyzers füllt der Audio-Thread nur mit `anzeige.analyzer_an == true`.
- Ein umgangenes Gerät bekommt Eingang und Sidechain weiter, `sidechain_da` und die Abgriffe `Vor` und `Sidechain` laufen also auch dann.

## Fragen an Steven

Keine. Das Paket hat keine eigene Bedienung.

## Testschritte für Steven von Hand

Das geht erst mit der Oberfläche aus den Paketen UQ und UK. Leise anfangen: Kopfhörer-Modus an, Deckel bei −12 dB oder tiefer.

1. Projekt mit einem Audio-Loop öffnen, Wiedergabe starten, auf der Spur einen Kanal-EQ einfügen. Der Ton darf beim Einfügen nicht knacken.
2. Bei laufender Wiedergabe den Ausgang des EQ ziehen. Erwartet: gleitende Lautstärke, kein Knistern.
3. Gerät umgehen und wieder einschalten. Erwartet: weiche Blende von etwa 10 ms.
4. Bei laufender Wiedergabe eine Spur hinzufügen, während ein Kompressor arbeitet. Erwartet: kein Knacken, die Pegelminderung springt nicht.
5. Strg+S. Erwartet: „v… gesichert“ erscheint sofort, nicht erst nach zwei Sekunden.
6. Am Kompressor eine andere Spur als Sidechain wählen. Erwartet: Das Feld erscheint, die Quelle steuert den Kompressor.
7. Projekt schließen, neu öffnen, abspielen. Erwartet: klingt wie vorher.
8. Strg+B, als WAV exportieren, die Datei importieren und gegen die Wiedergabe hören. Erwartet: gleich.
