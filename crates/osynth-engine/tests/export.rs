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

/// OSY-10/11: Clip-Pegel, Blenden und Loop landen im Export genau so, wie sie spielen.
/// Pegel nachgemessen (Gleichspannung 0,5 → −6 dB = 0,2506), Blenden in der Mitte halb,
/// Wiederholungen ohne Lücke, Ende still.
#[test]
fn export_blenden_pegel_loop() {
    let d = ordner("export-clip");
    // 0,4 s Gleichspannung, links 0,5, rechts 0,25
    let s = wav(&d, "dc.wav", &gleich(0.5, 0.25, 0.4), SR);
    let mut p = Projekt::neu("Clip", 120.0);
    let t = p.spur_hinzufuegen("T", SpurArt::Audio);
    let mut a = AudioClip::neu(s);
    a.pegel_db = -6.0;
    a.einblenden = 0.5; // 12000 Samples
    a.ausblenden = 1.0; // 24000 Samples
    // Clip ab Schlag 1, 4 Schläge; Durchgang 1 Schlag (24000 Samples) aus 0,4 s (19200) Sample:
    // je Durchgang 19200 Samples Ton, 4800 still
    t.clip_hinzufuegen("Loop", 1.0, 4.0, ClipInhalt::Audio(a)).schleife = Some(Schleife { laenge: 1.0, versatz: 0.0 });
    let ziel = d.join("clip.wav");
    let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
    let (_, v) = lesen(&ziel);
    let links = |i: usize| v[2 * i];
    let rechts = |i: usize| v[2 * i + 1];
    let g = db(-6.0);
    assert_eq!(v.len(), 2 * 5 * 24000, "bis zum Clip-Ende");
    assert!((0..24000).all(|i| links(i) == 0.0), "vor dem Clip still");
    // Einblende: Anfang 0, Mitte halb, danach voller Clip-Pegel
    let a0 = 24000;
    assert_eq!(links(a0), 0.0);
    assert!((links(a0 + 6000) - 0.5 * g * 0.5).abs() < 1e-5, "Mitte Einblende {}", links(a0 + 6000));
    // gemessener Pegel im ersten Durchgang nach der Blende: −6 dB
    let mittel = (a0 + 12000..a0 + 19000).map(links).sum::<f32>() / 7000.0;
    let gemessen = 20.0 * (mittel / 0.5).log10();
    assert!((gemessen + 6.0).abs() < 0.01, "Clip-Pegel gemessen {gemessen} dB");
    assert!((rechts(a0 + 15000) - 0.25 * g).abs() < 1e-6);
    // Rest des Durchgangs still, zweiter Durchgang beginnt sample-genau auf Schlag 2
    assert!((a0 + 19200..a0 + 24000).all(|i| links(i) == 0.0));
    assert!((links(a0 + 24000) - 0.5 * g).abs() < 1e-6, "zweiter Durchgang");
    assert!((links(a0 + 48000 + 100) - 0.5 * g).abs() < 1e-6, "dritter Durchgang");
    // Ausblende über den letzten Schlag: Mitte halb, Ende still
    let ende = a0 + 4 * 24000;
    assert!((links(ende - 12000) - 0.5 * g * 0.5).abs() < 1e-4, "Mitte Ausblende {}", links(ende - 12000));
    assert!(links(ende - 1).abs() < 1e-4);
    // derselbe Clip im Prüfstand (Wiedergabe) ist bitgleich
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let [sl, sr] = ps.rendern(5 * 24000, 333);
    for i in 0..5 * 24000 {
        assert_eq!((links(i), rechts(i)), (sl[i], sr[i]), "Sample {i}");
    }
}
