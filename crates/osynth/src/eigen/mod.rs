//! Oberfläche der eigenen Geräte von OSYNTH (OSY-29 Kanal-EQ, OSY-58 Kompressor).
//!
//! Drei Orte (Stevens Entscheidung vom 30.11.):
//! * **Großes Fenster**, frei skalierbar, geöffnet per Doppelklick im Insert oder in der
//!   Geräte-Kette ([`oeffnen`], [`fenster_zeigen`]).
//! * **Kurzfassung** unten in der Geräte-Kette ([`kurz`]): EQ-Kurve bzw. Pegelminderung.
//! * **EQ-Vorschau** im Kanalzug des Mixers ([`eq::vorschau`]).
//!
//! Aufteilung: Dieses Modul hält die Fenster, den Fensterkopf und die Verbindung zu
//! Geräte-Kette, Mixer und App. Was im Fenster eines Geräts steht, zeichnet dessen Modul
//! ([`eq`], [`kompressor`]) aus den Einstellungen im Modell; es ändert sie direkt
//! (`Plugin::eigen`), die Engine gleicht sich beim nächsten `Engine::projekt` ab.
//!
//! **Automation:** Jeder Regler eines eigenen Geräts zeigt seinen Wert über [`zeigen`] und
//! meldet Bewegungen über [`bedient`]. Heute reichen beide nur durch; sobald die Automation
//! (OSY-21) auf main ist, hängt hier (und nur hier) die Aufzeichnung und die Anzeige des
//! Kurvenwerts.
use eframe::egui;
use osynth_geraete::Geteilt;

pub mod eq;
pub mod kompressor;

/// Was ein Geräte-Bild neben seinen Einstellungen braucht.
pub struct Umfeld<'a> {
    /// `Plugin::id` der Instanz (für egui-IDs und die Automation)
    pub plugin_id: &'a str,
    /// Anzeige aus der Engine (Pegel, Pegelminderung, Analyzer). `None`, solange die Engine das
    /// Gerät nicht rechnet (z. B. direkt nach dem Einfügen); dann stehen die Anzeigen still.
    pub geteilt: Option<&'a Geteilt>,
    /// Am Gerät ist mindestens eine Sidechain-Quelle gewählt (`Plugin::sidechain`)
    pub sidechain_gewaehlt: bool,
    /// Gerät umgangen (`Plugin::umgangen`): Anzeigen gedimmt zeichnen
    pub umgangen: bool,
}

/// Wert eines Parameters für die Anzeige (normiert 0…1). `modell`: der Wert aus dem Modell.
/// Naht für die Automation (OSY-21): Bei Read liefert sie später den Wert der Kurve.
pub fn zeigen(_ctx: &egui::Context, _plugin_id: &str, _param_id: u32, modell: f64) -> f64 {
    modell
}

/// Ein Regler eines eigenen Geräts wurde in diesem Bild bedient (`resp`), der Wert ging von
/// `gezeigt` auf `neu` (normiert). Naht für die Automation (OSY-21): Touch, Latch und Write
/// zeichnen hier später auf. Das Modell ändert der Aufrufer selbst.
pub fn bedient(_ctx: &egui::Context, _resp: &egui::Response, _plugin_id: &str, _param_id: u32, _gezeigt: f64, _neu: f64) {}
