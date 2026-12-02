# OSYNTH Ausbau – Abschlussbericht (Auftrag 0285)

Stand: **Alle 13 Teilaufgaben (14 Issues inkl. OSY-87 + OSY-60) abgeschlossen**, getestet, auf beiden Monitoren (DP-2 `2259×1271 @ 1.7`, HDMI-A-1 `1920×1080 @ 1.0`) visuell geprüft, mit Auftrag 0284 (`OSY-90` Knistern/Leistung) abgeglichen und auf `main` zusammengeführt.

---

## Kurzfassung – Alle 13 Teilaufgaben

| # | Issue | Thema | Stand | Commit | Bilder (DP-2 / HDMI-A-1) |
|---|---|---|---|---|---|
| 1 | **OSY-91** | Eigener Mixer-Kanal je Drum-Kit-Zeile (Logic Drum Machine Designer) | Fertig (`In Review`) | `380c8cf` | [DP-2](bilder/ausbau/drumkit-mixer-2259x1271@1.7.png) · [HDMI](bilder/ausbau/drumkit-mixer-1920x1080@1.png) |
| 2 | **OSY-31** | Ordner-Spuren (Summen-Stapel & Ordner-Stapel, `Strg+Umschalt+D`) | Fertig (`In Review`) | `0276bb8` | [DP-2](bilder/ausbau/ordner-spuren-2259x1271@1.7.png) · [HDMI](bilder/ausbau/ordner-spuren-1920x1080@1.png) |
| 3 | **OSY-92** | Werkzeug-Kürzel (`T`, `Umschalt+T`, Ziffern `1`–`9`, `Strg+T` = Teilen) | Fertig (`In Review`) | `85946c1` | [DP-2](bilder/ausbau/werkzeugmenue-strg-t-2259x1271@1.7.png) · [HDMI](bilder/ausbau/werkzeugmenue-strg-t-1920x1080@1.png) |
| 4 | **OSY-93** | Übersicht aller Tastenkürzel als Overlay (`F1`, live aus Belegung) | Fertig (`In Review`) | `85946c1` | [DP-2](bilder/ausbau/kuerzel-overlay-2259x1271@1.7.png) · [HDMI](bilder/ausbau/kuerzel-overlay-1920x1080@1.png) |
| 5 | **OSY-48** | Clip-Farben (Kontextmenü, Mehrfachwahl, Audio- & Piano-Roll-Editor) | Fertig (`In Review`) | `3a9cb9d` | [DP-2](bilder/ausbau/clip-farben-2259x1271@1.7.png) · [HDMI](bilder/ausbau/clip-farben-1920x1080@1.png) |
| 6 | **OSY-30** | Kanal-Werkzeug (Phase, Mono, Breite, Gain, Balance, Bass-Mono, DC) | Fertig (`In Review`) | `85f9a4b` | [DP-2](bilder/ausbau/kanal-werkzeug-2259x1271@1.7.png) · [HDMI](bilder/ausbau/kanal-werkzeug-1920x1080@1.png) |
| 7a | **OSY-87** | Messplatz-Vermessung: FabFilter Pro-L 2, Pro-MB, Pro-Q 4 (dynamisch) | Fertig (`In Review`) | `a932110` | [Bericht](messungen/messplatz/osy87-bericht.md) |
| 7b | **OSY-60** | OSYNTH Limiter (5 Stile, True-Peak-Lookahead, 2×/4×/8×, ADAA1, LUFS) | Fertig (`In Review`) | `cfd5fb9` | [Kompakt DP-2](bilder/ausbau/limiter-2259x1271@1.7.png) · [Erweitert DP-2](bilder/ausbau/limiter-erweitert-2259x1271@1.7.png) · [HDMI](bilder/ausbau/limiter-1920x1080@1.png) |
| 8 | **OSY-35** | Export: Stems je Spur/Bus, reines Rust-FLAC (16/24 Bit), MP3, Normalisieren | Fertig (`In Review`) | `ade95f3` | [DP-2](bilder/ausbau/export-stems-2259x1271@1.7.png) · [HDMI](bilder/ausbau/export-stems-1920x1080@1.png) |
| 9 | **OSY-64** | Busse und Master als Spuren im Arrangement (zum Automatisieren) | Fertig (`In Review`) | `b4d9b2b` | [DP-2](bilder/ausbau/bus-master-arrangement-2259x1271@1.7.png) · [HDMI](bilder/ausbau/bus-master-arrangement-1920x1080@1.png) |
| 10 | **OSY-41** | Presets und Geräte-Ketten sichern & laden (eigene + fremde Plugins) | Fertig (`In Review`) | `3a9cb9d` | [DP-2](bilder/ausbau/presets-ketten-2259x1271@1.7.png) · [HDMI](bilder/ausbau/presets-ketten-1920x1080@1.png) |
| 11 | **OSY-32** | Spur einfrieren (Pre-Fader-WAV, Plugins stoppen, Live-Mixer, nur-Instrument) | Fertig (`In Review`) | `b8eaed0` | [DP-2](bilder/ausbau/spur-einfrieren-2259x1271@1.7.png) · [HDMI](bilder/ausbau/spur-einfrieren-1920x1080@1.png) |
| 12 | **OSY-69** | Step-Sequencer: Notenlänge je Zeile, Pan & Tonhöhe je Step, AHDR-Hüllkurve | Fertig (`In Review`) | `e09c6a1` | [DP-2](bilder/ausbau/steps-ausbau-2259x1271@1.7.png) · [HDMI](bilder/ausbau/steps-ausbau-1920x1080@1.png) |
| 13 | **OSY-34** | Instrumente mit mehreren Ausgängen (Multi-Out über gemeinsame Neben-Busse) | Fertig (`In Review`) | `ea24a11` | [DP-2](bilder/ausbau/multi-out-mixer-2259x1271@1.7.png) · [HDMI](bilder/ausbau/multi-out-mixer-1920x1080@1.png) |

---

## Startbefehl

Direkt aus dem Repo starten:
```bash
cd /home/stevenh/projects/daw
OSYNTH_THIRD_PARTY="$PWD/third_party" cargo run --release -p osynth
```

Oder über das gebaute Arch-Paket (`tools/paket-arch.sh`, Paket liegt in `paket/`).

> **Ohren schützen:** Vor dem ersten Abspielen bitte die Lautstärke am Kopfhörer/Interface leise drehen und langsam herantasten. Der Kopfhörer-Deckel (**−12 dB**) und der Ausgangsschutz (**+18 dBFS**, NaN/Inf-Sperre, sanfte Blende) laufen automatisch als letzte Stufe vor dem Ausgang.

---

## Testliste für Steven (alle 13 Bereiche)

1. **Drum-Kit-Zeilen im Mixer (OSY-91):** MIDI-Spur mit Werks-Kit anlegen → im Mixer links unten in der Namensleiste der Drum-Kit-Spur auf das Aufklapp-Dreieck klicken → Kick, Snare, Hat erscheinen als eigene Kanalzüge mit Inserts, Sends und Fader und summieren in den Drum-Kit-Summenkanal (`→ Drums`). Solo auf einer Zeile spielt nur diese Zeile durch die Summe.
2. **Ordner-Spuren (OSY-31):** Mehrere Spuren mit `Strg+Klick` oder `Umschalt+Klick` wählen → `Strg+Umschalt+D` legt standardmäßig einen **Summen-Stapel** an (alle Kinder summieren in den Stapel-Kanal). Über Rechtsklick auf den Stapelkopf lässt er sich in einen **Ordner-Stapel** umwandeln (nur Zusammenklappen + gemeinsames M/S), ein-/ausklappen oder auflösen.
3. **Werkzeug-Kürzel (OSY-92):** Im Arrangement `T` (Klick-Werkzeug) oder `Umschalt+T` (Strg+Klick-Werkzeug) drücken → Ziffern `1`–`9` wählen direkt. `Strg+T` bleibt „Teilen“.
4. **Tastenkürzel-Übersicht (OSY-93):** `F1` (oder Projektmenü → *Tastenkürzel …*) öffnet die 3-Spalten-Übersicht mit Live-Suche. Nach einer Umbelegung in den Einstellungen erscheint das neue Kürzel sofort amber hervorgehoben.
5. **Clip-Farben (OSY-48):** Rechtsklick auf einzelne oder mehrere markierte Clips → 11 Farben oder *Wie Spur*. Ebenso im Kopf von Audio-Editor und Piano-Roll.
6. **Kanal-Werkzeug (OSY-30):** In einem Insert-Slot unter *OSYNTH* das **Kanal-Werkzeug** einfügen → Gain, Balance, Breite (0 % = Mono bis 200 %), Mono-Taster, Bass-Mono (mit Trennfrequenz), Phase L / R und DC-Filter testen.
7. **OSYNTH Limiter (OSY-60, nach Messbericht OSY-87):** Auf dem Master unter *OSYNTH* den **Limiter** öffnen:
   - Kompaktansicht: Großer Verlauf (Wellenform + orange Pegelminderung), großer **Gain**-Regler, Stil-Auswahl (*Transparent / Punchy / Dynamic / Modern / Aggressive*), Ausgangsdeckel, LUFS / True Peak / GR-Anzeige.
   - Klick auf *Erweitert* klappt Lookahead, Attack, Release, Kanal-Kopplung, Überabtastung (Aus / 2× / 4× / 8×), True Peak, 1:1-Hörvergleich und Dither auf.
   - Messplatz-Abgleich (`docs/messungen/messplatz/osy60-limiter/bericht.md`): 0,020 dB RMS-Abweichung gegen FabFilter Pro-L 2 Modern, −180,7 dB THD @ 1 kHz, 62,5 µs/Block CPU.
8. **Export (OSY-35):** `Strg+E` → *Spuren & Busse* wählen, einzelne Kanäle ab-/anwählen, Format *FLAC* (16/24 Bit) oder *MP3* (128–320 kbit/s), Normalisieren (*Aus / Übersteuerung / Spitze*).
9. **Busse & Master im Arrangement (OSY-64):** Im Arrangement über `+` → *Master-Spur anzeigen* oder *Bus „…“ anzeigen* (oder im Mixer per Rechtsklick auf Bus/Master → *Im Arrangement anzeigen*). Mit `A` Automations-Unterspuren öffnen und z. B. einen Master-Fade-Out oder Hall-Return-Automationsverlauf zeichnen.
10. **Presets & Geräte-Ketten (OSY-41):** Im eigenen Gerät *Standard ⌄* → *Preset sichern …*; in der Geräte-Kette rechts über *Ketten ⌄* komplette Ketten inkl. Fremd-Plugin-Zuständen sichern und auf eine andere Spur laden.
11. **Spur einfrieren (OSY-32):** Rechtsklick auf einen Spurkopf → *Spur einfrieren* (Instrument + Effekte) oder *Spur einfrieren (nur Instrument)*. Die Spur zeigt das eisblaue `Eingefroren`-Abzeichen, alle eingefrorenen Plugin-Prozesse werden beendet (0 % Plugin-CPU), Fader/Pan/Sends/M/S/Automation bleiben voll live. Rechtsklick → *Spur auftauen* stellt den Live-Zustand verlustfrei wieder her.
12. **Step-Sequencer & Drum-Kit-Hüllkurve (OSY-69):** Im Step-Sequencer je Zeile die Notenlänge wählen (1/32 bis 1 Takt), im Graphen unter dem Raster auf *Pan* oder *Tonhöhe* schalten und je Step Werte ziehen. Im Drum-Kit je Klang die AHDR-Hüllkurve (Attack, Hold, Decay, Release) testen.
13. **Multi-Out-Instrumente (OSY-34):** Multi-Out-Instrument (z. B. Kontakt Drums) laden → im Mixer rechts in der Namensleiste des Instrument-Zugs auf `+` klicken → `Out 3–4`, `Out 5–6` … entstehen direkt daneben mit eigenen Inserts, Sends, Bus-Ausgang, Pan, Fader, Solo und Sidechain-Abgriff (z. B. Pad-Kompressor von `Kontakt Drums · Out 3–4` ducken). Mit `−` wird der letzte Neben-Ausgang wieder entfernt.

---

## Offene Bedienfragen (zur Entscheidung für Steven)

Alle nicht explizit vorgegebenen UI-Stellen sind sauber getrennt und schnell änderbar:

1. **OSY-60 Limiter-Oberfläche & Name:**
   - *Vorschlag (gebaut):* Name **„OSYNTH Limiter“**; standardmäßig ruhige Kompaktansicht (Verlauf + Gain + Stil + Ausgang + LUFS/TP/GR), Detailparameter (Lookahead, Attack/Release, Kanal-Kopplung, Überabtastung, True Peak, 1:1-Hörvergleich, Dither) hinter *Erweitert*.
   - *Bilder:* [Kompakt DP-2](bilder/ausbau/limiter-2259x1271@1.7.png) · [Erweitert DP-2](bilder/ausbau/limiter-erweitert-2259x1271@1.7.png) · [HDMI](bilder/ausbau/limiter-1920x1080@1.png)
2. **OSY-93 Tastenkürzel-Übersicht (`F1`, 3 Spalten):**
   - *Vorschlag (gebaut):* Standard-Taste `F1` (+ Projektmenü), 3-Spalten-Overlay mit Live-Suche, amber Hervorhebung eigener Belegungen, Direktknopf *Kürzel ändern …*.
   - *Bilder:* [DP-2](bilder/ausbau/kuerzel-overlay-2259x1271@1.7.png) · [HDMI](bilder/ausbau/kuerzel-overlay-1920x1080@1.png)
3. **OSY-92 Ziffern + Logic-Buchstaben im Werkzeugmenü:**
   - *Vorschlag (gebaut):* `1`–`9` direkt, bisherige Logic-Buchstaben zusätzlich aktiv; Anzeige rechts `1 · T` bis `9 · U`.
   - *Bilder:* [DP-2](bilder/ausbau/werkzeugmenue-strg-t-2259x1271@1.7.png) · [HDMI](bilder/ausbau/werkzeugmenue-strg-t-1920x1080@1.png)
4. **OSY-48 Clip-Farben:**
   - *Vorschlag (gebaut):* 11-Farben-Zeile + *Wie Spur* im Clip-Kontextmenü (wirkt auf die ganze Auswahl) + klickbarer Farbpunkt im Audio- und Piano-Roll-Editor.
   - *Bilder:* [DP-2](bilder/ausbau/clip-farben-2259x1271@1.7.png) · [HDMI](bilder/ausbau/clip-farben-1920x1080@1.png)
5. **OSY-41 Presets & Geräte-Ketten:**
   - *Vorschlag (gebaut):* Geräte-Presets im Fensterkopf (*Standard ⌄*) + Gerätekarte; komplette Ketten als *Ketten ⌄* in der Geräte-Tab-Leiste (`$XDG_DATA_HOME/osynth/presets/{geraete,ketten}`).
   - *Bilder:* [DP-2](bilder/ausbau/presets-ketten-2259x1271@1.7.png) · [HDMI](bilder/ausbau/presets-ketten-1920x1080@1.png)
6. **OSY-35 Export-Dialog:**
   - *Vorschlag (gebaut):* Einheitlicher Dialog für Master & Stems mit Kanal-Chips, *Master-Effekte Aus/Mitrechnen*, WAV/FLAC/MP3 und Normalisieren (*Aus / Übersteuerung / Spitze*).
   - *Bilder:* [DP-2](bilder/ausbau/export-stems-2259x1271@1.7.png) · [HDMI](bilder/ausbau/export-stems-1920x1080@1.png)
7. **OSY-32 Spur einfrieren (Platzierung & Optik):**
   - *Vorschlag (gebaut):* Im Spurkopf-Kontextmenü (*Spur einfrieren*, *Spur einfrieren (nur Instrument)*, *Spur auftauen*); eisblaue Kennzeichnung (`#52B8EC`) im Spurkopf (`Eingefroren` / `Eingefr. · Inst.`), auf Clips und im Geräte-Rack (auf Wunsch zusätzlich ein direkter Freeze-Schalter im Spurkopf?).
   - *Bilder:* [DP-2](bilder/ausbau/spur-einfrieren-2259x1271@1.7.png) · [HDMI](bilder/ausbau/spur-einfrieren-1920x1080@1.png)
8. **OSY-34 Multi-Out `+`/`−`-Knöpfe:**
   - *Vorschlag (gebaut):* Kompakte `−` / `+`-Knöpfe rechts in der Namensleiste des Instrument-Kanalzugs im Mixer (wie Logic), plus Kontextmenü-Einträge; obere Farblinie gruppiert Eltern-Spur und Neben-Ausgänge.
   - *Bilder:* [DP-2](bilder/ausbau/multi-out-mixer-2259x1271@1.7.png) · [HDMI](bilder/ausbau/multi-out-mixer-1920x1080@1.png)
9. **OSY-64 Busse & Master im Arrangement:**
   - *Vorschlag (gebaut):* Ein-/Ausblenden sowohl im Arrangement-`+`-Menü als auch im Mixer-Kontextmenü von Bus/Master; im Arrangement unterhalb der Spuren mit `Bus`/`Return`/`Master`-Abzeichen.
   - *Bilder:* [DP-2](bilder/ausbau/bus-master-arrangement-2259x1271@1.7.png) · [HDMI](bilder/ausbau/bus-master-arrangement-1920x1080@1.png)

---

## Messplatz-Berichte, Leistungslauf & Annahmen

- **OSY-87 Fremd-Plugins (yabridge):** [docs/messungen/messplatz/osy87-bericht.md](messungen/messplatz/osy87-bericht.md) — Vermessung von FabFilter Pro-L 2 (8 Stile, Oversampling/True-Peak-Latenzmatrix, DC-Filter, Kennlinien, THD/Aliasing, Sprungantwort, CPU), Pro-MB (Minimum/Dynamic/Linear Phase) und Pro-Q 4 (dynamische Bänder im Vergleich zu `eigen:kanal-eq`). Alle nicht direkt messbaren Innendetails sind dort als **Annahme** gekennzeichnet.
- **OSY-60 OSYNTH Limiter:** [docs/messungen/messplatz/osy60-limiter/bericht.md](messungen/messplatz/osy60-limiter/bericht.md) — Direktabgleich gegen Pro-L 2 über alle 5 Stile, True-Peak-Compliance, Blockgrößen-Invarianz (inkl. Blockgröße 1), NaN/Inf-Selbstheilung und Echtzeit-CPU.
- **OSY-90 Leistungs-Kontrolllauf nach Ausbau (`AGENTS.md` §8):** [docs/messungen/leistung/ausbau-kontrolle-klein-256.json](messungen/leistung/ausbau-kontrolle-klein-256.json) — stiller 20-s-Lauf (`osynth --leistung firstsong_osynth --puffer 256 --sekunden 20 --leistungsprofil`, 6 Spuren, 5 parallele Serum-2-Prozesse mit 32-Kanal-Multi-Out-SHM, 2 eigene Geräte): **0 xruns**, **0 Blöcke über 100 %**, **0 verpasste Plugin-Blöcke** (über 3 751 Blöcke), **0 Seitenfehler** in Engine und Plugin-Prozessen, Block-Höchstwert **70,1 % (3,74 ms)** bei einzelnem längstem Plugin von 3,66 ms (alle 5 Plugin-Prozesse laufen parallel).

---

## Selfbound-Abgleich für Aleister (da `mcp__xlr8__*` hier nicht verfügbar)

Bitte alle folgenden Issues im Team `OSY` (Projekt „Ausbau“) auf **`In Review`** setzen und mit dem jeweiligen Kommentar versehen:

- **OSY-91** → `In Review` · Commit `380c8cf` · Eigener Mixer-Kanal je Drum-Kit-Zeile (Logic DMD): `Klang::kanal`, `DrumKit::aufgeklappt`, `RtKit::rendern_getrennt` (Zero-Alloc), generalisiertes `kern::mischen` für beliebige DAG-Kanten, Logic-DMD-Solo/Mute, PDC über Zeilen, Mixer-Aufklappen mit oberer Klammerlinie und `→ Drums`. Tests (`osynth-engine --test drumkit_mixer` inkl. `assert_no_alloc` + PDC, `osynth --test drumkit_mixer`, `leistung`) + Screenshots DP-2/HDMI-A-1 grün.
- **OSY-31** → `In Review` · Commit `0276bb8` · Ordner-Spuren: `SummenStapel` (Standard) und `OrdnerStapel`, Mehrfachauswahl (`Strg`/`Umschalt+Klick`), `Strg+Umschalt+D`, gemeinsames Stumm/Solo, Summen-Routing + PDC, Übersichtsbalken im Arrangement, Auf-/Einklappen & Auflösen. Tests (`osynth-engine --test ordner_spuren` inkl. `assert_no_alloc`, `osynth --test ordner_spuren`, `leistung`) + Screenshots grün.
- **OSY-92** → `In Review` · Commit `85946c1` · `T` / `Umschalt+T` öffnen Klick- bzw. Strg+Klick-Werkzeugmenü mit Ziffern `1`–`9`; `Strg+T` bleibt Teilen. Tests + Screenshots grün.
- **OSY-93** → `In Review` · Commit `85946c1` · 3-Spalten-Tastenkürzel-Overlay (`F1`) live aus `kuerzel::belegung()`, Live-Suche, Hervorhebung geänderter Kürzel, Sprung in Einstellungen. Tests + Screenshots grün.
- **OSY-48** → `In Review` · Commit `3a9cb9d` · Clip-Farben im Kontextmenü (Mehrfachwahl), Audio-Editor und Piano-Roll mit Undo und Persistenz. Tests + Screenshots grün.
- **OSY-30** → `In Review` · Commit `85f9a4b` · Eigenes Gerät **Kanal-Werkzeug** (`osynth.werkzeug`): Gain, Balance, Breite, Mono, Bass-Mono (Linkwitz-Riley), Phase L/R, DC-Filter, Blockgrößen-Invarianz, Zero-Alloc, kompakte Version-F-UI. Tests + Screenshots grün.
- **OSY-87** → `In Review` · Commit `a932110` · Offline-Vermessung von Pro-L 2, Pro-MB und Pro-Q 4 (dynamische Bänder) am Messplatz (`docs/messungen/messplatz/osy87-bericht.md`).
- **OSY-60** → `In Review` · Commit `cfd5fb9` · Eigenes Gerät **OSYNTH Limiter** (`osynth.limiter`): 5 Stile, True-Peak-Lookahead, 2×/4×/8× elliptische Überabtastung, ADAA1, Kanal-Kopplung, 1:1-Hörvergleich, Dither, LUFS/TP/GR-Verlauf, Kompakt-/Erweitert-UI; Messplatz-Abgleich (`0,020 dB` RMS vs Pro-L 2 Modern, `−180,7 dB` THD, `62,5 µs` CPU). Tests + Screenshots grün.
- **OSY-35** → `In Review` · Commit `ade95f3` · Export von Master und Stems je Spur/Bus (Returns 100 % wet), reines Rust-FLAC (16/24 Bit, bitgenau gegen `symphonia` & `flac -t`), MP3, Normalisieren (Aus / Übersteuerung / Spitze). Tests + Screenshots grün.
- **OSY-64** → `In Review` · Commit `b4d9b2b` · Busse und Master als Spuren im Arrangement (`+`-Menü & Mixer-Kontextmenü), volle Automations-Unterspuren (`A`), Undo/Redo, Persistenz und Export-Parität. Tests + Screenshots grün.
- **OSY-41** → `In Review` · Commit `3a9cb9d` · Atomare JSON-Presets für einzelne Geräte (eigene + fremde Plugins inkl. Base64-Zustand) und komplette Geräte-Ketten. Tests + Screenshots grün.
- **OSY-32** → `In Review` · Commit `b8eaed0` · Spur einfrieren (`mit_effekten` oder nur Instrument): Pre-Fader-32-Bit-WAV im BLAKE3-Objektlager, eingefrorene Plugin-Prozesse gestoppt (0 % CPU), Fader/Pan/Sends/M/S/Automation bleiben live, Live-vs-Freeze-Export-Parität `< 1e-4`, Auftauen verlustfrei, Undo/Redo, Zero-Alloc. Tests (`osynth-engine --test freeze`, `osynth --test freeze`, `leistung`) + Screenshots grün.
- **OSY-69** → `In Review` · Commit `e09c6a1` · Step-Sequencer-Ausbau: Notenlänge je Zeile (`notenlaenge`), pro-Step Pan & Tonhöhe (über Graph & `EV_FLAG_STEP_MOD`), AHDR-Hüllkurve + Note-Off-Gate im Drum-Kit. Tests (`osynth-engine --test steps` 13/13, `osynth --test steps`) + Screenshots grün.
- **OSY-34** → `In Review` · Commit `ea24a11` · Instrumente mit mehreren Ausgängen (CLAP + VST3): gemeinsame Neben-Busse im Shared Memory (32 Kanäle / 16 Stereo-Ausgänge für Instrumente, strikte Host-Mapping-Grenzprüfung `neben_kanal_lesen`), `PluginPlatz::abholen_mit_neben`, `KanalArt::NebenAusgang` mit eigenen Inserts/Sends/Ausgang/Solo/Sidechain/PDC, Logic-`+`/`−` im Mixer, deterministisches Test-Instrument `osynth.test.multiout`. Tests (`osynth-engine --test multi_out` inkl. `assert_no_alloc`, `osynth --test multi_out`, `leistung`) + Screenshots grün.
