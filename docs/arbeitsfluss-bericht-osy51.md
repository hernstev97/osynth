# OSY-51: Plugins vergessen ihre Einstellungen (Bericht)

Branch `fix/osy-51-plugin-zustand`, Stand 30.11.2026. Letzter Commit steht in der letzten Zeile.

## Was war los (für Steven)

**Hauptursache: Der gespeicherte Zustand kam nie im Plugin an.** OSYNTH hat die Einstellungen von Serum (und jedem anderen Plugin) beim Sichern richtig ins Projekt geschrieben. Beim Öffnen hat aber das Stück Code, das der Engine die Projektdateien reicht, nur Samples ausgeliefert und auf die Frage nach Plugin-Zuständen immer „keiner da“ geantwortet. Also startete jedes Plugin nach jedem Neustart mit seinem Init-Preset, egal wie oft du gesichert hattest. Das betraf auch den WAV-Export: Der rechnete ebenfalls mit Init-Presets. Der Fehler steckte seit dem allerersten Stand der Sitzung (Commit 18ab1a0) drin. Mit dem Schließen des Fensters (OSY-18) hatte er nichts zu tun, er hätte dich auch mit Strg+S getroffen. Der alte Test (`etappe1.rs`) prüfte nur, ob die Bytes im Projekt liegen, nicht ob das Plugin sie nach dem Öffnen auch bekommt.

Beim Durchgehen aller Wege, auf denen ein Zustand verloren gehen kann, kamen weitere Lücken dazu:

1. **Autosicherung (alle 30 s) nahm keine Plugin-Zustände mit.** Nach einem Absturz brachte „Wiederherstellen“ zwar deine Spuren und Noten zurück, die Plugins aber nur mit dem Stand vom letzten Strg+S.
2. **„Wiederherstellen“ nach einem Absturz und „Version wiederherstellen“ änderten am laufenden Plugin nichts.** Die Plugins liefen mit dem alten Stand weiter, und das nächste Sichern hat den wiederhergestellten Zustand mit dem alten überschrieben.
3. **Version wiederherstellen** sicherte den Stand davor als Version, holte aber vorher nicht die aktuellen Plugin-Zustände. Änderungen im Plugin seit dem letzten Strg+S fehlten in dieser Version.
4. **Neu-Verbinden der Audio-Engine** (anderer Puffer in den Einstellungen, andere Abtastrate, PipeWire kommt wieder) startet die Plugins neu, und zwar mit dem Zustand aus dem Projekt, also dem vom letzten Strg+S. Alles, was du seitdem im Plugin gedreht hattest, war weg.
5. **WAV-Export** rechnet mit den Zuständen im Projekt. Auch hier fehlte alles seit dem letzten Holen.
6. **Beenden:** Antwortete ein Plugin beim Beenden nicht innerhalb von 2 s, oder endete OSYNTH über einen anderen Weg als Strg+Q bzw. das Fenster schließen, blieb sein älterer Zustand im Projekt.

Nicht betroffen (geprüft): Strg+S, Beenden (OSY-18) und Projektwechsel holen die Zustände vorher. Nichts überschreibt den Zustand nach dem Laden: Die gemerkten Parameterwerte im Projekt (`Plugin.parameter`) und die Makros werden beim Laden nicht ans Plugin geschickt, nur wenn du einen Makroregler bewegst. Nach einem Plugin-Absturz startet das Plugin mit dem Stand, den die Aufsicht jede Sekunde sichert. VST3: OSYNTH sichert Komponente und Controller getrennt und setzt beim Laden `IComponent::setState`, `IEditController::setComponentState` und `IEditController::setState`. Serum 2 übernimmt das vollständig (Zustand kommt bytegleich zurück). CLAP: `state.load`.

## Was behoben ist

| Weg | Vorher | Jetzt |
|---|---|---|
| Programmstart, Projekt öffnen | Plugin startet mit Init-Preset | startet mit dem gesicherten Zustand |
| WAV-Export | Init-Presets | gesicherte Zustände; der Export-Dialog holt beim Öffnen die aktuellen |
| Autosicherung alle 30 s | ohne Plugin-Zustände | holt sie erst (im Hintergrund, höchstens 2 s, Oberfläche läuft weiter), schreibt dann |
| Absturz → „Wiederherstellen“ | Plugins bleiben auf der letzten Version | Zustände aus der Autosicherung werden ins laufende Plugin gesetzt |
| Version wiederherstellen | Plugins bleiben, wie sie sind; Stand davor ohne frische Zustände | erst Zustände holen und sichern, dann wiederherstellen und die Zustände der Version setzen |
| Neu-Verbinden (Puffer, Rate, PipeWire) | Stand vom letzten Strg+S | zuletzt gesicherter Stand der Aufsicht (höchstens 1 s alt) |
| Beenden, Plugin antwortet zu spät / anderer Weg | älterer Zustand | zuletzt gesicherter Stand der Aufsicht |
| Rückgängig | ein geholter Zustand war ein eigener (leerer) Schritt; Strg+Z nahm ihn aus dem Modell, das Plugin behielt ihn | kein eigener Schritt; Rückgängig lässt Plugin-Zustände stehen |

Den Zustand einer wiederhergestellten Version setzt OSYNTH direkt im laufenden Plugin (`setState` bzw. `state.load`). Es lädt das Plugin dafür nicht neu, ein offenes Plugin-Fenster bleibt offen. Nur ein Plugin, das gerade lädt oder ausgefallen ist, wird mit dem Zustand neu geladen.

## Commits

- `df4773e` Test von Ende zu Ende (schlug vor der Behebung fehl)
- `8759075` Engine bekommt die gesicherten Zustände beim Öffnen und Export (Hauptursache)
- `ae932fc` Engine setzt Zustände wiederhergestellter Versionen, behält sie beim Neu-Verbinden
- `2967a26` Autosicherung, Wiederherstellen, Export-Dialog, Beenden, Rückgängig; Bedientests
- danach: Export-Test, dieser Bericht

## Tests

Alle offline, ohne Audio-Gerät, nichts hörbar. Plugins: Serum 2 (`~/.vst3/Serum2.vst3`) und Dragonfly Room Reverb (`~/.clap`). Fehlt eins, überspringt der Test sich mit Meldung. Der Parameter wird über den Weg der Makroregler geändert (`Befehl::PluginParameter`), ohne Plugin-Fenster.

Bauen: `export OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party; cargo build -p osynth -p osynth-plugin-worker`

| Befehl | Prüft | Ergebnis |
|---|---|---|
| `cargo test -p osynth --test plugin_zustand` | Serum 2 und Dragonfly: Parameter ändern, sichern, Engine und Sitzung verwerfen, neu öffnen wie beim Start. Parameter hat den neuen Wert (Serum „Main Vol“ 0,5 → 0,1875, Dragonfly „Size“ 0,167 → 0,8125), der zurückgeholte Zustand ist bytegleich mit dem gesicherten. Dazu der WAV-Export mit Serum: mit gesichertem Zustand (Main Vol 0,1) RMS 0,034, mit Init-Zustand 0,186 | 3 ok. Vor der Behebung schlugen beide Neustart-Tests fehl (Plugins auf Standardwert) |
| `cargo test -p osynth --test plugin_zustand_bedienung` | echte App (egui_kittest): Strg+Q, neu starten, Wert da; Absturz nach Autosicherung, neu starten, „Wiederherstellen“ klicken, Wert im laufenden Plugin. Je Serum 2 und Dragonfly | 4 ok. Ohne Holen in der Autosicherung bzw. ohne Setzen beim Wiederherstellen schlagen die Absturz-Tests fehl (gegengeprüft) |
| `cargo test -p osynth-engine --test plugin_zustand` | Prüfstand mit Dragonfly: Neu-Verbinden behält eine ungesicherte Änderung; `PluginZustaendeUebernehmen` setzt den Zustand einer Version im laufenden Plugin (derselbe Prozess), ohne den Befehl bleibt das Plugin in Ruhe; Version ohne Zustand lädt neu im Init-Zustand | 2 ok. Ohne die Behebung beide rot (gegengeprüft) |
| `cargo test -p osynth --lib` | u. a. `sitzung::quelle_liefert_plugin_zustand`, `verlauf::plugin_zustand_kein_schritt`, `plugin_zustaende::fertig_wenn_alle_da` | 113 ok |
| `cargo test -p osynth -p osynth-engine -p osynth-plugin-host -p osynth-plugin-worker` | alles (auch `assert_no_alloc` im Audio-Thread; der Audio-Thread ist nicht geändert) | 288 ok, 0 fehlgeschlagen, 1 ignoriert (schon vorher) |

`cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` ist leer.

## Vertragsänderungen (alle additiv)

- `osynth_engine::Befehl::PluginZustaendeUebernehmen` (neue Variante): nach dem Ersetzen des ganzen Projekts senden, dann gelten beim nächsten `Engine::projekt` die `Plugin::zustand` im laufenden Plugin.
- `Engine::gesicherte_plugin_zustaende()`, `Pruefstand::neu_aufsetzen(abtastrate)`.
- `osynth_plugin_host::Host::gesicherter_zustand(id)` (ohne den Prozess zu fragen), `Host::zustand_setzen(id, bytes)`.
- `Sitzung::autosicherung_faellig()`, für Tests `Sitzung::autosicherung_faellig_machen()`.
- `Verlauf::zustand_uebernehmen(plugin_id, inhalt)`.
- `Start::Vorfuehrung` öffnet einen schon vorhandenen Projektordner, statt abzubrechen (Neustart in Bedientests; die Beispiele löschen den Ordner vorher, für sie ändert sich nichts).
- `SampleQuelle` unverändert. Die Sitzung liefert jetzt eine eigene Quelle, die `zustand` umsetzt.

## Offen, Hinweise

- **VST3-Reihenfolge:** OSYNTH setzt den Zustand nach `setActive(1)`, und der Audio-Thread des Plugin-Prozesses hat dann schon `setProcessing(1)` gerufen. Der erste Block kommt erst danach. Die Spezifikation erlaubt das, und Serum 2 und Dragonfly übernehmen den Zustand so vollständig. Sollte ein Plugin damit Probleme machen, müsste der Zustand schon beim Start des Prozesses mitgegeben werden. Das wäre eine Änderung am Protokoll zwischen Engine und Plugin-Prozess, also nicht jetzt.
- **yabridge-Plugins** (Pro-Q 4, Kontakt …) habe ich nicht eigens getestet, sie nehmen denselben Weg.
- **Änderungen im Plugin-Fenster** konnte ich ohne Fenster nicht testen. Sie landen im selben Zustand, den OSYNTH beim Sichern holt. Bitte von Hand prüfen (unten).
- Ältere Projekte: Wenn du schon mit Strg+S gesichert hattest, liegen die Zustände im Projekt. Nach diesem Fix kommen sie beim Öffnen wieder an, auch rückwirkend.

## Fragen an Steven

- **Rückgängig und Plugins:** Strg+Z nimmt jetzt nie einen Plugin-Zustand zurück (vorher ging das scheinbar, das Plugin blieb aber unverändert). Logic kann einzelne Plugin-Parameter rückgängig machen. Vorschlag: so lassen. Wenn du Plugin-Rückgängig willst, wäre das ein eigenes Issue (Parameter-Änderungen als Schritte).

## Testschritte von Hand (Kopfhörer runter oder leise: Ausgang −30 dB, Kopfhörer-Modus an)

1. OSYNTH bauen und starten (`cargo run -p osynth`, vorher `cargo build -p osynth -p osynth-plugin-worker`).
2. Serum 2 auf eine MIDI-Spur, Fenster öffnen, ein auffälliges Preset wählen (nicht Init). Leise eine Note spielen.
3. **Neustart:** OSYNTH schließen (Fenster-X oder Strg+Q), wieder starten. Serum öffnen: das Preset ist da, nicht Init.
4. **Ohne Strg+S:** Preset wechseln, sofort schließen, neu starten: neues Preset ist da.
5. **Absturz:** Preset wechseln, mindestens 35 s warten (Autosicherung), dann OSYNTH hart beenden (`kill -9 <PID von osynth>`). Neu starten, Frage „Ungesicherte Änderungen … wiederherstellen?“ mit **Wiederherstellen** beantworten: Serum zeigt das zuletzt gewählte Preset (bei offenem Fenster wechselt es sichtbar).
6. **Version wiederherstellen:** Strg+S (Version A), Preset wechseln, Strg+S (Version B). In der Versionsliste A wiederherstellen: Serum springt auf das Preset von A, ohne neu zu laden; das Fenster bleibt offen.
7. **Puffer:** Preset wechseln, ohne zu sichern in den Einstellungen (Strg+,) den Puffer ändern: Serum behält das Preset.
8. **Export:** Preset wechseln, ohne zu sichern Strg+B, exportieren: Die WAV klingt mit dem neuen Preset (leise anhören).
