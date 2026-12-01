//! Auswertung: aus einer Rohaufnahme das Ergebnis rechnen, nach `docs/messplatz-verfahren.md`.
//! Paket Analyse.
//!
//! Alles rechnet in 64 Bit, in fester Reihenfolge und ohne Zufall: dieselbe Aufnahme ergibt
//! dieselben Bits. Kein Ergebnis enthält NaN oder Unendlich (JSON kennt beides nicht).
use crate::aufnahme::{Aufnahme, Plan, Stereo};
use crate::ergebnis::Ergebnis;
use crate::{DB_BODEN, db};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

mod frequenzgang;
mod harmonische;
mod kennlinie;
mod zeitverhalten;

pub use kennlinie::{anpassen, modell};

pub(crate) type Komplex = Complex<f64>;

/// Rohaufnahme auswerten. Welches Verfahren, entscheidet der Plan der Aufnahme.
pub fn auswerten(aufnahme: &Aufnahme) -> Result<Ergebnis, String> {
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
    Ok(match &fall.plan {
        Plan::Impuls { vorlauf, hoehe, laenge } => Ergebnis::Frequenzgang(frequenzgang::impuls(aufnahme, *vorlauf, *hoehe, *laenge)),
        Plan::Sweep { .. } => Ergebnis::Frequenzgang(frequenzgang::sweep(aufnahme)),
        Plan::Ton { fenster, segmente } => Ergebnis::Harmonische(harmonische::auswerten(aufnahme, *fenster, segmente)),
        Plan::Kennlinie { periode, segmente } => Ergebnis::Kennlinie(kennlinie::auswerten(aufnahme, *periode, segmente)),
        Plan::Sprung { periode, abschnitte } => Ergebnis::Zeitverhalten(zeitverhalten::auswerten(aufnahme, *periode, abschnitte)?),
    })
}

/// `rechts_abweichung_dbfs`: größter Unterschied zwischen linker und rechter Antwort.
fn rechts_abweichung(antwort: &Stereo) -> f64 {
    let groesste = antwort.l.iter().zip(&antwort.r).fold(0.0f64, |a, (l, r)| a.max((*l as f64 - *r as f64).abs()));
    db(groesste)
}

/// FFT der Länge `n` (Zweierpotenz) eines reellen Signals, mit Nullen aufgefüllt.
fn fft_reell(werte: impl Iterator<Item = f64>, n: usize) -> Vec<Komplex> {
    let mut puffer: Vec<Komplex> = werte.map(|v| Komplex::new(v, 0.0)).collect();
    debug_assert!(puffer.len() <= n);
    puffer.resize(n, Komplex::new(0.0, 0.0));
    FftPlanner::<f64>::new().plan_fft_forward(n).process(&mut puffer);
    puffer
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
