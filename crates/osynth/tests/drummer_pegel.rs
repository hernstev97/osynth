//! OSY-27: Gerenderte Pegel eines Drummer-Clips je Werks-Kit, offline gemessen (nie hörbar).
//!
//! Je Kit ein Stil, der es mitbringt, acht Takte im typischen Tempo des Stils, einmal mit den
//! Vorgaben (Feld in der Mitte) und einmal im lautesten und dichtesten Eck des Felds. Gemessen
//! wird der WAV-Export (32 Bit Gleitkomma, also ohne Begrenzung bei 0 dBFS), Fader der Spur auf
//! 0 dB: Nichts übersteuert (auch nicht mit vier verschiedenen Saaten im lautesten Eck), nichts
//! ist still, und jeder Takt klingt. `cargo test -p osynth --test drummer_pegel -- --nocapture`
//! gibt die Tabelle aus.
use osynth::drummer;
use osynth::sitzung::Sitzung;
use osynth::werkskit::KitModus;
use osynth::zustand::Auswahl;
use osynth_engine::{Engine, Export};
use osynth_modell::SpurArt;
use osynth_modell::drummer::{KitArt, Stil};
use std::path::Path;

const SR: u32 = 48_000;

fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

pub struct Messung {
    pub spitze_db: f32,
    pub rms_db: f32,
    /// leisester Takt (Spitze)
    pub takt_min_db: f32,
}

fn messen(stil: Stil, laut: f32, komplex: f32, saat: u64, tmp: &Path) -> Messung {
    let ordner = tmp.join(format!("{}-{laut}-{komplex}-{saat}", stil.kennung()));
    let mut s = Sitzung::neu(&ordner, "Pegel").unwrap();
    s.projekt.tempo = stil.tempo().typisch as f64;
    let spur = s.projekt.spur_hinzufuegen("Drums", SpurArt::Midi).id.clone();
    assert_eq!(s.werkskit_laden(&spur, stil.kit(), KitModus::Ersetzen).unwrap(), 12);
    let clip = drummer::clip_anlegen(&mut s.projekt, &mut Auswahl::default(), 0, 0.0, stil, saat).unwrap();
    let mid = s.projekt.muster_von(osynth::bearbeiten::clip(&s.projekt, &clip).unwrap()).unwrap().id.clone();
    drummer::einstellen(&mut s.projekt, &mid, |e| {
        e.laut = laut;
        e.komplex = komplex;
        e.fills = e.fills.mit_regler(1.0);
    })
    .unwrap();
    let ziel = ordner.join("export.wav");
    let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.5 };
    Engine::exportieren(&s.projekt, &*s.sample_quelle(), &e, &mut |_| {}).unwrap();
    let x: Vec<f32> = hound::WavReader::open(&ziel).unwrap().samples::<f32>().map(|v| v.unwrap()).collect();
    assert!(x.iter().all(|v| v.is_finite()));
    let spitze = x.iter().fold(0f32, |a, v| a.max(v.abs()));
    let rms = (x.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / x.len() as f64).sqrt() as f32;
    // je Takt (Stereo verschachtelt)
    let takt = (4.0 * 60.0 / s.projekt.tempo * SR as f64) as usize * 2;
    let takt_min = x.chunks(takt).take(8).map(|t| t.iter().fold(0f32, |a, v| a.max(v.abs()))).fold(f32::INFINITY, f32::min);
    Messung { spitze_db: db(spitze), rms_db: db(rms), takt_min_db: db(takt_min) }
}

#[test]
fn pegel_je_kit() {
    let tmp = tempfile::tempdir().unwrap();
    let mut kits = std::collections::BTreeSet::new();
    println!("Kit    Stil          Feld          Spitze      RMS   leisester Takt");
    for stil in [Stil::HipHop, Stil::Trap, Stil::Electro, Stil::House, Stil::TechHouse, Stil::UkGarage, Stil::Techno, Stil::DrumAndBass] {
        kits.insert(stil.kit() as u8);
        for (name, laut, komplex, saaten) in [("Mitte", 0.5, 0.5, &[21u64][..]), ("laut, komplex", 1.0, 1.0, &[21, 4, 77, 1234][..]), ("leise, einfach", 0.0, 0.0, &[21][..])] {
            for &saat in saaten {
                let m = messen(stil, laut, komplex, saat, tmp.path());
                println!("{:<6} {:<13} {:<14} {:>6.1} dBFS {:>6.1} dBFS {:>6.1} dBFS", osynth::werkskit::name(stil.kit()), stil.name(), name, m.spitze_db, m.rms_db, m.takt_min_db);
                assert!(m.spitze_db < -1.0, "{} {name}: Spitze {:.1} dBFS, zu nah an der Übersteuerung", stil.name(), m.spitze_db);
                assert!(m.spitze_db > -24.0, "{} {name}: Spitze {:.1} dBFS, zu leise", stil.name(), m.spitze_db);
                assert!(m.rms_db > -45.0, "{} {name}: RMS {:.1} dBFS, fast still", stil.name(), m.rms_db);
                assert!(m.takt_min_db > -30.0, "{} {name}: ein Takt ist still ({:.1} dBFS)", stil.name(), m.takt_min_db);
            }
        }
    }
    assert_eq!(kits.len(), KitArt::ALLE.len(), "alle drei Kits gemessen");
}
