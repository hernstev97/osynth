//! OSY-55 im Arrangement: Mit dem Flex-Werkzeug (OSY-54) setzt ein Klick in die untere Hälfte
//! eines Audioclips einen Flex-Marker und schaltet Flex am Clip ein (Logic). Engine ohne
//! Audio-Gerät, nie hörbar.
mod hilfe;
use eframe::egui::{Key, Modifiers, Pos2};
use hilfe::app;
use osynth_modell::{AudioClip, ClipInhalt};

#[test]
fn flex_werkzeug_setzt_marker_im_arrangement() {
    let mut a = app();
    a.spur("Audiospur");
    {
        let material = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../material/drums_120bpm.wav");
        let s = a.h.state_mut().sitzung_mut();
        let i = s.sample_importieren(&material).expect("Import");
        let mut x = AudioClip::neu(i.sample);
        x.quell_tempo = i.tempo_vorschlag;
        s.projekt.spuren[0].clip_hinzufuegen("Drums", 0.0, 8.0, ClipInhalt::Audio(x));
    }
    a.schritte(4);
    a.werkzeug("Flex");
    // Transienten und Wellenform laden im Hintergrund
    a.warten(1.0);
    let oben = a.in_spur(0, 3.0);
    let lage = a.app().arrangement().spur_lage(0).unwrap();
    let unten = Pos2::new(oben.x, lage.max.y - 10.0);
    a.klick(unten);
    a.schritte(4);
    let ClipInhalt::Audio(x) = &a.app().projekt().spuren[0].clips[0].inhalt else { panic!("Audio") };
    assert!(x.flex, "Flex-Werkzeug schaltet Flex am Clip ein");
    assert!(!x.flex_marker.is_empty(), "Klick setzt einen Flex-Marker");
    // rückgängig
    a.taste(Key::Z, Modifiers { ctrl: true, command: true, ..Modifiers::NONE });
    let ClipInhalt::Audio(x) = &a.app().projekt().spuren[0].clips[0].inhalt else { panic!("Audio") };
    assert!(x.flex_marker.is_empty(), "Strg+Z nimmt den Marker zurück");
}
