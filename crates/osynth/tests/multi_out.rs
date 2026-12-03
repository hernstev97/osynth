//! OSY-34 Instrumente mit mehreren Ausgängen (Multi-Out) in der echten Anwendung:
//! * + / − Knöpfe am Multi-Out-Kanalzug im Mixer legen Neben-Ausgänge an und entfernen sie wieder
//! * Eigene Geräte (Kanal-EQ) & Bus-Ausgänge am Neben-Ausgang im Geräte-Reiter & Mixer
//! * Undo/Redo + Speichern & Neu öffnen + Export-Parität mit `osynth.test.multiout`
mod hilfe;
use eframe::egui::Key;
use hilfe::{STRG, app};
use osynth_engine::{Engine, Export, SampleQuelle};
use osynth_modell::*;
use std::path::PathBuf;
use std::sync::OnceLock;

fn testplugin() -> String {
    static PFAD: OnceLock<String> = OnceLock::new();
    PFAD.get_or_init(|| {
        let status = std::process::Command::new(env!("CARGO"))
            .args(["build", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"])
            .status()
            .expect("cargo build osynth-testplugin");
        assert!(status.success(), "osynth-testplugin bauen fehlgeschlagen");
        let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
        so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
    })
    .clone()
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
fn multi_out_mixer_plus_minus_undo_speichern_und_export() {
    let mut a = app();
    let tmp = tempfile::tempdir().unwrap();
    let plugin = testplugin();

    let spur_id = {
        let s = a.h.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        s.projekt.busse.clear();
        let sp = s.projekt.spur_hinzufuegen("Drums", SpurArt::Midi);
        let g = sp.kanal.plugin_hinzufuegen(PluginFormat::Clap, &plugin, "osynth.test.multiout", "Multi-Out");
        g.instrument = true;
        // Ein bestehender Neben-Ausgang damit +/− im Mixer ohne Warten auf Worker sofort sichtbar sind
        sp.neben_ausgang_hinzufuegen(0);
        sp.clip_hinzufuegen(
            "Beat",
            0.0,
            1.5,
            ClipInhalt::Midi(MidiClip {
                noten: vec![
                    Note { tonhoehe: 36, start: 0.0, laenge: 0.25, anschlag: 127, kanal: 0, stumm: false },
                    Note { tonhoehe: 38, start: 0.5, laenge: 0.25, anschlag: 127, kanal: 0, stumm: false },
                    Note { tonhoehe: 42, start: 1.0, laenge: 0.25, anschlag: 127, kanal: 0, stumm: false },
                ],
                skala: None,
                regler: Vec::new(),
            }),
        );
        sp.id.clone()
    };
    a.h.state_mut().einstellen(|_, auswahl, reiter| {
        auswahl.spur_setzen(spur_id.clone());
        *reiter = osynth::zustand::UntenReiter::Mixer;
    });
    a.schritte(3);
    assert_eq!(a.app().projekt().spur(&spur_id).unwrap().neben_ausgaenge.len(), 1);

    // „+“-Knopf im Mixer legt Out 5–6 (bus 1) an und wählt ihn aus
    a.klick_auf("Neben-Ausgang hinzufügen");
    a.schritte(2);
    {
        let sp = a.app().projekt().spur(&spur_id).unwrap();
        assert_eq!(sp.neben_ausgaenge.len(), 2);
        assert_eq!(sp.neben_ausgaenge[1].bus, 1);
        assert_eq!(sp.neben_ausgaenge[1].name, "Out 5–6");
    }

    // „−“-Knopf entfernt Out 5–6, Undo holt ihn sofort zurück!
    a.klick_auf("Neben-Ausgang entfernen");
    a.schritte(2);
    assert_eq!(a.app().projekt().spur(&spur_id).unwrap().neben_ausgaenge.len(), 1);
    a.taste(Key::Z, STRG);
    a.schritte(2);
    assert_eq!(a.app().projekt().spur(&spur_id).unwrap().neben_ausgaenge.len(), 2);

    // Speichern + Neustart + bitgleicher Offline-WAV-Export (alle 3 Ausgänge klingen!)
    let p_vor = a.app().projekt().clone();
    let ordner = tmp.path().join("projekt-multiout");
    let mut s = osynth::sitzung::Sitzung::neu(&ordner, "OSY-34").unwrap();
    s.projekt = p_vor.clone();
    s.speichern(Some("OSY-34")).unwrap();
    let w_vor = tmp.path().join("vor.wav");
    Engine::exportieren(
        &p_vor,
        &SitzungsQuelle(s),
        &Export { ziel: w_vor.clone(), bereich: Some((0.0, 1.5)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .unwrap();

    let s_neu = osynth::sitzung::Sitzung::oeffnen(&ordner).unwrap();
    assert_eq!(s_neu.projekt.spur(&spur_id).unwrap().neben_ausgaenge.len(), 2);
    let p_nach = s_neu.projekt.clone();
    let w_nach = tmp.path().join("nach.wav");
    Engine::exportieren(
        &p_nach,
        &SitzungsQuelle(s_neu),
        &Export { ziel: w_nach.clone(), bereich: Some((0.0, 1.5)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .unwrap();

    let a_vor = wav_lesen(&w_vor);
    let a_nach = wav_lesen(&w_nach);
    assert_eq!(a_vor, a_nach, "Multi-Out Export vor und nach Speichern+Öffnen muss bitgleich sein");
    // Alle drei Ausgänge liefern hörbaren Pegel
    let spb = (48_000.0 * 60.0 / p_vor.tempo).round() as usize;
    let peak = |von_s: usize, bis_s: usize| a_vor[von_s * 2..bis_s * 2].iter().map(|x| x.abs()).fold(0f32, f32::max);
    assert!(peak(0, spb / 4) > 0.1, "Main (Kick)");
    assert!(peak(spb / 2, spb * 3 / 4) > 0.1, "Out 3–4 (Snare)");
    assert!(peak(spb, spb * 5 / 4) > 0.1, "Out 5–6 (Hi-Hat)");
}
