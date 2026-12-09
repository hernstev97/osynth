//! Reiter „Geräte“ (Version F, `.rack`): links die Kurzform des Kanalzugs (Eingang, Ausgang,
//! Fader), dann die Geräte der Kette nebeneinander, am Ende „+“.
//!
//! Gerät: Kopf mit Ein/Aus, Name, Format, Zustand, Fenster-Knopf; bei Instrumenten die
//! Preset-Zeile; darunter bis zu 8 Makroregler, je einem Plugin-Parameter zugeordnet.
//!
//! Bedienung (was F nicht zeigt, nach Ableton/Logic, hier gesammelt änderbar):
//! * Kopf ziehen: Reihenfolge ändern. Rechtsklick auf den Kopf: Fenster, Umgehen, Entfernen.
//! * Leeres Makrofeld „+ Makro“: Klick öffnet die Zuordnung: Parameter suchen oder „Lernen“
//!   (im Plugin-Fenster einen Regler bewegen, der erste geänderte Parameter wird zugeordnet).
//! * Makro-Beschriftung: Doppelklick benennt um, Rechtsklick: Umbenennen, Zuordnung lösen.
//! * „+“ am Ende und leere Insert-Slots im Mixer öffnen das Plugin-Suchmenü (Steven,
//!   27.11.: Suchfeld oben, darunter nach Art und Hersteller gruppiert).
//! * Plugins (`osynth_plugin_host::PluginInfo`) lassen sich per egui-Drag&Drop in die Kette ziehen.
//! * Sidechain (OSY-1, Stevens Entscheidung 25): Plugins mit Neben-Eingang zeigen oben im Gerät
//!   das Feld „Sidechain  Kick ⌄“ wie in Logic. Klick öffnet die Liste der Spuren und Busse;
//!   ein Klick auf eine Quelle schaltet sie an oder aus (mehrere gleichzeitig, Anzeige
//!   „Kick + 2“), rechts daneben der Abgriff je Quelle (vor den Effekten, vor dem Fader, nach dem
//!   Fader). Quellen, die eine Schleife bilden würden, sind ausgegraut, mit Grund beim Überfahren.
use crate::malen;
use crate::mixer::{self, KanalId};
use crate::theme;
use crate::widgets::{self, FaderStil, ReglerStil};
use crate::zustand::Auswahl;
use eframe::egui::{self, Align2, Color32, Id, Rect, Sense, Ui, pos2, vec2};
use osynth_engine::{Befehl, Engine, PluginZustand, SidechainWahl, Status};
use osynth_modell::{Abgriff, Ausgang, Kanal, Makro, Plugin, PluginFormat, Projekt, SidechainQuelle, SpurArt};
use osynth_plugin_host::{ParamInfo, PluginInfo};
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

/// Höchstzahl Makros je Gerät
pub const MAKROS_MAX: usize = 8;

// ---------------------------------------------------------------------------
// Plugins: Liste, Einfügen, Zustand, Fenster
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct PluginListe {
    liste: Option<Arc<Vec<PluginInfo>>>,
    sucht: bool,
}

fn liste_id() -> Id {
    Id::unique("osynth-c2-pluginliste")
}

/// Gefundene Plugins. Beim ersten Aufruf startet die Suche im Hintergrund
/// (`osynth_plugin_host::suchen`); bis dahin `None`.
pub fn plugin_liste(ctx: &egui::Context) -> Option<Arc<Vec<PluginInfo>>> {
    let z: PluginListe = ctx.data(|d| d.get_temp(liste_id())).unwrap_or_default();
    if z.liste.is_none() && !z.sucht {
        ctx.data_mut(|d| d.insert_temp(liste_id(), PluginListe { liste: None, sucht: true }));
        let ctx2 = ctx.clone();
        std::thread::Builder::new()
            .name("plugin-suche".into())
            .spawn(move || {
                let l = osynth_plugin_host::suchen();
                ctx2.data_mut(|d| d.insert_temp(liste_id(), PluginListe { liste: Some(Arc::new(l)), sucht: false }));
                ctx2.request_repaint();
            })
            .ok();
    }
    z.liste
}

/// Liste fest vorgeben (Vorschau, Tests) oder nach einer neuen Suche setzen.
pub fn plugin_liste_setzen(ctx: &egui::Context, liste: Vec<PluginInfo>) {
    ctx.data_mut(|d| d.insert_temp(liste_id(), PluginListe { liste: Some(Arc::new(liste)), sucht: false }));
}

/// Auftrag (OSY-118): ein eigenes Gerät in der Geräte-Kette zeigen (Reiter nach vorn, Kanal
/// wählen, hinscrollen — ohne ein schwebendes Fenster zu öffnen).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EigenZeigenAuftrag {
    pub kanal: KanalId,
    pub plugin_id: String,
}

fn eigen_zeigen_id() -> Id {
    Id::unique("osynth-eigen-zeigen")
}

fn scroll_zu_id() -> Id {
    Id::unique("osynth-geraete-scroll-zu")
}

pub fn eigen_zeigen_anfordern(ctx: &egui::Context, kanal: KanalId, plugin_id: String) {
    ctx.data_mut(|d| d.insert_temp(eigen_zeigen_id(), EigenZeigenAuftrag { kanal, plugin_id }));
    ctx.request_repaint();
}

pub fn eigen_zeigen_abholen(ctx: &egui::Context) -> Option<EigenZeigenAuftrag> {
    ctx.data_mut(|d| {
        let v = d.get_temp::<EigenZeigenAuftrag>(eigen_zeigen_id());
        d.remove::<EigenZeigenAuftrag>(eigen_zeigen_id());
        v
    })
}

pub fn scroll_zu_setzen(ctx: &egui::Context, plugin_id: &str) {
    ctx.data_mut(|d| d.insert_temp(scroll_zu_id(), plugin_id.to_string()));
    ctx.request_repaint();
}

/// Plugin aus der Suche in eine Kette einsetzen. `an` = Position; `None` setzt Instrumente
/// an den Anfang und Effekte ans Ende. Gibt die Instanz-ID zurück.
pub fn plugin_einfuegen(kanal: &mut Kanal, info: &PluginInfo, an: Option<usize>) -> String {
    let p = kanal.plugin_hinzufuegen(info.format, &info.pfad, &info.plugin_id, &info.name);
    p.hersteller = info.hersteller.clone();
    p.instrument = info.instrument;
    // eigene Geräte (Gruppe „OSYNTH“) bekommen ihre Werkseinstellungen
    crate::eigen::einrichten(p);
    let id = p.id.clone();
    let neu = kanal.geraete.pop().expect("gerade angelegt");
    let ziel = match an {
        Some(i) => i.min(kanal.geraete.len()),
        None if info.instrument => 0,
        None => kanal.geraete.len(),
    };
    kanal.geraete.insert(ziel, neu);
    id
}

/// Wie [`plugin_einfuegen`], bringt bei eigenen Geräten zusätzlich den Geräte-Reiter nach vorn
/// und scrollt zum neuen Gerät (OSY-118: kein schwebendes Fenster beim Einfügen).
pub fn plugin_einfuegen_fuer(ctx: &egui::Context, k: &KanalId, kanal: &mut Kanal, info: &PluginInfo, an: Option<usize>) -> String {
    let id = plugin_einfuegen(kanal, info, an);
    if info.format == PluginFormat::Eigen {
        eigen_zeigen_anfordern(ctx, k.clone(), id.clone());
    }
    id
}

/// Gerät in der Kette verschieben: von `von` vor die Lücke `vor` (0…len).
pub fn verschieben(geraete: &mut Vec<Plugin>, von: usize, vor: usize) {
    if von >= geraete.len() || vor > geraete.len() || vor == von || vor == von + 1 {
        return;
    }
    let g = geraete.remove(von);
    let ziel = if vor > von { vor - 1 } else { vor };
    geraete.insert(ziel, g);
}

pub fn plugin_zustand<'a>(status: &'a Status, plugin_id: &str) -> Option<&'a PluginZustand> {
    status.plugins.iter().find(|(id, _)| id == plugin_id).map(|(_, z)| z)
}

/// Farbe des Zustandspunkts; `None` = läuft (kein Punkt).
pub fn zustand_farbe(z: Option<&PluginZustand>) -> Option<Color32> {
    match z {
        None | Some(PluginZustand::Laeuft) => None,
        Some(PluginZustand::Laedt) => Some(theme::t_3()),
        Some(PluginZustand::Neustart) => Some(theme::amber()),
        Some(PluginZustand::Fehler(_)) => Some(theme::red()),
    }
}

/// Kurzer Klartext zum Zustand.
pub fn zustand_text(z: &PluginZustand) -> String {
    match z {
        PluginZustand::Laedt => "Lädt …".into(),
        PluginZustand::Laeuft => "Läuft".into(),
        PluginZustand::Neustart => "Abgestürzt, startet neu. Die Spur spielt ohne das Plugin weiter.".into(),
        PluginZustand::Fehler(t) => format!("Fehler: {t}. Rechtsklick: Neu starten"),
    }
}

/// Plugin nach wiederholten Abstürzen (Zustand `Fehler`) neu starten (Stevens Entscheidung 18).
pub fn neu_starten(engine: &Engine, plugin_id: &str) {
    engine.befehl(Befehl::PluginNeuStarten { plugin_id: plugin_id.to_string() });
}

/// Plugin-Fenster öffnen (Skalierung des Monitors, auf dem OSYNTH gerade ist).
pub fn fenster_oeffnen(engine: &Engine, ctx: &egui::Context, plugin_id: &str) {
    engine.befehl(Befehl::PluginFensterOeffnen { plugin_id: plugin_id.to_string(), skalierung: ctx.pixels_per_point() as f64 });
}

/// Fenster eines Geräts öffnen: bei eigenen Geräten das große Fenster von OSYNTH
/// (`eigen::oeffnen`), sonst das Fenster des Plugins.
pub fn fenster_oeffnen_von(engine: &Engine, ctx: &egui::Context, pl: &Plugin) {
    if pl.eigen.is_some() {
        crate::eigen::oeffnen(ctx, &pl.id);
    } else {
        fenster_oeffnen(engine, ctx, &pl.id);
    }
}

/// Klick auf einen belegten Insert im Mixer oder Inspektor: Eigene Geräte ohne eigenes
/// Detailfenster (Werkzeug, Clipper, Transient-Shaper, Überdreht) holen den Geräte-Reiter nach
/// vorn; alle anderen öffnen ihr Fenster.
pub fn insert_oeffnen(engine: &Engine, ctx: &egui::Context, k: &KanalId, pl: &Plugin) {
    if pl.eigen.is_some() && !pl.eigen_art().is_some_and(crate::eigen::hat_detailfenster) {
        eigen_zeigen_anfordern(ctx, k.clone(), pl.id.clone());
    } else {
        fenster_oeffnen_von(engine, ctx, pl);
    }
}

/// Hat dieses Gerät ein eigenes Fenster (fremdes Plugin oder eigenes Gerät mit Detailfenster)?
pub fn hat_fenster(pl: &Plugin) -> bool {
    pl.eigen.is_none() || pl.eigen_art().is_some_and(crate::eigen::hat_detailfenster)
}

fn format_text(f: PluginFormat) -> &'static str {
    match f {
        PluginFormat::Clap => "CLAP",
        PluginFormat::Vst3 => "VST3",
        PluginFormat::Eigen => "OSYNTH",
    }
}

/// Passt ein Plugin zur Suche? (Name oder Hersteller, Groß/klein egal, alle Wörter)
pub fn passt(info: &PluginInfo, suche: &str) -> bool {
    let heu = format!("{} {}", info.name, info.hersteller).to_lowercase();
    suche.to_lowercase().split_whitespace().all(|w| heu.contains(w))
}

#[derive(Clone, Default)]
struct SuchZustand {
    text: String,
    fokus_gesetzt: bool,
}

/// Plugin-Suchmenü an `anker` (öffnet bei Klick). Gibt das gewählte Plugin zurück.
/// `mit_instrumenten` = false blendet Instrumente aus (Busse, Master).
pub fn plugin_auswahl(anker: &egui::Response, mit_instrumenten: bool) -> Option<PluginInfo> {
    const HOCH: [egui::RectAlign; 4] = [egui::RectAlign::RIGHT_END, egui::RectAlign::LEFT_END, egui::RectAlign::TOP_START, egui::RectAlign::BOTTOM_START];
    let mut popup = egui::Popup::menu(anker)
        .frame(malen::menue_rahmen())
        .gap(theme::abstand::XS)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(304.0);
    if anker.rect.height() > 60.0 {
        popup = popup.align(HOCH[0]).align_alternatives(&HOCH[1..]);
    }
    plugin_auswahl_in_popup(anker, anker.id.with("plugin-suche"), popup, mit_instrumenten)
}

/// Öffnet das Ersetzen-Suchmenü an `anker_id` ab dem nächsten Bild (damit der Klick im
/// Kontextmenü das neue Popup nicht im selben Bild wieder schließt).
pub fn plugin_ersetzen_oeffnen(ctx: &egui::Context, anker_id: Id) {
    let bild = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| d.insert_temp(anker_id.with("ersetzen-start"), bild));
    ctx.request_repaint();
}

/// Plugin-Suchmenü für „Ersetzen …“ (OSY-120): öffnet nur nach [`plugin_ersetzen_oeffnen`],
/// nicht bei normalem Klick auf den Insert.
pub fn plugin_ersetzen_auswahl(anker: &egui::Response, mit_instrumenten: bool) -> Option<PluginInfo> {
    let popup_id = anker.id.with("ersetzen-popup");
    let start_id = anker.id.with("ersetzen-start");
    let jetzt = anker.ctx.cumulative_frame_nr();
    if let Some(bild) = anker.ctx.data(|d| d.get_temp::<u64>(start_id)) {
        if jetzt > bild {
            anker.ctx.data_mut(|d| d.remove_temp::<u64>(start_id));
            egui::Popup::open_id(&anker.ctx, popup_id);
        } else {
            anker.ctx.request_repaint();
        }
    }
    let popup = egui::Popup::from_response(anker)
        .id(popup_id)
        .kind(egui::PopupKind::Menu)
        .open_memory(None)
        .frame(malen::menue_rahmen())
        .gap(theme::abstand::XS)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(304.0);
    plugin_auswahl_in_popup(anker, anker.id.with("ersetzen-suche"), popup, mit_instrumenten)
}

fn plugin_auswahl_in_popup(anker: &egui::Response, sid: Id, popup: egui::Popup<'_>, mit_instrumenten: bool) -> Option<PluginInfo> {
    let mut wahl = None;
    let listen_h = (anker.ctx.content_rect().height() - 180.0).clamp(160.0, 420.0);
    let offen = popup
        .show(|ui| {
            let mut z: SuchZustand = ui.data(|d| d.get_temp(sid)).unwrap_or_default();
            let (sr, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_M), Sense::hover());
            let te = malen::eingabefeld(ui, sr, sid.with("feld"), &mut z.text, "Plugin suchen", theme::schrift(theme::FS_TEXT), true);
            if !z.fokus_gesetzt {
                te.request_focus();
                z.fokus_gesetzt = true;
            }
            let enter = te.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.add_space(theme::abstand::S);
            // eigene Geräte stehen immer oben (Gruppe „OSYNTH“), auch während der Suche auf der Platte
            let eigene: Vec<PluginInfo> = crate::eigen::plugin_infos().into_iter().filter(|p| (mit_instrumenten || !p.instrument) && passt(p, &z.text)).collect();
            let liste = plugin_liste(ui.ctx());
            let treffer: Vec<&PluginInfo> =
                liste.as_deref().map(|l| l.iter().filter(|p| (mit_instrumenten || !p.instrument) && passt(p, &z.text)).collect()).unwrap_or_default();
            if enter {
                wahl = eigene.first().cloned().or_else(|| treffer.first().map(|p| (*p).clone()));
            }
            egui::ScrollArea::vertical().max_height(listen_h).min_scrolled_height(listen_h).show(ui, |ui| {
                malen::menue_buendig(ui);
                if !eigene.is_empty() {
                    malen::menue_titel(ui, osynth_modell::EIGEN_HERSTELLER);
                    for p in &eigene {
                        if crate::eigen::menue_zeile(ui, &p.name).clicked() {
                            wahl = Some(p.clone());
                        }
                    }
                }
                match &liste {
                    None => {
                        ui.add_space(theme::abstand::XS);
                        ui.horizontal(|ui| {
                            ui.add_space(theme::abstand::M);
                            ui.spinner();
                            ui.label(egui::RichText::new("Suche Plugins …").font(theme::schrift(theme::FS_TEXT)).color(theme::t_2()));
                        });
                    }
                    Some(l) => {
                        if l.is_empty() {
                            ui.add_space(theme::abstand::XS);
                            ui.horizontal(|ui| {
                                ui.add_space(theme::abstand::M);
                                ui.label(egui::RichText::new("Keine Plugins gefunden").font(theme::schrift(theme::FS_TEXT)).color(theme::t_3()));
                            });
                        } else if treffer.is_empty() && eigene.is_empty() {
                            ui.add_space(theme::abstand::XS);
                            ui.horizontal(|ui| {
                                ui.add_space(theme::abstand::M);
                                ui.label(egui::RichText::new("Kein Treffer").font(theme::schrift(theme::FS_TEXT)).color(theme::t_3()));
                            });
                        }
                        let mut vorher_inhalt = !eigene.is_empty();
                        for (titel, instr) in [("Instrumente", true), ("Effekte", false)] {
                            let gruppe: Vec<&&PluginInfo> = treffer.iter().filter(|p| p.instrument == instr).collect();
                            if gruppe.is_empty() {
                                continue;
                            }
                            if vorher_inhalt {
                                malen::menue_trenner(ui);
                            }
                            vorher_inhalt = true;
                            malen::menue_titel(ui, titel);
                            let mut nach_hersteller: BTreeMap<&str, Vec<&PluginInfo>> = BTreeMap::new();
                            for p in gruppe {
                                let h = if p.hersteller.is_empty() { "Unbekannt" } else { p.hersteller.as_str() };
                                nach_hersteller.entry(h).or_default().push(p);
                            }
                            for (h, ps) in nach_hersteller {
                                let (hr, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_XS), Sense::hover());
                                ui.painter().text(pos2(hr.left() + theme::abstand::M, hr.center().y), Align2::LEFT_CENTER, h, theme::schrift_medium(theme::FS_NEBEN), theme::t_3());
                                for p in ps {
                                    let rechts = if p.yabridge { format!("{} · Wine", format_text(p.format)) } else { format_text(p.format).to_string() };
                                    if malen::menue_eintrag(ui, &p.name, &rechts, true).clicked() {
                                        wahl = Some(p.clone());
                                    }
                                }
                            }
                        }
                    }
                }
            });
            if wahl.is_some() {
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(sid, z));
        });
    if offen.is_none() || wahl.is_some() {
        // beim nächsten Öffnen leer und mit Fokus beginnen
        anker.ctx.data_mut(|d| d.remove::<SuchZustand>(sid));
    }
    wahl
}

// ---------------------------------------------------------------------------
// Kopfzeile
// ---------------------------------------------------------------------------

/// Text für die Kopfzeile im Reiter Geräte (F: „**Bass** · 4 Geräte · CPU 6,0 %“):
/// (Name fett, Rest). CPU je Gerät liefert die Engine noch nicht, daher ohne.
pub fn kopf_info(projekt: &Projekt, auswahl: &Auswahl) -> Option<(String, String)> {
    let k = KanalId::aus_auswahl(auswahl)?;
    let name = match &k {
        KanalId::Spur(id) => projekt.spur(id)?.name.clone(),
        KanalId::KitZeile { spur, klang } => {
            let sp = projekt.spur(spur)?;
            let kl = projekt.kit_klang(spur, klang)?;
            format!("{} · {}", sp.name, kl.name)
        }
        KanalId::NebenAusgang { spur, ausgang } => {
            let sp = projekt.spur(spur)?;
            let na = projekt.neben_ausgang(spur, ausgang)?;
            format!("{} · {}", sp.name, na.name)
        }
        KanalId::Bus(id) => projekt.bus(id)?.name.clone(),
        KanalId::Master => "Master".into(),
    };
    let n = mixer::kanal(projekt, &k)?.geraete.len();
    Some((name, format!("{n} {}", if n == 1 { "Gerät" } else { "Geräte" })))
}

/// Wie [`kopf_info`], dazu die Rechenzeit der Kette aus `Status.plugin_cpu`
/// (F: „**Bass** · 4 Geräte · CPU 6,0 %“).
pub fn kopf_info_mit_cpu(projekt: &Projekt, auswahl: &Auswahl, status: &Status) -> Option<(String, String)> {
    let (name, rest) = kopf_info(projekt, auswahl)?;
    let k = KanalId::aus_auswahl(auswahl)?;
    let summe: f32 = mixer::kanal(projekt, &k)?.geraete.iter().filter_map(|p| plugin_cpu(status, &p.id)).sum();
    let bekannt = mixer::kanal(projekt, &k)?.geraete.iter().any(|p| plugin_cpu(status, &p.id).is_some());
    Some((name, if bekannt { format!("{rest} · CPU {}", cpu_text(summe)) } else { rest }))
}

/// Rechenzeit eines Plugins in Prozent der Blockdauer, falls die Engine sie meldet.
pub fn plugin_cpu(status: &Status, plugin_id: &str) -> Option<f32> {
    status.plugin_cpu.iter().find(|(id, _)| id == plugin_id).map(|(_, c)| *c)
}

/// „4,1 %“
pub fn cpu_text(prozent: f32) -> String {
    format!("{} %", theme::zahl(prozent as f64, 1))
}

// ---------------------------------------------------------------------------
// Parameter, wie das Plugin sie meldet (Anzeigetext, Standardwert)
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct ParamCache(HashMap<String, (Arc<Vec<ParamInfo>>, f64, bool)>);

fn param_cache_id() -> Id {
    Id::unique("osynth-c2-param-cache")
}

/// Parameter eines Plugins aus `Engine::plugin_parameter`, zwischengespeichert: neu gefragt
/// alle 0,5 s, nach einer Änderung am Makro schon nach 0,1 s (damit der Text nachzieht).
fn param_infos(ctx: &egui::Context, engine: &Engine, plugin_id: &str) -> Arc<Vec<ParamInfo>> {
    let jetzt = ctx.input(|i| i.time);
    let alt = ctx.data(|d| d.get_temp::<ParamCache>(param_cache_id()).and_then(|c| c.0.get(plugin_id).cloned()));
    if let Some((v, zeit, dringend)) = &alt {
        let alter = jetzt - zeit;
        if alter < if *dringend { 0.1 } else { 0.5 } {
            // Nur wenn nach einer Makro-Bewegung der Anzeigetext nachziehen muss, kurz wecken;
            // im Leerlauf kein dauerhaftes 8-Hz-Polling auslösen.
            if *dringend {
                ctx.request_repaint_after(std::time::Duration::from_millis(120));
            }
            return v.clone();
        }
    }
    let neu = Arc::new(engine.plugin_parameter(plugin_id));
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<ParamCache>(param_cache_id()).0.insert(plugin_id.to_string(), (neu.clone(), jetzt, false));
    });
    neu
}

fn param_dringend(ctx: &egui::Context, plugin_id: &str) {
    ctx.data_mut(|d| {
        if let Some(e) = d.get_temp_mut_or_default::<ParamCache>(param_cache_id()).0.get_mut(plugin_id) {
            e.2 = true;
        }
    });
}

/// Anzeigetext eines Makrowerts: Text des Plugins („1,8 kHz“), sonst Prozent.
pub fn makro_text(info: Option<&ParamInfo>, wert: f64) -> String {
    match info {
        Some(i) if !i.text.trim().is_empty() => theme_minus(i.text.trim()),
        _ => format!("{} %", (wert * 100.0).round() as i32),
    }
}

/// Bindestrich vor Ziffern durch echtes Minuszeichen ersetzen („-2.0 dB“ bleibt sonst roh).
fn theme_minus(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let zeichen: Vec<char> = t.chars().collect();
    for (i, c) in zeichen.iter().enumerate() {
        let vor_ziffer = zeichen.get(i + 1).is_some_and(|n| n.is_ascii_digit());
        let anfang = i == 0 || zeichen[i - 1].is_whitespace() || zeichen[i - 1] == '(';
        if *c == '-' && vor_ziffer && anfang { out.push('−') } else { out.push(*c) }
    }
    out
}

// ---------------------------------------------------------------------------
// Sidechain (OSY-1)
// ---------------------------------------------------------------------------

/// Was Plugins ohne Neben-Eingang zeigen. Version F zeigt das Feld nicht; nach Logic hat ein
/// Plugin ohne Sidechain-Eingang auch kein Sidechain-Menü. Leicht änderbare Stelle (Frage an
/// Steven im Bericht): `Gesperrt` zeigt das Feld ausgegraut mit „Kein Sidechain-Eingang“.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OhneNebenEingang {
    Ausblenden,
    Gesperrt,
}

pub const OHNE_NEBEN_EINGANG: OhneNebenEingang = OhneNebenEingang::Ausblenden;

#[derive(Clone, Default)]
struct ScQuellenCache {
    frame: u64,
    hash: u64,
    werte: HashMap<String, Arc<Vec<SidechainWahl>>>,
}

fn sc_cache_id() -> Id {
    Id::unique("osynth-sc-quellen-cache")
}

/// FNV-1a-Hash über alle Routing-Felder, von denen `osynth_engine::sidechain_quellen` abhängt.
fn sidechain_routing_hash(p: &Projekt) -> u64 {
    use std::hash::{Hash, Hasher};
    struct Fnv(u64);
    impl Hasher for Fnv {
        fn finish(&self) -> u64 {
            self.0
        }
        fn write(&mut self, bytes: &[u8]) {
            for &b in bytes {
                self.0 ^= b as u64;
                self.0 = self.0.wrapping_mul(0x0000_0100_0000_01B3);
            }
        }
    }
    fn kanal_h(h: &mut Fnv, k: &Kanal) {
        match &k.ausgang {
            osynth_modell::Ausgang::Master => 0u8.hash(h),
            osynth_modell::Ausgang::Bus(id) => {
                1u8.hash(h);
                id.hash(h);
            }
        }
        k.sends.len().hash(h);
        for sd in &k.sends {
            sd.ziel.hash(h);
        }
        k.geraete.len().hash(h);
        for g in &k.geraete {
            g.id.hash(h);
            g.instrument.hash(h);
            g.sidechain.len().hash(h);
            for q in &g.sidechain {
                q.kanal.hash(h);
            }
        }
    }
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    p.spuren.len().hash(&mut h);
    for s in &p.spuren {
        s.id.hash(&mut h);
        s.name.hash(&mut h);
        s.eltern_id.hash(&mut h);
        s.ordner.as_ref().map(|o| o.art as u8).hash(&mut h);
        s.eingefroren.as_ref().map(|e| e.mit_effekten).hash(&mut h);
        kanal_h(&mut h, &s.kanal);
        if let Some(kit) = &s.drumkit {
            kit.klaenge.len().hash(&mut h);
            for kl in &kit.klaenge {
                kl.id.hash(&mut h);
                kl.name.hash(&mut h);
                kanal_h(&mut h, &kl.kanal);
            }
        }
        s.neben_ausgaenge.len().hash(&mut h);
        for na in &s.neben_ausgaenge {
            na.id.hash(&mut h);
            na.name.hash(&mut h);
            kanal_h(&mut h, &na.kanal);
        }
    }
    p.busse.len().hash(&mut h);
    for b in &p.busse {
        b.id.hash(&mut h);
        b.name.hash(&mut h);
        kanal_h(&mut h, &b.kanal);
    }
    kanal_h(&mut h, &p.master);
    h.finish()
}

/// Gepufferte `osynth_engine::sidechain_quellen`: berechnet den Graph-DFS nur neu, wenn sich das
/// Projekt-Routing tatsächlich geändert hat (sonst O(1)-`Arc::clone` je Gerät/Fenster).
pub(crate) fn sidechain_quellen_gepuffert(ctx: &egui::Context, projekt: &Projekt, plugin_id: &str) -> Arc<Vec<SidechainWahl>> {
    let frame = ctx.cumulative_frame_nr();
    let id = sc_cache_id();
    let hash = ctx.data_mut(|d| {
        let c = d.get_temp_mut_or_default::<ScQuellenCache>(id);
        if c.frame != frame {
            let neu = sidechain_routing_hash(projekt);
            if neu != c.hash {
                c.werte.clear();
                c.hash = neu;
            }
            c.frame = frame;
        }
        c.hash
    });
    if let Some(v) = ctx.data(|d| d.get_temp::<ScQuellenCache>(id).and_then(|c| (c.hash == hash).then(|| c.werte.get(plugin_id).cloned()).flatten())) {
        return v;
    }
    let neu = Arc::new(osynth_engine::sidechain_quellen(projekt, plugin_id));
    ctx.data_mut(|d| {
        let c = d.get_temp_mut_or_default::<ScQuellenCache>(id);
        if c.hash == hash {
            if c.werte.len() > 256 {
                c.werte.clear();
            }
            c.werte.insert(plugin_id.to_string(), neu.clone());
        }
    });
    neu
}

/// Sidechain-Quellen eines Plugins (siehe `sidechain_feld`).
pub fn neben_eingaenge<'a>(status: &'a Status, plugin_id: &str) -> Option<&'a [u32]> {
    status.neben_eingaenge.iter().find(|(id, _)| id == plugin_id).map(|(_, v)| v.as_slice())
}

/// Zeigt das Gerät das Feld „Sidechain“, und ist es bedienbar? (sichtbar, bedienbar)
/// Ein Plugin mit eingetragenen Quellen zeigt es immer (auch beim Laden oder nach einem
/// Ladefehler), damit man die Quellen sieht und entfernen kann.
pub fn sidechain_feld(pl: &Plugin, status: &Status) -> (bool, bool) {
    // eigene Geräte mit Sidechain-Eingang (Kanal-EQ, Kompressor, Multiband, Limiter) haben ihn
    // immer; beim Limiter löst die Sidechain aus, wenn sein Schalter „Sidechain löst aus“ an ist
    if let Some(e) = &pl.eigen {
        let hat_sc = matches!(
            e,
            osynth_modell::EigenGeraet::KanalEq(_)
                | osynth_modell::EigenGeraet::Kompressor(_)
                | osynth_modell::EigenGeraet::Multiband(_)
                | osynth_modell::EigenGeraet::Limiter(_)
                | osynth_modell::EigenGeraet::Reverb(_)
                | osynth_modell::EigenGeraet::Delay(_)
                | osynth_modell::EigenGeraet::Opto2a(_)
        );
        return (hat_sc, hat_sc);
    }
    let hat = neben_eingaenge(status, &pl.id).map(|v| !v.is_empty());
    match (hat, OHNE_NEBEN_EINGANG) {
        (Some(true), _) => (true, true),
        _ if !pl.sidechain.is_empty() => (true, true),
        (Some(false), OhneNebenEingang::Gesperrt) => (true, false),
        _ => (false, false),
    }
}

/// Kurzform des Abgriffs für das Menü.
pub fn abgriff_kurz(a: Abgriff) -> &'static str {
    match a {
        Abgriff::VorEffekten => "vor Effekten",
        Abgriff::VorFader => "vor Fader",
        Abgriff::NachFader => "nach Fader",
    }
}

/// Text im Feld: „Keine“, „Kick“, „Kick + 2“ (Namen aus der Quellenliste; Unbekanntes als „?“).
pub fn sidechain_text(pl: &Plugin, wahl: &[SidechainWahl]) -> String {
    let name = |q: &SidechainQuelle| wahl.iter().find(|w| w.kanal == q.kanal).map(|w| w.name.clone()).unwrap_or_else(|| "?".into());
    match pl.sidechain.as_slice() {
        [] => "Keine".into(),
        [q] => name(q),
        [q, rest @ ..] => format!("{} + {}", name(q), rest.len()),
    }
}

/// Quelle an- oder ausschalten. Neue Quellen greifen vor dem Fader ab (wie „Post FX“ in Ableton).
pub fn sidechain_umschalten(pl: &mut Plugin, kanal: &str) {
    match pl.sidechain.iter().position(|q| q.kanal == kanal) {
        Some(i) => {
            pl.sidechain.remove(i);
        }
        None => pl.sidechain.push(SidechainQuelle { kanal: kanal.to_string(), abgriff: Abgriff::default() }),
    }
}

/// Die Zeile „Sidechain  Kick ⌄“ (Aussehen wie die Preset-Zeile in F) mit ihrem Menü.
pub(crate) fn sidechain_zeile(ui: &mut Ui, r: Rect, id: Id, pl: &mut Plugin, wahl: &[SidechainWahl], bedienbar: bool) {
    let resp = ui.interact(r, id, if bedienbar { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, bedienbar, "Sidechain"));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    let z = theme::Zustand::von(&resp).an(offen).aus(!bedienbar);
    let bg = if bedienbar && !z.gedrueckt && (z.hover || offen) {
        theme::mischen(theme::well(), theme::WEISS, 0.05)
    } else {
        theme::well()
    };
    p.rect_filled(r, theme::ecke_m(), bg);
    if bedienbar && (offen || z.hover) {
        malen::rahmen(p, r, theme::RADIUS_M, if offen { theme::akzent() } else { theme::hair() });
    }
    p.text(r.left_center() + vec2(theme::abstand::M, 0.0), Align2::LEFT_CENTER, "Sidechain", theme::schrift(theme::FS_TEXT), theme::t_3());
    let (text, farbe) = if !bedienbar {
        ("Kein Sidechain-Eingang".to_string(), theme::t_aus())
    } else if pl.sidechain.is_empty() {
        ("Keine".to_string(), theme::t_3())
    } else {
        (sidechain_text(pl, wahl), theme::t())
    };
    let pfeil = Rect::from_center_size(pos2(r.right() - theme::abstand::L, r.center().y), vec2(theme::ICON_M, theme::ICON_M));
    widgets::text_gekuerzt(p, Rect::from_x_y_ranges(r.left() + 74.0..=pfeil.left() - theme::abstand::XS, r.y_range()), Align2::LEFT_CENTER, &text, theme::schrift(theme::FS_TEXT), farbe);
    if bedienbar {
        widgets::icon(p, pfeil, widgets::Icon::Pfeil, if z.hover || offen { theme::t_hi() } else { theme::t_2() });
    }
    if !bedienbar {
        return;
    }
    egui::Popup::menu(&resp)
        .frame(malen::menue_rahmen())
        .gap(theme::abstand::XS)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(r.width().max(260.0))
        .show(|ui| {
            sidechain_menue(ui, pl, wahl);
        });
}

/// Inhalt des Sidechain-Menüs: Spuren und Busse; Klick schaltet eine Quelle an/aus,
/// rechts der Abgriff der gewählten Quellen.
pub(crate) fn sidechain_menue(ui: &mut Ui, pl: &mut Plugin, wahl: &[SidechainWahl]) {
    malen::menue_buendig(ui);
    malen::menue_titel(ui, "Sidechain");
    for (titel, bus) in [("Spuren", false), ("Busse", true)] {
        let gruppe: Vec<&SidechainWahl> = wahl.iter().filter(|w| w.bus == bus).collect();
        if gruppe.is_empty() {
            continue;
        }
        let (tr, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_XS), Sense::hover());
        ui.painter().text(pos2(tr.left() + theme::abstand::M, tr.center().y), Align2::LEFT_CENTER, titel, theme::schrift_medium(theme::FS_NEBEN), theme::t_3());
        for w in gruppe {
            let idx = pl.sidechain.iter().position(|q| q.kanal == w.kanal);
            let an = idx.is_some();
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = theme::abstand::XS;
                let name_b = (ui.available_width() - if an { 98.0 } else { 0.0 }).max(80.0);
                // eigene Zeile: Haken links in fester Spalte, Name linksbündig (wie Logics Menüs)
                let frei = w.gesperrt.is_none();
                let (zr, r) = ui.allocate_exact_size(vec2(name_b, theme::H_M), if frei { Sense::click() } else { Sense::hover() });
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, frei, an, &w.name));
                let z = theme::Zustand::von(&r).aus(!frei);
                if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, z) {
                    ui.painter().rect_filled(zr, theme::ecke_m(), bg);
                }
                if an {
                    let c = pos2(zr.left() + 10.0, zr.center().y);
                    ui.painter().add(egui::Shape::line(vec![c + vec2(-3.5, 0.0), c + vec2(-1.0, 2.5), c + vec2(4.0, -3.0)], egui::Stroke::new(1.6, theme::akzent())));
                }
                let farbe = if !frei { theme::t_aus() } else if an || z.hover || z.gedrueckt { theme::t_hi() } else { theme::t() };
                widgets::text_gekuerzt(ui.painter(), Rect::from_x_y_ranges(zr.left() + 22.0..=zr.right() - theme::abstand::XS, zr.y_range()), Align2::LEFT_CENTER, &w.name, theme::schrift(theme::FS_BASIS), farbe);
                let r = match &w.gesperrt {
                    Some(g) => r.on_hover_text(g),
                    None => r,
                };
                if r.clicked() {
                    sidechain_umschalten(pl, &w.kanal);
                }
                if let Some(i) = idx.filter(|_| pl.sidechain.iter().any(|q| q.kanal == w.kanal)) {
                    let jetzt = pl.sidechain[i].abgriff;
                    // feste Spalte, rechtsbündig: die Pfeile stehen untereinander
                    ui.allocate_ui_with_layout(vec2(ui.available_width(), theme::H_M), egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button(egui::RichText::new(abgriff_kurz(jetzt)).font(theme::schrift(theme::FS_NEBEN)).color(theme::t_2()), |ui| {
                            malen::menue_buendig(ui);
                            for a in Abgriff::ALLE {
                                let hilfe = match a {
                                    Abgriff::VorEffekten => "Signal vor der Geräte-Kette der Quelle (bei MIDI-Spuren hinter dem Instrument)",
                                    Abgriff::VorFader => "Hinter den Effekten, vor Fader und Stumm (Geisterspur möglich)",
                                    Abgriff::NachFader => "Hinter Fader, Pan und Stumm",
                                };
                                let haken = if jetzt == a { malen::HAKEN } else { "" };
                                if malen::menue_eintrag(ui, a.text(), haken, true).on_hover_text(hilfe).clicked() {
                                    pl.sidechain[i].abgriff = a;
                                    ui.close();
                                }
                            }
                        })
                        .response
                        .on_hover_text(format!("Abgriff: {}", jetzt.text()));
                    });
                }
            });
        }
    }
    if wahl.is_empty() {
        ui.horizontal(|ui| {
            ui.add_space(theme::abstand::M);
            ui.label(egui::RichText::new("Keine Spuren oder Busse").font(theme::schrift(theme::FS_NEBEN)).color(theme::t_3()));
        });
    }
    if !pl.sidechain.is_empty() {
        malen::menue_trenner(ui);
        if malen::menue_eintrag(ui, "Kein Sidechain", "", true).clicked() {
            pl.sidechain.clear();
            ui.close();
        }
    }
}

// ---------------------------------------------------------------------------
// Geräte-Kette
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq)]
struct Ziehen {
    von: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct Lernen {
    plugin: String,
    vorher: Vec<(u32, f64)>,
}

fn lernen_id() -> Id {
    Id::unique("osynth-c2-makro-lernen")
}

pub fn geraete(ui: &mut egui::Ui, projekt: &mut Projekt, status: &Status, engine: &Engine, auswahl: &mut Auswahl) {
    let gesamt = ui.available_rect_before_wrap();
    ui.allocate_rect(gesamt, Sense::hover());
    ui.painter().rect_filled(gesamt, 0.0, theme::rack_well());

    let Some(k) = KanalId::aus_auswahl(auswahl).filter(|k| mixer::kanal(projekt, k).is_some()) else {
        ui.painter().text(gesamt.center(), Align2::CENTER_CENTER, "Keine Spur ausgewählt", theme::schrift(theme::FS_BASIS), theme::t_3());
        return;
    };

    if let KanalId::Spur(id) = &k
        && projekt.spur(id).is_some_and(|s| s.ist_ordner_stapel())
    {
        ui.painter().text(
            gesamt.center(),
            Align2::CENTER_CENTER,
            "Ordner-Stapel hat keinen eigenen Audiokanal (für Effekte in Summen-Stapel umwandeln)",
            theme::schrift(theme::FS_BASIS),
            theme::t_3(),
        );
        return;
    }

    // Kurzinfos und Routing-Daten, bevor der Kanal veränderlich geliehen wird
    let (name, unterzeile, eingang, kit_eltern_name) = match &k {
        KanalId::Spur(id) => {
            let s = projekt.spur(id).expect("geprüft");
            let summen_eltern = projekt.summen_eltern(s).map(|e| e.name.clone());
            if s.ist_summen_stapel() {
                (s.name.clone(), "Summen-Stapel".to_string(), None, None)
            } else {
                let art = match s.art {
                    SpurArt::Midi => "MIDI",
                    SpurArt::Audio => "Audio",
                };
                let mut unter = match crate::spurkopf::instrument_name(s) {
                    Some(i) => format!("{art} · {i}"),
                    None => art.to_string(),
                };
                if let Some(ef) = &s.eingefroren {
                    unter.push_str(if ef.mit_effekten { " · Eingefroren" } else { " · Eingefroren (Inst.)" });
                }
                let g = crate::eingangswahl::geraete(ui.ctx(), engine);
                let ersatz = crate::eingangswahl::ersatz_fuer(s.art, &s.eingang, &g);
                (s.name.clone(), unter, Some(((crate::eingangswahl::text(s.art, &s.eingang, &g), ersatz), s.art, s.eingang.clone(), g)), summen_eltern)
            }
        }
        KanalId::KitZeile { spur, klang } => {
            let sp = projekt.spur(spur).expect("geprüft");
            let kl = projekt.kit_klang(spur, klang).expect("geprüft");
            (kl.name.clone(), format!("Drum-Kit · {}", sp.name), None, Some(sp.name.clone()))
        }
        KanalId::NebenAusgang { spur, ausgang } => {
            let sp = projekt.spur(spur).expect("geprüft");
            let na = projekt.neben_ausgang(spur, ausgang).expect("geprüft");
            (na.name.clone(), format!("Multi-Out · {}", sp.name), None, None)
        }
        KanalId::Bus(id) => (projekt.bus(id).expect("geprüft").name.clone(), "Bus".to_string(), None, None),
        KanalId::Master => ("Master".to_string(), "Ausgang 1–2".to_string(), None, None),
    };
    let busse: Vec<osynth_modell::Bus> = projekt
        .busse
        .iter()
        .map(|b| osynth_modell::Bus {
            id: b.id.clone(),
            name: b.name.clone(),
            farbe: b.farbe,
            kanal: Kanal::default(),
            ist_return: b.ist_return,
            im_arrangement: b.im_arrangement,
        })
        .collect();
    let kanten = mixer::bus_kanten(projekt);
    let mit_instrumenten = match &k {
        KanalId::Spur(id) => !projekt.spur(id).is_some_and(|s| s.ist_ordner()),
        _ => false,
    };
    let eingang_wahl = eingang.as_ref().map(|(_, art, e, g)| (*art, e.clone(), g.clone()));
    let eingang = eingang.map(|(t, ..)| t);
    let mut neuer_eingang: Option<osynth_modell::Eingang> = None;
    // Sidechain-Quellen je Gerät (gepuffert über Routing-Hash, bevor der Kanal veränderlich geliehen wird)
    let sc_wahl: HashMap<String, Arc<Vec<SidechainWahl>>> = mixer::kanal(projekt, &k)
        .map(|kn| {
            kn.geraete
                .iter()
                .map(|g| (g.id.clone(), sidechain_quellen_gepuffert(ui.ctx(), projekt, &g.id)))
                .collect()
        })
        .unwrap_or_default();
    let spur_eingefroren = match &k {
        KanalId::Spur(id) => projekt.spur(id).and_then(|s| s.eingefroren.as_ref().map(|e| e.mit_effekten)),
        _ => None,
    };
    let kanal = mixer::kanal_mut(projekt, &k).expect("geprüft");

    let innen = gesamt.shrink(8.0);
    let kette_b: f32 = 170.0 + 6.0 + kanal.geraete.iter().map(|p| geraet_breite(p, innen.height(), sidechain_feld(p, status).0) + 6.0).sum::<f32>() + 34.0;
    let mut kette_ui = ui.new_child(egui::UiBuilder::new().max_rect(innen));
    egui::ScrollArea::horizontal().id_salt("osynth-geraete-kette").auto_shrink([false, false]).show(&mut kette_ui, |ui| {
        let (inhalt, _) = ui.allocate_exact_size(vec2(kette_b, innen.height()), Sense::hover());
        let mut x = inhalt.left();
        let io = Rect::from_min_size(pos2(x, inhalt.top()), vec2(170.0, inhalt.height()));
        let eingang_resp = kanal_kurz(
            ui,
            io,
            &k,
            kanal,
            &name,
            &unterzeile,
            eingang.as_ref().map(|(t, e)| (t.as_str(), e.as_deref())),
            kit_eltern_name.as_deref(),
            &busse,
            &kanten,
            status,
        );
        // OSY-17: Eingang wählen (Menü in `eingangswahl.rs`)
        if let (Some(resp), Some((art, e, g))) = (&eingang_resp, &eingang_wahl) {
            egui::Popup::menu(resp).frame(crate::malen::menue_rahmen()).gap(4.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
                if let Some(n) = crate::eingangswahl::menue(ui, *art, e, g) {
                    neuer_eingang = Some(n);
                }
            });
        }
        x += 170.0 + 6.0;

        let zid = Id::unique(("geraete-ziehen", k.pegel_id()));
        let ziehen: Option<Ziehen> = ui.data(|d| d.get_temp(zid));
        let mut rects = Vec::with_capacity(kanal.geraete.len());
        let mut aktion: Option<GeraetAktion> = None;
        let scroll_ziel: Option<String> = ui.ctx().data_mut(|d| d.remove_temp(scroll_zu_id()));
        let sicht = ui.clip_rect().expand(32.0);
        for i in 0..kanal.geraete.len() {
            let b = geraet_breite(&kanal.geraete[i], inhalt.height(), sidechain_feld(&kanal.geraete[i], status).0);
            let r = Rect::from_min_size(pos2(x, inhalt.top()), vec2(b, inhalt.height()));
            rects.push(r);
            if scroll_ziel.as_deref() == Some(kanal.geraete[i].id.as_str()) {
                ui.scroll_to_rect(r, Some(egui::Align::Center));
            }
            let wird_gezogen = ziehen.map(|z| z.von) == Some(i);
            if !wird_gezogen && (r.max.x < sicht.min.x || r.min.x > sicht.max.x) {
                x += b + theme::abstand::S;
                continue;
            }
            let wahl: &[SidechainWahl] = sc_wahl.get(&kanal.geraete[i].id).map(|v| v.as_slice()).unwrap_or(&[]);
            let eingefroren = spur_eingefroren.is_some_and(|mit_fx| mit_fx || kanal.geraete[i].instrument);
            if let Some(a) = geraet(ui, r, i, &mut kanal.geraete[i], status, engine, wahl, wird_gezogen, mit_instrumenten, eingefroren)
                && !eingefroren
            {
                aktion = Some(a);
            }
            if eingefroren {
                let p = ui.painter();
                p.rect_filled(r, theme::ecke_l(), theme::EIS_SCHLEIER_KARTE);
                p.rect_filled(Rect::from_min_size(r.min, vec2(r.width(), 2.0)), 0.0, theme::eis());
                malen::abzeichen(p, pos2(r.right() - theme::abstand::M, r.top() + 15.0), Align2::RIGHT_CENTER, "Eingefroren", theme::EIS_MARKE_BG, theme::eis());
            }
            x += b + theme::abstand::S;
        }
        let plus = Rect::from_min_size(pos2(x, inhalt.top()), vec2(34.0, inhalt.height()));
        let plus_resp = ui.interact(plus, Id::unique(("geraete-plus", k.pegel_id())), Sense::click());
        plus_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Gerät hinzufügen"));
        let p = ui.painter();
        let pz = theme::Zustand::von(&plus_resp);
        let plus_bg = if pz.gedrueckt {
            theme::ctl_druck()
        } else if pz.hover {
            theme::ctl_hover()
        } else {
            theme::head()
        };
        p.rect_filled(plus, theme::ecke_m(), plus_bg);
        malen::rahmen(p, plus, theme::RADIUS_M, theme::key_edge());
        widgets::icon(p, Rect::from_center_size(plus.center(), vec2(theme::ICON_L, theme::ICON_L)), widgets::Icon::Plus, if pz.hover || pz.gedrueckt { theme::t_hi() } else { theme::t_2() });
        if let Some(info) = plugin_auswahl(&plus_resp, mit_instrumenten) {
            plugin_einfuegen_fuer(ui.ctx(), &k, kanal, &info, None);
        }

        // Lücke unter dem Mauszeiger (für Ziehen, Alt+Kopieren und Ablegen)
        let luecke = |px: f32| rects.iter().filter(|r| r.center().x < px).count();
        let zeiger = ui.ctx().pointer_latest_pos();
        let kopieren = ui.input(|i| i.modifiers.alt);
        let mut markierung = None;
        let rack = Rect::from_x_y_ranges(inhalt.left() + 176.0..=plus.right(), inhalt.y_range());
        let rack_resp = ui.interact(rack, Id::unique(("geraete-rack", k.pegel_id())), Sense::hover());
        if let Some(z) = ziehen {
            if ui.input(|i| i.key_pressed(egui::Key::Escape)) || z.von >= kanal.geraete.len() {
                ui.data_mut(|d| d.remove::<Ziehen>(zid));
            } else if let Some(pos) = zeiger {
                let ist_inst = kanal.geraete[z.von].instrument;
                let darf_ziel = !(kopieren && ist_inst) && !spur_eingefroren.is_some_and(|mit_fx| mit_fx || ist_inst);
                let min_l = mixer::insert_min_vor(kanal, ist_inst);
                let l = if ist_inst { 0 } else { luecke(pos.x).clamp(min_l, kanal.geraete.len()) };
                let gueltig = darf_ziel && (kopieren || (l != z.von && l != z.von + 1));
                if gueltig {
                    markierung = Some(l);
                    ui.ctx().set_cursor_icon(if kopieren { egui::CursorIcon::Copy } else { egui::CursorIcon::Grabbing });
                } else if !darf_ziel {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
                }
                if ui.input(|i| i.pointer.any_released()) {
                    if gueltig {
                        if kopieren {
                            let pl = &kanal.geraete[z.von];
                            let fremd_laeuft = pl.eigen.is_none()
                                && status.plugins.iter().any(|(pid, st)| pid == &pl.id && *st == PluginZustand::Laeuft);
                            if fremd_laeuft {
                                mixer::insert_kopie_anfordern(
                                    ui.ctx(),
                                    mixer::InsertKopieAuftrag {
                                        quelle: k.clone(),
                                        plugin_id: pl.id.clone(),
                                        ziel: k.clone(),
                                        vor: l,
                                        sichtbar: 0,
                                    },
                                );
                            } else {
                                let mut kopie = pl.clone();
                                kopie.id = osynth_modell::neue_id("plugin");
                                kanal.geraete.insert(l, kopie);
                            }
                        } else {
                            verschieben(&mut kanal.geraete, z.von, l);
                        }
                    }
                    ui.data_mut(|d| d.remove::<Ziehen>(zid));
                }
            }
        } else if let (Some(_), Some(pos)) = (crate::spuren::plugin_hover(&rack_resp), zeiger) {
            markierung = Some(luecke(pos.x));
        }
        if let (Some(info), Some(pos)) = (crate::spuren::plugin_release(&rack_resp), zeiger) {
            plugin_einfuegen_fuer(ui.ctx(), &k, kanal, &info, Some(luecke(pos.x)));
        }
        if let Some(l) = markierung {
            let mx = if l == 0 { rects.first().map(|r| r.left() - 3.0).unwrap_or(plus.left() - 3.0) } else { rects[l - 1].right() + 3.0 };
            ui.painter().rect_filled(Rect::from_center_size(pos2(mx, inhalt.center().y), vec2(2.0, inhalt.height())), theme::ecke_s(), theme::akzent());
        }

        match aktion {
            Some(GeraetAktion::ZiehenStart(i)) => {
                ui.data_mut(|d| d.insert_temp(zid, Ziehen { von: i }));
            }
            Some(GeraetAktion::Entfernen(i)) => {
                if let Some(pl) = kanal.geraete.get(i) {
                    mixer::insert_entfernen_anfordern(ui.ctx(), mixer::InsertEntfernenAuftrag { kanal: k.clone(), plugin_id: pl.id.clone(), ersetzen: None });
                }
            }
            Some(GeraetAktion::Ersetzen(i, info)) => {
                if let Some(pl) = kanal.geraete.get(i) {
                    mixer::insert_entfernen_anfordern(ui.ctx(), mixer::InsertEntfernenAuftrag { kanal: k.clone(), plugin_id: pl.id.clone(), ersetzen: Some(info) });
                }
            }
            None => {}
        }
    });
    if let (Some(n), KanalId::Spur(id)) = (neuer_eingang, &k)
        && let Some(s) = projekt.spur_mut(id)
    {
        s.eingang = n;
    }
    if !mixer::insert_zug_rahmen_aktiv(ui.ctx()) {
        for a in mixer::insert_entfernen_abholen(ui.ctx()) {
            mixer::insert_entfernen_oder_ersetzen(projekt, &a);
        }
    }
}

/// Höhe einer Makro-Reihe (Beschriftung 22, Regler 42, Wert 14, Lücken) plus Abstand
const MAKRO_REIHE: f32 = 22.0 + 6.0 + 42.0 + 6.0 + 14.0 + 10.0;

/// Wie viele Makro-Reihen passen in ein Gerät der Höhe `hoehe`? `sc` = mit Sidechain-Zeile.
fn makro_reihen(p: &Plugin, hoehe: f32, sc: bool) -> usize {
    let koerper = hoehe - 30.0 - 20.0 - if p.instrument { 36.0 } else { 0.0 } - if sc { 36.0 } else { 0.0 };
    (((koerper + 10.0) / MAKRO_REIHE).floor() as usize).max(1)
}

/// Spalten der Makrofelder: 3 wie in F (Hall), 4 wenn die Felder sonst nicht in die Höhe
/// passen (F: Serum 2 mit 8 Makros). Das leere Feld „+ Makro“ zählt mit.
fn makro_spalten(p: &Plugin, hoehe: f32, sc: bool) -> usize {
    if makro_felder(p) > 3 * makro_reihen(p, hoehe, sc) { 4 } else { 3 }
}

/// Breite eines Geräts: 4 Spalten 410, 3 Spalten 294 (wie in F).
fn geraet_breite(p: &Plugin, hoehe: f32, sc: bool) -> f32 {
    if let Some(b) = crate::eigen::kurz_breite(p) {
        return b;
    }
    if makro_spalten(p, hoehe, sc) == 4 { 410.0 } else { 294.0 }
}

/// Anzahl Makrofelder: zugeordnete plus ein leeres, solange Platz ist.
fn makro_felder(p: &Plugin) -> usize {
    (p.makros.len() + 1).min(MAKROS_MAX)
}

#[allow(clippy::too_many_arguments)]
fn kanal_kurz(
    ui: &mut Ui,
    rect: Rect,
    k: &KanalId,
    kanal: &mut Kanal,
    name: &str,
    unterzeile: &str,
    // Text des Eingangsfelds; dazu der Name des fehlenden MIDI-Geräts, wenn die Spur solange
    // auf alle Eingänge hört (af-32)
    eingang: Option<(&str, Option<&str>)>,
    kit_eltern_name: Option<&str>,
    busse: &[osynth_modell::Bus],
    kanten: &std::collections::HashMap<String, Vec<String>>,
    status: &Status,
) -> Option<egui::Response> {
    let id = Id::unique(("kanal-kurz", k.pegel_id()));
    let mut eingang_resp = None;
    let p = ui.painter().clone();
    p.rect_filled(rect, theme::ecke_m(), theme::panel());
    malen::rahmen(&p, rect, theme::RADIUS_M, theme::key_edge());
    let innen = rect.shrink(theme::abstand::L);
    let mut y = innen.top();
    widgets::text_gekuerzt(&p, Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), theme::H_XS)), Align2::LEFT_CENTER, name, theme::schrift_bold(theme::FS_BASIS), theme::t_hi());
    y += theme::H_XS;
    widgets::text_gekuerzt(&p, Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), theme::FS_TITEL)), Align2::LEFT_CENTER, unterzeile, theme::schrift(theme::FS_NEBEN), theme::t_3());
    y += theme::FS_TITEL + theme::abstand::S;
    let zeile = |y: f32| Rect::from_min_size(pos2(innen.left(), y), vec2(innen.width(), theme::H_S));
    let reihe = |r: Rect, links: &str, rechts: &str, z: theme::Zustand| -> f32 {
        let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
        p.rect_filled(r, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
        p.text(r.left_center() + vec2(theme::abstand::M, 0.0), Align2::LEFT_CENTER, links, theme::schrift(theme::FS_NEBEN), theme::t_2());
        widgets::text_gekuerzt(&p, Rect::from_x_y_ranges(r.left() + 58.0..=r.right() - theme::abstand::M, r.y_range()), Align2::RIGHT_CENTER, rechts, theme::schrift(theme::FS_NEBEN), fg)
    };
    if let Some((e, ersatz)) = eingang {
        let r = zeile(y);
        let mut resp = ui.interact(r, id.with("eingang"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::eingangswahl::beschriftung(e, ersatz)));
        let breite = reihe(r, "Eingang", e, theme::Zustand::von(&resp));
        // af-32: gewähltes Keyboard fehlt, die Spur hört solange auf alle MIDI-Eingänge
        if let Some(name) = ersatz {
            crate::eingangswahl::ersatz_punkt(&p, r.right() - theme::abstand::M - breite, r.center().y);
            if !egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)) {
                resp = resp.on_hover_text(crate::eingangswahl::ersatz_tipp(name));
            }
        }
        eingang_resp = Some(resp);
        y += theme::H_S + theme::abstand::S;
    }
    if let Some(eltern) = kit_eltern_name {
        let r = zeile(y);
        let _ = reihe(r, "Ausgang", eltern, theme::Zustand::default());
        y += theme::H_S + theme::abstand::S;
    } else if *k != KanalId::Master {
        let r = zeile(y);
        let resp = ui.interact(r, id.with("ausgang"), Sense::click());
        let ziel = match &kanal.ausgang {
            Ausgang::Master => "Master".to_string(),
            Ausgang::Bus(b) => busse.iter().find(|x| &x.id == b).map(|x| x.name.clone()).unwrap_or_else(|| "?".into()),
        };
        let _ = reihe(r, "Ausgang", &ziel, theme::Zustand::von(&resp));
        egui::Popup::menu(&resp)
            .frame(malen::menue_rahmen())
            .gap(theme::abstand::XS)
            .show(|ui| {
                mixer::ausgang_menue(ui, &mut kanal.ausgang, busse, &|z| mixer::ziel_erlaubt(kanten, k, z));
            });
        y += theme::H_S + theme::abstand::S;
    }

    // Fader mit Pegeln (F: .vf), unten der dB-Wert
    let wert_r = Rect::from_min_size(pos2(innen.left(), innen.bottom() - theme::H_S), vec2(innen.width(), theme::H_S));
    p.rect_filled(wert_r, theme::ecke_m(), theme::well());
    // Automation (OSY-21): bei Read den Kurvenwert zeigen, Bewegungen melden
    let auto_ziel = osynth_modell::AutomationsZiel::Lautstaerke;
    let db_gezeigt = crate::automation::regler::zeigen(ui.ctx(), k.pegel_id(), &auto_ziel, kanal.lautstaerke_db);
    let mut db = db_gezeigt;
    let wert_text_pos = wert_r.center();
    let vf = Rect::from_x_y_ranges(innen.x_range(), (y + theme::abstand::S)..=(wert_r.top() - theme::abstand::L));
    if vf.height() > 30.0 {
        let gesamt_b = 3.0 + 7.0 + 5.0 + 7.0 + 5.0;
        let x0 = (vf.center().x - gesamt_b / 2.0).round();
        let bahn = Rect::from_x_y_ranges(x0..=x0 + 3.0, vf.y_range());
        let mut resp = ui.interact(Rect::from_center_size(bahn.center(), vec2(28.0, vf.height() + 12.0)), id.with("fader"), Sense::click_and_drag());
        widgets::fader_bedienen(ui, &mut resp, vf.height(), &mut db);
        crate::automation::regler::bedient(ui.ctx(), &resp, k.pegel_id(), &auto_ziel, db_gezeigt, db, &mut kanal.lautstaerke_db);
        p.rect_filled(bahn, 0.0, theme::well());
        let pegel = widgets::pegel_lesen(ui.ctx(), status, k.pegel_id());
        widgets::pegel_senkrecht(&p, Rect::from_x_y_ranges(x0 + 10.0..=x0 + 15.0, vf.y_range()), pegel.anteil[0], pegel.halt[0]);
        widgets::pegel_senkrecht(&p, Rect::from_x_y_ranges(x0 + 22.0..=x0 + 27.0, vf.y_range()), pegel.anteil[1], pegel.halt[1]);
        let fy = vf.bottom() - vf.height() * widgets::db_zu_weg(db);
        widgets::fader_kappe(&p, bahn.center().x, fy, &FaderStil::kette(), theme::knob_pointer());
    }
    p.text(wert_text_pos, Align2::CENTER_CENTER, widgets::db_text(db), theme::schrift(theme::FS_NEBEN), theme::t());
    eingang_resp
}

enum GeraetAktion {
    ZiehenStart(usize),
    Entfernen(usize),
    Ersetzen(usize, PluginInfo),
}

/// Einheitliche OSYNTH Rack-Slot-Klammer: Linien-Kennzeichnung, Status und Fuß-Anzeige.
struct RackKlammerInfo {
    /// "A" (Digital A-Linie), "B" (farbiges Analog-Hardware-Modul) oder "EXT" (CLAP/VST3)
    linie: &'static str,
    /// Kurz-Modus im Kopf-Badge (z. B. "VCA", "OPTO", "FET", "CLIP", "TRAN")
    badge_zusatz: &'static str,
    /// Farbiges Analog-Hardware-Modul (randlose Frontplatte zwischen den OSYNTH-Schienen)
    ist_analog: bool,
    /// Linker Text in der Fußzeile
    fuss_links: String,
    /// Optionaler Balken-Anteil 0…1 (Mix/Tiefe) in der Fußzeile
    fuss_anteil: Option<f32>,
    /// Rechter Wert in der Fußzeile
    fuss_rechts: String,
}

fn rack_klammer_info(pl: &Plugin) -> RackKlammerInfo {
    use osynth_modell::{EigenGeraet as Eg, KompTyp};
    if let Some(eigen) = &pl.eigen {
        match eigen {
            Eg::KanalEq(e) => {
                let aktiv = e.baender.iter().filter(|b| b.an).count();
                RackKlammerInfo {
                    linie: "A",
                    badge_zusatz: "",
                    ist_analog: false,
                    fuss_links: if pl.umgangen { "UMGANGEN".into() } else { format!("A-LINIE · {aktiv} BÄNDER") },
                    fuss_anteil: Some(((e.ausgang_db + 18.0) / 36.0).clamp(0.0, 1.0) as f32),
                    fuss_rechts: format!("OUT {}", widgets::db_text(e.ausgang_db)),
                }
            }
            Eg::Kompressor(k) => {
                let modus = match k.typ {
                    KompTyp::Klar => "KLAR",
                    KompTyp::Punch => "PUNCH",
                    KompTyp::Klassik => "KLASSIK",
                    KompTyp::Opto => "OPTO",
                    KompTyp::Gesang => "GESANG",
                    KompTyp::Master => "MASTER",
                    KompTyp::Bus => "BUS",
                    KompTyp::Pumpen => "PUMPEN",
                };
                RackKlammerInfo {
                    linie: "B",
                    badge_zusatz: modus,
                    ist_analog: true,
                    fuss_links: if pl.umgangen { "UMGANGEN".into() } else { format!("ANALOG · {modus}") },
                    fuss_anteil: Some(k.mix.clamp(0.0, 1.0) as f32),
                    fuss_rechts: format!("MIX {:.0}%", k.mix * 100.0),
                }
            }
            Eg::Opto2a(o) => {
                let modus = match o.modus {
                    osynth_modell::Opto2aModus::Komp => "OPTO",
                    osynth_modell::Opto2aModus::Limit => "LIMIT",
                };
                RackKlammerInfo {
                    linie: "B",
                    badge_zusatz: modus,
                    ist_analog: true,
                    fuss_links: if pl.umgangen { "UMGANGEN".into() } else { format!("ANALOG · {modus}") },
                    fuss_anteil: Some(o.mix.clamp(0.0, 1.0) as f32),
                    fuss_rechts: format!("MIX {:.0}%", o.mix * 100.0),
                }
            }
            Eg::PassivEq1a(p) => {
                let stufe = match p.roehre {
                    osynth_modell::PassivRoehreModus::Aus => "PASSIV",
                    osynth_modell::PassivRoehreModus::Warm => "RÖHRE",
                    osynth_modell::PassivRoehreModus::Heiss => "HEISS",
                };
                RackKlammerInfo {
                    linie: "B",
                    badge_zusatz: stufe,
                    ist_analog: true,
                    fuss_links: if pl.umgangen {
                        "UMGANGEN".into()
                    } else if !p.eq_ein {
                        format!("ANALOG · NUR {stufe}")
                    } else {
                        format!("ANALOG · {} HZ · {}", p.low_freq.kurz(), stufe)
                    },
                    fuss_anteil: Some(p.mix.clamp(0.0, 1.0) as f32),
                    fuss_rechts: format!("MIX {:.0}%", p.mix * 100.0),
                }
            }
            Eg::Clipper(c) => {
                let os = osynth_modell::ClipUeberabtastung::NAMEN[c.ueberabtastung as usize];
                RackKlammerInfo {
                    linie: "B",
                    badge_zusatz: "CLIP",
                    ist_analog: true,
                    fuss_links: if pl.umgangen { "UMGANGEN".into() } else { format!("ANALOG · OS {os}") },
                    fuss_anteil: Some(c.weichheit.clamp(0.0, 1.0) as f32),
                    fuss_rechts: format!("DECKE {}", widgets::db_text(c.decke_db)),
                }
            }
            Eg::Transient(t) => RackKlammerInfo {
                linie: "B",
                badge_zusatz: "TRAN",
                ist_analog: true,
                fuss_links: if pl.umgangen { "UMGANGEN".into() } else { "ANALOG · IMPULS".into() },
                fuss_anteil: Some(t.mix.clamp(0.0, 1.0) as f32),
                fuss_rechts: format!("MIX {:.0}%", t.mix * 100.0),
            },
            Eg::Limiter(l) => RackKlammerInfo {
                linie: "A",
                badge_zusatz: "",
                ist_analog: false,
                fuss_links: if pl.umgangen { "UMGANGEN".into() } else { if l.true_peak { "A-LINIE · TRUE PEAK".into() } else { "A-LINIE · PEAK".into() } },
                fuss_anteil: Some((l.verstaerkung_db / 30.0).clamp(0.0, 1.0) as f32),
                fuss_rechts: format!("CEIL {}", widgets::db_text(l.deckel_db)),
            },
            Eg::AufAb(a) => RackKlammerInfo {
                linie: "A",
                badge_zusatz: "",
                ist_analog: false,
                fuss_links: if pl.umgangen { "UMGANGEN".into() } else { "A-LINIE · 3-BAND".into() },
                fuss_anteil: Some(a.tiefe.clamp(0.0, 1.0) as f32),
                fuss_rechts: format!("TIEFE {:.0}%", a.tiefe * 100.0),
            },
            Eg::Werkzeug(w) => RackKlammerInfo {
                linie: "A",
                badge_zusatz: "",
                ist_analog: false,
                fuss_links: if pl.umgangen { "UMGANGEN".into() } else if w.mono { "A-LINIE · MONO".into() } else { "A-LINIE · STEREO".into() },
                fuss_anteil: Some((w.breite / 2.0).clamp(0.0, 1.0) as f32),
                fuss_rechts: format!("BREITE {:.0}%", w.breite * 100.0),
            },
            Eg::Multiband(m) => RackKlammerInfo {
                linie: "A",
                badge_zusatz: "",
                ist_analog: false,
                fuss_links: if pl.umgangen { "UMGANGEN".into() } else { format!("A-LINIE · {} BÄNDER", m.baender.len()) },
                fuss_anteil: Some(m.mix.clamp(0.0, 1.0) as f32),
                fuss_rechts: format!("MIX {:.0}%", m.mix * 100.0),
            },
            Eg::Sampler(_) => RackKlammerInfo {
                linie: "A",
                badge_zusatz: "",
                ist_analog: false,
                fuss_links: if pl.umgangen { "UMGANGEN".into() } else { "A-LINIE · SAMPLER".into() },
                fuss_anteil: None,
                fuss_rechts: "EIGEN".into(),
            },
            Eg::LfoTool(l) => RackKlammerInfo {
                linie: "A",
                badge_zusatz: "",
                ist_analog: false,
                fuss_links: if pl.umgangen {
                    "UMGANGEN".into()
                } else if l.sync {
                    format!("A-LINIE · {}", l.rate_sync.name().to_uppercase())
                } else {
                    format!("A-LINIE · {:.1} HZ", l.rate_hz)
                },
                fuss_anteil: Some(l.tiefe.clamp(0.0, 1.0) as f32),
                fuss_rechts: format!("TIEFE {:.0}%", l.tiefe * 100.0),
            },
            Eg::Reverb(r) => {
                let ist_platte = r.modus == osynth_modell::ReverbModus::Plattenhall;
                RackKlammerInfo {
                    linie: if ist_platte { "B" } else { "A" },
                    badge_zusatz: if ist_platte { "PLATTE" } else { "" },
                    ist_analog: ist_platte,
                    fuss_links: if pl.umgangen {
                        "UMGANGEN".into()
                    } else if ist_platte {
                        format!("ANALOG · PLATTE · {}", r.aera.name().to_uppercase())
                    } else {
                        format!("A-LINIE · {}", r.modus.name().to_uppercase())
                    },
                    fuss_anteil: Some(r.mix.clamp(0.0, 1.0) as f32),
                    fuss_rechts: if r.nur_wet { "NUR WET".into() } else { format!("MIX {:.0}%", r.mix * 100.0) },
                }
            }
            Eg::Delay(d) => RackKlammerInfo {
                linie: "A",
                badge_zusatz: "",
                ist_analog: false,
                fuss_links: if pl.umgangen {
                    "UMGANGEN".into()
                } else {
                    format!("A-LINIE · {}", d.charakter.kurz().to_uppercase())
                },
                fuss_anteil: Some((d.feedback / 1.15).clamp(0.0, 1.0) as f32),
                fuss_rechts: if d.freeze { "FREEZE".into() } else { format!("FB {:.0}%", d.feedback * 100.0) },
            },
            Eg::Chorus(c) => {
                let ist_analog = c.charakter != osynth_modell::ChorusCharakter::Sauber || c.modus == osynth_modell::ChorusModus::JunoBbd;
                RackKlammerInfo {
                    linie: "A",
                    badge_zusatz: if ist_analog { c.charakter.kurz() } else { "" },
                    ist_analog,
                    fuss_links: if pl.umgangen {
                        "UMGANGEN".into()
                    } else {
                        format!("{} · {}", c.modus.kurz().to_uppercase(), c.charakter.kurz().to_uppercase())
                    },
                    fuss_anteil: Some(c.mix.clamp(0.0, 1.0) as f32),
                    fuss_rechts: format!("MIX {:.0}%", c.mix * 100.0),
                }
            }
            Eg::Flanger(f) => {
                let ist_tzf = f.modus == osynth_modell::FlangerModus::ThroughZero;
                let ist_analog = f.modus != osynth_modell::FlangerModus::Klassisch;
                RackKlammerInfo {
                    linie: "A",
                    badge_zusatz: if ist_tzf { "TZF" } else if ist_analog { f.modus.kurz() } else { "" },
                    ist_analog,
                    fuss_links: if pl.umgangen {
                        "UMGANGEN".into()
                    } else if ist_tzf {
                        "THRU-ZERO · PDC 5MS".into()
                    } else {
                        format!("A-LINIE · {}", f.modus.kurz().to_uppercase())
                    },
                    fuss_anteil: Some(f.feedback.abs().clamp(0.0, 1.0) as f32),
                    fuss_rechts: format!("FB {:+.0}%", f.feedback * 100.0),
                }
            }
            Eg::Phaser(ph) => {
                let ist_analog = ph.charakter != osynth_modell::PhaserCharakter::Sauber;
                RackKlammerInfo {
                    linie: "A",
                    badge_zusatz: if ph.modus.ist_barberpole() { "BARBER" } else if ist_analog { ph.charakter.kurz() } else { "" },
                    ist_analog,
                    fuss_links: if pl.umgangen {
                        "UMGANGEN".into()
                    } else {
                        format!("{} · {}", ph.modus.kurz().to_uppercase(), ph.charakter.kurz().to_uppercase())
                    },
                    fuss_anteil: Some(ph.tiefe.clamp(0.0, 1.0) as f32),
                    fuss_rechts: format!("TIEFE {:.0}%", ph.tiefe * 100.0),
                }
            }
            Eg::Analyse(an) => {
                let warn = an.abhoeren.ist_warnung();
                RackKlammerInfo {
                    linie: "A",
                    badge_zusatz: if warn { an.abhoeren.kurz() } else { an.layout.name() },
                    ist_analog: warn,
                    fuss_links: if pl.umgangen {
                        "UMGANGEN".into()
                    } else if warn {
                        format!("ABHÖR-WARNUNG · {}", an.abhoeren.name().to_uppercase())
                    } else {
                        format!("A-LINIE · {} · STEREO", an.layout.name().to_uppercase())
                    },
                    fuss_anteil: None,
                    fuss_rechts: an.rack_breite.name().to_uppercase(),
                }
            }
            Eg::Modular(mo) => RackKlammerInfo {
                linie: "A",
                badge_zusatz: "EURORACK",
                ist_analog: false,
                fuss_links: if pl.umgangen {
                    "UMGANGEN".into()
                } else {
                    format!("A-LINIE · {} STIMMEN", mo.stimmen.name().to_uppercase())
                },
                fuss_anteil: None,
                fuss_rechts: format!("{} MOD · {} KAB", mo.module.len(), mo.kabel.len()),
            },
            Eg::Unbekannt(u) => RackKlammerInfo {
                linie: "NEU",
                badge_zusatz: "UMGEHUNG",
                ist_analog: true,
                fuss_links: "UNBEKANNT · DATEN ERHALTEN".into(),
                fuss_anteil: None,
                fuss_rechts: u.art.to_uppercase(),
            },
        }
    } else {
        RackKlammerInfo {
            linie: "EXT",
            badge_zusatz: "",
            ist_analog: false,
            fuss_links: if pl.umgangen { "UMGANGEN".into() } else { "ISOLIERT · WORKER".into() },
            fuss_anteil: None,
            fuss_rechts: format_text(pl.format).into(),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn geraet(
    ui: &mut Ui,
    rect: Rect,
    i: usize,
    pl: &mut Plugin,
    status: &Status,
    engine: &Engine,
    sc_wahl: &[SidechainWahl],
    wird_gezogen: bool,
    mit_instrumenten: bool,
    eingefroren: bool,
) -> Option<GeraetAktion> {
    let id = Id::unique(("geraet", pl.id.as_str()));
    let mut aktion = None;
    let p = ui.painter_at(rect);
    let ppp = p.pixels_per_point();
    let lb = theme::linie(ppp);
    let klammer = rack_klammer_info(pl);
    p.rect_filled(rect, theme::ecke_m(), theme::panel());
    let kann_popout = hat_fenster(pl);

    // --- Einheitliche OSYNTH Rack-Kopfzeile (28 px)
    let kopf_h = 28.0;
    let kopf = Rect::from_min_size(rect.min, vec2(rect.width(), kopf_h));
    let kopf_resp = ui.interact(kopf, id.with("kopf"), Sense::click_and_drag());
    let kopf_label = format!("Gerätekopf: {}", pl.name);
    kopf_resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !eingefroren, &kopf_label));
    let kr = theme::RADIUS_M as u8;
    p.rect_filled(kopf, egui::CornerRadius { nw: kr, ne: kr, sw: 0, se: 0 }, theme::rack_rail_bg());
    malen::hlinie(&p, kopf.left(), kopf.right(), kopf.bottom() - lb, theme::hair());
    let mut x = kopf.left() + theme::abstand::S;
    let cy = kopf.center().y;
    let power_r = Rect::from_center_size(pos2(x + theme::H_XS / 2.0, cy), vec2(theme::H_XS, theme::H_XS));
    let fenster_r = Rect::from_center_size(pos2(kopf.right() - theme::abstand::S - theme::H_XS / 2.0, cy), vec2(theme::H_XS, theme::H_XS));
    // OSY-111: 3-stufiger Rack-Breiten-Umschalter (`S | B | XL`) direkt im Rack-Header von OSYNTH Analyse
    let ist_analyse = matches!(pl.eigen, Some(osynth_modell::EigenGeraet::Analyse(_)));
    let breite_w = 72.0f32;
    let breite_rechts = if kann_popout { fenster_r.left() - theme::abstand::XS } else { kopf.right() - theme::abstand::S };
    let breite_r = if ist_analyse && breite_rechts - power_r.right() >= breite_w + 88.0 {
        Some(Rect::from_min_size(pos2(breite_rechts - breite_w, cy - 9.0), vec2(breite_w, 18.0)))
    } else {
        None
    };

    // OSY-120: Ziehschwelle trennt Alt+Klick (Entfernen) und Alt+Ziehen (Kopieren) sauber
    let mods = ui.input(|inp| inp.modifiers);
    if !eingefroren
        && !wird_gezogen
        && kopf_resp.dragged_by(egui::PointerButton::Primary)
        && ui.input(|inp| match (inp.pointer.press_origin(), inp.pointer.interact_pos()) {
            (Some(a), Some(b)) => {
                !power_r.contains(a)
                    && !(kann_popout && fenster_r.contains(a))
                    && !breite_r.is_some_and(|br| br.contains(a))
                    && a.distance(b) >= mixer::ZIEH_SCHWELLE
            }
            _ => false,
        })
    {
        aktion = Some(GeraetAktion::ZiehenStart(i));
    }
    if kopf_resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
    }

    let power = ui.interact(power_r, id.with("power"), Sense::click());
    if power.clicked() && !eingefroren {
        pl.umgangen = !pl.umgangen;
    }
    let pw_z = theme::Zustand::von(&power);
    if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, pw_z) {
        p.rect_filled(power_r, theme::ecke_s(), bg);
    }
    widgets::icon(&p, Rect::from_center_size(power_r.center(), vec2(theme::ICON_S + 1.0, theme::ICON_S + 1.0)), widgets::Icon::Power, if pl.umgangen { theme::rack_rail_sub() } else { theme::akzent() });
    let _ = power.on_hover_text(if pl.umgangen { "Einschalten (Strg+Klick)" } else { "Umgehen (Strg+Klick)" });
    x = power_r.right() + theme::abstand::XS;

    let mut rechts = if kann_popout {
        let fenster = ui.interact(fenster_r, id.with("fenster"), Sense::click());
        let f_label = format!("Fenster öffnen: {}", pl.name);
        fenster.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &f_label));
        let fz = theme::Zustand::von(&fenster);
        let (fbg, ffg) = theme::knopf_farben(theme::Knopf::Still, fz);
        if let Some(bg) = fbg {
            p.rect_filled(fenster_r, theme::ecke_s(), bg);
        }
        let icon_f = if fz.hover || fz.gedrueckt { ffg } else { theme::rack_rail_sub() };
        widgets::icon(&p, Rect::from_center_size(fenster_r.center(), vec2(theme::ICON_M, theme::ICON_M)), widgets::Icon::Fenster, icon_f);
        let tipp = if pl.eigen.is_some() { "Ausführliches Fenster öffnen" } else { "Plugin-Fenster öffnen" };
        if fenster.on_hover_text(tipp).clicked() {
            fenster_oeffnen_von(engine, ui.ctx(), pl);
        }
        fenster_r.left() - theme::abstand::XS
    } else {
        kopf.right() - theme::abstand::S
    };

    // OSY-111: 3-stufiger Rack-Breiten-Umschalter (`S | B | XL`) direkt im Rack-Header
    if let (Some(br), Some(osynth_modell::EigenGeraet::Analyse(an))) = (breite_r, &mut pl.eigen) {
        p.rect_filled(br, theme::ecke_s(), theme::ctl());
        malen::rahmen(&p, br, theme::RADIUS_S, theme::key_edge());
        let stufen = osynth_modell::AnalyseRackBreite::ALLE;
        let seg_b = br.width() / stufen.len() as f32;
        for (idx, stufe) in stufen.into_iter().enumerate() {
            let sr = Rect::from_min_size(pos2(br.left() + idx as f32 * seg_b, br.top()), vec2(seg_b, br.height())).shrink(1.0);
            let aktiv = an.rack_breite == stufe;
            let resp = ui.interact(sr, id.with(("analyse-breite", idx)), Sense::click());
            let label = format!("Rack-Breite: {}", stufe.name());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, aktiv, &label));
            if aktiv {
                p.rect_filled(sr, theme::ecke_s(), theme::akzent());
            } else if resp.hovered() {
                p.rect_filled(sr, theme::ecke_s(), theme::ctl_hover());
            }
            p.text(
                sr.center(),
                Align2::CENTER_CENTER,
                stufe.kurz(),
                if aktiv { theme::schrift_semibold(theme::FS_MIKRO) } else { theme::schrift(theme::FS_MIKRO) },
                if aktiv { theme::akzent_text() } else if resp.hovered() { theme::t_hi() } else { theme::rack_rail_sub() },
            );
            let tipp = format!("Rack-Breite {} ({:.0} px)", stufe.name(), stufe.breite_pt());
            if resp.on_hover_text(tipp).clicked() && !eingefroren {
                an.rack_breite = stufe;
            }
        }
        rechts = br.left() - theme::abstand::XS;
    }

    // Klick-Gesten am Gerätekopf (nicht über Power/Popout/Rack-Breite): Alt+Klick entfernt,
    // Strg+Klick schaltet um, Doppelklick öffnet (falls Detailfenster vorhanden).
    if !wird_gezogen && kopf_resp.clicked() {
        let auf_knopf = kopf_resp.interact_pointer_pos().is_some_and(|q| {
            power_r.contains(q) || (kann_popout && fenster_r.contains(q)) || breite_r.is_some_and(|br| br.contains(q))
        });
        if !auf_knopf {
            if mods.alt && !mods.command && !eingefroren {
                aktion = Some(GeraetAktion::Entfernen(i));
            } else if (mods.command || mods.ctrl) && !mods.alt && !eingefroren {
                pl.umgangen = !pl.umgangen;
            }
        }
    }
    if kann_popout && !wird_gezogen && !mods.alt && !mods.command && kopf_resp.double_clicked() {
        let auf_knopf = kopf_resp
            .interact_pointer_pos()
            .is_some_and(|q| power_r.contains(q) || fenster_r.contains(q) || breite_r.is_some_and(|br| br.contains(q)));
        if !auf_knopf {
            fenster_oeffnen_von(engine, ui.ctx(), pl);
        }
    }

    let zustand = plugin_zustand(status, &pl.id);
    if let Some(c) = plugin_cpu(status, &pl.id) {
        let r = p.text(pos2(rechts, cy), Align2::RIGHT_CENTER, cpu_text(c), theme::schrift(theme::FS_KLEIN), theme::rack_rail_sub());
        rechts = r.left() - theme::abstand::S;
    }
    if let Some(z) = zustand {
        let (t, f) = match z {
            PluginZustand::Laeuft => ("", theme::rack_rail_sub()),
            PluginZustand::Laedt => ("lädt …", theme::rack_rail_sub()),
            PluginZustand::Neustart => ("Neustart", theme::akzent()),
            PluginZustand::Fehler(_) => ("Fehler", theme::red()),
        };
        if !t.is_empty() {
            let r = p.text(pos2(rechts, cy), Align2::RIGHT_CENTER, t, theme::schrift_medium(theme::FS_KLEIN), f);
            rechts = r.left() - theme::abstand::S;
        }
    }
    // Linien-Badge (`A` / `B · VCA` / `EXT`) rechts vor CPU/Popout
    let badge_txt = if klammer.badge_zusatz.is_empty() {
        klammer.linie.to_string()
    } else {
        format!("{} · {}", klammer.linie, klammer.badge_zusatz)
    };
    let badge_font = theme::schrift_semibold(theme::FS_MIKRO);
    let badge_b = (widgets::textbreite(ui, &badge_txt, badge_font.clone()) + 10.0).round();
    if rechts - x >= badge_b + 54.0 {
        let br = Rect::from_min_size(pos2(rechts - badge_b, cy - 8.0), vec2(badge_b, 16.0));
        let (bbg, bfg) = if klammer.ist_analog {
            (theme::akzent().gamma_multiply(0.16), theme::akzent())
        } else {
            (theme::ctl(), theme::rack_rail_sub())
        };
        p.rect_filled(br, theme::ecke_s(), bbg);
        malen::rahmen(&p, br, theme::RADIUS_S, if klammer.ist_analog { theme::akzent() } else { theme::key_edge() });
        p.text(br.center(), Align2::CENTER_CENTER, &badge_txt, badge_font, bfg);
        rechts = br.left() - theme::abstand::S;
    }
    // Slot-Index (`01`) + optional Warn-LED (OSY-111 Abhör-Warnung) + Name
    let idx_txt = format!("{:02}", i + 1);
    let idx_r = p.text(pos2(x, cy), Align2::LEFT_CENTER, &idx_txt, theme::schrift_semibold(theme::FS_KLEIN), theme::rack_rail_sub());
    x = idx_r.max.x + theme::abstand::XS;
    if let Some(osynth_modell::EigenGeraet::Analyse(an)) = &pl.eigen
        && an.abhoeren.ist_warnung()
    {
        let warn_col = if an.abhoeren == osynth_modell::AnalyseAbhoeren::Side { theme::red() } else { theme::amber() };
        let c = pos2(x + 4.0, cy);
        p.circle_filled(c, 5.2, theme::deckend(warn_col, 0.25));
        p.circle_filled(c, 3.0, warn_col);
        x += 12.0;
    }
    let _ = widgets::text_gekuerzt(
        &p,
        Rect::from_x_y_ranges(x..=rechts.max(x + 20.0), kopf.y_range()),
        Align2::LEFT_CENTER,
        &pl.name,
        theme::schrift_semibold(theme::FS_TEXT),
        if pl.umgangen { theme::rack_rail_sub() } else { theme::rack_rail_fg() },
    );
    let mut ersetzen_oeffnen = false;
    kopf_resp.context_menu(|ui| {
        malen::menue_buendig(ui);
        if matches!(zustand, Some(PluginZustand::Fehler(_))) {
            if malen::menue_eintrag(ui, "Neu starten", "", true).clicked() {
                neu_starten(engine, &pl.id);
                ui.close();
            }
            malen::menue_trenner(ui);
        }
        if kann_popout && malen::menue_eintrag(ui, "Fenster öffnen", "", true).clicked() {
            fenster_oeffnen_von(engine, ui.ctx(), pl);
            ui.close();
        }
        if malen::menue_eintrag(ui, "Ersetzen …", "", !eingefroren).clicked() {
            ersetzen_oeffnen = true;
            ui.close();
        }
        if malen::menue_eintrag(ui, "Umgehen", if pl.umgangen { malen::HAKEN } else { "Strg+Klick" }, !eingefroren).clicked() {
            pl.umgangen = !pl.umgangen;
            ui.close();
        }
        if !matches!(&pl.eigen, Some(osynth_modell::EigenGeraet::Unbekannt(_))) {
            malen::menue_trenner(ui);
            ui.menu_button("Preset", |ui| {
                ui.set_min_width(248.0);
                crate::presets::geraet_preset_popup(ui, pl, id.with("kontext-preset"));
            });
        }
        malen::menue_trenner(ui);
        if malen::menue_eintrag(ui, "Entfernen", "Alt+Klick", !eingefroren).clicked() {
            aktion = Some(GeraetAktion::Entfernen(i));
            ui.close();
        }
    });
    if ersetzen_oeffnen {
        plugin_ersetzen_oeffnen(ui.ctx(), kopf_resp.id);
    }
    if let Some(info) = plugin_ersetzen_auswahl(&kopf_resp, mit_instrumenten) {
        aktion = Some(GeraetAktion::Ersetzen(i, info));
    }

    // --- Einheitliche OSYNTH Rack-Fußzeile (22 px, ab 180 px Höhe)
    let fuss_h = if rect.height() >= 180.0 { 22.0 } else { 0.0 };
    let fuss_top = rect.bottom() - fuss_h;
    if fuss_h > 0.0 {
        let fuss = Rect::from_min_max(pos2(rect.left(), fuss_top), rect.max);
        p.rect_filled(fuss, egui::CornerRadius { nw: 0, ne: 0, sw: kr, se: kr }, theme::rack_rail_bg());
        malen::hlinie(&p, fuss.left(), fuss.right(), fuss.top(), theme::hair());
        let fy = fuss.center().y;
        let links_r = p.text(
            pos2(fuss.left() + theme::abstand::S, fy),
            Align2::LEFT_CENTER,
            &klammer.fuss_links,
            theme::schrift_semibold(theme::FS_MIKRO),
            if pl.umgangen { theme::akzent() } else { theme::rack_rail_sub() },
        );
        let rechts_r = p.text(
            pos2(fuss.right() - theme::abstand::S, fy),
            Align2::RIGHT_CENTER,
            &klammer.fuss_rechts,
            theme::schrift_medium(theme::FS_MIKRO),
            theme::rack_rail_fg(),
        );
        if let Some(anteil) = klammer.fuss_anteil {
            let frei_l = links_r.max.x + theme::abstand::M;
            let frei_r = rechts_r.min.x - theme::abstand::M;
            if frei_r - frei_l >= 24.0 {
                let mb = (frei_r - frei_l).min(42.0);
                let mx = (frei_l + frei_r - mb) * 0.5;
                let bar = Rect::from_min_size(pos2(mx, fy - 2.0), vec2(mb, 4.0));
                p.rect_filled(bar, theme::ecke_s(), theme::oled());
                let fw = (mb * anteil.clamp(0.0, 1.0)).max(2.0);
                p.rect_filled(
                    Rect::from_min_size(bar.min, vec2(fw, bar.height())),
                    theme::ecke_s(),
                    if pl.umgangen { theme::rack_rail_sub() } else { theme::akzent() },
                );
            }
        }
    }

    // --- Körper (Analog-Module randlos in der Klammer, Digital-Module mit sauberem Abstand)
    let koerper = if pl.eigen.is_some() && klammer.ist_analog {
        Rect::from_x_y_ranges(rect.left() + lb..=rect.right() - lb, kopf.bottom()..=fuss_top)
    } else {
        Rect::from_x_y_ranges(rect.left() + 8.0..=rect.right() - 8.0, kopf.bottom() + 6.0..=fuss_top - 6.0)
    };
    let mut y = koerper.top();
    // Sidechain oben im Gerät (Logic: Menü im Kopf des Plugins)
    let (sc_sichtbar, sc_bedienbar) = sidechain_feld(pl, status);
    if sc_sichtbar {
        if klammer.ist_analog {
            let sc_band = Rect::from_min_size(pos2(koerper.left(), y), vec2(koerper.width(), theme::H_M + 8.0));
            p.rect_filled(sc_band, 0.0, theme::rack_rail_bg());
            malen::hlinie(&p, sc_band.left(), sc_band.right(), sc_band.bottom() - lb, theme::hair());
            let r = Rect::from_min_size(pos2(koerper.left() + 6.0, y + 4.0), vec2(koerper.width() - 12.0, theme::H_M));
            sidechain_zeile(ui, r, id.with("sidechain"), pl, sc_wahl, sc_bedienbar);
            y = sc_band.bottom();
        } else {
            let r = Rect::from_min_size(pos2(koerper.left(), y), vec2(koerper.width(), theme::H_M));
            sidechain_zeile(ui, r, id.with("sidechain"), pl, sc_wahl, sc_bedienbar);
            y = r.bottom() + 6.0;
        }
    }
    match zustand {
        Some(z @ (PluginZustand::Neustart | PluginZustand::Fehler(_))) => {
            let r = Rect::from_min_size(pos2(koerper.left(), y), vec2(koerper.width(), theme::H_M));
            p.rect_filled(r, theme::ecke_m(), theme::well());
            let farbe = if matches!(z, PluginZustand::Neustart) { theme::akzent() } else { theme::red() };
            widgets::icon(&p, Rect::from_center_size(pos2(r.left() + theme::abstand::XL, r.center().y), vec2(theme::ICON_M, theme::ICON_M)), widgets::Icon::Warnung, farbe);
            let text = match z {
                PluginZustand::Neustart => "Abgestürzt, startet neu. Spur spielt ohne.".to_string(),
                PluginZustand::Fehler(t) => t.clone(),
                _ => String::new(),
            };
            let mut text_r = r.right() - theme::abstand::M;
            if matches!(z, PluginZustand::Fehler(_)) {
                // „Neu starten“ rechts in der Zeile (Entscheidung 18)
                let t = "Neu starten";
                let tb = widgets::textbreite(ui, t, theme::schrift_medium(theme::FS_TEXT));
                let knopf = Rect::from_x_y_ranges((r.right() - theme::abstand::XXS - tb - 20.0)..=(r.right() - theme::abstand::XXS), (r.top() + theme::abstand::XXS)..=(r.bottom() - theme::abstand::XXS));
                let k = ui.interact(knopf, id.with("neu-starten"), Sense::click()).on_hover_text("Plugin mit dem letzten Zustand neu starten");
                let (kbg, kfg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&k));
                p.rect_filled(knopf, theme::ecke_m(), kbg.unwrap_or(theme::ctl()));
                p.text(knopf.center(), Align2::CENTER_CENTER, t, theme::schrift_medium(theme::FS_TEXT), kfg);
                if k.clicked() {
                    neu_starten(engine, &pl.id);
                }
                text_r = knopf.left() - theme::abstand::M;
            }
            widgets::text_gekuerzt(&p, Rect::from_x_y_ranges(r.left() + 30.0..=text_r, r.y_range()), Align2::LEFT_CENTER, &text, theme::schrift(theme::FS_TEXT), theme::t());
            y += theme::H_M + 10.0;
        }
        _ if pl.instrument => {
            // Preset-Zeile (F, OSY-41): interaktive Preset-Wahl & Sichern
            let r = Rect::from_min_size(pos2(koerper.left(), y), vec2(koerper.width(), theme::H_M));
            crate::presets::geraet_preset_zeile(ui, r, id.with("preset"), pl);
            y += theme::H_M + 10.0;
        }
        _ => {}
    }

    // --- eigene Geräte: Kurzfassung statt der Makroregler (EQ-Kurve, Pegelminderung)
    if pl.eigen.is_some() {
        crate::eigen::kurz(ui, Rect::from_min_max(pos2(koerper.left(), y), koerper.max), pl, engine);
        if let Some(osynth_modell::EigenGeraet::Sampler(s)) = &pl.eigen {
            crate::eigen::sampler::kurz_ablage_pruefen(ui, rect, &pl.id, s.sample.is_some());
        }
        malen::rahmen(&p, rect, theme::RADIUS_M, theme::key_edge());
        if wird_gezogen {
            p.rect_filled(rect, theme::ecke_m(), theme::ZIEH_SCHLEIER);
        }
        return aktion;
    }

    // --- Makros
    let felder = makro_felder(pl);
    let spalten = makro_spalten(pl, rect.height(), sc_sichtbar);
    let abstand_x = if spalten > 1 { (koerper.width() - spalten as f32 * 84.0) / (spalten - 1) as f32 } else { 0.0 };
    let lernen: Option<Lernen> = ui.data(|d| d.get_temp(lernen_id()));
    let lernt_hier = lernen.as_ref().is_some_and(|l| l.plugin == pl.id);
    if lernt_hier {
        // erster geänderter Parameter wird zugeordnet
        let vorher = lernen.as_ref().map(|l| l.vorher.clone()).unwrap_or_default();
        if let Some(neu) = pl.parameter.iter().find(|q| vorher.iter().any(|(id, w)| *id == q.id && (*w - q.wert).abs() > 1e-6)) {
            if pl.makros.len() < MAKROS_MAX && !pl.makros.iter().any(|m| m.param_id == neu.id) {
                pl.makros.push(Makro { name: neu.name.clone(), param_id: neu.id });
            }
            ui.data_mut(|d| d.remove::<Lernen>(lernen_id()));
        }
    }
    let infos = if pl.makros.is_empty() { Arc::new(Vec::new()) } else { param_infos(ui.ctx(), engine, &pl.id) };
    let mut entfernen: Option<usize> = None;
    for f in 0..felder {
        let sx = koerper.left() + (f % spalten) as f32 * (84.0 + abstand_x);
        let sy = y + (f / spalten) as f32 * MAKRO_REIHE;
        if sy + 90.0 > rect.bottom() {
            break;
        }
        let farbe = theme::MAKROFARBEN[f % theme::MAKROFARBEN.len()];
        let label = Rect::from_min_size(pos2(sx, sy), vec2(84.0, theme::H_S));
        let knopf_m = pos2(sx + 42.0, sy + theme::H_S + theme::abstand::S + 21.0);
        let wert_pos = pos2(sx + 42.0, sy + theme::H_S + theme::abstand::S + 42.0 + theme::abstand::S + 7.0);
        let mid = id.with(("makro", f));
        if f < pl.makros.len() {
            let pid = pl.makros[f].param_id;
            let label_resp = ui.interact(label, mid.with("label"), Sense::click());
            let bg = if pl.umgangen { widgets::schattieren(farbe, -0.45) } else { farbe };
            p.rect_filled(label, theme::ecke_m(), bg);
            let name_id = mid.with("name");
            let mut name = pl.makros[f].name.clone();
            if widgets::umbenennen_feld(ui, label, name_id, &mut name, theme::schrift_semibold(theme::FS_NEBEN)) {
            } else {
                widgets::text_gekuerzt(&p, label.shrink2(vec2(theme::abstand::XS, 0.0)), Align2::CENTER_CENTER, &name, theme::schrift_semibold(theme::FS_NEBEN), theme::MAKRO_TEXT);
            }
            pl.makros[f].name = name;
            if label_resp.double_clicked() {
                widgets::umbenennen_starten(ui.ctx(), name_id, &pl.makros[f].name);
            }
            label_resp.context_menu(|ui| {
                malen::menue_buendig(ui);
                if malen::menue_eintrag(ui, "Umbenennen", "", true).clicked() {
                    widgets::umbenennen_starten(ui.ctx(), name_id, &pl.makros[f].name);
                    ui.close();
                }
                if malen::menue_eintrag(ui, "Zuordnung lösen", "", true).clicked() {
                    entfernen = Some(f);
                    ui.close();
                }
            });
            let info = infos.iter().find(|q| q.id == pid);
            let modell = pl.parameter.iter().position(|q| q.id == pid);
            let bekannt = modell.is_some() || info.is_some();
            let mut v = modell.map(|i| pl.parameter[i].wert).or(info.map(|q| q.wert)).unwrap_or(0.0);
            let mut stil = ReglerStil::makro(farbe);
            stil.gedimmt = pl.umgangen || !bekannt;
            let flaeche = Rect::from_center_size(knopf_m, vec2(84.0, 48.0));
            // Doppelklick/Strg-Klick: Standardwert des Plugins (unbekannt: keine Änderung)
            let standard = info.map(|q| q.standard).unwrap_or(v);
            // Automation (OSY-21): bei Read den Kurvenwert zeigen, Bewegungen melden
            let gezeigt = crate::automation::regler::zeigen_parameter(ui.ctx(), &pl.id, pid, v);
            v = gezeigt;
            let resp = widgets::regler(ui, flaeche, knopf_m, mid, &mut v, standard, &stil);
            crate::automation::regler::parameter_bedient(ui.ctx(), &resp, &pl.id, pid, gezeigt, v);
            let geaendert = resp.changed();
            if geaendert {
                match modell {
                    Some(i) => pl.parameter[i].wert = v,
                    None => pl.parameter.push(osynth_modell::Parameter { id: pid, name: info.map(|q| q.name.clone()).unwrap_or_else(|| pl.makros[f].name.clone()), wert: v }),
                }
                engine.befehl(Befehl::PluginParameter { plugin_id: pl.id.clone(), param_id: pid, wert: v });
                param_dringend(ui.ctx(), &pl.id);
            }
            // Text des Plugins nur, solange er zum Wert passt (beim Ziehen: Prozent)
            let passt = info.is_some_and(|q| (q.wert - v).abs() < 1e-3);
            let text = if !bekannt { "—".into() } else { makro_text(if passt && !geaendert && !resp.dragged() { info } else { None }, v) };
            p.text(wert_pos, Align2::CENTER_CENTER, text, theme::schrift(theme::FS_NEBEN), theme::t_2());
        } else {
            // leeres Feld: zuordnen
            let resp = ui.interact(label.union(Rect::from_center_size(knopf_m, vec2(84.0, 48.0))), mid, Sense::click());
            let lz = theme::Zustand::von(&resp).an(lernt_hier);
            let bg = if lernt_hier {
                theme::farbe_im_zustand(theme::akzent(), lz)
            } else if lz.gedrueckt {
                theme::ctl_druck()
            } else if lz.hover {
                theme::ctl_hover()
            } else {
                theme::well()
            };
            p.rect_filled(label, theme::ecke_m(), bg);
            let (t, tf) = if lernt_hier { ("Regler bewegen …", theme::akzent_text()) } else { ("+ Makro", if lz.hover { theme::t() } else { theme::t_3() }) };
            p.text(label.center(), Align2::CENTER_CENTER, t, theme::schrift_semibold(theme::FS_NEBEN), tf);
            let mut stil = ReglerStil::makro(farbe);
            stil.gedimmt = true;
            widgets::regler_zeichnen(&p, knopf_m, 0.0, &stil);
            if lernt_hier && resp.clicked() {
                ui.data_mut(|d| d.remove::<Lernen>(lernen_id()));
            } else if let Some(wahl) = makro_zuordnen(&resp, pl, ui.ctx(), engine) {
                match wahl {
                    Zuordnung::Parameter(param_id, name) => pl.makros.push(Makro { name, param_id }),
                    Zuordnung::Lernen => {
                        let vorher = pl.parameter.iter().map(|q| (q.id, q.wert)).collect();
                        ui.data_mut(|d| d.insert_temp(lernen_id(), Lernen { plugin: pl.id.clone(), vorher }));
                    }
                }
            }
        }
    }
    if let Some(f) = entfernen {
        pl.makros.remove(f);
    }
    malen::rahmen(&p, rect, theme::RADIUS_M, theme::key_edge());
    if wird_gezogen {
        p.rect_filled(rect, theme::ecke_m(), theme::ZIEH_SCHLEIER);
    }
    aktion
}

struct ParamZeile<'a> {
    id: u32,
    name: &'a str,
}

enum Zuordnung {
    Parameter(u32, String),
    Lernen,
}

/// Menü zum Zuordnen eines Makros: „Lernen“ oder Parameter aus der Liste (mit Suche).
fn makro_zuordnen(anker: &egui::Response, pl: &Plugin, ctx: &egui::Context, engine: &Engine) -> Option<Zuordnung> {
    let mut wahl = None;
    let sid = anker.id.with("param-suche");
    let offen = egui::Popup::menu(anker)
        .frame(malen::menue_rahmen())
        .gap(theme::abstand::XS)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(288.0)
        .show(|ui| {
            malen::menue_buendig(ui);
            if malen::menue_eintrag(ui, "Lernen: im Plugin-Fenster einen Regler bewegen", "", true).clicked() {
                wahl = Some(Zuordnung::Lernen);
            }
            malen::menue_trenner(ui);
            let mut such: String = ui.data(|d| d.get_temp(sid)).unwrap_or_default();
            let (sr, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_M), Sense::hover());
            malen::eingabefeld(ui, sr, sid.with("feld"), &mut such, "Parameter suchen", theme::schrift(theme::FS_TEXT), true);
            ui.add_space(theme::abstand::XS);
            // Liste vom Plugin (mit allen Parametern), sonst der Stand im Modell
            let infos = param_infos(ctx, engine, &pl.id);
            let liste: Vec<(u32, &str)> = if infos.is_empty() {
                pl.parameter.iter().map(|q| (q.id, q.name.as_str())).collect()
            } else {
                infos.iter().map(|q| (q.id, q.name.as_str())).collect()
            };
            if liste.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(theme::abstand::M);
                    ui.label(egui::RichText::new("Das Plugin hat noch keine Parameter gemeldet.").font(theme::schrift(theme::FS_NEBEN)).color(theme::t_3()));
                });
            }
            let s = such.to_lowercase();
            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                malen::menue_buendig(ui);
                for q in liste.iter().map(|(id, name)| ParamZeile { id: *id, name }).filter(|q| s.is_empty() || q.name.to_lowercase().contains(&s)).take(400) {
                    let belegt = pl.makros.iter().any(|m| m.param_id == q.id);
                    if malen::menue_eintrag(ui, q.name, if belegt { malen::HAKEN } else { "" }, !belegt).clicked() {
                        wahl = Some(Zuordnung::Parameter(q.id, q.name.to_string()));
                    }
                }
            });
            if wahl.is_some() {
                ui.close();
            }
            ui.data_mut(|d| d.insert_temp(sid, such));
        });
    if offen.is_none() {
        anker.ctx.data_mut(|d| d.remove::<String>(sid));
    }
    wahl
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(name: &str, instrument: bool) -> PluginInfo {
        PluginInfo {
            name: name.into(),
            hersteller: "Xfer Records".into(),
            format: PluginFormat::Vst3,
            pfad: format!("~/.vst3/{name}.vst3"),
            plugin_id: "abc".into(),
            instrument,
            yabridge: false,
        }
    }

    #[test]
    fn einfuegen_und_verschieben() {
        let mut k = Kanal::default();
        plugin_einfuegen(&mut k, &info("EQ", false), None);
        plugin_einfuegen(&mut k, &info("Hall", false), None);
        plugin_einfuegen(&mut k, &info("Serum 2", true), None);
        let namen = |k: &Kanal| k.geraete.iter().map(|p| p.name.clone()).collect::<Vec<_>>();
        assert_eq!(namen(&k), ["Serum 2", "EQ", "Hall"]);
        assert!(k.geraete[0].instrument);
        assert_eq!(k.geraete[0].hersteller, "Xfer Records");
        plugin_einfuegen(&mut k, &info("Delay", false), Some(1));
        assert_eq!(namen(&k), ["Serum 2", "Delay", "EQ", "Hall"]);
        verschieben(&mut k.geraete, 1, 4);
        assert_eq!(namen(&k), ["Serum 2", "EQ", "Hall", "Delay"]);
        verschieben(&mut k.geraete, 3, 0);
        assert_eq!(namen(&k), ["Delay", "Serum 2", "EQ", "Hall"]);
        // Lücke direkt vor oder hinter sich selbst: keine Änderung
        verschieben(&mut k.geraete, 1, 1);
        verschieben(&mut k.geraete, 1, 2);
        assert_eq!(namen(&k), ["Delay", "Serum 2", "EQ", "Hall"]);
    }

    #[test]
    fn makrotexte() {
        let info = |text: &str| ParamInfo { id: 1, name: "Filter".into(), wert: 0.55, standard: 0.5, text: text.into(), stufen: 0, automatisierbar: true };
        assert_eq!(makro_text(Some(&info("1,8 kHz")), 0.55), "1,8 kHz");
        assert_eq!(makro_text(Some(&info("-2.0 dB")), 0.55), "−2.0 dB");
        assert_eq!(makro_text(Some(&info("Mix-1")), 0.55), "Mix-1");
        assert_eq!(makro_text(Some(&info("  ")), 0.55), "55 %");
        assert_eq!(makro_text(None, 0.624), "62 %");
        assert_eq!(cpu_text(4.08), "4,1 %");
    }

    #[test]
    fn suche() {
        let i = info("Serum 2", true);
        assert!(passt(&i, ""));
        assert!(passt(&i, "serum"));
        assert!(passt(&i, "xfer ser"));
        assert!(!passt(&i, "vital"));
    }

    #[test]
    fn felder_und_breite() {
        let mut k = Kanal::default();
        plugin_einfuegen(&mut k, &info("X", true), None);
        let p = &mut k.geraete[0];
        // Kettenhöhe wie in F (2 Reihen) und Mixerhöhe (3 Reihen)
        let (kette, hoch) = (326.0, 460.0);
        assert_eq!(makro_reihen(p, kette, false), 2);
        assert_eq!(makro_felder(p), 1);
        assert_eq!(geraet_breite(p, kette, false), 294.0);
        for n in 0..8 {
            p.makros.push(Makro { name: format!("M{n}"), param_id: n });
        }
        assert_eq!(makro_felder(p), 8);
        assert_eq!(geraet_breite(p, kette, false), 410.0);
        p.makros.truncate(5);
        // 5 Makros + leeres Feld: 3 Spalten wie in F
        assert_eq!(geraet_breite(p, kette, false), 294.0);
        // 6 Makros + leeres Feld passen nur bei genug Höhe in 3 Spalten
        p.makros.push(Makro { name: "M5".into(), param_id: 5 });
        p.instrument = false;
        assert_eq!(geraet_breite(p, kette, false), 410.0);
        assert_eq!(geraet_breite(p, hoch, false), 294.0);
        // Sidechain-Zeile kostet eine Reihe Höhe
        assert_eq!(makro_reihen(p, hoch, false), 4);
        assert_eq!(makro_reihen(p, hoch, true), 3);
    }

    #[test]
    fn sidechain_feld_und_text() {
        let mut k = Kanal::default();
        plugin_einfuegen(&mut k, &info("Comp", false), None);
        let pl = &mut k.geraete[0];
        let mut st = Status::default();
        // unbekannt (lädt) und ohne Quellen: kein Feld
        assert_eq!(sidechain_feld(pl, &st), (false, false));
        st.neben_eingaenge.push((pl.id.clone(), vec![]));
        assert_eq!(sidechain_feld(pl, &st).0, OHNE_NEBEN_EINGANG == OhneNebenEingang::Gesperrt);
        st.neben_eingaenge[0].1 = vec![2];
        assert_eq!(sidechain_feld(pl, &st), (true, true));
        let w = |id: &str, name: &str| SidechainWahl { kanal: id.into(), name: name.into(), bus: false, gesperrt: None };
        let wahl = [w("a", "Kick"), w("b", "Snare"), w("c", "Hats")];
        assert_eq!(sidechain_text(pl, &wahl), "Keine");
        sidechain_umschalten(pl, "a");
        assert_eq!(sidechain_text(pl, &wahl), "Kick");
        assert_eq!(pl.sidechain[0].abgriff, Abgriff::VorFader);
        sidechain_umschalten(pl, "b");
        sidechain_umschalten(pl, "c");
        assert_eq!(sidechain_text(pl, &wahl), "Kick + 2");
        sidechain_umschalten(pl, "a");
        assert_eq!(sidechain_text(pl, &wahl), "Snare + 1");
        // mit Quellen bleibt das Feld sichtbar, auch wenn das Plugin (noch) nicht geladen ist
        let st = Status::default();
        assert_eq!(sidechain_feld(pl, &st), (true, true));
        // eigene Geräte mit Sidechain-Eingang haben das Feld immer: auch der Limiter (seine
        // Sidechain löst aus, OSY-60), das Kanal-Werkzeug nicht
        let mut k = Kanal::default();
        for (art, hat) in [(osynth_modell::EigenArt::Limiter, true), (osynth_modell::EigenArt::Multiband, true), (osynth_modell::EigenArt::Werkzeug, false)] {
            let pl = k.eigenes_geraet_hinzufuegen(art);
            assert_eq!(sidechain_feld(pl, &st), (hat, hat), "{art:?}");
        }
    }
}
