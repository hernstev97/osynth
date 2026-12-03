//! Echte App- und Export-Tests für die drei kleinen Geräte aus OSY-106: Clipper (OSY-108),
//! Transient-Shaper (OSY-109) und Dreiband-Kompressor „Überdreht“ (OSY-110). Engine ohne
//! Audio-Gerät, Export offline: nie hörbar.
mod hilfe;

use eframe::egui::{Key, vec2};
use egui_kittest::kittest::Queryable;
use hilfe::{STRG, app};
use osynth_engine::{Engine, Export};
use osynth_modell::*;
use std::f64::consts::TAU;

fn geraet(a: &hilfe::Probe, i: usize) -> EigenGeraet {
    a.app().projekt().spuren[0].kanal.geraete[i].eigen.clone().unwrap()
}

/// Regler am Namen greifen und senkrecht ziehen (nach oben = mehr).
fn drehen(a: &mut hilfe::Probe, name: &str, hoch: f32) {
    let p = a.wo(name);
    a.ziehen(p, p - vec2(0.0, hoch), 8);
    a.schritte(3);
}

#[test]
fn fenster_bedienung_rueckgaengig_und_neustart() {
    let mut a = app();
    a.spur("Audiospur");
    let ids: Vec<String> = {
        let p = &mut a.h.state_mut().sitzung_mut().projekt;
        p.spuren[0].name = "Drums".into();
        [EigenArt::Clipper, EigenArt::Transient, EigenArt::AufAb].iter().map(|art| p.spuren[0].kanal.eigenes_geraet_hinzufuegen(*art).id.clone()).collect()
    };
    a.schritte(3);
    assert_eq!(a.plugins(0), ["Clipper", "Transient-Shaper", "Überdreht"]);

    // ---- Clipper
    osynth::eigen::oeffnen(&a.h.ctx, &ids[0]);
    a.schritte(4);
    assert!(osynth::eigen::ist_offen(&a.h.ctx, &ids[0]));
    for name in ["Clipper Verlauf", "Clipper Kennlinie: Hart", "Abgeschnitten: 0,0 dB", "Decke", "Weichheit", "Ausgang"] {
        assert!(a.h.query_all_by_label(name).next().is_some(), "„{name}“ fehlt im Fenster des Clippers");
    }
    drehen(&mut a, "Eingang", 60.0);
    drehen(&mut a, "Weichheit", 40.0);
    a.klick_auf("Pegel angleichen: nimmt die Eingangsverstärkung am Ausgang wieder weg");
    // Gerasterter Chickenhead-Stufenschalter: Linksklick dreht direkt 4× → 8×, vertikales Ziehen auf 16×
    a.klick_auf("Überabtastung: Überabt. 4×");
    a.schritte(2);
    let EigenGeraet::Clipper(c_step) = geraet(&a, 0) else { panic!("Clipper fehlt") };
    assert_eq!(c_step.ueberabtastung, ClipUeberabtastung::X8, "Linksklick schaltet direkt auf 8× weiter (kein Dropdown)");
    drehen(&mut a, "Überabtastung: Überabt. 8×", 24.0);
    let EigenGeraet::Clipper(c) = geraet(&a, 0) else { panic!("Clipper fehlt") };
    assert!(c.eingang_db > 3.0, "Eingang nach dem Ziehen: {}", c.eingang_db);
    assert!(c.weichheit > 0.1, "Weichheit nach dem Ziehen: {}", c.weichheit);
    assert!(c.angleichen);
    assert_eq!(c.ueberabtastung, ClipUeberabtastung::X16);
    assert!(a.h.query_all_by_label_contains("Clipper Kennlinie: Weich").next().is_some(), "die Kennlinie zeigt die Form");
    // Rückgängig nimmt den letzten Schritt zurück (16× → 8×)
    a.taste(Key::Z, STRG);
    a.schritte(2);
    let EigenGeraet::Clipper(c2) = geraet(&a, 0) else { panic!() };
    assert_eq!(c2.ueberabtastung, ClipUeberabtastung::X8);
    assert!(c2.angleichen && c2.eingang_db == c.eingang_db);
    osynth::eigen::schliessen(&a.h.ctx, &ids[0]);
    a.schritte(2);

    // ---- Transient-Shaper
    osynth::eigen::oeffnen(&a.h.ctx, &ids[1]);
    a.schritte(4);
    for name in ["Transient-Shaper Verlauf", "Anhebung: 0,0 dB", "Absenkung: 0,0 dB", "Mix"] {
        assert!(a.h.query_all_by_label(name).next().is_some(), "„{name}“ fehlt im Fenster des Transient-Shapers");
    }
    drehen(&mut a, "Anschlag", 50.0);
    drehen(&mut a, "Ausklang", -50.0);
    let EigenGeraet::Transient(t) = geraet(&a, 1) else { panic!("Transient-Shaper fehlt") };
    assert!(t.attack > 0.2 && t.sustain < -0.2, "Anschlag {}, Ausklang {}", t.attack, t.sustain);
    osynth::eigen::schliessen(&a.h.ctx, &ids[1]);
    a.schritte(2);

    // ---- Überdreht
    osynth::eigen::oeffnen(&a.h.ctx, &ids[2]);
    a.schritte(4);
    for name in ["Tiefe", "Zeit", "Höhen Aufwärts", "Mitten Abwärts", "Tiefen Pegel"] {
        assert!(a.h.query_all_by_label(name).next().is_some(), "„{name}“ fehlt im Fenster von „Überdreht“");
    }
    assert!(a.h.query_all_by_label_contains("Band Höhen").next().is_some());
    drehen(&mut a, "Tiefe", 60.0);
    drehen(&mut a, "Höhen Pegel", -40.0);
    drehen(&mut a, "Mitten Aufwärts", -60.0);
    let EigenGeraet::AufAb(o) = geraet(&a, 2) else { panic!("Überdreht fehlt") };
    assert!(o.tiefe > 0.6, "Tiefe {}", o.tiefe);
    assert!(o.hoehen.pegel_db < -2.0, "Höhen Pegel {}", o.hoehen.pegel_db);
    assert!(o.mitten.auf < 0.8, "Mitten Aufwärts {}", o.mitten.auf);
    assert_eq!(o.tiefen, AufAbBand::default());

    // ---- Speichern und in frischer Sitzung öffnen: alles ist wieder da
    let kopie = a.app().projekt().clone();
    let ordner = tempfile::tempdir().unwrap();
    let mut s = osynth::sitzung::Sitzung::neu(ordner.path(), "Klein").unwrap();
    s.projekt = kopie;
    s.speichern(Some("drei Geräte")).unwrap();
    drop(s);
    let neu = osynth::sitzung::Sitzung::oeffnen(ordner.path()).unwrap();
    let g = &neu.projekt.spuren[0].kanal.geraete;
    assert_eq!(g[0].eigen, Some(EigenGeraet::Clipper(c2)));
    assert_eq!(g[1].eigen, Some(EigenGeraet::Transient(t)));
    assert_eq!(g[2].eigen, Some(EigenGeraet::AufAb(o)));
}

/// Stereo-Sinus als WAV und ein Projekt, das ihn von Schlag 0 an spielt.
fn projekt_mit_ton(ordner: &std::path::Path, f: f64, amp: f64) -> (Projekt, std::path::PathBuf) {
    let wav = ordner.join(format!("ton-{f}-{amp}.wav"));
    let sr = 48_000u32;
    let mut wr = hound::WavWriter::create(&wav, hound::WavSpec { channels: 2, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float }).unwrap();
    for i in 0..48_000 {
        // weich einsetzen, damit der Vergleich nicht an einer Kante hängt
        let ein = (i as f64 / 2400.0).min(1.0);
        let v = ((TAU * f * i as f64 / sr as f64).sin() * amp * ein) as f32;
        wr.write_sample(v).unwrap();
        wr.write_sample(v * 0.8).unwrap();
    }
    wr.finalize().unwrap();
    let mut p = Projekt::neu("Klein", 120.0);
    let sp = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    let mut clip = AudioClip::neu(SampleVerweis { datei: "ton.wav".into(), inhalt: Inhalt::von_bytes(b"ton"), bytes: 0 });
    clip.ohne_kantenblende = true;
    sp.clip_hinzufuegen("c1", 0.0, 2.0, ClipInhalt::Audio(clip));
    (p, wav)
}

struct Quelle(std::path::PathBuf);
impl osynth_engine::SampleQuelle for Quelle {
    fn pfad(&self, _v: &SampleVerweis) -> std::path::PathBuf {
        self.0.clone()
    }
}

fn exportieren(p: &Projekt, wav: &std::path::Path, ziel: std::path::PathBuf) -> Vec<f32> {
    let e = Export { ziel: ziel.clone(), bereich: Some((0.0, 2.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(p, &Quelle(wav.to_path_buf()), &e, &mut |_| {}).unwrap();
    hound::WavReader::open(&ziel).unwrap().samples::<f32>().map(|x| x.unwrap()).collect()
}

fn groesste_abweichung(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    a.iter().zip(b).map(|(x, y)| (x - y).abs()).fold(0.0, f32::max)
}

fn spitze(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |a, v| a.max(v.abs()))
}

/// Im Export: Die Latenz von Clipper und Transient-Shaper wird ausgeglichen (das Ergebnis
/// liegt Sample für Sample auf dem Original), der Clipper hält seine Decke, und „Überdreht“
/// hebt Leises an.
#[test]
fn export_gleicht_die_latenz_aus_und_die_geraete_wirken() {
    let tmp = tempfile::tempdir().unwrap();
    let (basis, wav) = projekt_mit_ton(tmp.path(), 440.0, 0.25);
    let original = exportieren(&basis, &wav, tmp.path().join("original.wav"));
    assert!(spitze(&original) > 0.2, "Original war stumm");

    // Clipper mit Überabtastung, Signal unter der Decke: bis auf die Welligkeit der Filter das Original
    let mut p = basis.clone();
    p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Clipper);
    let mit = exportieren(&p, &wav, tmp.path().join("clipper.wav"));
    let d = groesste_abweichung(&original, &mit);
    assert!(d < 2.0e-3, "Clipper (4×) unter der Decke: Abweichung {d} vom Original, die Latenz ist nicht ausgeglichen");

    // Clipper schneidet ab: Eingang +18 dB, Decke −6 dB
    let mut p = basis.clone();
    let g = p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Clipper);
    g.eigen = Some(EigenGeraet::Clipper(ClipEinstellung { eingang_db: 18.0, decke_db: -6.0, ..Default::default() }));
    let hart = exportieren(&p, &wav, tmp.path().join("clipper-hart.wav"));
    let decke = 10f32.powf(-6.0 / 20.0);
    assert!(spitze(&hart) <= decke * 1.000_01 && spitze(&hart) > decke * 0.97, "Spitze {} bei Decke {decke}", spitze(&hart));

    // Transient-Shaper ohne Regler: bitgenau das Original (verzögerte Kopie, ausgeglichen)
    let mut p = basis.clone();
    p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Transient);
    let mit = exportieren(&p, &wav, tmp.path().join("transient.wav"));
    assert_eq!(groesste_abweichung(&original, &mit), 0.0, "Transient-Shaper bei 0 %: das Original");

    // beide hintereinander: Die Latenzen addieren sich und werden zusammen ausgeglichen
    let mut p = basis.clone();
    p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Transient);
    p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::Clipper);
    let mit = exportieren(&p, &wav, tmp.path().join("beide.wav"));
    assert!(groesste_abweichung(&original, &mit) < 2.0e-3);

    // Überdreht mit voller Tiefe: ein leiser Ton in den Mitten kommt deutlich lauter heraus
    let (leise, wav_leise) = projekt_mit_ton(tmp.path(), 500.0, 0.003);
    let vorher = exportieren(&leise, &wav_leise, tmp.path().join("leise.wav"));
    let mut p = leise.clone();
    let g = p.spuren[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::AufAb);
    g.eigen = Some(EigenGeraet::AufAb(AufAbEinstellung { tiefe: 1.0, ..Default::default() }));
    let nachher = exportieren(&p, &wav_leise, tmp.path().join("leise-ueberdreht.wav"));
    let n = vorher.len();
    let anhebung = 20.0 * (spitze(&nachher[n / 2..]) / spitze(&vorher[n / 2..])).log10();
    assert!(anhebung > 10.0 && anhebung < 30.0, "leiser Ton (−50 dBFS) mit voller Tiefe: {anhebung} dB");
    // mit Tiefe 0 bleibt der Pegel
    let g = &mut p.spuren[0].kanal.geraete[0];
    g.eigen = Some(EigenGeraet::AufAb(AufAbEinstellung { tiefe: 0.0, ..Default::default() }));
    let neutral = exportieren(&p, &wav_leise, tmp.path().join("leise-neutral.wav"));
    assert!((20.0 * (spitze(&neutral[n / 2..]) / spitze(&vorher[n / 2..])).log10()).abs() < 0.05);
}
