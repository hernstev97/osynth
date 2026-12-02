# Abgleich Kanal-EQ gegen Pro-Q 4: alle Fälle

Erzeugt von `tools/messplatz/q2_vergleich.py`. Abweichung = Kanal-EQ minus Vorbild. Was die Spalten bedeuten, steht oben im Werkzeug.

## Je Gruppe

| Gruppe | Fälle | größte Abweichung, dB | mittlere, dB | schlechtester Fall |
|---|---|---|---|---|
| a2 | 5 | 11,72 | 5,90 | a2_feld_auto_gegen_1500hz_m30 |
| a4 | 2 | 10,61 | 10,60 | a4_feld_auto_im_kamm_dyn_12 |
| a5 | 4 | 0,00 | 0,00 | a5_vier_toene_m40_100 |
| a_abfall | 7 | 3,17 | 0,64 | a_abfall_zeiten_100_100 |
| a_aus | 6 | 0,22 | 0,11 | a_aus_stille_m20 |
| a_folge | 10 | 0,68 | 0,25 | a_folge_q_0p3 |
| d_dyn | 8 | 0,03 | 0,02 | d_dyn_12_p48 |
| d_hoch | 21 | 1,63 | 0,24 | d_hoch_p4 |
| d_q0p3 | 7 | 0,19 | 0,09 | d_q0p3_p4 |
| d_q1 | 22 | 0,05 | 0,02 | d_q1_p12 |
| d_q4 | 10 | 0,02 | 0,01 | d_q4_p56 |
| d_tief | 21 | 0,58 | 0,18 | d_tief_p960 |
| f_2000 | 2 | 0,51 | 0,30 | f_2000_8000_p48 |
| f_400 | 13 | 0,52 | 0,17 | f_400_2500_p48 |
| f_voll | 7 | 0,18 | 0,08 | f_voll_p96 |
| h | 13 | 0,55 | 0,16 | h_spektral_100_0 |
| k1 | 18 | 0,04 | 0,01 | k1_dyn_30 |
| k2 | 8 | 0,01 | 0,01 | k2_dyn_m9_schwelle_m60 |
| k3 | 3 | 0,01 | 0,01 | k3_gain_6_dyn_m12 |
| k4 | 6 | 0,12 | 0,03 | k4_f_12000 |
| k5 | 2 | 0,25 | 0,19 | k5_hoch_shelf |
| k6 | 2 | 9,00 | 4,51 | k6_schwelle_auto |
| k7 | 1 | 0,00 | 0,00 | k7_dynamik_aus |
| k_knie | 62 | 0,40 | 0,07 | k_knie_tief_q_0p4 |
| n | 4 | 0,22 | 0,15 | n_form_voll |
| s0 | 6 | 0,00 | 0,00 | s0_latenz_band_dynamik |
| s1 | 3 | 0,85 | 0,31 | s1_kennlinie_dichte_100 |
| s2 | 25 | 5,10 | 0,23 | s2_f_100 |
| s3 | 3 | 0,01 | 0,01 | s3_zweiter_ton_1050_m36 |
| s4 | 6 | 0,59 | 0,41 | s4_neigung_an_p192 |
| s5 | 3 | 6,17 | 3,73 | s5_flach_feld_auto |
| s7 | 1 | 0,29 | 0,29 | s7_tief_shelf |
| s_auto | 1 | 0,01 | 0,01 | s_auto_aus_stille |
| s_gewicht | 51 | 2,10 | 0,12 | s_gewicht_tief_p960 |
| s_neben | 105 | 9,25 | 1,56 | s_neben_dichte_75_pegel_m10_b |
| s_schwelle | 5 | 0,40 | 0,34 | s_schwelle_p68 |
| s_zeiten | 5 | 0,03 | 0,01 | s_zeiten_aufloesung_niedrig |
| x | 1 | 0,00 | 0,00 | x_durch_mit_kamm |
| z1 | 7 | 0,22 | 0,16 | z1_attack_0 |
| z10 | 2 | 1,28 | 1,19 | z10_stoesse_100 |
| z2 | 6 | 0,42 | 0,18 | z2_release_75 |
| z3 | 9 | 0,15 | 0,11 | z3_hoehe_0_50 |
| z4 | 4 | 0,35 | 0,15 | z4_dyn_m30 |
| z5 | 10 | 0,75 | 0,33 | z5_f_40_100 |
| z6 | 4 | 0,54 | 0,25 | z6_q_10_0 |
| z7 | 6 | 2,07 | 0,49 | z7_schwelle_auto_100 |
| z8 | 2 | 0,28 | 0,22 | z8_tief_shelf_50 |
| z_att | 216 | 3,00 | 0,31 | z_att_f_300_q_40_0 |
| z_rel | 47 | 7,65 | 0,49 | z_rel_q_40_0 |
| z_stoesse | 6 | 4,66 | 2,74 | z_stoesse_a0_r0 |

## Je Fall

| Fall | Art | Abweichung, dB | Sonden / Nebentöne, dB | Zeiten Vorbild → Kanal-EQ, ms | Latenz Vorbild / Kanal-EQ |
|---|---|---|---|---|---|
| a2_feld_auto_gegen_1500hz_m30 | kennlinie | 11,72 | 8,32 |  | 0 / 0 |
| a2_feld_auto_gegen_150hz_m30 | kennlinie | 2,34 | 0,05 |  | 0 / 0 |
| a2_feld_auto_gegen_150hz_m50 | kennlinie | 1,15 | 0,11 |  | 0 / 0 |
| a2_feld_auto_gegen_6000hz_m30 | kennlinie | 7,43 | 0,71 |  | 0 / 0 |
| a2_schwelle_auto_gegen_150hz_m30 | kennlinie | 6,89 | 0,58 |  | 0 / 0 |
| a4_feld_auto_im_kamm_dyn_12 | kennlinie | 10,61 | – |  | 0 / 0 |
| a4_feld_auto_im_kamm_dyn_m12 | kennlinie | 10,59 | – |  | 0 / 0 |
| a5_vier_toene_m40_100 | sprung | 0,00 | 0,07 |  | 0 / 0 |
| a5_vier_toene_m46_100 | sprung | 0,00 | 0,09 |  | 0 / 0 |
| a5_vier_toene_m46_50 | sprung | 0,00 | 0,04 |  | 0 / 0 |
| a5_vier_toene_m52_100 | sprung | 0,00 | 0,30 |  | 0 / 0 |
| a_abfall_dyn_6 | sprung | 0,43 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 72,79 → 74,78; Attack 63 %: 3,89 → 3,35; Release 50 %: 156,34 → 154,24; Attack 63 %: 3,52 → 3,41; Release 50 %: 230,17 → 226,58; Attack 63 %: 3,49 → 3,46; Release 50 %: 230,15 → 226,55; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| a_abfall_dyn_m12 | sprung | 0,14 | – | Attack 63 %: 3,42 → 3,46; Release 50 %: 68,99 → 74,15; Attack 63 %: 4,16 → 3,35; Release 50 %: 122,73 → 124,72; Attack 63 %: 3,57 → 3,41; Release 50 %: 0,09 → 0,09; Attack 63 %: 3,47 → 3,43; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,46 → 3,46 | 0 / 0 |
| a_abfall_dyn_m24 | sprung | 0,23 | – | Attack 63 %: 3,38 → 3,43; Release 50 %: 0,19 → 0,18; Attack 63 %: 0,83 → 0,82; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,64 → 3,51; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,53 → 3,48; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,46 → 3,46 | 0 / 0 |
| a_abfall_dyn_m3 | sprung | 0,05 | – | Attack 63 %: 3,49 → 3,52; Release 50 %: 93,30 → 92,45; Attack 63 %: 3,69 → 3,35; Release 50 %: 216,78 → 213,98; Attack 63 %: 3,52 → 3,43; Release 50 %: 229,74 → 226,50; Attack 63 %: 3,54 → 3,52; Release 50 %: 229,74 → 226,48; Attack 63 %: 3,56 → 3,56 | 0 / 0 |
| a_abfall_dyn_m6 | sprung | 0,08 | – | Attack 63 %: 3,46 → 3,49; Release 50 %: 72,79 → 74,78; Attack 63 %: 3,89 → 3,35; Release 50 %: 156,34 → 154,24; Attack 63 %: 3,53 → 3,41; Release 50 %: 230,17 → 226,58; Attack 63 %: 3,49 → 3,47; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,51 → 3,52 | 0 / 0 |
| a_abfall_zeiten_0_0 | sprung | 0,35 | – | Attack 63 %: 1,07 → 1,18; Release 50 %: 17,31 → 24,28; Attack 63 %: 0,83 → 0,80; Release 50 %: 38,56 → 43,61; Attack 63 %: 0,97 → 0,95; Release 50 %: 0,10 → 0,09; Attack 63 %: 1,10 → 1,13; Release 50 %: 0,00 → 0,00; Attack 63 %: 1,12 → 1,18 | 0 / 0 |
| a_abfall_zeiten_100_100 | sprung | 3,17 | – | Attack 63 %: 38,82 → 38,35; Release 50 %: 217,76 → 222,75; Attack 63 %: 46,11 → 38,12; Release 50 %: 362,37 → 366,70; Attack 63 %: 39,96 → 38,26; Release 50 %: 0,10 → 0,09; Attack 63 %: 39,04 → 38,30; Release 50 %: 0,00 → 0,00; Attack 63 %: 38,87 → 38,35 | 0 / 0 |
| a_aus_stille_m20 | sprung | 0,22 | – | Attack 63 %: 3,37 → 3,39 | 0 / 0 |
| a_aus_stille_m30 | sprung | 0,22 | – | Attack 63 %: 3,42 → 3,46 | 0 / 0 |
| a_aus_stille_m40 | sprung | 0,15 | – | Attack 63 %: 3,80 → 3,70 | 0 / 0 |
| a_aus_stille_m50 | sprung | 0,08 | – | Attack 63 %: 4,17 → 3,92 | 0 / 0 |
| a_aus_stille_m60 | sprung | 0,00 | – |  | 0 / 0 |
| a_aus_stille_m70 | sprung | 0,00 | – |  | 0 / 0 |
| a_folge_dyn_6 | sprung | 0,08 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 230,16 → 226,56; Attack 63 %: 0,12 → 0,13; Release 50 %: 230,14 → 226,53 | 0 / 0 |
| a_folge_dyn_m12 | sprung | 0,14 | – | Attack 63 %: 3,42 → 3,46; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,43 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_dyn_m24 | sprung | 0,29 | – | Attack 63 %: 3,38 → 3,43; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,48 → 3,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_dyn_m3 | sprung | 0,22 | – | Attack 63 %: 3,49 → 3,52; Release 50 %: 229,74 → 226,48; Attack 63 %: 3,47 → 3,43; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_dyn_m6 | sprung | 0,08 | – | Attack 63 %: 3,46 → 3,49; Release 50 %: 0,09 → 0,09; Attack 63 %: 3,44 → 3,40; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_f_100 | sprung | 0,38 | – | Attack 63 %: 7,42 → 7,57; Release 50 %: 0,00 → 0,00; Attack 63 %: 7,40 → 6,97; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_f_3000 | sprung | 0,12 | – | Attack 63 %: 2,71 → 2,75; Release 50 %: 0,00 → 0,00; Attack 63 %: 2,71 → 2,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_q_0p3 | sprung | 0,68 | – | Attack 63 %: 7,47 → 6,89; Release 50 %: 0,08 → 0,08; Attack 63 %: 7,72 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_q_4 | sprung | 0,13 | – | Attack 63 %: 2,23 → 2,21; Release 50 %: 0,00 → 0,00; Attack 63 %: 2,14 → 2,10; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_tief | sprung | 0,42 | – | Attack 63 %: 9,25 → 8,85; Release 50 %: 192,59 → 200,45; Attack 63 %: 9,39 → 8,68; Release 50 %: 259,47 → 270,12 | 0 / 0 |
| d_dyn_12_p24 | kennlinie | 0,03 | 0,05 |  | 0 / 0 |
| d_dyn_12_p240 | kennlinie | 0,00 | 0,08 |  | 0 / 0 |
| d_dyn_12_p48 | kennlinie | 0,03 | 0,11 |  | 0 / 0 |
| d_dyn_12_p96 | kennlinie | 0,03 | 0,06 |  | 0 / 0 |
| d_dyn_m3_p24 | kennlinie | 0,02 | 0,04 |  | 0 / 0 |
| d_dyn_m3_p240 | kennlinie | 0,00 | 0,10 |  | 0 / 0 |
| d_dyn_m3_p48 | kennlinie | 0,03 | 0,03 |  | 0 / 0 |
| d_dyn_m3_p96 | kennlinie | 0,02 | 0,05 |  | 0 / 0 |
| d_hoch_24_p192 | kennlinie | 0,03 | 0,21 |  | 0 / 0 |
| d_hoch_24_p24 | kennlinie | 0,23 | 0,23 |  | 0 / 0 |
| d_hoch_24_p48 | kennlinie | 0,22 | 0,18 |  | 0 / 0 |
| d_hoch_24_p64 | kennlinie | 0,34 | 0,20 |  | 0 / 0 |
| d_hoch_24_p96 | kennlinie | 0,16 | 0,30 |  | 0 / 0 |
| d_hoch_48_p192 | kennlinie | 0,00 | 0,20 |  | 0 / 0 |
| d_hoch_48_p24 | kennlinie | 0,14 | 0,29 |  | 0 / 0 |
| d_hoch_48_p48 | kennlinie | 0,28 | 0,10 |  | 0 / 0 |
| d_hoch_48_p64 | kennlinie | 0,22 | 0,27 |  | 0 / 0 |
| d_hoch_48_p96 | kennlinie | 0,03 | 0,34 |  | 0 / 0 |
| d_hoch_6_p192 | kennlinie | 0,00 | 0,11 |  | 0 / 0 |
| d_hoch_6_p24 | kennlinie | 0,12 | 0,08 |  | 0 / 0 |
| d_hoch_6_p48 | kennlinie | 0,07 | 0,08 |  | 0 / 0 |
| d_hoch_6_p64 | kennlinie | 0,06 | 0,09 |  | 0 / 0 |
| d_hoch_6_p96 | kennlinie | 0,02 | 0,17 |  | 0 / 0 |
| d_hoch_p12 | kennlinie | 0,52 | 0,60 |  | 0 / 0 |
| d_hoch_p24 | kennlinie | 0,42 | 0,38 |  | 0 / 0 |
| d_hoch_p240 | kennlinie | 0,10 | 0,41 |  | 0 / 0 |
| d_hoch_p4 | kennlinie | 1,63 | 1,55 |  | 0 / 0 |
| d_hoch_p48 | kennlinie | 0,18 | 0,40 |  | 0 / 0 |
| d_hoch_p96 | kennlinie | 0,38 | 0,41 |  | 0 / 0 |
| d_q0p3_p12 | kennlinie | 0,10 | 0,14 |  | 0 / 0 |
| d_q0p3_p24 | kennlinie | 0,05 | 0,06 |  | 0 / 0 |
| d_q0p3_p240 | kennlinie | 0,09 | 0,12 |  | 0 / 0 |
| d_q0p3_p4 | kennlinie | 0,19 | 0,66 |  | 0 / 0 |
| d_q0p3_p48 | kennlinie | 0,05 | 0,07 |  | 0 / 0 |
| d_q0p3_p96 | kennlinie | 0,08 | 0,09 |  | 0 / 0 |
| d_q0p3_p960 | kennlinie | 0,08 | 0,54 |  | 0 / 0 |
| d_q1_p12 | kennlinie | 0,05 | 0,25 |  | 0 / 0 |
| d_q1_p120 | kennlinie | 0,01 | 0,33 |  | 0 / 0 |
| d_q1_p16 | kennlinie | 0,01 | 0,04 |  | 0 / 0 |
| d_q1_p160 | kennlinie | 0,01 | 0,15 |  | 0 / 0 |
| d_q1_p20 | kennlinie | 0,02 | 0,04 |  | 0 / 0 |
| d_q1_p24 | kennlinie | 0,02 | 0,02 |  | 0 / 0 |
| d_q1_p240 | kennlinie | 0,01 | 0,27 |  | 0 / 0 |
| d_q1_p28 | kennlinie | 0,02 | 0,02 |  | 0 / 0 |
| d_q1_p32 | kennlinie | 0,02 | 0,05 |  | 0 / 0 |
| d_q1_p36 | kennlinie | 0,02 | 0,03 |  | 0 / 0 |
| d_q1_p4 | kennlinie | 0,02 | 0,42 |  | 0 / 0 |
| d_q1_p40 | kennlinie | 0,04 | 0,06 |  | 0 / 0 |
| d_q1_p44 | kennlinie | 0,04 | 0,03 |  | 0 / 0 |
| d_q1_p48 | kennlinie | 0,03 | 0,04 |  | 0 / 0 |
| d_q1_p480 | kennlinie | 0,01 | 0,61 |  | 0 / 0 |
| d_q1_p52 | kennlinie | 0,05 | 0,07 |  | 0 / 0 |
| d_q1_p60 | kennlinie | 0,03 | 0,09 |  | 0 / 0 |
| d_q1_p68 | kennlinie | 0,02 | 0,06 |  | 0 / 0 |
| d_q1_p8 | kennlinie | 0,02 | 0,15 |  | 0 / 0 |
| d_q1_p80 | kennlinie | 0,02 | 0,09 |  | 0 / 0 |
| d_q1_p96 | kennlinie | 0,02 | 0,04 |  | 0 / 0 |
| d_q1_p960 | kennlinie | 0,01 | 0,49 |  | 0 / 0 |
| d_q4_p24 | kennlinie | 0,00 | 0,02 |  | 0 / 0 |
| d_q4_p32 | kennlinie | 0,01 | 0,05 |  | 0 / 0 |
| d_q4_p36 | kennlinie | 0,02 | 0,06 |  | 0 / 0 |
| d_q4_p40 | kennlinie | 0,02 | 0,11 |  | 0 / 0 |
| d_q4_p44 | kennlinie | 0,02 | 0,11 |  | 0 / 0 |
| d_q4_p48 | kennlinie | 0,02 | 0,01 |  | 0 / 0 |
| d_q4_p52 | kennlinie | 0,02 | 0,15 |  | 0 / 0 |
| d_q4_p56 | kennlinie | 0,02 | 0,15 |  | 0 / 0 |
| d_q4_p64 | kennlinie | 0,02 | 0,09 |  | 0 / 0 |
| d_q4_p96 | kennlinie | 0,00 | 0,20 |  | 0 / 0 |
| d_tief_24_p12 | kennlinie | 0,02 | 0,28 |  | 0 / 0 |
| d_tief_24_p24 | kennlinie | 0,16 | 0,20 |  | 0 / 0 |
| d_tief_24_p32 | kennlinie | 0,31 | 0,22 |  | 0 / 0 |
| d_tief_24_p48 | kennlinie | 0,22 | 0,25 |  | 0 / 0 |
| d_tief_24_p96 | kennlinie | 0,23 | 0,22 |  | 0 / 0 |
| d_tief_48_p12 | kennlinie | 0,00 | 0,28 |  | 0 / 0 |
| d_tief_48_p24 | kennlinie | 0,03 | 0,23 |  | 0 / 0 |
| d_tief_48_p32 | kennlinie | 0,12 | 0,24 |  | 0 / 0 |
| d_tief_48_p48 | kennlinie | 0,28 | 0,15 |  | 0 / 0 |
| d_tief_48_p96 | kennlinie | 0,14 | 0,28 |  | 0 / 0 |
| d_tief_6_p12 | kennlinie | 0,01 | 0,12 |  | 0 / 0 |
| d_tief_6_p24 | kennlinie | 0,02 | 0,05 |  | 0 / 0 |
| d_tief_6_p32 | kennlinie | 0,03 | 0,07 |  | 0 / 0 |
| d_tief_6_p48 | kennlinie | 0,06 | 0,10 |  | 0 / 0 |
| d_tief_6_p96 | kennlinie | 0,12 | 0,08 |  | 0 / 0 |
| d_tief_p12 | kennlinie | 0,15 | 0,47 |  | 0 / 0 |
| d_tief_p24 | kennlinie | 0,38 | 0,41 |  | 0 / 0 |
| d_tief_p240 | kennlinie | 0,44 | 0,57 |  | 0 / 0 |
| d_tief_p48 | kennlinie | 0,17 | 0,45 |  | 0 / 0 |
| d_tief_p96 | kennlinie | 0,42 | 0,38 |  | 0 / 0 |
| d_tief_p960 | kennlinie | 0,58 | 0,41 |  | 0 / 0 |
| f_2000_8000_p12 | kennlinie | 0,09 | 0,51 |  | 0 / 0 |
| f_2000_8000_p48 | kennlinie | 0,51 | 0,28 |  | 0 / 0 |
| f_400_2500_p12 | kennlinie | 0,02 | 0,08 |  | 0 / 0 |
| f_400_2500_p120 | kennlinie | 0,20 | 0,38 |  | 0 / 0 |
| f_400_2500_p16 | kennlinie | 0,02 | 0,04 |  | 0 / 0 |
| f_400_2500_p160 | kennlinie | 0,16 | 0,46 |  | 0 / 0 |
| f_400_2500_p20 | kennlinie | 0,02 | 0,08 |  | 0 / 0 |
| f_400_2500_p240 | kennlinie | 0,10 | 0,59 |  | 0 / 0 |
| f_400_2500_p32 | kennlinie | 0,33 | 0,48 |  | 0 / 0 |
| f_400_2500_p4 | kennlinie | 0,02 | 0,32 |  | 0 / 0 |
| f_400_2500_p48 | kennlinie | 0,52 | 0,29 |  | 0 / 0 |
| f_400_2500_p480 | kennlinie | 0,01 | 0,36 |  | 0 / 0 |
| f_400_2500_p60 | kennlinie | 0,51 | 0,59 |  | 0 / 0 |
| f_400_2500_p8 | kennlinie | 0,02 | 0,18 |  | 0 / 0 |
| f_400_2500_p96 | kennlinie | 0,27 | 0,50 |  | 0 / 0 |
| f_voll_p12 | kennlinie | 0,04 | 0,26 |  | 0 / 0 |
| f_voll_p24 | kennlinie | 0,04 | 0,08 |  | 0 / 0 |
| f_voll_p240 | kennlinie | 0,12 | 1,07 |  | 0 / 0 |
| f_voll_p4 | kennlinie | 0,04 | 1,98 |  | 0 / 0 |
| f_voll_p48 | kennlinie | 0,10 | 0,07 |  | 0 / 0 |
| f_voll_p96 | kennlinie | 0,18 | 0,29 |  | 0 / 0 |
| f_voll_p960 | kennlinie | 0,00 | 0,45 |  | 0 / 0 |
| h_band_1000_0 | obertoene | 0,06 | – | THD bei -38 dBFS: -79,5 → -178,8 dB; THD bei -34 dBFS: -73,3 → -176,7 dB; THD bei -10 dBFS: -122,6 → -173,1 dB | 0 / 0 |
| h_band_1000_50 | obertoene | 0,01 | – | THD bei -38 dBFS: -108,2 → -178,6 dB; THD bei -34 dBFS: -102,6 → -176,6 dB; THD bei -10 dBFS: -147,7 → -173,1 dB | 0 / 0 |
| h_band_1000_50_dyn_12 | obertoene | 0,01 | – | THD bei -38 dBFS: -108,2 → -179,5 dB; THD bei -34 dBFS: -102,6 → -181,2 dB; THD bei -10 dBFS: -159,6 → -182,9 dB | 0 / 0 |
| h_band_100_0 | obertoene | 0,23 | – | THD bei -38 dBFS: -48,0 → -168,5 dB; THD bei -34 dBFS: -42,1 → -165,1 dB; THD bei -10 dBFS: -96,0 → -161,3 dB | 0 / 0 |
| h_band_100_50 | obertoene | 0,05 | – | THD bei -38 dBFS: -79,0 → -168,6 dB; THD bei -34 dBFS: -73,5 → -165,0 dB; THD bei -10 dBFS: -136,7 → -161,3 dB | 0 / 0 |
| h_band_5000_0 | obertoene | 0,06 | – | THD bei -38 dBFS: -106,5 → -207,8 dB; THD bei -34 dBFS: -100,0 → -179,0 dB; THD bei -10 dBFS: -137,7 → -189,3 dB | 0 / 0 |
| h_band_5000_50 | obertoene | 0,03 | – | THD bei -38 dBFS: -125,7 → -203,1 dB; THD bei -34 dBFS: -119,2 → -178,8 dB; THD bei -10 dBFS: -151,2 → -189,3 dB | 0 / 0 |
| h_spektral_1000_0 | obertoene | 0,13 | – | THD bei -38 dBFS: -101,5 → -98,5 dB; THD bei -34 dBFS: -87,9 → -86,2 dB; THD bei -10 dBFS: -77,9 → -77,8 dB | 5120 / 4096 |
| h_spektral_1000_50 | obertoene | 0,14 | – | THD bei -38 dBFS: -102,6 → -101,4 dB; THD bei -34 dBFS: -88,1 → -88,1 dB; THD bei -10 dBFS: -77,9 → -77,9 dB | 5120 / 4096 |
| h_spektral_100_0 | obertoene | 0,55 | – | THD bei -38 dBFS: -82,4 → -85,4 dB; THD bei -34 dBFS: -70,7 → -68,4 dB; THD bei -10 dBFS: -57,3 → -58,4 dB | 5120 / 4096 |
| h_spektral_100_50 | obertoene | 0,55 | – | THD bei -38 dBFS: -82,1 → -88,2 dB; THD bei -34 dBFS: -70,8 → -70,2 dB; THD bei -10 dBFS: -57,7 → -58,5 dB | 5120 / 4096 |
| h_spektral_5000_0 | obertoene | 0,11 | – | THD bei -38 dBFS: -113,7 → -111,1 dB; THD bei -34 dBFS: -101,2 → -98,8 dB; THD bei -10 dBFS: -90,5 → -90,4 dB | 5120 / 4096 |
| h_spektral_5000_50 | obertoene | 0,12 | – | THD bei -38 dBFS: -115,2 → -113,8 dB; THD bei -34 dBFS: -101,6 → -100,6 dB; THD bei -10 dBFS: -90,5 → -90,5 dB | 5120 / 4096 |
| k1_dyn_1 | kennlinie | 0,01 | – |  | 0 / 0 |
| k1_dyn_12 | kennlinie | 0,01 | – |  | 0 / 0 |
| k1_dyn_18 | kennlinie | 0,02 | – |  | 0 / 0 |
| k1_dyn_2 | kennlinie | 0,01 | – |  | 0 / 0 |
| k1_dyn_24 | kennlinie | 0,03 | – |  | 0 / 0 |
| k1_dyn_3 | kennlinie | 0,01 | – |  | 0 / 0 |
| k1_dyn_30 | kennlinie | 0,04 | – |  | 0 / 0 |
| k1_dyn_6 | kennlinie | 0,01 | – |  | 0 / 0 |
| k1_dyn_9 | kennlinie | 0,01 | – |  | 0 / 0 |
| k1_dyn_m1 | kennlinie | 0,00 | – |  | 0 / 0 |
| k1_dyn_m12 | kennlinie | 0,01 | – |  | 0 / 0 |
| k1_dyn_m18 | kennlinie | 0,02 | – |  | 0 / 0 |
| k1_dyn_m2 | kennlinie | 0,01 | – |  | 0 / 0 |
| k1_dyn_m24 | kennlinie | 0,03 | – |  | 0 / 0 |
| k1_dyn_m3 | kennlinie | 0,01 | – |  | 0 / 0 |
| k1_dyn_m30 | kennlinie | 0,04 | – |  | 0 / 0 |
| k1_dyn_m6 | kennlinie | 0,01 | – |  | 0 / 0 |
| k1_dyn_m9 | kennlinie | 0,01 | – |  | 0 / 0 |
| k2_dyn_6_schwelle_m10 | kennlinie | 0,01 | – |  | 0 / 0 |
| k2_dyn_6_schwelle_m20 | kennlinie | 0,01 | – |  | 0 / 0 |
| k2_dyn_6_schwelle_m30 | kennlinie | 0,01 | – |  | 0 / 0 |
| k2_dyn_6_schwelle_m60 | kennlinie | 0,01 | – |  | 0 / 0 |
| k2_dyn_m9_schwelle_m10 | kennlinie | 0,01 | – |  | 0 / 0 |
| k2_dyn_m9_schwelle_m20 | kennlinie | 0,01 | – |  | 0 / 0 |
| k2_dyn_m9_schwelle_m30 | kennlinie | 0,01 | – |  | 0 / 0 |
| k2_dyn_m9_schwelle_m60 | kennlinie | 0,01 | – |  | 0 / 0 |
| k3_gain_12_dyn_m6 | kennlinie | 0,01 | – |  | 0 / 0 |
| k3_gain_6_dyn_m12 | kennlinie | 0,01 | – |  | 0 / 0 |
| k3_gain_m6_dyn_9 | kennlinie | 0,01 | – |  | 0 / 0 |
| k4_f_100 | kennlinie | 0,06 | – |  | 0 / 0 |
| k4_f_12000 | kennlinie | 0,12 | – |  | 0 / 0 |
| k4_f_4000 | kennlinie | 0,00 | – |  | 0 / 0 |
| k4_q_0p3 | kennlinie | 0,01 | – |  | 0 / 0 |
| k4_q_10 | kennlinie | 0,01 | – |  | 0 / 0 |
| k4_q_4 | kennlinie | 0,01 | – |  | 0 / 0 |
| k5_hoch_shelf | kennlinie | 0,25 | – |  | 0 / 0 |
| k5_tief_shelf | kennlinie | 0,14 | – |  | 0 / 0 |
| k6_feld_auto | kennlinie | 0,01 | – |  | 0 / 0 |
| k6_schwelle_auto | kennlinie | 9,00 | – |  | 0 / 0 |
| k7_dynamik_aus | kennlinie | 0,00 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_0p1 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_0p2 | kennlinie | 0,07 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_0p3 | kennlinie | 0,07 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_0p5 | kennlinie | 0,07 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_0p71 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_1 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_10 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_1p41 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_2 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_4 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_dyn_m18_q_40 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_0p1 | kennlinie | 0,04 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_0p2 | kennlinie | 0,05 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_0p3 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_0p5 | kennlinie | 0,09 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_0p71 | kennlinie | 0,10 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_1 | kennlinie | 0,10 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_10 | kennlinie | 0,10 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_1p41 | kennlinie | 0,10 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_2 | kennlinie | 0,10 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_4 | kennlinie | 0,10 | – |  | 0 / 0 |
| k_knie_dyn_m30_q_40 | kennlinie | 0,10 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_0p1 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_0p2 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_0p3 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_0p5 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_0p71 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_1 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_10 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_1p41 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_2 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_4 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m3_q_40 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_0p1 | kennlinie | 0,01 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_0p2 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_0p3 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_0p5 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_0p71 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_1 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_10 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_1p41 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_2 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_4 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_dyn_m9_q_40 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_f_100 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_f_12000 | kennlinie | 0,12 | – |  | 0 / 0 |
| k_knie_f_30 | kennlinie | 0,15 | – |  | 0 / 0 |
| k_knie_f_300 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_f_3000 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_f_6000 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_hoch_12 | kennlinie | 0,26 | – |  | 0 / 0 |
| k_knie_hoch_24 | kennlinie | 0,18 | – |  | 0 / 0 |
| k_knie_hoch_48 | kennlinie | 0,17 | – |  | 0 / 0 |
| k_knie_hoch_6 | kennlinie | 0,16 | – |  | 0 / 0 |
| k_knie_hoch_q_0p4 | kennlinie | 0,37 | – |  | 0 / 0 |
| k_knie_hoch_q_1p2 | kennlinie | 0,16 | – |  | 0 / 0 |
| k_knie_tief_12 | kennlinie | 0,14 | – |  | 0 / 0 |
| k_knie_tief_24 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_tief_48 | kennlinie | 0,05 | – |  | 0 / 0 |
| k_knie_tief_6 | kennlinie | 0,04 | – |  | 0 / 0 |
| k_knie_tief_q_0p4 | kennlinie | 0,40 | – |  | 0 / 0 |
| k_knie_tief_q_1p2 | kennlinie | 0,05 | – |  | 0 / 0 |
| n_form_gain_6_halb | sprung | 0,13 | 0,10 | Release 50 %: 2,88 → 2,75; Attack 63 %: 295,17 → 276,97 | 0 / 0 |
| n_form_halb | sprung | 0,13 | 0,10 | Attack 63 %: 3,93 → 3,78; Release 50 %: 217,22 → 215,41 | 0 / 0 |
| n_form_halb_dyn_12 | sprung | 0,13 | 0,09 | Attack 63 %: 3,96 → 3,81; Release 50 %: 221,62 → 207,19 | 0 / 0 |
| n_form_voll | sprung | 0,22 | 0,02 | Attack 63 %: 3,40 → 3,45; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s0_latenz_band_dynamik | latenz | 0,00 | – |  | 0 / 0 |
| s0_latenz_hoch | latenz | 0,00 | – |  | 9216 / 8192 |
| s0_latenz_linear_mittel | latenz | 0,00 | – |  | 5120 / 9216 |
| s0_latenz_mittel | latenz | 0,00 | – |  | 5120 / 4096 |
| s0_latenz_natural | latenz | 0,00 | – |  | 5120 / 4416 |
| s0_latenz_niedrig | latenz | 0,00 | – |  | 3072 / 2048 |
| s1_kennlinie_dichte_0 | kennlinie | 0,07 | – |  | 5120 / 4096 |
| s1_kennlinie_dichte_100 | kennlinie | 0,85 | – |  | 5120 / 4096 |
| s1_kennlinie_dichte_50 | kennlinie | 0,02 | – |  | 5120 / 4096 |
| s2_aufloesung_hoch | sprung | 0,00 | – | Attack 63 %: 32,82 → 3,97; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,4 dB | 9216 / 8192 |
| s2_aufloesung_niedrig | sprung | 0,03 | – | Attack 63 %: 15,51 → 30,64; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 13,6 dB | 3072 / 2048 |
| s2_dichte_0 | sprung | 0,01 | – | Attack 63 %: 38,07 → 23,45; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 28,1 dB | 5120 / 4096 |
| s2_dichte_100 | sprung | 0,01 | – | Attack 63 %: 4,40 → 19,55; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 29,9 dB | 5120 / 4096 |
| s2_dichte_25 | sprung | 0,01 | – | Attack 63 %: 44,72 → 24,91; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,2 dB | 5120 / 4096 |
| s2_dichte_50 | sprung | 0,01 | – | Attack 63 %: 33,23 → 24,57; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 13,3 dB | 5120 / 4096 |
| s2_dichte_75 | sprung | 0,01 | – | Attack 63 %: 19,17 → 24,33; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 19,8 dB | 5120 / 4096 |
| s2_dyn_12 | sprung | 0,01 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 3,83 → 3,92; Verlauf im Übergang bis 25,4 dB | 5120 / 4096 |
| s2_dyn_m3 | sprung | 0,00 | – | Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,7 dB | 5120 / 4096 |
| s2_dyn_m30 | sprung | 0,04 | – | Attack 63 %: 31,40 → 34,66; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,3 dB | 5120 / 4096 |
| s2_f_100 | sprung | 5,10 | 5,10 | Attack 63 %: 28,59 → 19,60; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 3,4 dB | 5120 / 4096 |
| s2_f_4000 | sprung | 0,00 | – | Attack 63 %: 1,95 → 17,95; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 24,0 dB | 5120 / 4096 |
| s2_feld_auto | sprung | 0,01 | – | Attack 63 %: 5,19 → 1,72; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,9 dB | 5120 / 4096 |
| s2_hoehe_0 | sprung | 0,01 | – | Attack 63 %: 6,36 → 0,79; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 26,0 dB | 5120 / 4096 |
| s2_hoehe_m28 | sprung | 0,01 | – | Attack 63 %: 22,84 → 40,44; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,6 dB | 5120 / 4096 |
| s2_hoehe_m35 | sprung | 0,01 | – | Attack 63 %: 18,86 → 41,21; Release 50 %: 154,44 → 141,50; Verlauf im Übergang bis 4,8 dB | 5120 / 4096 |
| s2_neigung | sprung | 0,01 | – | Attack 63 %: 34,90 → 24,77; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 11,9 dB | 5120 / 4096 |
| s2_q_0p3 | sprung | 0,00 | – | Attack 63 %: 29,20 → 24,38; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 28,5 dB | 5120 / 4096 |
| s2_q_4 | sprung | 0,11 | – | Attack 63 %: 32,18 → 28,25; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,0 dB | 5120 / 4096 |
| s2_ton_p16 | sprung | 0,11 | – | Attack 63 %: 9,05 → 58,22; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 2,5 dB | 5120 / 4096 |
| s2_ton_p160 | sprung | 0,22 | – | Verlauf im Übergang bis 0,9 dB | 5120 / 4096 |
| s2_ton_p32 | sprung | 0,00 | – | Attack 63 %: 22,33 → 33,54; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 25,5 dB | 5120 / 4096 |
| s2_ton_p68 | sprung | 0,00 | – | Attack 63 %: 46,16 → 26,78; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 10,0 dB | 5120 / 4096 |
| s2_zeiten_0 | sprung | 0,01 | – | Attack 63 %: 10,99 → 1,51; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,5 dB | 5120 / 4096 |
| s2_zeiten_100 | sprung | 0,01 | – | Attack 63 %: 199,17 → 179,97; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,3 dB | 5120 / 4096 |
| s3_zweiter_ton_1050_m36 | sprung | 0,01 | – | Attack 63 %: 0,49 → 0,61; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 10,1 dB | 5120 / 4096 |
| s3_zweiter_ton_1100_m50 | sprung | 0,01 | – | Attack 63 %: 2,26 → 1,60; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 10,4 dB | 5120 / 4096 |
| s3_zweiter_ton_1300_m36 | sprung | 0,01 | – | Attack 63 %: 0,49 → 0,58; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 6,0 dB | 5120 / 4096 |
| s4_neigung_an_p12 | kennlinie | 0,30 | – |  | 5120 / 4096 |
| s4_neigung_an_p192 | kennlinie | 0,59 | – |  | 5120 / 4096 |
| s4_neigung_an_p48 | kennlinie | 0,41 | – |  | 5120 / 4096 |
| s4_neigung_aus_p12 | kennlinie | 0,38 | – |  | 5120 / 4096 |
| s4_neigung_aus_p192 | kennlinie | 0,49 | – |  | 5120 / 4096 |
| s4_neigung_aus_p48 | kennlinie | 0,29 | – |  | 5120 / 4096 |
| s5_flach_feld_auto | sprung | 6,17 | 6,17 | Release 50 %: 0,00 → 0,00; Attack 63 %: 0,20 → 0,20; Verlauf im Übergang bis 4,5 dB | 5120 / 4096 |
| s5_flach_feld_auto_band | sprung | 3,54 | 1,80 | Release 50 %: 0,00 → 0,00; Attack 63 %: 0,19 → 0,19 | 0 / 0 |
| s5_flach_schwelle_m60 | sprung | 1,48 | 1,48 | Release 50 %: 0,00 → 0,00; Attack 63 %: 0,19 → 0,20; Verlauf im Übergang bis 3,6 dB | 5120 / 4096 |
| s7_tief_shelf | sprung | 0,29 | – | Attack 63 %: 22,41 → 22,01; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,9 dB | 5120 / 4096 |
| s_auto_aus_stille | sprung | 0,01 | – | Release 50 %: 0,17 → 0,16; Verlauf im Übergang bis 11,1 dB | 5120 / 4096 |
| s_gewicht_q0p3_p16 | sprung | 0,01 | – | Release 50 %: 0,09 → 0,10; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,4 dB | 5120 / 4096 |
| s_gewicht_q0p3_p160 | sprung | 0,02 | – | Attack 63 %: 2,06 → 15,55; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 27,8 dB | 5120 / 4096 |
| s_gewicht_q0p3_p24 | sprung | 0,02 | – | Release 50 %: 0,15 → 0,16; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,0 dB | 5120 / 4096 |
| s_gewicht_q0p3_p240 | sprung | 0,00 | – | Attack 63 %: 2,45 → 12,71; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,2 dB | 5120 / 4096 |
| s_gewicht_q0p3_p36 | sprung | 0,01 | – | Release 50 %: 0,26 → 0,28; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,9 dB | 5120 / 4096 |
| s_gewicht_q0p3_p4 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_q0p3_p48 | sprung | 0,00 | – | Release 50 %: 0,41 → 0,39; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 25,6 dB | 5120 / 4096 |
| s_gewicht_q0p3_p480 | sprung | 0,24 | – | Verlauf im Übergang bis 20,1 dB | 5120 / 4096 |
| s_gewicht_q0p3_p64 | sprung | 0,01 | – | Attack 63 %: 0,63 → 0,64; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 31,0 dB | 5120 / 4096 |
| s_gewicht_q0p3_p8 | sprung | 0,01 | – | Release 50 %: 0,05 → 0,05; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,4 dB | 5120 / 4096 |
| s_gewicht_q0p3_p96 | sprung | 0,01 | – | Attack 63 %: 2,63 → 1,42; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 27,4 dB | 5120 / 4096 |
| s_gewicht_q0p3_p960 | sprung | 0,00 | – | Verlauf im Übergang bis 0,6 dB | 5120 / 4096 |
| s_gewicht_q1_p12 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_q1_p120 | sprung | 0,00 | – | Release 50 %: 1,12 → 1,14; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,7 dB | 5120 / 4096 |
| s_gewicht_q1_p16 | sprung | 0,02 | – | Release 50 %: 0,13 → 0,11; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 38,6 dB | 5120 / 4096 |
| s_gewicht_q1_p160 | sprung | 0,30 | – | Release 50 %: 1,46 → 1,41; Verlauf im Übergang bis 17,1 dB | 5120 / 4096 |
| s_gewicht_q1_p192 | sprung | 0,00 | – | Verlauf im Übergang bis 14,0 dB | 5120 / 4096 |
| s_gewicht_q1_p20 | sprung | 0,00 | – | Release 50 %: 0,15 → 0,14; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 42,9 dB | 5120 / 4096 |
| s_gewicht_q1_p24 | sprung | 0,01 | – | Release 50 %: 0,15 → 0,16; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,3 dB | 5120 / 4096 |
| s_gewicht_q1_p240 | sprung | 0,00 | – | Verlauf im Übergang bis 0,4 dB | 5120 / 4096 |
| s_gewicht_q1_p28 | sprung | 0,01 | – | Release 50 %: 0,18 → 0,18; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,7 dB | 5120 / 4096 |
| s_gewicht_q1_p32 | sprung | 0,00 | – | Release 50 %: 0,21 → 0,22; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,0 dB | 5120 / 4096 |
| s_gewicht_q1_p320 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_q1_p36 | sprung | 0,00 | – | Release 50 %: 0,24 → 0,27; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,6 dB | 5120 / 4096 |
| s_gewicht_q1_p40 | sprung | 0,00 | – | Release 50 %: 0,29 → 0,32; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,6 dB | 5120 / 4096 |
| s_gewicht_q1_p44 | sprung | 0,01 | – | Release 50 %: 0,33 → 0,35; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 35,0 dB | 5120 / 4096 |
| s_gewicht_q1_p48 | sprung | 0,01 | – | Release 50 %: 0,39 → 0,40; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,5 dB | 5120 / 4096 |
| s_gewicht_q1_p480 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_q1_p52 | sprung | 0,01 | – | Release 50 %: 0,41 → 0,44; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,0 dB | 5120 / 4096 |
| s_gewicht_q1_p60 | sprung | 0,01 | – | Release 50 %: 0,50 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 19,1 dB | 5120 / 4096 |
| s_gewicht_q1_p68 | sprung | 0,01 | – | Release 50 %: 0,57 → 0,57; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,5 dB | 5120 / 4096 |
| s_gewicht_q1_p8 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_q1_p80 | sprung | 0,01 | – | Release 50 %: 0,72 → 0,70; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,5 dB | 5120 / 4096 |
| s_gewicht_q1_p96 | sprung | 0,01 | – | Release 50 %: 0,91 → 0,87; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,8 dB | 5120 / 4096 |
| s_gewicht_q4_p36 | sprung | 0,00 | – | Release 50 %: 0,26 → 0,30; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 27,3 dB | 5120 / 4096 |
| s_gewicht_q4_p40 | sprung | 0,00 | – | Release 50 %: 0,25 → 0,27; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,5 dB | 5120 / 4096 |
| s_gewicht_q4_p44 | sprung | 0,02 | – | Release 50 %: 0,25 → 0,27; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 19,8 dB | 5120 / 4096 |
| s_gewicht_q4_p48 | sprung | 0,11 | – | Release 50 %: 0,35 → 0,40; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 49,5 dB | 5120 / 4096 |
| s_gewicht_q4_p52 | sprung | 0,02 | – | Release 50 %: 0,41 → 0,37; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 27,1 dB | 5120 / 4096 |
| s_gewicht_q4_p56 | sprung | 0,02 | – | Release 50 %: 0,40 → 0,41; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,0 dB | 5120 / 4096 |
| s_gewicht_q4_p64 | sprung | 0,01 | – | Release 50 %: 0,52 → 0,50; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,2 dB | 5120 / 4096 |
| s_gewicht_tief_p16 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_tief_p192 | sprung | 0,30 | – | Attack 63 %: 6,96 → 1,80; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 30,6 dB | 5120 / 4096 |
| s_gewicht_tief_p24 | sprung | 0,95 | – | Verlauf im Übergang bis 17,5 dB | 5120 / 4096 |
| s_gewicht_tief_p32 | sprung | 0,95 | – | Release 50 %: 0,29 → 0,21; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,3 dB | 5120 / 4096 |
| s_gewicht_tief_p40 | sprung | 0,15 | – | Release 50 %: 0,31 → 0,31; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 18,9 dB | 5120 / 4096 |
| s_gewicht_tief_p48 | sprung | 0,00 | – | Release 50 %: 0,39 → 0,41; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,9 dB | 5120 / 4096 |
| s_gewicht_tief_p480 | sprung | 0,07 | – | Attack 63 %: 7,90 → 4,86; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 43,8 dB | 5120 / 4096 |
| s_gewicht_tief_p64 | sprung | 0,33 | – | Release 50 %: 0,56 → 0,61; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 38,3 dB | 5120 / 4096 |
| s_gewicht_tief_p96 | sprung | 0,58 | – | Attack 63 %: 0,93 → 0,99; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 38,8 dB | 5120 / 4096 |
| s_gewicht_tief_p960 | sprung | 2,10 | – | Attack 63 %: 19,43 → 9,79; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 31,8 dB | 5120 / 4096 |
| s_neben_aufloesung_hoch_a | sprung | 0,15 | 0,15 | Attack 63 %: 3,83 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 11,7 dB | 9216 / 8192 |
| s_neben_aufloesung_hoch_b | sprung | 0,14 | 0,14 | Attack 63 %: 6,12 → 0,48; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,2 dB | 9216 / 8192 |
| s_neben_aufloesung_hoch_c | sprung | 0,11 | 0,11 | Attack 63 %: 6,53 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,9 dB | 9216 / 8192 |
| s_neben_aufloesung_hoch_d | sprung | 1,90 | 1,90 | Attack 63 %: 15,32 → 0,48; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 13,1 dB | 9216 / 8192 |
| s_neben_aufloesung_hoch_e | sprung | 0,11 | 0,11 | Attack 63 %: 7,95 → 0,48; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 35,0 dB | 9216 / 8192 |
| s_neben_aufloesung_niedrig_a | sprung | 1,88 | 1,88 | Attack 63 %: 7,16 → 13,91; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 40,1 dB | 3072 / 2048 |
| s_neben_aufloesung_niedrig_b | sprung | 0,26 | 0,26 | Attack 63 %: 6,62 → 16,68; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 24,1 dB | 3072 / 2048 |
| s_neben_aufloesung_niedrig_c | sprung | 6,12 | 6,12 | Attack 63 %: 7,37 → 14,61; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 29,1 dB | 3072 / 2048 |
| s_neben_aufloesung_niedrig_d | sprung | 0,05 | 0,05 | Attack 63 %: 5,46 → 16,64; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,0 dB | 3072 / 2048 |
| s_neben_aufloesung_niedrig_e | sprung | 0,06 | 0,06 | Attack 63 %: 1,33 → 2,59; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,1 dB | 3072 / 2048 |
| s_neben_band_a | sprung | 4,17 | 0,47 | Attack 63 %: 2,90 → 2,93; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s_neben_band_b | sprung | 1,30 | 0,49 | Attack 63 %: 2,81 → 2,84; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s_neben_band_c | sprung | 0,59 | 0,34 | Attack 63 %: 2,40 → 2,41; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s_neben_band_d | sprung | 0,60 | 0,22 | Attack 63 %: 1,87 → 1,86; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s_neben_band_e | sprung | 0,34 | 0,06 | Attack 63 %: 0,81 → 0,80; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s_neben_dichte_0_pegel_0_a | sprung | 0,50 | 0,50 | Attack 63 %: 0,49 → 0,50; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,2 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_0_b | sprung | 0,42 | 0,42 | Attack 63 %: 0,69 → 0,67; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,3 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_0_c | sprung | 1,37 | 1,37 | Attack 63 %: 0,84 → 0,81; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 18,1 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_0_d | sprung | 0,39 | 0,39 | Attack 63 %: 0,60 → 0,89; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,5 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_0_e | sprung | 0,38 | 0,38 | Attack 63 %: 0,50 → 0,85; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 19,3 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m10_a | sprung | 0,04 | 0,04 | Attack 63 %: 11,25 → 1,52; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,0 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m10_b | sprung | 0,05 | 0,05 | Attack 63 %: 15,97 → 1,28; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 10,3 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m10_c | sprung | 4,33 | 4,33 | Attack 63 %: 13,96 → 1,66; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 11,5 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m10_d | sprung | 0,04 | 0,04 | Attack 63 %: 37,15 → 1,48; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 25,1 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m10_e | sprung | 0,04 | 0,04 | Attack 63 %: 15,55 → 1,03; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,9 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m20_a | sprung | 0,36 | 0,36 | Attack 63 %: 21,37 → 11,38; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,3 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m20_b | sprung | 0,06 | 0,06 | Attack 63 %: 21,32 → 11,62; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 5,2 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m20_c | sprung | 7,96 | 7,96 | Attack 63 %: 20,89 → 15,53; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 13,7 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m20_d | sprung | 0,07 | 0,07 | Attack 63 %: 16,51 → 10,16; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,2 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m20_e | sprung | 0,07 | 0,07 | Attack 63 %: 10,09 → 2,86; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,8 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m30_a | sprung | 2,99 | 2,99 | Attack 63 %: 11,64 → 26,96; Release 50 %: 0,90 → 0,98; Verlauf im Übergang bis 4,4 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m30_b | sprung | 2,97 | 2,97 | Attack 63 %: 11,43 → 26,92; Release 50 %: 1,06 → 0,96; Verlauf im Übergang bis 9,6 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m30_c | sprung | 5,35 | 5,35 | Attack 63 %: 14,86 → 15,67; Release 50 %: 4,69 → 4,56; Verlauf im Übergang bis 21,4 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m30_d | sprung | 3,41 | 3,41 | Attack 63 %: 14,97 → 16,54; Release 50 %: 1,86 → 1,82; Verlauf im Übergang bis 17,8 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m30_e | sprung | 0,39 | 0,39 | Release 50 %: 3,33 → 1,11; Attack 63 %: 94,88 → 2,80; Verlauf im Übergang bis 4,5 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_0_a | sprung | 0,35 | 0,35 | Attack 63 %: 0,49 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 19,4 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_0_b | sprung | 0,78 | 0,78 | Attack 63 %: 0,68 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,8 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_0_c | sprung | 0,54 | 0,54 | Attack 63 %: 0,56 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,8 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_0_d | sprung | 2,14 | 2,14 | Attack 63 %: 0,49 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,3 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_0_e | sprung | 0,50 | 0,50 | Attack 63 %: 0,48 → 0,47; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,5 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m10_a | sprung | 0,09 | 0,09 | Release 50 %: 0,47 → 0,46; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,7 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m10_b | sprung | 2,82 | 2,82 | Release 50 %: 0,47 → 0,46; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 13,7 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m10_c | sprung | 0,48 | 0,48 | Release 50 %: 0,45 → 0,48; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 29,2 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m10_d | sprung | 2,22 | 2,22 | Attack 63 %: 7,26 → 1,44; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,5 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m10_e | sprung | 0,75 | 0,75 | Release 50 %: 0,46 → 0,45; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,9 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m20_a | sprung | 1,78 | 1,78 | Attack 63 %: 14,66 → 6,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,6 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m20_b | sprung | 7,85 | 7,85 | Attack 63 %: 14,32 → 6,17; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 25,5 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m20_c | sprung | 0,46 | 0,46 | Attack 63 %: 14,22 → 8,30; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,2 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m20_d | sprung | 3,34 | 3,34 | Attack 63 %: 9,46 → 18,46; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,1 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m20_e | sprung | 0,90 | 0,90 | Release 50 %: 0,69 → 3,90; Attack 63 %: 0,00 → 0,00; Verlauf im Übergang bis 32,1 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m30_a | sprung | 3,89 | 3,89 | Attack 63 %: 7,63 → 24,43; Release 50 %: 0,58 → 0,74; Verlauf im Übergang bis 6,5 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m30_b | sprung | 5,07 | 5,07 | Attack 63 %: 7,49 → 24,40; Release 50 %: 1,00 → 0,74; Verlauf im Übergang bis 11,8 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m30_c | sprung | 3,39 | 3,39 | Attack 63 %: 8,79 → 15,40; Release 50 %: 1,29 → 1,47; Verlauf im Übergang bis 10,9 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m30_d | sprung | 3,98 | 3,98 | Attack 63 %: 5,77 → 6,72; Release 50 %: 5,64 → 11,34; Verlauf im Übergang bis 19,1 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m30_e | sprung | 3,28 | 3,28 | Release 50 %: 0,48 → 0,50; Attack 63 %: 95,16 → 95,47; Verlauf im Übergang bis 8,7 dB | 5120 / 4096 |
| s_neben_dichte_25_pegel_m10_a | sprung | 0,28 | 0,28 | Attack 63 %: 10,66 → 1,50; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,3 dB | 5120 / 4096 |
| s_neben_dichte_25_pegel_m10_b | sprung | 0,34 | 0,34 | Attack 63 %: 13,48 → 1,33; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,9 dB | 5120 / 4096 |
| s_neben_dichte_25_pegel_m10_c | sprung | 1,78 | 1,78 | Attack 63 %: 14,17 → 1,55; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,1 dB | 5120 / 4096 |
| s_neben_dichte_25_pegel_m10_d | sprung | 0,33 | 0,33 | Attack 63 %: 31,25 → 1,56; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,0 dB | 5120 / 4096 |
| s_neben_dichte_25_pegel_m10_e | sprung | 0,26 | 0,26 | Attack 63 %: 14,87 → 0,97; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 24,4 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_0_a | sprung | 3,29 | 3,29 | Attack 63 %: 0,50 → 0,72; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 18,9 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_0_b | sprung | 3,40 | 3,40 | Attack 63 %: 0,50 → 0,50; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 25,0 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_0_c | sprung | 6,54 | 6,54 | Attack 63 %: 0,82 → 0,70; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,3 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_0_d | sprung | 0,22 | 0,22 | Attack 63 %: 0,68 → 0,64; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,0 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_0_e | sprung | 0,09 | 0,09 | Attack 63 %: 0,49 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,9 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m10_a | sprung | 2,04 | 2,04 | Attack 63 %: 7,70 → 1,19; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 30,7 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m10_b | sprung | 0,59 | 0,59 | Attack 63 %: 10,91 → 1,22; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 19,8 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m10_c | sprung | 0,20 | 0,20 | Attack 63 %: 10,02 → 1,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,1 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m10_d | sprung | 0,18 | 0,18 | Attack 63 %: 21,40 → 1,42; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,3 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m10_e | sprung | 0,20 | 0,20 | Attack 63 %: 12,81 → 1,04; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 38,6 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m20_a | sprung | 1,66 | 1,66 | Attack 63 %: 21,59 → 14,61; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 9,6 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m20_b | sprung | 1,96 | 1,96 | Attack 63 %: 21,36 → 11,82; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 7,1 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m20_c | sprung | 0,04 | 0,04 | Attack 63 %: 15,92 → 15,99; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 8,9 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m20_d | sprung | 1,19 | 1,19 | Attack 63 %: 15,61 → 13,52; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,4 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m20_e | sprung | 0,05 | 0,05 | Attack 63 %: 10,08 → 3,95; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 24,4 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m30_a | sprung | 1,75 | 1,75 | Attack 63 %: 11,81 → 27,00; Release 50 %: 0,57 → 0,83; Verlauf im Übergang bis 5,9 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m30_b | sprung | 3,12 | 3,12 | Attack 63 %: 11,56 → 26,96; Release 50 %: 0,87 → 0,72; Verlauf im Übergang bis 5,1 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m30_c | sprung | 1,35 | 1,35 | Attack 63 %: 14,78 → 15,55; Release 50 %: 1,73 → 1,96; Verlauf im Übergang bis 7,2 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m30_d | sprung | 0,95 | 0,95 | Attack 63 %: 14,19 → 16,30; Release 50 %: 0,46 → 20,42; Verlauf im Übergang bis 13,3 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m30_e | sprung | 2,83 | 2,83 | Release 50 %: 2,99 → 0,98; Attack 63 %: 94,85 → 95,20; Verlauf im Übergang bis 17,7 dB | 5120 / 4096 |
| s_neben_dichte_75_pegel_m10_a | sprung | 1,70 | 1,70 | Attack 63 %: 5,60 → 1,38; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,5 dB | 5120 / 4096 |
| s_neben_dichte_75_pegel_m10_b | sprung | 9,25 | 9,25 | Attack 63 %: 6,74 → 1,31; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,1 dB | 5120 / 4096 |
| s_neben_dichte_75_pegel_m10_c | sprung | 0,10 | 0,10 | Attack 63 %: 7,76 → 1,57; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,1 dB | 5120 / 4096 |
| s_neben_dichte_75_pegel_m10_d | sprung | 2,97 | 2,97 | Attack 63 %: 21,47 → 1,32; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,2 dB | 5120 / 4096 |
| s_neben_dichte_75_pegel_m10_e | sprung | 0,11 | 0,11 | Attack 63 %: 10,38 → 0,88; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,7 dB | 5120 / 4096 |
| s_neben_dyn_12_a | sprung | 3,13 | 3,13 | Release 50 %: 0,16 → 0,29; Release 50 %: 26,72 → 15,11; Verlauf im Übergang bis 12,6 dB | 5120 / 4096 |
| s_neben_dyn_12_b | sprung | 2,24 | 2,24 | Release 50 %: 17,15 → 15,06; Verlauf im Übergang bis 10,2 dB | 5120 / 4096 |
| s_neben_dyn_12_c | sprung | 0,16 | 0,16 | Release 50 %: 0,14 → 0,00; Release 50 %: 6,92 → 6,60; Verlauf im Übergang bis 8,0 dB | 5120 / 4096 |
| s_neben_dyn_12_d | sprung | 0,29 | 0,29 | Release 50 %: 7,73 → 7,74; Verlauf im Übergang bis 8,6 dB | 5120 / 4096 |
| s_neben_dyn_12_e | sprung | 0,01 | 0,01 | Release 50 %: 0,11 → 0,00; Release 50 %: 6,54 → 6,32; Verlauf im Übergang bis 24,7 dB | 5120 / 4096 |
| s_neben_f_250_a | sprung | 0,79 | 0,79 | Attack 63 %: 16,33 → 5,44; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 5,8 dB | 5120 / 4096 |
| s_neben_f_250_b | sprung | 0,74 | 0,74 | Attack 63 %: 16,52 → 5,18; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 11,0 dB | 5120 / 4096 |
| s_neben_f_250_c | sprung | 4,26 | 4,26 | Attack 63 %: 12,14 → 5,31; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 10,3 dB | 5120 / 4096 |
| s_neben_f_250_d | sprung | 0,25 | 0,25 | Attack 63 %: 15,60 → 13,14; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 35,5 dB | 5120 / 4096 |
| s_neben_f_250_e | sprung | 0,11 | 0,11 | Attack 63 %: 37,94 → 40,43; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 34,6 dB | 5120 / 4096 |
| s_neben_f_4000_a | sprung | 0,12 | 0,12 | Release 50 %: 0,10 → 0,11; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,7 dB | 5120 / 4096 |
| s_neben_f_4000_b | sprung | 0,05 | 0,05 | Release 50 %: 0,10 → 0,11; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,7 dB | 5120 / 4096 |
| s_neben_f_4000_c | sprung | 0,10 | 0,10 | Release 50 %: 0,11 → 0,12; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,6 dB | 5120 / 4096 |
| s_neben_f_4000_d | sprung | 0,05 | 0,05 | Release 50 %: 0,11 → 0,11; Attack 63 %: 0,00 → 0,00; Verlauf im Übergang bis 21,1 dB | 5120 / 4096 |
| s_neben_f_4000_e | sprung | 0,04 | 0,04 | Release 50 %: 0,11 → 0,11; Attack 63 %: 0,00 → 0,00; Verlauf im Übergang bis 28,7 dB | 5120 / 4096 |
| s_neben_feld_auto_a | sprung | 1,26 | 1,26 | Attack 63 %: 15,28 → 0,76; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,0 dB | 5120 / 4096 |
| s_neben_feld_auto_b | sprung | 2,43 | 2,43 | Attack 63 %: 14,96 → 0,88; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,5 dB | 5120 / 4096 |
| s_neben_feld_auto_c | sprung | 2,02 | 2,02 | Attack 63 %: 14,16 → 1,26; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 28,8 dB | 5120 / 4096 |
| s_neben_feld_auto_d | sprung | 0,55 | 0,55 | Attack 63 %: 11,90 → 0,66; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 19,5 dB | 5120 / 4096 |
| s_neben_feld_auto_e | sprung | 2,79 | 2,79 | Attack 63 %: 5,53 → 0,48; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 27,5 dB | 5120 / 4096 |
| s_schwelle_p16 | kennlinie | 0,33 | – |  | 5120 / 4096 |
| s_schwelle_p24 | kennlinie | 0,32 | – |  | 5120 / 4096 |
| s_schwelle_p32 | kennlinie | 0,38 | – |  | 5120 / 4096 |
| s_schwelle_p68 | kennlinie | 0,40 | – |  | 5120 / 4096 |
| s_schwelle_p96 | kennlinie | 0,28 | – |  | 5120 / 4096 |
| s_zeiten_0 | sprung | 0,01 | – | Attack 63 %: 0,49 → 0,41; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,4 dB | 5120 / 4096 |
| s_zeiten_100 | sprung | 0,02 | – | Attack 63 %: 146,01 → 40,04; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 30,5 dB | 5120 / 4096 |
| s_zeiten_50 | sprung | 0,01 | – | Attack 63 %: 1,40 → 0,46; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 28,9 dB | 5120 / 4096 |
| s_zeiten_aufloesung_hoch | sprung | 0,01 | – | Attack 63 %: 6,36 → 0,42; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 28,4 dB | 9216 / 8192 |
| s_zeiten_aufloesung_niedrig | sprung | 0,03 | – | Attack 63 %: 11,44 → 9,30; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 31,7 dB | 3072 / 2048 |
| x_durch_mit_kamm | sprung | 0,00 | 0,00 |  | 0 / 0 |
| z10_stoesse_100 | sprung | 1,28 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,45 → 1,42; Attack 63 %: 9,28 → 9,30; Release 50 %: 0,00 → 0,00; Attack 63 %: 33,23 → 33,27; Release 50 %: 0,00 → 0,00; Attack 63 %: 38,27 → 38,32; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z10_stoesse_50 | sprung | 1,10 | – | Attack 63 %: 0,47 → 0,47; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,28 → 3,34; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_0 | sprung | 0,22 | – | Attack 63 %: 1,01 → 1,09; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_10 | sprung | 0,15 | – | Attack 63 %: 1,02 → 1,10; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_100 | sprung | 0,15 | – | Attack 63 %: 38,23 → 38,28; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_25 | sprung | 0,15 | – | Attack 63 %: 1,19 → 1,25; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_50 | sprung | 0,15 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_75 | sprung | 0,15 | – | Attack 63 %: 12,78 → 12,84; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_90 | sprung | 0,15 | – | Attack 63 %: 25,42 → 25,48; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_0 | sprung | 0,08 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_10 | sprung | 0,21 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_100 | sprung | 0,08 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_25 | sprung | 0,21 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_75 | sprung | 0,42 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_90 | sprung | 0,08 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_0_50 | sprung | 0,15 | – | Attack 63 %: 3,31 → 3,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m20_0 | sprung | 0,05 | – | Attack 63 %: 1,10 → 1,19; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m20_100 | sprung | 0,06 | – | Attack 63 %: 38,37 → 38,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m20_50 | sprung | 0,15 | – | Attack 63 %: 3,40 → 3,47; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m28_50 | sprung | 0,15 | – | Attack 63 %: 3,79 → 3,69; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m34_0 | sprung | 0,12 | – | Attack 63 %: 1,68 → 1,55; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m34_100 | sprung | 0,08 | – | Attack 63 %: 39,54 → 38,69; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m34_50 | sprung | 0,14 | – | Attack 63 %: 3,99 → 3,81; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m37_50 | sprung | 0,09 | – | Attack 63 %: 4,10 → 3,87; Release 50 %: 0,49 → 0,49 | 0 / 0 |
| z4_dyn_12 | sprung | 0,15 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 232,30 → 227,38 | 0 / 0 |
| z4_dyn_6 | sprung | 0,08 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 232,49 → 227,50 | 0 / 0 |
| z4_dyn_m3 | sprung | 0,04 | – | Attack 63 %: 3,32 → 3,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z4_dyn_m30 | sprung | 0,35 | – | Attack 63 %: 3,55 → 3,54; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_100_0 | sprung | 0,16 | – | Attack 63 %: 4,50 → 4,52; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_100_100 | sprung | 0,26 | – | Attack 63 %: 92,77 → 92,98; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_100_50 | sprung | 0,12 | – | Attack 63 %: 6,89 → 7,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_12000_50 | sprung | 0,53 | – | Attack 63 %: 1,99 → 2,29; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_4000_0 | sprung | 0,09 | – | Attack 63 %: 1,04 → 1,12; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_4000_100 | sprung | 0,10 | – | Attack 63 %: 25,34 → 25,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_4000_50 | sprung | 0,15 | – | Attack 63 %: 2,56 → 2,66; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_40_0 | sprung | 0,59 | – | Attack 63 %: 11,09 → 11,11; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_40_100 | sprung | 0,75 | – | Attack 63 %: 106,75 → 104,04; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_40_50 | sprung | 0,54 | – | Attack 63 %: 11,99 → 12,01; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z6_q_0p3_0 | sprung | 0,20 | – | Attack 63 %: 3,30 → 3,35; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z6_q_0p3_50 | sprung | 0,14 | – | Attack 63 %: 6,81 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z6_q_10_0 | sprung | 0,54 | – | Attack 63 %: 1,62 → 1,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z6_q_10_50 | sprung | 0,12 | – | Attack 63 %: 2,56 → 2,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z7_feld_auto_dyn_12 | sprung | 0,14 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 95,74 → 91,65 | 0 / 0 |
| z7_feld_auto_dyn_m12 | sprung | 0,14 | – | Attack 63 %: 3,37 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z7_schwelle_auto_0 | sprung | 0,33 | – | Attack 63 %: 1,00 → 1,09; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z7_schwelle_auto_100 | sprung | 2,07 | – | Attack 63 %: 38,84 → 38,28; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z7_schwelle_auto_dyn_12 | sprung | 0,14 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 95,74 → 91,65 | 0 / 0 |
| z7_schwelle_auto_dyn_m12 | sprung | 0,14 | – | Attack 63 %: 3,37 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z8_tief_shelf_0 | sprung | 0,16 | – | Attack 63 %: 2,73 → 2,78; Release 50 %: 97,29 → 97,51 | 0 / 0 |
| z8_tief_shelf_50 | sprung | 0,28 | – | Attack 63 %: 8,91 → 8,75; Release 50 %: 261,35 → 270,59 | 0 / 0 |
| z_att_dyn_12_100 | sprung | 0,14 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 64,19 → 61,53 | 0 / 0 |
| z_att_dyn_12_50 | sprung | 0,36 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 64,19 → 61,53 | 0 / 0 |
| z_att_dyn_m18_100 | sprung | 0,22 | – | Attack 63 %: 38,26 → 38,30; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_dyn_m18_50 | sprung | 0,21 | – | Attack 63 %: 3,35 → 3,42; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_dyn_m30_100 | sprung | 0,36 | – | Attack 63 %: 38,62 → 38,41; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_dyn_m30_50 | sprung | 0,30 | – | Attack 63 %: 3,55 → 3,54; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_dyn_m3_100 | sprung | 0,04 | – | Attack 63 %: 38,22 → 38,25 | 0 / 0 |
| z_att_dyn_m3_50 | sprung | 0,14 | – | Attack 63 %: 3,32 → 3,36 | 0 / 0 |
| z_att_dyn_m6_100 | sprung | 0,07 | – | Attack 63 %: 38,22 → 38,25; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_dyn_m6_50 | sprung | 0,07 | – | Attack 63 %: 3,32 → 3,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p1_0 | sprung | 0,23 | – | Attack 63 %: 4,36 → 4,41; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p1_100 | sprung | 0,23 | – | Attack 63 %: 92,51 → 93,34; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p1_25 | sprung | 0,23 | – | Attack 63 %: 4,71 → 4,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p1_50 | sprung | 0,23 | – | Attack 63 %: 9,86 → 9,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p1_75 | sprung | 0,23 | – | Attack 63 %: 32,24 → 32,54; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p3_0 | sprung | 0,15 | – | Attack 63 %: 3,30 → 3,35; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p3_100 | sprung | 0,15 | – | Attack 63 %: 59,62 → 59,65; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p3_25 | sprung | 0,15 | – | Attack 63 %: 3,52 → 3,57; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p3_50 | sprung | 0,15 | – | Attack 63 %: 6,81 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p3_75 | sprung | 0,15 | – | Attack 63 %: 21,11 → 21,15; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_10_0 | sprung | 0,14 | – | Attack 63 %: 1,63 → 1,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_10_100 | sprung | 0,14 | – | Attack 63 %: 27,17 → 27,40; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_10_25 | sprung | 0,14 | – | Attack 63 %: 1,63 → 1,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_10_50 | sprung | 0,14 | – | Attack 63 %: 2,57 → 2,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_10_75 | sprung | 0,14 | – | Attack 63 %: 8,73 → 8,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_1_0 | sprung | 0,15 | – | Attack 63 %: 1,01 → 1,09; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_1_100 | sprung | 0,14 | – | Attack 63 %: 38,23 → 38,28; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_1_25 | sprung | 0,14 | – | Attack 63 %: 1,19 → 1,25; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_1_50 | sprung | 0,14 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_1_75 | sprung | 0,14 | – | Attack 63 %: 12,78 → 12,84; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_3_0 | sprung | 0,14 | – | Attack 63 %: 0,55 → 0,58; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_3_100 | sprung | 0,14 | – | Attack 63 %: 29,75 → 30,08; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_3_25 | sprung | 0,14 | – | Attack 63 %: 0,60 → 0,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_3_50 | sprung | 0,14 | – | Attack 63 %: 1,97 → 2,07; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_3_75 | sprung | 0,14 | – | Attack 63 %: 9,48 → 9,64; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_40_0 | sprung | 0,98 | – | Attack 63 %: 6,69 → 6,67; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_40_100 | sprung | 0,98 | – | Attack 63 %: 26,56 → 26,99; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_40_25 | sprung | 0,98 | – | Attack 63 %: 6,69 → 6,67; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_40_50 | sprung | 0,98 | – | Attack 63 %: 6,85 → 6,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_40_75 | sprung | 0,98 | – | Attack 63 %: 11,09 → 11,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p1_0 | sprung | 0,21 | – | Attack 63 %: 4,90 → 4,91; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p1_100 | sprung | 0,15 | – | Attack 63 %: 110,29 → 109,59; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p1_25 | sprung | 0,15 | – | Attack 63 %: 4,96 → 4,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p1_50 | sprung | 0,15 | – | Attack 63 %: 10,71 → 10,68; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p1_75 | sprung | 0,15 | – | Attack 63 %: 37,37 → 37,16; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p3_0 | sprung | 0,21 | – | Attack 63 %: 4,74 → 4,74; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p3_100 | sprung | 0,22 | – | Attack 63 %: 109,35 → 107,69; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p3_25 | sprung | 0,22 | – | Attack 63 %: 4,80 → 4,81; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p3_50 | sprung | 0,22 | – | Attack 63 %: 9,72 → 9,67; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p3_75 | sprung | 0,22 | – | Attack 63 %: 36,45 → 35,98; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_10_0 | sprung | 0,16 | – | Attack 63 %: 16,19 → 16,11; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_10_100 | sprung | 0,18 | – | Attack 63 %: 62,39 → 61,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_10_25 | sprung | 0,18 | – | Attack 63 %: 16,20 → 16,11; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_10_50 | sprung | 0,18 | – | Attack 63 %: 16,67 → 16,58; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_10_75 | sprung | 0,18 | – | Attack 63 %: 26,72 → 26,65; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_1_0 | sprung | 0,15 | – | Attack 63 %: 4,50 → 4,52 | 0 / 0 |
| z_att_f_100_q_1_100 | sprung | 0,15 | – | Attack 63 %: 92,84 → 92,98 | 0 / 0 |
| z_att_f_100_q_1_25 | sprung | 0,15 | – | Attack 63 %: 4,55 → 4,57 | 0 / 0 |
| z_att_f_100_q_1_50 | sprung | 0,15 | – | Attack 63 %: 6,90 → 7,03 | 0 / 0 |
| z_att_f_100_q_1_75 | sprung | 0,15 | – | Attack 63 %: 29,82 → 29,98 | 0 / 0 |
| z_att_f_100_q_3_0 | sprung | 0,16 | – | Attack 63 %: 5,16 → 5,19 | 0 / 0 |
| z_att_f_100_q_3_100 | sprung | 0,17 | – | Attack 63 %: 69,17 → 68,05 | 0 / 0 |
| z_att_f_100_q_3_25 | sprung | 0,17 | – | Attack 63 %: 5,22 → 5,27 | 0 / 0 |
| z_att_f_100_q_3_50 | sprung | 0,17 | – | Attack 63 %: 7,15 → 7,21 | 0 / 0 |
| z_att_f_100_q_3_75 | sprung | 0,17 | – | Attack 63 %: 22,13 → 21,97 | 0 / 0 |
| z_att_f_100_q_40_0 | sprung | 0,13 | – | Attack 63 %: 66,95 → 66,59; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_40_100 | sprung | 0,31 | – | Attack 63 %: 92,91 → 93,61; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_40_25 | sprung | 0,13 | – | Attack 63 %: 66,94 → 66,59; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_40_50 | sprung | 0,13 | – | Attack 63 %: 66,95 → 66,59; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_40_75 | sprung | 0,26 | – | Attack 63 %: 68,95 → 69,04; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p1_0 | sprung | 1,66 | – | Attack 63 %: 3,11 → 4,51; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p1_100 | sprung | 0,21 | – | Attack 63 %: 36,86 → 36,51; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p1_25 | sprung | 1,60 | – | Attack 63 %: 3,24 → 4,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p1_50 | sprung | 0,99 | – | Attack 63 %: 5,22 → 6,51; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p1_75 | sprung | 0,28 | – | Attack 63 %: 13,79 → 14,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p3_0 | sprung | 2,41 | – | Attack 63 %: 1,96 → 3,42; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p3_100 | sprung | 0,14 | – | Attack 63 %: 26,21 → 26,32; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p3_25 | sprung | 2,33 | – | Attack 63 %: 2,06 → 3,51; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p3_50 | sprung | 1,49 | – | Attack 63 %: 3,48 → 4,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p3_75 | sprung | 0,47 | – | Attack 63 %: 9,63 → 10,67; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_10_0 | sprung | 0,14 | – | Attack 63 %: 0,19 → 0,21; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_10_100 | sprung | 0,14 | – | Attack 63 %: 16,96 → 17,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_10_25 | sprung | 0,14 | – | Attack 63 %: 0,24 → 0,27; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_10_50 | sprung | 0,14 | – | Attack 63 %: 1,17 → 1,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_10_75 | sprung | 0,14 | – | Attack 63 %: 5,45 → 5,56; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_1_0 | sprung | 0,44 | – | Attack 63 %: 0,81 → 1,12; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_1_100 | sprung | 0,14 | – | Attack 63 %: 19,73 → 19,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_1_25 | sprung | 0,48 | – | Attack 63 %: 0,88 → 1,20; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_1_50 | sprung | 0,55 | – | Attack 63 %: 1,99 → 2,29; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_1_75 | sprung | 0,18 | – | Attack 63 %: 6,80 → 7,02; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_3_0 | sprung | 0,14 | – | Attack 63 %: 0,12 → 0,19; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_3_100 | sprung | 0,14 | – | Attack 63 %: 17,40 → 17,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_3_25 | sprung | 0,14 | – | Attack 63 %: 0,18 → 0,26; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_3_50 | sprung | 0,14 | – | Attack 63 %: 1,19 → 1,29; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_3_75 | sprung | 0,20 | – | Attack 63 %: 5,58 → 5,78; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_40_0 | sprung | 0,24 | – | Attack 63 %: 0,58 → 0,57; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_40_100 | sprung | 0,24 | – | Attack 63 %: 16,84 → 17,14; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_40_25 | sprung | 0,24 | – | Attack 63 %: 0,60 → 0,61; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_40_50 | sprung | 0,24 | – | Attack 63 %: 1,29 → 1,38; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_40_75 | sprung | 0,24 | – | Attack 63 %: 5,41 → 5,59; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p1_0 | sprung | 0,15 | – | Attack 63 %: 4,42 → 4,48; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p1_100 | sprung | 0,15 | – | Attack 63 %: 60,50 → 59,69; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p1_25 | sprung | 0,15 | – | Attack 63 %: 4,64 → 4,70; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p1_50 | sprung | 0,15 | – | Attack 63 %: 7,92 → 7,93; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p1_75 | sprung | 0,15 | – | Attack 63 %: 22,17 → 21,95; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p3_0 | sprung | 0,22 | – | Attack 63 %: 3,34 → 3,41; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p3_100 | sprung | 0,22 | – | Attack 63 %: 40,69 → 40,18; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p3_25 | sprung | 0,22 | – | Attack 63 %: 3,49 → 3,56; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p3_50 | sprung | 0,22 | – | Attack 63 %: 5,67 → 5,71; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p3_75 | sprung | 0,22 | – | Attack 63 %: 15,16 → 15,04; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_10_0 | sprung | 0,14 | – | Attack 63 %: 0,56 → 0,56; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_10_100 | sprung | 0,16 | – | Attack 63 %: 20,67 → 21,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_10_25 | sprung | 0,14 | – | Attack 63 %: 0,59 → 0,59; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_10_50 | sprung | 0,14 | – | Attack 63 %: 1,49 → 1,57; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_10_75 | sprung | 0,20 | – | Attack 63 %: 6,63 → 6,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_1_0 | sprung | 0,15 | – | Attack 63 %: 1,04 → 1,11; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_1_100 | sprung | 0,14 | – | Attack 63 %: 27,32 → 27,43; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_1_25 | sprung | 0,14 | – | Attack 63 %: 1,14 → 1,21; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_1_50 | sprung | 0,14 | – | Attack 63 %: 2,68 → 2,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_1_75 | sprung | 0,14 | – | Attack 63 %: 9,35 → 9,43; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_3_0 | sprung | 0,14 | – | Attack 63 %: 0,22 → 0,25; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_3_100 | sprung | 0,18 | – | Attack 63 %: 22,11 → 22,93; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_3_25 | sprung | 0,14 | – | Attack 63 %: 0,27 → 0,30; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_3_50 | sprung | 0,17 | – | Attack 63 %: 1,48 → 1,58; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_3_75 | sprung | 0,20 | – | Attack 63 %: 7,07 → 7,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_40_0 | sprung | 0,35 | – | Attack 63 %: 2,24 → 2,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_40_100 | sprung | 0,35 | – | Attack 63 %: 20,24 → 20,34; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_40_25 | sprung | 0,35 | – | Attack 63 %: 2,24 → 2,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_40_50 | sprung | 0,35 | – | Attack 63 %: 2,71 → 2,79; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_40_75 | sprung | 0,35 | – | Attack 63 %: 6,70 → 6,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p1_0 | sprung | 0,28 | – | Attack 63 %: 4,22 → 4,25; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p1_100 | sprung | 0,28 | – | Attack 63 %: 110,84 → 108,19; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p1_25 | sprung | 0,28 | – | Attack 63 %: 4,60 → 4,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p1_50 | sprung | 0,28 | – | Attack 63 %: 10,83 → 10,70; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p1_75 | sprung | 0,28 | – | Attack 63 %: 37,91 → 37,08; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p3_0 | sprung | 0,18 | – | Attack 63 %: 3,26 → 3,32; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p3_100 | sprung | 0,18 | – | Attack 63 %: 95,72 → 94,47; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p3_25 | sprung | 0,18 | – | Attack 63 %: 3,64 → 3,69; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p3_50 | sprung | 0,18 | – | Attack 63 %: 8,93 → 8,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p3_75 | sprung | 0,18 | – | Attack 63 %: 32,40 → 32,04; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_10_0 | sprung | 0,17 | – | Attack 63 %: 5,40 → 5,38; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_10_100 | sprung | 0,17 | – | Attack 63 %: 40,33 → 40,13; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_10_25 | sprung | 0,17 | – | Attack 63 %: 5,40 → 5,38; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_10_50 | sprung | 0,17 | – | Attack 63 %: 6,19 → 6,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_10_75 | sprung | 0,17 | – | Attack 63 %: 13,89 → 13,98; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_1_0 | sprung | 0,15 | – | Attack 63 %: 1,60 → 1,61; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_1_100 | sprung | 0,15 | – | Attack 63 %: 59,40 → 59,57; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_1_25 | sprung | 0,15 | – | Attack 63 %: 1,64 → 1,65; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_1_50 | sprung | 0,15 | – | Attack 63 %: 4,67 → 4,77; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_1_75 | sprung | 0,15 | – | Attack 63 %: 19,40 → 19,51; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_3_0 | sprung | 0,15 | – | Attack 63 %: 1,74 → 1,77; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_3_100 | sprung | 0,15 | – | Attack 63 %: 44,91 → 44,97; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_3_25 | sprung | 0,15 | – | Attack 63 %: 1,79 → 1,83; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_3_50 | sprung | 0,15 | – | Attack 63 %: 3,40 → 3,50; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_3_75 | sprung | 0,15 | – | Attack 63 %: 14,29 → 14,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_40_0 | sprung | 3,00 | – | Attack 63 %: 22,29 → 22,20; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_40_100 | sprung | 3,00 | – | Attack 63 %: 45,00 → 45,18; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_40_25 | sprung | 3,00 | – | Attack 63 %: 22,29 → 22,20; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_40_50 | sprung | 3,00 | – | Attack 63 %: 22,29 → 22,21; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_40_75 | sprung | 3,00 | – | Attack 63 %: 26,19 → 26,53; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p1_0 | sprung | 0,12 | – | Attack 63 %: 14,21 → 14,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p1_100 | sprung | 0,12 | – | Attack 63 %: 107,77 → 107,66; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p1_25 | sprung | 0,12 | – | Attack 63 %: 14,30 → 14,53; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p1_50 | sprung | 0,12 | – | Attack 63 %: 15,58 → 15,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p1_75 | sprung | 0,12 | – | Attack 63 %: 35,88 → 36,54; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p3_0 | sprung | 0,12 | – | Attack 63 %: 14,12 → 14,32; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p3_100 | sprung | 0,12 | – | Attack 63 %: 107,28 → 108,41; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p3_25 | sprung | 0,12 | – | Attack 63 %: 14,19 → 14,40; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p3_50 | sprung | 0,12 | – | Attack 63 %: 15,38 → 15,60; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p3_75 | sprung | 0,12 | – | Attack 63 %: 35,29 → 36,52; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_10_0 | sprung | 0,15 | – | Attack 63 %: 54,16 → 53,68; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_10_100 | sprung | 0,23 | – | Attack 63 %: 118,21 → 113,12; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_10_25 | sprung | 0,23 | – | Attack 63 %: 54,43 → 53,68; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_10_50 | sprung | 0,23 | – | Attack 63 %: 54,61 → 53,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_10_75 | sprung | 0,23 | – | Attack 63 %: 66,89 → 65,04; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_1_0 | sprung | 0,12 | – | Attack 63 %: 14,78 → 14,79; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_1_100 | sprung | 0,12 | – | Attack 63 %: 106,95 → 107,43; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_1_25 | sprung | 0,12 | – | Attack 63 %: 14,81 → 14,82; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_1_50 | sprung | 0,12 | – | Attack 63 %: 15,61 → 15,66; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_1_75 | sprung | 0,12 | – | Attack 63 %: 33,67 → 34,34; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_3_0 | sprung | 0,12 | – | Attack 63 %: 17,20 → 17,21; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_3_100 | sprung | 0,34 | – | Attack 63 %: 107,91 → 98,95; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_3_25 | sprung | 0,15 | – | Attack 63 %: 17,30 → 17,29; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_3_50 | sprung | 0,15 | – | Attack 63 %: 19,72 → 19,52; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_3_75 | sprung | 0,15 | – | Attack 63 %: 38,42 → 36,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_40_0 | sprung | 0,13 | – | Attack 63 %: 223,42 → 221,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_40_100 | sprung | 0,29 | – | Attack 63 %: 247,04 → 246,34; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_40_25 | sprung | 0,14 | – | Attack 63 %: 223,56 → 221,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_40_50 | sprung | 0,14 | – | Attack 63 %: 223,59 → 221,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_40_75 | sprung | 0,14 | – | Attack 63 %: 223,96 → 221,73; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_15 | sprung | 0,14 | – | Attack 63 %: 1,04 → 1,12; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_20 | sprung | 0,14 | – | Attack 63 %: 1,09 → 1,16; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_30 | sprung | 0,14 | – | Attack 63 %: 1,34 → 1,41; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_35 | sprung | 0,14 | – | Attack 63 %: 1,60 → 1,66; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_40 | sprung | 0,14 | – | Attack 63 %: 1,96 → 2,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_45 | sprung | 0,14 | – | Attack 63 %: 2,54 → 2,60; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_5 | sprung | 0,14 | – | Attack 63 %: 1,01 → 1,09; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_55 | sprung | 0,14 | – | Attack 63 %: 4,41 → 4,47; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_60 | sprung | 0,14 | – | Attack 63 %: 5,83 → 5,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_65 | sprung | 0,14 | – | Attack 63 %: 7,65 → 7,71; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_70 | sprung | 0,14 | – | Attack 63 %: 9,94 → 10,00; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_80 | sprung | 0,14 | – | Attack 63 %: 16,25 → 16,30; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_85 | sprung | 0,14 | – | Attack 63 %: 20,43 → 20,49; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_95 | sprung | 0,14 | – | Attack 63 %: 31,33 → 31,38; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_12_0 | sprung | 0,16 | – | Attack 63 %: 2,12 → 2,16; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_12_100 | sprung | 0,18 | – | Attack 63 %: 27,18 → 26,73; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_12_50 | sprung | 0,16 | – | Attack 63 %: 3,69 → 3,69; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_24_0 | sprung | 0,51 | – | Attack 63 %: 2,16 → 2,18; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_24_100 | sprung | 0,51 | – | Attack 63 %: 27,67 → 27,05; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_24_50 | sprung | 0,51 | – | Attack 63 %: 3,75 → 3,74; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_tief_12_0 | sprung | 0,15 | – | Attack 63 %: 2,73 → 2,78; Release 50 %: 1,33 → 0,00 | 0 / 0 |
| z_att_tief_12_100 | sprung | 0,24 | – | Attack 63 %: 105,43 → 101,87; Release 50 %: 1,33 → 0,00 | 0 / 0 |
| z_att_tief_12_50 | sprung | 0,20 | – | Attack 63 %: 8,91 → 8,75; Release 50 %: 1,33 → 0,00 | 0 / 0 |
| z_att_tief_24_0 | sprung | 0,16 | – | Attack 63 %: 2,77 → 2,81; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_tief_24_100 | sprung | 0,18 | – | Attack 63 %: 107,40 → 103,11; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_tief_24_50 | sprung | 0,16 | – | Attack 63 %: 9,07 → 8,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_100_0 | sprung | 0,16 | – | Attack 63 %: 6,89 → 7,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_100_100 | sprung | 0,26 | – | Attack 63 %: 6,89 → 7,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_100_50 | sprung | 0,12 | – | Attack 63 %: 6,89 → 7,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_12000_0 | sprung | 0,52 | – | Attack 63 %: 1,99 → 2,29; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_12000_100 | sprung | 0,52 | – | Attack 63 %: 1,99 → 2,29; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_12000_50 | sprung | 0,52 | – | Attack 63 %: 1,99 → 2,29; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_3000_0 | sprung | 0,10 | – | Attack 63 %: 2,68 → 2,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_3000_100 | sprung | 0,10 | – | Attack 63 %: 2,68 → 2,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_3000_50 | sprung | 0,12 | – | Attack 63 %: 2,68 → 2,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_300_0 | sprung | 0,08 | – | Attack 63 %: 4,67 → 4,77; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_300_100 | sprung | 0,17 | – | Attack 63 %: 4,67 → 4,77; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_300_50 | sprung | 0,12 | – | Attack 63 %: 4,67 → 4,77; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_30_0 | sprung | 0,66 | – | Attack 63 %: 15,60 → 15,66; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_30_100 | sprung | 0,89 | – | Attack 63 %: 15,59 → 15,66; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_30_50 | sprung | 0,68 | – | Attack 63 %: 15,59 → 15,66; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_15 | sprung | 0,38 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_20 | sprung | 0,12 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_30 | sprung | 0,25 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_35 | sprung | 0,21 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_40 | sprung | 0,24 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_45 | sprung | 0,22 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_5 | sprung | 0,08 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_55 | sprung | 0,10 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_60 | sprung | 0,17 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_65 | sprung | 0,35 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_70 | sprung | 0,56 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_80 | sprung | 0,23 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_85 | sprung | 0,11 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_95 | sprung | 0,08 | – | Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p1_0 | sprung | 0,06 | – | Attack 63 %: 9,86 → 9,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p1_100 | sprung | 1,03 | – | Attack 63 %: 9,86 → 9,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p1_50 | sprung | 0,63 | – | Attack 63 %: 9,86 → 9,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p3_0 | sprung | 1,15 | – | Attack 63 %: 6,81 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p3_100 | sprung | 0,36 | – | Attack 63 %: 6,81 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p3_50 | sprung | 0,24 | – | Attack 63 %: 6,81 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_10_0 | sprung | 0,54 | – | Attack 63 %: 2,56 → 2,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_10_100 | sprung | 0,12 | – | Attack 63 %: 2,56 → 2,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_10_50 | sprung | 0,12 | – | Attack 63 %: 2,56 → 2,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_3_0 | sprung | 0,23 | – | Attack 63 %: 1,97 → 2,07; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_3_100 | sprung | 0,13 | – | Attack 63 %: 1,97 → 2,07; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_3_50 | sprung | 0,13 | – | Attack 63 %: 1,97 → 2,07; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_40_0 | sprung | 7,65 | – | Attack 63 %: 6,83 → 6,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_40_100 | sprung | 0,42 | – | Attack 63 %: 6,83 → 6,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_40_50 | sprung | 1,02 | – | Attack 63 %: 6,83 → 6,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_tief_0 | sprung | 0,20 | – | Attack 63 %: 8,90 → 8,75; Release 50 %: 97,30 → 97,51 | 0 / 0 |
| z_rel_tief_100 | sprung | 0,53 | – | Attack 63 %: 8,90 → 8,75; Release 50 %: 723,76 → 780,30 | 0 / 0 |
| z_rel_tief_50 | sprung | 0,28 | – | Attack 63 %: 8,90 → 8,75; Release 50 %: 261,35 → 270,59 | 0 / 0 |
| z_stoesse_a0_r0 | sprung | 4,66 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,77 → 1,75; Attack 63 %: 1,00 → 1,08; Release 50 %: 0,00 → 0,00; Attack 63 %: 1,01 → 1,09; Release 50 %: 0,00 → 0,00; Attack 63 %: 1,01 → 1,09; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_stoesse_a0_r50 | sprung | 2,39 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,77 → 1,76; Attack 63 %: 1,00 → 1,08; Release 50 %: 0,00 → 0,00; Attack 63 %: 1,01 → 1,09; Release 50 %: 0,00 → 0,00; Attack 63 %: 1,01 → 1,09; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_stoesse_a100_r50 | sprung | 1,55 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,03 → 1,05; Attack 63 %: 3,65 → 3,67; Release 50 %: 0,00 → 0,00; Attack 63 %: 22,29 → 22,32; Release 50 %: 0,00 → 0,00; Attack 63 %: 38,12 → 38,18; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_stoesse_a50_r0 | sprung | 3,32 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,69 → 1,71; Attack 63 %: 2,44 → 2,48; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_stoesse_a50_r100 | sprung | 2,10 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,70 → 1,70; Attack 63 %: 2,44 → 2,48; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_stoesse_a50_r50 | sprung | 2,41 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,69 → 1,70; Attack 63 %: 2,44 → 2,48; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
