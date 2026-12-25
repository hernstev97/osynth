//! Reiter „Mixer“ (Version F, `.mixer`): Kanalzüge aller Spuren, dann Busse, dann Master;
//! rechts die Felder „Lautheit“ und „Ausgangsschutz“.
//!
//! Kanalzug von oben nach unten (Maße aus F): EQ-Vorschau, scrollbare Insert-Plätze (OSY-95,
//! ohne Obergrenze, darunter immer ein leerer Platz), Sends, Ausgang, Automation, Pan,
//! Fader-/Spitzenwert, Fader mit Skala und Pegel, M/S, Name in Spurfarbe.
//!
//! Bedienung (was F nicht zeigt, ist Logic nachgebaut und hier gesammelt änderbar):
//! * Insert: Klick öffnet das Fenster des Plugins bzw. des eigenen Geräts
//!   (`eigen::INSERT_EINFACHKLICK_OEFFNET`); beim Überfahren erscheint links der
//!   Umgehen-Knopf; Rechtsklick: Fenster, Umgehen, Entfernen. Ziehen verschiebt das Gerät in
//!   der Kette oder auf einen anderen Kanal (auch aufgeklappte Drum-Zeilen); mit Alt gezogen
//!   entsteht eine Kopie mit denselben Einstellungen inkl. fremdem Plugin-Zustand (OSY-96).
//!   Unter dem letzten Gerät steht immer ein leerer Platz (`+`, öffnet die Plugin-Suche);
//!   passen nicht alle in den Kanalzug, scrollt der Insert-Bereich mit dem Mausrad (OSY-95).
//!   Plugins (`PluginInfo`) lassen sich aus der Leiste auf Slots ziehen.
//! * Sends wie in Ableton (Stevens Entscheidung): je Return-Bus (`Bus.ist_return`) ein Regler
//!   auf jeder Spur und jedem Gruppen-Bus, beschriftet mit dem Busnamen. Ein `Send` im Modell
//!   entsteht erst, wenn der Regler bewegt wird (vorher −∞). Rechtsklick: vor/nach Fader, Aus,
//!   Zurücksetzen. Vor-Fader-Sends haben einen bernsteinfarbenen Bogen. Bis 2 Returns zwei
//!   Regler je Reihe wie in F, ab 3 Returns drei je Reihe, höchstens zwei Reihen; was nicht
//!   passt, liegt hinter „+N“.
//! * Bus als Return markieren: Rechtsklick auf den Busnamen; „+ Bus“ fragt Return- oder
//!   Gruppen-Bus.
//! * Ausgang: Klick öffnet die Auswahl (Master, Busse, neuer Bus). Schleifen sind gesperrt.
//! * Name: Klick wählt aus, Doppelklick benennt um, Rechtsklick: Farbe, Umbenennen; bei Bussen
//!   dazu „Bus löschen“ (OSY-12, Logic: Kontextmenü). Entf löscht einen ausgewählten Bus, wenn
//!   der Mixer den Fokus hat ([`ENTF_LOESCHT_BUS`]). Was auf den Bus zeigt, fällt zurück:
//!   Ausgänge auf den Master, Sends und Sidechain-Quellen verschwinden. Strg+Z holt alles zurück.
//! * Spitzenwert (rechts neben dem Faderwert): Klick setzt ihn zurück.
use crate::geraete;
use crate::lautheit;
use crate::malen;
use crate::theme;
use crate::widgets::{self, ReglerStil, Schalter};
use crate::zustand::Auswahl;
use eframe::egui::{self, Align2, Id, Rect, Sense, Ui, pos2, vec2};
use osynth_engine::{Engine, PluginZustand, Status};
use osynth_modell::{Ausgang, Bus, Kanal, Projekt, Send, SpurArt};
use std::collections::{HashMap, HashSet};
use std::time::Duration;

/// Welcher Kanal gemeint ist.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum KanalId {
    Spur(String),
    /// Eigener Zeilen-Kanal eines Drum-Kits (OSY-91)
    KitZeile { spur: String, klang: String },
    /// Zusätzlicher Ausgangskanal eines Multi-Out-Instruments (OSY-34)
    NebenAusgang { spur: String, ausgang: String },
    Bus(String),
    Master,
}

impl KanalId {
    /// ID wie in `Status.pegel` („master“ für den Master)
    pub fn pegel_id(&self) -> &str {
        match self {
            KanalId::Spur(id) | KanalId::Bus(id) => id,
            KanalId::KitZeile { klang, .. } => klang,
            KanalId::NebenAusgang { ausgang, .. } => ausgang,
            KanalId::Master => "master",
        }
    }

    /// Aus der gemeinsamen Auswahl: Drum-Kit-Zeile, Multi-Out-Ausgang, Spur, sonst Bus (`"master"` = Master).
    pub fn aus_auswahl(a: &Auswahl) -> Option<KanalId> {
        if let Some((spur, klang)) = &a.kit_zeile {
            return Some(KanalId::KitZeile { spur: spur.clone(), klang: klang.clone() });
        }
        if let Some((spur, ausgang)) = &a.neben_ausgang {
            return Some(KanalId::NebenAusgang { spur: spur.clone(), ausgang: ausgang.clone() });
        }
        if let Some(s) = &a.spur {
            return Some(KanalId::Spur(s.clone()));
        }
        match a.bus.as_deref() {
            Some("master") => Some(KanalId::Master),
            Some(b) => Some(KanalId::Bus(b.to_string())),
            None => None,
        }
    }

    /// In die gemeinsame Auswahl schreiben (Spur und Bus schließen sich aus; eine Drum-Kit-Zeile
    /// oder ein Multi-Out-Ausgang behält die Eltern-Spur ausgewählt, damit Live-MIDI weiter spielt).
    pub fn auswaehlen(&self, a: &mut Auswahl) {
        match self {
            KanalId::Spur(id) => a.spur_setzen(id.clone()),
            KanalId::KitZeile { spur, klang } => {
                a.spur = Some(spur.clone());
                a.spuren = vec![spur.clone()];
                a.bus = None;
                a.kit_zeile = Some((spur.clone(), klang.clone()));
                a.neben_ausgang = None;
            }
            KanalId::NebenAusgang { spur, ausgang } => {
                a.spur = Some(spur.clone());
                a.spuren = vec![spur.clone()];
                a.bus = None;
                a.kit_zeile = None;
                a.neben_ausgang = Some((spur.clone(), ausgang.clone()));
            }
            KanalId::Bus(id) => {
                a.spur = None;
                a.spuren.clear();
                a.bus = Some(id.clone());
                a.kit_zeile = None;
                a.neben_ausgang = None;
            }
            KanalId::Master => {
                a.spur = None;
                a.spuren.clear();
                a.bus = Some("master".into());
                a.kit_zeile = None;
                a.neben_ausgang = None;
            }
        }
    }

    pub fn ist_ausgewaehlt(&self, a: &Auswahl) -> bool {
        match self {
            KanalId::Spur(id) => a.kit_zeile.is_none() && a.neben_ausgang.is_none() && a.spur.as_deref() == Some(id.as_str()),
            KanalId::KitZeile { spur, klang } => a.kit_zeile.as_ref().is_some_and(|(s, k)| s == spur && k == klang),
            KanalId::NebenAusgang { spur, ausgang } => a.neben_ausgang.as_ref().is_some_and(|(s, x)| s == spur && x == ausgang),
            KanalId::Bus(id) => a.spur.is_none() && a.kit_zeile.is_none() && a.neben_ausgang.is_none() && a.bus.as_deref() == Some(id.as_str()),
            KanalId::Master => a.spur.is_none() && a.kit_zeile.is_none() && a.neben_ausgang.is_none() && a.bus.as_deref() == Some("master"),
        }
    }
}

pub fn kanal<'a>(p: &'a Projekt, k: &KanalId) -> Option<&'a Kanal> {
    match k {
        KanalId::Spur(id) => p.spur(id).map(|s| &s.kanal),
        KanalId::KitZeile { spur, klang } => p.kit_klang(spur, klang).map(|k| &k.kanal),
        KanalId::NebenAusgang { spur, ausgang } => p.neben_ausgang(spur, ausgang).map(|a| &a.kanal),
        KanalId::Bus(id) => p.bus(id).map(|b| &b.kanal),
        KanalId::Master => Some(&p.master),
    }
}

pub fn kanal_mut<'a>(p: &'a mut Projekt, k: &KanalId) -> Option<&'a mut Kanal> {
    match k {
        KanalId::Spur(id) => p.spur_mut(id).map(|s| &mut s.kanal),
        KanalId::KitZeile { spur, klang } => p.kit_klang_mut(spur, klang).map(|k| &mut k.kanal),
        KanalId::NebenAusgang { spur, ausgang } => p.neben_ausgang_mut(spur, ausgang).map(|a| &mut a.kanal),
        KanalId::Bus(id) => p.busse.iter_mut().find(|b| &b.id == id).map(|b| &mut b.kanal),
        KanalId::Master => Some(&mut p.master),
    }
}

// ---------------------------------------------------------------------------
// Routing: Busse, Schleifen
// ---------------------------------------------------------------------------

/// Kanten zwischen Bussen (Ausgang und Sends): Bus-ID → Ziel-Bus-IDs.
pub fn bus_kanten(p: &Projekt) -> HashMap<String, Vec<String>> {
    p.busse
        .iter()
        .map(|b| {
            let mut ziele: Vec<String> = b.kanal.sends.iter().map(|s| s.ziel.clone()).collect();
            if let Ausgang::Bus(z) = &b.kanal.ausgang {
                ziele.push(z.clone());
            }
            (b.id.clone(), ziele)
        })
        .collect()
}

/// Führt ein Weg von `von` nach `nach`?
pub fn erreicht(kanten: &HashMap<String, Vec<String>>, von: &str, nach: &str) -> bool {
    let mut offen = vec![von];
    let mut gesehen = HashSet::new();
    while let Some(b) = offen.pop() {
        if b == nach {
            return true;
        }
        if gesehen.insert(b)
            && let Some(z) = kanten.get(b)
        {
            offen.extend(z.iter().map(String::as_str));
        }
    }
    false
}

/// Darf Kanal `k` auf Bus `ziel` geleitet werden (Ausgang oder Send), ohne Schleife?
pub fn ziel_erlaubt(kanten: &HashMap<String, Vec<String>>, k: &KanalId, ziel: &str) -> bool {
    match k {
        KanalId::Spur(_) | KanalId::KitZeile { .. } | KanalId::NebenAusgang { .. } => true,
        KanalId::Master => false,
        KanalId::Bus(id) => id != ziel && !erreicht(kanten, ziel, id),
    }
}

/// Return-Busse in Mixer-Reihenfolge: (ID, Name). Jeder Kanal hat dafür einen Send-Regler;
/// Returns selbst zeigen wie in F keine Sends.
pub fn returns(p: &Projekt) -> Vec<(String, String)> {
    p.busse.iter().filter(|b| b.ist_return).map(|b| (b.id.clone(), b.name.clone())).collect()
}

/// Art eines neuen Busses (Wortwahl nach Logic: Return für Hall/Delay, Gruppe zum Summieren).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BusArt {
    Gruppe,
    Return,
}

/// Neuen Gruppen-Bus anlegen („Bus 1“, „Bus 2“ …). Gibt die ID zurück.
pub fn bus_anlegen(p: &mut Projekt) -> String {
    bus_anlegen_als(p, BusArt::Gruppe)
}

/// Neuen Bus der Art `art` anlegen („Bus 1“ bzw. „Return 1“ …). Gibt die ID zurück.
pub fn bus_anlegen_als(p: &mut Projekt, art: BusArt) -> String {
    let wort = match art {
        BusArt::Gruppe => "Bus",
        BusArt::Return => "Return",
    };
    let mut n = p.busse.iter().filter(|b| b.ist_return == (art == BusArt::Return)).count() + 1;
    while p.busse.iter().any(|b| b.name == format!("{wort} {n}")) {
        n += 1;
    }
    let b = p.bus_hinzufuegen(&format!("{wort} {n}"));
    b.ist_return = art == BusArt::Return;
    b.id.clone()
}

/// Bus als Return markieren oder die Markierung aufheben. Beim Aufheben verschwinden die
/// Sends aller Kanäle auf diesen Bus (sie wären sonst unsichtbar, aber hörbar).
pub fn return_setzen(p: &mut Projekt, bus_id: &str, an: bool) {
    if let Some(b) = p.busse.iter_mut().find(|b| b.id == bus_id) {
        b.ist_return = an;
    }
    if !an {
        for s in p.spuren.iter_mut() {
            s.kanal.sends.retain(|x| x.ziel != bus_id);
            if let Some(kit) = &mut s.drumkit {
                for kl in &mut kit.klaenge {
                    kl.kanal.sends.retain(|x| x.ziel != bus_id);
                }
            }
            for na in &mut s.neben_ausgaenge {
                na.kanal.sends.retain(|x| x.ziel != bus_id);
            }
        }
        for b in p.busse.iter_mut() {
            b.kanal.sends.retain(|x| x.ziel != bus_id);
        }
        p.master.sends.retain(|x| x.ziel != bus_id);
    }
}

/// Entf löscht einen ausgewählten Bus (zusätzlich zum Kontextmenü). Leicht änderbare Stelle
/// (Frage an Steven im Bericht).
pub const ENTF_LOESCHT_BUS: bool = true;

/// Bus löschen (OSY-12): Ausgänge, die auf ihn zeigen, gehen auf den Master, Sends und
/// Sidechain-Quellen auf ihn verschwinden; war er ausgewählt, ist nichts mehr ausgewählt.
/// Gibt `true`, wenn es den Bus gab.
pub fn bus_loeschen(p: &mut Projekt, auswahl: &mut Auswahl, bus_id: &str) -> bool {
    let weg = p.bus_entfernen(bus_id).is_some();
    if weg && auswahl.bus.as_deref() == Some(bus_id) {
        auswahl.bus = None;
    }
    weg
}

/// Den ausgewählten Bus sofort löschen (nicht den Master). `true` = gelöscht. Die Taste Entf
/// geht seit af-41 über `bus_frage::entf` (mit Rückfrage, solange etwas auf den Bus geleitet ist).
pub fn ausgewaehlten_bus_loeschen(p: &mut Projekt, auswahl: &mut Auswahl) -> bool {
    if !ENTF_LOESCHT_BUS || auswahl.spur.is_some() {
        return false;
    }
    match auswahl.bus.clone() {
        Some(id) if id != "master" => bus_loeschen(p, auswahl, &id),
        _ => false,
    }
}

/// Send-Reihen im Mixer: (Spalten, Reihen, sichtbare Regler) bei `n` Returns.
pub fn send_raster(n: usize) -> (usize, usize, usize) {
    let spalten = if n <= 2 { 2 } else { 3 };
    let sichtbar = n.min(2 * spalten);
    let reihen = sichtbar.div_ceil(spalten).max(1);
    (spalten, reihen, sichtbar)
}

/// Inhalt des Ausgang-Menüs: Master und alle erlaubten Busse. Gibt `true` bei Änderung.
/// `busse` sind (ID, Name).
pub fn ausgang_menue(ui: &mut Ui, ausgang: &mut Ausgang, busse: &[Bus], erlaubt: &dyn Fn(&str) -> bool) -> bool {
    let liste: Vec<(&str, &str)> = busse.iter().map(|b| (b.id.as_str(), b.name.as_str())).collect();
    ausgang_menue_liste(ui, ausgang, &liste, erlaubt)
}

fn ausgang_menue_liste(ui: &mut Ui, ausgang: &mut Ausgang, busse: &[(&str, &str)], erlaubt: &dyn Fn(&str) -> bool) -> bool {
    let mut geaendert = false;
    malen::menue_buendig(ui);
    if malen::menue_eintrag(ui, "Master", if *ausgang == Ausgang::Master { malen::HAKEN } else { "" }, true).clicked() {
        *ausgang = Ausgang::Master;
        geaendert = true;
        ui.close();
    }
    if !busse.is_empty() {
        malen::menue_trenner(ui);
    }
    for (id, name) in busse {
        let an = matches!(ausgang, Ausgang::Bus(b) if b == id);
        let ok = erlaubt(id);
        let r = malen::menue_eintrag(ui, name, if an { malen::HAKEN } else { "" }, ok);
        let r = if ok { r } else { r.on_hover_text("Würde eine Schleife bilden") };
        if r.clicked() {
            *ausgang = Ausgang::Bus(id.to_string());
            geaendert = true;
            ui.close();
        }
    }
    geaendert
}

/// Text für die Kopfzeile des unteren Bereichs: „8 Kanäle · 4 Busse · Master“.
pub fn kopf_info(p: &Projekt) -> String {
    let k = p.spuren.len();
    let b = p.busse.len();
    format!(
        "{k} {} · {b} {} · Master",
        if k == 1 { "Kanal" } else { "Kanäle" },
        if b == 1 { "Bus" } else { "Busse" }
    )
}

/// Rechter Teil der Kopfzeile im Reiter Mixer (F: „+ Bus“). Für die Kopfzeile von C1.
/// Klick fragt „Return-Bus“ oder „Gruppen-Bus“. Gibt die ID des neuen Busses zurück.
pub fn kopf_rechts(ui: &mut Ui, projekt: &mut Projekt) -> Option<String> {
    let teile = [widgets::GrpTeil::icon(widgets::Icon::Plus, "Bus")];
    let (k, resp) = widgets::gruppe(ui, Id::unique("mixer-bus-neu"), &teile, true);
    let mut neu = None;
    if k.is_some() {
        egui::Popup::toggle_id(ui.ctx(), egui::Popup::default_response_id(&resp));
    }
    egui::Popup::from_response(&resp)
        .kind(egui::PopupKind::Menu)
        .frame(malen::menue_rahmen())
        .gap(theme::abstand::XS)
        .layout(egui::Layout::top_down_justified(egui::Align::Min))
        .open_memory(None)
        .align(egui::RectAlign::BOTTOM_END)
        .show(|ui| {
            if let Some(art) = bus_art_menue(ui) {
                neu = Some(bus_anlegen_als(projekt, art));
                ui.close();
            }
        });
    neu
}

/// Menüeinträge „Return-Bus“ / „Gruppen-Bus“.
fn bus_art_menue(ui: &mut Ui) -> Option<BusArt> {
    let mut art = None;
    malen::menue_buendig(ui);
    if malen::menue_eintrag(ui, "Return-Bus", "", true).on_hover_text("Für Hall, Delay …: jeder Kanal bekommt einen Send-Regler").clicked() {
        art = Some(BusArt::Return);
    }
    if malen::menue_eintrag(ui, "Gruppen-Bus", "", true).on_hover_text("Kanäle zusammenfassen: über den Ausgang eines Kanals wählen").clicked() {
        art = Some(BusArt::Gruppe);
    }
    art
}

// ---------------------------------------------------------------------------
// Mixer
// ---------------------------------------------------------------------------

/// Kanalzugbreite (F: 104, Master 118)
const ZUG_B: f32 = theme::KANAL_B;
const MASTER_B: f32 = 118.0;
/// Felder rechts (Lautheit, Ausgangsschutz): je flex 1, höchstens 330
const FELD_MAX_B: f32 = 330.0;
const FELD_MIN_B: f32 = 250.0;
/// So schmal dürfen die Felder werden, wenn dadurch alle Kanalzüge ohne Scrollen passen (OSY-50)
const FELD_KNAPP_B: f32 = 220.0;

/// Breite des Bereichs der Kanalzüge (links vom Master) bei `breite` für den ganzen Mixer und
/// `n` Kanalzügen (OSY-50). Passen alle Kanalzüge (notfalls mit schmaleren Feldern rechts), so
/// breit wie nötig. Sonst wird gescrollt, und der Sichtbereich umfasst ganze Kanalzüge: Am
/// Master steht nie ein halber Kanal, ganz nach rechts gescrollt ist der letzte ganz sichtbar.
pub fn zuege_breite(breite: f32, n: usize) -> f32 {
    let zuege_b = n as f32 * ZUG_B;
    let felder = |b: f32| 2.0 * b + 6.0 + 16.0;
    let platz = breite - MASTER_B;
    if n == 0 || zuege_b + felder(FELD_KNAPP_B) <= platz {
        return zuege_b;
    }
    let roh = (platz - felder(FELD_MIN_B)).max(ZUG_B);
    ((roh / ZUG_B).floor() * ZUG_B).clamp(ZUG_B.min(zuege_b), zuege_b.max(ZUG_B))
}

// ---------------------------------------------------------------------------
// Inserts: Plätze, Scrollen (OSY-95), Verschieben und Alt-Kopieren (OSY-96)
// ---------------------------------------------------------------------------

/// Maße der Insert-Plätze im Kanalzug (Designsystem: `H_XS` + `abstand::XS`).
const SLOT_H: f32 = theme::H_XS;
const SLOT_LUECKE: f32 = theme::abstand::XS;
const SLOT_SCHRITT: f32 = SLOT_H + SLOT_LUECKE;
/// Dezente Hinweisstreifen über und unter den sichtbaren Plätzen, wenn mehr oben/unten liegt.
const HINWEIS_OBEN_H: f32 = theme::abstand::S;
const HINWEIS_UNTEN_H: f32 = theme::abstand::S;
/// Abstand beim Auto-Scrollen während des Ziehens am oberen/unteren Rand (Sekunden).
const AUTO_SCROLL_S: f64 = 0.22;
/// Mindestweg in Punkten, bevor ein Druck auf einen Insert als Ziehen gilt (sonst normaler Klick).
pub const ZIEH_SCHWELLE: f32 = 4.0;

/// OSY-95: Beim Einfügen in den untersten sichtbaren leeren Platz automatisch einen Platz weiter
/// scrollen, damit der neue leere Platz darunter sofort sichtbar bleibt (wie in Logic).
/// Leicht änderbare Stelle (Frage an Steven im Bericht).
pub const INSERT_AUTO_SCROLL: bool = true;

/// OSY-96: Audio-Effekte bleiben hinter dem Instrument am Anfang der Kette (wie in Logic, wo
/// der Instrument-Platz über den Audio-FX liegt). Leicht änderbare Stelle.
pub const EFFEKTE_HINTER_INSTRUMENT: bool = true;

fn slots_hoehe(sichtbar: usize) -> f32 {
    let s = sichtbar.max(1);
    s as f32 * SLOT_H + (s - 1) as f32 * SLOT_LUECKE
}

/// Gesamtzahl logischer Insert-Plätze eines Kanals (alle Geräte plus immer ein leerer „+“-Platz
/// darunter, außer der Kanal ist komplett eingefroren; mindestens `sichtbar`).
fn insert_gesamt(kanal: &Kanal, eingefroren_voll: bool, sichtbar: usize) -> usize {
    let bedarf = if eingefroren_voll { kanal.geraete.len() } else { kanal.geraete.len() + 1 };
    bedarf.max(sichtbar)
}

/// Auftrag zum Kopieren eines laufenden fremden Plugins (Alt+Ziehen, OSY-96): `App` holt erst
/// den aktuellen Zustand aus dem Plugin-Prozess und legt danach die Kopie an.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertKopieAuftrag {
    pub quelle: KanalId,
    pub plugin_id: String,
    pub ziel: KanalId,
    pub vor: usize,
    /// Sichtbare Insert-Plätze im Mixer (0 = Scroll-Versatz nicht anpassen, z. B. aus Geräte-Kette).
    pub sichtbar: usize,
}

/// Auftrag zum Entfernen oder Ersetzen eines Plugins (OSY-120): Läuft ein fremdes Plugin,
/// holt `App` zuerst seinen aktuellen Zustand und übernimmt ihn in den vorherigen Undo-Stand,
/// damit Strg+Z den Zustand mit wiederherstellt.
#[derive(Clone, Debug)]
pub struct InsertEntfernenAuftrag {
    pub kanal: KanalId,
    pub plugin_id: String,
    /// `None` = entfernen, `Some(info)` = an dieser Stelle durch `info` ersetzen
    pub ersetzen: Option<osynth_plugin_host::PluginInfo>,
}

fn insert_kopien_id() -> Id {
    Id::unique("osynth-mixer-insert-kopien")
}

fn insert_entfernen_id() -> Id {
    Id::unique("osynth-mixer-insert-entfernen")
}

fn insert_ziehen_id() -> Id {
    Id::unique("osynth-mixer-insert-ziehen")
}

fn insert_zug_sammler_id() -> Id {
    Id::unique("osynth-mixer-insert-sammler")
}

fn insert_scroll_id(salz: &str, pegel_id: &str) -> Id {
    Id::unique(("osynth-mixer-insert-scroll", salz, pegel_id))
}

/// Kopier-Auftrag für ein laufendes fremdes Plugin vormerken (`App` holt ihn nach dem Zeichnen ab).
pub fn insert_kopie_anfordern(ctx: &egui::Context, a: InsertKopieAuftrag) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<InsertKopieAuftrag>>(insert_kopien_id()).push(a);
    });
}

/// Vorgemerkte Kopier-Aufträge abholen.
pub fn insert_kopien_abholen(ctx: &egui::Context) -> Vec<InsertKopieAuftrag> {
    ctx.data_mut(|d| std::mem::take(d.get_temp_mut_or_default::<Vec<InsertKopieAuftrag>>(insert_kopien_id())))
}

/// Entfernen/Ersetzen eines Plugins vormerken (OSY-120; `App` holt es ab und sichert ggf. erst
/// den laufenden Plugin-Zustand fürs Rückgängig).
pub fn insert_entfernen_anfordern(ctx: &egui::Context, a: InsertEntfernenAuftrag) {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Vec<InsertEntfernenAuftrag>>(insert_entfernen_id()).push(a);
    });
    ctx.request_repaint();
}

/// Vorgemerkte Entfernen/Ersetzen-Aufträge abholen.
pub fn insert_entfernen_abholen(ctx: &egui::Context) -> Vec<InsertEntfernenAuftrag> {
    ctx.data_mut(|d| std::mem::take(d.get_temp_mut_or_default::<Vec<InsertEntfernenAuftrag>>(insert_entfernen_id())))
}

/// Entfernen oder Ersetzen eines Plugins im Modell ausführen (OSY-120). Liefert bei Ersetzen die
/// neue Instanz-ID.
pub fn insert_entfernen_oder_ersetzen(p: &mut Projekt, a: &InsertEntfernenAuftrag) -> Option<String> {
    let k = kanal_mut(p, &a.kanal)?;
    let idx = k.geraete.iter().position(|g| g.id == a.plugin_id)?;
    k.geraete.remove(idx);
    if let Some(info) = &a.ersetzen {
        let an = if info.instrument { 0 } else { idx.min(k.geraete.len()) };
        let id = geraete::plugin_einfuegen(k, info, Some(an));
        Some(id)
    } else {
        None
    }
}

/// Laufenden Insert-Zug und vorgemerkte Aufträge verwerfen (Projektwechsel, OSY-96/OSY-120).
pub fn insert_zustand_zuruecksetzen(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<InsertZiehen>(insert_ziehen_id());
        d.remove::<Vec<InsertKopieAuftrag>>(insert_kopien_id());
        d.remove::<Vec<InsertEntfernenAuftrag>>(insert_entfernen_id());
        d.remove::<InsertZugSammler>(insert_zug_sammler_id());
    });
}

/// Laufenden Insert-Zug per Esc abbrechen (OSY-96). Gibt `true` zurück, wenn gerade gezogen wurde.
pub fn insert_ziehen_abbrechen(ctx: &egui::Context) -> bool {
    ctx.data_mut(|d| {
        let Some(mut z) = d.get_temp::<InsertZiehen>(insert_ziehen_id()) else {
            return false;
        };
        if z.abgebrochen {
            return false;
        }
        z.abgebrochen = true;
        d.insert_temp(insert_ziehen_id(), z);
        true
    })
}

#[derive(Clone, Copy, Debug, Default)]
struct InsertScroll {
    erster: usize,
    rest: f32,
    auto_zeit: f64,
}

fn insert_scroll_lesen(ctx: &egui::Context, salz: &str, pegel_id: &str) -> InsertScroll {
    ctx.data(|d| d.get_temp(insert_scroll_id(salz, pegel_id))).unwrap_or_default()
}

fn insert_scroll_setzen(ctx: &egui::Context, salz: &str, pegel_id: &str, z: InsertScroll) {
    ctx.data_mut(|d| d.insert_temp(insert_scroll_id(salz, pegel_id), z));
}

/// Aktueller Scroll-Versatz (Index des obersten sichtbaren Insert-Platzes) eines Kanals im Mixer.
pub fn insert_scroll_versatz(ctx: &egui::Context, pegel_id: &str) -> usize {
    insert_scroll_lesen(ctx, "", pegel_id).erster
}

/// Scroll-Versatz eines Kanals im Mixer vorgeben (Tests, Bildvorschau).
pub fn insert_scroll_setzen_fuer(ctx: &egui::Context, pegel_id: &str, erster: usize) {
    insert_scroll_setzen(ctx, "", pegel_id, InsertScroll { erster, rest: 0.0, auto_zeit: 0.0 });
}

/// Scroll-Versatz eines Kanals im Mixer so anpassen, dass der Platz `index` sichtbar liegt.
pub fn insert_scroll_zeigen(ctx: &egui::Context, pegel_id: &str, index: usize, sichtbar: usize) {
    if sichtbar == 0 {
        return;
    }
    let mut z = insert_scroll_lesen(ctx, "", pegel_id);
    if index < z.erster {
        z.erster = index;
        z.rest = 0.0;
    } else if index >= z.erster + sichtbar {
        z.erster = (index + 1).saturating_sub(sichtbar);
        z.rest = 0.0;
    }
    insert_scroll_setzen(ctx, "", pegel_id, z);
}

#[derive(Clone, Debug, PartialEq)]
struct InsertZiehen {
    quelle: KanalId,
    von: usize,
    plugin_id: String,
    name: String,
    instrument: bool,
    /// Mit Esc abgebrochen: erst bei Maustaste los endgültig verwerfen, damit Ziehen nicht neu anläuft.
    abgebrochen: bool,
}

#[derive(Clone, Debug)]
struct InsertAblage {
    ziel: KanalId,
    vor: usize,
    linie_x0: f32,
    linie_x1: f32,
    linie_y: f32,
    sichtbar: usize,
}

/// Gemeinsamer Bild-Sammler für Insert-Ziehen über Inspektor und Mixer hinweg (OSY-119/OSY-120).
#[derive(Clone, Default)]
struct InsertZugSammler {
    aktiv: bool,
    neuer_zug: Option<InsertZiehen>,
    ziel: Option<InsertAblage>,
    verboten: bool,
}

/// Zu Beginn eines Bildes in `App::zeichnen` aufrufen, damit Inspektor und Mixer einen gemeinsamen
/// Insert-Zug teilen (man kann Plugins zwischen Inspektor und Mixer ziehen).
pub fn insert_zug_rahmen_start(ctx: &egui::Context, projekt: &Projekt) {
    let (gedrueckt, losgelassen, esc) = ctx.input(|i| (i.pointer.primary_down(), i.pointer.primary_released() || i.pointer.any_released(), i.key_pressed(egui::Key::Escape)));
    let mut ziehen_roh: Option<InsertZiehen> = ctx.data(|d| d.get_temp(insert_ziehen_id()));
    if let Some(ref mut z) = ziehen_roh {
        let quelle_da = kanal(projekt, &z.quelle).and_then(|k| k.geraete.get(z.von)).is_some_and(|g| g.id == z.plugin_id);
        if !quelle_da || (!gedrueckt && !losgelassen) {
            ctx.data_mut(|d| d.remove::<InsertZiehen>(insert_ziehen_id()));
        } else if esc {
            z.abgebrochen = true;
            ctx.data_mut(|d| d.insert_temp(insert_ziehen_id(), z.clone()));
        } else if z.abgebrochen && losgelassen {
            ctx.data_mut(|d| d.remove::<InsertZiehen>(insert_ziehen_id()));
        }
    }
    ctx.data_mut(|d| {
        d.insert_temp(insert_zug_sammler_id(), InsertZugSammler { aktiv: true, ..Default::default() });
    });
}

fn insert_zug_melden(ctx: &egui::Context, neuer_zug: Option<InsertZiehen>, ziel: Option<InsertAblage>, verboten: bool) {
    ctx.data_mut(|d| {
        let s = d.get_temp_mut_or_default::<InsertZugSammler>(insert_zug_sammler_id());
        if let Some(z) = neuer_zug {
            s.neuer_zug = Some(z);
        }
        if let Some(a) = ziel {
            s.ziel = Some(a);
        }
        s.verboten |= verboten;
    });
}

pub fn insert_zug_rahmen_aktiv(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<InsertZugSammler>(insert_zug_sammler_id())).is_some_and(|s| s.aktiv)
}

/// Am Ende des Bildes nach Inspektor und Mixer aufrufen: zeichnet Einfügelinie und schwebenden
/// Zug-Chip und führt Verschieben/Kopieren beim Loslassen aus.
pub fn insert_zug_rahmen_ende(ctx: &egui::Context, projekt: &mut Projekt, status: &Status) {
    let sammler = ctx.data_mut(|d| d.remove_temp::<InsertZugSammler>(insert_zug_sammler_id())).unwrap_or_default();
    let (zeiger, losgelassen, kopieren) = ctx.input(|i| (i.pointer.latest_pos(), i.pointer.primary_released() || i.pointer.any_released(), i.modifiers.alt));
    let ziehen_roh: Option<InsertZiehen> = ctx.data(|d| d.get_temp(insert_ziehen_id()));
    let ziehen_aktiv = ziehen_roh.as_ref().filter(|z| !z.abgebrochen);

    if let Some(z) = ziehen_aktiv {
        if losgelassen {
            ctx.data_mut(|d| d.remove::<InsertZiehen>(insert_ziehen_id()));
            if let Some(abl) = sammler.ziel {
                if kopieren {
                    let fremd_laeuft = kanal(projekt, &z.quelle)
                        .and_then(|k| k.geraete.get(z.von))
                        .is_some_and(|g| g.eigen.is_none() && status.plugins.iter().any(|(pid, st)| pid == &g.id && *st == PluginZustand::Laeuft));
                    if fremd_laeuft {
                        insert_kopie_anfordern(
                            ctx,
                            InsertKopieAuftrag {
                                quelle: z.quelle.clone(),
                                plugin_id: z.plugin_id.clone(),
                                ziel: abl.ziel.clone(),
                                vor: abl.vor,
                                sichtbar: abl.sichtbar,
                            },
                        );
                    } else if let Some((_, idx)) = insert_kopieren(projekt, &z.quelle, &z.plugin_id, &abl.ziel, abl.vor) {
                        insert_scroll_zeigen(ctx, abl.ziel.pegel_id(), idx, abl.sichtbar);
                    }
                } else if let Some(idx) = insert_verschieben(projekt, &z.quelle, z.von, &abl.ziel, abl.vor) {
                    insert_scroll_zeigen(ctx, abl.ziel.pegel_id(), idx, abl.sichtbar);
                }
            }
        } else {
            let cursor = if sammler.verboten && sammler.ziel.is_none() {
                egui::CursorIcon::NotAllowed
            } else if kopieren {
                egui::CursorIcon::Copy
            } else {
                egui::CursorIcon::Grabbing
            };
            ctx.set_cursor_icon(cursor);
            let fg = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, Id::unique("osynth-mixer-insert-drag")));
            if let Some(abl) = &sammler.ziel {
                crate::spuren::einfuegelinie(&fg, abl.linie_x0, abl.linie_x1, abl.linie_y);
            }
            if let Some(pos) = zeiger {
                let ppp = fg.pixels_per_point();
                let font = theme::schrift_medium(theme::FS_NEBEN);
                let plus_b = if kopieren { crate::malen::textbreite(&fg, "+ ", font.clone()) } else { 0.0 };
                let name_b = crate::malen::textbreite(&fg, &z.name, font.clone());
                let chip_b = (plus_b + name_b + theme::abstand::M * 2.0).clamp(56.0, 148.0);
                let cr = ctx.content_rect();
                let cx = (pos.x + 12.0).clamp(cr.left() + 4.0, (cr.right() - chip_b - 4.0).max(cr.left() + 4.0));
                let cy = (pos.y - SLOT_H * 0.5).clamp(cr.top() + 4.0, (cr.bottom() - SLOT_H - 4.0).max(cr.top() + 4.0));
                let chip = Rect::from_min_size(pos2(cx, cy), vec2(chip_b, SLOT_H));
                fg.rect_filled(chip, theme::ecke_m(), theme::head());
                let rand = if kopieren { theme::akzent() } else { theme::fenster_rand() };
                fg.rect_stroke(chip, theme::ecke_m(), theme::strich(ppp, rand), egui::StrokeKind::Inside);
                let mut tx = chip.left() + theme::abstand::M;
                if kopieren {
                    fg.text(pos2(tx, chip.center().y), Align2::LEFT_CENTER, "+", font.clone(), theme::akzent());
                    tx += plus_b;
                }
                widgets::text_gekuerzt(&fg, Rect::from_x_y_ranges(tx..=(chip.right() - theme::abstand::M).max(tx), chip.y_range()), Align2::LEFT_CENTER, &z.name, font, theme::t_hi());
            }
        }
    } else if ziehen_roh.is_none()
        && let Some(nz) = sammler.neuer_zug
    {
        ctx.data_mut(|d| d.insert_temp(insert_ziehen_id(), nz));
    }
}

/// Ist das Gerät `von` in `quelle` wegen Einfrieren (OSY-32) gesperrt?
fn insert_quelle_eingefroren(p: &Projekt, quelle: &KanalId, von: usize) -> bool {
    match quelle {
        KanalId::Spur(id) => p
            .spur(id)
            .is_some_and(|s| s.kanal.geraete.get(von).is_some_and(|g| s.geraet_eingefroren(g))),
        KanalId::KitZeile { spur, .. } | KanalId::NebenAusgang { spur, .. } => p.spur(spur).is_some_and(|s| s.ist_eingefroren()),
        KanalId::Bus(_) | KanalId::Master => false,
    }
}

/// Darf ein Gerät (`instrument`) auf dem Ziel-Kanal abgelegt werden?
/// `ignoriere_plugin`: beim Verschieben die eigene ID, damit ein Instrument auf seiner Spur
/// nicht mit sich selbst kollidiert; beim Kopieren `None`.
pub fn insert_ziel_erlaubt(p: &Projekt, ziel: &KanalId, instrument: bool, ignoriere_plugin: Option<&str>) -> bool {
    match ziel {
        KanalId::Spur(id) => {
            let Some(s) = p.spur(id) else { return false };
            if s.ist_ordner_stapel() {
                return false;
            }
            if s.eingefroren.as_ref().is_some_and(|ef| ef.mit_effekten || instrument) {
                return false;
            }
            if instrument {
                s.art == SpurArt::Midi
                    && !s.ist_ordner()
                    && s.drumkit_aktiv().is_none()
                    && !s.kanal.geraete.iter().any(|g| g.instrument && Some(g.id.as_str()) != ignoriere_plugin)
            } else {
                true
            }
        }
        KanalId::KitZeile { spur, klang } => {
            !instrument && p.kit_klang(spur, klang).is_some() && !p.spur(spur).is_some_and(|s| s.ist_eingefroren())
        }
        KanalId::NebenAusgang { spur, ausgang } => {
            !instrument && p.neben_ausgang(spur, ausgang).is_some() && !p.spur(spur).is_some_and(|s| s.ist_eingefroren())
        }
        KanalId::Bus(id) => !instrument && p.bus(id).is_some(),
        KanalId::Master => !instrument,
    }
}

/// Früheste zulässige Einfügelücke in `kanal` für ein Gerät (`instrument`).
pub fn insert_min_vor(kanal: &Kanal, instrument: bool) -> usize {
    if instrument || !EFFEKTE_HINTER_INSTRUMENT {
        0
    } else {
        kanal.geraete.iter().take_while(|g| g.instrument).count()
    }
}

/// Sidechain-Quellen eines Geräts nach Kanalwechsel bereinigen: eigene Spur und Schleifen
/// fallen weg, gültige Quellen (z. B. Kick-Sidechain) bleiben erhalten.
fn sidechain_bereinigen(p: &mut Projekt, ziel: &KanalId, plugin_id: &str) {
    let wahl = osynth_engine::sidechain_quellen(p, plugin_id);
    if let Some(k) = kanal_mut(p, ziel)
        && let Some(g) = k.geraete.iter_mut().find(|g| g.id == plugin_id)
    {
        g.sidechain.retain(|q| wahl.iter().any(|w| w.kanal == q.kanal && w.gesperrt.is_none()));
    }
}

/// Insert von `(quelle, von)` vor die Lücke `vor` im Kanal `ziel` verschieben (OSY-96).
/// Gibt `Some(ziel_index)` zurück, wenn sich etwas geändert hat.
pub fn insert_verschieben(p: &mut Projekt, quelle: &KanalId, von: usize, ziel: &KanalId, vor: usize) -> Option<usize> {
    if insert_quelle_eingefroren(p, quelle, von) {
        return None;
    }
    let (pl_id, instrument) = {
        let g = kanal(p, quelle)?.geraete.get(von)?;
        (g.id.clone(), g.instrument)
    };
    if !insert_ziel_erlaubt(p, ziel, instrument, Some(&pl_id)) {
        return None;
    }
    if quelle == ziel {
        let k = kanal_mut(p, ziel)?;
        let ziel_vor = if instrument { 0 } else { vor.clamp(insert_min_vor(k, false), k.geraete.len()) };
        if ziel_vor == von || ziel_vor == von + 1 {
            return None;
        }
        let g = k.geraete.remove(von);
        let idx = if ziel_vor > von { ziel_vor - 1 } else { ziel_vor };
        k.geraete.insert(idx, g);
        return Some(idx);
    }
    let g = kanal_mut(p, quelle)?.geraete.remove(von);
    let idx = {
        let zk = kanal_mut(p, ziel)?;
        let idx = if instrument { 0 } else { vor.clamp(insert_min_vor(zk, false), zk.geraete.len()) };
        zk.geraete.insert(idx, g);
        idx
    };
    sidechain_bereinigen(p, ziel, &pl_id);
    Some(idx)
}

/// Kopie des Geräts `plugin_id` aus `quelle` mit neuer ID und denselben Einstellungen (inkl.
/// abgelegtem Plugin-Zustand, Makros, Parametern, Umgehen, gültiger Sidechain) vor `vor` in
/// `ziel` einfügen (Alt+Ziehen, OSY-96). Liefert `(neue_id, ziel_index)`.
pub fn insert_kopieren(p: &mut Projekt, quelle: &KanalId, plugin_id: &str, ziel: &KanalId, vor: usize) -> Option<(String, usize)> {
    let mut kopie = kanal(p, quelle)?.geraete.iter().find(|g| g.id == plugin_id)?.clone();
    if !insert_ziel_erlaubt(p, ziel, kopie.instrument, None) {
        return None;
    }
    kopie.id = osynth_modell::neue_id("plugin");
    let neu_id = kopie.id.clone();
    let idx = {
        let zk = kanal_mut(p, ziel)?;
        let idx = if kopie.instrument { 0 } else { vor.clamp(insert_min_vor(zk, false), zk.geraete.len()) };
        zk.geraete.insert(idx, kopie);
        idx
    };
    if ziel != quelle {
        sidechain_bereinigen(p, ziel, &neu_id);
    }
    Some((neu_id, idx))
}

/// Was beim Zeichnen eines Kanalzugs passiert ist und das ganze Projekt betrifft.
enum Aktion {
    Auswahl(KanalId),
    NeuerBusAlsAusgang(KanalId),
    ReturnSetzen(String, bool),
    BusLoeschen(String),
    /// OSY-34: Nächsten Multi-Out-Neben-Ausgang anlegen
    NebenAusgangHinzu(String),
    /// OSY-34: Bestimmten (oder den letzten bei `None`) Neben-Ausgang entfernen
    NebenAusgangEntfernen { spur: String, ausgang: Option<String> },
    /// OSY-96: Insert-Ziehen gestartet
    InsertZiehenStart(InsertZiehen),
    /// OSY-96: gültige Einfügelücke unter dem Mauszeiger
    InsertZiel(InsertAblage),
    /// OSY-96: Mauszeiger liegt über einem gesperrten Ziel (z. B. Instrument auf Bus/Master)
    InsertVerboten,
    /// OSY-119: Klick auf einen Send im Inspektor (zeigt diesen Bus im rechten Kanalzug)
    SendGeklickt(String),
    /// OSY-119: Klick auf das Ausgangsfeld im Inspektor (zeigt wieder das Ausgangsziel)
    AusgangGeklickt,
}

/// Was alle Kanalzüge eines Bildes teilen.
struct Umfeld<'a> {
    busse: &'a [(String, String)],
    kanten: &'a HashMap<String, Vec<String>>,
    /// Return-Busse (ID, Name)
    returns: &'a [(String, String)],
    /// Höhe des Send-Bereichs (für alle Kanalzüge gleich, damit die Fader fluchten)
    sends_h: f32,
    /// Sichtbare Insert-Plätze je Kanalzug (OSY-95, für alle Züge gleich)
    sichtbar_plaetze: usize,
    /// Laufender Insert-Zug (OSY-96)
    ziehen: Option<&'a InsertZiehen>,
    /// Alt gedrückt: Kopie statt Verschieben (OSY-96)
    kopieren: bool,
    /// Aktuelle Zeigerposition (für Einfügelinie)
    zeiger: Option<egui::Pos2>,
    status: &'a Status,
    engine: &'a Engine,
    /// Salz für egui-IDs (`""` im Mixer, `"inspektor-l"`/`"inspektor-r"` im Inspektor)
    id_salz: &'static str,
    /// Präfix für Bedienhilfen/Tests (`""` im Mixer, `"Inspektor "` im Inspektor)
    label_praefix: &'static str,
    /// Im Inspektor: gerade im rechten Kanalzug gezeigter Send-Bus (im linken hervorgehoben)
    send_hervorgehoben: Option<&'a str>,
    /// Darf ein Klick auf den Kanalzug die Auswahl wechseln? (`false` im rechten Inspektor-Zug)
    auswahl_bei_klick: bool,
}

#[derive(Clone, Copy, Default)]
struct ZugRechte {
    /// Darf ein Instrument aufnehmen (freie MIDI-Spur ohne Ordner, Einfrieren, Drum-Kit)
    kann_instrument: bool,
    /// Alle Effekte eingefroren (kein Umsortieren/Einfügen/Entfernen)
    eingefroren_voll: bool,
    /// Instrument am Anfang eingefroren
    inst_eingefroren: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum ZugArt {
    Spur,
    /// Eigener Zeilen-Kanal eines Drum-Kits (OSY-91)
    KitZeile,
    /// Zusätzlicher Ausgangskanal eines Multi-Out-Instruments (OSY-34)
    NebenAusgang,
    Bus,
    Master,
}

/// Zusatzinfos für zusammengehörige Kanalzüge (OSY-91 Drum-Kit, OSY-31 Stapel, OSY-34 Multi-Out).
enum ZugZusatz<'a> {
    Keine,
    KitSumme { aufgeklappt: &'a mut bool, zeilen: usize },
    KitZeile { eltern_name: &'a str, eltern_farbe: u8, erste_zeile: bool },
    /// OSY-31: Ordner-Spur (`summen = true` Summen-Stapel mit eigenem Bus, `false` reiner Ordner-Stapel)
    Ordner { eingeklappt: &'a mut bool, kinder: usize, summen: bool },
    /// OSY-31: Kind eines Ordner- oder Summen-Stapels
    StapelKind { eltern_name: &'a str, eltern_farbe: u8, ist_summen: bool, erstes_kind: bool },
    /// OSY-34: Eltern-Spur eines Multi-Out-Instruments (+ / − Knöpfe)
    MultiOutEltern { verfuegbar: usize, aktiv: usize },
    /// OSY-34: Neben-Ausgangskanal eines Multi-Out-Instruments
    NebenAusgang { eltern_farbe: u8, erster: bool },
    /// OSY-64: Bus/Master im Arrangement anzeigen (um ihn zu automatisieren)
    ImArrangement(&'a mut bool),
}

/// Kleines Vektor-Aufklappdreieck (Inter enthält keine Dreiecks-Glyphen).
fn klapp_dreieck(p: &egui::Painter, mitte: egui::Pos2, offen: bool, farbe: egui::Color32) {
    let pts = if offen {
        vec![pos2(mitte.x - 4.0, mitte.y - 2.5), pos2(mitte.x + 4.0, mitte.y - 2.5), pos2(mitte.x, mitte.y + 3.5)]
    } else {
        vec![pos2(mitte.x - 2.5, mitte.y - 4.0), pos2(mitte.x + 3.5, mitte.y), pos2(mitte.x - 2.5, mitte.y + 4.0)]
    };
    p.add(egui::Shape::convex_polygon(pts, farbe, egui::Stroke::NONE));
}

pub fn mixer(ui: &mut egui::Ui, projekt: &mut Projekt, status: &Status, engine: &Engine, auswahl: &mut Auswahl) {
    let gesamt = ui.available_rect_before_wrap();
    let hinter = ui.allocate_rect(gesamt, Sense::click());
    ui.painter().rect_filled(gesamt, 0.0, theme::panel());
    let mut neue_art = None;
    hinter.context_menu(|ui| {
        if let Some(art) = bus_art_menue(ui) {
            neue_art = Some(art);
            ui.close();
        }
    });
    if let Some(art) = neue_art {
        bus_anlegen_als(projekt, art);
    }

    // OSY-31: Sichtbarkeit und Stapel-Metadaten in einem O(T)-Durchlauf sammeln
    let uebersicht = crate::spuren::SpurUebersicht::bauen(projekt);
    let mut gesehene_eltern: HashSet<usize> = HashSet::new();
    let spur_meta: Vec<(bool, usize, Option<(String, u8, bool, bool)>)> = projekt
        .spuren
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let sichtbar = uebersicht.sichtbar_mixer[i];
            let kinder = if s.ist_ordner() { uebersicht.kinder_anzahl[i] } else { 0 };
            let eltern = uebersicht.eltern[i].map(|ei| {
                let e = &projekt.spuren[ei];
                let erstes = sichtbar && gesehene_eltern.insert(ei);
                (e.name.clone(), e.farbe, e.ist_summen_stapel(), erstes)
            });
            (sichtbar, kinder, eltern)
        })
        .collect();
    let sichtbare_spuren_n = spur_meta.iter().filter(|m| m.0).count();
    let kit_zeilen_n: usize = projekt
        .spuren
        .iter()
        .enumerate()
        .filter(|(i, _)| spur_meta[*i].0)
        .filter_map(|(_, s)| s.drumkit_aktiv())
        .filter(|k| k.aufgeklappt)
        .map(|k| k.klaenge.len())
        .sum();
    let neben_n: usize = projekt
        .spuren
        .iter()
        .enumerate()
        .filter(|(i, _)| spur_meta[*i].0)
        .map(|(_, s)| s.neben_ausgaenge.len())
        .sum();
    let n = sichtbare_spuren_n + kit_zeilen_n + neben_n + projekt.busse.len();
    let zuege_b = n as f32 * ZUG_B;
    // rechts mindestens zwei schmale Felder; reicht der Platz, so breit wie in F (OSY-50: siehe
    // `zuege_breite`)
    let scroll_b = zuege_breite(gesamt.width(), n);
    let scroll_rect = Rect::from_min_size(gesamt.min, vec2(scroll_b, gesamt.height()));
    let master_rect = Rect::from_min_size(pos2(scroll_rect.right(), gesamt.top()), vec2(MASTER_B, gesamt.height()));
    let felder_rect = Rect::from_x_y_ranges(master_rect.right()..=gesamt.right(), gesamt.y_range());

    let busse: Vec<(String, String)> = projekt.busse.iter().map(|b| (b.id.clone(), b.name.clone())).collect();
    let kanten = bus_kanten(projekt);
    let rets = returns(projekt);
    let sends_balken = theme::vorschlag("mixer-sends-balken");
    let sends_h = if sends_balken {
        let zeilen = rets.len().min(3).max(1);
        zeilen as f32 * theme::H_XS + (zeilen - 1) as f32 * theme::abstand::XS
    } else {
        let (_, reihen, _) = send_raster(rets.len());
        reihen as f32 * 42.0 + (reihen - 1) as f32 * 5.0
    };
    let sichtbar_plaetze = crate::eigen::insert_plaetze(scroll_rect.height());

    // OSY-96: laufenden Insert-Zug prüfen (Esc bricht ab; verlorene Quelle räumt auf)
    let (zeiger, gedrueckt, losgelassen, kopieren, esc) = ui.ctx().input(|i| {
        (
            i.pointer.latest_pos(),
            i.pointer.primary_down(),
            i.pointer.primary_released() || i.pointer.any_released(),
            i.modifiers.alt,
            i.key_pressed(egui::Key::Escape),
        )
    });
    let mut ziehen_roh: Option<InsertZiehen> = ui.ctx().data(|d| d.get_temp(insert_ziehen_id()));
    if let Some(ref mut z) = ziehen_roh {
        let quelle_da = kanal(projekt, &z.quelle)
            .and_then(|k| k.geraete.get(z.von))
            .is_some_and(|g| g.id == z.plugin_id);
        if !quelle_da || (!gedrueckt && !losgelassen) {
            ui.ctx().data_mut(|d| d.remove::<InsertZiehen>(insert_ziehen_id()));
            ziehen_roh = None;
        } else if esc {
            z.abgebrochen = true;
            ui.ctx().data_mut(|d| d.insert_temp(insert_ziehen_id(), z.clone()));
        } else if z.abgebrochen && losgelassen {
            ui.ctx().data_mut(|d| d.remove::<InsertZiehen>(insert_ziehen_id()));
            ziehen_roh = None;
        }
    }
    let ziehen_aktiv = ziehen_roh.as_ref().filter(|z| !z.abgebrochen);

    // OSY-95: prüfen, ob die Maus über einem scrollbaren Insert-Bereich liegt – dann scrollt das
    // Mausrad dort senkrecht durch die Inserts und dreht den Mixer nicht waagerecht weg.
    let insert_y_bereich = |k: &Kanal| -> (f32, f32) {
        let eq_h = if crate::eigen::eq_feld_sichtbar(k) { crate::eigen::eq_feld_hoehe(scroll_rect.height()) } else { 0.0 };
        let y0 = scroll_rect.top() + 8.0 + eq_h;
        (y0, y0 + HINWEIS_OBEN_H + slots_hoehe(sichtbar_plaetze) + HINWEIS_UNTEN_H)
    };
    let mut zug_scrollbar: Vec<(bool, f32, f32)> = Vec::with_capacity(n);
    for (si, spur) in projekt.spuren.iter().enumerate() {
        if !spur_meta[si].0 {
            continue;
        }
        if spur.ist_ordner_stapel() {
            zug_scrollbar.push((false, 0.0, 0.0));
        } else {
            let ef_voll = spur.eingefroren.as_ref().is_some_and(|e| e.mit_effekten);
            let (y0, y1) = insert_y_bereich(&spur.kanal);
            zug_scrollbar.push((insert_gesamt(&spur.kanal, ef_voll, sichtbar_plaetze) > sichtbar_plaetze, y0, y1));
        }
        let spur_ef = spur.ist_eingefroren();
        for na in &spur.neben_ausgaenge {
            let (y0, y1) = insert_y_bereich(&na.kanal);
            zug_scrollbar.push((insert_gesamt(&na.kanal, spur_ef, sichtbar_plaetze) > sichtbar_plaetze, y0, y1));
        }
        if let Some(kit) = spur.drumkit_aktiv()
            && kit.aufgeklappt
            && !kit.klaenge.is_empty()
        {
            for kl in &kit.klaenge {
                let (y0, y1) = insert_y_bereich(&kl.kanal);
                zug_scrollbar.push((insert_gesamt(&kl.kanal, spur_ef, sichtbar_plaetze) > sichtbar_plaetze, y0, y1));
            }
        }
    }
    for bus in &projekt.busse {
        let (y0, y1) = insert_y_bereich(&bus.kanal);
        zug_scrollbar.push((insert_gesamt(&bus.kanal, false, sichtbar_plaetze) > sichtbar_plaetze, y0, y1));
    }

    let scroll_id_key = Id::unique("osynth-mixer-zuege-scroll-id");
    let scroll_x = ui
        .ctx()
        .data(|d| d.get_temp::<Id>(scroll_id_key))
        .and_then(|sid| egui::scroll_area::State::load(ui.ctx(), sid))
        .map(|st| st.clamped_offset().x)
        .unwrap_or(0.0);
    let ueber_insert_scroll = ui.rect_contains_pointer(scroll_rect)
        && zeiger.is_some_and(|pos| {
            let rel_x = pos.x - scroll_rect.left() + scroll_x;
            if rel_x < 0.0 {
                return false;
            }
            let idx = (rel_x / ZUG_B).floor() as usize;
            zug_scrollbar.get(idx).is_some_and(|&(s, y0, y1)| s && pos.y >= y0 && pos.y <= y1)
        });

    // OSY-96: Beim Ziehen eines Inserts am linken/rechten Rand waagerecht mitscrollen
    let mut auto_scroll_x: Option<f32> = None;
    if ziehen_aktiv.is_some()
        && zuege_b > scroll_b
        && let Some(pos) = zeiger
        && pos.y >= scroll_rect.top()
        && pos.y <= scroll_rect.bottom()
    {
        let dt = ui.ctx().input(|i| i.stable_dt).clamp(0.0, 0.05);
        let rand = 24.0;
        let tempo = 320.0;
        let max_x = (zuege_b - scroll_b).max(0.0);
        if pos.x >= scroll_rect.left() && pos.x < scroll_rect.left() + rand && scroll_x > 0.0 {
            auto_scroll_x = Some((scroll_x - tempo * dt).max(0.0));
            ui.ctx().request_repaint();
        } else if pos.x <= scroll_rect.right() && pos.x > scroll_rect.right() - rand && scroll_x < max_x {
            auto_scroll_x = Some((scroll_x + tempo * dt).min(max_x));
            ui.ctx().request_repaint();
        }
    }

    let umfeld = Umfeld {
        busse: &busse,
        kanten: &kanten,
        returns: &rets,
        sends_h,
        sichtbar_plaetze,
        ziehen: ziehen_aktiv,
        kopieren,
        zeiger,
        status,
        engine,
        id_salz: "",
        label_praefix: "",
        send_hervorgehoben: None,
        auswahl_bei_klick: true,
    };
    let mut aktionen: Vec<Aktion> = Vec::new();

    // Mausrad senkrecht über den Kanalzügen scrollt waagerecht (wie in Logic),
    // außer über einem scrollbaren Insert-Bereich (OSY-95)
    if ui.rect_contains_pointer(scroll_rect) && zuege_b > scroll_b && !ueber_insert_scroll {
        ui.ctx().input_mut(|i| {
            if i.smooth_scroll_delta.x == 0.0 {
                i.smooth_scroll_delta.x = i.smooth_scroll_delta.y;
                i.smooth_scroll_delta.y = 0.0;
            }
        });
    }

    // OSY-2: hier erscheint ein neuer Kanal (hinter der letzten Spur)
    let mut neu_x = scroll_rect.min.x;
    let mut zug_ui = ui.new_child(egui::UiBuilder::new().max_rect(scroll_rect));
    let mut scroll_area = egui::ScrollArea::horizontal()
        .id_salt("osynth-mixer-zuege")
        .auto_shrink([false, false]);
    if let Some(sx) = auto_scroll_x {
        scroll_area = scroll_area.horizontal_scroll_offset(sx);
    }
    let scroll_out = scroll_area.show(&mut zug_ui, |ui| {
            let (inhalt, _) = ui.allocate_exact_size(vec2(zuege_b, scroll_rect.height()), Sense::hover());
            let sicht = ui.clip_rect();
            let mut x = inhalt.left();
            for (si, spur) in projekt.spuren.iter_mut().enumerate() {
                if !spur_meta[si].0 {
                    continue;
                }
                let kit_aktiv = spur.art == osynth_modell::SpurArt::Midi && !spur.kanal.geraete.iter().any(|g| g.instrument);
                // OSY-34: Wie viele Neben-Ausgänge meldet das Instrument dieser Spur?
                let inst_neben = spur
                    .kanal
                    .geraete
                    .iter()
                    .find(|g| g.instrument)
                    .and_then(|g| status.neben_ausgaenge.iter().find(|(pid, _)| pid == &g.id).map(|(_, v)| v.len()))
                    .unwrap_or(0);
                let osynth_modell::Spur { id, name, farbe, art, kanal, mithoeren, drumkit, ordner, eingefroren, neben_ausgaenge, .. } = spur;
                let r = Rect::from_min_size(pos2(x, inhalt.top()), vec2(ZUG_B, inhalt.height()));
                x += ZUG_B;
                let war_aufgeklappt = kit_aktiv && drumkit.as_ref().is_some_and(|k| k.aufgeklappt && !k.klaenge.is_empty());
                let spur_ef = eingefroren.is_some();
                let spur_rechte = ZugRechte {
                    kann_instrument: *art == SpurArt::Midi && ordner.is_none() && eingefroren.is_none() && !(kit_aktiv && drumkit.is_some()),
                    eingefroren_voll: eingefroren.as_ref().is_some_and(|e| e.mit_effekten),
                    inst_eingefroren: spur_ef,
                };
                let unter_rechte = ZugRechte { kann_instrument: false, eingefroren_voll: spur_ef, inst_eingefroren: spur_ef };
                if r.intersects(sicht) {
                    let k = KanalId::Spur(id.clone());
                    let sel = k.ist_ausgewaehlt(auswahl);
                    let mithoeren = (*art == osynth_modell::SpurArt::Audio && ordner.is_none() && eingefroren.is_none()).then_some(mithoeren);
                    let zusatz = if let Some(info) = ordner.as_mut() {
                        ZugZusatz::Ordner {
                            eingeklappt: &mut info.eingeklappt,
                            kinder: spur_meta[si].1,
                            summen: info.art == osynth_modell::OrdnerArt::SummenStapel,
                        }
                    } else if let Some(kit) = drumkit.as_mut()
                        && kit_aktiv
                        && !kit.klaenge.is_empty()
                    {
                        ZugZusatz::KitSumme { zeilen: kit.klaenge.len(), aufgeklappt: &mut kit.aufgeklappt }
                    } else if inst_neben > 0 || !neben_ausgaenge.is_empty() {
                        ZugZusatz::MultiOutEltern { verfuegbar: inst_neben, aktiv: neben_ausgaenge.len() }
                    } else if let Some((ref en, ef, ist_sum, erstes)) = spur_meta[si].2 {
                        ZugZusatz::StapelKind { eltern_name: en.as_str(), eltern_farbe: ef, ist_summen: ist_sum, erstes_kind: erstes }
                    } else {
                        ZugZusatz::Keine
                    };
                    kanalzug(ui, r, ZugArt::Spur, k, kanal, name, farbe, mithoeren, zusatz, spur_rechte, sel, &umfeld, &mut aktionen);
                    if eingefroren.is_some() {
                        ui.painter().rect_filled(
                            Rect::from_min_size(r.min, vec2(r.width() - 1.0, 2.0)),
                            0.0,
                            theme::eis(),
                        );
                    }
                }
                // OSY-34: Zusätzliche Ausgangskanäle eines Multi-Out-Instruments direkt neben der Spur
                if !neben_ausgaenge.is_empty() {
                    let eltern_farbe = *farbe;
                    for (ni, na) in neben_ausgaenge.iter_mut().enumerate() {
                        let nr = Rect::from_min_size(pos2(x, inhalt.top()), vec2(ZUG_B, inhalt.height()));
                        x += ZUG_B;
                        if !nr.intersects(sicht) {
                            continue;
                        }
                        let k = KanalId::NebenAusgang { spur: id.clone(), ausgang: na.id.clone() };
                        let sel = k.ist_ausgewaehlt(auswahl);
                        let zusatz = ZugZusatz::NebenAusgang { eltern_farbe, erster: ni == 0 };
                        kanalzug(ui, nr, ZugArt::NebenAusgang, k, &mut na.kanal, &mut na.name, &mut na.farbe, None, zusatz, unter_rechte, sel, &umfeld, &mut aktionen);
                    }
                }
                if kit_aktiv
                    && let Some(kit) = drumkit.as_mut()
                {
                    if war_aufgeklappt && !kit.aufgeklappt {
                        // gerade zugeklappt: eine zuvor gewählte Zeile auf die Spur zurücksetzen
                        if auswahl.kit_zeile.as_ref().is_some_and(|(sp, _)| sp == id) {
                            aktionen.push(Aktion::Auswahl(KanalId::Spur(id.clone())));
                        }
                    } else if war_aufgeklappt {
                        let eltern_farbe = *farbe;
                        for (zi, kl) in kit.klaenge.iter_mut().enumerate() {
                            let kr = Rect::from_min_size(pos2(x, inhalt.top()), vec2(ZUG_B, inhalt.height()));
                            x += ZUG_B;
                            if !kr.intersects(sicht) {
                                continue;
                            }
                            let k = KanalId::KitZeile { spur: id.clone(), klang: kl.id.clone() };
                            let sel = k.ist_ausgewaehlt(auswahl);
                            let zusatz = ZugZusatz::KitZeile { eltern_name: name.as_str(), eltern_farbe, erste_zeile: zi == 0 };
                            kanalzug(ui, kr, ZugArt::KitZeile, k, &mut kl.kanal, &mut kl.name, &mut kl.farbe, None, zusatz, unter_rechte, sel, &umfeld, &mut aktionen);
                        }
                    }
                }
            }
            neu_x = x.clamp(sicht.min.x, sicht.max.x.max(sicht.min.x));
            for bus in projekt.busse.iter_mut() {
                let r = Rect::from_min_size(pos2(x, inhalt.top()), vec2(ZUG_B, inhalt.height()));
                x += ZUG_B;
                if !r.intersects(sicht) {
                    continue;
                }
                let k = KanalId::Bus(bus.id.clone());
                let sel = k.ist_ausgewaehlt(auswahl);
                kanalzug(
                    ui,
                    r,
                    ZugArt::Bus,
                    k,
                    &mut bus.kanal,
                    &mut bus.name,
                    &mut bus.farbe,
                    None,
                    ZugZusatz::ImArrangement(&mut bus.im_arrangement),
                    ZugRechte::default(),
                    sel,
                    &umfeld,
                    &mut aktionen,
                );
            }
        });
    ui.ctx().data_mut(|d| d.insert_temp(scroll_id_key, scroll_out.id));

    let mut master_name = "Master".to_string();
    let mut master_farbe = 10u8;
    let sel = KanalId::Master.ist_ausgewaehlt(auswahl);
    kanalzug(
        ui,
        master_rect,
        ZugArt::Master,
        KanalId::Master,
        &mut projekt.master,
        &mut master_name,
        &mut master_farbe,
        None,
        ZugZusatz::ImArrangement(&mut projekt.master_im_arrangement),
        ZugRechte::default(),
        sel,
        &umfeld,
        &mut aktionen,
    );

    // Felder rechts (F: .outp, Abstand 8, Lücke 6)
    if felder_rect.width() > 2.0 * 120.0 {
        let innen = felder_rect.shrink(8.0);
        let b = ((innen.width() - 6.0) / 2.0).min(FELD_MAX_B);
        let l = Rect::from_min_size(innen.min, vec2(b, innen.height()));
        let s = Rect::from_min_size(pos2(l.right() + 6.0, innen.top()), vec2(b, innen.height()));
        lautheit::lautheit(ui, l, status, engine);
        lautheit::ausgangsschutz(ui, s, status, engine);
    }

    // OSY-2: Plugin im leeren Bereich neben den Kanälen ablegen legt eine Spur an
    crate::spuren::mixer_ablage(ui, felder_rect, neu_x, scroll_rect, projekt, auswahl);

    let mut insert_ziel: Option<InsertAblage> = None;
    let mut insert_verboten = false;
    let mut neuer_zug: Option<InsertZiehen> = None;
    aktionen_ausfuehren(ui.ctx(), projekt, auswahl, aktionen, &mut neuer_zug, &mut insert_ziel, &mut insert_verboten);

    let rahmen_aktiv = insert_zug_rahmen_aktiv(ui.ctx());
    insert_zug_melden(ui.ctx(), neuer_zug, insert_ziel, insert_verboten);
    if !rahmen_aktiv {
        // Allein-Aufruf in Tests (ohne App::zeichnen): Zug und Entfernen direkt hier abschließen
        insert_zug_rahmen_ende(ui.ctx(), projekt, status);
        for a in insert_entfernen_abholen(ui.ctx()) {
            insert_entfernen_oder_ersetzen(projekt, &a);
        }
    }

    crate::bus_frage::zeigen(ui.ctx(), projekt, auswahl);
}

fn aktionen_ausfuehren(
    ctx: &egui::Context,
    projekt: &mut Projekt,
    auswahl: &mut Auswahl,
    aktionen: Vec<Aktion>,
    neuer_zug: &mut Option<InsertZiehen>,
    insert_ziel: &mut Option<InsertAblage>,
    insert_verboten: &mut bool,
) -> (Option<String>, bool) {
    let mut send_geklickt = None;
    let mut ausgang_geklickt = false;
    for a in aktionen {
        match a {
            Aktion::Auswahl(k) => k.auswaehlen(auswahl),
            Aktion::NeuerBusAlsAusgang(k) => {
                let id = bus_anlegen(projekt);
                if let Some(kanal) = kanal_mut(projekt, &k) {
                    kanal.ausgang = Ausgang::Bus(id);
                }
            }
            Aktion::ReturnSetzen(id, an) => return_setzen(projekt, &id, an),
            // af-41: mit Rückfrage, solange noch etwas auf den Bus geleitet ist
            Aktion::BusLoeschen(id) => {
                crate::bus_frage::anfragen(ctx, projekt, auswahl, &id);
            }
            Aktion::NebenAusgangHinzu(spur_id) => {
                if let Some(s) = projekt.spur_mut(&spur_id) {
                    let bus = s.naechster_neben_bus();
                    let aus_id = s.neben_ausgang_hinzufuegen(bus).id.clone();
                    KanalId::NebenAusgang { spur: spur_id, ausgang: aus_id }.auswaehlen(auswahl);
                }
            }
            Aktion::NebenAusgangEntfernen { spur, ausgang } => {
                let mut entfernt_id = None;
                if let Some(s) = projekt.spur_mut(&spur) {
                    if let Some(aid) = ausgang {
                        if let Some(pos) = s.neben_ausgaenge.iter().position(|a| a.id == aid) {
                            entfernt_id = Some(s.neben_ausgaenge.remove(pos).id);
                        }
                    } else if let Some(a) = s.neben_ausgaenge.pop() {
                        entfernt_id = Some(a.id);
                    }
                }
                if let Some(weg) = entfernt_id {
                    let reinigen = |k: &mut Kanal| {
                        for g in &mut k.geraete {
                            g.sidechain.retain(|q| q.kanal != weg);
                        }
                    };
                    for s in &mut projekt.spuren {
                        reinigen(&mut s.kanal);
                        if let Some(kit) = &mut s.drumkit {
                            for kl in &mut kit.klaenge {
                                reinigen(&mut kl.kanal);
                            }
                        }
                        for na in &mut s.neben_ausgaenge {
                            reinigen(&mut na.kanal);
                        }
                    }
                    for b in &mut projekt.busse {
                        reinigen(&mut b.kanal);
                    }
                    reinigen(&mut projekt.master);
                    if auswahl.neben_ausgang.as_ref().is_some_and(|(_, a)| a == &weg) {
                        auswahl.neben_ausgang = None;
                    }
                }
            }
            Aktion::InsertZiehenStart(z) => *neuer_zug = Some(z),
            Aktion::InsertZiel(abl) => *insert_ziel = Some(abl),
            Aktion::InsertVerboten => *insert_verboten = true,
            Aktion::SendGeklickt(bus) => send_geklickt = Some(bus),
            Aktion::AusgangGeklickt => ausgang_geklickt = true,
        }
    }
    (send_geklickt, ausgang_geklickt)
}

/// Ergebnis eines einzelnen Kanalzugs im Inspektor (OSY-119).
#[derive(Clone, Debug, Default)]
pub(crate) struct InspektorZugAntwort {
    pub send_geklickt: Option<String>,
    pub ausgang_geklickt: bool,
}

/// Einen einzelnen Kanalzug (Spur, Drum-Kit-Zeile, Neben-Ausgang, Bus oder Master) für den
/// Inspektor (OSY-119) zeichnen — nutzt denselben Code wie der Mixer inklusive EQ-Feld,
/// Inserts (Ziehen, Alt+Kopieren, Alt+Klick, Strg+Klick, Rechtsklick Ersetzen), Sends,
/// Ausgang, Automation, Pan, Fader und M/S/I.
#[allow(clippy::too_many_arguments)]
pub(crate) fn einzel_kanalzug(
    ui: &mut Ui,
    rect: Rect,
    k: &KanalId,
    projekt: &mut Projekt,
    status: &Status,
    engine: &Engine,
    auswahl: &mut Auswahl,
    ausgewaehlt: bool,
    id_salz: &'static str,
    send_hervorgehoben: Option<&str>,
    ist_ziel_zug: bool,
) -> InspektorZugAntwort {
    let busse: Vec<(String, String)> = projekt.busse.iter().map(|b| (b.id.clone(), b.name.clone())).collect();
    let kanten = bus_kanten(projekt);
    let rets = returns(projekt);
    let sends_balken = theme::vorschlag("mixer-sends-balken");
    let sends_h = if sends_balken {
        let zeilen = rets.len().min(3).max(1);
        zeilen as f32 * theme::H_XS + (zeilen - 1) as f32 * theme::abstand::XS
    } else {
        let (_, reihen, _) = send_raster(rets.len());
        reihen as f32 * 42.0 + (reihen - 1) as f32 * 5.0
    };
    let sichtbar_plaetze = crate::eigen::insert_plaetze(rect.height()).min(8);
    let (zeiger, kopieren) = ui.ctx().input(|i| (i.pointer.latest_pos(), i.modifiers.alt));
    let ziehen_roh: Option<InsertZiehen> = ui.ctx().data(|d| d.get_temp(insert_ziehen_id()));
    let ziehen_aktiv = ziehen_roh.as_ref().filter(|z| !z.abgebrochen);
    let umfeld = Umfeld {
        busse: &busse,
        kanten: &kanten,
        returns: &rets,
        sends_h,
        sichtbar_plaetze,
        ziehen: ziehen_aktiv,
        kopieren,
        zeiger,
        status,
        engine,
        id_salz,
        label_praefix: "Inspektor ",
        send_hervorgehoben,
        auswahl_bei_klick: !ist_ziel_zug,
    };
    let mut aktionen: Vec<Aktion> = Vec::new();
    match k {
        KanalId::Spur(id) => {
            let (kinder_n, eltern_info) = if let Some(s) = projekt.spur(id) {
                let kinder = if s.ist_ordner() {
                    projekt.spuren.iter().filter(|k| k.eltern_id.as_deref() == Some(id)).count()
                } else {
                    0
                };
                let eltern = projekt.ordner_eltern(s).map(|e| (e.name.clone(), e.farbe, e.ist_summen_stapel()));
                (kinder, eltern)
            } else {
                (0, None)
            };
            if let Some(spur) = projekt.spur_mut(id) {
                let kit_aktiv = spur.art == osynth_modell::SpurArt::Midi && !spur.kanal.geraete.iter().any(|g| g.instrument);
                let inst_neben = spur
                    .kanal
                    .geraete
                    .iter()
                    .find(|g| g.instrument)
                    .and_then(|g| status.neben_ausgaenge.iter().find(|(pid, _)| pid == &g.id).map(|(_, v)| v.len()))
                    .unwrap_or(0);
                let osynth_modell::Spur { name, farbe, art, kanal, mithoeren, drumkit, ordner, eingefroren, neben_ausgaenge, .. } = spur;
                let spur_ef_voll = eingefroren.as_ref().is_some_and(|e| e.mit_effekten);
                let spur_ef_inst = eingefroren.is_some();
                let rechte = ZugRechte {
                    kann_instrument: *art == osynth_modell::SpurArt::Midi && ordner.is_none() && !spur_ef_inst && !(kit_aktiv && drumkit.is_some()),
                    eingefroren_voll: spur_ef_voll,
                    inst_eingefroren: spur_ef_inst,
                };
                let mith = (*art == osynth_modell::SpurArt::Audio && ordner.is_none() && !spur_ef_inst).then_some(mithoeren);
                let zusatz = if let Some(info) = ordner.as_mut() {
                    let summen = info.art == osynth_modell::OrdnerArt::SummenStapel;
                    ZugZusatz::Ordner { eingeklappt: &mut info.eingeklappt, kinder: kinder_n, summen }
                } else if let Some((ref en, ef, summen)) = eltern_info {
                    ZugZusatz::StapelKind { eltern_name: en.as_str(), eltern_farbe: ef, ist_summen: summen, erstes_kind: false }
                } else if let Some(kit) = drumkit.as_mut().filter(|k| kit_aktiv && !k.klaenge.is_empty()) {
                    let zeilen = kit.klaenge.len();
                    ZugZusatz::KitSumme { aufgeklappt: &mut kit.aufgeklappt, zeilen }
                } else if inst_neben > 0 || !neben_ausgaenge.is_empty() {
                    ZugZusatz::MultiOutEltern { verfuegbar: inst_neben, aktiv: neben_ausgaenge.len() }
                } else {
                    ZugZusatz::Keine
                };
                kanalzug(ui, rect, ZugArt::Spur, k.clone(), kanal, name, farbe, mith, zusatz, rechte, ausgewaehlt, &umfeld, &mut aktionen);
            }
        }
        KanalId::KitZeile { spur, klang } => {
            if let Some(sp) = projekt.spur_mut(spur) {
                let ef = sp.ist_eingefroren();
                let eltern_name = sp.name.clone();
                let eltern_farbe = sp.farbe;
                if let Some(kl) = sp.drumkit.as_mut().and_then(|k| k.klaenge.iter_mut().find(|x| &x.id == klang)) {
                    let mut farbe = eltern_farbe;
                    let rechte = ZugRechte { kann_instrument: false, eingefroren_voll: ef, inst_eingefroren: ef };
                    let zusatz = ZugZusatz::KitZeile { eltern_name: &eltern_name, eltern_farbe, erste_zeile: false };
                    kanalzug(ui, rect, ZugArt::KitZeile, k.clone(), &mut kl.kanal, &mut kl.name, &mut farbe, None, zusatz, rechte, ausgewaehlt, &umfeld, &mut aktionen);
                }
            }
        }
        KanalId::NebenAusgang { spur, ausgang } => {
            if let Some(sp) = projekt.spur_mut(spur) {
                let ef = sp.ist_eingefroren();
                let eltern_farbe = sp.farbe;
                if let Some(na) = sp.neben_ausgaenge.iter_mut().find(|a| &a.id == ausgang) {
                    let rechte = ZugRechte { kann_instrument: false, eingefroren_voll: ef, inst_eingefroren: ef };
                    let zusatz = ZugZusatz::NebenAusgang { eltern_farbe, erster: false };
                    kanalzug(ui, rect, ZugArt::NebenAusgang, k.clone(), &mut na.kanal, &mut na.name, &mut na.farbe, None, zusatz, rechte, ausgewaehlt, &umfeld, &mut aktionen);
                }
            }
        }
        KanalId::Bus(id) => {
            if let Some(bus) = projekt.busse.iter_mut().find(|b| &b.id == id) {
                kanalzug(
                    ui,
                    rect,
                    ZugArt::Bus,
                    k.clone(),
                    &mut bus.kanal,
                    &mut bus.name,
                    &mut bus.farbe,
                    None,
                    ZugZusatz::ImArrangement(&mut bus.im_arrangement),
                    ZugRechte::default(),
                    ausgewaehlt,
                    &umfeld,
                    &mut aktionen,
                );
            }
        }
        KanalId::Master => {
            let mut master_name = "Master".to_string();
            let mut master_farbe = 0u8;
            kanalzug(
                ui,
                rect,
                ZugArt::Master,
                KanalId::Master,
                &mut projekt.master,
                &mut master_name,
                &mut master_farbe,
                None,
                ZugZusatz::ImArrangement(&mut projekt.master_im_arrangement),
                ZugRechte::default(),
                ausgewaehlt,
                &umfeld,
                &mut aktionen,
            );
        }
    }
    let mut neuer_zug = None;
    let mut insert_ziel = None;
    let mut insert_verboten = false;
    let (send_geklickt, ausgang_geklickt) = aktionen_ausfuehren(ui.ctx(), projekt, auswahl, aktionen, &mut neuer_zug, &mut insert_ziel, &mut insert_verboten);
    insert_zug_melden(ui.ctx(), neuer_zug, insert_ziel, insert_verboten);
    InspektorZugAntwort { send_geklickt, ausgang_geklickt }
}

fn neuer_send(ziel: String, pegel_db: f64) -> Send {
    Send { id: osynth_modell::neue_id("send"), ziel, pegel_db, vor_fader: false, aus: false }
}

/// Kurzname für Send-Regler: erstes Wort des Busnamens („Hall Return“ → „Hall“).
pub fn send_name(name: &str) -> &str {
    name.split_whitespace().next().unwrap_or(name)
}

#[allow(clippy::too_many_arguments)]
fn kanalzug(
    ui: &mut Ui,
    rect: Rect,
    art: ZugArt,
    k: KanalId,
    kanal: &mut Kanal,
    name: &mut String,
    farbe: &mut u8,
    mithoeren: Option<&mut bool>,
    mut zusatz: ZugZusatz<'_>,
    rechte: ZugRechte,
    ausgewaehlt: bool,
    u: &Umfeld,
    aktionen: &mut Vec<Aktion>,
) {
    let id = Id::unique(("kanalzug", u.id_salz, k.pegel_id()));
    let ppp = ui.pixels_per_point();
    let flaeche = ui.interact(rect, id, Sense::click());
    if flaeche.clicked() && u.auswahl_bei_klick {
        aktionen.push(Aktion::Auswahl(k.clone()));
    }
    let p = ui.painter().clone();
    let bg = match art {
        _ if ausgewaehlt && art != ZugArt::Master => widgets::zug_aktiv(),
        ZugArt::Spur => theme::panel(),
        ZugArt::KitZeile | ZugArt::NebenAusgang => theme::zug_unterkanal(),
        ZugArt::Bus => widgets::zug_bus(),
        ZugArt::Master => widgets::zug_master(),
    };
    p.rect_filled(rect, 0.0, bg);
    let lb = widgets::linienbreite(ppp);
    // OSY-91 / OSY-31 / OSY-34: obere Klammerlinie verbindet zusammengehörige Kanalzüge
    match &zusatz {
        ZugZusatz::KitSumme { aufgeklappt: true, .. }
        | ZugZusatz::Ordner { eingeklappt: false, .. }
        | ZugZusatz::MultiOutEltern { aktiv: 1.., .. } => {
            p.rect_filled(Rect::from_min_size(rect.min, vec2(rect.width(), 2.0)), 0.0, theme::spurfarbe(*farbe));
        }
        ZugZusatz::KitZeile { eltern_farbe, erste_zeile, .. }
        | ZugZusatz::StapelKind { eltern_farbe, erstes_kind: erste_zeile, .. }
        | ZugZusatz::NebenAusgang { eltern_farbe, erster: erste_zeile } => {
            let ef = theme::spurfarbe(*eltern_farbe);
            p.rect_filled(Rect::from_min_size(rect.min, vec2(rect.width(), 2.0)), 0.0, ef.gamma_multiply(0.8));
            if *erste_zeile {
                p.rect_filled(Rect::from_min_size(rect.min, vec2(2.0, rect.height())), 0.0, ef.gamma_multiply(0.55));
            }
        }
        _ => {}
    }
    widgets::linie_v(&p, rect.right() - lb / 2.0, rect.top(), rect.bottom(), theme::line());

    let ist_ordner_stapel = matches!(zusatz, ZugZusatz::Ordner { summen: false, .. });
    let ist_return = art == ZugArt::Bus && u.returns.iter().any(|(r, _)| r == k.pegel_id());
    let l = rect.left() + 7.0;
    let rr = rect.right() - lb - 7.0;
    let breite = rr - l;
    let zeile = |y: f32, h: f32| Rect::from_x_y_ranges(l..=rr, y..=y + h);
    let mut y = rect.top() + 8.0;
    let name_h = 26.0;
    let ms_h = 19.0;

    if ist_ordner_stapel {
        // OSY-31: reiner Ordner-Stapel (kein eigener Audio-Bus) zeigt eine ruhige Kennzeichnung
        let badge_r = zeile(y, theme::H_S);
        p.rect_filled(badge_r, theme::ecke_m(), theme::ctl());
        p.text(badge_r.center(), Align2::CENTER_CENTER, "Ordner-Stapel", theme::schrift_medium(theme::FS_KLEIN), theme::t_2());
        let unten_grenze = rect.bottom() - name_h - ms_h - theme::abstand::L;
        malen::hlinie(&p, l, rr, badge_r.bottom() + theme::abstand::M, theme::hair());
        let mitte_y = (badge_r.bottom() + theme::abstand::M + unten_grenze) * 0.5;
        p.text(pos2(rect.center().x, mitte_y - 7.0), Align2::CENTER_CENTER, "Stumm & Solo", theme::schrift(theme::FS_KLEIN), theme::t_3());
        p.text(pos2(rect.center().x, mitte_y + 7.0), Align2::CENTER_CENTER, "gemeinsam", theme::schrift(theme::FS_KLEIN), theme::t_3());
    } else {
        // --- EQ-Vorschau (wie in Logic): Kurve des ersten Kanal-EQ, sonst leeres Feld „EQ“
        if crate::eigen::eq_feld_sichtbar(kanal) {
            let h = crate::eigen::eq_feld_hoehe(rect.height());
            crate::eigen::eq_feld(ui, zeile(y, h), id.with("eq"), &k, kanal, u.label_praefix);
            y += h;
        }

        // --- Inserts (OSY-95: kein festes Limit, immer ein leerer „+“-Platz unter dem letzten
        // Gerät, Mausrad-Scrollen und dezente Hinweise oben/unten; OSY-96: Ziehen & Alt+Kopieren)
        let sichtbar = u.sichtbar_plaetze;
        let gesamt_plaetze = insert_gesamt(kanal, rechte.eingefroren_voll, sichtbar);
        let max_erster = gesamt_plaetze.saturating_sub(sichtbar);
        let mut sc = insert_scroll_lesen(ui.ctx(), u.id_salz, k.pegel_id());
        let sc_alt = sc;
        sc.erster = sc.erster.min(max_erster);

        let oben_r = zeile(y, HINWEIS_OBEN_H);
        let slots_y = oben_r.bottom();
        let slots_rect = zeile(slots_y, slots_hoehe(sichtbar));
        let unten_r = zeile(slots_rect.bottom(), HINWEIS_UNTEN_H);
        let inserts_rect = Rect::from_x_y_ranges(rect.left()..=rect.right() - lb, oben_r.top()..=unten_r.bottom());
        let inserts_sicht = inserts_rect.intersect(ui.clip_rect());
        let ueber_inserts = ui.rect_contains_pointer(inserts_sicht);

        // Mausrad über einem scrollbaren Insert-Bereich scrollt diesen Kanal senkrecht
        if max_erster > 0 && ueber_inserts {
            let (delta_plaetze, hatte_rad) = ui.input(|i| {
                let mut d = 0.0f32;
                let mut rad = false;
                for e in &i.events {
                    if let egui::Event::MouseWheel { unit, delta, .. } = e
                        && delta.y != 0.0
                    {
                        rad = true;
                        d += match unit {
                            egui::MouseWheelUnit::Line => -delta.y,
                            egui::MouseWheelUnit::Page => -delta.y * sichtbar as f32,
                            egui::MouseWheelUnit::Point => -delta.y / SLOT_SCHRITT,
                        };
                    }
                }
                (d, rad)
            });
            if hatte_rad {
                sc.rest += delta_plaetze;
                let schritte = sc.rest.trunc() as isize;
                if schritte != 0 {
                    sc.rest -= schritte as f32;
                    sc.erster = (sc.erster as isize + schritte).clamp(0, max_erster as isize) as usize;
                }
                if (sc.erster == 0 && sc.rest < 0.0) || (sc.erster == max_erster && sc.rest > 0.0) {
                    sc.rest = 0.0;
                }
                ui.ctx().input_mut(|i| i.smooth_scroll_delta.y = 0.0);
            }
        }

        // OSY-96: Beim Ziehen über diesem Insert-Bereich Auto-Scroll und Einfügelücke melden
        let mut am_auto_rand = false;
        if let Some(z) = u.ziehen
            && let Some(pos) = u.zeiger
            && inserts_sicht.contains(pos)
        {
            let ziel_erlaubt_hier = if rechte.eingefroren_voll || (z.instrument && rechte.inst_eingefroren) {
                false
            } else if z.instrument {
                art == ZugArt::Spur
                    && rechte.kann_instrument
                    && !kanal.geraete.iter().any(|g| g.instrument && (u.kopieren || g.id != z.plugin_id))
            } else {
                true
            };
            if ziel_erlaubt_hier {
                let jetzt = ui.input(|i| i.time);
                let am_oberen_rand = sc.erster > 0 && pos.y <= slots_rect.top() + 5.0;
                let am_unteren_rand = sc.erster < max_erster && pos.y >= slots_rect.bottom() - 5.0;
                if am_oberen_rand || am_unteren_rand {
                    am_auto_rand = true;
                    if sc.auto_zeit == 0.0 {
                        // erst kurz am Rand verweilen, damit bloßes Überqueren eines Kanals nicht scrollt
                        sc.auto_zeit = jetzt;
                    } else if jetzt - sc.auto_zeit >= AUTO_SCROLL_S {
                        if am_oberen_rand {
                            sc.erster = sc.erster.saturating_sub(1);
                        } else {
                            sc.erster = (sc.erster + 1).min(max_erster);
                        }
                        sc.auto_zeit = jetzt;
                        sc.rest = 0.0;
                    }
                    ui.ctx().request_repaint_after(Duration::from_millis(60));
                }
                let anzahl = kanal.geraete.len();
                let vor = if z.instrument {
                    0
                } else {
                    let unter_mitte = (0..sichtbar)
                        .filter(|&rel| {
                            let idx = sc.erster + rel;
                            idx < anzahl && slots_y + rel as f32 * SLOT_SCHRITT + SLOT_H * 0.5 < pos.y
                        })
                        .count();
                    let roh = sc.erster.min(anzahl) + unter_mitte;
                    roh.clamp(insert_min_vor(kanal, false), anzahl)
                };
                let identisch = !u.kopieren && z.quelle == k && (vor == z.von || (!z.instrument && vor == z.von + 1));
                if !identisch {
                    let rel = vor as isize - sc.erster as isize;
                    let linie_y = if rel <= 0 {
                        slots_rect.top() - SLOT_LUECKE * 0.5
                    } else if rel as usize >= sichtbar {
                        slots_rect.bottom() + SLOT_LUECKE * 0.5
                    } else {
                        slots_y + rel as f32 * SLOT_SCHRITT - SLOT_LUECKE * 0.5
                    };
                    aktionen.push(Aktion::InsertZiel(InsertAblage {
                        ziel: k.clone(),
                        vor,
                        linie_x0: l,
                        linie_x1: rr,
                        linie_y,
                        sichtbar,
                    }));
                }
            } else {
                aktionen.push(Aktion::InsertVerboten);
            }
        }
        if !am_auto_rand {
            sc.auto_zeit = 0.0;
        }

        let oben_mehr = sc.erster;
        let unten_mehr = gesamt_plaetze.saturating_sub(sc.erster + sichtbar);
        if oben_mehr > 0 {
            let resp = ui.interact(oben_r, id.with("inserts-oben"), Sense::click());
            let label = format!("{}Weitere Inserts oben ({name})", u.label_praefix);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
            let aktiv = resp.hovered() && u.ziehen.is_none();
            if aktiv {
                p.rect_filled(oben_r, theme::ecke_s(), theme::ctl());
            }
            scroll_pfeil(&p, oben_r, true, if aktiv { theme::t_hi() } else { theme::t_3() });
            let tipp = if oben_mehr == 1 {
                "1 weiteres Gerät oben (Mausrad oder Klick)".to_string()
            } else {
                format!("{oben_mehr} weitere Geräte oben (Mausrad oder Klick)")
            };
            let clicked = if u.ziehen.is_none() { resp.on_hover_text(tipp).clicked() } else { false };
            if clicked {
                sc.erster = sc.erster.saturating_sub(1);
                sc.rest = 0.0;
            }
        }

        let insert_art = if matches!(zusatz, ZugZusatz::Ordner { .. }) { ZugArt::Bus } else { art };
        let mut eingefuegt: Option<bool> = None;
        for rel in 0..sichtbar {
            let idx = sc.erster + rel;
            let sr = zeile(slots_y + rel as f32 * SLOT_SCHRITT, SLOT_H);
            if let Some(SlotAktion::Eingefuegt { instrument }) = insert_slot(ui, sr, id, &k, name.as_str(), idx, kanal, rechte, u, insert_art, aktionen) {
                eingefuegt = Some(instrument);
            }
        }
        if let Some(inst) = eingefuegt {
            let neu_gesamt = insert_gesamt(kanal, rechte.eingefroren_voll, sichtbar);
            let neu_max = neu_gesamt.saturating_sub(sichtbar);
            if inst {
                sc.erster = 0;
                sc.rest = 0.0;
            } else if INSERT_AUTO_SCROLL {
                let leer_idx = kanal.geraete.len();
                if leer_idx >= sc.erster + sichtbar {
                    sc.erster = (leer_idx + 1).saturating_sub(sichtbar).min(neu_max);
                    sc.rest = 0.0;
                }
            }
        }

        if unten_mehr > 0 {
            let resp = ui.interact(unten_r, id.with("inserts-unten"), Sense::click());
            let label = format!("{}Weitere Inserts unten ({name})", u.label_praefix);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
            let aktiv = resp.hovered() && u.ziehen.is_none();
            if aktiv {
                p.rect_filled(unten_r, theme::ecke_s(), theme::ctl());
            }
            scroll_pfeil(&p, unten_r, false, if aktiv { theme::t_hi() } else { theme::t_3() });
            let geraete_unten = kanal.geraete.len().saturating_sub(sc.erster + sichtbar);
            let tipp = match geraete_unten {
                0 => "Leerer Insert-Platz unten (Mausrad oder Klick)".to_string(),
                1 => "1 weiteres Gerät unten (Mausrad oder Klick)".to_string(),
                n => format!("{n} weitere Geräte unten (Mausrad oder Klick)"),
            };
            let clicked = if u.ziehen.is_none() { resp.on_hover_text(tipp).clicked() } else { false };
            if clicked {
                sc.erster = (sc.erster + 1).min(max_erster);
                sc.rest = 0.0;
            }
        }

        // Dezenter Scroll-Strich im rechten 7-pt-Rand, wenn mehr Plätze da sind als sichtbar
        if max_erster > 0 {
            let h = slots_rect.height();
            let griff_h = (h * (sichtbar as f32 / gesamt_plaetze as f32)).clamp(10.0, h);
            let anteil = sc.erster as f32 / max_erster as f32;
            let griff_y = slots_rect.top() + (h - griff_h) * anteil;
            let griff_r = Rect::from_x_y_ranges((rr + 2.5)..=(rr + 4.5), griff_y..=(griff_y + griff_h));
            let griff_farbe = if ueber_inserts { theme::bildlauf_griff() } else { theme::t_3() };
            p.rect_filled(griff_r, theme::ecke_s(), griff_farbe);
        }

        if sc.erster != sc_alt.erster || (sc.rest - sc_alt.rest).abs() > f32::EPSILON || sc.auto_zeit != sc_alt.auto_zeit {
            insert_scroll_setzen(ui.ctx(), u.id_salz, k.pegel_id(), sc);
        }
        y = unten_r.bottom() + theme::abstand::XXS;

        // --- Sends: je Return ein Regler (Master und Returns selbst ohne, wie in F)
        // Vorschlag `mixer-sends-balken`: waagerechte Send-Balken wie in Logic (Busname + Pegel)
        if art != ZugArt::Master && !ist_return && !u.returns.is_empty() {
            if theme::vorschlag("mixer-sends-balken") {
                let sichtbar = u.returns.len().min(3);
                let mehr = u.returns.len() > sichtbar;
                for j in 0..sichtbar {
                    let sr = zeile(y + j as f32 * (theme::H_XS + theme::abstand::XS), theme::H_XS);
                    if mehr && j + 1 == sichtbar {
                        let rest = &u.returns[sichtbar - 1..];
                        let resp = ui.interact(sr, id.with("sends-mehr"), Sense::click());
                        let (mbg, mfg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&resp));
                        p.rect_filled(sr, theme::ecke_s(), mbg.unwrap_or(theme::ctl()));
                        p.text(sr.center(), Align2::CENTER_CENTER, format!("+{} Sends", rest.len()), theme::schrift_medium(theme::FS_KLEIN), mfg);
                        egui::Popup::menu(&resp)
                            .frame(malen::menue_rahmen())
                            .gap(theme::abstand::XS)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .show(|ui| {
                                ui.set_min_width(140.0);
                                for (n, r) in rest.iter().enumerate() {
                                    let (zr, _) = ui.allocate_exact_size(vec2(132.0, theme::H_S), Sense::hover());
                                    send_balken(ui, zr, id.with(("send-mehr", n)), r, &k, name.as_str(), kanal, u, aktionen);
                                }
                            });
                    } else {
                        send_balken(ui, sr, id.with(("send", j)), &u.returns[j], &k, name.as_str(), kanal, u, aktionen);
                    }
                }
            } else {
                let (spalten, _, sichtbar) = send_raster(u.returns.len());
                let mehr = u.returns.len() > sichtbar;
                for j in 0..sichtbar {
                    let cx = match (spalten, j % spalten) {
                        (2, 0) => l + 3.0 + 14.0,
                        (2, _) => rr - 3.0 - 14.0,
                        (_, 0) => l + 14.0,
                        (_, 1) => (l + rr) / 2.0,
                        _ => rr - 14.0,
                    };
                    let cy = y + 1.0 + 14.0 + (j / spalten) as f32 * 47.0;
                    let mitte = pos2(cx, cy);
                    if mehr && j + 1 == sichtbar {
                        // letzter Platz: die übrigen Returns im Menü
                        let rest = &u.returns[sichtbar - 1..];
                        let resp = ui.interact(Rect::from_center_size(mitte + vec2(0.0, 6.0), vec2(30.0, 42.0)), id.with("sends-mehr"), Sense::click());
                        let (mbg, mfg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&resp));
                        p.rect_filled(Rect::from_center_size(mitte, vec2(28.0, 19.0)), theme::ecke_m(), mbg.unwrap_or(theme::ctl()));
                        p.text(mitte, Align2::CENTER_CENTER, format!("+{}", rest.len()), theme::schrift_medium(theme::FS_NEBEN), mfg);
                        p.text(pos2(cx, cy + 21.0), Align2::CENTER_CENTER, "Sends", theme::schrift(theme::FS_KLEIN), theme::t_3());
                        egui::Popup::menu(&resp)
                            .frame(malen::menue_rahmen())
                            .gap(theme::abstand::XS)
                            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                            .show(|ui| {
                                ui.horizontal_wrapped(|ui| {
                                    ui.set_max_width(4.0 * 44.0);
                                    for (n, r) in rest.iter().enumerate() {
                                        let (zelle, _) = ui.allocate_exact_size(vec2(40.0, 46.0), Sense::hover());
                                        let m = pos2(zelle.center().x, zelle.top() + 15.0);
                                        send_regler(ui, Rect::from_center_size(m + vec2(0.0, 6.0), vec2(40.0, 42.0)), m, id.with(("send-mehr", n)), r, &k, name.as_str(), kanal, u, aktionen);
                                    }
                                });
                            });
                    } else {
                        let flaeche = Rect::from_center_size(mitte + vec2(0.0, 6.0), vec2(30.0, 42.0));
                        send_regler(ui, flaeche, mitte, id.with(("send", j)), &u.returns[j], &k, name.as_str(), kanal, u, aktionen);
                    }
                }
            }
        }
        y += u.sends_h + 5.0;

        // --- Ausgang
        let aus_rect = zeile(y, 19.0);
        let summen_ziel = match &zusatz {
            ZugZusatz::KitZeile { eltern_name, .. } => Some((*eltern_name, "Drum-Kit-Spur")),
            ZugZusatz::StapelKind { eltern_name, ist_summen: true, .. } => Some((*eltern_name, "Summen-Stapel")),
            _ => None,
        };
        if art == ZugArt::Master {
            p.rect_filled(aus_rect, theme::ecke_m(), theme::ctl());
            p.text(aus_rect.center(), Align2::CENTER_CENTER, "Ausgang 1–2", theme::schrift(theme::FS_NEBEN), theme::t_2());
        } else if let Some((eltern_name, art_text)) = summen_ziel {
            p.rect_filled(aus_rect, theme::ecke_m(), theme::ctl());
            let pfeil_r = Rect::from_center_size(pos2(aus_rect.left() + 11.0, aus_rect.center().y), vec2(11.0, 11.0));
            widgets::icon(&p, pfeil_r, widgets::Icon::NachRechts, theme::t_3());
            widgets::text_gekuerzt(
                &p,
                Rect::from_x_y_ranges(aus_rect.left() + 19.0..=aus_rect.right() - 5.0, aus_rect.y_range()),
                Align2::LEFT_CENTER,
                eltern_name,
                theme::schrift(theme::FS_NEBEN),
                theme::t_2(),
            );
            ui.interact(aus_rect, id.with("kit-ausgang"), Sense::hover())
                .on_hover_text(format!("Summiert in {art_text} „{eltern_name}“"));
        } else {
            let text = match &kanal.ausgang {
                Ausgang::Master => "Master".to_string(),
                Ausgang::Bus(b) => u.busse.iter().find(|(i, _)| i == b).map(|(_, n)| n.clone()).unwrap_or_else(|| "?".into()),
            };
            let resp = widgets::auswahlfeld(ui, aus_rect, id.with("ausgang"), &text);
            if resp.clicked() {
                aktionen.push(Aktion::AusgangGeklickt);
            }
            egui::Popup::menu(&resp)
                .frame(malen::menue_rahmen())
                .gap(theme::abstand::XS)
                .show(|ui| {
                    let liste: Vec<(&str, &str)> = u.busse.iter().map(|(i, n)| (i.as_str(), n.as_str())).collect();
                    ausgang_menue_liste(ui, &mut kanal.ausgang, &liste, &|z| ziel_erlaubt(u.kanten, &k, z));
                    malen::menue_trenner(ui);
                    if malen::menue_eintrag(ui, "Neuer Bus", "", true).clicked() {
                        aktionen.push(Aktion::NeuerBusAlsAusgang(k.clone()));
                        ui.close();
                    }
                });
        }
        y += 19.0 + 5.0;

        // --- Automationsmodus (OSY-21): Busse und Master haben ihn nur hier
        let auto_rect = zeile(y, theme::H_XS);
        crate::automation::modusfeld_kanal(ui, auto_rect, id.with("automation"), &mut kanal.automation);
        y += theme::H_XS + 5.0;

        // --- Pan (zeigt bei Read den Wert der Kurve, meldet Bewegungen der Automation)
        // Feste Textbreite („L100“), damit der Drehregler beim Ziehen von C → L100 nicht wackelt
        use crate::automation::regler;
        use osynth_modell::AutomationsZiel;
        let kid = k.pegel_id().to_string();
        let pan_gezeigt = regler::zeigen(ui.ctx(), &kid, &AutomationsZiel::Pan, kanal.pan);
        let mut pan = pan_gezeigt;
        let mut v = widgets::pan_zu_regler(pan);
        let pt = widgets::pan_text(pan);
        let max_tb = widgets::textbreite(ui, "L100", theme::schrift(theme::FS_NEBEN));
        let gruppe_b = 28.0 + theme::abstand::S + max_tb;
        let gx = (rect.center().x - gruppe_b / 2.0).round();
        let knopf_m = pos2(gx + 14.0, y + 14.0);
        let pan_flaeche = Rect::from_x_y_ranges(l..=rr, y..=y + 28.0);
        let pan_resp = widgets::regler(ui, pan_flaeche, knopf_m, id.with("pan"), &mut v, 0.5, &ReglerStil::mixer(true));
        if pan_resp.changed() {
            pan = widgets::regler_zu_pan(v);
        }
        regler::bedient(ui.ctx(), &pan_resp, &kid, &AutomationsZiel::Pan, pan_gezeigt, pan, &mut kanal.pan);
        p.text(pos2(gx + 28.0 + theme::abstand::S, y + 14.0), Align2::LEFT_CENTER, pt, theme::schrift(theme::FS_NEBEN), if pan_resp.hovered() || pan_resp.dragged() { theme::t() } else { theme::t_2() });
        y += 28.0 + 5.0;

        // --- Faderwert | Spitzenwert
        let pegel = widgets::pegel_lesen(ui.ctx(), u.status, k.pegel_id());
        let hb = (breite - 3.0) / 2.0;
        let wert_r = Rect::from_min_size(pos2(l, y), vec2(hb, theme::H_XS));
        let spitze_r = Rect::from_min_size(pos2(l + hb + 3.0, y), vec2(hb, theme::H_XS));
        let spitze_resp = ui.interact(spitze_r, id.with("spitze"), Sense::click());
        p.rect_filled(wert_r, theme::ecke_m(), theme::well());
        let spitze_bg = if spitze_resp.hovered() { theme::mischen(theme::well(), theme::WEISS, 0.05) } else { theme::well() };
        p.rect_filled(spitze_r, theme::ecke_m(), spitze_bg);
        let db_gezeigt = regler::zeigen(ui.ctx(), &kid, &AutomationsZiel::Lautstaerke, kanal.lautstaerke_db);
        let mut db = db_gezeigt;
        p.text(wert_r.center(), Align2::CENTER_CENTER, widgets::db_zahl(db), theme::schrift(theme::FS_NEBEN), theme::t());
        let max = pegel.max_db as f64;
        let spitze_farbe = if max > 0.0 { theme::red() } else if spitze_resp.hovered() { theme::t_2() } else { theme::t_3() };
        p.text(spitze_r.center(), Align2::CENTER_CENTER, widgets::db_zahl(max), theme::schrift(theme::FS_NEBEN), spitze_farbe);
        if spitze_resp.on_hover_text("Spitzenwert zurücksetzen").clicked() {
            widgets::pegel_max_zuruecksetzen(ui.ctx(), k.pegel_id());
        }
        y += theme::H_XS + 5.0;

        // --- Fader-Zone bis über M/S und Namen
        let fz_unten = rect.bottom() - name_h - 5.0 - ms_h - 5.0;
        if fz_unten > y + 40.0 {
            let fz = Rect::from_x_y_ranges(l..=rr, y..=fz_unten);
            let fr = widgets::fader_zone(ui, fz, id.with("fader"), &mut db, ausgewaehlt, &pegel);
            regler::bedient(ui.ctx(), &fr, &kid, &AutomationsZiel::Lautstaerke, db_gezeigt, db, &mut kanal.lautstaerke_db);
            let titel = format!("{}Fader {name}", u.label_praefix);
            fr.widget_info(|| egui::WidgetInfo::slider(true, db, titel.clone()));
        }
    }

    // --- M / S (Audiospuren: M / S / I)
    let kid = k.pegel_id().to_string();
    let ms_y = rect.bottom() - name_h - 5.0 - ms_h;
    let n_knoepfe = if mithoeren.is_some() { 3.0 } else { 2.0 };
    let kb = (breite - 3.0 * (n_knoepfe - 1.0)) / n_knoepfe;
    let kr = |i: f32| Rect::from_min_size(pos2(l + i * (kb + 3.0), ms_y), vec2(kb, ms_h));
    let stumm = crate::automation::regler::zeigen_stumm(ui.ctx(), &kid, kanal.stumm);
    if widgets::schalter(ui, kr(0.0), id.with("m"), Schalter::Stumm, stumm).clicked() {
        kanal.stumm = !stumm;
        crate::automation::regler::stumm_geklickt(ui.ctx(), &kid, !stumm);
    }
    if widgets::schalter(ui, kr(1.0), id.with("s"), Schalter::Solo, kanal.solo).clicked() {
        kanal.solo = !kanal.solo;
    }
    if let Some(i) = mithoeren
        && widgets::schalter(ui, kr(2.0), id.with("i"), Schalter::Mithoeren, *i).on_hover_text("Eingang mithören").clicked()
    {
        *i = !*i;
    }

    // --- Name in Spurfarbe
    let name_r = Rect::from_x_y_ranges(rect.left()..=rect.right() - lb, (rect.bottom() - name_h)..=rect.bottom());
    let name_bg = match art {
        ZugArt::Spur => widgets::schattieren(theme::spurfarbe(*farbe), -0.3),
        ZugArt::KitZeile | ZugArt::NebenAusgang => widgets::schattieren(theme::spurfarbe(*farbe), -0.4),
        ZugArt::Bus => widgets::schattieren(theme::spurfarbe(*farbe), -0.35),
        ZugArt::Master => widgets::name_master(),
    };
    p.rect_filled(name_r, 0.0, name_bg);
    // OSY-91 / OSY-31 / OSY-34: Aufklapp-Knopf links bzw. +/− für Multi-Out rechts in der Namensleiste
    let mut text_l = name_r.left() + 5.0;
    let mut text_r_ende = name_r.right() - 5.0;
    let mut klapp_rect = Rect::NOTHING;
    let mut rechts_ende = name_r.right();
    match &mut zusatz {
        ZugZusatz::KitSumme { aufgeklappt, zeilen } => {
            klapp_rect = Rect::from_min_size(name_r.min, vec2(20.0, name_r.height()));
            let tipp = if **aufgeklappt {
                format!("Drum-Kit-Zeilen einklappen ({zeilen})")
            } else {
                format!("Drum-Kit-Zeilen aufklappen ({zeilen})")
            };
            let kr = ui.interact(klapp_rect, id.with("kit-klapp"), Sense::click());
            let klabel = format!("{}{tipp}", u.label_praefix);
            kr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, klabel.clone()));
            if kr.is_pointer_button_down_on() {
                p.rect_filled(klapp_rect, 0.0, theme::deckend(theme::SCHWARZ, 0.16));
            } else if kr.hovered() {
                p.rect_filled(klapp_rect, 0.0, theme::deckend(theme::WEISS, 0.10));
            }
            klapp_dreieck(&p, klapp_rect.center(), **aufgeklappt, widgets::NAME_TEXT);
            if kr.on_hover_text(tipp).clicked() {
                **aufgeklappt = !**aufgeklappt;
            }
            text_l = klapp_rect.right() + 2.0;
        }
        ZugZusatz::Ordner { eingeklappt, kinder, .. } => {
            klapp_rect = Rect::from_min_size(name_r.min, vec2(20.0, name_r.height()));
            let tipp = if **eingeklappt {
                format!("Stapel aufklappen ({kinder})")
            } else {
                format!("Stapel einklappen ({kinder})")
            };
            let kr = ui.interact(klapp_rect, id.with("ordner-klapp"), Sense::click());
            let klabel = format!("{}{tipp}", u.label_praefix);
            kr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, klabel.clone()));
            if kr.is_pointer_button_down_on() {
                p.rect_filled(klapp_rect, 0.0, theme::deckend(theme::SCHWARZ, 0.16));
            } else if kr.hovered() {
                p.rect_filled(klapp_rect, 0.0, theme::deckend(theme::WEISS, 0.10));
            }
            klapp_dreieck(&p, klapp_rect.center(), !**eingeklappt, widgets::NAME_TEXT);
            if kr.on_hover_text(tipp).clicked() {
                **eingeklappt = !**eingeklappt;
            }
            text_l = klapp_rect.right() + 2.0;
        }
        ZugZusatz::MultiOutEltern { verfuegbar, aktiv } => {
            // Logic-Stil: + (weiteren Neben-Ausgang anlegen) und − (letzten entfernen)
            let kann_plus = *verfuegbar == 0 || *aktiv < *verfuegbar;
            let kb = 16.0;
            let plus_r = Rect::from_min_size(pos2(name_r.right() - kb - 2.0, name_r.center().y - kb * 0.5), vec2(kb, kb));
            let pr = ui.interact(plus_r, id.with("multiout-plus"), if kann_plus { Sense::click() } else { Sense::hover() });
            let plabel = format!("{}Neben-Ausgang hinzufügen", u.label_praefix);
            pr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, kann_plus, plabel.clone()));
            if kann_plus && pr.is_pointer_button_down_on() {
                p.rect_filled(plus_r, theme::ecke_s(), theme::deckend(theme::SCHWARZ, 0.18));
            } else if kann_plus && pr.hovered() {
                p.rect_filled(plus_r, theme::ecke_s(), theme::deckend(theme::WEISS, 0.12));
            }
            let fg_p = if kann_plus { widgets::NAME_TEXT } else { widgets::NAME_TEXT.gamma_multiply(0.35) };
            let c = plus_r.center();
            p.line_segment([pos2(c.x - 3.5, c.y), pos2(c.x + 3.5, c.y)], egui::Stroke::new(1.4, fg_p));
            p.line_segment([pos2(c.x, c.y - 3.5), pos2(c.x, c.y + 3.5)], egui::Stroke::new(1.4, fg_p));
            if pr.on_hover_text("Neben-Ausgang hinzufügen (Out 3–4, 5–6 …)").clicked() && kann_plus {
                aktionen.push(Aktion::NebenAusgangHinzu(k.pegel_id().to_string()));
            }
            rechts_ende = plus_r.left();
            if *aktiv > 0 {
                let minus_r = Rect::from_min_size(pos2(plus_r.left() - kb - 1.0, name_r.center().y - kb * 0.5), vec2(kb, kb));
                let mr = ui.interact(minus_r, id.with("multiout-minus"), Sense::click());
                let mlabel = format!("{}Neben-Ausgang entfernen", u.label_praefix);
                mr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, mlabel.clone()));
                if mr.is_pointer_button_down_on() {
                    p.rect_filled(minus_r, theme::ecke_s(), theme::deckend(theme::SCHWARZ, 0.18));
                } else if mr.hovered() {
                    p.rect_filled(minus_r, theme::ecke_s(), theme::deckend(theme::WEISS, 0.12));
                }
                let cm = minus_r.center();
                p.line_segment([pos2(cm.x - 3.5, cm.y), pos2(cm.x + 3.5, cm.y)], egui::Stroke::new(1.4, widgets::NAME_TEXT));
                if mr.on_hover_text("Letzten Neben-Ausgang entfernen").clicked() {
                    aktionen.push(Aktion::NebenAusgangEntfernen { spur: k.pegel_id().to_string(), ausgang: None });
                }
                rechts_ende = minus_r.left();
            }
            text_r_ende = (rechts_ende - 2.0).max(text_l);
        }
        _ => {}
    }
    let name_id = id.with("name");
    let text_r = Rect::from_x_y_ranges(text_l..=text_r_ende, name_r.y_range());
    let bearbeitet = art != ZugArt::Master && widgets::umbenennen_feld(ui, text_r, name_id, name, theme::schrift_semibold(theme::FS_NEBEN));
    if !bearbeitet {
        widgets::text_gekuerzt(&p, text_r, Align2::CENTER_CENTER, name, theme::schrift_semibold(theme::FS_NEBEN), widgets::NAME_TEXT);
    }
    if art != ZugArt::Master {
        let klick_r = Rect::from_x_y_ranges(klapp_rect.right().max(name_r.left())..=rechts_ende, name_r.y_range());
        let nr = ui.interact(klick_r, name_id.with("klick"), Sense::click());
        if nr.clicked() && u.auswahl_bei_klick {
            aktionen.push(Aktion::Auswahl(k.clone()));
        }
        if nr.double_clicked() {
            widgets::umbenennen_starten(ui.ctx(), name_id, name);
        }
        nr.context_menu(|ui| {
            malen::menue_buendig(ui);
            if let ZugZusatz::KitSumme { aufgeklappt, zeilen } = &mut zusatz {
                let text = if **aufgeklappt {
                    format!("Drum-Kit-Zeilen einklappen ({zeilen})")
                } else {
                    format!("Drum-Kit-Zeilen aufklappen ({zeilen})")
                };
                if malen::menue_eintrag(ui, &text, "", true).clicked() {
                    **aufgeklappt = !**aufgeklappt;
                    ui.close();
                }
                malen::menue_trenner(ui);
            }
            if let ZugZusatz::MultiOutEltern { verfuegbar, aktiv } = &zusatz {
                let kann_plus = *verfuegbar == 0 || *aktiv < *verfuegbar;
                if malen::menue_eintrag(ui, "Neben-Ausgang hinzufügen", "", kann_plus).clicked() {
                    aktionen.push(Aktion::NebenAusgangHinzu(k.pegel_id().to_string()));
                    ui.close();
                }
                if *aktiv > 0 && malen::menue_eintrag(ui, "Letzten Neben-Ausgang entfernen", "", true).clicked() {
                    aktionen.push(Aktion::NebenAusgangEntfernen { spur: k.pegel_id().to_string(), ausgang: None });
                    ui.close();
                }
                malen::menue_trenner(ui);
            }
            if let KanalId::NebenAusgang { spur, ausgang } = &k {
                if malen::menue_eintrag(ui, "Neben-Ausgang entfernen", "", true).clicked() {
                    aktionen.push(Aktion::NebenAusgangEntfernen { spur: spur.clone(), ausgang: Some(ausgang.clone()) });
                    ui.close();
                }
                malen::menue_trenner(ui);
            }
            malen::menue_titel(ui, "Farbe");
            ui.horizontal(|ui| {
                ui.add_space(theme::abstand::M);
                if let Some(f) = widgets::farbwahl(ui, *farbe) {
                    *farbe = f;
                    ui.close();
                }
            });
            ui.add_space(theme::abstand::XS);
            if malen::menue_eintrag(ui, "Umbenennen", "", true).clicked() {
                widgets::umbenennen_starten(ui.ctx(), name_id, name);
                ui.close();
            }
            if art == ZugArt::Bus {
                malen::menue_trenner(ui);
                if let ZugZusatz::ImArrangement(im_arr) = &mut zusatz
                    && malen::menue_eintrag(ui, "Im Arrangement anzeigen", if **im_arr { malen::HAKEN } else { "" }, true)
                        .on_hover_text("Zeigt diesen Bus als eigene Spur im Arrangement zum Automatisieren (OSY-64)")
                        .clicked()
                {
                    **im_arr = !**im_arr;
                    ui.close();
                }
                if malen::menue_eintrag(ui, "Return-Bus", if ist_return { malen::HAKEN } else { "" }, true)
                    .on_hover_text("Jeder Kanal bekommt einen Send-Regler für diesen Bus")
                    .clicked()
                {
                    aktionen.push(Aktion::ReturnSetzen(k.pegel_id().to_string(), !ist_return));
                    ui.close();
                }
                malen::menue_trenner(ui);
                let hinweis = if ENTF_LOESCHT_BUS { "Auch mit Entf, wenn der Bus ausgewählt ist. Strg+Z holt ihn zurück." } else { "Strg+Z holt ihn zurück." };
                if malen::menue_eintrag(ui, "Bus löschen", "", true).on_hover_text(hinweis).clicked() {
                    aktionen.push(Aktion::BusLoeschen(k.pegel_id().to_string()));
                    ui.close();
                }
            }
        });
    } else {
        let mr = ui.interact(name_r, name_id.with("klick"), Sense::click());
        if mr.clicked() {
            aktionen.push(Aktion::Auswahl(k.clone()));
        }
        mr.context_menu(|ui| {
            malen::menue_buendig(ui);
            if let ZugZusatz::ImArrangement(im_arr) = &mut zusatz
                && malen::menue_eintrag(ui, "Im Arrangement anzeigen", if **im_arr { malen::HAKEN } else { "" }, true)
                    .on_hover_text("Zeigt den Master-Kanal als eigene Spur im Arrangement zum Automatisieren (OSY-64)")
                    .clicked()
            {
                **im_arr = !**im_arr;
                ui.close();
            }
        });
    }
}

/// Dezenter Winkelpfeil (oben/unten) für scrollbare Insert-Plätze (OSY-95).
fn scroll_pfeil(p: &egui::Painter, rect: Rect, nach_oben: bool, farbe: egui::Color32) {
    let m = rect.center();
    let dy = if nach_oben { 1.5 } else { -1.5 };
    let pts = vec![pos2(m.x - 3.5, m.y + dy), pos2(m.x, m.y - dy), pos2(m.x + 3.5, m.y + dy)];
    p.add(egui::Shape::line(pts, egui::Stroke::new(1.3, farbe)));
}

enum SlotAktion {
    Eingefuegt { instrument: bool },
}

/// Ein Insert-Platz (belegt, aktiver leerer „+“-Platz darunter oder ruhend leer).
#[allow(clippy::too_many_arguments)]
fn insert_slot(
    ui: &mut Ui,
    rect: Rect,
    kanal_ui_id: Id,
    k: &KanalId,
    kanal_name: &str,
    i: usize,
    kanal: &mut Kanal,
    rechte: ZugRechte,
    u: &Umfeld,
    art: ZugArt,
    aktionen: &mut Vec<Aktion>,
) -> Option<SlotAktion> {
    let anzahl = kanal.geraete.len();
    let p = ui.painter().clone();
    let ppp = ui.pixels_per_point();
    let zieht_insert = u.ziehen.is_some();

    if i < anzahl {
        let pl_id = kanal.geraete[i].id.clone();
        let pl_name = kanal.geraete[i].name.clone();
        let pl_inst = kanal.geraete[i].instrument;
        let pl_umgangen = kanal.geraete[i].umgangen;
        let pl_eigen = kanal.geraete[i].eigen.is_some();
        let pl_unbekannt_art = kanal.geraete[i]
            .eigen
            .as_ref()
            .and_then(osynth_modell::EigenGeraet::unbekannt)
            .map(|u| u.art.clone());
        let geraet_eingefroren = rechte.eingefroren_voll || (rechte.inst_eingefroren && pl_inst);
        let kann_popout = geraete::hat_fenster(&kanal.geraete[i]);
        let slot_id = kanal_ui_id.with(("slot-pl", pl_id.as_str()));
        let sense = if geraet_eingefroren { Sense::click() } else { Sense::click_and_drag() };
        let resp = ui.interact(rect, slot_id, sense);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !geraet_eingefroren, format!("{}Insert {kanal_name}: {pl_name}", u.label_praefix)));

        // Plugin aus der Leiste hierher gezogen?
        let ablage = !zieht_insert && !rechte.eingefroren_voll && crate::spuren::plugin_hover(&resp).is_some();
        if !zieht_insert
            && !rechte.eingefroren_voll
            && let Some(info) = crate::spuren::plugin_release(&resp)
        {
            geraete::plugin_einfuegen_fuer(ui.ctx(), k, kanal, &info, Some(i.min(anzahl)));
            return Some(SlotAktion::Eingefuegt { instrument: info.instrument });
        }

        let knopf = Rect::from_min_size(rect.min, vec2(17.0, rect.height()));
        if !geraet_eingefroren
            && !zieht_insert
            && resp.dragged_by(egui::PointerButton::Primary)
            && ui.input(|inp| match (inp.pointer.press_origin(), inp.pointer.interact_pos()) {
                (Some(a), Some(b)) => !knopf.contains(a) && a.distance(b) >= ZIEH_SCHWELLE,
                _ => false,
            })
        {
            aktionen.push(Aktion::InsertZiehenStart(InsertZiehen {
                quelle: k.clone(),
                von: i,
                plugin_id: pl_id.clone(),
                name: pl_name.clone(),
                instrument: pl_inst,
                abgebrochen: false,
            }));
        }

        let zustand = geraete::plugin_zustand(u.status, &pl_id);
        let inst = pl_inst && i == 0;
        let ist_quelle = u.ziehen.is_some_and(|z| z.quelle == *k && z.plugin_id == pl_id);
        let z = if zieht_insert {
            theme::Zustand::default().an(inst)
        } else {
            theme::Zustand::von(&resp).an(inst)
        };
        let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
        p.rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
        let text_farbe = if pl_umgangen {
            theme::t_3()
        } else if inst {
            fg
        } else if z.hover {
            theme::t_hi()
        } else {
            theme::t()
        };
        // Umgehen-Knopf links beim Überfahren (wie in Logic)
        let mut text_l = rect.left() + 7.0;
        if z.hover || pl_umgangen {
            let farbe = if pl_umgangen { theme::t_3() } else { theme::akzent() };
            widgets::icon(&p, Rect::from_center_size(knopf.center() + vec2(1.0, 0.0), vec2(11.0, 11.0)), widgets::Icon::Power, farbe);
            text_l = rect.left() + 17.0;
        }
        let punkt = if pl_unbekannt_art.is_some() {
            Some(theme::amber())
        } else {
            geraete::zustand_farbe(zustand)
        };
        let text_r = if punkt.is_some() { rect.right() - 12.0 } else { rect.right() - 5.0 };
        widgets::text_gekuerzt(&p, Rect::from_x_y_ranges(text_l..=text_r, rect.y_range()), Align2::LEFT_CENTER, &pl_name, theme::schrift(theme::FS_NEBEN), text_farbe);
        if let Some(f) = punkt {
            p.circle_filled(pos2(rect.right() - 7.0, rect.center().y), 2.5, f);
        }
        if ist_quelle {
            if u.kopieren {
                p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::akzent()), egui::StrokeKind::Inside);
            } else {
                p.rect_filled(rect, theme::ecke_m(), theme::ZIEH_SCHLEIER);
            }
        }
        if ablage {
            p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::akzent()), egui::StrokeKind::Inside);
        }

        let resp = if zieht_insert {
            resp
        } else if let Some(art) = &pl_unbekannt_art {
            resp.on_hover_text(format!(
                "Unbekanntes OSYNTH-Gerät („{art}“) – wird umgangen, Einstellungen bleiben beim Speichern erhalten"
            ))
        } else if let Some(zs) = zustand {
            resp.on_hover_text(geraete::zustand_text(zs))
        } else {
            resp
        };
        // OSY-120 & OSY-118: Alt+Klick entfernt (mit Undo + Zustand), Strg+Klick umgeht,
        // Klick öffnet Fenster bzw. zeigt Geräte-Reiter; Ziehschwelle trennt Klick von Ziehen.
        let unter_schwelle = ui.input(|inp| match (inp.pointer.press_origin(), inp.pointer.interact_pos()) {
            (Some(a), Some(b)) => a.distance(b) < ZIEH_SCHWELLE,
            _ => true,
        });
        let mods = ui.input(|inp| inp.modifiers);
        if !zieht_insert && unter_schwelle && resp.clicked() {
            let ueber_knopf = resp.interact_pointer_pos().is_some_and(|q| knopf.contains(q));
            if ueber_knopf {
                if !geraet_eingefroren {
                    kanal.geraete[i].umgangen = !kanal.geraete[i].umgangen;
                }
            } else if mods.alt && !mods.command {
                if !geraet_eingefroren {
                    insert_entfernen_anfordern(ui.ctx(), InsertEntfernenAuftrag { kanal: k.clone(), plugin_id: pl_id.clone(), ersetzen: None });
                }
            } else if (mods.command || mods.ctrl) && !mods.alt {
                if !geraet_eingefroren {
                    kanal.geraete[i].umgangen = !kanal.geraete[i].umgangen;
                }
            } else if !pl_eigen || crate::eigen::INSERT_EINFACHKLICK_OEFFNET || resp.double_clicked() {
                geraete::insert_oeffnen(u.engine, ui.ctx(), k, &kanal.geraete[i]);
            }
        }
        let mut ersetzen_oeffnen = false;
        let fehler = matches!(zustand, Some(osynth_engine::PluginZustand::Fehler(_)));
        resp.context_menu(|ui| {
            malen::menue_buendig(ui);
            if fehler {
                if malen::menue_eintrag(ui, "Neu starten", "", true).clicked() {
                    geraete::neu_starten(u.engine, &kanal.geraete[i].id);
                    ui.close();
                }
                malen::menue_trenner(ui);
            }
            if kann_popout && malen::menue_eintrag(ui, "Fenster öffnen", "", true).clicked() {
                geraete::fenster_oeffnen_von(u.engine, ui.ctx(), &kanal.geraete[i]);
                ui.close();
            }
            if malen::menue_eintrag(ui, "Ersetzen …", "", !geraet_eingefroren).clicked() {
                ersetzen_oeffnen = true;
                ui.close();
            }
            let umg = kanal.geraete[i].umgangen;
            if malen::menue_eintrag(ui, "Umgehen", if umg { malen::HAKEN } else { "Strg+Klick" }, !geraet_eingefroren).clicked() {
                kanal.geraete[i].umgangen = !umg;
                ui.close();
            }
            malen::menue_trenner(ui);
            if malen::menue_eintrag(ui, "Entfernen", "Alt+Klick", !geraet_eingefroren).clicked() {
                insert_entfernen_anfordern(ui.ctx(), InsertEntfernenAuftrag { kanal: k.clone(), plugin_id: pl_id.clone(), ersetzen: None });
                ui.close();
            }
        });
        if ersetzen_oeffnen {
            geraete::plugin_ersetzen_oeffnen(ui.ctx(), resp.id);
        }
        if let Some(info) = geraete::plugin_ersetzen_auswahl(&resp, art == ZugArt::Spur) {
            insert_entfernen_anfordern(ui.ctx(), InsertEntfernenAuftrag { kanal: k.clone(), plugin_id: pl_id.clone(), ersetzen: Some(info) });
        }
        return None;
    }

    // Leerer Platz (bei `i == anzahl` und nicht voll eingefroren der aktive „+“-Platz)
    let slot_id = kanal_ui_id.with(("slot-leer", i));
    let aktiv_leer = i == anzahl && !rechte.eingefroren_voll;
    let resp = ui.interact(rect, slot_id, if aktiv_leer { Sense::click() } else { Sense::hover() });
    if aktiv_leer {
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{}Insert hinzufügen ({kanal_name})", u.label_praefix)));
    }
    let ablage = !zieht_insert && !rechte.eingefroren_voll && crate::spuren::plugin_hover(&resp).is_some();
    if !zieht_insert
        && !rechte.eingefroren_voll
        && let Some(info) = crate::spuren::plugin_release(&resp)
    {
        geraete::plugin_einfuegen_fuer(ui.ctx(), k, kanal, &info, None);
        return Some(SlotAktion::Eingefuegt { instrument: info.instrument });
    }
    let bg = if !zieht_insert && aktiv_leer && resp.hovered() {
        theme::mischen(theme::well(), theme::WEISS, 0.04)
    } else {
        theme::well()
    };
    p.rect_filled(rect, theme::ecke_m(), bg);
    if aktiv_leer {
        if !zieht_insert && resp.hovered() {
            widgets::icon(&p, Rect::from_center_size(rect.center(), vec2(11.0, 11.0)), widgets::Icon::Plus, theme::t_2());
        }
        if let Some(info) = geraete::plugin_auswahl(&resp, art == ZugArt::Spur) {
            geraete::plugin_einfuegen_fuer(ui.ctx(), k, kanal, &info, None);
            return Some(SlotAktion::Eingefuegt { instrument: info.instrument });
        }
    }
    if ablage {
        p.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::akzent()), egui::StrokeKind::Inside);
    }
    None
}

/// Send-Regler für einen Return-Bus. Ohne `Send` im Modell steht er auf −∞; beim ersten
/// Bewegen entsteht der Eintrag.
#[allow(clippy::too_many_arguments)]
fn send_regler(ui: &mut Ui, flaeche: Rect, mitte: egui::Pos2, id: Id, ret: &(String, String), k: &KanalId, kanal_name: &str, kanal: &mut Kanal, u: &Umfeld, aktionen: &mut Vec<Aktion>) {
    let p = ui.painter().clone();
    let (ret_id, ret_name) = (ret.0.as_str(), ret.1.as_str());
    let hervorgehoben = u.send_hervorgehoben == Some(ret_id);
    let label_pos = pos2(mitte.x, mitte.y + 14.0 + 7.0);
    let mut stil = ReglerStil::mixer(false);
    let erlaubt = ziel_erlaubt(u.kanten, k, ret_id);
    let idx = kanal.sends.iter().position(|s| s.ziel == ret_id);
    p.text(label_pos, Align2::CENTER_CENTER, send_name(ret_name), theme::schrift(theme::FS_KLEIN), if hervorgehoben { theme::akzent() } else { theme::t_3() });
    if !erlaubt {
        stil.gedimmt = true;
        widgets::regler_zeichnen(&p, mitte, 0.0, &stil);
        ui.interact(flaeche, id, Sense::hover()).on_hover_text(format!("{ret_name}: würde eine Schleife bilden"));
        return;
    }
    if let Some(s) = idx.map(|i| &kanal.sends[i]) {
        stil.gedimmt = s.aus;
        if s.vor_fader {
            stil.wert_farbe = theme::amber();
        }
    }
    if hervorgehoben {
        stil.wert_farbe = theme::akzent();
    }
    let alt_db = idx.map(|i| kanal.sends[i].pegel_db).unwrap_or(widgets::STILLE_DB);
    // Automation (OSY-21): bei Read den Kurvenwert zeigen, Bewegungen melden
    let send_ziel = idx.map(|i| osynth_modell::AutomationsZiel::Send { send: kanal.sends[i].id.clone() });
    let gezeigt_db = send_ziel.as_ref().map(|z| crate::automation::regler::zeigen(ui.ctx(), k.pegel_id(), z, alt_db)).unwrap_or(alt_db);
    let mut v = widgets::db_zu_weg(gezeigt_db) as f64;
    // Doppelklick/Strg-Klick: zurück auf −∞ (wie Ableton)
    let resp = widgets::regler(ui, flaeche, mitte, id, &mut v, 0.0, &stil);
    if !u.label_praefix.is_empty() {
        let label = format!("{}Send {kanal_name}: {ret_name}", u.label_praefix);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
    }
    if resp.clicked() && !ui.input(|i| i.modifiers.command || i.modifiers.ctrl || i.modifiers.alt) {
        aktionen.push(Aktion::SendGeklickt(ret_id.to_string()));
    }
    let mut neu_db = gezeigt_db;
    if resp.changed() {
        neu_db = widgets::db_runden(widgets::weg_zu_db(v as f32));
        if idx.is_none() {
            kanal.sends.push(neuer_send(ret_id.to_string(), neu_db));
        }
    }
    if let (Some(i), Some(z)) = (idx, send_ziel.as_ref()) {
        crate::automation::regler::bedient(ui.ctx(), &resp, k.pegel_id(), z, gezeigt_db, neu_db, &mut kanal.sends[i].pegel_db);
    }
    let idx = kanal.sends.iter().position(|s| s.ziel == ret_id);
    let jetzt = idx.map(|i| &kanal.sends[i]);
    let text = match jetzt {
        Some(s) => format!("{ret_name}: {}{}{}", widgets::db_text(s.pegel_db), if s.vor_fader { ", vor dem Fader" } else { "" }, if s.aus { ", aus" } else { "" }),
        None => format!("{ret_name}: −∞ dB"),
    };
    let resp = resp.on_hover_text(text);
    let mut entfernen = false;
    resp.context_menu(|ui| {
        malen::menue_buendig(ui);
        malen::menue_titel(ui, ret_name);
        // Eintrag erst anlegen, wenn wirklich etwas umgestellt wird
        let (mut vor, mut aus) = idx.map(|i| (kanal.sends[i].vor_fader, kanal.sends[i].aus)).unwrap_or((false, false));
        let a = malen::menue_eintrag(ui, "Vor dem Fader", if vor { malen::HAKEN } else { "" }, true).clicked();
        if a {
            vor = !vor;
        }
        let b = malen::menue_eintrag(ui, "Aus", if aus { malen::HAKEN } else { "" }, true).clicked();
        if b {
            aus = !aus;
        }
        if a || b {
            let i = idx.unwrap_or_else(|| {
                kanal.sends.push(neuer_send(ret_id.to_string(), widgets::STILLE_DB));
                kanal.sends.len() - 1
            });
            kanal.sends[i].vor_fader = vor;
            kanal.sends[i].aus = aus;
            ui.close();
        }
        malen::menue_trenner(ui);
        if malen::menue_eintrag(ui, "Zurücksetzen (−∞)", "", true).clicked() {
            entfernen = true;
            ui.close();
        }
    });
    if entfernen {
        kanal.sends.retain(|s| s.ziel != ret_id);
    }
}

/// Vorschlag `mixer-sends-balken`: waagerechter Send-Balken (Busname links, dB rechts, Füllung
/// zeigt Pegel und Vor-Fader-Farbe). Ziehen regelt den Pegel, Doppelklick setzt auf −∞.
#[allow(clippy::too_many_arguments)]
fn send_balken(ui: &mut Ui, rect: Rect, id: Id, ret: &(String, String), k: &KanalId, kanal_name: &str, kanal: &mut Kanal, u: &Umfeld, aktionen: &mut Vec<Aktion>) {
    let p = ui.painter().clone();
    let (ret_id, ret_name) = (ret.0.as_str(), ret.1.as_str());
    let hervorgehoben = u.send_hervorgehoben == Some(ret_id);
    let erlaubt = ziel_erlaubt(u.kanten, k, ret_id);
    let idx = kanal.sends.iter().position(|s| s.ziel == ret_id);
    p.rect_filled(rect, theme::ecke_s(), theme::well());
    if !erlaubt {
        widgets::text_gekuerzt(&p, rect.shrink2(vec2(theme::abstand::XS, 0.0)), Align2::LEFT_CENTER, send_name(ret_name), theme::schrift(theme::FS_KLEIN), theme::t_aus());
        ui.interact(rect, id, Sense::hover()).on_hover_text(format!("{ret_name}: würde eine Schleife bilden"));
        return;
    }
    let (vor_fader, aus) = idx.map(|i| (kanal.sends[i].vor_fader, kanal.sends[i].aus)).unwrap_or((false, false));
    let alt_db = idx.map(|i| kanal.sends[i].pegel_db).unwrap_or(widgets::STILLE_DB);
    let send_ziel = idx.map(|i| osynth_modell::AutomationsZiel::Send { send: kanal.sends[i].id.clone() });
    let gezeigt_db = send_ziel.as_ref().map(|z| crate::automation::regler::zeigen(ui.ctx(), k.pegel_id(), z, alt_db)).unwrap_or(alt_db);
    let mut v = widgets::db_zu_weg(gezeigt_db) as f64;
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    if !u.label_praefix.is_empty() {
        let label = format!("{}Send {kanal_name}: {ret_name}", u.label_praefix);
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label.clone()));
    }
    if resp.clicked() && !ui.input(|i| i.modifiers.command || i.modifiers.ctrl || i.modifiers.alt) {
        aktionen.push(Aktion::SendGeklickt(ret_id.to_string()));
    }
    if hervorgehoben {
        malen::rahmen(&p, rect, theme::RADIUS_S, theme::akzent());
    }
    let mut geaendert = false;
    if resp.dragged() {
        let d = resp.drag_delta();
        let fein = ui.input(|i| i.modifiers.shift);
        let schritt = if fein { 0.0015 } else { 0.006 };
        v = (v + ((d.x - d.y) as f64) * schritt).clamp(0.0, 1.0);
        geaendert = true;
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    let rad = widgets::mausrad(ui, &resp) as f64;
    if rad != 0.0 {
        v = (v + rad * 0.04).clamp(0.0, 1.0);
        geaendert = true;
    }
    if resp.double_clicked() {
        v = 0.0;
        geaendert = true;
    }
    let mut neu_db = gezeigt_db;
    if geaendert {
        neu_db = widgets::db_runden(widgets::weg_zu_db(v as f32));
        if idx.is_none() {
            kanal.sends.push(neuer_send(ret_id.to_string(), neu_db));
        } else if send_ziel.is_none()
            && let Some(i) = idx
            && let Some(s) = kanal.sends.get_mut(i)
        {
            s.pegel_db = neu_db;
        }
    }
    if let (Some(i), Some(z)) = (idx, send_ziel.as_ref())
        && let Some(s) = kanal.sends.get_mut(i)
    {
        crate::automation::regler::bedient(ui.ctx(), &resp, k.pegel_id(), z, gezeigt_db, neu_db, &mut s.pegel_db);
    }
    let anteil = (v as f32).clamp(0.0, 1.0);
    if anteil > 0.005 {
        let fill_farbe = if aus {
            theme::ctl()
        } else if vor_fader {
            theme::deckend(theme::akzent(), 0.36)
        } else {
            theme::ctl_hi()
        };
        let fill = Rect::from_min_size(rect.min, vec2((rect.width() * anteil).max(2.0), rect.height()));
        p.rect_filled(fill, theme::ecke_s(), fill_farbe);
    }
    if resp.hovered() || resp.dragged() {
        malen::rahmen(&p, rect, theme::RADIUS_S, theme::hair());
    }
    let db_txt = if neu_db <= widgets::STILLE_DB + 0.5 { "−∞".to_string() } else { widgets::db_zahl(neu_db) };
    let db_b = widgets::textbreite(ui, &db_txt, theme::schrift(theme::FS_KLEIN));
    let name_fg = if aus || anteil <= 0.005 { theme::t_3() } else if resp.hovered() { theme::t_hi() } else { theme::t() };
    let db_fg = if aus || anteil <= 0.005 { theme::t_3() } else if vor_fader { theme::akzent() } else { theme::t_2() };
    widgets::text_gekuerzt(&p, Rect::from_x_y_ranges(rect.left() + theme::abstand::XS..=(rect.right() - db_b - theme::abstand::S).max(rect.left() + 16.0), rect.y_range()), Align2::LEFT_CENTER, send_name(ret_name), theme::schrift(theme::FS_KLEIN), name_fg);
    p.text(pos2(rect.right() - theme::abstand::XS, rect.center().y), Align2::RIGHT_CENTER, &db_txt, theme::schrift(theme::FS_KLEIN), db_fg);

    let idx = kanal.sends.iter().position(|s| s.ziel == ret_id);
    let mut entfernen = false;
    resp.on_hover_text(format!("{ret_name}: {}", if neu_db <= widgets::STILLE_DB + 0.5 { "−∞ dB".into() } else { widgets::db_text(neu_db) }))
        .context_menu(|ui| {
            malen::menue_buendig(ui);
            malen::menue_titel(ui, ret_name);
            let (mut vor, mut aus_k) = idx.map(|i| (kanal.sends[i].vor_fader, kanal.sends[i].aus)).unwrap_or((false, false));
            let a = malen::menue_eintrag(ui, "Vor dem Fader", if vor { malen::HAKEN } else { "" }, true).clicked();
            if a {
                vor = !vor;
            }
            let b = malen::menue_eintrag(ui, "Aus", if aus_k { malen::HAKEN } else { "" }, true).clicked();
            if b {
                aus_k = !aus_k;
            }
            if a || b {
                let i = idx.unwrap_or_else(|| {
                    kanal.sends.push(neuer_send(ret_id.to_string(), widgets::STILLE_DB));
                    kanal.sends.len() - 1
                });
                kanal.sends[i].vor_fader = vor;
                kanal.sends[i].aus = aus_k;
                ui.close();
            }
            malen::menue_trenner(ui);
            if malen::menue_eintrag(ui, "Zurücksetzen (−∞)", "", true).clicked() {
                entfernen = true;
                ui.close();
            }
        });
    if entfernen {
        kanal.sends.retain(|s| s.ziel != ret_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::SpurArt;

    #[test]
    fn schleifen_erkennen() {
        let mut p = Projekt::neu("T", 120.0);
        let a = p.bus_hinzufuegen("A").id.clone();
        let b = p.bus_hinzufuegen("B").id.clone();
        let c = p.bus_hinzufuegen("C").id.clone();
        // A → B → C
        p.busse[0].kanal.ausgang = Ausgang::Bus(b.clone());
        p.busse[1].kanal.sends.push(neuer_send(c.clone(), -12.0));
        let kanten = bus_kanten(&p);
        assert!(erreicht(&kanten, &a, &c));
        assert!(!erreicht(&kanten, &c, &a));
        // C darf nicht auf A oder B, A darf auf C, niemand auf sich selbst
        assert!(!ziel_erlaubt(&kanten, &KanalId::Bus(c.clone()), &a));
        assert!(!ziel_erlaubt(&kanten, &KanalId::Bus(c.clone()), &b));
        assert!(ziel_erlaubt(&kanten, &KanalId::Bus(a.clone()), &c));
        assert!(!ziel_erlaubt(&kanten, &KanalId::Bus(a.clone()), &a));
        assert!(ziel_erlaubt(&kanten, &KanalId::Spur("x".into()), &a));
        assert!(!ziel_erlaubt(&kanten, &KanalId::Master, &a));
    }

    #[test]
    fn auswahl_und_kanaele() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("Bass", SpurArt::Midi).id.clone();
        let b = bus_anlegen(&mut p);
        assert_eq!(p.bus(&b).unwrap().name, "Bus 1");
        let b2 = bus_anlegen(&mut p);
        assert_eq!(p.bus(&b2).unwrap().name, "Bus 2");
        let mut a = Auswahl::default();
        KanalId::Bus(b.clone()).auswaehlen(&mut a);
        assert_eq!(KanalId::aus_auswahl(&a), Some(KanalId::Bus(b.clone())));
        KanalId::Spur(s.clone()).auswaehlen(&mut a);
        assert!(a.bus.is_none());
        assert!(KanalId::Spur(s.clone()).ist_ausgewaehlt(&a));
        KanalId::Master.auswaehlen(&mut a);
        assert_eq!(KanalId::aus_auswahl(&a), Some(KanalId::Master));
        kanal_mut(&mut p, &KanalId::Spur(s.clone())).unwrap().lautstaerke_db = -3.0;
        assert_eq!(kanal(&p, &KanalId::Spur(s)).unwrap().lautstaerke_db, -3.0);
        assert_eq!(KanalId::Master.pegel_id(), "master");
    }

    #[test]
    fn return_busse() {
        let mut p = Projekt::neu("T", 120.0);
        let g = bus_anlegen_als(&mut p, BusArt::Gruppe);
        let h = bus_anlegen_als(&mut p, BusArt::Return);
        let d = bus_anlegen_als(&mut p, BusArt::Return);
        assert_eq!(p.bus(&g).unwrap().name, "Bus 1");
        assert_eq!(p.bus(&h).unwrap().name, "Return 1");
        assert_eq!(p.bus(&d).unwrap().name, "Return 2");
        assert_eq!(returns(&p).iter().map(|(i, _)| i.clone()).collect::<Vec<_>>(), [h.clone(), d.clone()]);
        let s = p.spur_hinzufuegen("Pad", SpurArt::Midi);
        s.kanal.sends.push(neuer_send(h.clone(), -6.0));
        s.kanal.sends.push(neuer_send(d.clone(), -9.0));
        // Markierung aufheben: Sends auf den Bus verschwinden, andere bleiben
        return_setzen(&mut p, &h, false);
        assert!(!p.bus(&h).unwrap().ist_return);
        assert_eq!(p.spuren[0].kanal.sends.len(), 1);
        assert_eq!(p.spuren[0].kanal.sends[0].ziel, d);
        return_setzen(&mut p, &g, true);
        assert_eq!(returns(&p).len(), 2);
    }

    #[test]
    fn bus_loeschen_faellt_zurueck() {
        let mut p = Projekt::neu("T", 120.0);
        let drums = bus_anlegen_als(&mut p, BusArt::Gruppe);
        let hall = bus_anlegen_als(&mut p, BusArt::Return);
        let s = p.spur_hinzufuegen("Kick", SpurArt::Audio);
        s.kanal.ausgang = Ausgang::Bus(drums.clone());
        s.kanal.sends.push(neuer_send(hall.clone(), -12.0));
        let mut a = Auswahl::default();
        KanalId::Bus(hall.clone()).auswaehlen(&mut a);
        // Entf löscht den ausgewählten Bus (nicht den Master, nicht bei gewählter Spur)
        assert!(ausgewaehlten_bus_loeschen(&mut p, &mut a));
        assert!(p.bus(&hall).is_none());
        assert!(p.spuren[0].kanal.sends.is_empty());
        assert_eq!(a.bus, None);
        KanalId::Master.auswaehlen(&mut a);
        assert!(!ausgewaehlten_bus_loeschen(&mut p, &mut a));
        assert!(bus_loeschen(&mut p, &mut a, &drums));
        assert_eq!(p.spuren[0].kanal.ausgang, Ausgang::Master);
        assert!(!bus_loeschen(&mut p, &mut a, &drums));
    }

    #[test]
    fn zuege_enden_vor_dem_master() {
        // HDMI-A-1: Demo mit 12 Kanalzügen passt ganz (Felder etwas schmaler)
        assert_eq!(zuege_breite(1836.0, 12), 12.0 * ZUG_B);
        // DP-2 (1329 Punkte breit): gescrollt, Sichtbereich aus ganzen Kanalzügen
        let b = zuege_breite(1265.0, 12);
        assert_eq!(b % ZUG_B, 0.0);
        assert!(b + MASTER_B + 2.0 * FELD_MIN_B + 22.0 <= 1265.0);
        // wenige Kanäle: genau so breit wie nötig; sehr schmal: mindestens ein Kanalzug
        assert_eq!(zuege_breite(1836.0, 3), 3.0 * ZUG_B);
        assert_eq!(zuege_breite(300.0, 12), ZUG_B);
        assert_eq!(zuege_breite(300.0, 0), 0.0);
    }

    #[test]
    fn send_raster_wie_f() {
        // (Spalten, Reihen, sichtbare Regler)
        assert_eq!(send_raster(0), (2, 1, 0));
        assert_eq!(send_raster(2), (2, 1, 2));
        assert_eq!(send_raster(3), (3, 1, 3));
        assert_eq!(send_raster(5), (3, 2, 5));
        assert_eq!(send_raster(6), (3, 2, 6));
        assert_eq!(send_raster(9), (3, 2, 6));
    }

    #[test]
    fn texte() {
        let mut p = Projekt::neu("T", 120.0);
        assert_eq!(kopf_info(&p), "0 Kanäle · 0 Busse · Master");
        p.spur_hinzufuegen("A", SpurArt::Audio);
        p.bus_hinzufuegen("Hall Return");
        assert_eq!(kopf_info(&p), "1 Kanal · 1 Bus · Master");
        assert_eq!(send_name("Hall Return"), "Hall");
        assert_eq!(send_name("Delay"), "Delay");
    }

    #[test]
    fn insert_verschieben_und_kopieren_ueber_alle_kanaele() {
        use osynth_modell::{Abgriff, EigenArt, Inhalt, PluginFormat, SidechainQuelle};

        let mut p = Projekt::neu("T", 120.0);
        let a_id = p.spur_hinzufuegen("Audio", SpurArt::Audio).id.clone();
        let m_id = p.spur_hinzufuegen("Synth", SpurArt::Midi).id.clone();
        let m2_id = p.spur_hinzufuegen("Lead", SpurArt::Midi).id.clone();
        let d_id = p.spur_hinzufuegen("Drums", SpurArt::Midi).id.clone();
        let bus_id = p.bus_hinzufuegen("Bus 1").id.clone();

        // Drum-Kit mit Kick- und Snare-Zeile
        let dummy_sample = osynth_modell::SampleVerweis {
            datei: "s.wav".into(),
            inhalt: Inhalt::von_bytes(b"s"),
            bytes: 1,
        };
        let (kick_id, snare_id) = {
            let kit = p.spur_mut(&d_id).unwrap().drumkit_mut().unwrap();
            kit.klang_hinzufuegen("Kick", dummy_sample.clone());
            kit.klang_hinzufuegen("Snare", dummy_sample.clone());
            (kit.klaenge[0].id.clone(), kit.klaenge[1].id.clone())
        };

        // Audio-Spur: EQ, Kompressor (mit Sidechain von Audio -> auf anderem Kanal gültig, auf Audio selbst ungültig), Limiter
        let eq_id = p.spur_mut(&a_id).unwrap().kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).id.clone();
        let komp_id = p.spur_mut(&a_id).unwrap().kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).id.clone();
        let lim_id = p.spur_mut(&a_id).unwrap().kanal.eigenes_geraet_hinzufuegen(EigenArt::Limiter).id.clone();
        p.spur_mut(&a_id).unwrap().kanal.geraete[1]
            .sidechain
            .push(SidechainQuelle { kanal: m_id.clone(), abgriff: Abgriff::NachFader });
        // Midi-Spur: Instrument + fremdes Effekt-Plugin mit Zustand
        let inst_id = {
            let g = p.spur_mut(&m_id).unwrap().kanal.plugin_hinzufuegen(PluginFormat::Clap, "/s.clap", "s", "Synth");
            g.instrument = true;
            g.id.clone()
        };
        let rev_id = {
            let g = p.spur_mut(&m_id).unwrap().kanal.plugin_hinzufuegen(PluginFormat::Clap, "/r.clap", "r", "Reverb");
            g.zustand = Some(Inhalt::von_bytes(b"live-state"));
            g.umgangen = true;
            g.id.clone()
        };

        // 1) Im selben Kanal umsortieren: EQ hinter Limiter (vor = 3)
        let ka = KanalId::Spur(a_id.clone());
        let km = KanalId::Spur(m_id.clone());
        let km2 = KanalId::Spur(m2_id.clone());
        let kk = KanalId::KitZeile { spur: d_id.clone(), klang: kick_id.clone() };
        let ks = KanalId::KitZeile { spur: d_id.clone(), klang: snare_id.clone() };
        let kb = KanalId::Bus(bus_id.clone());

        assert_eq!(insert_verschieben(&mut p, &ka, 0, &ka, 0), None);
        assert_eq!(insert_verschieben(&mut p, &ka, 0, &ka, 1), None);
        assert_eq!(insert_verschieben(&mut p, &ka, 0, &ka, 3), Some(2));
        assert_eq!(
            p.spur(&a_id).unwrap().kanal.geraete.iter().map(|g| g.id.as_str()).collect::<Vec<_>>(),
            [komp_id.as_str(), lim_id.as_str(), eq_id.as_str()]
        );

        // 2) Effekte bleiben hinter dem Instrument (`EFFEKTE_HINTER_INSTRUMENT`)
        assert_eq!(insert_min_vor(&p.spur(&m_id).unwrap().kanal, false), 1);
        assert_eq!(insert_verschieben(&mut p, &ka, 0, &km, 0), Some(1)); // Kompressor auf MIDI-Spur: hinter Instrument!
        assert_eq!(p.spur(&m_id).unwrap().kanal.geraete[0].id, inst_id);
        assert_eq!(p.spur(&m_id).unwrap().kanal.geraete[1].id, komp_id);
        // Sidechain auf sich selbst (`m_id`) wurde beim Verschieben auf `m_id` bereinigt
        assert!(p.spur(&m_id).unwrap().kanal.geraete[1].sidechain.is_empty());

        // 3) Instrument darf nicht auf Audio, Bus, Master oder Drum-Kit-Zeile, aber auf freie MIDI-Spur
        assert!(!insert_ziel_erlaubt(&p, &ka, true, Some(&inst_id)));
        assert!(!insert_ziel_erlaubt(&p, &kb, true, Some(&inst_id)));
        assert!(!insert_ziel_erlaubt(&p, &KanalId::Master, true, Some(&inst_id)));
        assert!(!insert_ziel_erlaubt(&p, &kk, true, Some(&inst_id)));
        assert!(insert_ziel_erlaubt(&p, &km2, true, Some(&inst_id)));
        assert_eq!(insert_verschieben(&mut p, &km, 0, &km2, 0), Some(0));
        assert_eq!(p.spur(&m2_id).unwrap().kanal.geraete[0].id, inst_id);

        // 4) Alt-Kopie mit fremdem Plugin-Zustand auf Drum-Kit-Zeile (Kick) und weiter auf Snare
        let (kopie_id, idx) = insert_kopieren(&mut p, &km, &rev_id, &kk, 0).expect("Kopie auf Kick-Zeile");
        assert_eq!(idx, 0);
        assert_ne!(kopie_id, rev_id);
        let kopie = &p.kit_klang(&d_id, &kick_id).unwrap().kanal.geraete[0];
        assert_eq!(kopie.zustand, Some(Inhalt::von_bytes(b"live-state")));
        assert!(kopie.umgangen);

        // Verschieben zwischen zwei Drum-Kit-Zeilen
        assert_eq!(insert_verschieben(&mut p, &kk, 0, &ks, 0), Some(0));
        assert!(p.kit_klang(&d_id, &kick_id).unwrap().kanal.geraete.is_empty());
        assert_eq!(p.kit_klang(&d_id, &snare_id).unwrap().kanal.geraete[0].id, kopie_id);

        // 5) Eingefrorene Spur sperrt Quelle und Ziel
        p.spur_mut(&a_id).unwrap().eingefroren = Some(osynth_modell::Eingefroren {
            sample: dummy_sample,
            start_schlaege: 0.0,
            ende_schlaege: 4.0,
            mit_effekten: true,
        });
        assert!(!insert_ziel_erlaubt(&p, &ka, false, None));
        assert_eq!(insert_verschieben(&mut p, &ka, 0, &kb, 0), None);
        assert_eq!(insert_gesamt(&p.spur(&a_id).unwrap().kanal, true, 4), 4);
        assert_eq!(insert_gesamt(&p.spur(&a_id).unwrap().kanal, false, 2), 3); // 2 Geräte + 1 leerer Platz
    }
}
