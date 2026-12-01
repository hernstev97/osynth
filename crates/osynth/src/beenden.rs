//! Beenden absichern (OSY-18, Paket E): Beim Beenden mit ungesicherten Änderungen legt OSYNTH
//! still eine Version „Automatisch beim Beenden“ an, kein Dialog (wie Stevens Entscheidung 15
//! beim Projektwechsel). Vorher holt es die Plugin-Zustände wie bei Strg+S.
//!
//! Läuft beim Beenden die Wiedergabe oder eine Aufnahme, stoppt OSYNTH zuerst wie mit der
//! Leertaste und wartet, bis die Aufnahme im Projekt ist (OSY-77, höchstens [`STOP_FRIST`]).
//!
//! Wege zum Beenden, die alle dasselbe tun (`App::beenden_anstossen` in `app.rs`):
//! * Fenster schließen (Close-Request von eframe/egui: wird mit `CancelClose` aufgehalten,
//!   bis gesichert ist, dann schließt OSYNTH selbst),
//! * Strg+Q,
//! * Signale SIGTERM, SIGINT und SIGHUP (Abmelden, Strg+C im Terminal, Terminal zu): ein
//!   eigener Thread nimmt sie an ([`signale_abfangen`]) und weckt die Oberfläche. Ein zweites
//!   Signal beendet sofort; dann bleibt der letzte automatische Stand (höchstens 30 s alt)
//!   beim nächsten Start wiederherstellbar.
//! * Als letztes Netz sichert `eframe::App::on_exit` noch einmal ohne Plugin-Zustände, falls
//!   eframe das Fenster auf einem anderen Weg schließt.
use eframe::egui;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

/// Name der Version, die beim Beenden mit ungesicherten Änderungen entsteht.
pub const VERSION_NAME: &str = "Automatisch beim Beenden";

/// So lange wartet das Beenden höchstens auf die Plugin-Zustände (wie Strg+S).
pub const PLUGIN_FRIST: std::time::Duration = std::time::Duration::from_secs(2);

/// So lange wartet das Beenden (und der Projektwechsel) höchstens darauf, dass Wiedergabe und
/// Aufnahme nach dem Stop stehen und die Aufnahme im Projekt ist (OSY-77).
pub const STOP_FRIST: std::time::Duration = std::time::Duration::from_secs(3);

static ANGEFORDERT: AtomicBool = AtomicBool::new(false);
static KONTEXT: OnceLock<egui::Context> = OnceLock::new();

/// Oberfläche, die bei einem Signal geweckt wird (einmal beim Start setzen).
pub fn kontext_setzen(ctx: &egui::Context) {
    let _ = KONTEXT.set(ctx.clone());
}

/// Beenden von außen anfordern (Signal-Thread, Tests). Die Oberfläche holt es mit
/// [`abholen`] im nächsten Bild ab.
pub fn anfordern() {
    ANGEFORDERT.store(true, Ordering::SeqCst);
    if let Some(c) = KONTEXT.get() {
        c.request_repaint();
    }
}

/// `true` genau einmal nach [`anfordern`].
pub fn abholen() -> bool {
    ANGEFORDERT.swap(false, Ordering::SeqCst)
}

/// SIGTERM, SIGINT und SIGHUP abfangen. Das erste Signal fordert das Beenden mit Sichern an,
/// jedes weitere beendet sofort (Exit 128 + Signal). Die Signale kommen über eine Pipe in
/// einem eigenen Thread an (signal-hook), der Signal-Handler selbst tut nichts außer schreiben.
pub fn signale_abfangen() -> Result<(), String> {
    use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
    let mut signale = signal_hook::iterator::Signals::new([SIGTERM, SIGINT, SIGHUP]).map_err(|e| e.to_string())?;
    std::thread::Builder::new()
        .name("osynth-signale".into())
        .spawn(move || {
            let mut schon = false;
            for s in signale.forever() {
                if schon {
                    eprintln!("osynth: zweites Signal ({s}), beende sofort. Der letzte automatische Stand bleibt wiederherstellbar.");
                    std::process::exit(128 + s);
                }
                schon = true;
                eprintln!("osynth: Signal {s}, sichere und beende …");
                anfordern();
            }
        })
        .map(|_| ())
        .map_err(|e| e.to_string())
}
