//! Wellenform-Übersichten: im Hintergrund aus der Datei berechnet (Min/Max in Stufen),
//! beim Zeichnen nur noch nachgeschlagen, nie aus den Rohdaten pro Bild.
use osynth_modell::Inhalt;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};

/// Frames pro Wert der feinsten Stufe; jede weitere Stufe fasst 4 zusammen.
pub const FEINSTE: u32 = 64;
const STUFEN: usize = 6;

#[derive(Debug)]
pub struct Stufe {
    pub frames_pro_wert: u32,
    pub min: Vec<f32>,
    pub max: Vec<f32>,
}

#[derive(Debug)]
pub struct Uebersicht {
    pub abtastrate: u32,
    pub frames: u64,
    pub stufen: Vec<Stufe>,
}

impl Uebersicht {
    /// Übersicht aus Frames (Kanäle bereits zu Min/Max je Frame zusammengefasst).
    pub fn aus_frames(abtastrate: u32, lo: &[f32], hi: &[f32]) -> Uebersicht {
        let frames = lo.len() as u64;
        let mut stufen = Vec::new();
        let n = lo.len().div_ceil(FEINSTE as usize);
        let mut min = Vec::with_capacity(n);
        let mut max = Vec::with_capacity(n);
        for (a, b) in lo.chunks(FEINSTE as usize).zip(hi.chunks(FEINSTE as usize)) {
            min.push(a.iter().copied().fold(f32::MAX, f32::min));
            max.push(b.iter().copied().fold(f32::MIN, f32::max));
        }
        stufen.push(Stufe { frames_pro_wert: FEINSTE, min, max });
        for _ in 1..STUFEN {
            let l = stufen.last().unwrap();
            let min: Vec<f32> = l.min.chunks(4).map(|c| c.iter().copied().fold(f32::MAX, f32::min)).collect();
            let max: Vec<f32> = l.max.chunks(4).map(|c| c.iter().copied().fold(f32::MIN, f32::max)).collect();
            let f = l.frames_pro_wert * 4;
            stufen.push(Stufe { frames_pro_wert: f, min, max });
        }
        Uebersicht { abtastrate, frames, stufen }
    }

    pub fn dauer_s(&self) -> f64 {
        self.frames as f64 / self.abtastrate.max(1) as f64
    }

    /// Min/Max im Bereich [a, b) in Frames. Wählt die gröbste Stufe, die noch mindestens
    /// einen Wert pro Bereich hat.
    pub fn min_max(&self, a: f64, b: f64) -> Option<(f32, f32)> {
        if b <= 0.0 || a >= self.frames as f64 || b <= a {
            return None;
        }
        let breite = b - a;
        let stufe = self
            .stufen
            .iter()
            .rev()
            .find(|s| (s.frames_pro_wert as f64) <= breite)
            .unwrap_or(&self.stufen[0]);
        let f = stufe.frames_pro_wert as f64;
        let i0 = (a.max(0.0) / f).floor() as usize;
        let i1 = ((b / f).ceil() as usize).min(stufe.min.len()).max(i0 + 1).min(stufe.min.len());
        if i0 >= i1 {
            return None;
        }
        let lo = stufe.min[i0..i1].iter().copied().fold(f32::MAX, f32::min);
        let hi = stufe.max[i0..i1].iter().copied().fold(f32::MIN, f32::max);
        Some((lo, hi))
    }
}

/// WAV lesen und Übersicht bauen.
pub fn berechnen(pfad: &Path) -> Result<Uebersicht, String> {
    let mut r = hound::WavReader::open(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let spec = r.spec();
    let k = spec.channels.max(1) as usize;
    let n = r.duration() as usize;
    let mut lo = vec![f32::MAX; n];
    let mut hi = vec![f32::MIN; n];
    let mut ablegen = |i: usize, v: f32| {
        let f = i / k;
        if f < n {
            lo[f] = lo[f].min(v);
            hi[f] = hi[f].max(v);
        }
    };
    match spec.sample_format {
        hound::SampleFormat::Float => {
            for (i, s) in r.samples::<f32>().enumerate() {
                ablegen(i, s.map_err(|e| e.to_string())?);
            }
        }
        hound::SampleFormat::Int => {
            let skala = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
            for (i, s) in r.samples::<i32>().enumerate() {
                ablegen(i, s.map_err(|e| e.to_string())? as f32 * skala);
            }
        }
    }
    Ok(Uebersicht::aus_frames(spec.sample_rate, &lo, &hi))
}

enum Eintrag {
    Laedt,
    Fertig(Arc<Uebersicht>),
    Fehler(String),
}

/// Zwischenspeicher aller Übersichten, nach Sample-Inhalt.
pub struct Wellenformen {
    eintraege: HashMap<Inhalt, Eintrag>,
    tx: Sender<(Inhalt, Result<Uebersicht, String>)>,
    rx: Receiver<(Inhalt, Result<Uebersicht, String>)>,
}

impl Default for Wellenformen {
    fn default() -> Self {
        let (tx, rx) = channel();
        Wellenformen { eintraege: HashMap::new(), tx, rx }
    }
}

impl Wellenformen {
    /// Fertige Ergebnisse übernehmen. Liefert true, wenn neue da sind (neu zeichnen).
    pub fn abholen(&mut self) -> bool {
        let mut neu = false;
        while let Ok((inhalt, r)) = self.rx.try_recv() {
            neu = true;
            self.eintraege.insert(
                inhalt,
                match r {
                    Ok(u) => Eintrag::Fertig(Arc::new(u)),
                    Err(e) => Eintrag::Fehler(e),
                },
            );
        }
        neu
    }

    /// Übersicht holen; fehlt sie, wird sie im Hintergrund berechnet.
    pub fn holen(&mut self, inhalt: &Inhalt, pfad: impl FnOnce() -> PathBuf, ctx: &eframe::egui::Context) -> Option<Arc<Uebersicht>> {
        match self.eintraege.get(inhalt) {
            Some(Eintrag::Fertig(u)) => Some(u.clone()),
            Some(Eintrag::Laedt) | Some(Eintrag::Fehler(_)) => None,
            None => {
                self.eintraege.insert(inhalt.clone(), Eintrag::Laedt);
                let tx = self.tx.clone();
                let pfad = pfad();
                let inhalt = inhalt.clone();
                let ctx = ctx.clone();
                std::thread::Builder::new()
                    .name("osynth-wellenform".into())
                    .spawn(move || {
                        let r = berechnen(&pfad);
                        let _ = tx.send((inhalt, r));
                        ctx.request_repaint();
                    })
                    .ok();
                None
            }
        }
    }

    /// Fertige Übersicht direkt eintragen (z. B. gleich nach dem Import).
    pub fn eintragen(&mut self, inhalt: Inhalt, u: Uebersicht) {
        self.eintraege.insert(inhalt, Eintrag::Fertig(Arc::new(u)));
    }

    pub fn fehler(&self, inhalt: &Inhalt) -> Option<&str> {
        match self.eintraege.get(inhalt) {
            Some(Eintrag::Fehler(e)) => Some(e),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stufen_und_bereich() {
        let n = 100_000;
        let lo: Vec<f32> = (0..n).map(|i| if i == 50_000 { -0.9 } else { -0.1 }).collect();
        let hi: Vec<f32> = (0..n).map(|i| if i == 70_000 { 0.8 } else { 0.1 }).collect();
        let u = Uebersicht::aus_frames(48000, &lo, &hi);
        assert_eq!(u.stufen.len(), STUFEN);
        assert_eq!(u.stufen[1].frames_pro_wert, 256);
        assert_eq!(u.min_max(0.0, n as f64), Some((-0.9, 0.8)));
        assert_eq!(u.min_max(0.0, 1000.0), Some((-0.1, 0.1)));
        // Spitze bleibt in jeder Stufe sichtbar
        let (a, _) = u.min_max(49_000.0, 51_000.0).unwrap();
        assert_eq!(a, -0.9);
        assert_eq!(u.min_max(n as f64, n as f64 + 10.0), None);
        assert!((u.dauer_s() - n as f64 / 48000.0).abs() < 1e-12);
    }

    #[test]
    fn wav_lesen() {
        let dir = std::env::temp_dir().join(format!("osynth-wf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let pfad = dir.join("t.wav");
        let spec = hound::WavSpec { channels: 2, sample_rate: 44100, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&pfad, spec).unwrap();
        for i in 0..4410 {
            w.write_sample(if i == 100 { i16::MAX } else { 0i16 }).unwrap();
            w.write_sample(0i16).unwrap();
        }
        w.finalize().unwrap();
        let u = berechnen(&pfad).unwrap();
        assert_eq!(u.frames, 4410);
        let (_, hi) = u.min_max(0.0, 4410.0).unwrap();
        assert!(hi > 0.99);
        std::fs::remove_dir_all(&dir).ok();
    }
}
