//! OSY-91 Eigener Mixer-Kanal je Drum-Kit-Zeile (echte App, Mixer, Geräte, Undo, Speichern, Export).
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
    w.write_sample(wert).unwrap();
    w.write_sample(wert).unwrap();
    for _ in 1..64 {
        w.write_sample(0.0f32).unwrap();
        w.write_sample(0.0f32).unwrap();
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
fn drumkit_mixer_aufklappen_geraete_undo_und_export_paritaet() {
    let mut a = app();
    let tmp = tempfile::tempdir().unwrap();
    let kick_wav = temp_wav(tmp.path(), "kick.wav", 0.5);
    let snare_wav = temp_wav(tmp.path(), "snare.wav", 0.4);

    let (drums_id, kick_id, snare_id, hall_id) = {
        let s = a.h.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        let kv = s.sample_importieren(&kick_wav).unwrap().sample;
        let sv = s.sample_importieren(&snare_wav).unwrap().sample;

        let sp = s.projekt.spur_hinzufuegen("Drums", SpurArt::Midi);
        let kit = sp.drumkit_mut().unwrap();
        kit.klang_setzen(Klang::neu("Kick", 36, kv));
        kit.klang_setzen(Klang::neu("Snare", 38, sv));
        let kick_id = kit.klaenge[0].id.clone();
        let snare_id = kit.klaenge[1].id.clone();
        let drums_id = sp.id.clone();

        let mut m = Muster::neu("Beat");
        let z1 = m.zeile_hinzufuegen("Kick", 36, 0);
        m.zeile_mut(&z1).unwrap().setzen(0, Some(127));
        let z2 = m.zeile_hinzufuegen("Snare", 38, 1);
        m.zeile_mut(&z2).unwrap().setzen(4, Some(127));
        let mid = m.id.clone();
        s.projekt.muster_setzen(m);
        s.projekt.muster_clip_anlegen(0, &mid, 0.0, 2.0).unwrap();

        let hall = s.projekt.bus_hinzufuegen("Hall");
        hall.ist_return = true;
        let hall_id = hall.id.clone();
        (drums_id, kick_id, snare_id, hall_id)
    };
    a.schritte(4);

    // Im Arrangement bleibt es genau 1 Spur!
    assert_eq!(a.app().projekt().spuren.len(), 1);
    assert!(!a.app().projekt().spur(&drums_id).unwrap().drumkit.as_ref().unwrap().aufgeklappt);

    // Aufklapp-Knopf im Mixer über echtes UI klicken
    a.klick_auf("Drum-Kit-Zeilen aufklappen (2)");
    a.schritte(3);
    assert!(a.app().projekt().spur(&drums_id).unwrap().drumkit.as_ref().unwrap().aufgeklappt, "Drum-Kit muss nach Klick aufgeklappt sein");
    // Arrangement hat weiterhin genau 1 Spur
    assert_eq!(a.app().projekt().spuren.len(), 1);

    // Kick-Zeile auswählen, in den Geräte-Reiter wechseln und eigenes Gerät + Fader + Snare-Send setzen
    a.h.state_mut().einstellen(|_, auswahl, reiter| {
        osynth::mixer::KanalId::KitZeile { spur: drums_id.clone(), klang: kick_id.clone() }.auswaehlen(auswahl);
        *reiter = osynth::zustand::UntenReiter::Geraete;
    });
    a.schritte(3);
    assert_eq!(
        osynth::geraete::kopf_info(a.app().projekt(), a.app().auswahl()),
        Some(("Drums · Kick".into(), "0 Geräte".into()))
    );

    {
        let p = &mut a.h.state_mut().sitzung_mut().projekt;
        let k = p.kit_klang_mut(&drums_id, &kick_id).unwrap();
        k.kanal.lautstaerke_db = -6.0;
        let g = k.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(w)) = &mut g.eigen {
            w.phase_l = true;
            w.phase_r = true;
        }
        let sn = p.kit_klang_mut(&drums_id, &snare_id).unwrap();
        sn.kanal.sends.push(Send { id: neue_id("send"), ziel: hall_id, pegel_db: -6.0, vor_fader: false, aus: false });
    }
    a.schritte(3);
    assert_eq!(
        osynth::geraete::kopf_info(a.app().projekt(), a.app().auswahl()),
        Some(("Drums · Kick".into(), "1 Gerät".into()))
    );

    // Rückgängig + Wiederholen über Tastenkürzel (Strg+Z / Strg+Umschalt+Z)
    a.taste(Key::Z, STRG);
    assert!(a.app().projekt().kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete.is_empty(), "Undo muss Kick-Insert zurücknehmen");
    a.taste(Key::Z, Modifiers { ctrl: true, shift: true, ..Default::default() });
    assert_eq!(a.app().projekt().kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete.len(), 1, "Redo muss Kick-Insert wiederherstellen");

    // Speichern, neu öffnen und Offline-Export-Parität prüfen
    let p_vor = a.app().projekt().clone();
    let ordner = tempfile::tempdir().unwrap();
    let mut s = osynth::sitzung::Sitzung::neu(ordner.path(), "OSY-91").unwrap();
    let _ = s.sample_importieren(&kick_wav).unwrap();
    let _ = s.sample_importieren(&snare_wav).unwrap();
    s.projekt = p_vor.clone();
    s.speichern(Some("OSY-91")).unwrap();

    let wav_vor = tmp.path().join("vor.wav");
    Engine::exportieren(
        &p_vor,
        &SitzungsQuelle(s),
        &Export { ziel: wav_vor.clone(), bereich: Some((0.0, 1.5)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .unwrap();

    let s_neu = osynth::sitzung::Sitzung::oeffnen(ordner.path()).unwrap();
    assert!(s_neu.projekt.spur(&drums_id).unwrap().drumkit.as_ref().unwrap().aufgeklappt);
    assert_eq!(s_neu.projekt.kit_klang(&drums_id, &kick_id).unwrap().kanal.geraete.len(), 1);
    assert_eq!(s_neu.projekt.kit_klang(&drums_id, &kick_id).unwrap().kanal.lautstaerke_db, -6.0);
    assert_eq!(s_neu.projekt.kit_klang(&drums_id, &snare_id).unwrap().kanal.sends.len(), 1);

    let p_nach = s_neu.projekt.clone();
    let wav_nach = tmp.path().join("nach.wav");
    Engine::exportieren(
        &p_nach,
        &SitzungsQuelle(s_neu),
        &Export { ziel: wav_nach.clone(), bereich: Some((0.0, 1.5)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .unwrap();
    let a_vor = wav_lesen(&wav_vor);
    let a_nach = wav_lesen(&wav_nach);
    assert_eq!(a_vor, a_nach, "Export vor und nach Speichern+Öffnen muss bitgleich sein");
    // Kick bei Sample 0 wurde durch Kanal-Werkzeug invertiert und um 6 dB abgesenkt
    let erw = -0.5 * db_zu_faktor(-6.0) as f32;
    assert!((a_vor[0] - erw).abs() < 1e-3, "Kick im Export: {} vs {erw}", a_vor[0]);
}
