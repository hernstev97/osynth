//! OSY-27: Drummer über Speichern, Neustart und Export, von Ende zu Ende und ohne Ton.
//!
//! * Ein Projekt mit Werks-Kit und Drummer-Clips wird gesichert und exportiert, die Sitzung
//!   geschlossen und neu geöffnet: Projekt bytegleich, die Samples des Kits liegen im Projekt,
//!   Export und Wiedergabe ergeben Sample für Sample dasselbe wie vorher.
//! * **Laden und Export schreiben keine Steps neu:** Die Steps im Muster werden verändert, als
//!   hätte eine frühere Fassung des Stils sie geschrieben. Nach Neu-Öffnen (Sitzung und echte
//!   App) und Export stehen und klingen genau diese Steps; erst eine Bewegung am Drummer
//!   schreibt neu.
//! * Eine Bewegung am Drummer während der Wiedergabe: kein Aussetzer, kein Knacken.
//! * Ein Projekt ohne Drummer bleibt, wie es war.
use eframe::egui;
use egui_kittest::Harness;
use osynth::app::{App, Start};
use osynth::bearbeiten as b;
use osynth::drummer;
use osynth::sitzung::Sitzung;
use osynth::werkskit::{self, KitModus};
use osynth::zustand::Auswahl;
use osynth_engine::{Befehl, Engine, Export, PruefOptionen, Pruefstand};
use osynth_modell::drummer::{KitArt, Rolle, Stil};
use osynth_modell::*;
use std::path::Path;

const SR: u32 = 48_000;

fn lesen(pfad: &Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

fn exportieren(s: &Sitzung, ziel: &Path) -> Vec<f32> {
    let e = Export { ziel: ziel.to_path_buf(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.5 };
    Engine::exportieren(&s.projekt, &*s.sample_quelle(), &e, &mut |_| {}).unwrap();
    lesen(ziel)
}

fn muster_id(p: &Projekt, clip: &str) -> String {
    p.muster_von(b::clip(p, clip).unwrap()).unwrap().id.clone()
}

/// Drums mit dem Kit „Hart“, zwei Drummer-Clips (Techno acht Takte, House vier Takte mit
/// anderem Feld), dazu eine Spur mit Plugin-Instrument im Modell (bleibt ohne Kit).
fn projekt(ordner: &Path) -> (Sitzung, String, String) {
    let mut s = Sitzung::neu(ordner, "Nacht").unwrap();
    s.projekt.tempo = 132.0;
    let drums = s.projekt.spur_hinzufuegen("Drums", SpurArt::Midi).id.clone();
    assert_eq!(s.werkskit_laden(&drums, KitArt::Hart, KitModus::Ersetzen).unwrap(), 12);
    let mut a = Auswahl::default();
    let c1 = drummer::clip_anlegen(&mut s.projekt, &mut a, 0, 0.0, Stil::Techno, 4711).unwrap();
    let c2 = drummer::clip_anlegen(&mut s.projekt, &mut a, 0, 32.0, Stil::House, 12).unwrap();
    b::clip_mut(&mut s.projekt, &c2).unwrap().laenge = 16.0;
    drummer::laengen_abgleichen(&mut s.projekt);
    let (m1, m2) = (muster_id(&s.projekt, &c1), muster_id(&s.projekt, &c2));
    drummer::einstellen(&mut s.projekt, &m1, |e| {
        e.laut = 0.8;
        e.komplex = 0.7;
        e.percussion.an = false;
        e.fills = e.fills.mit_regler(0.9);
        e.ghosts = 0.6;
    })
    .unwrap();
    drummer::einstellen(&mut s.projekt, &m2, |e| {
        e.laut = 0.35;
        e.komplex = 0.2;
        e.swing = 0.45;
    })
    .unwrap();
    s.projekt.muster_clips_abgleichen();
    (s, c1, c2)
}

#[test]
fn speichern_schliessen_oeffnen_klingt_gleich() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Nacht");
    let (mut s, c1, c2) = projekt(&ordner);
    {
        let p = &s.projekt;
        let kit = p.spuren[0].drumkit.as_ref().unwrap();
        assert_eq!(kit.werk, Some(KitArt::Hart));
        assert_eq!(kit.klaenge.len(), 12);
        for rolle in Rolle::ALLE {
            let k = kit.klang(werkskit::ton(rolle)).unwrap_or_else(|| panic!("{} fehlt im Kit", rolle.name()));
            assert_eq!(k.name, rolle.name());
            assert_eq!(k.sample.datei, format!("Hart {}.wav", rolle.name()));
        }
        // die offene Hat wird von der geschlossenen abgeschnitten
        assert_eq!((kit.klang(42).unwrap().choke, kit.klang(46).unwrap().choke), (1, 1));
        assert!(p.drummer_clip(b::clip(p, &c1).unwrap()) && p.drummer_clip(b::clip(p, &c2).unwrap()));
        assert_eq!(p.muster_von(b::clip(p, &c2).unwrap()).unwrap().steps(), 64);
        assert_eq!(p.muster_von(b::clip(p, &c2).unwrap()).unwrap().swing, 0.45);
    }
    assert_eq!(s.speichern(Some("Drummer steht")).unwrap(), Some(1));
    let vorher = s.projekt.clone();
    let datei = std::fs::read_to_string(s.speicher().projektdatei()).unwrap();
    assert!(datei.contains("\"drummer\"") && datei.contains("\"techno\"") && datei.contains("\"werk\": \"hart\""));
    let erst = exportieren(&s, &tmp.path().join("vorher.wav"));
    assert!(erst.iter().any(|x| x.abs() > 0.05), "es klingt etwas");
    // die Klänge des Werks-Kits liegen als Samples im Projekt
    let verweise: Vec<SampleVerweis> = s.projekt.samples().map(|(_, v)| v.clone()).collect();
    assert_eq!(verweise.len(), 12);
    for v in &verweise {
        let pfad = s.sample_pfad(v);
        assert!(pfad.starts_with(&ordner) && pfad.is_file(), "{}", pfad.display());
    }
    // nichts ist im Temp-Ordner liegen geblieben
    let reste: Vec<_> = std::fs::read_dir(std::env::temp_dir()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&format!("osynth-werkskit-{}-", std::process::id()))).collect();
    assert!(reste.is_empty(), "{reste:?}");
    drop(s);

    // Neustart
    let s = Sitzung::oeffnen(&ordner).unwrap();
    assert_eq!(s.projekt, vorher, "Projekt nach dem Neu-Öffnen");
    assert_eq!(s.projekt.als_json(), datei, "Datei bytegleich");
    assert!(!s.ungespeichert());
    for v in &verweise {
        assert!(s.sample_pfad(v).is_file(), "Sample des Werks-Kits fehlt nach dem Neu-Öffnen: {}", v.datei);
    }
    let m1 = s.projekt.muster_von(b::clip(&s.projekt, &c1).unwrap()).unwrap();
    let e = m1.drummer_an().expect("Drummer ist noch an");
    assert_eq!((e.stil, e.saat, e.laut, e.komplex, e.percussion.an, e.ghosts), (Stil::Techno, 4711, 0.8, 0.7, false, 0.6));
    let danach = exportieren(&s, &tmp.path().join("danach.wav"));
    assert_eq!(danach.len(), erst.len());
    assert_eq!((0..erst.len()).find(|&i| erst[i] != danach[i]), None, "Export nach dem Neu-Öffnen weicht ab");
    // Wiedergabe (derselbe Kern wie im Echtbetrieb, offline) nach dem Neu-Öffnen = Export von vorher
    let mut ps = Pruefstand::mit(SR, s.sample_quelle(), PruefOptionen { metronom: false, ..Default::default() });
    ps.projekt(&s.projekt);
    ps.warten(std::time::Duration::from_secs(30)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let [l, r] = ps.rendern(erst.len() / 2, 256);
    assert_eq!((0..l.len()).find(|&i| erst[2 * i] != l[i] || erst[2 * i + 1] != r[i]), None, "Wiedergabe nach dem Neu-Öffnen weicht vom Export ab");
}

/// Laden und Export schreiben keine Steps neu.
#[test]
fn laden_und_export_erzeugen_nichts_neu() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Nacht");
    let (mut s, c1, _) = projekt(&ordner);
    let m1 = muster_id(&s.projekt, &c1);
    // als hätte eine frühere Fassung des Stils anders geschrieben: Kick auf der 1 fehlt, dafür
    // ein Schlag daneben, und die Hats des zweiten Takts sind leer
    {
        let m = s.projekt.muster_mut(&m1).unwrap();
        let kick = m.zeilen.iter_mut().find(|z| z.ton == 36).unwrap();
        assert_eq!(kick.anschlag(3), None);
        assert!(kick.anschlag(0).is_some());
        kick.setzen(0, None);
        kick.setzen(3, Some(99));
        let hat = m.zeilen.iter_mut().find(|z| z.ton == 42).unwrap();
        assert!(hat.steps.iter().any(|s| (16..32).contains(&s.nr)));
        hat.steps.retain(|s| !(16..32).contains(&s.nr));
    }
    assert!(s.projekt.muster(&m1).unwrap().drummer_an().is_some(), "der Drummer ist weiter an");
    // was der Drummer heute schriebe, ist etwas anderes
    let mut frisch = s.projekt.clone();
    drummer::schreiben(&mut frisch, &m1, 0).unwrap();
    assert_ne!(frisch.muster(&m1).unwrap().zeilen, s.projekt.muster(&m1).unwrap().zeilen);
    s.speichern(None).unwrap();
    let vorher = s.projekt.clone();
    let erst = exportieren(&s, &tmp.path().join("vorher.wav"));
    // zum Vergleich: dieselben Steps ohne Drummer klingen genauso, die frisch geschriebenen anders
    let mut ohne = Sitzung::neu(&tmp.path().join("Ohne"), "Ohne").unwrap();
    ohne.projekt = vorher.clone();
    drummer::abschalten(&mut ohne.projekt, &m1);
    let quelle = s.sample_quelle();
    let export = |p: &Projekt, name: &str| {
        let ziel = tmp.path().join(name);
        Engine::exportieren(p, &*quelle, &Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.5 }, &mut |_| {}).unwrap();
        lesen(&ziel)
    };
    assert!(export(&ohne.projekt, "ohne.wav") == erst, "Export spielt die Steps des Musters, mit oder ohne Drummer");
    assert!(export(&frisch, "frisch.wav") != erst, "die frisch geschriebenen Steps klängen anders");
    drop(s);

    // Neustart über die Sitzung: nichts wird neu geschrieben, auch nicht vom Abgleich jedes Bilds
    let mut s = Sitzung::oeffnen(&ordner).unwrap();
    assert_eq!(s.projekt, vorher);
    drummer::laengen_abgleichen(&mut s.projekt);
    assert!(!s.projekt.muster_clips_abgleichen());
    assert_eq!(s.projekt, vorher, "Laden schreibt die Steps nicht neu");
    assert!(exportieren(&s, &tmp.path().join("danach.wav")) == erst, "Export nach dem Laden");
    assert_eq!(s.projekt, vorher, "Export schreibt die Steps nicht neu");
    assert!(!s.ungespeichert());
    drop(s);

    // Neustart über die echte App: öffnen wie beim Programmstart, Clip im Editor, Bilder zeichnen
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: ordner.clone(), mitschnitt: tmp.path().join("ton.wav") });
    let mut h = Harness::builder()
        .with_size(egui::vec2(1920.0, 1080.0))
        .with_context_setup(|ctx| osynth::theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    for _ in 0..4 {
        h.step();
    }
    h.state_mut().editor_oeffnen(&c1);
    for _ in 0..10 {
        h.step();
    }
    assert!(h.state().drummer().lage().feld.is_positive(), "der Drummer-Editor ist offen");
    assert_eq!(h.state().projekt(), &vorher, "die App schreibt beim Öffnen und Anzeigen nichts neu");
    assert!(!h.state().sitzung().ungespeichert());
    assert!(exportieren(h.state().sitzung(), &tmp.path().join("app.wav")) == erst, "Export aus der App");

    // erst eine Bewegung am Drummer schreibt neu: die Kick auf der 1 ist wieder da
    let mut p = vorher.clone();
    drummer::einstellen(&mut p, &m1, |e| e.ghosts = 0.61).unwrap();
    let kick = p.muster(&m1).unwrap().zeile_fuer_ton(36).unwrap();
    assert!(kick.anschlag(0).is_some() && kick.anschlag(3).is_none());
}

/// Der Drummer wird während der Wiedergabe bewegt: Es klingt ohne Lücke weiter und nichts knackt.
#[test]
fn bewegung_waehrend_der_wiedergabe() {
    let tmp = tempfile::tempdir().unwrap();
    let (mut s, c1, _) = projekt(&tmp.path().join("Nacht"));
    let m1 = muster_id(&s.projekt, &c1);
    let mut ps = Pruefstand::mit(SR, s.sample_quelle(), PruefOptionen { metronom: false, ..Default::default() });
    ps.projekt(&s.projekt);
    ps.warten(std::time::Duration::from_secs(30)).unwrap();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let schlag = (60.0 / 132.0 * SR as f64) as usize;
    // zwei Takte, dann mitten im dritten Takt in kleinen Schritten am Feld ziehen (wie mit der Maus)
    let mut l = ps.rendern(8 * schlag + schlag / 3, 256)[0].clone();
    let naht = l.len();
    for i in 0..20 {
        drummer::einstellen(&mut s.projekt, &m1, |e| {
            e.komplex = 0.7 - i as f32 * 0.03;
            e.laut = 0.8 - i as f32 * 0.01;
        })
        .unwrap();
        ps.projekt(&s.projekt);
        ps.pflegen();
        l.extend(ps.rendern(800, 256)[0].iter());
    }
    l.extend(ps.rendern(8 * schlag, 256)[0].iter());
    // Techno: die Kick kommt weiter auf jeder Zählzeit, vor, während und nach der Bewegung
    for z in 0..17 {
        let a = z * schlag;
        let spitze = l[a..a + schlag / 4].iter().fold(0f32, |m, x| m.max(x.abs()));
        assert!(spitze > 0.1, "Zählzeit {} ist still (Spitze {spitze})", z + 1);
    }
    // kein Knacken: Der größte Sprung von Sample zu Sample rund um die Bewegung ist nicht
    // größer als sonst im Stück (Einsätze der Klänge)
    let sprung = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
    let (vor, um) = (sprung(&l[..naht]), sprung(&l[naht - 64..naht + 20 * 800 + 64]));
    assert!(um <= vor * 1.25 + 0.01, "Sprung bei der Bewegung {um}, sonst höchstens {vor}");
}

/// Ein Projekt mit Muster und Drum-Kit, aber ohne Drummer und ohne Werks-Kit, wird geschrieben
/// wie vor OSY-27: keine neuen Felder, und der Abgleich jedes Bilds ändert nichts.
#[test]
fn projekt_ohne_drummer_bleibt_wie_es_war() {
    let tmp = tempfile::tempdir().unwrap();
    let ordner = tmp.path().join("Alt");
    let mut s = Sitzung::neu(&ordner, "Alt").unwrap();
    s.projekt.spur_hinzufuegen("Drums", SpurArt::Midi).drumkit = Some(DrumKit::default());
    let id = s.projekt.muster_anlegen("Beat A");
    s.projekt.muster_mut(&id).unwrap().zeile_hinzufuegen("Kick", 36, 0);
    s.projekt.muster_clip_anlegen(0, &id, 0.0, 32.0).unwrap();
    s.speichern(None).unwrap();
    let datei = std::fs::read_to_string(s.speicher().projektdatei()).unwrap();
    assert!(!datei.contains("drummer") && !datei.contains("\"werk\""), "{datei}");
    drop(s);
    let mut s = Sitzung::oeffnen(&ordner).unwrap();
    drummer::laengen_abgleichen(&mut s.projekt);
    assert!(!s.projekt.muster_clips_abgleichen());
    assert_eq!(s.projekt.muster(&id).unwrap().steps(), 16, "ein gewöhnliches Muster folgt nicht der Länge des Clips");
    assert_eq!(s.projekt.als_json(), datei);
    assert_eq!(s.speichern(None).unwrap(), None, "nichts geändert, keine neue Version");
}

/// Auf einer Spur mit Plugin-Instrument schreibt der Drummer Noten nach General MIDI.
#[test]
fn plugin_spur_bekommt_noten() {
    let mut p = Projekt::neu("T", 124.0);
    let spur = p.spur_hinzufuegen("Kontakt", SpurArt::Midi);
    spur.kanal.plugin_hinzufuegen(PluginFormat::Vst3, "/nicht/da/Kontakt.vst3", "kontakt", "Kontakt 8").instrument = true;
    let clip = drummer::clip_anlegen(&mut p, &mut Auswahl::default(), 0, 0.0, Stil::House, 5).unwrap();
    assert!(p.spuren[0].drumkit.is_none(), "kein Drum-Kit neben dem Plugin");
    let c = b::clip(&p, &clip).unwrap();
    let noten = p.clip_noten(c).unwrap();
    assert!(noten.len() > 100, "{} Noten", noten.len());
    let gm: Vec<u8> = Rolle::ALLE.iter().map(|r| r.gm_note()).collect();
    assert!(noten.iter().all(|n| gm.contains(&n.tonhoehe)), "alle Noten liegen auf der Schlagzeug-Belegung nach General MIDI");
    // House: Kick (C1 = 36) auf jeder Zählzeit des ersten Takts, Clap (39) auf 2 und 4
    for z in 0..4 {
        assert!(noten.iter().any(|n| n.tonhoehe == 36 && (n.start - z as f64).abs() < 1e-9), "Kick auf Zählzeit {}", z + 1);
    }
    for z in [1.0, 3.0] {
        assert!(noten.iter().any(|n| n.tonhoehe == 39 && (n.start - z).abs() < 0.2), "Clap auf Zählzeit {}", z + 1.0);
    }
    // die Zeilen heißen wie ihre Rolle
    let m = p.muster_von(c).unwrap();
    assert_eq!(m.zeile_fuer_ton(36).unwrap().name, "Kick");
    assert_eq!(m.zeile_fuer_ton(42).unwrap().name, "Hat zu");
}
