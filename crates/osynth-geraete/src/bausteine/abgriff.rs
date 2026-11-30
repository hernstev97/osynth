//! Abgriff für den Analyzer: Der Audio-Thread schreibt die neuesten Samples in einen Ring aus
//! Atomics, die Oberfläche liest sie für das Spektrum. Ohne Sperre, ohne Reservierung. Ein
//! Lesen mitten im Schreiben ergibt höchstens ein paar verrutschte Samples, was für eine
//! Anzeige unerheblich ist.
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// Länge des Rings in Samples (Zweierpotenz). Reicht für eine FFT mit 16384 Punkten.
pub const ABGRIFF_LAENGE: usize = 32_768;

pub struct Abgriff {
    puffer: Box<[AtomicU32]>,
    /// Zahl der insgesamt geschriebenen Samples
    stand: AtomicU64,
}

impl Default for Abgriff {
    fn default() -> Self {
        Abgriff::neu()
    }
}

impl Abgriff {
    pub fn neu() -> Abgriff {
        Abgriff { puffer: (0..ABGRIFF_LAENGE).map(|_| AtomicU32::new(0)).collect(), stand: AtomicU64::new(0) }
    }

    /// Audio-Thread: Mono-Summe `(l + r) / 2` anhängen.
    #[inline]
    pub fn schreiben(&self, l: &[f32], r: &[f32]) {
        let mut p = self.stand.load(Ordering::Relaxed) as usize;
        for (a, b) in l.iter().zip(r) {
            self.puffer[p & (ABGRIFF_LAENGE - 1)].store(((a + b) * 0.5).to_bits(), Ordering::Relaxed);
            p = p.wrapping_add(1);
        }
        self.stand.fetch_add(l.len().min(r.len()) as u64, Ordering::Release);
    }

    /// Zahl der insgesamt geschriebenen Samples (wächst nur, wenn der Audio-Thread schreibt).
    pub fn stand(&self) -> u64 {
        self.stand.load(Ordering::Acquire)
    }

    /// Oberfläche: die letzten `ziel.len()` Samples lesen (ältestes zuerst). Was noch nie
    /// geschrieben wurde, ist 0.
    pub fn lesen(&self, ziel: &mut [f32]) {
        let n = ziel.len().min(ABGRIFF_LAENGE);
        let ende = self.stand() as usize;
        let leer = ziel.len() - n;
        ziel[..leer].fill(0.0);
        for (i, z) in ziel[leer..].iter_mut().enumerate() {
            let p = ende.wrapping_sub(n).wrapping_add(i);
            *z = f32::from_bits(self.puffer[p & (ABGRIFF_LAENGE - 1)].load(Ordering::Relaxed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn die_letzten_samples() {
        let a = Abgriff::neu();
        let l: Vec<f32> = (0..50_000).map(|i| i as f32).collect();
        for stueck in l.chunks(480) {
            a.schreiben(stueck, stueck);
        }
        assert_eq!(a.stand(), 50_000);
        let mut z = [0.0f32; 8];
        a.lesen(&mut z);
        assert_eq!(z, [49_992.0, 49_993.0, 49_994.0, 49_995.0, 49_996.0, 49_997.0, 49_998.0, 49_999.0]);
    }
}
