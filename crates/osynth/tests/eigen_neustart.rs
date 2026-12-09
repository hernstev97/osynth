//! Eigene Geräte (OSY-29 Kanal-EQ, OSY-58 Kompressor) über Sichern, Neu-Öffnen und Export
//! (Lehre aus „Arbeitsfluss“): Die echten Geräte wirken im WAV-Export so, wie ihre Einstellung
//! es sagt, das Projekt kommt nach einem Neustart (sichern, Sitzung schließen, neu öffnen)
//! unverändert zurück, und der Export klingt danach Bit für Bit gleich. Ein Projekt ohne
//! eigene Geräte bleibt beim Sichern, wie es war. Alles offline, nie hörbar.
use osynth::sitzung::Sitzung;
use osynth_engine::{Engine, Export};
use osynth_modell::*;
use std::path::Path;

const SR: u32 = 48000;

/// 220 Hz mit Spitze 0,5 (−6 dBFS), Stereo
fn wav_schreiben(pfad: &Path, sek: f64) {
    let spec = hound::WavSpec { channels: 2, sample_rate: SR, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(pfad, spec).unwrap();
    for i in 0..(sek * SR as f64) as usize {
        let x = (std::f64::consts::TAU * 220.0 * i as f64 / SR as f64).sin() * 0.5;
        let v = (x * 8_388_607.0) as i32;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
}

fn exportieren(s: &Sitzung, ziel: &Path) -> Vec<f32> {
    let e = Export { ziel: ziel.to_path_buf(), bereich: Some((0.0, 8.0)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&s.projekt, &*s.sample_quelle(), &e, &mut |_| {}).unwrap();
    hound::WavReader::open(ziel).unwrap().samples::<f32>().map(|x| x.unwrap()).collect()
}

/// Spitze des eingeschwungenen Tons (Sekunde 2 bis 3, linker Kanal) in dBFS
fn spitze_db(v: &[f32]) -> f64 {
    let (a, b) = (2 * SR as usize, 3 * SR as usize);
    let s = (a..b).map(|i| v[2 * i].abs()).fold(0f32, f32::max);
    20.0 * (s as f64).log10()
}

#[test]
fn eq_und_kompressor_wirken_und_ueberstehen_den_neustart() {
    let tmp = tempfile::tempdir().unwrap();
    let quelle = tmp.path().join("ton.wav");
    wav_schreiben(&quelle, 4.0);
    let ordner = tmp.path().join("Projekt");
    let mut s = Sitzung::neu(&ordner, "Geräte").unwrap();
    let info = s.sample_importieren(&quelle).unwrap();
    let t = s.projekt.spur_hinzufuegen("Ton", SpurArt::Audio);
    t.clip_hinzufuegen("Ton", 0.0, 8.0, ClipInhalt::Audio(AudioClip::neu(info.sample.clone())));
    s.speichern(Some("ohne Geräte")).unwrap();
    let json_ohne = s.projekt.als_json();
    assert!(!json_ohne.contains("eigen") && !json_ohne.contains("OSYNTH"), "ohne eigene Geräte steht nichts davon in der Datei");
    let ohne = exportieren(&s, &tmp.path().join("ohne.wav"));
    assert!((spitze_db(&ohne) + 6.02).abs() < 0.05, "ohne Geräte: {} dBFS", spitze_db(&ohne));

    // Kanal-EQ: Glocke bei 220 Hz um 12 dB absenken, dazu ein Hochpass weit darunter
    let q = s.projekt.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
    let e = q.eigen.as_mut().unwrap();
    assert!(e.setzen(eq_param::band(0, eq_param::FREQUENZ), 220.0) && e.setzen(eq_param::band(0, eq_param::GAIN), -12.0) && e.setzen(eq_param::band(0, eq_param::Q), 1.0));
    assert!(e.setzen(eq_param::band(1, eq_param::TYP), EqTyp::Hochpass as u8 as f64) && e.setzen(eq_param::band(1, eq_param::FREQUENZ), 20.0) && e.setzen(eq_param::band(1, eq_param::FLANKE), 3.0));
    let mit_eq = exportieren(&s, &tmp.path().join("eq.wav"));
    // Soll aus der Kurve des EQ: Glocke −12 dB, der Hochpass bei 20 Hz (Q 1) ändert bei 220 Hz
    // nur noch Hundertstel
    let EigenGeraet::KanalEq(einstellung) = s.projekt.spuren[0].kanal.geraete[0].eigen.clone().unwrap() else { unreachable!() };
    let soll_eq = osynth_geraete::eq::soll::gesamt_db(&einstellung, 220.0);
    assert!((soll_eq + 12.0).abs() < 0.1, "Soll des EQ bei 220 Hz: {soll_eq} dB");
    let ist_eq = spitze_db(&mit_eq) - spitze_db(&ohne);
    assert!((ist_eq - soll_eq).abs() < 0.05, "der EQ senkt um {ist_eq} dB statt {soll_eq} dB");

    // Kompressor dahinter: Stil „Master“ (reine Spitzenmessung, genaue Kennlinie),
    // Schwelle −40 dB, 4:1, hartes Knie. Am Eingang liegen −18 dB an.
    let k = s.projekt.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    let e = k.eigen.as_mut().unwrap();
    assert!(e.setzen(komp_param::TYP, KompTyp::Master as u8 as f64));
    assert!(e.setzen(komp_param::SCHWELLE, -40.0) && e.setzen(komp_param::RATIO, 4.0) && e.setzen(komp_param::KNEE, 0.0) && e.setzen(komp_param::ATTACK, 5.0) && e.setzen(komp_param::RELEASE, 50.0));
    let EigenGeraet::Kompressor(komp) = e.clone() else { unreachable!() };
    let mit_beiden = exportieren(&s, &tmp.path().join("beide.wav"));
    let ein_db = spitze_db(&mit_eq);
    let soll = osynth_geraete::kompressor::kennlinie_db(&komp, ein_db);
    assert!(ein_db - soll > 10.0, "die Kennlinie mindert um {} dB", ein_db - soll);
    let ist = spitze_db(&mit_beiden);
    assert!((ist - soll).abs() < 1.0, "der Kompressor liefert {ist} dBFS, die Kennlinie sagt {soll} dBFS");

    // Klartext der Änderungen nennt Geräte und Werte beim Namen
    let klartext = s.aenderungen();
    assert!(klartext.iter().any(|t| t.contains("Kanal-EQ") && t.contains("hinzugefügt")), "{klartext:?}");
    assert!(klartext.iter().any(|t| t.contains("Kompressor") && t.contains("hinzugefügt")), "{klartext:?}");
    s.speichern(Some("mit Geräten")).unwrap();
    s.projekt.spuren[0].kanal.geraete[1].eigen.as_mut().unwrap().setzen(komp_param::RATIO, 8.0);
    let klartext = s.aenderungen();
    assert_eq!(klartext, vec!["Kompressor auf ‚Ton‘: Ratio 4,0:1 → 8,0:1"], "Klartext einer Wertänderung");
    s.projekt.spuren[0].kanal.geraete[1].eigen.as_mut().unwrap().setzen(komp_param::RATIO, 4.0);
    assert!(!s.ungespeichert(), "zurück auf den gesicherten Wert: nichts zu sichern");
    let projekt_vorher = s.projekt.clone();
    drop(s);

    // Neustart: Sitzung neu öffnen
    let s = Sitzung::oeffnen(&ordner).unwrap();
    assert_eq!(s.projekt, projekt_vorher, "eigene Geräte nach dem Neu-Öffnen unverändert");
    assert!(!s.ungespeichert());
    let nachher = exportieren(&s, &tmp.path().join("nachher.wav"));
    assert!(mit_beiden == nachher, "Export nach dem Neu-Öffnen klingt anders");
    assert_eq!(s.projekt.als_json(), projekt_vorher.als_json());
    // die ältere Version ohne Geräte lässt sich weiter öffnen und klingt wie damals
    let mut s = s;
    let erste = s.versionen().iter().map(|v| v.nummer).min().unwrap();
    s.wiederherstellen(erste).unwrap();
    assert!(s.projekt.spuren[0].kanal.geraete.is_empty());
    assert!(exportieren(&s, &tmp.path().join("alt.wav")) == ohne);
}
