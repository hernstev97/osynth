# Abgleich Kanal-EQ gegen Pro-Q 4: alle Fälle

Erzeugt von `tools/messplatz/q2_vergleich.py`. Abweichung = Kanal-EQ minus Vorbild. Was die Spalten bedeuten, steht oben im Werkzeug.

## Je Gruppe

| Gruppe | Fälle | größte Abweichung, dB | mittlere, dB | schlechtester Fall |
|---|---|---|---|---|
| a2 | 5 | 11,72 | 5,44 | a2_feld_auto_gegen_1500hz_m30 |
| a4 | 2 | 10,35 | 10,35 | a4_feld_auto_im_kamm_dyn_12 |
| a5 | 4 | 0,00 | 0,00 | a5_vier_toene_m40_100 |
| a_abfall | 7 | 3,17 | 0,65 | a_abfall_zeiten_100_100 |
| a_aus | 6 | 0,22 | 0,10 | a_aus_stille_m20 |
| a_folge | 10 | 0,68 | 0,25 | a_folge_q_0p3 |
| d_dyn | 8 | 0,04 | 0,02 | d_dyn_12_p48 |
| d_hoch | 21 | 1,00 | 0,11 | d_hoch_p4 |
| d_q0p3 | 7 | 0,22 | 0,13 | d_q0p3_p4 |
| d_q1 | 22 | 0,06 | 0,03 | d_q1_p52 |
| d_q4 | 10 | 0,02 | 0,01 | d_q4_p48 |
| d_tief | 21 | 1,32 | 0,13 | d_tief_p960 |
| f_2000 | 2 | 0,52 | 0,27 | f_2000_8000_p48 |
| f_400 | 13 | 0,18 | 0,07 | f_400_2500_p60 |
| f_voll | 7 | 0,19 | 0,08 | f_voll_p96 |
| h | 13 | 0,80 | 0,17 | h_spektral_100_50 |
| k1 | 18 | 0,04 | 0,01 | k1_dyn_30 |
| k2 | 8 | 0,01 | 0,01 | k2_dyn_m9_schwelle_m60 |
| k3 | 3 | 0,01 | 0,01 | k3_gain_6_dyn_m12 |
| k4 | 6 | 0,06 | 0,02 | k4_f_100 |
| k5 | 2 | 0,16 | 0,10 | k5_hoch_shelf |
| k6 | 2 | 9,00 | 4,51 | k6_schwelle_auto |
| k7 | 1 | 0,00 | 0,00 | k7_dynamik_aus |
| k_knie | 62 | 0,19 | 0,06 | k_knie_hoch_q_1p2 |
| n | 4 | 0,22 | 0,14 | n_form_voll |
| s0 | 6 | 0,00 | 0,00 | s0_latenz_band_dynamik |
| s1 | 3 | 0,84 | 0,30 | s1_kennlinie_dichte_100 |
| s2 | 25 | 5,71 | 0,25 | s2_f_100 |
| s3 | 3 | 0,01 | 0,01 | s3_zweiter_ton_1050_m36 |
| s4 | 6 | 0,58 | 0,40 | s4_neigung_an_p192 |
| s5 | 3 | 6,18 | 3,63 | s5_flach_feld_auto |
| s7 | 1 | 0,00 | 0,00 | s7_tief_shelf |
| s_auto | 1 | 0,01 | 0,01 | s_auto_aus_stille |
| s_gewicht | 51 | 2,08 | 0,08 | s_gewicht_tief_p960 |
| s_neben | 105 | 6,47 | 1,17 | s_neben_dichte_50_pegel_0_c |
| s_schwelle | 5 | 0,65 | 0,35 | s_schwelle_p32 |
| s_zeiten | 5 | 0,03 | 0,02 | s_zeiten_aufloesung_niedrig |
| x | 1 | 0,00 | 0,00 | x_durch_mit_kamm |
| z1 | 7 | 0,22 | 0,07 | z1_attack_0 |
| z10 | 2 | 1,17 | 0,75 | z10_stoesse_100 |
| z2 | 6 | 0,11 | 0,07 | z2_release_0 |
| z3 | 9 | 0,11 | 0,08 | z3_hoehe_m20_0 |
| z4 | 4 | 0,16 | 0,06 | z4_dyn_m30 |
| z5 | 10 | 0,21 | 0,11 | z5_f_40_0 |
| z6 | 4 | 0,60 | 0,24 | z6_q_10_0 |
| z7 | 6 | 2,07 | 0,51 | z7_schwelle_auto_100 |
| z8 | 2 | 0,20 | 0,19 | z8_tief_shelf_50 |
| z_att | 216 | 3,00 | 0,27 | z_att_f_300_q_40_0 |
| z_rel | 47 | 7,65 | 0,31 | z_rel_q_40_0 |
| z_stoesse | 6 | 0,71 | 0,49 | z_stoesse_a0_r0 |

## Je Fall

| Fall | Art | Abweichung, dB | Sonden / Nebentöne, dB | Zeiten Vorbild → Kanal-EQ, ms | Latenz Vorbild / Kanal-EQ |
|---|---|---|---|---|---|
| a2_feld_auto_gegen_1500hz_m30 | kennlinie | 11,72 | 8,32 |  | 0 / 0 |
| a2_feld_auto_gegen_150hz_m30 | kennlinie | 0,91 | 0,04 |  | 0 / 0 |
| a2_feld_auto_gegen_150hz_m50 | kennlinie | 0,87 | 0,04 |  | 0 / 0 |
| a2_feld_auto_gegen_6000hz_m30 | kennlinie | 7,01 | 0,70 |  | 0 / 0 |
| a2_schwelle_auto_gegen_150hz_m30 | kennlinie | 6,68 | 0,57 |  | 0 / 0 |
| a4_feld_auto_im_kamm_dyn_12 | kennlinie | 10,35 | – |  | 0 / 0 |
| a4_feld_auto_im_kamm_dyn_m12 | kennlinie | 10,35 | – |  | 0 / 0 |
| a5_vier_toene_m40_100 | sprung | 0,00 | 0,54 |  | 0 / 0 |
| a5_vier_toene_m46_100 | sprung | 0,00 | 0,24 |  | 0 / 0 |
| a5_vier_toene_m46_50 | sprung | 0,00 | 0,08 |  | 0 / 0 |
| a5_vier_toene_m52_100 | sprung | 0,00 | 0,30 |  | 0 / 0 |
| a_abfall_dyn_6 | sprung | 0,43 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 72,79 → 80,64; Attack 63 %: 3,89 → 3,34; Release 50 %: 156,34 → 158,91; Attack 63 %: 3,52 → 3,39; Release 50 %: 230,17 → 232,41; Attack 63 %: 3,49 → 3,42; Release 50 %: 230,15 → 232,38; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| a_abfall_dyn_m12 | sprung | 0,16 | – | Attack 63 %: 3,42 → 3,42; Release 50 %: 68,99 → 80,03; Attack 63 %: 4,16 → 3,35; Release 50 %: 122,73 → 129,54; Attack 63 %: 3,57 → 3,39; Release 50 %: 0,09 → 0,09; Attack 63 %: 3,47 → 3,40; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,46 → 3,41 | 0 / 0 |
| a_abfall_dyn_m24 | sprung | 0,25 | – | Attack 63 %: 3,38 → 3,40; Release 50 %: 0,19 → 0,18; Attack 63 %: 0,83 → 0,82; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,64 → 3,50; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,53 → 3,45; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,46 → 3,43 | 0 / 0 |
| a_abfall_dyn_m3 | sprung | 0,05 | – | Attack 63 %: 3,49 → 3,45; Release 50 %: 93,30 → 97,82; Attack 63 %: 3,69 → 3,34; Release 50 %: 216,78 → 219,46; Attack 63 %: 3,52 → 3,41; Release 50 %: 229,74 → 232,31; Attack 63 %: 3,54 → 3,46; Release 50 %: 229,74 → 232,30; Attack 63 %: 3,56 → 3,50 | 0 / 0 |
| a_abfall_dyn_m6 | sprung | 0,10 | – | Attack 63 %: 3,46 → 3,44; Release 50 %: 72,79 → 80,64; Attack 63 %: 3,89 → 3,34; Release 50 %: 156,34 → 158,91; Attack 63 %: 3,53 → 3,39; Release 50 %: 230,17 → 232,41; Attack 63 %: 3,49 → 3,42; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,51 → 3,46 | 0 / 0 |
| a_abfall_zeiten_0_0 | sprung | 0,39 | – | Attack 63 %: 1,07 → 1,14; Release 50 %: 17,31 → 24,93; Attack 63 %: 0,83 → 0,80; Release 50 %: 38,56 → 44,39; Attack 63 %: 0,97 → 0,93; Release 50 %: 0,10 → 0,09; Attack 63 %: 1,10 → 1,08; Release 50 %: 0,00 → 0,00; Attack 63 %: 1,12 → 1,12 | 0 / 0 |
| a_abfall_zeiten_100_100 | sprung | 3,17 | – | Attack 63 %: 38,82 → 38,32; Release 50 %: 217,76 → 225,44; Attack 63 %: 46,11 → 38,12; Release 50 %: 362,37 → 366,67; Attack 63 %: 39,96 → 38,24; Release 50 %: 0,10 → 0,09; Attack 63 %: 39,04 → 38,27; Release 50 %: 0,00 → 0,00; Attack 63 %: 38,87 → 38,64 | 0 / 0 |
| a_aus_stille_m20 | sprung | 0,22 | – | Attack 63 %: 3,37 → 3,36 | 0 / 0 |
| a_aus_stille_m30 | sprung | 0,22 | – | Attack 63 %: 3,42 → 3,42 | 0 / 0 |
| a_aus_stille_m40 | sprung | 0,11 | – | Attack 63 %: 3,80 → 3,75 | 0 / 0 |
| a_aus_stille_m50 | sprung | 0,04 | – | Attack 63 %: 4,17 → 4,04 | 0 / 0 |
| a_aus_stille_m60 | sprung | 0,00 | – |  | 0 / 0 |
| a_aus_stille_m70 | sprung | 0,00 | – |  | 0 / 0 |
| a_folge_dyn_6 | sprung | 0,08 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 230,16 → 232,38; Attack 63 %: 0,12 → 0,10; Release 50 %: 230,14 → 232,37 | 0 / 0 |
| a_folge_dyn_m12 | sprung | 0,15 | – | Attack 63 %: 3,42 → 3,42; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,43 → 3,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_dyn_m24 | sprung | 0,25 | – | Attack 63 %: 3,38 → 3,40; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,48 → 3,42; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_dyn_m3 | sprung | 0,22 | – | Attack 63 %: 3,49 → 3,45; Release 50 %: 229,74 → 232,30; Attack 63 %: 3,47 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_dyn_m6 | sprung | 0,08 | – | Attack 63 %: 3,46 → 3,44; Release 50 %: 0,09 → 0,09; Attack 63 %: 3,44 → 3,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_f_100 | sprung | 0,38 | – | Attack 63 %: 7,42 → 7,31; Release 50 %: 0,00 → 0,00; Attack 63 %: 7,40 → 6,86; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_f_3000 | sprung | 0,15 | – | Attack 63 %: 2,71 → 2,75; Release 50 %: 0,00 → 0,00; Attack 63 %: 2,71 → 2,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_q_0p3 | sprung | 0,68 | – | Attack 63 %: 7,47 → 6,87; Release 50 %: 0,08 → 0,08; Attack 63 %: 7,72 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_q_4 | sprung | 0,22 | – | Attack 63 %: 2,23 → 2,22; Release 50 %: 0,00 → 0,00; Attack 63 %: 2,14 → 2,07; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| a_folge_tief | sprung | 0,30 | – | Attack 63 %: 9,25 → 8,75; Release 50 %: 192,59 → 187,33; Attack 63 %: 9,39 → 8,69; Release 50 %: 259,47 → 256,67 | 0 / 0 |
| d_dyn_12_p24 | kennlinie | 0,03 | 0,04 |  | 0 / 0 |
| d_dyn_12_p240 | kennlinie | 0,01 | 0,12 |  | 0 / 0 |
| d_dyn_12_p48 | kennlinie | 0,04 | 0,12 |  | 0 / 0 |
| d_dyn_12_p96 | kennlinie | 0,03 | 0,06 |  | 0 / 0 |
| d_dyn_m3_p24 | kennlinie | 0,02 | 0,02 |  | 0 / 0 |
| d_dyn_m3_p240 | kennlinie | 0,01 | 0,18 |  | 0 / 0 |
| d_dyn_m3_p48 | kennlinie | 0,03 | 0,04 |  | 0 / 0 |
| d_dyn_m3_p96 | kennlinie | 0,02 | 0,03 |  | 0 / 0 |
| d_hoch_24_p192 | kennlinie | 0,00 | 0,10 |  | 0 / 0 |
| d_hoch_24_p24 | kennlinie | 0,14 | 0,12 |  | 0 / 0 |
| d_hoch_24_p48 | kennlinie | 0,09 | 0,11 |  | 0 / 0 |
| d_hoch_24_p64 | kennlinie | 0,05 | 0,13 |  | 0 / 0 |
| d_hoch_24_p96 | kennlinie | 0,01 | 0,14 |  | 0 / 0 |
| d_hoch_48_p192 | kennlinie | 0,00 | 0,10 |  | 0 / 0 |
| d_hoch_48_p24 | kennlinie | 0,14 | 0,14 |  | 0 / 0 |
| d_hoch_48_p48 | kennlinie | 0,11 | 0,11 |  | 0 / 0 |
| d_hoch_48_p64 | kennlinie | 0,04 | 0,12 |  | 0 / 0 |
| d_hoch_48_p96 | kennlinie | 0,01 | 0,15 |  | 0 / 0 |
| d_hoch_6_p192 | kennlinie | 0,01 | 0,09 |  | 0 / 0 |
| d_hoch_6_p24 | kennlinie | 0,12 | 0,09 |  | 0 / 0 |
| d_hoch_6_p48 | kennlinie | 0,07 | 0,09 |  | 0 / 0 |
| d_hoch_6_p64 | kennlinie | 0,07 | 0,11 |  | 0 / 0 |
| d_hoch_6_p96 | kennlinie | 0,03 | 0,16 |  | 0 / 0 |
| d_hoch_p12 | kennlinie | 0,28 | 0,26 |  | 0 / 0 |
| d_hoch_p24 | kennlinie | 0,13 | 0,10 |  | 0 / 0 |
| d_hoch_p240 | kennlinie | 0,00 | 0,10 |  | 0 / 0 |
| d_hoch_p4 | kennlinie | 1,00 | 0,97 |  | 0 / 0 |
| d_hoch_p48 | kennlinie | 0,08 | 0,10 |  | 0 / 0 |
| d_hoch_p96 | kennlinie | 0,02 | 0,15 |  | 0 / 0 |
| d_q0p3_p12 | kennlinie | 0,18 | 0,23 |  | 0 / 0 |
| d_q0p3_p24 | kennlinie | 0,08 | 0,09 |  | 0 / 0 |
| d_q0p3_p240 | kennlinie | 0,16 | 0,23 |  | 0 / 0 |
| d_q0p3_p4 | kennlinie | 0,22 | 0,82 |  | 0 / 0 |
| d_q0p3_p48 | kennlinie | 0,07 | 0,09 |  | 0 / 0 |
| d_q0p3_p96 | kennlinie | 0,11 | 0,12 |  | 0 / 0 |
| d_q0p3_p960 | kennlinie | 0,10 | 0,88 |  | 0 / 0 |
| d_q1_p12 | kennlinie | 0,06 | 0,28 |  | 0 / 0 |
| d_q1_p120 | kennlinie | 0,01 | 0,38 |  | 0 / 0 |
| d_q1_p16 | kennlinie | 0,01 | 0,02 |  | 0 / 0 |
| d_q1_p160 | kennlinie | 0,02 | 0,20 |  | 0 / 0 |
| d_q1_p20 | kennlinie | 0,03 | 0,07 |  | 0 / 0 |
| d_q1_p24 | kennlinie | 0,02 | 0,02 |  | 0 / 0 |
| d_q1_p240 | kennlinie | 0,02 | 0,33 |  | 0 / 0 |
| d_q1_p28 | kennlinie | 0,02 | 0,04 |  | 0 / 0 |
| d_q1_p32 | kennlinie | 0,02 | 0,08 |  | 0 / 0 |
| d_q1_p36 | kennlinie | 0,02 | 0,06 |  | 0 / 0 |
| d_q1_p4 | kennlinie | 0,02 | 0,47 |  | 0 / 0 |
| d_q1_p40 | kennlinie | 0,05 | 0,08 |  | 0 / 0 |
| d_q1_p44 | kennlinie | 0,06 | 0,07 |  | 0 / 0 |
| d_q1_p48 | kennlinie | 0,04 | 0,05 |  | 0 / 0 |
| d_q1_p480 | kennlinie | 0,02 | 0,71 |  | 0 / 0 |
| d_q1_p52 | kennlinie | 0,06 | 0,08 |  | 0 / 0 |
| d_q1_p60 | kennlinie | 0,04 | 0,11 |  | 0 / 0 |
| d_q1_p68 | kennlinie | 0,03 | 0,09 |  | 0 / 0 |
| d_q1_p8 | kennlinie | 0,03 | 0,20 |  | 0 / 0 |
| d_q1_p80 | kennlinie | 0,02 | 0,15 |  | 0 / 0 |
| d_q1_p96 | kennlinie | 0,02 | 0,07 |  | 0 / 0 |
| d_q1_p960 | kennlinie | 0,01 | 0,72 |  | 0 / 0 |
| d_q4_p24 | kennlinie | 0,00 | 0,02 |  | 0 / 0 |
| d_q4_p32 | kennlinie | 0,01 | 0,09 |  | 0 / 0 |
| d_q4_p36 | kennlinie | 0,02 | 0,08 |  | 0 / 0 |
| d_q4_p40 | kennlinie | 0,02 | 0,17 |  | 0 / 0 |
| d_q4_p44 | kennlinie | 0,02 | 0,13 |  | 0 / 0 |
| d_q4_p48 | kennlinie | 0,02 | 0,01 |  | 0 / 0 |
| d_q4_p52 | kennlinie | 0,02 | 0,16 |  | 0 / 0 |
| d_q4_p56 | kennlinie | 0,02 | 0,21 |  | 0 / 0 |
| d_q4_p64 | kennlinie | 0,02 | 0,12 |  | 0 / 0 |
| d_q4_p96 | kennlinie | 0,00 | 0,16 |  | 0 / 0 |
| d_tief_24_p12 | kennlinie | 0,00 | 0,18 |  | 0 / 0 |
| d_tief_24_p24 | kennlinie | 0,01 | 0,08 |  | 0 / 0 |
| d_tief_24_p32 | kennlinie | 0,02 | 0,11 |  | 0 / 0 |
| d_tief_24_p48 | kennlinie | 0,08 | 0,12 |  | 0 / 0 |
| d_tief_24_p96 | kennlinie | 0,15 | 0,13 |  | 0 / 0 |
| d_tief_48_p12 | kennlinie | 0,00 | 0,19 |  | 0 / 0 |
| d_tief_48_p24 | kennlinie | 0,01 | 0,08 |  | 0 / 0 |
| d_tief_48_p32 | kennlinie | 0,01 | 0,11 |  | 0 / 0 |
| d_tief_48_p48 | kennlinie | 0,10 | 0,13 |  | 0 / 0 |
| d_tief_48_p96 | kennlinie | 0,15 | 0,16 |  | 0 / 0 |
| d_tief_6_p12 | kennlinie | 0,01 | 0,14 |  | 0 / 0 |
| d_tief_6_p24 | kennlinie | 0,02 | 0,07 |  | 0 / 0 |
| d_tief_6_p32 | kennlinie | 0,04 | 0,08 |  | 0 / 0 |
| d_tief_6_p48 | kennlinie | 0,06 | 0,10 |  | 0 / 0 |
| d_tief_6_p96 | kennlinie | 0,13 | 0,10 |  | 0 / 0 |
| d_tief_p12 | kennlinie | 0,01 | 0,16 |  | 0 / 0 |
| d_tief_p24 | kennlinie | 0,02 | 0,07 |  | 0 / 0 |
| d_tief_p240 | kennlinie | 0,28 | 0,30 |  | 0 / 0 |
| d_tief_p48 | kennlinie | 0,07 | 0,11 |  | 0 / 0 |
| d_tief_p96 | kennlinie | 0,14 | 0,11 |  | 0 / 0 |
| d_tief_p960 | kennlinie | 1,32 | 1,24 |  | 0 / 0 |
| f_2000_8000_p12 | kennlinie | 0,02 | 0,02 |  | 0 / 0 |
| f_2000_8000_p48 | kennlinie | 0,52 | 0,25 |  | 0 / 0 |
| f_400_2500_p12 | kennlinie | 0,02 | 0,04 |  | 0 / 0 |
| f_400_2500_p120 | kennlinie | 0,11 | 0,23 |  | 0 / 0 |
| f_400_2500_p16 | kennlinie | 0,01 | 0,02 |  | 0 / 0 |
| f_400_2500_p160 | kennlinie | 0,08 | 0,23 |  | 0 / 0 |
| f_400_2500_p20 | kennlinie | 0,02 | 0,05 |  | 0 / 0 |
| f_400_2500_p240 | kennlinie | 0,08 | 0,43 |  | 0 / 0 |
| f_400_2500_p32 | kennlinie | 0,16 | 0,27 |  | 0 / 0 |
| f_400_2500_p4 | kennlinie | 0,02 | 0,37 |  | 0 / 0 |
| f_400_2500_p48 | kennlinie | 0,07 | 0,08 |  | 0 / 0 |
| f_400_2500_p480 | kennlinie | 0,05 | 1,10 |  | 0 / 0 |
| f_400_2500_p60 | kennlinie | 0,18 | 0,27 |  | 0 / 0 |
| f_400_2500_p8 | kennlinie | 0,02 | 0,20 |  | 0 / 0 |
| f_400_2500_p96 | kennlinie | 0,08 | 0,21 |  | 0 / 0 |
| f_voll_p12 | kennlinie | 0,05 | 0,27 |  | 0 / 0 |
| f_voll_p24 | kennlinie | 0,05 | 0,09 |  | 0 / 0 |
| f_voll_p240 | kennlinie | 0,11 | 0,63 |  | 0 / 0 |
| f_voll_p4 | kennlinie | 0,04 | 2,01 |  | 0 / 0 |
| f_voll_p48 | kennlinie | 0,11 | 0,08 |  | 0 / 0 |
| f_voll_p96 | kennlinie | 0,19 | 0,28 |  | 0 / 0 |
| f_voll_p960 | kennlinie | 0,03 | 2,51 |  | 0 / 0 |
| h_band_1000_0 | obertoene | 0,06 | – | THD bei -38 dBFS: -79,5 → -179,0 dB; THD bei -34 dBFS: -73,3 → -177,3 dB; THD bei -10 dBFS: -122,6 → -173,1 dB | 0 / 0 |
| h_band_1000_50 | obertoene | 0,01 | – | THD bei -38 dBFS: -108,2 → -179,7 dB; THD bei -34 dBFS: -102,6 → -177,9 dB; THD bei -10 dBFS: -147,7 → -173,1 dB | 0 / 0 |
| h_band_1000_50_dyn_12 | obertoene | 0,01 | – | THD bei -38 dBFS: -108,2 → -180,9 dB; THD bei -34 dBFS: -102,6 → -182,3 dB; THD bei -10 dBFS: -159,6 → -182,9 dB | 0 / 0 |
| h_band_100_0 | obertoene | 0,23 | – | THD bei -38 dBFS: -48,0 → -168,7 dB; THD bei -34 dBFS: -42,1 → -165,1 dB; THD bei -10 dBFS: -96,0 → -161,3 dB | 0 / 0 |
| h_band_100_50 | obertoene | 0,05 | – | THD bei -38 dBFS: -79,0 → -168,8 dB; THD bei -34 dBFS: -73,5 → -165,2 dB; THD bei -10 dBFS: -136,7 → -161,3 dB | 0 / 0 |
| h_band_5000_0 | obertoene | 0,06 | – | THD bei -38 dBFS: -106,5 → -196,4 dB; THD bei -34 dBFS: -100,0 → -180,2 dB; THD bei -10 dBFS: -137,7 → -189,3 dB | 0 / 0 |
| h_band_5000_50 | obertoene | 0,03 | – | THD bei -38 dBFS: -125,7 → -197,2 dB; THD bei -34 dBFS: -119,2 → -182,4 dB; THD bei -10 dBFS: -151,2 → -189,3 dB | 0 / 0 |
| h_spektral_1000_0 | obertoene | 0,05 | – | THD bei -38 dBFS: -101,5 → -100,6 dB; THD bei -34 dBFS: -87,9 → -87,2 dB; THD bei -10 dBFS: -77,9 → -77,8 dB | 5120 / 4096 |
| h_spektral_1000_50 | obertoene | 0,05 | – | THD bei -38 dBFS: -102,6 → -102,3 dB; THD bei -34 dBFS: -88,1 → -88,4 dB; THD bei -10 dBFS: -77,9 → -77,9 dB | 5120 / 4096 |
| h_spektral_100_0 | obertoene | 0,79 | – | THD bei -38 dBFS: -82,4 → -83,7 dB; THD bei -34 dBFS: -70,7 → -68,6 dB; THD bei -10 dBFS: -57,3 → -58,4 dB | 5120 / 4096 |
| h_spektral_100_50 | obertoene | 0,80 | – | THD bei -38 dBFS: -82,1 → -85,3 dB; THD bei -34 dBFS: -70,8 → -69,8 dB; THD bei -10 dBFS: -57,7 → -58,5 dB | 5120 / 4096 |
| h_spektral_5000_0 | obertoene | 0,03 | – | THD bei -38 dBFS: -113,7 → -113,2 dB; THD bei -34 dBFS: -101,2 → -99,8 dB; THD bei -10 dBFS: -90,5 → -90,3 dB | 5120 / 4096 |
| h_spektral_5000_50 | obertoene | 0,03 | – | THD bei -38 dBFS: -115,2 → -115,0 dB; THD bei -34 dBFS: -101,6 → -101,1 dB; THD bei -10 dBFS: -90,5 → -90,4 dB | 5120 / 4096 |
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
| k4_f_12000 | kennlinie | 0,00 | – |  | 0 / 0 |
| k4_f_4000 | kennlinie | 0,02 | – |  | 0 / 0 |
| k4_q_0p3 | kennlinie | 0,01 | – |  | 0 / 0 |
| k4_q_10 | kennlinie | 0,01 | – |  | 0 / 0 |
| k4_q_4 | kennlinie | 0,01 | – |  | 0 / 0 |
| k5_hoch_shelf | kennlinie | 0,16 | – |  | 0 / 0 |
| k5_tief_shelf | kennlinie | 0,04 | – |  | 0 / 0 |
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
| k_knie_f_12000 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_f_30 | kennlinie | 0,15 | – |  | 0 / 0 |
| k_knie_f_300 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_f_3000 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_f_6000 | kennlinie | 0,06 | – |  | 0 / 0 |
| k_knie_hoch_12 | kennlinie | 0,16 | – |  | 0 / 0 |
| k_knie_hoch_24 | kennlinie | 0,17 | – |  | 0 / 0 |
| k_knie_hoch_48 | kennlinie | 0,17 | – |  | 0 / 0 |
| k_knie_hoch_6 | kennlinie | 0,16 | – |  | 0 / 0 |
| k_knie_hoch_q_0p4 | kennlinie | 0,03 | – |  | 0 / 0 |
| k_knie_hoch_q_1p2 | kennlinie | 0,19 | – |  | 0 / 0 |
| k_knie_tief_12 | kennlinie | 0,04 | – |  | 0 / 0 |
| k_knie_tief_24 | kennlinie | 0,04 | – |  | 0 / 0 |
| k_knie_tief_48 | kennlinie | 0,04 | – |  | 0 / 0 |
| k_knie_tief_6 | kennlinie | 0,04 | – |  | 0 / 0 |
| k_knie_tief_q_0p4 | kennlinie | 0,05 | – |  | 0 / 0 |
| k_knie_tief_q_1p2 | kennlinie | 0,04 | – |  | 0 / 0 |
| n_form_gain_6_halb | sprung | 0,11 | 0,19 | Release 50 %: 2,88 → 2,78; Attack 63 %: 295,17 → 295,38 | 0 / 0 |
| n_form_halb | sprung | 0,11 | 0,23 | Attack 63 %: 3,93 → 3,83; Release 50 %: 217,22 → 217,25 | 0 / 0 |
| n_form_halb_dyn_12 | sprung | 0,11 | 0,19 | Attack 63 %: 3,96 → 3,86; Release 50 %: 221,62 → 221,77 | 0 / 0 |
| n_form_voll | sprung | 0,22 | 0,02 | Attack 63 %: 3,40 → 3,41; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s0_latenz_band_dynamik | latenz | 0,00 | – |  | 0 / 0 |
| s0_latenz_hoch | latenz | 0,00 | – |  | 9216 / 8192 |
| s0_latenz_linear_mittel | latenz | 0,00 | – |  | 5120 / 9216 |
| s0_latenz_mittel | latenz | 0,00 | – |  | 5120 / 4096 |
| s0_latenz_natural | latenz | 0,00 | – |  | 5120 / 4416 |
| s0_latenz_niedrig | latenz | 0,00 | – |  | 3072 / 2048 |
| s1_kennlinie_dichte_0 | kennlinie | 0,05 | – |  | 5120 / 4096 |
| s1_kennlinie_dichte_100 | kennlinie | 0,84 | – |  | 5120 / 4096 |
| s1_kennlinie_dichte_50 | kennlinie | 0,02 | – |  | 5120 / 4096 |
| s2_aufloesung_hoch | sprung | 0,01 | – | Attack 63 %: 32,82 → 13,52; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 5,5 dB | 9216 / 8192 |
| s2_aufloesung_niedrig | sprung | 0,03 | – | Attack 63 %: 15,51 → 13,87; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 9,8 dB | 3072 / 2048 |
| s2_dichte_0 | sprung | 0,01 | – | Attack 63 %: 38,07 → 14,29; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 13,0 dB | 5120 / 4096 |
| s2_dichte_100 | sprung | 0,01 | – | Attack 63 %: 4,40 → 7,17; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 10,6 dB | 5120 / 4096 |
| s2_dichte_25 | sprung | 0,01 | – | Attack 63 %: 44,72 → 16,06; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,5 dB | 5120 / 4096 |
| s2_dichte_50 | sprung | 0,01 | – | Attack 63 %: 33,23 → 13,81; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 11,5 dB | 5120 / 4096 |
| s2_dichte_75 | sprung | 0,01 | – | Attack 63 %: 19,17 → 11,33; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,0 dB | 5120 / 4096 |
| s2_dyn_12 | sprung | 0,01 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 3,83 → 4,73; Verlauf im Übergang bis 12,2 dB | 5120 / 4096 |
| s2_dyn_m3 | sprung | 0,00 | – | Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 2,8 dB | 5120 / 4096 |
| s2_dyn_m30 | sprung | 0,01 | – | Attack 63 %: 31,40 → 14,68; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 24,4 dB | 5120 / 4096 |
| s2_f_100 | sprung | 5,71 | 5,71 | Attack 63 %: 28,59 → 9,50; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 3,2 dB | 5120 / 4096 |
| s2_f_4000 | sprung | 0,00 | – | Attack 63 %: 1,95 → 5,43; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 24,0 dB | 5120 / 4096 |
| s2_feld_auto | sprung | 0,01 | – | Attack 63 %: 5,19 → 0,00; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 29,9 dB | 5120 / 4096 |
| s2_hoehe_0 | sprung | 0,01 | – | Attack 63 %: 6,36 → 5,81; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,0 dB | 5120 / 4096 |
| s2_hoehe_m28 | sprung | 0,02 | – | Attack 63 %: 22,84 → 27,70; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 25,5 dB | 5120 / 4096 |
| s2_hoehe_m35 | sprung | 0,01 | – | Attack 63 %: 18,86 → 19,48; Release 50 %: 154,44 → 164,67; Verlauf im Übergang bis 4,3 dB | 5120 / 4096 |
| s2_neigung | sprung | 0,01 | – | Attack 63 %: 34,90 → 13,96; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 11,9 dB | 5120 / 4096 |
| s2_q_0p3 | sprung | 0,00 | – | Attack 63 %: 29,20 → 14,01; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,4 dB | 5120 / 4096 |
| s2_q_4 | sprung | 0,11 | – | Attack 63 %: 32,18 → 12,70; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,3 dB | 5120 / 4096 |
| s2_ton_p16 | sprung | 0,04 | – | Attack 63 %: 9,05 → 0,00; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 5,9 dB | 5120 / 4096 |
| s2_ton_p160 | sprung | 0,22 | – | Verlauf im Übergang bis 0,8 dB | 5120 / 4096 |
| s2_ton_p32 | sprung | 0,00 | – | Attack 63 %: 22,33 → 30,03; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,0 dB | 5120 / 4096 |
| s2_ton_p68 | sprung | 0,00 | – | Attack 63 %: 46,16 → 18,59; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,3 dB | 5120 / 4096 |
| s2_zeiten_0 | sprung | 0,01 | – | Attack 63 %: 10,99 → 3,70; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,7 dB | 5120 / 4096 |
| s2_zeiten_100 | sprung | 0,01 | – | Attack 63 %: 199,17 → 180,15; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,3 dB | 5120 / 4096 |
| s3_zweiter_ton_1050_m36 | sprung | 0,01 | – | Attack 63 %: 0,49 → 0,67; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 8,1 dB | 5120 / 4096 |
| s3_zweiter_ton_1100_m50 | sprung | 0,01 | – | Attack 63 %: 2,26 → 1,74; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,1 dB | 5120 / 4096 |
| s3_zweiter_ton_1300_m36 | sprung | 0,01 | – | Attack 63 %: 0,49 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 3,2 dB | 5120 / 4096 |
| s4_neigung_an_p12 | kennlinie | 0,31 | – |  | 5120 / 4096 |
| s4_neigung_an_p192 | kennlinie | 0,58 | – |  | 5120 / 4096 |
| s4_neigung_an_p48 | kennlinie | 0,39 | – |  | 5120 / 4096 |
| s4_neigung_aus_p12 | kennlinie | 0,39 | – |  | 5120 / 4096 |
| s4_neigung_aus_p192 | kennlinie | 0,48 | – |  | 5120 / 4096 |
| s4_neigung_aus_p48 | kennlinie | 0,27 | – |  | 5120 / 4096 |
| s5_flach_feld_auto | sprung | 6,18 | 6,18 | Release 50 %: 0,00 → 0,00; Attack 63 %: 0,20 → 0,20; Verlauf im Übergang bis 5,2 dB | 5120 / 4096 |
| s5_flach_feld_auto_band | sprung | 3,64 | 1,60 | Release 50 %: 0,00 → 0,00; Attack 63 %: 0,19 → 0,19 | 0 / 0 |
| s5_flach_schwelle_m60 | sprung | 1,06 | 1,06 | Release 50 %: 0,00 → 0,00; Attack 63 %: 0,19 → 0,19; Verlauf im Übergang bis 3,1 dB | 5120 / 4096 |
| s7_tief_shelf | sprung | 0,00 | – | Attack 63 %: 22,41 → 10,10; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,0 dB | 5120 / 4096 |
| s_auto_aus_stille | sprung | 0,01 | – | Release 50 %: 0,17 → 0,15; Verlauf im Übergang bis 20,8 dB | 5120 / 4096 |
| s_gewicht_q0p3_p16 | sprung | 0,01 | – | Release 50 %: 0,09 → 0,10; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 26,1 dB | 5120 / 4096 |
| s_gewicht_q0p3_p160 | sprung | 0,02 | – | Attack 63 %: 2,06 → 4,45; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,8 dB | 5120 / 4096 |
| s_gewicht_q0p3_p24 | sprung | 0,02 | – | Release 50 %: 0,15 → 0,17; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 45,8 dB | 5120 / 4096 |
| s_gewicht_q0p3_p240 | sprung | 0,00 | – | Attack 63 %: 2,45 → 2,48; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,9 dB | 5120 / 4096 |
| s_gewicht_q0p3_p36 | sprung | 0,01 | – | Release 50 %: 0,26 → 0,27; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 28,2 dB | 5120 / 4096 |
| s_gewicht_q0p3_p4 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_q0p3_p48 | sprung | 0,00 | – | Release 50 %: 0,41 → 0,40; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 30,4 dB | 5120 / 4096 |
| s_gewicht_q0p3_p480 | sprung | 0,24 | – | Verlauf im Übergang bis 20,0 dB | 5120 / 4096 |
| s_gewicht_q0p3_p64 | sprung | 0,01 | – | Attack 63 %: 0,63 → 0,64; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,7 dB | 5120 / 4096 |
| s_gewicht_q0p3_p8 | sprung | 0,01 | – | Release 50 %: 0,05 → 0,05; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,8 dB | 5120 / 4096 |
| s_gewicht_q0p3_p96 | sprung | 0,01 | – | Attack 63 %: 2,63 → 7,56; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,5 dB | 5120 / 4096 |
| s_gewicht_q0p3_p960 | sprung | 0,00 | – | Verlauf im Übergang bis 0,6 dB | 5120 / 4096 |
| s_gewicht_q1_p12 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_q1_p120 | sprung | 0,00 | – | Release 50 %: 1,12 → 1,17; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,8 dB | 5120 / 4096 |
| s_gewicht_q1_p16 | sprung | 0,02 | – | Release 50 %: 0,13 → 0,11; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 28,6 dB | 5120 / 4096 |
| s_gewicht_q1_p160 | sprung | 0,30 | – | Release 50 %: 1,46 → 1,41; Verlauf im Übergang bis 15,3 dB | 5120 / 4096 |
| s_gewicht_q1_p192 | sprung | 0,00 | – | Verlauf im Übergang bis 13,3 dB | 5120 / 4096 |
| s_gewicht_q1_p20 | sprung | 0,00 | – | Release 50 %: 0,15 → 0,14; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 26,0 dB | 5120 / 4096 |
| s_gewicht_q1_p24 | sprung | 0,01 | – | Release 50 %: 0,15 → 0,17; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 31,9 dB | 5120 / 4096 |
| s_gewicht_q1_p240 | sprung | 0,00 | – | Verlauf im Übergang bis 2,4 dB | 5120 / 4096 |
| s_gewicht_q1_p28 | sprung | 0,01 | – | Release 50 %: 0,18 → 0,20; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 18,7 dB | 5120 / 4096 |
| s_gewicht_q1_p32 | sprung | 0,00 | – | Release 50 %: 0,21 → 0,23; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,1 dB | 5120 / 4096 |
| s_gewicht_q1_p320 | sprung | 0,00 | – | Verlauf im Übergang bis 0,1 dB | 5120 / 4096 |
| s_gewicht_q1_p36 | sprung | 0,00 | – | Release 50 %: 0,24 → 0,27; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,8 dB | 5120 / 4096 |
| s_gewicht_q1_p40 | sprung | 0,00 | – | Release 50 %: 0,29 → 0,30; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,9 dB | 5120 / 4096 |
| s_gewicht_q1_p44 | sprung | 0,01 | – | Release 50 %: 0,33 → 0,35; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 27,8 dB | 5120 / 4096 |
| s_gewicht_q1_p48 | sprung | 0,01 | – | Release 50 %: 0,39 → 0,41; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 29,1 dB | 5120 / 4096 |
| s_gewicht_q1_p480 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_q1_p52 | sprung | 0,01 | – | Release 50 %: 0,41 → 0,46; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 34,3 dB | 5120 / 4096 |
| s_gewicht_q1_p60 | sprung | 0,01 | – | Release 50 %: 0,50 → 0,55; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 41,1 dB | 5120 / 4096 |
| s_gewicht_q1_p68 | sprung | 0,01 | – | Release 50 %: 0,57 → 0,62; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,5 dB | 5120 / 4096 |
| s_gewicht_q1_p8 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_q1_p80 | sprung | 0,01 | – | Release 50 %: 0,72 → 0,79; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,0 dB | 5120 / 4096 |
| s_gewicht_q1_p96 | sprung | 0,01 | – | Release 50 %: 0,91 → 0,93; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 18,3 dB | 5120 / 4096 |
| s_gewicht_q4_p36 | sprung | 0,00 | – | Release 50 %: 0,26 → 0,26; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 27,0 dB | 5120 / 4096 |
| s_gewicht_q4_p40 | sprung | 0,00 | – | Release 50 %: 0,25 → 0,29; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,7 dB | 5120 / 4096 |
| s_gewicht_q4_p44 | sprung | 0,02 | – | Release 50 %: 0,25 → 0,27; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,1 dB | 5120 / 4096 |
| s_gewicht_q4_p48 | sprung | 0,11 | – | Release 50 %: 0,35 → 0,42; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 44,3 dB | 5120 / 4096 |
| s_gewicht_q4_p52 | sprung | 0,02 | – | Release 50 %: 0,41 → 0,37; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 34,4 dB | 5120 / 4096 |
| s_gewicht_q4_p56 | sprung | 0,02 | – | Release 50 %: 0,40 → 0,45; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 27,1 dB | 5120 / 4096 |
| s_gewicht_q4_p64 | sprung | 0,01 | – | Release 50 %: 0,52 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,1 dB | 5120 / 4096 |
| s_gewicht_tief_p16 | sprung | 0,00 | – | Verlauf im Übergang bis 0,0 dB | 5120 / 4096 |
| s_gewicht_tief_p192 | sprung | 0,01 | – | Attack 63 %: 6,96 → 1,67; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 27,7 dB | 5120 / 4096 |
| s_gewicht_tief_p24 | sprung | 0,95 | – | Verlauf im Übergang bis 17,5 dB | 5120 / 4096 |
| s_gewicht_tief_p32 | sprung | 0,00 | – | Release 50 %: 0,29 → 0,26; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,4 dB | 5120 / 4096 |
| s_gewicht_tief_p40 | sprung | 0,00 | – | Release 50 %: 0,31 → 0,33; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,8 dB | 5120 / 4096 |
| s_gewicht_tief_p48 | sprung | 0,00 | – | Release 50 %: 0,39 → 0,39; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,6 dB | 5120 / 4096 |
| s_gewicht_tief_p480 | sprung | 0,02 | – | Attack 63 %: 7,90 → 4,62; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 43,7 dB | 5120 / 4096 |
| s_gewicht_tief_p64 | sprung | 0,02 | – | Release 50 %: 0,56 → 0,56; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,6 dB | 5120 / 4096 |
| s_gewicht_tief_p96 | sprung | 0,00 | – | Attack 63 %: 0,93 → 0,89; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,7 dB | 5120 / 4096 |
| s_gewicht_tief_p960 | sprung | 2,08 | – | Attack 63 %: 19,43 → 9,30; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 31,6 dB | 5120 / 4096 |
| s_neben_aufloesung_hoch_a | sprung | 0,09 | 0,09 | Attack 63 %: 3,83 → 0,89; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,5 dB | 9216 / 8192 |
| s_neben_aufloesung_hoch_b | sprung | 1,95 | 1,95 | Attack 63 %: 6,12 → 0,74; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,8 dB | 9216 / 8192 |
| s_neben_aufloesung_hoch_c | sprung | 0,14 | 0,14 | Attack 63 %: 6,53 → 0,96; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,9 dB | 9216 / 8192 |
| s_neben_aufloesung_hoch_d | sprung | 0,17 | 0,17 | Attack 63 %: 15,32 → 0,89; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,2 dB | 9216 / 8192 |
| s_neben_aufloesung_hoch_e | sprung | 0,10 | 0,10 | Attack 63 %: 7,95 → 0,59; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 28,1 dB | 9216 / 8192 |
| s_neben_aufloesung_niedrig_a | sprung | 1,74 | 1,74 | Attack 63 %: 7,16 → 7,23; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 28,9 dB | 3072 / 2048 |
| s_neben_aufloesung_niedrig_b | sprung | 0,22 | 0,22 | Attack 63 %: 6,62 → 7,10; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 9,8 dB | 3072 / 2048 |
| s_neben_aufloesung_niedrig_c | sprung | 5,21 | 5,21 | Attack 63 %: 7,37 → 7,56; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 9,7 dB | 3072 / 2048 |
| s_neben_aufloesung_niedrig_d | sprung | 0,19 | 0,19 | Attack 63 %: 5,46 → 6,20; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,7 dB | 3072 / 2048 |
| s_neben_aufloesung_niedrig_e | sprung | 0,13 | 0,13 | Attack 63 %: 1,33 → 1,69; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,8 dB | 3072 / 2048 |
| s_neben_band_a | sprung | 0,49 | 0,21 | Attack 63 %: 2,90 → 3,24; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s_neben_band_b | sprung | 0,50 | 0,22 | Attack 63 %: 2,81 → 3,17; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s_neben_band_c | sprung | 0,22 | 0,12 | Attack 63 %: 2,40 → 2,48; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s_neben_band_d | sprung | 0,25 | 0,08 | Attack 63 %: 1,87 → 2,06; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s_neben_band_e | sprung | 0,37 | 0,12 | Attack 63 %: 0,81 → 0,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| s_neben_dichte_0_pegel_0_a | sprung | 1,97 | 1,97 | Attack 63 %: 0,49 → 0,65; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 37,0 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_0_b | sprung | 0,65 | 0,65 | Attack 63 %: 0,69 → 0,91; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,2 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_0_c | sprung | 1,28 | 1,28 | Attack 63 %: 0,84 → 0,76; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,5 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_0_d | sprung | 0,56 | 0,56 | Attack 63 %: 0,60 → 0,69; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,9 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_0_e | sprung | 0,49 | 0,49 | Attack 63 %: 0,50 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 29,2 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m10_a | sprung | 0,52 | 0,52 | Attack 63 %: 11,25 → 2,26; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,9 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m10_b | sprung | 0,15 | 0,15 | Attack 63 %: 15,97 → 1,94; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 9,9 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m10_c | sprung | 0,36 | 0,36 | Attack 63 %: 13,96 → 6,12; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,1 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m10_d | sprung | 0,10 | 0,10 | Attack 63 %: 37,15 → 2,16; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 18,5 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m10_e | sprung | 0,06 | 0,06 | Attack 63 %: 15,55 → 1,46; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 25,3 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m20_a | sprung | 2,40 | 2,40 | Attack 63 %: 21,37 → 7,20; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 10,2 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m20_b | sprung | 0,10 | 0,10 | Attack 63 %: 21,32 → 7,20; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 6,5 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m20_c | sprung | 0,59 | 0,59 | Attack 63 %: 20,89 → 9,39; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 26,2 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m20_d | sprung | 0,13 | 0,13 | Attack 63 %: 16,51 → 5,45; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,9 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m20_e | sprung | 0,11 | 0,11 | Attack 63 %: 10,09 → 2,31; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,4 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m30_a | sprung | 2,52 | 2,52 | Attack 63 %: 11,64 → 7,64; Release 50 %: 0,90 → 0,84; Verlauf im Übergang bis 4,4 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m30_b | sprung | 1,38 | 1,38 | Attack 63 %: 11,43 → 7,48; Release 50 %: 1,06 → 0,91; Verlauf im Übergang bis 9,9 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m30_c | sprung | 4,29 | 4,29 | Attack 63 %: 14,86 → 15,13; Release 50 %: 4,69 → 2,84; Verlauf im Übergang bis 22,1 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m30_d | sprung | 1,25 | 1,25 | Attack 63 %: 14,97 → 5,81; Release 50 %: 1,86 → 2,74; Verlauf im Übergang bis 19,4 dB | 5120 / 4096 |
| s_neben_dichte_0_pegel_m30_e | sprung | 1,02 | 1,02 | Release 50 %: 3,33 → 0,63; Attack 63 %: 94,88 → 95,56; Verlauf im Übergang bis 4,5 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_0_a | sprung | 1,11 | 1,11 | Attack 63 %: 0,49 → 0,81; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,3 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_0_b | sprung | 0,62 | 0,62 | Attack 63 %: 0,68 → 0,87; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,7 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_0_c | sprung | 0,94 | 0,94 | Attack 63 %: 0,56 → 0,86; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 38,5 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_0_d | sprung | 2,51 | 2,51 | Attack 63 %: 0,49 → 0,83; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 25,6 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_0_e | sprung | 0,97 | 0,97 | Attack 63 %: 0,48 → 0,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 24,9 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m10_a | sprung | 0,44 | 0,44 | Release 50 %: 0,47 → 0,89; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,6 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m10_b | sprung | 2,41 | 2,41 | Release 50 %: 0,47 → 0,90; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,6 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m10_c | sprung | 0,60 | 0,60 | Release 50 %: 0,45 → 1,45; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 16,9 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m10_d | sprung | 1,38 | 1,38 | Attack 63 %: 7,26 → 2,33; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 19,9 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m10_e | sprung | 0,75 | 0,75 | Release 50 %: 0,46 → 0,50; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,0 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m20_a | sprung | 2,53 | 2,53 | Attack 63 %: 14,66 → 4,16; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,5 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m20_b | sprung | 5,56 | 5,56 | Attack 63 %: 14,32 → 4,05; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,8 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m20_c | sprung | 0,32 | 0,32 | Attack 63 %: 14,22 → 4,13; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 25,8 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m20_d | sprung | 0,95 | 0,95 | Attack 63 %: 9,46 → 7,59; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 18,9 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m20_e | sprung | 0,21 | 0,21 | Release 50 %: 0,69 → 2,83; Attack 63 %: 0,00 → 0,00; Verlauf im Übergang bis 17,5 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m30_a | sprung | 0,80 | 0,66 | Attack 63 %: 7,63 → 7,20; Release 50 %: 0,58 → 0,78; Verlauf im Übergang bis 3,7 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m30_b | sprung | 1,47 | 1,47 | Attack 63 %: 7,49 → 7,21; Release 50 %: 1,00 → 0,85; Verlauf im Übergang bis 3,4 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m30_c | sprung | 2,32 | 2,32 | Attack 63 %: 8,79 → 9,76; Release 50 %: 1,29 → 1,23; Verlauf im Übergang bis 12,3 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m30_d | sprung | 2,97 | 2,97 | Attack 63 %: 5,77 → 5,62; Release 50 %: 5,64 → 11,21; Verlauf im Übergang bis 17,5 dB | 5120 / 4096 |
| s_neben_dichte_100_pegel_m30_e | sprung | 2,07 | 2,07 | Release 50 %: 0,48 → 0,49; Attack 63 %: 95,16 → 95,72; Verlauf im Übergang bis 15,3 dB | 5120 / 4096 |
| s_neben_dichte_25_pegel_m10_a | sprung | 2,22 | 2,22 | Attack 63 %: 10,66 → 2,26; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 12,1 dB | 5120 / 4096 |
| s_neben_dichte_25_pegel_m10_b | sprung | 0,17 | 0,17 | Attack 63 %: 13,48 → 2,19; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,4 dB | 5120 / 4096 |
| s_neben_dichte_25_pegel_m10_c | sprung | 0,13 | 0,13 | Attack 63 %: 14,17 → 6,97; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 11,1 dB | 5120 / 4096 |
| s_neben_dichte_25_pegel_m10_d | sprung | 0,21 | 0,21 | Attack 63 %: 31,25 → 3,31; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 13,5 dB | 5120 / 4096 |
| s_neben_dichte_25_pegel_m10_e | sprung | 0,15 | 0,15 | Attack 63 %: 14,87 → 1,65; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 26,4 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_0_a | sprung | 4,81 | 4,81 | Attack 63 %: 0,50 → 0,83; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,4 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_0_b | sprung | 1,61 | 1,61 | Attack 63 %: 0,50 → 0,88; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 29,4 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_0_c | sprung | 6,47 | 6,47 | Attack 63 %: 0,82 → 0,87; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 25,7 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_0_d | sprung | 0,11 | 0,11 | Attack 63 %: 0,68 → 0,84; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 22,3 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_0_e | sprung | 0,12 | 0,12 | Attack 63 %: 0,49 → 0,50; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 17,0 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m10_a | sprung | 1,12 | 1,12 | Attack 63 %: 7,70 → 2,25; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 29,1 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m10_b | sprung | 1,13 | 1,13 | Attack 63 %: 10,91 → 2,56; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 9,3 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m10_c | sprung | 0,14 | 0,14 | Attack 63 %: 10,02 → 3,30; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 10,0 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m10_d | sprung | 0,85 | 0,85 | Attack 63 %: 21,40 → 2,47; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,0 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m10_e | sprung | 0,16 | 0,16 | Attack 63 %: 12,81 → 1,86; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 39,1 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m20_a | sprung | 0,25 | 0,25 | Attack 63 %: 21,59 → 5,37; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 8,8 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m20_b | sprung | 0,94 | 0,94 | Attack 63 %: 21,36 → 4,70; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 9,0 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m20_c | sprung | 0,11 | 0,11 | Attack 63 %: 15,92 → 8,41; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 8,3 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m20_d | sprung | 3,67 | 3,67 | Attack 63 %: 15,61 → 7,11; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 24,6 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m20_e | sprung | 0,11 | 0,11 | Attack 63 %: 10,08 → 3,93; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 28,2 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m30_a | sprung | 2,17 | 2,17 | Attack 63 %: 11,81 → 7,34; Release 50 %: 0,57 → 0,78; Verlauf im Übergang bis 4,9 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m30_b | sprung | 1,90 | 1,90 | Attack 63 %: 11,56 → 7,36; Release 50 %: 0,87 → 0,78; Verlauf im Übergang bis 7,4 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m30_c | sprung | 0,59 | 0,59 | Attack 63 %: 14,78 → 15,21; Release 50 %: 1,73 → 1,40; Verlauf im Übergang bis 10,1 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m30_d | sprung | 4,85 | 4,85 | Attack 63 %: 14,19 → 5,73; Release 50 %: 0,46 → 11,82; Verlauf im Übergang bis 18,2 dB | 5120 / 4096 |
| s_neben_dichte_50_pegel_m30_e | sprung | 0,89 | 0,89 | Release 50 %: 2,99 → 0,50; Attack 63 %: 94,85 → 95,69; Verlauf im Übergang bis 14,7 dB | 5120 / 4096 |
| s_neben_dichte_75_pegel_m10_a | sprung | 1,64 | 1,64 | Attack 63 %: 5,60 → 2,34; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 11,0 dB | 5120 / 4096 |
| s_neben_dichte_75_pegel_m10_b | sprung | 0,19 | 0,19 | Attack 63 %: 6,74 → 2,34; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 9,3 dB | 5120 / 4096 |
| s_neben_dichte_75_pegel_m10_c | sprung | 0,19 | 0,19 | Attack 63 %: 7,76 → 3,17; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 8,9 dB | 5120 / 4096 |
| s_neben_dichte_75_pegel_m10_d | sprung | 0,92 | 0,92 | Attack 63 %: 21,47 → 2,39; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 11,7 dB | 5120 / 4096 |
| s_neben_dichte_75_pegel_m10_e | sprung | 0,22 | 0,22 | Attack 63 %: 10,38 → 1,99; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 19,4 dB | 5120 / 4096 |
| s_neben_dyn_12_a | sprung | 1,89 | 1,89 | Release 50 %: 0,16 → 0,00; Release 50 %: 26,72 → 27,71; Verlauf im Übergang bis 7,5 dB | 5120 / 4096 |
| s_neben_dyn_12_b | sprung | 1,29 | 1,29 | Release 50 %: 17,15 → 14,86; Verlauf im Übergang bis 6,8 dB | 5120 / 4096 |
| s_neben_dyn_12_c | sprung | 0,14 | 0,14 | Release 50 %: 0,14 → 0,00; Release 50 %: 6,92 → 7,23; Verlauf im Übergang bis 8,7 dB | 5120 / 4096 |
| s_neben_dyn_12_d | sprung | 1,27 | 1,27 | Release 50 %: 0,19 → 0,00; Release 50 %: 7,73 → 8,03; Verlauf im Übergang bis 6,0 dB | 5120 / 4096 |
| s_neben_dyn_12_e | sprung | 0,07 | 0,07 | Release 50 %: 0,11 → 0,25; Release 50 %: 6,54 → 6,74; Verlauf im Übergang bis 9,4 dB | 5120 / 4096 |
| s_neben_f_250_a | sprung | 1,44 | 1,44 | Attack 63 %: 16,33 → 4,90; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 9,4 dB | 5120 / 4096 |
| s_neben_f_250_b | sprung | 0,47 | 0,47 | Attack 63 %: 16,52 → 4,79; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 11,5 dB | 5120 / 4096 |
| s_neben_f_250_c | sprung | 3,28 | 3,28 | Attack 63 %: 12,14 → 4,02; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,3 dB | 5120 / 4096 |
| s_neben_f_250_d | sprung | 0,61 | 0,61 | Attack 63 %: 15,60 → 5,52; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,8 dB | 5120 / 4096 |
| s_neben_f_250_e | sprung | 0,36 | 0,36 | Attack 63 %: 37,94 → 15,77; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 31,2 dB | 5120 / 4096 |
| s_neben_f_4000_a | sprung | 0,31 | 0,31 | Release 50 %: 0,10 → 0,11; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 14,4 dB | 5120 / 4096 |
| s_neben_f_4000_b | sprung | 0,10 | 0,10 | Release 50 %: 0,10 → 0,11; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 32,6 dB | 5120 / 4096 |
| s_neben_f_4000_c | sprung | 0,13 | 0,13 | Release 50 %: 0,11 → 0,12; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 15,9 dB | 5120 / 4096 |
| s_neben_f_4000_d | sprung | 0,09 | 0,09 | Release 50 %: 0,11 → 0,11; Attack 63 %: 0,00 → 0,00; Verlauf im Übergang bis 19,6 dB | 5120 / 4096 |
| s_neben_f_4000_e | sprung | 0,09 | 0,09 | Release 50 %: 0,11 → 0,11; Attack 63 %: 0,00 → 0,00; Verlauf im Übergang bis 22,8 dB | 5120 / 4096 |
| s_neben_feld_auto_a | sprung | 2,27 | 2,27 | Attack 63 %: 15,28 → 0,50; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,6 dB | 5120 / 4096 |
| s_neben_feld_auto_b | sprung | 1,36 | 1,36 | Attack 63 %: 14,96 → 0,50; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 18,0 dB | 5120 / 4096 |
| s_neben_feld_auto_c | sprung | 1,03 | 1,03 | Attack 63 %: 14,16 → 0,58; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 29,4 dB | 5120 / 4096 |
| s_neben_feld_auto_d | sprung | 5,06 | 5,06 | Attack 63 %: 11,90 → 0,00; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 19,9 dB | 5120 / 4096 |
| s_neben_feld_auto_e | sprung | 1,08 | 1,08 | Attack 63 %: 5,53 → 0,71; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 29,9 dB | 5120 / 4096 |
| s_schwelle_p16 | kennlinie | 0,26 | – |  | 5120 / 4096 |
| s_schwelle_p24 | kennlinie | 0,33 | – |  | 5120 / 4096 |
| s_schwelle_p32 | kennlinie | 0,65 | – |  | 5120 / 4096 |
| s_schwelle_p68 | kennlinie | 0,24 | – |  | 5120 / 4096 |
| s_schwelle_p96 | kennlinie | 0,27 | – |  | 5120 / 4096 |
| s_zeiten_0 | sprung | 0,01 | – | Attack 63 %: 0,49 → 0,44; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 23,3 dB | 5120 / 4096 |
| s_zeiten_100 | sprung | 0,02 | – | Attack 63 %: 146,01 → 81,49; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,7 dB | 5120 / 4096 |
| s_zeiten_50 | sprung | 0,01 | – | Attack 63 %: 1,40 → 0,48; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,4 dB | 5120 / 4096 |
| s_zeiten_aufloesung_hoch | sprung | 0,01 | – | Attack 63 %: 6,36 → 0,44; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 20,1 dB | 9216 / 8192 |
| s_zeiten_aufloesung_niedrig | sprung | 0,03 | – | Attack 63 %: 11,44 → 6,85; Release 50 %: 0,00 → 0,00; Verlauf im Übergang bis 21,1 dB | 3072 / 2048 |
| x_durch_mit_kamm | sprung | 0,00 | 0,00 |  | 0 / 0 |
| z10_stoesse_100 | sprung | 1,17 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,45 → 1,45; Attack 63 %: 9,28 → 9,81; Release 50 %: 0,00 → 0,00; Attack 63 %: 33,23 → 35,06; Release 50 %: 0,00 → 0,00; Attack 63 %: 38,27 → 42,80; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z10_stoesse_50 | sprung | 0,32 | – | Attack 63 %: 0,47 → 0,47; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,28 → 3,32; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,38; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_0 | sprung | 0,22 | – | Attack 63 %: 1,01 → 1,06; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_10 | sprung | 0,04 | – | Attack 63 %: 1,02 → 1,07; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_100 | sprung | 0,04 | – | Attack 63 %: 38,23 → 38,26; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_25 | sprung | 0,04 | – | Attack 63 %: 1,19 → 1,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_50 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_75 | sprung | 0,04 | – | Attack 63 %: 12,78 → 12,81; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z1_attack_90 | sprung | 0,04 | – | Attack 63 %: 25,42 → 25,46; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_0 | sprung | 0,11 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_10 | sprung | 0,11 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_100 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_25 | sprung | 0,07 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_75 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z2_release_90 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_0_50 | sprung | 0,07 | – | Attack 63 %: 3,31 → 3,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m20_0 | sprung | 0,11 | – | Attack 63 %: 1,10 → 1,16; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m20_100 | sprung | 0,01 | – | Attack 63 %: 38,37 → 38,33; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m20_50 | sprung | 0,05 | – | Attack 63 %: 3,40 → 3,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m28_50 | sprung | 0,11 | – | Attack 63 %: 3,79 → 3,73; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m34_0 | sprung | 0,11 | – | Attack 63 %: 1,68 → 1,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m34_100 | sprung | 0,08 | – | Attack 63 %: 39,54 → 38,76; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m34_50 | sprung | 0,08 | – | Attack 63 %: 3,99 → 3,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z3_hoehe_m37_50 | sprung | 0,06 | – | Attack 63 %: 4,10 → 3,96; Release 50 %: 0,49 → 0,49 | 0 / 0 |
| z4_dyn_12 | sprung | 0,05 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 232,30 → 233,22 | 0 / 0 |
| z4_dyn_6 | sprung | 0,03 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 232,49 → 233,30 | 0 / 0 |
| z4_dyn_m3 | sprung | 0,01 | – | Attack 63 %: 3,32 → 3,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z4_dyn_m30 | sprung | 0,16 | – | Attack 63 %: 3,55 → 3,55; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_100_0 | sprung | 0,14 | – | Attack 63 %: 4,50 → 4,50; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_100_100 | sprung | 0,12 | – | Attack 63 %: 92,77 → 92,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_100_50 | sprung | 0,07 | – | Attack 63 %: 6,89 → 6,92; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_12000_50 | sprung | 0,09 | – | Attack 63 %: 1,99 → 2,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_4000_0 | sprung | 0,07 | – | Attack 63 %: 1,04 → 1,06; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_4000_100 | sprung | 0,09 | – | Attack 63 %: 25,34 → 25,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_4000_50 | sprung | 0,07 | – | Attack 63 %: 2,56 → 2,61; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_40_0 | sprung | 0,21 | – | Attack 63 %: 11,09 → 11,09; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_40_100 | sprung | 0,13 | – | Attack 63 %: 106,75 → 103,71; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z5_f_40_50 | sprung | 0,09 | – | Attack 63 %: 11,99 → 11,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z6_q_0p3_0 | sprung | 0,08 | – | Attack 63 %: 3,30 → 3,35; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z6_q_0p3_50 | sprung | 0,05 | – | Attack 63 %: 6,81 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z6_q_10_0 | sprung | 0,60 | – | Attack 63 %: 1,62 → 1,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z6_q_10_50 | sprung | 0,23 | – | Attack 63 %: 2,56 → 2,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z7_feld_auto_dyn_12 | sprung | 0,15 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 95,74 → 97,07 | 0 / 0 |
| z7_feld_auto_dyn_m12 | sprung | 0,15 | – | Attack 63 %: 3,37 → 3,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z7_schwelle_auto_0 | sprung | 0,38 | – | Attack 63 %: 1,00 → 1,05; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z7_schwelle_auto_100 | sprung | 2,07 | – | Attack 63 %: 38,84 → 38,25; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z7_schwelle_auto_dyn_12 | sprung | 0,15 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 95,74 → 97,07 | 0 / 0 |
| z7_schwelle_auto_dyn_m12 | sprung | 0,15 | – | Attack 63 %: 3,37 → 3,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z8_tief_shelf_0 | sprung | 0,18 | – | Attack 63 %: 2,73 → 2,75; Release 50 %: 97,29 → 97,23 | 0 / 0 |
| z8_tief_shelf_50 | sprung | 0,20 | – | Attack 63 %: 8,91 → 8,65; Release 50 %: 261,35 → 257,07 | 0 / 0 |
| z_att_dyn_12_100 | sprung | 0,14 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 64,19 → 64,83 | 0 / 0 |
| z_att_dyn_12_50 | sprung | 0,36 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 64,19 → 64,83 | 0 / 0 |
| z_att_dyn_m18_100 | sprung | 0,22 | – | Attack 63 %: 38,26 → 38,28; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_dyn_m18_50 | sprung | 0,10 | – | Attack 63 %: 3,35 → 3,40; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_dyn_m30_100 | sprung | 0,36 | – | Attack 63 %: 38,62 → 38,42; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_dyn_m30_50 | sprung | 0,16 | – | Attack 63 %: 3,55 → 3,55; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_dyn_m3_100 | sprung | 0,04 | – | Attack 63 %: 38,22 → 38,25 | 0 / 0 |
| z_att_dyn_m3_50 | sprung | 0,14 | – | Attack 63 %: 3,32 → 3,36 | 0 / 0 |
| z_att_dyn_m6_100 | sprung | 0,07 | – | Attack 63 %: 38,22 → 38,25; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_dyn_m6_50 | sprung | 0,04 | – | Attack 63 %: 3,32 → 3,36; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p1_0 | sprung | 0,16 | – | Attack 63 %: 4,36 → 4,41; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p1_100 | sprung | 0,15 | – | Attack 63 %: 92,51 → 93,34; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p1_25 | sprung | 0,15 | – | Attack 63 %: 4,71 → 4,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p1_50 | sprung | 0,15 | – | Attack 63 %: 9,86 → 9,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p1_75 | sprung | 0,15 | – | Attack 63 %: 32,24 → 32,54; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p3_0 | sprung | 0,15 | – | Attack 63 %: 3,30 → 3,35; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p3_100 | sprung | 0,15 | – | Attack 63 %: 59,62 → 59,65; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p3_25 | sprung | 0,15 | – | Attack 63 %: 3,52 → 3,57; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p3_50 | sprung | 0,15 | – | Attack 63 %: 6,81 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_0p3_75 | sprung | 0,15 | – | Attack 63 %: 21,11 → 21,15; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_10_0 | sprung | 0,23 | – | Attack 63 %: 1,63 → 1,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_10_100 | sprung | 0,23 | – | Attack 63 %: 27,17 → 27,41; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_10_25 | sprung | 0,23 | – | Attack 63 %: 1,63 → 1,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_10_50 | sprung | 0,23 | – | Attack 63 %: 2,57 → 2,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_10_75 | sprung | 0,23 | – | Attack 63 %: 8,73 → 8,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_1_0 | sprung | 0,15 | – | Attack 63 %: 1,01 → 1,06; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_1_100 | sprung | 0,14 | – | Attack 63 %: 38,23 → 38,26; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_1_25 | sprung | 0,14 | – | Attack 63 %: 1,19 → 1,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_1_50 | sprung | 0,14 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_1_75 | sprung | 0,14 | – | Attack 63 %: 12,78 → 12,81; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_3_0 | sprung | 0,14 | – | Attack 63 %: 0,55 → 0,56; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_3_100 | sprung | 0,14 | – | Attack 63 %: 29,75 → 30,05; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_3_25 | sprung | 0,14 | – | Attack 63 %: 0,60 → 0,62; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_3_50 | sprung | 0,14 | – | Attack 63 %: 1,97 → 2,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_3_75 | sprung | 0,14 | – | Attack 63 %: 9,48 → 9,60; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_40_0 | sprung | 1,11 | – | Attack 63 %: 6,69 → 6,67; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_40_100 | sprung | 1,11 | – | Attack 63 %: 26,56 → 27,01; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_40_25 | sprung | 1,11 | – | Attack 63 %: 6,69 → 6,67; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_40_50 | sprung | 1,11 | – | Attack 63 %: 6,85 → 6,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_1000_q_40_75 | sprung | 1,11 | – | Attack 63 %: 11,09 → 11,46; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p1_0 | sprung | 0,21 | – | Attack 63 %: 4,90 → 4,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p1_100 | sprung | 0,15 | – | Attack 63 %: 110,29 → 109,57; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p1_25 | sprung | 0,15 | – | Attack 63 %: 4,96 → 4,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p1_50 | sprung | 0,15 | – | Attack 63 %: 10,71 → 10,65; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p1_75 | sprung | 0,15 | – | Attack 63 %: 37,37 → 37,14; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p3_0 | sprung | 0,16 | – | Attack 63 %: 4,74 → 4,73; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p3_100 | sprung | 0,15 | – | Attack 63 %: 109,35 → 107,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p3_25 | sprung | 0,15 | – | Attack 63 %: 4,80 → 4,80; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p3_50 | sprung | 0,15 | – | Attack 63 %: 9,72 → 9,60; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_0p3_75 | sprung | 0,15 | – | Attack 63 %: 36,45 → 35,93; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_10_0 | sprung | 0,16 | – | Attack 63 %: 16,19 → 16,11; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_10_100 | sprung | 0,18 | – | Attack 63 %: 62,39 → 61,38; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_10_25 | sprung | 0,18 | – | Attack 63 %: 16,20 → 16,11; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_10_50 | sprung | 0,18 | – | Attack 63 %: 16,67 → 16,60; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_10_75 | sprung | 0,18 | – | Attack 63 %: 26,72 → 26,67; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_1_0 | sprung | 0,15 | – | Attack 63 %: 4,50 → 4,50 | 0 / 0 |
| z_att_f_100_q_1_100 | sprung | 0,15 | – | Attack 63 %: 92,84 → 92,85 | 0 / 0 |
| z_att_f_100_q_1_25 | sprung | 0,15 | – | Attack 63 %: 4,55 → 4,55 | 0 / 0 |
| z_att_f_100_q_1_50 | sprung | 0,15 | – | Attack 63 %: 6,90 → 6,92 | 0 / 0 |
| z_att_f_100_q_1_75 | sprung | 0,15 | – | Attack 63 %: 29,82 → 29,84 | 0 / 0 |
| z_att_f_100_q_3_0 | sprung | 0,15 | – | Attack 63 %: 5,16 → 5,14 | 0 / 0 |
| z_att_f_100_q_3_100 | sprung | 0,17 | – | Attack 63 %: 69,17 → 67,79 | 0 / 0 |
| z_att_f_100_q_3_25 | sprung | 0,17 | – | Attack 63 %: 5,22 → 5,20 | 0 / 0 |
| z_att_f_100_q_3_50 | sprung | 0,17 | – | Attack 63 %: 7,15 → 7,08 | 0 / 0 |
| z_att_f_100_q_3_75 | sprung | 0,17 | – | Attack 63 %: 22,13 → 21,72 | 0 / 0 |
| z_att_f_100_q_40_0 | sprung | 0,13 | – | Attack 63 %: 66,95 → 66,59; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_40_100 | sprung | 0,32 | – | Attack 63 %: 92,91 → 93,69; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_40_25 | sprung | 0,13 | – | Attack 63 %: 66,94 → 66,59; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_40_50 | sprung | 0,13 | – | Attack 63 %: 66,95 → 66,59; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_100_q_40_75 | sprung | 0,27 | – | Attack 63 %: 68,95 → 69,06; Attack 63 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p1_0 | sprung | 0,14 | – | Attack 63 %: 3,11 → 3,16; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p1_100 | sprung | 0,15 | – | Attack 63 %: 36,86 → 36,51; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p1_25 | sprung | 0,15 | – | Attack 63 %: 3,24 → 3,29; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p1_50 | sprung | 0,15 | – | Attack 63 %: 5,22 → 5,24; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p1_75 | sprung | 0,15 | – | Attack 63 %: 13,79 → 13,71; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p3_0 | sprung | 0,15 | – | Attack 63 %: 1,96 → 2,01; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p3_100 | sprung | 0,14 | – | Attack 63 %: 26,21 → 26,32; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p3_25 | sprung | 0,14 | – | Attack 63 %: 2,06 → 2,11; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p3_50 | sprung | 0,14 | – | Attack 63 %: 3,48 → 3,53; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_0p3_75 | sprung | 0,14 | – | Attack 63 %: 9,63 → 9,70; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_10_0 | sprung | 0,16 | – | Attack 63 %: 0,19 → 0,21; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_10_100 | sprung | 0,16 | – | Attack 63 %: 16,96 → 17,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_10_25 | sprung | 0,16 | – | Attack 63 %: 0,24 → 0,27; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_10_50 | sprung | 0,16 | – | Attack 63 %: 1,17 → 1,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_10_75 | sprung | 0,16 | – | Attack 63 %: 5,45 → 5,56; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_1_0 | sprung | 0,14 | – | Attack 63 %: 0,81 → 0,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_1_100 | sprung | 0,14 | – | Attack 63 %: 19,73 → 19,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_1_25 | sprung | 0,14 | – | Attack 63 %: 0,88 → 0,93; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_1_50 | sprung | 0,14 | – | Attack 63 %: 1,99 → 2,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_1_75 | sprung | 0,14 | – | Attack 63 %: 6,80 → 6,83; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_3_0 | sprung | 0,14 | – | Attack 63 %: 0,12 → 0,14; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_3_100 | sprung | 0,14 | – | Attack 63 %: 17,40 → 17,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_3_25 | sprung | 0,14 | – | Attack 63 %: 0,18 → 0,19; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_3_50 | sprung | 0,14 | – | Attack 63 %: 1,19 → 1,22; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_3_75 | sprung | 0,17 | – | Attack 63 %: 5,58 → 5,73; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_40_0 | sprung | 0,29 | – | Attack 63 %: 0,58 → 0,58; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_40_100 | sprung | 0,28 | – | Attack 63 %: 16,84 → 17,14; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_40_25 | sprung | 0,29 | – | Attack 63 %: 0,60 → 0,61; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_40_50 | sprung | 0,28 | – | Attack 63 %: 1,29 → 1,39; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_12000_q_40_75 | sprung | 0,28 | – | Attack 63 %: 5,41 → 5,59; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p1_0 | sprung | 0,15 | – | Attack 63 %: 4,42 → 4,48; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p1_100 | sprung | 0,15 | – | Attack 63 %: 60,50 → 59,69; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p1_25 | sprung | 0,15 | – | Attack 63 %: 4,64 → 4,70; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p1_50 | sprung | 0,15 | – | Attack 63 %: 7,92 → 7,93; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p1_75 | sprung | 0,15 | – | Attack 63 %: 22,17 → 21,95; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p3_0 | sprung | 0,15 | – | Attack 63 %: 3,34 → 3,41; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p3_100 | sprung | 0,15 | – | Attack 63 %: 40,69 → 40,18; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p3_25 | sprung | 0,15 | – | Attack 63 %: 3,49 → 3,56; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p3_50 | sprung | 0,15 | – | Attack 63 %: 5,67 → 5,71; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_0p3_75 | sprung | 0,15 | – | Attack 63 %: 15,16 → 15,04; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_10_0 | sprung | 0,17 | – | Attack 63 %: 0,56 → 0,56; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_10_100 | sprung | 0,17 | – | Attack 63 %: 20,67 → 21,35; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_10_25 | sprung | 0,17 | – | Attack 63 %: 0,59 → 0,59; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_10_50 | sprung | 0,17 | – | Attack 63 %: 1,49 → 1,56; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_10_75 | sprung | 0,19 | – | Attack 63 %: 6,63 → 6,87; Release 50 %: 0,00 → 0,00 | 0 / 0 |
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
| z_att_f_3000_q_40_0 | sprung | 0,50 | – | Attack 63 %: 2,24 → 2,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_40_100 | sprung | 0,50 | – | Attack 63 %: 20,24 → 20,35; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_40_25 | sprung | 0,50 | – | Attack 63 %: 2,24 → 2,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_40_50 | sprung | 0,50 | – | Attack 63 %: 2,71 → 2,80; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_3000_q_40_75 | sprung | 0,50 | – | Attack 63 %: 6,70 → 6,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p1_0 | sprung | 0,29 | – | Attack 63 %: 4,22 → 4,24; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p1_100 | sprung | 0,29 | – | Attack 63 %: 110,84 → 108,19; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p1_25 | sprung | 0,29 | – | Attack 63 %: 4,60 → 4,61; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p1_50 | sprung | 0,29 | – | Attack 63 %: 10,83 → 10,70; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p1_75 | sprung | 0,29 | – | Attack 63 %: 37,91 → 37,07; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p3_0 | sprung | 0,15 | – | Attack 63 %: 3,26 → 3,29; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p3_100 | sprung | 0,15 | – | Attack 63 %: 95,72 → 94,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p3_25 | sprung | 0,15 | – | Attack 63 %: 3,64 → 3,67; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p3_50 | sprung | 0,15 | – | Attack 63 %: 8,93 → 8,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_0p3_75 | sprung | 0,15 | – | Attack 63 %: 32,40 → 32,02; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_10_0 | sprung | 0,45 | – | Attack 63 %: 5,40 → 5,38; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_10_100 | sprung | 0,45 | – | Attack 63 %: 40,33 → 40,15; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_10_25 | sprung | 0,45 | – | Attack 63 %: 5,40 → 5,38; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_10_50 | sprung | 0,45 | – | Attack 63 %: 6,19 → 6,24; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_10_75 | sprung | 0,45 | – | Attack 63 %: 13,89 → 14,00; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_1_0 | sprung | 0,15 | – | Attack 63 %: 1,60 → 1,61; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_1_100 | sprung | 0,15 | – | Attack 63 %: 59,40 → 59,52; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_1_25 | sprung | 0,15 | – | Attack 63 %: 1,64 → 1,64; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_1_50 | sprung | 0,15 | – | Attack 63 %: 4,67 → 4,72; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_1_75 | sprung | 0,15 | – | Attack 63 %: 19,40 → 19,46; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_3_0 | sprung | 0,15 | – | Attack 63 %: 1,74 → 1,74; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_3_100 | sprung | 0,15 | – | Attack 63 %: 44,91 → 44,88; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_3_25 | sprung | 0,15 | – | Attack 63 %: 1,79 → 1,80; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_3_50 | sprung | 0,15 | – | Attack 63 %: 3,40 → 3,42; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_3_75 | sprung | 0,15 | – | Attack 63 %: 14,29 → 14,30; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_40_0 | sprung | 3,00 | – | Attack 63 %: 22,29 → 22,20; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_40_100 | sprung | 3,00 | – | Attack 63 %: 45,00 → 45,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_40_25 | sprung | 3,00 | – | Attack 63 %: 22,29 → 22,20; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_40_50 | sprung | 3,00 | – | Attack 63 %: 22,29 → 22,21; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_300_q_40_75 | sprung | 3,00 | – | Attack 63 %: 26,19 → 26,55; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p1_0 | sprung | 0,12 | – | Attack 63 %: 14,21 → 14,42; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p1_100 | sprung | 0,12 | – | Attack 63 %: 107,77 → 107,58; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p1_25 | sprung | 0,12 | – | Attack 63 %: 14,30 → 14,51; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p1_50 | sprung | 0,12 | – | Attack 63 %: 15,58 → 15,74; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p1_75 | sprung | 0,12 | – | Attack 63 %: 35,88 → 36,46; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p3_0 | sprung | 0,12 | – | Attack 63 %: 14,12 → 14,30; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p3_100 | sprung | 0,12 | – | Attack 63 %: 107,28 → 108,23; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p3_25 | sprung | 0,12 | – | Attack 63 %: 14,19 → 14,38; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p3_50 | sprung | 0,12 | – | Attack 63 %: 15,38 → 15,57; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_0p3_75 | sprung | 0,12 | – | Attack 63 %: 35,29 → 36,33; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_10_0 | sprung | 0,15 | – | Attack 63 %: 54,16 → 53,68; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_10_100 | sprung | 0,23 | – | Attack 63 %: 118,21 → 112,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_10_25 | sprung | 0,23 | – | Attack 63 %: 54,43 → 53,68; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_10_50 | sprung | 0,23 | – | Attack 63 %: 54,61 → 53,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_10_75 | sprung | 0,23 | – | Attack 63 %: 66,89 → 64,99; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_1_0 | sprung | 0,12 | – | Attack 63 %: 14,78 → 14,76; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_1_100 | sprung | 0,12 | – | Attack 63 %: 106,95 → 107,01; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_1_25 | sprung | 0,12 | – | Attack 63 %: 14,81 → 14,79; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_1_50 | sprung | 0,12 | – | Attack 63 %: 15,61 → 15,60; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_1_75 | sprung | 0,12 | – | Attack 63 %: 33,67 → 33,72; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_3_0 | sprung | 0,12 | – | Attack 63 %: 17,20 → 17,05; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_3_100 | sprung | 0,38 | – | Attack 63 %: 107,91 → 98,06; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_3_25 | sprung | 0,15 | – | Attack 63 %: 17,30 → 17,11; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_3_50 | sprung | 0,15 | – | Attack 63 %: 19,72 → 19,19; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_3_75 | sprung | 0,16 | – | Attack 63 %: 38,42 → 35,68; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_40_0 | sprung | 0,13 | – | Attack 63 %: 223,42 → 221,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_40_100 | sprung | 0,29 | – | Attack 63 %: 247,04 → 246,40; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_40_25 | sprung | 0,14 | – | Attack 63 %: 223,56 → 221,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_40_50 | sprung | 0,14 | – | Attack 63 %: 223,59 → 221,44; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_f_30_q_40_75 | sprung | 0,14 | – | Attack 63 %: 223,96 → 221,73; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_15 | sprung | 0,14 | – | Attack 63 %: 1,04 → 1,09; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_20 | sprung | 0,14 | – | Attack 63 %: 1,09 → 1,14; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_30 | sprung | 0,14 | – | Attack 63 %: 1,34 → 1,38; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_35 | sprung | 0,14 | – | Attack 63 %: 1,60 → 1,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_40 | sprung | 0,14 | – | Attack 63 %: 1,96 → 2,00; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_45 | sprung | 0,14 | – | Attack 63 %: 2,54 → 2,58; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_5 | sprung | 0,14 | – | Attack 63 %: 1,01 → 1,06; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_55 | sprung | 0,14 | – | Attack 63 %: 4,41 → 4,45; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_60 | sprung | 0,14 | – | Attack 63 %: 5,83 → 5,86; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_65 | sprung | 0,14 | – | Attack 63 %: 7,65 → 7,68; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_70 | sprung | 0,14 | – | Attack 63 %: 9,94 → 9,97; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_80 | sprung | 0,14 | – | Attack 63 %: 16,25 → 16,28; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_85 | sprung | 0,14 | – | Attack 63 %: 20,43 → 20,47; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_fein_95 | sprung | 0,14 | – | Attack 63 %: 31,33 → 31,35; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_12_0 | sprung | 0,15 | – | Attack 63 %: 2,12 → 2,14; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_12_100 | sprung | 0,14 | – | Attack 63 %: 27,18 → 26,52; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_12_50 | sprung | 0,14 | – | Attack 63 %: 3,69 → 3,66; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_24_0 | sprung | 0,14 | – | Attack 63 %: 2,16 → 2,18; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_24_100 | sprung | 0,14 | – | Attack 63 %: 27,67 → 27,01; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_hoch_24_50 | sprung | 0,14 | – | Attack 63 %: 3,75 → 3,73; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_tief_12_0 | sprung | 0,17 | – | Attack 63 %: 2,73 → 2,75; Release 50 %: 1,33 → 1,41 | 0 / 0 |
| z_att_tief_12_100 | sprung | 0,17 | – | Attack 63 %: 105,43 → 101,02; Release 50 %: 1,33 → 1,41 | 0 / 0 |
| z_att_tief_12_50 | sprung | 0,17 | – | Attack 63 %: 8,91 → 8,65; Release 50 %: 1,33 → 1,41 | 0 / 0 |
| z_att_tief_24_0 | sprung | 0,18 | – | Attack 63 %: 2,77 → 2,78; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_tief_24_100 | sprung | 0,18 | – | Attack 63 %: 107,40 → 102,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_att_tief_24_50 | sprung | 0,18 | – | Attack 63 %: 9,07 → 8,81; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_100_0 | sprung | 0,14 | – | Attack 63 %: 6,89 → 6,92; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_100_100 | sprung | 0,12 | – | Attack 63 %: 6,89 → 6,92; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_100_50 | sprung | 0,07 | – | Attack 63 %: 6,89 → 6,92; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_12000_0 | sprung | 0,09 | – | Attack 63 %: 1,99 → 2,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_12000_100 | sprung | 0,09 | – | Attack 63 %: 1,99 → 2,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_12000_50 | sprung | 0,09 | – | Attack 63 %: 1,99 → 2,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_3000_0 | sprung | 0,10 | – | Attack 63 %: 2,68 → 2,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_3000_100 | sprung | 0,10 | – | Attack 63 %: 2,68 → 2,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_3000_50 | sprung | 0,10 | – | Attack 63 %: 2,68 → 2,75; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_300_0 | sprung | 0,15 | – | Attack 63 %: 4,67 → 4,72; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_300_100 | sprung | 0,03 | – | Attack 63 %: 4,67 → 4,72; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_300_50 | sprung | 0,04 | – | Attack 63 %: 4,67 → 4,72; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_30_0 | sprung | 0,36 | – | Attack 63 %: 15,60 → 15,60; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_30_100 | sprung | 0,08 | – | Attack 63 %: 15,59 → 15,60; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_f_30_50 | sprung | 0,18 | – | Attack 63 %: 15,59 → 15,60; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_15 | sprung | 0,11 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_20 | sprung | 0,09 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_30 | sprung | 0,06 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_35 | sprung | 0,06 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_40 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_45 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_5 | sprung | 0,11 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_55 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_60 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_65 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_70 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_80 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_85 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_fein_95 | sprung | 0,05 | – | Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p1_0 | sprung | 0,10 | – | Attack 63 %: 9,86 → 9,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p1_100 | sprung | 0,06 | – | Attack 63 %: 9,86 → 9,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p1_50 | sprung | 0,06 | – | Attack 63 %: 9,86 → 9,96; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p3_0 | sprung | 0,25 | – | Attack 63 %: 6,81 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p3_100 | sprung | 0,04 | – | Attack 63 %: 6,81 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_0p3_50 | sprung | 0,04 | – | Attack 63 %: 6,81 → 6,85; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_10_0 | sprung | 0,60 | – | Attack 63 %: 2,56 → 2,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_10_100 | sprung | 0,13 | – | Attack 63 %: 2,56 → 2,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_10_50 | sprung | 0,23 | – | Attack 63 %: 2,56 → 2,63; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_3_0 | sprung | 0,29 | – | Attack 63 %: 1,97 → 2,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_3_100 | sprung | 0,09 | – | Attack 63 %: 1,97 → 2,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_3_50 | sprung | 0,11 | – | Attack 63 %: 1,97 → 2,03; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_40_0 | sprung | 7,65 | – | Attack 63 %: 6,83 → 6,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_40_100 | sprung | 0,42 | – | Attack 63 %: 6,83 → 6,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_q_40_50 | sprung | 1,19 | – | Attack 63 %: 6,83 → 6,90; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_rel_tief_0 | sprung | 0,18 | – | Attack 63 %: 8,90 → 8,65; Release 50 %: 97,30 → 97,23 | 0 / 0 |
| z_rel_tief_100 | sprung | 0,16 | – | Attack 63 %: 8,90 → 8,65; Release 50 %: 723,76 → 709,35 | 0 / 0 |
| z_rel_tief_50 | sprung | 0,20 | – | Attack 63 %: 8,90 → 8,65; Release 50 %: 261,35 → 257,07 | 0 / 0 |
| z_stoesse_a0_r0 | sprung | 0,71 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,77 → 1,77; Attack 63 %: 1,00 → 1,05; Release 50 %: 0,00 → 0,00; Attack 63 %: 1,01 → 1,06; Release 50 %: 0,00 → 0,00; Attack 63 %: 1,01 → 1,06; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_stoesse_a0_r50 | sprung | 0,33 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,77 → 1,77; Attack 63 %: 1,00 → 1,05; Release 50 %: 0,00 → 0,00; Attack 63 %: 1,01 → 1,06; Release 50 %: 0,00 → 0,00; Attack 63 %: 1,01 → 1,06; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_stoesse_a100_r50 | sprung | 0,32 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,03 → 1,03; Attack 63 %: 3,65 → 3,66; Release 50 %: 0,00 → 0,00; Attack 63 %: 22,29 → 22,31; Release 50 %: 0,00 → 0,00; Attack 63 %: 38,12 → 38,16; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_stoesse_a50_r0 | sprung | 0,71 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,69 → 1,69; Attack 63 %: 2,44 → 2,46; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_stoesse_a50_r100 | sprung | 0,39 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,70 → 1,69; Attack 63 %: 2,44 → 2,47; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,39; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,42; Release 50 %: 0,00 → 0,00 | 0 / 0 |
| z_stoesse_a50_r50 | sprung | 0,47 | – | Attack 63 %: 0,00 → 0,00; Release 50 %: 1,69 → 1,69; Attack 63 %: 2,44 → 2,46; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00; Attack 63 %: 3,33 → 3,37; Release 50 %: 0,00 → 0,00 | 0 / 0 |
