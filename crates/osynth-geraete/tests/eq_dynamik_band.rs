//! Dynamische Bänder des Kanal-EQ im Modus „Band“ (OSY-59, Paket Q2) am echten Gerät, gegen die
//! Zahlen der Referenzmessung am Vorbild (`docs/messungen/messplatz/q2-eq-dynamik/`).
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::eq::dynamik::Q_ZAEHLUNG;
use osynth_geraete::{Geteilt, Instanz, messung};
use osynth_modell::{DynAusloeser, DynModus, DynQuelle, EqBand, EqKanal, EqTyp};
use std::sync::Arc;

/// Band (aktueller Rechenstand) mit der Güte `q_vorbild` in der Zählung des Vorbilds, Dynamik im
/// Modus „Band“, Schwelle von Hand.
fn dyn_band(typ: EqTyp, f: f64, q_vorbild: f64, gain: f64, dynamik_db: f64, schwelle: f64) -> EqBand {
    // jede Art: q = Q / √2 (`dynamik::guete_vorbild`)
    let q = q_vorbild / Q_ZAEHLUNG;
    EqBand { dyn_modus: DynModus::Band, dynamik_db, schwelle_db: schwelle, schwelle_auto: false, ..band(typ, f, gain, q, 12) }
}

/// Ton der Spitze `pegel_db` für `sekunden` durch das Gerät; liefert (Eingang, Ausgang links).
fn ton(inst: &mut Instanz, sinus: &mut messung::Sinus, pegel_db: f64, sekunden: f64, fs: f64) -> (Vec<f32>, Vec<f32>) {
    let n = (sekunden * fs) as usize;
    sinus.amplitude = 10f64.powf(pegel_db / 20.0);
    let mut ein = vec![0.0; n];
    sinus.fuellen(&mut ein);
    let (mut l, mut r) = (ein.clone(), ein.clone());
    durchlauf(inst, &mut l, &mut r, None, 64);
    (ein, l)
}

/// Verstärkung des Tons `f` in dB in der zweiten Hälfte.
fn gain_db(ein: &[f32], aus: &[f32], f: f64, fs: f64) -> f64 {
    let n = ein.len();
    messung::uebertragung(&ein[n / 2..], &aus[n / 2..], f, fs).db()
}

fn versatz(g: &Arc<Geteilt>, platz: usize) -> f64 {
    g.anzeige.band_dyn_db[platz].lesen() as f64
}

#[test]
fn kennlinie_wie_am_vorbild_gemessen() {
    let fs = 48_000.0;
    // Referenz `k1_dyn_*` (Glocke 1 kHz, Q 1, Schwelle −40 dBFS): Pegel über der Schwelle → Betrag
    let faelle: [(f64, &[(f64, f64)]); 4] = [
        (-12.0, &[(-10.0, 0.0), (-4.0, 0.082), (-2.0, 0.517), (0.0, 1.327), (2.0, 2.513), (4.0, 4.075), (8.0, 7.990), (12.0, 11.989), (30.0, 12.0)]),
        (-3.0, &[(-3.0, 0.0), (-1.0, 0.157), (0.0, 0.541), (1.0, 1.155), (3.0, 2.993), (20.0, 3.0)]),
        (-30.0, &[(-12.0, 1.306), (0.0, 5.735), (12.0, 13.299), (20.0, 20.084), (38.0, 30.0)]),
        (12.0, &[(-2.0, 0.517), (2.0, 2.513), (8.0, 7.990), (25.0, 12.0)]),
    ];
    let mut groesste = 0.0f64;
    for (dynamik, punkte) in faelle {
        let (g, mut inst) = instanz(&eq(&[dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, dynamik, -40.0)]), fs);
        let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
        for (ueber, betrag) in punkte {
            let (ein, aus) = ton(&mut inst, &mut s, -40.0 + ueber, 0.8, fs);
            let gemessen = gain_db(&ein, &aus, 1000.0, fs);
            let soll = betrag.copysign(dynamik);
            groesste = groesste.max((gemessen - soll).abs());
            assert!((gemessen - soll).abs() < 0.1, "Dynamik {dynamik} dB, {ueber} dB über der Schwelle: {gemessen:.3} statt {soll:.3}");
            assert!((versatz(&g, 0) - gemessen).abs() < 0.05, "Anzeige {} bei {gemessen}", versatz(&g, 0));
        }
    }
    eprintln!("Kennlinie: größte Abweichung vom Vorbild {groesste:.3} dB");
    // eingestellter Gain und Dynamik addieren sich in dB (Referenz `k3_gain_6_dyn_m12`)
    let (_g, mut inst) = instanz(&eq(&[dyn_band(EqTyp::Glocke, 1000.0, 1.0, 6.0, -12.0, -40.0)]), fs);
    let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
    for (ueber, soll) in [(-12.0, 6.0), (0.0, 4.673), (4.0, 1.925), (6.0, 0.009), (20.0, -6.0)] {
        let (ein, aus) = ton(&mut inst, &mut s, -40.0 + ueber, 0.8, fs);
        assert!((gain_db(&ein, &aus, 1000.0, fs) - soll).abs() < 0.1, "Gain +6, {ueber} dB über der Schwelle: {} statt {soll}", gain_db(&ein, &aus, 1000.0, fs));
    }
}

/// Dynamisches Shelf im aktuellen Rechenstand bei Güten ungleich 0,71 (Referenz
/// `k_knie_tief_q_*`, `k_knie_hoch_q_*`: Shelf 1 kHz, Dynamik −9 dB, Schwelle −40 dBFS, Ton auf
/// dem Plateau). Die Güte des Detektors hängt an der Güte des Bands in der Zählung des Vorbilds;
/// im aktuellen Rechenstand ist das für jede Art √2 · q. (Vorher rechnete die Dynamik jedes
/// Shelf wie eines aus einem alten Projekt um: bis 1,3 dB daneben.)
#[test]
fn dynamisches_shelf_im_aktuellen_rechenstand() {
    let fs = 48_000.0;
    let pegel = [-45.0, -42.0, -40.0, -38.0, -36.0, -34.0, -32.0, -25.0];
    let mut groesste = 0.0f64;
    for (typ, f_ton, q_v, soll) in [
        (EqTyp::TiefenRegal, 250.0, 0.4, [-0.07, -0.65, -1.37, -2.34, -3.56, -5.00, -6.65, -8.29]),
        (EqTyp::TiefenRegal, 250.0, 0.71, [-0.19, -0.98, -1.84, -2.97, -4.35, -5.99, -7.83, -8.75]),
        (EqTyp::TiefenRegal, 250.0, 1.2, [-0.25, -1.12, -2.04, -3.24, -4.71, -6.44, -8.40, -9.05]),
        (EqTyp::HoehenRegal, 4000.0, 0.4, [-0.01, -0.45, -1.13, -2.11, -3.39, -4.94, -6.70, -8.30]),
        (EqTyp::HoehenRegal, 4000.0, 1.2, [-0.08, -0.79, -1.67, -2.88, -4.40, -6.24, -8.24, -9.05]),
    ] {
        let b = dyn_band(typ, 1000.0, q_v, 0.0, -9.0, -40.0);
        assert_eq!(b.stand, osynth_modell::EQ_STAND);
        let (_g, mut inst) = instanz(&eq(&[b]), fs);
        let mut s = messung::Sinus::neu(f_ton, fs, 0.0);
        for (p, soll) in pegel.iter().zip(soll) {
            let (ein, aus) = ton(&mut inst, &mut s, *p, 0.8, fs);
            let ist = gain_db(&ein, &aus, f_ton, fs);
            groesste = groesste.max((ist - soll).abs());
            assert!((ist - soll).abs() < 0.3, "{typ:?} Q {q_v}, {p} dBFS: {ist:.2} statt {soll:.2} dB");
        }
    }
    eprintln!("Dynamisches Shelf, aktueller Rechenstand: größte Abweichung vom Vorbild {groesste:.3} dB");
}

/// Verstärkung eines leisen Nebentons bei `f_neben`, während ein Ton bei `f_ton` mit
/// `pegel_db` das Band regelt.
fn neben(b: &EqBand, f_ton: f64, pegel_db: f64, f_neben: f64) -> (f64, f64) {
    let fs = 48_000.0;
    let (_g, mut inst) = instanz(&eq(&[b.clone()]), fs);
    let n = 2 * fs as usize;
    let a = messung::sinus(f_ton, fs, 10f64.powf(pegel_db / 20.0), n);
    let c = messung::sinus(f_neben, fs, 1e-4, n);
    let ein: Vec<f32> = a.iter().zip(&c).map(|(x, y)| x + y).collect();
    let (mut l, mut r) = (ein.clone(), ein.clone());
    durchlauf(&mut inst, &mut l, &mut r, None, 64);
    (gain_db(&ein, &l, f_ton, fs), messung::uebertragung(&c[n / 2..], &l[n / 2..], f_neben, fs).db())
}

#[test]
fn bei_halber_regelung_ist_die_kurve_die_mischung_zweier_filter() {
    // Referenz `n_form_halb`: Ton 1 kHz 6 dB über der Schwelle (Mitte −6,00 dB), daneben
    // gemessen −3,80 dB bei 501 Hz und −3,79 dB bei 1995 Hz. Eine Glocke mit −6 dB hätte dort
    // −2,84 dB.
    let b = dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, -12.0, -40.0);
    for (f, soll) in [(501.0, -3.799), (708.0, -5.242), (1995.0, -3.793), (3981.0, -1.361), (200.0, -0.927)] {
        let (mitte, daneben) = neben(&b, 1000.0, -34.0, f);
        assert!((mitte + 6.0).abs() < 0.05, "Mitte {mitte}");
        assert!((daneben - soll).abs() < 0.15, "{f} Hz: {daneben:.3} dB statt {soll}");
    }
    // voll geregelt: die Glocke mit −12 dB (Referenz `n_form_voll`)
    for (f, soll) in [(501.0, -5.711), (1995.0, -5.708)] {
        let (mitte, daneben) = neben(&b, 1000.0, -20.0, f);
        assert!((mitte + 12.0).abs() < 0.02 && (daneben - soll).abs() < 0.05, "{f} Hz: {mitte:.3} / {daneben:.3}");
    }
    // Gain +6 dB, halb geregelt: in der Mitte 0 dB, daneben nicht flach (Referenz
    // `n_form_gain_6_halb`: −0,99 dB bei 501 Hz)
    let (mitte, daneben) = neben(&dyn_band(EqTyp::Glocke, 1000.0, 1.0, 6.0, -12.0, -40.0), 1000.0, -34.0, 501.0);
    assert!(mitte.abs() < 0.05 && (daneben + 0.987).abs() < 0.1, "{mitte:.3} / {daneben:.3}");
}

#[test]
fn detektor_hoert_wie_am_vorbild() {
    // Referenz `d_q1_*`: Pegel, bei dem ein Ton neben der Mitte die halbe Dynamik auslöst,
    // gegenüber einem Ton in der Mitte. Hier umgekehrt: Ton um diese Dämpfung lauter als der
    // Pegel für 6 dB in der Mitte (−34 dBFS) → das Band steht bei −6 dB (Nebenton bei 1 kHz).
    let b = dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, -12.0, -40.0);
    for (f, daempfung) in [(100.0, -20.54), (300.0, -10.67), (500.0, -5.55), (2000.0, -5.54), (4000.0, -12.69)] {
        let (_, mitte) = neben(&b, f, -34.0 - daempfung, 1000.0);
        assert!((mitte + 6.0).abs() < 0.35, "Ton {f} Hz: Band bei {mitte:.2} dB statt −6");
    }
    // Shelf: Tiefpass als Detektor, auch bei steiler Flanke (Referenz `d_tief_*`: 2 kHz −12,1 dB)
    for flanke in [12, 48] {
        let mut s = dyn_band(EqTyp::TiefenRegal, 1000.0, 0.71, 0.0, -12.0, -40.0);
        s.flanke = flanke;
        let (_, plateau_tief) = neben(&s, 100.0, -20.0, 60.0);
        assert!((plateau_tief + 12.0).abs() < 0.3, "Flanke {flanke}: Plateau {plateau_tief}");
        let (_, kaum) = neben(&s, 2000.0, -40.0 + 12.1 - 6.0, 60.0);
        assert!(kaum > -1.0, "Flanke {flanke}: 2 kHz knapp unter der Schwelle regelt {kaum}");
        let (_, voll) = neben(&s, 2000.0, -40.0 + 12.1 + 16.0, 60.0);
        assert!((voll + 12.0).abs() < 0.3, "Flanke {flanke}: 2 kHz weit darüber {voll}");
    }
    // Auslöser frei 2 … 8 kHz: ein Ton bei 4 kHz regelt die Glocke bei 1 kHz, ein Ton bei
    // 1 kHz erst 11 dB später (Referenz `f_2000_8000_*`)
    let mut f = dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, -12.0, -40.0);
    f.dyn_ausloeser = DynAusloeser::Frei;
    f.ausloeser_tief = 2000.0;
    f.ausloeser_hoch = 8000.0;
    // (mitten im Bereich hört der freie Auslöser 0,5 dB lauter als das Vorbild: zwei Filter
    // zweiter Ordnung mit Güte 0,81 treffen dessen Flanken, heben dazwischen aber leicht an)
    let (_, von_4k) = neben(&f, 4000.0, -34.0, 1000.0);
    assert!((von_4k + 6.25).abs() < 0.5, "frei, Ton 4 kHz: {von_4k}");
    let (eigen, _) = neben(&f, 1000.0, -34.0, 500.0);
    assert!(eigen.abs() < 0.2, "frei, Ton 1 kHz bei −34 dBFS: {eigen}");
    let (eigen, _) = neben(&f, 1000.0, -22.7, 500.0);
    assert!((eigen + 6.0).abs() < 0.8, "frei, Ton 1 kHz bei −22,7 dBFS: {eigen}");
}

/// Verlauf des Versatzes nach einem Pegelsprung: Zeit in ms, bis `anteil` des Wegs von
/// `start` nach `ziel` zurückgelegt ist.
fn zeit_bis(g: &Arc<Geteilt>, inst: &mut Instanz, s: &mut messung::Sinus, pegel: f64, start: f64, ziel: f64, anteil: f64, fs: f64) -> f64 {
    s.amplitude = 10f64.powf(pegel / 20.0);
    let marke = start + (ziel - start) * anteil;
    for takt in 0..400_000 {
        let mut l = [0.0f32; 4];
        s.fuellen(&mut l);
        let mut r = l;
        inst.prozess(&mut l, &mut r, None);
        let v = versatz(g, 0);
        if (ziel < start && v <= marke) || (ziel > start && v >= marke) {
            return (takt + 1) as f64 * 4.0 / fs * 1000.0;
        }
    }
    f64::INFINITY
}

#[test]
fn attack_und_release_wie_am_vorbild_gemessen() {
    let fs = 48_000.0;
    // Referenz `z1_attack_*`, `z2_release_*`: 63 % des Wegs beim Attack; beim Release die Zeit
    // bis zur Hälfte (aus dem Verlauf: 50 % → 0,24 s, 0 % → 0,09 s, 100 % → 0,64 s)
    for (attack, release, t63, halb) in [(0.5, 0.5, 3.33, 240.0), (0.0, 0.0, 1.01, 91.0), (1.0, 1.0, 38.23, 640.0), (0.75, 0.25, 12.78, 120.0)] {
        let mut b = dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, -12.0, -40.0);
        b.dyn_attack = attack;
        b.dyn_release = release;
        let (g, mut inst) = instanz(&eq(&[b]), fs);
        let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
        ton(&mut inst, &mut s, -60.0, 0.3, fs);
        let t = zeit_bis(&g, &mut inst, &mut s, -10.0, 0.0, -12.0, 0.632, fs);
        assert!((t / t63 - 1.0).abs() < 0.25 || (t - t63).abs() < 0.5, "Attack {attack}: 63 % nach {t:.2} ms statt {t63} ms");
        ton(&mut inst, &mut s, -10.0, 2.0, fs);
        assert!((versatz(&g, 0) + 12.0).abs() < 0.02);
        let t = zeit_bis(&g, &mut inst, &mut s, -60.0, -12.0, 0.0, 0.5, fs);
        assert!((t / halb - 1.0).abs() < 0.15, "Release {release}: Hälfte nach {t:.0} ms statt {halb} ms");
    }
    // Sprunghöhe ändert die Zeit des Attack nicht (Referenz `z3_hoehe_m34_50`: 3,99 ms)
    let (g, mut inst) = instanz(&eq(&[dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, -12.0, -40.0)]), fs);
    let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
    ton(&mut inst, &mut s, -60.0, 0.3, fs);
    let t = zeit_bis(&g, &mut inst, &mut s, -34.0, 0.0, -5.99, 0.632, fs);
    assert!((t - 3.99).abs() < 1.0, "6 dB über der Schwelle: {t:.2} ms");
}

#[test]
fn automatische_schwelle_wie_am_vorbild_gemessen() {
    let fs = 48_000.0;
    let mut b = dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, -12.0, 0.0);
    b.schwelle_auto = true;
    // aus der Stille (Referenz `a_aus_stille_*`): −60 dBFS nichts, −50 dBFS −2,51 dB, ab −40 dBFS alles
    for (pegel, soll) in [(-60.0, 0.0), (-50.0, -2.51), (-40.0, -11.99), (-20.0, -11.99)] {
        let (g, mut inst) = instanz(&eq(&[b.clone()]), fs);
        let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
        let (ein, aus) = ton(&mut inst, &mut s, pegel, 3.0, fs);
        let gemessen = gain_db(&ein, &aus, 1000.0, fs);
        assert!((gemessen - soll).abs() < 0.15, "aus der Stille mit {pegel} dBFS: {gemessen:.2} statt {soll}");
        assert!((versatz(&g, 0) - soll).abs() < 0.15);
    }
    // Referenz `a_folge_dyn_m12`: gleichbleibend voll; 10 dB leiser lässt das Band nach
    // (−3,7 dB nach 1 s) und kommt in gut 8 s zurück (−6,3 dB nach 3 s, −8,8 dB nach 5 s)
    let (g, mut inst) = instanz(&eq(&[b.clone()]), fs);
    let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
    ton(&mut inst, &mut s, -20.0, 5.0, fs);
    assert!((versatz(&g, 0) + 12.0).abs() < 0.05);
    let mut zeit = 0.0;
    for (bis, soll) in [(1.0, -3.69), (3.0, -6.31), (5.0, -8.79), (9.9, -11.99)] {
        ton(&mut inst, &mut s, -30.0, bis - zeit, fs);
        zeit = bis;
        assert!((versatz(&g, 0) - soll).abs() < 0.9, "10 dB leiser, nach {bis} s: {:.2} statt {soll}", versatz(&g, 0));
    }
    // wieder lauter: sofort wieder voll
    ton(&mut inst, &mut s, -20.0, 0.5, fs);
    assert!((versatz(&g, 0) + 12.0).abs() < 0.05);
}

#[test]
fn kanalwege_sidechain_und_arten() {
    let fs = 48_000.0;
    // Seite-Band: reine Mitte löst nichts aus
    let mut s = dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, -9.0, -40.0);
    s.kanal = EqKanal::Seite;
    let (g, mut inst) = instanz(&eq(&[s.clone()]), fs);
    ton(&mut inst, &mut messung::Sinus::neu(1000.0, fs, 0.0), -10.0, 0.5, fs);
    assert_eq!(versatz(&g, 0), 0.0);
    // nur links: die Seite ist halb so laut, das Band senkt sie ab, die Mitte bleibt
    let (_g, mut inst) = instanz(&eq(&[s]), fs);
    let ein = messung::sinus(1000.0, fs, 0.5, 48_000);
    let (mut l, mut r) = (ein.clone(), vec![0.0f32; 48_000]);
    durchlauf(&mut inst, &mut l, &mut r, None, 64);
    let k = 10f64.powf(-9.0 / 20.0);
    let (pl, pr) = (messung::uebertragung(&ein[24_000..], &l[24_000..], 1000.0, fs).betrag(), messung::uebertragung(&ein[24_000..], &r[24_000..], 1000.0, fs).betrag());
    assert!((pl - 0.5 * (1.0 + k)).abs() < 0.003 && (pr - 0.5 * (1.0 - k)).abs() < 0.003, "{pl} / {pr}");
    // Sidechain steuert, das eigene Signal nicht
    let mut b = dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, -9.0, -40.0);
    b.dyn_quelle = DynQuelle::Sidechain;
    let messen = |sc_pegel: Option<f64>, eigen_pegel: f64| -> f64 {
        let (_g, mut inst) = instanz(&eq(&[b.clone()]), fs);
        let ein = messung::sinus(1000.0, fs, 10f64.powf(eigen_pegel / 20.0), 48_000);
        let sc = sc_pegel.map(|p| messung::sinus(1000.0, fs, 10f64.powf(p / 20.0), 48_000));
        let (mut l, mut r) = (ein.clone(), ein.clone());
        durchlauf(&mut inst, &mut l, &mut r, sc.as_ref().map(|x| (&x[..], &x[..])), 64);
        gain_db(&ein, &l, 1000.0, fs)
    };
    assert!((messen(Some(-10.0), -60.0) + 9.0).abs() < 0.05, "laute Sidechain");
    assert!(messen(Some(-70.0), -10.0).abs() < 0.05, "leise Sidechain, lautes eigenes Signal");
    assert!((messen(None, -10.0) + 9.0).abs() < 0.05, "ohne Sidechain hört das Band auf das eigene Signal");
    // Arten ohne Dynamik bleiben statisch; Dynamik 0 kostet nichts
    let (g, mut inst) = instanz(&eq(&[dyn_band(EqTyp::Hochpass, 1000.0, 1.0, 0.0, -6.0, -40.0)]), fs);
    ton(&mut inst, &mut messung::Sinus::neu(1000.0, fs, 0.0), -6.0, 0.3, fs);
    assert_eq!(versatz(&g, 0), 0.0);
    // Höhen-Shelf: Plateau folgt der Kennlinie (Ton im Plateau, 20 dB über der Schwelle)
    let (_g, mut inst) = instanz(&eq(&[dyn_band(EqTyp::HoehenRegal, 1000.0, 0.71, 0.0, -9.0, -40.0)]), fs);
    let (ein, aus) = ton(&mut inst, &mut messung::Sinus::neu(12_000.0, fs, 0.0), -20.0, 1.0, fs);
    assert!((gain_db(&ein, &aus, 12_000.0, fs) + 9.0).abs() < 0.15, "{}", gain_db(&ein, &aus, 12_000.0, fs));
}

#[test]
fn regelung_ist_sauber() {
    // Dauerton mitten in der Kennlinie: THD+N des Ausgangs. Das Vorbild liegt bei 50 % bei
    // −69 dB (1 kHz) und −73 dB (100 Hz), bei 0 % bei −69 dB und −42 dB (Referenz `h_band_*`).
    let fs = 48_000.0;
    for (freq, zeiten) in [(1000.0, 0.5), (1000.0, 0.0), (100.0, 0.5), (100.0, 0.0), (5000.0, 0.5)] {
        let mut b = dyn_band(EqTyp::Glocke, freq, 1.0, 0.0, -12.0, -40.0);
        b.dyn_attack = zeiten;
        b.dyn_release = zeiten;
        let (_g, mut inst) = instanz(&eq(&[b]), fs);
        let mut s = messung::Sinus::neu(freq, fs, 0.0);
        ton(&mut inst, &mut s, -34.0, 1.5, fs);
        let (_, aus) = ton(&mut inst, &mut s, -34.0, 1.0, fs);
        let thd = messung::db(messung::thd_n(&aus, freq, fs));
        eprintln!("Modus Band, {freq} Hz, Attack/Release {:.0} %: THD+N {thd:.1} dB", zeiten * 100.0);
        assert!(thd < -100.0, "{freq} Hz, Zeiten {zeiten}: THD+N {thd:.1} dB");
    }
}

#[test]
fn klassisch_bleibt_wie_es_war_und_band_ist_anders() {
    // Ein Band aus einem alten Projekt (kein `dyn_modus`) rechnet klassisch: Die Kennlinie des
    // eigenen Entwurfs (halbe Dynamik 6 dB über der Schwelle), nicht die des Vorbilds (dort
    // schon fast die ganze).
    let fs = 48_000.0;
    // (dass ein Band ohne das Feld so geladen wird, prüft osynth-modell)
    assert_eq!(DynModus::default(), DynModus::Klassisch);
    let alt = EqBand { dyn_modus: DynModus::default(), dynamik_db: -6.0, schwelle_db: -40.0, schwelle_auto: false, ..band(EqTyp::Glocke, 1000.0, 0.0, 0.7071, 12) };
    let neu = EqBand { dyn_modus: DynModus::Band, ..alt.clone() };
    let messen = |b: &EqBand| {
        let (_g, mut inst) = instanz(&eq(&[b.clone()]), fs);
        let (ein, aus) = ton(&mut inst, &mut messung::Sinus::neu(1000.0, fs, 0.0), -34.0, 1.0, fs);
        gain_db(&ein, &aus, 1000.0, fs)
    };
    assert!((messen(&alt) + 3.0).abs() < 0.1, "klassisch: {}", messen(&alt));
    assert!((messen(&neu) + 5.99).abs() < 0.1, "Band: {}", messen(&neu));
    // die Zeiten in Prozent wirken klassisch nicht
    let mut verstellt = alt.clone();
    verstellt.dyn_attack = 1.0;
    verstellt.dyn_release = 0.0;
    assert_eq!(messen(&verstellt), messen(&alt));
}

#[test]
fn umbau_am_regelnden_band_behaelt_den_versatz() {
    // Voll angesprochene Glocke (−12 dB): Art, Flanke oder Kanal wechseln. Die Dynamik blendet
    // kurz aus und wieder ein (zusammen 10 ms); die Regelung beginnt dabei nicht von vorn.
    let fs = 48_000.0;
    let d = dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, -12.0, -40.0);
    for (name, nachher) in [("Kanal Stereo → Mitte", EqBand { kanal: EqKanal::Mitte, ..d.clone() }), ("Art Glocke → Tiefen-Shelf", EqBand { typ: EqTyp::TiefenRegal, ..d.clone() })] {
        let (g, mut inst) = instanz(&eq(&[d.clone()]), fs);
        let mut s = messung::Sinus::neu(500.0, fs, 0.0);
        // 500 Hz, 30 dB über der Schwelle: Glocke und Shelf hören ihn laut genug
        ton(&mut inst, &mut s, -4.0, 1.0, fs);
        assert!((versatz(&g, 0) + 12.0).abs() < 0.05, "{name}: vorher {}", versatz(&g, 0));
        g.abgleichen(&osynth_modell::EigenGeraet::KanalEq(eq(&[nachher])));
        // 2 ms später ist die Dynamik am Ausblenden, nach 30 ms steht sie wieder voll
        ton(&mut inst, &mut s, -4.0, 0.003, fs);
        let mitten = versatz(&g, 0);
        ton(&mut inst, &mut s, -4.0, 0.030, fs);
        assert!(mitten > -12.0 && mitten < 0.0, "{name}: beim Umbau {mitten}");
        assert!((versatz(&g, 0) + 12.0).abs() < 0.05, "{name}: 33 ms nach dem Umbau {} dB statt −12 (die Regelung hat neu begonnen?)", versatz(&g, 0));
    }
}

#[test]
fn dynamik_in_den_drei_phasenmodi() {
    // Modus „Band“ in „Ohne Latenz“, „Natürliche Phase“ und „Lineare Phase“ (Q1): dieselbe
    // Kennlinie in der Bandmitte, die Latenz des Phasenmodus, und die Regelung folgt dem Pegel
    // in allen dreien ohne zusätzlichen Verzug (in linearer Phase mischt der Regler vor der
    // Faltung gegen den Durchlass, statt auf einen neuen Kern zu warten).
    use osynth_modell::EqPhasenmodus;
    let fs = 48_000.0;
    for (modus, latenz) in [(EqPhasenmodus::OhneLatenz, 0usize), (EqPhasenmodus::Natuerlich, 320), (EqPhasenmodus::Linear, 5120)] {
        for (gain, ueber, soll) in [(0.0, 6.0, -5.991), (0.0, 30.0, -12.0), (6.0, 6.0, 0.009), (6.0, 30.0, -6.0)] {
            let mut e = eq(&[dyn_band(EqTyp::Glocke, 1000.0, 1.0, gain, -12.0, -40.0)]);
            e.phasenmodus = modus;
            let (g, mut inst) = instanz(&e, fs);
            assert_eq!(inst.latenz(), latenz, "{modus:?}");
            let n = 2 * fs as usize;
            let ein = messung::sinus(1000.0, fs, 10f64.powf((-40.0 + ueber) / 20.0), n);
            let (mut l, mut r) = (ein.clone(), ein.clone());
            durchlauf(&mut inst, &mut l, &mut r, None, 64);
            // der Ton hat ganze Perioden je 48 Samples: die Verstärkung in der zweiten Hälfte
            let gemessen = messung::uebertragung(&ein[n / 2..n - latenz], &l[n / 2 + latenz..], 1000.0, fs).db();
            assert!((gemessen - soll).abs() < 0.15, "{modus:?}, Gain {gain}, {ueber} dB über der Schwelle: {gemessen:.3} statt {soll}");
            assert!((versatz(&g, 0) - (soll - gain)).abs() < 0.1, "{modus:?}: Anzeige {}", versatz(&g, 0));
        }
        // Zeit der Regelung: 63 % des Versatzes nach 3,3 ms, in jedem Modus (die Anzeige zeigt
        // den Versatz ohne die Latenz des Ausgangs)
        let mut e = eq(&[dyn_band(EqTyp::Glocke, 1000.0, 1.0, 0.0, -12.0, -40.0)]);
        e.phasenmodus = modus;
        let (g, mut inst) = instanz(&e, fs);
        let mut s = messung::Sinus::neu(1000.0, fs, 0.0);
        ton(&mut inst, &mut s, -60.0, 0.3, fs);
        let t = zeit_bis(&g, &mut inst, &mut s, -10.0, 0.0, -12.0, 0.632, fs);
        assert!((t - 3.33).abs() < 0.8, "{modus:?}: Attack {t:.2} ms");
    }
}
