# UI-Feinschliff: Arbeitsanweisung für die Bereichspakete (Auftrag 0286)

Gilt für jedes Paket. Die Besonderheiten deines Pakets stehen in deinem Auftrag.

## Worum es geht

Steven, wörtlich: „einmal die komplette UI nach unstimmigkeiten und unprofessionellem design oder
allgemeinen verbesserungsmöglichkeiten durchsucht und in einem branch die vorschläge ausarbeitet.
der spirit der ui soll bleiben, spricht Logic Pro nähe, aber es soll nochmal deutlich glatter
gezogen werden, hübscher gemacht werden und einfach attraktiver und smarter gestaltet sein. also
platzsparend, schick, ohne wackelnde elemente, gleichmäßige abstände, durchdachte systeme.“

Du bekommst einen Bereich der Oberfläche. Du siehst ihn in allen Zuständen durch, stellst ihn auf
das Designsystem um und behebst, was du findest. Ergebnis ist ein Branch mit Commits, Bildern
vorher/nachher und einem Befundbericht. Der Leiter führt die Pakete zusammen.

## Was bleibt

- Der Geist: flach, Logic-nah, Version F (`design/ui-vorschlaege/f-flach.html`), Inter mit gleich
  breiten Ziffern, echtes Minuszeichen, deutsches Komma.
- **Bedienung entscheidet Steven.** Wo eine Funktion sitzt und wie sie sich bedient, änderst du
  nicht. Optik, Abstände, Größen, Farben und Zustände darfst du frei verbessern. Willst du ein
  Bedienelement verschieben, zusammenlegen, umbenennen oder weglassen, ist das ein **Vorschlag**
  (siehe unten), kein Umbau.
- Die offenen Bedienfragen in `docs/ausbau-zwischenstand.md` beantwortest du nicht. Arbeite nicht
  gegen sie.
- Der Kompressor (`eigen/kompressor.rs`, `eigen/rack.rs`) bleibt im Rack-Stil, wie er ist.
- `AGENTS.md` gilt vollständig: Sichtbereichs-Culling in Arrangement und Mixer bleibt, die
  CPU-Anzeige fordert kein Neuzeichnen an, nichts im Audio-Thread anfassen, Wayland-only, keine
  neuen Abhängigkeiten.

## Das Designsystem (`crates/osynth/src/theme.rs`)

Lies den Kopf von `theme.rs` und den Abschnitt „Designsystem“. Kurz:

| Was | Stufen |
|---|---|
| Abstände | `theme::abstand::{XXS 2, XS 4, S 6, M 8, L 12, XL 16, XXL 24, XXXL 32}` |
| Höhen von Bedienelementen | `H_XS 18`, `H_S 22`, `H_M 26`, `H_L 32` |
| Schriftgrößen | `FS_MIKRO 9`, `FS_KLEIN 10`, `FS_NEBEN 11`, `FS_TEXT 12`, `FS_BASIS 13`, `FS_TITEL 15`, `FS_ANZEIGE 18`, `FS_ZAHL 23`, `FS_LOGO 30` |
| Eckenradien | 0, `RADIUS_S 2` (Marken, Noten, Steps, Pegel, Clips), `RADIUS_M 4` (jedes Bedienelement), `RADIUS_L 6` (Panels, Menüs, Dialoge, Fenster); Kreise und Pillen `h / 2` |
| Symbolgrößen | `ICON_S 12`, `ICON_M 14`, `ICON_L 16` |
| Linien | `theme::linie(ppp)` = 1 Gerätepixel, `theme::linie_stark(ppp)` = 2; `theme::strich(ppp, farbe)`, `malen::hstrich`/`vstrich`, `malen::rahmen` |
| Zustände | `theme::Zustand::von(&resp).an(..).aus(..)` und `theme::knopf_farben(Knopf::{Normal, Still, Akzent}, z)`; farbige Flächen `theme::farbe_im_zustand(c, z)` |
| Farben | Rollen in `theme.rs` (`APP`, `PANEL`, `HEAD`, `WELL`, `CTL` …, `T_HI` … `T_AUS`, `AKZENT`, `EIS`, `SCHLEIER` …); rechnen mit `theme::schattieren`, `theme::mischen`, `theme::deckend` |

Gemeinsame Bausteine, die schon umgestellt sind und die du benutzt statt eigener Zeichnung:

- `malen::grp` (Knopfgruppe, drei Arten), `malen::knopf` / `malen::knopf_art` (Knopf mit Text),
  `malen::kreuz_knopf`, `widgets::schalter` (M/S/R/I), `widgets::auswahlfeld`.
- Menüs: `malen::menue_rahmen()`, `menue_eintrag`, `menue_titel`, `menue_trenner`. **Ein** Menüstil:
  Wo noch `resp.context_menu(|ui| { ui.button(..) })` oder `Popup::menu` ohne `menue_rahmen` steht,
  stelle auf diese Bausteine um (gleiches Verhalten, gleiche Texte, gleiche Reihenfolge).
- Dialoge: `malen::dialog_rahmen()`, `malen::dialog_kopf(ui, titel, schliessen)`,
  Abdunklung `theme::SCHLEIER`, Abschnittstitel `malen::abschnittstitel`.

Regeln:

1. In deinen Dateien steht danach keine lose Schriftgröße, kein loser Radius, keine lose Farbe und
   kein `Stroke::new(1.0, …)` mehr. Der Test `crates/osynth/tests/designsystem.rs` prüft das.
   Während der Arbeit: `DESIGNSYSTEM_NUR="datei1.rs datei2.rs" cargo test -p osynth --test designsystem`.
   Am Ende streichst du deine Dateien aus `crates/osynth/tests/designsystem_offen.txt` (nur die
   Zeilen deines Pakets, die Überschrift `# Paket …` bleibt stehen) und der Test ist ohne
   `DESIGNSYSTEM_NUR` grün.
2. Halbe Schriftgrößen gehen auf die nächste Stufe, die an der Stelle besser aussieht und in der
   der Text Platz hat (10,5 → 10 oder 11; 11,5 → 11 oder 12; 12,5 → 12 oder 13). Gleiche Art von
   Text bekommt überall dieselbe Stufe (alle Werte an Reglern, alle Achsenzahlen, alle
   Abschnittstitel …).
3. Eine neue Farbe ist eine neue **Rolle** in `theme.rs`, in dem Block deines Pakets
   (`// --- Rollen: … (Paket X) ---`). Erst prüfen, ob es die Rolle schon gibt. Der Name sagt,
   wofür die Farbe steht, nicht wie sie aussieht.
4. `// ds:ok <Grund>` am Zeilenende nimmt eine Zeile vom Test aus. Nur für echte Einzelfälle
   (z. B. Rasterlinie, die immer 1 Gerätepixel sein muss), nie um Arbeit zu sparen.
5. Abstände und Maße: Zahlen aus der Abstandsreihe, als `theme::abstand::…` oder als benannte
   Konstante der Datei, die sich daraus ergibt. Geometrie, die aus F stammt und stimmt (Breite
   eines Kanalzugs, Höhe einer Spur), bleibt. Der Test prüft Abstände nicht, du und der Bericht
   schon.
6. Gemeinsame Dateien (`theme.rs` außerhalb deines Blocks, `widgets.rs`, `malen.rs`, `app.rs`
   außer Paket K2, `examples/ansicht.rs`): nur kleine, klar abgegrenzte Änderungen (neue Funktion,
   neuer Parameter, neue Szene). Nichts umformatieren, nichts verschieben. Jede solche Änderung
   steht in deinem Bericht, damit das Zusammenführen glatt geht.
7. Kein `cargo fmt` über ganze Dateien (das Repo ist nicht einheitlich formatiert, ein Lauf macht
   riesige Diffs und Konflikte).

## Wonach du suchst

- Ungleiche Abstände und Größen: gleiche Dinge, die verschieden groß sind oder verschieden weit
  auseinander stehen; Ränder links ≠ rechts, oben ≠ unten.
- **Wackeln:** Elemente, die sich bewegen oder ihre Größe ändern, wenn die Maus darüber fährt,
  wenn eine Zahl wechselt (z. B. `9` → `10`, `−3,2` → `−12,0`, `−∞`) oder wenn ein Zustand
  wechselt (an/aus, gewählt, Aufnahme). Zahlenfelder bekommen eine feste Breite für den breitesten
  Wert; Text daneben darf nicht mitwandern.
- Uneinheitliche Schriftgrößen, Farben, Ecken, Linien, Symbole.
- Zustände: Jedes Bedienelement hat „Maus darüber“, „gedrückt“, „an“ und „aus“, und sie sehen
  überall gleich aus (nach `knopf_farben`). „Maus darüber“ und „an“ dürfen nicht gleich aussehen.
- Verschenkter Platz und zu enge Stellen.
- Abgeschnittene oder überlappende Texte (beide Monitore, lange Namen).
- Unklare Beschriftungen, uneinheitliche Schreibweise (Groß/Klein, „…“, Einheiten).
- Fehlende Ausrichtung am Pixelraster: unscharfe Linien und Kanten auf DP-2 (Skalierung 1,7).
  Flächenkanten mit `malen::px_rect`, Linien mit `malen::hstrich`/`vstrich`/`rahmen`.
- Stellen, die zusammengestückelt wirken: drei Arten, dasselbe zu zeichnen; eine Leiste, deren
  Elemente nicht auf einer Grundlinie sitzen; Beschriftungen mal links, mal über dem Feld.

Sieh jede Ansicht deines Bereichs auf **beiden** Größen an: DP-2 (2259 × 1271 Punkte, Skalierung
1,7) und HDMI-A-1 (1920 × 1080, Skalierung 1,0). Schau in die Bilder hinein (Ausschnitte in voller
Auflösung), nicht nur auf das verkleinerte Ganze.

## Arbeitsweise

### Einrichten

```bash
LEITER=/home/stevenh/.t3/worktrees/daw/feat-ui-feinschliff-202-5c912e92c890f2ee
git switch -c feat/ui-feinschliff-<paket>          # eigener Branch in deinem Worktree
mkdir -p target && cp -a --reflink=always $LEITER/target/release target/release \
  && cp -a --reflink=always $LEITER/target/debug target/debug   # Build-Cache, kostet keinen Platz
export OSYNTH_THIRD_PARTY=/home/stevenh/projects/daw/third_party
cargo build --release -p osynth -p osynth-plugin-worker -p osynth-testplugin \
  --example ansicht --example eq_bild --example komp_bild
```

Immer `-p osynth …`, nie den ganzen Workspace bauen.

### Bilder (ohne Fenster, ohne Ton)

- `tools/ui_bilder.sh <zielordner> <szene> …` rendert Szenen des Beispiels `ansicht` in beiden
  Monitorgrößen über egui_kittest, ohne Fenster. Präfix `eq:` nimmt `eq_bild`, `komp:` nimmt
  `komp_bild`, `demo:` setzt `OSYNTH_BILD_DEMO=1`. Die Szenenliste steht im Kopf von
  `crates/osynth/examples/ansicht.rs`.
- Bilder vom Stand vor dem Feinschliff (main `692c3d0`) liegen fertig in
  `$LEITER/target/ui-vorher/` (70 Szenen × 2 Größen). Fehlt dir eine Szene, lege sie in
  `ansicht.rs` an und rendere dein Vorher-Bild, **bevor** du die Stelle änderst.
- `tools/ui_vergleich.py vorher.png nachher.png x y b h ziel.png --ppp 1.7 --titel "…"` setzt
  denselben Ausschnitt nebeneinander (x, y, b, h in Punkten). Jeder Befund bekommt so ein Bild auf
  DP-2 (`--ppp 1.7`) und auf HDMI-A-1 (`--ppp 1`).
- Bilder des Berichts nach `docs/bilder/ui-feinschliff/<paket>/`. Ausschnitte statt ganzer
  Bildschirme; dazu höchstens sechs Gesamtansichten „nachher“ je Monitor. Zusammen unter 25 MB.
- **Starte nie das echte Programm** (`target/release/osynth`, `tools/ui_shots.sh`, `--demo`):
  kein Fenster auf Stevens Bildschirm, kein Audio-Client. Steven schläft, der Rechner läuft.
  Nichts hörbar abspielen. Stevens installiertes OSYNTH (`/usr/bin/osynth`) nicht anfassen.
- Im Bild dürfen keine echten Projektnamen aus Stevens „Zuletzt“-Liste stehen
  (`tools/ui_bilder.sh` setzt dafür eigene `XDG_*`-Ordner; rufst du `ansicht` von Hand auf, setze
  `XDG_CONFIG_HOME` und `XDG_DATA_HOME` selbst).

### Vorschläge, die die Bedienung ändern würden

Baust du nicht ein. Zwei Wege zum Bild, wähle den passenden:

1. Die Variante steht sauber getrennt im Code und ist **aus**. Schalter:
   `crate::theme::vorschlag("<paket>-<name>")` (liest `OSYNTH_VORSCHLAG`, eine Liste mit Kommas).
   Dazu eine Szene im Beispiel `ansicht`, die sie einschaltet. Steven kann sie dann auch im
   laufenden Programm ansehen: `OSYNTH_VORSCHLAG=<paket>-<name> target/release/osynth`.
   Nur, wenn die Variante klein ist und nichts am Modell, an Dateien oder an der Engine ändert.
2. Ein beschriftetes Bild (PIL auf dem echten Bildschirmbild) oder ein kleiner HTML-Entwurf als
   PNG.

Jeder Vorschlag im Bericht: was heute ist, was du vorschlägst, warum, Bild, und wie man es
einschaltet oder was der Umbau kosten würde.

### Tests

- Vor dem Abschluss: `OSYNTH_DEMO_ORDNER=$(mktemp -d) DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent/x cargo test -p osynth`
  ist grün (etwa 10 Minuten). Mehrere Pakete testen zur selben Zeit: Scheitert ein Test, der mit
  deiner Änderung nichts zu tun haben kann, lass ihn einzeln noch einmal laufen, bevor du etwas
  folgerst. Tests anpassen nur, wenn sie ein Maß prüfen, das du bewusst geändert hast; dann steht
  das im Bericht. Kein Test wird gelöscht oder auf `#[ignore]` gesetzt.
- Wo sinnvoll ein Bedientest (egui_kittest, Vorbilder in `crates/osynth/tests/`, Sandkasten aus
  `tests/pruefhilfe/mod.rs` für Tests, die klicken): z. B. „das Feld daneben bleibt an seinem
  Platz, wenn der Wert von −3,2 auf −∞ wechselt“, „der Knopf ändert beim Überfahren nicht seine
  Größe“, „Menü X hat denselben Rahmen wie Menü Y“. Ein Test für eine behobene Stelle scheitert
  vor deiner Änderung und ist danach grün.
- `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` bleibt leer (du änderst keine
  Abhängigkeiten).

### Commits

Kleine Commits im Stil des Repos (`fix(osynth): …`, `feat(osynth): …`, `docs: …`, deutsch).
Jede Commit-Nachricht endet mit der Zeile
`Co-Authored-By: Claude Fable 5.2 <noreply@anthropic.com>`.
Nichts pushen, nichts nach `main` oder in den Branch des Leiters zusammenführen, keine
Systempakete, nichts außerhalb deines Worktrees ändern oder löschen. Keine Rückfragen an Steven:
Offenes kommt als Frage mit Vorschlag und Bild in den Bericht.

### Bericht

`docs/ui-feinschliff/<paket>.md`, in dieser Gliederung:

1. **Kurzfassung** (drei bis sechs Sätze: was war das Hauptproblem, was ist jetzt anders).
2. **Befunde**: Tabelle oder Liste, je Befund: Nummer (`<Paket>-01` …), Stelle, was nicht
   stimmte, was du geändert hast, Bild DP-2, Bild HDMI-A-1 (Vergleichsbilder vorher/nachher).
3. **Vorschläge, die die Bedienung ändern würden** (mit Bild, nicht eingebaut bzw. aus).
4. **Geänderte gemeinsame Dateien** (Datei, was, warum).
5. **Tests** (neue Tests, angepasste Tests mit Grund, Ergebnis des ganzen Laufs).
6. **Nicht geschafft / offen**.

Schreibe schlicht und genau, in ganzen Sätzen, ohne Werbesprache.

### Abschluss

Deine letzte Nachricht nennt: Branch, letzten Commit, Zahl der Befunde, die Vorschläge in einer
Zeile je Vorschlag, geänderte gemeinsame Dateien, Testergebnis, und was offen blieb.
