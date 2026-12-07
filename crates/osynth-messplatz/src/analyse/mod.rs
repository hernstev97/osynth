//! Auswertung: aus einer Rohaufnahme das Ergebnis rechnen, nach `docs/messplatz-verfahren.md`.
//! Paket Analyse.
//!
//! Alles rechnet in 64 Bit, in fester Reihenfolge und ohne Zufall: dieselbe Aufnahme ergibt
//! dieselben Bits. Kein Ergebnis enthält NaN oder Unendlich (JSON kennt beides nicht).
use crate::aufnahme::{Aufnahme, Ausgaenge, Kanaele, Plan, Stereo};
use crate::ergebnis::Ergebnis;
use crate::{DB_BODEN, db};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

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
