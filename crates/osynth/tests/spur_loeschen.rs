//! OSY-53: Spuren löschen mit Entf (nach Klick in den Spurkopf, ohne gewählte Clips), mit
//! Strg+Rücktaste (auch mit gewählten Clips) und im Kontextmenü des Spurkopfs; jeweils Strg+Z.
//! Sidechain-Quellen auf die Spur fallen weg und kommen zurück, Plugins kommen mit ihrem
//! Zustand zurück, danach ist die Nachbarspur ausgewählt. Echte App, Engine ohne
//! Audio-Gerät (nie hörbar), simulierte Maus und Tastatur.
mod hilfe;
use eframe::egui::{Key, Modifiers};
use hilfe::{Probe, STRG, app};
use osynth_modell::{Abgriff, ClipInhalt, Inhalt, MidiClip, Note, PluginFormat, SidechainQuelle, SpurArt};

/// Kick (Audio), Bass (MIDI, Kompressor mit Zustand und Sidechain von der Kick), Pad (MIDI
/// mit Clip und zwei Noten); ein Bus mit Kompressor, Sidechain ebenfalls von der Kick. Jede
/// Spur hat einen Clip bei Schlag 4..8.
fn aufbauen() -> Probe {
    let mut a = app();
    a.h.state_mut().einstellen(|p, _, _| {
        let kick = p.spur_hinzufuegen("Kick", SpurArt::Midi);
        kick.clip_hinzufuegen("Kick", 4.0, 4.0, ClipInhalt::Midi(MidiClip::default()));
        let kick = kick.id.clone();
        let bass = p.spur_hinzufuegen("Bass", SpurArt::Midi);
        bass.clip_hinzufuegen("Bass", 4.0, 4.0, ClipInhalt::Midi(MidiClip::default()));
        let g = bass.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/nicht/vorhanden/comp.clap", "test.comp", "Comp");
        g.zustand = Some(Inhalt::von_bytes(b"Preset Pumpen"));
        g.sidechain.push(SidechainQuelle { kanal: kick.clone(), abgriff: Abgriff::NachFader });
        let noten = vec![Note { tonhoehe: 60, start: 0.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }, Note { tonhoehe: 64, start: 1.0, laenge: 1.0, anschlag: 100, kanal: 0, stumm: false }];
        p.spur_hinzufuegen("Pad", SpurArt::Midi).clip_hinzufuegen("Pad", 4.0, 4.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
        let bus = p.bus_hinzufuegen("Drums");
        bus.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/nicht/vorhanden/comp.clap", "test.comp", "Comp").sidechain.push(SidechainQuelle { kanal: kick, abgriff: Abgriff::VorFader });
    });
    a.schritte(4);
    a
}

fn gewaehlt(a: &Probe) -> Option<String> {
    let p = a.app().projekt();
    a.app().auswahl().spur.as_deref().and_then(|id| p.spur(id)).map(|s| s.name.clone())
}

fn sidechains(a: &Probe) -> usize {
    a.app().projekt().plugins().map(|(_, g)| g.sidechain.len()).sum()
}

fn strg_ruecktaste(a: &mut Probe) {
    a.taste(Key::Backspace, STRG);
}

fn entf(a: &mut Probe) {
    a.taste(Key::Delete, Modifiers::NONE);
}

#[test]
fn entf_nach_klick_in_den_spurkopf() {
    let mut a = aufbauen();
    let vorher = a.app().projekt().clone();
    assert_eq!(sidechains(&a), 2);

    // Clip auf dem Pad wählen, dann in den Kopf der Kick: Spur gewählt, keine Clips mehr
    let p = a.in_spur(2, 6.0);
    a.klick(p);
    assert_eq!(a.app().auswahl().clips.len(), 1);
    let p = a.kopf(0);
    a.klick(p);
    assert_eq!(gewaehlt(&a).as_deref(), Some("Kick"));
    assert!(a.app().auswahl().clips.is_empty(), "Klick in den Spurkopf hebt die Clip-Auswahl auf");

    // Entf löscht die Kick; Sidechain-Quellen auf sie fallen weg; der Nachbar darunter ist gewählt
    entf(&mut a);
    assert_eq!(a.spurnamen(), ["Bass", "Pad"]);
    assert_eq!(sidechains(&a), 0, "Sidechain-Quellen auf die gelöschte Spur");
    assert_eq!(gewaehlt(&a).as_deref(), Some("Bass"));

    // Strg+Z bringt Spur, Clip und Sidechain-Quellen zurück
    a.taste(Key::Z, STRG);
    assert_eq!(a.app().projekt(), &vorher, "Rückgängig stellt nicht alles wieder her");

    // Clip gewählt: Entf löscht wie bisher den Clip, nicht die Spur
    let p = a.in_spur(2, 6.0);
    a.klick(p);
    entf(&mut a);
    assert_eq!(a.spurnamen(), ["Kick", "Bass", "Pad"]);
    assert!(a.app().projekt().spuren[2].clips.is_empty(), "Clip nicht gelöscht");
    // ein zweites Entf löscht nicht die Spur (zuletzt wurde in einen Clip geklickt)
    entf(&mut a);
    assert_eq!(a.spurnamen(), ["Kick", "Bass", "Pad"], "zweites Entf hat die Spur gelöscht");
    a.taste(Key::Z, STRG);
    assert_eq!(a.app().projekt().spuren[2].clips.len(), 1);

    // Esc nach einem Klick in die Spurfläche: Entf löscht ebenfalls keine Spur
    let p = a.in_spur(1, 20.0);
    a.klick(p);
    a.taste(Key::Escape, Modifiers::NONE);
    entf(&mut a);
    assert_eq!(a.spurnamen(), ["Kick", "Bass", "Pad"]);

    // Entf auf der letzten Spur: danach ist die darüber gewählt; Strg+Z
    let p = a.kopf(2);
    a.klick(p);
    entf(&mut a);
    assert_eq!(a.spurnamen(), ["Kick", "Bass"]);
    assert_eq!(gewaehlt(&a).as_deref(), Some("Bass"));
    a.taste(Key::Z, STRG);
    assert_eq!(a.spurnamen(), ["Kick", "Bass", "Pad"]);
}

#[test]
fn strg_ruecktaste_auch_mit_clips_und_plugin_zustand() {
    let mut a = aufbauen();
    let bass = a.app().projekt().spuren[1].clone();

    // Clip auf dem Bass gewählt (wählt auch die Spur): Strg+Rücktaste löscht trotzdem die Spur
    let p = a.in_spur(1, 6.0);
    a.klick(p);
    assert_eq!(a.app().auswahl().clips.len(), 1);
    assert_eq!(gewaehlt(&a).as_deref(), Some("Bass"));
    strg_ruecktaste(&mut a);
    assert_eq!(a.spurnamen(), ["Kick", "Pad"]);
    assert_eq!(gewaehlt(&a).as_deref(), Some("Pad"), "Nachbar darunter");
    assert!(a.app().auswahl().clips.is_empty(), "Clip der gelöschten Spur noch gewählt");
    assert_eq!(sidechains(&a), 1, "Sidechain des Busses bleibt");

    // Strg+Z: Spur mit Plugin, Zustand und Sidechain-Quelle zurück
    a.taste(Key::Z, STRG);
    assert_eq!(a.app().projekt().spuren[1], bass);
    assert_eq!(a.app().projekt().spuren[1].kanal.geraete[0].zustand, Some(Inhalt::von_bytes(b"Preset Pumpen")));
    // Strg+Umschalt+Z löscht sie wieder
    a.taste(Key::Z, Modifiers { shift: true, ..STRG });
    assert_eq!(a.spurnamen(), ["Kick", "Pad"]);
}

#[test]
fn kontextmenue_spur_loeschen() {
    let mut a = aufbauen();
    let p = a.kopf(1);
    a.rechtsklick(p);
    a.klick_auf("Spur löschen");
    assert_eq!(a.spurnamen(), ["Kick", "Pad"]);
    assert_eq!(gewaehlt(&a).as_deref(), Some("Pad"));
    a.taste(Key::Z, STRG);
    assert_eq!(a.spurnamen(), ["Kick", "Bass", "Pad"]);
    assert_eq!(a.app().projekt().spuren[1].kanal.geraete[0].zustand, Some(Inhalt::von_bytes(b"Preset Pumpen")));
}

#[test]
fn entf_im_mixer_und_im_editor_loescht_keine_spur() {
    let mut a = aufbauen();
    // Kopf geklickt, dann Klick in den Mixer (Fokus unten): Entf löscht keine Spur
    let p = a.kopf(0);
    a.klick(p);
    a.klick_auf("Geräte");
    a.klick_auf("Mixer");
    entf(&mut a);
    assert_eq!(a.spurnamen(), ["Kick", "Bass", "Pad"], "Entf im Mixer hat eine Spur gelöscht");

    // Editor mit Fokus: Entf löscht die gewählten Noten
    let p = a.in_spur(2, 6.0);
    a.klick(p);
    a.taste(Key::P, Modifiers::NONE);
    assert!(a.app().pianoroll().clip.is_some(), "Editor nicht offen");
    let g = a.app().pianoroll().gitter();
    a.klick(g.right_top() + eframe::egui::vec2(-10.0, 10.0));
    a.taste(Key::A, STRG);
    assert_eq!(a.app().pianoroll().auswahl.len(), 2);
    entf(&mut a);
    assert_eq!(a.spurnamen(), ["Kick", "Bass", "Pad"]);
    match &a.app().projekt().spuren[2].clips[0].inhalt {
        ClipInhalt::Midi(m) => assert!(m.noten.is_empty(), "Noten nicht gelöscht"),
        _ => unreachable!(),
    }
}
