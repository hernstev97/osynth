//! Automation in der Oberfläche (OSY-21, Stevens Entscheidung 36: Unterspuren unter der Spur).
//!
//! * [`regler`]: Anbindung der Regler (Fader, Pan, Stumm, Sends, Makroregler). Ein Regler
//!   zeigt bei Read den Wert der Kurve an der Abspielposition und meldet, wenn er gehalten
//!   oder bewegt wird. Das läuft über eine kleine Tafel im egui-Kontext, damit Spurkopf, Mixer
//!   und Geräte-Kette dafür keine neuen Parameter brauchen.
//! * [`aufzeichnung`]: Touch, Latch und Write (reine Logik).
//! * [`kurvenpunkte`]: Punkte einer Kurve bearbeiten (wiederverwendbar, auch für die Tempo-Spur).
//! * [`unterspuren`]: die Unterspuren im Arrangement, Knopf „A Automation“, Parameterwahl.
//! * [`mitnehmen`]: Automation mit Clips bewegen (Logic „Automation mit Regionen bewegen“).
//! * [`Zustand`]: was `app.rs` je Bild aufruft.
//!
//! Kanal-IDs wie in der Engine: ID der Spur bzw. des Busses, der Master heißt [`MASTER`].
use eframe::egui::{self, Align2, Color32, Id, Rect, Response, Ui, pos2};
use osynth_engine::{Engine, Status};
use osynth_modell::{AutomationsModus, AutomationsZiel, Kanal, Projekt, Skala};
use osynth_plugin_host::ParamInfo;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Instant;

pub mod aufzeichnung;
pub mod kurvenpunkte;
pub mod mitnehmen;
pub mod unterspuren;

use aufzeichnung::{Aufzeichnung, ReglerEreignis};

/// Kanal-ID des Masters (wie `osynth_engine`)
pub const MASTER: &str = "master";

pub fn kanal<'a>(p: &'a Projekt, id: &str) -> Option<&'a Kanal> {
    if id == MASTER {
        return Some(&p.master);
    }
    p.spuren.iter().find(|s| s.id == id).map(|s| &s.kanal).or_else(|| p.busse.iter().find(|b| b.id == id).map(|b| &b.kanal))
}

pub fn kanal_mut<'a>(p: &'a mut Projekt, id: &str) -> Option<&'a mut Kanal> {
    if id == MASTER {
        return Some(&mut p.master);
    }
    if let Some(i) = p.spuren.iter().position(|s| s.id == id) {
        return Some(&mut p.spuren[i].kanal);
    }
    p.busse.iter_mut().find(|b| b.id == id).map(|b| &mut b.kanal)
}

/// Fester Wert eines Ziels im Modell, normiert auf die Skala des Ziels. `None`: das Ziel gibt
/// es auf dem Kanal nicht (mehr).
pub fn modellwert(k: &Kanal, ziel: &AutomationsZiel) -> Option<f64> {
    let s = ziel.skala();
    match ziel {
        AutomationsZiel::Lautstaerke => Some(s.normiert(k.lautstaerke_db)),
        AutomationsZiel::Pan => Some(s.normiert(k.pan)),
        AutomationsZiel::Stumm => Some(if k.stumm { 1.0 } else { 0.0 }),
        AutomationsZiel::Send { send } => k.sends.iter().find(|x| &x.id == send).map(|x| s.normiert(x.pegel_db)),
        AutomationsZiel::Parameter { plugin, param } => k.geraete.iter().find(|g| &g.id == plugin).and_then(|g| match &g.eigen {
            // eigene Geräte (OSY-29): Der Wert steht in den Einstellungen des Geräts
            Some(e) => e.normiert(*param),
            None => g.parameter.iter().find(|q| q.id == *param).map(|q| q.wert),
        }),
    }
}

/// Wertebereich des Ziels, wenn es ein Parameter eines eigenen Geräts ist (OSY-29). Damit
/// zeigt die Unterspur den Wert in seiner Einheit („1,80 kHz“) statt in Prozent.
pub fn eigen_bereich(k: &Kanal, ziel: &AutomationsZiel) -> Option<osynth_modell::ParamBereich> {
    let AutomationsZiel::Parameter { plugin, param } = ziel else { return None };
    let art = k.geraete.iter().find(|g| &g.id == plugin)?.eigen_art()?;
    osynth_modell::param_bereich(art, *param)
}

/// Wie [`eigen_bereich`], für die Anzeige: Das Q eines Kanal-EQ-Bands steht in der Zählung
/// der Programmeinstellung, wie im Fenster des Geräts (`eigen::eq::bereich_gezeigt`).
pub fn eigen_bereich_gezeigt(ctx: &egui::Context, k: &Kanal, ziel: &AutomationsZiel) -> Option<osynth_modell::ParamBereich> {
    if let AutomationsZiel::Parameter { plugin, param } = ziel
        && let Some(osynth_modell::EigenGeraet::KanalEq(e)) = k.geraete.iter().find(|g| &g.id == plugin).and_then(|g| g.eigen.as_ref())
        && let Some(b) = crate::eigen::eq::bereich_gezeigt(ctx, e, *param)
    {
        return Some(b);
    }
    eigen_bereich(k, ziel)
}

/// Wie [`wert_text`], bei Parametern eigener Geräte (`bereich` aus [`eigen_bereich`]) in der
/// Einheit des Parameters.
pub fn wert_text_mit(ziel: &AutomationsZiel, wert: f64, bereich: Option<osynth_modell::ParamBereich>) -> String {
    match bereich {
        Some(b) => b.text(b.wert(wert)),
        None => wert_text(ziel, wert),
    }
}

/// Festen Wert eines Ziels im Modell setzen (normiert). Plugin-Parameter nur, wenn das Modell
/// den Parameter schon kennt.
pub fn modellwert_setzen(k: &mut Kanal, ziel: &AutomationsZiel, wert: f64) {
    let s = ziel.skala();
    match ziel {
        AutomationsZiel::Lautstaerke => k.lautstaerke_db = runden_db(s.natuerlich(wert)),
        AutomationsZiel::Pan => k.pan = (s.natuerlich(wert) * 100.0).round() / 100.0,
        AutomationsZiel::Stumm => k.stumm = wert >= 0.5,
        AutomationsZiel::Send { send } => {
            if let Some(x) = k.sends.iter_mut().find(|x| &x.id == send) {
                x.pegel_db = runden_db(s.natuerlich(wert));
            }
        }
        AutomationsZiel::Parameter { plugin, param } => {
            let Some(g) = k.geraete.iter_mut().find(|g| &g.id == plugin) else { return };
            if let Some(e) = g.eigen.as_mut() {
                // eigene Geräte (OSY-29): in die Einstellungen des Geräts
                e.setzen_normiert(*param, wert);
            } else if let Some(q) = g.parameter.iter_mut().find(|q| q.id == *param) {
                q.wert = wert.clamp(0.0, 1.0);
            }
        }
    }
}

fn runden_db(db: f64) -> f64 {
    crate::widgets::db_runden(db)
}

/// Gibt es das Ziel auf dem Kanal (noch)? Kurven für entfernte Sends oder Plugins fallen weg.
pub fn ziel_vorhanden(k: &Kanal, ziel: &AutomationsZiel) -> bool {
    match ziel {
        AutomationsZiel::Send { send } => k.sends.iter().any(|x| &x.id == send),
        AutomationsZiel::Parameter { plugin, .. } => k.geraete.iter().any(|g| &g.id == plugin),
        _ => true,
    }
}

/// Name eines Ziels für Unterspur und Menü: „Lautstärke“, „Send Hall“, „Serum 2 › Filter Cutoff“.
pub fn ziel_name(p: &Projekt, k: &Kanal, ziel: &AutomationsZiel, listen: &HashMap<String, Arc<Vec<ParamInfo>>>) -> String {
    match ziel {
        AutomationsZiel::Lautstaerke => "Lautstärke".into(),
        AutomationsZiel::Pan => "Pan".into(),
        AutomationsZiel::Stumm => "Stumm".into(),
        AutomationsZiel::Send { send } => {
            let bus = k.sends.iter().find(|x| &x.id == send).and_then(|x| p.bus(&x.ziel)).map(|b| crate::mixer::send_name(&b.name).to_string());
            format!("Send {}", bus.unwrap_or_else(|| "?".into()))
        }
        AutomationsZiel::Parameter { plugin, param } => {
            let Some(g) = k.geraete.iter().find(|g| &g.id == plugin) else { return format!("Parameter {param}") };
            let aus_liste = listen.get(plugin).and_then(|l| l.iter().find(|q| q.id == *param)).map(|q| q.name.clone());
            let name = aus_liste
                .or_else(|| g.parameter.iter().find(|q| q.id == *param).map(|q| q.name.clone()).filter(|n| !n.is_empty()))
                .or_else(|| g.makros.iter().find(|m| m.param_id == *param).map(|m| m.name.clone()))
                .unwrap_or_else(|| format!("Parameter {param}"));
            format!("{} › {name}", g.name)
        }
    }
}

/// Wert (normiert) als Text: „−4,8 dB“, „L18“, „stumm“, „62 %“.
pub fn wert_text(ziel: &AutomationsZiel, wert: f64) -> String {
    let s = ziel.skala();
    match s {
        Skala::Pegel => crate::widgets::db_text(crate::widgets::db_runden(s.natuerlich(wert))),
        Skala::Pan => crate::widgets::pan_text((s.natuerlich(wert) * 100.0).round() / 100.0),
        Skala::Schalter => if wert >= 0.5 { "stumm".into() } else { "hörbar".into() },
        Skala::Normiert => format!("{} %", crate::theme::zahl(wert * 100.0, 0)),
    }
}

/// Farben des Modusfelds wie in Logic: Read grün, Touch/Latch/Write rötlich, Aus grau.
/// (Fläche, Text)
pub fn modus_farben(m: AutomationsModus) -> (Color32, Color32) {
    match m {
        AutomationsModus::Aus => (crate::theme::ctl(), crate::theme::t_3()),
        AutomationsModus::Read => (crate::theme::auto_read_bg(), crate::theme::auto_read_fg()),
        _ => (crate::theme::auto_schreib_bg(), crate::theme::auto_schreib_fg()),
    }
}

/// Breite des Modusfelds im Spurkopf
pub const MODUSFELD_B: f32 = 54.0;

/// Kleines Auswahlfeld für den Automationsmodus (Spurkopf, Mixer): „Read ⌄“. Liefert die
/// `Response` des Felds (Name für Tests: „Automation: Read“).
pub fn modusfeld(ui: &mut Ui, rect: Rect, id: Id, modus: &mut AutomationsModus) -> Response {
    modusfeld_mit(ui, rect, id, modus, None)
}

/// Wie [`modusfeld`], für den Kanalzug im Mixer: Das Menü nennt zusätzlich, wie viele Kurven
/// der Kanal hat, und kann sie löschen. Busse und Master haben keine Unterspuren im
/// Arrangement; ihre aufgezeichnete Automation ließe sich sonst nicht entfernen.
pub fn modusfeld_kanal(ui: &mut Ui, rect: Rect, id: Id, automation: &mut osynth_modell::Automation) -> Response {
    let osynth_modell::Automation { modus, kurven } = automation;
    modusfeld_mit(ui, rect, id, modus, Some(kurven))
}

fn modusfeld_mit(ui: &mut Ui, rect: Rect, id: Id, modus: &mut AutomationsModus, mut kurven: Option<&mut Vec<osynth_modell::Kurve>>) -> Response {
    let resp = ui.interact(rect, id, egui::Sense::click());
    let m = *modus;
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("Automation: {}", m.name())));
    let (flaeche, text) = modus_farben(m);
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let z = crate::theme::Zustand::von(&resp).an(offen);
    let flaeche = if m == AutomationsModus::Aus {
        crate::theme::knopf_farben(crate::theme::Knopf::Normal, z).0.unwrap_or(flaeche)
    } else {
        crate::theme::farbe_im_zustand(flaeche, z)
    };
    let text = if m == AutomationsModus::Aus && (z.hover || z.an) { crate::theme::t() } else { text };
    let p = ui.painter();
    p.rect_filled(rect, crate::theme::ecke_m(), flaeche);
    // Text und Pfeil zusammen mittig
    let font = crate::theme::schrift_medium(crate::theme::FS_KLEIN);
    let tb = crate::widgets::textbreite(ui, m.name(), font.clone());
    let gesamt = tb + crate::theme::abstand::XS + 6.0;
    let x = (rect.center().x - gesamt / 2.0).round();
    p.text(pos2(x, rect.center().y), Align2::LEFT_CENTER, m.name(), font, text);
    chevron(p, pos2(x + tb + crate::theme::abstand::XS + 3.0, rect.center().y + 0.5), text);
    let resp = resp.on_hover_text("Automationsmodus des Kanals");
    egui::Popup::menu(&resp).frame(crate::malen::menue_rahmen()).gap(4.0).show(|ui| {
        ui.set_width(190.0);
        crate::malen::menue_titel(ui, "Automation");
        for wahl in AutomationsModus::ALLE {
            let haken = if wahl == *modus { crate::malen::HAKEN } else { "" };
            let hinweis = match wahl {
                AutomationsModus::Aus => "Kurven wirken nicht",
                AutomationsModus::Read => "Kurven abspielen",
                AutomationsModus::Touch => "schreibt, solange ein Regler gehalten wird",
                AutomationsModus::Latch => "hält den letzten Wert bis Stop",
                AutomationsModus::Write => "überschreibt ab Start",
            };
            if crate::malen::menue_eintrag(ui, wahl.name(), haken, true).on_hover_text(hinweis).clicked() {
                *modus = wahl;
                ui.close();
            }
        }
        if let Some(kurven) = kurven.as_deref_mut() {
            crate::malen::menue_trenner(ui);
            let n = kurven.iter().filter(|k| !k.punkte.is_empty()).count();
            let text = match n {
                0 => "Keine Kurven auf diesem Kanal".to_string(),
                1 => "1 Kurve löschen".to_string(),
                n => format!("{n} Kurven löschen"),
            };
            if crate::malen::menue_eintrag(ui, &text, "", n > 0).clicked() {
                kurven.clear();
                ui.close();
            }
        }
    });
    resp
}

/// Kleiner Pfeil nach unten (wie die Auswahlfelder in F), Mitte bei `m`.
pub(crate) fn chevron(p: &egui::Painter, m: egui::Pos2, farbe: Color32) {
    let s = egui::Stroke::new(1.3, farbe);
    p.line_segment([pos2(m.x - 3.0, m.y - 1.5), pos2(m.x, m.y + 1.5)], s);
    p.line_segment([pos2(m.x, m.y + 1.5), pos2(m.x + 3.0, m.y - 1.5)], s);
}

// ---------------------------------------------------------------------------
// Tafel: was Regler und Automation in einem Bild austauschen
// ---------------------------------------------------------------------------

#[derive(Default)]
pub struct Tafel {
    /// Kurvenwert an der Abspielposition (normiert) je (Kanal, Ziel), wo eine Kurve wirkt und
    /// der Regler nicht gehalten wird
    anzeige: HashMap<(String, AutomationsZiel), f64>,
    /// Kanal je Plugin (Makroregler kennen nur ihr Plugin)
    plugin_kanal: HashMap<String, String>,
    ereignisse: Vec<ReglerEreignis>,
    /// Parameterlisten der Plugins (für Namen und das Menü der Unterspuren)
    pub param_listen: HashMap<String, Arc<Vec<ParamInfo>>>,
    /// Plugins, deren Parameterliste gebraucht wird (füllt `Zustand::bild_anfang`)
    pub param_wunsch: Vec<String>,
}

pub fn tafel(ctx: &egui::Context) -> Arc<Mutex<Tafel>> {
    ctx.data_mut(|d| d.get_temp_mut_or_default::<Arc<Mutex<Tafel>>>(Id::unique("automation-tafel")).clone())
}

/// Anbindung der Regler. Muster an jedem Regler:
/// ```ignore
/// let gezeigt = regler::zeigen(ctx, kanal_id, &ziel, kanal.lautstaerke_db);
/// let mut wert = gezeigt;
/// let resp = fader(…, &mut wert, …);
/// regler::bedient(ctx, &resp, kanal_id, &ziel, gezeigt, wert, &mut kanal.lautstaerke_db);
/// ```
pub mod regler {
    use super::*;

    /// Wert, den der Regler zeigt (natürliche Einheit des Ziels): bei wirksamer Kurve deren
    /// Wert an der Abspielposition, sonst der feste Wert `modell`.
    pub fn zeigen(ctx: &egui::Context, kanal: &str, ziel: &AutomationsZiel, modell: f64) -> f64 {
        let t = tafel(ctx);
        let t = t.lock().unwrap_or_else(|e| e.into_inner());
        match t.anzeige.get(&(kanal.to_string(), ziel.clone())) {
            Some(w) => {
                let nat = ziel.skala().natuerlich(*w);
                match ziel.skala() {
                    Skala::Pegel => crate::widgets::db_runden(nat),
                    Skala::Pan => (nat * 100.0).round() / 100.0,
                    _ => nat,
                }
            }
            None => modell,
        }
    }

    pub fn zeigen_stumm(ctx: &egui::Context, kanal: &str, modell: bool) -> bool {
        zeigen(ctx, kanal, &AutomationsZiel::Stumm, if modell { 1.0 } else { 0.0 }) >= 0.5
    }

    /// Plugin-Parameter (Makroregler): normiert.
    pub fn zeigen_parameter(ctx: &egui::Context, plugin: &str, param: u32, modell: f64) -> f64 {
        let k = tafel(ctx).lock().unwrap_or_else(|e| e.into_inner()).plugin_kanal.get(plugin).cloned();
        match k {
            Some(k) => zeigen(ctx, &k, &AutomationsZiel::Parameter { plugin: plugin.to_string(), param }, modell),
            None => modell,
        }
    }

    fn melden(ctx: &egui::Context, e: ReglerEreignis) {
        tafel(ctx).lock().unwrap_or_else(|e| e.into_inner()).ereignisse.push(e);
    }

    /// Nach der Bedienung eines Reglers: `gezeigt` war sein Wert vor, `jetzt` nach diesem Bild
    /// (natürliche Einheit). Schreibt den festen Wert ins Modell, sobald der Regler gehalten
    /// oder bewegt wird, und meldet es der Automation.
    pub fn bedient(ctx: &egui::Context, resp: &Response, kanal: &str, ziel: &AutomationsZiel, gezeigt: f64, jetzt: f64, modell: &mut f64) {
        let gehalten = resp.is_pointer_button_down_on();
        let bewegt = jetzt != gezeigt;
        if gehalten || bewegt {
            // der feste Wert übernimmt den Stand des Reglers (beim Anfassen: den der Kurve)
            *modell = jetzt;
        }
        if gehalten {
            melden(ctx, ReglerEreignis::Gehalten { kanal: kanal.to_string(), ziel: ziel.clone() });
        }
        if bewegt {
            let s = ziel.skala();
            melden(ctx, ReglerEreignis::Wert { kanal: kanal.to_string(), ziel: ziel.clone(), wert: s.normiert(jetzt), vorher: Some(s.normiert(gezeigt)) });
        }
    }

    /// Stumm-Taste geklickt: `neu` ist der neue Zustand.
    pub fn stumm_geklickt(ctx: &egui::Context, kanal: &str, neu: bool) {
        let (w, v) = if neu { (1.0, 0.0) } else { (0.0, 1.0) };
        melden(ctx, ReglerEreignis::Wert { kanal: kanal.to_string(), ziel: AutomationsZiel::Stumm, wert: w, vorher: Some(v) });
    }

    /// Makroregler bedient (normiert). Das Modell schreibt die Geräte-Kette selbst.
    pub fn parameter_bedient(ctx: &egui::Context, resp: &Response, plugin: &str, param: u32, gezeigt: f64, jetzt: f64) {
        let Some(kanal) = tafel(ctx).lock().unwrap_or_else(|e| e.into_inner()).plugin_kanal.get(plugin).cloned() else { return };
        let ziel = AutomationsZiel::Parameter { plugin: plugin.to_string(), param };
        if resp.is_pointer_button_down_on() {
            melden(ctx, ReglerEreignis::Gehalten { kanal: kanal.clone(), ziel: ziel.clone() });
        }
        if jetzt != gezeigt {
            melden(ctx, ReglerEreignis::Wert { kanal, ziel, wert: jetzt, vorher: Some(gezeigt) });
        }
    }
}

// ---------------------------------------------------------------------------
// Zustand der App
// ---------------------------------------------------------------------------

/// Ein Wert aus dem Plugin gilt nur als Bewegung des Nutzers, wenn er so weit von der Kurve
/// abweicht (manche Plugins melden Werte zurück, die die Automation ihnen gerade gesetzt hat).
const ECHO_SCHWELLE: f64 = 0.02;

/// Was `app.rs` je Bild für die Automation tut: Anzeigewerte bereitstellen, Meldungen der
/// Regler und der Plugin-Fenster in die Aufzeichnung geben, „Halten“ an die Engine melden.
#[derive(Default)]
pub struct Zustand {
    aufzeichnung: Aufzeichnung,
    gemeldet: Vec<(String, AutomationsZiel)>,
    /// Meldungen aus Plugin-Fenstern, bis zum Ende des Bildes
    plugin: Vec<ReglerEreignis>,
}

fn plugin_ort(p: &Projekt, plugin_id: &str) -> Option<String> {
    p.plugins().find(|(_, g)| g.id == plugin_id).map(|(k, _)| k.to_string())
}

impl Zustand {
    /// `Ereignis::ParameterGeaendert` aus dem Plugin-Fenster. Vor dem Eintragen ins Modell
    /// aufrufen (der alte Wert im Modell ist der Wert vor der Bewegung).
    pub fn plugin_wert(&mut self, p: &Projekt, position: f64, plugin_id: &str, param_id: u32, wert: f64) {
        let Some(kid) = plugin_ort(p, plugin_id) else { return };
        let Some(k) = kanal(p, &kid) else { return };
        let ziel = AutomationsZiel::Parameter { plugin: plugin_id.to_string(), param: param_id };
        // Echo der eigenen Automation: kein Griff des Nutzers
        if !self.aufzeichnung.ist_gehalten(&kid, &ziel)
            && let Some(kurve) = k.automation.wert(&ziel, position)
            && (kurve - wert).abs() < ECHO_SCHWELLE
        {
            return;
        }
        let vorher = modellwert(k, &ziel);
        self.plugin.push(ReglerEreignis::Wert { kanal: kid, ziel, wert, vorher });
    }

    /// `Ereignis::ParameterGeste` aus dem Plugin-Fenster.
    pub fn plugin_geste(&mut self, p: &Projekt, plugin_id: &str, param_id: u32, beginn: bool) {
        let Some(kid) = plugin_ort(p, plugin_id) else { return };
        let ziel = AutomationsZiel::Parameter { plugin: plugin_id.to_string(), param: param_id };
        self.plugin.push(ReglerEreignis::Geste { kanal: kid, ziel, an: beginn });
    }

    /// Vor dem Zeichnen: Anzeigewerte der Kurven an der Abspielposition, Parameterlisten.
    pub fn bild_anfang(&mut self, ctx: &egui::Context, p: &Projekt, status: &Status, engine: Option<&Engine>) {
        let t = tafel(ctx);
        let mut t = t.lock().unwrap_or_else(|e| e.into_inner());
        t.anzeige.clear();
        t.plugin_kanal.clear();
        let alle = p.spuren.iter().map(|s| (s.id.as_str(), &s.kanal)).chain(p.busse.iter().map(|b| (b.id.as_str(), &b.kanal))).chain(std::iter::once((MASTER, &p.master)));
        for (id, k) in alle {
            for g in &k.geraete {
                t.plugin_kanal.insert(g.id.clone(), id.to_string());
            }
            if !k.automation.modus.liest() {
                continue;
            }
            for c in &k.automation.kurven {
                if self.aufzeichnung.ist_gehalten(id, &c.ziel) {
                    continue;
                }
                if let Some(w) = c.wert_bei(status.position) {
                    t.anzeige.insert((id.to_string(), c.ziel.clone()), w);
                }
            }
        }
        // Parameterlisten, die ein Menü angefragt hat (fragt den Plugin-Prozess, wie die Geräte-Kette)
        let wunsch = std::mem::take(&mut t.param_wunsch);
        for id in wunsch {
            if let Some(e) = engine
                // eigene Geräte (OSY-29) jedes Mal neu fragen: Beim EQ kommen Bänder dazu
                && (!t.param_listen.contains_key(&id) || e.geraet(&id).is_some())
            {
                let liste = e.plugin_parameter(&id);
                if !liste.is_empty() {
                    t.param_listen.insert(id, Arc::new(liste));
                }
            }
        }
        let Tafel { param_listen, plugin_kanal, .. } = &mut *t;
        param_listen.retain(|id, _| plugin_kanal.contains_key(id));
    }

    /// Nach dem Zeichnen: Meldungen der Regler verarbeiten, Punkte schreiben. Liefert die neue
    /// Liste für `Befehl::AutomationHalten`, wenn sie sich geändert hat.
    pub fn bild_ende(&mut self, ctx: &egui::Context, p: &mut Projekt, status: &Status) -> Option<Vec<(String, AutomationsZiel)>> {
        let mut ereignisse = std::mem::take(&mut tafel(ctx).lock().unwrap_or_else(|e| e.into_inner()).ereignisse);
        ereignisse.append(&mut self.plugin);
        // Kurven, deren Send oder Plugin es nicht mehr gibt, fallen weg
        for k in p.kanaele_mut() {
            if k.automation.kurven.iter().any(|c| !ziel_vorhanden(k, &c.ziel)) {
                let (sends, geraete) = (&k.sends, &k.geraete);
                k.automation.kurven.retain(|c| match &c.ziel {
                    AutomationsZiel::Send { send } => sends.iter().any(|x| &x.id == send),
                    AutomationsZiel::Parameter { plugin, .. } => geraete.iter().any(|g| &g.id == plugin),
                    _ => true,
                });
            }
        }
        self.aufzeichnung.schritt(p, status.spielt, status.position, ereignisse, Instant::now());
        let gehalten = self.aufzeichnung.gehalten();
        if gehalten != self.gemeldet {
            self.gemeldet = gehalten.clone();
            return Some(gehalten);
        }
        None
    }

    /// Schreibt die Aufzeichnung gerade? Dann bleibt der Rückgängig-Schritt offen.
    pub fn schreibt(&self) -> bool {
        self.aufzeichnung.schreibt()
    }

    /// Ziele, die gerade von Hand geführt werden (für Tests).
    pub fn gehalten(&self) -> Vec<(String, AutomationsZiel)> {
        self.aufzeichnung.gehalten()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die Pegel-Skala der Automation ist die Kennlinie des Faders: eine gerade Linie in der
    /// Unterspur ist eine gerade Fahrt des Faders.
    #[test]
    fn pegel_skala_wie_der_fader() {
        for i in 0..=200 {
            let w = i as f64 / 200.0;
            let a = Skala::Pegel.natuerlich(w);
            let b = crate::widgets::weg_zu_db(w as f32);
            assert!((a - b).abs() < 1e-3 || (a <= -143.0 && b <= -143.0), "Weg {w}: {a} dB (Modell) und {b} dB (Fader)");
            assert!((Skala::Pegel.normiert(b) - w).abs() < 1e-5);
        }
        assert_eq!(osynth_modell::automation::PEGEL_MAX_DB, crate::widgets::FADER_MAX_DB);
        assert_eq!(osynth_modell::automation::PEGEL_BODEN_DB, crate::widgets::FADER_BODEN_DB);
        assert_eq!(osynth_modell::automation::PEGEL_STILLE_DB, crate::widgets::STILLE_DB);
    }

    #[test]
    fn modellwerte() {
        let mut p = Projekt::neu("T", 120.0);
        let bus = p.bus_hinzufuegen("Hall Return").id.clone();
        let s = p.spur_hinzufuegen("Bass", osynth_modell::SpurArt::Midi);
        s.kanal.sends.push(osynth_modell::Send { id: "s1".into(), ziel: bus, pegel_db: -12.0, vor_fader: false, aus: false });
        let g = s.kanal.plugin_hinzufuegen(osynth_modell::PluginFormat::Clap, "x", "x", "Serum 2");
        g.parameter.push(osynth_modell::Parameter { id: 7, name: "Filter Cutoff".into(), wert: 0.25 });
        let pid = g.id.clone();
        let id = s.id.clone();
        let send = AutomationsZiel::Send { send: "s1".into() };
        let par = AutomationsZiel::Parameter { plugin: pid, param: 7 };
        let k = kanal_mut(&mut p, &id).unwrap();
        modellwert_setzen(k, &AutomationsZiel::Lautstaerke, Skala::Pegel.normiert(-6.0));
        assert_eq!(k.lautstaerke_db, -6.0);
        modellwert_setzen(k, &AutomationsZiel::Pan, 0.25);
        assert_eq!(k.pan, -0.5);
        modellwert_setzen(k, &AutomationsZiel::Stumm, 1.0);
        assert!(k.stumm);
        modellwert_setzen(k, &send, 0.0);
        assert_eq!(k.sends[0].pegel_db, crate::widgets::STILLE_DB);
        assert_eq!(modellwert(k, &par), Some(0.25));
        assert_eq!(modellwert(k, &AutomationsZiel::Send { send: "fehlt".into() }), None);
        assert!(!ziel_vorhanden(k, &AutomationsZiel::Send { send: "fehlt".into() }));
        let k = kanal(&p, &id).unwrap();
        let leer = HashMap::new();
        assert_eq!(ziel_name(&p, k, &send, &leer), "Send Hall");
        assert_eq!(ziel_name(&p, k, &par, &leer), "Serum 2 › Filter Cutoff");
        assert_eq!(wert_text(&AutomationsZiel::Lautstaerke, Skala::Pegel.normiert(-4.8)), "−4,8 dB");
        assert_eq!(wert_text(&par, 0.62), "62 %");
        assert_eq!(wert_text(&AutomationsZiel::Stumm, 1.0), "stumm");
        assert!(kanal(&p, MASTER).is_some());
    }

    #[test]
    fn q_des_kanal_eq_steht_in_der_zaehlung_des_programms() {
        use osynth_modell::{EQ_STAND_R521, EigenArt, EigenGeraet, EqGueteZaehlung, EqTyp, eq_param};
        let ctx = egui::Context::default();
        let mut k = Kanal::default();
        let pl = k.eigenes_geraet_hinzufuegen(EigenArt::KanalEq);
        let Some(EigenGeraet::KanalEq(e)) = &mut pl.eigen else { unreachable!() };
        e.band_anlegen(1000.0);
        e.band_anlegen(8000.0);
        let b = e.band_mut(1).unwrap();
        (b.typ, b.stand) = (EqTyp::HoehenRegal, EQ_STAND_R521);
        let plugin = pl.id.clone();
        let ziel = |platz: u8, k: u32| AutomationsZiel::Parameter { plugin: plugin.clone(), param: eq_param::band(platz, k) };
        let text = |ctx: &egui::Context, k: &Kanal, z: &AutomationsZiel, innen: f64| {
            let norm = eigen_bereich(k, z).unwrap().normiert(innen);
            wert_text_mit(z, norm, eigen_bereich_gezeigt(ctx, k, z))
        };
        // wie das Vorbild (Vorgabe): inneres Q 1/√2 heißt „1,00“
        crate::eigen::eq::guete_zaehlung_setzen(&ctx, EqGueteZaehlung::Vorbild);
        assert_eq!(text(&ctx, &k, &ziel(0, eq_param::Q), std::f64::consts::FRAC_1_SQRT_2), "1,00");
        assert_eq!(text(&ctx, &k, &ziel(0, eq_param::Q), 2.0), "2,83");
        // Shelf aus einem alten Projekt: die Zahl aus `anzeige_band`
        let alt = EqGueteZaehlung::Vorbild.anzeige_band(EqTyp::HoehenRegal, EQ_STAND_R521, 2.0);
        assert_eq!(text(&ctx, &k, &ziel(1, eq_param::Q), 2.0), format!("{alt:.2}").replace('.', ","));
        // eigene Zählung: die innere Zahl
        crate::eigen::eq::guete_zaehlung_setzen(&ctx, EqGueteZaehlung::Eigen);
        assert_eq!(text(&ctx, &k, &ziel(0, eq_param::Q), 2.0), "2,00");
        // andere Parameter bleiben, wie sie sind
        crate::eigen::eq::guete_zaehlung_setzen(&ctx, EqGueteZaehlung::Vorbild);
        assert_eq!(text(&ctx, &k, &ziel(0, eq_param::FREQUENZ), 1800.0), "1,80 kHz");
        assert_eq!(eigen_bereich_gezeigt(&ctx, &k, &ziel(0, eq_param::GAIN)), eigen_bereich(&k, &ziel(0, eq_param::GAIN)));
    }
}
