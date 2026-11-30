//! Gemeinsame Helfer der Integrationstests.
#![allow(dead_code)]
use osynth_engine::{PruefOptionen, Pruefstand, SampleQuelle};
use osynth_modell::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const SR: u32 = 48000;

/// Eigener leerer Ordner je Test.
pub fn ordner(name: &str) -> PathBuf {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("osynth-engine-test-{}-{name}-{k}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// WAV (32 Bit float) schreiben und als Sample-Verweis liefern.
pub fn wav(dir: &Path, name: &str, kanaele: &[Vec<f32>], rate: u32) -> SampleVerweis {
    let pfad = dir.join(name);
    let spec = hound::WavSpec { channels: kanaele.len() as u16, sample_rate: rate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(&pfad, spec).unwrap();
    for i in 0..kanaele[0].len() {
        for k in kanaele {
            w.write_sample(k[i]).unwrap();
        }
    }
    w.finalize().unwrap();
    let bytes = std::fs::read(&pfad).unwrap();
    SampleVerweis { datei: name.into(), inhalt: Inhalt::von_bytes(&bytes), bytes: bytes.len() as u64 }
}

pub struct Quelle(pub PathBuf);

impl SampleQuelle for Quelle {
    fn pfad(&self, s: &SampleVerweis) -> PathBuf {
        self.0.join(&s.datei)
    }
}

pub fn pruefstand(dir: &Path) -> Pruefstand {
    Pruefstand::mit(SR, Box::new(Quelle(dir.to_path_buf())), PruefOptionen { metronom: false, ..Default::default() })
}

/// Konstantes Stereo-Signal (Gleichspannung), `sek` Sekunden.
pub fn gleich(l: f32, r: f32, sek: f64) -> Vec<Vec<f32>> {
    let n = (SR as f64 * sek) as usize;
    vec![vec![l; n], vec![r; n]]
}

pub fn audio_clip(spur: &mut Spur, sample: SampleVerweis, position: f64, laenge: f64) -> String {
    spur.clip_hinzufuegen("Clip", position, laenge, ClipInhalt::Audio(AudioClip::neu(sample))).id.clone()
}

/// Projekt laden, Samples rendern lassen, abspielen.
pub fn starten(ps: &mut Pruefstand, p: &Projekt) {
    ps.projekt(p);
    ps.warten(Duration::from_secs(20)).unwrap();
    ps.befehl(osynth_engine::Befehl::Abspielen);
    ps.pflegen();
}

pub fn db(x: f64) -> f32 {
    db_zu_faktor(x) as f32
}

/// Der Plugin-Host sucht `osynth-plugin-worker` neben der laufenden Binärdatei. Für Tests liegt
/// er in `target/debug`; dann legen wir einen Verweis daneben.
pub fn worker_bereit() -> bool {
    let exe = std::env::current_exe().unwrap();
    let dir = exe.parent().unwrap().to_path_buf();
    if dir.join("osynth-plugin-worker").exists() {
        return true;
    }
    let kandidaten = [
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/osynth-plugin-worker"),
        dir.join("../osynth-plugin-worker"),
        dir.join("../../../../osynth-plugin-worker"),
    ];
    for k in kandidaten {
        if k.exists() {
            return std::os::unix::fs::symlink(k.canonicalize().unwrap(), dir.join("osynth-plugin-worker")).is_ok()
                || dir.join("osynth-plugin-worker").exists();
        }
    }
    false
}

pub fn plugin(pfad: &str) -> Option<String> {
    let p = osynth_engine::heim_aufloesen(pfad);
    p.exists().then(|| pfad.to_string())
}


/// Prüfstand mit Metronom (für Tests, die den Klick mitrechnen lassen).
pub fn pruefstand_mit_klick(dir: &Path) -> Pruefstand {
    Pruefstand::mit(SR, Box::new(Quelle(dir.to_path_buf())), PruefOptionen { metronom: true, ..Default::default() })
}
