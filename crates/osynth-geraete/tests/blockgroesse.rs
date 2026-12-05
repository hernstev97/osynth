//! Wiedergabe und Export rechnen mit verschiedenen Blockgrößen (Puffer des Audio-Geräts gegen
//! den Block des Exports). Damit beides gleich klingt, darf das Ergebnis eines Geräts nicht
//! davon abhängen, in welchen Stücken es sein Signal bekommt.
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::*;

const SR: f64 = 48_000.0;

/// Musikähnliches Testsignal: zwei Töne mit Schwebung und Pulse, Stereo leicht verschieden.
fn signal(n: usize) -> (Vec<f32>, Vec<f32>) {
    let w = std::f64::consts::TAU / SR;
    let l: Vec<f32> = (0..n)
        .map(|i| {
            let t = i as f64;
            let puls = (-((i % 9600) as f64) / 900.0).exp();
            ((w * 110.0 * t).sin() * 0.5 * puls + (w * 2400.0 * t).sin() * 0.2 * (0.5 + 0.5 * (w * 3.0 * t).sin())) as f32
        })
        .collect();
    let r = l.iter().enumerate().map(|(i, x)| x * 0.8 + ((w * 700.0 * i as f64).sin() * 0.05) as f32).collect();
    (l, r)
}

fn rechnen(g: &EigenGeraet, n: usize, block: usize, sidechain: bool) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = signal(n);
    let (sl, sr) = signal(n);
    let sl: Vec<f32> = sl.iter().rev().copied().collect();
    let sr: Vec<f32> = sr.iter().rev().copied().collect();
    let mut inst = Instanz::neu(Geteilt::neu(g), SR, 4096);
    let mut a = 0;
    while a < n {
        let b = (a + block).min(n);
        let sc = sidechain.then(|| [&sl[a..b], &sr[a..b]]);
        inst.prozess(&mut l[a..b], &mut r[a..b], sc);
        a = b;
    }
    (l, r)
}

fn abweichung(g: &EigenGeraet, n: usize, bloecke: &[usize], sidechain: bool) -> f32 {
    let (l0, r0) = rechnen(g, n, 1024, sidechain);
    let mut max = 0f32;
    for &block in bloecke {
        let (l, r) = rechnen(g, n, block, sidechain);
        for i in 0..l0.len() {
            max = max.max((l[i] - l0[i]).abs()).max((r[i] - r0[i]).abs());
        }
    }
    assert!(l0.iter().any(|x| x.abs() > 0.01), "das Gerät liefert Stille");
    max
}

#[test]
fn eq_haengt_nicht_an_der_blockgroesse() {
    let mut g = EigenArt::KanalEq.standard();
    for (platz, typ, f, gain) in [(0u8, EqTyp::Hochpass, 60.0, 0.0), (1, EqTyp::Glocke, 110.0, 6.0), (2, EqTyp::Glocke, 2400.0, -3.0), (3, EqTyp::HoehenRegal, 9000.0, 4.0)] {
        assert!(g.setzen(eq_param::band(platz, eq_param::TYP), typ as u8 as f64));
        assert!(g.setzen(eq_param::band(platz, eq_param::FREQUENZ), f) && g.setzen(eq_param::band(platz, eq_param::GAIN), gain));
    }
    // zwei dynamische Bänder: eines hört auf das eigene Signal, eines auf die Sidechain
    assert!(g.setzen(eq_param::band(1, eq_param::DYNAMIK), -9.0) && g.setzen(eq_param::band(1, eq_param::SCHWELLE_AUTO), 0.0) && g.setzen(eq_param::band(1, eq_param::SCHWELLE), -30.0));
    assert!(g.setzen(eq_param::band(2, eq_param::DYNAMIK), 6.0) && g.setzen(eq_param::band(2, eq_param::DYN_QUELLE), 1.0));
    for sc in [false, true] {
        let d = abweichung(&g, 96_000, &[1, 7, 64, 256, 480, 4096], sc);
        assert!(d < 1e-6, "EQ (Sidechain {sc}): Abweichung zwischen Blockgrößen {d}");
    }
}

#[test]
fn kompressor_haengt_nicht_an_der_blockgroesse() {
    for typ in KompTyp::ALLE {
        let mut g = EigenArt::Kompressor.standard();
        assert!(g.setzen(komp_param::TYP, typ as u8 as f64) && g.setzen(komp_param::SCHWELLE, -30.0) && g.setzen(komp_param::RATIO, 4.0));
        assert!(g.setzen(komp_param::MAKEUP, 6.0) && g.setzen(komp_param::LIMITER, 1.0) && g.setzen(komp_param::LIMITER_SCHWELLE, -3.0));
        assert!(g.setzen(komp_param::VERZERRUNG, 1.0) && g.setzen(komp_param::MIX, 0.7) && g.setzen(komp_param::SC_FILTER, 1.0));
        for sc in [false, true] {
            let d = abweichung(&g, 36_000, &[1, 7, 64, 480], sc);
            assert!(d < 1e-6, "{typ:?} (Sidechain {sc}): Abweichung zwischen Blockgrößen {d}");
        }
    }
}

/// Signal wie [`signal`], aber so laut, dass der Clipper etwas zu tun hat.
fn rechnen_laut(g: &EigenGeraet, n: usize, block: usize) -> (Vec<f32>, Vec<f32>) {
    let (l, r) = signal(n);
    let (mut l, mut r): (Vec<f32>, Vec<f32>) = (l.iter().map(|x| x * 3.0).collect(), r.iter().map(|x| x * 3.0).collect());
    let mut inst = Instanz::neu(Geteilt::neu(g), SR, 4096);
    let mut a = 0;
    while a < n {
        let b = (a + block).min(n);
        inst.prozess(&mut l[a..b], &mut r[a..b], None);
        a = b;
    }
    (l, r)
}

#[test]
fn clipper_haengt_nicht_an_der_blockgroesse() {
    for u in [ClipUeberabtastung::Aus, ClipUeberabtastung::X2, ClipUeberabtastung::X4, ClipUeberabtastung::X16] {
        for weichheit in [0.0, 0.6] {
            let g = EigenGeraet::Clipper(ClipEinstellung { ueberabtastung: u, weichheit, eingang_db: 3.0, decke_db: -1.0, ..Default::default() });
            let n = 12_000;
            let (l0, r0) = rechnen_laut(&g, n, 1024);
            assert!(l0.iter().any(|x| x.abs() > 0.5));
            for block in [1, 7, 64, 480, 4096] {
                let (l, r) = rechnen_laut(&g, n, block);
                // bitgleich: Der Clipper rechnet Sample für Sample
                assert!(l == l0 && r == r0, "{u:?}, Weichheit {weichheit}: Blockgröße {block} weicht ab");
            }
        }
    }
}

#[test]
fn transient_shaper_haengt_nicht_an_der_blockgroesse() {
    let g = EigenGeraet::Transient(TransientEinstellung { attack: 0.8, sustain: -0.6, ausgang_db: -2.0, mix: 0.9 });
    let d = abweichung(&g, 48_000, &[1, 7, 64, 256, 480, 4096], false);
    assert_eq!(d, 0.0, "Transient-Shaper: Abweichung zwischen Blockgrößen {d}");
}

#[test]
fn dreiband_kompressor_haengt_nicht_an_der_blockgroesse() {
    let mut e = AufAbEinstellung { tiefe: 1.0, zeit: 0.3, eingang_db: 3.0, ..Default::default() };
    e.mitten = AufAbBand { auf: 0.5, ab: 0.8, pegel_db: -2.0 };
    let d = abweichung(&EigenGeraet::AufAb(e), 48_000, &[1, 7, 64, 256, 480, 4096], false);
    assert_eq!(d, 0.0, "Dreiband-Kompressor: Abweichung zwischen Blockgrößen {d}");
}

#[test]
fn reverb_haengt_nicht_an_der_blockgroesse() {
    for modus in ReverbModus::ALLE {
        let g = EigenGeraet::Reverb(Box::new(ReverbEinstellung {
            modus,
            decay_s: 1.8,
            ducking: 0.5,
            mix: 0.65,
            ..Default::default()
        }));
        for sc in [false, true] {
            let d = abweichung(&g, 24_000, &[1, 7, 64, 256, 480, 4096], sc);
            assert!(d < 1e-6, "Reverb {modus:?} (Sidechain {sc}): Abweichung zwischen Blockgrößen {d}");
        }
    }
}

#[test]
fn delay_haengt_nicht_an_der_blockgroesse() {
    for charakter in DelayCharakter::ALLE {
        let g = EigenGeraet::Delay(Box::new(DelayEinstellung {
            charakter,
            stereo_modus: DelayStereoModus::PingPong,
            sync: false,
            zeit_l_ms: 95.0,
            feedback: 0.55,
            diffusion: 0.35,
            ducking: 0.5,
            mix: 0.6,
            freq_shift_hz: 35.0,
            ..Default::default()
        }));
        for sc in [false, true] {
            let d = abweichung(&g, 24_000, &[1, 7, 64, 256, 480, 4096], sc);
            assert!(d < 1e-6, "Delay {charakter:?} (Sidechain {sc}): Abweichung zwischen Blockgrößen {d}");
        }
    }
}

#[test]
fn chorus_flanger_phaser_haengen_nicht_an_der_blockgroesse() {
    for modus in ChorusModus::ALLE {
        for charakter in ChorusCharakter::ALLE {
            let g = EigenGeraet::Chorus(Box::new(ChorusEinstellung {
                modus,
                charakter,
                rate_hz: 1.1,
                tiefe: 0.72,
                verzoegerung_ms: 14.0,
                feedback: 0.45,
                mix: 0.65,
                ..Default::default()
            }));
            let d = abweichung(&g, 16_000, &[1, 7, 64, 256, 480, 4096], false);
            assert!(d < 1e-6, "Chorus {modus:?}/{charakter:?}: Abweichung {d}");
        }
    }
    for modus in FlangerModus::ALLE {
        let g = EigenGeraet::Flanger(Box::new(FlangerEinstellung {
            modus,
            rate_hz: 0.85,
            tiefe: 0.75,
            manuell_ms: 2.5,
            feedback: 0.72,
            mix: 0.5,
            ..Default::default()
        }));
        let d = abweichung(&g, 16_000, &[1, 7, 64, 256, 480, 4096], false);
        assert!(d < 1e-6, "Flanger {modus:?}: Abweichung {d}");
    }
    for modus in PhaserModus::ALLE {
        for charakter in PhaserCharakter::ALLE {
            let g = EigenGeraet::Phaser(Box::new(PhaserEinstellung {
                modus,
                charakter,
                rate_hz: 0.9,
                tiefe: 0.8,
                feedback: 0.68,
                mix: 0.55,
                ..Default::default()
            }));
            let d = abweichung(&g, 16_000, &[1, 7, 64, 256, 480, 4096], false);
            assert!(d < 1e-6, "Phaser {modus:?}/{charakter:?}: Abweichung {d}");
        }
    }
}

#[test]
fn analyse_haengt_nicht_an_der_blockgroesse() {
    for abhoeren in AnalyseAbhoeren::ALLE {
        let g = EigenGeraet::Analyse(Box::new(AnalyseEinstellung { abhoeren, ..Default::default() }));
        let d = abweichung(&g, 16_000, &[1, 7, 64, 256, 480, 4096], false);
        assert_eq!(d, 0.0, "Analyse ({abhoeren:?}): Abweichung zwischen Blockgrößen {d}");
    }
}

#[test]
fn opto2a_und_passiv_eq1a_haengen_nicht_an_der_blockgroesse() {
    for modus in Opto2aModus::ALLE {
        for stereo in Opto2aStereoModus::ALLE {
            let g = EigenGeraet::Opto2a(Box::new(Opto2aEinstellung {
                peak_reduction: 62.0,
                gain_db: 4.5,
                modus,
                r37_emphasis: 0.65,
                sc_hpf_hz: 90.0,
                stereo_modus: stereo,
                mix: 0.75,
                waerme: 0.70,
                ..Default::default()
            }));
            for sc in [false, true] {
                let d = abweichung(&g, 16_000, &[1, 7, 64, 256, 480, 4096], sc);
                assert!(d < 1e-6, "Opto-2A {modus:?}/{stereo:?} (SC {sc}): Abweichung {d}");
            }
        }
    }
    for roehre in PassivRoehreModus::ALLE {
        for kanal in PassivKanalModus::ALLE {
            let g = EigenGeraet::PassivEq1a(Box::new(PassivEq1aEinstellung {
                low_freq: PassivLowFreq::Hz60,
                low_boost: 6.0,
                low_atten: 5.0,
                high_freq: PassivHighFreq::Khz12,
                high_boost: 4.5,
                bandwidth: 0.35,
                atten_freq: PassivAttenFreq::Khz10,
                high_atten: 2.5,
                roehre,
                kanal,
                mix: 0.85,
                ..Default::default()
            }));
            let d = abweichung(&g, 16_000, &[1, 7, 64, 256, 480, 4096], false);
            assert!(d < 1e-6, "Passiv-EQ 1A {roehre:?}/{kanal:?}: Abweichung {d}");
        }
    }
}
