//! Leiste links nach Version F (Arrange; Steps, Drummer, Noten als „bald“; Samples,
//! Plugins) und die Listen, die „Samples“ und „Plugins“ öffnen.
//!
//! Die Listen folgen Stevens Entscheidung vom 30.11. (Variante „B Baum“, Ableton,
//! Entwurf `design/arbeitsfluss/bibliothek.html`): Suche oben (mit Schlagworten aus
//! `Schlagworte.json`, falls vorhanden), darunter die Abschnitte „Projekt“ (Samples des
//! offenen Projekts) und „Bibliothek“ (Ordner unter `~/Musik/OSYNTH/Bibliothek`, siehe
//! [`crate::bibliothek`]). Ordner klappen an Ort und Stelle auf, alle Ordner bleiben als
//! Ziel zum Hineinziehen sichtbar; das Ziel ist beim Ziehen bernsteinfarben umrandet und
//! sagt, was passiert („kopieren“, „verschieben“). „+ Ordner“ oben rechts, Rechtsklick auf
//! einen Ordner: „Neuer Ordner“, „Umbenennen“.
//!
//! Unten in „Samples“ (Auftrag 0289): Wellenform-Vorschau des gewählten Samples mit Länge,
//! BPM und Tonart, Abspielzeiger, Klick-Sprung in die Welle, sowie die Fußzeile fürs
//! Vorhören (Play/Stop, Loop nur für erkannte Loops, Takt-Sync im Projekttempo und Raster,
//! Lautstärke). Sichtbereichs-Culling (`show_rows`) und Hintergrund-Einlesen halten die
//! Liste auch bei Tausenden Dateien flüssig.
use crate::aktion::{Aktion, Ziehgut};
use crate::bib_vorschau::BibVorschau;
use crate::bibliothek::{self, Bibliothek, Ordner, PluginOrdner};
use crate::malen::{self, GrpArt, Icon, Segment};
use crate::sample_info::{self, SampleInfo};
use crate::schlagworte::{SampleEintrag, SchlagwortIndex};
use crate::sitzung::Sitzung;
use crate::theme;
use crate::wellenform::Uebersicht;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, CornerRadius, Id, Pos2, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use osynth_engine::{Befehl, Status, VorhoerModus};
use osynth_modell::{ClipInhalt, SampleVerweis};
use osynth_plugin_host::PluginInfo;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Breite der ausklappbaren Liste.
pub const LISTE_B: f32 = 280.0;
/// Zeilenhöhe der Listen (einheitlich wie Menüzeilen).
pub const ZEILE_H: f32 = theme::H_M;
/// Einrückung je Ebene.
const EINZUG: f32 = theme::abstand::XXL;
/// Fußzeile fürs Vorhören.
const FUSS_H: f32 = theme::WERKZEUG_H;
/// Höhe der Wellenform-Vorschau über der Fußzeile, wenn ein Sample gewählt ist.
const VORSCHAU_H: f32 = 104.0;
/// Höhe der Wellenform-Fläche in der Vorschau.
const WELLE_H: f32 = 52.0;
/// So oft wird die Bibliothek im Hintergrund neu gelesen (Änderungen in Dolphin).
const NEU_LESEN: Duration = Duration::from_secs(3);
/// Höchstens so viele Datei-Längen bleiben gleichzeitig im Zwischenspeicher.
const MAX_DAUERN: usize = 2048;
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
    Vorhoeren(Quelle, PathBuf, String, f64),
    Ablegen(Ziel, Ziehgut),
    OrdnerNeu(Option<Ziel>),
    Umbenennen(Ziel, String),
    UmbenennenFertig(Ziel, String),
    PluginRaus(String, String),
}

type DateiStand = Option<(u128, u64)>;

/// Fingerabdruck aller bekannten Bibliotheksordner sowie `Plugins.json` und `Schlagworte.json`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct BibStand {
    ordner: Vec<(PathBuf, DateiStand)>,
    plugins: DateiStand,
    schlagworte: DateiStand,
}

struct SuchDatei {
    pfad: PathBuf,
    name: String,
    /// Vorberechneter kleingeschriebener Suchtext: `rel_pfad_klein + "\0" + schlagwort_suchtext`.
    suchtext: String,
}

struct SuchOrdner {
    rel: PathBuf,
    schluessel: String,
    name: String,
    vorgefertigt: bool,
    gesamt_dateien: usize,
    unterordner: Vec<SuchOrdner>,
    dateien: Vec<SuchDatei>,
}

enum ScanAntwort {
    Unveraendert,
    Aktualisiert {
        baum: Option<(Vec<Ordner>, Vec<SuchOrdner>)>,
        plugins: Option<Vec<PluginOrdner>>,
        schlagworte: Option<Arc<SchlagwortIndex>>,
        stand: BibStand,
    },
}

#[derive(Clone, PartialEq, Eq)]
struct SamplesCacheKey {
    suche: String,
    auf_gen: u64,
    baum_gen: u64,
    projekt_sig: u64,
    scan_laeuft_leer: bool,
}

struct SamplesCache {
    key: SamplesCacheKey,
    zeilen: Rc<Vec<ZSpec>>,
    hat_hinweis: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct PluginsCacheKey {
    suche: String,
    auf_gen: u64,
    baum_gen: u64,
    plugins_gen: u64,
}

struct PluginsCache {
    key: PluginsCacheKey,
    zeilen: Rc<Vec<ZSpec>>,
    hat_hinweis: bool,
}

fn pfad_stand(pfad: &Path) -> DateiStand {
    let m = std::fs::metadata(pfad).ok()?;
    let mtime_ns = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    Some((mtime_ns, m.len()))
}

fn ordner_staende_sammeln(basis: &Path, baum: &[Ordner], out: &mut Vec<(PathBuf, DateiStand)>) {
    for o in baum {
        let p = basis.join(&o.rel);
        let st = pfad_stand(&p);
        out.push((p, st));
        ordner_staende_sammeln(basis, &o.unterordner, out);
    }
}

fn stand_sammeln(b: &Bibliothek, baum: &[Ordner]) -> BibStand {
    let basis = b.samples();
    let mut ordner = Vec::new();
    ordner.push((basis.clone(), pfad_stand(&basis)));
    ordner_staende_sammeln(&basis, baum, &mut ordner);
    BibStand {
        ordner,
        plugins: pfad_stand(&b.wurzel().join("Plugins.json")),
        schlagworte: pfad_stand(&b.wurzel().join(crate::schlagworte::DATEI)),
    }
}

fn suchbaum_bauen(baum: &[Ordner], schlagworte: &SchlagwortIndex) -> Vec<SuchOrdner> {
    baum.iter()
        .map(|o| {
            let unterordner = suchbaum_bauen(&o.unterordner, schlagworte);
            let rel_praefix = crate::schlagworte::schluessel(&o.rel);
            let mut dateien = Vec::with_capacity(o.dateien.len());
            for d in &o.dateien {
                let name = d.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                let rel_key = if rel_praefix.is_empty() {
                    name.clone()
                } else {
                    format!("{rel_praefix}/{name}")
                };
                let mut suchtext = rel_key.to_lowercase();
                if let Some(meta) = schlagworte.suchtext_fuer(&rel_key)
                    && !meta.is_empty()
                {
                    suchtext.push('\0');
                    suchtext.push_str(meta);
                }
                dateien.push(SuchDatei { pfad: d.clone(), name, suchtext });
            }
            let gesamt_dateien = dateien.len() + unterordner.iter().map(|u| u.gesamt_dateien).sum::<usize>();
            SuchOrdner {
                rel: o.rel.clone(),
                schluessel: format!("s:{}", o.rel.display()),
                name: o.name.clone(),
                vorgefertigt: o.vorgefertigt,
                gesamt_dateien,
                unterordner,
                dateien,
            }
        })
        .collect()
}

pub struct Leiste {
    pub offen: Option<Liste>,
    suche: String,
    plugins: Option<Vec<PluginInfo>>,
    plugins_rx: Option<Receiver<Vec<PluginInfo>>>,
    plugins_gen: u64,
    bib: Option<Bibliothek>,
    bib_fehler: Option<String>,
    baum: Vec<Ordner>,
    suchbaum: Vec<SuchOrdner>,
    plugin_ordner: Vec<PluginOrdner>,
    schlagworte: Arc<SchlagwortIndex>,
    bib_stand: Option<BibStand>,
    gelesen: Option<Instant>,
    auffrischen_noetig: bool,
    scan_rx: Option<Receiver<ScanAntwort>>,
    /// aufgeklappte Ordner (Schlüssel)
    auf: HashSet<String>,
    auf_gen: u64,
    baum_gen: u64,
    samples_cache: Option<SamplesCache>,
    plugins_cache: Option<PluginsCache>,
    gewaehlt: Option<String>,
    /// gewähltes Sample für Wellenform-Vorschau und Play/Loop-Knöpfe
    gewaehltes_sample: Option<(PathBuf, Quelle, String)>,
    /// sichtbare Sample-Zeilen des letzten Bilds (für Pfeiltasten ↑/↓)
    sichtbare_samples: Vec<(PathBuf, Quelle, String)>,
    /// Hintergrund-Wellenformen und Sample-Analyse (Zwischenspeicher)
    vorschau: BibVorschau,
    /// Länge je Datei (Hintergrund-Thread, nur sichtbare Zeilen, begrenzt)
    dauern: HashMap<PathBuf, (Option<f64>, u64)>,
    dauern_takt: u64,
    dauer_tx: Option<Sender<PathBuf>>,
    dauer_rx: Option<Receiver<(PathBuf, Option<f64>)>>,
    /// Loops im Projekttempo und Raster vorhören (Standard an; One-Shots unverändert)
    pub vorhoer_tempo: bool,
    /// Schleife fürs Vorhören (Standard an, aber NUR für erkannte Loops aktiv)
    pub vorhoer_loop: bool,
    /// Vorhör-Lautstärke in dB
    pub vorhoer_db: f64,
    /// Ziele dieses Bilds (für das Ablegen von außen)
    ziele: Vec<(Rect, Ziel)>,
    /// Plugin wird aus diesem Plugin-Ordner gezogen (dann verschieben statt hinzufügen)
    plugin_aus: Option<String>,
    /// Ordner wird umbenannt: Ziel, Text, Fokus anfordern
    umbenennen: Option<(Ziel, String, bool)>,
    /// zuletzt gestartetes Vorhören: Datei, Quelle und Name (für Tempo-/Loop-Umschalter)
    zuletzt_vorgehoert: Option<(PathBuf, Quelle, String)>,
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
            plugins_gen: 0,
            bib: None,
            bib_fehler: None,
            baum: Vec::new(),
            suchbaum: Vec::new(),
            plugin_ordner: Vec::new(),
            schlagworte: Arc::new(SchlagwortIndex::default()),
            bib_stand: None,
            gelesen: None,
            auffrischen_noetig: false,
            scan_rx: None,
            auf: ["alle:instrumente", "alle:effekte"].into_iter().map(String::from).collect(),
            auf_gen: 0,
            baum_gen: 0,
            samples_cache: None,
            plugins_cache: None,
            gewaehlt: None,
            gewaehltes_sample: None,
            sichtbare_samples: Vec::new(),
            vorschau: BibVorschau::default(),
            dauern: HashMap::new(),
            dauern_takt: 0,
            dauer_tx: None,
            dauer_rx: None,
            vorhoer_tempo: true,
            vorhoer_loop: true,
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
    /// Die schmale Leiste (60 breit). Gibt `true` zurück, wenn der Inspektor-Knopf geklickt wurde.
    pub fn zeichnen(&mut self, ui: &mut egui::Ui, rect: Rect, inspektor_offen: bool) -> bool {
        let p = ui.painter().with_clip_rect(rect);
        let ppp = p.pixels_per_point();
        let mut y = rect.min.y + theme::abstand::XS;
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
                malen::hstrich(&p, cx - theme::abstand::L, cx + theme::abstand::L, y + theme::abstand::XXS, theme::hair());
                y += theme::abstand::L;
            }
            let r = malen::px_rect(Rect::from_center_size(pos2(cx, y + 18.0), vec2(40.0, 36.0)), ppp);
            let resp = ui.interact(r, Id::unique(("leiste", i)), if bald { Sense::hover() } else { Sense::click() });
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, !bald, name));
            let an = match ziel {
                Some(None) => self.offen.is_none(),
                Some(Some(l)) => self.offen == Some(l),
                None => false,
            };
            let z = theme::Zustand::von(&resp).an(an).aus(bald);
            let (bg, fg) = if an {
                (Some(if z.gedrueckt { theme::ctl_druck() } else if z.hover { theme::ctl_hover() } else { theme::ctl() }), theme::t_hi())
            } else if bald {
                (None, theme::t_aus())
            } else {
                theme::knopf_farben(theme::Knopf::Still, z)
            };
            if let Some(bg) = bg {
                p.rect_filled(r, theme::ecke_m(), bg);
            }
            malen::icon(&p, ic, r.center(), theme::ICON_L, fg);
            y += 36.0 + theme::abstand::XXS;
            let lb = if an { theme::t() } else if bald { theme::t_aus() } else if z.hover { theme::t_2() } else { theme::t_3() };
            p.text(pos2(cx, y + theme::abstand::S), Align2::CENTER_CENTER, name, theme::schrift(theme::FS_KLEIN), lb);
            y += theme::abstand::L + theme::abstand::M;
            if bald {
                resp.on_hover_text(format!("{name}: kommt in einem späteren Meilenstein"));
            } else if resp.clicked() {
                if let Some(Some(l)) = ziel {
                    self.offen = if self.offen == Some(l) { None } else { Some(l) };
                    self.suche.clear();
                    if matches!(self.offen, Some(Liste::Samples | Liste::Plugins)) {
                        self.auffrischen_noetig = true;
                    }
                } else {
                    self.offen = None;
                }
            }
        }
        // OSY-119: Inspektor-Umschalter unten in der schmalen Symbolleiste
        let mut insp_klick = false;
        let insp_y = (rect.max.y - 58.0).max(y + theme::abstand::M);
        if insp_y + 46.0 <= rect.max.y {
            malen::hstrich(&p, cx - theme::abstand::L, cx + theme::abstand::L, insp_y - theme::abstand::M, theme::hair());
            let r = malen::px_rect(Rect::from_center_size(pos2(cx, insp_y + 18.0), vec2(40.0, 36.0)), ppp);
            let resp = ui.interact(r, Id::unique("leiste-inspektor"), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, inspektor_offen, "Inspektor"));
            let z = theme::Zustand::von(&resp).an(inspektor_offen);
            let (bg, fg) = if inspektor_offen {
                (Some(if z.gedrueckt { theme::ctl_druck() } else if z.hover { theme::ctl_hover() } else { theme::ctl() }), theme::t_hi())
            } else {
                theme::knopf_farben(theme::Knopf::Still, z)
            };
            if let Some(bg) = bg {
                p.rect_filled(r, theme::ecke_m(), bg);
            }
            malen::icon(&p, Icon::Inspektor, r.center(), theme::ICON_L, fg);
            let lb = if inspektor_offen { theme::t() } else if z.hover { theme::t_2() } else { theme::t_3() };
            p.text(pos2(cx, r.max.y + theme::abstand::XXS + theme::abstand::S), Align2::CENTER_CENTER, "Inspektor", theme::schrift(theme::FS_KLEIN), lb);
            let tipp = format!("Inspektor ein/aus ({})", crate::tasten::text(crate::tasten::Taste::Inspektor));
            if resp.on_hover_text(tipp).clicked() {
                insp_klick = true;
            }
        }
        insp_klick
    }

    // ------------------------------------------------------------ Bibliothek

    /// Bibliothek öffnen (und beim ersten Mal anlegen), sofort synchron einlesen (Tests / direkte Nutzung).
    /// `None` = Standardort ([`bibliothek::standard_pfad`], überschreibbar mit `OSYNTH_BIBLIOTHEK`).
    pub fn bibliothek_oeffnen(&mut self, pfad: Option<&Path>) {
        self.bibliothek_oeffnen_intern(pfad, true);
    }

    /// Bibliothek beim Programmstart öffnen, ohne den Haupt-Thread mit einem rekursiven FS-/JSON-Scan
    /// zu blockieren: der erste Scan läuft erst asynchron im Hintergrund, sobald die Liste geöffnet wird.
    pub fn bibliothek_oeffnen_hintergrund(&mut self, pfad: Option<&Path>) {
        self.bibliothek_oeffnen_intern(pfad, false);
    }

    fn bibliothek_oeffnen_intern(&mut self, pfad: Option<&Path>, sofort: bool) {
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
        self.vorschau.leeren();
        self.dauern.clear();
        self.dauern_takt = 0;
        self.baum.clear();
        self.suchbaum.clear();
        self.plugin_ordner.clear();
        self.schlagworte = Arc::new(SchlagwortIndex::default());
        self.bib_stand = None;
        self.scan_rx = None;
        self.gelesen = None;
        self.auffrischen_noetig = true;
        self.baum_gen = self.baum_gen.wrapping_add(1);
        self.samples_cache = None;
        self.plugins_cache = None;
        if sofort {
            self.neu_lesen(true, None);
        }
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
        self.auf_gen = self.auf_gen.wrapping_add(1);
        self.neu_lesen(true, None);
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
        if self.offen.is_some() {
            self.neu_lesen(true, None);
        } else {
            self.auffrischen_noetig = true;
        }
        fehler
    }

    /// Meldet der Leiste, dass das Vorhören von außen (z. B. Esc oder Projektwechsel) gestoppt wurde.
    pub fn vorhoeren_gestoppt(&mut self) {
        self.zuletzt_vorgehoert = None;
    }

    /// Pfeiltasten ↑/↓ in der offenen Sample-Liste (Ableton/Logic): nächstes/voriges Sample
    /// wählen und direkt vorhören. Gibt `true` zurück, wenn die Taste verarbeitet wurde.
    pub fn navigieren(&mut self, schritt: i32, sitzung: &Sitzung, aktionen: &mut Vec<Aktion>) -> bool {
        if self.offen != Some(Liste::Samples) || self.sichtbare_samples.is_empty() {
            return false;
        }
        let aktuell = self
            .gewaehltes_sample
            .as_ref()
            .and_then(|(p, _, _)| self.sichtbare_samples.iter().position(|(x, _, _)| x == p));
        let neu_idx = match aktuell {
            Some(i) => (i as isize + schritt as isize).clamp(0, (self.sichtbare_samples.len() - 1) as isize) as usize,
            None => 0,
        };
        let (pfad, quelle, name) = self.sichtbare_samples[neu_idx].clone();
        self.gewaehlt = Some(format!("d:{}", pfad.display()));
        self.gewaehltes_sample = Some((pfad.clone(), quelle.clone(), name.clone()));
        self.vorhoeren_starten(&quelle, &pfad, &name, 0.0, sitzung, aktionen);
        true
    }

    /// Metadaten des gerade gewählten Samples (für Tests und Diagnose).
    pub fn gewaehltes_info(&mut self, sitzung: &Sitzung) -> Option<SampleInfo> {
        let (pfad, quelle, name) = self.gewaehltes_sample.clone()?;
        Some(self.sample_info_holen(&quelle, &pfad, &name, sitzung))
    }

    /// Aktualisiert den Bibliotheksbaum. `sofort = true` liest synchron (nach Nutzeraktion),
    /// `sofort = false` liest ausschließlich im Hintergrund und prüft vorher die Ordner-/Datei-mtimes,
    /// damit Tausende Dateien das Bild niemals anhalten und unveränderte Ordner kein Neulesen auslösen.
    fn neu_lesen(&mut self, sofort: bool, ctx: Option<&egui::Context>) {
        if let Some(rx) = &self.scan_rx {
            match rx.try_recv() {
                Ok(ScanAntwort::Unveraendert) => {
                    self.scan_rx = None;
                    self.gelesen = Some(Instant::now());
                }
                Ok(ScanAntwort::Aktualisiert { baum, plugins, schlagworte, stand }) => {
                    let mut geaendert = false;
                    if let Some(sw) = schlagworte {
                        self.schlagworte = sw;
                        geaendert = true;
                    }
                    if let Some((b, sb)) = baum {
                        self.baum = b;
                        self.suchbaum = sb;
                        geaendert = true;
                    } else if geaendert {
                        self.suchbaum = suchbaum_bauen(&self.baum, &self.schlagworte);
                    }
                    if let Some(pl) = plugins {
                        self.plugin_ordner = pl;
                        geaendert = true;
                    }
                    self.bib_stand = Some(stand);
                    self.scan_rx = None;
                    self.gelesen = Some(Instant::now());
                    if geaendert {
                        self.baum_gen = self.baum_gen.wrapping_add(1);
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.scan_rx = None;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
        let Some(b) = self.bib.clone() else { return };
        if sofort {
            let baum = b.ordner();
            let plugins = b.plugin_ordner();
            let schlagworte = Arc::new(b.schlagworte());
            let suchbaum = suchbaum_bauen(&baum, &schlagworte);
            let stand = stand_sammeln(&b, &baum);
            self.baum = baum;
            self.suchbaum = suchbaum;
            self.plugin_ordner = plugins;
            self.schlagworte = schlagworte;
            self.bib_stand = Some(stand);
            self.scan_rx = None;
            self.gelesen = Some(Instant::now());
            self.auffrischen_noetig = false;
            self.baum_gen = self.baum_gen.wrapping_add(1);
            return;
        }
        if self.scan_rx.is_some() {
            return;
        }
        let faellig = self.gelesen.is_none()
            || self.auffrischen_noetig
            || self.gelesen.is_some_and(|t| t.elapsed() >= NEU_LESEN);
        if !faellig {
            return;
        }
        self.auffrischen_noetig = false;
        let (tx, rx) = channel();
        let vorher_stand = self.bib_stand.clone();
        let vorher_sw = Arc::clone(&self.schlagworte);
        let ctx_clone = ctx.cloned();
        let _ = std::thread::Builder::new().name("osynth-bib-scan".into()).spawn(move || {
            let plugins_pfad = b.wurzel().join("Plugins.json");
            let sw_pfad = b.wurzel().join(crate::schlagworte::DATEI);
            if let Some(alt) = vorher_stand {
                let pl_neu = pfad_stand(&plugins_pfad);
                let sw_neu = pfad_stand(&sw_pfad);
                let ordner_gleich = alt.ordner.iter().all(|(p, st)| pfad_stand(p) == *st);
                if ordner_gleich && pl_neu == alt.plugins && sw_neu == alt.schlagworte {
                    let _ = tx.send(ScanAntwort::Unveraendert);
                    return;
                }
                let mut stand = alt;
                let plugins = if pl_neu != stand.plugins {
                    stand.plugins = pl_neu;
                    Some(b.plugin_ordner())
                } else {
                    None
                };
                let (schlagworte, sw_ref) = if sw_neu != stand.schlagworte {
                    stand.schlagworte = sw_neu;
                    let sw = Arc::new(b.schlagworte());
                    (Some(Arc::clone(&sw)), sw)
                } else {
                    (None, vorher_sw)
                };
                let baum = if !ordner_gleich {
                    let neu_baum = b.ordner();
                    let sb = suchbaum_bauen(&neu_baum, &sw_ref);
                    let mut neu_stand = stand_sammeln(&b, &neu_baum);
                    neu_stand.plugins = stand.plugins;
                    neu_stand.schlagworte = stand.schlagworte;
                    stand = neu_stand;
                    Some((neu_baum, sb))
                } else {
                    None
                };
                let _ = tx.send(ScanAntwort::Aktualisiert { baum, plugins, schlagworte, stand });
                if let Some(c) = ctx_clone {
                    c.request_repaint();
                }
                return;
            }
            let baum = b.ordner();
            let plugins = b.plugin_ordner();
            let schlagworte = Arc::new(b.schlagworte());
            let suchbaum = suchbaum_bauen(&baum, &schlagworte);
            let stand = stand_sammeln(&b, &baum);
            let _ = tx.send(ScanAntwort::Aktualisiert {
                baum: Some((baum, suchbaum)),
                plugins: Some(plugins),
                schlagworte: Some(schlagworte),
                stand,
            });
            if let Some(c) = ctx_clone {
                c.request_repaint();
            }
        });
        self.scan_rx = Some(rx);
    }

    fn eintrag_fuer(&self, pfad: &Path) -> Option<&SampleEintrag> {
        let rel = self.bib.as_ref()?.rel_pfad(pfad)?;
        self.schlagworte.eintrag(&rel)
    }

    fn dauer_eintragen(&mut self, pfad: PathBuf, wert: Option<f64>) {
        self.dauern_takt += 1;
        self.dauern.insert(pfad, (wert, self.dauern_takt));
        if self.dauern.len() > MAX_DAUERN {
            let mut eintraege: Vec<(u64, PathBuf)> = self.dauern.iter().map(|(k, (_, t))| (*t, k.clone())).collect();
            let entfernen = (self.dauern.len() - MAX_DAUERN + MAX_DAUERN / 4).min(eintraege.len());
            if entfernen > 0 {
                eintraege.select_nth_unstable_by_key(entfernen - 1, |(t, _)| *t);
                for (_, k) in eintraege.into_iter().take(entfernen) {
                    self.dauern.remove(&k);
                }
            }
        }
    }

    fn dauer(&mut self, pfad: &Path, ctx: &egui::Context) -> Option<f64> {
        if let Some((d, t)) = self.dauern.get_mut(pfad) {
            let res = *d;
            self.dauern_takt += 1;
            *t = self.dauern_takt;
            return res;
        }
        if let Some(d) = self.eintrag_fuer(pfad).and_then(|e| e.dauer_s) {
            self.dauer_eintragen(pfad.to_path_buf(), Some(d));
            return Some(d);
        }
        if self.dauer_tx.is_none() {
            let (tx, rx) = channel::<PathBuf>();
            let (etx, erx) = channel();
            let c = ctx.clone();
            let _ = std::thread::Builder::new().name("osynth-dauern".into()).spawn(move || {
                while let Ok(p) = rx.recv() {
                    let d = sample_info::schnelle_dauer(&p);
                    if etx.send((p, d)).is_err() {
                        break;
                    }
                    c.request_repaint();
                }
            });
            self.dauer_tx = Some(tx);
            self.dauer_rx = Some(erx);
        }
        self.dauer_eintragen(pfad.to_path_buf(), None);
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
        self.vorschau.abholen();
        if let Some(rx) = &self.dauer_rx {
            let fertig: Vec<(PathBuf, Option<f64>)> = rx.try_iter().collect();
            for (p, d) in fertig {
                self.dauer_eintragen(p, d);
            }
        }
        self.neu_lesen(false, Some(&ctx));
        self.ziele.clear();
        let p = ui.painter().with_clip_rect(rect);
        let ppp = p.pixels_per_point();
        p.rect_filled(rect, theme::ecke_l(), theme::panel());
        let kopf = Rect::from_min_size(rect.min, vec2(rect.width(), theme::WERKZEUG_H));
        p.rect_filled(kopf, 0.0, theme::head());
        malen::hstrich(&p, kopf.min.x, kopf.max.x, kopf.max.y - theme::linie(ppp), theme::line());
        let titel = match l {
            Liste::Samples => "Samples",
            Liste::Plugins => "Plugins",
            Liste::Steps => "Steps",
            Liste::Drummer => "Drummer",
        };
        p.text(pos2(rect.min.x + theme::abstand::L, kopf.center().y), Align2::LEFT_CENTER, titel, theme::schrift_semibold(theme::FS_BASIS), theme::t_hi());
        let mut taten = Vec::new();
        if self.bib.is_some() {
            let seg = Segment { icon: Some(Icon::Plus), text: Some("Ordner".into()), tipp: Some("Neuer Ordner".into()), ..Default::default() };
            let b = malen::grp_breite(&p, GrpArt::Klein, std::slice::from_ref(&seg));
            let (rs, _) = malen::grp(ui, Id::unique(("leiste-ordner-neu", titel)), pos2(rect.max.x - theme::abstand::L - b, kopf.center().y), GrpArt::Klein, &[seg]);
            if rs[0].clicked() {
                taten.push(Tat::OrdnerNeu(None));
            }
        }
        // Suche (einheitliches Eingabefeld mit Löschen-Kreuz)
        let sr = Rect::from_min_size(pos2(rect.min.x + theme::abstand::L, kopf.max.y + theme::abstand::M), vec2(rect.width() - 2.0 * theme::abstand::L, theme::H_M));
        let such_hinweis = if l == Liste::Samples && !self.schlagworte.ist_leer() { "Suchen (Name, BPM, Tonart, Pack) …" } else { "Suchen …" };
        malen::eingabefeld(ui, sr, Id::unique(("leiste-suche", titel)), &mut self.suche, such_hinweis, theme::schrift(theme::FS_TEXT), true);
        let suche = self.suche.trim().to_lowercase();

        let fuss = (l == Liste::Samples).then(|| Rect::from_min_max(pos2(rect.min.x, rect.max.y - FUSS_H), rect.max));
        let vorschau_r = if l == Liste::Samples && self.gewaehltes_sample.is_some() {
            fuss.map(|f| Rect::from_min_max(pos2(rect.min.x, f.min.y - VORSCHAU_H), pos2(rect.max.x, f.min.y)))
        } else {
            None
        };
        let unten = vorschau_r.map(|v| v.min.y).or_else(|| fuss.map(|f| f.min.y)).unwrap_or(rect.max.y - theme::abstand::S);
        let inhalt = Rect::from_min_max(pos2(rect.min.x + theme::linie(ppp), sr.max.y + theme::abstand::S), pos2(rect.max.x - theme::linie(ppp), unten));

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
                self.plugins_gen = self.plugins_gen.wrapping_add(1);
            }
        }

        let (zeilen, hat_hinweis) = match l {
            Liste::Samples => self.zeilen_samples_gecacht(sitzung, &suche),
            Liste::Plugins => self.zeilen_plugins_gecacht(&suche),
            Liste::Steps | Liste::Drummer => (Rc::new(Vec::new()), false),
        };
        let gezogen = egui::DragAndDrop::payload::<Ziehgut>(&ctx);
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(inhalt).layout(egui::Layout::top_down(egui::Align::Min)));
        kind.set_clip_rect(inhalt);
        let scroll = egui::ScrollArea::vertical().id_salt(("leiste-liste", titel)).auto_shrink([false, false]);
        if hat_hinweis {
            scroll.show(&mut kind, |ui| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                for z in zeilen.iter() {
                    if let ZArt::Datei { pfad, .. } = &z.art {
                        self.dauer(pfad, &ctx);
                    }
                    self.zeile(ui, z, status, gezogen.as_deref(), extern_pos, inhalt, &mut taten);
                }
                ui.add_space(theme::abstand::M);
            });
        } else {
            // Sichtbereichs-Culling: auch bei Tausenden Dateien nur sichtbare Zeilen zeichnen und
            // nur für diese Längen nachladen.
            scroll.show_rows(&mut kind, ZEILE_H, zeilen.len(), |ui, bereich| {
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                for z in &zeilen[bereich] {
                    if let ZArt::Datei { pfad, .. } = &z.art {
                        self.dauer(pfad, &ctx);
                    }
                    self.zeile(ui, z, status, gezogen.as_deref(), extern_pos, inhalt, &mut taten);
                }
            });
        }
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
            let b = malen::textbreite(&lp, &name, theme::schrift_medium(theme::FS_TEXT)) + 2.0 * theme::abstand::M;
            let r = malen::px_rect(Rect::from_min_size(m + vec2(theme::abstand::L, theme::abstand::M), vec2(b, theme::H_M)), ppp);
            lp.rect_filled(r, theme::ecke_m(), theme::head());
            malen::rahmen(&lp, r, theme::RADIUS_M, theme::fenster_rand());
            lp.text(pos2(r.min.x + theme::abstand::M, r.center().y), Align2::LEFT_CENTER, name, theme::schrift_medium(theme::FS_TEXT), theme::t_hi());
        }
        if gezogen.is_none() && !ctx.input(|i| i.pointer.any_down()) {
            self.plugin_aus = None;
        }
        // Wellenform-Vorschau des gewählten Samples (Ableton/Logic)
        if let Some(vr) = vorschau_r {
            self.vorschau_kasten(ui, vr, status, sitzung, aktionen);
        }
        if let Some(f) = fuss {
            self.fuss(ui, f, status, sitzung, aktionen);
        }
        malen::panel_rand(&p, rect);
        for t in taten {
            self.ausfuehren(t, sitzung, status, aktionen);
        }
    }

    fn zeilen_samples_gecacht(&mut self, sitzung: &Sitzung, suche: &str) -> (Rc<Vec<ZSpec>>, bool) {
        let projekt_sig = projekt_samples_sig(sitzung);
        let scan_laeuft_leer = self.suchbaum.is_empty() && self.scan_rx.is_some() && self.gelesen.is_none();
        if let Some(c) = &self.samples_cache
            && c.key.suche == suche
            && c.key.auf_gen == self.auf_gen
            && c.key.baum_gen == self.baum_gen
            && c.key.projekt_sig == projekt_sig
            && c.key.scan_laeuft_leer == scan_laeuft_leer
        {
            return (Rc::clone(&c.zeilen), c.hat_hinweis);
        }
        let v = self.zeilen_samples(sitzung, suche, scan_laeuft_leer);
        let hat_hinweis = v.iter().any(|z| matches!(z.art, ZArt::Hinweis(_)));
        self.sichtbare_samples = v
            .iter()
            .filter_map(|z| match &z.art {
                ZArt::Datei { pfad, quelle, name } => Some((pfad.clone(), quelle.clone(), name.clone())),
                _ => None,
            })
            .collect();
        let zeilen = Rc::new(v);
        self.samples_cache = Some(SamplesCache {
            key: SamplesCacheKey {
                suche: suche.to_string(),
                auf_gen: self.auf_gen,
                baum_gen: self.baum_gen,
                projekt_sig,
                scan_laeuft_leer,
            },
            zeilen: Rc::clone(&zeilen),
            hat_hinweis,
        });
        (zeilen, hat_hinweis)
    }

    fn zeilen_plugins_gecacht(&mut self, suche: &str) -> (Rc<Vec<ZSpec>>, bool) {
        if let Some(c) = &self.plugins_cache
            && c.key.suche == suche
            && c.key.auf_gen == self.auf_gen
            && c.key.baum_gen == self.baum_gen
            && c.key.plugins_gen == self.plugins_gen
        {
            return (Rc::clone(&c.zeilen), c.hat_hinweis);
        }
        let v = self.zeilen_plugins(suche);
        let hat_hinweis = v.iter().any(|z| matches!(z.art, ZArt::Hinweis(_)));
        let zeilen = Rc::new(v);
        self.plugins_cache = Some(PluginsCache {
            key: PluginsCacheKey {
                suche: suche.to_string(),
                auf_gen: self.auf_gen,
                baum_gen: self.baum_gen,
                plugins_gen: self.plugins_gen,
            },
            zeilen: Rc::clone(&zeilen),
            hat_hinweis,
        });
        (zeilen, hat_hinweis)
    }

    fn zeilen_samples(&self, sitzung: &Sitzung, suche: &str, scan_laeuft_leer: bool) -> Vec<ZSpec> {
        let suchwoerter: Vec<&str> = suche.split_whitespace().collect();
        let passt_name = |name: &str| {
            if suchwoerter.is_empty() {
                return true;
            }
            let klein = name.to_lowercase();
            suchwoerter.iter().all(|w| klein.contains(w))
        };
        let mut v = Vec::new();
        // Projekt: O(S) Dedup per HashSet statt O(S^2)
        let mut gesehen_ids: HashSet<&osynth_modell::Inhalt> = HashSet::new();
        let mut gesehen: Vec<&SampleVerweis> = Vec::new();
        for (_, s) in sitzung.projekt.samples() {
            if gesehen_ids.insert(&s.inhalt) {
                gesehen.push(s);
            }
        }
        gesehen.sort_by_key(|s| s.datei.to_lowercase());
        v.push(ZSpec { tiefe: 0, art: ZArt::Abschnitt("Projekt") });
        let treffer: Vec<&SampleVerweis> = gesehen.iter().copied().filter(|s| passt_name(&s.datei)).collect();
        let offen = self.auf.contains("projekt") || (!suchwoerter.is_empty() && !treffer.is_empty());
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
        if scan_laeuft_leer {
            v.push(ZSpec { tiefe: 0, art: ZArt::Hinweis("Bibliothek wird eingelesen …".into()) });
            return v;
        }
        for o in &self.suchbaum {
            suchordner_zeilen(o, 0, &suchwoerter, &self.auf, &mut v);
        }
        v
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
        let x_einzug = theme::abstand::L + z.tiefe as f32 * EINZUG;
        let ppp = ui.ctx().pixels_per_point();
        match &z.art {
            ZArt::Abschnitt(t) => {
                let (r, resp) = ui.allocate_exact_size(vec2(breite, ZEILE_H), Sense::click());
                malen::abschnittstitel(ui.painter(), pos2(r.min.x + theme::abstand::L, r.max.y - theme::abstand::M), Align2::LEFT_CENTER, t);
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
                ui.add_space(theme::abstand::XS);
                ui.horizontal_wrapped(|ui| {
                    ui.add_space(x_einzug);
                    ui.set_max_width(breite - x_einzug - theme::abstand::L);
                    ui.label(egui::RichText::new(t).font(theme::schrift(theme::FS_TEXT)).color(theme::t_3()));
                });
                ui.add_space(theme::abstand::S);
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
                let zst = theme::Zustand::von(&resp);
                let pill = r.shrink2(vec2(theme::abstand::XS, 0.0));
                if hinweis.is_some() {
                    let rr = malen::px_rect(pill, ppp);
                    p.rect_filled(rr, theme::ecke_m(), theme::deckend(theme::akzent(), 0.14));
                    p.rect_stroke(rr, theme::ecke_m(), theme::strich_stark(ppp, theme::akzent()), StrokeKind::Inside);
                } else if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, zst) {
                    p.rect_filled(pill, theme::ecke_m(), bg);
                }
                dreieck(p, pos2(r.min.x + x_einzug + theme::abstand::XS, r.center().y), *offen, theme::t_2());
                ordner_icon(p, pos2(r.min.x + x_einzug + 16.0, r.center().y), if hinweis.is_some() { theme::akzent() } else { theme::t_3() });
                let name_r = Rect::from_min_max(pos2(r.min.x + x_einzug + 38.0, r.min.y), pos2(r.max.x - 44.0, r.max.y));
                let umbenennen = match (&self.umbenennen, ziel) {
                    (Some((zu, _, _)), Some(zl)) => zu == zl,
                    _ => false,
                };
                if umbenennen {
                    self.umbenennen_feld(ui, name_r.expand2(vec2(theme::abstand::S, -theme::abstand::XXS)), taten);
                } else {
                    let p = ui.painter();
                    widgets::text_gekuerzt(p, name_r, Align2::LEFT_CENTER, name, theme::schrift(theme::FS_TEXT), if zst.hover { theme::t_hi() } else { theme::t() });
                    let neben = hinweis.map(String::from).unwrap_or_else(|| if *anzahl > 0 { anzahl.to_string() } else { String::new() });
                    p.text(pos2(r.max.x - theme::abstand::L, r.center().y), Align2::RIGHT_CENTER, neben, theme::schrift(theme::FS_NEBEN), if hinweis.is_some() { theme::akzent() } else { theme::t_3() });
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
                let zst = theme::Zustand::von(&resp).an(gewaehlt);
                let pill = r.shrink2(vec2(theme::abstand::XS, 0.0));
                let (bg_opt, fg) = theme::knopf_farben(theme::Knopf::Still, zst);
                if let Some(bg) = bg_opt {
                    p.rect_filled(pill, theme::ecke_m(), bg);
                }
                let icon_f = if spielt {
                    theme::green()
                } else if gewaehlt {
                    fg.gamma_multiply(0.84)
                } else {
                    theme::t_2()
                };
                welle(p, pos2(r.min.x + x_einzug + theme::abstand::M, r.center().y), icon_f);
                let neben = match self.dauern.get(pfad).and_then(|(d, _)| *d) {
                    Some(d) => dauer_text(d),
                    None => String::new(),
                };
                let nb = malen::textbreite(p, &neben, theme::schrift(theme::FS_NEBEN));
                let name_r = Rect::from_min_max(pos2(r.min.x + x_einzug + theme::abstand::XXL, r.min.y), pos2(r.max.x - nb - theme::abstand::L - theme::abstand::M, r.max.y));
                let name_f = if gewaehlt {
                    fg
                } else if zst.hover {
                    theme::t_hi()
                } else {
                    theme::t()
                };
                let neben_f = if gewaehlt { fg.gamma_multiply(0.75) } else { theme::t_3() };
                widgets::text_gekuerzt(p, name_r, Align2::LEFT_CENTER, name, theme::schrift(theme::FS_TEXT), name_f);
                p.text(pos2(r.max.x - theme::abstand::L, r.center().y), Align2::RIGHT_CENTER, neben, theme::schrift(theme::FS_NEBEN), neben_f);
                match quelle {
                    Quelle::Projekt(s) => resp.dnd_set_drag_payload(Ziehgut::Sample(s.clone())),
                    Quelle::Bibliothek(p) => resp.dnd_set_drag_payload(Ziehgut::Datei(p.clone())),
                }
                if resp.clicked() {
                    taten.push(Tat::Waehlen(schluessel));
                    taten.push(Tat::Vorhoeren(quelle.clone(), pfad.clone(), name.clone(), 0.0));
                }
            }
            ZArt::Plugin { info, id, ordner } => {
                let (r, resp) = ui.allocate_exact_size(vec2(breite, ZEILE_H), if info.is_some() { Sense::click_and_drag() } else { Sense::click() });
                let name = info.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| id.clone());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
                let schluessel = format!("pl:{}:{id}", ordner.as_deref().unwrap_or(""));
                let gewaehlt = self.gewaehlt.as_deref() == Some(schluessel.as_str());
                let p = ui.painter();
                let zst = theme::Zustand::von(&resp).an(gewaehlt);
                let pill = r.shrink2(vec2(theme::abstand::XS, 0.0));
                let (bg_opt, fg) = theme::knopf_farben(theme::Knopf::Still, zst);
                if let Some(bg) = bg_opt {
                    p.rect_filled(pill, theme::ecke_m(), bg);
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
                let icon_f = if gewaehlt {
                    if info.is_some() { fg.gamma_multiply(0.84) } else { fg.gamma_multiply(0.6) }
                } else if info.is_some() {
                    theme::t_2()
                } else {
                    theme::t_3()
                };
                malen::icon(p, ic, pos2(r.min.x + x_einzug + theme::abstand::M, r.center().y), theme::ICON_M, icon_f);
                // zu lang („Native Instruments · VST3“): nur das Format
                let neben = match info {
                    Some(i) if malen::textbreite(p, &neben, theme::schrift(theme::FS_NEBEN)) > 110.0 => {
                        let fmt = if i.format == osynth_modell::PluginFormat::Clap { "CLAP" } else { "VST3" };
                        if i.yabridge { format!("{fmt} · Wine") } else { fmt.to_string() }
                    }
                    _ => neben,
                };
                let nb = malen::textbreite(p, &neben, theme::schrift(theme::FS_NEBEN)).min(110.0);
                let name_r = Rect::from_min_max(pos2(r.min.x + x_einzug + theme::abstand::XXL, r.min.y), pos2(r.max.x - nb - theme::abstand::L - theme::abstand::M, r.max.y));
                let text_f = if gewaehlt {
                    if info.is_some() { fg } else { fg.gamma_multiply(0.72) }
                } else if info.is_none() {
                    theme::t_3()
                } else if zst.hover {
                    theme::t_hi()
                } else {
                    theme::t()
                };
                let neben_f = if gewaehlt { fg.gamma_multiply(0.75) } else { theme::t_3() };
                widgets::text_gekuerzt(p, name_r, Align2::LEFT_CENTER, &name, theme::schrift(theme::FS_TEXT), text_f);
                widgets::text_gekuerzt(p, Rect::from_min_max(pos2(r.max.x - nb - theme::abstand::L, r.min.y), pos2(r.max.x - theme::abstand::L, r.max.y)), Align2::RIGHT_CENTER, &neben, theme::schrift(theme::FS_NEBEN), neben_f);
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

    // ------------------------------------------------------------ Wellenform-Vorschau

    /// Wellenform-Kasten über der Fußzeile (Ableton / Logic): Name, Loop/One-Shot-Marke,
    /// interaktive Wellenform mit Abspielzeiger, Länge, BPM und Tonart.
    fn vorschau_kasten(&mut self, ui: &mut egui::Ui, v: Rect, status: &Status, sitzung: &Sitzung, aktionen: &mut Vec<Aktion>) {
        let Some((pfad, quelle, name)) = self.gewaehltes_sample.clone() else { return };
        let eintrag = self.eintrag_fuer(&pfad).cloned();
        let anzeigename = match &quelle {
            Quelle::Projekt(s) => Some(s.datei.as_str()),
            Quelle::Bibliothek(_) => None,
        };
        let ctx = ui.ctx().clone();
        let (welle_opt, info, fehler) = match self.vorschau.holen(&pfad, anzeigename, eintrag.as_ref(), &ctx) {
            Some(d) => (d.welle.clone(), d.info.clone(), d.fehler.clone()),
            None => {
                let info = self.vorschau.info_sofort(&pfad, anzeigename, eintrag.as_ref());
                (None, info, None)
            }
        };
        // Projekt-Clip-Tempo berücksichtigen (falls Projekt-Sample)
        let info = self.projekt_tempo_ergaenzen(&quelle, info, sitzung);

        let spielt = status.vorhoeren.as_deref() == Some(pfad.as_path());
        if spielt {
            ctx.request_repaint_after(Duration::from_millis(25));
        }

        let p = ui.painter().with_clip_rect(v);
        let ppp = p.pixels_per_point();
        p.rect_filled(v, 0.0, theme::head());
        malen::hstrich(&p, v.min.x, v.max.x, v.min.y, theme::line());

        let links = v.min.x + theme::abstand::L;
        let rechts = v.max.x - theme::abstand::L;

        // 1. Kopfzeile: Dateiname links, Loop/One-Shot-Marke rechts
        let art_text = if info.ist_loop { "Loop" } else { "One-Shot" };
        let art_f = theme::schrift_medium(theme::FS_KLEIN);
        let art_b = malen::textbreite(&p, art_text, art_f.clone()) + 2.0 * theme::abstand::S;
        let kopf_y = v.min.y + theme::abstand::XS + 9.0;
        let art_r = malen::px_rect(Rect::from_min_size(pos2(rechts - art_b, kopf_y - 8.0), vec2(art_b, 16.0)), ppp);
        if info.ist_loop {
            p.rect_filled(art_r, theme::ecke_s(), theme::deckend(theme::akzent(), 0.16));
            p.text(art_r.center(), Align2::CENTER_CENTER, art_text, art_f, theme::akzent());
        } else {
            p.text(pos2(rechts, kopf_y), Align2::RIGHT_CENTER, art_text, theme::schrift(theme::FS_KLEIN), theme::t_3());
        }
        let name_r = Rect::from_min_max(pos2(links, v.min.y + theme::abstand::XS), pos2(art_r.min.x - theme::abstand::S, v.min.y + theme::abstand::XS + 18.0));
        widgets::text_gekuerzt(&p, name_r, Align2::LEFT_CENTER, &name, theme::schrift_medium(theme::FS_NEBEN), if spielt { theme::t_hi() } else { theme::t() });

        // 2. Wellenform-Fläche (klickbar zum Anspringen)
        let wr = malen::px_rect(Rect::from_min_size(pos2(links, v.min.y + 24.0), vec2(rechts - links, WELLE_H)), ppp);
        let resp = ui.interact(wr, Id::unique("leiste-vorschau-welle"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Wellenform {name}")));
        let resp = resp.on_hover_text("Klick in die Wellenform: ab dieser Stelle vorhören").on_hover_cursor(egui::CursorIcon::PointingHand);

        let wp = ui.painter().with_clip_rect(wr);
        wp.rect_filled(wr, theme::ecke_m(), theme::well());
        malen::hstrich(&wp, wr.min.x, wr.max.x, wr.center().y, theme::hair());

        // Dezentes Schlag-/Taktraster in der Welle bei erkannten Loops
        if info.ist_loop
            && let Some(schlaege) = info.schlaege
            && schlaege >= 2.0
        {
            let ganz = schlaege.round() as usize;
            if ganz > 1 && ganz <= 64 {
                for s in 1..ganz {
                    let x = wr.min.x + wr.width() * (s as f32 / ganz as f32);
                    let farbe = if s % 4 == 0 { theme::raster_takt() } else { theme::raster_schlag() };
                    malen::vstrich(&wp, x, wr.min.y + theme::abstand::XXS, wr.max.y - theme::abstand::XXS, farbe);
                }
            }
        }

        let fortschritt = if spielt { status.vorhoer_pos } else { None };
        let wartet = spielt && status.vorhoer_wartet;

        if let Some(u) = &welle_opt {
            wellenform_vorschau(&wp, wr, u, fortschritt, spielt);
        } else if fehler.is_some() {
            wp.text(wr.center(), Align2::CENTER_CENTER, "Vorschau nicht lesbar", theme::schrift(theme::FS_KLEIN), theme::red());
        } else {
            wp.text(wr.center(), Align2::CENTER_CENTER, "Wellenform lädt …", theme::schrift(theme::FS_KLEIN), theme::t_3());
        }

        // Abspielzeiger oder Warte-Hinweis fürs Taktraster
        if let Some(pos) = fortschritt {
            let x = wr.min.x + wr.width() * pos.clamp(0.0, 1.0);
            wp.line_segment([pos2(x, wr.min.y + 1.0), pos2(x, wr.max.y - 1.0)], theme::strich_stark(ppp, theme::t_hi()));
        } else if wartet {
            let hinweis = "Wartet auf Takt";
            let hb = malen::textbreite(&wp, hinweis, theme::schrift_medium(theme::FS_KLEIN)) + 2.0 * theme::abstand::S;
            let hr = malen::px_rect(Rect::from_center_size(wr.center(), vec2(hb, theme::H_XS)), ppp);
            wp.rect_filled(hr, theme::ecke_s(), theme::deckend(theme::well(), 0.88));
            wp.rect_stroke(hr, theme::ecke_s(), theme::strich(ppp, theme::akzent()), StrokeKind::Inside);
            wp.text(hr.center(), Align2::CENTER_CENTER, hinweis, theme::schrift_medium(theme::FS_KLEIN), theme::akzent());
        }

        wp.rect_stroke(wr, theme::ecke_m(), theme::strich(ppp, if spielt { theme::green() } else { theme::line() }), StrokeKind::Inside);

        if resp.clicked()
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let anteil = ((pos.x - wr.min.x) / wr.width().max(1.0)).clamp(0.0, 0.98) as f64;
            self.vorhoeren_starten(&quelle, &pfad, &name, anteil, sitzung, aktionen);
        }

        // 3. Metadaten-Zeile unter der Wellenform: Länge · Takte · BPM · Tonart (und Ziel-Tempo)
        let meta_y = wr.max.y + theme::abstand::S + 6.0;
        let mut teile = Vec::new();
        if info.dauer_s > 0.0 {
            teile.push(dauer_text(info.dauer_s));
        }
        if info.ist_loop
            && let Some(t) = info.takte
        {
            if (t - 0.5).abs() < 0.01 {
                teile.push("½ Takt".into());
            } else {
                let g = t.round() as u32;
                teile.push(if g == 1 { "1 Takt".into() } else { format!("{g} Takte") });
            }
        }
        if let Some(bpm) = info.bpm {
            let text = if (bpm - bpm.round()).abs() < 0.05 { format!("{} BPM", bpm.round() as u32) } else { format!("{} BPM", theme::zahl(bpm, 1)) };
            teile.push(text);
        }
        if let Some(tonart) = &info.tonart {
            teile.push(tonart.clone());
        }
        let meta = teile.join(" · ");
        let ziel_text = if info.ist_loop && self.vorhoer_tempo {
            let proj_bpm = sitzung.projekt.zeitkarte().tempo_bei(status.position.max(0.0));
            if info.bpm.is_some_and(|b| (b - proj_bpm).abs() >= 0.5) {
                Some(format!("→ {}", proj_bpm.round() as u32))
            } else {
                None
            }
        } else {
            None
        };
        let ziel_b = ziel_text.as_deref().map(|z| malen::textbreite(&p, z, theme::schrift_medium(theme::FS_KLEIN)) + theme::abstand::S).unwrap_or(0.0);
        let meta_r = Rect::from_min_max(pos2(links, wr.max.y + theme::abstand::XS), pos2(rechts - ziel_b, v.max.y - theme::abstand::XXS));
        widgets::text_gekuerzt(&p, meta_r, Align2::LEFT_CENTER, &meta, theme::schrift(theme::FS_KLEIN), theme::t_2());
        if let Some(zt) = ziel_text {
            p.text(pos2(rechts, meta_y), Align2::RIGHT_CENTER, zt, theme::schrift_medium(theme::FS_KLEIN), if spielt { theme::green() } else { theme::akzent() });
        }
    }

    /// Fußzeile: Play/Stop, Loop (nur für erkannte Loops), Takt-Sync und Vorhör-Lautstärke.
    fn fuss(&mut self, ui: &mut egui::Ui, f: Rect, status: &Status, sitzung: &Sitzung, aktionen: &mut Vec<Aktion>) {
        let p = ui.painter().with_clip_rect(f);
        let ppp = p.pixels_per_point();
        p.rect_filled(f, 0.0, theme::head());
        malen::hstrich(&p, f.min.x, f.max.x, f.min.y, theme::line());
        let cy = f.center().y;

        let gewaehlt = self.gewaehltes_sample.clone();
        let spielt = status.vorhoeren.is_some();
        let info = gewaehlt.as_ref().map(|(pfad, q, name)| self.sample_info_holen(q, pfad, name, sitzung));
        let ist_loop = info.as_ref().is_some_and(|i| i.ist_loop);

        let amber = Some((theme::akzent(), theme::akzent_text()));
        let play_seg = Segment {
            icon: Some(if spielt { Icon::Stop } else { Icon::Play }),
            an: spielt,
            farbe: Some(if spielt { theme::green() } else { theme::t() }),
            an_flaeche: Some((theme::ctl_hi(), theme::green())),
            aus: !spielt && gewaehlt.is_none(),
            tipp: Some(if spielt { "Vorhören stoppen (Esc)".into() } else { "Gewähltes Sample vorhören".into() }),
            ..Default::default()
        };
        let loop_seg = Segment {
            icon: Some(Icon::Loop),
            text: Some("Loop".into()),
            an: ist_loop && self.vorhoer_loop,
            an_flaeche: amber,
            aus: !ist_loop,
            tipp: Some(if ist_loop {
                "Loop-Wiedergabe beim Vorhören an/aus".into()
            } else {
                "Loopen ist nur für erkannte Loops aktiv".into()
            }),
            ..Default::default()
        };
        let takt_seg = Segment {
            icon: Some(Icon::Grid),
            text: Some("Takt".into()),
            an: self.vorhoer_tempo,
            an_flaeche: amber,
            tipp: Some("Loops im Projekttempo und Raster mitspielen (One-Shots unverändert)".into()),
            ..Default::default()
        };
        let (rs, _) = malen::grp(ui, Id::unique("leiste-vorhoeren-grp"), pos2(f.min.x + theme::abstand::L, cy), GrpArt::Klein, &[play_seg, loop_seg, takt_seg]);
        if rs[0].clicked() {
            if spielt {
                aktionen.push(Aktion::Engine(Befehl::VorhoerenStopp));
                self.zuletzt_vorgehoert = None;
            } else if let Some((pfad, q, name)) = gewaehlt.clone() {
                self.vorhoeren_starten(&q, &pfad, &name, 0.0, sitzung, aktionen);
            }
        }
        if rs[1].clicked() && ist_loop {
            self.vorhoer_loop = !self.vorhoer_loop;
            if spielt {
                aktionen.push(Aktion::Engine(Befehl::VorhoerLoop(self.vorhoer_loop)));
            }
        }
        if rs[2].clicked() {
            self.vorhoer_tempo = !self.vorhoer_tempo;
            // läuft gerade etwas, mit der neuen Einstellung neu anspielen
            if let Some((pfad, q, name)) = self.zuletzt_vorgehoert.clone()
                && status.vorhoeren.as_deref() == Some(pfad.as_path())
            {
                self.vorhoeren_starten(&q, &pfad, &name, 0.0, sitzung, aktionen);
            }
        }

        // Lautstärke: feste Breite für „−48 dB“, gleiche Höhe (H_M) wie die Knopfgruppe
        let wert = format!("{} dB", theme::zahl(self.vorhoer_db.round(), 0));
        let wb = (malen::textbreite(&p, "−48 dB", theme::schrift_medium(theme::FS_TEXT)) + 2.0 * theme::abstand::M).round().max(56.0);
        let wr = malen::px_rect(Rect::from_min_size(pos2(f.max.x - theme::abstand::L - wb, cy - theme::H_M / 2.0), vec2(wb, theme::H_M)), ppp);
        let resp = ui.interact(wr, Id::unique("leiste-vorhoeren-pegel"), Sense::click_and_drag());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, true, format!("Vorhör-Lautstärke {wert}")));
        let resp = resp.on_hover_text("Vorhör-Lautstärke: ziehen oder Mausrad, Doppelklick = −12 dB").on_hover_cursor(egui::CursorIcon::ResizeVertical);
        let wz = theme::Zustand::von(&resp).an(resp.dragged());
        let (wbg, wfg) = theme::knopf_farben(theme::Knopf::Normal, wz);
        p.rect_filled(wr, theme::ecke_m(), wbg.unwrap_or(theme::ctl()));
        p.text(wr.center(), Align2::CENTER_CENTER, &wert, theme::schrift_medium(theme::FS_TEXT), wfg);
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

    fn projekt_tempo_ergaenzen(&self, q: &Quelle, mut info: SampleInfo, sitzung: &Sitzung) -> SampleInfo {
        if let Quelle::Projekt(s) = q {
            let vorbild = sitzung.projekt.spuren.iter().flat_map(|sp| sp.clips.iter()).find_map(|c| match &c.inhalt {
                ClipInhalt::Audio(a) if a.sample.inhalt == s.inhalt => a.quell_tempo,
                _ => None,
            });
            if let Some(qt) = vorbild {
                info.bpm = Some(qt);
                if let Some((t, sch)) = sample_info::passt_takte(qt, info.dauer_s, 0.14) {
                    info.ist_loop = true;
                    info.takte = Some(t);
                    info.schlaege = Some(sch);
                }
            }
        }
        info
    }

    fn sample_info_holen(&mut self, q: &Quelle, pfad: &Path, name: &str, sitzung: &Sitzung) -> SampleInfo {
        let eintrag = self.eintrag_fuer(pfad).cloned();
        let anzeigename = match q {
            Quelle::Projekt(_) => Some(name),
            Quelle::Bibliothek(_) => None,
        };
        let info = self.vorschau.info_sofort(pfad, anzeigename, eintrag.as_ref());
        self.projekt_tempo_ergaenzen(q, info, sitzung)
    }

    /// Startet das Vorhören eines Samples mit den passenden Loop-, Tempo- und Modus-Werten.
    /// One-Shots spielen immer unverändert (kein Stretch, kein Loop, kein Warten aufs Raster).
    fn vorhoeren_starten(&mut self, q: &Quelle, pfad: &Path, name: &str, start_anteil: f64, sitzung: &Sitzung, aktionen: &mut Vec<Aktion>) {
        let info = self.sample_info_holen(q, pfad, name, sitzung);
        let ist_loop = info.ist_loop;
        let quell_tempo = if ist_loop && self.vorhoer_tempo { info.bpm } else { None };
        let loop_an = ist_loop && self.vorhoer_loop;
        let im_takt = ist_loop && self.vorhoer_tempo;
        let modus = if ist_loop && info.ist_drums { VorhoerModus::Rhythmisch } else { VorhoerModus::Auto };
        aktionen.push(Aktion::Engine(Befehl::SampleVorhoeren {
            pfad: pfad.to_path_buf(),
            quell_tempo,
            loop_an,
            im_takt,
            modus,
            start_anteil,
        }));
        self.zuletzt_vorgehoert = Some((pfad.to_path_buf(), q.clone(), name.to_string()));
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
        let resp = malen::eingabefeld(ui, r, id, text, "", theme::schrift(theme::FS_TEXT), false);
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

    fn ausfuehren(&mut self, t: Tat, sitzung: &Sitzung, status: &Status, aktionen: &mut Vec<Aktion>) {
        match t {
            Tat::Umschalten(s) => {
                if !self.auf.remove(&s) {
                    self.auf.insert(s);
                }
                self.auf_gen = self.auf_gen.wrapping_add(1);
            }
            Tat::Waehlen(s) => self.gewaehlt = Some(s),
            Tat::Vorhoeren(q, pfad, name, start_anteil) => {
                self.gewaehltes_sample = Some((pfad.clone(), q.clone(), name.clone()));
                // zweiter Klick auf dasselbe Sample: Stopp; ein anderes ersetzt das laufende
                if status.vorhoeren.as_deref() == Some(pfad.as_path()) && start_anteil == 0.0 {
                    aktionen.push(Aktion::Engine(Befehl::VorhoerenStopp));
                    self.zuletzt_vorgehoert = None;
                } else {
                    self.vorhoeren_starten(&q, &pfad, &name, start_anteil, sitzung, aktionen);
                }
            }
            Tat::Ablegen(ziel, g) => self.ablegen(ziel, g, sitzung, aktionen),
            Tat::OrdnerNeu(in_ziel) => {
                let Some(b) = &self.bib else { return };
                let ergebnis = match (self.offen, in_ziel) {
                    (Some(Liste::Plugins), _) => b.plugin_ordner_anlegen(None).map(Ziel::Plugins),
                    (_, Some(Ziel::Samples(rel))) => {
                        self.auf.insert(format!("s:{}", rel.display()));
                        self.auf_gen = self.auf_gen.wrapping_add(1);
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
                self.neu_lesen(true, None);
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
                                    self.auf_gen = self.auf_gen.wrapping_add(1);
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
                                    self.auf_gen = self.auf_gen.wrapping_add(1);
                                }
                            })
                        }
                    }
                };
                if let Err(e) = r {
                    aktionen.push(Aktion::Fehler(e));
                }
                self.neu_lesen(true, None);
            }
            Tat::PluginRaus(o, id) => {
                if let Some(b) = &self.bib
                    && let Err(e) = b.plugin_herausnehmen(&o, &id)
                {
                    aktionen.push(Aktion::Fehler(e));
                }
                self.neu_lesen(true, None);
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
        self.auf_gen = self.auf_gen.wrapping_add(1);
        match meldung {
            Ok(m) => aktionen.push(Aktion::Meldung(m)),
            Err(e) => aktionen.push(Aktion::Fehler(e)),
        }
        self.neu_lesen(true, None);
    }

    /// Für Tests und Bilder: Ordner auf- oder zuklappen („projekt“, „s:Kicks“, „p:Synths“).
    pub fn aufklappen(&mut self, schluessel: &str, auf: bool) {
        let geaendert = if auf {
            self.auf.insert(schluessel.to_string())
        } else {
            self.auf.remove(schluessel)
        };
        if geaendert {
            self.auf_gen = self.auf_gen.wrapping_add(1);
        }
    }
}

/// FNV-1a-Fingerabdruck der Projekt-Samples (und des Titels), ohne Heap-Allokation.
fn projekt_samples_sig(sitzung: &Sitzung) -> u64 {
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
    let mut h = Fnv(0xcbf2_9ce4_8422_2325);
    sitzung.projekt.titel.hash(&mut h);
    let mut n = 0usize;
    for (_, s) in sitzung.projekt.samples() {
        s.inhalt.hash(&mut h);
        s.datei.hash(&mut h);
        n += 1;
    }
    n.hash(&mut h);
    h.finish()
}

/// Einziger Bottom-Up-Durchlauf über einen [`SuchOrdner`]: besucht jede Datei genau 1×
/// (statt D + 2×) und prüft gegen den vorberechneten Suchtext ohne `PathBuf`-/`to_lowercase()`-Allokationen.
fn suchordner_zeilen(o: &SuchOrdner, tiefe: u8, suchwoerter: &[&str], auf: &HashSet<String>, v: &mut Vec<ZSpec>) -> usize {
    if suchwoerter.is_empty() {
        let offen = auf.contains(&o.schluessel);
        v.push(ZSpec {
            tiefe,
            art: ZArt::Ordner {
                schluessel: o.schluessel.clone(),
                ziel: Some(Ziel::Samples(o.rel.clone())),
                offen,
                name: o.name.clone(),
                anzahl: o.gesamt_dateien,
                vorgefertigt: o.vorgefertigt,
            },
        });
        if offen {
            for u in &o.unterordner {
                suchordner_zeilen(u, tiefe + 1, suchwoerter, auf, v);
            }
            for d in &o.dateien {
                v.push(ZSpec {
                    tiefe: tiefe + 1,
                    art: ZArt::Datei {
                        pfad: d.pfad.clone(),
                        quelle: Quelle::Bibliothek(d.pfad.clone()),
                        name: d.name.clone(),
                    },
                });
            }
        }
        return o.gesamt_dateien;
    }
    let slot = v.len();
    v.push(ZSpec {
        tiefe,
        art: ZArt::Ordner {
            schluessel: o.schluessel.clone(),
            ziel: Some(Ziel::Samples(o.rel.clone())),
            offen: true,
            name: o.name.clone(),
            anzahl: 0,
            vorgefertigt: o.vorgefertigt,
        },
    });
    let mut treffer = 0usize;
    for u in &o.unterordner {
        treffer += suchordner_zeilen(u, tiefe + 1, suchwoerter, auf, v);
    }
    for d in &o.dateien {
        if suchwoerter.iter().all(|w| d.suchtext.contains(w)) {
            treffer += 1;
            v.push(ZSpec {
                tiefe: tiefe + 1,
                art: ZArt::Datei {
                    pfad: d.pfad.clone(),
                    quelle: Quelle::Bibliothek(d.pfad.clone()),
                    name: d.name.clone(),
                },
            });
        }
    }
    if treffer == 0 {
        v.truncate(slot);
    } else if let ZArt::Ordner { anzahl, .. } = &mut v[slot].art {
        *anzahl = treffer;
    }
    treffer
}

/// Zeichnet die Wellenform einer [`Uebersicht`] in `wr` (Min/Max-Balken pro 1,5 Punkt).
fn wellenform_vorschau(p: &egui::Painter, wr: Rect, u: &Uebersicht, fortschritt: Option<f32>, spielt: bool) {
    if u.frames == 0 || wr.width() <= 4.0 {
        return;
    }
    let innen = wr.shrink2(vec2(theme::abstand::XS, theme::abstand::XS));
    let schritt = 1.5f32;
    let spalten = ((innen.width() / schritt).floor() as usize).max(1);
    let cy = innen.center().y;
    let halb = innen.height() * 0.46;
    let frames_je_spalte = u.frames as f64 / spalten as f64;
    let zeiger_x = fortschritt.map(|f| wr.min.x + wr.width() * f.clamp(0.0, 1.0));

    for i in 0..spalten {
        let a = i as f64 * frames_je_spalte;
        let b = a + frames_je_spalte;
        let Some((lo, hi)) = u.min_max(a, b) else { continue };
        let x = innen.min.x + i as f32 * schritt;
        let y0 = (cy - hi.clamp(-1.0, 1.0) * halb).clamp(innen.min.y, innen.max.y);
        let y1 = (cy - lo.clamp(-1.0, 1.0) * halb).clamp(innen.min.y, innen.max.y);
        let h = (y1 - y0).max(1.0);
        let farbe = match zeiger_x {
            Some(zx) if x <= zx => theme::green(),
            _ if spielt => theme::t_2(),
            _ => theme::t_2(),
        };
        p.rect_filled(Rect::from_min_size(pos2(x, y0), vec2(1.0, h)), CornerRadius::ZERO, farbe);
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
    let rs = theme::RADIUS_S as u8;
    p.rect_filled(r, theme::ecke_s(), farbe);
    p.rect_filled(Rect::from_min_size(r.min + vec2(0.0, -3.0), vec2(7.0, 4.0)), CornerRadius { nw: rs, ne: rs, sw: 0, se: 0 }, farbe);
}

/// Kleine Wellenform (15 × 11, senkrechte Striche) wie im Entwurf; grün = spielt gerade.
fn welle(p: &egui::Painter, m: Pos2, farbe: Color32) {
    for i in 0..5 {
        let x = m.x - 7.5 + i as f32 * 3.0;
        p.rect_filled(Rect::from_min_size(pos2(x, m.y - 3.3), vec2(1.5, 6.6)), CornerRadius::ZERO, farbe);
    }
}
