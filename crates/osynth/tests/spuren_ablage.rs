//! Paket S, OSY-2: Plugins per Drag & Drop wie Ableton. Spurkopf wirkt wie Spurfläche, der
//! leere Bereich unter den Spuren (und im Mixer neben den Kanälen) legt eine neue Spur an.
//! Echte App, Engine ohne Audio-Gerät, simulierte Maus. Die Test-Plugins gibt es nicht auf
//! der Platte: geprüft wird das Projekt, nicht der Klang.
mod hilfe;
use eframe::egui::{Key, Modifiers, pos2};
use hilfe::{STRG, app, plugin_info};
use osynth::aktion::Ziehgut;
use osynth_modell::SpurArt;

#[test]
fn plugins_im_arrangement_ablegen() {
    let mut a = app();
    a.spur("Audiospur");
    let serum = plugin_info("Serum 2", true);
    let eq = plugin_info("Pro-Q 4", false);

    // 1. Instrument unter die Spuren: neue MIDI-Spur mit dem Instrument, ausgewählt
    let unter = a.in_spur(0, 6.0) + eframe::egui::vec2(0.0, 80.0);
    a.ziehgut_ablegen(Ziehgut::Plugin(serum.clone()), unter);
    // af-11: Die Spur heißt nach dem Gerät (Ableton), nicht „MIDI 1“
    assert_eq!(a.spurnamen(), ["Audio 1", "Serum 2"]);
    assert_eq!(a.app().projekt().spuren[1].art, SpurArt::Midi);
    assert_eq!(a.plugins(1), ["Serum 2"]);
    assert!(a.app().projekt().spuren[1].kanal.geraete[0].instrument);
    assert_eq!(a.app().auswahl().spur.as_deref(), Some(a.app().projekt().spuren[1].id.as_str()));

    // 2. Effekt auf den Spurkopf der Audiospur: landet in deren Kette
    let kopf = a.kopf(0);
    a.ziehgut_ablegen(Ziehgut::Plugin(eq.clone()), kopf);
    assert_eq!(a.plugins(0), ["Pro-Q 4"], "Spurkopf nimmt kein Plugin an");
    assert_eq!(a.spurnamen().len(), 2);

    // 3. Effekt unter die Spuren: neue Audiospur mit dem Effekt
    let unter = a.in_spur(1, 6.0) + eframe::egui::vec2(0.0, 80.0);
    a.ziehgut_ablegen(Ziehgut::Plugin(eq.clone()), unter);
    assert_eq!(a.spurnamen(), ["Audio 1", "Serum 2", "Pro-Q 4"]);
    assert_eq!(a.plugins(2), ["Pro-Q 4"]);

    // 4. Unter den Spurköpfen links geht es auch
    let r = a.app().arrangement().kopf_lage(2).unwrap();
    a.ziehgut_ablegen(Ziehgut::Plugin(serum.clone()), pos2(r.center().x, r.max.y + 30.0));
    // den Namen gibt es schon: hochzählen wie bei „Drums“, „Drums 2“
    assert_eq!(a.spurnamen(), ["Audio 1", "Serum 2", "Pro-Q 4", "Serum 2 2"]);

    // 5. Ein Instrument auf den Kopf einer MIDI-Spur ersetzt das vorhandene
    let kopf = a.kopf(1);
    a.ziehgut_ablegen(Ziehgut::Plugin(plugin_info("Vital", true)), kopf);
    assert_eq!(a.plugins(1), ["Vital"]);

    // 6. Instrument auf eine Audiospur: abgelehnt, nichts ändert sich
    let kopf = a.kopf(0);
    a.ziehgut_ablegen(Ziehgut::Plugin(serum.clone()), kopf);
    assert_eq!(a.plugins(0), ["Pro-Q 4"]);

    // 7. Rückgängig nimmt die zuletzt angelegte Spur samt Plugin wieder weg
    let anzahl = a.spurnamen().len();
    a.taste(Key::Z, STRG);
    a.taste(Key::Z, STRG);
    assert_eq!(a.spurnamen().len(), anzahl - 1);

    // 8. Die Spur vom Plus-Knopf heißt weiter nach ihrer Art und zählt die Spuren der Art
    a.spur("MIDI-Spur");
    assert!(a.spurnamen().iter().any(|n| n == "MIDI 2"), "{:?}", a.spurnamen());
    let _ = Modifiers::NONE;
}

/// af-11: auch eigene Geräte geben der neuen Spur ihren Namen, in Arrangement und Mixer.
#[test]
fn eigene_geraete_benennen_die_spur() {
    let mut a = app();
    a.spur("Audiospur");
    let eq = osynth::eigen::plugin_infos().into_iter().find(|i| i.name == "Kanal-EQ").expect("Kanal-EQ");
    let komp = osynth::eigen::plugin_infos().into_iter().find(|i| i.name == "Kompressor").expect("Kompressor");
    let unter = a.in_spur(0, 6.0) + eframe::egui::vec2(0.0, 80.0);
    a.ziehgut_ablegen(Ziehgut::Plugin(eq.clone()), unter);
    assert_eq!(a.spurnamen(), ["Audio 1", "Kanal-EQ"]);
    assert_eq!(a.app().projekt().spuren[1].art, SpurArt::Audio);
    assert_eq!(a.plugins(1), ["Kanal-EQ"]);
    // im Mixer neben den Kanälen (OSY-118: eigenes Gerät holt Geräte-Reiter nach vorn, also zurück in den Mixer)
    a.klick_auf("Mixer");
    let tab = a.wo("Mixer");
    a.ziehgut_ablegen(Ziehgut::Plugin(komp), pos2(1500.0, tab.y + 200.0));
    assert_eq!(a.spurnamen(), ["Audio 1", "Kanal-EQ", "Kompressor"]);
    a.klick_auf("Mixer");
    a.ziehgut_ablegen(Ziehgut::Plugin(eq), pos2(1500.0, tab.y + 200.0));
    assert_eq!(a.spurnamen(), ["Audio 1", "Kanal-EQ", "Kompressor", "Kanal-EQ 2"]);
}

#[test]
fn plugins_im_mixer_ablegen() {
    let mut a = app();
    a.spur("Audiospur");
    // der untere Bereich zeigt anfangs den Mixer
    let tab = a.wo("Mixer");
    let links = a.app().arrangement().kopf_lage(0).unwrap().min.x;

    // leerer Bereich rechts neben den Kanälen (Felder Lautheit/Ausgangsschutz): neue Spur
    let ziel = pos2(1500.0, tab.y + 200.0);
    a.ziehgut_ablegen(Ziehgut::Plugin(plugin_info("Serum 2", true)), ziel);
    assert_eq!(a.spurnamen(), ["Audio 1", "Serum 2"], "Ablage im leeren Mixer-Bereich");
    assert_eq!(a.plugins(1), ["Serum 2"]);

    // Insert-Platz des ersten Kanals nimmt ein Plugin aus der Leiste an (vorher kam dort
    // nur eine nackte PluginInfo an, die Leiste zieht aber ein `Ziehgut`)
    let insert = pos2(links + 52.0, tab.y + 20.0 + 17.5);
    a.ziehgut_ablegen(Ziehgut::Plugin(plugin_info("Pro-Q 4", false)), insert);
    assert_eq!(a.plugins(0), ["Pro-Q 4"], "Insert im Mixer");
}

/// OSY-9 mit echtem Plugin: Dragonfly Room Reverb (CLAP) auf den Spurkopf ziehen, Strg+D. Die Kopie bekommt eine neue Plugin-ID und den Zustand, den
/// das laufende Plugin gerade hat (vorher nie gesichert), und startet damit.
/// Braucht Dragonfly und den gebauten `osynth-plugin-worker`; fehlt eins, wird übersprungen.
#[test]
fn duplizieren_mit_laufendem_plugin() {
    let Some(df) = osynth_plugin_host::suchen().into_iter().find(|p| p.name.contains("Dragonfly Room") && p.format == osynth_modell::PluginFormat::Clap) else {
        eprintln!("Dragonfly Room Reverb (CLAP) nicht gefunden, Test übersprungen");
        return;
    };
    if !osynth_plugin_host::worker::worker_binary().exists() {
        eprintln!("osynth-plugin-worker nicht gebaut, Test übersprungen");
        return;
    }
    let mut a = app();
    a.spur("Audiospur");
    let kopf = a.kopf(0);
    a.ziehgut_ablegen(Ziehgut::Plugin(df.clone()), kopf);
    let id = a.app().projekt().spuren[0].kanal.geraete[0].id.clone();
    let laeuft = |a: &hilfe::Probe, id: &str| a.app().status().plugins.iter().any(|(p, z)| p == id && *z == osynth_engine::PluginZustand::Laeuft);
    for _ in 0..200 {
        if laeuft(&a, &id) {
            break;
        }
        a.warten(0.05);
    }
    assert!(laeuft(&a, &id), "Dragonfly startet nicht: {:?}", a.app().status().plugins);
    assert!(a.app().projekt().spuren[0].kanal.geraete[0].zustand.is_none(), "Zustand sollte noch nicht gesichert sein");

    a.taste(Key::D, STRG);
    for _ in 0..60 {
        if a.spurnamen().len() == 2 {
            break;
        }
        a.warten(0.05);
    }
    assert_eq!(a.spurnamen(), ["Audio 1", "Audio 1 (Kopie)"]);
    let kopie = a.app().projekt().spuren[1].kanal.geraete[0].clone();
    assert_ne!(kopie.id, id);
    assert!(kopie.zustand.is_some(), "Kopie ohne aktuellen Plugin-Zustand");
    for _ in 0..200 {
        if laeuft(&a, &kopie.id) {
            break;
        }
        a.warten(0.05);
    }
    assert!(laeuft(&a, &kopie.id), "Kopie des Plugins startet nicht: {:?}", a.app().status().plugins);
}
