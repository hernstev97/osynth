//! Klangqualität des Kanal-EQ in Zahlen: THD+N, Rauschen, Stille, extreme Einstellungen.
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_geraete::messung;
use osynth_modell::{EQ_BAENDER, EqEinstellung, EqTyp};

fn typisch() -> EqEinstellung {
    eq(&[
        band(EqTyp::Hochpass, 40.0, 0.0, 0.71, 24),
        band(EqTyp::TiefenRegal, 120.0, 3.0, 0.71, 12),
        band(EqTyp::Glocke, 250.0, -4.0, 1.4, 12),
        band(EqTyp::Glocke, 800.0, 2.5, 1.0, 12),
        band(EqTyp::Glocke, 2400.0, -3.0, 2.0, 12),
        band(EqTyp::Glocke, 5000.0, 4.0, 1.0, 12),
        band(EqTyp::HoehenRegal, 9000.0, 5.0, 0.71, 12),
        band(EqTyp::Tiefpass, 18_000.0, 0.0, 0.71, 12),
    ])
}

/// THD+N in dB eines eingeschwungenen Sinus hinter dem EQ.
fn thd(e: &EqEinstellung, fs: f64, freq: f64, pegel_db: f64) -> f64 {
    let (_g, mut inst) = instanz(e, fs);
    let n = (2.0 * fs) as usize;
    let mut l = messung::sinus(freq, fs, 10f64.powf(pegel_db / 20.0), n);
    let mut r = l.clone();
    durchlauf(&mut inst, &mut l, &mut r, None, 256);
    messung::db(messung::thd_n(&l[n / 2..], freq, fs))
}

#[test]
fn thd_n_liegt_an_der_grenze_der_schnittstelle() {
    // Der EQ rechnet in f64; was bleibt, ist das Rundungsrauschen der f32-Schnittstelle (rund −150 dB).
    for fs in [44_100.0, 96_000.0] {
        for freq in [1000.0, 50.0] {
            for pegel in [-1.0, -60.0] {
                let t = thd(&typisch(), fs, freq, pegel);
                assert!(t < -138.0, "typisch, {fs} Hz, Ton {freq} Hz bei {pegel} dBFS: THD+N {t:.1} dB");
            }
        }
    }
    // kritischer Fall für Rundungsrauschen: tiefe Frequenz, hohe Güte, hohe Abtastrate
    for (fs, f0, q) in [(96_000.0, 30.0, 10.0), (192_000.0, 20.0, 30.0), (96_000.0, 50.0, 40.0)] {
        let e = eq(&[band(EqTyp::Glocke, f0, 12.0, q, 12), band(EqTyp::Glocke, f0 * 1.5, -9.0, q, 12)]);
        for pegel in [-13.0, -60.0] {
            let (_g, mut inst) = instanz(&e, fs);
            // lang genug zum Einschwingen: Die Pole der Anhebung haben die Güte 2·Q
            let n = (30.0 * fs) as usize;
            let mut l = messung::sinus(f0, fs, 10f64.powf(pegel / 20.0), n);
            let mut r = l.clone();
            durchlauf(&mut inst, &mut l, &mut r, None, 512);
            let t = messung::db(messung::thd_n(&l[n - (4.0 * fs) as usize..], f0, fs));
            assert!(t < -140.0, "Glocke {f0} Hz Q {q} bei {fs}: THD+N {t:.1} dB bei {pegel} dBFS");
        }
    }
}

#[test]
fn stille_bleibt_stille_und_klingt_auf_null_aus() {
    let fs = 48_000.0;
    let mut e = typisch();
    e.baender.push(osynth_modell::EqBand { platz: 8, dynamik_db: -6.0, ..band(EqTyp::Glocke, 3000.0, 2.0, 1.0, 12) });
    // Stille hinein: Stille heraus, Bit für Bit (kein Rauschen, kein Gleichanteil)
    let (_g, mut inst) = instanz(&e, fs);
    let (mut l, mut r) = (vec![0.0f32; 48_000], vec![0.0f32; 48_000]);
    durchlauf(&mut inst, &mut l, &mut r, None, 256);
    assert!(l.iter().chain(&r).all(|v| v.to_bits() == 0));
    // Signal, dann Stille, mit Denormal-Schutz wie im Audio-Thread: Der Ausgang wird genau 0
    let _schutz = Schutz::an();
    let (mut l, mut r) = (rauschen(48_000, 0.5, 3), rauschen(48_000, 0.5, 4));
    durchlauf(&mut inst, &mut l, &mut r, None, 256);
    let mut null_seit = None;
    for block in 0..2000 {
        let (mut l, mut r) = ([0.0f32; 480], [0.0f32; 480]);
        inst.prozess(&mut l, &mut r, None);
        let still = l.iter().chain(&r).all(|v| *v == 0.0);
        match (still, null_seit) {
            (true, None) => null_seit = Some(block),
            (false, Some(_)) => panic!("nach Stille wieder Signal in Block {block}"),
            _ => {}
        }
    }
    // der Hochpass bei 40 Hz klingt am längsten aus; nach wenigen Sekunden ist alles 0
    let s = null_seit.expect("Ausgang wird nicht 0") as f64 * 0.01;
    assert!(s < 8.0, "Ausgang erst nach {s} s genau 0");
}

#[test]
fn auch_ohne_denormal_schutz_klingt_der_eq_auf_null_aus() {
    // Die Filter löschen Zustände unter −600 dBFS selbst: kein Rechnen mit denormalen Zahlen,
    // auch wenn der Aufrufer FTZ/DAZ nicht gesetzt hat, und kein denormaler Wert am Ausgang.
    assert!(!Schutz::aktiv());
    let (_g, mut inst) = instanz(&typisch(), 48_000.0);
    let (mut l, mut r) = (rauschen(48_000, 0.5, 3), rauschen(48_000, 0.5, 4));
    durchlauf(&mut inst, &mut l, &mut r, None, 256);
    let mut null_seit = None;
    for block in 0..1500 {
        let (mut l, mut r) = ([0.0f32; 480], [0.0f32; 480]);
        inst.prozess(&mut l, &mut r, None);
        assert!(l.iter().chain(&r).all(|v| !v.is_subnormal()), "denormaler Wert am Ausgang in Block {block}");
        if l.iter().chain(&r).all(|v| *v == 0.0) {
            null_seit.get_or_insert(block);
        } else {
            assert!(null_seit.is_none(), "nach Stille wieder Signal in Block {block}");
        }
    }
    assert!(null_seit.is_some_and(|b| b < 800), "Ausgang wird nicht 0: {null_seit:?}");
}

#[test]
fn extreme_einstellungen_bleiben_endlich() {
    let fs = 44_100.0;
    // alle 24 Bänder mit ±30 dB und doppelter Skalierung, Frequenzen bis 30 kHz (über Nyquist)
    let baender: Vec<_> = (0..EQ_BAENDER)
        .map(|i| band(EqTyp::ALLE[i % 8], 10.0 * 3000f64.powf(i as f64 / 23.0), if i % 2 == 0 { 30.0 } else { -30.0 }, [0.025, 40.0, 1.0][i % 3], [6, 96, 12][i % 3]))
        .collect();
    let mut e = eq(&baender);
    e.skalierung = 2.0;
    e.ausgang_db = 36.0;
    let (_g, mut inst) = instanz(&e, fs);
    let (mut l, mut r) = (rauschen(44_100, 1.0, 5), rauschen(44_100, 1.0, 6));
    durchlauf(&mut inst, &mut l, &mut r, None, 512);
    assert!(l.iter().chain(&r).all(|v| v.is_finite()), "Ausgang nicht endlich");
}
