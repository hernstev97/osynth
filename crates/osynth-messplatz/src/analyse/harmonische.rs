//! Verfahren 3: Obertöne, THD, Aliasing.
use super::{db_verhaeltnis, fft_reell_halb, rechts_abweichung};
use crate::aufnahme::{Aufnahme, TonSegment};
use crate::ergebnis::{AliasAnteil, Harmonische, Oberton, Spitze, Ton};
use crate::{db, wickeln};

/// Höchste Ordnung, bis zu der Alias-Anteile gesucht werden.
const ALIAS_BIS_ORDNUNG: usize = 512;
/// Ab diesem Pegel steht ein Alias-Anteil in der Liste.
const ALIAS_LISTE_AB_DBFS: f64 = -160.0;
/// So viele Spitzen außerhalb von Grundton und Obertönen nennt das Ergebnis.
const SPITZEN: usize = 8;

/// Was ein Frequenzpunkt ist.
#[derive(Clone, Copy, PartialEq)]
enum Rolle {
    Sonst,
    Grundton,
    Oberton,
}

pub(super) fn auswerten(aufnahme: &Aufnahme, fenster: usize, segmente: &[TonSegment]) -> Harmonische {
    let fall = &aufnahme.fall;
    let toene = segmente.iter().map(|s| ton(&aufnahme.antwort.l, fenster, s, fall.abtastrate as f64, fall.latenz_gemeldet as usize)).collect();
    Harmonische { fenster, toene, rechts_abweichung_dbfs: rechts_abweichung(&aufnahme.antwort) }
}

pub fn ton(antwort: &[f32], m: usize, segment: &TonSegment, fs: f64, latenz: usize) -> Ton {
    let k0 = segment.bin;
    let anfang = segment.start + segment.einschwingen + latenz;
    let w = fft_reell_halb(antwort[anfang..anfang + m].iter().map(|v| *v as f64), m);
    let halb = m / 2;
    // Amplitude je Punkt 0 … M/2
    let inv_m = 1.0 / m as f64;
    let inv_m2 = 2.0 * inv_m;
    let a: Vec<f64> = (0..=halb).map(|j| w[j].norm_sqr().sqrt() * if j == 0 || j == halb { inv_m } else { inv_m2 }).collect();
    let phase = |j: usize| wickeln(w[j].im.atan2(w[j].re).to_degrees() + 90.0);
    let frequenz = |j: usize| j as f64 * fs / m as f64;

    let mut rolle = vec![Rolle::Sonst; halb + 1];
    rolle[k0] = Rolle::Grundton;
    let grundton_dbfs = db(a[k0]);

    let mut harmonische = Vec::new();
    let mut ordnung = 2usize;
    while ordnung * k0 < halb {
        let j = ordnung * k0;
        rolle[j] = Rolle::Oberton;
        let pegel_dbfs = db(a[j]);
        harmonische.push(Oberton { ordnung: ordnung as u32, frequenz_hz: frequenz(j), pegel_dbfs, pegel_dbc: pegel_dbfs - grundton_dbfs, phase_grad: phase(j) });
        ordnung += 1;
    }
    let erste_alias_ordnung = ordnung;

    // Leistungssummen als Summen über die Punkte, nicht als Differenz großer Zahlen
    let (mut p_obertoene, mut p_ohne_grundton, mut p_rest) = (0.0f64, 0.0f64, 0.0f64);
    for j in 1..=halb {
        let leistung = a[j] * a[j];
        match rolle[j] {
            Rolle::Grundton => {}
            Rolle::Oberton => {
                p_obertoene += leistung;
                p_ohne_grundton += leistung;
            }
            Rolle::Sonst => {
                p_rest += leistung;
                p_ohne_grundton += leistung;
            }
        }
    }

    let mut gezaehlt = vec![false; halb + 1];
    let mut p_alias = 0.0f64;
    let mut alias = Vec::new();
    for ordnung in erste_alias_ordnung..=ALIAS_BIS_ORDNUNG {
        let mut j = (ordnung * k0) % m;
        if j > halb {
            j = m - j;
        }
        if j == 0 || rolle[j] != Rolle::Sonst || gezaehlt[j] {
            continue;
        }
        gezaehlt[j] = true;
        p_alias += a[j] * a[j];
        let pegel_dbfs = db(a[j]);
        if pegel_dbfs >= ALIAS_LISTE_AB_DBFS {
            alias.push(AliasAnteil { ordnung: ordnung as u32, bin: j as u32, frequenz_hz: frequenz(j), pegel_dbfs });
        }
    }

    // Top-SPITZEN in O(M) statt vollständigem Sortieren aller M/2 Bins (exakte Ordnung: a desc, j asc).
    let mut top: Vec<usize> = Vec::with_capacity(SPITZEN + 1);
    for j in 1..=halb {
        if rolle[j] != Rolle::Sonst {
            continue;
        }
        let aj = a[j];
        if top.len() < SPITZEN || aj > a[top[top.len() - 1]] {
            let pos = top
                .iter()
                .position(|&k| aj > a[k] || (aj == a[k] && j < k))
                .unwrap_or(top.len());
            if pos < SPITZEN {
                top.insert(pos, j);
                if top.len() > SPITZEN {
                    top.pop();
                }
            }
        }
    }
    let spitzen = top.into_iter().map(|j| Spitze { bin: j as u32, frequenz_hz: frequenz(j), pegel_dbfs: db(a[j]) }).collect();

    let pegel_ein_dbfs = db(segment.amplitude);
    Ton {
        bin: k0 as u32,
        frequenz_hz: frequenz(k0),
        pegel_ein_dbfs,
        grundton_dbfs,
        grundton_phase_grad: phase(k0),
        verstaerkung_db: grundton_dbfs - pegel_ein_dbfs,
        dc_dbfs: db(a[0]),
        thd_db: db_verhaeltnis(p_obertoene.sqrt(), a[k0]),
        thd_n_db: db_verhaeltnis(p_ohne_grundton.sqrt(), a[k0]),
        rest_db: db_verhaeltnis(p_rest.sqrt(), a[k0]),
        alias_db: db_verhaeltnis(p_alias.sqrt(), a[k0]),
        harmonische,
        alias,
        spitzen,
    }
}
