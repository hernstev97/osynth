//! Musterdaten für die Tests und das Beispiel des Pakets Ausgabe: plausible Aufnahmen und
//! Ergebnisse, von Hand gebaut. Die Rechnungen hier folgen `docs/messplatz-verfahren.md`, sind
//! aber nicht die Auswertung des Messplatzes (die gehört dem Paket Analyse); sie liefern nur
//! Kurven, an denen sich Dateien, Bilder und Berichte prüfen lassen.
#![allow(dead_code)]
use osynth_messplatz::aufnahme::{Abschnitt, Aufnahme, Fall, KandidatInfo, ParamStand, PegelSegment, Plan, SCHEMA, Stereo, TonSegment};
use osynth_messplatz::ergebnis::{
    AliasAnteil, Anpassung, Ergebnis, Frequenzgang, Harmonische, KennPunkt, Kennlinie, Leistung, Messdatei, Oberton, Spitze, Sprung, Ton, Verlauf,
    Zeitverhalten,
};
use osynth_messplatz::referenz::Referenz;
use osynth_messplatz::{db, db_leistung, runden, wickeln};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

pub const FS: u32 = 48_000;

pub fn kandidat(name: &str, spec: &str, parameter: &[(&str, f64, &str)]) -> KandidatInfo {
    KandidatInfo {
        name: name.into(),
        spec: spec.into(),
        parameter: parameter
            .iter()
            .enumerate()
            .map(|(i, (n, v, t))| ParamStand { id: i as u32 + 1, name: (*n).into(), normiert: *v, text: (*t).into() })
            .collect(),
        zustand_sha256: None,
    }
}

fn fall(name: &str, kandidat: KandidatInfo, latenz: u32, plan: Plan, soll: Option<Referenz>) -> Fall {
    Fall { schema: SCHEMA, name: name.into(), abtastrate: FS, blockgroesse: 512, latenz_gemeldet: latenz, kandidat, plan, soll, kanaele: None, ausgang: None, neutral: false, teile: Vec::new() }
}

/// Aufnahme mit beliebigem Plan und einem kurzen Testsignal, für Ergebnisse, die von Hand
/// gebaut sind.
pub fn aufnahme(name: &str, kandidat_name: &str, plan: Plan, samples: usize) -> Aufnahme {
    let signal = Stereo::doppelt((0..samples).map(|i| (i as f32 * 0.1).sin() * 0.25).collect());
    Aufnahme { fall: fall(name, kandidat(kandidat_name, "", &[]), 0, plan, None), stimulus: signal.clone(), antwort: signal }
}

pub fn messdatei(a: &Aufnahme, e: &Ergebnis) -> Messdatei {
    Messdatei { schema: SCHEMA, fall: a.fall.clone(), ergebnis: e.clone() }
}

// ---------------------------------------------------------------------------------------------
// Filter
// ---------------------------------------------------------------------------------------------

/// Biquad, auf a0 = 1 normiert: (b0, b1, b2, a1, a2).
pub type Biquad = [f64; 5];

/// Glocke nach dem Audio EQ Cookbook.
pub fn glocke(f0: f64, q: f64, gain_db: f64) -> Biquad {
    let a = 10f64.powf(gain_db / 40.0);
    let w0 = 2.0 * PI * f0 / FS as f64;
    let alpha = w0.sin() / (2.0 * q);
    let a0 = 1.0 + alpha / a;
    [(1.0 + alpha * a) / a0, -2.0 * w0.cos() / a0, (1.0 - alpha * a) / a0, -2.0 * w0.cos() / a0, (1.0 - alpha / a) / a0]
}

/// Hochpass zweiter Ordnung nach dem Cookbook. Zwei davon mit Q 0,5412 und 1,3066 ergeben
/// einen Butterworth vierter Ordnung.
pub fn hochpass(f0: f64, q: f64) -> Biquad {
    let w0 = 2.0 * PI * f0 / FS as f64;
    let alpha = w0.sin() / (2.0 * q);
    let a0 = 1.0 + alpha;
    let c = w0.cos();
    [(1.0 + c) / 2.0 / a0, -(1.0 + c) / a0, (1.0 + c) / 2.0 / a0, -2.0 * c / a0, (1.0 - alpha) / a0]
}

fn filtern(stufen: &[Biquad], x: &[f64]) -> Vec<f64> {
    let mut y = x.to_vec();
    for [b0, b1, b2, a1, a2] in stufen {
        let (mut z1, mut z2) = (0.0, 0.0);
        for v in y.iter_mut() {
            let aus = b0 * *v + z1;
            z1 = b1 * *v - a1 * aus + z2;
            z2 = b2 * *v - a2 * aus;
            *v = aus;
        }
    }
    y
}

fn h_soll(stufen: &[Biquad], w: f64) -> Complex<f64> {
    let z1 = Complex::from_polar(1.0, -w);
    let z2 = z1 * z1;
    stufen.iter().fold(Complex::new(1.0, 0.0), |h, [b0, b1, b2, a1, a2]| h * (b0 + b1 * z1 + b2 * z2) / (1.0 + a1 * z1 + a2 * z2))
}

fn fft(x: &[f64], n: usize) -> Vec<Complex<f64>> {
    let mut puffer: Vec<Complex<f64>> = x.iter().map(|v| Complex::new(*v, 0.0)).collect();
    puffer.resize(n, Complex::new(0.0, 0.0));
    FftPlanner::new().plan_fft_forward(n).process(&mut puffer);
    puffer
}

/// Raster nach Verfahren 1: (Punkt, Frequenz).
fn raster(n: usize) -> Vec<(u32, f64)> {
    let fs = FS as f64;
    let mut aus: Vec<(u32, f64)> = Vec::new();
    let mut i = 0;
    loop {
        let f = 10.0 * 2f64.powf(i as f64 / 24.0);
        if f >= fs / 2.0 {
            break;
        }
        let k = runden(f * n as f64 / fs) as usize;
        if k >= 1 && k < n / 2 && aus.last().is_none_or(|l| l.0 != k as u32) {
            aus.push((k as u32, k as f64 * fs / n as f64));
        }
        i += 1;
    }
    aus
}

/// Impulsmessung an einer Kette von Biquads mit `latenz` Samples Verzögerung.
/// `gemessen`: aus der auf 32 Bit gerundeten Antwort rechnen (wie der Messplatz); sonst die
/// Kurve aus der Formel (wie ein Sollwert).
pub fn impulsfall(name: &str, kandidat: KandidatInfo, stufen: &[Biquad], latenz: u32, laenge: usize, gemessen: bool) -> (Aufnahme, Ergebnis) {
    let vorlauf = 64usize;
    let l = latenz as usize;
    let gesamt = vorlauf + laenge + l;
    let mut x = vec![0.0; gesamt];
    x[vorlauf] = 1.0;
    let mut y = filtern(stufen, &x);
    y.rotate_right(l);
    let stimulus = Stereo::doppelt(x.iter().map(|v| *v as f32).collect());
    let antwort = Stereo::doppelt(y.iter().map(|v| *v as f32).collect());

    let h: Vec<f64> = antwort.l[vorlauf..].iter().map(|v| *v as f64).collect();
    let n = h.len().next_power_of_two();
    let punkte = raster(n);
    let big_h = fft(&h, n);
    let nh: Vec<f64> = h.iter().enumerate().map(|(i, v)| i as f64 * v).collect();
    let big_g = fft(&nh, n);

    let mut f = Frequenzgang {
        verfahren: "impuls".into(),
        fft_laenge: n,
        bin: punkte.iter().map(|p| p.0).collect(),
        frequenz_hz: punkte.iter().map(|p| p.1).collect(),
        betrag_db: Vec::new(),
        phase_grad: Vec::new(),
        gruppenlaufzeit_samples: Vec::new(),
        latenz_bezug: latenz,
        latenz_spitze: None,
        abkling_db: None,
        rechts_abweichung_dbfs: -400.0,
        impulsantwort: h.iter().take(2048).copied().collect(),
        neutral: None,
    };
    for (k, _) in &punkte {
        let k = *k as usize;
        let w = 2.0 * PI * k as f64 / n as f64;
        if gemessen {
            let hk = big_h[k];
            f.betrag_db.push(db(hk.norm()));
            f.phase_grad.push(wickeln((hk * Complex::from_polar(1.0, w * l as f64)).arg().to_degrees()));
            f.gruppenlaufzeit_samples.push(if hk.norm() < 1e-10 { 0.0 } else { (big_g[k] / hk).re });
        } else {
            let hk = h_soll(stufen, w);
            f.betrag_db.push(db(hk.norm()));
            f.phase_grad.push(wickeln(hk.arg().to_degrees()));
            let d = 1e-6;
            let steigung = (h_soll(stufen, w + d) / h_soll(stufen, w - d)).arg() / (2.0 * d);
            f.gruppenlaufzeit_samples.push(l as f64 - steigung);
        }
    }
    let mut spitze = 0;
    for (i, v) in h.iter().enumerate() {
        if v.abs() > h[spitze].abs() {
            spitze = i;
        }
    }
    f.latenz_spitze = Some(spitze as u32);
    let alles: f64 = h[..laenge].iter().map(|v| v * v).sum();
    let ende: f64 = h[laenge - laenge / 10..laenge].iter().map(|v| v * v).sum();
    f.abkling_db = Some(db_leistung(ende / alles));

    let plan = Plan::Impuls { vorlauf, hoehe: 1.0, laenge };
    (Aufnahme { fall: fall(name, kandidat, latenz, plan, None), stimulus, antwort }, Ergebnis::Frequenzgang(f))
}

/// Glocke mit Q 2, Mittenfrequenz und Gain einstellbar, gemessen über das Impulsverfahren.
pub fn glockenfall(name: &str, kandidat_name: &str, f0: f64, gain_db: f64, laenge: usize) -> (Aufnahme, Ergebnis) {
    let parameter =
        [("Frequenz", 0.5, format!("{:.2} kHz", f0 / 1000.0).replace('.', ",")), ("Gain", 0.5 + gain_db / 60.0, format!("{gain_db:+.1} dB").replace('.', ","))];
    let k = kandidat(kandidat_name, "referenz:{\"geraet\":\"glocke\"}", &parameter.each_ref().map(|(n, v, t)| (*n, *v, t.as_str())));
    let (mut a, e) = impulsfall(name, k, &[glocke(f0, 2.0, gain_db)], 0, laenge, true);
    a.fall.soll = Some(Referenz::Glocke { f0, q: 2.0, gain_db });
    (a, e)
}

/// Die Sollkurve derselben Glocke aus der Formel, auf demselben Raster.
pub fn glocke_soll(f0: f64, gain_db: f64, laenge: usize) -> Ergebnis {
    impulsfall("soll", kandidat("Soll", "", &[]), &[glocke(f0, 2.0, gain_db)], 0, laenge, false).1
}

// ---------------------------------------------------------------------------------------------
// Obertöne
// ---------------------------------------------------------------------------------------------

fn ton_auswerten(w: &[f64], k0: usize, amplitude: f64) -> Ton {
    let m = w.len();
    let fs = FS as f64;
    let spektrum = fft(w, m);
    let a: Vec<f64> = (0..=m / 2).map(|j| if j == 0 || j == m / 2 { spektrum[j].norm() / m as f64 } else { 2.0 * spektrum[j].norm() / m as f64 }).collect();
    let phase = |j: usize| wickeln(spektrum[j].arg().to_degrees() + 90.0);
    let hz = |j: usize| j as f64 * fs / m as f64;
    let grund = a[k0];

    let mut harmonische = Vec::new();
    let mut summe_h = 0.0;
    let mut ist_oberton = vec![false; m / 2 + 1];
    let mut ordnung = 2;
    while ordnung * k0 < m / 2 {
        let j = ordnung * k0;
        ist_oberton[j] = true;
        summe_h += a[j] * a[j];
        harmonische.push(Oberton { ordnung: ordnung as u32, frequenz_hz: hz(j), pegel_dbfs: db(a[j]), pegel_dbc: db(a[j]) - db(grund), phase_grad: phase(j) });
        ordnung += 1;
    }
    let p: f64 = a[1..].iter().map(|v| v * v).sum();

    let mut alias = Vec::new();
    let mut summe_a = 0.0;
    let mut gesehen = vec![false; m / 2 + 1];
    for ord in ordnung..=512 {
        let mut j = (ord * k0) % m;
        if j > m / 2 {
            j = m - j;
        }
        if j == 0 || j == k0 || ist_oberton[j] || gesehen[j] {
            continue;
        }
        gesehen[j] = true;
        summe_a += a[j] * a[j];
        if db(a[j]) >= -160.0 {
            alias.push(AliasAnteil { ordnung: ord as u32, bin: j as u32, frequenz_hz: hz(j), pegel_dbfs: db(a[j]) });
        }
    }
    let mut sonst: Vec<usize> = (1..=m / 2).filter(|j| *j != k0 && !ist_oberton[*j]).collect();
    sonst.sort_by(|x, y| a[*y].total_cmp(&a[*x]).then(x.cmp(y)));
    let spitzen = sonst.iter().take(8).map(|j| Spitze { bin: *j as u32, frequenz_hz: hz(*j), pegel_dbfs: db(a[*j]) }).collect();

    Ton {
        bin: k0 as u32,
        frequenz_hz: hz(k0),
        pegel_ein_dbfs: db(amplitude),
        grundton_dbfs: db(grund),
        grundton_phase_grad: phase(k0),
        verstaerkung_db: db(grund) - db(amplitude),
        dc_dbfs: db(a[0]),
        thd_db: db(summe_h.sqrt() / grund),
        thd_n_db: db((p - grund * grund).max(0.0).sqrt() / grund),
        rest_db: db((p - grund * grund - summe_h).max(0.0).sqrt() / grund),
        alias_db: db(summe_a.sqrt() / grund),
        harmonische,
        alias,
        spitzen,
    }
}

/// Obertonmessung an einer statischen Kennlinie `y = f(x)`. `toene`: (Punkt k0, Amplitude).
/// `gemessen`: Ausgang auf 32 Bit gerundet (wie über den Host); sonst in 64 Bit (wie ein Soll).
pub fn obertonfall(name: &str, kandidat: KandidatInfo, fenster: usize, toene: &[(usize, f64)], f: impl Fn(f64) -> f64, gemessen: bool) -> (Aufnahme, Ergebnis) {
    let mut segmente = Vec::new();
    let mut x: Vec<f64> = Vec::new();
    for (k0, amplitude) in toene {
        let start = x.len();
        let einschwingen = fenster;
        segmente.push(TonSegment { start, einschwingen, bin: *k0, amplitude: *amplitude, blende: 64 });
        for n in 0..einschwingen + fenster {
            let blende = if n < 64 { 0.5 - 0.5 * (PI * n as f64 / 64.0).cos() } else { 1.0 };
            x.push(blende * amplitude * (2.0 * PI * *k0 as f64 * n as f64 / fenster as f64).sin());
        }
        x.extend(std::iter::repeat_n(0.0, 256));
    }
    let x32: Vec<f32> = x.iter().map(|v| *v as f32).collect();
    let y: Vec<f64> = x32.iter().map(|v| f(*v as f64)).collect();
    let y32: Vec<f32> = y.iter().map(|v| *v as f32).collect();
    let mut ergebnis = Harmonische { fenster, toene: Vec::new(), rechts_abweichung_dbfs: -400.0 };
    for s in &segmente {
        let von = s.start + s.einschwingen;
        let w: Vec<f64> = if gemessen { y32[von..von + fenster].iter().map(|v| *v as f64).collect() } else { y[von..von + fenster].to_vec() };
        ergebnis.toene.push(ton_auswerten(&w, s.bin, s.amplitude));
    }
    let plan = Plan::Ton { fenster, segmente };
    (Aufnahme { fall: fall(name, kandidat, 0, plan, None), stimulus: Stereo::doppelt(x32), antwort: Stereo::doppelt(y32) }, Ergebnis::Harmonische(ergebnis))
}

// ---------------------------------------------------------------------------------------------
// Kompressor: Kennlinie und Zeitverhalten
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub struct Kompressor {
    pub schwelle_db: f64,
    pub ratio: f64,
    pub knie_db: f64,
    pub aufholung_db: f64,
    pub attack_s: f64,
    pub release_s: f64,
}

pub const KOMPRESSOR: Kompressor = Kompressor { schwelle_db: -20.0, ratio: 4.0, knie_db: 6.0, aufholung_db: 3.0, attack_s: 0.010, release_s: 0.100 };

impl Kompressor {
    /// Ausgangspegel der statischen Kennlinie (Verfahren 4).
    pub fn aus(&self, x: f64) -> f64 {
        let s = 1.0 / self.ratio;
        let (t, w) = (self.schwelle_db, self.knie_db);
        if x <= t - w / 2.0 {
            x + self.aufholung_db
        } else if x < t + w / 2.0 {
            x + (s - 1.0) * (x - t + w / 2.0).powi(2) / (2.0 * w) + self.aufholung_db
        } else {
            t + s * (x - t) + self.aufholung_db
        }
    }
    fn info(&self, name: &str) -> KandidatInfo {
        kandidat(
            name,
            "eigen:kompressor",
            &[
                ("Schwelle", 0.6, &format!("{:.1} dB", self.schwelle_db).replace('.', ",")),
                ("Ratio", 0.3, &format!("{:.1}:1", self.ratio).replace('.', ",")),
                ("Attack", 0.2, &format!("{:.0} ms", self.attack_s * 1e3)),
            ],
        )
    }
}

/// Kennlinie von −60 bis 0 dBFS in Schritten von 2 dB. `fehler_db` verbiegt die Messung
/// gegenüber dem Modell (0 = passt genau).
pub fn kennlinienfall(name: &str, kandidat_name: &str, k: Kompressor, fehler_db: f64, mit_anpassung: bool) -> (Aufnahme, Ergebnis) {
    let periode = 48usize;
    let (einschwingen, fenster) = (96usize, 96usize);
    let mut segmente = Vec::new();
    let mut punkte = Vec::new();
    let mut x = Vec::new();
    let mut y = Vec::new();
    let mut rest_quadrat = 0.0;
    let mut rest_max = 0.0f64;
    for i in 0..=30 {
        let ein = -60.0 + 2.0 * i as f64;
        let abweichung = fehler_db * (0.4 * i as f64).sin();
        let aus = k.aus(ein) + abweichung;
        rest_quadrat += abweichung * abweichung;
        rest_max = rest_max.max(abweichung.abs());
        let amplitude = 10f64.powf(ein / 20.0);
        let start = x.len();
        segmente.push(PegelSegment { start, einschwingen, fenster, amplitude });
        for n in 0..einschwingen + fenster {
            let s = (2.0 * PI * (start + n) as f64 / periode as f64).sin();
            x.push((amplitude * s) as f32);
            y.push((10f64.powf(aus / 20.0) * s) as f32);
        }
        punkte.push(KennPunkt { ein_dbfs: ein, aus_dbfs: aus, verstaerkung_db: aus - ein, drift_db: 1e-6 * (i as f64 - 15.0) });
    }
    let anpassung = mit_anpassung.then(|| Anpassung {
        schwelle_db: k.schwelle_db,
        ratio: k.ratio,
        knie_db: k.knie_db,
        aufholung_db: k.aufholung_db,
        rest_rms_db: (rest_quadrat / 31.0f64).sqrt(),
        rest_max_db: rest_max,
    });
    let ergebnis = Kennlinie { periode: periode as u32, frequenz_hz: FS as f64 / periode as f64, punkte, anpassung, rechts_abweichung_dbfs: -400.0 };
    let plan = Plan::Kennlinie { periode, segmente };
    (
        Aufnahme { fall: fall(name, k.info(kandidat_name), 0, plan, None), stimulus: Stereo::doppelt(x), antwort: Stereo::doppelt(y) },
        Ergebnis::Kennlinie(ergebnis),
    )
}

/// Zeitverhalten: −30 dBFS, Sprung auf −6 dBFS (Attack), zurück auf −30 dBFS (Release).
pub fn sprungfall(name: &str, kandidat_name: &str, k: Kompressor) -> (Aufnahme, Ergebnis) {
    let periode = 48usize;
    let fs = FS as f64;
    let pegel = [-30.0, -6.0, -30.0];
    let laengen = [0.2, 0.3, 0.9].map(|s: f64| (s * fs / periode as f64).round() as usize * periode);
    let mut abschnitte = Vec::new();
    let mut start = 0;
    for (p, l) in pegel.iter().zip(laengen) {
        abschnitte.push(Abschnitt { start, laenge: l, amplitude: 10f64.powf(p / 20.0) });
        start += l;
    }
    let gesamt = start;
    // Pegelminderung in dB, Sample für Sample (Glättung wie beim Prüfgerät)
    let mut g = vec![0.0; gesamt];
    let mut zustand = 0.0f64;
    for (a, p) in abschnitte.iter().zip(pegel) {
        let ziel = k.aus(p) - k.aufholung_db - p;
        for wert in g.iter_mut().skip(a.start).take(a.laenge) {
            let tau = if ziel < zustand { k.attack_s } else { k.release_s };
            let alpha = (-1.0 / (tau * fs)).exp();
            zustand = alpha * zustand + (1.0 - alpha) * ziel;
            *wert = zustand + k.aufholung_db;
        }
    }
    let mut x = Vec::with_capacity(gesamt);
    let mut y = Vec::with_capacity(gesamt);
    for a in &abschnitte {
        for (n, minderung) in g.iter().enumerate().skip(a.start).take(a.laenge) {
            let s = a.amplitude * (2.0 * PI * n as f64 / periode as f64).sin();
            x.push(s as f32);
            y.push((s * 10f64.powf(minderung / 20.0)) as f32);
        }
    }
    // Träger-Verlauf: Fenster von einer Periode, Schritt eine Viertelperiode, nie über eine Grenze
    let mut verlauf = Verlauf::default();
    for a in &abschnitte {
        let mut von = a.start;
        while von + periode <= a.start + a.laenge {
            verlauf.zeit_s.push((von as f64 + periode as f64 / 2.0) / fs);
            let mittel: f64 = g[von..von + periode].iter().sum::<f64>() / periode as f64;
            verlauf.verstaerkung_db.push(mittel);
            von += periode / 4;
        }
    }
    let mut spruenge = Vec::new();
    for i in 1..abschnitte.len() {
        let t0 = abschnitte[i].start;
        let ende = t0 + abschnitte[i].laenge;
        let g_start = g[t0 - 1];
        let g_ende = g[ende - 1];
        let tau = if g_ende < g_start { k.attack_s } else { k.release_s };
        spruenge.push(Sprung {
            zeit_s: t0 as f64 / fs,
            von_dbfs: pegel[i - 1],
            nach_dbfs: pegel[i],
            g_start_db: g_start,
            g_ende_db: g_ende,
            t63_s: Some(tau),
            t10_90_s: Some(tau * 9f64.ln()),
            tau_s: Some(tau),
            tau_r2: Some(1.0),
            ueberschwingen_db: 0.0,
        });
    }
    let ergebnis = Zeitverhalten {
        periode: periode as u32,
        frequenz_hz: fs / periode as f64,
        verfahren: "punktweise".into(),
        streuung_db: 2e-5,
        verlauf,
        spruenge,
        rechts_abweichung_dbfs: -400.0,
    };
    let plan = Plan::Sprung { periode, abschnitte };
    (
        Aufnahme { fall: fall(name, k.info(kandidat_name), 0, plan, None), stimulus: Stereo::doppelt(x), antwort: Stereo::doppelt(y) },
        Ergebnis::Zeitverhalten(ergebnis),
    )
}

pub fn leistung() -> Leistung {
    let block = 512.0 / FS as f64 * 1e9;
    Leistung {
        abtastrate: FS,
        blockgroesse: 512,
        bloecke: 927,
        block_dauer_ns: block,
        median_ns: 41_250.0,
        mittel_ns: 43_870.5,
        p99_ns: 96_010.0,
        max_ns: 311_400.0,
        last_median_prozent: 100.0 * 41_250.0 / block,
        last_p99_prozent: 100.0 * 96_010.0 / block,
        last_max_prozent: 100.0 * 311_400.0 / block,
        cpu_sekunden: Some(0.412),
    }
}
