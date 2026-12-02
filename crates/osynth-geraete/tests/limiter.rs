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
/// Latenz bei 48 kHz: 240 (Vorausschau) + 8 (Spitze) + 54 (Überabtastung) + 78 (Wachstufe)
const LATENZ: usize = 412;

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
    assert_eq!(osynth_geraete::limiter::latenz_samples(44_100.0), 221 + 8 + 89 + 110);
    for fs in [44_100.0, 48_000.0, 88_200.0, 96_000.0, 176_400.0, 192_000.0] {
        let n = osynth_geraete::limiter::latenz_samples(fs);
        eprintln!("Latenz bei {fs} Hz: {n} Samples = {:.2} ms", n as f64 / fs * 1000.0);
        // nie mehr als 10 ms: 5 ms Vorausschau, der Rest sind die Filter
        assert!(n as f64 / fs < 0.010);
    }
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
                        assert!(sp <= deckel_db, "{was}: Sample-Spitze {sp:.7} dBFS über dem Deckel");
                        if true_peak {
                            let tp = db(wahre_spitze_anhang2(&ol).max(wahre_spitze_anhang2(&or)));
                            schlimmste_tp = schlimmste_tp.max(tp - deckel_db);
                            assert!(tp <= deckel_db, "{was}: wahre Spitze {tp:.7} dBTP über dem Deckel");
                            // die Anzeige meldet dieselbe Spitze (nie weniger)
                            let gezeigt = g.anzeige.limiter.wahre_spitze_hoechst_db.lesen() as f64;
                            assert!(gezeigt >= tp - 0.02 && gezeigt <= deckel_db, "{was}: Anzeige {gezeigt:.3} dBTP, gemessen {tp:.3}");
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
    // gegen ein langes Messfilter (64 Punkte): nichts darüber, bei weißem Rauschen am Deckel
    // 0,04 dB. Mit 32 Stützstellen in der Wachstufe waren es 0,09 und 0,50 dB, nur mit Anhang 2
    // 0,2 und 2 dB.
    assert!(schlimmste_genau < 0.02, "64-Punkte-Sinc: {schlimmste_genau:+.3} dB über dem Deckel");
    assert!(schlimmstes_rauschen < 0.1, "64-Punkte-Sinc bei Rauschen: {schlimmstes_rauschen:+.3} dB über dem Deckel");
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
            assert!(sp <= -3.0 && sp > -3.02, "{stil:?} LA {lookahead_ms}: {sp:.4} dBFS");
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
    for hz in [30.0, 50.0, 100.0, 200.0, 300.0, 400.0, 450.0, 500.0, 600.0, 700.0, 850.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        let n = 144_000;
        let sig = messung::sinus(hz, SR, linear(-6.0), n);
        for stil in LimiterStil::ALLE {
            // die klassischen Stile (sie dürfen klirren) nur an vier Frequenzen: Pegel am Deckel
            if !stil.klirrarm() && ![50.0, 100.0, 1000.0, 5000.0].contains(&hz) {
                continue;
            }
            let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: -1.0, stil, lookahead_ms: 0.18, attack_ms: 275.0, release_ms: 400.0, ..Default::default() };
            let (ol, _, _) = rechnen(&e, sig.clone(), sig.clone());
            let teil = &ol[96_000..96_000 + 43_200];
            let thd = messung::db(messung::thd_n(teil, hz, SR));
            let pegel = spitze_db(teil);
            eprintln!("{stil:?} {hz} Hz: Spitze {pegel:.3} dBFS, THD+N {thd:.1} dB");
            assert!(pegel <= -1.0 && pegel > -1.6, "{stil:?} {hz} Hz: Pegel {pegel:.3}");
            if stil.klirrarm() {
                // Bis 600 Hz füllt die Hüllkurve die Lücken: dort regelt nichts mehr im Takt des
                // Tons (Vorbild im Stil Safe: −120 dB bei 100 Hz). Vor dem Abgleich der Hauptstufe
                // mit Anhang 2 (`anhang2_tief`) lagen 30 bis 100 Hz bei −94 bis −107 dB.
                let grenze = if hz <= 600.0 { -140.0 } else { -95.0 };
                assert!(thd < grenze, "{stil:?} {hz} Hz: THD+N {thd:.1} dB");
            }
        }
    }
}

#[test]
fn alte_automation_trifft_am_geraet_die_alten_stufen() {
    // Eine Spur aus einem Projekt vor OSY-60 setzt die alten Parameter normiert. Überabtastung
    // hatte vier Stufen: 1,0 heißt 8× (nicht 32×), ⅓ heißt 2×. Der Deckel reichte bis −12 dB:
    // 0,5 heißt −6 dB (nicht −15 dB).
    let g = Geteilt::neu(&EigenGeraet::Limiter(LimiterEinstellung { verstaerkung_db: 12.0, ..Default::default() }));
    let mut inst = Instanz::neu(g.clone(), SR, 512);
    let laufen = |inst: &mut Instanz| -> f64 {
        let mut l = messung::sinus(1000.0, SR, 1.0, 24_000);
        let mut r = l.clone();
        for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
            inst.prozess(a, b, None);
        }
        spitze_db(&l[12_000..])
    };
    for (n, faktor) in [(1.0, 8), (1.0 / 3.0, 2), (2.0 / 3.0, 4), (0.0, 1)] {
        inst.parameter_normiert(limiter_param::UEBERABTASTUNG, n);
        laufen(&mut inst);
        assert_eq!(g.anzeige.limiter.faktor.load(Ordering::Relaxed), faktor, "Überabtastung bei {n}");
    }
    for (n, deckel_db) in [(0.5, -6.0), (0.0, -12.0), (1.0, 0.0)] {
        inst.parameter_normiert(limiter_param::DECKEL, n);
        let sp = laufen(&mut inst);
        assert!(sp <= deckel_db && sp > deckel_db - 0.3, "Deckel bei {n}: Ausgang {sp:.3} dBFS statt {deckel_db}");
    }
    // der neue Parameter reicht weiter
    inst.parameter_normiert(limiter_param::DECKEL_VOLL, 0.5);
    let sp = laufen(&mut inst);
    assert!(sp <= -15.0 && sp > -15.3, "Deckel (voll) bei 0,5: {sp:.3} dBFS");
    inst.parameter_normiert(limiter_param::UEBERABTASTUNG_VOLL, 1.0);
    laufen(&mut inst);
    assert_eq!(g.anzeige.limiter.faktor.load(Ordering::Relaxed), 32);
}

/// Verstärkung des Limiters in dB an den Scheiteln eines 6-kHz-Trägers (Periode 8 Samples)
fn verstaerkung_am_traeger(ein: &[f32], aus: &[f32], ab: usize, bis: usize) -> Vec<f64> {
    (ab..bis).filter(|i| i % 4 == 2).map(|i| db((aus[i + LATENZ] as f64 / ein[i] as f64).abs())).collect()
}

#[test]
fn druckvoll_hebt_nach_einer_spitze_kurz_an_und_haelt_den_deckel() {
    // Träger 6 kHz bei −24 dBFS, darin 10 ms bei −2 dBFS: mit +12 dB Verstärkung 10 dB über dem
    // Deckel. Wie in der Messreihe am Vorbild (Fall attack_a2000).
    let stoss = 14_400..14_880;
    let sig: Vec<f32> = (0..48_000).map(|i| (if stoss.contains(&i) { linear(-2.0) } else { linear(-24.0) } * (std::f64::consts::TAU * i as f64 / 8.0).sin()) as f32).collect();
    let lauf = |stil, attack_ms| {
        let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: -1.0, stil, lookahead_ms: 0.18, attack_ms, release_ms: 400.0, ..Default::default() };
        let (ol, _, _) = rechnen(&e, sig.clone(), sig.clone());
        assert!(spitze_db(&ol) <= -1.0, "{stil:?} Attack {attack_ms}: Deckel, Spitze {}", spitze_db(&ol));
        // Ruhe: +12 dB Verstärkung, −1 dB Deckel
        let vor = verstaerkung_am_traeger(&sig, &ol, 9600, 14_300);
        assert!(vor.iter().all(|g| (g - 11.0).abs() < 0.02), "{stil:?}: vor der Spitze {:?}", vor.iter().cloned().fold(f64::MIN, f64::max));
        let kurz_danach = verstaerkung_am_traeger(&sig, &ol, stoss.end + 48, stoss.end + 240);
        let spaeter = verstaerkung_am_traeger(&sig, &ol, stoss.end + 720, stoss.end + 960);
        (kurz_danach.iter().cloned().fold(f64::MIN, f64::max) - 11.0, kurz_danach.iter().cloned().fold(f64::MAX, f64::min) - 11.0, spaeter.iter().cloned().fold(f64::MIN, f64::max) - 11.0)
    };
    // Attack 2 s: 1 bis 5 ms nach der Spitze 4,3 dB über der Ruhe (Vorbild 4,15 bis 4,45), nach
    // 15 ms vorbei (Vorbild 0,3 dB)
    let (hoch, tief, spaeter) = lauf(LimiterStil::Druckvoll, 2000.0);
    eprintln!("Druckvoll, Attack 2 s: Anhebung {tief:.2} bis {hoch:.2} dB, nach 15 ms {spaeter:.2} dB");
    assert!(hoch < 4.8 && tief > 3.5, "Anhebung {tief:.2} bis {hoch:.2} dB");
    assert!(spaeter.abs() < 0.3, "nach 15 ms: {spaeter:.2} dB");
    // Attack 20 ms: nichts Sichtbares (Vorbild: die Minderung fällt ohne Buckel)
    let (hoch, _, _) = lauf(LimiterStil::Druckvoll, 20.0);
    assert!(hoch < 0.0, "Attack 20 ms: {hoch:.2} dB über der Ruhe");
    // andere Stile heben nie an
    for stil in [LimiterStil::Transparent, LimiterStil::Wuchtig, LimiterStil::Klar] {
        let (hoch, _, _) = lauf(stil, 2000.0);
        assert!(hoch < 0.02, "{stil:?}: {hoch:.3} dB über der Ruhe");
    }
}

#[test]
fn einheit_und_differenz_abhoeren() {
    let n = 48_000;
    let leise = messung::sinus(1000.0, SR, linear(-24.0), n);
    // 1:1 Abhören setzt den Ausgang auf den Kehrwert der Verstärkung (statt auf den Deckel):
    // unter dem Deckel kommt der Eingangspegel heraus (gemessen am Vorbild: −24,01 dBFS)
    let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: -1.0, einheit_abhoeren: true, ..Default::default() };
    let (ol, _, g) = rechnen(&e, leise.clone(), leise.clone());
    assert!((spitze_db(&ol[24_000..]) + 24.0).abs() < 0.01, "1:1: {}", spitze_db(&ol[24_000..]));
    // die Anzeige zeigt weiter den Pegel mit dem eingestellten Deckel (−13 dBFS)
    assert!((g.anzeige.limiter.spitze_hoechst_db.lesen() + 13.0).abs() < 0.01, "Anzeige bei 1:1: {}", g.anzeige.limiter.spitze_hoechst_db.lesen());
    // über dem Deckel: begrenzt auf −12 dBFS (Vorbild: −12,01)
    let laut = messung::sinus(1000.0, SR, linear(-6.0), 96_000);
    let (ol, _, _) = rechnen(&e, laut.clone(), laut.clone());
    assert!((spitze_db(&ol[72_000..]) + 12.0).abs() < 0.02, "1:1 über dem Deckel: {}", spitze_db(&ol[72_000..]));

    // Differenz abhören: unter dem Deckel bleibt nichts übrig
    let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: -1.0, differenz_abhoeren: true, ..Default::default() };
    let (ol, _, _) = rechnen(&e, leise.clone(), leise.clone());
    assert!(ol.iter().all(|v| *v == 0.0), "Differenz unter dem Deckel: Spitze {}", spitze_db(&ol));
    // 6 dB über dem Deckel (Stil Klar, eingeschwungen): Eingang − Ausgang / Verstärkung
    // = 10^(−6/20) − 10^(−12/20) = −12,0 dBFS (Vorbild: −12,0); bei 0 dBFS Eingang −2,5 dBFS
    let (ol, _, g) = rechnen(&e, laut.clone(), laut.clone());
    let d = spitze_db(&ol[72_000..]);
    assert!((d - db(linear(-6.0) - linear(-12.0))).abs() < 0.05 && (d + 12.0).abs() < 0.1, "Differenz: {d:.3} dBFS");
    assert!(messung::db(messung::thd_n(&ol[72_000..92_000], 1000.0, SR)) < -80.0, "die Differenz ist hier ein reiner Ton");
    let voll = messung::sinus(1000.0, SR, 1.0, 96_000);
    let (ol, _, _) = rechnen(&e, voll.clone(), voll);
    assert!((spitze_db(&ol[72_000..]) + 2.5).abs() < 0.1, "Differenz bei 0 dBFS: {}", spitze_db(&ol[72_000..]));
    // die Anzeige zeigt den begrenzten Ausgang, nicht die Differenz
    assert!((g.anzeige.limiter.spitze_hoechst_db.lesen() + 1.0).abs() < 0.02);
    // 1:1 dazu ändert an der Differenz nichts (sie ist schon auf den Eingang bezogen)
    let e2 = LimiterEinstellung { einheit_abhoeren: true, ..e };
    let (o2, _, _) = rechnen(&e2, laut.clone(), laut);
    assert!((spitze_db(&o2[72_000..]) - d).abs() < 0.01);
}

#[test]
fn dc_filter_wie_gemessen() {
    // Gleichanteil verschwindet
    let dc = vec![0.25f32; 144_000];
    let e = LimiterEinstellung { dc_filter: true, deckel_db: 0.0, ..Default::default() };
    let (o, _, _) = rechnen(&e, dc.clone(), dc);
    assert!(o[143_999].abs() < 1e-4, "Rest {}", o[143_999]);
    // 1. Ordnung bei 1,46 Hz: −0,092 dB bei 10 Hz, −0,023 dB bei 20 Hz (OSY-87), nichts bei 1 kHz
    for (hz, soll) in [(10.0, -0.092), (20.0, -0.023), (1000.0, 0.0)] {
        let sig = messung::sinus(hz, SR, 0.25, 192_000);
        let (o, _, _) = rechnen(&e, sig.clone(), sig.clone());
        let v = messung::uebertragung(&sig[96_000 - LATENZ..192_000 - LATENZ], &o[96_000..], hz, SR);
        let betrag_db = messung::db((v.re * v.re + v.im * v.im).sqrt());
        assert!((betrag_db - soll).abs() < 0.004, "{hz} Hz: {betrag_db:.4} dB statt {soll}");
    }
    // ausgeschaltet: der Gleichanteil bleibt
    let dc = vec![0.25f32; 48_000];
    let (o, _, _) = rechnen(&LimiterEinstellung { deckel_db: 0.0, ..Default::default() }, dc.clone(), dc);
    assert_eq!(o[47_999], 0.25);
}

#[test]
fn kopplung_wirkt_getrennt_auf_transienten_und_release() {
    // links: 200 ms lang 10 dB über dem Deckel (6 kHz), rechts: leiser Dauerton weit unter dem Deckel
    let n = 48_000;
    let ein = 9600;
    let aus = ein + 9600;
    let l: Vec<f32> = (0..n).map(|i| if (ein..aus).contains(&i) { (TAU * 6000.0 / SR * i as f64).sin() as f32 * linear(-2.0) as f32 } else { 0.0 }).collect();
    let r = messung::sinus(1000.0, SR, linear(-40.0), n);
    // Pegel des rechten Kanals über 2 ms ab der Stelle `ab` (am Ausgang), in dB gegenüber unbegrenzt
    let rechts = |kt: f64, kr: f64, ab: usize| {
        let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: 0.0, stil: LimiterStil::Transparent, lookahead_ms: 0.18, attack_ms: 275.0, release_ms: 400.0, kopplung_transienten: kt, kopplung_release: kr, ..Default::default() };
        let (_, or, _) = rechnen(&e, l.clone(), r.clone());
        let stueck = &or[ab + LATENZ..ab + LATENZ + 96];
        messung::db(messung::effektivwert(stueck)) - (-40.0 + 12.0 - 3.01)
    };
    let am_einsatz = ein + 48; // 1 ms nach dem Einsatz: die Hüllstufe hat noch nichts übernommen
    let im_burst = aus - 480; // 10 ms vor dem Ende: die Hüllstufe trägt fast alles
    let danach = aus + 240; // 5 ms danach: nur noch die Hüllstufe
    // nichts gekoppelt: rechts bleibt unberührt
    assert!(rechts(0.0, 0.0, am_einsatz).abs() < 0.05 && rechts(0.0, 0.0, im_burst).abs() < 0.05 && rechts(0.0, 0.0, danach).abs() < 0.05);
    // alles gekoppelt: rechts geht ganz mit (10 dB im Burst, danach der Stand der Hüllstufe)
    let (voll_ein, voll_im, voll_danach) = (rechts(1.0, 1.0, am_einsatz), rechts(1.0, 1.0, im_burst), rechts(1.0, 1.0, danach));
    assert!((voll_ein + 10.0).abs() < 0.3 && (voll_im + 10.0).abs() < 0.3, "voll gekoppelt: {voll_ein:.2} / {voll_im:.2} dB");
    assert!(voll_danach < -4.0 && voll_danach > -9.9, "voll gekoppelt danach: {voll_danach:.2} dB");
    // nur Transienten gekoppelt (klassischer Stil): rechts geht in der ganzen Überschreitung mit,
    // danach sofort nicht mehr (wie am Vorbild gemessen)
    let (t_ein, t_im, t_danach) = (rechts(1.0, 0.0, am_einsatz), rechts(1.0, 0.0, im_burst), rechts(1.0, 0.0, danach));
    assert!((t_ein + 10.0).abs() < 0.5 && (t_im + 10.0).abs() < 0.3, "nur Transienten: {t_ein:.2} / {t_im:.2} dB");
    assert!(t_danach.abs() < 0.1, "nur Transienten danach: {t_danach:.2} dB");
    // klirrarmer Stil: rechts bekommt nur, was die Hüllstufe links noch nicht trägt, und geht in
    // einer langen Überschreitung zurück auf 0 dB
    let rechts_klar = |ab: usize| {
        let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: 0.0, stil: LimiterStil::Klar, lookahead_ms: 0.18, attack_ms: 275.0, release_ms: 400.0, kopplung_transienten: 1.0, kopplung_release: 0.0, ..Default::default() };
        let (_, or, _) = rechnen(&e, l.clone(), r.clone());
        messung::db(messung::effektivwert(&or[ab + LATENZ..ab + LATENZ + 96])) - (-40.0 + 12.0 - 3.01)
    };
    assert!(rechts_klar(am_einsatz) < -8.0, "Klar, nur Transienten am Einsatz: {:.2} dB", rechts_klar(am_einsatz));
    assert!(rechts_klar(im_burst) > -0.5, "Klar, nur Transienten nach 190 ms: {:.2} dB", rechts_klar(im_burst));
    assert!(rechts_klar(danach).abs() < 0.1);
    // nur Release gekoppelt: am Einsatz fast nichts, dann der Teil der Hüllstufe, danach wie voll
    let (r_ein, r_im, r_danach) = (rechts(0.0, 1.0, am_einsatz), rechts(0.0, 1.0, im_burst), rechts(0.0, 1.0, danach));
    assert!(r_ein > -1.5, "nur Release am Einsatz: {r_ein:.2} dB");
    assert!(r_im > -9.9 && r_im < -4.0, "nur Release im Burst: {r_im:.2} dB");
    assert!((r_danach - voll_danach).abs() < 0.2, "nur Release danach: {r_danach:.2} statt {voll_danach:.2} dB");
    // halbe Kopplung liegt dazwischen
    let halb = rechts(0.5, 0.5, im_burst);
    assert!(halb < -2.0 && halb > voll_im + 1.0, "halb gekoppelt: {halb:.2} dB");
    // der auslösende Kanal selbst hängt nicht an der Kopplung: links ist in allen Fällen gleich
    let links = |kt: f64, kr: f64| {
        let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: 0.0, stil: LimiterStil::Transparent, lookahead_ms: 0.18, kopplung_transienten: kt, kopplung_release: kr, ..Default::default() };
        rechnen(&e, l.clone(), r.clone()).0
    };
    assert!(links(0.0, 0.0) == links(1.0, 1.0) && links(1.0, 0.0) == links(0.0, 1.0));
}

#[test]
fn sidechain_loest_aus() {
    let n = 48_000;
    let haupt = messung::sinus(1000.0, SR, linear(-30.0), n);
    let laut = messung::sinus(300.0, SR, linear(-6.0), n);
    let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: 0.0, sidechain_ausloeser: true, ..Default::default() };
    // mit Quelle: der leise Ton wird um das gedrückt, was die Sidechain über dem Deckel liegt (6 dB)
    let (ol, _, g) = rechnen_mit(&e, haupt.clone(), haupt.clone(), Some((&laut, &laut)), 512);
    let pegel = spitze_db(&ol[36_000..]);
    assert!((pegel - (-30.0 + 12.0 - 6.0)).abs() < 0.1, "mit Sidechain: {pegel:.2} dBFS");
    assert!(g.anzeige.limiter.sidechain_aktiv.load(Ordering::Relaxed));
    assert!(messung::db(messung::thd_n(&ol[36_000..46_000], 1000.0, SR)) < -80.0, "das Signal selbst bleibt sauber");
    // Schalter an, aber keine Quelle: das eigene Signal löst aus (hier: nichts)
    let (ol, _, g) = rechnen(&e, haupt.clone(), haupt.clone());
    assert!((spitze_db(&ol[36_000..]) + 18.0).abs() < 0.01);
    assert!(!g.anzeige.limiter.sidechain_aktiv.load(Ordering::Relaxed));
    // Schalter aus: die Sidechain wird nicht gehört
    let aus = LimiterEinstellung { sidechain_ausloeser: false, ..e.clone() };
    let (ol, _, _) = rechnen_mit(&aus, haupt.clone(), haupt.clone(), Some((&laut, &laut)), 512);
    assert!((spitze_db(&ol[36_000..]) + 18.0).abs() < 0.01);
    // das Signal ist lauter als die Sidechain: der Deckel hält trotzdem (Wachstufe)
    let (ol, or, _) = rechnen_mit(&LimiterEinstellung { deckel_db: -1.0, ..e }, laut.clone(), laut.clone(), Some((&haupt, &haupt)), 512);
    assert!(spitze_db(&ol) <= -1.0 && db(wahre_spitze_anhang2(&or)) <= -1.0);
}

#[test]
fn dither_rundet_auf_das_raster_und_bleibt_unter_dem_deckel() {
    let stille = vec![0.0f32; 48_000];
    // aus: Stille bleibt Stille
    let (o, _, _) = rechnen(&LimiterEinstellung::default(), stille.clone(), stille.clone());
    assert!(o.iter().all(|v| *v == 0.0));
    let laut = messung::sinus(997.0, SR, 0.9, 48_000);
    let fast_fs4: Vec<f32> = (0..48_000).map(|i| (TAU * 0.24998 * i as f64).sin() as f32 * 0.9).collect();
    for dither in [LimiterDither::Bit16, LimiterDither::Bit18, LimiterDither::Bit20, LimiterDither::Bit22, LimiterDither::Bit24] {
        let bits = dither.bits().unwrap();
        let skala = (1u64 << (bits - 1)) as f64;
        for dither_form in LimiterDitherForm::ALLE {
            let e = LimiterEinstellung { dither, dither_form, verstaerkung_db: 12.0, deckel_db: -1.0, ..Default::default() };
            // Stille: Rauschen auf dem Raster, links und rechts verschieden
            let (ol, or, _) = rechnen(&e, stille.clone(), stille.clone());
            assert!(ol.iter().chain(&or).all(|v| (*v as f64 * skala).fract() == 0.0), "{dither:?} {dither_form:?}: nicht auf dem Raster");
            let rms = (ol[1000..].iter().map(|v| (*v as f64 * skala).powi(2)).sum::<f64>() / 47_000.0).sqrt();
            let soll = [0.5, 0.75, 1.7, 4.16][dither_form as usize];
            assert!((rms / soll - 1.0).abs() < 0.08, "{dither:?} {dither_form:?}: Rauschen {rms:.3} LSB statt {soll}");
            assert!(ol != or, "links und rechts gleich");
            // am Deckel: Samples und wahre Spitze bleiben unter dem Deckel
            for sig in [&laut, &fast_fs4] {
                let (ol, or, _) = rechnen(&e, sig.clone(), sig.clone());
                assert!(ol.iter().all(|v| (*v as f64 * skala).fract() == 0.0));
                let sp = spitze_db(&ol).max(spitze_db(&or));
                let tp = db(wahre_spitze_anhang2(&ol).max(wahre_spitze_anhang2(&or)));
                assert!(sp <= -1.0 && tp <= -1.0, "{dither:?} {dither_form:?}: Spitze {sp:.4}, wahre Spitze {tp:.4} dB");
                // und nicht unnötig weit darunter (16 Bit „Gewichtet“ kostet am meisten: 0,03 dB)
                assert!(tp > -1.05, "{dither:?} {dither_form:?}: wahre Spitze nur {tp:.4} dBTP");
            }
        }
    }
}

/// Leistung der Alias-Töne eines begrenzten 5-kHz-Tons im Hörbereich: Anteile bei Vielfachen
/// von 1 kHz bis 20 kHz, die keine Obertöne von 5 kHz sind, in dB gegenüber dem Grundton.
/// (Zwischen 20 kHz und fs/2 liegt das Übergangsband der ersten Halbband-Stufe: Was die
/// Kennlinie zwischen 24 und 28 kHz erzeugt, faltet dorthin, nur teilweise gedämpft.)
fn alias_db(x: &[f32]) -> f64 {
    let grund = messung::zeiger(x, 5000.0, SR);
    let mut summe = 0.0;
    for k in 1..=20 {
        if k % 5 != 0 {
            let z = messung::zeiger(x, k as f64 * 1000.0, SR);
            summe += z.re * z.re + z.im * z.im;
        }
    }
    10.0 * (summe / (grund.re * grund.re + grund.im * grund.im)).max(1e-30).log10()
}

#[test]
fn ueberabtastung_senkt_das_aliasing() {
    // Härtester Fall: Vorausschau 0 (hartes Abschneiden), die Hüllstufe mit langem Attack aus dem
    // Spiel, Sample-Deckel. Ein 5-kHz-Ton 12 dB über dem Deckel.
    let sig = messung::sinus(5000.0, SR, 1.0, 96_000);
    let mut werte = Vec::new();
    for ueberabtastung in LimiterUeberabtastung::ALLE {
        let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: -1.0, stil: LimiterStil::Transparent, lookahead_ms: 0.0, attack_ms: 10_000.0, true_peak: false, ueberabtastung, ..Default::default() };
        let (ol, _, g) = rechnen(&e, sig.clone(), sig.clone());
        assert_eq!(g.anzeige.limiter.faktor.load(Ordering::Relaxed) as usize, ueberabtastung.faktor());
        let a = alias_db(&ol[48_000..96_000]);
        eprintln!("{}×: Aliasing {a:.1} dB", ueberabtastung.faktor());
        werte.push(a);
    }
    // ohne Überabtastung faltet alles zurück; mit jeder Stufe weniger
    assert!(werte[0] > -30.0, "ohne Überabtastung: {:.1} dB", werte[0]);
    assert!(werte[1] < werte[0] - 10.0, "2×: {:.1} dB", werte[1]);
    assert!(werte[2] < werte[0] - 20.0, "4×: {:.1} dB", werte[2]);
    assert!(werte[3] < werte[0] - 30.0, "8×: {:.1} dB", werte[3]);
    assert!(werte[4] < werte[0] - 40.0 && werte[5] < werte[0] - 40.0, "16× und 32×: {werte:?}");
}

#[test]
fn blockgroessen_selbstheilung_und_kein_speicher_im_audio_pfad() {
    let n = 6000;
    let l0 = messung::sinus(500.0, SR, 0.7, n);
    let r0 = messung::sinus(750.0, SR, 0.6, n);
    let sc = messung::sinus(90.0, SR, 0.9, n);
    let einstellungen = [
        LimiterEinstellung { verstaerkung_db: 9.0, stil: LimiterStil::Transparent, ueberabtastung: LimiterUeberabtastung::X4, dc_filter: true, ..Default::default() },
        LimiterEinstellung { verstaerkung_db: 14.0, stil: LimiterStil::Klar, dither: LimiterDither::Bit16, dither_form: LimiterDitherForm::Gewichtet, kopplung_transienten: 0.3, ..Default::default() },
        LimiterEinstellung { verstaerkung_db: 20.0, stil: LimiterStil::Sanft, true_peak: false, sidechain_ausloeser: true, differenz_abhoeren: true, ueberabtastung: LimiterUeberabtastung::X2, ..Default::default() },
        LimiterEinstellung { verstaerkung_db: 6.0, stil: LimiterStil::Wuchtig, lookahead_ms: 0.0, einheit_abhoeren: true, ..Default::default() },
    ];
    for e in &einstellungen {
        let (ref_l, ref_r, _) = rechnen_mit(e, l0.clone(), r0.clone(), Some((&sc, &sc)), 512);
        // jede Blockgröße von 1 bis max_block ergibt dasselbe, Bit für Bit
        for block in [1usize, 2, 7, 64, 333, 511] {
            let (l, r, _) = rechnen_mit(e, l0.clone(), r0.clone(), Some((&sc, &sc)), block);
            assert!(l == ref_l && r == ref_r, "{:?} {}×: Blockgröße {block} weicht ab", e.stil, e.ueberabtastung.faktor());
        }
    }
    // kein Speicher: Blockgröße 1, mit Parameterwechseln aus Automation und Modell
    for e in &einstellungen {
        let g = Geteilt::neu(&EigenGeraet::Limiter(e.clone()));
        let mut inst = Instanz::neu(g.clone(), SR, 512);
        let mut modell = EigenGeraet::Limiter(e.clone());
        let (mut l, mut r) = (l0.clone(), r0.clone());
        assert_no_alloc(|| {
            for i in 0..2000 {
                inst.prozess(&mut l[i..i + 1], &mut r[i..i + 1], Some([&sc[i..i + 1], &sc[i..i + 1]]));
            }
            // Automation: Stil, Überabtastung bis 32×, Lookahead, Attack, Release, Wortbreite
            inst.parameter_normiert(limiter_param::STIL_VOLL, 1.0);
            inst.parameter_normiert(limiter_param::UEBERABTASTUNG_VOLL, 1.0);
            inst.parameter_normiert(limiter_param::LOOKAHEAD, 1.0);
            inst.parameter_normiert(limiter_param::ATTACK_VOLL, 0.0);
            inst.parameter_normiert(limiter_param::RELEASE_VOLL, 1.0);
            inst.parameter_normiert(limiter_param::DITHER_VOLL, 0.4);
            inst.parameter_normiert(limiter_param::TRUE_PEAK, 1.0);
            inst.prozess(&mut l[2000..2512], &mut r[2000..2512], None);
            // und über die alten Parameter (Spuren aus alten Projekten)
            inst.parameter_normiert(limiter_param::UEBERABTASTUNG, 0.0);
            inst.parameter_normiert(limiter_param::STIL, 0.0);
            inst.parameter_normiert(limiter_param::DECKEL, 0.5);
            inst.parameter_normiert(limiter_param::ATTACK, 0.5);
            inst.parameter_normiert(limiter_param::DITHER, 1.0);
            inst.prozess(&mut l[2512..3024], &mut r[2512..3024], None);
        });
        modell.setzen(limiter_param::EINHEIT, 1.0);
        modell.setzen(limiter_param::DIFFERENZ, 1.0);
        modell.setzen(limiter_param::DITHER_FORM, 3.0);
        g.abgleichen(&modell);
        g.anzeige.limiter.zuruecksetzen();
        assert_no_alloc(|| {
            inst.prozess(&mut l[3024..3536], &mut r[3024..3536], None);
            inst.zuruecksetzen();
            inst.prozess(&mut l[3536..4048], &mut r[3536..4048], None);
        });
        assert!(l.iter().chain(&r).all(|v| v.is_finite()));
    }
    // Selbstheilung: NaN und Inf auf einer und auf beiden Seiten, auch in der Sidechain
    for e in &einstellungen {
        let g = Geteilt::neu(&EigenGeraet::Limiter(e.clone()));
        let mut inst = Instanz::neu(g.clone(), SR, 512);
        let (mut l, mut r, mut s) = (l0.clone(), r0.clone(), sc.clone());
        l[12] = f32::NAN;
        r[24] = f32::INFINITY;
        l[36] = f32::NEG_INFINITY;
        r[36] = f32::NAN;
        s[40] = f32::NAN;
        s[41] = f32::INFINITY;
        for i in (0..n - 512).step_by(512) {
            inst.prozess(&mut l[i..i + 512], &mut r[i..i + 512], Some([&s[i..i + 512], &s[i..i + 512]]));
        }
        assert!(l[..n - 512].iter().chain(&r[..n - 512]).all(|v| v.is_finite()), "{:?}: NaN oder Inf am Ausgang", e.stil);
        // danach läuft es weiter wie ohne den Schaden: Der Eingang ist bis auf die genullten
        // Samples gleich; nach 100 ms bleibt nur, was die Hüllstufe noch ausgleicht (ihre
        // Zeitkonstanten reichen bis in die Sekunden), weit unter einem halben dB
        let (ref_l, _, _) = rechnen_mit(e, l0.clone(), r0.clone(), Some((&sc, &sc)), 512);
        let unterschied = l[4800..n - 512].iter().zip(&ref_l[4800..]).fold(0.0f32, |m, (a, b)| m.max((a - b).abs()));
        let grenze = 0.03;
        assert!(unterschied < grenze, "{:?}: nach dem Schaden bleibt ein Unterschied von {unterschied}", e.stil);
        // alle Anzeigewerte sind endlich
        let az = &g.anzeige.limiter;
        for v in [az.lufs_momentan.lesen(), az.lufs_integriert.lesen(), az.wahre_spitze_hoechst_db.lesen(), az.minderung_hoechst_db.lesen(), az.lautheitsbereich_lu.lesen()] {
            assert!(v.is_finite());
        }
    }
    // nach Vollpegel und dann Stille kommt wieder genau Stille heraus (keine Reste, keine Denormalen)
    let mut l: Vec<f32> = vec![1.0; 4800];
    l.extend(vec![0.0; 144_000]);
    let (o, _, _) = rechnen(&LimiterEinstellung { verstaerkung_db: 30.0, stil: LimiterStil::Klar, ueberabtastung: LimiterUeberabtastung::X2, ..Default::default() }, l.clone(), l);
    assert!(o[120_000..].iter().all(|v| v.abs() < 1e-12), "Rest nach Stille: {}", o[120_000..].iter().fold(0.0f32, |m, v| m.max(v.abs())));
}

#[test]
fn anzeige_liefert_verlauf_spitzen_und_lautheit() {
    // 6 s Ton bei 1 kHz, 6 dB über dem Deckel
    let n = 6 * 48_000;
    let sig = messung::sinus(1000.0, SR, linear(-6.0), n);
    let e = LimiterEinstellung { verstaerkung_db: 12.0, deckel_db: -1.0, ..Default::default() };
    let g = Geteilt::neu(&EigenGeraet::Limiter(e));
    let mut inst = Instanz::neu(g.clone(), SR, 512);
    let az = &g.anzeige.limiter;
    let (mut l, mut r) = (sig.clone(), sig.clone());
    let mut stand = 0u64;
    let mut punkte: Vec<VerlaufPunkt> = Vec::new();
    for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
        inst.prozess(a, b, None);
        // die Oberfläche holt nur das Neue
        stand = az.verlauf.lesen_ab(stand, &mut punkte);
    }
    // 400 Punkte je Sekunde
    assert!((punkte.len() as i64 - 2400).abs() <= 2, "{} Punkte", punkte.len());
    assert_eq!(az.verlauf.laenge(), VERLAUF_PUNKTE);
    let p = punkte[2000];
    assert!((db(p.ein as f64) - 6.0).abs() < 0.05, "Eingang im Verlauf: {} dB", db(p.ein as f64));
    // … und vor der Verstärkung (+12 dB): −6 dBFS, zeitgleich
    assert!((db(p.ein_roh as f64) + 6.0).abs() < 0.05, "Eingang vor der Verstärkung: {} dB", db(p.ein_roh as f64));
    assert!(punkte.iter().all(|q| (q.ein_roh > 0.0) == (q.ein > 0.0)), "Eingang vor und nach der Verstärkung beginnen im selben Punkt");
    assert!((db(p.aus as f64) + 1.0).abs() < 0.02, "Ausgang im Verlauf: {} dB", db(p.aus as f64));
    assert!((p.minderung_db - 6.0).abs() < 0.05, "Minderung im Verlauf: {}", p.minderung_db);
    // Lautheit: Stereo-Ton mit Spitze −1 dBFS hat −1,0 LUFS (bis auf die 0,007 dB unter dem Deckel)
    assert!((p.lufs + 1.0).abs() < 0.1, "Lautheit im Verlauf: {}", p.lufs);
    assert!((p.lufs_kurzzeit + 1.0).abs() < 0.1 && (p.lufs_integriert + 1.0).abs() < 0.1, "Kurzzeit {} integriert {}", p.lufs_kurzzeit, p.lufs_integriert);
    assert!((az.lufs_momentan.lesen() + 1.0).abs() < 0.1 && (az.lufs_kurzzeit.lesen() + 1.0).abs() < 0.1 && (az.lufs_integriert.lesen() + 1.0).abs() < 0.1);
    assert!((az.kanal_momentan[0].lesen() + 4.01).abs() < 0.1);
    assert!(az.lautheitsbereich_lu.lesen() < 0.5);
    // Grenzen des Lautheitsbereichs: bei einem Dauerton beide an seiner Lautheit
    let (von, bis) = (az.lautheitsbereich_von_lufs.lesen(), az.lautheitsbereich_bis_lufs.lesen());
    assert!((von + 1.0).abs() < 0.3 && (bis + 1.0).abs() < 0.3 && bis >= von, "Lautheitsbereich {von} … {bis} LUFS");
    assert!((az.mess_sekunden.lesen() - 6.0).abs() < 0.05);
    assert!((az.lufs_kurzzeit_hoechst.lesen() + 1.0).abs() < 0.1 && (az.lufs_momentan_hoechst.lesen() + 1.0).abs() < 0.1);
    // Spitzen: wahre Spitze genau am Deckel, Sample-Spitze knapp darunter, Eingang +6 dBFS
    let tp = az.aus_wahre_spitze_db[0].tauschen(-200.0);
    assert!(tp <= -1.0 && tp > -1.02, "wahre Spitze {tp}");
    assert_eq!(az.aus_wahre_spitze_db[0].lesen(), -200.0, "tauschen setzt zurück");
    assert!((az.ein_spitze_db[1].lesen() - 6.0).abs() < 0.01);
    assert!(az.aus_spitze_db[0].lesen() <= -1.0 && az.aus_spitze_db[0].lesen() > -1.03);
    assert!((az.minderung_db[0].lesen() - 6.0).abs() < 0.05 && (az.minderung_hoechst_db.lesen() - 6.0).abs() < 0.2);
    assert!((az.wahre_spitze_hoechst_db.lesen() + 1.0).abs() < 0.02);
    // die früheren Felder leben weiter
    let mut ring = [(0.0f32, 0.0f32, 0.0f32); LIMITER_VERLAUF_N];
    g.anzeige.limiter_verlauf.lesen(&mut ring);
    assert!(ring.iter().all(|(ein, aus, gr)| *ein > 1.9 && *aus > 0.88 && *gr > 5.9));
    assert!((g.anzeige.limiter_lufs_kurz.lesen() + 1.0).abs() < 0.1 && (g.anzeige.limiter_tp_db.lesen() + 1.0).abs() < 0.02);
    assert!((g.anzeige.minderung_max_db.lesen() - 6.0).abs() < 0.2 && g.anzeige.limiter_aktiv.load(Ordering::Relaxed));

    // Pause: die Messung bleibt stehen
    az.lautheit_pause.store(true, Ordering::Relaxed);
    let (mut l, mut r) = (vec![0.0f32; 48_000], vec![0.0f32; 48_000]);
    for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
        inst.prozess(a, b, None);
    }
    assert!((az.lufs_momentan.lesen() + 1.0).abs() < 0.1 && (az.mess_sekunden.lesen() - 6.0).abs() < 0.05);
    az.lautheit_pause.store(false, Ordering::Relaxed);
    // Zurücksetzen: integrierte Lautheit und Höchstwerte beginnen neu
    az.zuruecksetzen();
    let leise = messung::sinus(1000.0, SR, linear(-40.0), 96_000);
    let (mut l, mut r) = (leise.clone(), leise);
    for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
        inst.prozess(a, b, None);
    }
    assert!((az.lufs_integriert.lesen() + 29.0).abs() < 0.3, "integriert nach dem Zurücksetzen: {}", az.lufs_integriert.lesen());
    // (die Hüllstufe klingt nach dem lauten Ton noch aus: ein Rest unter 0,5 dB)
    assert!(az.wahre_spitze_hoechst_db.lesen() < -28.0 && az.minderung_hoechst_db.lesen() < 0.5, "nach dem Zurücksetzen: {} dBTP, {} dB", az.wahre_spitze_hoechst_db.lesen(), az.minderung_hoechst_db.lesen());
    assert!(az.mess_sekunden.lesen() < 2.1);

    // andere Geräte tragen die Anzeige leer mit
    let eq = Geteilt::neu(&EigenArt::KanalEq.standard());
    assert_eq!(eq.anzeige.limiter.verlauf.laenge(), 0);
}
