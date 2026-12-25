//! Verfahren 13: zwei Töne gleichzeitig. Mischprodukte p·f_a + q·f_b, getrennt nach solchen
//! unter der halben Abtastrate und solchen, die darüber liegen und zurückfalten.
use super::{db_verhaeltnis, fft_reell_halb, rechts_abweichung};
use crate::aufnahme::Aufnahme;
use crate::db;
use crate::ergebnis::{Produkt, Zweiton};

/// Höchste Ordnung |p| + |q| der Mischprodukte.
pub const ORDNUNG_MAX: i64 = 9;
/// Ab diesem Pegel steht ein Produkt in der Liste.
const LISTE_AB_DBFS: f64 = -160.0;

/// Mischprodukte in fester Reihenfolge: Ordnung aufsteigend, p absteigend, q erst positiv, dann
/// negativ. Je (p, q, Punkt nach dem Falten, gefaltet). Jeder Punkt zählt einmal (erstes Produkt),
/// ausgenommen sind 0 und die beiden Töne.
pub fn produkte(bin_a: usize, bin_b: usize, m: usize) -> Vec<(i32, i32, usize, bool)> {
    let mut belegt = vec![false; m / 2 + 1];
    belegt[0] = true;
    belegt[bin_a] = true;
    belegt[bin_b] = true;
    let mut aus = Vec::new();
    for ordnung in 2..=ORDNUNG_MAX {
        for p in (0..=ordnung).rev() {
            let q_betrag = ordnung - p;
            let vorzeichen: &[i64] = if p == 0 || q_betrag == 0 { &[1] } else { &[1, -1] };
            for v in vorzeichen {
                let q = v * q_betrag;
                let roh = (p * bin_a as i64 + q * bin_b as i64).unsigned_abs() as usize;
                let gefaltet = 2 * roh > m;
                let mut j = roh % m;
                if 2 * j > m {
                    j = m - j;
                }
                if !belegt[j] {
                    belegt[j] = true;
                    aus.push((p as i32, q as i32, j, gefaltet));
                }
            }
        }
    }
    aus
}

/// Punkt des Produkts p·f_a + q·f_b nach dem Falten.
fn punkt(p: i64, q: i64, bin_a: usize, bin_b: usize, m: usize) -> usize {
    let j = (p * bin_a as i64 + q * bin_b as i64).unsigned_abs() as usize % m;
    if 2 * j > m { m - j } else { j }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn auswerten(aufnahme: &Aufnahme, m: usize, einschwingen: usize, bin_a: usize, bin_b: usize, amplitude_a: f64, amplitude_b: f64) -> Zweiton {
    let fall = &aufnahme.fall;
    let fs = fall.abtastrate as f64;
    let anfang = einschwingen + fall.latenz_gemeldet as usize;
    let w = fft_reell_halb(aufnahme.antwort.l[anfang..anfang + m].iter().map(|v| *v as f64), m);
    let halb = m / 2;
    let inv_m = 1.0 / m as f64;
    let inv_m2 = 2.0 * inv_m;
    let a: Vec<f64> = (0..=halb).map(|j| w[j].norm_sqr().sqrt() * if j == 0 || j == halb { inv_m } else { inv_m2 }).collect();
    let bezug = a[bin_a].max(a[bin_b]);
    let liste = produkte(bin_a, bin_b, m);
    let mut ist_produkt = vec![false; halb + 1];
    let (mut unter, mut gefaltet) = (0.0f64, 0.0f64);
    let mut produkte_aus = Vec::new();
    for &(p, q, j, falt) in &liste {
        ist_produkt[j] = true;
        if falt {
            gefaltet += a[j] * a[j];
        } else {
            unter += a[j] * a[j];
        }
        let pegel_dbfs = db(a[j]);
        if pegel_dbfs >= LISTE_AB_DBFS {
            produkte_aus.push(Produkt { p, q, bin: j as u32, frequenz_hz: j as f64 * fs / m as f64, gefaltet: falt, pegel_dbfs, pegel_dbc: pegel_dbfs - db(bezug) });
        }
    }
    let rest: f64 = (1..=halb).filter(|&j| j != bin_a && j != bin_b && !ist_produkt[j]).map(|j| a[j] * a[j]).sum();
    let (ka, kb) = (bin_a, bin_b);
    let imd3 = a[punkt(2, -1, ka, kb, m)].max(a[punkt(-1, 2, ka, kb, m)]);
    Zweiton {
        fenster: m,
        frequenz_a_hz: ka as f64 * fs / m as f64,
        frequenz_b_hz: kb as f64 * fs / m as f64,
        ein_a_dbfs: db(amplitude_a),
        ein_b_dbfs: db(amplitude_b),
        ton_a_dbfs: db(a[ka]),
        ton_b_dbfs: db(a[kb]),
        differenz_dbc: db_verhaeltnis(a[punkt(1, -1, ka, kb, m)], bezug),
        imd3_dbc: db_verhaeltnis(imd3, bezug),
        falt_summe_dbc: db_verhaeltnis(gefaltet.sqrt(), bezug),
        produkt_summe_dbc: db_verhaeltnis(unter.sqrt(), bezug),
        rest_dbc: db_verhaeltnis(rest.sqrt(), bezug),
        produkte: produkte_aus,
        rechts_abweichung_dbfs: rechts_abweichung(&aufnahme.antwort),
    }
}
