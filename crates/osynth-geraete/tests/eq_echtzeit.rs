//! Echtzeit-Nachweis: Der Kanal-EQ reserviert im Audio-Weg keinen Speicher, auch nicht mit
//! 24 Bändern, laufenden Parameterfahrten, Umbauten (altes und neues Filter überblenden, ge-17;
//! das zweite Filter je Band ist vorab angelegt) und dynamischen Bändern. Jede Reservierung
//! innerhalb von `assert_no_alloc` bricht den Test ab.
mod eq_hilfe;
use assert_no_alloc::assert_no_alloc;
use eq_hilfe::*;
use osynth_geraete::bausteine::denormal::Schutz;
use osynth_modell::{DynQuelle, EQ_BAENDER, EQ_FLANKEN, EigenArt, EigenGeraet, EqKanal, EqTyp, eq_param, param_bereich};

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn eq_reserviert_im_audio_weg_nichts() {
    let fs = 48_000.0;
    // 24 Bänder aller Arten, Flanken und Kanalwege, ein Drittel dynamisch
    let mut baender = Vec::new();
    for i in 0..EQ_BAENDER {
        let mut b = band(EqTyp::ALLE[i % 8], 30.0 * 1.33f64.powi(i as i32), if i % 2 == 0 { 6.0 } else { -4.0 }, 0.5 + 0.3 * i as f64, EQ_FLANKEN[i % 8]);
        b.kanal = EqKanal::ALLE[i % 5];
        if i % 3 == 0 {
            b.dynamik_db = if i % 2 == 0 { -6.0 } else { 5.0 };
            b.schwelle_auto = i % 6 == 0;
            b.schwelle_db = -40.0;
            b.dyn_quelle = if i % 4 == 0 { DynQuelle::Sidechain } else { DynQuelle::Eigen };
        }
        baender.push(b);
    }
    let mut e = eq(&baender);
    let (g, mut inst) = instanz(&e, fs);
    let ein_l = rauschen(BLOCK, 0.3, 11);
    let ein_r = rauschen(BLOCK, 0.3, 12);
    let sc = rauschen(BLOCK, 0.5, 13);
    let mut l = vec![0.0f32; BLOCK];
    let mut r = vec![0.0f32; BLOCK];
    let gain_bereich = param_bereich(EigenArt::KanalEq, eq_param::band(0, eq_param::GAIN)).unwrap();
    let freq_bereich = param_bereich(EigenArt::KanalEq, eq_param::band(0, eq_param::FREQUENZ)).unwrap();
    let mut abschnitte_max = 0;
    for nr in 0..4000usize {
        // Steuerung (darf reservieren): Einstellungen ändern, Bänder umbauen, löschen, anlegen
        if nr % 3 == 0 {
            let i = (nr / 3) % EQ_BAENDER;
            let b = &mut e.baender[i];
            b.gain_db = 12.0 * ((nr as f64) * 0.013).sin();
            b.frequenz = 40.0 * 400f64.powf(0.5 + 0.5 * ((nr as f64) * 0.007 + i as f64).sin());
            b.q = 0.3 + 3.0 * (0.5 + 0.5 * ((nr as f64) * 0.011).cos());
            if nr % 90 == 0 {
                b.typ = EqTyp::ALLE[(nr / 90) % 8];
                b.flanke = EQ_FLANKEN[(nr / 90) % 8];
                b.kanal = EqKanal::ALLE[(nr / 90) % 5];
            }
            if nr % 150 == 0 {
                b.an = !b.an;
            }
            // ge-17: Umbauten dicht hintereinander, auch mitten in einer laufenden Überblendung
            // (10 ms; die Blöcke hier sind 1 bis 512 Samples lang) und an dynamischen Bändern
            if (1200..1800).contains(&nr) {
                let k = nr / 3;
                for j in [0, 3, 6, 7] {
                    let b = &mut e.baender[j];
                    b.typ = EqTyp::ALLE[(k + j) % 8];
                    b.flanke = EQ_FLANKEN[(k / 2 + j) % 8];
                    b.kanal = EqKanal::ALLE[(k / 3 + j) % 5];
                    b.an = true;
                }
            }
            e.ausgang_db = 3.0 * ((nr as f64) * 0.002).sin();
            e.skalierung = 1.0 + 0.5 * ((nr as f64) * 0.003).sin();
            let mut geraet = EigenGeraet::KanalEq(e.clone());
            if nr % 600 == 300 {
                geraet.setzen(eq_param::band(5, eq_param::BENUTZT), 0.0);
            } else if nr % 600 == 0 {
                geraet.setzen(eq_param::band(5, eq_param::BENUTZT), 1.0);
            }
            g.abgleichen(&geraet);
        }
        let n = [BLOCK, 64, 1, 333, 128][nr % 5];
        l[..n].copy_from_slice(&ein_l[..n]);
        r[..n].copy_from_slice(&ein_r[..n]);
        // Audio-Thread
        assert_no_alloc(|| {
            let _schutz = Schutz::an();
            // Automation, zeitgenau über normierte Werte
            let platz = (nr % EQ_BAENDER) as u8;
            inst.parameter_normiert(eq_param::band(platz, eq_param::GAIN), gain_bereich.normiert(8.0 * ((nr as f64) * 0.05).sin()));
            inst.parameter_normiert(eq_param::band(platz, eq_param::FREQUENZ), freq_bereich.normiert(100.0 + 50.0 * (nr % 97) as f64));
            let seite = (nr % 7 != 0).then(|| [&sc[..n], &sc[..n]]);
            inst.prozess(&mut l[..n], &mut r[..n], seite);
        });
        assert!(l[..n].iter().chain(&r[..n]).all(|v| v.is_finite() && v.abs() < 1.0e6), "Block {nr}: Ausgang entgleist");
        abschnitte_max = abschnitte_max.max(n);
    }
    assert!(abschnitte_max > 0);
    // Zustand löschen gehört auch zum Audio-Weg (Sprung im Transport)
    assert_no_alloc(|| inst.zuruecksetzen());
}
