//! Gemeinsame Helfer der EQ-Tests: Alles läuft über `Instanz::prozess`, also durch das echte
//! Gerät mit Parameter-Abgleich, wie in der Engine.
#![allow(dead_code)]
use osynth_geraete::eq::soll::Komplex;
use osynth_geraete::{Geteilt, Instanz, messung};
use osynth_modell::{EigenGeraet, EqBand, EqEinstellung, EqTyp};
use std::sync::Arc;

pub const BLOCK: usize = 512;

/// EQ mit diesen Bändern (Plätze 0, 1, 2 …).
pub fn eq(baender: &[EqBand]) -> EqEinstellung {
    let mut e = EqEinstellung::default();
    for (i, b) in baender.iter().enumerate() {
        e.baender.push(EqBand { platz: i as u8, ..b.clone() });
    }
    e
}

pub fn band(typ: EqTyp, frequenz: f64, gain_db: f64, q: f64, flanke: u32) -> EqBand {
    EqBand { typ, gain_db, q, flanke, ..EqBand::neu(0, frequenz) }
}

pub fn instanz(e: &EqEinstellung, abtastrate: f64) -> (Arc<Geteilt>, Instanz) {
    let g = Geteilt::neu(&EigenGeraet::KanalEq(e.clone()));
    let i = Instanz::neu(g.clone(), abtastrate, BLOCK);
    (g, i)
}

/// Signal in Blöcken der Größe `block` durch die Instanz schicken.
pub fn durchlauf(inst: &mut Instanz, l: &mut [f32], r: &mut [f32], sidechain: Option<(&[f32], &[f32])>, block: usize) {
    let n = l.len();
    let mut pos = 0;
    while pos < n {
        let bis = (pos + block).min(n);
        let sc = sidechain.map(|(a, b)| [&a[pos..bis], &b[pos..bis]]);
        inst.prozess(&mut l[pos..bis], &mut r[pos..bis], sc);
        pos = bis;
    }
}

/// Impulsantwort beider Kanäle (Impuls der Höhe 0,5 auf `links` bzw. `rechts`).
pub fn impulsantwort(e: &EqEinstellung, abtastrate: f64, n: usize, links: f32, rechts: f32) -> (Vec<f32>, Vec<f32>) {
    let (_g, mut inst) = instanz(e, abtastrate);
    let mut l = messung::impuls(links, n);
    let mut r = messung::impuls(rechts, n);
    durchlauf(&mut inst, &mut l, &mut r, None, BLOCK);
    (l, r)
}

/// Gemessener Frequenzgang des linken Kanals (Impuls auf beiden Kanälen).
pub fn frequenzgang(e: &EqEinstellung, abtastrate: f64, n: usize, frequenzen: &[f64]) -> Vec<Komplex> {
    let (l, _) = impulsantwort(e, abtastrate, n, 0.5, 0.5);
    messung::frequenzgang(&l, 0.5, frequenzen, abtastrate)
}

/// Länge der Impulsantwort, die für dieses Band reicht (tiefe, schmale Bänder klingen lang aus).
pub fn laenge(b: &EqBand, abtastrate: f64) -> usize {
    let perioden = 40.0 * b.q.max(1.0) * (b.ordnung() as f64 / 2.0).max(1.0);
    ((perioden / b.frequenz.min(abtastrate / 4.0) * abtastrate) as usize).clamp(1 << 13, 1 << 19).next_power_of_two()
}

/// Deterministisches Rauschen, gleichverteilt in ±`amplitude`.
pub fn rauschen(n: usize, amplitude: f32, saat: u64) -> Vec<f32> {
    let mut z = saat.wrapping_mul(0x9E3779B97F4A7C15) | 1;
    (0..n)
        .map(|_| {
            z ^= z << 13;
            z ^= z >> 7;
            z ^= z << 17;
            ((z >> 40) as f32 / (1u64 << 23) as f32 - 1.0) * amplitude
        })
        .collect()
}

/// Rosa Rauschen (Filter nach Paul Kellett über weißem Rauschen), Effektivwert rund
/// `amplitude` / 4.
pub fn rosa(n: usize, amplitude: f32, saat: u64) -> Vec<f32> {
    let mut b = [0.0f64; 7];
    rauschen(n, 1.0, saat)
        .into_iter()
        .map(|w| {
            let w = w as f64;
            b[0] = 0.99886 * b[0] + w * 0.0555179;
            b[1] = 0.99332 * b[1] + w * 0.0750759;
            b[2] = 0.96900 * b[2] + w * 0.1538520;
            b[3] = 0.86650 * b[3] + w * 0.3104856;
            b[4] = 0.55000 * b[4] + w * 0.5329522;
            b[5] = -0.7616 * b[5] - w * 0.0168980;
            let p = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
            b[6] = w * 0.115926;
            (p * 0.11 * amplitude as f64) as f32
        })
        .collect()
}
