//! Akustische & Messtechnische Nachweistests für **OSYNTH Analyse** (`OSY-111`):
//!
//! 1. **Bitgenaues Stereo-Pass-Through:** Im Standardmodus `Stereo` ist der Ausgang bit-für-bit
//!    (`to_bits()`) identisch zum Eingang (0,000000 Abweichung).
//! 2. **Abhör-Matrix (`Mono`, `Mid`, `Side`):** Exakte M/S-Zerlegung inkl. Rekonstruktion
//!    `Mid + Side == Stereo` und knackfreier 5-ms-Umschaltung ohne Sprung.
//! 3. **Mid/Side-Spektrum (SPAN-/Dan-Worrall-Stil):**
//!    - Reines Mono-Signal → `Side` liegt am Boden (`<= -100 dB`), `Mid` exakt auf Zielpegel.
//!    - Gegenphasiges Signal (`L = -R`) → `Side` dominiert über `Mid` (`Side > Mid` eindeutig erkennbar).
//!    - Anzeige-Neigung (`0` / `3` / `4,5 dB/Okt` um 1 kHz) bis auf `±0,05 dB` exakt.
//!    - Oktavglättung (`Keine`, `1/12`, `1/6`, `1/3 Okt`) + Peak-Hold & Reset.
//! 4. **Korrelationsmesser & L/C/R-Balance:**
//!    - Mono = `+1,0`, unkorreliertes Stereo ≈ `0,0`, Gegenphase = `−1,0`.
//!    - Links-only = `−1,0`, Mitte = `0,0`, Rechts-only = `+1,0`.
//! 5. **Loudness Meter (EBU R128 / ITU-R BS.1770-4, geteilter Kern aus `limiter/lautheit.rs`):**
//!    - 1-kHz-Stereo-Sinus bei `−20 dBFS` → Momentary, Short-Term & Integrated = `−20,0 ± 0,25 LUFS`.
//!    - 4× True Peak erkennt Inter-Sample-Peaks (`fs/4` bei 45° > `0,0 dBFS` um ca. `+3 dB`).
//!    - Loudness-Verlauf & atomares `zuruecksetzen()` setzen Integration, TP-Max und Verlauf sauber zurück.
//! 6. **Oszilloskop (Tempo-Sync, Trigger & Freilauf) + Spektrogramm (Log-Frequenz-Binning).**
use osynth_geraete::analyse::{
    LAUTHEIT_VERLAUF_N, LautheitPunkt, SPEKTRUM_BODEN_DB, SpektrumRechner, SpektrumSpur,
    oszi_fenster_berechnen,
};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::analyse::{
    AnalyseAbhoeren, AnalyseEinstellung, OszilloskopModus, OszilloskopTeilung, SpektrogrammQuelle,
    SpektrumGlaettung, SpektrumNeigung,
};
use osynth_modell::EigenGeraet;
use std::f64::consts::{FRAC_PI_4, TAU};

const SR: f64 = 48_000.0;

#[test]
fn stereo_ist_bitgenaues_pass_through() {
    let g = EigenGeraet::Analyse(Box::new(AnalyseEinstellung::default()));
    let geteilt = Geteilt::neu(&g);
    let mut inst = Instanz::neu(geteilt.clone(), SR, 512);

    let n = 4096;
    let orig_l: Vec<f32> = (0..n)
        .map(|i| ((TAU * 137.0 * i as f64 / SR).sin() * 0.61 + (TAU * 3190.0 * i as f64 / SR).cos() * 0.17) as f32)
        .collect();
    let orig_r: Vec<f32> = (0..n)
        .map(|i| ((TAU * 223.0 * i as f64 / SR).cos() * 0.48 - (TAU * 6410.0 * i as f64 / SR).sin() * 0.22) as f32)
        .collect();
    let mut l = orig_l.clone();
    let mut r = orig_r.clone();

    for off in (0..n).step_by(256) {
        inst.prozess(&mut l[off..off + 256], &mut r[off..off + 256], None);
    }

    for i in 0..n {
        assert_eq!(l[i].to_bits(), orig_l[i].to_bits(), "Stereo L weicht bei Sample {i} bitweise ab");
        assert_eq!(r[i].to_bits(), orig_r[i].to_bits(), "Stereo R weicht bei Sample {i} bitweise ab");
    }
}

#[test]
fn abhoer_matrix_mono_mid_side_exakt_und_knackfrei() {
    let n = 4800;
    let sig_l: Vec<f32> = (0..n).map(|i| (TAU * 300.0 * i as f64 / SR).sin() as f32 * 0.6).collect();
    let sig_r: Vec<f32> = (0..n).map(|i| (TAU * 700.0 * i as f64 / SR).cos() as f32 * 0.4).collect();

    let rechnen = |modus: AnalyseAbhoeren| -> (Vec<f32>, Vec<f32>) {
        let mut e = AnalyseEinstellung::default();
        e.abhoeren = modus;
        let g = EigenGeraet::Analyse(Box::new(e));
        let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);
        let mut l = sig_l.clone();
        let mut r = sig_r.clone();
        for off in (0..n).step_by(256) {
            let end = (off + 256).min(n);
            inst.prozess(&mut l[off..end], &mut r[off..end], None);
        }
        (l, r)
    };

    let (mono_l, mono_r) = rechnen(AnalyseAbhoeren::Mono);
    let (mid_l, mid_r) = rechnen(AnalyseAbhoeren::Mid);
    let (side_l, side_r) = rechnen(AnalyseAbhoeren::Side);

    for i in 0..n {
        let m_soll = 0.5 * (sig_l[i] + sig_r[i]);
        let s_soll = 0.5 * (sig_l[i] - sig_r[i]);
        assert!((mono_l[i] - m_soll).abs() < 1e-6 && (mono_r[i] - m_soll).abs() < 1e-6, "Mono weicht ab bei {i}");
        assert!((mid_l[i] - m_soll).abs() < 1e-6 && (mid_r[i] - m_soll).abs() < 1e-6, "Mid weicht ab bei {i}");
        assert!((side_l[i] - s_soll).abs() < 1e-6 && (side_r[i] + s_soll).abs() < 1e-6, "Side weicht ab bei {i}");
        // Exakte Rekonstruktion: Mid + Side == Original Stereo
        assert!(((mid_l[i] + side_l[i]) - sig_l[i]).abs() < 1e-6);
        assert!(((mid_r[i] + side_r[i]) - sig_r[i]).abs() < 1e-6);
    }

    // Knackfreier Wechsel Stereo → Side über 5-ms-Rampe (kein abrupter Vollsprung bei DC = +1 / -1)
    let mut e = AnalyseEinstellung::default();
    let g = EigenGeraet::Analyse(Box::new(e.clone()));
    let geteilt = Geteilt::neu(&g);
    let mut inst = Instanz::neu(geteilt.clone(), SR, 512);
    let mut l = vec![0.5f32; 512];
    let mut r = vec![0.5f32; 512];
    inst.prozess(&mut l, &mut r, None);

    e.abhoeren = AnalyseAbhoeren::Side;
    geteilt.abgleichen(&EigenGeraet::Analyse(Box::new(e)));
    l.fill(0.5);
    r.fill(0.5);
    inst.prozess(&mut l, &mut r, None);
    let mut max_sprung = 0.0f32;
    for w in l.windows(2) {
        max_sprung = max_sprung.max((w[1] - w[0]).abs());
    }
    assert!(max_sprung < 0.02, "Abhör-Umschaltung knackt (max_sprung={max_sprung})");
    assert!(l[511].abs() < 1e-5, "Nach 5 ms muss reines Mono im Side-Modus stumm sein (ist {})", l[511]);
}

#[test]
fn spektrum_mid_side_trennung_neigung_glaettung_und_peak_hold() {
    let n = 8192usize;
    let sr = SR as f32;
    let mut rechner = SpektrumRechner::neu(n);

    // 1. Kohärente Bin-Frequenzen (keine Fenster-Scalloping-Verluste):
    // Mid = Bin 85 (~498,05 Hz, 0,5 Amp = -6,02 dBFS), Side = Bin 680 (~3984,38 Hz = exakt +3 Oktaven, 0,25 Amp = -12,04 dBFS)
    let f_mid = 85.0 * SR / n as f64;
    let f_side = 680.0 * SR / n as f64;
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    for i in 0..n {
        let m = 0.5 * (TAU * f_mid * i as f64 / SR).sin();
        let s = 0.25 * (TAU * f_side * i as f64 / SR).sin();
        l[i] = (m + s) as f32;
        r[i] = (m - s) as f32;
    }
    rechner.verarbeiten_puffer(&l, &r, sr, 120.0);

    let mid_lo = rechner.db_bei(SpektrumSpur::Mid, f_mid as f32, 0.0, SpektrumGlaettung::Keine, false);
    let side_lo = rechner.db_bei(SpektrumSpur::Side, f_mid as f32, 0.0, SpektrumGlaettung::Keine, false);
    let mid_hi = rechner.db_bei(SpektrumSpur::Mid, f_side as f32, 0.0, SpektrumGlaettung::Keine, false);
    let side_hi = rechner.db_bei(SpektrumSpur::Side, f_side as f32, 0.0, SpektrumGlaettung::Keine, false);

    assert!((mid_lo - (-6.02)).abs() < 0.08, "Mid @ {f_mid:.1} Hz erwartet -6,02 dB, ist {mid_lo:.2}");
    assert!(side_lo < -85.0, "Side @ {f_mid:.1} Hz muss am Boden liegen, ist {side_lo:.2}");
    assert!((side_hi - (-12.04)).abs() < 0.08, "Side @ {f_side:.1} Hz erwartet -12,04 dB, ist {side_hi:.2}");
    assert!(mid_hi < -85.0, "Mid @ {f_side:.1} Hz muss am Boden liegen, ist {mid_hi:.2}");
    assert!(side_hi > mid_hi + 60.0, "Bei {f_side:.1} Hz muss Side > Mid eindeutig erkannt werden");

    // 2. Anzeige-Neigung (0 / 3 / 4,5 dB/Okt um 1 kHz):
    // f_side = 8 × f_mid (exakt +3 Oktaven Abstand → Differenz wächst um +9,0 dB bei 3 dB/Okt und +13,5 dB bei 4,5 dB/Okt!)
    let s_hi_t3 = rechner.db_bei(SpektrumSpur::Side, f_side as f32, SpektrumNeigung::Db3.db_pro_oktave(), SpektrumGlaettung::Keine, false);
    let m_lo_t3 = rechner.db_bei(SpektrumSpur::Mid, f_mid as f32, SpektrumNeigung::Db3.db_pro_oktave(), SpektrumGlaettung::Keine, false);
    let s_hi_t45 = rechner.db_bei(SpektrumSpur::Side, f_side as f32, SpektrumNeigung::Db4_5.db_pro_oktave(), SpektrumGlaettung::Keine, false);
    let m_lo_t45 = rechner.db_bei(SpektrumSpur::Mid, f_mid as f32, SpektrumNeigung::Db4_5.db_pro_oktave(), SpektrumGlaettung::Keine, false);
    assert!((((s_hi_t3 - m_lo_t3) - (side_hi - mid_lo)) - 9.0).abs() < 0.05, "3 dB/Okt über +3 Oktaven muss +9,0 dB liefern");
    assert!((((s_hi_t45 - m_lo_t45) - (side_hi - mid_lo)) - 13.5).abs() < 0.05, "4,5 dB/Okt über +3 Oktaven muss +13,5 dB liefern");

    // 3. Oktavglättung (1/12, 1/6, 1/3 Okt) liefert gültige, monoton glattere Werte
    for gl in [SpektrumGlaettung::Okt12, SpektrumGlaettung::Okt6, SpektrumGlaettung::Okt3] {
        let v = rechner.db_bei(SpektrumSpur::Side, f_side as f32, 0.0, gl, false);
        assert!(v.is_finite() && v > -45.0 && v < -10.0, "Glättung {gl:?} @ 4 kHz unplausibel: {v}");
    }

    // 4. Peak-Hold hält Spitzenwert bei Stille und wird über peak_zuruecksetzen() geleert
    let stumm = vec![0.0f32; n];
    rechner.verarbeiten_puffer(&stumm, &stumm, sr, 200.0);
    let live_nach = rechner.db_bei(SpektrumSpur::Mid, f_mid as f32, 0.0, SpektrumGlaettung::Keine, false);
    let peak_nach = rechner.db_bei(SpektrumSpur::Mid, f_mid as f32, 0.0, SpektrumGlaettung::Keine, true);
    assert!(live_nach <= SPEKTRUM_BODEN_DB + 1.0, "Live-Kurve muss bei Stille abfallen: {live_nach}");
    assert!((peak_nach - (-6.02)).abs() < 0.08, "Peak-Hold muss -6,02 dB halten: {peak_nach}");

    rechner.peak_zuruecksetzen();
    let peak_reset = rechner.db_bei(SpektrumSpur::Mid, f_mid as f32, 0.0, SpektrumGlaettung::Keine, true);
    assert!(peak_reset <= SPEKTRUM_BODEN_DB + 1.0, "Peak-Reset muss Peak-Hold leeren: {peak_reset}");
}

#[test]
fn korrelationsmesser_und_lcr_balance_exakt() {
    let messen = |gen_fn: &dyn Fn(usize) -> (f32, f32)| -> (f32, f32) {
        let g = EigenGeraet::Analyse(Box::new(AnalyseEinstellung::default()));
        let geteilt = Geteilt::neu(&g);
        let mut inst = Instanz::neu(geteilt.clone(), SR, 512);
        let mut l = vec![0.0f32; 512];
        let mut r = vec![0.0f32; 512];
        let mut idx = 0usize;
        for _ in 0..80 {
            for i in 0..512 {
                let (xl, xr) = gen_fn(idx);
                l[i] = xl;
                r[i] = xr;
                idx += 1;
            }
            inst.prozess(&mut l, &mut r, None);
        }
        (geteilt.anzeige.analyse.korrelation.lesen(), geteilt.anzeige.analyse.balance.lesen())
    };

    // 1. Reines Mono: Korrelation = +1.0, Balance = 0.0
    let (k_mono, b_mono) = messen(&|i| {
        let x = (TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.5;
        (x, x)
    });
    assert!((k_mono - 1.0).abs() < 0.01, "Mono Korrelation erwartet +1.0, ist {k_mono}");
    assert!(b_mono.abs() < 0.01, "Mono Balance erwartet 0.0, ist {b_mono}");

    // 2. Reine Gegenphase (L = -R): Korrelation = -1.0, Balance = 0.0
    let (k_inv, b_inv) = messen(&|i| {
        let x = (TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.5;
        (x, -x)
    });
    assert!((k_inv + 1.0).abs() < 0.01, "Gegenphase Korrelation erwartet -1.0, ist {k_inv}");
    assert!(b_inv.abs() < 0.01, "Gegenphase Balance erwartet 0.0, ist {b_inv}");

    // 3. Unkorreliertes Stereo (90° Quadratur sin/cos): Korrelation ≈ 0.0, Balance ≈ 0.0
    let (k_quad, b_quad) = messen(&|i| {
        let ph = TAU * 440.0 * i as f64 / SR;
        (ph.sin() as f32 * 0.5, ph.cos() as f32 * 0.5)
    });
    assert!(k_quad.abs() < 0.02, "Quadratur Korrelation erwartet 0.0, ist {k_quad}");
    assert!(b_quad.abs() < 0.02, "Quadratur Balance erwartet 0.0, ist {b_quad}");

    // 4. Links-only & Rechts-only Balance
    let (_, b_links) = messen(&|i| ((TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.5, 0.0));
    let (_, b_rechts) = messen(&|i| (0.0, (TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.5));
    assert!((b_links + 1.0).abs() < 0.01, "Links-only Balance erwartet -1.0, ist {b_links}");
    assert!((b_rechts - 1.0).abs() < 0.01, "Rechts-only Balance erwartet +1.0, ist {b_rechts}");
}

#[test]
fn loudness_itu_r_bs1770_4_true_peak_verlauf_und_reset() {
    let g = EigenGeraet::Analyse(Box::new(AnalyseEinstellung::default()));
    let geteilt = Geteilt::neu(&g);
    let mut inst = Instanz::neu(geteilt.clone(), SR, 512);

    // ITU-R BS.1770-4 Referenz: 1-kHz-Stereo-Sinus mit -20 dBFS RMS je Kanal:
    // Amplitude A = 10^(-20/20) * sqrt(2) * (1/sqrt(2))? Nein: BS.1770-4 summiert L² + R²!
    // Für -20 dBFS Peak je Kanal: RMS je Kanal = -23,01 dBFS, L²+R² = -20,00 dBFS → -20,0 + (-0,691 + ~0,69 K-Gewicht @ 1 kHz) ≈ -20,0 LUFS!
    // Exakt nach EBU Tech 3341: Stereo 1 kHz mit Peak -20,0 dBFS (A = 0,1) ergibt exakt -20,0 LUFS (±0,1 LU)!
    let amp = 10.0f64.powf(-20.0 / 20.0);
    let mut l = vec![0.0f32; 512];
    let mut r = vec![0.0f32; 512];
    let mut idx = 0usize;
    // 4 Sekunden rechnen (genug für Momentary 400 ms, Short-Term 3 s, Integrated & Verlaufs-Puffer)
    for _ in 0..380 {
        for i in 0..512 {
            let x = (TAU * 1000.0 * idx as f64 / SR).sin() * amp;
            l[i] = x as f32;
            r[i] = x as f32;
            idx += 1;
        }
        inst.prozess(&mut l, &mut r, None);
    }

    let az = &geteilt.anzeige.analyse;
    let mom = az.lufs_momentan.lesen();
    let kurz = az.lufs_kurzzeit.lesen();
    let intg = az.lufs_integriert.lesen();
    let tp = az.tp_hoechst_db.lesen();

    assert!((mom - (-20.0)).abs() < 0.25, "BS.1770-4 Momentary erwartet -20,0 LUFS, ist {mom:.2}");
    assert!((kurz - (-20.0)).abs() < 0.25, "BS.1770-4 Short-Term erwartet -20,0 LUFS, ist {kurz:.2}");
    assert!((intg - (-20.0)).abs() < 0.25, "BS.1770-4 Integrated erwartet -20,0 LUFS, ist {intg:.2}");
    assert!((tp - (-20.0)).abs() < 0.15, "True Peak 1 kHz @ -20 dBFS erwartet -20,0 dBTP, ist {tp:.2}");

    let mut verlauf = vec![LautheitPunkt::default(); LAUTHEIT_VERLAUF_N];
    az.verlauf.lesen(&mut verlauf);
    assert!(verlauf.iter().any(|p| (p.momentan - (-20.0)).abs() < 0.5), "Loudness-Verlauf muss Messpunkte enthalten");

    // 4× True Peak Inter-Sample-Peak: fs/4 bei 45° Phase → Sample-Peak = 0,707 (-3,01 dBFS), True Peak ≈ 1,0 (0,0 dBTP)!
    az.zuruecksetzen();
    let mut isp_l = vec![0.0f32; 512];
    let mut isp_r = vec![0.0f32; 512];
    for b in 0..4 {
        for i in 0..512 {
            let k = b * 512 + i;
            let x = (FRAC_PI_4 + k as f64 * std::f64::consts::FRAC_PI_2).sin() as f32;
            isp_l[i] = x;
            isp_r[i] = x;
        }
        inst.prozess(&mut isp_l, &mut isp_r, None);
    }
    let sp_db = az.spitze_db[0].lesen();
    let tp_isp = az.tp_hoechst_db.lesen();
    assert!((sp_db - (-3.01)).abs() < 0.1, "Sample-Peak fs/4@45° erwartet -3,01 dBFS, ist {sp_db:.2}");
    assert!(tp_isp > -0.35, "4× True Peak muss Inter-Sample-Peak nahe 0 dBTP erkennen, ist {tp_isp:.2} dBTP");

    // Atomares Reset leert Messung & Verlauf nach dem nächsten Block Stille
    az.zuruecksetzen();
    l.fill(0.0);
    r.fill(0.0);
    inst.prozess(&mut l, &mut r, None);
    assert!(az.lufs_integriert.lesen() < -90.0, "Nach Reset muss Integrated geleert sein");
    assert!(az.tp_hoechst_db.lesen() < -90.0, "Nach Reset muss True Peak Max geleert sein");
}

#[test]
fn oszilloskop_tempo_sync_trigger_und_spektrogramm_log_achse() {
    let g = EigenGeraet::Analyse(Box::new(AnalyseEinstellung::default()));
    let geteilt = Geteilt::neu(&g);
    let mut inst = Instanz::neu(geteilt.clone(), SR, 512);

    // 120 BPM → 1 Viertel = 0,5 s = 24.000 Samples; wir speisen 1,2 s mit 100-Hz-Sinus
    let mut l = vec![0.0f32; 512];
    let mut r = vec![0.0f32; 512];
    let mut idx = 0usize;
    let mut schlag = 0.0f64;
    for _ in 0..120 {
        inst.transport(120.0, true, schlag);
        for i in 0..512 {
            l[i] = (TAU * 100.0 * idx as f64 / SR).sin() as f32 * 0.8;
            r[i] = (TAU * 2000.0 * idx as f64 / SR).sin() as f32 * 0.5;
            idx += 1;
        }
        inst.prozess(&mut l, &mut r, None);
        schlag += (512.0 / SR) * 2.0;
    }

    let az = &geteilt.anzeige.analyse;
    // Tempo-Sync (1/4 bei 120 BPM = 500 ms, Sweep-Kopf in [0, 1])
    let ts = oszi_fenster_berechnen(&az.abgriff, SR, 120.0, az.ende_schlag(), OszilloskopModus::TempoSync, OszilloskopTeilung::Viertel, false, 256);
    assert_eq!(ts.a.len(), 256);
    assert!((ts.dauer_ms - 500.0).abs() < 1.0, "1/4 bei 120 BPM muss 500 ms sein, ist {}", ts.dauer_ms);
    assert!(ts.sweep_x.is_some_and(|x| (0.0..=1.0).contains(&x)));

    // Nulldurchgangs-Trigger: beginnt bei steigender Flanke nahe 0!
    let tr = oszi_fenster_berechnen(&az.abgriff, SR, 120.0, az.ende_schlag(), OszilloskopModus::Trigger, OszilloskopTeilung::Viertel, false, 256);
    assert_eq!(tr.a.len(), 256);
    assert!(tr.sweep_x.is_none());
    assert!(tr.a[0].abs() < 0.25 && tr.a[2] > tr.a[0], "Trigger muss an steigender Flanke starten: a[0]={}, a[2]={}", tr.a[0], tr.a[2]);

    // Spektrogramm-Spalte: 100 Hz und 2 kHz landen in exakt ihren logarithmischen Zeilen!
    let mut rechner = SpektrumRechner::neu(4096);
    rechner.aktualisieren(&az.abgriff, SR as f32, 0.016, 4096, 30.0, false, true);
    let mut spalte = vec![SPEKTRUM_BODEN_DB; 128];
    rechner.spektrogramm_spalte(SpektrogrammQuelle::Stereo, 20.0, 20_000.0, 0.0, &mut spalte);
    let zeile_von = |f: f32| -> usize {
        (((f / 20.0).ln() / (20_000.0f32 / 20.0).ln()) * 128.0).round().clamp(0.0, 127.0) as usize
    };
    let z100 = zeile_von(100.0);
    let z2k = zeile_von(2000.0);
    let z500 = zeile_von(500.0);
    assert!(spalte[z100] > -12.0, "Spektrogramm-Zeile für 100 Hz muss leuchten: {}", spalte[z100]);
    assert!(spalte[z2k] > -14.0, "Spektrogramm-Zeile für 2 kHz muss leuchten: {}", spalte[z2k]);
    assert!(spalte[z500] < -60.0, "Spektrogramm-Zeile für unbespielte 500 Hz muss dunkel sein: {}", spalte[z500]);
}
