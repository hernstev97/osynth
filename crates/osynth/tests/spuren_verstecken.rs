//! Tests für „Spuren verstecken wie in Logic“ (OSY-225):
//! - `Spur.versteckt` & `Projekt.versteckte_spuren_ausblenden` (serde-rückwärtskompatibel)
//! - Taste `H` & globaler `H`-Schalter in der Arrangement-Kopfzeile
//! - `H`-Schalter je Spurkopf (erscheint im Hide-Modus, klar hervorgehoben)
//! - Zusammenspiel mit Ordnern/Summen-Stapeln, Auswahl-Navigation (↑/↓) und Undo/Redo
//! - Versteckte Spuren spielen im Audio-Kern und Offline-Export bitgleich weiter
mod hilfe;
use eframe::egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use hilfe::{STRG, app};
use osynth_engine::{Engine, Export, SampleQuelle};
use osynth_modell::{AudioClip, ClipInhalt, OrdnerArt, Projekt, SampleVerweis, SpurArt};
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
fn serde_rueckwaertskompatibel_und_ordner_sichtbarkeit() {
    let mut p = Projekt::neu("Alt", 120.0);
    let id_a = p.spur_hinzufuegen("Drums", SpurArt::Audio).id.clone();
    let id_b = p.spur_hinzufuegen("Bass", SpurArt::Audio).id.clone();
    let id_c = p.spur_hinzufuegen("Lead", SpurArt::Midi).id.clone();
    let json = serde_json::to_string(&p).unwrap();
    assert!(!json.contains("versteckt"), "Default-false soll nicht ins JSON geschrieben werden");
    let geladen: Projekt = serde_json::from_str(&json).unwrap();
    assert!(!geladen.versteckte_spuren_ausblenden);
    assert!(geladen.spuren.iter().all(|s| !s.versteckt));

    // Ordner anlegen aus Drums + Bass
    let ordner_id = p.ordner_anlegen(&[id_a.clone(), id_b.clone()], OrdnerArt::SummenStapel).unwrap();
    p.spur_mut(&ordner_id).unwrap().versteckt = true;
    assert!(p.spur_im_arrangement_sichtbar(&ordner_id), "Ohne global Hide bleibt Ordner sichtbar");
    assert!(p.spur_im_arrangement_sichtbar(&id_a));

    // Global Hide aktiv: Ordner UND Kinder ausgeblendet, Lead bleibt sichtbar
    p.versteckte_spuren_ausblenden = true;
    assert!(!p.spur_im_arrangement_sichtbar(&ordner_id));
    assert!(!p.spur_im_arrangement_sichtbar(&id_a));
    assert!(!p.spur_im_arrangement_sichtbar(&id_b));
    assert!(p.spur_im_arrangement_sichtbar(&id_c));
    // Im Mixer (`spur_sichtbar`) bleiben versteckte Spuren sichtbar
    assert!(p.spur_sichtbar(&ordner_id));
    assert!(p.spur_sichtbar(&id_a));

    // Nur Kind verstecken statt Ordner
    p.spur_mut(&ordner_id).unwrap().versteckt = false;
    p.spur_mut(&id_b).unwrap().versteckt = true;
    assert!(p.spur_im_arrangement_sichtbar(&ordner_id));
    assert!(p.spur_im_arrangement_sichtbar(&id_a));
    assert!(!p.spur_im_arrangement_sichtbar(&id_b));
}

#[test]
fn h_taste_spurkopf_schalter_navigation_und_undo_redo() {
    let mut a = app();
    let (id_kick, id_bass, id_pad) = {
        let s = a.h.state_mut().sitzung_mut();
        s.projekt.spuren.clear();
        let k = s.projekt.spur_hinzufuegen("Kick", SpurArt::Midi).id.clone();
        let b = s.projekt.spur_hinzufuegen("Bass", SpurArt::Midi).id.clone();
        let p = s.projekt.spur_hinzufuegen("Pad", SpurArt::Midi).id.clone();
        (k, b, p)
    };
    a.schritte(3);

    // Anfangs kein Spurkopf-H-Schalter sichtbar
    assert!(a.h.query_by_label("Spur verstecken: Bass").is_none());
    assert!(!a.app().projekt().versteckte_spuren_ausblenden);

    // Taste H aktiviert Hide-Modus und zeigt Spurkopf-H-Knöpfe
    a.taste(Key::H, Modifiers::NONE);
    a.schritte(2);
    assert!(a.app().projekt().versteckte_spuren_ausblenden);
    assert!(a.h.query_by_label("Spur verstecken: Bass").is_some());

    // Klick auf H an Spur „Bass“ markiert & blendet sie direkt aus
    a.klick_auf("Spur verstecken: Bass");
    a.schritte(2);
    assert!(a.app().projekt().spur(&id_bass).unwrap().versteckt);
    assert!(!a.app().projekt().spur_im_arrangement_sichtbar(&id_bass));
    assert!(a.h.query_by_label("Spur verstecken: Bass").is_none(), "Ausgeblendete Spur ist im Arrangement nicht mehr gezeichnet");

    // Auswahl-Navigation (Runter) überspringt versteckte Spur „Bass“: Kick -> Pad
    a.h.state_mut().einstellen(|_, auswahl, _| {
        auswahl.spur_setzen(id_kick.clone());
    });
    a.schritte(2);
    a.taste(Key::ArrowDown, Modifiers::NONE);
    assert_eq!(a.app().auswahl().spur.as_deref(), Some(id_pad.as_str()));
    a.taste(Key::ArrowUp, Modifiers::NONE);
    assert_eq!(a.app().auswahl().spur.as_deref(), Some(id_kick.as_str()));

    // Taste H blendet alle versteckten Spuren wieder ein (Markierung bleibt erhalten)
    a.taste(Key::H, Modifiers::NONE);
    a.schritte(2);
    assert!(!a.app().projekt().versteckte_spuren_ausblenden);
    assert!(a.app().projekt().spur(&id_bass).unwrap().versteckt);
    assert!(a.h.query_by_label("Spur verstecken: Bass").is_some(), "Nach zweitem H wieder sichtbar inkl. H-Knopf");

    // Rückgängig (Strg+Z) macht globales Einblenden wieder rückgängig -> wieder ausgeblendet
    a.taste(Key::Z, STRG);
    assert!(a.app().projekt().versteckte_spuren_ausblenden);
    // Wiederholen (Strg+Umschalt+Z) blendet wieder ein
    a.taste(Key::Z, Modifiers { ctrl: true, shift: true, ..Default::default() });
    assert!(!a.app().projekt().versteckte_spuren_ausblenden);
}

#[test]
fn versteckte_spur_spielt_im_export_bitgleich_weiter() {
    let tmp = tempfile::tempdir().unwrap();
    let wav = temp_wav(tmp.path(), "tone.wav", 0.35);
    let ordner = tempfile::tempdir().unwrap();
    let mut s = osynth::sitzung::Sitzung::neu(ordner.path(), "Hide-Export").unwrap();
    s.projekt.spuren.clear();
    let v = s.sample_importieren(&wav).unwrap().sample;
    let sp = s.projekt.spur_hinzufuegen("Lead", SpurArt::Audio);
    sp.clip_hinzufuegen("Tone", 0.0, 1.0, ClipInhalt::Audio(AudioClip::neu(v)));
    let p_sichtbar = s.projekt.clone();
    let mut p_versteckt = p_sichtbar.clone();
    p_versteckt.spuren[0].versteckt = true;
    p_versteckt.versteckte_spuren_ausblenden = true;

    let quelle = SitzungsQuelle(s);
    let w1 = tmp.path().join("sichtbar.wav");
    let w2 = tmp.path().join("versteckt.wav");
    Engine::exportieren(&p_sichtbar, &quelle, &Export { ziel: w1.clone(), bereich: Some((0.0, 0.5)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();
    Engine::exportieren(&p_versteckt, &quelle, &Export { ziel: w2.clone(), bereich: Some((0.0, 0.5)), abtastrate: 48_000, bits: 32, ausklang_s: 0.0 }, &mut |_| {}).unwrap();

    let a1 = wav_lesen(&w1);
    let a2 = wav_lesen(&w2);
    assert!(a1.iter().any(|x| x.abs() > 0.1), "Signal muss hörbar sein");
    assert_eq!(a1, a2, "Versteckte Spur muss im Export bitgleich weiterklingen");
}
