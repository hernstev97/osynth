//! Leiste links nach Version F (Arrange; Steps, Drummer, Noten als „bald“; Samples,
//! Plugins) und die Listen, die „Samples“ und „Plugins“ öffnen.
//!
//! Die Listen folgen Stevens Entscheidung vom 30.11. (Variante „B Baum“, Ableton,
//! Entwurf `design/arbeitsfluss/bibliothek.html`): Suche oben, darunter die Abschnitte
//! „Projekt“ (Samples des offenen Projekts) und „Bibliothek“ (Ordner unter
//! `~/Musik/OSYNTH/Bibliothek`, siehe [`crate::bibliothek`]). Ordner klappen an Ort und Stelle
//! auf, alle Ordner bleiben als Ziel zum Hineinziehen sichtbar; das Ziel ist beim Ziehen
//! bernsteinfarben umrandet und sagt, was passiert („kopieren“, „verschieben“). „+ Ordner“
//! oben rechts, Rechtsklick auf einen Ordner: „Neuer Ordner“, „Umbenennen“. Unten die
//! Fußzeile fürs Vorhören (OSY-20): im Projekttempo an/aus und die Lautstärke.
//!
//! Ein Klick auf ein Sample spielt es an, ein zweiter Klick hält es an, ein anderes Sample
//! ersetzt das laufende. Aus den Listen zieht man Samples bzw. Plugins auf Spuren.
use crate::aktion::{Aktion, Ziehgut};
use crate::bibliothek::{self, Bibliothek, Ordner, PluginOrdner};
use crate::malen::{self, Icon};
use crate::sitzung::Sitzung;
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use osynth_engine::{Befehl, Status};
use osynth_modell::{ClipInhalt, SampleVerweis};
use osynth_plugin_host::PluginInfo;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

/// Breite der ausklappbaren Liste.
pub const LISTE_B: f32 = 280.0;
/// Zeilenhöhe der Listen (Entwurf: 29).
pub const ZEILE_H: f32 = 29.0;
/// Einrückung je Ebene.
const EINZUG: f32 = 28.0;
/// Fußzeile fürs Vorhören.
const FUSS_H: f32 = 40.0;
/// So oft wird die Bibliothek neu gelesen, solange die Liste offen ist (Änderungen in Dolphin).
const NEU_LESEN: Duration = Duration::from_millis(1500);
/// Vorhör-Lautstärke: Bereich und Standard (Entwurf: −12 dB).
pub const VORHOER_DB_MIN: f64 = -48.0;
pub const VORHOER_DB_MAX: f64 = 0.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Liste {
    Samples,
    Plugins,
    /// Muster des Projekts (OSY-26, `steps_leiste.rs`)
    Steps,
    /// Stile des Drummers (OSY-27, `drummer_leiste.rs`)
    Drummer,
}

/// Ein Ordner als Ziel zum Hineinziehen.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Ziel {
    /// Sample-Ordner der Bibliothek (relativ zu `Samples/`)
    Samples(PathBuf),
    /// Plugin-Ordner (Name)
    Plugins(String),
}

/// Herkunft eines Samples in der Liste.
#[derive(Clone, Debug)]
enum Quelle {
    Bibliothek(PathBuf),
    Projekt(SampleVerweis),
}

enum ZArt {
    Abschnitt(&'static str),
    Ordner { schluessel: String, ziel: Option<Ziel>, offen: bool, name: String, anzahl: usize, vorgefertigt: bool },
    Datei { pfad: PathBuf, quelle: Quelle, name: String },
    Plugin { info: Option<PluginInfo>, id: String, ordner: Option<String> },
    Hinweis(String),
}

struct ZSpec {
    tiefe: u8,
    art: ZArt,
}

/// Was in der Liste passiert ist (nach dem Zeichnen ausgeführt).
enum Tat {
    Umschalten(String),
    Waehlen(String),
    Vorhoeren(Quelle, PathBuf),
    Ablegen(Ziel, Ziehgut),
    OrdnerNeu(Option<Ziel>),
    Umbenennen(Ziel, String),
    UmbenennenFertig(Ziel, String),
    PluginRaus(String, String),
}

pub struct Leiste {
    pub offen: Option<Liste>,
    suche: String,
    plugins: Option<Vec<PluginInfo>>,
    plugins_rx: Option<Receiver<Vec<PluginInfo>>>,
    bib: Option<Bibliothek>,
    bib_fehler: Option<String>,
    baum: Vec<Ordner>,
    plugin_ordner: Vec<PluginOrdner>,
    gelesen: Option<Instant>,
    /// aufgeklappte Ordner (Schlüssel)
    auf: HashSet<String>,
    gewaehlt: Option<String>,
    /// Länge je Datei (Hintergrund-Thread)
    dauern: HashMap<PathBuf, Option<f64>>,
    dauer_tx: Option<Sender<PathBuf>>,
    dauer_rx: Option<Receiver<(PathBuf, Option<f64>)>>,
    /// Vorhören im Projekttempo (Ableton), Standard aus
    pub vorhoer_tempo: bool,
    /// Vorhör-Lautstärke in dB
    pub vorhoer_db: f64,
    /// Ziele dieses Bilds (für das Ablegen von außen)
    ziele: Vec<(Rect, Ziel)>,
    /// Plugin wird aus diesem Plugin-Ordner gezogen (dann verschieben statt hinzufügen)
    plugin_aus: Option<String>,
    /// Ordner wird umbenannt: Ziel, Text, Fokus anfordern
    umbenennen: Option<(Ziel, String, bool)>,
    /// zuletzt gestartetes Vorhören: Datei und Quelle (für den Tempo-Schalter)
    zuletzt_vorgehoert: Option<(PathBuf, Quelle)>,
    /// Liste „Steps“ (OSY-26)
    pub steps: crate::steps_leiste::StepsListe,
    /// Liste „Drummer“ (OSY-27)
    pub drummer: crate::drummer_leiste::DrummerListe,
}

impl Default for Leiste {
    fn default() -> Self {
        Leiste {
            offen: None,
            suche: String::new(),
            plugins: None,
            plugins_rx: None,
            bib: None,
            bib_fehler: None,
            baum: Vec::new(),
            plugin_ordner: Vec::new(),
            gelesen: None,
            auf: ["alle:instrumente", "alle:effekte"].into_iter().map(String::from).collect(),
            gewaehlt: None,
            dauern: HashMap::new(),
            dauer_tx: None,
            dauer_rx: None,
            vorhoer_tempo: false,
            vorhoer_db: osynth_engine::VORHOER_PEGEL_DB,
            ziele: Vec::new(),
            plugin_aus: None,
            umbenennen: None,
            zuletzt_vorgehoert: None,
            steps: Default::default(),
            drummer: Default::default(),
        }
    }
}

impl Leiste {
    /// Die schmale Leiste (60 breit).
    pub fn zeichnen(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let p = ui.painter().with_clip_rect(rect);
        let mut y = rect.min.y + 4.0;
        let cx = rect.center().x;
        let eintraege: [(Icon, &str, Option<Option<Liste>>, bool); 6] = [
            (Icon::Bars, "Arrange", Some(None), false),
            (Icon::Grid, "Steps", Some(Some(Liste::Steps)), false),
            (Icon::Drum, "Drummer", Some(Some(Liste::Drummer)), false),
            (Icon::Score, "Noten", None, true),
            (Icon::Wave, "Samples", Some(Some(Liste::Samples)), false),
            (Icon::Keys, "Plugins", Some(Some(Liste::Plugins)), false),
        ];
        for (i, (ic, name, ziel, bald)) in eintraege.into_iter().enumerate() {
            if i == 4 {
                malen::hstrich(&p, cx - 12.0, cx + 12.0, y + 2.0, theme::HAIR);
                y += 2.0 + 1.0 + 10.0;
            }
            let r = Rect::from_center_size(pos2(cx, y + 18.0), vec2(40.0, 36.0));
            let resp = ui.interact(r, Id::unique(("leiste", i)), if bald { Sense::hover() } else { Sense::click() });
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !bald, name));
            let an = match ziel {
                Some(None) => true, // Arrange ist die einzige Hauptansicht in M1
                Some(Some(l)) => self.offen == Some(l),
                None => false,
            };
            if an {
                p.rect_filled(r, CornerRadius::same(theme::CTL_RADIUS as u8), theme::CTL);
            } else if resp.hovered() && !bald {
                p.rect_filled(r, CornerRadius::same(theme::CTL_RADIUS as u8), malen::schattieren(theme::APP, 0.04));
            }
            let farbe = if an { theme::T_HI } else if bald { theme::T_3 } else { theme::T_2 };
            malen::icon(&p, ic, r.center(), 18.0, farbe);
            y += 36.0 + 1.0;
            let lb = if an && ziel == Some(None) { theme::T } else { theme::T_3 };
            p.text(pos2(cx, y + 6.0), Align2::CENTER_CENTER, name, theme::schrift(9.5), lb);
            y += 12.0 + 8.0 + 2.0;
            if bald {
                resp.on_hover_text(format!("{name}: kommt in einem späteren Meilenstein"));
            } else if resp.clicked() {
                if let Some(Some(l)) = ziel {
                    self.offen = if self.offen == Some(l) { None } else { Some(l) };
                    self.suche.clear();
                    self.gelesen = None;
                } else {
                    self.offen = None;
                }
            }
        }
    }

    // ------------------------------------------------------------ Bibliothek

    /// Bibliothek öffnen (und beim ersten Mal anlegen). `None` = Standardort
    /// ([`bibliothek::standard_pfad`], überschreibbar mit `OSYNTH_BIBLIOTHEK`).
    pub fn bibliothek_oeffnen(&mut self, pfad: Option<&Path>) {
        let b = match pfad {
            Some(p) => Bibliothek::oeffnen(p),
            None => Bibliothek::standard(),
        };
        match b {
            Ok(b) => {
                self.bib = Some(b);
                self.bib_fehler = None;
            }
            Err(e) => {
                self.bib = None;
                self.bib_fehler = Some(e);
            }
        }
        self.gelesen = None;
    }

    pub fn bibliothek(&self) -> Option<&Bibliothek> {
        self.bib.as_ref()
    }

    /// Sample-Ordner der Bibliothek unter `pos` (Ablegen von außen, z. B. aus Dolphin).
    pub fn ordner_bei(&self, pos: Pos2) -> Option<PathBuf> {
        if self.offen != Some(Liste::Samples) {
            return None;
        }
        self.ziele.iter().find_map(|(r, z)| match z {
            Ziel::Samples(rel) if r.contains(pos) => Some(rel.clone()),
            _ => None,
        })
    }

    /// Dateien von außen in einen Ordner der Bibliothek kopieren. Gibt Meldungen zurück
    /// (`Err` = Fehler).
    pub fn extern_ablegen(&mut self, pfade: &[PathBuf], ordner: &Path) -> Vec<Result<String, String>> {
        let Some(b) = &self.bib else { return vec![Err("Die Bibliothek ist nicht verfügbar".into())] };
        let mut v = Vec::new();
        for p in pfade {
            v.push(kopie_melden(b.kopieren(p, ordner), p, ordner));
        }
        self.auf.insert(format!("s:{}", ordner.display()));
        self.gelesen = None;
        v
    }

    /// Kopie in die Ablage für Dateien von außen, die direkt auf eine Spur gezogen wurden
    /// (Entscheidung 28). Gibt Fehler zurück; Dateien der Bibliothek selbst bleiben, wo sie sind.
    pub fn in_ablage(&mut self, pfade: &[PathBuf]) -> Vec<String> {
        let Some(b) = &self.bib else { return Vec::new() };
        let mut fehler = Vec::new();
        for p in pfade.iter().filter(|p| p.is_file() && bibliothek::ist_audio(p)) {
            if let Err(e) = b.in_ablage(p) {
                fehler.push(format!("Ablage: {e}"));
            }
        }
        self.gelesen = None;
        fehler
    }

    fn neu_lesen(&mut self, jetzt: bool) {
        if !jetzt && self.gelesen.is_some_and(|t| t.elapsed() < NEU_LESEN) {
            return;
        }
        if let Some(b) = &self.bib {
            self.baum = b.ordner();
            self.plugin_ordner = b.plugin_ordner();
        }
        self.gelesen = Some(Instant::now());
    }

    fn dauer(&mut self, pfad: &Path, ctx: &egui::Context) -> Option<f64> {
        if let Some(d) = self.dauern.get(pfad) {
            return *d;
        }
        if self.dauer_tx.is_none() {
            let (tx, rx) = channel::<PathBuf>();
            let (etx, erx) = channel();
            let c = ctx.clone();
            let _ = std::thread::Builder::new().name("osynth-dauern".into()).spawn(move || {
                while let Ok(p) = rx.recv() {
                    let d = crate::sitzung::audio_dauer(&p).ok();
                    if etx.send((p, d)).is_err() {
                        break;
                    }
                    c.request_repaint();
                }
            });
            self.dauer_tx = Some(tx);
            self.dauer_rx = Some(erx);
        }
        self.dauern.insert(pfad.to_path_buf(), None);
        if let Some(tx) = &self.dauer_tx {
            let _ = tx.send(pfad.to_path_buf());
        }
        None
    }

    // ------------------------------------------------------------ Liste

    /// Die ausgeklappte Liste (Panel in F-Optik).
    pub fn liste(&mut self, ui: &mut egui::Ui, rect: Rect, sitzung: &Sitzung, status: &Status, extern_pos: Option<Pos2>, aktionen: &mut Vec<Aktion>) {
        let Some(l) = self.offen else { return };
        // OSY-26: die Liste „Steps“ zeichnet sich selbst
        if l == Liste::Steps {
            return self.steps.zeichnen(ui, rect, &sitzung.projekt, aktionen);
        }
        // OSY-27: ebenso die Liste „Drummer“
        if l == Liste::Drummer {
            return self.drummer.zeichnen(ui, rect, &sitzung.projekt, aktionen);
        }
        let ctx = ui.ctx().clone();
        if let Some(rx) = &self.dauer_rx {
            for (p, d) in rx.try_iter() {
                self.dauern.insert(p, d);
            }
        }
        self.neu_lesen(false);
        self.ziele.clear();
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(rect, CornerRadius::same(theme::PANEL_RADIUS as u8), theme::PANEL);
        let kopf = Rect::from_min_size(rect.min, vec2(rect.width(), theme::WERKZEUG_H));
        let titel = match l {
            Liste::Samples => "Samples",
            Liste::Plugins => "Plugins",
            Liste::Steps => "Steps",
            Liste::Drummer => "Drummer",
        };
        p.text(pos2(rect.min.x + 12.0, kopf.center().y), Align2::LEFT_CENTER, titel, theme::schrift_semibold(13.0), theme::T_HI);
        let mut taten = Vec::new();
        if self.bib.is_some() {
            let seg = malen::Segment { icon: Some(Icon::Plus), text: Some("Ordner".into()), tipp: Some("Neuer Ordner".into()), ..Default::default() };
            let b = malen::grp_breite(&p, malen::GrpArt::Klein, std::slice::from_ref(&seg));
            let (rs, _) = malen::grp(ui, Id::unique(("leiste-ordner-neu", titel)), pos2(rect.max.x - 10.0 - b, kopf.center().y), malen::GrpArt::Klein, &[seg]);
            if rs[0].clicked() {
                taten.push(Tat::OrdnerNeu(None));
            }
        }
        // Suche
        let sr = Rect::from_min_size(pos2(rect.min.x + 10.0, kopf.max.y), vec2(rect.width() - 20.0, 28.0));
        p.rect_filled(sr, CornerRadius::same(4), theme::WELL);
        let te = egui::TextEdit::singleline(&mut self.suche)
            .id(Id::unique(("leiste-suche", titel)))
            .hint_text("Suchen")
            .font(theme::schrift(13.0))
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(10, 0)))
            .align(egui::Align2::LEFT_CENTER)
            .min_size(sr.size())
            .desired_width(sr.width());
        ui.put(sr, te);
        let suche = self.suche.trim().to_lowercase();
        let fuss = (l == Liste::Samples).then(|| Rect::from_min_max(pos2(rect.min.x, rect.max.y - FUSS_H), rect.max));
        let unten = fuss.map(|f| f.min.y).unwrap_or(rect.max.y - 6.0);
        let inhalt = Rect::from_min_max(pos2(rect.min.x + 1.0, sr.max.y + 6.0), pos2(rect.max.x - 1.0, unten));

        // Plugins im Hintergrund suchen
        if l == Liste::Plugins {
            if self.plugins.is_none() && self.plugins_rx.is_none() {
                let (tx, rx) = channel();
                let c = ctx.clone();
                std::thread::spawn(move || {
                    let _ = tx.send(osynth_plugin_host::suchen());
                    c.request_repaint();
                });
                self.plugins_rx = Some(rx);
            }
            if let Some(rx) = &self.plugins_rx
                && let Ok(v) = rx.try_recv()
            {
                self.plugins = Some(v);
                self.plugins_rx = None;
            }
        }

        let zeilen = match l {
            Liste::Samples => self.zeilen_samples(sitzung, &suche, &ctx),
            Liste::Plugins => self.zeilen_plugins(&suche),
            Liste::Steps | Liste::Drummer => Vec::new(),
        };
        let gezogen = egui::DragAndDrop::payload::<Ziehgut>(&ctx);
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(inhalt).layout(egui::Layout::top_down(egui::Align::Min)));
        kind.set_clip_rect(inhalt);
        egui::ScrollArea::vertical().id_salt(("leiste-liste", titel)).auto_shrink([false, false]).show(&mut kind, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            for z in &zeilen {
                self.zeile(ui, z, status, gezogen.as_deref(), extern_pos, inhalt, &mut taten);
            }
            ui.add_space(8.0);
        });
        // Ziehen aus der Liste: Name am Zeiger (wie im Entwurf)
        if let Some(g) = &gezogen
            && let Some(m) = ctx.pointer_hover_pos()
        {
            let name = match &**g {
                Ziehgut::Sample(s) => s.datei.clone(),
                Ziehgut::Datei(p) => p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                Ziehgut::Plugin(i) => i.name.clone(),
                Ziehgut::Muster(_) | Ziehgut::Stil(_) => String::new(),
            };
            let lp = ctx.layer_painter(egui::LayerId::new(egui::Order::Tooltip, Id::unique("leiste-ziehen")));
            let b = malen::textbreite(&lp, &name, theme::schrift(12.0)) + 16.0;
            let r = Rect::from_min_size(m + vec2(12.0, 8.0), vec2(b, 24.0));
            lp.rect_filled(r, CornerRadius::same(4), theme::CTL_HI);
            lp.text(pos2(r.min.x + 8.0, r.center().y), Align2::LEFT_CENTER, name, theme::schrift(12.0), theme::T_HI);
        }
        if gezogen.is_none() && !ctx.input(|i| i.pointer.any_down()) {
            self.plugin_aus = None;
        }
        if let Some(f) = fuss {
            self.fuss(ui, f, status, sitzung, aktionen);
        }
        malen::ecken_runden(&p, rect, theme::PANEL_RADIUS, theme::APP);
        p.rect_stroke(rect, CornerRadius::same(theme::PANEL_RADIUS as u8), Stroke::new(1.0, theme::LINE), StrokeKind::Inside);
        for t in taten {
            self.ausfuehren(t, sitzung, status, aktionen);
        }
    }

    fn zeilen_samples(&mut self, sitzung: &Sitzung, suche: &str, ctx: &egui::Context) -> Vec<ZSpec> {
        let passt = |name: &str| suche.is_empty() || name.to_lowercase().contains(suche);
        let mut v = Vec::new();
        // Projekt
        let mut gesehen: Vec<&SampleVerweis> = Vec::new();
        for (_, s) in sitzung.projekt.samples() {
            if !gesehen.iter().any(|g| g.inhalt == s.inhalt) {
                gesehen.push(s);
            }
        }
        gesehen.sort_by_key(|s| s.datei.to_lowercase());
        v.push(ZSpec { tiefe: 0, art: ZArt::Abschnitt("Projekt") });
        let treffer: Vec<&SampleVerweis> = gesehen.iter().copied().filter(|s| passt(&s.datei)).collect();
        let offen = self.auf.contains("projekt") || (!suche.is_empty() && !treffer.is_empty());
        let titel = if sitzung.projekt.titel.trim().is_empty() { "Projekt".to_string() } else { sitzung.projekt.titel.clone() };
        v.push(ZSpec {
            tiefe: 0,
            art: ZArt::Ordner { schluessel: "projekt".into(), ziel: None, offen, name: titel, anzahl: gesehen.len(), vorgefertigt: true },
        });
        if offen {
            if gesehen.is_empty() {
                v.push(ZSpec { tiefe: 1, art: ZArt::Hinweis("Noch keine Samples im Projekt".into()) });
            }
            for s in treffer {
                let pfad = sitzung.sample_pfad(s);
                v.push(ZSpec { tiefe: 1, art: ZArt::Datei { pfad, quelle: Quelle::Projekt(s.clone()), name: s.datei.clone() } });
            }
        }
        // Bibliothek
        v.push(ZSpec { tiefe: 0, art: ZArt::Abschnitt("Bibliothek") });
        if self.bib.is_none() {
            let t = match &self.bib_fehler {
                Some(f) => f.clone(),
                None => "Die Bibliothek ist in dieser Ansicht nicht geöffnet.".into(),
            };
            v.push(ZSpec { tiefe: 0, art: ZArt::Hinweis(t) });
            return v;
        }
        let baum = std::mem::take(&mut self.baum);
        for o in &baum {
            self.ordner_zeilen(o, 0, suche, &mut v);
        }
        self.baum = baum;
        // Längen für sichtbare Dateien anfordern
        let pfade: Vec<PathBuf> = v.iter().filter_map(|z| if let ZArt::Datei { pfad, .. } = &z.art { Some(pfad.clone()) } else { None }).collect();
        for p in pfade {
            self.dauer(&p, ctx);
        }
        v
    }

    fn ordner_zeilen(&self, o: &Ordner, tiefe: u8, suche: &str, v: &mut Vec<ZSpec>) {
        let passt = |p: &Path| suche.is_empty() || p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains(suche));
        let treffer = anzahl_treffer(o, suche);
        if !suche.is_empty() && treffer == 0 {
            return;
        }
        let schluessel = format!("s:{}", o.rel.display());
        let offen = self.auf.contains(&schluessel) || !suche.is_empty();
        v.push(ZSpec {
            tiefe,
            art: ZArt::Ordner {
                schluessel,
                ziel: Some(Ziel::Samples(o.rel.clone())),
                offen,
                name: o.name.clone(),
                anzahl: anzahl_treffer(o, ""),
                vorgefertigt: o.vorgefertigt,
            },
        });
        if offen {
            for u in &o.unterordner {
                self.ordner_zeilen(u, tiefe + 1, suche, v);
            }
            for d in o.dateien.iter().filter(|d| passt(d)) {
                let name = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                v.push(ZSpec { tiefe: tiefe + 1, art: ZArt::Datei { pfad: d.clone(), quelle: Quelle::Bibliothek(d.clone()), name } });
            }
        }
    }

    fn zeilen_plugins(&self, suche: &str) -> Vec<ZSpec> {
        let mut v = Vec::new();
        let passt = |i: &PluginInfo| suche.is_empty() || i.name.to_lowercase().contains(suche) || i.hersteller.to_lowercase().contains(suche);
        // eigene Geräte von OSYNTH stehen immer oben, auch ohne Plugin-Suche auf der Platte
        let eigene = crate::eigen::plugin_infos();
        if eigene.iter().any(&passt) {
            v.push(ZSpec { tiefe: 0, art: ZArt::Abschnitt(osynth_modell::EIGEN_HERSTELLER) });
            for i in eigene.iter().filter(|i| passt(i)) {
                v.push(ZSpec { tiefe: 0, art: ZArt::Plugin { info: Some(i.clone()), id: i.plugin_id.clone(), ordner: None } });
            }
        }
        let alle = match &self.plugins {
            None => {
                v.push(ZSpec { tiefe: 0, art: ZArt::Hinweis("Plugins werden gesucht …".into()) });
                return v;
            }
            Some(a) => a,
        };
        let finden = |id: &str| alle.iter().chain(eigene.iter()).find(|i| i.plugin_id == id).cloned();
        if self.bib.is_some() {
            v.push(ZSpec { tiefe: 0, art: ZArt::Abschnitt("Bibliothek") });
            if self.plugin_ordner.is_empty() {
                v.push(ZSpec { tiefe: 0, art: ZArt::Hinweis("Noch keine Plugin-Ordner. „+ Ordner“ legt einen an, dann Plugins hineinziehen.".into()) });
            }
            for o in &self.plugin_ordner {
                let eintraege: Vec<(String, Option<PluginInfo>)> = o.plugins.iter().map(|id| (id.clone(), finden(id))).collect();
                let treffer = eintraege.iter().filter(|(id, i)| match i {
                    Some(i) => passt(i),
                    None => suche.is_empty() || id.to_lowercase().contains(suche),
                });
                let treffer: Vec<_> = treffer.collect();
                if !suche.is_empty() && treffer.is_empty() {
                    continue;
                }
                let schluessel = format!("p:{}", o.name);
                let offen = self.auf.contains(&schluessel) || !suche.is_empty();
                v.push(ZSpec {
                    tiefe: 0,
                    art: ZArt::Ordner { schluessel, ziel: Some(Ziel::Plugins(o.name.clone())), offen, name: o.name.clone(), anzahl: o.plugins.len(), vorgefertigt: false },
                });
                if offen {
                    for (id, info) in treffer {
                        v.push(ZSpec { tiefe: 1, art: ZArt::Plugin { info: info.clone(), id: id.clone(), ordner: Some(o.name.clone()) } });
                    }
                }
            }
        }
        v.push(ZSpec { tiefe: 0, art: ZArt::Abschnitt("Alle Plugins") });
        if alle.is_empty() {
            v.push(ZSpec { tiefe: 0, art: ZArt::Hinweis("Keine Plugins gefunden (~/.vst3, ~/.clap).".into()) });
            return v;
        }
        for (instrument, name, schluessel) in [(true, "Instrumente", "alle:instrumente"), (false, "Effekte", "alle:effekte")] {
            let mut liste: Vec<&PluginInfo> = alle.iter().filter(|i| i.instrument == instrument && passt(i)).collect();
            if liste.is_empty() {
                continue;
            }
            liste.sort_by_key(|a| a.name.to_lowercase());
            let offen = self.auf.contains(schluessel) || !suche.is_empty();
            v.push(ZSpec {
                tiefe: 0,
                art: ZArt::Ordner { schluessel: schluessel.into(), ziel: None, offen, name: name.into(), anzahl: liste.len(), vorgefertigt: true },
            });
            if offen {
                for i in liste {
                    v.push(ZSpec { tiefe: 1, art: ZArt::Plugin { info: Some(i.clone()), id: i.plugin_id.clone(), ordner: None } });
                }
            }
        }
        v
    }

    /// Eine Zeile zeichnen und bedienen.
    #[allow(clippy::too_many_arguments)]
    fn zeile(&mut self, ui: &mut egui::Ui, z: &ZSpec, status: &Status, gezogen: Option<&Ziehgut>, extern_pos: Option<Pos2>, sichtbar: Rect, taten: &mut Vec<Tat>) {
        let breite = ui.available_width();
        let x_einzug = 12.0 + z.tiefe as f32 * EINZUG;
        match &z.art {
            ZArt::Abschnitt(t) => {
                let (r, resp) = ui.allocate_exact_size(vec2(breite, 30.0), Sense::click());
                malen::text_gesperrt(ui.painter(), pos2(r.min.x + 12.0, r.max.y - 9.0), Align2::LEFT_CENTER, &t.to_uppercase(), theme::schrift_semibold(10.5), theme::T_3, 0.7);
                if *t == "Bibliothek" && self.bib.is_some() {
                    resp.context_menu(|ui| {
                        if malen::menue_eintrag(ui, "Neuer Ordner", "", true).clicked() {
                            taten.push(Tat::OrdnerNeu(None));
                            ui.close();
                        }
                    });
                }
            }
            ZArt::Hinweis(t) => {
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(x_einzug);
                    ui.set_max_width(breite - x_einzug - 12.0);
                    ui.label(egui::RichText::new(t).font(theme::schrift(12.0)).color(theme::T_3));
                });
                ui.add_space(6.0);
            }
            ZArt::Ordner { schluessel, ziel, offen, name, anzahl, vorgefertigt } => {
                let (r, resp) = ui.allocate_exact_size(vec2(breite, ZEILE_H), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                let sichtbar_r = r.intersect(sichtbar);
                // Ziel beim Ziehen?
                let mut hinweis = None;
                if let Some(zl) = ziel {
                    if sichtbar_r.is_positive() {
                        self.ziele.push((sichtbar_r, zl.clone()));
                    }
                    let ueber = ui.ctx().pointer_hover_pos().is_some_and(|m| sichtbar_r.contains(m));
                    if let Some(g) = gezogen
                        && ueber
                    {
                        hinweis = self.ablage_hinweis(zl, g);
                    } else if extern_pos.is_some_and(|m| sichtbar_r.contains(m)) && matches!(zl, Ziel::Samples(_)) {
                        hinweis = Some("kopieren");
                    }
                    if let Some(g) = resp.dnd_release_payload::<Ziehgut>()
                        && self.ablage_hinweis(zl, &g).is_some()
                    {
                        taten.push(Tat::Ablegen(zl.clone(), (*g).clone()));
                    }
                }
                let p = ui.painter();
                if hinweis.is_some() {
                    let rr = r.shrink(1.0);
                    p.rect_filled(rr, CornerRadius::same(4), Color32::from_rgba_unmultiplied(0xef, 0xb0, 0x3a, 31));
                    p.rect_stroke(rr, CornerRadius::same(4), Stroke::new(1.5, theme::AMBER), StrokeKind::Inside);
                } else if resp.hovered() {
                    p.rect_filled(r, CornerRadius::ZERO, theme::CTL);
                }
                dreieck(p, pos2(r.min.x + x_einzug + 4.0, r.center().y), *offen, theme::T_2);
                ordner_icon(p, pos2(r.min.x + x_einzug + 17.0, r.center().y), if hinweis.is_some() { theme::AMBER } else { theme::T_3 });
                let name_r = Rect::from_min_max(pos2(r.min.x + x_einzug + 41.0, r.min.y), pos2(r.max.x - 44.0, r.max.y));
                let umbenennen = match (&self.umbenennen, ziel) {
                    (Some((zu, _, _)), Some(zl)) => zu == zl,
                    _ => false,
                };
                if umbenennen {
                    self.umbenennen_feld(ui, name_r.expand2(vec2(6.0, -3.0)), taten);
                } else {
                    let p = ui.painter();
                    malen::text_in(p, name_r, name, theme::schrift(12.5), theme::T);
                    let neben = hinweis.map(String::from).unwrap_or_else(|| if *anzahl > 0 { anzahl.to_string() } else { String::new() });
                    p.text(pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, neben, theme::schrift(11.0), theme::T_3);
                }
                if resp.clicked() && !umbenennen {
                    taten.push(Tat::Umschalten(schluessel.clone()));
                }
                if let Some(zl) = ziel {
                    let zl = zl.clone();
                    let name = name.clone();
                    let vorgefertigt = *vorgefertigt;
                    resp.context_menu(|ui| {
                        if matches!(zl, Ziel::Samples(_)) && malen::menue_eintrag(ui, "Neuer Ordner darin", "", true).clicked() {
                            taten.push(Tat::OrdnerNeu(Some(zl.clone())));
                            ui.close();
                        }
                        if malen::menue_eintrag(ui, "Umbenennen", "", !vorgefertigt).clicked() {
                            taten.push(Tat::Umbenennen(zl.clone(), name.clone()));
                            ui.close();
                        }
                    });
                }
            }
            ZArt::Datei { pfad, quelle, name } => {
                let (r, resp) = ui.allocate_exact_size(vec2(breite, ZEILE_H), Sense::click_and_drag());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
                let resp = resp.on_hover_cursor(egui::CursorIcon::Grab);
                let schluessel = format!("d:{}", pfad.display());
                let gewaehlt = self.gewaehlt.as_deref() == Some(schluessel.as_str());
                let spielt = status.vorhoeren.as_deref() == Some(pfad.as_path());
                let p = ui.painter();
                if gewaehlt {
                    p.rect_filled(r, CornerRadius::ZERO, theme::CTL_HI);
                } else if resp.hovered() || resp.dragged() {
                    p.rect_filled(r, CornerRadius::ZERO, theme::CTL);
                }
                welle(p, pos2(r.min.x + x_einzug + 7.5, r.center().y), if spielt { theme::GREEN } else { theme::T_2 });
                let neben = match self.dauern.get(pfad).copied().flatten() {
                    Some(d) => dauer_text(d),
                    None => String::new(),
                };
                let nb = malen::textbreite(p, &neben, theme::schrift(11.0));
                let name_r = Rect::from_min_max(pos2(r.min.x + x_einzug + 24.0, r.min.y), pos2(r.max.x - nb - 20.0, r.max.y));
                malen::text_in(p, name_r, name, theme::schrift(12.5), if gewaehlt { theme::T_HI } else { theme::T });
                p.text(pos2(r.max.x - 12.0, r.center().y), Align2::RIGHT_CENTER, neben, theme::schrift(11.0), theme::T_3);
                match quelle {
                    Quelle::Projekt(s) => resp.dnd_set_drag_payload(Ziehgut::Sample(s.clone())),
                    Quelle::Bibliothek(p) => resp.dnd_set_drag_payload(Ziehgut::Datei(p.clone())),
                }
                if resp.clicked() {
                    taten.push(Tat::Waehlen(schluessel));
                    taten.push(Tat::Vorhoeren(quelle.clone(), pfad.clone()));
                }
            }
            ZArt::Plugin { info, id, ordner } => {
                let (r, resp) = ui.allocate_exact_size(vec2(breite, ZEILE_H), if info.is_some() { Sense::click_and_drag() } else { Sense::click() });
                let name = info.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| id.clone());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                let schluessel = format!("pl:{}:{id}", ordner.as_deref().unwrap_or(""));
                let gewaehlt = self.gewaehlt.as_deref() == Some(schluessel.as_str());
                let p = ui.painter();
                if gewaehlt {
                    p.rect_filled(r, CornerRadius::ZERO, theme::CTL_HI);
                } else if resp.hovered() || resp.dragged() {
                    p.rect_filled(r, CornerRadius::ZERO, theme::CTL);
                }
                let (ic, neben) = match info {
                    Some(i) => {
                        let fmt = match i.format {
                            osynth_modell::PluginFormat::Clap => "CLAP",
                            osynth_modell::PluginFormat::Vst3 => "VST3",
                            osynth_modell::PluginFormat::Eigen => "OSYNTH",
                        };
                        let neben = if i.format == osynth_modell::PluginFormat::Eigen {
                            // eigene Geräte: Hersteller und Format sind dasselbe Wort
                            fmt.to_string()
                        } else if i.yabridge {
                            format!("{} · {fmt} · Wine", i.hersteller)
                        } else {
                            format!("{} · {fmt}", i.hersteller)
                        };
                        (if i.instrument { Icon::Keys } else { Icon::Dots }, neben)
                    }
                    None => (Icon::Dots, "nicht gefunden".into()),
                };
                malen::icon(p, ic, pos2(r.min.x + x_einzug + 7.5, r.center().y), 14.0, if info.is_some() { theme::T_2 } else { theme::T_3 });
                // zu lang („Native Instruments · VST3“): nur das Format
                let neben = match info {
                    Some(i) if malen::textbreite(p, &neben, theme::schrift(11.0)) > 110.0 => {
                        let fmt = if i.format == osynth_modell::PluginFormat::Clap { "CLAP" } else { "VST3" };
                        if i.yabridge { format!("{fmt} · Wine") } else { fmt.to_string() }
                    }
                    _ => neben,
                };
                let nb = malen::textbreite(p, &neben, theme::schrift(11.0)).min(110.0);
                let name_r = Rect::from_min_max(pos2(r.min.x + x_einzug + 24.0, r.min.y), pos2(r.max.x - nb - 20.0, r.max.y));
                malen::text_in(p, name_r, &name, theme::schrift(12.5), if info.is_some() { theme::T } else { theme::T_3 });
                malen::text_in(p, Rect::from_min_max(pos2(r.max.x - nb - 12.0, r.min.y), pos2(r.max.x - 12.0, r.max.y)), &neben, theme::schrift(11.0), theme::T_3);
                if let Some(i) = info {
                    resp.dnd_set_drag_payload(Ziehgut::Plugin(i.clone()));
                    if resp.drag_started() {
                        self.plugin_aus = ordner.clone();
                    }
                }
                if resp.clicked() {
                    taten.push(Tat::Waehlen(schluessel));
                }
                if let Some(o) = ordner {
                    let (o, id) = (o.clone(), id.clone());
                    resp.context_menu(|ui| {
                        if malen::menue_eintrag(ui, "Aus dem Ordner nehmen", "", true).clicked() {
                            taten.push(Tat::PluginRaus(o.clone(), id.clone()));
                            ui.close();
                        }
                    });
                }
            }
        }
    }

    /// Was beim Ablegen von `g` auf `ziel` passiert („kopieren“, „verschieben“ …), `None` = geht nicht.
    fn ablage_hinweis(&self, ziel: &Ziel, g: &Ziehgut) -> Option<&'static str> {
        match (ziel, g) {
            (Ziel::Samples(_), Ziehgut::Sample(_)) => Some("kopieren"),
            (Ziel::Samples(rel), Ziehgut::Datei(p)) => {
                let b = self.bib.as_ref()?;
                if !b.enthaelt(p) {
                    return Some("kopieren");
                }
                let ziel_ordner = b.ordner_pfad(rel).ok()?;
                (p.parent() != Some(ziel_ordner.as_path())).then_some("verschieben")
            }
            (Ziel::Plugins(name), Ziehgut::Plugin(i)) => {
                let schon = self.plugin_ordner.iter().any(|o| &o.name == name && o.plugins.iter().any(|x| x == &i.plugin_id));
                match &self.plugin_aus {
                    Some(von) if von != name && !schon => Some("verschieben"),
                    _ if schon => None,
                    _ => Some("hinzufügen"),
                }
            }
            _ => None,
        }
    }

    fn umbenennen_feld(&mut self, ui: &mut egui::Ui, r: Rect, taten: &mut Vec<Tat>) {
        let Some((ziel, text, fokus)) = &mut self.umbenennen else { return };
        let id = Id::unique("leiste-umbenennen");
        ui.painter().rect_filled(r, CornerRadius::same(3), theme::WELL);
        let te = egui::TextEdit::singleline(text)
            .id(id)
            .font(theme::schrift(12.5))
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::symmetric(6, 0))
            .align(egui::Align2::LEFT_CENTER)
            .text_color(theme::T_HI)
            .min_size(r.size())
            .desired_width(r.width());
        let resp = ui.put(r, te);
        if *fokus {
            resp.request_focus();
            *fokus = false;
        }
        let esc = ui.input(|i| i.key_pressed(egui::Key::Escape));
        let enter = ui.input(|i| i.key_pressed(egui::Key::Enter));
        if esc {
            self.umbenennen = None;
        } else if enter || resp.lost_focus() {
            taten.push(Tat::UmbenennenFertig(ziel.clone(), text.clone()));
            self.umbenennen = None;
        }
    }

    /// Fußzeile: „im Projekttempo vorhören“ und die Vorhör-Lautstärke (Entwurf B).
    fn fuss(&mut self, ui: &mut egui::Ui, f: Rect, status: &Status, sitzung: &Sitzung, aktionen: &mut Vec<Aktion>) {
        let p = ui.painter().with_clip_rect(f);
        malen::hstrich(&p, f.min.x, f.max.x, f.min.y, theme::LINE);
        let cy = f.center().y;
        // Schalter (30 × 17 · 0,8) mit Beschriftung, beides klickbar
        let sw = Rect::from_min_size(pos2(f.min.x + 12.0, cy - 7.0), vec2(24.0, 14.0));
        let text = "im Projekttempo vorhören";
        let tb = malen::textbreite(&p, text, theme::schrift(11.5));
        let klick_r = Rect::from_min_max(sw.min - vec2(4.0, 6.0), pos2(sw.max.x + 8.0 + tb + 4.0, sw.max.y + 6.0));
        let resp = ui.interact(klick_r, Id::unique("leiste-vorhoeren-tempo"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, self.vorhoer_tempo, text));
        let resp = resp.on_hover_text("Loops mit erkanntem Tempo im Projekttempo vorhören (Ableton); kurze Samples spielen wie sie sind");
        p.rect_filled(sw, CornerRadius::same(7), if self.vorhoer_tempo { theme::AMBER } else { theme::CTL });
        let kx = if self.vorhoer_tempo { sw.max.x - 7.0 } else { sw.min.x + 7.0 };
        p.circle_filled(pos2(kx, cy), 5.2, if self.vorhoer_tempo { theme::AMBER_TEXT } else { theme::T_2 });
        p.text(pos2(sw.max.x + 8.0, cy), Align2::LEFT_CENTER, text, theme::schrift(11.5), theme::T_2);
        if resp.clicked() {
            self.vorhoer_tempo = !self.vorhoer_tempo;
            // läuft gerade etwas, mit der neuen Einstellung neu anspielen
            if let Some((pfad, q)) = self.zuletzt_vorgehoert.clone()
                && status.vorhoeren.as_deref() == Some(pfad.as_path())
            {
                let quell_tempo = self.quell_tempo(&q, &pfad, sitzung);
                aktionen.push(Aktion::Engine(Befehl::SampleVorhoeren { pfad, quell_tempo }));
            }
        }
        // Lautstärke: ziehen (hoch/rechts = lauter), Mausrad, Doppelklick = −12 dB
        let wert = format!("{} dB", theme::zahl(self.vorhoer_db.round(), 0));
        let wb = malen::textbreite(&p, &wert, theme::schrift_medium(12.0)) + 20.0;
        let wr = Rect::from_min_size(pos2(f.max.x - 10.0 - wb.max(56.0), cy - 11.0), vec2(wb.max(56.0), 22.0));
        let resp = ui.interact(wr, Id::unique("leiste-vorhoeren-pegel"), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Vorhör-Lautstärke {wert}")));
        let resp = resp.on_hover_text("Vorhör-Lautstärke: ziehen oder Mausrad, Doppelklick = −12 dB").on_hover_cursor(egui::CursorIcon::ResizeVertical);
        p.rect_filled(wr, CornerRadius::same(theme::CTL_RADIUS as u8), if resp.hovered() || resp.dragged() { theme::CTL_HI } else { theme::CTL });
        p.text(wr.center(), Align2::CENTER_CENTER, &wert, theme::schrift_medium(12.0), theme::T);
        let vorher = self.vorhoer_db;
        if resp.dragged() {
            let d = resp.drag_delta();
            self.vorhoer_db += ((d.x - d.y) * 0.25) as f64;
        }
        if resp.hovered() {
            let rad = ui.input(|i| i.smooth_scroll_delta.y);
            if rad != 0.0 {
                self.vorhoer_db += (rad / 20.0).clamp(-3.0, 3.0) as f64;
            }
        }
        if resp.double_clicked() {
            self.vorhoer_db = osynth_engine::VORHOER_PEGEL_DB;
        }
        self.vorhoer_db = self.vorhoer_db.clamp(VORHOER_DB_MIN, VORHOER_DB_MAX);
        if self.vorhoer_db.round() != vorher.round() {
            aktionen.push(Aktion::Engine(Befehl::VorhoerPegel(self.vorhoer_db.round())));
        }
    }

    /// Quelltempo fürs Vorhören im Projekttempo: Clip-Einstellung des Projekts, sonst der
    /// Tempo-Vorschlag des Imports (Name, Länge). Aus oder ohne Tempo: `None` (Originaltempo).
    fn quell_tempo(&mut self, q: &Quelle, pfad: &Path, sitzung: &Sitzung) -> Option<f64> {
        if !self.vorhoer_tempo {
            return None;
        }
        let name = match q {
            Quelle::Projekt(s) => {
                let vorbild = sitzung.projekt.spuren.iter().flat_map(|s| s.clips.iter()).find_map(|c| match &c.inhalt {
                    ClipInhalt::Audio(a) if a.sample.inhalt == s.inhalt => a.quell_tempo,
                    _ => None,
                });
                if vorbild.is_some() {
                    return vorbild;
                }
                Path::new(&s.datei).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()
            }
            Quelle::Bibliothek(p) => p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        };
        let dauer = match self.dauern.get(pfad).copied().flatten() {
            Some(d) => d,
            None => crate::sitzung::audio_dauer(pfad).ok()?,
        };
        crate::sitzung::tempo::vorschlag(&name, dauer)
    }

    fn ausfuehren(&mut self, t: Tat, sitzung: &Sitzung, status: &Status, aktionen: &mut Vec<Aktion>) {
        match t {
            Tat::Umschalten(s) => {
                if !self.auf.remove(&s) {
                    self.auf.insert(s);
                }
            }
            Tat::Waehlen(s) => self.gewaehlt = Some(s),
            Tat::Vorhoeren(q, pfad) => {
                // zweiter Klick auf dasselbe Sample: Stopp; ein anderes ersetzt das laufende
                if status.vorhoeren.as_deref() == Some(pfad.as_path()) {
                    aktionen.push(Aktion::Engine(Befehl::VorhoerenStopp));
                    self.zuletzt_vorgehoert = None;
                } else {
                    let quell_tempo = self.quell_tempo(&q, &pfad, sitzung);
                    aktionen.push(Aktion::Engine(Befehl::SampleVorhoeren { pfad: pfad.clone(), quell_tempo }));
                    self.zuletzt_vorgehoert = Some((pfad, q));
                }
            }
            Tat::Ablegen(ziel, g) => self.ablegen(ziel, g, sitzung, aktionen),
            Tat::OrdnerNeu(in_ziel) => {
                let Some(b) = &self.bib else { return };
                let ergebnis = match (self.offen, in_ziel) {
                    (Some(Liste::Plugins), _) => b.plugin_ordner_anlegen(None).map(Ziel::Plugins),
                    (_, Some(Ziel::Samples(rel))) => {
                        self.auf.insert(format!("s:{}", rel.display()));
                        b.ordner_anlegen(&rel, None).map(Ziel::Samples)
                    }
                    _ => b.ordner_anlegen(Path::new(""), None).map(Ziel::Samples),
                };
                match ergebnis {
                    Ok(z) => {
                        let name = match &z {
                            Ziel::Samples(rel) => rel.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
                            Ziel::Plugins(n) => n.clone(),
                        };
                        // gleich benennen (Logic: neuer Ordner mit aktivem Namensfeld)
                        self.umbenennen = Some((z, name, true));
                    }
                    Err(e) => aktionen.push(Aktion::Fehler(e)),
                }
                self.neu_lesen(true);
            }
            Tat::Umbenennen(z, name) => self.umbenennen = Some((z, name, true)),
            Tat::UmbenennenFertig(z, neu) => {
                let Some(b) = &self.bib else { return };
                let r = match &z {
                    Ziel::Samples(rel) => {
                        let alt = rel.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                        if alt == neu.trim() {
                            Ok(())
                        } else {
                            b.ordner_umbenennen(rel, &neu).map(|neu_rel| {
                                if self.auf.remove(&format!("s:{}", rel.display())) {
                                    self.auf.insert(format!("s:{}", neu_rel.display()));
                                }
                            })
                        }
                    }
                    Ziel::Plugins(alt) => {
                        if alt == neu.trim() {
                            Ok(())
                        } else {
                            b.plugin_ordner_umbenennen(alt, &neu).map(|_| {
                                if self.auf.remove(&format!("p:{alt}")) {
                                    self.auf.insert(format!("p:{}", neu.trim()));
                                }
                            })
                        }
                    }
                };
                if let Err(e) = r {
                    aktionen.push(Aktion::Fehler(e));
                }
                self.neu_lesen(true);
            }
            Tat::PluginRaus(o, id) => {
                if let Some(b) = &self.bib
                    && let Err(e) = b.plugin_herausnehmen(&o, &id)
                {
                    aktionen.push(Aktion::Fehler(e));
                }
                self.neu_lesen(true);
            }
        }
    }

    fn ablegen(&mut self, ziel: Ziel, g: Ziehgut, sitzung: &Sitzung, aktionen: &mut Vec<Aktion>) {
        let Some(b) = &self.bib else { return };
        let meldung = match (&ziel, g) {
            (Ziel::Samples(rel), Ziehgut::Sample(s)) => {
                let quelle = sitzung.sample_pfad(&s);
                kopie_melden(b.kopieren_als(&quelle, &s.datei, rel), Path::new(&s.datei), rel)
            }
            (Ziel::Samples(rel), Ziehgut::Datei(p)) if b.enthaelt(&p) => match b.verschieben(&p, rel) {
                Ok(a) => Ok(format!("„{}“ nach „{}“ verschoben", a.pfad.file_name().unwrap_or_default().to_string_lossy(), rel.display())),
                Err(e) => Err(e),
            },
            (Ziel::Samples(rel), Ziehgut::Datei(p)) => kopie_melden(b.kopieren(&p, rel), &p, rel),
            (Ziel::Plugins(name), Ziehgut::Plugin(i)) => {
                let r = match self.plugin_aus.take() {
                    Some(von) if &von != name => b.plugin_verschieben(&von, name, &i.plugin_id),
                    _ => b.plugin_einsortieren(name, &i.plugin_id),
                };
                r.map(|_| format!("{} in „{name}“", i.name))
            }
            _ => return,
        };
        let ordner_schluessel = match &ziel {
            Ziel::Samples(rel) => format!("s:{}", rel.display()),
            Ziel::Plugins(n) => format!("p:{n}"),
        };
        self.auf.insert(ordner_schluessel);
        match meldung {
            Ok(m) => aktionen.push(Aktion::Meldung(m)),
            Err(e) => aktionen.push(Aktion::Fehler(e)),
        }
        self.neu_lesen(true);
    }

    /// Für Tests und Bilder: Ordner auf- oder zuklappen („projekt“, „s:Kicks“, „p:Synths“).
    pub fn aufklappen(&mut self, schluessel: &str, auf: bool) {
        if auf {
            self.auf.insert(schluessel.to_string());
        } else {
            self.auf.remove(schluessel);
        }
    }
}

fn kopie_melden(r: Result<bibliothek::Abgelegt, String>, quelle: &Path, ordner: &Path) -> Result<String, String> {
    let name = quelle.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    r.map(|a| {
        let ziel = a.pfad.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
        if !a.neu {
            format!("„{name}“ liegt schon in „{}“", ordner.display())
        } else if ziel != name {
            format!("„{name}“ als „{ziel}“ nach „{}“ kopiert", ordner.display())
        } else {
            format!("„{name}“ nach „{}“ kopiert", ordner.display())
        }
    })
}

fn anzahl_treffer(o: &Ordner, suche: &str) -> usize {
    let hier = o
        .dateien
        .iter()
        .filter(|d| suche.is_empty() || d.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().contains(suche)))
        .count();
    hier + o.unterordner.iter().map(|u| anzahl_treffer(u, suche)).sum::<usize>()
}

/// „0,4 s“, „12,0 s“, „1:05 min“.
pub fn dauer_text(s: f64) -> String {
    if s < 60.0 {
        format!("{} s", theme::zahl(s, 1))
    } else {
        let g = s.round() as u64;
        format!("{}:{:02} min", g / 60, g % 60)
    }
}

/// Aufklapp-Dreieck (zu: nach rechts, offen: nach unten), etwa 8 Punkte groß.
fn dreieck(p: &egui::Painter, m: Pos2, offen: bool, farbe: Color32) {
    let pts = if offen {
        vec![m + vec2(-4.0, -2.5), m + vec2(4.0, -2.5), m + vec2(0.0, 2.5)]
    } else {
        vec![m + vec2(-2.0, -4.0), m + vec2(3.0, 0.0), m + vec2(-2.0, 4.0)]
    };
    p.add(egui::Shape::convex_polygon(pts, farbe, Stroke::NONE));
}

/// Gefüllter Ordner (15 × 11 mit Reiter) wie im Entwurf; `links_mitte` = linke Kante, Mitte.
fn ordner_icon(p: &egui::Painter, links_mitte: Pos2, farbe: Color32) {
    let r = Rect::from_min_size(links_mitte + vec2(0.0, -4.5), vec2(15.0, 11.0));
    p.rect_filled(r, CornerRadius::same(2), farbe);
    p.rect_filled(Rect::from_min_size(r.min + vec2(0.0, -3.0), vec2(7.0, 4.0)), CornerRadius { nw: 2, ne: 2, sw: 0, se: 0 }, farbe);
}

/// Kleine Wellenform (15 × 11, senkrechte Striche) wie im Entwurf; grün = spielt gerade.
fn welle(p: &egui::Painter, m: Pos2, farbe: Color32) {
    for i in 0..5 {
        let x = m.x - 7.5 + i as f32 * 3.0;
        p.rect_filled(Rect::from_min_size(pos2(x, m.y - 3.3), vec2(1.5, 6.6)), CornerRadius::ZERO, farbe);
    }
}
