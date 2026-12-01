//! Parameterfahrten und Umbau am laufenden Kanal-EQ: kein Zipper, kein Knacken, und das
//! Ergebnis hängt nicht von der Blockgröße ab.
mod eq_hilfe;
use eq_hilfe::*;
use osynth_geraete::messung;
use osynth_modell::{EigenGeraet, EqEinstellung, EqKanal, EqTyp, eq_param};

/// Sinus durch den EQ; vor jedem Block ruft `fahrt(block_nr, &mut einstellung)` und der Stand
/// geht wie in der Engine über `Geteilt::abgleichen` ans Gerät.
fn fahren(e: &EqEinstellung, fs: f64, freq: f64, amp: f64, n: usize, block: usize, mut fahrt: impl FnMut(usize, &mut EqEinstellung)) -> Vec<f32> {
    let (g, mut inst) = instanz(e, fs);
    let mut e = e.clone();
    let mut l = messung::sinus(freq, fs, amp, n);
    let mut r = l.clone();
    let mut pos = 0;
    let mut nr = 0;
    while pos < n {
        let bis = (pos + block).min(n);
        fahrt(nr, &mut e);
        g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
        inst.prozess(&mut l[pos..bis], &mut r[pos..bis], None);
        pos = bis;
        nr += 1;
    }
    assert_eq!(l, r);
    l
}

/// Größter Sprung von Sample zu Sample.
fn groesster_sprung(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn gain_frequenz_und_q_fahren_ohne_zipper() {
    let fs = 48_000.0;
    let n = 1 << 16;
    let bloecke = n / 64;
    // Gain einer Glocke auf dem Ton: in gut einer Sekunde von −12 auf +12 dB und zurück, in jedem Block neu
    let e = eq(&[band(EqTyp::Glocke, 1000.0, -12.0, 2.0, 12)]);
    let aus = fahren(&e, fs, 1000.0, 0.1, n, 64, |nr, e| {
        let t = nr as f64 / bloecke as f64;
        e.baender[0].gain_db = -12.0 + 24.0 * (1.0 - (2.0 * t - 1.0).abs());
    });
    let z = messung::zipper_db(&aus, 1000.0, fs, 300.0);
    eprintln!("Gain-Fahrt: Zipper {z:.1} dB");
    assert!(z < -100.0, "Gain-Fahrt: Zipper {z:.1} dB");
    // Frequenz einer schmalen Glocke fährt über den Ton hinweg (250 Hz … 4 kHz)
    let e = eq(&[band(EqTyp::Glocke, 250.0, 12.0, 4.0, 12)]);
    let aus = fahren(&e, fs, 1000.0, 0.1, n, 64, |nr, e| e.baender[0].frequenz = 250.0 * 16f64.powf(nr as f64 / bloecke as f64));
    let z = messung::zipper_db(&aus, 1000.0, fs, 300.0);
    eprintln!("Frequenz-Fahrt: Zipper {z:.1} dB");
    assert!(z < -100.0, "Frequenz-Fahrt: Zipper {z:.1} dB");
    // Q fährt von breit nach schmal, Ton auf der Flanke
    let e = eq(&[band(EqTyp::Glocke, 1500.0, 12.0, 0.3, 12)]);
    let aus = fahren(&e, fs, 1000.0, 0.1, n, 64, |nr, e| e.baender[0].q = 0.3 * 60f64.powf(nr as f64 / bloecke as f64));
    let z = messung::zipper_db(&aus, 1000.0, fs, 300.0);
    eprintln!("Q-Fahrt: Zipper {z:.1} dB");
    assert!(z < -100.0, "Q-Fahrt: Zipper {z:.1} dB");
    // Shelf nahe Nyquist (mit Korrekturabschnitt), Gain fährt; Ton im Shelf
    let e = eq(&[band(EqTyp::HoehenRegal, 9000.0, -12.0, 0.71, 12)]);
    let aus = fahren(&e, fs, 12_000.0, 0.1, n, 64, |nr, e| e.baender[0].gain_db = -12.0 + 24.0 * nr as f64 / bloecke as f64);
    let z = messung::zipper_db(&aus, 12_000.0, fs, 300.0);
    eprintln!("Shelf-Fahrt: Zipper {z:.1} dB");
    assert!(z < -100.0, "Shelf-Fahrt: Zipper {z:.1} dB");
    // Ausgang und Skalierung
    let e = eq(&[band(EqTyp::Glocke, 1000.0, 9.0, 1.0, 12)]);
    let aus = fahren(&e, fs, 1000.0, 0.1, n, 64, |nr, e| {
        e.ausgang_db = -18.0 + 24.0 * nr as f64 / bloecke as f64;
        e.skalierung = 2.0 * nr as f64 / bloecke as f64;
    });
    let z = messung::zipper_db(&aus, 1000.0, fs, 300.0);
    eprintln!("Ausgang/Skalierung: Zipper {z:.1} dB");
    assert!(z < -100.0, "Ausgang/Skalierung: Zipper {z:.1} dB");
}

#[test]
fn spruenge_der_regler_knacken_nicht() {
    // Ein Regler springt (Maus, Automation mit Stufe): Das Gerät gleitet in 20 ms.
    let fs = 48_000.0;
    let e = eq(&[band(EqTyp::Glocke, 200.0, 0.0, 1.0, 12)]);
    let aus = fahren(&e, fs, 200.0, 0.25, 48_000, 256, |nr, e| {
        e.baender[0].gain_db = [0.0, 18.0, -18.0, 6.0][(nr / 30) % 4];
        e.baender[0].frequenz = [200.0, 800.0, 100.0, 200.0][(nr / 30) % 4];
        e.ausgang_db = [0.0, -12.0, 0.0, 6.0][(nr / 30) % 4];
    });
    // Sinus 200 Hz, höchstens 0,25 · 18 dB · 6 dB = 4: steilste Stelle 2π·200/48000 · 4 = 0,10
    let s = groesster_sprung(&aus);
    eprintln!("Reglersprünge: größter Sprung {s}, Spitze {}", messung::spitze(&aus));
    assert!(s < 0.13, "größter Sprung {s}");
    assert!(messung::spitze(&aus) < 4.2);
}

#[test]
fn umbau_blendet_ohne_knacken() {
    // Band an/aus, anlegen/löschen, Art, Flanke und Kanal wechseln mitten im Ton
    let fs = 48_000.0;
    let mut e = eq(&[band(EqTyp::Glocke, 100.0, 12.0, 1.0, 12), band(EqTyp::TiefenRegal, 300.0, 9.0, 0.71, 12)]);
    e.baender[1].an = false;
    let aus = fahren(&e, fs, 100.0, 0.2, 96_000, 128, |nr, e| {
        let schritt = nr / 40;
        let b = &mut e.baender[0];
        match schritt % 9 {
            1 => b.an = false,
            2 => b.an = true,
            3 => b.typ = EqTyp::TiefenRegal,
            4 => b.flanke = 48,
            5 => b.kanal = EqKanal::Mitte,
            6 => b.typ = EqTyp::Hochpass,
            7 => {
                b.typ = EqTyp::Glocke;
                b.kanal = EqKanal::Stereo;
                b.flanke = 12;
            }
            _ => {}
        }
        // zweites Band wird gelöscht und wieder angelegt (über die Parameter-ID wie die Oberfläche)
        let mut g = EigenGeraet::KanalEq(e.clone());
        if schritt % 4 == 3 {
            g.setzen(eq_param::band(1, eq_param::BENUTZT), 0.0);
        } else if schritt % 4 == 1 {
            g.setzen(eq_param::band(1, eq_param::TYP), 1.0);
            g.setzen(eq_param::band(1, eq_param::FREQUENZ), 300.0);
            g.setzen(eq_param::band(1, eq_param::GAIN), 9.0);
        }
        let EigenGeraet::KanalEq(neu) = g else { unreachable!() };
        *e = neu;
    });
    // Sinus 100 Hz mit höchstens 0,2 · 12 dB · 9 dB = 2,2: steilste Stelle 2π·100/48000 · 2,2 = 0,029.
    // Ein harter Schnitt würde um bis zu 1,7 springen.
    let s = groesster_sprung(&aus);
    eprintln!("Umbau: größter Sprung {s}, Spitze {}", messung::spitze(&aus));
    assert!(s < 0.05, "größter Sprung {s}");
    // und oberhalb des Tons bleibt es still: Energie über 1,5 kHz
    let z = messung::zipper_db(&aus, 100.0, fs, 1500.0);
    eprintln!("Umbau: Energie über 1,5 kHz {z:.1} dB");
    assert!(z < -70.0, "Energie über 1,5 kHz beim Umbau: {z:.1} dB");
}

#[test]
fn blockgroesse_aendert_das_ergebnis_nicht() {
    let fs = 44_100.0;
    let n = 16_384;
    let mut e = eq(&[
        band(EqTyp::Glocke, 3000.0, 6.0, 2.0, 12),
        band(EqTyp::HoehenRegal, 8000.0, -4.0, 0.71, 24),
        band(EqTyp::Glocke, 500.0, 0.0, 1.0, 12),
        band(EqTyp::Hochpass, 60.0, 0.0, 0.71, 24),
    ]);
    e.baender[2].dynamik_db = -9.0;
    e.baender[2].schwelle_auto = false;
    e.baender[2].schwelle_db = -40.0;
    let lauf = |block: usize| -> (Vec<f32>, Vec<f32>) {
        let (g, mut inst) = instanz(&e, fs);
        let mut e = e.clone();
        let mut l = rauschen(n, 0.5, 7);
        let mut r = rauschen(n, 0.5, 8);
        let mut pos = 0;
        while pos < n {
            // Einstellungen ändern sich alle 1024 Samples (zur selben Zeit bei jeder Blockgröße)
            if pos % 1024 == 0 {
                let i = pos / 1024;
                e.baender[0].gain_db = 6.0 - i as f64;
                e.baender[1].frequenz = 8000.0 - 300.0 * i as f64;
                e.baender[3].an = i % 4 != 2;
                e.ausgang_db = -(i as f64) * 0.5;
                g.abgleichen(&EigenGeraet::KanalEq(e.clone()));
            }
            let bis = (pos + block).min(n).min((pos / 1024 + 1) * 1024);
            inst.prozess(&mut l[pos..bis], &mut r[pos..bis], None);
            pos = bis;
        }
        (l, r)
    };
    let bezug = lauf(512);
    for block in [1, 7, 16, 64, 100, 333] {
        assert!(lauf(block) == bezug, "Blockgröße {block} rechnet anders als 512");
    }
}

#[test]
fn einrasten_setzt_alles_sofort_und_die_automation_greift() {
    let fs = 48_000.0;
    let mut e = eq(&[band(EqTyp::Glocke, 1000.0, 12.0, 1.0, 12)]);
    e.ausgang_db = -6.0;
    // neue Instanz: vom ersten Sample an eingeschwungene Einstellungen (keine Blende, kein Gleiten)
    let (_g, mut inst) = instanz(&e, fs);
    let ein = messung::sinus(1000.0, fs, 0.1, 9600);
    let (mut l, mut r) = (ein.clone(), ein.clone());
    durchlauf(&mut inst, &mut l, &mut r, None, 64);
    let h = messung::uebertragung(&ein[4800..], &l[4800..], 1000.0, fs);
    assert!((h.db() - 6.0).abs() < 0.01, "{}", h.db());
    // schon die ersten 5 ms haben den vollen Pegel (das Filter schwingt in etwa 1 ms ein)
    assert!(messung::spitze(&l[48..240]) > 0.1 * 1.9, "{}", messung::spitze(&l[48..240]));
    // Automation: normierter Wert über die Parameter-ID
    let b = osynth_modell::param_bereich(osynth_modell::EigenArt::KanalEq, eq_param::band(0, eq_param::GAIN)).unwrap();
    inst.parameter_normiert(eq_param::band(0, eq_param::GAIN), b.normiert(-12.0));
    let (mut l, mut r) = (ein.clone(), ein.clone());
    durchlauf(&mut inst, &mut l, &mut r, None, 64);
    let h = messung::uebertragung(&ein[4800..], &l[4800..], 1000.0, fs);
    assert!((h.db() + 18.0).abs() < 0.01, "nach Automation: {}", h.db());
}
