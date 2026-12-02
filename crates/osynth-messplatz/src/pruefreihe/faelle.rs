//! Die Fälle der Prüfreihe: welches Prüfgerät, auf welchem Weg, mit welchem Testsignal.
use crate::aufnahme::{Abschnitt, Ausgaenge, Ausloeser, AusloeserKanal, AusloeserZiel, Eingang, Kanaele, PegelSegment, Plan, QuellAbschnitt, Quelle, TonSegment, Ziel};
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
    /// Kanal-Weg des Testsignals (Verfahren, Abschnitt „Kanäle“)
    pub kanaele: Option<Kanaele>,
    /// Frequenzgang: Abweichung von 0 dB und der reinen Verzögerung mitmessen
    pub neutral: bool,
    /// Summe mehrerer Messungen: Diese Geräte werden einzeln gemessen und ihre Antworten
    /// addiert; `referenz` beschreibt dann das Gerät, das der Summe entspricht
    pub summe: Vec<Referenz>,
}

impl Pruefall {
    /// Grundwerte für die Felder, die die meisten Fälle nicht brauchen.
    pub fn leer() -> Pruefall {
        Pruefall { gruppe: 0, name: String::new(), referenz: Referenz::Durch, weg: Weg::Programm, abtastrate: 48_000, plan: Plan::Impuls { vorlauf: 0, hoehe: 1.0, laenge: 1 }, kanaele: None, neutral: false, summe: Vec::new() }
    }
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

/// Band-Messung: Messton mit Periode `periode` und Amplitude `amplitude`, Auslöser nach
/// `ausloeser` mit den Pegeln `pegel_dbfs` (unter −200 dBFS heißt: aus) über die Dauern
/// `dauer_s`. Ohne `fenster` ist das Fenster der Demodulation eine Periode des Messtons, bei
/// einem Auslöser anderer Frequenz im Hauptsignal das kleinste gemeinsame Vielfache beider
/// Perioden. Jeder Abschnitt wird auf ganze Perioden beider Töne aufgerundet.
pub fn plan_band(fs: u32, periode: usize, amplitude: f64, ausloeser: Ausloeser, fenster: Option<usize>, pegel_dbfs: &[f64], dauer_s: &[f64]) -> Plan {
    let raster = crate::signal::kgv(periode, ausloeser.periode).max(1);
    let fenster = fenster.unwrap_or(if ausloeser.ziel == AusloeserZiel::Haupt && ausloeser.periode != periode { raster } else { periode });
    let mut start = 0;
    let abschnitte = pegel_dbfs
        .iter()
        .zip(dauer_s)
        .map(|(&p, &d)| {
            let laenge = auf_vielfaches((d * fs as f64).max(2.0 * fenster as f64), raster);
            let a = Abschnitt { start, laenge, amplitude: if p <= -200.0 { 0.0 } else { 10f64.powf(p / 20.0) } };
            start += laenge;
            a
        })
        .collect();
    Plan::Band { periode, amplitude, ausloeser, fenster, abschnitte }
}

/// Sinus-Quelle für die Spitzenmessung: fs · zaehler / nenner mit Anfangsphase, 10 ms Blende,
/// davor und danach 100 ms Stille.
pub fn quelle_sinus(fs: u32, zaehler: usize, nenner: usize, phase_grad: f64, amplitude: f64, dauer_s: f64) -> Quelle {
    let f = fs as usize;
    Quelle::Sinus { vorlauf: f / 10, zaehler, nenner, phase_grad, blende: f / 100, abschnitte: vec![QuellAbschnitt { laenge: (dauer_s * fs as f64).round() as usize, amplitude_l: amplitude, amplitude_r: amplitude }], nachlauf: f / 10 }
}

/// Folge von 1-kHz-Tönen wie in EBU Tech 3341 und 3342: je (Pegel in dBFS, Dauer in s) ein
/// Abschnitt, das Ganze `wiederholungen`-mal. Beide Kanäle gleich, Phase durchgehend, ohne Blende.
pub fn quelle_ebu(fs: u32, toene: &[(f64, f64)], wiederholungen: usize) -> Quelle {
    let g = crate::signal::ggt(1000, fs as usize);
    let mut abschnitte = Vec::new();
    for _ in 0..wiederholungen.max(1) {
        for &(pegel, dauer) in toene {
            let a = 10f64.powf(pegel / 20.0);
            abschnitte.push(QuellAbschnitt { laenge: (dauer * fs as f64).round() as usize, amplitude_l: a, amplitude_r: a });
        }
    }
    Quelle::Sinus { vorlauf: 0, zaehler: 1000 / g, nenner: fs as usize / g, phase_grad: 0.0, blende: 0, abschnitte, nachlauf: 0 }
}

/// Aliasing-Profil: je Pegel alle Frequenzen (Pegel außen, Frequenzen innen), Fenster `fenster`,
/// Einschwingen ein Fenster. Der Punkt jedes Tons ist die nächste ungerade Zahl unter fenster/2.
pub fn plan_aliasprofil(fs: u32, fenster: usize, frequenzen_hz: &[f64], pegel_dbfs: &[f64]) -> Plan {
    let m = fenster;
    let groesster = (m / 2).saturating_sub(1).max(1);
    let mut segmente = Vec::new();
    for p in pegel_dbfs {
        let mut davor = 0usize;
        for f in frequenzen_hz {
            let x = f * m as f64 / fs as f64;
            let bin = ((2.0 * ((x - 1.0) / 2.0 + 0.5).floor() + 1.0).max(1.0) as usize).min(groesster);
            if bin == davor {
                continue; // zwei Frequenzen auf demselben Punkt
            }
            davor = bin;
            segmente.push(TonSegment { start: segmente.len() * (2 * m + m / 2), einschwingen: m, bin, amplitude: 10f64.powf(p / 20.0), blende: (fs as usize / 100).min(m) });
        }
    }
    Plan::Aliasprofil { fenster: m, segmente }
}

/// Frequenzen des Aliasing-Profils, wenn nichts anderes verlangt ist: Sechstel-Oktaven ab 1 kHz
/// bis 0,45 · fs, dazu 0,47 · fs und 0,49 · fs.
pub fn alias_frequenzen(fs: u32) -> Vec<f64> {
    let mut f = Vec::new();
    let mut i = 0;
    loop {
        let x = 1000.0 * 2f64.powf(i as f64 / 6.0);
        if x >= 0.45 * fs as f64 {
            break;
        }
        f.push(x);
        i += 1;
    }
    f.push(0.47 * fs as f64);
    f.push(0.49 * fs as f64);
    f
}

/// Zwei Töne gleichzeitig auf den Punkten, die `f_a` und `f_b` am nächsten liegen.
pub fn plan_zweiton(fs: u32, fenster: usize, f_a: f64, f_b: f64, amplitude_a: f64, amplitude_b: f64) -> Plan {
    let punkt = |f: f64| ((f * fenster as f64 / fs as f64 + 0.5).floor() as usize).clamp(1, fenster / 2 - 1);
    let (bin_a, mut bin_b) = (punkt(f_a), punkt(f_b));
    if bin_b == bin_a {
        bin_b = if bin_a + 1 < fenster / 2 { bin_a + 1 } else { bin_a - 1 };
    }
    Plan::Zweiton { fenster, einschwingen: fenster, blende: (fs as usize / 100).min(fenster), bin_a, bin_b, amplitude_a, amplitude_b }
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
            f.push(Pruefall { gruppe: 1, name: format!("durch_impuls_{}_{fs}", weg.kurz()), referenz: Referenz::Durch, weg, abtastrate: fs, plan: plan_impuls(fs), ..Pruefall::leer() });
            f.push(Pruefall { gruppe: 1, name: format!("durch_sweep_{}_{fs}", weg.kurz()), referenz: Referenz::Durch, weg, abtastrate: fs, plan: plan_sweep(fs), ..Pruefall::leer() });
        }
        let pegel = [0.0, -20.0, -40.0, -60.0];
        let toene: Vec<(f64, f64)> = pegel.iter().map(|&p| (997.0, 10f64.powf(p / 20.0))).collect();
        f.push(Pruefall { gruppe: 1, name: format!("durch_ton_plugin_{fs}"), referenz: Referenz::Durch, weg: Weg::Plugin, abtastrate: fs, plan: plan_ton(fs, &toene), ..Pruefall::leer() });
    }

    // 2. Verzögerung
    for &fs in raten {
        for n in [1u32, 64, 1000, 4097] {
            f.push(Pruefall { gruppe: 2, name: format!("verzoegerung_{n}_impuls_{fs}"), referenz: Referenz::Verzoegerung { samples: n }, weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs), ..Pruefall::leer() });
        }
        f.push(Pruefall { gruppe: 2, name: format!("verzoegerung_64_sweep_{fs}"), referenz: Referenz::Verzoegerung { samples: 64 }, weg: Weg::Plugin, abtastrate: fs, plan: plan_sweep(fs), ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 2, name: format!("verzoegerung_1000_programm_{fs}"), referenz: Referenz::Verzoegerung { samples: 1000 }, weg: Weg::Programm, abtastrate: fs, plan: plan_impuls(fs), ..Pruefall::leer() });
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
                    plan: plan_impuls_glocke(fs, f0, q, g), ..Pruefall::leer() });
            }
        }
        for &f0 in shelf_f {
            for &g in shelf_g {
                let q = std::f64::consts::FRAC_1_SQRT_2;
                f.push(Pruefall { gruppe: 3, name: format!("tiefenshelf_{}hz_{}db_{fs}", zahl(f0), vorzeichen(g)), referenz: Referenz::TiefenShelf { f0, q, gain_db: g }, weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs), ..Pruefall::leer() });
                f.push(Pruefall { gruppe: 3, name: format!("hoehenshelf_{}hz_{}db_{fs}", zahl(f0), vorzeichen(g)), referenz: Referenz::HoehenShelf { f0, q, gain_db: g }, weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs), ..Pruefall::leer() });
            }
        }
        for &f0 in pass_f {
            for ordnung in [1u32, 2, 4, 8] {
                f.push(Pruefall { gruppe: 3, name: format!("hochpass_{}hz_o{ordnung}_{fs}", zahl(f0)), referenz: Referenz::Hochpass { f0, ordnung }, weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs), ..Pruefall::leer() });
                f.push(Pruefall { gruppe: 3, name: format!("tiefpass_{}hz_o{ordnung}_{fs}", zahl(f0)), referenz: Referenz::Tiefpass { f0, ordnung }, weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs), ..Pruefall::leer() });
            }
        }
        // dieselbe Glocke über den Sweep und ohne Plugin-Prozess
        let g = Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 6.0 };
        f.push(Pruefall { gruppe: 3, name: format!("glocke_1000hz_q1_+6db_sweep_{fs}"), referenz: g.clone(), weg: Weg::Plugin, abtastrate: fs, plan: plan_sweep(fs), ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 3, name: format!("glocke_1000hz_q1_+6db_programm_{fs}"), referenz: g, weg: Weg::Programm, abtastrate: fs, plan: plan_impuls(fs), ..Pruefall::leer() });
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
            f.push(Pruefall { gruppe: 4, name: format!("{n}_ton_{fs}"), referenz: r.clone(), weg: Weg::Plugin, abtastrate: fs, plan: plan_ton(fs, &toene), ..Pruefall::leer() });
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
            f.push(Pruefall { gruppe: 5, name: format!("{kurz}_kennlinie_{fs}"), referenz: geraet.clone(), weg: Weg::Plugin, abtastrate: fs, plan: plan_kennlinie(fs, p, -60.0, 0.0, 2.0, ein, 0.1), ..Pruefall::leer() });
            let hoch = (20.0 * att).max(0.1);
            let tief = (20.0 * rel).max(0.1);
            f.push(Pruefall { gruppe: 5, name: format!("{kurz}_sprung_{fs}"), referenz: geraet, weg: Weg::Plugin, abtastrate: fs, plan: plan_sprung(fs, p, &[-40.0, -6.0, -40.0], &[0.1, hoch, tief]), ..Pruefall::leer() });
        }
        // Treppe über mehrere Pegel
        let geraet = Referenz::Kompressor { schwelle_db: -30.0, ratio: 4.0, knie_db: 6.0, attack_s: 0.005, release_s: 0.05, aufholung_db: 0.0, periode: p as u32 };
        f.push(Pruefall { gruppe: 5, name: format!("komp_treppe_{fs}"), referenz: geraet, weg: Weg::Plugin, abtastrate: fs, plan: plan_sprung(fs, p, &[-40.0, -20.0, -10.0, 0.0, -10.0, -20.0, -40.0], &[0.1, 0.2, 0.2, 0.2, 1.0, 1.0, 1.0]), ..Pruefall::leer() });
    }
    neue(&mut f, schnell, raten);
    f
}

/// Bandkompressor der Prüfreihe: Schwelle −30 dB, Ratio 4, Knie 6 dB.
pub fn bandkompressor(attack_s: f64, release_s: f64, periode: usize, kamm: usize, sidechain: bool) -> Referenz {
    Referenz::Bandkompressor { schwelle_db: -30.0, ratio: 4.0, knie_db: 6.0, attack_s, release_s, periode: periode as u32, kamm: kamm as u32, sidechain }
}

/// Periode des 50-Hz-Tons: durch 4 teilbar (bei 44,1 kHz deshalb 880 Samples = 50,1 Hz).
pub fn periode_50hz(fs: u32) -> usize {
    (fs as usize / 50) / 4 * 4
}

/// Impuls für die Messung der Weichen: Mittenfrequenz genau auf einem Punkt des Rasters.
pub fn weichen_f0(fs: u32) -> f64 {
    let Plan::Impuls { laenge, .. } = plan_impuls(fs) else { unreachable!() };
    let n = laenge.next_power_of_two() as f64;
    crate::runden(10.0 * 2f64.powf(320.0 / 48.0) * n / fs as f64) * fs as f64 / n
}

/// Die Fälle der Messarten ab Verfahren 8 (Gruppen 10 bis 16).
fn neue(f: &mut Vec<Pruefall>, schnell: bool, raten: &[u32]) {
    let lr = |ein| Some(Kanaele { ein, aus: Ausgaenge::Lr });
    let ms = |ein| Some(Kanaele { ein, aus: Ausgaenge::Ms });

    // 10. Zeitverhalten dynamischer Bänder
    for &fs in raten {
        let p = komp_periode(fs);
        // Auslöser bei einem Viertel der Messfrequenz im Hauptsignal; das Kammfilter des Geräts löscht den Messton
        let haupt = Ausloeser { periode: 4 * p, ziel: AusloeserZiel::Haupt, kanal: AusloeserKanal::Beide };
        f.push(Pruefall { gruppe: 10, name: format!("band_haupt_{fs}"), referenz: bandkompressor(0.05, 0.2, 4 * p, p, false), weg: Weg::Plugin, abtastrate: fs, plan: plan_band(fs, p, 0.5, haupt, None, &[-50.0, -16.0, -50.0], &[2.0, 1.0, 4.0]), ..Pruefall::leer() });
        // Auslöser an der Sidechain, gleiche Frequenz wie der Messton
        let neben = Ausloeser { periode: p, ziel: AusloeserZiel::Sidechain, kanal: AusloeserKanal::Beide };
        for weg in [Weg::Plugin, Weg::Programm] {
            f.push(Pruefall { gruppe: 10, name: format!("band_sidechain_{}_{fs}", weg.kurz()), referenz: bandkompressor(0.01, 0.1, p, 0, true), weg, abtastrate: fs, plan: plan_band(fs, p, 0.1, neben.clone(), None, &[-50.0, -10.0, -50.0], &[0.2, 0.3, 2.0]), ..Pruefall::leer() });
        }
        // der Messton selbst springt, bei 50 Hz
        let p50 = periode_50hz(fs);
        let selbst = Ausloeser { periode: p50, ziel: AusloeserZiel::Haupt, kanal: AusloeserKanal::Beide };
        f.push(Pruefall { gruppe: 10, name: format!("band_selbst_50hz_{fs}"), referenz: bandkompressor(0.1, 0.5, p50, 0, false), weg: Weg::Plugin, abtastrate: fs, plan: plan_band(fs, p50, 0.0, selbst, None, &[-40.0, -6.0, -40.0], &[0.5, 2.0, 10.0]), ..Pruefall::leer() });
    }

    // 11. Kanäle
    {
        let fs = 48_000;
        let glocke = Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 6.0 };
        for (name, k) in [("links", lr(Eingang::Links)), ("rechts", lr(Eingang::Rechts)), ("mitte_lr", lr(Eingang::Mitte)), ("mitte_ms", ms(Eingang::Mitte)), ("seite_ms", ms(Eingang::Seite))] {
            f.push(Pruefall { gruppe: 11, name: format!("kanal_{name}_glocke_{fs}"), referenz: glocke.clone(), weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs), kanaele: k, ..Pruefall::leer() });
        }
        let p = komp_periode(fs);
        let komp = Referenz::Kompressor { schwelle_db: -30.0, ratio: 4.0, knie_db: 6.0, attack_s: 0.01, release_s: 0.1, aufholung_db: 0.0, periode: p as u32 };
        f.push(Pruefall { gruppe: 11, name: format!("kanal_rechts_kennlinie_{fs}"), referenz: komp.clone(), weg: Weg::Plugin, abtastrate: fs, plan: plan_kennlinie(fs, p, -60.0, 0.0, 4.0, 0.2, 0.1), kanaele: lr(Eingang::Rechts), ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 11, name: format!("kanal_rechts_sprung_{fs}"), referenz: komp, weg: Weg::Plugin, abtastrate: fs, plan: plan_sprung(fs, p, &[-40.0, -6.0, -40.0], &[0.1, 0.2, 2.0]), kanaele: lr(Eingang::Rechts), ..Pruefall::leer() });
        // Auslöser nur links an der Sidechain: Das Gerät regelt je Kanal, rechts bleibt die Verstärkung 0 dB
        let neben = Ausloeser { periode: p, ziel: AusloeserZiel::Sidechain, kanal: AusloeserKanal::Links };
        f.push(Pruefall { gruppe: 11, name: format!("kanal_band_ausloeser_links_{fs}"), referenz: bandkompressor(0.01, 0.1, p, 0, true), weg: Weg::Plugin, abtastrate: fs, plan: plan_band(fs, p, 0.1, neben, None, &[-50.0, -10.0, -50.0], &[0.2, 0.3, 2.0]), kanaele: lr(Eingang::Mitte), ..Pruefall::leer() });
    }

    // 12. True Peak
    for &fs in raten {
        // (Name, Frequenz als Bruch von fs, Phase, Amplitude): die Töne aus EBU Tech 3341 (15 bis 19) und zwei weitere
        let toene: &[(&str, usize, usize, f64, f64)] = &[
            ("ebu15_fs4_0grad", 1, 4, 0.0, 0.5),
            ("ebu16_fs4_45grad", 1, 4, 45.0, 0.5),
            ("ebu17_fs6_60grad", 1, 6, 60.0, 0.5),
            ("ebu18_fs8_67p5grad", 1, 8, 67.5, 0.5),
            ("ebu19_fs4_45grad_laut", 1, 4, 45.0, 1.41),
            ("fs3_16_30grad", 3, 16, 30.0, 0.5),
            ("fs5_12_17grad", 5, 12, 17.0, 0.5),
        ];
        for &(name, z, n, phase, a) in if schnell { &toene[1..3] } else { toene } {
            f.push(Pruefall { gruppe: 12, name: format!("spitzen_{name}_{fs}"), referenz: Referenz::Durch, weg: Weg::Plugin, abtastrate: fs, plan: Plan::Spitzen { quelle: quelle_sinus(fs, z, n, phase, a, 0.5), deckel_dbtp: Some(-3.0) }, ..Pruefall::leer() });
        }
        let stille = fs as usize / 10;
        f.push(Pruefall { gruppe: 12, name: format!("spitzen_wechsel_{fs}"), referenz: Referenz::Durch, weg: Weg::Plugin, abtastrate: fs, plan: Plan::Spitzen { quelle: Quelle::Wechsel { vorlauf: stille, halb: 8, amplitude: 0.25, nachlauf: stille }, deckel_dbtp: Some(-6.0) }, ..Pruefall::leer() });
        // harter Clip bei ±0,5: der wahre Höchstwert liegt über der Clip-Grenze
        f.push(Pruefall { gruppe: 12, name: format!("spitzen_clip_{fs}"), referenz: Referenz::Clip { schwelle: 0.5 }, weg: Weg::Plugin, abtastrate: fs, plan: Plan::Spitzen { quelle: quelle_sinus(fs, 5, 32, 10.0, 1.0, 0.5), deckel_dbtp: Some(-6.0) }, ..Pruefall::leer() });
    }
    f.push(Pruefall { gruppe: 12, name: "spitzen_programm_48000".into(), referenz: Referenz::Durch, weg: Weg::Plugin, abtastrate: 48_000, plan: Plan::Spitzen { quelle: Quelle::Programm { laenge: if schnell { 4 } else { 16 } * 48_000, pegel_db: 0.0, saat: 1 }, deckel_dbtp: Some(-3.0) }, ..Pruefall::leer() });

    // 13. Lautheit: Fälle aus EBU Tech 3341 (1 bis 5, 9, 12) und Tech 3342 (1 bis 4)
    {
        // (Name, Töne als (Pegel in dBFS, Dauer in s), Wiederholungen)
        type EbuFall = (&'static str, Vec<(f64, f64)>, usize);
        let ebu: Vec<EbuFall> = vec![
            ("ebu3341_1", vec![(-23.0, 20.0)], 1),
            ("ebu3341_2", vec![(-33.0, 20.0)], 1),
            ("ebu3341_3", vec![(-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0)], 1),
            ("ebu3341_4", vec![(-72.0, 10.0), (-36.0, 10.0), (-23.0, 60.0), (-36.0, 10.0), (-72.0, 10.0)], 1),
            ("ebu3341_5", vec![(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)], 1),
            ("ebu3341_9", vec![(-20.0, 1.34), (-30.0, 1.66)], 5),
            ("ebu3341_12", vec![(-20.0, 0.18), (-30.0, 0.22)], 25),
            ("ebu3342_1", vec![(-20.0, 20.0), (-30.0, 20.0)], 1),
            ("ebu3342_2", vec![(-20.0, 20.0), (-15.0, 20.0)], 1),
            ("ebu3342_3", vec![(-40.0, 20.0), (-20.0, 20.0)], 1),
            ("ebu3342_4", vec![(-50.0, 20.0), (-35.0, 20.0), (-20.0, 20.0), (-35.0, 20.0), (-50.0, 20.0)], 1),
        ];
        for &fs in raten {
            for (name, toene, wdh) in &ebu {
                // die langen Fälle nur bei 48 kHz, die anderen Abtastraten prüfen die K-Bewertung an Fall 1 und am Lautheitsbereich
                let kurz = matches!(*name, "ebu3341_1" | "ebu3342_1");
                if (fs != 48_000 && !kurz) || (schnell && !matches!(*name, "ebu3341_1" | "ebu3341_9" | "ebu3342_1")) {
                    continue;
                }
                f.push(Pruefall { gruppe: 13, name: format!("lautheit_{name}_{fs}"), referenz: Referenz::Durch, weg: Weg::Plugin, abtastrate: fs, plan: Plan::Lautheit { quelle: quelle_ebu(fs, toene, *wdh), ziel: None }, ..Pruefall::leer() });
            }
        }
        let fs = 48_000;
        let eins = quelle_ebu(fs, &[(-23.0, 20.0)], 1);
        // Latenz: die Antwort wird um die gemeldete Latenz verschoben bewertet
        f.push(Pruefall { gruppe: 13, name: "lautheit_verzoegerung_1000_48000".into(), referenz: Referenz::Verzoegerung { samples: 1000 }, weg: Weg::Plugin, abtastrate: fs, plan: Plan::Lautheit { quelle: eins.clone(), ziel: None }, ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 13, name: "lautheit_ziel_getroffen_48000".into(), referenz: Referenz::Durch, weg: Weg::Programm, abtastrate: fs, plan: Plan::Lautheit { quelle: eins.clone(), ziel: Some(Ziel { lufs: -23.0, toleranz_lu: 0.5, deckel_dbtp: -1.0 }) }, ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 13, name: "lautheit_ziel_verfehlt_48000".into(), referenz: Referenz::Durch, weg: Weg::Programm, abtastrate: fs, plan: Plan::Lautheit { quelle: eins, ziel: Some(Ziel { lufs: -14.0, toleranz_lu: 1.0, deckel_dbtp: -1.0 }) }, ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 13, name: "lautheit_programm_48000".into(), referenz: Referenz::Durch, weg: Weg::Plugin, abtastrate: fs, plan: Plan::Lautheit { quelle: Quelle::Programm { laenge: if schnell { 8 } else { 32 } * 48_000, pegel_db: 0.0, saat: 1 }, ziel: Some(Ziel { lufs: -14.0, toleranz_lu: 1.0, deckel_dbtp: -1.0 }) }, ..Pruefall::leer() });
    }

    // 14. Vor- und Nachschwingen
    for &fs in raten {
        let vorecho = |sekunden: usize| Plan::Vorecho { vorlauf: 64, hoehe: 0.25, laenge: sekunden * fs as usize };
        f.push(Pruefall { gruppe: 14, name: format!("vorecho_linfir_200hz_{fs}"), referenz: Referenz::LinFir { f0: 200.0, samples: 1500 }, weg: Weg::Plugin, abtastrate: fs, plan: vorecho(1), ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 14, name: format!("vorecho_linfir_200hz_programm_{fs}"), referenz: Referenz::LinFir { f0: 200.0, samples: 1500 }, weg: Weg::Programm, abtastrate: fs, plan: vorecho(1), ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 14, name: format!("vorecho_glocke_100hz_{fs}"), referenz: Referenz::Glocke { f0: 100.0, q: 4.0, gain_db: 12.0 }, weg: Weg::Plugin, abtastrate: fs, plan: vorecho(2), ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 14, name: format!("vorecho_verzoegerung_1000_{fs}"), referenz: Referenz::Verzoegerung { samples: 1000 }, weg: Weg::Plugin, abtastrate: fs, plan: vorecho(1), ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 14, name: format!("vorecho_tiefpass_100hz_o4_{fs}"), referenz: Referenz::Tiefpass { f0: 100.0, ordnung: 4 }, weg: Weg::Plugin, abtastrate: fs, plan: vorecho(1), ..Pruefall::leer() });
    }

    // 15. Summe der Frequenzweichen
    for &fs in raten {
        let f0 = weichen_f0(fs);
        // (Name, Typ, Zweig der Summe, Zweig des Hochpasses dazu)
        let arten: &[(&str, u32, u32, u32)] = &[("lr4", 2, 3, 1), ("lr2_kerbe", 1, 3, 1), ("lr2_gedreht", 1, 4, 2), ("bw2_gedreht", 0, 4, 2), ("bw2_kerbe", 0, 3, 1)];
        for &(name, typ, summe, hoch) in if fs == 48_000 && !schnell { arten } else { &arten[..1] } {
            let gesamt = Referenz::Weiche { f0, typ, zweig: summe };
            f.push(Pruefall { gruppe: 15, name: format!("weiche_{name}_gesamt_{fs}"), referenz: gesamt.clone(), weg: Weg::Plugin, abtastrate: fs, plan: plan_impuls(fs), neutral: true, ..Pruefall::leer() });
            f.push(Pruefall {
                gruppe: 15,
                name: format!("weiche_{name}_summe_{fs}"),
                referenz: gesamt,
                weg: Weg::Plugin,
                abtastrate: fs,
                plan: plan_impuls(fs),
                neutral: true,
                summe: vec![Referenz::Weiche { f0, typ, zweig: 0 }, Referenz::Weiche { f0, typ, zweig: hoch }],
                ..Pruefall::leer()
            });
        }
    }

    // 16. Aliasing-Profil und Zweiton
    for &fs in raten {
        let frequenzen = alias_frequenzen(fs);
        for (name, geraet) in [("kubik", Referenz::Kubik), ("clip", Referenz::Clip { schwelle: 0.5 })] {
            f.push(Pruefall { gruppe: 16, name: format!("aliasprofil_{name}_{fs}"), referenz: geraet, weg: Weg::Plugin, abtastrate: fs, plan: plan_aliasprofil(fs, 16_384, &frequenzen, &[-12.0, 0.0]), ..Pruefall::leer() });
        }
        f.push(Pruefall { gruppe: 16, name: format!("zweiton_kubik_18k_19k_{fs}"), referenz: Referenz::Kubik, weg: Weg::Plugin, abtastrate: fs, plan: plan_zweiton(fs, TON_FENSTER, 18_000.0, 19_000.0, 0.5, 0.5), ..Pruefall::leer() });
        f.push(Pruefall { gruppe: 16, name: format!("zweiton_durch_18k_19k_{fs}"), referenz: Referenz::Durch, weg: Weg::Plugin, abtastrate: fs, plan: plan_zweiton(fs, TON_FENSTER, 18_000.0, 19_000.0, 0.5, 0.5), ..Pruefall::leer() });
    }
}
