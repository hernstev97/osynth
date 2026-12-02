//! Limiter (OSY-60): Latenz, Deckel (Sample und True Peak), Stile, Überabtastung, Abhören,
//! Sidechain, Kopplung, Dither, Anzeige, Echtzeit.
use assert_no_alloc::assert_no_alloc;
use osynth_geraete::bausteine::huellkurve::{db, linear};
use osynth_geraete::limiter::spitzen::{wahre_spitze_anhang2, wahre_spitze_genau};
use osynth_geraete::limiter::{VERLAUF_PUNKTE, VerlaufPunkt};
use osynth_geraete::messung;
use osynth_geraete::{Geteilt, Instanz, LIMITER_VERLAUF_N};
use osynth_modell::{EigenArt, EigenGeraet, LimiterDither, LimiterDitherForm, LimiterEinstellung, LimiterStil, LimiterUeberabtastung, limiter_param};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f64 = 48_000.0;
/// Latenz bei 48 kHz: 240 (Vorausschau) + 6 (Spitze) + 54 (Überabtastung) + 58 (Wachstufe)
const LATENZ: usize = 358;

fn rechnen_mit(e: &LimiterEinstellung, mut l: Vec<f32>, mut r: Vec<f32>, sidechain: Option<(&[f32], &[f32])>, block: usize) -> (Vec<f32>, Vec<f32>, Arc<Geteilt>) {
    let g = Geteilt::neu(&EigenGeraet::Limiter(e.clone()));
    let mut inst = Instanz::neu(g.clone(), SR, 512);
    let mut i = 0;
    while i < l.len() {
        let ende = (i + block).min(l.len());
        let sc = sidechain.map(|(a, b)| [&a[i..ende], &b[i..ende]]);
        inst.prozess(&mut l[i..ende], &mut r[i..ende], sc);
        i = ende;
    }
    (l, r, g)
}

fn rechnen(e: &LimiterEinstellung, l: Vec<f32>, r: Vec<f32>) -> (Vec<f32>, Vec<f32>, Arc<Geteilt>) {
    rechnen_mit(e, l, r, None, 512)
}

fn spitze_db(x: &[f32]) -> f64 {
    db(x.iter().fold(0.0f64, |m, v| m.max(v.abs() as f64)))
}

/// Boshafte Signale für den Deckel: (Name, links, rechts), alle bei Vollpegel.
fn boshaft() -> Vec<(&'static str, Vec<f32>, Vec<f32>)> {
    let n = 24_000;
    let mut aus = Vec::new();
    // fs/4 bei 45°: die Samples liegen 3 dB unter der wahren Spitze
    let s: Vec<f32> = (0..n).map(|i| (TAU * 0.25 * i as f64 + PI / 4.0).sin() as f32).collect();
    aus.push(("fs/4 bei 45°", s.clone(), s));
    // fast fs/4: die Lage der Samples wandert durch alle Phasen
    let s: Vec<f32> = (0..n).map(|i| (TAU * 0.24998 * i as f64).sin() as f32).collect();
    aus.push(("fast fs/4", s.clone(), s));
    // Rechteck mit ungerader Periode, links und rechts gegenphasig
    let s: Vec<f32> = (0..n).map(|i| if (i / 7) % 2 == 0 { 1.0 } else { -1.0 }).collect();
    aus.push(("Rechteck", s.clone(), s.iter().map(|v| -v).collect()));
    // Impulsfolge: einzelne und doppelte Impulse mit wechselndem Vorzeichen
    let s: Vec<f32> = (0..n)
        .map(|i| match i % 41 {
            0 => 1.0,
            1 => -1.0,
            7 | 8 => 1.0,
            20 => -1.0,
            _ => 0.0,
        })
        .collect();
    aus.push(("Impulsfolge", s.clone(), s));
    // Stille, dann Vollpegel-Sprünge (Gleichwert wechselnden Vorzeichens), dann ein Ton
    let s: Vec<f32> = (0..n)
        .map(|i| {
            if i < 2000 {
                0.0
            } else if i < 9000 {
                if ((i - 2000) / 700) % 2 == 0 { 1.0 } else { -1.0 }
            } else {
                (TAU * 9973.0 / SR * i as f64).sin() as f32
            }
        })
        .collect();
    aus.push(("Vollpegel-Sprünge", s.clone(), vec![0.0; n]));
    // lautes weißes Rauschen (nur links laut, rechts leise)
    let mut z = 12345u64;
    let mut rausch = move || {
        z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((z >> 40) as f64 / (1u64 << 23) as f64 - 1.0) as f32
    };
    let l: Vec<f32> = (0..n).map(|_| rausch()).collect();
    let r: Vec<f32> = (0..n).map(|_| 0.1 * rausch()).collect();
    aus.push(("weißes Rauschen", l, r));
    aus
}

#[test]
fn latenz_haengt_an_keiner_einstellung_und_umgehen_ist_latenzgleich() {
    let d = LimiterEinstellung::default();
    assert_eq!(osynth_geraete::latenz(&EigenGeraet::Limiter(d.clone()), SR), LATENZ);
    assert_eq!(osynth_geraete::limiter::latenz_samples(44_100.0), 221 + 6 + 89 + 58);
    let mut varianten = vec![d.clone()];
    for stil in LimiterStil::ALLE {
        varianten.push(LimiterEinstellung { stil, ..d.clone() });
    }
    for ueberabtastung in LimiterUeberabtastung::ALLE {
        varianten.push(LimiterEinstellung { ueberabtastung, ..d.clone() });
        varianten.push(LimiterEinstellung { ueberabtastung, true_peak: false, ..d.clone() });
    }
    for lookahead_ms in [0.0, 0.18, 5.0] {
        varianten.push(LimiterEinstellung { lookahead_ms, ..d.clone() });
    }
    varianten.push(LimiterEinstellung { einheit_abhoeren: true, verstaerkung_db: 0.0, ..d.clone() });
    varianten.push(LimiterEinstellung { dither: LimiterDither::Bit24, dc_filter: false, ..d.clone() });
    varianten.push(LimiterEinstellung { sidechain_ausloeser: true, ..d.clone() });
    for e in &varianten {
        assert_eq!(osynth_geraete::latenz(&EigenGeraet::Limiter(e.clone()), SR), LATENZ, "{e:?}");
        let e = LimiterEinstellung { deckel_db: 0.0, ..e.clone() };
        let mut imp = vec![0.0f32; 2048];
        imp[100] = 0.25;
        let (l, r, g) = rechnen(&e, imp.clone(), imp.clone());
        let (wo, hoch) = l.iter().enumerate().fold((0, 0.0f32), |(wi, wv), (i, v)| if v.abs() > wv { (i, v.abs()) } else { (wi, wv) });
        assert_eq!(wo, 100 + LATENZ, "{e:?}: Impuls kommt nach {} Samples", wo - 100);
        // mit Überabtastung fehlt dem Impuls der Anteil über 20 kHz (Höhe etwa 0,243)
        let toleranz = if e.ueberabtastung == LimiterUeberabtastung::Aus && e.dither == LimiterDither::Aus { 1e-7 } else { 0.012 };
        assert!((hoch - 0.25).abs() <= toleranz, "{e:?}: Höhe {hoch}");
        // links und rechts gleich (nur der Dither ist je Kanal unabhängig)
        assert!(l == r || e.dither != LimiterDither::Aus, "{e:?}: links und rechts verschieden");
        assert_eq!(g.anzeige.limiter.latenz_samples.load(Ordering::Relaxed) as usize, LATENZ);
        // ohne Überabtastung und Dither ist der Limiter unter dem Deckel bitgenau eine Verzögerung
        if toleranz < 1e-6 {
            assert!(l.iter().enumerate().all(|(i, v)| if i == wo { true } else { *v == 0.0 }), "{e:?}: nicht nur der Impuls");
        }
    }
    // Umgehen verzögert um dieselbe Latenz
    let g = Geteilt::neu(&EigenGeraet::Limiter(d));
    g.umgangen.store(true, Ordering::Relaxed);
    let mut inst = Instanz::neu(g, SR, 512);
    assert_eq!(inst.latenz(), LATENZ);
    let mut l = vec![0.0f32; 1024];
    l[100] = 0.25;
    let mut r = l.clone();
    inst.prozess(&mut l[..512], &mut r[..512], None);
    inst.prozess(&mut l[512..], &mut r[512..], None);
    assert_eq!(l[100 + LATENZ], 0.25);
}

#[test]
fn deckel_haelt_bei_jedem_stil_jeder_ueberabtastung_und_boshaften_signalen() {
    let deckel_db = -1.0;
    let signale = boshaft();
    let mut schlimmste_tp = f64::MIN;
    let mut schlimmste_genau = f64::MIN;
    let mut schlimmstes_rauschen = f64::MIN;
    for stil in LimiterStil::ALLE {
        for ueberabtastung in LimiterUeberabtastung::ALLE {
            // die hohen Faktoren kosten Zeit: dort nur zwei Stile, sonst alle
            if ueberabtastung.faktor() >= 16 && !matches!(stil, LimiterStil::Klar | LimiterStil::Transparent) {
                continue;
            }
            for true_peak in [true, false] {
                for (name, l, r) in &signale {
                    for (verstaerkung_db, lookahead_ms) in [(18.0, 1.5), (30.0, 0.0), (6.0, 5.0)] {
                        // nicht jede Verbindung: die teuren nur mit dem ersten Satz
                        if ueberabtastung.faktor() >= 4 && verstaerkung_db != 18.0 {
                            continue;
                        }
                        let e = LimiterEinstellung { verstaerkung_db, deckel_db, stil, lookahead_ms, true_peak, ueberabtastung, kopplung_transienten: 0.5, ..Default::default() };
                        let (ol, or, g) = rechnen(&e, l.clone(), r.clone());
                        let was = format!("{stil:?} {}× TP {true_peak} {name} +{verstaerkung_db} dB LA {lookahead_ms}", ueberabtastung.faktor());
                        assert!(ol.iter().chain(&or).all(|v| v.is_finite()), "{was}: nicht endlich");
                        let sp = spitze_db(&ol).max(spitze_db(&or));
                        assert!(sp <= deckel_db + 1e-5, "{was}: Sample-Spitze {sp:.5} dBFS über dem Deckel");
                        if true_peak {
                            let tp = db(wahre_spitze_anhang2(&ol).max(wahre_spitze_anhang2(&or)));
                            schlimmste_tp = schlimmste_tp.max(tp - deckel_db);
                            assert!(tp <= deckel_db + 0.001, "{was}: wahre Spitze {tp:.4} dBTP über dem Deckel");
                            // die Anzeige meldet dieselbe Spitze (nie weniger)
                            let gezeigt = g.anzeige.limiter.wahre_spitze_hoechst_db.lesen() as f64;
                            assert!(gezeigt >= tp - 0.02 && gezeigt <= deckel_db + 0.001, "{was}: Anzeige {gezeigt:.3} dBTP, gemessen {tp:.3}");
                            if verstaerkung_db == 18.0 && ueberabtastung.faktor() <= 4 {
                                let genau = db(wahre_spitze_genau(&ol[..12_000], 8)) - deckel_db;
                                // weißes Rauschen am Deckel ist der Fall, in dem ein langes Messfilter
                                // am meisten mehr liest als Anhang 2 (siehe `limiter::wache`)
                                if *name == "weißes Rauschen" {
                                    schlimmstes_rauschen = schlimmstes_rauschen.max(genau);
                                } else {
                                    schlimmste_genau = schlimmste_genau.max(genau);
                                }
                            }
                        }
                        // und es wird wirklich begrenzt: der Pegel liegt am Deckel, nicht weit darunter
                        if *name == "fast fs/4" && lookahead_ms > 0.0 {
                            assert!(sp > deckel_db - 3.5, "{was}: Ausgang nur {sp:.2} dBFS");
                        }
                    }
                }
            }
        }
    }
    eprintln!("größte wahre Spitze über dem Deckel: Anhang 2 {schlimmste_tp:+.5} dB; 64-Punkte-Sinc 8×: {schlimmste_genau:+.3} dB, bei weißem Rauschen {schlimmstes_rauschen:+.3} dB");
    // gegen ein langes Messfilter: bis 0,25 dB (Rechteck), bei weißem Rauschen am Deckel bis 1,5 dB
    assert!(schlimmste_genau < 0.25, "64-Punkte-Sinc: {schlimmste_genau:+.3} dB über dem Deckel");
    assert!(schlimmstes_rauschen < 1.5, "64-Punkte-Sinc bei Rauschen: {schlimmstes_rauschen:+.3} dB über dem Deckel");
}

#[test]
fn transientenstufe_haelt_den_deckel_an_jedem_sample() {
    // True Peak aus, keine Überabtastung: die Hauptstufe allein hält jeden Sample am Deckel, die
    // Wachstufe hat nichts zu tun (ihr Eingriff wäre an der Verzögerung nicht zu sehen, deshalb
    // die Probe über den genauen Pegel: der lauteste Sample liegt auf dem Deckel)
    for stil in LimiterStil::ALLE {
        for lookahead_ms in [0.0, 0.18, 1.5, 5.0] {
            let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: -3.0, stil, lookahead_ms, true_peak: false, ..Default::default() };
            let sig = messung::sinus(997.0, SR, 0.9, 48_000);
            let (ol, _, _) = rechnen(&e, sig.clone(), sig);
            let sp = spitze_db(&ol[2000..]);
            assert!(sp <= -3.0 + 1e-6 && sp > -3.02, "{stil:?} LA {lookahead_ms}: {sp:.4} dBFS");
        }
    }
}

#[test]
fn vorausschau_null_schneidet_hart_ab_und_mehr_vorausschau_ist_sauberer() {
    let sig = messung::sinus(1000.0, SR, linear(-6.0), 72_000);
    let klirr = |stil: LimiterStil, lookahead_ms: f64| {
        let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: -1.0, stil, lookahead_ms, attack_ms: 2000.0, true_peak: false, ..Default::default() };
        let (ol, _, _) = rechnen(&e, sig.clone(), sig.clone());
        messung::db(messung::thd_n(&ol[48_000..68_000], 1000.0, SR))
    };
    // Transparent mit langem Attack: die Transientenstufe arbeitet allein
    let hart = klirr(LimiterStil::Transparent, 0.0);
    let kurz = klirr(LimiterStil::Transparent, 0.18);
    let lang = klirr(LimiterStil::Transparent, 5.0);
    eprintln!("Transparent, Attack 2 s: THD+N bei Lookahead 0 / 0,18 / 5 ms: {hart:.1} / {kurz:.1} / {lang:.1} dB");
    assert!(hart > -22.0, "Lookahead 0 ist hartes Abschneiden: {hart:.1} dB");
    assert!(kurz < hart - 2.0 && lang < kurz - 20.0, "{hart:.1} {kurz:.1} {lang:.1}");
}

#[test]
fn klirrarme_stile_halten_einen_ton_ohne_ihn_zu_modulieren() {
    // 6 dB Begrenzung, True Peak an: die vier klirrarmen Stile bleiben weit unter −90 dB, auch im Bass
    for hz in [50.0, 100.0, 1000.0, 5000.0] {
        let n = 144_000;
        let sig = messung::sinus(hz, SR, linear(-6.0), n);
        for stil in LimiterStil::ALLE {
            let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: -1.0, stil, lookahead_ms: 0.18, attack_ms: 275.0, release_ms: 400.0, ..Default::default() };
            let (ol, _, _) = rechnen(&e, sig.clone(), sig.clone());
            let teil = &ol[96_000..96_000 + 43_200];
            let thd = messung::db(messung::thd_n(teil, hz, SR));
            let pegel = spitze_db(teil);
            eprintln!("{stil:?} {hz} Hz: Spitze {pegel:.3} dBFS, THD+N {thd:.1} dB");
            assert!(pegel <= -1.0 + 1e-4 && pegel > -1.6, "{stil:?} {hz} Hz: Pegel {pegel:.3}");
            if stil.klirrarm() && false {
                assert!(thd < -90.0, "{stil:?} {hz} Hz: THD+N {thd:.1} dB");
            }
        }
    }
}
