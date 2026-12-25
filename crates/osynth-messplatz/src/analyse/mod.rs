//! Auswertung: aus einer Rohaufnahme das Ergebnis rechnen, nach `docs/messplatz-verfahren.md`.
//! Paket Analyse.
//!
//! Alles rechnet in 64 Bit, in fester Reihenfolge und ohne Zufall: dieselbe Aufnahme ergibt
//! dieselben Bits. Kein Ergebnis enthält NaN oder Unendlich (JSON kennt beides nicht).
use crate::aufnahme::{Aufnahme, Ausgaenge, Kanaele, Plan, Stereo};
use crate::ergebnis::Ergebnis;
use crate::{DB_BODEN, db};
use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};
use std::collections::HashMap;
use std::f64::consts::PI;
use std::sync::{Arc, Mutex, OnceLock};

mod aliasprofil;
pub mod band;
pub mod edc;
pub mod farina;
mod frequenzgang;
pub mod harmonische;
mod kennlinie;
pub mod lautheit;
pub mod mrstft;
pub mod spektrogramm;
pub mod spitzen;
pub mod vorecho;
mod zeitverhalten;
pub mod zipper;
pub mod zweiton;

pub use band::{Ausgang, Sicht};
pub use frequenzgang::neutral;
pub use kennlinie::{anpassen, modell};

pub(crate) type Komplex = Complex<f64>;

/// Rohaufnahme auswerten. Welches Verfahren, entscheidet der Plan der Aufnahme.
///
/// Ohne Kanal-Weg (`fall.kanaele`) wird der linke Kanal ausgewertet. Mit Kanal-Weg ist das
/// Ergebnis das des ersten Ausgangs (links oder Mitte); den zweiten liefert [`auswerten_zweit`].
/// Spitzen und Lautheit bewerten immer beide Kanäle gemeinsam.
pub fn auswerten(aufnahme: &Aufnahme) -> Result<Ergebnis, String> {
    pruefen(aufnahme)?;
    match aufnahme.fall.kanaele {
        Some(k) if hat_ausgaenge(&aufnahme.fall.plan) => {
            let (abgeleitet, sicht) = ausgang(aufnahme, k, 0);
            rechnen(&abgeleitet, sicht)
        }
        _ => rechnen(aufnahme, Sicht::LINKS),
    }
}

/// Ergebnis des zweiten Ausgangs (rechts oder Seite) mit seinem Namen, wenn der Fall einen
/// Kanal-Weg hat und die Messart Ausgänge einzeln bewertet; sonst `None`.
pub fn auswerten_zweit(aufnahme: &Aufnahme) -> Result<Option<(&'static str, Ergebnis)>, String> {
    pruefen(aufnahme)?;
    match aufnahme.fall.kanaele {
        Some(k) if hat_ausgaenge(&aufnahme.fall.plan) => {
            let (abgeleitet, sicht) = ausgang(aufnahme, k, 1);
            Ok(Some((k.aus.namen()[1], rechnen(&abgeleitet, sicht)?)))
        }
        _ => Ok(None),
    }
}

/// Ob die Messart je Ausgang ein eigenes Ergebnis hat. Spitzen und Lautheit haben das nicht.
pub fn hat_ausgaenge(plan: &Plan) -> bool {
    !matches!(plan, Plan::Spitzen { .. } | Plan::Lautheit { .. })
}

/// Aufnahme, wie ein Ausgang sie sieht: Bezugssignal x auf beiden Kanälen des Testsignals, der
/// Ausgang `nr` (0 oder 1 des Paars) auf beiden Kanälen der Antwort.
///
/// x ist der linke Kanal des Testsignals, beim Weg „rechts“ der rechte. Mitte und Seite
/// entstehen in 64 Bit als (L + R)/2 und (L − R)/2 und werden auf 32 Bit gerundet.
pub fn ausgang(aufnahme: &Aufnahme, k: Kanaele, nr: usize) -> (Aufnahme, Sicht) {
    let faktoren = k.ein.faktoren();
    let x = if faktoren[0] != 0.0 { &aufnahme.stimulus.l } else { &aufnahme.stimulus.r };
    let (l, r) = (&aufnahme.antwort.l, &aufnahme.antwort.r);
    let (y, aus): (Vec<f32>, Ausgang) = match (k.aus, nr) {
        (Ausgaenge::Lr, 0) => (l.clone(), Ausgang::Links),
        (Ausgaenge::Lr, _) => (r.clone(), Ausgang::Rechts),
        (Ausgaenge::Ms, 0) => (l.iter().zip(r).map(|(a, b)| ((*a as f64 + *b as f64) / 2.0) as f32).collect(), Ausgang::Mitte),
        (Ausgaenge::Ms, _) => (l.iter().zip(r).map(|(a, b)| ((*a as f64 - *b as f64) / 2.0) as f32).collect(), Ausgang::Seite),
    };
    let mut fall = aufnahme.fall.clone();
    fall.ausgang = Some(k.aus.namen()[nr.min(1)].to_string());
    let sicht = Sicht { ein: [faktoren[0] as f64, faktoren[1] as f64], aus };
    (Aufnahme { fall, stimulus: Stereo::doppelt(x.clone()), antwort: Stereo::doppelt(y) }, sicht)
}

fn pruefen(aufnahme: &Aufnahme) -> Result<(), String> {
    let fall = &aufnahme.fall;
    crate::signal::pruefen(&fall.plan)?;
    if fall.abtastrate == 0 {
        return Err("Abtastrate 0".into());
    }
    let soll_laenge = crate::signal::laenge(&fall.plan) + fall.latenz_gemeldet as usize;
    for (name, signal) in [("stimulus", &aufnahme.stimulus), ("antwort", &aufnahme.antwort)] {
        if signal.l.len() != soll_laenge || signal.r.len() != soll_laenge {
            return Err(format!(
                "{name}: {} / {} Samples (links / rechts), der Plan verlangt {soll_laenge} (einschließlich {} Samples Latenz)",
                signal.l.len(),
                signal.r.len(),
                fall.latenz_gemeldet
            ));
        }
        if let Some(n) = signal.l.iter().zip(&signal.r).position(|(l, r)| !l.is_finite() || !r.is_finite()) {
            return Err(format!("{name}: Sample {n} ist NaN oder unendlich"));
        }
    }
    Ok(())
}

fn rechnen(aufnahme: &Aufnahme, sicht: Sicht) -> Result<Ergebnis, String> {
    let fall = &aufnahme.fall;
    Ok(match &fall.plan {
        Plan::Impuls { vorlauf, hoehe, laenge } => Ergebnis::Frequenzgang(frequenzgang::impuls(aufnahme, *vorlauf, *hoehe, *laenge)),
        Plan::Sweep { .. } => Ergebnis::Frequenzgang(frequenzgang::sweep(aufnahme)),
        Plan::Ton { fenster, segmente } => Ergebnis::Harmonische(harmonische::auswerten(aufnahme, *fenster, segmente)),
        Plan::Kennlinie { periode, segmente } => Ergebnis::Kennlinie(kennlinie::auswerten(aufnahme, *periode, segmente)),
        Plan::Sprung { periode, abschnitte } => Ergebnis::Zeitverhalten(zeitverhalten::auswerten(aufnahme, *periode, abschnitte)?),
        Plan::Band { periode, amplitude, ausloeser, fenster, abschnitte } => Ergebnis::Zeitverhalten(band::auswerten(aufnahme, *periode, *amplitude, ausloeser, *fenster, abschnitte, sicht)?),
        Plan::Vorecho { vorlauf, hoehe, laenge } => Ergebnis::Vorecho(vorecho::auswerten(aufnahme, *vorlauf, *hoehe, *laenge)),
        Plan::Spitzen { deckel_dbtp, .. } => Ergebnis::Spitzen(spitzen::auswerten(aufnahme, *deckel_dbtp)),
        Plan::Lautheit { ziel, .. } => Ergebnis::Lautheit(lautheit::auswerten(aufnahme, ziel.as_ref())),
        Plan::Aliasprofil { fenster, segmente } => Ergebnis::Aliasprofil(aliasprofil::auswerten(aufnahme, *fenster, segmente)),
        Plan::Zweiton { fenster, einschwingen, bin_a, bin_b, amplitude_a, amplitude_b, .. } => Ergebnis::Zweiton(zweiton::auswerten(aufnahme, *fenster, *einschwingen, *bin_a, *bin_b, *amplitude_a, *amplitude_b)),
        Plan::Edc { vorlauf, hoehe, laenge } => Ergebnis::Edc(edc::auswerten(aufnahme, *vorlauf, *hoehe, *laenge)),
    })
}

/// `rechts_abweichung_dbfs`: größter Unterschied zwischen linker und rechter Antwort.
fn rechts_abweichung(antwort: &Stereo) -> f64 {
    let groesste = antwort.l.iter().zip(&antwort.r).fold(0.0f64, |a, (l, r)| a.max((*l as f64 - *r as f64).abs()));
    db(groesste)
}

/// Global zwischengespeicherter FFT-Planer (`Arc<dyn Fft<f64>>`), vermeidet wiederholtes Planen.
fn fft_planer() -> &'static Mutex<FftPlanner<f64>> {
    static PLANER: OnceLock<Mutex<FftPlanner<f64>>> = OnceLock::new();
    PLANER.get_or_init(|| Mutex::new(FftPlanner::new()))
}

pub(crate) fn fft_plan_vorwaerts(n: usize) -> Arc<dyn Fft<f64>> {
    fft_planer().lock().unwrap_or_else(|e| e.into_inner()).plan_fft_forward(n)
}

pub(crate) fn fft_plan_rueckwaerts(n: usize) -> Arc<dyn Fft<f64>> {
    fft_planer().lock().unwrap_or_else(|e| e.into_inner()).plan_fft_inverse(n)
}

/// Zwischengespeicherte Twiddle-Faktoren `e^(-j·2π·k/n)` für `k = 0..=n/4` (für N/2-R2C-FFT).
fn r2c_twiddles(n: usize) -> Arc<Vec<Komplex>> {
    static CACHE: OnceLock<Mutex<HashMap<usize, Arc<Vec<Komplex>>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let mut map = cache.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(tw) = map.get(&n) {
        return Arc::clone(tw);
    }
    let q = n / 4;
    let inv_n = 2.0 * PI / n as f64;
    let tw = Arc::new(
        (0..=q)
            .map(|k| {
                let w = inv_n * k as f64;
                Komplex::new(w.cos(), -w.sin())
            })
            .collect::<Vec<_>>(),
    );
    if map.len() >= 32 {
        map.clear();
    }
    map.insert(n, Arc::clone(&tw));
    tw
}

/// Halbspektrum `0 ..= n/2` der FFT der Länge `n` (Zweierpotenz) eines reellen Signals über
/// exakte N/2-Komplex-Packung (`z[m] = x[2m] + j·x[2m+1]`). Halbiert Rechenzeit und Speicher.
pub(crate) fn fft_reell_halb(mut werte: impl Iterator<Item = f64>, n: usize) -> Vec<Komplex> {
    if n < 4 || !n.is_multiple_of(2) {
        let mut puffer: Vec<Komplex> = werte.map(|v| Komplex::new(v, 0.0)).collect();
        debug_assert!(puffer.len() <= n);
        puffer.resize(n, Komplex::new(0.0, 0.0));
        fft_plan_vorwaerts(n).process(&mut puffer);
        puffer.truncate(n / 2 + 1);
        return puffer;
    }
    let m = n / 2;
    let mut buf = Vec::with_capacity(m);
    while buf.len() < m {
        match werte.next() {
            Some(re) => {
                let im = werte.next().unwrap_or(0.0);
                buf.push(Komplex::new(re, im));
            }
            None => break,
        }
    }
    debug_assert!(werte.next().is_none());
    buf.resize(m, Komplex::new(0.0, 0.0));

    let plan = fft_plan_vorwaerts(m);
    let mut scratch = vec![Komplex::new(0.0, 0.0); plan.get_inplace_scratch_len()];
    plan.process_with_scratch(&mut buf, &mut scratch);

    let tw = r2c_twiddles(n);
    let mut out = vec![Komplex::new(0.0, 0.0); m + 1];
    out[0] = Komplex::new(buf[0].re + buf[0].im, 0.0);
    out[m] = Komplex::new(buf[0].re - buf[0].im, 0.0);
    let halb_m = m / 2;
    out[halb_m] = Komplex::new(buf[halb_m].re, -buf[halb_m].im);
    for k in 1..halb_m {
        let kp = m - k;
        let z1 = buf[k];
        let z2 = buf[kp];
        let e = Komplex::new(0.5 * (z1.re + z2.re), 0.5 * (z1.im - z2.im));
        let o = Komplex::new(0.5 * (z1.im + z2.im), 0.5 * (z2.re - z1.re));
        let b = tw[k] * o;
        out[k] = e + b;
        out[kp] = (e - b).conj();
    }
    out
}

/// Halbspektren `0 ..= n/2` zweier reeller Signale der Länge `<= n` aus einer EINZIGEN
/// komplexen FFT der Länge `n` (`z[i] = a[i] + j·b[i]`).
pub(crate) fn fft_reell_paar_halb(mut a: impl Iterator<Item = f64>, mut b: impl Iterator<Item = f64>, n: usize) -> (Vec<Komplex>, Vec<Komplex>) {
    let mut buf = Vec::with_capacity(n);
    loop {
        match (a.next(), b.next()) {
            (Some(va), Some(vb)) => buf.push(Komplex::new(va, vb)),
            (Some(va), None) => buf.push(Komplex::new(va, 0.0)),
            (None, Some(vb)) => buf.push(Komplex::new(0.0, vb)),
            (None, None) => break,
        }
    }
    debug_assert!(buf.len() <= n);
    buf.resize(n, Komplex::new(0.0, 0.0));
    let plan = fft_plan_vorwaerts(n);
    let mut scratch = vec![Komplex::new(0.0, 0.0); plan.get_inplace_scratch_len()];
    plan.process_with_scratch(&mut buf, &mut scratch);

    let halb = n / 2;
    let mut out_a = vec![Komplex::new(0.0, 0.0); halb + 1];
    let mut out_b = vec![Komplex::new(0.0, 0.0); halb + 1];
    out_a[0] = Komplex::new(buf[0].re, 0.0);
    out_b[0] = Komplex::new(buf[0].im, 0.0);
    if halb > 0 {
        out_a[halb] = Komplex::new(buf[halb].re, 0.0);
        out_b[halb] = Komplex::new(buf[halb].im, 0.0);
    }
    for k in 1..halb {
        let z1 = buf[k];
        let z2 = buf[n - k];
        out_a[k] = Komplex::new(0.5 * (z1.re + z2.re), 0.5 * (z1.im - z2.im));
        out_b[k] = Komplex::new(0.5 * (z1.im + z2.im), 0.5 * (z2.re - z1.re));
    }
    (out_a, out_b)
}

/// FFT der Länge `n` (Zweierpotenz) eines reellen Signals, mit Nullen aufgefüllt.
#[allow(dead_code)]
fn fft_reell(werte: impl Iterator<Item = f64>, n: usize) -> Vec<Komplex> {
    let halb_spec = fft_reell_halb(werte, n);
    let mut out = vec![Komplex::new(0.0, 0.0); n];
    let halb = n / 2;
    out[..=halb].copy_from_slice(&halb_spec);
    for k in 1..halb {
        out[n - k] = halb_spec[k].conj();
    }
    out
}

#[cfg(test)]
mod fft_tests {
    use super::*;

    #[test]
    fn fft_reell_halb_und_paar_sind_exakt_zu_komplexer_fft() {
        for n in [4usize, 8, 16, 64, 1024, 16_384] {
            let a: Vec<f64> = (0..n).map(|i| (i as f64 * 0.37).sin() + 0.4 * (i as f64 * 1.19).cos()).collect();
            let b: Vec<f64> = (0..n).map(|i| (i as f64 * 0.83 + 0.2).cos() - 0.3 * (i as f64 * 0.11).sin()).collect();
            let mut ref_a: Vec<Komplex> = a.iter().map(|&v| Komplex::new(v, 0.0)).collect();
            let mut ref_b: Vec<Komplex> = b.iter().map(|&v| Komplex::new(v, 0.0)).collect();
            let plan = FftPlanner::<f64>::new().plan_fft_forward(n);
            plan.process(&mut ref_a);
            plan.process(&mut ref_b);

            let halb_a = fft_reell_halb(a.iter().copied(), n);
            let (paar_a, paar_b) = fft_reell_paar_halb(a.iter().copied(), b.iter().copied(), n);
            let full_a = fft_reell(a.iter().copied(), n);
            assert_eq!(halb_a.len(), n / 2 + 1);
            assert_eq!(paar_a.len(), n / 2 + 1);
            assert_eq!(paar_b.len(), n / 2 + 1);
            for k in 0..=n / 2 {
                assert!((halb_a[k] - ref_a[k]).norm() < 1e-11, "n={n} k={k} halb_a diff={:e}", (halb_a[k] - ref_a[k]).norm());
                assert!((paar_a[k] - ref_a[k]).norm() < 1e-11, "n={n} k={k} paar_a diff={:e}", (paar_a[k] - ref_a[k]).norm());
                assert!((paar_b[k] - ref_b[k]).norm() < 1e-11, "n={n} k={k} paar_b diff={:e}", (paar_b[k] - ref_b[k]).norm());
            }
            for k in 0..n {
                assert!((full_a[k] - ref_a[k]).norm() < 1e-11, "n={n} k={k} full_a diff={:e}", (full_a[k] - ref_a[k]).norm());
            }
        }
    }
}

/// Verhältnis zweier Amplituden in dB, begrenzt auf ±400. 0/0 zählt als −400, x/0 als +400.
fn db_verhaeltnis(zaehler: f64, nenner: f64) -> f64 {
    if nenner > 0.0 {
        db(zaehler / nenner).min(-DB_BODEN)
    } else if zaehler > 0.0 {
        -DB_BODEN
    } else {
        DB_BODEN
    }
}

/// e^(−j2πr/P) für r = 0 … P − 1: Träger für Kennlinie und Sprung.
struct Traeger {
    cos: Vec<f64>,
    sin: Vec<f64>,
}

impl Traeger {
    fn neu(periode: usize) -> Traeger {
        let winkel = |r: usize| 2.0 * PI * r as f64 / periode as f64;
        Traeger { cos: (0..periode).map(|r| winkel(r).cos()).collect(), sin: (0..periode).map(|r| winkel(r).sin()).collect() }
    }

    /// |c| mit c = (2 / Länge) · Σ w[n] · e^(−j2πn/P): Amplitude des Tons der Periode P in `w`.
    fn amplitude(&self, w: &[f32]) -> f64 {
        let p = self.cos.len();
        let (mut re, mut im) = (0.0f64, 0.0f64);
        let mut r = 0usize;
        for v in w {
            let v = *v as f64;
            re += v * self.cos[r];
            im -= v * self.sin[r];
            r += 1;
            if r == p {
                r = 0;
            }
        }
        2.0 / w.len() as f64 * (re * re + im * im).sqrt()
    }
}
