//! Helfer des Prüfdurchgangs vom 1.12.2026 (Auftrag 0280): die echte App mit simulierter Maus
//! und Tastatur, Neustart im selben Projektordner, und ein Projekt, in dem alle neuen
//! Funktionen zugleich stecken. Engine ohne Audio-Gerät, nie hörbar.
#![allow(dead_code)]
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, ViewportCommand, ViewportId, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use osynth::aktion::Ziehgut;
use osynth::app::{App, Start};
use osynth::sitzung::Sitzung;
use osynth::theme;
use osynth_engine::{Engine, Export};
use osynth_modell::drummer::Stil;
use osynth_modell::*;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const STRG: Modifiers = Modifiers { alt: false, ctrl: true, shift: false, mac_cmd: false, command: true };
pub const STRG_UMSCHALT: Modifiers = Modifiers { alt: false, ctrl: true, shift: true, mac_cmd: false, command: true };
pub const SR: u32 = 48000;

/// Sandkasten für Tests, die überall hinklicken oder Projekte wechseln: eigenes HOME (keine
/// Einstellungen, keine „Zuletzt“-Liste, keine Plugins aus Stevens Ordnern), kein Bildschirm und
/// kein D-Bus (ein Dateidialog kann nicht aufgehen), kein Audio-Server (nichts kann klingen).
/// Als Erstes im Test aufrufen.
pub fn sandkasten() {
    static EINMAL: std::sync::Once = std::sync::Once::new();
    EINMAL.call_once(|| {
        let d = tempfile::tempdir().unwrap().keep();
        for u in ["home", "run", "config", "data"] {
            std::fs::create_dir_all(d.join(u)).unwrap();
        }
        // cargo (für das Test-Plugin) behält sein Zuhause, sonst lädt und baut es alles neu
        let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default();
        let cargo = std::env::var_os("CARGO_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".cargo"));
        let rustup = std::env::var_os("RUSTUP_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".rustup"));
        // SAFETY: einmal, bevor der Test etwas startet, das die Umgebung liest
        unsafe {
            std::env::set_var("CARGO_HOME", cargo);
            std::env::set_var("RUSTUP_HOME", rustup);
            std::env::set_var("HOME", d.join("home"));
            std::env::set_var("XDG_CONFIG_HOME", d.join("config"));
            std::env::set_var("XDG_DATA_HOME", d.join("data"));
            std::env::set_var("XDG_RUNTIME_DIR", d.join("run"));
            std::env::set_var("PIPEWIRE_RUNTIME_DIR", d.join("run"));
            std::env::set_var("JACK_NO_START_SERVER", "1");
            for v in ["DBUS_SESSION_BUS_ADDRESS", "WAYLAND_DISPLAY", "DISPLAY", "OSYNTH_EINSTELLUNGEN", "OSYNTH_BIBLIOTHEK"] {
                std::env::remove_var(v);
            }
        }
    });
}

/// Die laufende App. Das Projekt liegt in `wurzel/Projekt`.
pub struct Pr {
    pub h: Harness<'static, App>,
    pub wurzel: PathBuf,
}

/// App starten wie beim Programmstart: Gibt es `wurzel/Projekt` schon, wird es geöffnet.
pub fn starten(wurzel: &Path) -> Pr {
    starten_mit(wurzel, vec2(1920.0, 1080.0))
}

/// Wie [`starten`], mit eigener Fenstergröße in Punkten (DP-2: 2259 × 1271).
pub fn starten_mit(wurzel: &Path, groesse: egui::Vec2) -> Pr {
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: wurzel.join("Projekt"), mitschnitt: wurzel.join("mitschnitt.wav") });
    let h = Harness::builder()
        .with_size(groesse)
        .with_step_dt(1.0 / 60.0)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .build_ui_state(|ui, app: &mut App| app.zeichnen(ui, None), app);
    let mut pr = Pr { h, wurzel: wurzel.to_path_buf() };
    pr.schritte(4);
    pr
}

impl Pr {
    pub fn app(&self) -> &App {
        self.h.state()
    }

    pub fn projekt(&self) -> &Projekt {
        self.h.state().projekt()
    }

    pub fn schritte(&mut self, n: usize) {
        for _ in 0..n {
            self.h.step();
        }
    }

    pub fn warten(&mut self, s: f64) {
        let ende = Instant::now() + Duration::from_secs_f64(s);
        while Instant::now() < ende {
            self.h.step();
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Bilder laufen lassen, bis `f` gilt (höchstens `frist` Sekunden).
    pub fn bis(&mut self, frist: f64, was: &str, mut f: impl FnMut(&App) -> bool) {
        let t = Instant::now();
        loop {
            self.h.step();
            if f(self.h.state()) {
                return;
            }
            assert!(t.elapsed().as_secs_f64() < frist, "{was}: nach {frist} s nicht erreicht");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    pub fn maus(&mut self, p: Pos2, taste: PointerButton, an: bool, mods: Modifiers) {
        self.h.event(Event::PointerMoved(p));
        self.h.event(Event::PointerButton { pos: p, button: taste, pressed: an, modifiers: mods });
        self.h.step();
    }

    pub fn hin(&mut self, p: Pos2) {
        self.h.event(Event::PointerMoved(p));
        self.h.step();
    }

    pub fn klick(&mut self, p: Pos2) {
        self.hin(p);
        self.maus(p, PointerButton::Primary, true, Modifiers::NONE);
        self.maus(p, PointerButton::Primary, false, Modifiers::NONE);
        // länger als die Doppelklick-Frist, damit der nächste Klick kein Doppelklick wird
        self.schritte(24);
    }

    pub fn doppelklick(&mut self, p: Pos2) {
        self.hin(p);
        self.schritte(24);
        for _ in 0..2 {
            self.maus(p, PointerButton::Primary, true, Modifiers::NONE);
            self.maus(p, PointerButton::Primary, false, Modifiers::NONE);
        }
        self.schritte(6);
    }

    pub fn rechtsklick(&mut self, p: Pos2) {
        self.hin(p);
        self.maus(p, PointerButton::Secondary, true, Modifiers::NONE);
        self.maus(p, PointerButton::Secondary, false, Modifiers::NONE);
        self.schritte(12);
    }

    pub fn ziehen(&mut self, von: Pos2, nach: Pos2) {
        self.hin(von);
        self.maus(von, PointerButton::Primary, true, Modifiers::NONE);
        for i in 1..=10 {
            self.hin(von + (nach - von) * (i as f32 / 10.0));
        }
        self.maus(nach, PointerButton::Primary, false, Modifiers::NONE);
        self.schritte(24);
    }

    /// Mausrad an der Stelle `p` (wie egui-winit es meldet: in Zeilen).
    pub fn mausrad(&mut self, p: Pos2, zeilen: f32, mods: Modifiers) {
        self.h.event(Event::ModifiersChanged(mods));
        self.h.event(Event::PointerMoved(p));
        self.h.event(Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, zeilen), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: mods });
        self.h.event(Event::ModifiersChanged(Modifiers::NONE));
        self.schritte(3);
    }

    pub fn taste(&mut self, key: Key, mods: Modifiers) {
        for an in [true, false] {
            self.h.event(Event::Key { key, physical_key: None, pressed: an, repeat: false, modifiers: mods });
            self.h.step();
        }
        self.schritte(3);
    }

    /// Mitte des zuletzt gezeichneten Elements mit dieser Beschriftung.
    pub fn wo(&mut self, name: &str) -> Pos2 {
        self.h.step();
        self.h.query_all_by_label(name).last().map(|n| n.rect().center()).unwrap_or_else(|| panic!("„{name}“ fehlt"))
    }

    pub fn gibt_es(&mut self, name: &str) -> bool {
        self.h.step();
        self.h.query_all_by_label(name).next().is_some()
    }

    pub fn klick_auf(&mut self, name: &str) {
        let p = self.wo(name);
        self.klick(p);
    }

    /// Neue Spur über „+“ über den Spurköpfen.
    pub fn spur(&mut self, art: &str) {
        self.klick_auf("Spur hinzufügen");
        self.klick_auf(art);
        self.schritte(4);
    }

    pub fn in_spur(&self, i: usize, schlag: f64) -> Pos2 {
        let a = self.app().arrangement();
        let r = a.spur_lage(i).expect("Spur sichtbar");
        pos2(a.x_von(schlag), r.center().y)
    }

    /// Etwas aus der Leiste auf `ziel` ziehen und dort ablegen.
    pub fn ablegen(&mut self, gut: Ziehgut, ziel: Pos2) {
        let start = pos2(30.0, 1000.0);
        self.maus(start, PointerButton::Primary, true, Modifiers::NONE);
        egui::DragAndDrop::set_payload(&self.h.ctx, gut);
        for i in 1..=6 {
            self.hin(start + (ziel - start) * (i as f32 / 6.0));
        }
        self.maus(ziel, PointerButton::Primary, false, Modifiers::NONE);
        self.schritte(24);
    }

    /// Strg+S und warten, bis die Version steht (die App holt vorher die Plugin-Zustände).
    pub fn sichern(&mut self) {
        self.taste(Key::S, STRG);
        self.bis(10.0, "Sichern", |a| !a.sitzung().ungespeichert());
    }

    fn befehle(&self) -> Vec<ViewportCommand> {
        self.h.output().viewport_output.get(&ViewportId::ROOT).map(|v| v.commands.clone()).unwrap_or_default()
    }

    /// Strg+Q: sauber beenden. Danach ist die App weg und die Sperre frei.
    pub fn beenden(mut self) -> PathBuf {
        let mut close = false;
        for an in [true, false] {
            self.h.event(Event::Key { key: Key::Q, physical_key: None, pressed: an, repeat: false, modifiers: STRG });
            self.h.step();
            close |= self.befehle().contains(&ViewportCommand::Close);
        }
        let t = Instant::now();
        while !(close && self.app().darf_schliessen()) {
            assert!(t.elapsed() < Duration::from_secs(10), "Strg+Q beendet nicht");
            self.h.step();
            close |= self.befehle().contains(&ViewportCommand::Close);
            std::thread::sleep(Duration::from_millis(10));
        }
        self.wurzel.clone()
    }

    /// Absturz: Die App verschwindet, ohne zu beenden (kein Sichern, keine Plugin-Zustände).
    pub fn absturz(self) -> PathBuf {
        self.wurzel.clone()
    }

    /// Version `nummer` über das Versionsmenü der Kopfzeile wiederherstellen (Klick auf die
    /// Zeile). Voraussetzung: nichts Ungesichertes, sonst liegt die Liste tiefer.
    pub fn version_wiederherstellen(&mut self, nummer: u32) {
        assert!(!self.app().sitzung().ungespeichert(), "erst sichern");
        let versionen = self.app().sitzung().versionen();
        let zeile = versionen.iter().position(|v| v.nummer == nummer).unwrap_or_else(|| panic!("v{nummer} fehlt in {versionen:?}"));
        let aktuell = self.app().sitzung().aktuelle_version().expect("es gibt eine Version").nummer;
        let knopf = {
            self.h.step();
            self.h.query_all_by_label(&format!("v{aktuell}")).next().map(|n| n.rect()).unwrap_or_else(|| panic!("Versionsknopf „v{aktuell}“ fehlt"))
        };
        self.klick(knopf.center());
        // Menü: 6 Punkte Abstand, 6 Rand, Überschrift 22, dann Zeilen zu 44
        let p = pos2(knopf.min.x + 6.0 + 150.0, knopf.max.y + 6.0 + 6.0 + 22.0 + 44.0 * zeile as f32 + 22.0);
        self.klick(p);
        self.bis(10.0, "Version wiederherstellen", |a| a.sitzung().aktuelle_version().is_some_and(|v| v.nummer > aktuell));
    }

    /// Projektmenü der Kopfzeile öffnen (der Projektname links neben „OSYNTH“).
    pub fn projektmenue(&mut self) {
        self.klick(pos2(142.0, theme::KOPF_H / 2.0));
        assert!(self.gibt_es("Öffnen …"), "das Projektmenü ist nicht aufgegangen");
    }

    /// Über „Zuletzt“ im Projektmenü in das Projekt im Ordner `ordner` wechseln.
    pub fn projekt_oeffnen(&mut self, ordner: &Path) {
        let name = ordner.file_name().unwrap().to_string_lossy().to_string();
        let ziel = std::fs::canonicalize(ordner).unwrap();
        self.projektmenue();
        self.klick_auf(&name);
        self.bis(10.0, "Projektwechsel", |a| std::fs::canonicalize(a.sitzung().ordner()).is_ok_and(|o| o == ziel));
        self.wurzel = ordner.parent().unwrap().to_path_buf();
    }

    /// Offline-Export des Projekts, wie es gerade in der App steht (Schläge `von`…`bis`).
    pub fn export(&self, name: &str, von: f64, bis: f64) -> Vec<f32> {
        export(self.app().sitzung(), &self.wurzel.join(name), von, bis)
    }
}

/// Ein zweites Projekt auf der Platte anlegen (eine Audiospur „Andere“, Tempo 87), gesichert, und
/// in „Zuletzt“ eintragen. Vor [`starten`] aufrufen, im Sandkasten.
pub fn anderes_projekt(ordner: &Path) -> Projekt {
    let mut s = Sitzung::neu(ordner, "Anderes").unwrap();
    s.projekt.tempo = 87.0;
    s.projekt.spur_hinzufuegen("Andere", SpurArt::Audio);
    s.speichern(None).unwrap();
    osynth::sitzung::zuletzt_merken(ordner).unwrap();
    s.projekt.clone()
}

pub fn export(s: &Sitzung, ziel: &Path, von: f64, bis: f64) -> Vec<f32> {
    let e = Export { ziel: ziel.to_path_buf(), bereich: Some((von, bis)), abtastrate: SR, bits: 32, ausklang_s: 0.0 };
    Engine::exportieren(&s.projekt, &*s.sample_quelle(), &e, &mut |_| {}).unwrap_or_else(|f| panic!("Export scheitert: {f}"));
    hound::WavReader::open(ziel).unwrap().samples::<f32>().map(|x| x.unwrap()).collect()
}

pub fn spitze(v: &[f32]) -> f32 {
    v.iter().fold(0f32, |m, x| m.max(x.abs()))
}

/// Sinus `hz`, Spitze `amp`, Stereo, 24 Bit.
pub fn wav_sinus(pfad: &Path, hz: f64, amp: f64, sek: f64) {
    let spec = hound::WavSpec { channels: 2, sample_rate: SR, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(pfad, spec).unwrap();
    for i in 0..(sek * SR as f64) as usize {
        let x = (std::f64::consts::TAU * hz * i as f64 / SR as f64).sin() * amp;
        let v = (x * 8_388_607.0) as i32;
        w.write_sample(v).unwrap();
        w.write_sample(v).unwrap();
    }
    w.finalize().unwrap();
}

/// Test-Plugin und Worker bauen (schnell, wenn aktuell); Pfad des Bundles.
pub fn testplugin() -> String {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let ok = std::process::Command::new(cargo).args(["build", "--offline", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"]).current_dir(env!("CARGO_MANIFEST_DIR")).status().expect("cargo").success();
    assert!(ok, "Test-Plugin oder Worker ließ sich nicht bauen");
    let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
    so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
}

pub fn pegel(db: f64) -> f64 {
    Skala::Pegel.normiert(db)
}

/// IDs der Teile des reichen Projekts.
#[derive(Clone, Debug, Default)]
pub struct Reich {
    pub drums: String,
    pub bass: String,
    pub keys: String,
    pub hall: String,
    pub gruppe: String,
    pub komp: String,
    pub eq: String,
    pub muster: String,
    /// IDs der Test-Plugins (leer ohne `mit_plugins`)
    pub pegel: String,
    pub ducker: String,
    pub ton: String,
}

/// Ein Projekt, in dem alles steckt, was seit „Arbeitsfluss“ dazugekommen ist: Drum-Kit aus dem
/// Werk mit Muster-Clip und Drummer-Clip, Audioclip, der dem Tempo folgt, MIDI-Clip mit
/// Pitchbend, Sustain und Modulation, Kompressor und Kanal-EQ mit Sidechain, Busse mit Sends,
/// Automation auf Lautstärke, Pan, Stumm, Send und Geräte-Parametern (Spur, Bus, Master),
/// Tempo-Spur mit Sprung und Rampe, Taktartwechsel, Varispeed. Mit `plugin` (Pfad des
/// Test-Plugins) dazu ein fremdes Instrument, ein fremder Effekt mit Automation und einer mit
/// Sidechain.
///
/// Die Werte sind absichtlich nicht gerundet (OSY-76).
pub fn reich(pr: &mut Pr, plugin: Option<&str>) -> Reich {
    let mut r = Reich::default();
    // Spur mit Werks-Kit über das Menü, Drummer-Clip per Ziehen aus der Leiste
    pr.spur("Drum-Kit Hart");
    assert_eq!(pr.projekt().spuren.len(), 1, "Spur mit Werks-Kit");
    let ziel = pr.in_spur(0, 16.0);
    pr.ablegen(Ziehgut::Stil(Stil::Techno), ziel);
    assert_eq!(pr.projekt().spuren[0].clips.len(), 1, "Drummer-Clip abgelegt");
    // Audiodatei wie nach dem Dateidialog (3,37 s: kein Tempo-Vorschlag, keine Nachfrage)
    let ton = pr.wurzel.join("bass.wav");
    wav_sinus(&ton, 110.0, 0.25, 3.37);
    pr.h.state().importieren(vec![ton]);
    pr.bis(10.0, "Import", |a| a.projekt().spuren.len() == 2);
    pr.spur("MIDI-Spur");
    assert_eq!(pr.projekt().spuren.len(), 3);

    let plugin = plugin.map(str::to_string);
    let r2 = &mut r;
    pr.h.state_mut().einstellen(move |p, auswahl, _| {
        let r = r2;
        auswahl.clips.clear();
        r.hall = p.bus_hinzufuegen("Hall").id.clone();
        p.busse[0].ist_return = true;
        r.gruppe = p.bus_hinzufuegen("Gruppe").id.clone();
        r.drums = p.spuren[0].id.clone();
        r.bass = p.spuren[1].id.clone();
        r.keys = p.spuren[2].id.clone();

        // Drums: zusätzlich ein gewöhnliches Muster über zwei Takte, geht in die Gruppe
        r.muster = p.muster_anlegen("Beat A");
        let kit = p.spuren[0].drumkit.clone().expect("Werks-Kit geladen");
        let m = p.muster_mut(&r.muster).unwrap();
        m.zeilen_aus_kit(&kit);
        m.swing = 0.3725;
        m.laenge = 32;
        let zeilen: Vec<String> = m.zeilen.iter().map(|z| z.id.clone()).collect();
        for (i, z) in zeilen.iter().enumerate().take(4) {
            for nr in (i as u16..32).step_by(4 + i) {
                m.zeile_mut(z).unwrap().setzen(nr, Some(60 + (nr as u8 * 7) % 60));
            }
        }
        let muster = r.muster.clone();
        p.muster_clip_anlegen(0, &muster, 0.0, 12.0).unwrap();
        p.spuren[0].kanal.ausgang = Ausgang::Bus(r.gruppe.clone());
        p.spuren[0].kanal.lautstaerke_db = -3.337;
        if let Some(k) = p.spuren[0].drumkit.as_mut().and_then(|k| k.klaenge.first_mut()) {
            k.lautstaerke_db = -1.2345678901;
            k.pan = 0.123456789;
            k.halbtoene = 1.0;
        }

        // Bass: folgt dem Tempo, Loop, Blenden, Send, Kompressor und EQ mit Sidechain
        let bass = &mut p.spuren[1];
        bass.name = "Bass".into();
        if let ClipInhalt::Audio(a) = &mut bass.clips[0].inhalt {
            a.quell_tempo = Some(100.0);
            a.folgt_tempo = true;
            a.wiederholen = true;
            a.einblenden = 0.1234567;
            a.pegel_db = -1.5;
        }
        bass.clips[0].laenge = 24.0;
        bass.kanal.sends.push(Send { id: "send-hall".into(), ziel: r.hall.clone(), pegel_db: -9.123456789, vor_fader: false, aus: false });
        let k = bass.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        r.komp = k.id.clone();
        k.sidechain = vec![SidechainQuelle { kanal: r.drums.clone(), abgriff: Abgriff::VorFader }];
        let e = k.eigen.as_mut().unwrap();
        assert!(e.setzen(komp_param::SCHWELLE, -32.0) && e.setzen(komp_param::RATIO, 6.0) && e.setzen(komp_param::TYP, 2.0) && e.setzen(komp_param::SC_FILTER, 1.0));
        let q = bass.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        r.eq = q.id.clone();
        q.sidechain = vec![SidechainQuelle { kanal: r.gruppe.clone(), abgriff: Abgriff::NachFader }];
        let e = q.eigen.as_mut().unwrap();
        for (band, hz, gain) in [(0u8, 110.0, -6.0), (1, 1800.0, 4.5), (2, 9000.0, -3.0)] {
            assert!(e.setzen(eq_param::band(band, eq_param::BENUTZT), 1.0), "Band {band}");
            assert!(e.setzen(eq_param::band(band, eq_param::FREQUENZ), hz) && e.setzen(eq_param::band(band, eq_param::GAIN), gain));
        }
        assert!(e.setzen(eq_param::band(0, eq_param::DYNAMIK), -9.0) && e.setzen(eq_param::band(0, eq_param::DYN_QUELLE), 1.0));
        assert!(e.setzen(eq_param::band(2, eq_param::TYP), EqTyp::Tiefpass as u8 as f64) && e.setzen(eq_param::band(2, eq_param::FLANKE), 3.0));
        let au = &mut bass.kanal.automation;
        au.modus = AutomationsModus::Touch;
        au.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, pegel(-2.0)), Punkt { schlag: 4.0, wert: pegel(-12.3456789), form: Kurvenform::Bogen { biegung: 0.4321 } }, Punkt::neu(8.0, pegel(-3.0))];
        au.kurve_oder_neu(&AutomationsZiel::Pan).punkte = vec![Punkt::neu(0.0, 0.2), Punkt { schlag: 6.0, wert: 0.8, form: Kurvenform::Sprung }, Punkt::neu(10.0, 0.5)];
        au.kurve_oder_neu(&AutomationsZiel::Stumm).punkte = vec![Punkt::neu(0.0, 0.0), Punkt::neu(9.0, 0.0), Punkt::neu(9.0, 1.0), Punkt::neu(9.5, 1.0), Punkt::neu(9.5, 0.0)];
        au.kurve_oder_neu(&AutomationsZiel::Send { send: "send-hall".into() }).punkte = vec![Punkt::neu(0.0, pegel(-30.0)), Punkt::neu(12.0, pegel(0.0))];
        au.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: r.komp.clone(), param: komp_param::SCHWELLE }).punkte = vec![Punkt::neu(0.0, 0.81234567891), Punkt::neu(8.0, 0.3)];
        au.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: r.eq.clone(), param: eq_param::band(1, eq_param::FREQUENZ) }).punkte =
            vec![Punkt::neu(0.0, 0.2), Punkt { schlag: 8.0, wert: 0.9, form: Kurvenform::SBogen { biegung: 0.3 } }, Punkt::neu(12.0, 0.4)];

        // Keys: MIDI-Clip mit Noten und Reglern
        let noten: Vec<Note> = (0..24).map(|i| Note { tonhoehe: 48 + (i % 7) as u8 * 2, start: i as f64 * 0.5 + 0.0123456789 * i as f64, laenge: 0.4, anschlag: 70 + i as u8, kanal: 0, stumm: false }).collect();
        let mut clip = MidiClip { noten, ..Default::default() };
        clip.regler_spur_mut(ReglerArt::Pitchbend).punkte = vec![ReglerPunkt { zeit: 0.0, wert: 8192 }, ReglerPunkt { zeit: 2.0, wert: 16383 }, ReglerPunkt { zeit: 4.25, wert: 0 }, ReglerPunkt { zeit: 6.0, wert: 8192 }];
        clip.regler_spur_mut(ReglerArt::SUSTAIN).punkte = vec![ReglerPunkt { zeit: 1.0, wert: 127 }, ReglerPunkt { zeit: 3.0, wert: 0 }];
        clip.regler_spur_mut(ReglerArt::MODULATION).punkte = vec![ReglerPunkt { zeit: 0.0, wert: 0 }, ReglerPunkt { zeit: 8.0, wert: 127 }];
        p.spuren[2].name = "Keys".into();
        p.spuren[2].clip_hinzufuegen("Keys", 0.0, 12.0, ClipInhalt::Midi(clip));

        // Busse und Master
        p.busse[0].kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        p.busse[0].kanal.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(0.0, pegel(-6.0)), Punkt::neu(16.0, pegel(0.0))];
        p.busse[1].kanal.lautstaerke_db = -1.75;
        p.master.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        p.master.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![Punkt::neu(20.0, pegel(0.0)), Punkt { schlag: 24.0, wert: pegel(-20.0), form: Kurvenform::SBogen { biegung: 0.4 } }];

        // Zeit: Tempo-Spur mit Sprung und Rampe, Taktartwechsel, Varispeed, Cycle, Marker
        p.tempo_punkte = vec![TempoPunkt { schlag: 4.0, bpm: 90.5, rampe: false }, TempoPunkt { schlag: 8.0, bpm: 150.0, rampe: true }, TempoPunkt { schlag: 12.0, bpm: 120.0, rampe: false }];
        p.taktart_setzen(3, Taktart { zaehler: 7, nenner: 8 });
        p.taktart_setzen(5, Taktart { zaehler: 3, nenner: 4 });
        p.varispeed = Varispeed { an: true, modus: VarispeedModus::NurGeschwindigkeit, prozent: 6.0, ..Default::default() };
        p.loop_bereich = LoopBereich { an: false, start: 4.0, ende: 12.0 };

        // fremde Plugins: Instrument, Effekt mit Automation, Effekt mit Sidechain
        if let Some(so) = &plugin {
            let t = p.spuren[2].kanal.plugin_hinzufuegen(PluginFormat::Clap, so, "osynth.test.ton", "Ton");
            t.instrument = true;
            r.ton = t.id.clone();
            r.pegel = p.spuren[2].kanal.plugin_hinzufuegen(PluginFormat::Clap, so, "osynth.test.pegel", "Pegel").id.clone();
            let d = p.spuren[2].kanal.plugin_hinzufuegen(PluginFormat::Clap, so, "osynth.test.ducker", "Ducker");
            d.sidechain = vec![SidechainQuelle { kanal: r.drums.clone(), abgriff: Abgriff::VorEffekten }];
            r.ducker = d.id.clone();
            p.spuren[2].kanal.automation.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: r.pegel.clone(), param: 1 }).punkte = vec![Punkt::neu(0.0, 1.0), Punkt::neu(6.0, 0.25), Punkt::neu(12.0, 0.75)];
        }
    });
    pr.schritte(6);
    if !r.ton.is_empty() {
        let ids = [r.ton.clone(), r.pegel.clone(), r.ducker.clone()];
        pr.bis(60.0, "Test-Plugins laufen", |a| ids.iter().all(|id| a.status().plugins.iter().any(|(i, z)| i == id && *z == osynth_engine::PluginZustand::Laeuft)));
    }
    r
}
