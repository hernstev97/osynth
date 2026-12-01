//! OSY-31 Ordner-Spuren (Summen-Stapel & Ordner-Stapel): Strg+Umschalt+D für gewählte Spuren,
//! Ein-/Ausklappen in Arrangement & Mixer, Umwandeln, Auflösen, Undo/Redo, Speichern & WAV-Export.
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
    for _ in 0..24_000 {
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
fn ordner_spuren_strg_umschalt_d_klappen_undo_und_export() {
    let mut a = app();
    let tmp = tempfile::tempdir().unwrap();
    let wav_a = temp_wav(tmp.path(), "a.wav", 0.3);
    let wav_b = temp_wav(tmp.path(), "b.wav", 0.2);

    let (id_a, id_b) = {
        let s = a.h.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        let va = s.sample_importieren(&wav_a).unwrap().sample;
        let vb = s.sample_importieren(&wav_b).unwrap().sample;
        let sa = s.projekt.spur_hinzufuegen("Synth A", SpurArt::Audio);
        sa.clip_hinzufuegen("A", 0.0, 1.0, ClipInhalt::Audio(AudioClip::neu(va)));
        let id_a = sa.id.clone();
        let sb = s.projekt.spur_hinzufuegen("Synth B", SpurArt::Audio);
        sb.clip_hinzufuegen("B", 0.0, 1.0, ClipInhalt::Audio(AudioClip::neu(vb)));
        let id_b = sb.id.clone();
        s.projekt.spur_hinzufuegen("Bass", SpurArt::Audio);
        (id_a, id_b)
    };
    a.schritte(3);

    // Beide Synth-Spuren gemeinsam auswählen und Strg+Umschalt+D drücken (Standard: Summen-Stapel!)
    a.h.state_mut().einstellen(|_, auswahl, _| {
        auswahl.spur = Some(id_b.clone());
        auswahl.spuren = vec![id_a.clone(), id_b.clone()];
    });
    a.schritte(2);
    a.taste(Key::D, Modifiers { ctrl: true, shift: true, ..Default::default() });
    a.schritte(3);

    let ordner_id = {
        let p = a.app().projekt();
        assert_eq!(p.spuren.len(), 4, "3 Spuren + 1 neue Ordner-Spur");
        assert!(p.spuren[0].ist_summen_stapel(), "Standard von Strg+Umschalt+D muss Summen-Stapel sein");
        assert_eq!(p.spuren[1].eltern_id.as_deref(), Some(p.spuren[0].id.as_str()));
        assert_eq!(p.spuren[2].eltern_id.as_deref(), Some(p.spuren[0].id.as_str()));
        assert!(p.spuren[3].eltern_id.is_none());
        p.spuren[0].id.clone()
    };

    // Ordner im Arrangement über das echte Aufklapp-Dreieck einklappen
    a.klick_auf("Ordner einklappen");
    a.schritte(3);
    assert!(a.app().projekt().spur(&ordner_id).unwrap().ordner.as_ref().unwrap().eingeklappt);
    assert!(!a.app().projekt().spur_sichtbar(&id_a));
    assert!(!a.app().projekt().spur_sichtbar(&id_b));

    // Wieder aufklappen
    a.klick_auf("Ordner aufklappen");
    a.schritte(3);
    assert!(a.app().projekt().spur_sichtbar(&id_a));

    // Eigenes Gerät (Kanal-Werkzeug mit Phase-Umkehr) + −6 dB auf dem Summen-Stapel
    {
        let f = a.h.state_mut().sitzung_mut().projekt.spur_mut(&ordner_id).unwrap();
        f.kanal.lautstaerke_db = -6.0;
        let g = f.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(w)) = &mut g.eigen {
            w.phase_l = true;
            w.phase_r = true;
        }
    }
    a.schritte(2);

    // Undo / Redo testen
    a.taste(Key::Z, STRG);
    assert!(a.app().projekt().spur(&ordner_id).unwrap().kanal.geraete.is_empty());
    a.taste(Key::Z, Modifiers { ctrl: true, shift: true, ..Default::default() });
    assert_eq!(a.app().projekt().spur(&ordner_id).unwrap().kanal.geraete.len(), 1);

    // Speichern + Neustart + Export-Parität
    let p_vor = a.app().projekt().clone();
    let ordner = tempfile::tempdir().unwrap();
    let mut s = osynth::sitzung::Sitzung::neu(ordner.path(), "OSY-31").unwrap();
    let _ = s.sample_importieren(&wav_a).unwrap();
    let _ = s.sample_importieren(&wav_b).unwrap();
    s.projekt = p_vor.clone();
    s.speichern(Some("OSY-31")).unwrap();

    let w_vor = tmp.path().join("vor.wav");
    Engine::exportieren(
        &p_vor,
        &SitzungsQuelle(s),
        &Export { ziel: w_vor.clone(), bereich: Some((0.0, 0.5)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .unwrap();

    let s_neu = osynth::sitzung::Sitzung::oeffnen(ordner.path()).unwrap();
    assert!(s_neu.projekt.spur(&ordner_id).unwrap().ist_summen_stapel());
    assert_eq!(s_neu.projekt.ordner_kinder(&ordner_id).len(), 2);
    let p_nach = s_neu.projekt.clone();
    let w_nach = tmp.path().join("nach.wav");
    Engine::exportieren(
        &p_nach,
        &SitzungsQuelle(s_neu),
        &Export { ziel: w_nach.clone(), bereich: Some((0.0, 0.5)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .unwrap();

    let a_vor = wav_lesen(&w_vor);
    let a_nach = wav_lesen(&w_nach);
    assert_eq!(a_vor, a_nach, "Export vor und nach Speichern+Öffnen muss bitgleich sein");
    // Sample 2048 (Index 4096 interleaved): −(0,3 + 0,2) * −6 dB
    let erw = -0.5 * db_zu_faktor(-6.0) as f32;
    assert!((a_vor[4096] - erw).abs() < 1e-3, "Summen-Stapel im Export: {} vs {erw}", a_vor[4096]);
}
