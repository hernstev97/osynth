# Splice-Import: Probelauf (ohne Schreiben in die Bibliothek)

Dieser Bericht ist das Ergebnis des reinen Lese-Probelaufs über Stevens Splice-Sammlung.
**In `~/Musik/OSYNTH/Bibliothek/` wurde noch nichts geschrieben**, und der Splice-Ordner blieb vollständig unverändert.

## Überblick

- **Quelle (nur gelesen):** `/home/stevenh/.wine-splice/drive_c/users/steamuser/Documents/Splice/Samples/packs`
- **Dateien gesamt:** **5127** (7.98 GB) aus **1158** Packs
- **Aufteilung:** **3550** One-Shots / FX / Vocals · **1577** echte Loops
- **Erkannte Metadaten:** BPM bei **1745** Dateien (34.0 %), Tonart bei **1774** Dateien (34.6 %)
- **Sicherheit der Einordnung:** sicher **4953** (96.6 %) · mittel **170** (3.3 %) · unsicher **4** (0.1 %)
- **Laufzeit der Vollanalyse (inkl. Klanganalyse aller 5127 Dateien):** 10.7 s

## 1. Vorgeschlagene Ordnerstruktur

Alle zehn vorhandenen Hauptordner der OSYNTH-Bibliothek (`Kicks`, `Snares und Claps`, `Hi-Hats und Becken`, `Percussion`, `Bass`, `Synths`, `Loops`, `FX`, `Vocals`, `Ablage`) bleiben erhalten. Wo ein Ordner sonst Hunderte gemischter Klänge enthielte, gibt es genau **eine** flache Unterebene (maximal 2 Ebenen tief). **One-Shots und Loops sind strikt getrennt** (alle Loops unter `Loops/`, alle One-Shots/FX/Vocals in den jeweiligen Fachordnern). `Ablage` bleibt frei für eigene manuelle Importe.

```text
Bibliothek/
  Samples/
    Kicks/                         ← Kick One-Shots
    Snares und Claps/
      Snares/                      ← Snares & Rimshots
      Claps und Snaps/             ← Claps & Finger Snaps
    Hi-Hats und Becken/
      Hi-Hats/                     ← Closed & Open Hi-Hats
      Becken/                      ← Crashes, Rides, Cymbals
    Percussion/                    ← Toms, Cowbells, Shakers, Congas, Bongos, Perc
    Bass/
      808/                         ← 808 One-Shots
      One-Shots/                   ← Synth-/Sub-/Reese-/Glitch-Bass One-Shots
    Synths/
      One-Shots/                   ← Synth Shots, Chords, Stabs, Plucks, Leads
      Keys/                        ← Piano, Rhodes, Organ, Wurlitzer, Bells, Mallets
      Gitarren/                    ← Gitarren- & Saiten-One-Shots
      Pads/                        ← Pads & lange tonale Flächen
    Loops/
      Drums/                       ← Volle Drum-Loops, Breaks, Beats
      Top und Perc/                ← Top-Loops, Hi-Hat-, Shaker- & Percussion-Loops
      Bass/                        ← Bass- & 808-Loops
      Synths und Keys/             ← Synth-, Melodie-, Chord-, Arp- & Keys-Loops
      Gitarren/                    ← Gitarren-Loops
      Vocals/                      ← Vocal-Loops & gesungene Hooks im Takt
      Sonstige/                    ← Gemischte Construction-Kit- & Texture-Loops
    FX/
      Risers und Impacts/          ← Risers, Sweeps, Uplifters, Downers, Impacts, Drops
      Atmos und Drones/            ← Atmos, Drones, Ambience, Textures, Soundscapes
      Geräusche und Foley/         ← Foley, Horror, Küche, Sprays, Tiere, UI/Game, Crowds
      Glitch und Sonstige/         ← Glitch, Laser, Zap, Scratch, Vinyl, Tape, Reverse
    Vocals/
      Phrasen und Hooks/           ← Vocal-Phrasen, Hooks, Spoken, Acapella-Teile
      One-Shots und Chops/         ← Vocal One-Shots, Chops, Adlibs, Shouts, Kawaii Voice
      Beatbox/                     ← Human-Beatbox-Samples & Kits
    Ablage/                        ← bleibt unverändert (Stevens bestehende Dateien)
  Schlagworte.json                 ← BPM, Tonart, Pack, Art & Schlagworte für die Suche
  Splice-Import.json               ← Merker bereits importierter Splice-Dateien (inkrementell)
```

## 2. Anzahl je Ordner

| Zielordner | Anzahl | Anteil | Loops | Sicher | Mittel | Unsicher |
|---|---:|---:|---:|---:|---:|---:|
| `Kicks` | 384 | 7.5 % | 0 | 384 | 0 | 0 |
| `Snares und Claps/Snares` | 377 | 7.4 % | 0 | 377 | 0 | 0 |
| `Snares und Claps/Claps und Snaps` | 187 | 3.6 % | 0 | 187 | 0 | 0 |
| `Hi-Hats und Becken/Hi-Hats` | 282 | 5.5 % | 0 | 281 | 1 | 0 |
| `Hi-Hats und Becken/Becken` | 64 | 1.2 % | 0 | 62 | 2 | 0 |
| `Percussion` | 330 | 6.4 % | 0 | 296 | 34 | 0 |
| `Bass/808` | 124 | 2.4 % | 0 | 124 | 0 | 0 |
| `Bass/One-Shots` | 193 | 3.8 % | 0 | 193 | 0 | 0 |
| `Synths/One-Shots` | 157 | 3.1 % | 0 | 156 | 0 | 1 |
| `Synths/Keys` | 48 | 0.9 % | 0 | 33 | 15 | 0 |
| `Synths/Gitarren` | 12 | 0.2 % | 0 | 12 | 0 | 0 |
| `Synths/Pads` | 102 | 2.0 % | 0 | 43 | 59 | 0 |
| `Loops/Drums` | 342 | 6.7 % | 342 | 334 | 8 | 0 |
| `Loops/Top und Perc` | 323 | 6.3 % | 323 | 321 | 2 | 0 |
| `Loops/Bass` | 132 | 2.6 % | 132 | 122 | 10 | 0 |
| `Loops/Synths und Keys` | 340 | 6.6 % | 340 | 320 | 20 | 0 |
| `Loops/Gitarren` | 79 | 1.5 % | 79 | 79 | 0 | 0 |
| `Loops/Vocals` | 309 | 6.0 % | 309 | 309 | 0 | 0 |
| `Loops/Sonstige` | 52 | 1.0 % | 52 | 32 | 19 | 1 |
| `FX/Risers und Impacts` | 261 | 5.1 % | 0 | 261 | 0 | 0 |
| `FX/Atmos und Drones` | 73 | 1.4 % | 0 | 73 | 0 | 0 |
| `FX/Geräusche und Foley` | 253 | 4.9 % | 0 | 253 | 0 | 0 |
| `FX/Glitch und Sonstige` | 120 | 2.3 % | 0 | 118 | 0 | 2 |
| `Vocals/Phrasen und Hooks` | 164 | 3.2 % | 0 | 164 | 0 | 0 |
| `Vocals/One-Shots und Chops` | 166 | 3.2 % | 0 | 166 | 0 | 0 |
| `Vocals/Beatbox` | 253 | 4.9 % | 0 | 253 | 0 | 0 |
| **Gesamt** | **5127** | **100,0 %** | **1577** | **4953** | **170** | **4** |

## 3. Stichproben je Ordner

### `Kicks` (384 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `2sg_kick_aggy.wav` | 2-Step Garage | One-Shot | – | – | 0.49 s | Name/Ordner: Kick |
| `et_oneshot_kick_low_lofi_tempura.wav` | Ethereal Techno | One-Shot | – | – | 0.29 s | Name/Ordner: Kick |
| `lfp_kick_rold.wav` | Lo-Fi Pop | One-Shot | – | – | 0.29 s | Name/Ordner: Kick |
| `FL_RHP_Kick_Dry.wav` | Rally House Phonk | One-Shot | – | – | 0.50 s | Name/Ordner: Kick |
| `TROPKILLAZ_kick_chave_C.wav` | Tropkillaz presents Tropical Riddims | One-Shot | – | C | 0.34 s | Name/Ordner: Kick |
| `UMRU_kick_soft.wav` | umru - sound cache vol 3 | One-Shot | – | – | 0.45 s | Name/Ordner: Kick |

### `Snares und Claps/Snares` (377 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `420_V3_snare_girl_stuff_boxy.wav` | 420 The Smokers Kit Vol. 3 | One-Shot | – | – | 0.38 s | Name/Ordner: Snare/Rim |
| `ELIMINATE_snare_jengapocket.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | – | 0.51 s | Name/Ordner: Snare/Rim |
| `shs_mr_tape_snare_distal.wav` | Memphis Rap Tapes | One-Shot | – | – | 1.37 s | Name/Ordner: Snare/Rim |
| `OS_SHD2_SFX_135_8bit_DubSnare.wav` | Shade Reloaded | One-Shot | – | – | 3.35 s | Name/Ordner: Snare/Rim |
| `YULTRON_snare_15.wav` | The Rave Pack by YULTRON | One-Shot | – | – | 0.40 s | Name/Ordner: Snare/Rim |
| `UMRU_snare_drumset_03.wav` | umru - sound cache | One-Shot | – | – | 0.97 s | Name/Ordner: Snare/Rim |

### `Snares und Claps/Claps und Snaps` (187 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `MARS_808_clap_acc_drive.wav` | 808 From Mars | One-Shot | – | – | 1.48 s | Name/Ordner: Clap/Snap |
| `011_Clap___Snare_-_EOH_Zenhiser.wav` | Elements Of House | One-Shot | – | – | 0.49 s | Name/Ordner: Clap/Snap |
| `016_Clap_-_INNERTECHNOV_Zenhiser.wav` | Inner Techno Visions | One-Shot | – | – | 1.25 s | Name/Ordner: Clap/Snap |
| `FL_RHP_Clap_Open.wav` | Rally House Phonk | One-Shot | – | – | 0.50 s | Name/Ordner: Clap/Snap |
| `064_TDNBCK01_-_Clap.wav` | The Drum n Bass Construction Kit | One-Shot | – | – | 1.37 s | Name/Ordner: Clap/Snap |
| `KREAEM_clap_one_shot_natural_02.wav` | kreaem organic hip hop drumkit | One-Shot | – | – | 0.29 s | Name/Ordner: Clap/Snap |

### `Hi-Hats und Becken/Hi-Hats` (282 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `TS_1993_hihat_one_shot_open_marriot.wav` | 1993 | One-Shot | – | – | 0.17 s | Name/Ordner: Hi-Hat |
| `et_oneshot_hat_open_high_wide_width.wav` | Ethereal Techno | One-Shot | – | – | 0.12 s | Name/Ordner: Hi-Hat |
| `shs_mr_tape_hihat_closed_no-life.wav` | Memphis Rap Tapes | One-Shot | – | – | 0.19 s | Name/Ordner: Hi-Hat |
| `ff_it_hat_closed_modular.wav` | Obsidian - Industrial Trance | One-Shot | – | – | 0.86 s | Name/Ordner: Hi-Hat |
| `TH_Open_Hat_01.wav` | Tech House Hype | One-Shot | – | – | 0.47 s | Name/Ordner: Hi-Hat |
| `OS_BS_hihat_lofi.wav` | bedroom soul | One-Shot | – | – | 0.23 s | Name/Ordner: Hi-Hat |

### `Hi-Hats und Becken/Becken` (64 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `ad4_abacus_shake_single_v03_r07.wav` | Antidrum 4 | One-Shot | – | – | 1.19 s | Klanganalyse: hochfrequenter Ausklang (Becken) |
| `ELIMINATE_crash_nicedrop.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | – | 2.71 s | Name/Ordner: Becken/Crash/Ride |
| `ESM_Iconic_Cymbal_42_Vintage_Vinyl_Gritty_Shimmer_Crash.wav` | Iconic Hip Hop Drums Vol. 8 | One-Shot | – | – | 1.85 s | Name/Ordner: Becken/Crash/Ride |
| `shs_mr_tape_cymbal_splash.wav` | Memphis Rap Tapes | One-Shot | – | – | 5.03 s | Name/Ordner: Becken/Crash/Ride |
| `KSHMR_Crash_02.wav` | Sounds of KSHMR Vol. 3 | One-Shot | – | – | 4.29 s | Name/Ordner: Becken/Crash/Ride |
| `Soft_Ride_PL.wav` | XXL Hip Hop Drums | One-Shot | – | – | 2.37 s | Name/Ordner: Becken/Crash/Ride |

### `Percussion` (330 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `MARS_808_cowbell.wav` | 808 From Mars | One-Shot | – | – | 1.28 s | Name/Ordner: Percussion |
| `ELIMINATE_drum_fill_minirobosnare_150.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | 150 | – | 1.62 s | Drum-Fill (kurz/One-Shot) |
| `shs_mr_tape_cowbell_shot_3.wav` | Memphis Rap Tapes | One-Shot | – | – | 0.60 s | Name/Ordner: Percussion |
| `TAIKO_percussion_r2.wav` | TAIKO Essentials Sample Pack | One-Shot | – | – | 0.64 s | Name/Ordner: Percussion |
| `DS_VPH_115_drum_fill_one_shot_clouds.wav` | Vocal Phonk House | One-Shot | – | – | 2.40 s | Drum-Fill (kurz/One-Shot) |
| `UMRU_tom_drumset_mid.wav` | umru - sound cache | One-Shot | – | – | 2.38 s | Name/Ordner: Percussion |

### `Bass/808` (124 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `808_fx_shake.wav` | 808 Bass Shots | One-Shot | – | – | 6.00 s | Name/Ordner: 808 |
| `ELIMINATE_808_froglogic_B.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | B | 1.85 s | Name/Ordner: 808 |
| `shs_mr_tape_808_bent_A.wav` | Memphis Rap Tapes | One-Shot | – | A | 2.14 s | Name/Ordner: 808 |
| `shs_mr_tape_808_wolf_F#.wav` | Memphis Rap Tapes | One-Shot | – | F# | 1.18 s | Name/Ordner: 808 |
| `OS_TE_808_E_Leng.wav` | THE ENDS - UK DRILL | One-Shot | – | E | 0.68 s | Name/Ordner: 808 |
| `UMRU_808_bass_crispr_C.wav` | umru - sound cache vol 3 | One-Shot | – | C | 1.28 s | Name/Ordner: 808 |

### `Bass/One-Shots` (193 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `SS_ARP2_101_Bass_Clues_Bmaj_1.wav` | Alt R&B Presets Volume 2 | One-Shot | – | B | 11.91 s | Name/Ordner: Bass One-Shot |
| `ELIMINATE_bass_glitch_midnightsoup.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | – | 0.74 s | Name/Ordner: Bass One-Shot |
| `ELIMINATE_bass_hit_bilbo_D#.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | D# | 0.70 s | Name/Ordner: Bass One-Shot |
| `ELIMINATE_bass_hit_gobblefiller_X.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | – | 1.60 s | Name/Ordner: Bass One-Shot |
| `ELIMINATE_bass_hit_yow_F#.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | F# | 0.39 s | Name/Ordner: Bass One-Shot |
| `DS_VPH_bass_synth_one_shot_wizard_C.wav` | Vocal Phonk House | One-Shot | – | C | 2.11 s | Name/Ordner: Bass One-Shot |

### `Synths/One-Shots` (157 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `AFK_synth_one_shot_cute_as_pluck_150_Fm.wav` | AFK Sample Pack | One-Shot | 150 | Fm | 1.60 s | Name/Ordner: Synth/Chord/Melodic |
| `SS_ARP2_118_Lead_Union_Ebmaj_1.wav` | Alt R&B Presets Volume 2 | One-Shot | – | Eb | 17.11 s | Name/Ordner: Synth/Chord/Melodic |
| `ELIMINATE_synth_one_shot_psytrancepluck2_D.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | D | 0.50 s | Name/Ordner: Synth/Chord/Melodic |
| `RU_JEA_synth_chord_gravel_road_Gmaj.wav` | Japan Editions - Nagoya & Osaka Ambient | One-Shot | – | G | 30.62 s | Name/Ordner: Synth/Chord/Melodic |
| `DS_VPH_synth_cowbell_one_shot_clouds_high_C.wav` | Vocal Phonk House | One-Shot | – | C | 1.28 s | Name/Ordner: Synth/Chord/Melodic |
| `UM_synth_one_shot_weird_delay_hit.wav` | um.. just a taste sample pack | One-Shot | – | – | 0.30 s | Name/Ordner: Synth/Chord/Melodic |

### `Synths/Keys` (48 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `SS_ARP2_118_Keys_Radio_Keys_Cmaj_1.wav` | Alt R&B Presets Volume 2 | One-Shot | – | C | 17.11 s | Name/Ordner: Keys/Piano |
| `SO_BL_orch_hit_bell_Dmin.wav` | Blood and Dust Cinematic Western | One-Shot | – | Dm | 7.60 s | Tonale Glocke/Bell (Keys) |
| `RU_JEA_synth_chord_flip_flop_piano_Fmaj.wav` | Japan Editions - Nagoya & Osaka Ambient | One-Shot | – | F | 4.44 s | Name/Ordner: Keys/Piano |
| `shs_mr_tape_melodic_bell_8_F.wav` | Memphis Rap Tapes | One-Shot | – | F | 1.56 s | Tonale Glocke/Bell (Keys) |
| `shs_mr_tape_melodic_organ_2_Dm.wav` | Memphis Rap Tapes | One-Shot | – | Dm | 7.09 s | Name/Ordner: Keys/Piano |
| `DS_VPH_keys_piano_one_shot_trench_C.wav` | Vocal Phonk House | One-Shot | – | C | 4.36 s | Name/Ordner: Keys/Piano |

### `Synths/Gitarren` (12 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `RU_GA_guitar_chord_streeetch_F#.wav` | Guitar Abstractions | One-Shot | – | F# | 6.20 s | Name/Ordner: Gitarre |
| `Standalone-Music_GTRE_One-Shot_Guitar_powerchord_Metal_C.wav` | Guitar Essential Vol 1 | One-Shot | – | C | 4.83 s | Name/Ordner: Gitarre |
| `Standalone-Music_GTRE_One-Shot_Guitar_powerchord_Metal_G#.wav` | Guitar Essential Vol 1 | One-Shot | – | G# | 5.36 s | Name/Ordner: Gitarre |
| `shs_mr_tape_melodic_guitar_strings_A.wav` | Memphis Rap Tapes | One-Shot | – | A | 1.38 s | Name/Ordner: Gitarre |
| `SO_MR_guitar_riff_cosmos_1_Gbmin.wav` | Miami Reggaeton | One-Shot | – | Gbm | 1.45 s | Name/Ordner: Gitarre |
| `DBTRV_-_Nostalgia_-_Guitar_-_76Bpm_-_bb-min.wav` | Tragico 5 | One-Shot | 76 | Bbm | 79.40 s | Name/Ordner: Gitarre |

### `Synths/Pads` (102 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `SS_ARP2_78_Pad_Algebra_Gbm_1.wav` | Alt R&B Presets Volume 2 | One-Shot | – | Gbm | 12.65 s | Name/Ordner: Pad |
| `SS_ARP2_90_Synth_Red_Carpet__Bbm_1.wav` | Alt R&B Presets Volume 2 | One-Shot | – | Bbm | 10.42 s | Melodic + Klanganalyse (langer langsamer Einschwingvorgang → Pad) |
| `RU_JEA_synth_pad_open_drawer_F.wav` | Japan Editions - Nagoya & Osaka Ambient | One-Shot | – | F | 12.90 s | Name/Ordner: Pad |
| `RU_JEA_synth_chord_bouncing_low_D.wav` | Japan Editions - Nagoya & Osaka Ambient | One-Shot | – | D | 11.90 s | Melodic + Klanganalyse (langer langsamer Einschwingvorgang → Pad) |
| `shs_mr_tape_melodic_pad_cascade_D.wav` | Memphis Rap Tapes | One-Shot | – | D | 8.45 s | Name/Ordner: Pad |
| `DWILLY_pad_fairfax_chord_02_Dmin.wav` | dwilly donuts & dinosaurs sample pack vol 3 | One-Shot | – | Dm | 8.09 s | Name/Ordner: Pad |

### `Loops/Drums` (342 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `AW2_War_Drums_150bpm_4.wav` | Alien Weaponry 2 - Modern Bass Essentials | Loop | 150 | – | 9.60 s | Name/Ordner: Drum-Loop |
| `Bpm185_FullOnBreak_Sonm_PL.wav` | Harder Faster Louder | Loop | 185 | – | 2.59 s | Name/Ordner: Drum-Loop |
| `shs_mr_tape_drum_droopy_140_kick.wav` | Memphis Rap Tapes | Loop | 140 | – | 6.86 s | Name/Ordner: Drum-Loop |
| `ZEN_PDB_174_drum_loop_no_kick_acid.wav` | Parallel - Drum & Bass | Loop | 174 | – | 11.03 s | Name/Ordner: Drum-Loop |
| `TROPKILLAZ_132_drum_loop_rapzao_01_F#min.wav` | Tropkillaz presents Tropical Riddims | Loop | 132 | F#m | 14.55 s | Name/Ordner: Drum-Loop |
| `OS_TS_90_Drum_Loop_El_Chapo.wav` | ‘Trap Samples’ | Loop | 90 | – | 10.67 s | Name/Ordner: Drum-Loop |

### `Loops/Top und Perc` (323 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `OS_5AM_164_HiHat_Loop_Electric_Woman.wav` | 5AM VIBE | Loop | 164 | – | 11.71 s | Name/Ordner: Top-/Perc-Loop |
| `Drum_Loops_ManyArpsBeat_01_95_Am.wav` | Fluidity | Loop | 95 | Am | 20.21 s | Name/Ordner: Top-/Perc-Loop |
| `shs_mr_tape_drum_ragged_170_hihats.wav` | Memphis Rap Tapes | Loop | 170 | – | 5.65 s | Name/Ordner: Top-/Perc-Loop |
| `OSS_TBK_99_SHAKER_LOOP_PALABRA.wav` | TEMPO By Krs. Vol.1 | Loop | 99 | – | 9.70 s | Name/Ordner: Top-/Perc-Loop |
| `DS_VPH_118_drum_top_loop_jumpin.wav` | Vocal Phonk House | Loop | 118 | – | 8.14 s | Name/Ordner: Top-/Perc-Loop |
| `TRKTRN_MS_135_Drums_Hat_Loop_Lost_Gmin.wav` | maak - Serenity | Loop | 135 | Gm | 14.22 s | Name/Ordner: Top-/Perc-Loop |

### `Loops/Bass` (132 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `SS_ARP2_101_Bass_Windy_Gmin_1.wav` | Alt R&B Presets Volume 2 | Loop | 101 | Gm | 19.01 s | Name/Ordner: Bass-Loop |
| `ELIMINATE_bass_loop_demontriplets_150_D.wav` | Eliminate - Cyber Trap Vol. 1 | Loop | 150 | D | 3.20 s | Name/Ordner: Bass-Loop |
| `ELIMINATE_bass_loop_trippingleggos2_150_E.wav` | Eliminate - Cyber Trap Vol. 1 | Loop | 150 | E | 3.20 s | Name/Ordner: Bass-Loop |
| `shs_mr_tape_808_snazzy_150_Am.wav` | Memphis Rap Tapes | Loop | 150 | Am | 6.40 s | Name/Ordner: Bass-Loop |
| `DIASPORA_perreo_melodic_loop_res_bass_reggaeton_100_Emin.wav` | Perreo Reggaeton | Loop | 100 | Em | 9.60 s | Name/Ordner: Bass-Loop |
| `YNG_120_808_sub_champion_Fm.wav` | Yung Gold Trap Soul World | Loop | 120 | Fm | 16.00 s | Name/Ordner: Bass-Loop |

### `Loops/Synths und Keys` (340 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `TA_House_Leads_Piano_37_125_G_Minor.wav` | 90s House Piano & Organ Leads | Loop | 125 | Gm | 7.68 s | Name/Ordner: Synth-/Keys-/Melodie-Loop |
| `ELIMINATE_synth_loop_callingallspelunkers_150_Fmin.wav` | Eliminate - Cyber Trap Vol. 1 | Loop | 150 | Fm | 6.40 s | Name/Ordner: Synth-/Keys-/Melodie-Loop |
| `RU_JEA_80_synth_melody_aquatic_Bmin.wav` | Japan Editions - Nagoya & Osaka Ambient | Loop | 80 | Bm | 24.00 s | Name/Ordner: Synth-/Keys-/Melodie-Loop |
| `PMFD_Piano_Loop_06_174_Fm.wav` | Madface - Faces of Drum & Bass | Loop | 174 | Fm | 11.03 s | Name/Ordner: Synth-/Keys-/Melodie-Loop |
| `SO_SO_120_melodic_stack_seasons_lofi_soul_Dmin.wav` | Soul Drip | Loop | 120 | Dm | 16.00 s | Name/Ordner: Synth-/Keys-/Melodie-Loop |
| `AB_YT3_Dabow_115_Trap_Loop_Distraction_F#m.wav` | Your Type (Beats) 3 Trap'n B | Loop | 115 | F#m | 16.70 s | Loop + Klanganalyse (tonal) |

### `Loops/Gitarren` (79 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `AU_ARG2_90_acoustic_guitar_loop_transformation_Amin.wav` | Afro Reggaeton Guitars 2 | Loop | 90 | Am | 10.67 s | Name/Ordner: Gitarren-Loop |
| `ELK_melody_loop_raw_daigo_guitar_112_G.wav` | Elk Bounce Pack | Loop | 112 | G | 17.14 s | Name/Ordner: Gitarren-Loop |
| `JU_J_90_acoustic_guitar_arpeggio_therapy_Gbmin.wav` | Jazzfeezy x UNKWN - Joya | Loop | 90 | Gbm | 21.33 s | Name/Ordner: Gitarren-Loop |
| `LEX_RBRG_102_guitar_electric_loop_gambia_alt_melody_Am.wav` | Rap & RnB Guitars Vol. 1 by AMV Music Library | Loop | 102 | Am | 18.82 s | Name/Ordner: Gitarren-Loop |
| `TELYKAST_80_guitar_loop_vibesss_Gmaj.wav` | TELYKAST TELYKIT Vol 2 GUITAR VIBES & LOFI DANCE | Loop | 80 | G | 12.00 s | Name/Ordner: Gitarren-Loop |
| `OS_VV_130_electric_bass_guitar_cream_Gm.wav` | VINTAGE VIBES | Loop | 130 | Gm | 14.77 s | Name/Ordner: Gitarren-Loop |

### `Loops/Vocals` (309 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `BRUNER_91_vocal_loop_hook_funk_rainy_Dmin.wav` | ASMR Soul by Michael Bruner | Loop | 91 | Dm | 10.55 s | Name/Ordner: Vocal-Loop |
| `FL_RHP_120_Vocal_Male_Rap_Rhythm.wav` | Rally House Phonk | Loop | 120 | – | 8.00 s | Name/Ordner: Vocal-Loop |
| `DS_VPH_100_vocal_harmonies_male_loop_change_middle_dry_Fmin.wav` | Vocal Phonk House | Loop | 100 | Fm | 19.20 s | Name/Ordner: Vocal-Loop |
| `DS_VPH_118_vocal_pitched_harmonies_male_loop_jumpin_middle_low_wet_E.wav` | Vocal Phonk House | Loop | 118 | E | 10.17 s | Name/Ordner: Vocal-Loop |
| `DS_VPH_118_vocal_pitched_hook_male_loop_play_chorus_low_dry_Bmaj.wav` | Vocal Phonk House | Loop | 118 | B | 16.27 s | Name/Ordner: Vocal-Loop |
| `SO_VO_120_choir_delay_standingovation_Cmin.wav` | Voodoo Southern Trap | Loop | 120 | Cm | 16.00 s | Name/Ordner: Vocal-Loop |

### `Loops/Sonstige` (52 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `AG_90_glitch_loop_moinen.wav` | Ambient Glitch | Loop | 90 | – | 10.67 s | FX-/Atmos-/Texture-Loop |
| `RU_JEA_80_fx_granular_birds.wav` | Japan Editions - Nagoya & Osaka Ambient | Loop | 80 | – | 24.00 s | FX-/Atmos-/Texture-Loop |
| `EX_WS_109_melody_humpback_whale_chop_Eb.wav` | Whale Sounds | Loop | 109 | Eb | 4.40 s | Whale-Tonal-Loop |
| `EX_WS_120_tonal_humpback_whale_E.wav` | Whale Sounds | Loop | 120 | E | 4.00 s | Whale-Tonal-Loop |
| `EX_WS_120_tonal_humpback_whale_trumpet_phrase_C.wav` | Whale Sounds | Loop | 120 | C | 8.00 s | Whale-Tonal-Loop |
| `EX_WS_96_tonal_humpback_whale_trumpet_hesitant_Bm.wav` | Whale Sounds | Loop | 96 | Bm | 5.00 s | Whale-Tonal-Loop |

### `FX/Risers und Impacts` (261 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `SUB_DROP.wav` | #1 Progressive House | One-Shot | 128 | – | 1.89 s | Name/Ordner: Riser/Impact/Sweep |
| `ELIMINATE_fx_impact_petfish.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | – | 6.40 s | Name/Ordner: Riser/Impact/Sweep |
| `ELIMINATE_fx_sub_drop_screamingcabbage.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | – | 2.00 s | Name/Ordner: Riser/Impact/Sweep |
| `ABJP_Deep_Impact_04.wav` | Jetpack | One-Shot | – | – | 2.70 s | Name/Ordner: Riser/Impact/Sweep |
| `PMRW_Tonal_Riser_155_F_Bright_Noise.wav` | Riddim Warriors | One-Shot | 155 | F | 6.19 s | Name/Ordner: Riser/Impact/Sweep |
| `UMRU_fx_riser_miniscule.wav` | umru - sound cache vol 3 | One-Shot | – | – | 1.31 s | Name/Ordner: Riser/Impact/Sweep |

### `FX/Atmos und Drones` (73 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `RKU_ALEPH_TEXTURE_FILTERSWEEP_FADE_IN.wav` | ALEPH - OUTLINES 002 | One-Shot | – | – | 6.86 s | Name/Ordner/Pack: Atmos/Drone/Texture |
| `ELIMINATE_fx_ambience_epicintro_E.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | E | 24.80 s | Name/Ordner/Pack: Atmos/Drone/Texture |
| `ELIMINATE_fx_ambience_tribalhum2_Bb.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | Bb | 18.40 s | Name/Ordner/Pack: Atmos/Drone/Texture |
| `SC_RotemSivan_83_fx_guitar_soundscapes_convolution_Am.wav` | Jazz Guitar Hangs with Rotem Sivan | One-Shot | – | Am | 43.60 s | Name/Ordner/Pack: Atmos/Drone/Texture |
| `EX_WS_texture_beluga_whale_screech.wav` | Whale Sounds | One-Shot | – | – | 4.00 s | Whale-Texture |
| `KMRBI_SLV2_ambience_one_shot_rain_stars.wav` | sleepy lofi vol. 2 | One-Shot | – | – | 16.00 s | Name/Ordner/Pack: Atmos/Drone/Texture |

### `FX/Geräusche und Foley` (253 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `ESM_Bubble_Pop_Shoot_v2_Game_Organic_Cartoon.wav` | Advanced UI | One-Shot | – | – | 1.28 s | Pack/Ordner/Name: Geräusch/Foley/UI |
| `ESM_Fighting_Game_One_Shot_Designed_Human_Voice_Vocalization_Female_Irina_Laugh_Happy_Laughing_Cheer_Emote_02.wav` | Fighting Game | One-Shot | – | – | 1.05 s | Pack/Ordner/Name: Geräusch/Foley/UI |
| `SPLC-6523_FX_Oneshot_Little_Monkey_Chirping_Vocalizations.wav` | Little Monkey | One-Shot | – | – | 1.62 s | Pack/Ordner/Name: Geräusch/Foley/UI |
| `SPLC-6555_FX_Oneshot_Little_Monkey_Alarm_Sci-Fi.wav` | Little Monkey | One-Shot | – | – | 0.56 s | Pack/Ordner/Name: Geräusch/Foley/UI |
| `shs_eerie_tape_shot_industrial_metal_Construction_4.wav` | The Eerie Tapes | One-Shot | – | – | 1.97 s | Pack/Ordner/Name: Geräusch/Foley/UI |
| `XG_recording_aztek_yelling_over_the_phone.wav` | X&G Sound Vault Vol. 2 | One-Shot | – | – | 16.59 s | Pack/Ordner/Name: Geräusch/Foley/UI |

### `FX/Glitch und Sonstige` (120 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `SS_ARP2_Fx_Clouds.wav` | Alt R&B Presets Volume 2 | One-Shot | – | – | 11.16 s | Name/Ordner: FX/Glitch |
| `MA_DEL_SFX_One_Shot_Ashme_Tube.wav` | Deluge | One-Shot | – | – | 2.24 s | Name/Ordner: FX/Glitch |
| `RU_JEA_synth_fx_tangled_tape_cutoff.wav` | Japan Editions - Nagoya & Osaka Ambient | One-Shot | – | – | 6.00 s | Name/Ordner: FX/Glitch |
| `shs_mr_tape_fx_tape_scratch_3.wav` | Memphis Rap Tapes | One-Shot | – | – | 0.79 s | Name/Ordner: FX/Glitch |
| `ESM_SG_fx_ui_button_pop_blips_clicks_synth_taps_01.wav` | Stealth Game | One-Shot | – | – | 0.13 s | Name/Ordner: FX/Glitch |
| `WFH_Kit1_fx_pluck_126_G_minor.wav` | World Of Future House | One-Shot | 126 | Gm | 7.62 s | Name/Ordner: FX/Glitch |

### `Vocals/Phrasen und Hooks` (164 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `504BOUNCE_vocal_phrase_hasizzle_justclubbanga_dry_100_Abmaj.wav` | 504 Bounce Vocal Pack by Erick Bardales | One-Shot | 100 | Ab | 1.78 s | Name/Ordner/Länge: Vocal-Phrase/Hook |
| `ELIMINATE_vox_chant_GIRTH.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | – | 3.71 s | Name/Ordner/Länge: Vocal-Phrase/Hook |
| `ELIMINATE_vox_phrase_fuckyou.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | – | 0.69 s | Name/Ordner/Länge: Vocal-Phrase/Hook |
| `ELIMINATE_vox_phrase_systemprotocol.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | – | 2.42 s | Name/Ordner/Länge: Vocal-Phrase/Hook |
| `shs_mr_tape_melodic_bell_choir_1_F#.wav` | Memphis Rap Tapes | One-Shot | – | F# | 6.16 s | Name/Ordner/Länge: Vocal-Phrase/Hook |
| `91V_LS_vocal_one_shot_sigh_verb.wav` | star girl - lofi synthwave | One-Shot | – | – | 3.00 s | Name/Ordner/Länge: Vocal-Phrase/Hook |

### `Vocals/One-Shots und Chops` (166 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `SO_SHV_baby_dry_Gm_1.wav` | 90's Diva House Vocals with Shaprece | One-Shot | – | Gm | 1.04 s | Name/Ordner: Vocal One-Shot/Chop |
| `ELIMINATE_vox_chant_yuh2.wav` | Eliminate - Cyber Trap Vol. 1 | One-Shot | – | – | 0.48 s | Name/Ordner: Vocal One-Shot/Chop |
| `Varien_hora.wav` | Kawaii One Shots by Varien | One-Shot | – | – | 1.00 s | Pack: Kawaii Voice (kimi no koe) |
| `Varien_nani.wav` | Kawaii One Shots by Varien | One-Shot | – | – | 1.00 s | Pack: Kawaii Voice (kimi no koe) |
| `Varien_wakannai.wav` | Kawaii One Shots by Varien | One-Shot | – | – | 2.00 s | Pack: Kawaii Voice (kimi no koe) |
| `KRS_vocal_fighter_C.wav` | krs. Build a Vybz Drum Kit Vol. 2 | One-Shot | – | C | 0.20 s | Name/Ordner: Vocal One-Shot/Chop |

### `Vocals/Beatbox` (253 Dateien)

| Datei | Pack | Art | BPM | Tonart | Dauer | Begründung |
|---|---|---|---:|---|---:|---|
| `Nice_Hi_Hat_PL.wav` | Human Beatbox Samples | One-Shot | – | – | 0.41 s | Pack/Name: Beatbox |
| `Scat_PL_16.wav` | Human Beatbox Samples | One-Shot | – | – | 1.09 s | Pack/Name: Beatbox |
| `Phat_Hi_Hat_PL.wav` | Human Beatbox Samples | One-Shot | – | – | 0.40 s | Pack/Name: Beatbox |
| `Robotic_PL_2.wav` | Human Beatbox Samples | One-Shot | – | – | 0.52 s | Pack/Name: Beatbox |
| `Shaker_PL.wav` | Human Beatbox Samples | One-Shot | – | – | 1.39 s | Pack/Name: Beatbox |
| `TROPKILLAZ_kick_beatbox_C#.wav` | Tropkillaz presents Tropical Riddims | One-Shot | – | C# | 0.21 s | Pack/Name: Beatbox |

## 4. Unsichere Fälle (4 Dateien)

Diese Dateien hatten weder einen eindeutigen Ordner-/Dateinamen noch eine zweifelsfreie Einordnung (z. B. generische Namen wie `One_Shot_01.wav` oder unklare Sound-Design-Packs). Sie sind nach Klanganalyse vorläufig zugeordnet und können vor oder nach dem Import geprüft werden:

| Vorschlag | Quelle (relativ zu `packs/`) | Art | BPM | Tonart | Klanganalyse | Grund |
|---|---|---|---:|---|---|---|
| `Synths/One-Shots` | `Alex Lustig Lost Sounds V3 Ukiyo/ALEX_LUSTIG_labeled_processed/ALEX_LUSTIG_japan/ALEX_LUSTIG_japanese_01.wav` | One-Shot | – | – | 3.69s, Sub 0%, Mid 80%, High 20%, Centroid 2482 Hz, 1.6 Eins./s | Klanganalyse: tonaler Klang (unklarer Name) |
| `FX/Glitch und Sonstige` | `Jon Casey - Flora & Fauna Sample Pack/Jon_Casey_-_Flora_&_Fauna_Sample_Pack/2_Slice/one_shots/JonCasey_one_shot_bish.wav` | One-Shot | – | – | 0.69s, Sub 15%, Mid 79%, High 6%, Centroid 5159 Hz, 2.9 Eins./s | Weder Name/Ordner noch Klang eindeutig |
| `Loops/Sonstige` | `Mainstage Future Techno/STCR2_MFT_AUDIO/Loops/Demo_Kits/Prisoner_130_Gm/STCR2_MFT_130_Kit_Loop_Prisoner_Screamer_Gm.wav` | Loop | 130 | Gm | 7.38s, Sub 0%, Mid 65%, High 35%, Centroid 4045 Hz, 1.2 Eins./s | Loop ohne eindeutiges Instrument |
| `FX/Glitch und Sonstige` | `Secret Lab Club Mix Insanity/WAV_ACID_Secret_Lab/Secret_Lab/One_Shots/SL_One_Shot_80.wav` | One-Shot | – | – | 2.00s, Sub 0%, Mid 93%, High 6%, Centroid 4574 Hz, 0.0 Eins./s | Weder Name/Ordner noch Klang eindeutig |

## 5. Wie die Kopien entstehen (nach Freigabe)

- **Reflink-Vorprüfung:** Quelle und Bibliothek liegen auf demselben Gerät (dev 56), btrfs-Reflink (`cp --reflink=always`) ist direkt möglich.
- **Technik:** Jede Datei wird per `cp --reflink=always` zunächst als versteckte temporäre Datei im Zielordner angelegt und anschließend atomar umbenannt (`rename`). Auf btrfs (`/home`) entstehen reine Copy-on-Write-Reflinks, die **0 Byte zusätzlichen Speicherplatz** belegen (statt 7,5+ GB).
- **Sicherheitsabbruch bei Reflink-Fehler:** Schlägt `cp --reflink=always` fehl (z. B. falsches Dateisystem oder anderer Mount), wird **niemals normal kopiert** – der Import bricht sofort mit klarer Fehlermeldung ab und hinterlässt keine halben Dateien.
- **Splice-Ordner bleibt unverändert:** Alle Dateien unter `~/.wine-splice/.../Splice/Samples/packs/` werden ausschließlich gelesen, damit Splice weiter synchronisieren kann.
- **Namenskonflikte:** Bestehende Dateien werden nie überschrieben. Bei identischem Inhalt entsteht keine zweite Kopie; bei gleichem Namen und anderem Inhalt vergibt OSYNTH automatisch Nummern (`Name (01).wav`, `Name (02).wav` …).
- **Schlagworte für die Suche:** BPM, Tonart, Pack, Art (`loop`/`one-shot`), Dauer und Kategorie-/Genre-Schlagworte werden atomar in `~/Musik/OSYNTH/Bibliothek/Schlagworte.json` gespeichert. OSYNTH durchsucht diese Schlagworte live in der Bibliotheksleiste (auch Mehrfachbegriffe wie `120 drum`, `dm vocal`, `eliminate 808`) und zieht Einträge beim Verschieben/Umbenennen in der Bibliothek mit.
- **Spätere Splice-Downloads (inkrementell):** `~/Musik/OSYNTH/Bibliothek/Splice-Import.json` protokolliert alle bereits importierten Quellpfade. Ein späterer Aufruf von `osynth --splice-import` überspringt alles Bekannte (auch wenn Steven Dateien inzwischen in der Bibliothek umsortiert hat) und sortiert ausschließlich neue Splice-Downloads ein.

### Befehl nach Freigabe

```bash
osynth --splice-import
```
