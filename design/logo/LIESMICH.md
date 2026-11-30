# OSYNTH-Logo

- `osynth-logo-vorlage.png`: Stevens Vorlage (512 × 512). Sie gilt genau so.
- `osynth.svg`: Nachbau der Vorlage, gleich wie `packaging/arch/osynth.svg` (App-Symbol):
  weißes Quadrat 512 × 512 mit abgerundeten Ecken (Eckradius 114,5, aus der Vorlage
  vermessen, Kreisbogen passt mit Fehler 0,59), darauf der schwarze Ring um 256/256
  (außen r 194, innen r 101,5), Innenfläche weiß. Außerhalb der Ecken transparent.
  Gegen die Vorlage gerendert: mittlere Abweichung 1,2 von 255, nur an Kanten. Die Vorlage
  liegt mit dem Ring etwa 0,7 Pixel neben der Mitte (256,7/256,7), der Nachbau genau auf 256/256.
- `osynth-logo-vergleich-dunkel.png`: das Logo in 16 bis 96 Pixeln auf Titelleiste, Panel,
  Breeze Dark und hellem Grund.
- `titelleiste-osynth.png`: echtes Bild der Fenster-Titelleiste (Klassy) mit laufendem OSYNTH.
- `panel-HDMI-A-1.png`: Stevens Plasma-Leiste mit laufendem OSYNTH. Sie hat keine Fensterliste
  (Orbiter-Widgets), dort erscheint kein Symbol.
- Symbolname ist `osynth-logo` (Paket und `tools/symbol-einrichten.sh`). KWin hält einmal
  geladene Symbole für die Laufzeit fest; unter dem alten Namen `osynth` blieb die erste
  Fassung bis zum nächsten Anmelden stehen.
- Das Logo ist nicht in der Oberfläche von OSYNTH (Entscheidung bei Steven).
