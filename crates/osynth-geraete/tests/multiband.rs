//! Multiband-Dynamik (OSY-61): Summe der Bänder, Latenz, Flanken, Kennlinie, Zeitverhalten,
//! Sidechain, Stereo, Solo/Stumm, Blockgrößen, Selbstheilung.
//!
//! Zahlen mit „(M)“ sind am Vorbild gemessen (`docs/messungen/messplatz/mb-multiband/referenz/`).
use osynth_geraete::messung::{self, db};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::multiband_param as mp;
use osynth_modell::*;
use std::sync::Arc;
use std::sync::atomic::Ordering;

const SR: f64 = 48_000.0;

/// Gerät mit Bändern `(von, bis)` und Einstellungen `(platz, k, wert)`.
fn geraet(modus: MbModus, baender: &[(f64, f64)], werte: &[(u8, u32, f64)]) -> EigenGeraet {
    let mut g = EigenArt::Multiband.standard();
    assert!(g.setzen(mp::MODUS, modus as u8 as f64));
    for (i, &(von, bis)) in baender.iter().enumerate() {
        assert!(g.setzen(mp::band(i as u8, mp::VON), von) && g.setzen(mp::band(i as u8, mp::BIS), bis));
    }
    for &(platz, k, w) in werte {
        assert!(g.setzen(mp::band(platz, k), w), "Parameter {k}");
    }
    g
}

fn rechnen_mit(g: &EigenGeraet, l: &mut [f32], r: &mut [f32], sc: Option<(&[f32], &[f32])>, block: usize) -> Arc<Geteilt> {
    let geteilt = Geteilt::neu(g);
    let mut inst = Instanz::neu(geteilt.clone(), SR, 4096);
    let n = l.len();
    let mut a = 0;
    while a < n {
        let b = (a + block).min(n);
        inst.prozess(&mut l[a..b], &mut r[a..b], sc.map(|(x, y)| [&x[a..b], &y[a..b]]));
        a = b;
    }
    geteilt
}

fn rechnen(g: &EigenGeraet, x: &[f32]) -> Vec<f32> {
    let (mut l, mut r) = (x.to_vec(), x.to_vec());
    rechnen_mit(g, &mut l, &mut r, None, 512);
    l
}

fn latenz(g: &EigenGeraet) -> usize {
    osynth_geraete::latenz(g, SR)
}

/// Frequenzgang in dB und Phase (Grad, ohne die Latenz) aus der Impulsantwort.
fn frequenzgang(g: &EigenGeraet, frequenzen: &[f64], laenge: usize) -> Vec<(f64, f64)> {
    let lat = latenz(g);
    // linearphasig: die Antwort beginnt vor der Latenz (symmetrisch um sie)
    let vor = match g {
        EigenGeraet::Multiband(e) if e.modus == MbModus::Linear => 3072,
        _ => 0,
    };
    let mut x = vec![0.0f32; lat + laenge];
    x[0] = 0.25;
    let y = rechnen(g, &x);
    let fg = messung::frequenzgang(&y[lat - vor..], 0.25, frequenzen, SR);
    fg.iter().zip(frequenzen).map(|(c, f)| (c.db(), (c.phase() + std::f64::consts::TAU * f * vor as f64 / SR).to_degrees().rem_euclid(360.0))).map(|(b, p)| (b, if p > 180.0 { p - 360.0 } else { p })).collect()
}

/// Eingeschwungene Verstärkung in dB für einen Sinus (Spitze `pegel_db`) bei `hz`.
fn verstaerkung(g: &EigenGeraet, hz: f64, pegel_db: f64, sekunden: f64) -> f64 {
    let n = (sekunden * SR) as usize;
    let x = messung::sinus(hz, SR, 10f64.powf(pegel_db / 20.0), n);
    let y = rechnen(g, &x);
    let lat = latenz(g);
    let fenster = 4800;
    db(messung::zeiger(&y[n - fenster..], hz, SR).betrag()) - db(messung::zeiger(&x[n - fenster - lat..n - lat], hz, SR).betrag())
}

const NEUTRAL: [(&str, &[(f64, f64)]); 5] = [
    ("ein Band", &[(200.0, 2000.0)]),
    ("zwei nebeneinander", &[(100.0, 1000.0), (1000.0, 8000.0)]),
    ("zwei mit Lücke", &[(100.0, 400.0), (2000.0, 8000.0)]),
    ("vier über alles", &[(30.0, 120.0), (120.0, 1000.0), (1000.0, 6000.0), (6000.0, 30000.0)]),
    ("sechs gemischt", &[(30.0, 80.0), (80.0, 250.0), (500.0, 1000.0), (1000.0, 3000.0), (5000.0, 9000.0), (12000.0, 30000.0)]),
];

#[test]
fn neutral_ist_die_summe_der_baender_exakt_dynamisch_und_linear() {
    // Bereich 0 dB, Pegel 0 dB: Ausgang = Eingang, um die Latenz verzögert. Betrag 0,000 dB,
    // Phase 0,00° (M: so auch am Vorbild).
    let n = 24_000;
    let x: Vec<f32> = (0..n).map(|i| ((i * 7919 % 2003) as f32 / 1001.5 - 1.0) * 0.5).collect();
    for modus in [MbModus::Dynamisch, MbModus::Linear] {
        for (name, baender) in NEUTRAL {
            for flanke in [6.0, 24.0, 42.0, 48.0] {
                let mut g = geraet(modus, baender, &[]);
                for i in 0..baender.len() as u8 {
                    g.setzen(mp::band(i, mp::FLANKE_UNTEN), flanke);
                    g.setzen(mp::band(i, mp::FLANKE_OBEN), flanke);
                }
                let lat = latenz(&g);
                assert_eq!(lat, if modus == MbModus::Linear { 960 + 3072 } else { 960 }, "Latenz {modus:?}");
                let y = rechnen(&g, &x);
                let mut max = 0f32;
                for i in lat..n {
                    max = max.max((y[i] - x[i - lat]).abs());
                }
                assert!(y[..lat].iter().all(|v| *v == 0.0), "{modus:?} {name}: vor der Latenz nicht still");
                // Dynamisch: nur Rundung der Filter (Zähler = Nenner); Linear: exakt die Verzögerung
                assert!(max < 2e-6, "{modus:?} {name} {flanke} dB/Okt: Abweichung {max} ({} dB)", db(max as f64 / 0.5));
            }
        }
    }
}

#[test]
fn neutral_ist_die_summe_im_modus_minimal_ein_allpass() {
    // Betrag 0 dB (M am Vorbild: höchstens 0,0007 dB), Phase je Kante −180° je 12 dB/Okt bei
    // geraden Flanken (M: ein Band mit 24 dB/Okt dreht zusammen 720°, mit 12 dB/Okt 360°)
    let f = messung::frequenzen_log(20.0, 20_000.0, 61);
    for (name, baender) in NEUTRAL {
        let g = geraet(MbModus::Minimal, baender, &[]);
        let fg = frequenzgang(&g, &f, 48_000);
        let max = fg.iter().map(|(b, _)| b.abs()).fold(0.0, f64::max);
        assert!(max < 0.001, "{name}: Betrag weicht {max} dB ab");
    }
    // Phase an den Kanten eines Bands 200–2000 Hz mit 24 dB/Okt (M: −195,5° bei 199 Hz,
    // −359,6° bei 631 Hz, −524,1° bei 2002 Hz)
    let g = geraet(MbModus::Minimal, &[(200.0, 2000.0)], &[]);
    let fein = messung::frequenzen_log(20.0, 2002.4, 400);
    let fg = frequenzgang(&g, &fein, 48_000);
    let mut phase = 0.0;
    let mut vor = 0.0;
    let mut abgewickelt = Vec::new();
    for (i, (_, p)) in fg.iter().enumerate() {
        if i > 0 {
            let mut d = p - vor;
            while d > 180.0 {
                d -= 360.0;
            }
            while d < -180.0 {
                d += 360.0;
            }
            phase += d;
        } else {
            phase = *p;
        }
        vor = *p;
        abgewickelt.push(phase);
    }
    for (ziel, soll) in [(199.2, -195.47), (631.3, -359.55), (2002.4, -524.05)] {
        let i = fein.iter().position(|x| *x >= ziel).unwrap();
        assert!((abgewickelt[i] - soll).abs() < 2.5, "Phase bei {ziel} Hz: {} statt {soll}", abgewickelt[i]);
    }
    // 6 dB/Okt: auch im Modus Minimal ohne Phasendrehung (M)
    let mut g = geraet(MbModus::Minimal, &[(200.0, 2000.0)], &[]);
    g.setzen(mp::band(0, mp::FLANKE_UNTEN), 6.0);
    g.setzen(mp::band(0, mp::FLANKE_OBEN), 6.0);
    for (b, p) in frequenzgang(&g, &f, 24_000) {
        assert!(b.abs() < 1e-4 && p.abs() < 0.01, "6 dB/Okt: {b} dB, {p}°");
    }
}

#[test]
fn latenz_ist_samplegenau_in_jeder_bauart_und_umgehen_haelt_sie() {
    // (M) am Vorbild bei 48 kHz: Lookahead 960, Linear zusätzlich 3072; Überabtastung dort 34
    // bzw. 40 Samples, hier nach den eigenen Halbbandfiltern
    for modus in MbModus::ALLE {
        for os in MbUeberabtastung::ALLE {
            for lookahead in [true, false] {
                let mut g = geraet(modus, &[(200.0, 2000.0)], &[]);
                g.setzen(mp::UEBERABTASTUNG, os as u8 as f64);
                g.setzen(mp::LOOKAHEAD_AN, lookahead as u8 as f64);
                let lat = latenz(&g);
                let soll = if lookahead { 960 } else { 0 } + if modus == MbModus::Linear { 3072 } else { 0 } + osynth_geraete::multiband::os_latenz(os.faktor(), SR);
                assert_eq!(lat, soll, "{modus:?} {os:?} Lookahead {lookahead}");
                let mut x = vec![0.0f32; lat + 4096];
                x[100] = 0.25;
                let (mut l, mut r) = (x.clone(), x.clone());
                let geteilt = rechnen_mit(&g, &mut l, &mut r, None, 512);
                assert_eq!(Instanz::neu(geteilt, SR, 512).latenz(), lat);
                let (wo, spitze) = l.iter().enumerate().fold((0, 0.0f32), |(wi, wv), (i, v)| if v.abs() > wv { (i, v.abs()) } else { (wi, wv) });
                if modus == MbModus::Minimal {
                    // Allpass: der Impuls verschmiert, beginnt aber nicht vor der Latenz
                    assert!(l[..100 + lat - if os == MbUeberabtastung::Aus { 0 } else { 80 }].iter().all(|v| v.abs() < 1e-5), "{os:?}: Vorläufer vor der Latenz");
                } else {
                    assert_eq!(wo, 100 + lat, "{modus:?} {os:?} Lookahead {lookahead}: Impuls am falschen Ort");
                    // mit Überabtastung fehlt dem Impuls der Anteil über 21 kHz (Halbbandfilter)
                    let toleranz = if os == MbUeberabtastung::Aus { 1e-5 } else { 0.012 };
                    assert!((spitze - 0.25).abs() < toleranz, "{modus:?} {os:?}: Spitze {spitze}");
                }
                // Umgehen: derselbe Versatz, unverändertes Signal
                let geteilt = Geteilt::neu(&g);
                geteilt.umgangen.store(true, Ordering::Relaxed);
                let mut inst = Instanz::neu(geteilt, SR, 512);
                let (mut l, mut r) = (x.clone(), x.clone());
                for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
                    inst.prozess(a, b, None);
                }
                assert_eq!(l[100 + lat], 0.25, "{modus:?} {os:?}: Umgehen nicht latenzgleich");
                assert_eq!(l.iter().filter(|v| **v != 0.0).count(), 1);
            }
        }
    }
    // Abtastraten: Lookahead 20 ms, Linear 6·P
    let e = MbEinstellung { modus: MbModus::Linear, ..Default::default() };
    assert_eq!(osynth_geraete::multiband::latenz_samples(&e, 44_100.0), 882 + 3072);
    assert_eq!(osynth_geraete::multiband::latenz_samples(&e, 96_000.0), 1920 + 6144);
    // der Lookahead eines Bands und alle anderen Regler ändern die Latenz nicht
    let mut g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &[]);
    let vorher = latenz(&g);
    for k in 1..mp::BELEGT {
        let b = mp::bereich(mp::band(0, k)).unwrap();
        g.setzen(mp::band(0, k), b.wert(0.9));
    }
    g.setzen(mp::MIX, 2.0);
    assert_eq!(latenz(&g), vorher);
}

#[test]
fn flanken_wie_am_vorbild_gemessen() {
    // Band 200–2000 Hz, Bandpegel −12 dB, Bereich 0: Betrag in dB, je Modus am Vorbild gemessen
    // (M; die Modi unterscheiden sich um höchstens 0,03 dB)
    let f = [50.0, 100.0, 141.0, 200.0, 283.0, 400.0, 632.0, 1000.0, 1414.0, 2000.0, 2828.0, 4000.0, 8000.0];
    let m_lin = [-0.03, -0.40, -1.41, -4.07, -7.92, -10.56, -11.50, -10.56, -7.93, -4.07, -1.41, -0.39, -0.03];
    let m_dyn = [-0.03, -0.39, -1.39, -4.07, -7.93, -10.56, -11.50, -10.58, -7.96, -4.07, -1.38, -0.37, -0.02];
    let m_min = [-0.03, -0.39, -1.39, -4.07, -7.94, -10.56, -11.51, -10.58, -7.96, -4.07, -1.38, -0.37, -0.02];
    for (modus, soll) in [(MbModus::Linear, m_lin), (MbModus::Dynamisch, m_dyn), (MbModus::Minimal, m_min)] {
        let g = geraet(modus, &[(200.0, 2000.0)], &[(0, mp::PEGEL, -12.0)]);
        let fg = frequenzgang(&g, &f, 24_000);
        for (i, (b, _)) in fg.iter().enumerate() {
            assert!((b - soll[i]).abs() < 0.07, "{modus:?} 24 dB/Okt bei {} Hz: {b:.3} statt {}", f[i], soll[i]);
        }
    }
    // andere Flanken, Mitte und Kanten (M Linear): 12 dB/Okt −4,02 / −8,38; 36: −4,06 / −11,95;
    // 48: −4,06 / −11,99; 6: −3,61 / −4,92
    for (flanke, kante, mitte) in [(6.0, -3.61, -4.92), (12.0, -4.02, -8.38), (36.0, -4.06, -11.95), (48.0, -4.06, -11.99)] {
        let g = geraet(MbModus::Linear, &[(200.0, 2000.0)], &[(0, mp::PEGEL, -12.0), (0, mp::FLANKE_UNTEN, flanke), (0, mp::FLANKE_OBEN, flanke)]);
        let fg = frequenzgang(&g, &[200.0, 632.0, 2000.0], 24_000);
        assert!((fg[0].0 - kante).abs() < 0.05 && (fg[1].0 - mitte).abs() < 0.05 && (fg[2].0 - kante).abs() < 0.05, "Linear {flanke}: {fg:?}");
    }
    // Minimal mit 6 dB/Okt: Mitte −9,93 dB, Kante −3,35 dB (M); 18 dB/Okt rechnet das Vorbild
    // dort wie 24: Kante −4,07, Mitte −11,51 (M)
    for (flanke, kante, mitte) in [(6.0, -3.35, -9.93), (18.0, -4.07, -11.51)] {
        let g = geraet(MbModus::Minimal, &[(200.0, 2000.0)], &[(0, mp::PEGEL, -12.0), (0, mp::FLANKE_UNTEN, flanke), (0, mp::FLANKE_OBEN, flanke)]);
        let fg = frequenzgang(&g, &[200.0, 632.0, 2000.0], 24_000);
        assert!((fg[0].0 - kante).abs() < 0.05 && (fg[1].0 - mitte).abs() < 0.05, "Minimal {flanke}: {fg:?}");
    }
    // Dynamisch, Kante und Mitte am Vorbild (M): 18 dB/Okt −3,92 / −10,38; 6 dB/Okt −2,33 / −4,93;
    // 15 dB/Okt −4,21 / −9,44; 39 dB/Okt −4,06 / −11,99. Vor der Angleichung lagen 18 dB/Okt
    // 0,44 dB und 6 dB/Okt 1,5 dB daneben, gebrochene Flanken rechneten gerundet.
    for (flanke, kante, mitte) in [(18.0, -3.92, -10.38), (6.0, -2.33, -4.93), (15.0, -4.21, -9.44), (39.0, -4.06, -11.99)] {
        let g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &[(0, mp::PEGEL, -12.0), (0, mp::FLANKE_UNTEN, flanke), (0, mp::FLANKE_OBEN, flanke)]);
        let fg = frequenzgang(&g, &[200.0, 632.0, 2000.0], 24_000);
        assert!((fg[0].0 - kante).abs() < 0.06 && (fg[1].0 - mitte).abs() < 0.06 && (fg[2].0 - kante).abs() < 0.06, "Dynamisch {flanke}: {fg:?}");
    }
    // Dynamisch mit 12 und 24 dB/Okt an einem Band (M): −4,39 / −9,89 / −4,17
    let g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &[(0, mp::PEGEL, -12.0), (0, mp::FLANKE_UNTEN, 12.0), (0, mp::FLANKE_OBEN, 24.0)]);
    let fg = frequenzgang(&g, &[200.0, 632.0, 2000.0], 24_000);
    assert!((fg[0].0 + 4.39).abs() < 0.2 && (fg[1].0 + 9.89).abs() < 0.2 && (fg[2].0 + 4.17).abs() < 0.2, "Dynamisch 12/24: {fg:?}");
    // gebrochene Flanken: Linear stufenlos nach dem Gesetz (M: 15 dB/Okt Mitte −9,66 dB), Minimal
    // in Stufen (M: 15 dB/Okt wie 12: Mitte −8,38 dB; 21 dB/Okt wie 24: −11,51 dB)
    for (modus, flanke, mitte) in [(MbModus::Linear, 15.0, -9.66), (MbModus::Minimal, 15.0, -8.38), (MbModus::Minimal, 21.0, -11.51)] {
        let g = geraet(modus, &[(200.0, 2000.0)], &[(0, mp::PEGEL, -12.0), (0, mp::FLANKE_UNTEN, flanke), (0, mp::FLANKE_OBEN, flanke)]);
        let fg = frequenzgang(&g, &[632.0], 24_000);
        assert!((fg[0].0 - mitte).abs() < 0.06, "{modus:?} {flanke}: {fg:?}");
    }
    // Rand: ein Band ab 30 Hz hat unten keine Kante (M: −12,0 dB bis 21 Hz)
    for modus in MbModus::ALLE {
        let g = geraet(modus, &[(30.0, 500.0)], &[(0, mp::PEGEL, -12.0)]);
        let fg = frequenzgang(&g, &[21.0, 60.0, 250.0, 500.0, 1000.0], 48_000);
        for ((b, _), soll) in fg.iter().zip([-12.0, -11.99, -10.6, -4.07, -0.39]) {
            assert!((b - soll).abs() < 0.08, "{modus:?} Rand unten: {b:.3} statt {soll}");
        }
    }
    // zwei Bänder nebeneinander, beide −6 dB: Linear und Minimal flach (M: −5,99 dB an der
    // gemeinsamen Kante), Dynamisch hat dort eine Beule (M: −4,96 dB), weil die Bänder
    // nacheinander wirken
    for (modus, soll) in [(MbModus::Linear, -5.99), (MbModus::Minimal, -5.99), (MbModus::Dynamisch, -4.96)] {
        let g = geraet(modus, &[(200.0, 1000.0), (1000.0, 5000.0)], &[(0, mp::PEGEL, -6.0), (1, mp::PEGEL, -6.0)]);
        let fg = frequenzgang(&g, &[632.0, 1000.0, 2236.0], 24_000);
        // Dynamisch: 0,11 dB tiefer als das Vorbild (die Pole der gemeinsamen Kante liegen dort
        // etwas anders, siehe Bericht)
        let toleranz = if modus == MbModus::Dynamisch { 0.13 } else { 0.04 };
        assert!((fg[1].0 - soll).abs() < toleranz, "{modus:?} nebeneinander: {:.3} statt {soll}", fg[1].0);
    }
    // ein abgeschaltetes Band ist neutral, auch mit Pegel (M)
    let g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &[(0, mp::PEGEL, -12.0), (0, mp::AN, 0.0)]);
    assert!(frequenzgang(&g, &[632.0], 12_000)[0].0.abs() < 1e-4);
    // Mix skaliert die Pegeländerung in dB (M: −12 dB bei 50 % wie −6 dB: Mitte −5,83 dB)
    let mut g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &[(0, mp::PEGEL, -12.0)]);
    g.setzen(mp::MIX, 0.5);
    assert!((frequenzgang(&g, &[632.0], 12_000)[0].0 + 5.83).abs() < 0.03);
}

#[test]
fn kennlinie_wie_am_vorbild_gemessen() {
    // Band 200–2000 Hz, Ton 1 kHz, Schwelle −30 dB: Verstärkung am Ausgang in dB (M)
    let grund = |k: &[(u8, u32, f64)]| {
        let mut w = vec![(0, mp::SCHWELLE, -30.0), (0, mp::KNIE, 0.0), (0, mp::RATIO, 4.0), (0, mp::BEREICH, -30.0)];
        w.extend_from_slice(k);
        w
    };
    let faelle: [(&str, Vec<(u8, u32, f64)>, &[(f64, f64)]); 7] = [
        ("4:1 hart", grund(&[]), &[(-40.0, 0.0), (-28.0, -1.03), (-20.0, -6.47), (-12.0, -11.45)]),
        ("Bereich −12", grund(&[(0, mp::BEREICH, -12.0)]), &[(-24.0, -3.80), (-16.0, -8.45), (-8.0, -10.46), (0.0, -10.58)]),
        ("Knie 24", grund(&[(0, mp::KNIE, 24.0)]), &[(-36.0, -0.44), (-28.0, -2.64), (-20.0, -6.56)]),
        ("1,25:1", grund(&[(0, mp::RATIO, 1.25)]), &[(-20.0, -1.77), (0.0, -5.41)]),
        ("aufwärts +12", grund(&[(0, mp::BEREICH, 12.0)]), &[(-60.0, 11.61), (-36.0, 6.25), (-32.0, 2.40), (-20.0, 0.0)]),
        ("Expansion abwärts −12", grund(&[(0, mp::BEREICH, -12.0), (0, mp::ART, 1.0)]), &[(-60.0, -10.58), (-36.0, -5.97), (-32.0, -2.36), (-20.0, 0.0)]),
        ("Expansion aufwärts +12", grund(&[(0, mp::BEREICH, 12.0), (0, mp::ART, 1.0)]), &[(-40.0, 0.0), (-28.0, 1.04), (-20.0, 6.76), (-4.0, 11.61)]),
    ];
    for (name, werte, punkte) in &faelle {
        let g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], werte);
        for &(ein, soll) in *punkte {
            let ist = verstaerkung(&g, 1000.0, ein, 1.0);
            assert!((ist - soll).abs() < 0.12, "{name} bei {ein} dBFS: {ist:.2} statt {soll} dB");
        }
    }
    // ohne Kanten (30 Hz – 30 kHz): reiner Kompressor, exakt 0,75 dB je dB (M: −22,50 bei 0 dBFS)
    let g = geraet(MbModus::Dynamisch, &[(30.0, 30_000.0)], &grund(&[]));
    for (ein, soll) in [(-28.0, -1.51), (-12.0, -13.51), (0.0, -22.50)] {
        let ist = verstaerkung(&g, 1000.0, ein, 1.0);
        assert!((ist - soll).abs() < 0.05, "breit bei {ein}: {ist:.2} statt {soll}");
    }
    // in allen drei Modi dieselbe Kennlinie (M: −11,43 / −11,46 dB bei −12 dBFS)
    for modus in [MbModus::Linear, MbModus::Minimal] {
        let g = geraet(modus, &[(200.0, 2000.0)], &grund(&[]));
        let ist = verstaerkung(&g, 1000.0, -12.0, 1.0);
        assert!((ist + 11.45).abs() < 0.1, "{modus:?}: {ist:.2}");
    }
    // der Detektor hört das Bandsignal: ein Ton am Bandrand regelt schwächer (M: 2 kHz bei
    // 0 dBFS −5,75 dB, 4 kHz −0,21 dB, Ratio 100:1)
    let g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &grund(&[(0, mp::RATIO, 100.0)]));
    // (bei 2 kHz liegt das Vorbild 0,27 dB tiefer: Sein dynamisches Filter weicht bei tiefer
    // Absenkung an der Kante vom Ziel ab, siehe Bericht)
    for (hz, soll, toleranz) in [(2000.0, -5.75, 0.35), (4000.0, -0.21, 0.1)] {
        let ist = verstaerkung(&g, hz, 0.0, 1.0);
        assert!((ist - soll).abs() < toleranz, "Rand {hz} Hz: {ist:.2} statt {soll}");
    }
}

/// Verlauf der Verstärkung in dB aus Ein- und Ausgang (Spitze je Periode von 1 kHz).
fn verlauf(x: &[f32], y: &[f32], lat: usize) -> Vec<f64> {
    let periode = 48;
    (0..(x.len() - lat) / periode)
        .map(|k| {
            let a = k * periode;
            let ein = x[a..a + periode].iter().fold(0.0f32, |m, v| m.max(v.abs()));
            let aus = y[a + lat..a + lat + periode].iter().fold(0.0f32, |m, v| m.max(v.abs()));
            db(aus as f64 / ein.max(1e-9) as f64)
        })
        .collect()
}

fn sprung_signal(vor: f64, laut: f64, nach: f64) -> Vec<f32> {
    let teile = [(0.3, -36.0f64), (laut, -6.0), (nach, -36.0)];
    let _ = vor;
    let mut x = Vec::new();
    let mut n = 0usize;
    for (dauer, pegel) in teile {
        let a = 10f64.powf(pegel / 20.0);
        for _ in 0..(dauer * SR) as usize {
            x.push((a * (std::f64::consts::TAU * 1000.0 * n as f64 / SR).sin()) as f32);
            n += 1;
        }
    }
    x
}

#[test]
fn zeitverhalten_wie_am_vorbild_gemessen() {
    // Sprung −36 → −6 → −36 dBFS, 1 kHz, Schwelle −18, 4:1, hartes Knie, Lookahead 0
    let grund = |attack: f64, release: f64| vec![(0u8, mp::SCHWELLE, -18.0), (0, mp::KNIE, 0.0), (0, mp::RATIO, 4.0), (0, mp::BEREICH, -30.0), (0, mp::LOOKAHEAD, 0.0), (0, mp::ATTACK, attack), (0, mp::RELEASE, release)];
    let x = sprung_signal(0.3, 1.0, 3.0);
    let zeit = |v: &[f64], ab: usize, start: f64, ende: f64| {
        // erste Periode, in der 63 % des Wegs von `start` nach `ende` zurückgelegt sind, in ms
        let ziel = start + 0.632 * (ende - start);
        let steigt = ende > start;
        (ab..v.len()).find(|&i| if steigt { v[i] >= ziel } else { v[i] <= ziel }).map(|i| (i - ab) as f64)
    };
    // Attack: Zeitkonstante (M: 50 % 15,9 ms, 75 % 80 ms, 100 % 244 ms)
    for (attack, soll_ms, toleranz) in [(0.5, 15.9, 2.5), (0.75, 80.0, 8.0), (1.0, 244.0, 25.0)] {
        let g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &grund(attack, 0.2));
        let y = rechnen(&g, &x);
        let v = verlauf(&x, &y, latenz(&g));
        let ende = v[300 + 990];
        assert!((ende + 7.77).abs() < 0.15, "eingeschwungen {ende:.2} statt −7,77 dB (M)");
        let t = zeit(&v, 300, 0.0, ende).unwrap();
        assert!((t - soll_ms).abs() < toleranz, "Attack {attack}: {t} ms statt {soll_ms}");
    }
    // schnellster Attack: nach 2 ms eingeschwungen (M: 0,48 ms bis 63 %)
    let g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &grund(0.0, 0.2));
    let y = rechnen(&g, &x);
    let v = verlauf(&x, &y, latenz(&g));
    assert!(v[302] < -7.0, "Attack 0 %: nach 2 ms erst {:.2} dB", v[302]);
    // Release: Verlauf nach dem Rücksprung (M: 20 %: −4,82 dB nach 100 ms, −2,23 nach 200 ms,
    // −0,43 nach 400 ms; 0 %: −3,28 / −1,32; 50 %: −6,86 / −5,20 / −2,43; 100 %: −6,83 nach 800 ms)
    for (release, punkte) in [
        (0.2, vec![(100, -4.82), (200, -2.23), (400, -0.43)]),
        (0.0, vec![(100, -3.28), (200, -1.32)]),
        (0.5, vec![(100, -6.86), (200, -5.20), (400, -2.43)]),
        (1.0, vec![(800, -6.83), (2000, -4.40)]),
    ] {
        let g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &grund(0.2, release));
        let y = rechnen(&g, &x);
        let v = verlauf(&x, &y, latenz(&g));
        for (ms, soll) in punkte {
            let ist = v[1300 + ms];
            assert!((ist - soll).abs() < 0.45, "Release {release}: nach {ms} ms {ist:.2} statt {soll} dB");
        }
    }
}

#[test]
fn lookahead_regelt_vor_dem_einsatz() {
    let grund = |la: f64| vec![(0u8, mp::SCHWELLE, -18.0), (0, mp::KNIE, 0.0), (0, mp::RATIO, 4.0), (0, mp::BEREICH, -30.0), (0, mp::LOOKAHEAD, la), (0, mp::ATTACK, 0.2), (0, mp::RELEASE, 0.2)];
    let x = sprung_signal(0.3, 0.5, 0.5);
    let lauf = |la: f64, an: bool| {
        let mut g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &grund(la));
        g.setzen(mp::LOOKAHEAD_AN, an as u8 as f64);
        let y = rechnen(&g, &x);
        verlauf(&x, &y, latenz(&g))
    };
    // 20 ms: 10 ms vor dem Einsatz sind rund zwei Drittel gefahren, beim Einsatz alles (M: am
    // Vorbild −5,4 dB 10 ms davor, −7,6 dB 5 ms davor, −8,3 dB beim Einsatz)
    let v = lauf(20.0, true);
    assert!(v[279].abs() < 0.05, "21 ms davor schon {:.2} dB", v[279]);
    assert!((-6.2..=-3.8).contains(&v[290]), "10 ms davor {:.2} dB", v[290]);
    assert!(v[296] < -7.0 && v[298] < -7.6, "4 und 2 ms davor erst {:.2} / {:.2} dB", v[296], v[298]);
    // (in der Millisekunde des Einsatzes selbst misst die Spitze je Periode den Einschwinger
    // des Bandfilters mit: Was der plötzliche Einsatz außerhalb des Bands hat, senkt es nicht)
    assert!(v[300] < -5.0 && v[303] < -7.6, "beim Einsatz {:.2}, 3 ms danach {:.2} dB", v[300], v[303]);
    // 5 ms
    let v = lauf(5.0, true);
    // (Bandfilter und Hüllkurve des Detektors brauchen rund 1 ms; der Vorhalt von 1 ms gleicht das aus)
    assert!(v[294].abs() < 0.05 && v[298] < -2.0 && v[299] < -5.0 && v[303] < -7.6, "5 ms: {:.2} / {:.2} / {:.2}", v[294], v[298], v[299]);
    // ohne Lookahead beginnt die Regelung erst mit dem Einsatz
    let v = lauf(0.0, true);
    assert!(v[299].abs() < 0.05 && v[303] < -7.0);
    // Lookahead abgeschaltet: Latenz 0, der Wert des Bands ruht
    let v = lauf(20.0, false);
    assert!(v[299].abs() < 0.05 && v[303] < -7.0);
}

#[test]
fn externe_sidechain_und_freier_bereich() {
    // Band 200–2000 Hz hört auf die Sidechain: Signal leise (unter der Schwelle), Sidechain laut
    let n = 48_000;
    let x = messung::sinus(1000.0, SR, 0.01, n);
    let laut = messung::sinus(700.0, SR, 0.5, n);
    let still = vec![0.0f32; n];
    let basis = [(0u8, mp::SCHWELLE, -30.0), (0, mp::KNIE, 0.0), (0, mp::BEREICH, -12.0), (0, mp::RATIO, 100.0)];
    let gain = |werte: &[(u8, u32, f64)], sc: Option<&[f32]>| {
        let mut alle = basis.to_vec();
        alle.extend_from_slice(werte);
        let g = geraet(MbModus::Dynamisch, &[(200.0, 2000.0)], &alle);
        let (mut l, mut r) = (x.clone(), x.clone());
        let geteilt = rechnen_mit(&g, &mut l, &mut r, sc.map(|s| (s, s)), 256);
        let lat = latenz(&g);
        (db(messung::zeiger(&l[n - 4800..], 1000.0, SR).betrag()) - db(messung::zeiger(&x[n - 4800 - lat..n - lat], 1000.0, SR).betrag()), geteilt)
    };
    // eigenes Signal: nichts zu regeln
    assert!(gain(&[], Some(&laut)).0.abs() < 0.02);
    // Sidechain gewählt und laut: volle 12 dB im Band (am Ausgang −10,58 dB, M für Bandgain −12)
    let (g_sc, geteilt) = gain(&[(0, mp::QUELLE, 1.0)], Some(&laut));
    assert!((g_sc + 10.58).abs() < 0.1, "{g_sc}");
    let a = &geteilt.anzeige.multiband.band[0];
    assert!(a.aktiv.load(Ordering::Relaxed) && (a.gain_db[0].lesen() + 12.0).abs() < 0.1 && a.gain_min_db.lesen() < -11.9);
    assert!((a.detektor_db.lesen() + 6.0).abs() < 0.6, "Detektorpegel {}", a.detektor_db.lesen());
    assert!((geteilt.anzeige.minderung_db.lesen() - 12.0).abs() < 0.1 && !geteilt.anzeige.multiband.band[1].aktiv.load(Ordering::Relaxed));
    // Sidechain gewählt, aber still oder nicht angeschlossen (dann zählt das eigene Signal)
    assert!(gain(&[(0, mp::QUELLE, 1.0)], Some(&still)).0.abs() < 0.02);
    assert!(gain(&[(0, mp::QUELLE, 1.0)], None).0.abs() < 0.02);
    // freier Bereich 3–8 kHz: die Sidechain bei 700 Hz liegt außerhalb
    assert!(gain(&[(0, mp::QUELLE, 1.0), (0, mp::SC_FREI, 1.0), (0, mp::SC_VON, 3000.0), (0, mp::SC_BIS, 8000.0)], Some(&laut)).0.abs() < 0.05);
    // freier Bereich um 700 Hz: regelt
    assert!(gain(&[(0, mp::QUELLE, 1.0), (0, mp::SC_FREI, 1.0), (0, mp::SC_VON, 300.0), (0, mp::SC_BIS, 1500.0)], Some(&laut)).0 < -10.0);
}

#[test]
fn stereo_kopplung_und_mitte_seite() {
    // links laut, rechts leise, beide im Band; breites Band ohne Kanten = reine Regelung
    let n = 48_000;
    let l0 = messung::sinus(1000.0, SR, 0.5, n);
    let r0 = messung::sinus(1000.0, SR, 0.01, n);
    let lauf = |werte: &[(u8, u32, f64)]| {
        let mut alle = vec![(0u8, mp::SCHWELLE, -30.0), (0, mp::KNIE, 0.0), (0, mp::BEREICH, -12.0), (0, mp::RATIO, 100.0)];
        alle.extend_from_slice(werte);
        let g = geraet(MbModus::Dynamisch, &[(30.0, 30_000.0)], &alle);
        let (mut l, mut r) = (l0.clone(), r0.clone());
        rechnen_mit(&g, &mut l, &mut r, None, 512);
        let lat = latenz(&g);
        let gain = |aus: &[f32], ein: &[f32]| db(messung::zeiger(&aus[n - 4800..], 1000.0, SR).betrag()) - db(messung::zeiger(&ein[n - 4800 - lat..n - lat], 1000.0, SR).betrag());
        (gain(&l, &l0), gain(&r, &r0))
    };
    // voll gekoppelt: beide Kanäle gleich abgesenkt
    let (l, r) = lauf(&[]);
    assert!((l + 12.0).abs() < 0.1 && (r + 12.0).abs() < 0.1, "gekoppelt {l} {r}");
    // getrennt: nur der laute Kanal
    let (l, r) = lauf(&[(0, mp::KOPPLUNG, 0.0)]);
    assert!((l + 12.0).abs() < 0.1 && r.abs() < 0.05, "getrennt {l} {r}");
    // halb gekoppelt: rechts hört die Mitte der beiden Amplituden (M: die Kopplung mischt
    // Amplituden, nicht Pegel). 0,01 + 0,5·(0,5 − 0,01) = 0,255 = −11,87 dBFS, bei 2:1 und der
    // Schwelle −30 also −9,07 dB. Mit der Mischung der Pegel in dB waren es vorher −3,5 dB.
    let (_, r) = lauf(&[(0, mp::KOPPLUNG, 0.5), (0, mp::RATIO, 2.0), (0, mp::BEREICH, -30.0)]);
    assert!((r + 9.07).abs() < 0.15, "halb {r}");
    // nur Mitte: das Seitensignal bleibt. Mono-Eingang (Seite 0) wird voll geregelt, ein reines
    // Seitensignal gar nicht
    let mono = messung::sinus(1000.0, SR, 0.5, n);
    let neg: Vec<f32> = mono.iter().map(|v| -v).collect();
    let ms_mit = |eingang: (&[f32], &[f32]), seite: f64, balance: f64, kopplung: f64| {
        let g = geraet(MbModus::Dynamisch, &[(30.0, 30_000.0)], &[(0, mp::SCHWELLE, -30.0), (0, mp::KNIE, 0.0), (0, mp::BEREICH, -12.0), (0, mp::RATIO, 100.0), (0, mp::KOPPLUNG, kopplung), (0, mp::KANAL, seite), (0, mp::BALANCE, balance)]);
        let (mut l, mut r) = (eingang.0.to_vec(), eingang.1.to_vec());
        rechnen_mit(&g, &mut l, &mut r, None, 512);
        let lat = latenz(&g);
        db(messung::zeiger(&l[n - 4800..], 1000.0, SR).betrag()) - db(messung::zeiger(&eingang.0[n - 4800 - lat..n - lat], 1000.0, SR).betrag())
    };
    let ms = |eingang: (&[f32], &[f32]), seite: f64, balance: f64| ms_mit(eingang, seite, balance, 2.0);
    assert!((ms((&mono, &mono), 0.0, 0.0) + 12.0).abs() < 0.1, "nur Mitte, Mono");
    // „nur Mitte“ zu 50 %: Ein reines Seitensignal löst trotzdem aus und wird halb mitgeregelt,
    // linear gemischt (M am Vorbild: −4,07 dB = 20·lg(0,5·0,251 + 0,5); vorher 0 dB)
    let halb = ms_mit((&mono, &neg), 0.0, 0.0, 1.5);
    assert!((halb + 4.07).abs() < 0.1, "nur Mitte 50 %, reines Seitensignal: {halb}");
    // der Detektor hört bei „nur Mitte“ 100 % die Mitte selbst: Ein Signal nur links (−6 dBFS,
    // Mitte −12 dBFS) und 4:1 über der Schwelle −30 regeln die Mitte um 0,75·18 = 13,5 dB,
    // begrenzt auf den Bereich; links kommen Mitte und ungeregelte Seite an
    let still = vec![0.0f32; n];
    let g = geraet(MbModus::Dynamisch, &[(30.0, 30_000.0)], &[(0, mp::SCHWELLE, -18.0), (0, mp::KNIE, 0.0), (0, mp::BEREICH, -30.0), (0, mp::RATIO, 2.0), (0, mp::KOPPLUNG, 2.0)]);
    let (mut l, mut r) = (mono.clone(), still.clone());
    rechnen_mit(&g, &mut l, &mut r, None, 512);
    // Mitte = (L + R)/2 nach der Regelung; Pegel der Mitte −12 dBFS, 6 dB über der Schwelle,
    // 2:1 → −3 dB (am lauteren Kanal gemessen wären es −6 dB gewesen)
    let mitte: Vec<f32> = l.iter().zip(&r).map(|(a, b)| 0.5 * (a + b)).collect();
    let g_mitte = db(messung::zeiger(&mitte[n - 4800..], 1000.0, SR).betrag()) - db(0.25);
    assert!((g_mitte + 3.0).abs() < 0.15, "nur Mitte, Signal links: Mitte {g_mitte}");
    assert!(ms((&mono, &neg), 0.0, 0.0).abs() < 0.05, "nur Mitte, reines Seitensignal");
    assert!((ms((&mono, &neg), 1.0, 0.0) + 12.0).abs() < 0.1, "nur Seite, reines Seitensignal");
    assert!(ms((&mono, &mono), 1.0, 0.0).abs() < 0.05, "nur Seite, Mono");
    // Balance −1 (nur Mitte): das Seitensignal des Bands verschwindet
    assert!(ms((&mono, &neg), 0.0, -1.0) < -80.0, "Balance nur Mitte");
}

#[test]
fn solo_stumm_und_abhoeren() {
    // Band 200–2000 Hz: Solo lässt nur das Band durch (M: −6,02 dB bei 200 Hz, −24,6 bei 100 Hz,
    // −0,17 bei 632 Hz), Stumm nimmt es heraus (M Linear/Minimal: −6,0 bei 200 Hz, −34,1 bei 632 Hz)
    let f = [100.0, 200.0, 632.0, 2000.0, 5000.0];
    for modus in MbModus::ALLE {
        let g = geraet(modus, &[(200.0, 2000.0)], &[(0, mp::SOLO, 1.0)]);
        let fg = frequenzgang(&g, &f, 48_000);
        for ((b, _), soll) in fg.iter().zip([-24.61, -6.02, -0.17, -6.02, -32.5]) {
            assert!((b - soll).abs() < 0.7, "{modus:?} Solo: {b:.2} statt {soll}");
        }
        let g = geraet(modus, &[(200.0, 2000.0)], &[(0, mp::STUMM, 1.0)]);
        let fg = frequenzgang(&g, &f, 48_000);
        // Dynamisch rechnet ein stummes Band am Vorbild anders (M: −0,97 / −9,11 / −33,78 /
        // −9,11 / −0,36 dB); vor der Angleichung lag das Gerät dort bis 4,1 dB daneben
        let (stumm, toleranz) = if modus == MbModus::Dynamisch { ([-0.97, -9.11, -33.78, -9.11, -0.36], 0.1) } else { ([-0.54, -6.02, -34.1, -6.02, -0.22], 0.4) };
        for ((b, _), soll) in fg.iter().zip(stumm) {
            assert!((b - soll).abs() < toleranz, "{modus:?} Stumm: {b:.2} statt {soll}");
        }
        // Abhören: das Signal, auf das das Band hört (hier der Bandpass des eigenen Signals)
        let g = geraet(modus, &[(200.0, 2000.0)], &[(0, mp::ABHOEREN, 1.0)]);
        let x = messung::sinus(100.0, SR, 0.5, 24_000);
        let y = rechnen(&g, &x);
        let pegel = db(messung::effektivwert(&y[20_000..]) / messung::effektivwert(&x[20_000..]));
        assert!((pegel + 24.6).abs() < 0.5, "{modus:?} Abhören: {pegel:.2}");
    }
}

/// Größter Sprung von Sample zu Sample, den ein Sinus von sich aus nicht hat.
fn groesster_sprung(y: &[f32], hz: f64, amplitude: f64) -> f64 {
    let eigen = amplitude * std::f64::consts::TAU * hz / SR;
    y.windows(2).map(|w| (w[1] - w[0]).abs() as f64).fold(0.0, f64::max) - eigen
}

#[test]
fn schalten_und_fahren_knackt_nicht() {
    // 220-Hz-Ton, während Bänder an- und abgeschaltet, angelegt, gelöscht, stumm und solo
    // geschaltet und alle Regler gefahren werden: kein Sprung, der über die Steilheit des
    // Tons mit vollem Bandpegel hinausgeht
    let n = 96_000;
    let x = messung::sinus(220.0, SR, 0.5, n);
    for modus in MbModus::ALLE {
        let mut g = geraet(modus, &[(100.0, 1000.0), (1000.0, 8000.0)], &[(0, mp::PEGEL, -12.0), (1, mp::PEGEL, 6.0), (0, mp::BEREICH, -12.0), (0, mp::SCHWELLE, -30.0)]);
        let geteilt = Geteilt::neu(&g);
        let mut inst = Instanz::neu(geteilt.clone(), SR, 512);
        let (mut l, mut r) = (x.clone(), x.clone());
        let mut z = 12345u64;
        let mut zufall = move || {
            z = z.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((z >> 33) as f64) / (1u64 << 31) as f64
        };
        for (b, (bl, br)) in l.chunks_mut(256).zip(r.chunks_mut(256)).enumerate() {
            match b % 40 {
                3 => drop(g.setzen(mp::band(0, mp::AN), 0.0)),
                7 => drop(g.setzen(mp::band(0, mp::AN), 1.0)),
                11 => drop(g.setzen(mp::band(1, mp::STUMM), 1.0)),
                14 => drop(g.setzen(mp::band(1, mp::STUMM), 0.0)),
                17 => drop(g.setzen(mp::band(2, mp::VON), 80.0 + 4000.0 * zufall())),
                21 => drop(g.setzen(mp::band(2, mp::BENUTZT), 0.0)),
                24 => drop(g.setzen(mp::band(0, mp::SOLO), 1.0)),
                27 => drop(g.setzen(mp::band(0, mp::SOLO), 0.0)),
                30 => drop(g.setzen(mp::band(0, mp::FLANKE_OBEN), 6.0 + 42.0 * zufall())),
                33 => drop(g.setzen(mp::band(0, mp::BIS), 500.0 + 1500.0 * zufall())),
                36 => drop(g.setzen(mp::band(1, mp::PEGEL), -20.0 + 30.0 * zufall())),
                38 => drop(g.setzen(mp::band(0, mp::KOPPLUNG), 2.0 * zufall())),
                _ => {}
            }
            geteilt.abgleichen(&g);
            inst.prozess(bl, br, None);
        }
        assert!(l.iter().all(|v| v.is_finite()));
        // voller Pegel +6 dB auf 0,5: Steilheit des Tons selbst 0,5·2·2π·220/48000 = 0,029
        let sprung = groesster_sprung(&l[4096..], 220.0, 1.0);
        assert!(sprung < 0.03, "{modus:?}: Sprung {sprung}");
    }
}

#[test]
fn ergebnis_haengt_nicht_an_der_blockgroesse() {
    let n = 30_000;
    let w = std::f64::consts::TAU / SR;
    let x: Vec<f32> = (0..n).map(|i| ((w * 110.0 * i as f64).sin() * 0.5 * (-((i % 9600) as f64) / 900.0).exp() + (w * 2400.0 * i as f64).sin() * 0.2) as f32).collect();
    let xr: Vec<f32> = x.iter().enumerate().map(|(i, v)| v * 0.8 + ((w * 700.0 * i as f64).sin() * 0.05) as f32).collect();
    let sc: Vec<f32> = x.iter().rev().copied().collect();
    for modus in MbModus::ALLE {
        for os in [MbUeberabtastung::Aus, MbUeberabtastung::X2] {
            let mut g = geraet(
                modus,
                &[(30.0, 300.0), (300.0, 3000.0), (5000.0, 12_000.0)],
                &[(0, mp::BEREICH, -12.0), (0, mp::SCHWELLE, -30.0), (1, mp::BEREICH, 9.0), (1, mp::ART, 1.0), (1, mp::SCHWELLE, -40.0), (1, mp::QUELLE, 1.0), (2, mp::PEGEL, -6.0), (1, mp::KOPPLUNG, 0.3), (0, mp::KOPPLUNG, 1.6)],
            );
            g.setzen(mp::UEBERABTASTUNG, os as u8 as f64);
            let lauf = |block: usize| {
                let (mut l, mut r) = (x.clone(), xr.clone());
                rechnen_mit(&g, &mut l, &mut r, Some((&sc, &sc)), block);
                (l, r)
            };
            let (l0, r0) = lauf(1024);
            assert!(l0.iter().any(|v| v.abs() > 0.01));
            for block in [1, 7, 64, 480, 4096] {
                let (l, r) = lauf(block);
                let d = l.iter().zip(&l0).chain(r.iter().zip(&r0)).map(|(a, b)| (a - b).abs()).fold(0.0f32, f32::max);
                assert!(d == 0.0, "{modus:?} {os:?} Block {block}: Abweichung {d}");
            }
        }
    }
}

#[test]
fn ueberlebt_nan_und_inf_auf_einem_und_beiden_kanaelen_und_der_sidechain() {
    for modus in MbModus::ALLE {
        let g = geraet(modus, &[(100.0, 1000.0), (1000.0, 8000.0)], &[(0, mp::BEREICH, -12.0), (0, mp::SCHWELLE, -40.0), (1, mp::BEREICH, 6.0), (1, mp::QUELLE, 1.0), (1, mp::PEGEL, 3.0)]);
        let mut inst = Instanz::neu(Geteilt::neu(&g), SR, 256);
        let ton = |n: usize| -> Vec<f32> { (0..n).map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.3).collect() };
        let gifte: [(Option<f32>, Option<f32>, Option<f32>); 4] = [(Some(f32::NAN), None, None), (None, Some(f32::INFINITY), None), (Some(f32::NEG_INFINITY), Some(f32::NAN), None), (None, None, Some(f32::NAN))];
        for (gift_l, gift_r, gift_sc) in gifte {
            let (mut l, mut r, mut sc) = (ton(256), ton(256), ton(256));
            if let Some(v) = gift_l {
                l[10] = v;
            }
            if let Some(v) = gift_r {
                r[50] = v;
            }
            if let Some(v) = gift_sc {
                sc[20] = v;
            }
            inst.prozess(&mut l, &mut r, Some([&sc, &sc]));
            assert!(l.iter().chain(&r).all(|x| x.is_finite()), "{modus:?}: NaN/Inf durchgelassen");
            // danach wieder Signal, endlich und nicht stumm
            for _ in 0..40 {
                let (mut l, mut r, sc) = (ton(256), ton(256), ton(256));
                inst.prozess(&mut l, &mut r, Some([&sc, &sc]));
                assert!(l.iter().chain(&r).all(|x| x.is_finite()), "{modus:?}: nach NaN vergiftet");
            }
            let (mut l, mut r) = (ton(256), ton(256));
            inst.prozess(&mut l, &mut r, None);
            assert!(l.iter().any(|x| x.abs() > 0.05) && r.iter().any(|x| x.abs() > 0.05), "{modus:?}: nach NaN dauerhaft stumm");
        }
    }
}

#[test]
fn klingt_in_der_stille_auf_genau_null_aus() {
    // Denormale: nach dem Ton Stille am Eingang; die Zustände dürfen nicht ewig im Bereich
    // der denormalen Zahlen kriechen (der Schutz je Block macht sie zu 0)
    for modus in MbModus::ALLE {
        let g = geraet(modus, &[(30.0, 200.0), (200.0, 2000.0)], &[(0, mp::BEREICH, -12.0), (1, mp::PEGEL, -6.0)]);
        let mut x = messung::sinus(60.0, SR, 0.5, 4800);
        x.resize(48_000 * 12, 0.0);
        let y = rechnen(&g, &x);
        assert!(y[4800..9000].iter().any(|v| v.abs() > 1e-4), "{modus:?}: Ausklang fehlt");
        assert!(y[48_000 * 11..].iter().all(|v| *v == 0.0), "{modus:?}: klingt nicht auf 0 aus");
    }
}

#[test]
fn regelung_verzerrt_einen_ton_kaum() {
    // 4:1, Bereich −12, Töne bei −6 dBFS im Band 50 Hz – 10 kHz: THD+N (M am Vorbild mit
    // schnellstem Attack/Release: 1 kHz −141 dB, 5 kHz −151 dB, 100 Hz −57 dB)
    for (hz, grenze_db) in [(1000.0, -95.0), (5000.0, -95.0), (100.0, -55.0)] {
        for os in [MbUeberabtastung::Aus, MbUeberabtastung::X4] {
            let mut g = geraet(MbModus::Dynamisch, &[(50.0, 10_000.0)], &[(0, mp::SCHWELLE, -18.0), (0, mp::KNIE, 0.0), (0, mp::RATIO, 4.0), (0, mp::BEREICH, -12.0), (0, mp::ATTACK, 0.0), (0, mp::RELEASE, 0.0)]);
            g.setzen(mp::UEBERABTASTUNG, os as u8 as f64);
            let n = 96_000;
            let x = messung::sinus(hz, SR, 0.5, n);
            let y = rechnen(&g, &x);
            let thd = db(messung::thd_n(&y[n - 24_000..], hz, SR));
            assert!(thd < grenze_db, "{hz} Hz {os:?}: THD+N {thd:.1} dB");
        }
    }
}
