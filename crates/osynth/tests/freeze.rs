//! OSY-32 Spur einfrieren (Freeze) in der echten Anwendung:
//! * Spur per Kontextmenü einfrieren (mit Effekten), prüfen dass `Spur::eingefroren` gesetzt ist
//! * Undo/Redo, Speichern + Neustart (Sample im BLAKE3-Objektlager erhalten)
//! * WAV-Export-Parität zwischen Live und Eingefroren sowie nach Speichern + Öffnen
//! * Auftauen stellt Live-Zustand verlustfrei wieder her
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
fn spur_einfrieren_kontextmenue_undo_speichern_und_export_paritaet() {
    let mut a = app();
    let tmp = tempfile::tempdir().unwrap();
    let ton = temp_wav(tmp.path(), "ton.wav", 0.4);

    let spur_id = {
        let s = a.h.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        s.projekt.busse.clear();
        let sv = s.sample_importieren(&ton).unwrap().sample;
        let sp = s.projekt.spur_hinzufuegen("Lead", SpurArt::Audio);
        // +3 dB Kanal-Werkzeug als Effekt und −6 dB Fader (Fader bleibt live!)
        let g = sp.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(w)) = &mut g.eigen {
            w.gain_db = 3.0;
        }
        sp.kanal.lautstaerke_db = -6.0;
        sp.clip_hinzufuegen("Take", 0.0, 2.0, ClipInhalt::Audio(AudioClip::neu(sv)));
        sp.id.clone()
    };
    a.schritte(3);

    // Live-Referenz exportieren
    let w_live = tmp.path().join("live.wav");
    {
        let p_live = a.app().projekt().clone();
        let q = a.h.state().sitzung().sample_quelle();
        Engine::exportieren(
            &p_live,
            &*q,
            &Export { ziel: w_live.clone(), bereich: Some((0.0, 2.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
            &mut |_| {},
        )
        .unwrap();
    }

    // Rechtsklick auf den Spurkopf der ersten Spur → „Spur einfrieren“
    let kopf_pos = a.kopf(0);
    a.rechtsklick(kopf_pos);
    a.klick_auf("Spur einfrieren");
    a.schritte(3);

    assert!(a.app().projekt().spur(&spur_id).unwrap().ist_eingefroren(), "Spur muss nach Kontextmenü eingefroren sein");

    // Eingefrorener Export muss mit Live übereinstimmen
    let w_fr = tmp.path().join("frozen.wav");
    {
        let p_fr = a.app().projekt().clone();
        let q = a.h.state().sitzung().sample_quelle();
        Engine::exportieren(
            &p_fr,
            &*q,
            &Export { ziel: w_fr.clone(), bereich: Some((0.0, 2.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
            &mut |_| {},
        )
        .unwrap();
    }
    let live_s = wav_lesen(&w_live);
    let fr_s = wav_lesen(&w_fr);
    let max_diff = live_s.iter().zip(&fr_s).map(|(x, y)| (x - y).abs()).fold(0f32, f32::max);
    assert!(max_diff < 1e-4, "Live vs Eingefroren weicht ab: {max_diff}");

    // Undo taut wieder auf, Redo friert wieder ein
    a.taste(Key::Z, STRG);
    a.schritte(2);
    assert!(!a.app().projekt().spur(&spur_id).unwrap().ist_eingefroren(), "Undo muss Auftauen bewirken");
    a.taste(Key::Z, Modifiers { ctrl: true, shift: true, ..Default::default() });
    a.schritte(2);
    assert!(a.app().projekt().spur(&spur_id).unwrap().ist_eingefroren(), "Redo muss Einfrieren wiederherstellen");

    // Über Kontextmenü wieder auftauen und per Undo zurück auf eingefroren für Speichern+Neustart
    a.rechtsklick(kopf_pos);
    a.klick_auf("Spur auftauen");
    a.schritte(2);
    assert!(!a.app().projekt().spur(&spur_id).unwrap().ist_eingefroren(), "Spur muss aufgetaut sein");
    a.taste(Key::Z, STRG);
    a.schritte(2);
    assert!(a.app().projekt().spur(&spur_id).unwrap().ist_eingefroren(), "Undo nach Auftauen friert wieder ein");

    // Speichern, Projektspeicher kopieren (simuliert Neustart ohne laufende Sitzungssperre) und neu öffnen!
    a.h.state_mut().sitzung_mut().speichern(Some("OSY-32")).unwrap();
    let ordner = a.h.state().sitzung().ordner().to_path_buf();
    let kopie = tmp.path().join("kopie");
    fn kopieren(von: &std::path::Path, nach: &std::path::Path) {
        std::fs::create_dir_all(nach).unwrap();
        for e in std::fs::read_dir(von).unwrap() {
            let e = e.unwrap();
            let name = e.file_name();
            if name.to_string_lossy().starts_with('.') {
                continue;
            }
            let z = nach.join(&name);
            if e.file_type().unwrap().is_dir() {
                kopieren(&e.path(), &z);
            } else {
                std::fs::copy(e.path(), &z).unwrap();
            }
        }
    }
    kopieren(&ordner, &kopie);
    drop(a);

    let s_neu = osynth::sitzung::Sitzung::oeffnen(&kopie).unwrap();
    assert!(s_neu.projekt.spur(&spur_id).unwrap().ist_eingefroren());
    let w_neu = tmp.path().join("nach_oeffnen.wav");
    let p_neu = s_neu.projekt.clone();
    Engine::exportieren(
        &p_neu,
        &SitzungsQuelle(s_neu),
        &Export { ziel: w_neu.clone(), bereich: Some((0.0, 2.0)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .unwrap();
    assert_eq!(fr_s, wav_lesen(&w_neu), "Export nach Speichern+Öffnen muss bitgleich sein");
}
