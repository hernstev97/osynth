# OSYNTH Ausbau – Zwischenstand (Auftrag 0285)

Stand: Etappe 1 abgeschlossen (6 von 13 Teilaufgaben fertig und auf `main` gemergt; Etappe 2 läuft).

## Kurzfassung

Etappe 1 umfasst alle Teile, die den Audio-Kern und Plugin-Worker nicht tiefgreifend umbauen (parallel zu Auftrag 0284):

| # | Issue | Thema | Stand | Commit |
|---|---|---|---|---|
| 3 | **OSY-92** | Werkzeug-Kürzel (`T`, `Umschalt+T`, Ziffern `1`–`9`, `Strg+T` = Teilen) | Fertig (`In Review`) | `85946c1` |
| 4 | **OSY-93** | Übersicht aller Tastenkürzel als Overlay (live aus änderbarer Belegung) | Fertig (`In Review`) | `85946c1` |
| 5 | **OSY-48** | Clip-Farben (Kontextmenü, Mehrfachwahl, Audio- & Piano-Roll-Editor) | Fertig (`In Review`) | `3a9cb9d` |
| 10 | **OSY-41** | Presets und Geräte-Ketten sichern & laden (eigene + fremde Plugins) | Fertig (`In Review`) | `3a9cb9d` |
| 7a | **OSY-87** | Messplatz-Vermessung: FabFilter Pro-L 2, Pro-MB, Pro-Q 4 (dynamisch) | Fertig (`In Review`) | `a932110` |
| 8 | **OSY-35** | Export: Stems je Spur/Bus, FLAC (eigenes Rust-FLAC), MP3, Normalisieren | Fertig (`In Review`) | `ade95f3` |
| 6 | **OSY-30** | Kanal-Werkzeug (Phase, Mono, Breite, Gain) | In Arbeit | – |
| 7b | **OSY-60** | Eigener Limiter (nach Messbericht OSY-87 & FabFilter-Philosophie) | Offen | – |
| 12 | **OSY-69** | Step-Sequencer: Notenlänge, Pan & Tonhöhe je Step, Drum-Kit-Hüllkurve | Offen | – |
| 1 | **OSY-91** | Eigener Mixer-Kanal je Drum-Kit-Zeile (Logic Drum Machine Designer) | Offen | – |
| 2 | **OSY-31** | Ordner-Spuren (Ordner-Stapel & Summen-Stapel, `Strg+Umschalt+D`) | Offen | – |
| 9 | **OSY-64** | Busse und Master als Spuren im Arrangement | Offen | – |
| 11 | **OSY-32** | Spur einfrieren (Freeze) | Offen | – |
| 13 | **OSY-34** | Instrumente mit mehreren Ausgängen (gemeinsam mit Sidechain-Neben-Bussen) | Offen | – |

---

## Startbefehl (Etappe 1 ausprobieren)

```bash
cd /home/stevenh/projects/daw
OSYNTH_THIRD_PARTY="$PWD/third_party" cargo run --release -p osynth
```

> **Ohren schützen:** Vor dem ersten Abspielen die Lautstärke am Kopfhörer/Interface leise drehen. Der Ausgangsschutz (+18 dBFS) und der Kopfhörer-Deckel (−12 dB) sind aktiv.

## Kurze Testliste für Steven (Etappe 1)

1. **Werkzeug-Kürzel (OSY-92):** Im Arrangement `T` drücken → Ziffer `3` (Schere) wählen. `Umschalt+T` drücken → Ziffer `4` (Kleber) für das Strg+Klick-Werkzeug wählen. `Strg+T` teilt weiterhin Clips am Playhead.
2. **Tastenkürzel-Übersicht (OSY-93):** `F1` (oder Projektmenü → *Tastenkürzel …*) öffnet das 3-Spalten-Overlay. Suchfeld testen, über *Kürzel ändern …* ein Kürzel umbelegen und mit `F1` prüfen, dass die Änderung sofort gelb hervorgehoben erscheint.
3. **Clip-Farben (OSY-48):** Rechtsklick auf einen (oder mehrere markierte) Clips → Farbpalette oder *Wie Spur*. Im Audio-Editor oder der Piano-Roll oben links auf den Farbpunkt klicken. `Strg+Z` macht es rückgängig, Speichern & Neustart erhält die Farbe.
4. **Presets & Geräte-Ketten (OSY-41):** Im eigenen Gerät (Kanal-EQ / Kompressor) im Fensterkopf auf *Standard ⌄* → *Preset sichern …*, Werte ändern, wieder laden. Im Tab *Geräte* über *Ketten ⌄* die komplette Geräte-Kette einer Spur sichern und auf eine andere Spur laden.
5. **Export (OSY-35):** `Strg+E` (oder Projektmenü → *Exportieren …*) → Quelle *Spuren & Busse*, einzelne Kanäle ab-/anwählen, Format *FLAC* (24 Bit) oder *MP3* (320 kbit/s), Normalisieren *Spitze* (−1,0 dB) testen. Mit leiser Lautstärke prüfen, dass die Summe der Stems dem Master entspricht.
6. **Messbericht (OSY-87):** [docs/messungen/messplatz/osy87-bericht.md](messungen/messplatz/osy87-bericht.md) – vollständige Vermessung von Pro-L 2, Pro-MB und Pro-Q 4 inkl. Entwurfsplan für unseren Limiter (OSY-60).

---

## Offene Bedienfragen (zur Entscheidung für Steven)

Alle nicht fest vorgegebenen Bedienstellen sind sauber getrennt und in Minuten anpassbar:

1. **OSY-93 Tastenkürzel-Übersicht (`F1`, 3 Spalten):**
   - *Vorschlag (gebaut):* Standard-Taste `F1` (und im Projektmenü), flaches 3-Spalten-Overlay mit Live-Suche, amber Hervorhebung bei eigenen Belegungen, Sprungknopf *Kürzel ändern …* in die Einstellungen.
   - *Bilder:* [DP-2 @ 1.7](bilder/ausbau/kuerzel-overlay-2259x1271@1.7.png) · [HDMI-A-1 @ 1.0](bilder/ausbau/kuerzel-overlay-1920x1080@1.png)
2. **OSY-92 Ziffern + Logic-Buchstaben im Werkzeugmenü:**
   - *Vorschlag (gebaut):* `1`–`9` wählen direkt, bisherige Logic-Buchstaben bleiben zusätzlich aktiv; rechts steht `1 · T` bis `9 · U`.
   - *Bilder:* [DP-2 @ 1.7](bilder/ausbau/werkzeugmenue-strg-t-2259x1271@1.7.png) · [HDMI-A-1 @ 1.0](bilder/ausbau/werkzeugmenue-strg-t-1920x1080@1.png)
3. **OSY-48 Clip-Farben:**
   - *Vorschlag (gebaut):* Farbzeile (11 Töne + *Wie Spur*) direkt im Clip-Kontextmenü (wirkt auf die ganze Auswahl) sowie als klickbarer Farbpunkt im Kopf von Audio-Editor und Piano-Roll.
   - *Bilder:* [DP-2 @ 1.7](bilder/ausbau/clip-farben-2259x1271@1.7.png) · [HDMI-A-1 @ 1.0](bilder/ausbau/clip-farben-1920x1080@1.png)
4. **OSY-41 Presets & Geräte-Ketten:**
   - *Vorschlag (gebaut):* Geräte-Presets im Fensterkopf eigener Geräte (*Standard ⌄*) sowie als Zeile/Kontextmenü in der Geräte-Kette; komplette Ketten als *Ketten ⌄* rechts in der Geräte-Tab-Leiste (Speicherort `$XDG_DATA_HOME/osynth/presets/{geraete,ketten}`).
   - *Bilder:* [DP-2 @ 1.7](bilder/ausbau/presets-ketten-2259x1271@1.7.png) · [HDMI-A-1 @ 1.0](bilder/ausbau/presets-ketten-1920x1080@1.png)
5. **OSY-35 Export-Dialog:**
   - *Vorschlag (gebaut):* Einheitlicher Dialog *Exportieren* für Master und Stems (Quelle *Master / Spuren / Busse / Spuren & Busse*, Kanal-Chips, *Master-Effekte Aus/Mitrechnen*, Format *WAV / FLAC / MP3*, Normalisieren *Aus / Übersteuerung / Spitze* mit Zielpegel −0,1 / −1,0 / −3,0 dB).
   - *Bilder:* [DP-2 @ 1.7](bilder/ausbau/export-stems-2259x1271@1.7.png) · [HDMI-A-1 @ 1.0](bilder/ausbau/export-stems-1920x1080@1.png)

---

## Belege (Etappe 1)

- `cargo test -p osynth --test kuerzel_ausbau --test werkzeuge --test einstellungen` → grün (25/25)
- `cargo test -p osynth --test farben_und_presets --test eigen_eq --test eigen_kompressor_app` → grün (8/8)
- `cargo test -p osynth-engine --lib export_kodierer` + `--test export_stems` → grün (4/4; FLAC mit `symphonia` und `/usr/bin/flac -t` bitgenau geprüft, Stem-Summenparität `< 1e-5`)
- `cargo test -p osynth --test export_ausbau --test export_varispeed --test beenden` → grün (6/6)
- `cargo tree -p osynth -e normal | grep -iE "x11|xcb|xlib"` → leer (strikt Wayland-only)
- Messplatz-Ergebnisse OSY-87: `docs/messungen/messplatz/osy87-bericht.md` + `docs/messungen/messplatz/osy87/zusammenfassung.json`

## Selfbound-Abgleich für Aleister (da `mcp__xlr8__*` hier nicht verfügbar)

- **OSY-92** → `In Review` · Commit `85946c1` · T / Umschalt+T öffnen Klick- bzw. Strg+Klick-Werkzeugmenü mit Ziffern 1–9; Strg+T bleibt Teilen. Tests + Screenshots DP-2/HDMI-A-1 grün.
- **OSY-93** → `In Review` · Commit `85946c1` · 3-Spalten-Tastenkürzel-Overlay (`F1`) live aus `kuerzel::belegung()`, Live-Suche, Änderungs-Markierung, Sprung in Einstellungen. Tests + Screenshots grün.
- **OSY-48** → `In Review` · Commit `3a9cb9d` · Clip-Farben im Kontextmenü (Mehrfachwahl), Audio-Editor und Piano-Roll mit Undo und Persistenz. Tests + Screenshots grün.
- **OSY-41** → `In Review` · Commit `3a9cb9d` · Atomare JSON-Presets für einzelne Geräte (eigene + fremde Plugins inkl. Base64-Zustand) und komplette Geräte-Ketten. Tests + Screenshots grün.
- **OSY-87** → `In Review` · Commit `a932110` · Offline-Vermessung von Pro-L 2 (8 Stile, Oversampling/TP-Latenzmatrix, DC-Filter, Kennlinien, THD/Aliasing, Sprungantwort, CPU), Pro-MB (Min/Dyn/Lin Phase) und Pro-Q 4 (dynamische Bänder + Vergleich gegen `eigen:kanal-eq`).
- **OSY-35** → `In Review` · Commit `ade95f3` · Export von Master und Stems je Spur/Bus (inkl. Return-Busse 100 % wet), reines Rust-FLAC (16/24 Bit, bitgenau geprüft), MP3 (`lame`/`ffmpeg`), Normalisieren (Aus / Übersteuerung / Spitze). Tests + Screenshots grün.
