//! DSP-, Latenz-, True-Peak-, THD- und Echtzeit-Tests für den OSYNTH Limiter (OSY-60).
use assert_no_alloc::assert_no_alloc;
use osynth_geraete::bausteine::huellkurve::{Verknuepfung, WahreSpitze, db, linear};
use osynth_geraete::messung;
use osynth_geraete::{Geteilt, Instanz, LIMITER_VERLAUF_N};
use osynth_modell::{EigenArt, EigenGeraet, LimiterDither, LimiterEinstellung, LimiterStil, LimiterUeberabtastung, limiter_param};
use std::f64::consts::PI;
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f64 = 48_000.0;

fn rechnen(e: LimiterEinstellung, mut l: Vec<f32>, mut r: Vec<f32>) -> (Vec<f32>, Vec<f32>, std::sync::Arc<Geteilt>) {
    let g = Geteilt::neu(&EigenGeraet::Limiter(e));
    let mut inst = Instanz::neu(g.clone(), SR, 512);
    let mut i = 0;
    while i < l.len() {
        let end = (i + 512).min(l.len());
        inst.prozess(&mut l[i..end], &mut r[i..end], None);
        i = end;
    }
    (l, r, g)
}

#[test]
fn latenz_und_latenzgleiches_umgehen() {
    let e = LimiterEinstellung { deckel_db: 0.0, true_peak: false, ..Default::default() };
    let lat = osynth_geraete::latenz(&EigenGeraet::Limiter(e.clone()), SR);
    assert_eq!(lat, 240, "5 ms bei 48 kHz = 240 Samples");

    let n = 1024;
    let mut imp = vec![0.0f32; n];
    imp[100] = 0.25;
    let (ol, _, _) = rechnen(e.clone(), imp.clone(), imp.clone());
    let (wo, spitze) = ol.iter().enumerate().fold((0, 0.0f32), |(wi, wv), (i, &v)| if v.abs() > wv { (i, v.abs()) } else { (wi, wv) });
    assert_eq!(wo, 100 + lat, "Impuls muss genau nach {lat} Samples ankommen");
    assert!((spitze - 0.25).abs() < 1e-5);

    // Umgehen hält exakt dieselbe Latenz (PDC-synchron)
    let g = Geteilt::neu(&EigenGeraet::Limiter(e));
    g.umgangen.store(true, Ordering::Relaxed);
    let mut inst = Instanz::neu(g, SR, 512);
    let mut bl = imp.clone();
    let mut br = imp.clone();
    inst.prozess(&mut bl[..512], &mut br[..512], None);
    inst.prozess(&mut bl[512..], &mut br[512..], None);
    assert!((bl[100 + lat] - 0.25).abs() < 1e-6, "Umgehen muss exakt um {lat} Samples verzögern");
}

#[test]
fn brickwall_deckel_und_true_peak_ueber_alle_stile() {
    let deckel_db = -1.0;
    let deckel_lin = linear(deckel_db) as f32;
    let n = 24_000;
    // Transienten-Stresstest: stiller Vorlauf → plötzlicher Vollpegel-Impuls + 12-kHz-ISP-Burst
    let mut l = vec![0.0f32; n];
    let mut r = vec![0.0f32; n];
    l[1000] = 1.0;
    r[1000] = -1.0;
    for i in 2000..10_000 {
        // 12 kHz Sinus um 45° verschoben: erzeugt +3,01 dB Intersample-Peak (sqrt(2) über Sample-Peak)
        let phase = 2.0 * PI * 12_000.0 * i as f64 / SR + PI / 4.0;
        let v = (phase.sin() * 0.95) as f32;
        l[i] = v;
        r[i] = v;
    }
    for stil in LimiterStil::ALLE {
        let e = LimiterEinstellung {
            verstaerkung_db: 18.0,
            deckel_db,
            stil,
            lookahead_ms: 1.5,
            true_peak: true,
            ..Default::default()
        };
        let (ol, or, g) = rechnen(e, l.clone(), r.clone());
        let max_sp = ol.iter().chain(&or).fold(0.0f32, |m, &x| m.max(x.abs()));
        assert!(max_sp <= deckel_lin * 1.005, "{stil:?}: Sample-Peak {max_sp} über Deckel {deckel_lin}");

        // 4× True Peak unabhängig messen
        let mut tp = WahreSpitze::neu();
        let mut max_tp = 0.0f64;
        for (&a, &b) in ol.iter().zip(&or) {
            max_tp = max_tp.max(tp.schritt(a as f64, b as f64, Verknuepfung::Max));
        }
        let max_tp_db = db(max_tp);
        assert!(max_tp_db <= deckel_db + 0.15, "{stil:?}: True Peak {max_tp_db:.2} dBTP über {deckel_db} dBTP");
        assert!(g.anzeige.minderung_max_db.lesen() > 10.0, "{stil:?}: GR-Anzeige zu klein");
    }
}

#[test]
fn klar_und_sanft_sind_extrem_klirrarm_bei_6db_begrenzung() {
    // Wie OSY-87 §1.5: 1 kHz Sinus bei −6 dBFS, Gain +12 dB, Deckel −1,0 dBTP → 6 dB GR
    let n = 72_000;
    let amp = linear(-6.0);
    let sig = messung::sinus(1000.0, SR, amp, n);
    for stil in [LimiterStil::Klar, LimiterStil::Sanft] {
        let e = LimiterEinstellung {
            verstaerkung_db: 12.0,
            deckel_db: -1.0,
            stil,
            lookahead_ms: 1.5,
            release_ms: 200.0,
            true_peak: true,
            ..Default::default()
        };
        let (ol, _, g) = rechnen(e, sig.clone(), sig.clone());
        // Einschwingen 1,0 s überspringen
        let teil = &ol[48_000..68_000];
        let pegel_db = db(messung::spitze(teil));
        assert!((pegel_db - (-1.0)).abs() < 0.08, "{stil:?}: Ausgangspegel {pegel_db:.3} dBFS statt −1,0");
        let thd_db = messung::db(messung::thd_n(teil, 1000.0, SR));
        eprintln!("{stil:?}: Pegel = {pegel_db:.3} dBFS, THD+N = {thd_db:.2} dB");
        assert!(thd_db < -110.0, "{stil:?}: THD+N {thd_db:.1} dB muss unter −110 dB liegen");
        // Verlaufsring wurde befüllt
        let mut ring = [(0.0f32, 0.0f32, 0.0f32); LIMITER_VERLAUF_N];
        g.anzeige.limiter_verlauf.lesen(&mut ring);
        assert!(ring.iter().any(|(_, _, gr)| *gr > 5.0), "Verlaufsring meldet keine GR");
    }
}

#[test]
fn einheit_abhoeren_dc_filter_stereo_entkoppelt_und_dither() {
    let n = 24_000;
    let sig = messung::sinus(1000.0, SR, linear(-24.0), n);

    // 1:1 Abhören (unterhalb Grenze: +12 dB Gain hebt sich mit −12 dB Einheit exakt auf → nur Deckel −1 dB bleibt)
    let e_einheit = LimiterEinstellung {
        verstaerkung_db: 12.0,
        deckel_db: -1.0,
        einheit_abhoeren: true,
        ..Default::default()
    };
    let (ol, _, _) = rechnen(e_einheit, sig.clone(), sig.clone());
    let p_db = db(messung::spitze(&ol[12_000..]));
    assert!((p_db - (-25.0)).abs() < 0.1, "1:1 Abhören erwartet −25 dBFS, war {p_db:.2}");

    // DC-Filter entfernt Gleichanteil
    let dc_sig = vec![0.25f32; 96_000];
    let (odc, _, _) = rechnen(LimiterEinstellung { dc_filter: true, deckel_db: 0.0, ..Default::default() }, dc_sig.clone(), dc_sig);
    assert!(odc[95_999].abs() < 0.05, "DC nicht abgebaut: {}", odc[95_999]);

    // Entkoppeltes Stereo: lautes Links drückt leises Rechts nicht weg
    let laut = messung::sinus(1000.0, SR, 0.9, n);
    let leise = messung::sinus(1000.0, SR, 0.05, n);
    let e_ent = LimiterEinstellung {
        verstaerkung_db: 12.0,
        deckel_db: 0.0,
        kopplung_transienten: 0.0,
        kopplung_release: 0.0,
        ..Default::default()
    };
    let (_, or, _) = rechnen(e_ent, laut, leise);
    let r_db = db(messung::spitze(&or[12_000..]));
    // 0,05 (-26,02 dBFS) + 12 dB Gain = -14,02 dBFS (unbegrenzt!)
    assert!((r_db - (-14.02)).abs() < 0.25, "Entkoppelter rechter Kanal wurde gedrückt: {r_db:.2} dBFS");

    // 16-Bit-Dither liefert endliches, sehr leises Rauschen auf Stille
    let stille = vec![0.0f32; 4096];
    let (od, _, _) = rechnen(LimiterEinstellung { dither: LimiterDither::Bit16, ..Default::default() }, stille.clone(), stille);
    let rms = messung::effektivwert(&od[1024..]);
    assert!(rms > 1e-6 && rms < 1e-4, "16-Bit-Dither-Pegel unplausibel: {rms}");
}

#[test]
fn blockgroesse_eins_nan_heilung_und_zero_alloc() {
    let n = 2048;
    let l0 = messung::sinus(500.0, SR, 0.7, n);
    let r0 = messung::sinus(750.0, SR, 0.6, n);
    let e = LimiterEinstellung {
        verstaerkung_db: 9.0,
        deckel_db: -1.0,
        stil: LimiterStil::Laut,
        ueberabtastung: LimiterUeberabtastung::X4,
        true_peak: true,
        dc_filter: true,
        ..Default::default()
    };
    let (ref_l, ref_r, _) = rechnen(e.clone(), l0.clone(), r0.clone());

    let g = Geteilt::neu(&EigenGeraet::Limiter(e));
    let mut inst = Instanz::neu(g.clone(), SR, 512);
    let mut l1 = l0.clone();
    let mut r1 = r0.clone();
    assert_no_alloc(|| {
        for i in 0..n {
            inst.prozess(&mut l1[i..i + 1], &mut r1[i..i + 1], None);
        }
    });
    for i in 0..n {
        assert!((l1[i] - ref_l[i]).abs() < 1e-5, "Blockgröße 1 wich ab bei {i}: {} vs {}", l1[i], ref_l[i]);
        assert!((r1[i] - ref_r[i]).abs() < 1e-5, "Blockgröße 1 wich ab bei {i}: {} vs {}", r1[i], ref_r[i]);
    }

    // Einseitiges und beidseitiges NaN/Inf + Parameterwechsel im Echtzeit-Pfad
    let mut lk = l0[..512].to_vec();
    let mut rk = r0[..512].to_vec();
    lk[12] = f32::NAN;
    rk[24] = f32::INFINITY;
    lk[36] = f32::NEG_INFINITY;
    rk[36] = f32::NAN;
    let mut modell = EigenArt::Limiter.standard();
    assert_no_alloc(|| {
        inst.parameter_normiert(limiter_param::VERSTAERKUNG, 0.5);
        inst.parameter_normiert(limiter_param::STIL, 0.25);
        inst.parameter_normiert(limiter_param::UEBERABTASTUNG, 1.0);
        inst.prozess(&mut lk, &mut rk, None);
    });
    assert!(lk.iter().chain(&rk).all(|x| x.is_finite()), "NaN/Inf durchgelassen");
    modell.setzen(limiter_param::EINHEIT, 1.0);
    g.abgleichen(&modell);
    let mut l2 = l0[..128].to_vec();
    let mut r2 = r0[..128].to_vec();
    assert_no_alloc(|| {
        inst.prozess(&mut l2, &mut r2, None);
    });
    assert!(l2.iter().chain(&r2).all(|x| x.is_finite()));
}
