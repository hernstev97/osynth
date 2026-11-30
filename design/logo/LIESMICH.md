# OSYNTH-Logo

- `osynth-logo-vorlage.png`: Stevens Vorlage (512 × 512).
- `osynth.svg`: Nachbau nach Auftrag 0274 (Aleister, 30.11.): 512er Raster, Mitte 256/256, Ring schwarz außen r 194, innen r 101,5, Innenfläche weiß, außen transparent. Gleich wie `packaging/arch/osynth.svg` (App-Symbol).
- Unterschiede zur Vorlage: Die Vorlage hat hinter dem Ring eine weiße, deckende Kreisfläche bis r ≈ 256 (nur die Ecken sind transparent), und ihre Mitte liegt bei 256,7/256,7 statt 256/256. Die Radien stimmen (gemessen 193,8 und 101,8).
- `osynth-logo-vergleich-dunkel.png`: beide Fassungen auf dunklen Flächen. Auf Klassy-Titelleiste, schwarzem Panel und Breeze Dark verschwindet der schwarze Ring fast; sichtbar bleibt der weiße Innenpunkt. Die Fassung mit weißer Scheibe ist nur ein Bild, nicht eingebaut (Entscheidung bei Steven).
- `titelleiste-HDMI-A-1.png`, `panel-HDMI-A-1.png`: echte Bildschirmfotos mit laufendem OSYNTH. Die Plasma-Leisten haben keine Fensterliste (Orbiter-Widgets), das Symbol erscheint dort nicht; zu sehen ist es im Menüknopf der Fensterdekoration.
- `tools/symbol-einrichten.sh`: legt `~/.local/share/applications/osynth.desktop` (Exec auf `target/release/osynth`) und das Symbol unter `~/.local/share/icons/hicolor/scalable/apps/` an.
