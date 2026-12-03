//! Vorführvideo von OSYNTH: Das echte Programm läuft ohne Fenster (egui_kittest, gerendert
//! mit wgpu), wird mit simulierter Maus und Tastatur bedient und Bild für Bild gefilmt.
//! Der Ton kommt aus der Engine selbst (Master-Mitschnitt, kein Audio-Gerät, nie hörbar).
//!
//! ```sh
//! cargo build -p osynth-plugin-worker
//! cargo run --release -p osynth --example vorfuehrung -- <ausgabeordner>
//! ```
//! Ergebnis: `<ausgabeordner>/osynth-vorfuehrung.mp4` (1920×1080, 30 Bilder/s, mit Ton).
use eframe::egui::{self, Event, Key, Modifiers, PointerButton, Pos2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
#[allow(unused_imports)]
use egui_kittest::kittest;
use osynth::app::{App, Start};
use osynth::theme;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

const FPS: f64 = 30.0;
const LOGISCH: [f32; 2] = [1920.0, 1080.0];
const PPP: f32 = 1.0;

struct Zustand {
    app: App,
    untertitel: String,
    kapitel: String,
}

struct Film {
    h: Harness<'static, Zustand>,
    t0: Instant,
    geschrieben: u64,
    tx: Option<mpsc::SyncSender<Vec<u8>>>,
    schreiber: Option<std::thread::JoinHandle<()>>,
    zeiger: Pos2,
    groesse: (u32, u32),
}

impl Film {
    /// Ein Bild rechnen und so oft ausgeben, wie Echtzeit vergangen ist (Ton bleibt synchron).
    fn bild(&mut self) {
        self.h.step();
        let img = self.h.render().expect("render");
        let soll = (self.t0.elapsed().as_secs_f64() * FPS).floor() as u64 + 1;
        let bytes = img.into_raw();
        while self.geschrieben < soll {
            self.tx.as_ref().unwrap().send(bytes.clone()).expect("ffmpeg");
            self.geschrieben += 1;
        }
        // nicht schneller als Echtzeit
        let ziel = self.t0 + Duration::from_secs_f64(self.geschrieben as f64 / FPS);
        if let Some(d) = ziel.checked_duration_since(Instant::now()) {
            std::thread::sleep(d);
        }
    }

    fn warten(&mut self, s: f64) {
        let ende = Instant::now() + Duration::from_secs_f64(s);
        while Instant::now() < ende {
            self.bild();
        }
    }

    fn text(&mut self, kapitel: &str, untertitel: &str) {
        let z = self.h.state_mut();
        z.kapitel = kapitel.into();
        z.untertitel = untertitel.into();
    }

    /// Zeiger weich zu `ziel` bewegen.
    fn hin(&mut self, ziel: Pos2, s: f64) {
        let von = self.zeiger;
        let n = ((s * FPS) as usize).max(1);
        for i in 1..=n {
            let t = i as f32 / n as f32;
            let t = t * t * (3.0 - 2.0 * t);
            let p = von + (ziel - von) * t;
            self.h.event(Event::PointerMoved(p));
            self.zeiger = p;
            self.bild();
        }
    }

    fn taste_maus(&mut self, gedrueckt: bool, mods: Modifiers) {
        self.h.event(Event::PointerButton { pos: self.zeiger, button: PointerButton::Primary, pressed: gedrueckt, modifiers: mods });
    }

    fn klick(&mut self, ziel: Pos2) {
        self.hin(ziel, 0.45);
        self.taste_maus(true, Modifiers::NONE);
        self.bild();
        self.taste_maus(false, Modifiers::NONE);
        self.bild();
        self.warten(0.15);
    }

    fn doppelklick(&mut self, ziel: Pos2) {
        self.hin(ziel, 0.45);
        for _ in 0..2 {
            self.taste_maus(true, Modifiers::NONE);
            self.h.step();
            self.taste_maus(false, Modifiers::NONE);
            self.h.step();
        }
        self.bild();
        self.warten(0.2);
    }

    fn ziehen(&mut self, von: Pos2, nach: Pos2, s: f64) {
        self.hin(von, 0.4);
        self.taste_maus(true, Modifiers::NONE);
        self.bild();
        self.hin(nach, s);
        self.taste_maus(false, Modifiers::NONE);
        self.bild();
        self.warten(0.1);
    }

    /// Mitte des Bedienelements mit diesem Namen (genau, sonst als Teil des Namens; bei
    /// mehreren das letzte, z. B. im Popup). Wartet bis zu 8 s, falls es erst erscheint.
    fn wo(&mut self, name: &str) -> Pos2 {
        let ende = Instant::now() + Duration::from_secs(8);
        loop {
            self.h.step();
            let genau = self.h.query_all_by_label(name).map(|n| n.rect().center()).collect::<Vec<_>>();
            if let Some(p) = genau.last() {
                return *p;
            }
            let teil = self.h.query_all_by_label_contains(name).map(|n| n.rect().center()).collect::<Vec<_>>();
            if let Some(p) = teil.last() {
                return *p;
            }
            if Instant::now() > ende {
                let alle: Vec<String> = self.h.query_all_by_label_contains("").filter_map(|n| n.accesskit_node().label()).take(200).collect();
                panic!("Bedienelement „{name}“ nicht gefunden. Vorhanden: {alle:?}");
            }
            self.bild();
        }
    }

    /// Fader eines Kanals (Spurname) per Ziehen auf etwa `ziel` dB bringen.
    fn fader_auf(&mut self, spur: &str, ziel: f64, dauer: f64) {
        let mut px_pro_db = 3.0f64;
        for _ in 0..4 {
            let ist = self.db_von(spur);
            if (ist - ziel).abs() < 0.8 {
                break;
            }
            let p = self.wo(&format!("Fader {spur}"));
            let dy = ((ist - ziel) * px_pro_db).clamp(-250.0, 250.0) as f32;
            self.ziehen(p, p + vec2(0.0, dy), dauer);
            let neu = self.db_von(spur);
            if (neu - ist).abs() > 0.3 {
                px_pro_db = (dy as f64 / (ist - neu)).abs().clamp(0.5, 20.0);
            }
        }
    }

    fn db_von(&self, spur: &str) -> f64 {
        self.app().projekt().spuren.iter().find(|s| s.name == spur).map(|s| s.kanal.lautstaerke_db).unwrap_or(0.0)
    }

    fn klick_auf(&mut self, name: &str) {
        let p = self.wo(name);
        self.klick(p);
    }

    fn taste(&mut self, key: Key, mods: Modifiers) {
        self.h.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers: mods });
        self.bild();
        self.h.event(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers: mods });
        self.bild();
    }

    fn tippen(&mut self, text: &str) {
        for c in text.chars() {
            self.h.event(Event::Text(c.to_string()));
            self.bild();
        }
    }

    fn app(&self) -> &App {
        &self.h.state().app
    }

    fn beenden(mut self) {
        drop(self.tx.take());
        if let Some(s) = self.schreiber.take() {
            let _ = s.join();
        }
        // App und Engine freigeben: Mitschnitt wird abgeschlossen
        drop(self.h);
    }
}

fn ffmpeg_video(ziel: &Path, b: u32, h: u32) -> (mpsc::SyncSender<Vec<u8>>, std::thread::JoinHandle<()>) {
    let mut kind: Child = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba", "-s"])
        .arg(format!("{b}x{h}"))
        .args(["-r", "30", "-i", "-", "-c:v", "libx264", "-preset", "medium", "-crf", "18", "-pix_fmt", "yuv420p"])
        .arg(ziel)
        .stdin(Stdio::piped())
        .spawn()
        .expect("ffmpeg starten");
    let mut stdin = kind.stdin.take().unwrap();
    let (tx, rx) = mpsc::sync_channel::<Vec<u8>>(90);
    let t = std::thread::spawn(move || {
        for bild in rx {
            if stdin.write_all(&bild).is_err() {
                break;
            }
        }
        drop(stdin);
        let _ = kind.wait();
    });
    (tx, t)
}

/// PID des Plugin-Prozesses mit `teil` in der Kommandozeile (Kind dieses Programms).
fn plugin_pid(teil: &str) -> Option<u32> {
    let ich = std::process::id();
    for e in std::fs::read_dir("/proc").ok()?.flatten() {
        let Ok(pid) = e.file_name().to_string_lossy().parse::<u32>() else { continue };
        let cmd = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
        let cmd = String::from_utf8_lossy(&cmd).replace('\0', " ");
        let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
        let eltern = stat.rfind(')').and_then(|i| stat[i + 2..].split_whitespace().nth(1)).and_then(|p| p.parse::<u32>().ok());
        if eltern == Some(ich) && cmd.contains("osynth-plugin-worker") && cmd.contains(teil) {
            return Some(pid);
        }
    }
    None
}

fn main() {
    let aus = PathBuf::from(std::env::args().nth(1).unwrap_or_else(|| "vorfuehrung".into()));
    std::fs::create_dir_all(&aus).unwrap();
    let projekt = aus.join("Projekt");
    let _ = std::fs::remove_dir_all(&projekt);
    let mitschnitt = aus.join("ton.wav");
    let video = aus.join("bild.mp4");
    let material = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../material/drums_120bpm.wav");

    // Zeitnullpunkt = Start der Engine (der Mitschnitt beginnt dort)
    let t0 = Instant::now();
    let app = App::aufbauen(&egui::Context::default(), None, Start::Vorfuehrung { ordner: projekt.clone(), mitschnitt: mitschnitt.clone() });
    let zustand = Zustand { app, untertitel: String::new(), kapitel: String::new() };
    let h = Harness::builder()
        .with_size(vec2(LOGISCH[0], LOGISCH[1]))
        .with_pixels_per_point(PPP)
        .with_step_dt(1.0 / FPS as f32)
        .with_render_cursor(true)
        .with_context_setup(|ctx| theme::einrichten(ctx))
        .wgpu()
        .build_ui_state(
            |ui, z: &mut Zustand| {
                z.app.zeichnen(ui, None);
                untertitel(ui, &z.kapitel, &z.untertitel);
            },
            zustand,
        );
    let groesse = ((LOGISCH[0] * PPP).round() as u32, (LOGISCH[1] * PPP).round() as u32);
    let (tx, schreiber) = ffmpeg_video(&video, groesse.0, groesse.1);
    let mut f = Film { h, t0, geschrieben: 0, tx: Some(tx), schreiber: Some(schreiber), zeiger: pos2(960.0, 540.0), groesse };
    let _ = f.groesse;

    drehbuch(&mut f, &material);
    let st = f.app().status().clone();
    println!("Ausgangsschutz: {:?}, Auslösungen {}", st.schutz, st.schutz_ausloesungen);
    for s in &f.app().projekt().spuren {
        println!("Spur {}: {:.1} dB, {} Geräte, {} Clips", s.name, s.kanal.lautstaerke_db, s.kanal.geraete.len(), s.clips.len());
    }

    f.beenden();
    // Ton anlegen: Mitschnitt mit Kopfhörer-Deckel (−12 dB) auf −16 LUFS anheben
    let ziel = aus.join("osynth-vorfuehrung.mp4");
    let ok = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(&video)
        .arg("-i")
        .arg(&mitschnitt)
        .args(["-map", "0:v", "-map", "1:a", "-c:v", "copy", "-af", "loudnorm=I=-16:TP=-1.5:LRA=11", "-ar", "48000", "-c:a", "aac", "-b:a", "192k", "-shortest", "-movflags", "+faststart"])
        .arg(&ziel)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    println!("{}: {}", if ok { "fertig" } else { "FEHLER beim Zusammenfügen" }, ziel.display());
}

/// Untertitel unten mittig und Kapitel oben links über dem Arrangement (nur im Video).
fn untertitel(ui: &mut egui::Ui, kapitel: &str, text: &str) {
    if text.is_empty() {
        return;
    }
    let ctx = ui.ctx().clone();
    let r = ctx.content_rect();
    let p = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("untertitel")));
    let font = theme::schrift_medium(19.0);
    let g = p.layout(text.to_string(), font, theme::t_hi(), r.width() - 200.0);
    let kg = (!kapitel.is_empty()).then(|| p.layout_no_wrap(kapitel.to_string(), theme::schrift_semibold(13.0), theme::amber()));
    let kh = kg.as_ref().map(|k| k.size().y + 6.0).unwrap_or(0.0);
    let b = g.size().x.max(kg.as_ref().map(|k| k.size().x).unwrap_or(0.0)) + 40.0;
    let h = g.size().y + kh + 26.0;
    let rect = egui::Rect::from_center_size(pos2(r.center().x, r.max.y - 60.0 - h / 2.0), vec2(b, h));
    p.rect_filled(rect, 8.0, egui::Color32::from_rgba_unmultiplied(12, 12, 13, 235));
    p.rect_stroke(rect, 8.0, egui::Stroke::new(1.0, theme::ctl_hi()), egui::StrokeKind::Inside);
    let mut y = rect.min.y + 13.0;
    if let Some(k) = kg {
        p.galley(pos2(rect.center().x - k.size().x / 2.0, y), k, theme::amber());
        y += kh;
    }
    p.galley(pos2(rect.center().x - g.size().x / 2.0, y), g, theme::t_hi());
}

fn drehbuch(f: &mut Film, material: &Path) {
    let strg = Modifiers::COMMAND;
    f.text("OSYNTH · Meilenstein 1", "Neues Projekt, Tempo 100 BPM. Alles hier ist das echte Programm, nur von einem Skript bedient.");
    f.warten(3.5);

    // 1. Audio-Loop
    f.text("1 · Audio-Loop", "Drum-Loop mit 120 BPM importieren (wie aus dem Projektmenü).");
    f.app().importieren(vec![material.to_path_buf()]);
    f.warten(1.5);
    f.text("1 · Audio-Loop", "OSYNTH erkennt 120 BPM im Dateinamen und fragt wie Logic. Nein: Das Projekt bleibt bei 100.");
    f.warten(1.5);
    f.klick_auf("Nein");
    f.warten(0.6);
    // waagerecht zoomen (Strg+→), bis etwa 12 Takte sichtbar sind
    for _ in 0..12 {
        if f.app().arrangement().achse.px_pro_schlag >= 28.0 {
            break;
        }
        f.taste(Key::ArrowRight, strg);
    }
    f.warten(0.6);
    // Loop wiederholen (Strg+R), damit vier Takte gefüllt sind
    if let Some(r) = f.app().arrangement().spur_lage(0) {
        let x = f.app().arrangement().x_von(2.0);
        f.klick(pos2(x, r.center().y));
    }
    f.text("1 · Audio-Loop", "Strg+R wiederholt den Clip.");
    f.taste(Key::R, strg);
    f.warten(1.2);
    f.text("1 · Audio-Loop", "Leertaste: Der Loop folgt dem Projekttempo (Stretch-Modus „Rhythmisch“, Signalsmith).");
    f.taste(Key::Space, Modifiers::NONE);
    f.warten(5.0);
    f.taste(Key::Space, Modifiers::NONE);
    f.taste(Key::Enter, Modifiers::NONE);

    // 2. MIDI-Spur mit Serum 2
    f.text("2 · Serum 2", "Neue MIDI-Spur …");
    f.klick_auf("Spur hinzufügen");
    f.warten(0.4);
    f.klick_auf("MIDI-Spur");
    f.warten(0.6);
    f.text("2 · Serum 2", "… und im Reiter „Geräte“ Serum 2 aus der Plugin-Suche einfügen.");
    f.klick_auf("Geräte");
    f.warten(0.5);
    f.klick_auf("Gerät hinzufügen");
    f.warten(0.6);
    f.tippen("Serum 2");
    f.warten(0.8);
    f.taste(Key::Enter, Modifiers::NONE); // erster Treffer
    f.text("2 · Serum 2", "Serum 2 (VST3) startet in einem eigenen Prozess. Stürzt es ab, läuft der Rest weiter.");
    f.warten(2.5);

    // 3. Clip zeichnen und Noten setzen
    f.text("3 · Pianoroll", "Mit dem Stift einen MIDI-Clip über zwei Takte zeichnen.");
    f.klick_auf("Linksklick-Werkzeug");
    f.klick_auf("Stift");
    if let Some(r) = f.app().arrangement().spur_lage(1) {
        let (a, b) = (f.app().arrangement().x_von(0.1), f.app().arrangement().x_von(7.9));
        f.ziehen(pos2(a, r.center().y), pos2(b, r.center().y), 0.8);
    }
    f.klick_auf("Linksklick-Werkzeug");
    f.klick_auf("Zeiger");
    f.text("3 · Pianoroll", "Doppelklick öffnet den Clip unten im Reiter „Editor“.");
    if let Some(r) = f.app().arrangement().spur_lage(1) {
        let x = f.app().arrangement().x_von(3.0);
        f.doppelklick(pos2(x, r.center().y));
    }
    f.warten(0.8);
    f.text("3 · Pianoroll", "Noten mit dem Stift ziehen: A-Moll, dann F-Dur.");
    f.klick_auf("Stift: Noten zeichnen");
    let akkorde: [(f64, f64, &[u8]); 2] = [(0.0, 4.0, &[57, 60, 64]), (4.0, 8.0, &[53, 57, 60])];
    for (a, e, toene) in akkorde {
        for &t in toene {
            let (p0, p1) = (f.app().pianoroll().punkt(t, a + 0.02), f.app().pianoroll().punkt(t, e - 0.1));
            f.ziehen(p0, p1, 0.45);
        }
    }
    f.klick_auf("Zeiger: auswählen, verschieben, Länge am rechten Rand, Alt kopiert, Doppelklick legt Note an");
    f.warten(0.5);
    // MIDI-Clip wiederholen
    if let Some(r) = f.app().arrangement().spur_lage(1) {
        let x = f.app().arrangement().x_von(2.0);
        f.klick(pos2(x, r.center().y));
    }
    f.taste(Key::R, strg);
    let drums = f.app().projekt().spuren[0].name.clone();
    let midi = f.app().projekt().spuren[1].name.clone();
    f.text("4 · Mixer", "X öffnet den Mixer. Erst die Pegel einstellen: Serum auf etwa −12 dB, Drums auf −4 dB.");
    f.taste(Key::X, Modifiers::NONE);
    f.warten(1.0);
    f.fader_auf(&midi, -12.0, 0.7);
    f.fader_auf(&drums, -4.0, 0.6);
    f.warten(0.6);
    f.taste(Key::C, Modifiers::NONE); // Cycle an (Takt 1–5)
    f.text("4 · Mixer", "Abspielen mit Cycle: Drums aus dem Loop, Akkorde aus Serum 2. Pegel und Lautheit laufen live mit.");
    f.taste(Key::Space, Modifiers::NONE);
    f.warten(8.0);
    f.text("4 · Mixer", "Fader ziehen, während es spielt: Drums runter und wieder hoch.");
    f.fader_auf(&drums, -30.0, 1.4);
    f.warten(1.5);
    f.fader_auf(&drums, -4.0, 1.2);
    f.warten(1.5);

    // 5. Absturz
    f.text("5 · Plugin-Absturz", "Jetzt wird der Serum-Prozess hart beendet (kill -9) – mitten im Abspielen.");
    f.warten(2.0);
    if let Some(pid) = plugin_pid("Serum2") {
        unsafe { libc_kill(pid as i32) };
    }
    f.text("5 · Plugin-Absturz", "Die Drums laufen weiter. OSYNTH startet Serum mit seinem Zustand neu (etwa 0,15 s).");
    f.warten(6.0);
    f.taste(Key::Space, Modifiers::NONE);

    // 6. Versionen
    f.text("6 · Versionen", "Das Versionsmenü zeigt in Klartext, was sich geändert hat …");
    f.klick_auf("Neu");
    f.warten(2.5);
    f.tippen("Erster Entwurf");
    f.warten(0.4);
    f.klick_auf("Sichern");
    f.text("6 · Versionen", "… und legt Version 1 „Erster Entwurf“ an. Jede Version lässt sich wiederherstellen.");
    f.warten(2.5);

    // 7. Export
    f.text("7 · Export", "Strg+B: als WAV exportieren.");
    f.taste(Key::B, strg);
    f.warten(1.5);
    f.klick_auf("Exportieren");
    f.warten(4.0);
    f.text("OSYNTH · Meilenstein 1", "Ende der Vorführung. Ton: direkt aus der OSYNTH-Engine mitgeschnitten.");
    f.warten(3.0);
}

unsafe fn libc_kill(pid: i32) {
    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    unsafe { kill(pid, 9) };
}
