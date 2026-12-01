//! Die Fälle der Prüfreihe: welches Prüfgerät, auf welchem Weg, mit welchem Testsignal.
use crate::aufnahme::{Abschnitt, PegelSegment, Plan, TonSegment};
use crate::referenz::Referenz;

/// Wie das Prüfgerät gerechnet wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weg {
    /// Prüf-Plugin (CLAP) im Plugin-Prozess: der Weg, den auch fremde Plugins nehmen
    Plugin,
    /// im selben Programm, ohne Plugin-Prozess
    Programm,
    /// Plugin-Prozess ohne Plugin (nur Durchleitung)
    Echo,
}

impl Weg {
    pub fn kurz(self) -> &'static str {
        match self {
            Weg::Plugin => "plugin",
            Weg::Programm => "programm",
            Weg::Echo => "echo",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pruefall {
    /// Abschnitt der Toleranzen (1 Durchleitung … 5 Kompressor)
    pub gruppe: u8,
    /// Ordner unterhalb der Gruppe, zugleich Name des Falls
    pub name: String,
    pub referenz: Referenz,
    pub weg: Weg,
    pub abtastrate: u32,
    pub plan: Plan,
}

pub const RATEN: [u32; 3] = [44_100, 48_000, 96_000];
pub const TON_FENSTER: usize = 65_536;

pub fn plan_impuls(fs: u32) -> Plan {
    Plan::Impuls { vorlauf: 64, hoehe: 0.25, laenge: 2 * fs as usize }
}

/// Impulsplan für eine Glocke: Das Fenster muss so lang sein, dass die Antwort abgeklungen ist.
/// Die Pole einer Glocke mit Anhebung haben die Güte Q · A (A = 10^(gain/40)), ihre
/// Zeitkonstante ist Q · A / (π · f0). 20 Zeitkonstanten, mindestens 2 s.
pub fn plan_impuls_glocke(fs: u32, f0: f64, q: f64, gain_db: f64) -> Plan {
    let tau = q * 10f64.powf(gain_db / 40.0) / (std::f64::consts::PI * f0);
    let sekunden = (20.0 * tau).ceil().max(2.0);
    Plan::Impuls { vorlauf: 64, hoehe: 0.25, laenge: (sekunden * fs as f64) as usize }
}

pub fn plan_sweep(fs: u32) -> Plan {
    let fs_u = fs as usize;
    Plan::Sweep { vorlauf: fs_u / 10, dauer: 4 * fs_u, f_start: 10.0, f_ende: 0.49 * fs as f64, amplitude: 0.25, blende: fs_u / 100, nachlauf: 2 * fs_u }
}

/// Nächste ungerade Zahl zu f·M/fs (mindestens 1).
pub fn ton_bin(f: f64, fs: u32) -> usize {
    let x = f * TON_FENSTER as f64 / fs as f64;
    let k = (2.0 * ((x - 1.0) / 2.0 + 0.5).floor() + 1.0).max(1.0);
    k as usize
}

/// Töne nacheinander: je (Frequenz, Amplitude) ein Segment, Einschwingen ein Fenster.
pub fn plan_ton(fs: u32, toene: &[(f64, f64)]) -> Plan {
    let m = TON_FENSTER;
    let segmente = toene
        .iter()
        .enumerate()
        .map(|(i, &(f, a))| TonSegment { start: i * (2 * m + m / 2), einschwingen: m, bin: ton_bin(f, fs), amplitude: a, blende: fs as usize / 100 })
        .collect();
    Plan::Ton { fenster: m, segmente }
}

fn auf_vielfaches(n: f64, v: usize) -> usize {
    ((n / v as f64).ceil() as usize).max(1) * v
}

/// Kennlinie von `von` bis `bis` dBFS in Schritten, Pegel aufsteigend, Segmente ohne Lücke.
pub fn plan_kennlinie(fs: u32, periode: usize, von_dbfs: f64, bis_dbfs: f64, schritt_db: f64, einschwingen_s: f64, fenster_s: f64) -> Plan {
    let ein = auf_vielfaches(einschwingen_s * fs as f64, 2 * periode);
    let fen = auf_vielfaches(fenster_s * fs as f64, 2 * periode);
    let n = ((bis_dbfs - von_dbfs) / schritt_db + 0.5).floor() as usize + 1;
    let segmente = (0..n)
        .map(|i| PegelSegment { start: i * (ein + fen), einschwingen: ein, fenster: fen, amplitude: 10f64.powf((von_dbfs + i as f64 * schritt_db) / 20.0) })
        .collect();
    Plan::Kennlinie { periode, segmente }
}

/// Pegelsprünge: je Pegel ein Abschnitt der angegebenen Dauer.
pub fn plan_sprung(fs: u32, periode: usize, pegel_dbfs: &[f64], dauer_s: &[f64]) -> Plan {
    let mut start = 0;
    let abschnitte = pegel_dbfs
        .iter()
        .zip(dauer_s)
        .map(|(&p, &d)| {
            let laenge = auf_vielfaches(d * fs as f64, periode);
            let a = Abschnitt { start, laenge, amplitude: 10f64.powf(p / 20.0) };
            start += laenge;
            a
        })
        .collect();
    Plan::Sprung { periode, abschnitte }
}

/// Periode des Kompressor-Prüftons in Samples: rund 1 kHz.
pub fn komp_periode(fs: u32) -> usize {
    if fs > 60_000 { 96 } else { 48 }
}

fn zahl(x: f64) -> String {
    let s = if x == x.trunc() { format!("{x:.0}") } else { format!("{x}") };
    s.replace('.', "p").replace('-', "m")
}

fn vorzeichen(x: f64) -> String {
    if x >= 0.0 { format!("+{}", zahl(x)) } else { format!("-{}", zahl(-x)) }
}

/// Alle Fälle. `schnell` nimmt eine kleine Auswahl (für einen kurzen Probelauf).
pub fn alle(schnell: bool) -> Vec<Pruefall> {
    let mut f = Vec::new();
    let raten: &[u32] = if schnell { &[48_000] } else { &RATEN };

    // 1. Durchleitung
    for &fs in raten {
        for weg in [Weg::Echo, Weg::Plugin, Weg::Programm] {
            f.push(Pruefall { gruppe: 1, name: format!("durch_impuls_{}_{fs}", weg.kurz()), referenz: Referenz::Durch, weg, abtastrate: fs, plan: plan_impuls(fs) });
            f.push(Pruefall { gruppe: 1, name: format!("durch_sweep_{}_{fs}", weg.kurz()), referenz: Referenz::Durch, weg, abtastrate: fs, plan: plan_sweep(fs) });
        }
        let pegel = [0.0, -20.0, -40.0, -60.0];
        let toene: Vec<(f64, f64)> = pegel.iter().map(|&p| (997.0, 10f64.powf(p / 20.0))).collect();
        f.push(Pruefall { gruppe: 1, name: format!("durch_ton_plugin_{fs}"), referenz: Referenz::Durch, weg: Weg::Plugin, abtastrate: fs, plan: plan_ton(fs, &toene) });
    }

    // 2. Verzögerung
    for &fs in raten {
        for n in [1u32, 64, 1000, 4097] {
            f.push(Pruefall { gruppe: 2, name: format!("verzoegerung_{n}_impuls_{fs}"), referenz: Referenz::Verzoegerung { samples: n }, weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs) });
        }
        f.push(Pruefall { gruppe: 2, name: format!("verzoegerung_64_sweep_{fs}"), referenz: Referenz::Verzoegerung { samples: 64 }, weg: Weg::Plugin, abtastrate: fs, plan: plan_sweep(fs) });
        f.push(Pruefall { gruppe: 2, name: format!("verzoegerung_1000_programm_{fs}"), referenz: Referenz::Verzoegerung { samples: 1000 }, weg: Weg::Programm, abtastrate: fs, plan: plan_impuls(fs) });
    }

    // 3. Filter
    let glocken_f: &[f64] = if schnell { &[100.0, 1000.0, 15000.0] } else { &[30.0, 100.0, 1000.0, 5000.0, 15000.0] };
    let glocken_qg: &[(f64, f64)] = if schnell { &[(1.0, 6.0), (10.0, -18.0)] } else { &[(0.5, 6.0), (1.0, -6.0), (1.0, 6.0), (4.0, 18.0), (10.0, -18.0), (10.0, 18.0)] };
    let shelf_f: &[f64] = if schnell { &[1000.0] } else { &[80.0, 1000.0, 8000.0] };
    let shelf_g: &[f64] = if schnell { &[-12.0, 6.0] } else { &[-12.0, -6.0, 6.0, 12.0] };
    let pass_f: &[f64] = if schnell { &[200.0, 12000.0] } else { &[30.0, 200.0, 2000.0, 12000.0] };
    for &fs in raten {
        for &f0 in glocken_f {
            for &(q, g) in glocken_qg {
                f.push(Pruefall {
                    gruppe: 3,
                    name: format!("glocke_{}hz_q{}_{}db_{fs}", zahl(f0), zahl(q), vorzeichen(g)),
                    referenz: Referenz::Glocke { f0, q, gain_db: g },
                    weg: Weg::Plugin,
                    abtastrate: fs,
                    plan: plan_impuls_glocke(fs, f0, q, g),
                });
            }
        }
        for &f0 in shelf_f {
            for &g in shelf_g {
                let q = std::f64::consts::FRAC_1_SQRT_2;
                f.push(Pruefall { gruppe: 3, name: format!("tiefenshelf_{}hz_{}db_{fs}", zahl(f0), vorzeichen(g)), referenz: Referenz::TiefenShelf { f0, q, gain_db: g }, weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs) });
                f.push(Pruefall { gruppe: 3, name: format!("hoehenshelf_{}hz_{}db_{fs}", zahl(f0), vorzeichen(g)), referenz: Referenz::HoehenShelf { f0, q, gain_db: g }, weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs) });
            }
        }
        for &f0 in pass_f {
            for ordnung in [1u32, 2, 4, 8] {
                f.push(Pruefall { gruppe: 3, name: format!("hochpass_{}hz_o{ordnung}_{fs}", zahl(f0)), referenz: Referenz::Hochpass { f0, ordnung }, weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs) });
                f.push(Pruefall { gruppe: 3, name: format!("tiefpass_{}hz_o{ordnung}_{fs}", zahl(f0)), referenz: Referenz::Tiefpass { f0, ordnung }, weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs) });
            }
        }
        // dieselbe Glocke über den Sweep und ohne Plugin-Prozess
        let g = Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 6.0 };
        f.push(Pruefall { gruppe: 3, name: format!("glocke_1000hz_q1_+6db_sweep_{fs}"), referenz: g.clone(), weg: Weg::Plugin, abtastrate: fs, plan: plan_sweep(fs) });
        f.push(Pruefall { gruppe: 3, name: format!("glocke_1000hz_q1_+6db_programm_{fs}"), referenz: g, weg: Weg::Programm, abtastrate: fs, plan: plan_impuls(fs) });
    }

    // 4. Verzerrer
    let ton_f: &[f64] = if schnell { &[1000.0, 5000.0] } else { &[100.0, 1000.0, 5000.0, 10000.0] };
    let geraete: Vec<(&str, Referenz, [f64; 3])> = vec![
        ("kubik", Referenz::Kubik, [0.1, 0.5, 1.0]),
        ("clip", Referenz::Clip { schwelle: 0.5 }, [0.25, 0.75, 1.0]),
        ("tanh1", Referenz::Tanh { drive: 1.0 }, [0.1, 0.5, 1.0]),
        ("tanh4", Referenz::Tanh { drive: 4.0 }, [0.1, 0.5, 1.0]),
    ];
    for &fs in raten {
        for (n, r, amp) in &geraete {
            let toene: Vec<(f64, f64)> = ton_f.iter().flat_map(|&fr| amp.iter().map(move |&a| (fr, a))).collect();
            f.push(Pruefall { gruppe: 4, name: format!("{n}_ton_{fs}"), referenz: r.clone(), weg: Weg::Plugin, abtastrate: fs, plan: plan_ton(fs, &toene) });
        }
    }

    // 5. Kompressor: (Schwelle, Ratio, Knie, Attack, Release)
    let komp: &[(f64, f64, f64, f64, f64)] = if schnell {
        &[(-30.0, 4.0, 6.0, 0.001, 0.05), (-18.0, 20.0, 0.0, 0.010, 0.1)]
    } else {
        &[(-30.0, 2.0, 0.0, 0.010, 0.1), (-30.0, 4.0, 6.0, 0.001, 0.05), (-18.0, 4.0, 12.0, 0.010, 0.5), (-18.0, 20.0, 0.0, 0.001, 0.05), (-30.0, 20.0, 6.0, 0.1, 0.5), (-18.0, 2.0, 12.0, 0.1, 0.1)]
    };
    for &fs in raten {
        let p = komp_periode(fs);
        for &(t, r, w, att, rel) in komp {
            let geraet = Referenz::Kompressor { schwelle_db: t, ratio: r, knie_db: w, attack_s: att, release_s: rel, aufholung_db: 3.0, periode: p as u32 };
            let kurz = format!("komp_t{}_r{}_k{}_a{}ms_r{}ms", zahl(-t), zahl(r), zahl(w), zahl(att * 1000.0), zahl(rel * 1000.0));
            // Pegel steigen: es wirkt die Attack-Zeit. 20 Zeitkonstanten, mindestens 50 ms.
            let ein = (20.0 * att).max(0.05);
            f.push(Pruefall { gruppe: 5, name: format!("{kurz}_kennlinie_{fs}"), referenz: geraet.clone(), weg: Weg::Plugin, abtastrate: fs, plan: plan_kennlinie(fs, p, -60.0, 0.0, 2.0, ein, 0.1) });
            let hoch = (20.0 * att).max(0.1);
            let tief = (20.0 * rel).max(0.1);
            f.push(Pruefall { gruppe: 5, name: format!("{kurz}_sprung_{fs}"), referenz: geraet, weg: Weg::Plugin, abtastrate: fs, plan: plan_sprung(fs, p, &[-40.0, -6.0, -40.0], &[0.1, hoch, tief]) });
        }
        // Treppe über mehrere Pegel
        let geraet = Referenz::Kompressor { schwelle_db: -30.0, ratio: 4.0, knie_db: 6.0, attack_s: 0.005, release_s: 0.05, aufholung_db: 0.0, periode: p as u32 };
        f.push(Pruefall { gruppe: 5, name: format!("komp_treppe_{fs}"), referenz: geraet, weg: Weg::Plugin, abtastrate: fs, plan: plan_sprung(fs, p, &[-40.0, -20.0, -10.0, 0.0, -10.0, -20.0, -40.0], &[0.1, 0.2, 0.2, 0.2, 1.0, 1.0, 1.0]) });
    }
    f
}
