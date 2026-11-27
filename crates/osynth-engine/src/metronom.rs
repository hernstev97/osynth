//! Metronom: eigener kurzer Klick, Akzent auf Zählzeit 1.
//!
//! Der Klick ist ein kurzer Sinus mit schneller Abklingkurve (30 ms). Akzent: 1760 Hz,
//! sonst 1320 Hz. Er geht hinter dem Master-Fader direkt auf den Ausgang (wie in Logic nicht
//! durch die Master-Kette) und nicht in den Export.
use crate::gemeinsam::MAX_STUECKE;

pub(crate) struct Metronom {
    akzent: Box<[f32]>,
    normal: Box<[f32]>,
    /// laufender Klick: (Position im Klick, Akzent)
    stimme: Option<(usize, bool)>,
    /// Klick-Anfänge im aktuellen Block: (Offset, Akzent)
    anfaenge: [(u32, bool); MAX_STUECKE],
    n_anfaenge: usize,
}

fn klick(sr: f64, frequenz: f64) -> Box<[f32]> {
    let n = (sr * 0.03) as usize;
    let anstieg = (sr * 0.0005).max(1.0);
    (0..n)
        .map(|i| {
            let t = i as f64 / sr;
            let a = (i as f64 / anstieg).min(1.0);
            let ende = ((n - i) as f64 / anstieg).min(1.0);
            ((std::f64::consts::TAU * frequenz * t).sin() * (-t / 0.007).exp() * a * ende * 0.9) as f32
        })
        .collect::<Vec<_>>()
        .into_boxed_slice()
}

impl Metronom {
    pub fn neu(sr: f64) -> Self {
        Metronom {
            akzent: klick(sr, 1760.0),
            normal: klick(sr, 1320.0),
            stimme: None,
            anfaenge: [(0, false); MAX_STUECKE],
            n_anfaenge: 0,
        }
    }

    /// Klick-Anfänge im Stück `[s0, s0+len)` suchen. `zaehlzeit` in Schlägen, `takt` in Schlägen.
    pub fn stueck(&mut self, zeit: &crate::zeit::Zeitachse, s0: i64, len: usize, off: usize, zaehlzeit: f64, takt: f64) {
        let b0 = zeit.schlag(s0);
        let mut k = (b0 / zaehlzeit).floor() as i64 - 1;
        let s1 = s0 + len as i64;
        loop {
            let b = k as f64 * zaehlzeit;
            let s = zeit.sample(b);
            if s >= s1 {
                break;
            }
            if s >= s0 && self.n_anfaenge < MAX_STUECKE {
                let im_takt = (b / takt).round() * takt;
                let akzent = (b - im_takt).abs() < 1e-6;
                self.anfaenge[self.n_anfaenge] = ((off as i64 + s - s0) as u32, akzent);
                self.n_anfaenge += 1;
            }
            k += 1;
        }
    }

    /// Den Klick des Blocks in `l`/`r` addieren (Länge `n`), mit Faktor `g`.
    pub fn rendern(&mut self, l: &mut [f32], r: &mut [f32], g: f32) {
        let n = l.len().min(r.len());
        let mut a = 0;
        for i in 0..n {
            while a < self.n_anfaenge && self.anfaenge[a].0 as usize <= i {
                self.stimme = Some((0, self.anfaenge[a].1));
                a += 1;
            }
            if let Some((pos, akz)) = self.stimme {
                let k = if akz { &self.akzent } else { &self.normal };
                if pos < k.len() {
                    let x = k[pos] * g;
                    l[i] += x;
                    r[i] += x;
                    self.stimme = Some((pos + 1, akz));
                } else {
                    self.stimme = None;
                }
            }
        }
        self.n_anfaenge = 0;
    }

    pub fn stumm(&mut self) {
        self.stimme = None;
        self.n_anfaenge = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zeit::Zeitachse;

    #[test]
    fn klick_auf_jeder_zaehlzeit() {
        let z = Zeitachse::neu(48000.0, 120.0);
        let mut m = Metronom::neu(48000.0);
        let mut anf = Vec::new();
        let n = 256;
        for b in 0..(48000 * 3 / n) {
            let s0 = (b * n) as i64;
            m.stueck(&z, s0, n, 0, 1.0, 4.0);
            for a in &m.anfaenge[..m.n_anfaenge] {
                anf.push((s0 + a.0 as i64, a.1));
            }
            let mut l = vec![0.0; n];
            let mut r = vec![0.0; n];
            m.rendern(&mut l, &mut r, 1.0);
        }
        // 3 s bei 120 BPM = 6 Schläge
        assert_eq!(anf, vec![(0, true), (24000, false), (48000, false), (72000, false), (96000, true), (120000, false)]);
    }
}
