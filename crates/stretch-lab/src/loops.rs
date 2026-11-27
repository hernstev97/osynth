//! Baut die beiden Test-Loops aus CC0-Einzelsamples (VCSL) zusammen.
//!
//! Weil wir die Loops selbst sequenzieren, können wir sie auch im neuen Tempo bzw. in der neuen
//! Tonhöhe „neu einspielen“. Das ist die ideale Referenz („Ideal“), an der sich die Verfahren
//! messen lassen: gleiche Noten, gleiche Samples, nur neu gespielt.

use crate::dsp::{Resampler, Stereo};
use std::collections::HashMap;
use std::path::Path;

pub const SR: u32 = 48000;
pub const BPM: f64 = 120.0;
pub const BEATS: f64 = 8.0; // 2 Takte 4/4

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize)]
pub enum LoopKind {
    Drums,
    Keys,
}
impl LoopKind {
    pub const ALL: [LoopKind; 2] = [LoopKind::Drums, LoopKind::Keys];
    pub fn id(self) -> &'static str {
        match self {
            LoopKind::Drums => "drums",
            LoopKind::Keys => "keys",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            LoopKind::Drums => "Drum-Loop",
            LoopKind::Keys => "Melodie-Loop (Klavier + Vibraphon)",
        }
    }
    pub fn file_name(self) -> String {
        format!("{}_120bpm.wav", self.id())
    }
}

struct Ev {
    beat: f64,
    file: String,
    /// Transposition gegenüber dem Sample in Halbtönen
    transpose: f64,
    gain_db: f64,
    pan: f32,
    /// Notenlänge in Beats (danach Ausblende), None = Sample ausklingen lassen
    dur: Option<f64>,
    release_ms: f64,
}

fn midi(name: &str) -> i32 {
    let (letter, rest) = name.split_at(1);
    let (acc, oct) = if let Some(r) = rest.strip_prefix('#') { (1, r) } else if let Some(r) = rest.strip_prefix('b') { (-1, r) } else { (0, rest) };
    let base = match letter {
        "C" => 0,
        "D" => 2,
        "E" => 4,
        "F" => 5,
        "G" => 7,
        "A" => 9,
        "B" => 11,
        _ => panic!("Note {name}"),
    };
    let oct: i32 = oct.parse().unwrap();
    12 * (oct + 1) + base + acc
}

/// Nächstes Sample aus einer Liste von Notennamen wählen und Transposition zurückgeben.
fn pick(note: &str, have: &[&str], pattern: &str) -> (String, f64) {
    let m = midi(note);
    let best = have.iter().min_by_key(|h| (midi(h) - m).abs()).unwrap();
    (pattern.replace("{}", best), (m - midi(best)) as f64)
}

fn drum_events() -> Vec<Ev> {
    let mut v = Vec::new();
    let mut hit = |step: f64, file: &str, gain_db: f64, pan: f32, dur: Option<f64>, rel: f64| {
        v.push(Ev { beat: step / 4.0, file: file.into(), transpose: 0.0, gain_db, pan, dur, release_ms: rel });
    };
    let kick = "BDrumNew_hit_v7_rr1_Sum.wav";
    let kick2 = "BDrumNew_hit_v5_rr1_Sum.wav";
    for s in [0.0, 6.0, 10.0] {
        hit(s, if s == 0.0 { kick } else { kick2 }, 0.0, 0.0, Some(0.75), 80.0);
    }
    for s in [16.0, 19.0, 24.0, 27.0] {
        hit(s, if s == 16.0 { kick } else { kick2 }, -1.5, 0.0, Some(0.75), 80.0);
    }
    // Snare auf 2 und 4, dazu leise Ghost-Notes; Clap auf der 4 im zweiten Takt
    for (i, s) in [4.0, 12.0, 20.0, 28.0].into_iter().enumerate() {
        let f = if i % 2 == 0 { "Snare2_HitSN_v7_rr1_Mid.wav" } else { "Snare2_HitSN_v7_rr2_Mid.wav" };
        hit(s, f, -3.0, 0.05, Some(1.0), 120.0);
    }
    for s in [15.0, 23.0, 30.0] {
        hit(s, "Snare2_HitSN_v3_rr1_Mid.wav", -17.0, 0.05, Some(0.4), 60.0);
    }
    hit(28.0, "Clap_rr1.wav", -10.0, -0.1, None, 0.0);
    // Hi-Hat: Achtel kräftig, Sechzehntel leise, offene Hat am Ende (abgestoppt zur Eins)
    for s in 0..32 {
        if s == 30 || s == 31 {
            continue;
        }
        let sf = s as f64;
        if s % 2 == 0 {
            let f = if s % 4 == 0 { "HiHat_HitC_v3_rr1_Mid.wav" } else { "HiHat_HitC_v3_rr2_Mid.wav" };
            hit(sf, f, -13.0, -0.35, Some(0.5), 40.0);
        } else {
            hit(sf, "HiHat_HitC_v1_rr1_Mid.wav", -21.0, -0.35, Some(0.25), 30.0);
        }
    }
    hit(30.0, "HiHat_HitO_rr1_Mid.wav", -14.0, -0.35, Some(0.5), 35.0);
    // Shaker leise rechts auf den Offbeats
    for s in [2.0, 6.0, 10.0, 14.0, 18.0, 22.0, 26.0, 30.0] {
        hit(s, "Mid_ShakerDouble_Down_rr1.wav", -20.0, 0.5, None, 0.0);
    }
    v
}

fn keys_events() -> Vec<Ev> {
    let piano = ["C2", "G2", "C3", "G3", "C4", "G4"];
    let vibes = ["B3", "D4", "F4", "A4", "C5", "E5"];
    let mut v = Vec::new();
    // Akkorde (Klavier): Am9 – Fmaj7 – Cadd9 – G6, je 2 Beats, mit Nachschlag auf „und“ von 2
    let chords: [&[&str]; 4] = [
        &["A2", "E3", "G3", "B3", "C4"],
        &["F2", "C3", "E3", "A3", "C4"],
        &["C3", "G3", "D4", "E4"],
        &["G2", "D3", "B3", "E4"],
    ];
    for (i, ch) in chords.iter().enumerate() {
        let b = 2.0 * i as f64;
        for (j, n) in ch.iter().enumerate() {
            let (file, tr) = pick(n, &piano, "Upright1_Sus_{}_vl2_rr1.wav");
            let pan = -0.3 + 0.6 * j as f32 / (ch.len() - 1) as f32;
            let g = if j == 0 { -8.0 } else { -12.0 };
            v.push(Ev { beat: b, file: file.clone(), transpose: tr, gain_db: g, pan, dur: Some(1.4), release_ms: 180.0 });
            if j > 0 {
                v.push(Ev { beat: b + 1.5, file, transpose: tr, gain_db: g - 5.0, pan, dur: Some(0.45), release_ms: 150.0 });
            }
        }
    }
    // Melodie (Vibraphon, harte Schlägel)
    let mel: [(f64, &str, f64); 14] = [
        (0.0, "E5", 0.0),
        (0.5, "C5", -3.0),
        (1.0, "A4", -2.0),
        (1.5, "C5", -4.0),
        (2.5, "D5", -1.0),
        (3.0, "C5", -3.0),
        (3.5, "A4", -4.0),
        (4.0, "G4", -1.0),
        (4.5, "A4", -3.0),
        (5.0, "C5", -2.0),
        (6.0, "E5", 0.0),
        (6.5, "D5", -3.0),
        (7.0, "C5", -2.0),
        (7.5, "A4", -4.0),
    ];
    for (b, n, g) in mel {
        let (file, tr) = pick(n, &vibes, "Vibes_hard_{}_v2_rr1_Main.wav");
        v.push(Ev { beat: b, file, transpose: tr, gain_db: g - 7.0, pan: 0.15, dur: Some(0.9), release_ms: 200.0 });
    }
    v
}

pub struct Library {
    samples: HashMap<String, Stereo>,
}

impl Library {
    pub fn load(dir: &Path) -> Self {
        let rs = Resampler::default();
        let mut samples = HashMap::new();
        let mut names: Vec<String> = drum_events().into_iter().chain(keys_events()).map(|e| e.file).collect();
        names.sort();
        names.dedup();
        for name in names {
            let p = dir.join(&name);
            if !p.exists() {
                panic!("{} fehlt – bitte tools/fetch-sounds.sh ausführen", p.display());
            }
            let raw = crate::dsp::read_wav(&p);
            let a = if raw.sr == SR { raw } else { rs.resample_stereo(&raw, raw.sr as f64 / SR as f64, SR) };
            // Stille am Anfang abschneiden (bis 0,5 ms vor dem ersten Ausschlag über 1 % des Spitzenwerts)
            let pk = a.peak();
            let first = (0..a.len()).find(|&i| a.ch[0][i].abs().max(a.ch[1][i].abs()) > 0.01 * pk).unwrap_or(0);
            let start = first.saturating_sub(24);
            let mut a = a.slice(start, a.len() - start);
            // Jedes Sample auf Spitze 0 dBFS normieren (VCSL-Aufnahmen haben sehr unterschiedliche Pegel);
            // die Mischung entsteht dann allein über die Pegel in den Events.
            a.gain(1.0 / pk);
            samples.insert(name, a);
        }
        Self { samples }
    }

    /// Spielt den Loop im Tempo `bpm` und um `transpose` Halbtöne versetzt.
    /// Ausklänge über das Loop-Ende hinaus werden an den Anfang gefaltet, damit der Loop nahtlos ist.
    pub fn render(&self, kind: LoopKind, bpm: f64, transpose: f64) -> Stereo {
        let events = match kind {
            LoopKind::Drums => drum_events(),
            LoopKind::Keys => keys_events(),
        };
        let spb = 60.0 / bpm * SR as f64; // Samples pro Beat
        let len = (BEATS * spb).round() as usize;
        let mut out = Stereo::silent(SR, len);
        let rs = Resampler::new(24, 512, 9.0);
        for e in &events {
            let s = &self.samples[&e.file];
            let step = 2f64.powf((e.transpose + transpose) / 12.0);
            let start = (e.beat * spb).round() as usize;
            let full = (s.len() as f64 / step).floor() as usize;
            let (play, rel) = match e.dur {
                Some(d) => {
                    let dl = (d * spb).round() as usize;
                    let rl = (e.release_ms * SR as f64 / 1000.0) as usize;
                    ((dl + rl).min(full), rl)
                }
                None => (full, 0),
            };
            let play = play.min(len); // nie länger als der Loop
            let g = 10f64.powf(e.gain_db / 20.0) as f32;
            let ang = (e.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
            let pans = [ang.cos() * std::f32::consts::SQRT_2, ang.sin() * std::f32::consts::SQRT_2];
            for c in 0..2 {
                let src = &s.ch[c];
                let cutoff = if step > 1.0 { 0.97 / step } else { 0.97 };
                for i in 0..play {
                    let v = if (step - 1.0).abs() < 1e-12 { src[i] } else { rs.read(src, i as f64 * step, cutoff) };
                    let mut env = 1.0f32;
                    if rel > 0 && i + rel > play {
                        let t = (play - i) as f32 / rel as f32;
                        env = 0.5 - 0.5 * (std::f32::consts::PI * t).cos();
                    }
                    out.ch[c][(start + i) % len] += v * g * pans[c] * env;
                }
            }
        }
        out
    }
}

/// Gemeinsamer Pegel für Original und Ideal-Varianten eines Loops: Spitze des Originals auf −1 dBFS.
pub fn master_gain(orig: &Stereo) -> f32 {
    10f32.powf(-1.0 / 20.0) / orig.peak()
}
