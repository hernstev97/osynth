//! OSY-35: Export-Tests für Stems je Spur/Bus, FLAC (16/24 Bit), MP3 und Normalisieren.
//! Vollständig offline, stumm, durch den echten `Kern::prozess`.
use osynth_engine::{Engine, ExportFormat, ExportOptionen, ExportQuelle, Normalisieren, SampleQuelle, StemZiel};
use osynth_modell::{AudioClip, Ausgang, ClipInhalt, Inhalt, Projekt, SampleVerweis, SpurArt};
use std::collections::HashMap;
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

struct KarteQuelle(HashMap<Inhalt, PathBuf>);
impl SampleQuelle for KarteQuelle {
    fn pfad(&self, s: &SampleVerweis) -> PathBuf {
        self.0.get(&s.inhalt).cloned().unwrap_or_default()
    }
}

fn sinus_wav(pfad: &Path, sr: u32, hz: f64, amp: f32, dauer_s: f64) -> SampleVerweis {
    let spec = hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(pfad, spec).unwrap();
    let n = (dauer_s * sr as f64).round() as usize;
    for i in 0..n {
        let v = amp * (TAU * hz * i as f64 / sr as f64).sin() as f32;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
    let bytes = std::fs::read(pfad).unwrap();
    SampleVerweis {
        datei: pfad.file_name().unwrap().to_string_lossy().to_string(),
        inhalt: Inhalt::von_bytes(&bytes),
        bytes: bytes.len() as u64,
    }
}

fn wav_lesen_l(pfad: &Path) -> Vec<f32> {
    let mut r = hound::WavReader::open(pfad).unwrap();
    let spec = r.spec();
    let mut out = Vec::new();
    match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, 32) => {
            for (i, s) in r.samples::<f32>().enumerate() {
                if i % 2 == 0 {
                    out.push(s.unwrap());
                }
            }
        }
        (hound::SampleFormat::Int, 24) => {
            for (i, s) in r.samples::<i32>().enumerate() {
                if i % 2 == 0 {
                    out.push(s.unwrap() as f32 / 8_388_608.0);
                }
            }
        }
        _ => panic!("unerwartetes WAV-Format {spec:?}"),
    }
    out
}

fn korrelation(a: &[f32], hz: f64, sr: u32) -> f64 {
    let (mut s, mut c) = (0.0f64, 0.0f64);
    for (i, &x) in a.iter().enumerate() {
        let w = TAU * hz * i as f64 / sr as f64;
        s += x as f64 * w.sin();
        c += x as f64 * w.cos();
    }
    (s.hypot(c) * 2.0) / a.len().max(1) as f64
}

#[test]
fn stems_spuren_und_busse_sowie_flac_mp3_normalisieren() {
    let dir = std::env::temp_dir().join(format!("osynth-stems-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let sr = 48_000u32;
    let s1 = sinus_wav(&dir.join("t1.wav"), sr, 440.0, 0.25, 0.5);
    let s2 = sinus_wav(&dir.join("t2.wav"), sr, 880.0, 0.20, 0.5);
    let s3 = sinus_wav(&dir.join("t3.wav"), sr, 1320.0, 0.15, 0.5);

    let mut karte = HashMap::new();
    karte.insert(s1.inhalt.clone(), dir.join("t1.wav"));
    karte.insert(s2.inhalt.clone(), dir.join("t2.wav"));
    karte.insert(s3.inhalt.clone(), dir.join("t3.wav"));
    let quelle = KarteQuelle(karte);

    let mut p = Projekt::neu("StemTest", 120.0);
    let bus_id = p.bus_hinzufuegen("Drums Bus").id.clone();

    let clip_von = |sv: SampleVerweis| {
        ClipInhalt::Audio(AudioClip {
            sample: sv,
            versatz_s: 0.0,
            quell_tempo: None,
            folgt_tempo: false,
            modus: Default::default(),
            halbtoene: 0.0,
            pegel_db: 0.0,
            einblenden: 0.0,
            ausblenden: 0.0,
            wiederholen: false,
            ohne_kantenblende: true,
            ueber_ende: 0.0,
            ueber_anfang: 0.0,
            einblenden_biegung: 0.0,
            ausblenden_biegung: 0.0,
            flex: false,
            flex_marker: Vec::new(),
            rueckwaerts: false,
        })
    };

    let id1 = {
        let sp = p.spur_hinzufuegen("Kick", SpurArt::Audio);
        sp.kanal.ausgang = Ausgang::Bus(bus_id.clone());
        sp.clip_hinzufuegen("Kick", 0.0, 1.0, clip_von(s1));
        sp.id.clone()
    };
    let id2 = {
        let sp = p.spur_hinzufuegen("Snare", SpurArt::Audio);
        sp.kanal.ausgang = Ausgang::Bus(bus_id.clone());
        sp.clip_hinzufuegen("Snare", 0.0, 1.0, clip_von(s2));
        sp.id.clone()
    };
    let id3 = {
        let sp = p.spur_hinzufuegen("Lead", SpurArt::Audio);
        sp.kanal.ausgang = Ausgang::Master;
        sp.clip_hinzufuegen("Lead", 0.0, 1.0, clip_von(s3));
        sp.id.clone()
    };

    // 1) Stems als 32-Bit-WAV: Kick, Snare, Lead + Drums Bus
    let stem_dir = dir.join("stems_wav");
    let erg = Engine::exportieren_erweitert(
        &p,
        &quelle,
        &ExportOptionen {
            ziel: stem_dir.clone(),
            bereich: Some((0.0, 1.0)),
            abtastrate: sr,
            format: ExportFormat::Wav { bits: 32 },
            ausklang_s: 0.0,
            normalisieren: Normalisieren::Aus,
            quelle: ExportQuelle::Stems {
                ziele: vec![StemZiel::Spur(id1.clone()), StemZiel::Spur(id2.clone()), StemZiel::Spur(id3.clone()), StemZiel::Bus(bus_id.clone())],
                mit_master_fx: false,
            },
        },
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(erg.dateien.len(), 4);

    let k_sig = wav_lesen_l(&erg.dateien[0].0);
    let s_sig = wav_lesen_l(&erg.dateien[1].0);
    let l_sig = wav_lesen_l(&erg.dateien[2].0);
    let b_sig = wav_lesen_l(&erg.dateien[3].0);

    // Kick-Stem hat nur 440 Hz, kein 880/1320 Hz
    assert!(korrelation(&k_sig, 440.0, sr) > 0.22);
    assert!(korrelation(&k_sig, 880.0, sr) < 1e-4);
    assert!(korrelation(&k_sig, 1320.0, sr) < 1e-4);

    // Snare-Stem hat nur 880 Hz
    assert!(korrelation(&s_sig, 880.0, sr) > 0.17);
    assert!(korrelation(&s_sig, 440.0, sr) < 1e-4);

    // Drums-Bus-Stem hat Kick (440) + Snare (880), aber kein Lead (1320)!
    assert!(korrelation(&b_sig, 440.0, sr) > 0.22);
    assert!(korrelation(&b_sig, 880.0, sr) > 0.17);
    assert!(korrelation(&b_sig, 1320.0, sr) < 1e-4);

    // Summe Kick + Snare == Drums Bus (exakt!)
    let diff_bus = b_sig.iter().zip(k_sig.iter().zip(&s_sig)).map(|(b, (k, s))| (b - (k + s)).abs()).fold(0.0f32, f32::max);
    assert!(diff_bus < 1e-5, "Bus-Summe weicht ab: {diff_bus}");

    // Master == Kick + Snare + Lead
    let master_wav = dir.join("master.wav");
    Engine::exportieren_erweitert(
        &p,
        &quelle,
        &ExportOptionen {
            ziel: master_wav.clone(),
            bereich: Some((0.0, 1.0)),
            abtastrate: sr,
            format: ExportFormat::Wav { bits: 32 },
            ausklang_s: 0.0,
            normalisieren: Normalisieren::Aus,
            quelle: ExportQuelle::Master,
        },
        &mut |_| {},
    )
    .unwrap();
    let m_sig = wav_lesen_l(&master_wav);
    let diff_master = m_sig
        .iter()
        .zip(k_sig.iter().zip(s_sig.iter().zip(&l_sig)))
        .map(|(m, (k, (s, l)))| (m - (k + s + l)).abs())
        .fold(0.0f32, f32::max);
    assert!(diff_master < 1e-5, "Master-Summe weicht ab: {diff_master}");

    // 2) Master als FLAC 24-Bit normalisiert auf -1.0 dBFS
    let master_flac = dir.join("master_norm.flac");
    let erg_flac = Engine::exportieren_erweitert(
        &p,
        &quelle,
        &ExportOptionen {
            ziel: master_flac.clone(),
            bereich: Some((0.0, 1.0)),
            abtastrate: sr,
            format: ExportFormat::Flac { bits: 24 },
            ausklang_s: 0.0,
            normalisieren: Normalisieren::Spitze { ziel_db: -1.0 },
            quelle: ExportQuelle::Master,
        },
        &mut |_| {},
    )
    .unwrap();
    assert!(master_flac.exists());
    assert!((erg_flac.dateien[0].1 - -1.0).abs() < 0.05, "Normalisierte Spitze: {}", erg_flac.dateien[0].1);

    // 3) Master als MP3 320 kbit/s
    let master_mp3 = dir.join("master.mp3");
    let erg_mp3 = Engine::exportieren_erweitert(
        &p,
        &quelle,
        &ExportOptionen {
            ziel: master_mp3.clone(),
            bereich: Some((0.0, 1.0)),
            abtastrate: sr,
            format: ExportFormat::Mp3 { kbps: 320 },
            ausklang_s: 0.0,
            normalisieren: Normalisieren::Aus,
            quelle: ExportQuelle::Master,
        },
        &mut |_| {},
    )
    .unwrap();
    assert!(master_mp3.exists());
    assert!(std::fs::metadata(&erg_mp3.dateien[0].0).unwrap().len() > 4000);
    let _ = std::fs::remove_dir_all(&dir);
}
