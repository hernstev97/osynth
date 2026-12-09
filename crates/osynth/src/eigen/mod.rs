//! Oberfläche der eigenen Geräte von OSYNTH (OSY-29 Kanal-EQ, OSY-58 Kompressor, OSY-30
//! Kanal-Werkzeug, OSY-60 Limiter, OSY-61 Multiband-Dynamik, OSY-99 Sampler, OSY-108 Clipper,
//! OSY-109 Transient-Shaper, OSY-110 Dreiband-Kompressor).
//!
//! Drei Orte (Stevens Entscheidung vom 30.11.):
//! * **Großes Fenster**, frei skalierbar, geöffnet per Klick auf den Insert im Mixer (Stevens
//!   Antwort vom 1.12., [`INSERT_EINFACHKLICK_OEFFNET`]) oder per Doppelklick in der
//!   Geräte-Kette ([`oeffnen`], [`fenster_zeigen`]).
//! * **Kurzfassung** unten in der Geräte-Kette ([`kurz`]): EQ-Kurve bzw. Pegelminderung.
//! * **EQ-Vorschau** im Kanalzug des Mixers ([`eq_feld`], [`eq::vorschau`]).
//!
//! Kanal-EQ, Limiter und Multiband-Dynamik zeichnen ihr großes Fenster im Aussehen ihrer
//! Vorbilder samt eigener Kopfzone ([`eq::fenster`], [`limiter::fenster`],
//! [`multiband::fenster`], Bausteine in [`vorbild`]); die
//! anderen Geräte bekommen den gemeinsamen Fensterkopf. Aus dem Fenster heraus lassen sich Dinge anstoßen, die über das Gerät
//! hinausgehen ([`Auftrag`]): zu einer anderen Instanz wechseln, eine andere Instanz umgehen,
//! eine Aktion des Hauptfensters auslösen.
//!
//! Aufteilung: Dieses Modul hält die Fenster, den Fensterkopf und die Verbindung zu
//! Geräte-Kette, Mixer und App. Was im Fenster eines Geräts steht, zeichnet dessen Modul
//! ([`eq`], [`kompressor`]) aus den Einstellungen im Modell; es ändert sie direkt
//! (`Plugin::eigen`), die Engine gleicht sich beim nächsten `Engine::projekt` ab.
//!
//! **Fenster:** Jedes Gerät bekommt ein echtes eigenes Fenster (egui-Viewport, sofort
//! gezeichnet: `Context::show_viewport_immediate`). Wo es keine Viewports gibt (egui_kittest,
//! Bilder), liegt derselbe Inhalt als eingebettetes Fenster über der Oberfläche. Welche Fenster
//! offen sind, steht im egui-Speicher, nicht im Projekt.
//!
//! **Tastatur:** Im Geräte-Fenster gehören Entf, Rücktaste und Esc dem Gerät (Band löschen,
//! Fenster schließen). Leertaste, Strg+Z, Strg+Umschalt+Z und Strg+S reicht ein echtes Fenster
//! an das Hauptfenster weiter ([`WEITERGEREICHT_AKTIONEN`]), damit Abspielen, Rückgängig und Sichern
//! auch dort gehen.
//!
//! **Automation:** Jeder Regler eines eigenen Geräts zeigt seinen Wert über [`zeigen`] und
//! meldet Bewegungen über [`bedient`]. Heute reichen beide nur durch; sobald die Automation
//! (OSY-21) auf main ist, hängt hier (und nur hier) die Aufzeichnung und die Anzeige des
//! Kurvenwerts.
use crate::geraete;
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Rect, Sense, Ui, pos2, vec2};
use osynth_engine::{Engine, SidechainWahl, Status};
use osynth_geraete::Geteilt;
use osynth_modell::{EIGEN_HERSTELLER, EigenArt, EigenGeraet, EqEinstellung, Kanal, Plugin, PluginFormat, Projekt};
use osynth_plugin_host::PluginInfo;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

// OSY-111: OSYNTH Analyse (Modulares Metering- & Visualisierungs-Plugin)
pub mod analyse;
// OSY-110: Dreiband-Kompressor auf- und abwärts
pub mod aufab;
pub mod bedien;
// OSY-139: Modulations-FX (Chorus, Flanger & Phaser)
pub mod chorus;
// OSY-108: Clipper
pub mod clipper;
// OSY-125: Flaggschiff-Delay (Echo)
pub mod delay;
mod ebene;
pub mod eq;
// OSY-139: OSYNTH Flanger
pub mod flanger;
pub mod kompressor;
pub mod kurve;
// OSY-112: L-Faux (Kurvenformer, Trance-Gate, Filter & Pan)
pub mod lfo;
pub mod limiter;
// Limiter (OSY-60) und Multiband-Dynamik (OSY-61) im Aussehen ihrer Vorbilder
pub mod modular;
pub mod multiband;
// OSY-139: OSYNTH Phaser
pub mod phaser;
// OSY-231: OSYNTH Opto-2A (1:1 Vintage-Silber Röhren-Opto-Leveler)
pub mod opto2a;
// OSY-232: OSYNTH Passiv-EQ 1A (1:1 Stahlblau Passiver Programm-EQ)
pub mod passiv_eq1a;
// plastische Bausteine im Rack-Stil (Kompressor)
pub mod rack;
// OSY-124: Flaggschiff-Reverb (Raumhall)
pub mod reverb;
// Bausteine im Aussehen der Vorbilder (Kanal-EQ, Limiter, Multiband-Dynamik)
pub mod vorbild;
pub mod sampler;
// gemeinsame Bausteine von Clipper, Transient-Shaper und Dreiband-Kompressor
pub mod klein;
// OSY-109: Transient-Shaper
pub mod transient;
pub mod werkzeug;

/// Ein Kanal-EQ des Projekts, wie ihn die Instanzliste und die Kollisionsanzeige eines anderen
/// Kanal-EQ sehen.
#[derive(Clone)]
pub struct Instanz {
    /// `Plugin::id`
    pub plugin_id: String,
    /// Name der Spur bzw. des Busses, auf dem er sitzt
    pub kanal_name: String,
    /// Farbe der Spur
    pub farbe: Color32,
    pub umgangen: bool,
    pub einstellung: EqEinstellung,
    /// Anzeige aus der Engine (für das Spektrum dieser Instanz in einer anderen)
    pub geteilt: Option<Arc<Geteilt>>,
}

/// Was ein Geräte-Fenster über sein Gerät hinaus anstößt. [`fenster_zeigen`] führt es nach dem
/// Zeichnen aus.
#[derive(Clone, Debug, PartialEq)]
pub enum Auftrag {
    /// Das Fenster von `von` zeigt ab jetzt das Gerät `nach` (beides `Plugin::id`).
    Wechseln { von: String, nach: String },
    /// Gerät umgehen bzw. wieder einschalten
    Umgehen(String),
    /// Aktion des Hauptfensters auslösen (Rückgängig, Wiederholen), wie ihr Tastenkürzel
    Aktion(crate::tasten::Taste),
    /// Fenster dieses Geräts auf Vollbild und zurück (nur echte Fenster)
    Vollbild(String),
}

/// Auftrag vormerken ([`Auftrag`]).
pub fn auftrag(ctx: &egui::Context, a: Auftrag) {
    offen(ctx, |o| o.auftraege.push(a));
}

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
/// Mit Automation (OSY-21) im Modus Read und einer Kurve für diesen Parameter ist es der Wert
/// der Kurve an der Abspielposition, der Regler bewegt sich also mit.
pub fn zeigen(ctx: &egui::Context, plugin_id: &str, param_id: u32, modell: f64) -> f64 {
    crate::automation::regler::zeigen_parameter(ctx, plugin_id, param_id, modell)
}

/// Ein Regler eines eigenen Geräts wurde in diesem Bild bedient (`resp`), der Wert ging von
/// `gezeigt` auf `neu` (normiert). Meldet es der Automation (OSY-21): Touch, Latch und Write
/// zeichnen die Bewegung auf, und solange der Regler gehalten wird, wirkt die Kurve nicht
/// gegen die Hand. Das Modell ändert der Aufrufer selbst.
pub fn bedient(ctx: &egui::Context, resp: &egui::Response, plugin_id: &str, param_id: u32, gezeigt: f64, neu: f64) {
    crate::automation::regler::parameter_bedient(ctx, resp, plugin_id, param_id, gezeigt, neu);
}

// ---------------------------------------------------------------------------
// Bedienentscheidungen an einer Stelle (Fragen an Steven im Bericht)
// ---------------------------------------------------------------------------

/// Öffnet schon ein einfacher Klick auf den Insert eines eigenen Geräts das Fenster (wie bei
/// fremden Plugins)? Steven am 1.12.: ja (vorher: erst der Doppelklick). Der Umgehen-Knopf
/// links im Insert und der Rechtsklick öffnen nichts. Mit `false` öffnet erst der Doppelklick.
/// Gilt für die Insert-Plätze im Kanalzug des Mixers; Gerätekopf in der Kette und EQ-Vorschau
/// öffnen weiter per Doppelklick.
pub const INSERT_EINFACHKLICK_OEFFNET: bool = true;
/// Das EQ-Feld im Kanalzug des Mixers steht immer da (leer: „EQ“, Klick fügt ein), wie in
/// Logic. Mit `false` erscheint es nur auf Kanälen mit Kanal-EQ.
pub const EQ_FELD_IMMER: bool = true;
/// Aktionen, deren Tastenkürzel (inkl. eigener Belegung aus den Einstellungen, L4) ein
/// echtes Geräte-Fenster an das Hauptfenster weiterreicht.
pub const WEITERGEREICHT_AKTIONEN: [crate::tasten::Taste; 4] = [
    crate::tasten::Taste::PlayStop,
    crate::tasten::Taste::Rueckgaengig,
    crate::tasten::Taste::Wiederholen,
    crate::tasten::Taste::Sichern,
];

/// Höhe des Fensterkopfs
pub const KOPF_H: f32 = 44.0;
/// `app_id` der Geräte-Fenster unter Wayland (für die Fensterregel, siehe `ebene.rs`)
pub const FENSTER_APP_ID: &str = "osynth-geraet";

// ---------------------------------------------------------------------------
// Einfügen: eigene Geräte in Plugin-Menü und Leiste
// ---------------------------------------------------------------------------

/// Die eigenen Geräte als Einträge der Plugin-Listen (Gruppe „OSYNTH“). Es gibt sie immer,
/// auch ohne Plugin-Suche auf der Platte.
pub fn plugin_infos() -> Vec<PluginInfo> {
    EigenArt::ALLE
        .iter()
        .map(|a| PluginInfo {
            name: a.name().to_string(),
            hersteller: EIGEN_HERSTELLER.to_string(),
            format: PluginFormat::Eigen,
            pfad: String::new(),
            plugin_id: a.kennung().to_string(),
            instrument: a.ist_instrument(),
            yabridge: false,
        })
        .collect()
}

/// Zeile eines eigenen Geräts im Plugin-Suchmenü: einheitlich mit [`malen::menue_eintrag`].
pub fn menue_zeile(ui: &mut Ui, name: &str) -> egui::Response {
    malen::menue_eintrag(ui, name, "", true)
}

/// Ein gerade angelegtes Gerät vervollständigen: Hat es das Format `Eigen`, aber noch keine
/// Einstellungen, bekommt es die Werkseinstellungen seiner Art.
pub fn einrichten(p: &mut Plugin) {
    if p.format == PluginFormat::Eigen
        && let Some(art) = EigenArt::aus_kennung(&p.plugin_id)
    {
        if p.eigen.is_none() {
            p.eigen = Some(art.standard());
            p.hersteller = EIGEN_HERSTELLER.to_string();
            p.instrument = art.ist_instrument();
        }
        // Rückwärtskompatibilität (OSY-112): ältere Projekte/Presets mit „LFO-Tool“
        // bekommen im Rack, Mixer, Inspektor und Fensterkopf direkt den neuen Namen „L-Faux“.
        if art == EigenArt::LfoTool {
            if p.plugin_id != art.kennung() {
                p.plugin_id = art.kennung().to_string();
            }
            if p.name == "LFO-Tool" {
                p.name = art.name().to_string();
            }
        }
    }
}

/// Alle Geräte des Projekts vervollständigen ([`einrichten`]). Die App ruft das am Ende jedes
/// Bildes vor dem Abgleich mit der Engine auf: So ist es gleich, auf welchem Weg ein eigenes
/// Gerät in eine Kette kam (Menü, Leiste, Ziehen auf eine Spur, neue Spur).
pub fn pflegen(projekt: &mut Projekt) {
    for s in &mut projekt.spuren {
        for p in &mut s.kanal.geraete {
            einrichten(p);
        }
        if let Some(kit) = &mut s.drumkit {
            for kl in &mut kit.klaenge {
                for p in &mut kl.kanal.geraete {
                    einrichten(p);
                }
            }
        }
        for na in &mut s.neben_ausgaenge {
            for p in &mut na.kanal.geraete {
                einrichten(p);
            }
        }
    }
    for b in &mut projekt.busse {
        for p in &mut b.kanal.geraete {
            einrichten(p);
        }
    }
    for p in &mut projekt.master.geraete {
        einrichten(p);
    }
}

// ---------------------------------------------------------------------------
// Offene Fenster
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct Fenster {
    plugin_id: String,
    /// bleibt gleich, auch wenn das Fenster auf eine andere Instanz wechselt (egui-ID, Viewport)
    schluessel: u64,
    vollbild: bool,
    /// Instanz, deren Spektrum dieses Fenster als externes zeigt: Ihr Analyzer läuft so lange mit
    fremd: Option<Arc<Geteilt>>,
    /// Größe beim Öffnen (der Viewport bekommt sie nur einmal)
    start: egui::Vec2,
    /// zuletzt benutzte Anzeige: beim Schließen wird ihr Analyzer abgeschaltet
    geteilt: Option<Arc<Geteilt>>,
    /// eingebettet: zuletzt wurde in dieses Fenster geklickt
    aktiv: bool,
    nach_vorn: bool,
}

#[derive(Clone, Default)]
struct Offen {
    fenster: Vec<Fenster>,
    /// gemerkte Größe je Geräteart (für die Sitzung)
    groessen: HashMap<EigenArt, egui::Vec2>,
    /// in einem Geräte-Fenster wird gerade gezogen oder getippt (für den Undo-Verlauf)
    haelt: bool,
    /// in einem echten Geräte-Fenster gab es in diesem Bild eine Eingabe (für die Projektzeit)
    eingabe: bool,
    /// dieses Fenster hat in diesem Bild die Tastatur
    tastatur: Option<String>,
    /// Test-Naht: Anzeige je Gerät vorgeben ([`anzeige_vorgeben`])
    vorgabe: HashMap<String, Arc<Geteilt>>,
    ebene_eingerichtet: bool,
    auftraege: Vec<Auftrag>,
    zaehler: u64,
    verlauf: Option<(bool, bool)>,
}

fn offen_id() -> Id {
    Id::unique("osynth-eigen-fenster")
}

fn offen<R>(ctx: &egui::Context, f: impl FnOnce(&mut Offen) -> R) -> R {
    ctx.data_mut(|d| f(d.get_temp_mut_or_default::<Offen>(offen_id())))
}

fn grundgroesse(art: EigenArt) -> egui::Vec2 {
    let g = match art {
        // der Kanal-EQ zeichnet seine Kopfzone selbst
        EigenArt::KanalEq => return eq::GRUNDGROESSE,
        EigenArt::Kompressor => kompressor::GRUNDGROESSE,
        EigenArt::Werkzeug => werkzeug::GRUNDGROESSE,
        // Limiter und Multiband-Dynamik zeichnen ihre Kopfleiste selbst
        EigenArt::Limiter => return limiter::GRUNDGROESSE,
        EigenArt::Multiband => return multiband::GRUNDGROESSE,
        EigenArt::Sampler => sampler::GRUNDGROESSE,
        EigenArt::Clipper => clipper::GRUNDGROESSE,
        EigenArt::Transient => transient::GRUNDGROESSE,
        EigenArt::AufAb => aufab::GRUNDGROESSE,
        EigenArt::LfoTool => lfo::GRUNDGROESSE,
        EigenArt::Reverb => reverb::GRUNDGROESSE,
        EigenArt::Delay => delay::GRUNDGROESSE,
        EigenArt::Chorus => chorus::GRUNDGROESSE,
        EigenArt::Flanger => flanger::GRUNDGROESSE,
        EigenArt::Phaser => phaser::GRUNDGROESSE,
        EigenArt::Analyse => analyse::GRUNDGROESSE,
        EigenArt::Modular => modular::GRUNDGROESSE,
        EigenArt::Opto2a => opto2a::GRUNDGROESSE,
        EigenArt::PassivEq1a => passiv_eq1a::GRUNDGROESSE,
    };
    g + vec2(0.0, KOPF_H)
}

fn mindestgroesse(art: EigenArt) -> egui::Vec2 {
    match art {
        EigenArt::KanalEq => eq::MINDESTGROESSE,
        EigenArt::Kompressor => kompressor::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Werkzeug => werkzeug::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Limiter => limiter::MINDESTGROESSE,
        EigenArt::Multiband => multiband::MINDESTGROESSE,
        EigenArt::Sampler => sampler::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Clipper => clipper::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Transient => transient::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::AufAb => aufab::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::LfoTool => lfo::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Reverb => reverb::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Delay => delay::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Chorus => chorus::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Flanger => flanger::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Phaser => phaser::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Analyse => analyse::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Modular => modular::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::Opto2a => opto2a::MINDESTGROESSE + vec2(0.0, KOPF_H),
        EigenArt::PassivEq1a => passiv_eq1a::MINDESTGROESSE + vec2(0.0, KOPF_H),
    }
}

/// Großes Fenster eines eigenen Geräts öffnen (`Plugin::id`). Ist es schon offen, kommt es
/// nach vorn. Es erscheint im nächsten Bild; gibt es das Gerät nicht, geschieht nichts.
pub fn oeffnen(ctx: &egui::Context, plugin_id: &str) {
    offen(ctx, |o| match o.fenster.iter_mut().find(|f| f.plugin_id == plugin_id) {
        Some(f) => f.nach_vorn = true,
        None => {
            for f in o.fenster.iter_mut() {
                f.aktiv = false;
            }
            o.zaehler += 1;
            let schluessel = o.zaehler;
            o.fenster.push(Fenster { plugin_id: plugin_id.to_string(), schluessel, vollbild: false, fremd: None, start: egui::Vec2::ZERO, geteilt: None, aktiv: true, nach_vorn: true });
        }
    });
    ctx.request_repaint();
}

pub fn ist_offen(ctx: &egui::Context, plugin_id: &str) -> bool {
    offen(ctx, |o| o.fenster.iter().any(|f| f.plugin_id == plugin_id))
}

pub fn schliessen(ctx: &egui::Context, plugin_id: &str) {
    offen(ctx, |o| {
        if let Some(i) = o.fenster.iter().position(|f| f.plugin_id == plugin_id) {
            abmelden(&o.fenster.remove(i));
        }
    });
}

fn abmelden(f: &Fenster) {
    for g in [&f.geteilt, &f.fremd].into_iter().flatten() {
        g.anzeige.analyzer_an.store(false, Ordering::Relaxed);
    }
    // was das Fenster abhören ließ, endet mit ihm
    if let Some(g) = &f.geteilt {
        g.abhoeren.store(0, Ordering::Relaxed);
    }
}

/// Stand des Rückgängig-Verlaufs im Hauptfenster: (es gibt etwas zurückzunehmen, es gibt etwas
/// zu wiederholen). Die App meldet ihn je Bild, damit die Knöpfe in den Geräte-Fenstern grau
/// werden, wenn nichts da ist.
pub fn verlauf_melden(ctx: &egui::Context, zurueck: bool, vor: bool) {
    offen(ctx, |o| o.verlauf = Some((zurueck, vor)));
}

/// Was [`verlauf_melden`] zuletzt gemeldet hat; ohne Meldung (Bilder, Fenster allein) gilt beides.
pub fn verlauf_stand(ctx: &egui::Context) -> (bool, bool) {
    offen(ctx, |o| o.verlauf).unwrap_or((true, true))
}

/// Wird in einem Geräte-Fenster gerade gezogen oder getippt? Die App hält damit den
/// Undo-Verlauf an, bis die Geste fertig ist (ein Ziehen = ein Schritt), auch wenn das Fenster
/// ein eigener Viewport mit eigener Maus ist.
pub fn haelt(ctx: &egui::Context) -> bool {
    offen(ctx, |o| o.haelt)
}

/// Gab es in diesem Bild in einem echten Geräte-Fenster (eigener Viewport) eine Eingabe? Maus,
/// Mausrad und Tasten dort sieht das Hauptfenster nicht; die Projektzeit (OSY-107) zählt sie mit.
pub fn eingabe(ctx: &egui::Context) -> bool {
    offen(ctx, |o| o.eingabe)
}

/// Hat das Fenster dieses Geräts in diesem Bild die Tastatur (Entf löscht dann dort)?
pub fn tastatur_hier(ctx: &egui::Context, plugin_id: &str) -> bool {
    offen(ctx, |o| o.tastatur.as_deref() == Some(plugin_id))
}

/// **Test-Naht** (Bilder, Bedientests): Anzeige-Daten eines Geräts vorgeben, statt sie von der
/// Engine zu holen. So lassen sich Analyzer und Pegel mit erzeugtem Material zeigen, ohne dass
/// Ton läuft. Im Programm ruft das niemand auf.
pub fn anzeige_vorgeben(ctx: &egui::Context, plugin_id: &str, geteilt: Arc<Geteilt>) {
    offen(ctx, |o| {
        o.vorgabe.insert(plugin_id.to_string(), geteilt);
    });
}

fn anzeige(ctx: &egui::Context, engine: Option<&Engine>, plugin_id: &str) -> Option<Arc<Geteilt>> {
    offen(ctx, |o| o.vorgabe.get(plugin_id).cloned()).or_else(|| engine.and_then(|e| e.geraet(plugin_id)))
}

/// Name des Kanals, auf dem das Gerät sitzt, und das Gerät selbst.
fn finden<'a>(projekt: &'a mut Projekt, plugin_id: &str) -> Option<(String, &'a mut Plugin)> {
    finden_mit_farbe(projekt, plugin_id).map(|(name, _, p)| (name, p))
}

/// Farbe des Masters in den Listen der Geräte-Fenster (er hat keine Spurfarbe)
fn master_farbe() -> Color32 {
    theme::t_2()
}

/// Wie [`finden`], dazu die Farbe der Spur.
fn finden_mit_farbe<'a>(projekt: &'a mut Projekt, plugin_id: &str) -> Option<(String, Color32, &'a mut Plugin)> {
    for s in &mut projekt.spuren {
        let farbe = theme::spurfarbe(s.farbe);
        if let Some(p) = s.kanal.geraete.iter_mut().find(|g| g.id == plugin_id && g.eigen.is_some()) {
            return Some((s.name.clone(), farbe, p));
        }
        if let Some(kit) = &mut s.drumkit {
            for kl in &mut kit.klaenge {
                if let Some(p) = kl.kanal.geraete.iter_mut().find(|g| g.id == plugin_id && g.eigen.is_some()) {
                    return Some((format!("{} · {}", s.name, kl.name), farbe, p));
                }
            }
        }
        for na in &mut s.neben_ausgaenge {
            if let Some(p) = na.kanal.geraete.iter_mut().find(|g| g.id == plugin_id && g.eigen.is_some()) {
                return Some((format!("{} · {}", s.name, na.name), theme::spurfarbe(na.farbe), p));
            }
        }
    }
    for b in &mut projekt.busse {
        if let Some(p) = b.kanal.geraete.iter_mut().find(|g| g.id == plugin_id && g.eigen.is_some()) {
            return Some((b.name.clone(), theme::spurfarbe(b.farbe), p));
        }
    }
    if let Some(p) = projekt.master.geraete.iter_mut().find(|g| g.id == plugin_id && g.eigen.is_some()) {
        return Some(("Master".to_string(), master_farbe(), p));
    }
    None
}

/// Alle Kanal-EQs des Projekts in der Reihenfolge der Kanäle (Spuren mit ihren Klängen und
/// Neben-Ausgängen, Busse, Master), für Instanzliste und Kollisionsanzeige.
pub fn instanzen(ctx: &egui::Context, projekt: &Projekt, engine: Option<&Engine>) -> Vec<Instanz> {
    let mut aus = Vec::new();
    let mut sammeln = |kanal: &Kanal, name: String, farbe: Color32| {
        for g in &kanal.geraete {
            if let Some(EigenGeraet::KanalEq(e)) = &g.eigen {
                aus.push(Instanz { plugin_id: g.id.clone(), kanal_name: name.clone(), farbe, umgangen: g.umgangen, einstellung: e.clone(), geteilt: anzeige(ctx, engine, &g.id) });
            }
        }
    };
    for s in &projekt.spuren {
        let farbe = theme::spurfarbe(s.farbe);
        sammeln(&s.kanal, s.name.clone(), farbe);
        if let Some(kit) = &s.drumkit {
            for kl in &kit.klaenge {
                sammeln(&kl.kanal, format!("{} · {}", s.name, kl.name), farbe);
            }
        }
        for na in &s.neben_ausgaenge {
            sammeln(&na.kanal, format!("{} · {}", s.name, na.name), theme::spurfarbe(na.farbe));
        }
    }
    for b in &projekt.busse {
        sammeln(&b.kanal, b.name.clone(), theme::spurfarbe(b.farbe));
    }
    sammeln(&projekt.master, "Master".to_string(), master_farbe());
    aus
}

/// Fenstertitel: „Kanal-EQ – Bass“
pub fn titel(pl: &Plugin, kanal_name: &str) -> String {
    format!("{} – {kanal_name}", pl.name)
}

/// Alle offenen Geräte-Fenster zeigen. Einmal je Bild aufrufen, **vor** den Tastenkürzeln der
/// App: Ein eingebettetes Fenster nimmt Entf, Rücktaste und Esc aus der Eingabe, ein echtes
/// Fenster reicht Leertaste, Strg+Z und Strg+S an das Hauptfenster weiter.
/// Verschwindet ein Gerät aus dem Projekt (Entfernen, Undo, Projektwechsel), schließt sich
/// sein Fenster.
pub fn fenster_zeigen(ctx: &egui::Context, projekt: &mut Projekt, status: &Status, engine: Option<&Engine>) {
    let liste: Vec<Fenster> = offen(ctx, |o| {
        o.haelt = false;
        o.eingabe = false;
        o.tastatur = None;
        o.fenster.clone()
    });
    if liste.is_empty() {
        return;
    }
    let eingebettet = ctx.embed_viewports();
    let mut bleiben = Vec::with_capacity(liste.len());
    let mut weiter: Vec<egui::Event> = Vec::new();
    // Instanzliste und Kollisionsanzeige: nur sammeln, wenn ein Kanal-EQ offen ist
    let eq_offen = liste.iter().any(|f| finden(projekt, &f.plugin_id).is_some_and(|(_, p)| p.eigen_art() == Some(EigenArt::KanalEq)));
    let alle_eqs = if eq_offen { instanzen(ctx, projekt, engine) } else { Vec::new() };
    for mut f in liste {
        let sc_wahl = geraete::sidechain_quellen_gepuffert(ctx, projekt, &f.plugin_id);
        let Some((kanal_name, kanal_farbe, pl)) = finden_mit_farbe(projekt, &f.plugin_id) else {
            abmelden(&f);
            continue;
        };
        let Some(art) = pl.eigen_art() else { continue };
        // Anzeige: Analyzer läuft, solange das Fenster offen ist
        let geteilt = anzeige(ctx, engine, &f.plugin_id);
        if let (Some(alt), Some(neu)) = (&f.geteilt, &geteilt)
            && !Arc::ptr_eq(alt, neu)
        {
            alt.anzeige.analyzer_an.store(false, Ordering::Relaxed);
        }
        if let Some(g) = &geteilt {
            g.anzeige.analyzer_an.store(true, Ordering::Relaxed);
        }
        f.geteilt = geteilt.clone();
        if f.start == egui::Vec2::ZERO {
            f.start = offen(ctx, |o| o.groessen.get(&art).copied()).unwrap_or_else(|| grundgroesse(art));
        }
        // OSYNTH Sampler bleibt eingebettet im Hauptfenster, damit internes Drag & Drop aus der
        // Sample-Bibliothek, Clip-Ziehen aus dem Arrangement und Wayland-Dateiablage ohne
        // Wayland-Pointer-Grab-Schranke zwischen OS-Fenstern zuverlässig funktionieren.
        let eingebettet_dies = eingebettet || art == EigenArt::Sampler;
        if f.aktiv || !eingebettet_dies {
            offen(ctx, |o| {
                if eingebettet_dies {
                    o.tastatur = Some(f.plugin_id.clone());
                }
            });
        }
        let titel = titel(pl, &kanal_name);
        let mut daten = Inhalt { pl, kanal_name: &kanal_name, kanal_farbe, sc_wahl: &sc_wahl, status, geteilt: geteilt.as_deref(), schliessbar: eingebettet_dies, instanzen: &alle_eqs };
        let zu = if eingebettet_dies { fenster_eingebettet(ctx, &mut f, art, &titel, &mut daten) } else { fenster_viewport(ctx, &mut f, art, &titel, &mut daten, &mut weiter) };
        f.nach_vorn = false;
        // externes Spektrum: Der Analyzer der gewählten Instanz läuft mit, solange dieses Fenster
        // sie zeigt; danach schaltet er ab, wenn sie kein eigenes Fenster offen hat
        let fremd = if art == EigenArt::KanalEq { eq::fremde_instanz(ctx, &f.plugin_id).and_then(|id| alle_eqs.iter().find(|i| i.plugin_id == id).and_then(|i| i.geteilt.clone())) } else { None };
        if let Some(alt) = &f.fremd
            && fremd.as_ref().is_none_or(|n| !Arc::ptr_eq(alt, n))
            && !offen(ctx, |o| o.fenster.iter().any(|x| x.geteilt.as_ref().is_some_and(|g| Arc::ptr_eq(g, alt))))
        {
            alt.anzeige.analyzer_an.store(false, Ordering::Relaxed);
        }
        f.fremd = fremd;
        if zu {
            abmelden(&f);
            if art == EigenArt::Sampler {
                sampler::mithoeren_setzen(ctx, &f.plugin_id, false);
                sampler::aktion_melden(ctx, sampler::SamplerAktion::AufnahmeStop { plugin_id: f.plugin_id.clone() });
                sampler::aktion_melden(ctx, sampler::SamplerAktion::Mithoeren { plugin_id: f.plugin_id.clone(), an: false });
            }
        } else {
            bleiben.push(f);
        }
    }
    let auftraege = offen(ctx, |o| {
        // was während des Zeichnens neu geöffnet wurde, bleibt erhalten
        let neu: Vec<Fenster> = o.fenster.iter().filter(|f| f.start == egui::Vec2::ZERO && !bleiben.iter().any(|b| b.plugin_id == f.plugin_id)).cloned().collect();
        o.fenster = bleiben;
        o.fenster.extend(neu);
        std::mem::take(&mut o.auftraege)
    });
    if !auftraege.is_empty() {
        ctx.request_repaint();
    }
    for a in auftraege {
        match a {
            Auftrag::Wechseln { von, nach } => offen(ctx, |o| {
                if let Some(i) = o.fenster.iter().position(|f| f.plugin_id == nach) {
                    // die Instanz hat schon ein Fenster: das kommt nach vorn
                    o.fenster[i].nach_vorn = true;
                } else if let Some(f) = o.fenster.iter_mut().find(|f| f.plugin_id == von) {
                    abmelden(f);
                    f.plugin_id = nach;
                    f.geteilt = None;
                    f.fremd = None;
                }
            }),
            Auftrag::Umgehen(id) => {
                if let Some((_, pl)) = finden(projekt, &id) {
                    pl.umgangen = !pl.umgangen;
                }
            }
            Auftrag::Aktion(aktion) => {
                // wie das Tastenkürzel der Aktion: Das Hauptfenster wertet es in diesem Bild aus
                if let Some(k) = crate::kuerzel::belegung().iter().find(|k| k.aktion == aktion) {
                    let modifiers = egui::Modifiers { ctrl: k.strg, command: k.strg, shift: k.umschalt, ..Default::default() };
                    for pressed in [true, false] {
                        weiter.push(egui::Event::Key { key: k.taste, physical_key: None, pressed, repeat: false, modifiers });
                    }
                }
            }
            Auftrag::Vollbild(id) => {
                let ziel = offen(ctx, |o| {
                    o.fenster.iter_mut().find(|f| f.plugin_id == id).map(|f| {
                        f.vollbild = !f.vollbild;
                        (f.schluessel, f.vollbild)
                    })
                });
                if let (Some((schluessel, an)), false) = (ziel, eingebettet) {
                    ctx.send_viewport_cmd_to(viewport_id(schluessel), egui::ViewportCommand::Fullscreen(an));
                }
            }
        }
    }

    if !weiter.is_empty() {
        ctx.input_mut(|i| i.events.extend(weiter));
    }
}

/// Eingebettet (ohne Viewports): flaches Fenster über der Oberfläche, frei in der Größe.
fn fenster_eingebettet(ctx: &egui::Context, f: &mut Fenster, art: EigenArt, titel: &str, daten: &mut Inhalt) -> bool {
    let mut zu = false;
    let rahmen = egui::Frame::new().fill(theme::panel()).stroke(theme::strich(ctx.pixels_per_point(), theme::fenster_rand())).corner_radius(theme::ecke_l());
    let schirm = ctx.content_rect();
    // der Rahmen liegt innen: Bei Kanal-EQ, Limiter und Multiband-Dynamik kommt er obendrauf,
    // damit ihr Inhalt die Größe des Vorbilds hat (die anderen Geräte behalten ihre Maße)
    let rand = if matches!(art, EigenArt::KanalEq | EigenArt::Limiter | EigenArt::Multiband) { egui::Vec2::splat(2.0 * theme::linie(ctx.pixels_per_point())) } else { egui::Vec2::ZERO };
    let groesse = (f.start + rand).min(schirm.size() - vec2(40.0, 40.0));
    let antwort = egui::Window::new(titel)
        .id(Id::unique(("osynth-eigen-fenster", f.schluessel)))
        .title_bar(false)
        .collapsible(false)
        .resizable(true)
        .frame(rahmen)
        .default_size(groesse)
        .min_size(mindestgroesse(art).min(groesse))
        .default_pos(schirm.center() - groesse / 2.0)
        .show(ctx, |ui| {
            let r = ui.available_rect_before_wrap();
            let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(r));
            kind.set_clip_rect(r.intersect(ui.clip_rect()));
            zu = inhalt(&mut kind, daten);
            ui.allocate_rect(r, Sense::hover());
        });
    let Some(antwort) = antwort else { return zu };
    let rect = antwort.response.rect;
    if f.nach_vorn {
        ctx.move_to_top(antwort.response.layer_id);
    }
    offen(ctx, |o| {
        o.groessen.insert(art, rect.size() - rand);
    });
    // Tastatur: Das Fenster, in das zuletzt geklickt wurde, bekommt Entf und Esc
    if let Some(p) = ctx.input(|i| if i.pointer.any_pressed() { i.pointer.interact_pos() } else { None }) {
        let ebene = ctx.layer_id_at(p);
        // Klick in ein Menü (liegt über allem) ändert nichts: Es gehört zu dem Fenster, das es öffnete
        let menue = ebene.is_some_and(|l| l.order >= egui::Order::Foreground);
        if !menue {
            f.aktiv = rect.contains(p) && ebene == Some(antwort.response.layer_id);
        }
    }
    if f.aktiv && !ctx.text_edit_focused() && !bedien::eingabe_laeuft(ctx) {
        let (esc, _) = ctx.input_mut(|i| {
            let esc = i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            // Entf und Rücktaste gehören dem Gerät, auch wenn gerade nichts zu löschen ist:
            // Im Hauptfenster würden sie sonst Clips oder Spuren löschen
            let entf = i.consume_key(egui::Modifiers::NONE, egui::Key::Delete) | i.consume_key(egui::Modifiers::NONE, egui::Key::Backspace);
            (esc, entf)
        });
        zu |= esc && !egui::Popup::is_any_open(ctx);
    }
    zu
}

fn viewport_id(schluessel: u64) -> egui::ViewportId {
    egui::ViewportId::from_hash_of(("osynth-eigen-fenster", schluessel))
}

/// Echtes eigenes Fenster (Viewport). Unter Wayland setzt der Fenstermanager die Lage selbst.
fn fenster_viewport(ctx: &egui::Context, f: &mut Fenster, art: EigenArt, titel: &str, daten: &mut Inhalt, weiter: &mut Vec<egui::Event>) -> bool {
    if !offen(ctx, |o| std::mem::replace(&mut o.ebene_eingerichtet, true)) {
        ebene::einrichten();
    }
    let vid = viewport_id(f.schluessel);
    let bauplan = egui::ViewportBuilder::default().with_title(titel).with_app_id(FENSTER_APP_ID).with_inner_size(f.start).with_min_inner_size(mindestgroesse(art));
    if f.nach_vorn {
        ctx.send_viewport_cmd_to(vid, egui::ViewportCommand::Focus);
    }
    let plugin_id = f.plugin_id.clone();
    ctx.show_viewport_immediate(vid, bauplan, |ui, _klasse| {
        let c = ui.ctx().clone();
        offen(&c, |o| o.tastatur = Some(plugin_id.clone()));
        let mut zu = inhalt(ui, daten);
        let tippt = c.text_edit_focused() || bedien::eingabe_laeuft(&c);
        let (schliessen, esc, haelt, groesse, eingabe) = c.input_mut(|i| {
            let eingabe = !i.events.is_empty();
            let esc = !tippt && i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
            (i.viewport().close_requested(), esc, i.pointer.any_down(), i.viewport().inner_rect.map(|r| r.size()), eingabe)
        });
        zu |= schliessen || (esc && !egui::Popup::is_any_open(&c));
        // Kürzel des Hauptfensters weiterreichen (nicht beim Tippen), nach der aktiven Belegung (L4)
        if !tippt {
            let belegung = crate::kuerzel::belegung();
            c.input_mut(|i| {
                i.events.retain(|e| match e {
                    egui::Event::Key { key, modifiers, .. }
                        if belegung.iter().any(|k| {
                            WEITERGEREICHT_AKTIONEN.contains(&k.aktion)
                                && k.taste == *key
                                && k.strg == (modifiers.ctrl || modifiers.command)
                                && k.umschalt == modifiers.shift
                                && !modifiers.alt
                        }) =>
                    {
                        weiter.push(e.clone());
                        false
                    }
                    _ => true,
                });
            });
        }
        offen(&c, |o| {
            o.haelt |= haelt || tippt;
            o.eingabe |= eingabe || haelt;
            o.tastatur = None;
            if let Some(g) = groesse {
                o.groessen.insert(art, g);
            }
        });
        zu
    })
}

// ---------------------------------------------------------------------------
// Fenster-Inhalt: Kopf und Gerät
// ---------------------------------------------------------------------------

/// Was der Inhalt eines Geräte-Fensters braucht.
pub struct Inhalt<'a> {
    pub pl: &'a mut Plugin,
    /// Name der Spur bzw. des Busses, auf dem das Gerät sitzt
    pub kanal_name: &'a str,
    /// Farbe der Spur
    pub kanal_farbe: Color32,
    /// mögliche Sidechain-Quellen (`osynth_engine::sidechain_quellen`)
    pub sc_wahl: &'a [SidechainWahl],
    pub status: &'a Status,
    pub geteilt: Option<&'a Geteilt>,
    /// Schließen-Knopf im Kopf (eingebettet; ein echtes Fenster hat ihn im Rahmen)
    pub schliessbar: bool,
    /// alle Kanal-EQs des Projekts ([`instanzen`]); leer bei anderen Geräten
    pub instanzen: &'a [Instanz],
}

/// Fensterkopf und Gerät in `ui` (füllt die ganze Fläche). Liefert `true`, wenn der
/// Schließen-Knopf geklickt wurde. Öffentlich, damit Bilder den Inhalt ohne App zeigen können.
pub fn inhalt(ui: &mut Ui, d: &mut Inhalt) -> bool {
    let gesamt = ui.max_rect();
    if matches!(d.pl.eigen, Some(EigenGeraet::KanalEq(_) | EigenGeraet::Limiter(_) | EigenGeraet::Multiband(_))) {
        // Kanal-EQ, Limiter und Multiband-Dynamik füllen das ganze Fenster und zeichnen ihre Kopfzone selbst
        let salz = d.pl.id.clone();
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(gesamt).id_salt(("eigen-geraet", salz.as_str())));
        kind.set_clip_rect(gesamt.intersect(ui.clip_rect()));
        let zu = match d.pl.eigen {
            Some(EigenGeraet::Multiband(_)) => multiband::fenster(&mut kind, d),
            Some(EigenGeraet::Limiter(_)) => limiter::fenster(&mut kind, d),
            _ => eq::fenster(&mut kind, d),
        };
        ui.allocate_rect(gesamt, Sense::hover());
        return zu;
    }
    ui.allocate_rect(gesamt, Sense::hover());
    ui.painter().rect_filled(gesamt, 0.0, theme::panel());
    let kopf = Rect::from_min_size(gesamt.min, vec2(gesamt.width(), KOPF_H));
    let zu = fensterkopf(ui, kopf, d);
    let koerper = Rect::from_min_max(pos2(gesamt.left(), kopf.bottom()), gesamt.max);
    if koerper.height() < 8.0 {
        return zu;
    }
    let Plugin { id, eigen, sidechain, umgangen, .. } = &mut *d.pl;
    let u = Umfeld { plugin_id: id, geteilt: d.geteilt, sidechain_gewaehlt: !sidechain.is_empty(), umgangen: *umgangen };
    let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(koerper).id_salt(("eigen-geraet", id.as_str())));
    kind.set_clip_rect(koerper.intersect(ui.clip_rect()));
    match eigen {
        // oben abgezweigt
        Some(EigenGeraet::KanalEq(_) | EigenGeraet::Limiter(_) | EigenGeraet::Multiband(_)) => {}
        Some(EigenGeraet::Kompressor(k)) => kompressor::fenster(&mut kind, k, &u),
        Some(EigenGeraet::Werkzeug(w)) => werkzeug::fenster(&mut kind, w, &u),
        Some(EigenGeraet::Sampler(s)) => sampler::fenster(&mut kind, s, &u),
        Some(EigenGeraet::Clipper(c)) => clipper::fenster(&mut kind, c, &u),
        Some(EigenGeraet::Transient(t)) => transient::fenster(&mut kind, t, &u),
        Some(EigenGeraet::AufAb(a)) => aufab::fenster(&mut kind, a, &u),
        Some(EigenGeraet::LfoTool(l)) => lfo::fenster(&mut kind, l, &u),
        Some(EigenGeraet::Reverb(r)) => reverb::fenster(&mut kind, r, &u),
        Some(EigenGeraet::Delay(del)) => delay::fenster(&mut kind, del, &u),
        Some(EigenGeraet::Chorus(ch)) => chorus::fenster(&mut kind, ch, &u),
        Some(EigenGeraet::Flanger(fl)) => flanger::fenster(&mut kind, fl, &u),
        Some(EigenGeraet::Phaser(ph)) => phaser::fenster(&mut kind, ph, &u),
        Some(EigenGeraet::Analyse(an)) => analyse::fenster(&mut kind, an, &u),
        Some(EigenGeraet::Modular(mo)) => modular::fenster(&mut kind, mo, &u),
        Some(EigenGeraet::Opto2a(op)) => opto2a::fenster(&mut kind, op, &u),
        Some(EigenGeraet::PassivEq1a(pe)) => passiv_eq1a::fenster(&mut kind, pe, &u),
        Some(EigenGeraet::Unbekannt(_)) | None => {}
    }
    zu
}

/// Gemeinsamer Kopf aller eigenen Geräte: Ein/Aus, Name des Geräts und der Spur, rechts das
/// Sidechain-Feld aus der Geräte-Kette.
fn fensterkopf(ui: &mut Ui, kopf: Rect, d: &mut Inhalt) -> bool {
    let id = Id::unique(("osynth-eigen-kopf", d.pl.id.as_str()));
    let p = ui.painter().clone();
    p.rect_filled(kopf, 0.0, theme::head());
    widgets::linie_h(&p, kopf.left(), kopf.right(), kopf.bottom() - widgets::linienbreite(ui.pixels_per_point()) / 2.0, theme::line());
    let cy = kopf.center().y;
    let mut x = kopf.left() + theme::abstand::L;
    let pr = Rect::from_center_size(pos2(x + theme::H_M / 2.0, cy), vec2(theme::H_M, theme::H_M));
    let umgangen = d.pl.umgangen;
    let power = bedien::zeichen_knopf(ui, pr, id.with("power"), bedien::Zeichen::Power, if umgangen { "Einschalten" } else { "Umgehen" }, if umgangen { theme::t_3() } else { theme::akzent() });
    if power.clicked() {
        d.pl.umgangen = !umgangen;
    }
    x = pr.right() + theme::abstand::M;
    let mut rechts = kopf.right() - theme::abstand::L;
    let mut zu = false;
    if d.schliessbar {
        let zr = Rect::from_center_size(pos2(rechts - theme::H_M / 2.0, cy), vec2(theme::H_M, theme::H_M));
        zu = malen::kreuz_knopf(ui, zr, id.with("zu"), "Fenster schließen").on_hover_text("Fenster schließen").clicked();
        rechts = zr.left() - theme::abstand::M;
    }
    let (sc_sichtbar, sc_bedienbar) = geraete::sidechain_feld(d.pl, d.status);
    if sc_sichtbar {
        let b = 236.0f32.min(kopf.width() * 0.34);
        let r = Rect::from_min_max(pos2(rechts - b, cy - theme::H_M / 2.0), pos2(rechts, cy + theme::H_M / 2.0));
        geraete::sidechain_zeile(ui, r, id.with("sidechain"), d.pl, d.sc_wahl, sc_bedienbar);
        rechts = r.left() - theme::abstand::M;
    }
    // OSY-41: Preset-Wahl direkt im Kopf des eigenen Geräts (wie Logic/FabFilter)
    if rechts - x > 220.0 {
        let pb = 190.0f32.min((rechts - x) * 0.45);
        let pr = Rect::from_min_max(pos2(rechts - pb, cy - theme::H_M / 2.0), pos2(rechts, cy + theme::H_M / 2.0));
        crate::presets::eigen_preset_knopf(ui, pr, id.with("preset"), d.pl);
        rechts = pr.left() - theme::abstand::L;
    }
    let nb = widgets::text_gekuerzt(&p, Rect::from_x_y_ranges(x..=rechts.max(x + 20.0), kopf.y_range()), Align2::LEFT_CENTER, &d.pl.name, theme::schrift_semibold(theme::FS_TITEL), if umgangen { theme::t_2() } else { theme::t_hi() });
    x += nb + theme::abstand::L;
    if let Some(EigenGeraet::Analyse(an)) = &d.pl.eigen
        && an.abhoeren.ist_warnung()
        && x + 76.0 < rechts
    {
        let warn_col = if an.abhoeren == osynth_modell::AnalyseAbhoeren::Side { theme::red() } else { theme::amber() };
        let badge_txt = format!("● {}", an.abhoeren.name().to_uppercase());
        let badge_w = (widgets::textbreite(ui, &badge_txt, theme::schrift_semibold(theme::FS_KLEIN)) + 12.0).round();
        let br = Rect::from_min_size(pos2(x, cy - 9.0), vec2(badge_w, 18.0));
        p.rect_filled(br, theme::ecke_s(), theme::deckend(warn_col, 0.22));
        p.rect_stroke(br, theme::ecke_s(), theme::strich(ui.pixels_per_point(), warn_col), egui::StrokeKind::Inside);
        p.text(br.center(), Align2::CENTER_CENTER, &badge_txt, theme::schrift_semibold(theme::FS_KLEIN), warn_col);
        x = br.right() + theme::abstand::M;
    }
    if x + 30.0 < rechts {
        widgets::text_gekuerzt(&p, Rect::from_x_y_ranges(x..=rechts, kopf.y_range()), Align2::LEFT_CENTER, d.kanal_name, theme::schrift(theme::FS_BASIS), theme::t_2());
    }
    zu
}

// ---------------------------------------------------------------------------
// Geräte-Kette und Mixer
// ---------------------------------------------------------------------------

/// Hat diese Geräteart ein ausführliches Fenster (Popout-Knopf in der Geräte-Kette, OSY-118)?
/// EQ, Kompressor, Limiter, Multiband und Sampler bieten zusätzlich zur direkten Bedienung in der
/// Geräte-Kette ein großes Fenster; Werkzeug, Clipper, Transient-Shaper und Überdreht sind direkt
/// in der Geräte-Kette vollständig bedienbar.
pub fn hat_detailfenster(art: EigenArt) -> bool {
    matches!(
        art,
        EigenArt::KanalEq
            | EigenArt::Kompressor
            | EigenArt::Limiter
            | EigenArt::Multiband
            | EigenArt::Sampler
            | EigenArt::LfoTool
            | EigenArt::Reverb
            | EigenArt::Delay
            | EigenArt::Chorus
            | EigenArt::Flanger
            | EigenArt::Phaser
            | EigenArt::Analyse
            | EigenArt::Modular
            | EigenArt::Opto2a
            | EigenArt::PassivEq1a
    )
}

/// Breite eines eigenen Geräts in der Geräte-Kette; `None` bei fremden Plugins.
pub fn kurz_breite(pl: &Plugin) -> Option<f32> {
    if let Some(EigenGeraet::Analyse(a)) = &pl.eigen {
        return Some(analyse::kurz_breite(a));
    }
    if matches!(&pl.eigen, Some(EigenGeraet::Unbekannt(_))) {
        return Some(220.0);
    }
    pl.eigen_art().map(|a| match a {
        EigenArt::KanalEq => eq::KURZ_BREITE,
        EigenArt::Kompressor => kompressor::KURZ_BREITE,
        EigenArt::Werkzeug => werkzeug::KURZ_BREITE,
        EigenArt::Limiter => limiter::KURZ_BREITE,
        EigenArt::Multiband => multiband::KURZ_BREITE,
        EigenArt::Sampler => sampler::KURZ_BREITE,
        EigenArt::Clipper => clipper::KURZ_BREITE,
        EigenArt::Transient => transient::KURZ_BREITE,
        EigenArt::AufAb => aufab::KURZ_BREITE,
        EigenArt::LfoTool => lfo::KURZ_BREITE,
        EigenArt::Reverb => reverb::KURZ_BREITE,
        EigenArt::Delay => delay::KURZ_BREITE,
        EigenArt::Chorus => chorus::KURZ_BREITE,
        EigenArt::Flanger => flanger::KURZ_BREITE,
        EigenArt::Phaser => phaser::KURZ_BREITE,
        EigenArt::Analyse => osynth_modell::AnalyseRackBreite::default().breite_pt(),
        EigenArt::Modular => modular::KURZ_BREITE,
        EigenArt::Opto2a => opto2a::KURZ_BREITE,
        EigenArt::PassivEq1a => passiv_eq1a::KURZ_BREITE,
    })
}

/// Kurzfassung eines eigenen Geräts in der Geräte-Kette (statt der Makroregler), in `rect`.
pub fn kurz(ui: &mut Ui, rect: Rect, pl: &mut Plugin, engine: &Engine) {
    if rect.height() < 24.0 {
        return;
    }
    let geteilt = anzeige(ui.ctx(), Some(engine), &pl.id);
    let Plugin { id, eigen, sidechain, umgangen, .. } = pl;
    let u = Umfeld { plugin_id: id, geteilt: geteilt.as_deref(), sidechain_gewaehlt: !sidechain.is_empty(), umgangen: *umgangen };
    match eigen {
        Some(EigenGeraet::KanalEq(e)) => eq::kurz(ui, rect, e, &u),
        Some(EigenGeraet::Kompressor(k)) => kompressor::kurz(ui, rect, k, &u),
        Some(EigenGeraet::Werkzeug(w)) => werkzeug::kurz(ui, rect, w, &u),
        Some(EigenGeraet::Limiter(l)) => limiter::kurz(ui, rect, l, &u),
        Some(EigenGeraet::Multiband(m)) => multiband::kurz(ui, rect, m, &u),
        Some(EigenGeraet::Sampler(s)) => sampler::kurz(ui, rect, s, &u),
        Some(EigenGeraet::Clipper(c)) => clipper::kurz(ui, rect, c, &u),
        Some(EigenGeraet::Transient(t)) => transient::kurz(ui, rect, t, &u),
        Some(EigenGeraet::AufAb(a)) => aufab::kurz(ui, rect, a, &u),
        Some(EigenGeraet::LfoTool(l)) => lfo::kurz(ui, rect, l, &u),
        Some(EigenGeraet::Reverb(r)) => reverb::kurz(ui, rect, r, &u),
        Some(EigenGeraet::Delay(d)) => delay::kurz(ui, rect, d, &u),
        Some(EigenGeraet::Chorus(c)) => chorus::kurz(ui, rect, c, &u),
        Some(EigenGeraet::Flanger(f)) => flanger::kurz(ui, rect, f, &u),
        Some(EigenGeraet::Phaser(p)) => phaser::kurz(ui, rect, p, &u),
        Some(EigenGeraet::Analyse(a)) => analyse::kurz(ui, rect, a, &u),
        Some(EigenGeraet::Modular(m)) => modular::kurz(ui, rect, m, &u),
        Some(EigenGeraet::Opto2a(o)) => opto2a::kurz(ui, rect, o, &u),
        Some(EigenGeraet::PassivEq1a(p)) => passiv_eq1a::kurz(ui, rect, p, &u),
        Some(EigenGeraet::Unbekannt(unb)) => {
            let p = ui.painter_at(rect);
            let kasten = rect.shrink(6.0);
            if kasten.width() > 20.0 && kasten.height() > 20.0 {
                let warn = theme::amber();
                p.rect_filled(kasten, theme::ecke_s(), warn.gamma_multiply(0.10));
                p.rect_stroke(kasten, theme::ecke_s(), theme::strich(ui.pixels_per_point(), warn.gamma_multiply(0.45)), egui::StrokeKind::Inside);
                let cx = kasten.center().x;
                let cy = kasten.center().y;
                p.text(
                    egui::pos2(cx, (cy - 18.0).max(kasten.top() + 14.0)),
                    egui::Align2::CENTER_CENTER,
                    format!("Unbekannt: {}", unb.art),
                    theme::schrift_medium(theme::FS_TEXT),
                    warn,
                );
                if kasten.height() >= 54.0 {
                    p.text(
                        egui::pos2(cx, cy),
                        egui::Align2::CENTER_CENTER,
                        "Umgehung aktiv · Daten bleiben erhalten",
                        theme::schrift(theme::FS_NEBEN),
                        theme::t(),
                    );
                    p.text(
                        egui::pos2(cx, cy + 16.0),
                        egui::Align2::CENTER_CENTER,
                        "Neuere OSYNTH-Version erforderlich",
                        theme::schrift(theme::FS_NEBEN),
                        theme::t_3(),
                    );
                }
            }
        }
        None => {}
    }
}

/// Höhe des EQ-Felds im Kanalzug: hoch genug für die Kurve, ohne dem Fader den Weg zu nehmen.
pub fn eq_feld_hoehe(zug_hoehe: f32) -> f32 {
    if zug_hoehe >= 440.0 { 34.0 } else { 26.0 }
}

/// Sichtbare Insert-Plätze im Kanalzug (OSY-95): vier auf DP-2 (466 pt), drei auf mittleren
/// Höhen (400…439 pt), zwei auf HDMI-A-1 (384 pt), damit EQ-Feld und Automationsmodus dem Fader
/// seinen Weg lassen. Wird der Mixer höher gezogen, wachsen die sichtbaren Plätze mit. Es gibt
/// keine feste Obergrenze an Geräten – überzählige Plätze scrollen im Insert-Bereich mit dem
/// Mausrad, unter dem letzten Gerät steht immer ein leerer Platz. Leicht änderbare Stelle.
pub fn insert_plaetze(zug_hoehe: f32) -> usize {
    let basis = usize::from(!EQ_FELD_IMMER);
    if zug_hoehe < 400.0 {
        2 + basis
    } else if zug_hoehe < 440.0 {
        3 + basis
    } else if zug_hoehe < 512.0 {
        4 + basis
    } else {
        4 + basis + ((zug_hoehe - 476.0) / 36.0).floor() as usize
    }
}

/// Zeigt dieser Kanalzug das EQ-Feld ([`EQ_FELD_IMMER`])?
pub fn eq_feld_sichtbar(kanal: &Kanal) -> bool {
    EQ_FELD_IMMER || erster_eq(kanal).is_some()
}

fn erster_eq(kanal: &Kanal) -> Option<usize> {
    kanal.geraete.iter().position(|g| matches!(g.eigen, Some(EigenGeraet::KanalEq(_))))
}

/// EQ-Feld oben im Kanalzug (Mixer & Inspektor, wie in Logic): die Kurve des ersten Kanal-EQ der
/// Kette. Ohne Kanal-EQ leer und dezent beschriftet; Klick fügt einen Kanal-EQ ein und zeigt ihn
/// im Geräte-Bereich (OSY-118), Doppelklick öffnet das ausführliche Fenster.
pub fn eq_feld(ui: &mut Ui, rect: Rect, id: Id, k: &crate::mixer::KanalId, kanal: &mut Kanal, praefix: &str) {
    let resp = ui.interact(rect, id, Sense::click());
    let p = ui.painter().clone();
    // ein Plugin aus der Leiste, hier abgelegt, kommt in die Kette (wie auf einem Insert)
    let ablage = crate::spuren::plugin_hover(&resp).is_some();
    if let Some(info) = crate::spuren::plugin_release(&resp) {
        geraete::plugin_einfuegen_fuer(ui.ctx(), k, kanal, &info, None);
    }
    let ppp = ui.pixels_per_point();
    match erster_eq(kanal) {
        Some(i) => {
            let pl = &kanal.geraete[i];
            let label = format!("{praefix}Kanal-EQ öffnen");
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
            if let Some(EigenGeraet::KanalEq(e)) = &pl.eigen {
                eq::vorschau(&p, rect, e, pl.umgangen);
            }
            if resp.hovered() {
                p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::fenster_rand()), egui::StrokeKind::Inside);
            }
            if resp.double_clicked() {
                oeffnen(ui.ctx(), &pl.id);
            }
            resp.on_hover_text("Kanal-EQ. Doppelklick öffnet das Fenster.");
        }
        None => {
            let label = format!("{praefix}Kanal-EQ einfügen");
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
            let bg = if resp.hovered() { theme::mischen(theme::well(), theme::WEISS, 0.04) } else { theme::well() };
            p.rect_filled(rect, theme::ecke_m(), bg);
            p.text(rect.center(), Align2::CENTER_CENTER, "EQ", theme::schrift(theme::FS_KLEIN), if resp.hovered() { theme::t_2() } else { theme::t_3() });
            if resp.clicked() {
                let pid = kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).id.clone();
                geraete::eigen_zeigen_anfordern(ui.ctx(), k.clone(), pid);
            }
            resp.on_hover_text("Klick fügt einen Kanal-EQ ein");
        }
    }
    if ablage {
        p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::akzent()), egui::StrokeKind::Inside);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::SpurArt;

    #[test]
    fn eigene_geraete_in_den_listen() {
        let l = plugin_infos();
        assert_eq!(
            l.iter().map(|i| i.name.as_str()).collect::<Vec<_>>(),
            [
                "Kanal-EQ",
                "Kompressor",
                "Kanal-Werkzeug",
                "Limiter",
                "Multiband",
                "OSYNTH Sampler",
                "Clipper",
                "Transient-Shaper",
                "Überdreht",
                "L-Faux",
                "Raumhall",
                "Echo",
                "Chorus",
                "Flanger",
                "Phaser",
                "Analyse",
                "OSYNTH Modular",
                "Opto-2A",
                "Passiv-EQ 1A"
            ]
        );
        assert!(l.iter().all(|i| i.format == PluginFormat::Eigen && i.hersteller == "OSYNTH" && i.pfad.is_empty()));
        assert!(l[..5].iter().chain(&l[6..16]).chain(&l[17..]).all(|i| !i.instrument));
        assert!(l[5].instrument);
        assert!(l[16].instrument);
        assert_eq!(l[16].plugin_id, osynth_modell::MODULAR_KENNUNG);
        assert_eq!(l[6].plugin_id, osynth_modell::CLIPPER_KENNUNG);
        assert_eq!(l[7].plugin_id, osynth_modell::TRANSIENT_KENNUNG);
        assert_eq!(l[8].plugin_id, osynth_modell::AUFAB_KENNUNG);
        assert_eq!(l[9].plugin_id, osynth_modell::LFO_KENNUNG);
        assert_eq!(l[10].plugin_id, osynth_modell::REVERB_KENNUNG);
        assert_eq!(l[11].plugin_id, osynth_modell::DELAY_KENNUNG);
        assert_eq!(l[12].plugin_id, osynth_modell::CHORUS_KENNUNG);
        assert_eq!(l[13].plugin_id, osynth_modell::FLANGER_KENNUNG);
        assert_eq!(l[14].plugin_id, osynth_modell::PHASER_KENNUNG);
        assert_eq!(l[15].plugin_id, osynth_modell::ANALYSE_KENNUNG);
        assert_eq!(l[17].plugin_id, osynth_modell::OPTO2A_KENNUNG);
        assert_eq!(l[18].plugin_id, osynth_modell::PASSIV_EQ1A_KENNUNG);
        assert_eq!(l[0].plugin_id, osynth_modell::EQ_KENNUNG);
        assert_eq!(l[4].plugin_id, osynth_modell::MULTIBAND_KENNUNG);
        assert_eq!(l[5].plugin_id, osynth_modell::SAMPLER_KENNUNG);
    }

    #[test]
    fn pflegen_fuellt_die_einstellungen() {
        let mut p = Projekt::neu("T", 120.0);
        let info = &plugin_infos()[0];
        let s = p.spur_hinzufuegen("Bass", SpurArt::Audio);
        // wie ein Weg, der eigene Geräte nicht kennt (Ziehen aus der Leiste auf eine Spur)
        s.kanal.plugin_hinzufuegen(info.format, &info.pfad, &info.plugin_id, &info.name);
        s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/x.clap", "x", "X");
        assert!(p.spuren[0].kanal.geraete[0].eigen.is_none());
        pflegen(&mut p);
        let g = &p.spuren[0].kanal.geraete;
        assert_eq!(g[0].eigen_art(), Some(EigenArt::KanalEq));
        assert_eq!(g[0].hersteller, "OSYNTH");
        assert!(g[1].eigen.is_none(), "fremde Plugins bleiben unberührt");
        let vorher = p.clone();
        pflegen(&mut p);
        assert_eq!(p, vorher, "zweimal pflegen ändert nichts");
    }

    #[test]
    fn fenster_merken_und_finden() {
        let ctx = egui::Context::default();
        let mut p = Projekt::neu("T", 120.0);
        let id = p.spur_hinzufuegen("Bass", SpurArt::Audio).kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).id.clone();
        let m = p.master.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).id.clone();
        let (name, pl) = finden(&mut p, &id).unwrap();
        assert_eq!(titel(pl, &name), "Kanal-EQ – Bass");
        let (name, pl) = finden(&mut p, &m).unwrap();
        assert_eq!(titel(pl, &name), "Kompressor – Master");
        assert!(finden(&mut p, "gibt-es-nicht").is_none());
        assert!(!ist_offen(&ctx, &id));
        oeffnen(&ctx, &id);
        oeffnen(&ctx, &id);
        oeffnen(&ctx, &m);
        assert!(ist_offen(&ctx, &id) && ist_offen(&ctx, &m));
        assert_eq!(offen(&ctx, |o| o.fenster.len()), 2, "ein Fenster je Gerät");
        schliessen(&ctx, &id);
        assert!(!ist_offen(&ctx, &id) && ist_offen(&ctx, &m));
        assert_eq!(eq_feld_hoehe(466.0), 34.0);
        assert_eq!(eq_feld_hoehe(384.0), 26.0);
        assert_eq!((insert_plaetze(466.0), insert_plaetze(420.0), insert_plaetze(384.0)), (4, 3, 2));
    }
}
