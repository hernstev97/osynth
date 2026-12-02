//! Lautheitsmessung des Limiters gegen die erzeugbaren Prüfsignale aus EBU Tech 3341 (Lautheit,
//! wahre Spitze) und EBU Tech 3342 (Lautheitsbereich), mit deren Toleranzen.
//!
//! Alle Prüfsignale sind Stereo-Sinus bei 1 kHz, beide Kanäle gleich; der Pegel in dBFS ist
//! der Spitzenwert je Kanal. Ein solcher Ton mit −23 dBFS hat −23,0 LUFS. Nicht erzeugbar sind
//! die Fälle mit echtem Programm (3341: 7 und 8; 3342: 5 und 6), der 5.0-Fall (3341: 6) und die
//! Spitzenfälle 20 bis 23 (sie brauchen die Dateien der EBU).
use osynth_geraete::limiter::lautheit::{KEINE, Lautheitsmesser};
use osynth_geraete::limiter::spitzen::{Zwischenspitze, wahre_spitze_anhang2};
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::{EigenGeraet, LimiterEinstellung};
use std::f64::consts::TAU;

const FS: f64 = 48_000.0;

/// Stücke `(Pegel dBFS, Dauer s)` hintereinander als 1-kHz-Ton; Pegel unter −200: Stille.
fn folge(stuecke: &[(f64, f64)]) -> Vec<f64> {
    let mut aus = Vec::new();
    for (pegel, dauer) in stuecke {
        let a = if *pegel < -200.0 { 0.0 } else { 10f64.powf(pegel / 20.0) };
        let start = aus.len();
        for n in 0..(dauer * FS).round() as usize {
            aus.push(a * (TAU * 1000.0 / FS * (start + n) as f64).sin());
        }
    }
    aus
}

struct Lauf {
    m: Lautheitsmesser,
    /// momentan und Kurzzeit nach jedem Teilblock: (Zeit s, M, S)
    verlauf: Vec<(f64, f32, f32)>,
}

fn messen(x: &[f64]) -> Lauf {
    let mut m = Lautheitsmesser::neu(FS);
    let mut verlauf = Vec::new();
    for (n, v) in x.iter().enumerate() {
        if m.schritt(*v, *v) {
            verlauf.push(((n + 1) as f64 / FS, m.werte().momentan, m.werte().kurzzeit));
        }
    }
    Lauf { m, verlauf }
}

fn nah(wert: f32, soll: f64, toleranz: f64, was: &str) {
    assert!((wert as f64 - soll).abs() <= toleranz, "{was}: {wert:.3} statt {soll} ± {toleranz}");
}

#[test]
fn tech3341_fall_1_und_2_pegel() {
    for (fall, pegel) in [(1, -23.0), (2, -33.0)] {
        let l = messen(&folge(&[(pegel, 20.0)]));
        let w = l.m.werte();
        nah(w.momentan, pegel, 0.1, &format!("Fall {fall}: momentan"));
        nah(w.kurzzeit, pegel, 0.1, &format!("Fall {fall}: Kurzzeit"));
        nah(w.integriert, pegel, 0.1, &format!("Fall {fall}: integriert"));
        nah(w.momentan_max, pegel, 0.1, &format!("Fall {fall}: Höchstwert momentan"));
        nah(w.kurzzeit_max, pegel, 0.1, &format!("Fall {fall}: Höchstwert Kurzzeit"));
        assert!((w.sekunden - 20.0).abs() < 0.02);
        // je Kanal allein 3,01 dB weniger
        nah(w.kanal_momentan[0], pegel - 3.01, 0.1, "links allein");
        nah(w.kanal_momentan[1], pegel - 3.01, 0.1, "rechts allein");
    }
}

#[test]
fn tech3341_fall_3_bis_5_tore() {
    // 3: relatives Tor
    let l = messen(&folge(&[(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)]));
    nah(l.m.werte().integriert, -23.0, 0.1, "Fall 3: integriert");
    // 4: absolutes Tor
    let l = messen(&folge(&[(-72.0, 10.0), (-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0), (-72.0, 10.0)]));
    nah(l.m.werte().integriert, -23.0, 0.1, "Fall 4: integriert");
    // 5: zwei Pegel, die beide über dem relativen Tor liegen
    let l = messen(&folge(&[(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)]));
    nah(l.m.werte().integriert, -23.0, 0.1, "Fall 5: integriert");
    // Gegenprobe: ohne Tore läge Fall 3 bei −23,7 (Leistungsmittel über alles)
    let ohne_tor = 10.0 * ((60.0 * 10f64.powf(-2.3) + 20.0 * 10f64.powf(-3.6)) / 80.0).log10();
    assert!(ohne_tor < -23.5);
}

#[test]
fn tech3341_fall_9_und_10_kurzzeit() {
    // 9: fünfmal 1,34 s bei −20 und 1,66 s bei −30: Kurzzeit steht nach 3 s bei −23,0
    let stueck = [(-20.0, 1.34), (-30.0, 1.66)];
    let alle: Vec<(f64, f64)> = (0..5).flat_map(|_| stueck).collect();
    let l = messen(&folge(&alle));
    for (zeit, _, s) in &l.verlauf {
        if *zeit >= 3.0 {
            nah(*s, -23.0, 0.1, &format!("Fall 9: Kurzzeit bei {zeit:.2} s"));
        }
    }
    // 10: 3 s Ton bei −23, an 20 Lagen um je 150 ms versetzt: Höchstwert der Kurzzeit −23,0
    for i in 0..20 {
        let vor = i as f64 * 0.15 + 0.001 * i as f64;
        let l = messen(&folge(&[(-999.0, vor), (-23.0, 3.0), (-999.0, 1.0)]));
        nah(l.m.werte().kurzzeit_max.max(l.verlauf.iter().fold(KEINE, |m, v| m.max(v.2))), -23.0, 0.1, &format!("Fall 10, Lage {i}"));
    }
}

#[test]
fn tech3341_fall_12_und_13_momentan() {
    // 12: 25-mal 0,18 s bei −20 und 0,22 s bei −30: momentan steht nach 1 s bei −23,0
    let alle: Vec<(f64, f64)> = (0..25).flat_map(|_| [(-20.0, 0.18), (-30.0, 0.22)]).collect();
    let l = messen(&folge(&alle));
    for (zeit, m, _) in &l.verlauf {
        if *zeit >= 1.0 {
            nah(*m, -23.0, 0.1, &format!("Fall 12: momentan bei {zeit:.2} s"));
        }
    }
    // 13: 0,4 s Ton bei −23, an 20 Lagen um je 20 ms (und krumme Bruchteile) versetzt
    for i in 0..20 {
        let vor = 0.1 + i as f64 * 0.02 + 0.0013 * i as f64;
        let l = messen(&folge(&[(-999.0, vor), (-23.0, 0.4), (-999.0, 1.0)]));
        let hoch = l.verlauf.iter().fold(KEINE, |m, v| m.max(v.1));
        nah(hoch, -23.0, 0.1, &format!("Fall 13, Lage {i}"));
        nah(l.m.werte().momentan_max, -23.0, 0.1, &format!("Fall 13, Lage {i}: Höchstwert"));
    }
}

#[test]
fn tech3341_fall_15_bis_19_wahre_spitze() {
    // (Fall, Frequenz als Bruchteil der Abtastrate, Phase in Grad, Amplitude, Soll in dBTP)
    let faelle = [(15, 0.25, 0.0, 0.5, -6.0), (16, 0.25, 45.0, 0.5, -6.0), (17, 1.0 / 6.0, 60.0, 0.5, -6.0), (18, 0.125, 67.5, 0.5, -6.0), (19, 0.25, 45.0, 1.41, 3.0)];
    for (fall, f, phase, amplitude, soll) in faelle {
        // weich eingeblendet (20 ms): ein harter Einsatz mitten in der Schwingung ist ein Sprung
        // und hätte selbst Spitzen zwischen den Samples
        let x: Vec<f32> = (0..48_000)
            .map(|n| {
                let blende = if n < 960 { 0.5 - 0.5 * (std::f64::consts::PI * n as f64 / 960.0).cos() } else { 1.0 };
                (blende * amplitude * (TAU * f * n as f64 + phase / 360.0 * TAU).sin()) as f32
            })
            .collect();
        // Detektor des Limiters
        let mut z = Zwischenspitze::neu();
        let tp = 20.0 * x.iter().fold(0.0f64, |m, v| m.max(z.schritt(*v as f64))).log10();
        // Toleranz der EBU: +0,2 / −0,4 dB
        assert!(tp <= soll + 0.2 + 0.03 && tp >= soll - 0.4, "Fall {fall}: Detektor {tp:.3} dBTP statt {soll}");
        let anhang = 20.0 * wahre_spitze_anhang2(&x).log10();
        assert!(anhang <= soll + 0.2 + 0.03 && anhang >= soll - 0.4, "Fall {fall}: Anhang 2 {anhang:.3} dBTP statt {soll}");
        // Anzeige des Limiters, wenn er nichts begrenzt (Deckel 0 dB; nur Fälle unter dem Deckel)
        if amplitude < 1.0 {
            let g = Geteilt::neu(&EigenGeraet::Limiter(LimiterEinstellung { deckel_db: 0.0, ..Default::default() }));
            let mut inst = Instanz::neu(g.clone(), FS, 512);
            let (mut l, mut r) = (x.clone(), x.clone());
            for (a, b) in l.chunks_mut(512).zip(r.chunks_mut(512)) {
                inst.prozess(a, b, None);
            }
            let gezeigt = g.anzeige.limiter.wahre_spitze_hoechst_db.lesen() as f64;
            assert!(gezeigt <= soll + 0.23 && gezeigt >= soll - 0.4, "Fall {fall}: Anzeige {gezeigt:.3} dBTP statt {soll}");
        }
    }
}

#[test]
fn tech3342_fall_1_bis_4_lautheitsbereich() {
    let faelle: [(u32, &[(f64, f64)], f64); 4] = [
        (1, &[(-20.0, 20.0), (-30.0, 20.0)], 10.0),
        (2, &[(-20.0, 20.0), (-15.0, 20.0)], 5.0),
        (3, &[(-40.0, 20.0), (-20.0, 20.0)], 20.0),
        (4, &[(-50.0, 20.0), (-35.0, 20.0), (-20.0, 20.0), (-35.0, 20.0), (-50.0, 20.0)], 15.0),
    ];
    for (fall, stuecke, soll) in faelle {
        let l = messen(&folge(stuecke));
        nah(l.m.werte().bereich_lu, soll, 1.0, &format!("Tech 3342 Fall {fall}: Lautheitsbereich"));
        // die Grenzen des Bereichs: bei diesen Folgen der leiseste und der lauteste Pegel über
        // dem Tor (20 LU unter dem Mittel); ihre Differenz ist der Bereich
        let w = l.m.werte();
        let laut = stuecke.iter().map(|s| s.0).fold(f64::MIN, f64::max);
        nah(w.bereich_bis, laut, 0.5, &format!("Tech 3342 Fall {fall}: obere Grenze"));
        nah(w.bereich_von, laut - soll, 1.0, &format!("Tech 3342 Fall {fall}: untere Grenze"));
        assert!((w.bereich_bis - w.bereich_von - w.bereich_lu).abs() < 1e-4);
    }
}

#[test]
fn stille_zuruecksetzen_und_andere_abtastraten() {
    // Stille: keine Lautheit, nichts im Tor
    let l = messen(&vec![0.0; 96_000]);
    assert_eq!(l.m.werte().momentan, KEINE);
    assert_eq!(l.m.werte().integriert, KEINE);
    assert_eq!(l.m.werte().bereich_lu, 0.0);
    assert_eq!((l.m.werte().bereich_von, l.m.werte().bereich_bis), (KEINE, KEINE));
    // Zurücksetzen beginnt die integrierte Messung neu
    let mut m = Lautheitsmesser::neu(FS);
    for v in folge(&[(-10.0, 5.0)]) {
        m.schritt(v, v);
    }
    nah(m.werte().integriert, -10.0, 0.1, "vor dem Zurücksetzen");
    m.zuruecksetzen();
    assert_eq!(m.werte().integriert, KEINE);
    for v in folge(&[(-30.0, 5.0)]) {
        m.schritt(v, v);
    }
    nah(m.werte().integriert, -30.0, 0.1, "nach dem Zurücksetzen");
    nah(m.werte().momentan_max, -30.0, 0.1, "Höchstwert nach dem Zurücksetzen");
    // 44,1 und 96 kHz messen denselben Ton gleich
    for fs in [44_100.0, 96_000.0] {
        let mut m = Lautheitsmesser::neu(fs);
        for n in 0..(fs as usize * 5) {
            let v = 10f64.powf(-23.0 / 20.0) * (TAU * 1000.0 / fs * n as f64).sin();
            m.schritt(v, v);
        }
        nah(m.werte().integriert, -23.0, 0.1, &format!("{fs} Hz"));
    }
    // nur ein Kanal: 3,01 LU weniger
    let mut m = Lautheitsmesser::neu(FS);
    for v in folge(&[(-23.0, 5.0)]) {
        m.schritt(v, 0.0);
    }
    nah(m.werte().integriert, -26.01, 0.1, "ein Kanal");
    // ein NaN vergiftet die Messung nicht für immer
    let mut m = Lautheitsmesser::neu(FS);
    m.schritt(f64::NAN, 0.0);
    for v in folge(&[(-23.0, 5.0)]) {
        m.schritt(v, v);
    }
    nah(m.werte().kurzzeit, -23.0, 0.1, "nach NaN");
}
