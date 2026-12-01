//! OSY-64 Busse und Master als Spuren im Arrangement (zum Automatisieren):
//! * Ein-/Ausblenden über Arrangement-+ Menü & Mixer-Kontextmenü
//! * Unterspuren der Automation (Taste A) für Bus und Master im Arrangement
//! * Undo/Redo, Speichern & Neustart, Offline-WAV-Export folgt Bus- und Master-Automation
mod hilfe;
use eframe::egui::{Key, Modifiers};
use hilfe::{STRG, app};
use osynth_engine::{Engine, Export, SampleQuelle};
use osynth_modell::*;
use std::path::PathBuf;

fn temp_wav(dir: &std::path::Path, name: &str, wert: f32) -> PathBuf {
    let p = dir.join(name);
    let mut w = hound::WavWriter::create(
        &p,
        hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 32, sample_format: hound::SampleFormat::Float },
    )
    .unwrap();
    for _ in 0..96_000 {
        w.write_sample(wert).unwrap();
        w.write_sample(wert).unwrap();
    }
    w.finalize().unwrap();
    p
}

struct SitzungsQuelle(osynth::sitzung::Sitzung);

impl SampleQuelle for SitzungsQuelle {
    fn pfad(&self, s: &SampleVerweis) -> PathBuf {
        self.0.sample_pfad(s)
    }
}

fn wav_lesen(pfad: &std::path::Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

#[test]
fn bus_und_master_im_arrangement_automatisieren_und_exportieren() {
    let mut a = app();
    let tmp = tempfile::tempdir().unwrap();
    let ton = temp_wav(tmp.path(), "ton.wav", 0.5);

    let bus_id = {
        let s = a.h.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        s.projekt.busse.clear();
        let sv = s.sample_importieren(&ton).unwrap().sample;
        let b = s.projekt.bus_hinzufuegen("Drums Bus");
        let bus_id = b.id.clone();
        let sp = s.projekt.spur_hinzufuegen("Drums", SpurArt::Audio);
        sp.kanal.ausgang = Ausgang::Bus(bus_id.clone());
        sp.clip_hinzufuegen("Ton", 0.0, 2.0, ClipInhalt::Audio(AudioClip::neu(sv)));
        bus_id
    };
    a.schritte(3);
    assert!(!a.app().projekt().master_im_arrangement);
    assert!(!a.app().projekt().bus(&bus_id).unwrap().im_arrangement);

    // Über das Arrangement-„+“-Menü Master und Bus einblenden
    a.klick_auf("Spur hinzufügen");
    a.klick_auf("Master-Spur anzeigen");
    assert!(a.app().projekt().master_im_arrangement);

    a.klick_auf("Spur hinzufügen");
    a.klick_auf("Bus „Drums Bus“ anzeigen");
    assert!(a.app().projekt().bus(&bus_id).unwrap().im_arrangement);

    // Lautstärke-Automation auf dem Bus (0 dB bei Schlag 0, −12 dB ab Schlag 1)
    // und auf dem Master (0 dB bis Schlag 1,5, −6 dB ab Schlag 1,5) anlegen
    {
        let p = &mut a.h.state_mut().sitzung_mut().projekt;
        let s_db = AutomationsZiel::Lautstaerke.skala();
        let b = p.busse.iter_mut().find(|b| b.id == bus_id).unwrap();
        b.kanal.automation.modus = AutomationsModus::Read;
        b.kanal.automation.kurven.push(Kurve {
            ziel: AutomationsZiel::Lautstaerke,
            punkte: vec![
                Punkt::neu(0.0, s_db.normiert(0.0)),
                Punkt::neu(0.99, s_db.normiert(0.0)),
                Punkt::neu(1.0, s_db.normiert(-12.0)),
                Punkt::neu(2.0, s_db.normiert(-12.0)),
            ],
        });
        p.master.automation.modus = AutomationsModus::Read;
        p.master.automation.kurven.push(Kurve {
            ziel: AutomationsZiel::Lautstaerke,
            punkte: vec![
                Punkt::neu(0.0, s_db.normiert(0.0)),
                Punkt::neu(1.49, s_db.normiert(0.0)),
                Punkt::neu(1.5, s_db.normiert(-6.0)),
                Punkt::neu(2.0, s_db.normiert(-6.0)),
            ],
        });
    }
    // Taste A: Automations-Unterspuren einblenden → für Bus (Zeile 1) und Master (Zeile 2) müssen Lagen existieren!
    a.taste(Key::A, Modifiers::NONE);
    a.schritte(3);
    let lagen = a.app().arrangement().automation().lagen();
    assert!(lagen.iter().any(|l| l.spur == 1 && l.ziel == Some(AutomationsZiel::Lautstaerke)), "Bus-Automationsspur fehlt im Arrangement");
    assert!(lagen.iter().any(|l| l.spur == 2 && l.ziel == Some(AutomationsZiel::Lautstaerke)), "Master-Automationsspur fehlt im Arrangement");

    // Undo nimmt letzte Änderung zurück, Redo stellt wieder her
    a.taste(Key::Z, STRG);
    a.schritte(2);
    a.taste(Key::Z, Modifiers { ctrl: true, shift: true, ..Default::default() });
    a.schritte(2);
    assert!(a.app().projekt().master_im_arrangement);
    assert!(a.app().projekt().bus(&bus_id).unwrap().im_arrangement);

    // Speichern + Neustart + Export-Parität (inkl. Nachweis der Bus- & Master-Automation im Audio!)
    let p_vor = a.app().projekt().clone();
    let ordner = tempfile::tempdir().unwrap();
    let mut s = osynth::sitzung::Sitzung::neu(ordner.path(), "OSY-64").unwrap();
    let _ = s.sample_importieren(&ton).unwrap();
    s.projekt = p_vor.clone();
    s.speichern(Some("OSY-64")).unwrap();

    let w_vor = tmp.path().join("vor.wav");
    Engine::exportieren(
        &p_vor,
        &SitzungsQuelle(s),
        &Export { ziel: w_vor.clone(), bereich: Some((0.0, 2.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .unwrap();

    let s_neu = osynth::sitzung::Sitzung::oeffnen(ordner.path()).unwrap();
    assert!(s_neu.projekt.master_im_arrangement);
    assert!(s_neu.projekt.bus(&bus_id).unwrap().im_arrangement);
    let p_nach = s_neu.projekt.clone();
    let w_nach = tmp.path().join("nach.wav");
    Engine::exportieren(
        &p_nach,
        &SitzungsQuelle(s_neu),
        &Export { ziel: w_nach.clone(), bereich: Some((0.0, 2.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .unwrap();

    let a_vor = wav_lesen(&w_vor);
    let a_nach = wav_lesen(&w_nach);
    assert_eq!(a_vor, a_nach, "Export vor und nach Speichern+Öffnen muss bitgleich sein");

    // 100 BPM (Start::Vorfuehrung) → 1 Schlag = 28800 Samples
    let spb = (48_000.0 * 60.0 / p_vor.tempo).round() as usize;
    let s_anfang = a_vor[(spb / 2) * 2]; // Schlag 0,5: 0 dB → 0,5
    let s_mitte = a_vor[((spb * 5) / 4) * 2]; // Schlag 1,25: Bus −12 dB → ~0,125
    let s_ende = a_vor[((spb * 7) / 4) * 2]; // Schlag 1,75: Bus −12 dB + Master −6 dB → ~0,0625
    assert!((s_anfang - 0.5).abs() < 1e-2, "Schlag 0,5 (0 dB): {s_anfang}");
    assert!((s_mitte - 0.5 * db_zu_faktor(-12.0) as f32).abs() < 1e-2, "Schlag 1,25 (Bus −12 dB): {s_mitte}");
    assert!((s_ende - 0.5 * db_zu_faktor(-18.0) as f32).abs() < 1e-2, "Schlag 1,75 (Bus −12 + Master −6 dB): {s_ende}");
}
