//! Die Stimmen der Drum-Synthese. Jede Stimme ist eine kleine Funktion mit einem
//! Parametersatz; die Kits ([`super::kits`]) sind nur noch Zahlen.
//!
//! Vorbild sind die Schaltungen klassischer Drum-Machines: Sinus mit
//! Tonhöhen-Hüllkurve für Kick und Toms, zwei Töne plus Rauschen für die Snare,
//! mehrfach gezündetes Rauschen für den Clap, sechs verstimmte Rechtecke hinter
//! Bandpass und Hochpass für Hats und Becken.

use std::f64::consts::TAU;

use super::bausteine::{
    Rauschen, Rechteck, SR, Sinus, abklingen, bandpass, hochpass, saettigen, saettigen_puffer,
    samples, tiefpass,
};

/// Kick, Toms und Conga: Sinus, dessen Tonhöhe von oben auf den Grundton fällt.
pub(crate) struct Trommel {
    /// Grundton, auf dem der Klang ausklingt (Hz).
    pub f_ende: f64,
    /// Schneller Tonhöhen-Schub am Anfang (Hz über dem Grundton) und seine Zeitkonstante.
    pub schub: f64,
    pub t_schub: f64,
    /// Langsamerer Fall der Tonhöhe (Hz über dem Grundton) und seine Zeitkonstante.
    pub fall: f64,
    pub t_fall: f64,
    /// So lange bleibt die Lautstärke voll, bevor sie abklingt (s).
    pub halten: f64,
    /// Zeitkonstante des Ausklingens (s).
    pub t_aus: f64,
    /// Sättigung: 0 = reiner Sinus, 4 = stark verzerrt.
    pub saettigung: f64,
    /// Pegel des Anschlag-Klicks (kurzes, helles Rauschen).
    pub klick: f64,
    /// Pegel des Fell-Rauschens (Toms, Conga).
    pub rauschen: f64,
    pub laenge: f64,
}

pub(crate) fn trommel(p: &Trommel, saat: u64) -> Vec<f64> {
    let n = samples(p.laenge);
    let mut sinus = Sinus::neu();
    let mut aus = Vec::with_capacity(n);
    for i in 0..n {
        let t = i as f64 / SR;
        let f = p.f_ende + p.schub * abklingen(t, p.t_schub) + p.fall * abklingen(t, p.t_fall);
        let pegel = if t < p.halten {
            1.0
        } else {
            abklingen(t - p.halten, p.t_aus)
        };
        aus.push(saettigen(sinus.naechster(f), p.saettigung) * pegel);
    }
    if p.klick > 0.0 {
        let mut klick = Rauschen::puffer(saat, n);
        hochpass(&mut klick, 2500.0);
        for (i, (a, k)) in aus.iter_mut().zip(&klick).enumerate() {
            *a += p.klick * k * abklingen(i as f64 / SR, 0.0025);
        }
    }
    if p.rauschen > 0.0 {
        let mut fell = Rauschen::puffer(saat ^ 0x51, n);
        bandpass(&mut fell, p.f_ende * 7.0, 0.8);
        for (i, (a, r)) in aus.iter_mut().zip(&fell).enumerate() {
            *a += p.rauschen * r * abklingen(i as f64 / SR, p.t_aus * 0.35);
        }
    }
    aus
}

/// Snare: zwei Töne für das Fell, gefiltertes Rauschen für den Teppich.
pub(crate) struct Snare {
    pub f1: f64,
    pub f2: f64,
    /// Um diesen Anteil liegt die Tonhöhe am Anfang höher (0,5 = 50 %).
    pub fall: f64,
    pub t_fall: f64,
    pub t_koerper: f64,
    pub koerper: f64,
    pub rausch_hp: f64,
    pub rausch_tp: f64,
    pub t_rausch: f64,
    pub rauschen: f64,
    /// Anteil und Zeitkonstante des längeren Teppich-Ausklangs.
    pub schnarr: f64,
    pub t_schnarr: f64,
    pub saettigung: f64,
    pub laenge: f64,
}

pub(crate) fn snare(p: &Snare, saat: u64) -> Vec<f64> {
    let n = samples(p.laenge);
    let mut teppich = Rauschen::puffer(saat, n);
    hochpass(&mut teppich, p.rausch_hp);
    tiefpass(&mut teppich, p.rausch_tp);
    let mut ton1 = Sinus::neu();
    let mut ton2 = Sinus::neu();
    let mut x: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let hoeher = 1.0 + p.fall * abklingen(t, p.t_fall);
            let koerper = ton1.naechster(p.f1 * hoeher) * abklingen(t, p.t_koerper)
                + 0.55 * ton2.naechster(p.f2 * hoeher) * abklingen(t, p.t_koerper * 0.6);
            let huelle = (1.0 - p.schnarr) * abklingen(t, p.t_rausch)
                + p.schnarr * abklingen(t, p.t_schnarr);
            p.koerper * koerper + p.rauschen * teppich[i] * huelle
        })
        .collect();
    saettigen_puffer(&mut x, p.saettigung);
    x
}

/// Clap: Rauschen hinter einem Bandpass, mehrmals kurz gezündet, dann ein Nachhall.
pub(crate) struct Clap {
    pub bp_f: f64,
    pub bp_q: f64,
    pub hp_f: f64,
    pub zuendungen: usize,
    /// Abstand der Zündungen (s).
    pub abstand: f64,
    pub t_zuendung: f64,
    pub t_hall: f64,
    pub hall: f64,
    pub saettigung: f64,
    pub laenge: f64,
}

pub(crate) fn clap(p: &Clap, saat: u64) -> Vec<f64> {
    let n = samples(p.laenge);
    let mut rausch = Rauschen::puffer(saat, n);
    bandpass(&mut rausch, p.bp_f, p.bp_q);
    hochpass(&mut rausch, p.hp_f);
    let letzte = p.zuendungen.saturating_sub(1);
    for (i, r) in rausch.iter_mut().enumerate() {
        let t = i as f64 / SR;
        let k = ((t / p.abstand) as usize).min(letzte);
        let seit = t - k as f64 * p.abstand;
        let mut huelle = abklingen(seit, p.t_zuendung);
        if k == letzte {
            huelle = huelle.max(p.hall * abklingen(seit, p.t_hall));
        }
        *r *= huelle;
    }
    saettigen_puffer(&mut rausch, p.saettigung);
    rausch
}

/// Hats, Ride und Becken: sechs verstimmte Rechtecke und Rauschen hinter Bandpass
/// und Hochpass.
pub(crate) struct Metall {
    pub frequenzen: [f64; 6],
    pub metall: f64,
    pub rauschen: f64,
    pub bp_f: f64,
    pub bp_q: f64,
    pub hp_f: f64,
    /// Einschwingzeit (s).
    pub anschlag: f64,
    pub t_aus: f64,
    /// Anteil und Zeitkonstante eines zweiten, längeren Ausklangs.
    pub lang: f64,
    pub t_lang: f64,
    /// Glockenton fürs Ride: Frequenz, Pegel, Zeitkonstante.
    pub glocke: Option<(f64, f64, f64)>,
    pub saettigung: f64,
    pub laenge: f64,
}

pub(crate) fn metall(p: &Metall, saat: u64) -> Vec<f64> {
    let n = samples(p.laenge);
    let mut oszillatoren: Vec<Rechteck> = p
        .frequenzen
        .iter()
        .enumerate()
        .map(|(i, &f)| Rechteck::neu(f, i as f64 * 0.137))
        .collect();
    let mut rausch = Rauschen::neu(saat);
    let mut x: Vec<f64> = (0..n)
        .map(|_| {
            let summe: f64 = oszillatoren.iter_mut().map(Rechteck::naechster).sum();
            p.metall * summe / 6.0 + p.rauschen * rausch.naechster()
        })
        .collect();
    bandpass(&mut x, p.bp_f, p.bp_q);
    hochpass(&mut x, p.hp_f);
    let einschwingen = |t: f64| (t / p.anschlag).min(1.0);
    for (i, s) in x.iter_mut().enumerate() {
        let t = i as f64 / SR;
        let huelle = (1.0 - p.lang) * abklingen(t, p.t_aus) + p.lang * abklingen(t, p.t_lang);
        *s *= huelle * einschwingen(t);
    }
    saettigen_puffer(&mut x, p.saettigung);
    if let Some((f, pegel, tau)) = p.glocke {
        // Der Glockenton bezieht sich auf die Spitze des Metalls.
        let bezug = super::bausteine::spitze(&x);
        let mut ping = Sinus::neu();
        let mut ping2 = Sinus::neu();
        for (i, s) in x.iter_mut().enumerate() {
            let t = i as f64 / SR;
            let ton = ping.naechster(f) + 0.6 * ping2.naechster(f * 1.48);
            *s += bezug * pegel * ton * abklingen(t, tau) * einschwingen(t);
        }
    }
    x
}

/// Rimshot: wenige kurze, hohe Töne und ein Klick.
pub(crate) struct Rim {
    /// Je Ton: Frequenz, Pegel, Zeitkonstante.
    pub toene: [(f64, f64, f64); 3],
    pub klick: f64,
    pub hp_f: f64,
    pub saettigung: f64,
    pub laenge: f64,
}

pub(crate) fn rim(p: &Rim, saat: u64) -> Vec<f64> {
    let n = samples(p.laenge);
    let mut klick = Rauschen::puffer(saat, n);
    hochpass(&mut klick, 1800.0);
    let mut x: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let toene: f64 = p
                .toene
                .iter()
                .filter(|(_, pegel, _)| *pegel > 0.0)
                .map(|&(f, pegel, tau)| pegel * (TAU * f * t).sin() * abklingen(t, tau))
                .sum();
            toene + p.klick * klick[i] * abklingen(t, 0.0015)
        })
        .collect();
    saettigen_puffer(&mut x, p.saettigung);
    hochpass(&mut x, p.hp_f);
    x
}

/// Shaker: helles Rauschen mit weichem Einsatz.
pub(crate) struct Shaker {
    pub bp_f: f64,
    pub bp_q: f64,
    pub hp_f: f64,
    pub anschlag: f64,
    pub t_aus: f64,
    pub laenge: f64,
}

pub(crate) fn shaker(p: &Shaker, saat: u64) -> Vec<f64> {
    let n = samples(p.laenge);
    let mut x = Rauschen::puffer(saat, n);
    bandpass(&mut x, p.bp_f, p.bp_q);
    hochpass(&mut x, p.hp_f);
    for (i, s) in x.iter_mut().enumerate() {
        let t = i as f64 / SR;
        let huelle = if t < p.anschlag {
            (t / p.anschlag).powi(2)
        } else {
            abklingen(t - p.anschlag, p.t_aus)
        };
        *s *= huelle;
    }
    x
}

/// Kuhglocke: zwei Rechtecke hinter einem Bandpass, kurzer Schlag und längerer Ton.
pub(crate) struct Kuhglocke {
    pub f1: f64,
    pub f2: f64,
    pub bp_f: f64,
    pub bp_q: f64,
    pub t_kurz: f64,
    pub t_lang: f64,
    pub laenge: f64,
}

pub(crate) fn kuhglocke(p: &Kuhglocke) -> Vec<f64> {
    let n = samples(p.laenge);
    let mut a = Rechteck::neu(p.f1, 0.0);
    let mut b = Rechteck::neu(p.f2, 0.25);
    let mut x: Vec<f64> = (0..n).map(|_| a.naechster() + b.naechster()).collect();
    bandpass(&mut x, p.bp_f, p.bp_q);
    for (i, s) in x.iter_mut().enumerate() {
        let t = i as f64 / SR;
        *s *= 0.6 * abklingen(t, p.t_kurz) + 0.4 * abklingen(t, p.t_lang);
    }
    x
}

/// Metallischer Blip aus Frequenzmodulation (modernes Kit).
pub(crate) struct Fm {
    pub traeger: f64,
    pub verhaeltnis: f64,
    pub index: f64,
    pub t_index: f64,
    pub t_aus: f64,
    pub laenge: f64,
}

pub(crate) fn fm(p: &Fm) -> Vec<f64> {
    let n = samples(p.laenge);
    (0..n)
        .map(|i| {
            let t = i as f64 / SR;
            let modulator = (TAU * p.traeger * p.verhaeltnis * t).sin();
            let index = p.index * abklingen(t, p.t_index);
            (TAU * p.traeger * t + index * modulator).sin() * abklingen(t, p.t_aus)
        })
        .collect()
}
