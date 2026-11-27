//! Export einer kleinen Szene als WAV und Vergleich mit dem Prüfstand.
mod hilfe;
use hilfe::*;
use osynth_engine::{Engine, Export};
use osynth_modell::*;

fn szene(d: &std::path::Path) -> Projekt {
    let n = SR as usize;
    let l: Vec<f32> = (0..n).map(|i| (std::f64::consts::TAU * 220.0 * i as f64 / SR as f64).sin() as f32 * 0.6).collect();
    let r: Vec<f32> = l.iter().map(|x| x * 0.5).collect();
    let s = wav(d, "ton.wav", &[l, r], SR);
    let mut p = Projekt::neu("Export", 120.0);
    p.metronom.an = true; // gehört nicht in den Export
    let hall = p.bus_hinzufuegen("Bus").id.clone();
    let t = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    audio_clip(t, s, 1.0, 2.0);
    t.kanal.lautstaerke_db = -3.0;
    t.kanal.pan = 0.3;
    t.kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: hall, pegel_db: -10.0, vor_fader: false, aus: false });
    p
}

fn lesen(pfad: &std::path::Path) -> (hound::WavSpec, Vec<f32>) {
    let mut r = hound::WavReader::open(pfad).unwrap();
    let spec = r.spec();
    let v = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().map(|s| s.unwrap()).collect(),
        hound::SampleFormat::Int => {
            let k = (1u64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|s| s.unwrap() as f32 / k).collect()
        }
    };
    (spec, v)
}

#[test]
fn export_gleich_wie_pruefstand() {
    let d = ordner("export");
    let p = szene(&d);
    // Vergleich: Prüfstand ohne Metronom, ohne Einblendung
    let mut ps = pruefstand(&d);
    let mut q = p.clone();
    q.metronom.an = false;
    starten(&mut ps, &q);
    let gesamt = (3.0 * 24000.0) as usize + SR as usize / 2; // Ende 3 Schläge + 0,5 s Ausklang
    let [sl, sr] = ps.rendern(gesamt, 1024);
    for bits in [32u16, 24, 16] {
        let ziel = d.join(format!("mix-{bits}.wav"));
        let mut stand = Vec::new();
        let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits, ausklang_s: 0.5 };
        let datei = Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |f| stand.push(f)).unwrap();
        assert_eq!(datei, ziel);
        assert_eq!(*stand.last().unwrap(), 1.0);
        assert!(!d.join(format!("mix-{bits}.wav.teil")).exists());
        let (spec, v) = lesen(&ziel);
        assert_eq!((spec.channels, spec.sample_rate, spec.bits_per_sample), (2, SR, bits));
        assert_eq!(v.len(), 2 * gesamt);
        let toleranz = match bits {
            32 => 0.0,
            24 => 1.0 / 8_388_607.0,
            _ => 2.0 / 32767.0,
        };
        let mut max = 0f32;
        for i in 0..gesamt {
            max = max.max((v[2 * i] - sl[i]).abs()).max((v[2 * i + 1] - sr[i]).abs());
        }
        assert!(max <= toleranz, "{bits} Bit: Abweichung {max}");
        // vor Schlag 1 still (kein Metronom im Export)
        assert!(v[..2 * 24000].iter().all(|x| x.abs() <= toleranz));
    }
    // Bereich: Schlag 2 bis 3, ohne Ausklang
    let ziel = d.join("bereich.wav");
    let e = Export { ziel: ziel.clone(), bereich: Some((2.0, 3.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let (_, v) = lesen(&ziel);
    assert_eq!(v.len(), 2 * 24000);
    for i in (0..24000).step_by(997) {
        assert_eq!(v[2 * i], sl[48000 + i]);
    }
}

#[test]
fn export_mit_ausgangsschutz_bricht_ab() {
    let d = ordner("export-schutz");
    let mut p = szene(&d);
    p.master.lautstaerke_db = 18.0;
    let ziel = d.join("laut.wav");
    let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 24, ausklang_s: 0.0 };
    let f = Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap_err();
    assert!(f.contains("Ausgangsschutz") && f.contains("am Master"), "{f}");
    assert!(!ziel.exists());
    assert!(!d.join("laut.wav.teil").exists());
}

#[test]
fn export_andere_rate_und_fehler() {
    let d = ordner("export-rate");
    let p = szene(&d);
    let ziel = d.join("44k.wav");
    let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: 44100, bits: 24, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let (spec, v) = lesen(&ziel);
    assert_eq!(spec.sample_rate, 44100);
    assert_eq!(v.len(), 2 * (3.0 * 22050.0) as usize);
    let leer = Projekt::neu("leer", 120.0);
    assert!(Engine::exportieren(&leer, &Quelle(d.clone()), &e, &mut |_| {}).is_err());
    let e = Export { bits: 12, ..e };
    assert!(Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).is_err());
}
