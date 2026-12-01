//! Gemeinsames für die Tests der Kandidaten (`tests/kandidat_*.rs`).
#![allow(dead_code)]
use osynth_messplatz::aufnahme::Stereo;
use std::path::PathBuf;

/// Rauschen mit festem Anfang, −6 dBFS Spitze, links und rechts verschieden.
pub fn rauschen(n: usize, saat: u64) -> Stereo {
    let mut z = saat.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut naechstes = || {
        z ^= z << 13;
        z ^= z >> 7;
        z ^= z << 17;
        ((z >> 40) as f32 / (1u64 << 24) as f32 - 0.5) * 1.0
    };
    let l: Vec<f32> = (0..n).map(|_| naechstes()).collect();
    let r: Vec<f32> = (0..n).map(|_| naechstes()).collect();
    Stereo { l, r }
}

/// Sinus auf beiden Kanälen, Phase 0 am Anfang.
pub fn sinus(frequenz: f64, abtastrate: u32, amplitude: f64, n: usize) -> Stereo {
    Stereo::doppelt((0..n).map(|i| (amplitude * (2.0 * std::f64::consts::PI * frequenz * i as f64 / abtastrate as f64).sin()) as f32).collect())
}

/// Effektivwert in dB.
pub fn rms_db(x: &[f32]) -> f64 {
    let q: f64 = x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / x.len().max(1) as f64;
    10.0 * q.max(1e-40).log10()
}

/// Das Bundle der Testplugins (`cargo build -p osynth-testplugin`), gesucht neben dem Testprogramm.
pub fn testplugin() -> String {
    let exe = std::env::current_exe().unwrap();
    let neben = exe.ancestors().skip(1).take(6).map(|d| d.join("libosynth_testplugin.so")).find(|p| p.is_file());
    let pfad = neben.unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so"));
    assert!(pfad.is_file(), "Testplugins fehlen ({}). Erst bauen: cargo build -p osynth-testplugin -p osynth-plugin-worker", pfad.display());
    pfad.canonicalize().unwrap().to_string_lossy().to_string()
}

/// Pfad unter dem Heimatverzeichnis, wenn es ihn gibt; sonst eine Meldung und `None`
/// (der Test überspringt sich dann selbst).
pub fn fremd(unter_heim: &str, test: &str) -> Option<String> {
    let heim = std::env::var("HOME").unwrap_or_default();
    if std::path::Path::new(&format!("{heim}/{unter_heim}")).exists() {
        Some(format!("~/{unter_heim}"))
    } else {
        eprintln!("ÜBERSPRUNGEN {test}: ~/{unter_heim} fehlt");
        None
    }
}
