//! Arrangement nach Version F: Werkzeugleiste (zwei Werkzeugmenüs wie Logic, Raster, Zoom),
//! Spurköpfe (C2) mit Kopfzeile „8 Spuren +“, Lineal (Abschnitte, Taktzahlen, Loop),
//! Spuren mit Clips (Audio-Wellenform, MIDI-Vorschau), Playhead.
//!
//! Gezeichnet wird nur, was sichtbar ist. Alle Änderungen am Projekt laufen über
//! `bearbeiten.rs`; Undo fasst ein Ziehen zu einem Schritt zusammen (`verlauf.rs`).
use crate::aktion::{Aktion, Ziehgut};
use crate::bearbeiten as b;
use crate::malen::{self, GrpArt, Icon, Segment, schattieren};
use crate::raster::{RasterWahl, Zeitachse};
use crate::tasten::Taste;
use crate::theme;
use crate::wellenform::Wellenformen;
use crate::zustand::Auswahl;
use eframe::egui::{
    self, Align2, Color32, CornerRadius, CursorIcon, Id, Mesh, Painter, PointerButton, Pos2, Rect, Sense, Stroke,
    StrokeKind, pos2, vec2,
};
use osynth_engine::{Befehl, Status};
use osynth_modell::{Clip, ClipInhalt, Marker, Projekt, SampleVerweis, SpurArt, Takte, neue_id};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

mod automation;
pub mod marquee;
pub mod werkzeuge;
pub use werkzeuge::Werkzeug;

#[derive(Clone, Debug)]
enum Ziehen {
    Clips { start_schlag: f64, start_spur: i32, urspruenge: Vec<(String, usize, f64)>, bewegt: bool },
    /// Slip-Editing (OSY-149): Clip-Inhalt (Audio-Versatz / MIDI-Noten & CCs / Loop-Versatz) bei festen Grenzen verschieben
    Slip { start_schlag: f64, frei_start: bool, urspruenge: Vec<(String, Clip, Option<f64>)> },
    Rand { id: String, rechts: bool, ursprung: Clip },
    Gummiband { start: Pos2, vorher: Vec<String> },
    Neu { id: String, anfang: f64 },
    LoopNeu { anker: f64 },
    LoopStart,
    LoopEnde,
    LoopVerschieben { versatz: f64, laenge: f64 },
    Position,
    Zoom,
    /// Blende, Clip-Pegel, Loop oder Durchgang (Paket K, `clipgriffe.rs`)
    Griff(crate::clipgriffe::GriffZiehen),
}

/// Senkrechte Aufteilung der Spuren (Höhe je Spur, Logic): oben = Anfang jeder Zeile
/// relativ zur ersten Spur, ohne Scrollen.
#[derive(Clone, Debug, PartialEq)]
pub struct Zeilen {
    oben: Vec<f32>,
    /// Höhe der Unterspuren der Automation unter den Clips jeder Zeile (OSY-21); leer = keine
    unter: Vec<f32>,
}

impl Default for Zeilen {
    fn default() -> Self {
        Zeilen { oben: vec![0.0], unter: Vec::new() }
    }
}

/// Kleinste Spurhöhe
pub const SPUR_H_MIN: f32 = 34.0;

impl Zeilen {
    pub fn neu(hoehen: impl IntoIterator<Item = f32>) -> Self {
        let mut oben = vec![0.0];
        for h in hoehen {
            oben.push(oben.last().copied().unwrap_or(0.0) + h.max(0.0));
        }
        Zeilen { oben, unter: Vec::new() }
    }
    /// Zeilen aus (Höhe der Spur, Höhe ihrer Unterspuren darunter). [`Zeilen::h`] bleibt die
    /// Höhe der Spur selbst (Clips, Spurkopf), die Unterspuren liegen bis zur nächsten Zeile.
    pub fn mit_unterspuren(hoehen: impl IntoIterator<Item = (f32, f32)>) -> Self {
        let mut oben = vec![0.0];
        let mut unter = Vec::new();
        for (h, u) in hoehen {
            oben.push(oben.last().copied().unwrap_or(0.0) + h.max(0.0) + u.max(0.0));
            unter.push(u.max(0.0));
        }
        Zeilen { oben, unter }
    }
    pub fn anzahl(&self) -> usize {
        self.oben.len().saturating_sub(1)
    }
    pub fn y(&self, i: usize) -> f32 {
        self.oben.get(i.min(self.anzahl())).copied().unwrap_or(0.0)
    }
    pub fn h(&self, i: usize) -> f32 {
        if i < self.anzahl() { self.oben[i + 1] - self.oben[i] - self.unter.get(i).copied().unwrap_or(0.0) } else { theme::SPUR_H }
    }
    pub fn ende(&self) -> f32 {
        self.oben.last().copied().unwrap_or(0.0)
    }
    /// Spur unter y (relativ, ohne Scrollen); `None` unter der letzten Spur.
    pub fn bei(&self, y: f32) -> Option<usize> {
        if !y.is_finite() || y < 0.0 || y >= self.ende() {
            return None;
        }
        self.oben.partition_point(|&o| o <= y).checked_sub(1)
    }
}

/// Zustand des Arrangements zwischen den Bildern.
pub struct Arrangement {
    pub achse: Zeitachse,
    pub scroll_y: f32,
    /// Linksklick-Werkzeug (OSY-54)
    pub werkzeug: Werkzeug,
    /// Strg+Klick-Werkzeug (Logic: Cmd-Klick), Standard Marquee
    pub werkzeug_strg: Werkzeug,
    /// Werkzeug der rechten Maustaste aus den Einstellungen; `None` = Kontextmenü
    pub werkzeug_rechts: Option<Werkzeug>,
    /// Marquee, T-Menü, laufende Geste der neuen Werkzeuge (`werkzeuge.rs`)
    wz: werkzeuge::Zustand,
    /// Unterspuren der Automation (OSY-21): Taste A, Auswahl der Punkte
    auto: crate::automation::unterspuren::Unterspuren,
    /// Rasterwert und Einrasten an/aus (eigenes, getrennt von der Pianoroll)
    pub raster: RasterWahl,
    ziehen: Option<Ziehen>,
    /// true, sobald der Nutzer selbst zoomt oder scrollt; bis dahin passt sich die
    /// Ansicht der Fensterbreite an (32 Takte wie F)
    angepasst: bool,
    angepasst_b: f32,
    ablage: Vec<(usize, Clip)>,
    /// Anfang und oberste Spur des Marquee-Bereichs der Ablage: Der Anfang landet beim Einfügen
    /// am Playhead (Lücke vorne bleibt), die oberste Spur auf der gewählten; `None` = Clips, der
    /// erste landet am Playhead
    ablage_anfang: Option<(f64, usize)>,
    /// Länge und Spurenzahl des Marquee-Bereichs der Ablage (af-51: Beim Einfügen wird dieser
    /// Bereich am Ziel erst geleert); gilt nur zusammen mit `ablage_anfang`
    ablage_spanne: Option<marquee::Spanne>,
    umbenennen: Option<(String, String)>,
    abschnitt_umbenennen: Option<(String, String)>,
    /// Bereich der Spuren im letzten Bild (für Drag & Drop von außen)
    spuren_rect: Rect,
    /// Bereich der Spurköpfe (ohne Kopf „8 Spuren +“) im letzten Bild
    koepfe_rect: Rect,
    /// Senkrechter Zoom (Strg+Umschalt+Mausrad), wirkt auf alle Spuren
    pub v_zoom: f32,
    zeilen: Zeilen,
    aufnahme: Option<(f64, f64)>,
    hoehe_ziehen: Option<(String, f32)>,
    /// Spur wird am Kopf gezogen (OSY-8): ID der Spur
    spur_ziehen: Option<String>,
    /// Playhead beim Abspielen folgen (Logic „Mitlaufen“/Catch, OSY-3). Zustand des
    /// Fensters, nicht des Projekts.
    pub mitlaufen: bool,
    /// Z (OSY-3): Ansicht vor dem Zoomen und die gesetzte Ansicht; noch einmal Z bei
    /// unveränderter Ansicht kehrt zurück (Logic)
    zoom_vorher: Option<(Ansicht, Ansicht)>,
    /// Zuletzt wurde in den Kopf dieser Spur geklickt (OSY-53): Dann löscht Entf die Spur,
    /// solange keine Clips gewählt sind. Jeder neue Mausdruck setzt es zurück.
    pub kopf_geklickt: Option<String>,
    /// Globale Spur über den Spuren: Taktart-Zeile und Tempo-Spur (OSY-23, G)
    pub tempospur: crate::tempospur::Tempospur,
    /// Zeigt die `H`-Knöpfe in den Spurköpfen (Logic Hide-Modus, OSY-225; öffnet bei `H` oder
    /// sobald mindestens eine Spur versteckt ist)
    pub hide_knoepfe_offen: bool,
}

/// Sichtbarer Ausschnitt des Arrangements (für Z: zurück zur vorigen Ansicht).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ansicht {
    achse: Zeitachse,
    v_zoom: f32,
    scroll_y: f32,
}

/// Ein Klick (links) in einen Spurkopf hebt die Clip-Auswahl auf (OSY-53), damit Entf danach
/// die Spur löscht und nicht Clips auf einer anderen Spur. `false`: die Clip-Auswahl bleibt,
/// Entf löscht dann weiter die Clips.
pub const KOPF_KLICK_HEBT_CLIPAUSWAHL_AUF: bool = true;

/// Rand beim Zoom auf die Auswahl (Anteil der Breite je Seite)
const Z_RAND: f64 = 0.02;
/// Senkrechter Zoom: Grenzen
pub const V_ZOOM_MIN: f32 = 0.5;
pub const V_ZOOM_MAX: f32 = 3.0;

impl Default for Arrangement {
    fn default() -> Self {
        Arrangement {
            achse: Zeitachse::default(),
            scroll_y: 0.0,
            werkzeug: Werkzeug::Zeiger,
            werkzeug_strg: werkzeuge::STRG_STANDARD,
            werkzeug_rechts: None,
            wz: werkzeuge::Zustand::default(),
            auto: Default::default(),
            raster: RasterWahl::default(),
            ziehen: None,
            angepasst: false,
            angepasst_b: 0.0,
            ablage: Vec::new(),
            ablage_anfang: None,
            ablage_spanne: None,
            umbenennen: None,
            abschnitt_umbenennen: None,
            spuren_rect: Rect::NOTHING,
            koepfe_rect: Rect::NOTHING,
            v_zoom: 1.0,
            zeilen: Zeilen::default(),
            aufnahme: None,
            hoehe_ziehen: None,
            spur_ziehen: None,
            mitlaufen: true,
            zoom_vorher: None,
            kopf_geklickt: None,
            tempospur: Default::default(),
            hide_knoepfe_offen: false,
        }
    }
}

impl Arrangement {
    /// Globaler Hide-Umschalter (Taste `H` oder `H`-Knopf in der Arrangement-Kopfzeile, OSY-225):
    /// schaltet das Ausblenden versteckter Spuren um und macht die `H`-Schalter je Spurkopf sichtbar.
    pub fn verstecken_umschalten(&mut self, p: &mut Projekt) {
        self.hide_knoepfe_offen = true;
        p.versteckte_spuren_ausblenden = !p.versteckte_spuren_ausblenden;
    }

    /// Sind die `H`-Schalter in den Spurköpfen sichtbar?
    pub fn zeige_verstecken_knoepfe(&self, p: &Projekt) -> bool {
        self.hide_knoepfe_offen || p.versteckte_spuren_ausblenden || p.anzahl_versteckter_spuren() > 0
    }
}

pub struct ArrDaten<'a> {
    pub projekt: &'a mut Projekt,
    pub status: &'a Status,
    pub auswahl: &'a mut Auswahl,
    pub aktionen: &'a mut Vec<Aktion>,
    pub wellen: &'a mut Wellenformen,
    pub sample_pfad: &'a dyn Fn(&SampleVerweis) -> PathBuf,
    /// Position einer Datei, die gerade von außen über das Fenster gezogen wird
    pub extern_ziehen: Option<Pos2>,
    /// Laufende Aufnahme: (Anfang, aktuelle Position) in Schlägen. Auf allen Spuren mit R
    /// wächst ein roter Clip mit (Logic).
    pub aufnahme: Option<(f64, f64)>,
    /// Startmarker in Schlägen: Hier beginnt jedes Play, hierhin kehrt Stop zurück
    /// (Stevens Entscheidung 30.11.). Gesetzt per Klick ins Lineal.
    pub startmarker: f64,
}

/// Farben eines Clips (Kopf, Körper, Inhalt).
/// In `Alu-Hell` mit klarem, farbigem Kopfstreifen, hellem luftigem Clip-Körper und kräftiger
/// Wellenform/MIDI-Darstellung (Master-Studie); in `Nacht-Alu` im dunklen Studio-Ton.
pub fn clip_farben(c: Color32, stumm: bool) -> (Color32, Color32, Color32) {
    if theme::ist_hell() {
        let basis = if stumm { theme::t_3() } else { c };
        let kopf = if stumm {
            theme::mischen(theme::well(), theme::t_3(), 0.52)
        } else {
            schattieren(basis, -0.08)
        };
        let koerper = if stumm {
            theme::mischen(theme::panel(), theme::well(), 0.45)
        } else {
            theme::mischen(theme::ctl(), basis, 0.14)
        };
        let inhalt = if stumm {
            theme::t_3()
        } else {
            schattieren(basis, -0.22)
        };
        return (kopf, koerper, inhalt);
    }
    let c = if stumm { theme::t_3() } else { c };
    (schattieren(c, -0.18), schattieren(c, -0.45), schattieren(c, 0.6))
}

impl Arrangement {
    /// Wohin fällt etwas, das an `pos` losgelassen wird? (Spurindex oder None = unter den
    /// Spuren, Position in Schlägen.)
    pub fn ziel_bei(&self, pos: Pos2, projekt: &Projekt) -> Option<(Option<usize>, f64)> {
        if !self.spuren_rect.contains(pos) {
            return None;
        }
        let x = pos.x - self.spuren_rect.min.x;
        let schlag = self.raster.einrasten(self.achse.schlag(x).max(0.0), &projekt.zeitkarte());
        let spur = self.zeilen.bei(pos.y - self.spuren_rect.min.y + self.scroll_y).filter(|&i| i < projekt.spuren.len());
        Some((spur, schlag))
    }

    /// Lage der Spur `i` im letzten Bild (Bildschirmkoordinaten), für Vorführung und Tests.
    pub fn spur_lage(&self, i: usize) -> Option<Rect> {
        (i < self.zeilen.anzahl()).then(|| {
            Rect::from_min_size(
                pos2(self.spuren_rect.min.x, self.spuren_rect.min.y + self.zeilen.y(i) - self.scroll_y),
                vec2(self.spuren_rect.width(), self.zeilen.h(i)),
            )
        })
    }

    /// Lage des Spurkopfs `i` im letzten Bild (Bildschirmkoordinaten), für Tests.
    pub fn kopf_lage(&self, i: usize) -> Option<Rect> {
        (i < self.zeilen.anzahl()).then(|| {
            Rect::from_min_size(
                pos2(self.koepfe_rect.min.x, self.koepfe_rect.min.y + self.zeilen.y(i) - self.scroll_y),
                vec2(self.koepfe_rect.width(), self.zeilen.h(i)),
            )
        })
    }

    /// Bildschirm-y der Mitte des Lineals (Taktzahlen) im letzten Bild.
    pub fn lineal_y(&self) -> f32 {
        self.spuren_rect.min.y - self.tempospur.hoehe() - theme::LINEAL_H / 2.0
    }

    /// Bildschirm-x eines Schlags im letzten Bild.
    pub fn x_von(&self, schlag: f64) -> f32 {
        self.spuren_rect.min.x + self.achse.x(schlag)
    }

    pub fn zeichnen(&mut self, ui: &mut egui::Ui, rect: Rect, d: ArrDaten) {
        if ui.input(|i| i.pointer.any_pressed()) {
            self.kopf_geklickt = None;
        }
        let grund = theme::SPUR_H * self.v_zoom;
        // eigene Höhe je Spur steht im Projekt (`Spur.hoehe`, Ziehen am unteren Rand)
        // OSY-31: Kinder eines eingeklappten Ordners bekommen Höhe 0 (Indizes bleiben stabil)
        // OSY-64: eingeblendete Busse und der Master hängen dahinter für ihre Automation
        // Unterspuren der Automation (OSY-21) stehen unter den Clips jeder Spur
        let (auto, vz) = (&self.auto, self.v_zoom);
        let gewaehlt = d.auswahl.spur.as_deref().or(d.auswahl.bus.as_deref());
        let uebersicht = crate::spuren::SpurUebersicht::bauen(d.projekt);
        let mut hoehen: Vec<(f32, f32)> = d
            .projekt
            .spuren
            .iter()
            .enumerate()
            .map(|(i, s)| {
                if !uebersicht.sichtbar_arr[i] {
                    (0.0, 0.0)
                } else {
                    let uh = if s.ist_ordner_stapel() { 0.0 } else { auto.hoehe(&s.kanal, vz, gewaehlt == Some(s.id.as_str())) };
                    (s.hoehe.map(|h| h * vz).unwrap_or(grund).max(SPUR_H_MIN), uh)
                }
            })
            .collect();
        for b in &d.projekt.busse {
            if b.im_arrangement {
                let uh = auto.hoehe(&b.kanal, vz, gewaehlt == Some(b.id.as_str()));
                hoehen.push((grund.max(SPUR_H_MIN), uh));
            }
        }
        if d.projekt.master_im_arrangement {
            let uh = auto.hoehe(&d.projekt.master, vz, gewaehlt == Some(crate::automation::MASTER));
            hoehen.push((grund.max(SPUR_H_MIN), uh));
        }
        self.zeilen = Zeilen::mit_unterspuren(hoehen);
        let ppp = ui.ctx().pixels_per_point();
        let p = ui.painter().with_clip_rect(rect);
        p.rect_filled(rect, CornerRadius::same(theme::PANEL_RADIUS as u8), theme::panel());
        let innen = rect.shrink(1.0);
        let werkzeug_r = Rect::from_min_size(innen.min, vec2(innen.width(), theme::WERKZEUG_H));
        let spurkopf_b = if theme::vorschlag("spurkopf-kompakt") { 316.0 } else { theme::SPURKOPF_B };
        let koepfe_r = Rect::from_min_max(pos2(innen.min.x, werkzeug_r.max.y), pos2(innen.min.x + spurkopf_b, innen.max.y));
        let flaeche_r = Rect::from_min_max(pos2(koepfe_r.max.x, werkzeug_r.max.y), innen.max);
        let lineal_r = Rect::from_min_size(flaeche_r.min, vec2(flaeche_r.width(), theme::LINEAL_H));
        // Bildlaufleisten (OSY-3) liegen über der Spurfläche und nehmen keinen Platz weg (af-09)
        // globale Spur (Taktart, Tempo) zwischen Lineal und Spuren (OSY-23)
        let global_h = self.tempospur.hoehe();
        let global_r = Rect::from_min_size(pos2(flaeche_r.min.x, lineal_r.max.y), vec2(flaeche_r.width(), global_h));
        let global_kopf_r = Rect::from_min_size(pos2(koepfe_r.min.x, lineal_r.max.y), vec2(koepfe_r.width(), global_h));
        let spuren_r = Rect::from_min_max(pos2(flaeche_r.min.x, global_r.max.y), flaeche_r.max);
        let koepfe_r = Rect::from_min_max(koepfe_r.min, pos2(koepfe_r.max.x, spuren_r.max.y));
        self.spuren_rect = spuren_r;

        if !self.angepasst && spuren_r.width() > 100.0 && (spuren_r.width() - self.angepasst_b).abs() > 0.5 {
            self.angepasst_b = spuren_r.width();
            let zk = d.projekt.zeitkarte();
            let takte = anfangs_takte(crate::raster::takte_bis(d.projekt.ende(), &zk));
            let gesamt = crate::raster::takt_zu_schlaegen(takte + 1.0, &zk).max(1e-3);
            self.achse.px_pro_schlag = (spuren_r.width() as f64 / gesamt).clamp(crate::raster::ZOOM_MIN, crate::raster::ZOOM_MAX);
            self.achse.links = 0.0;
        }

        self.werkzeugleiste(ui, werkzeug_r, ppp, d.projekt);
        self.eingabe_scrollen(ui, flaeche_r.union(koepfe_r), spuren_r, d.projekt);
        self.lineal(ui, lineal_r, d.projekt, d.status, d.aktionen);
        self.aufnahme = d.aufnahme;
        self.spuren(ui, spuren_r, ppp, d.projekt, d.status, d.auswahl, d.aktionen, d.wellen, d.sample_pfad, d.extern_ziehen, &uebersicht);
        self.koepfe(ui, koepfe_r, d.projekt, d.status, d.auswahl, d.aktionen, &uebersicht);
        let gewaehlt_kanal = d.auswahl.spur.clone().or_else(|| d.auswahl.bus.clone());
        self.automation_zeichnen(ui, spuren_r, d.projekt, d.status, gewaehlt_kanal.as_deref());
        let achse = self.achse;
        self.tempospur.zeichnen(ui, global_r, global_kopf_r, &achse, self.raster, d.projekt, d.status.position);
        self.spur_ziehen_fuehren(ui, &p, d.projekt);
        self.ablage_leiste(ui, &p, d.projekt, d.auswahl, d.aktionen, d.startmarker);
        self.startmarker_zeichnen(&p, lineal_r, spuren_r, d.startmarker);
        self.playhead(&p, lineal_r, spuren_r, d.status.position, d.status.spielt);
        // zuletzt: Die Leisten liegen über Clips, Startmarker und Playhead (af-09)
        self.bildlaufleisten(ui, spuren_r, d.projekt);
        self.t_menue_zeigen(ui.ctx());

        // Trennlinien und Rand
        malen::hstrich(&p, innen.min.x, innen.max.x, werkzeug_r.max.y - 1.0, theme::line());
        malen::vstrich(&p, koepfe_r.max.x - 1.0, koepfe_r.min.y, koepfe_r.max.y, theme::line());
        malen::panel_rand(&p, rect);
    }

    // ---------------------------------------------------------------------------------
    // Tastatur
    // ---------------------------------------------------------------------------------

    /// Tastenkürzel, die das Arrangement betreffen (aufgerufen von app.rs, wenn das
    /// Arrangement den Fokus hat).
    pub fn taste(&mut self, t: Taste, p: &mut Projekt, auswahl: &mut Auswahl, position: f64) {
        // Marquee-Bereich (OSY-54): Entf, Strg+X/C, Strg+T, Strg+R, Z wirken auf den Bereich
        if self.marquee_taste(t, p, auswahl) {
            return;
        }
        // Unterspur der Automation mit Fokus (OSY-21): Entf und Strg+A wirken auf ihre Punkte
        if self.auto.taste(t, p) {
            return;
        }
        match t {
            Taste::Werkzeugmenue => {
                let mitte = self.spuren_rect.center();
                self.wz.t_menue = Some((self.wz.maus.unwrap_or(mitte), werkzeuge::MenueZiel::Links));
            }
            Taste::StrgWerkzeugmenue => {
                let mitte = self.spuren_rect.center();
                self.wz.t_menue = Some((self.wz.maus.unwrap_or(mitte), werkzeuge::MenueZiel::Strg));
            }
            Taste::Einrasten => self.raster.umschalten(),
            Taste::Loeschen => {
                b::clips_loeschen(p, &auswahl.clips);
                auswahl.clips.clear();
                // ein zweites Entf löscht nicht die Spur (OSY-53)
                self.kopf_geklickt = None;
            }
            Taste::TeilenAmPlayhead => {
                let ids: Vec<String> = if auswahl.clips.is_empty() {
                    // ohne Auswahl: Clips der gewählten Spur unter dem Playhead
                    auswahl
                        .spur
                        .as_deref()
                        .and_then(|s| p.spur(s))
                        .map(|s| s.clips.iter().filter(|c| c.position < position && c.position + c.laenge > position).map(|c| c.id.clone()).collect())
                        .unwrap_or_default()
                } else {
                    auswahl.clips.clone()
                };
                for id in ids {
                    if let Some(r) = b::clip_teilen(p, &id, position) {
                        auswahl.clips.push(r);
                    }
                }
            }
            Taste::AllesAuswaehlen => {
                let ub = crate::spuren::SpurUebersicht::bauen(p);
                auswahl.clips = p
                    .spuren
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| ub.sichtbar_arr[*i])
                    .flat_map(|(_, s)| s.clips.iter().map(|c| c.id.clone()))
                    .collect();
            }
            Taste::Kopieren => {
                self.ablage_anfang = None;
                self.ablage = auswahl.clips.iter().filter_map(|id| b::clip_finden(p, id).map(|(s, c)| (s, p.spuren[s].clips[c].clone()))).collect();
            }
            Taste::Einfuegen => {
                let anfang = self.ablage_anfang.map(|a| a.0).unwrap_or_else(|| self.ablage.iter().map(|(_, c)| c.position).fold(f64::MAX, f64::min));
                if anfang == f64::MAX {
                    return;
                }
                // auf die gewählte Spur (wenn die Art passt), sonst auf die Ursprungsspur
                let ziel = auswahl.spur.as_deref().and_then(|id| p.spuren.iter().position(|s| s.id == id));
                let erste = self.ablage_anfang.map(|a| a.1).or(self.ablage.first().map(|(s, _)| *s)).unwrap_or(0);
                // af-51: Eine Marquee-Kopie leert erst ihren Zielbereich (`marquee.rs`)
                self.marquee_ziel_leeren(p, ziel, position);
                auswahl.clips.clear();
                for (s, c) in self.ablage.clone() {
                    let mut c = c;
                    c.id = neue_id("clip");
                    c.position = position + (c.position - anfang);
                    let mut si = s;
                    if let Some(z) = ziel {
                        let versuch = (z as i64 + s as i64 - erste as i64).max(0) as usize;
                        if p.spuren.get(versuch).is_some_and(|sp| b::passt(sp.art, &c.inhalt)) {
                            si = versuch;
                        }
                    }
                    if let Some(sp) = p.spuren.get_mut(si) {
                        auswahl.clips.push(c.id.clone());
                        sp.clips.push(c);
                    }
                }
            }
            Taste::Ausschneiden => {
                // Strg+X (OSY-7): in die Ablage, dann löschen; Rückgängig über den Verlauf
                self.taste(Taste::Kopieren, p, auswahl, position);
                self.taste(Taste::Loeschen, p, auswahl, position);
            }
            Taste::Duplizieren => {
                // wie Logics „Wiederholen“: Kopie direkt hinter die Auswahl
                let (a, e) = auswahl.clips.iter().filter_map(|id| b::clip(p, id)).fold((f64::MAX, f64::MIN), |(a, e), c| (a.min(c.position), e.max(c.position + c.laenge)));
                if a == f64::MAX {
                    return;
                }
                let neu = b::clips_kopieren(p, &auswahl.clips);
                for id in &neu {
                    if let Some(c) = b::clip_mut(p, id) {
                        c.position += e - a;
                    }
                }
                auswahl.clips = neu;
            }
            Taste::LoopUmschalten => {
                b::schleife_umschalten(p, &auswahl.clips);
            }
            Taste::ClipStumm => {
                b::clips_stumm_umschalten(p, &auswahl.clips);
            }
            Taste::OktaveHoch => {
                b::clips_transponieren(p, &auswahl.clips, 12);
            }
            Taste::OktaveRunter => {
                b::clips_transponieren(p, &auswahl.clips, -12);
            }
            Taste::HalbtonHoch => {
                b::clips_transponieren(p, &auswahl.clips, 1);
            }
            Taste::HalbtonRunter => {
                b::clips_transponieren(p, &auswahl.clips, -1);
            }
            Taste::ZoomAuswahl => self.zoom_auf_auswahl(p, auswahl),
            Taste::Hoch | Taste::Runter => {
                let ub = crate::spuren::SpurUebersicht::bauen(p);
                let sichtbar: Vec<&str> = p.spuren.iter().enumerate().filter(|(i, _)| ub.sichtbar_arr[*i]).map(|(_, s)| s.id.as_str()).collect();
                let n = sichtbar.len();
                if n > 0 {
                    let i = auswahl.spur.as_deref().and_then(|id| sichtbar.iter().position(|&s| s == id));
                    let j = match (i, t) {
                        (Some(i), Taste::Hoch) => i.saturating_sub(1),
                        (Some(i), _) => (i + 1).min(n - 1),
                        (None, _) => 0,
                    };
                    auswahl.spur_setzen(sichtbar[j].to_string());
                }
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------------------------
    // Zoom und Bildlauf (OSY-3)
    // ---------------------------------------------------------------------------------

    fn ansicht(&self) -> Ansicht {
        Ansicht { achse: self.achse, v_zoom: self.v_zoom, scroll_y: self.scroll_y }
    }

    /// Senkrechten Zoom setzen; der Punkt `anker_y` (relativ zur Oberkante der Spuren)
    /// bleibt stehen.
    pub fn v_zoom_setzen(&mut self, neu: f32, anker_y: f32) {
        if !neu.is_finite() {
            return;
        }
        let alt = self.v_zoom.max(V_ZOOM_MIN);
        self.v_zoom = neu.clamp(V_ZOOM_MIN, V_ZOOM_MAX);
        self.scroll_y = ((self.scroll_y + anker_y) * self.v_zoom / alt - anker_y).max(0.0);
    }

    /// Z (Logic): auf die ausgewählten Clips zoomen (waagrecht und senkrecht), ohne Auswahl
    /// auf das ganze Projekt. Noch einmal Z, ohne dass sich die Ansicht inzwischen geändert
    /// hat, kehrt zur Ansicht davor zurück.
    pub fn zoom_auf_auswahl(&mut self, p: &Projekt, auswahl: &Auswahl) {
        if let Some((vorher, gesetzt)) = self.zoom_vorher.take()
            && gesetzt == self.ansicht()
        {
            self.achse = vorher.achse;
            self.v_zoom = vorher.v_zoom;
            self.scroll_y = vorher.scroll_y;
            return;
        }
        let n = p.spuren.len();
        let (b, h) = (self.spuren_rect.width(), self.spuren_rect.height());
        if n == 0 || b < 20.0 || h < 20.0 {
            return;
        }
        let zk = p.zeitkarte();
        let gewaehlt: Vec<(usize, &Clip)> = auswahl.clips.iter().filter_map(|id| b::clip_finden(p, id).map(|(s, c)| (s, &p.spuren[s].clips[c]))).collect();
        let (a, e, s0, s1) = if gewaehlt.is_empty() {
            let e = crate::raster::takt_aufrunden(p.ende(), &zk).max(crate::raster::takt_zu_schlaegen(5.0, &zk));
            (0.0, e, 0, n - 1)
        } else {
            let a = gewaehlt.iter().map(|(_, c)| c.position).fold(f64::MAX, f64::min);
            let e = gewaehlt.iter().map(|(_, c)| c.position + c.laenge).fold(f64::MIN, f64::max);
            let s0 = gewaehlt.iter().map(|g| g.0).min().unwrap_or(0);
            let s1 = gewaehlt.iter().map(|g| g.0).max().unwrap_or(0);
            (a, e, s0, s1)
        };
        let vorher = self.ansicht();
        // waagrecht: Bereich mit etwas Rand
        let dauer = (e - a).max(0.25);
        self.achse.px_pro_schlag = (b as f64 / (dauer * (1.0 + 2.0 * Z_RAND))).clamp(crate::raster::ZOOM_MIN, crate::raster::ZOOM_MAX);
        self.achse.links = (a - dauer * Z_RAND).max(0.0);
        // senkrecht: die Spuren s0..=s1 füllen die Höhe
        let basis = |s: &osynth_modell::Spur| s.hoehe.unwrap_or(theme::SPUR_H);
        let summe: f32 = p.spuren[s0..=s1].iter().map(basis).sum();
        self.v_zoom = (h / summe.max(1.0)).clamp(V_ZOOM_MIN, V_ZOOM_MAX);
        self.scroll_y = p.spuren[..s0].iter().map(|s| (basis(s) * self.v_zoom).max(SPUR_H_MIN)).sum();
        self.angepasst = true;
        self.zoom_vorher = Some((vorher, self.ansicht()));
    }

    /// Bildlaufleisten unten (Zeit) und rechts (Spuren). Sie liegen über der Spurfläche und
    /// blenden sich aus (af-09, [`crate::widgets::bildlaufleiste`]).
    fn bildlaufleisten(&mut self, ui: &mut egui::Ui, spuren: Rect, p: &Projekt) {
        use crate::widgets::{Richtung, bildlaufleiste};
        let (waag, senk) = self.bildlauf_lage();
        // Zeit: Inhalt = Projekt plus vier Takte, mindestens der Anfangsbereich und das Sichtbare
        let zk = p.zeitkarte();
        let sichtbar = spuren.width() as f64 / self.achse.px_pro_schlag;
        let takte = (crate::raster::takte_bis(crate::raster::takt_aufrunden(p.ende(), &zk), &zk) + 4.0).max(ANFANGS_TAKTE_MIN);
        let inhalt = crate::raster::takt_zu_schlaegen(takte + 1.0, &zk).max(self.achse.links + sichtbar);
        if let Some(v) = bildlaufleiste(ui, waag, Id::unique("arr-bildlauf-zeit"), Richtung::Waagerecht, inhalt, sichtbar, self.achse.links) {
            self.achse.links = v.max(0.0);
            self.angepasst = true;
        }
        // Spuren: wie das Mausrad (Inhalt plus 120 Punkte Luft unten)
        let inhalt = (self.zeilen.ende() + 120.0) as f64;
        if let Some(v) = bildlaufleiste(ui, senk, Id::unique("arr-bildlauf-spuren"), Richtung::Senkrecht, inhalt, spuren.height() as f64, self.scroll_y as f64) {
            self.scroll_y = v as f32;
        }
    }

    /// Lage der Bildlaufleisten im letzten Bild (waagerecht, senkrecht), für Tests und Bilder:
    /// die Streifen am unteren und rechten Rand der Spurfläche über deren ganze Länge. Die Ecke
    /// unten rechts lassen die Griffe frei.
    pub fn bildlauf_lage(&self) -> (Rect, Rect) {
        let r = self.spuren_rect;
        let bl = crate::widgets::BILDLAUF_B;
        (
            Rect::from_min_max(pos2(r.min.x, r.max.y - bl), r.max),
            Rect::from_min_max(pos2(r.max.x - bl, r.min.y), r.max),
        )
    }

    // ---------------------------------------------------------------------------------
    // Werkzeugleiste
    // ---------------------------------------------------------------------------------

    fn werkzeugleiste(&mut self, ui: &mut egui::Ui, r: Rect, ppp: f32, projekt: &mut Projekt) {
        let p = ui.painter().with_clip_rect(r);
        p.rect_filled(r, CornerRadius { nw: theme::RADIUS_L as u8, ne: theme::RADIUS_L as u8, sw: 0, se: 0 }, theme::head());
        let cy = r.center().y;
        let mut x = r.min.x + theme::abstand::L;
        let t = p.text(pos2(x, cy), Align2::LEFT_CENTER, "Arrangement", theme::schrift_semibold(theme::FS_BASIS), theme::t_hi());
        x = t.max.x + theme::abstand::XL;
        // zwei Werkzeugmenüs wie Logic (OSY-54): Linksklick und Strg+Klick
        x = self.werkzeug_knoepfe(ui, x, cy) + theme::abstand::M;
        // Automation ein- und ausblenden (OSY-21, Entscheidung 36)
        x = self.auto.knopf(ui, pos2(x, cy)).max.x + theme::abstand::M;
        let gr = malen::raster_knopf(ui, "arr-raster", pos2(x, cy), false, &mut self.raster);
        x = gr.max.x + theme::abstand::M;
        // Mitlaufen (OSY-3, Logic „Catch“): Ansicht folgt dem Playhead beim Abspielen
        let seg = Segment::text("Mitlaufen").an(self.mitlaufen).tipp("Mitlaufen: Ansicht folgt dem Playhead beim Abspielen");
        let (rs, gr) = malen::grp(ui, Id::unique("arr-mitlaufen"), pos2(x, cy), GrpArt::Klein, &[seg]);
        if rs[0].clicked() {
            self.mitlaufen = !self.mitlaufen;
        }
        // globale Spur mit Tempo und Taktart (OSY-23, Logic: G)
        let tipp = format!("Tempo-Spur und Taktart über den Spuren ein- und ausblenden ({})", crate::tasten::text(Taste::GlobaleSpuren));
        // wie der Knopf „A Automation“ (Entscheidung 36): Kürzel und Name, an = Bernstein
        let mut seg = Segment::text(format!("{}  Tempo", crate::tasten::text(Taste::GlobaleSpuren))).an(self.tempospur.sichtbar).tipp(tipp);
        seg.an_flaeche = Some((theme::amber(), theme::amber_text()));
        let (rs, gr_t) = malen::grp(ui, Id::unique("arr-tempospur"), pos2(gr.max.x + theme::abstand::M, cy), GrpArt::Klein, &[seg]);
        if rs[0].clicked() {
            self.tempospur.umschalten();
        }
        // OSY-225: Globaler Hide-Schalter (Logic: H) – blendet markierte Spuren im Arrangement aus
        let versteckt_n = projekt.anzahl_versteckter_spuren();
        let h_kuerzel = crate::tasten::text(Taste::SpurenVerstecken);
        let h_text = if versteckt_n > 0 { format!("{h_kuerzel} ({versteckt_n})") } else { h_kuerzel.clone() };
        let h_tipp = if versteckt_n == 0 {
            format!("Versteckte Spuren ausblenden ({h_kuerzel})")
        } else if projekt.versteckte_spuren_ausblenden {
            format!("Versteckte Spuren ausblenden ({h_kuerzel}) · {versteckt_n} ausgeblendet")
        } else {
            format!("Versteckte Spuren ausblenden ({h_kuerzel}) · {versteckt_n} markiert, aktuell sichtbar")
        };
        let mut h_seg = Segment::text(h_text).an(projekt.versteckte_spuren_ausblenden || versteckt_n > 0).tipp(h_tipp);
        if projekt.versteckte_spuren_ausblenden && versteckt_n > 0 {
            h_seg.an_flaeche = Some((theme::akzent(), theme::akzent_text()));
        } else if projekt.versteckte_spuren_ausblenden {
            h_seg.an_flaeche = Some((theme::amber(), theme::amber_text()));
        }
        let (rs_h, _) = malen::grp(ui, Id::unique("arr-verstecken"), pos2(gr_t.max.x + theme::abstand::M, cy), GrpArt::Klein, &[h_seg]);
        if rs_h[0].clicked() {
            self.verstecken_umschalten(projekt);
        }

        // Zoom rechts
        let tr = malen::px_rect(Rect::from_min_size(pos2(r.max.x - theme::abstand::L - 110.0, cy - 1.5), vec2(110.0, 3.0)), ppp);
        let zr = tr.expand2(vec2(theme::abstand::S, theme::abstand::M));
        let resp = ui.interact(zr, Id::unique("arr-zoom"), Sense::click_and_drag());
        if resp.drag_started() {
            self.ziehen = Some(Ziehen::Zoom);
            self.angepasst = true;
        }
        if (resp.dragged() || resp.clicked()) && let Some(pp) = resp.interact_pointer_pos() {
            let anker = self.achse.x(0.0).max(0.0);
            self.achse.regler_setzen((pp.x - tr.min.x) / 110.0, anker.min(0.0));
        }
        if resp.drag_stopped() {
            self.ziehen = None;
        }
        p.rect_filled(tr, theme::ecke_s(), theme::ctl_hi());
        p.text(pos2(tr.min.x - theme::abstand::M, cy), Align2::RIGHT_CENTER, "Zoom", theme::schrift(theme::FS_TEXT), theme::t_3());
        let kx = tr.min.x + 110.0 * self.achse.regler();
        let knopf_farbe = if resp.dragged() || resp.is_pointer_button_down_on() {
            theme::akzent()
        } else if resp.hovered() {
            theme::t_hi()
        } else {
            theme::t()
        };
        p.circle_filled(pos2(kx, cy), 5.5, knopf_farbe);
    }

    fn eingabe_scrollen(&mut self, ui: &mut egui::Ui, r: Rect, spuren_r: Rect, p: &Projekt) {
        let Some(maus) = ui.ctx().pointer_hover_pos() else { return };
        // nur, wenn kein Menü oder Fenster darüber liegt (`ui_contains_pointer` hilft hier
        // nicht: das Ui der Fläche ist nur gezeichnet, sein min_rect deckt sie nicht ab)
        if !r.contains(maus) || ui.ctx().layer_id_at(maus) != Some(ui.layer_id()) {
            return;
        }
        let (scroll, zoom, mods) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers));
        let anker = (maus.x - spuren_r.min.x).max(0.0);
        if zoom != 1.0 || scroll != egui::Vec2::ZERO {
            self.angepasst = true;
        }
        // egui macht aus Strg+Rad einen Zoomfaktor (kein Scrollen). Strg+Rad zoomt waagrecht,
        // Strg+Alt+Rad und Strg+Umschalt+Rad zoomen senkrecht (Steven, 30.11., OSY-56)
        if zoom != 1.0 && (mods.ctrl || mods.command) && (mods.alt || mods.shift) {
            // senkrechter Zoom, der Punkt unter der Maus bleibt stehen
            let alt = self.v_zoom.max(V_ZOOM_MIN);
            if zoom.is_finite() && zoom > 0.0 {
                self.v_zoom = (self.v_zoom * zoom).clamp(V_ZOOM_MIN, V_ZOOM_MAX);
                let my = maus.y - spuren_r.min.y;
                self.scroll_y = ((self.scroll_y + my) * self.v_zoom / alt - my).max(0.0);
            }
        } else if zoom != 1.0 {
            self.achse.zoomen(zoom as f64, anker);
        } else if mods.ctrl || mods.command {
            if scroll.y != 0.0 {
                self.achse.zoomen((scroll.y as f64 / 200.0).exp(), anker);
            }
        } else {
            let (dx, dy) = if mods.shift { (scroll.y + scroll.x, 0.0) } else { (scroll.x, scroll.y) };
            if dx != 0.0 {
                self.achse.links = (self.achse.links - dx as f64 / self.achse.px_pro_schlag).max(0.0);
            }
            if dy != 0.0 {
                let inhalt = self.zeilen.ende() + 120.0;
                self.scroll_y = (self.scroll_y - dy).clamp(0.0, (inhalt - spuren_r.height()).max(0.0));
            }
        }
        let _ = p;
    }

    // ---------------------------------------------------------------------------------
    // Lineal
    // ---------------------------------------------------------------------------------

    fn lineal(&mut self, ui: &mut egui::Ui, r: Rect, p: &mut Projekt, st: &Status, aktionen: &mut Vec<Aktion>) {
        let pa = ui.painter().with_clip_rect(r);
        pa.rect_filled(r, 0.0, theme::head());
        let zk = p.zeitkarte();
        let t = &zk;
        let x0 = r.min.x;
        let bx = |s: f64| x0 + self.achse.x(s);
        let sichtbar_a = self.achse.links;
        let sichtbar_e = self.achse.schlag(r.width());
        // Taktlänge am Songende (für die Länge des letzten Abschnitts)
        let takt = zk.takt_bei(p.ende()).laenge();

        // Abschnitte
        let mut marker: Vec<&Marker> = p.marker.iter().collect();
        marker.sort_by(|a, b| a.position.total_cmp(&b.position));
        let ende_projekt = crate::raster::takt_aufrunden(p.ende(), t);
        for (i, m) in marker.iter().enumerate() {
            let e = marker.get(i + 1).map(|n| n.position).unwrap_or(ende_projekt.max(m.position + 4.0 * takt));
            if e < sichtbar_a || m.position > sichtbar_e {
                continue;
            }
            let sr = Rect::from_min_max(pos2(bx(m.position), r.min.y), pos2(bx(e), r.min.y + 18.0));
            pa.rect_filled(sr, 0.0, theme::section());
            malen::vstrich(&pa, sr.max.x - 1.0, sr.min.y, sr.max.y, theme::head());
            if self.abschnitt_umbenennen.as_ref().is_some_and(|(id, _)| id == &m.id) {
                continue;
            }
            malen::text_in(&pa, Rect::from_min_max(pos2(sr.min.x + theme::abstand::S, sr.min.y), pos2(sr.max.x - theme::abstand::S, sr.max.y)), &m.name, theme::schrift_semibold(theme::FS_NEBEN), theme::t());
        }

        // Taktzahlen und Schlagstriche
        // Abstand nach der breitesten sichtbaren Taktzahl, damit nichts überlappt
        let sichtbare: Vec<osynth_modell::Takt> = zk.takte(sichtbar_a.max(0.0), sichtbar_e + 1e-9).take(8192).collect();
        let letzte_zahl = (sichtbare.last().map(|t| t.nummer).unwrap_or(1) + 1).to_string();
        let min_abstand = (malen::textbreite(&pa, &letzte_zahl, theme::schrift(theme::FS_NEBEN)) + 14.0) as f64;
        let kuerzester = sichtbare.iter().map(|t| t.laenge()).fold(f64::MAX, f64::min).clamp(1e-3, 64.0);
        let px_safe = self.achse.px_pro_schlag.max(crate::raster::ZOOM_MIN);
        let mut takt_schritt = 1i64;
        while takt_schritt < (1i64 << 40) && takt_schritt as f64 * kuerzester * px_safe < min_abstand {
            takt_schritt *= 2;
        }
        let zeige_schlaege = self.achse.px_pro_schlag >= 8.0;
        if zeige_schlaege {
            for tk in &sichtbare {
                for q in 1..tk.taktart.zaehler {
                    malen::vstrich(&pa, bx(tk.anfang + q as f64 * tk.zaehlzeit()), r.min.y + 28.0, r.min.y + 33.0, theme::hair());
                }
            }
        }
        for tk in &sichtbare {
            let x = bx(tk.anfang);
            // ein Takt mit Taktartwechsel bekommt immer seine Zahl
            if (tk.nummer - 1) % takt_schritt == 0 {
                malen::vstrich(&pa, x, r.min.y + 20.0, r.min.y + 33.0, theme::ctl_hi());
                pa.text(pos2(x + theme::abstand::S, r.min.y + 20.0 + 5.5), Align2::LEFT_CENTER, tk.nummer.to_string(), theme::schrift(theme::FS_NEBEN), theme::t_2());
            }
        }
        // Loop-Bereich (nur wenn Cycle an, wie Logic)
        let l = p.loop_bereich;
        if l.an {
            let lr = Rect::from_min_max(pos2(bx(l.start), r.min.y + 33.0), pos2(bx(l.ende), r.max.y));
            pa.rect_filled(malen::px_rect(lr, pa.pixels_per_point()), 0.0, theme::amber());
        }
        malen::hstrich(&pa, r.min.x, r.max.x, r.max.y - 1.0, theme::line());

        // Bedienung
        let resp = ui.interact(r, Id::unique("arr-lineal"), Sense::click_and_drag());
        let maus = resp.interact_pointer_pos().or(resp.hover_pos());
        let schlag_bei = |pos: Pos2| self.achse.schlag(pos.x - x0).max(0.0);
        let unten = |pos: Pos2| pos.y >= r.min.y + 28.0;
        if let Some(m) = resp.hover_pos()
            && unten(m) && l.an {
                let nahe = |s: f64| (bx(s) - m.x).abs() < 5.0;
                if nahe(l.start) || nahe(l.ende) {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                }
            }
        let druckpunkt = ui.input(|i| i.pointer.press_origin());
        if resp.drag_started_by(PointerButton::Primary) && let Some(m) = druckpunkt.or(maus) {
            let s = schlag_bei(m);
            if unten(m) {
                let nahe = |x: f64| (bx(x) - m.x).abs() < 5.0;
                self.ziehen = Some(if l.an && nahe(l.start) {
                    Ziehen::LoopStart
                } else if l.an && nahe(l.ende) {
                    Ziehen::LoopEnde
                } else if l.an && s > l.start && s < l.ende {
                    Ziehen::LoopVerschieben { versatz: s - l.start, laenge: l.ende - l.start }
                } else {
                    Ziehen::LoopNeu { anker: self.raster.einrasten(s, t) }
                });
            } else {
                self.ziehen = Some(Ziehen::Position);
            }
        }
        if resp.dragged() && let Some(m) = maus {
            let s = self.raster.einrasten(schlag_bei(m), t);
            let schritt = self.raster.schritt_bei(s, t).unwrap_or(0.25);
            match self.ziehen.clone() {
                Some(Ziehen::LoopNeu { anker }) => {
                    if (s - anker).abs() >= schritt {
                        p.loop_bereich.start = anker.min(s);
                        p.loop_bereich.ende = anker.max(s);
                        p.loop_bereich.an = true;
                    }
                }
                Some(Ziehen::LoopStart) => p.loop_bereich.start = s.min(p.loop_bereich.ende - schritt),
                Some(Ziehen::LoopEnde) => p.loop_bereich.ende = s.max(p.loop_bereich.start + schritt),
                Some(Ziehen::LoopVerschieben { versatz, laenge }) => {
                    let a = self.raster.einrasten(schlag_bei(m) - versatz, t).max(0.0);
                    p.loop_bereich.start = a;
                    p.loop_bereich.ende = a + laenge;
                }
                Some(Ziehen::Position) => aktionen.push(Aktion::Engine(Befehl::Springen(s))),
                _ => {}
            }
        }
        if resp.drag_stopped() {
            self.ziehen = None;
        }
        if resp.clicked() && let Some(m) = maus {
            if unten(m) {
                // Klick in den Loop-Streifen schaltet Cycle (Logic)
                p.loop_bereich.an = !p.loop_bereich.an;
            } else {
                aktionen.push(Aktion::Engine(Befehl::Springen(self.raster.einrasten(schlag_bei(m), t))));
            }
        }
        // Abschnitte: Doppelklick benennt um, Rechtsklick-Menü legt an/löscht
        let ueber_abschnitt = |pos: Pos2| -> Option<String> {
            if pos.y > r.min.y + 18.0 {
                return None;
            }
            let s = schlag_bei(pos);
            marker.iter().rev().find(|m| m.position <= s).map(|m| m.id.clone())
        };
        if resp.double_clicked() && let Some(m) = maus && let Some(id) = ueber_abschnitt(m) {
            let name = p.marker.iter().find(|x| x.id == id).map(|x| x.name.clone()).unwrap_or_default();
            self.abschnitt_umbenennen = Some((id, name));
        }
        let rechtsklick_schlag = resp.interact_pointer_pos().map(|m| (self.raster.abrunden(schlag_bei(m), t), ueber_abschnitt(m)));
        if resp.secondary_clicked() {
            ui.memory_mut(|mem| mem.data.insert_temp(Id::unique("arr-lineal-menue"), rechtsklick_schlag.clone()));
        }
        let gemerkt: Option<(f64, Option<String>)> = ui.memory(|mem| mem.data.get_temp(Id::unique("arr-lineal-menue"))).flatten();
        egui::Popup::context_menu(&resp).frame(malen::menue_rahmen()).show(|ui| {
            let Some((s, abschnitt)) = gemerkt.clone() else { return };
            // auf den Anfang des Takts unter der Maus
            let hier = zk.takt_bei(s);
            let (s, takt) = (hier.anfang, hier.laenge());
            if malen::menue_eintrag(ui, "Abschnitt hier anlegen", "", true).clicked() {
                let n = p.marker.len() + 1;
                p.marker.push(Marker { id: neue_id("marker"), name: format!("Abschnitt {n}"), position: s });
                ui.close();
            }
            if let Some(id) = abschnitt {
                if malen::menue_eintrag(ui, "Abschnitt umbenennen", "", true).clicked() {
                    let name = p.marker.iter().find(|x| x.id == id).map(|x| x.name.clone()).unwrap_or_default();
                    self.abschnitt_umbenennen = Some((id.clone(), name));
                    ui.close();
                }
                if malen::menue_eintrag(ui, "Abschnitt löschen", "", true).clicked() {
                    p.marker.retain(|m| m.id != id);
                    ui.close();
                }
            }
            malen::menue_trenner(ui);
            if malen::menue_eintrag(ui, "Cycle hier (1 Takt)", "", true).clicked() {
                p.loop_bereich = osynth_modell::LoopBereich { an: true, start: s, ende: s + takt };
                ui.close();
            }
        });
        // Umbenennen eines Abschnitts
        if let Some((id, puffer)) = &mut self.abschnitt_umbenennen {
            let Some(m) = p.marker.iter_mut().find(|m| &m.id == id) else {
                self.abschnitt_umbenennen = None;
                return;
            };
            let er = Rect::from_min_size(pos2(bx(m.position) + 2.0, r.min.y + 1.0), vec2(160.0, 16.0));
            let te = egui::TextEdit::singleline(puffer).font(theme::schrift_semibold(theme::FS_NEBEN)).frame(egui::Frame::NONE).margin(egui::Margin::symmetric(5, 1)).text_color(theme::t_hi());
            pa.rect_filled(er, theme::ecke_s(), theme::ctl_hi());
            let r2 = ui.put(er, te);
            r2.request_focus();
            if r2.lost_focus() {
                if !ui.input(|i| i.key_pressed(egui::Key::Escape)) && !puffer.trim().is_empty() {
                    m.name = puffer.trim().to_string();
                }
                self.abschnitt_umbenennen = None;
            }
        }
        let _ = st;
    }

    // ---------------------------------------------------------------------------------
    // Spurköpfe
    // ---------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn koepfe(&mut self, ui: &mut egui::Ui, r: Rect, p: &mut Projekt, st: &Status, auswahl: &mut Auswahl, aktionen: &mut Vec<Aktion>, uebersicht: &crate::spuren::SpurUebersicht) {
        let pa = ui.painter().with_clip_rect(r);
        pa.rect_filled(r, 0.0, theme::panel());
        let kopf = Rect::from_min_size(r.min, vec2(r.width() - 1.0, 40.0));
        // unter dem Kopf „n Spuren“ liegt links die globale Spur (OSY-23), dann die Spurköpfe
        let zeilen = Rect::from_min_max(pos2(r.min.x, kopf.max.y + self.tempospur.hoehe()), pos2(r.max.x - 1.0, r.max.y));
        self.koepfe_rect = zeilen;
        // Spuren (W7: Busse direkt per Feld-Entpacken leihen statt jedes Bild zu klonen)
        let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(zeilen).id_salt("arr-koepfe"));
        kind.set_clip_rect(zeilen.intersect(ui.clip_rect()));
        let anzahl = p.spuren.len();
        let zl = self.zeilen.clone();
        // OSY-31: Ordner-Kontext und sichtbare IDs in O(T) aus der vorberechneten Übersicht lesen
        let ordner_infos: Vec<(usize, Option<(String, u8, bool)>)> = p
            .spuren
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let kinder = if s.ist_ordner() { uebersicht.kinder_anzahl[i] } else { 0 };
                let eltern = uebersicht.eltern[i].map(|ei| {
                    let e = &p.spuren[ei];
                    (e.name.clone(), e.farbe, e.ist_summen_stapel())
                });
                (kinder, eltern)
            })
            .collect();
        let sichtbare_ids: Vec<String> = p
            .spuren
            .iter()
            .enumerate()
            .filter(|(i, _)| uebersicht.sichtbar_arr[*i])
            .map(|(_, s)| s.id.clone())
            .collect();
        let zeige_verstecken = self.zeige_verstecken_knoepfe(p);
        let versteckt_n = p.anzahl_versteckter_spuren();
        let mods = ui.input(|i| i.modifiers);
        {
            let Projekt { spuren, busse, .. } = p;
            for (i, spur) in spuren.iter_mut().enumerate() {
                let y = zeilen.min.y + zl.y(i) - self.scroll_y;
                let h = zl.h(i);
                if h <= 0.0 || y > zeilen.max.y || y + h < zeilen.min.y {
                    continue;
                }
                let zr = Rect::from_min_size(pos2(zeilen.min.x, y), vec2(zeilen.width(), h - 1.0));
                let gewaehlt = auswahl.ist_spur_gewaehlt(&spur.id);
                let (kinder, ref eltern) = ordner_infos[i];
                let octx = crate::spurkopf::OrdnerKontext {
                    kinder,
                    eltern: eltern.as_ref().map(|(n, f, sum)| (n.as_str(), *f, *sum)),
                    zeige_verstecken,
                };
                let (resp, auf_bedienung) = crate::spurkopf::spurkopf_mit_ordner(&mut kind, zr, spur, busse, st, gewaehlt, octx);
            // OSY-8: Ziehen auf freier Fläche des Kopfs verschiebt die Spur
            if resp.drag_started_by(PointerButton::Primary) && !auf_bedienung && self.hoehe_ziehen.is_none() {
                self.spur_ziehen = Some(spur.id.clone());
                if !auswahl.ist_spur_gewaehlt(&spur.id) {
                    auswahl.spur_setzen(spur.id.clone());
                }
                self.kopf_geklickt = Some(spur.id.clone());
            }
            malen::hstrich(&pa, zr.min.x, zr.max.x, zr.max.y, theme::line());
            // Höhe der Spur: am unteren Rand ziehen (Logic); Doppelklick setzt zurück
            let rand = Rect::from_min_max(pos2(zr.min.x, zr.max.y - 3.0), pos2(zr.max.x, zr.max.y + 3.0));
            let rr = kind.interact(rand, Id::unique(("arr-spurhoehe", spur.id.as_str())), Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
            if rr.drag_started() {
                self.hoehe_ziehen = Some((spur.id.clone(), h / self.v_zoom));
            }
            if rr.dragged()
                && let Some((id, basis)) = &mut self.hoehe_ziehen
                && id == &spur.id
            {
                *basis += rr.drag_delta().y / self.v_zoom;
                spur.hoehe = Some(basis.clamp(SPUR_H_MIN, 400.0).round());
            }
            if rr.drag_stopped() {
                self.hoehe_ziehen = None;
            }
            if rr.double_clicked() {
                spur.hoehe = None;
            }
            if resp.clicked() {
                if mods.ctrl || mods.command {
                    auswahl.spur_umschalten(spur.id.clone());
                } else if mods.shift {
                    auswahl.spur_bereich(&sichtbare_ids, &spur.id);
                } else {
                    auswahl.spur_setzen(spur.id.clone());
                }
                self.kopf_geklickt = Some(spur.id.clone());
            } else if resp.secondary_clicked() {
                if !auswahl.ist_spur_gewaehlt(&spur.id) {
                    auswahl.spur_setzen(spur.id.clone());
                }
                self.kopf_geklickt = Some(spur.id.clone());
            }
            // Klick in den Spurkopf wählt die Spur statt der Clips (OSY-53: danach löscht Entf
            // die Spur). Leicht änderbare Stelle, Frage an Steven im Bericht.
            if resp.clicked() && KOPF_KLICK_HEBT_CLIPAUSWAHL_AUF {
                auswahl.clips.clear();
            }
            let stapel_ids = if auswahl.ist_spur_gewaehlt(&spur.id) {
                auswahl.gewaehlte_spuren()
            } else {
                vec![spur.id.clone()]
            };
            resp.context_menu(|ui| {
                ui.set_min_width(220.0);
                // feste Breite: ohne Obergrenze wird das Menü so breit wie der Platz daneben
                ui.set_max_width(280.0);
                malen::menue_titel(ui, if spur.ist_ordner() { "Stapel" } else { "Spur" });
                if let Some(info) = spur.ordner.as_mut() {
                    let klapp = if info.eingeklappt { "Stapel aufklappen" } else { "Stapel einklappen" };
                    if malen::menue_eintrag(ui, klapp, "", true).clicked() {
                        info.eingeklappt = !info.eingeklappt;
                        ui.close();
                    }
                    let wechseln = if info.art == osynth_modell::OrdnerArt::SummenStapel {
                        "In Ordner-Stapel umwandeln"
                    } else {
                        "In Summen-Stapel umwandeln"
                    };
                    if malen::menue_eintrag(ui, wechseln, "", true).clicked() {
                        info.art = if info.art == osynth_modell::OrdnerArt::SummenStapel {
                            osynth_modell::OrdnerArt::OrdnerStapel
                        } else {
                            osynth_modell::OrdnerArt::SummenStapel
                        };
                        ui.close();
                    }
                    if malen::menue_eintrag(ui, "Stapel auflösen", "", true).clicked() {
                        aktionen.push(Aktion::OrdnerAufloesen(spur.id.clone()));
                        ui.close();
                    }
                    malen::menue_trenner(ui);
                } else {
                    if malen::menue_eintrag(ui, "Summen-Stapel anlegen", &crate::tasten::text(Taste::SpurStapel), true).clicked() {
                        aktionen.push(Aktion::OrdnerAnlegen { spuren: stapel_ids.clone(), art: osynth_modell::OrdnerArt::SummenStapel });
                        ui.close();
                    }
                    if malen::menue_eintrag(ui, "Ordner-Stapel anlegen", "", true).clicked() {
                        aktionen.push(Aktion::OrdnerAnlegen { spuren: stapel_ids.clone(), art: osynth_modell::OrdnerArt::OrdnerStapel });
                        ui.close();
                    }
                    malen::menue_trenner(ui);
                }
                // OSY-32: Spur einfrieren / auftauen (pre-fader WAV, Plugins gestoppt)
                if !spur.ist_ordner() {
                    if spur.ist_eingefroren() {
                        if malen::menue_eintrag(ui, "Spur auftauen", "", true).clicked() {
                            aktionen.push(Aktion::SpurAuftauen(spur.id.clone()));
                            ui.close();
                        }
                    } else {
                        let hat_clips = spur.clips.iter().any(|c| !c.stumm && c.laenge > 0.0);
                        if malen::menue_eintrag(ui, "Spur einfrieren", "", hat_clips).clicked() {
                            aktionen.push(Aktion::SpurEinfrieren { spur: spur.id.clone(), mit_effekten: true });
                            ui.close();
                        }
                        if malen::menue_eintrag(ui, "Spur einfrieren (nur Instrument)", "", hat_clips).clicked() {
                            aktionen.push(Aktion::SpurEinfrieren { spur: spur.id.clone(), mit_effekten: false });
                            ui.close();
                        }
                    }
                    malen::menue_trenner(ui);
                }
                if malen::menue_eintrag(ui, "Höhe zurücksetzen", "", spur.hoehe.is_some()).clicked() {
                    spur.hoehe = None;
                    ui.close();
                }
                // OSY-225: Spur verstecken (Logic Hide)
                let h_eintrag = match (spur.ist_ordner(), spur.versteckt) {
                    (true, true) => "Stapel nicht mehr verstecken",
                    (true, false) => "Stapel verstecken",
                    (false, true) => "Spur nicht mehr verstecken",
                    (false, false) => "Spur verstecken",
                };
                if malen::menue_eintrag(ui, h_eintrag, if spur.versteckt { malen::HAKEN } else { "" }, true).clicked() {
                    spur.versteckt = !spur.versteckt;
                    ui.close();
                }
                // OSY-9: wie Logic „Neue Spur mit gleichen Einstellungen“ (Strg+D), auf Wunsch mit Clips
                if !spur.ist_ordner() {
                    if malen::menue_eintrag(ui, "Spur duplizieren", &crate::tasten::text(Taste::SpurDuplizieren), true).clicked() {
                        aktionen.push(Aktion::SpurDuplizieren { spur: Some(spur.id.clone()), mit_clips: false });
                        ui.close();
                    }
                    if malen::menue_eintrag(ui, "Spur mit Clips duplizieren", "", true).clicked() {
                        aktionen.push(Aktion::SpurDuplizieren { spur: Some(spur.id.clone()), mit_clips: true });
                        ui.close();
                    }
                }
                malen::menue_trenner(ui);
                // OSY-53: wie Strg+Rücktaste, Plugins mit ihrem Zustand, Strg+Z holt sie zurück
                if malen::menue_eintrag(ui, if spur.ist_ordner() { "Stapel löschen" } else { "Spur löschen" }, &crate::tasten::text(Taste::SpurLoeschen), true).clicked() {
                    aktionen.push(Aktion::SpurLoeschen { spur: Some(spur.id.clone()) });
                    ui.close();
                }
                // OSY-27: Werks-Kit laden bzw. wechseln
                if !spur.ist_ordner() {
                    crate::werkskit::kopf_menue(ui, spur, aktionen);
                }
            });
            }
            // OSY-64: eingeblendete Bus- und Master-Spuren am Ende des Arrangements
            let mut zi = spuren.len();
            for bus in busse.iter_mut() {
                if !bus.im_arrangement {
                    continue;
                }
                let y = zeilen.min.y + zl.y(zi) - self.scroll_y;
                let h = zl.h(zi);
                zi += 1;
                if h <= 0.0 || y > zeilen.max.y || y + h < zeilen.min.y {
                    continue;
                }
                let zr = Rect::from_min_size(pos2(zeilen.min.x, y), vec2(zeilen.width(), h - 1.0));
                let gewaehlt = crate::mixer::KanalId::Bus(bus.id.clone()).ist_ausgewaehlt(auswahl);
                let badge = if bus.ist_return { "Return" } else { "Bus" };
                let resp = crate::spurkopf::kanalkopf(&mut kind, zr, &bus.id, &bus.name, badge, Some(bus.farbe), &mut bus.kanal, st, gewaehlt, false);
                malen::hstrich(&pa, zr.min.x, zr.max.x, zr.max.y, theme::line());
                if resp.clicked() || resp.secondary_clicked() {
                    crate::mixer::KanalId::Bus(bus.id.clone()).auswaehlen(auswahl);
                    auswahl.clips.clear();
                }
                resp.context_menu(|ui| {
                    ui.set_min_width(200.0);
                    malen::menue_titel(ui, badge);
                    if malen::menue_eintrag(ui, "Aus Arrangement ausblenden", "", true).clicked() {
                        bus.im_arrangement = false;
                        ui.close();
                    }
                });
            }
        }
        if p.master_im_arrangement {
            let zi = p.spuren.len() + p.busse.iter().filter(|b| b.im_arrangement).count();
            let y = zeilen.min.y + zl.y(zi) - self.scroll_y;
            let h = zl.h(zi);
            if h > 0.0 && y <= zeilen.max.y && y + h >= zeilen.min.y {
                let zr = Rect::from_min_size(pos2(zeilen.min.x, y), vec2(zeilen.width(), h - 1.0));
                let gewaehlt = crate::mixer::KanalId::Master.ist_ausgewaehlt(auswahl);
                let resp = crate::spurkopf::kanalkopf(&mut kind, zr, crate::automation::MASTER, "Master", "Master", None, &mut p.master, st, gewaehlt, true);
                malen::hstrich(&pa, zr.min.x, zr.max.x, zr.max.y, theme::line());
                if resp.clicked() || resp.secondary_clicked() {
                    crate::mixer::KanalId::Master.auswaehlen(auswahl);
                    auswahl.clips.clear();
                }
                resp.context_menu(|ui| {
                    ui.set_min_width(200.0);
                    malen::menue_titel(ui, "Master");
                    if malen::menue_eintrag(ui, "Aus Arrangement ausblenden", "", true).clicked() {
                        p.master_im_arrangement = false;
                        ui.close();
                    }
                });
            }
        }
        // Kopf „8 Spuren +“ zuletzt, liegt über gescrollten Zeilen
        pa.rect_filled(kopf, 0.0, theme::head());
        malen::hstrich(&pa, kopf.min.x, kopf.max.x, kopf.max.y - 1.0, theme::line());
        let ausgeblendet = if p.versteckte_spuren_ausblenden { versteckt_n } else { 0 };
        let text = match (anzahl, ausgeblendet) {
            (1, 0) => "1 Spur".to_string(),
            (n, 0) => format!("{n} Spuren"),
            (n, v) => format!("{} Spuren ({v} verst.)", n.saturating_sub(v)),
        };
        pa.text(pos2(kopf.min.x + theme::abstand::L, kopf.center().y), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_TEXT), theme::t_3());
        let (rs, _) = malen::grp(ui, Id::unique("arr-plus"), pos2(kopf.max.x - theme::abstand::L - 30.0, kopf.center().y), GrpArt::Klein, &[Segment::icon(Icon::Plus).tipp("Spur hinzufügen")]);
        egui::Popup::menu(&rs[0]).frame(malen::menue_rahmen()).gap(4.0).show(|ui| {
            ui.set_min_width(220.0);
            ui.set_max_width(280.0);
            for (art, name) in [(SpurArt::Audio, "Audiospur"), (SpurArt::Midi, "MIDI-Spur")] {
                if malen::menue_eintrag(ui, name, "", true).clicked() {
                    let nach = auswahl.spur.as_deref().and_then(|id| p.spuren.iter().position(|s| s.id == id));
                    let n = p.spuren.iter().filter(|s| s.art == art).count() + 1;
                    let titel = match art {
                        SpurArt::Audio => format!("Audio {n}"),
                        SpurArt::Midi => format!("MIDI {n}"),
                    };
                    p.spur_hinzufuegen(&titel, art);
                    let neu = p.spuren.pop().unwrap();
                    auswahl.spur = Some(neu.id.clone());
                    let pos = nach.map(|i| i + 1).unwrap_or(p.spuren.len());
                    p.spuren.insert(pos, neu);
                    ui.close();
                }
            }
            // OSY-26: MIDI-Spur mit dem eingebauten Drum-Kit für den Step-Sequencer
            if malen::menue_eintrag(ui, "Spur mit Drum-Kit", "", true).clicked() {
                let i = crate::steps::drum_spur_anlegen(p);
                auswahl.spur = Some(p.spuren[i].id.clone());
                ui.close();
            }
            // OSY-99: MIDI-Spur mit dem eingebauten OSYNTH Sampler
            if malen::menue_eintrag(ui, "Spur mit OSYNTH Sampler", "", true).clicked() {
                aktionen.push(Aktion::Sampler(crate::eigen::sampler::SamplerAktion::NeueSpurLeer));
                ui.close();
            }
            // OSY-27: dasselbe mit einem der drei Werks-Kits
            crate::werkskit::spur_menue(ui, aktionen);
            // OSY-64: Busse und Master als Spuren im Arrangement ein-/ausblenden
            malen::menue_trenner(ui);
            malen::menue_titel(ui, "Busse & Master");
            let m_haken = if p.master_im_arrangement { malen::HAKEN } else { "" };
            if malen::menue_eintrag(ui, "Master-Spur anzeigen", m_haken, true).clicked() {
                p.master_im_arrangement = !p.master_im_arrangement;
                ui.close();
            }
            for b in &mut p.busse {
                let haken = if b.im_arrangement { malen::HAKEN } else { "" };
                let label = format!("Bus „{}“ anzeigen", b.name);
                if malen::menue_eintrag(ui, &label, haken, true).clicked() {
                    b.im_arrangement = !b.im_arrangement;
                    ui.close();
                }
            }
        });
    }

    // ---------------------------------------------------------------------------------
    // Spuren und Clips
    // ---------------------------------------------------------------------------------

    #[allow(clippy::too_many_arguments)]
    fn spuren(
        &mut self,
        ui: &mut egui::Ui,
        r: Rect,
        ppp: f32,
        p: &mut Projekt,
        st: &Status,
        auswahl: &mut Auswahl,
        aktionen: &mut Vec<Aktion>,
        wellen: &mut Wellenformen,
        sample_pfad: &dyn Fn(&SampleVerweis) -> PathBuf,
        extern_ziehen: Option<Pos2>,
        uebersicht: &crate::spuren::SpurUebersicht,
    ) {
        let pa = ui.painter().with_clip_rect(r);
        let zk = p.zeitkarte();
        let t = &zk;
        let x0 = r.min.x;
        let zl = self.zeilen.clone();
        let sichtbar_a = self.achse.links;
        let sichtbar_e = self.achse.schlag(r.width());

        // Spur-Streifen (wechselnde Zeilenhelligkeit im A-Design, gewählte Spur hervorgehoben)
        for (i, s) in p.spuren.iter().enumerate() {
            let h = zl.h(i);
            if h <= 0.0 {
                continue;
            }
            let y = r.min.y + zl.y(i) - self.scroll_y;
            if y > r.max.y || y + h < r.min.y {
                continue;
            }
            let bg = if auswahl.ist_spur_gewaehlt(&s.id) {
                theme::spur_aktiv()
            } else if s.ist_ordner() {
                theme::ordner_spur()
            } else if i % 2 == 1 {
                theme::lane_alt()
            } else {
                theme::lane()
            };
            pa.rect_filled(Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), h - 1.0)), 0.0, bg);
        }
        {
            let mut zi = p.spuren.len();
            for b in &p.busse {
                if !b.im_arrangement {
                    continue;
                }
                let y = r.min.y + zl.y(zi) - self.scroll_y;
                let h = zl.h(zi);
                zi += 1;
                if h <= 0.0 || y > r.max.y || y + h < r.min.y {
                    continue;
                }
                let bg = if crate::mixer::KanalId::Bus(b.id.clone()).ist_ausgewaehlt(auswahl) {
                    theme::spur_aktiv()
                } else {
                    crate::widgets::zug_bus()
                };
                pa.rect_filled(Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), h - 1.0)), 0.0, bg);
            }
            if p.master_im_arrangement {
                let y = r.min.y + zl.y(zi) - self.scroll_y;
                let h = zl.h(zi);
                if h > 0.0 && y <= r.max.y && y + h >= r.min.y {
                    let bg = if crate::mixer::KanalId::Master.ist_ausgewaehlt(auswahl) {
                        theme::spur_aktiv()
                    } else {
                        crate::widgets::zug_master()
                    };
                    pa.rect_filled(Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), h - 1.0)), 0.0, bg);
                }
            }
        }
        // Raster: Takt-Streifen (20 breit, wie F) und Linien (OSY-4)
        malen::raster(&pa, r, &self.achse, t, self.raster.wert, malen::RasterFlaeche::Arrangement);
        // Zeilenlinien (inkl. Bus- und Master-Spuren)
        for i in 0..zl.anzahl() {
            if zl.h(i) <= 0.0 {
                continue;
            }
            let y = r.min.y + zl.y(i + 1) - self.scroll_y - 1.0;
            if y >= r.min.y - 1.0 && y <= r.max.y {
                malen::hstrich(&pa, r.min.x, r.max.x, y, theme::line());
            }
        }
        // Ruhiger Hinweis auf Bus-/Master-Zeilen, solange Unterspuren (Taste A) zu sind
        if !self.auto.sichtbar {
            for zi in p.spuren.len()..zl.anzahl() {
                let y = r.min.y + zl.y(zi) - self.scroll_y;
                let h = zl.h(zi);
                if h > 0.0 && y <= r.max.y && y + h >= r.min.y {
                    pa.text(
                        pos2(r.min.x + theme::abstand::L, y + h * 0.5),
                        Align2::LEFT_CENTER,
                        "Automation mit A einblenden",
                        theme::schrift(theme::FS_NEBEN),
                        theme::t_3().gamma_multiply(0.75),
                    );
                }
            }
        }

        // Clips (und Übersichtsbalken auf Ordner-Spuren, OSY-31)
        let maus = ui.ctx().pointer_hover_pos().filter(|m| r.contains(*m));
        let mut treffer: Vec<(String, Rect, usize)> = Vec::new();
        let px = self.achse.px_pro_schlag;
        let gewaehlte_clips: HashSet<&str> = auswahl.clips.iter().map(String::as_str).collect();
        for (si, spur) in p.spuren.iter().enumerate() {
            let y = r.min.y + zl.y(si) - self.scroll_y;
            let zh = zl.h(si);
            if zh <= 0.0 || y > r.max.y || y + zh < r.min.y {
                continue;
            }
            if spur.ist_ordner() {
                let kinder_idx = &uebersicht.kinder_indizes[si];
                if !kinder_idx.is_empty() {
                    let innen_h = (zh - 10.0).max(8.0);
                    let bahn_h = (innen_h / kinder_idx.len() as f32).clamp(4.0, 14.0);
                    let ges_h = bahn_h * kinder_idx.len() as f32;
                    let start_y = y + (zh - ges_h) / 2.0;
                    for (ki, &k_idx) in kinder_idx.iter().enumerate() {
                        let kind = &p.spuren[k_idx];
                        let ky = start_y + ki as f32 * bahn_h;
                        for c in &kind.clips {
                            if c.position + c.laenge < sichtbar_a || c.position > sichtbar_e {
                                continue;
                            }
                            let cr = Rect::from_min_max(
                                pos2(x0 + self.achse.x(c.position) + 1.0, ky + 1.0),
                                pos2(x0 + self.achse.x(c.position + c.laenge) - 1.0, ky + bahn_h - 1.0),
                            );
                            if cr.width() >= 1.5 {
                                let cf = theme::spurfarbe(c.farbe.unwrap_or(kind.farbe));
                                pa.rect_filled(cr, theme::ecke_s(), cf.gamma_multiply(0.55));
                            }
                        }
                    }
                }
                continue;
            }
            let spur_farbe = spur.farbe;
            let ist_eingefroren = spur.ist_eingefroren();
            if ist_eingefroren {
                pa.rect_filled(Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), zh - 1.0)), 0.0, theme::eis().gamma_multiply(0.05));
            }
            for c in &spur.clips {
                if c.position + c.laenge < sichtbar_a || c.position > sichtbar_e {
                    continue;
                }
                let cr = Rect::from_min_max(pos2(x0 + self.achse.x(c.position) + 1.0, y + 4.0), pos2(x0 + self.achse.x(c.position + c.laenge) - 1.0, y + zh - 1.0 - 4.0));
                let cr = malen::px_rect(cr, ppp);
                if cr.width() < 1.0 {
                    continue;
                }
                treffer.push((c.id.clone(), cr, si));
                let gewaehlt = gewaehlte_clips.contains(c.id.as_str());
                let farbe = theme::spurfarbe(c.farbe.unwrap_or(spur_farbe));
                // OSY-27: Drummer-Clips tragen ◆ vor dem Namen (ohne den gesamten Clip zu klonen)
                let ist_drummer = p.drummer_clip(c);
                clip_zeichnen_mit_marke(&pa, cr, c, ist_drummer, farbe, gewaehlt, px, &zk, wellen, sample_pfad, ui.ctx());
                // OSY-26: Steps eines Muster-Clips
                if let Some(m) = p.muster_von(c) {
                    crate::steps::clip_vorschau(&pa, cr, c, m, px);
                }
                if ist_eingefroren {
                    pa.rect_filled(cr, theme::ecke_s(), theme::EIS_SCHLEIER);
                    pa.rect_filled(
                        Rect::from_min_size(cr.min, vec2(cr.width(), 2.0)),
                        CornerRadius { nw: theme::RADIUS_S as u8, ne: theme::RADIUS_S as u8, sw: 0, se: 0 },
                        theme::eis(),
                    );
                }
            }
        }
        // laufende Aufnahme: roter Clip wächst auf jeder Spur mit R mit
        if let Some((start, jetzt)) = self.aufnahme {
            let l = p.loop_bereich;
            // im Cycle springt die Position zurück: dann bis zum Loop-Ende zeichnen
            let ende = if jetzt < start && l.an { l.ende } else { jetzt };
            for (si, spur) in p.spuren.iter().enumerate().filter(|(_, s)| s.aufnahme) {
                let y = r.min.y + zl.y(si) - self.scroll_y;
                let cr = Rect::from_min_max(pos2(x0 + self.achse.x(start) + 1.0, y + 4.0), pos2(x0 + self.achse.x(ende.max(start)), y + zl.h(si) - 5.0));
                if cr.width() <= 1.0 {
                    continue;
                }
                let cr = malen::px_rect(cr, ppp);
                pa.rect_filled(cr, theme::ecke_s(), schattieren(theme::red(), -0.45));
                let kopf = Rect::from_min_size(cr.min, vec2(cr.width(), 17.0f32.min(cr.height())));
                pa.rect_filled(kopf, CornerRadius { nw: theme::RADIUS_S as u8, ne: theme::RADIUS_S as u8, sw: 0, se: 0 }, theme::red());
                malen::text_in(&pa.with_clip_rect(cr.intersect(pa.clip_rect())), Rect::from_min_max(pos2(kopf.min.x + theme::abstand::S, kopf.min.y), kopf.max), &format!("{} (Aufnahme)", spur.name), theme::schrift_semibold(theme::FS_NEBEN), theme::WEISS);
            }
        }

        // Marquee-Bereich über den Clips (OSY-54)
        self.marquee_zeichnen(&pa, p);

        // Bedienung
        let clip_bei = |m: Pos2| treffer.iter().rev().find(|t| t.1.contains(m)).cloned();
        let ueber_clip = maus.and_then(clip_bei);
        let resp = ui.interact(r, Id::unique("arr-spuren"), Sense::click_and_drag());
        // Flex-Werkzeug (OSY-55): eigene Fläche je Audioclip, nach der Spurfläche angemeldet,
        // bekommt Klicks im Clip zuerst (Logic: mit Flex wählt ein Klick nicht aus)
        if self.werkzeug == Werkzeug::Flex {
            for (id, cr, _) in &treffer {
                let Some(clip) = b::clip(p, id).cloned() else { continue };
                if !matches!(clip.inhalt, ClipInhalt::Audio(_)) {
                    continue;
                }
                let koerper = Rect::from_min_max(pos2(cr.min.x, cr.min.y + crate::clipgriffe::kopf_h(*cr)), cr.max).intersect(r);
                let d = crate::flex::FlexDaten { clip: &clip, tempo: zk.tempo_bei(clip.position.max(0.0)), takte: &zk, px_pro_schlag: self.achse.px_pro_schlag, raster: self.raster, sample_pfad };
                if let Some(a) = crate::flex::arrangement_bedienen(ui, koerper, &d)
                    && let Some(ClipInhalt::Audio(x)) = b::clip_mut(p, id).map(|c| &mut c.inhalt)
                {
                    a.anwenden(x);
                }
            }
        }
        let mods = ui.input(|i| i.modifiers);
        if maus.is_some() {
            self.wz.maus = maus;
        }
        // Werkzeug des Drucks (OSY-54): links, Strg+links oder rechts laut Einstellung;
        // Strg+Alt auf einem Clip im Zeiger-Werkzeug schaltet direkt auf Slip-Editing (OSY-149).
        let links_wz = self.werkzeug;
        let strg_alt_slip = |rechts: bool, ueber: bool| !rechts && links_wz == Werkzeug::Zeiger && (mods.ctrl || mods.command) && mods.alt && ueber;
        let (druck_l, druck_r, los, unten) = ui.input(|i| (i.pointer.primary_pressed(), i.pointer.secondary_pressed(), i.pointer.any_released(), i.pointer.any_down()));
        if (druck_l || druck_r) && resp.hovered() && self.wz.druck.is_none() {
            let rechts = druck_r && !druck_l;
            self.wz.druck = if strg_alt_slip(rechts, ueber_clip.is_some()) {
                Some((Werkzeug::Slip, false))
            } else {
                werkzeuge::werkzeug_fuer(self.werkzeug, self.werkzeug_strg, self.werkzeug_rechts, rechts, &mods).map(|w| (w, rechts))
            };
            if let (Some((w, _)), Some(m)) = (self.wz.druck, maus) {
                // ein Druck neben dem Bereich hebt ihn auf (Zeiger und Schere darin teilen ihn)
                if w != Werkzeug::Marquee && !(matches!(w, Werkzeug::Zeiger | Werkzeug::Schere) && self.ueber_marquee(p, m)) {
                    self.wz.marquee = None;
                }
                if w.ueber_geste() {
                    // af-58: Länge der Samples für die Überblendung (aus den Wellenform-Übersichten)
                    let mut dauer = |a: &osynth_modell::AudioClip| wellen.holen(&a.sample.inhalt, || sample_pfad(&a.sample), ui.ctx()).map(|u| u.dauer_s());
                    self.geste_druecken(w, m, &mods, ueber_clip.as_ref(), p, auswahl, aktionen, &mut dauer);
                }
            }
        }
        let wz = match self.wz.druck {
            Some((w, _)) => w,
            None if strg_alt_slip(false, ueber_clip.is_some()) => Werkzeug::Slip,
            None => werkzeuge::werkzeug_fuer(self.werkzeug, self.werkzeug_strg, None, false, &mods).unwrap_or_default(),
        };
        let sekundaer = self.wz.druck.is_some_and(|d| d.1);
        // Zeiger, Stift, Schere und Kleben laufen über Ziehen/Klicken unten, die übrigen als Geste
        let alt_wz = !wz.ueber_geste();
        if self.wz.geste.is_some()
            && let Some(m) = ui.ctx().pointer_latest_pos()
        {
            self.geste_fuehren(ui, &pa, m, &mods, los || !unten, &treffer, p, auswahl, aktionen);
        }
        if self.ziehen.is_none() && self.wz.geste.is_none() && maus.is_some() {
            self.werkzeug_zeiger(ui.ctx(), wz, ueber_clip.is_some());
        }
        let achse = self.achse;
        let scroll_y = self.scroll_y;
        let anzahl = p.spuren.len();
        let schlag_bei = |pos: Pos2| achse.schlag(pos.x - x0).max(0.0);
        let spur_bei = |pos: Pos2| -> Option<usize> { zl.bei(pos.y - r.min.y + scroll_y).filter(|&i| i < anzahl) };
        // Rand eines Clips unter der Maus?
        let rand = |m: Pos2, cr: Rect| -> Option<bool> {
            let g = (cr.width() / 4.0).min(6.0);
            if m.x >= cr.max.x - g {
                Some(true)
            } else if m.x <= cr.min.x + g {
                Some(false)
            } else {
                None
            }
        };
        if let (Some(m), Some((_, cr, _))) = (maus, &ueber_clip)
            && matches!(wz, Werkzeug::Zeiger | Werkzeug::Stift)
            && self.ziehen.is_none()
            && rand(m, *cr).is_some()
        {
            ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
        }
        // Griffe am Clip (Blenden, Pegel, Loop): beim Überfahren zeigen, beim Ziehen halten
        let griff_hover = match (&self.ziehen, maus, &ueber_clip) {
            (None, Some(m), Some((id, cr, _))) if wz == Werkzeug::Zeiger => b::clip(p, id)
                .and_then(|c| crate::clipgriffe::griff_bei(m, *cr, c, px))
                .filter(|g| !(crate::raster::fein_trim(&mods) && *g == crate::clipgriffe::Griff::Schleife))
                .map(|g| (id.clone(), *cr, g)),
            _ => None,
        };
        if let Some((_, _, g)) = &griff_hover {
            ui.ctx().set_cursor_icon(crate::clipgriffe::zeiger(*g));
        }
        let griff_zeigen = match (&self.ziehen, &ueber_clip) {
            (Some(Ziehen::Griff(z)), _) => treffer.iter().find(|t| t.0 == z.id).map(|t| (t.0.clone(), t.1, Some(z.griff))),
            (None, Some((id, cr, _))) if wz == Werkzeug::Zeiger => Some((id.clone(), *cr, griff_hover.as_ref().map(|g| g.2))),
            _ => None,
        };
        if let Some((id, cr, aktiv)) = griff_zeigen
            && let Some(c) = b::clip(p, &id)
        {
            crate::clipgriffe::griffe_zeichnen(&pa.with_clip_rect(cr.intersect(r)), cr, c, px, aktiv);
            if let Some(Ziehen::Griff(z)) = &self.ziehen {
                ui.ctx().set_cursor_icon(crate::clipgriffe::zeiger(z.griff));
            }
        }
        // Schere: Schnittlinie zeigen
        if wz == Werkzeug::Schere && let (Some(m), Some((_, cr, _))) = (maus, &ueber_clip) {
            let s = self.raster.einrasten(schlag_bei(m), t);
            let x = x0 + self.achse.x(s);
            if x > cr.min.x && x < cr.max.x {
                malen::vlinie(&pa, x, cr.min.y, cr.max.y, theme::WEISS);
            }
        }

        // Ziehen beginnt dort, wo gedrückt wurde (nicht erst nach der Ziehschwelle)
        let druckpunkt = ui.input(|i| i.pointer.press_origin());
        if resp.drag_started() && self.wz.druck.is_some() && alt_wz && let Some(m) = druckpunkt.or(resp.interact_pointer_pos()) {
            let s = schlag_bei(m);
            let si = spur_bei(m);
            let start_clip = clip_bei(m);
            self.wz.marquee = None;
            match (&start_clip, wz) {
                (Some(_), Werkzeug::Schere | Werkzeug::Kleben) => {}
                (Some((id, cr, csi)), _) => {
                    if p.spuren.get(*csi).is_some_and(|s| s.ist_eingefroren()) {
                        auswahl.spur_setzen(p.spuren[*csi].id.clone());
                        aktionen.push(Aktion::Meldung("Spur ist eingefroren – zum Bearbeiten auftauen".into()));
                    } else {
                    if !auswahl.clips.contains(id) {
                        if !mods.shift {
                            auswahl.clips.clear();
                        }
                        auswahl.clips.push(id.clone());
                    }
                    let griff = b::clip(p, id)
                        .filter(|_| wz == Werkzeug::Zeiger)
                        .and_then(|c| crate::clipgriffe::griff_bei(m, *cr, c, px))
                        // OSY-226: Mit Alt an der rechten Kante immer fein trimmen statt Loop-Griff greifen
                        .filter(|g| !(crate::raster::fein_trim(&mods) && *g == crate::clipgriffe::Griff::Schleife));
                    let mut dauer = |a: &osynth_modell::AudioClip| wellen.holen(&a.sample.inhalt, || sample_pfad(&a.sample), ui.ctx()).map(|u| u.dauer_s());
                    if wz == Werkzeug::Slip {
                        let urspruenge = auswahl
                            .clips
                            .iter()
                            .filter_map(|cid| {
                                let c = b::clip(p, cid)?.clone();
                                let d = match &c.inhalt {
                                    ClipInhalt::Audio(a) => dauer(a),
                                    _ => None,
                                };
                                Some((cid.clone(), c, d))
                            })
                            .collect();
                        self.ziehen = Some(Ziehen::Slip { start_schlag: s, frei_start: mods.alt, urspruenge });
                    } else if let Some(z) = griff.and_then(|g| crate::clipgriffe::ziehen_beginnen(p, &auswahl.clips, id, g, m, &mut dauer)) {
                        self.ziehen = Some(Ziehen::Griff(z));
                    } else if let Some(re) = rand(m, *cr) {
                        if let Some(c) = b::clip(p, id) {
                            self.ziehen = Some(Ziehen::Rand { id: id.clone(), rechts: re, ursprung: c.clone() });
                        }
                    } else {
                        if mods.alt {
                            // Alt-Ziehen kopiert: Kopien werden gezogen, Originale bleiben
                            auswahl.clips = b::clips_kopieren(p, &auswahl.clips);
                        }
                        let urspruenge = auswahl.clips.iter().filter_map(|id| b::clip_finden(p, id).map(|(sp, ci)| (id.clone(), sp, p.spuren[sp].clips[ci].position))).collect();
                        self.ziehen = Some(Ziehen::Clips { start_schlag: s, start_spur: si.map(|x| x as i32).unwrap_or(0), urspruenge, bewegt: false });
                    }
                    }
                }
                (None, Werkzeug::Stift) => {
                    if let Some(si) = si
                        && p.spuren[si].art == SpurArt::Midi
                        && !p.spuren[si].ist_ordner()
                        && !p.spuren[si].ist_eingefroren()
                    {
                        let a = self.raster.abrunden(s, t);
                        let takt = zk.takt_bei(a).laenge();
                        let laenge = self.raster.schritt_bei(a, t).unwrap_or(takt).max(takt);
                        // st-m-02: der Stift zeichnet immer einen MIDI-Clip (Muster: Leiste „Steps“, Rechtsklick)
                        if let Some(id) = b::midi_clip_anlegen(p, si, a, laenge) {
                            auswahl.clips = vec![id.clone()];
                            auswahl.spur = Some(p.spuren[si].id.clone());
                            self.ziehen = Some(Ziehen::Neu { id, anfang: a });
                        }
                    }
                }
                (None, _) => {
                    let vorher = if mods.shift { auswahl.clips.clone() } else { Vec::new() };
                    self.ziehen = Some(Ziehen::Gummiband { start: m, vorher });
                }
            }
        }
        if resp.dragged() && let Some(m) = resp.interact_pointer_pos() {
            let s = schlag_bei(m);
            match self.ziehen.clone() {
                Some(Ziehen::Clips { start_schlag, start_spur, urspruenge, .. }) => {
                    // OSY-99: Wird ein einzelner Audioclip über ein offenes Sampler-Fenster gezogen,
                    // zeigt der Sampler seine Ablagezonen und der Clip bleibt im Arrangement an Ort und Stelle.
                    let audio_sample = if urspruenge.len() == 1 {
                        b::clip(p, &urspruenge[0].0).and_then(|c| match &c.inhalt {
                            ClipInhalt::Audio(a) => Some(a.sample.clone()),
                            _ => None,
                        })
                    } else {
                        None
                    };
                    crate::eigen::sampler::clip_ziehen_setzen(ui.ctx(), audio_sample.clone());
                    if audio_sample.is_some() && crate::eigen::sampler::ablage_bei(ui.ctx(), m).is_some() {
                        for (id, sp, pos) in &urspruenge {
                            b::clip_umhaengen(p, id, *sp);
                            if let Some(c) = b::clip_mut(p, id) {
                                c.position = *pos;
                            }
                        }
                    } else {
                        let d = s - start_schlag;
                        let ds = spur_bei(m).map(|x| x as i32).unwrap_or(start_spur) - start_spur;
                        // Spurwechsel nur, wenn alle Clips auf eine passende, sichtbare, nicht eingefrorene Spur kommen
                        let ds_ok = urspruenge.iter().all(|(id, sp, _)| {
                            let z = *sp as i32 + ds;
                            z >= 0
                                && (z as usize) < p.spuren.len()
                                && uebersicht.sichtbar_arr[z as usize]
                                && !p.spuren[z as usize].ist_ordner()
                                && !p.spuren[z as usize].ist_eingefroren()
                                && b::clip(p, id).is_some_and(|c| b::passt(p.spuren[z as usize].art, &c.inhalt))
                        });
                        let ds = if ds_ok { ds } else { 0 };
                        // Raster: der erste Clip rastet ein, die anderen behalten ihren Abstand
                        let erst = urspruenge.iter().map(|u| u.2).fold(f64::MAX, f64::min);
                        let ziel = if crate::raster::einrasten_aus(&mods) { erst + d } else { self.raster.einrasten(erst + d, t) }.max(0.0);
                        let d = ziel - erst;
                        for (id, sp, pos) in &urspruenge {
                            let z = (*sp as i32 + ds) as usize;
                            b::clip_umhaengen(p, id, z);
                            if let Some(c) = b::clip_mut(p, id) {
                                c.position = (pos + d).max(0.0);
                            }
                        }
                        if let Some(Ziehen::Clips { bewegt, .. }) = &mut self.ziehen {
                            *bewegt = true;
                        }
                    }
                }
                Some(Ziehen::Slip { start_schlag, frei_start, urspruenge }) => {
                    let raw_d = s - start_schlag;
                    let frei = frei_start || crate::raster::fein_trim(&mods) || crate::raster::einrasten_aus(&mods);
                    let delta = if frei {
                        raw_d
                    } else if let Some(q) = self.raster.schritt_bei(start_schlag, t) {
                        (raw_d / q).round() * q
                    } else {
                        raw_d
                    };
                    for (id, ursprung, dauer_s) in &urspruenge {
                        if let Some(c) = b::clip_mut(p, id) {
                            let tempo = zk.tempo_bei(ursprung.position.max(0.0));
                            b::clip_inhalt_verschieben(c, ursprung, delta, tempo, *dauer_s);
                        }
                    }
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeHorizontal);
                    egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), Id::unique("arr-slip-tipp"), egui::PopupAnchor::Pointer).show(|ui| {
                        ui.label(format!("Slip {:+.2} Schl.", delta));
                    });
                }
                Some(Ziehen::Rand { id, rechts, ursprung }) => {
                    let fein = crate::raster::fein_trim(&mods);
                    let s = if fein || crate::raster::einrasten_aus(&mods) { s } else { self.raster.einrasten(s, t) };
                    let tempo = zk.tempo_bei(ursprung.position.max(0.0));
                    if let Some(c) = b::clip_mut(p, &id) {
                        *c = ursprung.clone();
                        if rechts {
                            if fein {
                                b::laenge_setzen_fein(c, s - c.position);
                            } else {
                                b::laenge_setzen(c, s - c.position);
                            }
                            b::schleife_pruefen(c, tempo);
                        } else if fein {
                            b::anfang_setzen_fein(c, s, tempo);
                        } else {
                            b::anfang_setzen(c, s, tempo);
                        }
                    }
                }
                Some(Ziehen::Griff(z)) => {
                    let s = if crate::raster::fein_trim(&mods) || crate::raster::einrasten_aus(&mods) { s } else { self.raster.einrasten(s, t) };
                    crate::clipgriffe::ziehen(&z, p, m, s, px, mods.shift);
                }
                Some(Ziehen::Neu { id, anfang }) => {
                    let e = self.raster.einrasten(s, t);
                    let schritt = self.raster.schritt_bei(e, t).unwrap_or(1.0);
                    if let Some(c) = b::clip_mut(p, &id) {
                        c.laenge = (e - anfang).max(schritt);
                    }
                }
                Some(Ziehen::Gummiband { start, vorher }) => {
                    let g = Rect::from_two_pos(start, m);
                    pa.rect_filled(g, 0.0, theme::deckend(theme::WEISS, 0.06));
                    pa.rect_stroke(g, 0.0, theme::strich(ppp, theme::deckend(theme::WEISS, 0.35)), StrokeKind::Inside);
                    let a = schlag_bei(g.left_top());
                    let e = schlag_bei(g.right_bottom());
                    let mut neu = vorher.clone();
                    let mut neu_set: HashSet<String> = neu.iter().cloned().collect();
                    for (si, spur) in p.spuren.iter().enumerate() {
                        if zl.h(si) <= 0.0 {
                            continue;
                        }
                        let y = r.min.y + zl.y(si) - self.scroll_y;
                        if y + zl.h(si) - 5.0 < g.min.y || y + 4.0 > g.max.y {
                            continue;
                        }
                        for c in &spur.clips {
                            if c.position < e && c.position + c.laenge > a && neu_set.insert(c.id.clone()) {
                                neu.push(c.id.clone());
                            }
                        }
                    }
                    auswahl.clips = neu;
                }
                _ => {}
            }
            // am Rand automatisch scrollen
            if m.x > r.max.x - 20.0 {
                self.achse.links += 8.0 / px;
            } else if m.x < r.min.x + 20.0 && self.achse.links > 0.0 {
                self.achse.links = (self.achse.links - 8.0 / px).max(0.0);
            }
        }
        if resp.drag_stopped() {
            let mut in_sampler = false;
            if let Some(Ziehen::Clips { urspruenge, .. }) = &self.ziehen
                && urspruenge.len() == 1
                && let Some(pos) = ui.ctx().pointer_latest_pos()
                && let Some((plugin_id, art)) = crate::eigen::sampler::ablage_bei(ui.ctx(), pos)
                && let Some(sample) = b::clip(p, &urspruenge[0].0).and_then(|c| match &c.inhalt {
                    ClipInhalt::Audio(a) => Some(a.sample.clone()),
                    _ => None,
                })
            {
                for (id, sp, old_pos) in urspruenge {
                    b::clip_umhaengen(p, id, *sp);
                    if let Some(c) = b::clip_mut(p, id) {
                        c.position = *old_pos;
                    }
                }
                aktionen.push(Aktion::Sampler(crate::eigen::sampler::SamplerAktion::SampleLaden { plugin_id, sample, art }));
                in_sampler = true;
            }
            // Automation mit Clips bewegen (OSY-21, Logic-Vorgabe in `automation::mitnehmen`)
            if !in_sampler
                && let Some(Ziehen::Clips { urspruenge, bewegt: true, .. }) = &self.ziehen
            {
                crate::automation::mitnehmen::clips_bewegt(p, urspruenge);
            }
            crate::eigen::sampler::clip_ziehen_setzen(ui.ctx(), None);
            self.ziehen = None;
        }
        let klick = if sekundaer { resp.secondary_clicked() } else { resp.clicked() };
        if klick && alt_wz && let Some(m) = resp.interact_pointer_pos() {
            let s = schlag_bei(m);
            if let Some(si) = spur_bei(m) {
                auswahl.spur = Some(p.spuren[si].id.clone());
            }
            match (&ueber_clip, wz) {
                // Klick mit Zeiger oder Schere in den Marquee-Bereich: an den Grenzen teilen (Logic)
                _ if matches!(wz, Werkzeug::Zeiger | Werkzeug::Schere) && self.marquee_klick(p, auswahl, s, spur_bei(m)) => {}
                (Some((id, _, _)), Werkzeug::Schere) if mods.alt => {
                    // Alt+Klick (Logic): in gleich lange Stücke bis zum Clipende
                    auswahl.clips = werkzeuge::in_stuecke_teilen(p, id, self.raster.einrasten(s, t));
                }
                (Some((id, _, _)), Werkzeug::Schere) => {
                    if let Some(rid) = b::clip_teilen(p, id, self.raster.einrasten(s, t)) {
                        auswahl.clips = vec![rid];
                    }
                }
                (Some((id, _, _)), Werkzeug::Kleben) if auswahl.clips.contains(id) => {
                    // Kleben (Logic): gewählte Clips je Spur zu einem; Audio wenn nötig gerendert
                    let g = werkzeuge::kleben(p, &auswahl.clips);
                    auswahl.clips = g.neu;
                    for ids in g.rendern {
                        aktionen.push(Aktion::AudioKleben(ids));
                    }
                }
                (Some((id, _, _)), _) => {
                    if mods.shift {
                        if let Some(i) = auswahl.clips.iter().position(|x| x == id) {
                            auswahl.clips.remove(i);
                        } else {
                            auswahl.clips.push(id.clone());
                        }
                    } else {
                        auswahl.clips = vec![id.clone()];
                    }
                }
                (None, Werkzeug::Stift) => {
                    if let Some(si) = spur_bei(m)
                        && p.spuren[si].art == SpurArt::Midi
                    {
                        let a = self.raster.abrunden(s, t);
                        // Logic: neuer Clip ist einen Takt lang
                        let hier = zk.takt_bei(a);
                        let (a, takt) = (hier.anfang, hier.laenge());
                        if let Some(id) = b::midi_clip_anlegen(p, si, a, takt) {
                            auswahl.clips = vec![id];
                        }
                    }
                }
                (None, _) => {
                    if !mods.shift {
                        auswahl.clips.clear();
                    }
                }
            }
        }
        if resp.double_clicked() && matches!(wz, Werkzeug::Zeiger | Werkzeug::Stift) && let Some((id, cr, _)) = &ueber_clip {
            let griff = resp.interact_pointer_pos().filter(|_| wz == Werkzeug::Zeiger).and_then(|m| b::clip(p, id).and_then(|c| crate::clipgriffe::griff_bei(m, *cr, c, px)));
            if !griff.is_some_and(|g| crate::clipgriffe::doppelklick(p, &auswahl.clips, id, g)) {
                aktionen.push(Aktion::EditorOeffnen(id.clone()));
            }
        }
        // Kontextmenü eines Clips (nicht, wenn die rechte Maustaste ein Werkzeug ist)
        let menue_aus = sekundaer && resp.secondary_clicked();
        if resp.secondary_clicked() && !menue_aus {
            if let Some((id, _, si)) = &ueber_clip {
                if !auswahl.clips.contains(id) {
                    auswahl.clips = vec![id.clone()];
                }
                if let Some(sp) = p.spuren.get(*si) {
                    auswahl.spur = Some(sp.id.clone());
                }
            }
            ui.memory_mut(|mem| mem.data.insert_temp(Id::unique("arr-clip-menue"), ueber_clip.as_ref().map(|u| u.0.clone())));
            // st-m-02: Stelle des Rechtsklicks für „Leeres Muster hier anlegen“ (gerastert, ein Takt lang wie beim Stift)
            let ort = resp.interact_pointer_pos().map(|m| {
                let a = self.raster.abrunden(schlag_bei(m), t);
                crate::steps::MenueOrt { spur: spur_bei(m), schlag: a, takt: zk.takt_bei(a).laenge() }
            });
            ui.memory_mut(|mem| mem.data.insert_temp(Id::unique("arr-menue-ort"), ort));
        }
        let menue_clip: Option<String> = ui.memory(|mem| mem.data.get_temp(Id::unique("arr-clip-menue"))).flatten();
        let menue_ort: Option<crate::steps::MenueOrt> = ui.memory(|mem| mem.data.get_temp(Id::unique("arr-menue-ort"))).flatten();
        let kontext = if menue_aus { None } else { Some(&resp) };
        kontext.map(|resp| egui::Popup::context_menu(resp).frame(malen::menue_rahmen()).show(|ui| {
            ui.set_min_width(220.0);
            let Some(id) = menue_clip.clone() else {
                // feste Breite: ohne Obergrenze wächst das Menü mit jedem Eintrag, der die ganze Breite nimmt
                ui.set_max_width(220.0);
                if malen::menue_eintrag(ui, "Audiodatei importieren …", "", true).clicked() {
                    let ziel = ui.ctx().pointer_interact_pos().and_then(&spur_bei);
                    aktionen.push(Aktion::AudioImportieren { spur: ziel, position: st.position });
                    ui.close();
                }
                // st-m-02: Muster kommen aus der Leiste „Steps“ oder von hier, nicht vom Stift
                crate::steps::flaechen_menue(ui, p, auswahl, menue_ort);
                return;
            };
            let Some((si, ci)) = b::clip_finden(p, &id) else { return };
            let spur_farbe = p.spuren[si].farbe;
            let clip_farbe = p.spuren[si].clips[ci].farbe;
            let clip_stumm = p.spuren[si].clips[ci].stumm;
            let clip_name = p.spuren[si].clips[ci].name.clone();
            malen::menue_titel(ui, "Clip");
            let puffer = &mut self.umbenennen;
            if puffer.as_ref().is_none_or(|(i, _)| i != &id) {
                *puffer = Some((id.clone(), clip_name));
            }
            if let Some((_, name)) = puffer {
                let (er, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_M), Sense::hover());
                let te = malen::eingabefeld(ui, er, Id::unique(("arr-clip-name", id.as_str())), name, "Clip-Name", theme::schrift(theme::FS_BASIS), false);
                ui.add_space(theme::abstand::XS);
                if te.changed() && !name.trim().is_empty() {
                    if let Some(c) = b::clip_mut(p, &id) {
                        c.name = name.trim().to_string();
                    }
                }
            }
            if malen::menue_eintrag(ui, "Im Editor öffnen", "", true).clicked() {
                aktionen.push(Aktion::EditorOeffnen(id.clone()));
                ui.close();
            }
            if let ClipInhalt::Audio(a) = &p.spuren[si].clips[ci].inhalt {
                let sample = a.sample.clone();
                let rev_ziele: Vec<String> = if auswahl.clips.contains(&id) { auswahl.clips.clone() } else { vec![id.clone()] };
                let alle_rev = rev_ziele
                    .iter()
                    .filter_map(|cid| b::clip(p, cid))
                    .filter_map(|c| match &c.inhalt {
                        ClipInhalt::Audio(au) => Some(au.rueckwaerts),
                        _ => None,
                    })
                    .all(|r| r);
                if malen::menue_eintrag(ui, "Rückwärts", if alle_rev { malen::HAKEN } else { "" }, true).clicked() {
                    b::clips_rueckwaerts_umschalten(p, &rev_ziele);
                    ui.close();
                }
                if malen::menue_eintrag(ui, "In OSYNTH Sampler öffnen", "", true).clicked() {
                    aktionen.push(Aktion::Sampler(crate::eigen::sampler::SamplerAktion::NeueSpurMitSample {
                        sample,
                        art: osynth_modell::ImportArt::Original,
                    }));
                    ui.close();
                }
            }
            if malen::menue_eintrag(ui, if clip_stumm { "Stummschaltung aufheben" } else { "Stummschalten" }, &crate::tasten::text(Taste::ClipStumm), true).clicked() {
                let an = !clip_stumm;
                for cid in auswahl.clips.clone() {
                    if let Some(c) = b::clip_mut(p, &cid) {
                        c.stumm = an;
                    }
                }
                ui.close();
            }
            let loop_ziele: Vec<String> = if auswahl.clips.contains(&id) { auswahl.clips.clone() } else { vec![id.clone()] };
            let alle_loop = !loop_ziele.is_empty() && loop_ziele.iter().all(|cid| b::clip(p, cid).is_some_and(b::clip_geloopt));
            let loop_rechts = if alle_loop { malen::HAKEN.to_string() } else { crate::tasten::text(Taste::LoopUmschalten) };
            if malen::menue_eintrag(ui, "Loop", &loop_rechts, true).clicked() {
                b::schleife_umschalten(p, &loop_ziele);
                ui.close();
            }
            if malen::menue_eintrag(ui, "Am Playhead teilen", &crate::tasten::text(Taste::TeilenAmPlayhead), true).clicked() {
                self.taste(Taste::TeilenAmPlayhead, p, auswahl, st.position);
                ui.close();
            }
            if malen::menue_eintrag(ui, "Duplizieren", &crate::tasten::text(Taste::Duplizieren), true).clicked() {
                self.taste(Taste::Duplizieren, p, auswahl, st.position);
                ui.close();
            }
            // OSY-26: Muster-Clip „Eigenständig machen“
            crate::steps::clip_menue(ui, p, &id);
            // OSY-48: Eigene Farbe für gewählte Clips (oder zurück auf Spurfarbe)
            malen::menue_trenner(ui);
            malen::menue_titel(ui, "Clip-Farbe");
            let mut farbe_wahl = None;
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                ui.vertical(|ui| {
                    farbe_wahl = crate::widgets::clip_farbwahl(ui, clip_farbe, spur_farbe);
                });
            });
            if let Some(neu_farbe) = farbe_wahl {
                let ziele: Vec<String> = if auswahl.clips.contains(&id) { auswahl.clips.clone() } else { vec![id.clone()] };
                for cid in ziele {
                    if let Some(c) = b::clip_mut(p, &cid) {
                        c.farbe = neu_farbe;
                    }
                }
                ui.close();
            }
            malen::menue_trenner(ui);
            if malen::menue_eintrag(ui, "Löschen", "Entf", true).clicked() {
                self.taste(Taste::Loeschen, p, auswahl, st.position);
                ui.close();
            }
        }));

        // Drag & Drop aus der Leiste (Samples, Plugins, Bibliotheksdateien): `ablage_leiste` nach den Spurköpfen
        // Datei von außen (Wayland-DnD)
        if let Some(m) = extern_ziehen {
            let sampler_alt = crate::eigen::sampler::SAMPLER_ABLAGE_TASTE_ALT && ui.ctx().input(|i| i.modifiers.alt);
            self.ablage_zeigen(&pa, r, m, p, false, sampler_alt);
        }
        // Geste zu Ende: das nächste Drücken bestimmt das Werkzeug neu
        if !ui.input(|i| i.pointer.any_down()) {
            self.wz.druck = None;
        }
    }

    /// Drag & Drop aus der Leiste (OSY-2, wie Ableton): Spurfläche und Spurkopf nehmen Plugins
    /// und Samples an, der leere Bereich unter den Spuren legt eine neue Spur an (Instrument →
    /// MIDI-Spur, Effekt → Audiospur, Sample → Audiospur). Beim Ziehen zeigt eine Markierung,
    /// wo es landet.
    fn ablage_leiste(&mut self, ui: &mut egui::Ui, pa: &Painter, p: &mut Projekt, auswahl: &mut Auswahl, aktionen: &mut Vec<Aktion>, startmarker: f64) {
        let ctx = ui.ctx().clone();
        let Some(gut) = crate::spuren::gezogen(&ctx) else { return };
        let Some(m) = ctx.pointer_latest_pos() else { return };
        let auf_flaeche = self.spuren_rect.contains(m);
        if !(auf_flaeche || self.koepfe_rect.contains(m))
            || ctx.layer_id_at(m).is_some_and(|l| l != ui.layer_id())
            || (matches!(gut, Ziehgut::Sample(_) | Ziehgut::Datei(_))
                && crate::eigen::sampler::ablage_bei(&ctx, m).is_some())
        {
            return;
        }
        let n = p.spuren.len();
        let spur = self.zeilen.bei(m.y - self.spuren_rect.min.y + self.scroll_y).filter(|&i| i < n);
        // Spurfläche: Position unter der Maus; Spurkopf: am Startmarker (dort beginnt Play)
        let schlag = if auf_flaeche { self.raster.einrasten(self.achse.schlag(m.x - self.spuren_rect.min.x).max(0.0), &p.zeitkarte()) } else { startmarker };

        let flaeche = self.koepfe_rect.union(self.spuren_rect);
        let pa = pa.with_clip_rect(flaeche.intersect(pa.clip_rect()));
        let ppp = pa.pixels_per_point();
        let sampler_alt = crate::eigen::sampler::SAMPLER_ABLAGE_TASTE_ALT && ctx.input(|i| i.modifiers.alt);
        match spur {
            Some(i) => {
                let zr = self.kopf_lage(i).unwrap_or(Rect::NOTHING);
                let zr = malen::px_rect(Rect::from_min_max(zr.min, pos2(self.spuren_rect.max.x, zr.max.y - 1.0)), ppp);
                // passt es nicht (Instrument auf Audiospur, Sample auf MIDI-Spur): grauer Rahmen
                let passt = p.spuren.get(i).is_some_and(|sp| match &gut {
                    Ziehgut::Plugin(info) => !info.instrument || sp.art == SpurArt::Midi,
                    Ziehgut::Sample(_) | Ziehgut::Datei(_) => sp.art == SpurArt::Audio,
                    Ziehgut::Muster(_) | Ziehgut::Stil(_) => sp.art == SpurArt::Midi,
                });
                if !passt {
                    pa.rect_stroke(zr, 0.0, Stroke::new(2.0, theme::t_3()), StrokeKind::Inside);
                    ctx.set_cursor_icon(CursorIcon::NotAllowed);
                } else {
                    pa.rect_stroke(zr, 0.0, Stroke::new(2.0, theme::amber()), StrokeKind::Inside);
                }
                if passt && matches!(gut, Ziehgut::Sample(_) | Ziehgut::Datei(_) | Ziehgut::Muster(_) | Ziehgut::Stil(_)) {
                    let x = self.x_von(schlag);
                    if x >= self.spuren_rect.min.x {
                        malen::vlinie(&pa, x, zr.min.y, zr.max.y, theme::amber());
                    }
                }
            }
            None => {
                let y = self.spuren_rect.min.y + self.zeilen.ende() - self.scroll_y;
                let r = Rect::from_min_max(pos2(flaeche.min.x, y), pos2(flaeche.max.x, (y + theme::SPUR_H * self.v_zoom).min(flaeche.max.y)));
                let text = match &gut {
                    Ziehgut::Plugin(info) => crate::spuren::neue_spur_text(info),
                    Ziehgut::Sample(_) | Ziehgut::Datei(_) if sampler_alt => "Neue MIDI-Spur mit OSYNTH Sampler".to_string(),
                    Ziehgut::Sample(_) | Ziehgut::Datei(_) => "Neue Audiospur (Alt: OSYNTH Sampler)".to_string(),
                    Ziehgut::Muster(_) | Ziehgut::Stil(_) => "Neue Spur mit Drum-Kit".to_string(),
                };
                crate::spuren::ablageflaeche(&pa, r, &text);
            }
        }
        if !crate::spuren::losgelassen(&ctx) {
            return;
        }
        egui::DragAndDrop::clear_payload(&ctx);
        match gut {
            Ziehgut::Plugin(plugin) => {
                let si = spur.unwrap_or_else(|| {
                    let art = crate::spuren::spur_art_fuer(&plugin);
                    let name = crate::spuren::spurname_fuer_plugin(p, &plugin);
                    p.spur_hinzufuegen(&name, art);
                    p.spuren.len() - 1
                });
                auswahl.spur = Some(p.spuren[si].id.clone());
                aktionen.push(Aktion::PluginEinfuegen { spur: si, plugin });
            }
            Ziehgut::Sample(sample) => match spur {
                Some(si) if p.spuren[si].art == SpurArt::Audio => aktionen.push(Aktion::SampleEinfuegen { sample, spur: si, position: schlag }),
                Some(_) => aktionen.push(Aktion::Fehler("Audio passt nur auf eine Audiospur".into())),
                None if sampler_alt => aktionen.push(Aktion::Sampler(crate::eigen::sampler::SamplerAktion::NeueSpurMitSample {
                    sample,
                    art: osynth_modell::ImportArt::Original,
                })),
                None => {
                    let name = crate::spuren::neuer_spurname(p, SpurArt::Audio);
                    p.spur_hinzufuegen(&name, SpurArt::Audio);
                    aktionen.push(Aktion::SampleEinfuegen { sample, spur: p.spuren.len() - 1, position: schlag });
                }
            },
            // Bibliothek (OSY-5): wie eine Datei aus dem Dateimanager
            Ziehgut::Datei(pfad) => match spur {
                Some(si) if p.spuren[si].art != SpurArt::Audio => aktionen.push(Aktion::Fehler("Audio passt nur auf eine Audiospur".into())),
                None if sampler_alt => aktionen.push(Aktion::Sampler(crate::eigen::sampler::SamplerAktion::NeueSpurMitDatei {
                    pfad,
                    art: osynth_modell::ImportArt::Original,
                })),
                _ => aktionen.push(Aktion::DateienEinfuegen { pfade: vec![pfad], spur, position: schlag }),
            },
            // Leiste „Steps“ (OSY-26): Clip mit diesem Muster, unter den Spuren eine neue Spur mit Drum-Kit
            Ziehgut::Muster(id) => {
                if crate::steps::muster_ablegen(p, auswahl, spur, schlag, id.as_deref()).is_none() {
                    aktionen.push(Aktion::Fehler("Ein Muster passt nur auf eine MIDI-Spur".into()));
                }
            }
            // Leiste „Drummer“ (OSY-27): Drummer-Clip; das Werks-Kit braucht die Sitzung
            Ziehgut::Stil(stil) => aktionen.push(Aktion::Drummer(crate::drummer::DrummerAktion::Ablegen { stil, spur, schlag })),
        }
    }

    /// Lücke (0 … Anzahl Spuren), vor die eine Spur käme, wenn sie bei Bildschirm-y `y`
    /// losgelassen wird: obere Hälfte einer Zeile = davor, untere = danach.
    fn luecke_bei(&self, y: f32, anzahl: usize) -> usize {
        let ry = y - self.spuren_rect.min.y + self.scroll_y;
        if ry < 0.0 {
            return 0;
        }
        match self.zeilen.bei(ry) {
            Some(i) if i < anzahl => {
                if ry < self.zeilen.y(i) + self.zeilen.h(i) / 2.0 { i } else { i + 1 }
            }
            _ => anzahl,
        }
    }

    /// Spur am Kopf ziehen (OSY-8, wie Logic): Einfügelinie zwischen den Spuren, beim
    /// Loslassen verschieben. Rückgängig über den Verlauf (ein Schritt).
    fn spur_ziehen_fuehren(&mut self, ui: &mut egui::Ui, pa: &Painter, p: &mut Projekt) {
        let Some(id) = self.spur_ziehen.clone() else { return };
        let Some(von) = p.spuren.iter().position(|s| s.id == id) else {
            self.spur_ziehen = None;
            return;
        };
        let (maus, unten, los) = ui.input(|i| (i.pointer.latest_pos(), i.pointer.primary_down(), i.pointer.any_released()));
        let Some(m) = maus else { return };
        let n = p.spuren.len();
        let l = self.luecke_bei(m.y, n);
        ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        // Zeile der gezogenen Spur leicht hervorheben, Linie dort, wo sie landet
        let flaeche = self.koepfe_rect.union(self.spuren_rect);
        let pa = pa.with_clip_rect(flaeche.intersect(pa.clip_rect()));
        if let Some(r) = self.kopf_lage(von) {
            pa.rect_filled(Rect::from_min_max(r.min, pos2(self.spuren_rect.max.x, r.max.y - 1.0)), 0.0, theme::deckend(theme::WEISS, 0.04));
        }
        if l != von && l != von + 1 {
            let y = self.spuren_rect.min.y + self.zeilen.y(l) - self.scroll_y;
            crate::spuren::einfuegelinie(&pa, flaeche.min.x, flaeche.max.x, y);
        }
        // am oberen/unteren Rand mitscrollen
        let r = self.spuren_rect;
        let inhalt = self.zeilen.ende() + 120.0;
        if m.y > r.max.y - 24.0 {
            self.scroll_y = (self.scroll_y + 6.0).min((inhalt - r.height()).max(0.0));
        } else if m.y < r.min.y + 24.0 {
            self.scroll_y = (self.scroll_y - 6.0).max(0.0);
        }
        if los || !unten {
            crate::spuren::spur_verschieben(p, von, l);
            self.spur_ziehen = None;
        }
    }

    /// Ziel einer Ablage hervorheben (Spur oder „neue Spur“ unter den Spuren).
    fn ablage_zeigen(&self, pa: &Painter, r: Rect, m: Pos2, p: &Projekt, nur_spur: bool, sampler_alt: bool) {
        if !r.contains(m) {
            return;
        }
        let zl = &self.zeilen;
        let ry = m.y - r.min.y + self.scroll_y;
        let i = zl.bei(ry).unwrap_or(zl.anzahl());
        let y = r.min.y + zl.y(i) - self.scroll_y;
        let zr = Rect::from_min_size(pos2(r.min.x, y), vec2(r.width(), zl.h(i) - 1.0));
        if i < p.spuren.len() {
            pa.rect_stroke(zr, 0.0, Stroke::new(2.0, theme::amber()), StrokeKind::Inside);
            if !nur_spur {
                let x = r.min.x + self.achse.x(self.raster.einrasten(self.achse.schlag(m.x - r.min.x).max(0.0), &p.zeitkarte()));
                malen::vlinie(pa, x, zr.min.y, zr.max.y, theme::amber());
            }
        } else if !nur_spur {
            let text = if sampler_alt { "Neue MIDI-Spur mit OSYNTH Sampler" } else { "Neue Audiospur (Alt: OSYNTH Sampler)" };
            crate::spuren::ablageflaeche(pa, zr, text);
        }
    }

    /// Startmarker: kleines graues Dreieck unten im Lineal und eine feine graue Linie durch die
    /// Spuren. Der Playhead (weiß, kräftig) liegt darüber.
    fn startmarker_zeichnen(&self, pa: &Painter, lineal: Rect, spuren: Rect, position: f64) {
        let x = lineal.min.x + self.achse.x(position);
        if x < lineal.min.x - 6.0 || x > lineal.max.x + 6.0 {
            return;
        }
        let pa = pa.with_clip_rect(lineal.union(spuren));
        malen::vstrich(&pa, x, lineal.max.y, spuren.max.y, theme::t_3());
        let ppp = pa.pixels_per_point();
        let mitte = malen::px(x, ppp) + 0.5 / ppp * ppp.floor().max(1.0);
        let unten = lineal.max.y - 1.0;
        malen::flaeche_fuellen(&pa, &[pos2(mitte - 5.0, unten - 7.0), pos2(mitte + 5.0, unten - 7.0), pos2(mitte, unten)], theme::t_2());
    }

    fn playhead(&mut self, pa: &Painter, lineal: Rect, spuren: Rect, position: f64, spielt: bool) {
        // Beim Abspielen mitblättern (Logic „Catch“)
        let x = self.achse.x(position);
        let breite = spuren.width();
        if spielt && self.mitlaufen && self.ziehen.is_none() && (x > breite - 10.0 || x < 0.0) {
            self.achse.links = (position - 0.05 * breite as f64 / self.achse.px_pro_schlag).max(0.0);
        }
        let x = lineal.min.x + self.achse.x(position);
        if x < lineal.min.x - 6.0 || x > lineal.max.x + 6.0 {
            return;
        }
        let clip = lineal.union(spuren);
        let pa = pa.with_clip_rect(clip);
        malen::vstrich(&pa, x, lineal.min.y, spuren.max.y, theme::t_hi());
        let ppp = pa.pixels_per_point();
        let mitte = malen::px(x, ppp) + 0.5 / ppp * ppp.floor().max(1.0);
        malen::flaeche_fuellen(&pa, &[pos2(mitte - 5.5, lineal.min.y + 20.0), pos2(mitte + 5.5, lineal.min.y + 20.0), pos2(mitte, lineal.min.y + 27.0)], theme::t_hi());
    }
}

/// Wie viele Takte die Ansicht anfangs zeigt (Stevens Entscheidung 30.11.): neue und kurze
/// Projekte 12 Takte (Logic: etwa 8 bis 16), längere Projekte ganz, auf volle 4 Takte
/// gerundet (das Demo-Projekt mit 32 Takten also wie F).
pub fn anfangs_takte(inhalt_takte: f64) -> f64 {
    ((inhalt_takte / 4.0).ceil() * 4.0).max(ANFANGS_TAKTE_MIN)
}

/// Mindestens so viele Takte zeigt ein neues Projekt.
pub const ANFANGS_TAKTE_MIN: f64 = 12.0;


/// Einen Clip zeichnen: Kopf mit Name, Körper mit Wellenform bzw. Noten, Auswahlrahmen.
#[allow(clippy::too_many_arguments)]
pub fn clip_zeichnen(
    pa: &Painter,
    cr: Rect,
    c: &Clip,
    farbe: Color32,
    gewaehlt: bool,
    px_pro_schlag: f64,
    karte: &osynth_modell::Zeitkarte,
    wellen: &mut Wellenformen,
    sample_pfad: &dyn Fn(&SampleVerweis) -> PathBuf,
    ctx: &egui::Context,
) {
    clip_zeichnen_mit_marke(pa, cr, c, false, farbe, gewaehlt, px_pro_schlag, karte, wellen, sample_pfad, ctx);
}

#[allow(clippy::too_many_arguments)]
fn clip_zeichnen_mit_marke(
    pa: &Painter,
    cr: Rect,
    c: &Clip,
    drummer_marke: bool,
    farbe: Color32,
    gewaehlt: bool,
    px_pro_schlag: f64,
    karte: &osynth_modell::Zeitkarte,
    wellen: &mut Wellenformen,
    sample_pfad: &dyn Fn(&SampleVerweis) -> PathBuf,
    ctx: &egui::Context,
) {
    let (kopf_f, koerper_f, inhalt_f) = clip_farben(farbe, c.stumm);
    let pa = pa.with_clip_rect(cr.intersect(pa.clip_rect()));
    pa.rect_filled(cr, theme::ecke_s(), koerper_f);
    let kopf = Rect::from_min_size(cr.min, vec2(cr.width(), 17.0f32.min(cr.height())));
    pa.rect_filled(kopf, CornerRadius { nw: theme::RADIUS_S as u8, ne: theme::RADIUS_S as u8, sw: 0, se: 0 }, kopf_f);
    if cr.width() > 12.0 {
        let rev = matches!(&c.inhalt, ClipInhalt::Audio(a) if a.rueckwaerts);
        let tr = Rect::from_min_max(pos2(cr.min.x.max(pa.clip_rect().min.x) + theme::abstand::S, kopf.min.y), pos2(cr.max.x - theme::abstand::XS, kopf.max.y));
        if rev {
            let titel = if drummer_marke { format!("REV · \u{25c6} {}", c.name) } else { format!("REV · {}", c.name) };
            malen::text_in(&pa, tr, &titel, theme::schrift_semibold(theme::FS_NEBEN), theme::WEISS);
        } else if drummer_marke {
            let titel = format!("\u{25c6} {}", c.name);
            malen::text_in(&pa, tr, &titel, theme::schrift_semibold(theme::FS_NEBEN), theme::WEISS);
        } else {
            malen::text_in(&pa, tr, &c.name, theme::schrift_semibold(theme::FS_NEBEN), theme::WEISS);
        }
    }
    let koerper = Rect::from_min_max(pos2(cr.min.x, kopf.max.y), cr.max);
    if koerper.height() > 3.0 {
        let sichtbar = koerper.intersect(pa.clip_rect());
        match &c.inhalt {
            ClipInhalt::Audio(a) => {
                let pfad = || sample_pfad(&a.sample);
                if let Some(u) = wellen.holen(&a.sample.inhalt, pfad, ctx) {
                    wellenform_zeichnen(&pa, koerper, sichtbar, c, a, &u, px_pro_schlag, karte, inhalt_f);
                } else {
                    malen::hlinie(&pa, sichtbar.min.x, sichtbar.max.x, koerper.center().y, inhalt_f.gamma_multiply(0.5));
                }
            }
            ClipInhalt::Midi(m) => noten_vorschau(&pa.with_clip_rect(sichtbar), koerper, sichtbar, c, &m.noten, px_pro_schlag, inhalt_f),
            // OSY-26: die Steps zeichnet der Aufrufer (`steps::clip_vorschau`), er kennt das Muster
            ClipInhalt::Muster(_) => {}
        }
    }
    crate::clipgriffe::ueberlagerung(&pa, cr, c, px_pro_schlag);
    if gewaehlt {
        let auswahl_f = if theme::ist_hell() { theme::key_on() } else { theme::WEISS };
        pa.rect_stroke(cr, theme::ecke_s(), Stroke::new(1.5, auswahl_f), StrokeKind::Inside);
    } else if theme::ist_hell() {
        let ppp = pa.pixels_per_point();
        pa.rect_stroke(cr, theme::ecke_s(), Stroke::new(theme::linie(ppp), kopf_f.gamma_multiply(0.55)), StrokeKind::Inside);
    }
}

static WELLEN_CACHE_HITS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static WELLEN_CACHE_MISSES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Treffer und Fehlgriffe des `WellenMeshCache` (für Benchmarks und Tests).
pub fn wellen_mesh_cache_statistik() -> (u64, u64) {
    use std::sync::atomic::Ordering::Relaxed;
    (WELLEN_CACHE_HITS.load(Relaxed), WELLEN_CACHE_MISSES.load(Relaxed))
}

pub fn wellen_mesh_cache_statistik_zuruecksetzen() {
    use std::sync::atomic::Ordering::Relaxed;
    WELLEN_CACHE_HITS.store(0, Relaxed);
    WELLEN_CACHE_MISSES.store(0, Relaxed);
}

const WELLEN_TILE_PX: f32 = 512.0;
const WELLEN_CACHE_MAX: usize = 512;
const MIDI_TILE_PX: f32 = 1024.0;
const MIDI_CACHE_MAX: usize = 512;

fn wellen_mesh_cache_id() -> Id {
    Id::unique("osynth-arr-wellen-mesh-cache")
}

fn midi_mesh_cache_id() -> Id {
    Id::unique("osynth-arr-midi-mesh-cache")
}

fn modell_gen_id() -> Id {
    Id::unique("osynth-arr-modell-gen")
}

/// Aktuelle Modell-Generation für O(1)-Validierung gecachter MIDI-Vorschau-Meshes melden.
pub fn modell_gen_setzen(ctx: &egui::Context, stand: u64) {
    ctx.data_mut(|d| d.insert_temp(modell_gen_id(), stand));
}

/// Projektwechsel: alle Arrangement-Mesh-Caches (`WellenMeshCache`, `MidiMeshCache`) freigeben.
pub fn caches_zuruecksetzen(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove_temp::<WellenMeshCache>(wellen_mesh_cache_id());
        d.remove_temp::<MidiMeshCache>(midi_mesh_cache_id());
        d.remove_temp::<u64>(modell_gen_id());
    });
}

#[derive(Clone)]
struct WellenCacheEintrag {
    lokal: Arc<Mesh>,
    zuletzt_pos: Option<(u32, u32)>,
    verschoben: Option<Arc<Mesh>>,
    zuletzt: u64,
}

#[derive(Clone, Default)]
struct WellenMeshCache {
    eintraege: HashMap<u64, WellenCacheEintrag>,
    takt: u64,
}

impl WellenMeshCache {
    fn begrenzen(&mut self, behalten: u64) {
        if self.eintraege.len() >= WELLEN_CACHE_MAX && !self.eintraege.contains_key(&behalten) {
            let mut alt: Vec<(u64, u64)> = self.eintraege.iter().map(|(&k, v)| (v.zuletzt, k)).collect();
            let entfernen = (WELLEN_CACHE_MAX / 4).min(alt.len());
            if entfernen > 0 {
                alt.select_nth_unstable_by_key(entfernen - 1, |(t, _)| *t);
                for (_, k) in alt.into_iter().take(entfernen) {
                    self.eintraege.remove(&k);
                }
            }
        }
    }
}

struct Fnv64(u64);
impl std::hash::Hasher for Fnv64 {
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

#[allow(clippy::too_many_arguments)]
fn wellen_mesh_schluessel(
    hoehe_px: u32,
    tile: u32,
    c: &Clip,
    a: &osynth_modell::AudioClip,
    u: &crate::wellenform::Uebersicht,
    px_pro_schlag: f64,
    karte: &osynth_modell::Zeitkarte,
    farbe: Color32,
    ppp: f32,
) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = Fnv64(0xcbf2_9ce4_8422_2325);
    c.id.hash(&mut h);
    c.position.to_bits().hash(&mut h);
    c.laenge.to_bits().hash(&mut h);
    if let Some(s) = c.loop_werte() {
        1u8.hash(&mut h);
        s.laenge.to_bits().hash(&mut h);
        s.versatz.to_bits().hash(&mut h);
    } else {
        0u8.hash(&mut h);
    }
    hoehe_px.hash(&mut h);
    tile.hash(&mut h);
    ppp.to_bits().hash(&mut h);
    px_pro_schlag.to_bits().hash(&mut h);
    farbe.to_array().hash(&mut h);
    u.abtastrate.hash(&mut h);
    u.frames.hash(&mut h);
    a.sample.inhalt.hash(&mut h);
    a.versatz_s.to_bits().hash(&mut h);
    a.pegel_db.to_bits().hash(&mut h);
    a.einblenden.to_bits().hash(&mut h);
    a.ausblenden.to_bits().hash(&mut h);
    a.einblenden_biegung.to_bits().hash(&mut h);
    a.ausblenden_biegung.to_bits().hash(&mut h);
    a.ueber_anfang.to_bits().hash(&mut h);
    a.ueber_ende.to_bits().hash(&mut h);
    a.wiederholen.hash(&mut h);
    a.rueckwaerts.hash(&mut h);
    a.folgt().map(f64::to_bits).hash(&mut h);
    a.flex.hash(&mut h);
    if a.flex {
        a.flex_marker.len().hash(&mut h);
        for m in &a.flex_marker {
            m.quelle_s.to_bits().hash(&mut h);
            m.ziel_s.to_bits().hash(&mut h);
        }
    }
    if a.folgt().is_none() {
        for frac in [0.0, 0.25, 0.5, 0.75, 1.0] {
            let s = c.position + c.laenge * frac;
            karte.dauer(c.position, s).to_bits().hash(&mut h);
            karte.tempo_bei(s).to_bits().hash(&mut h);
        }
    }
    h.finish()
}

#[allow(clippy::too_many_arguments)]
pub fn wellenform_zeichnen(
    pa: &Painter,
    koerper: Rect,
    sichtbar: Rect,
    c: &Clip,
    a: &osynth_modell::AudioClip,
    u: &crate::wellenform::Uebersicht,
    px_pro_schlag: f64,
    karte: &osynth_modell::Zeitkarte,
    farbe: Color32,
) {
    if !sichtbar.is_positive() || koerper.height() <= 0.0 {
        return;
    }
    let ppp = pa.pixels_per_point();
    let cache_id = wellen_mesh_cache_id();
    let pa_vis = pa.with_clip_rect(sichtbar.intersect(pa.clip_rect()));
    let origin_x = malen::px(koerper.min.x, ppp);
    let origin_y = koerper.min.y;
    let origin_key = (origin_x.to_bits(), origin_y.to_bits());
    let hoehe_px = (koerper.height() * ppp).round().max(0.0) as u32;
    let clip_w = ((c.laenge * px_pro_schlag) as f32).ceil().max(1.0);
    let vis_l0 = (sichtbar.min.x - origin_x).max(0.0);
    let vis_l1 = (sichtbar.max.x - origin_x).min(clip_w);
    if vis_l1 <= vis_l0 {
        return;
    }
    let tile_a = (vis_l0 / WELLEN_TILE_PX).floor().max(0.0) as u32;
    let tile_b = (vis_l1 / WELLEN_TILE_PX).ceil().max(0.0) as u32;

    let mitte_lokal = koerper.height() * 0.5;
    let halb = mitte_lokal * 0.94;
    let gain = osynth_modell::db_zu_faktor(a.pegel_db) as f32;
    // Inhalt (Sekunden) zur Inhaltszeit `s` (Schläge im Durchgang) an der Clipzeit `t`: folgt
    // der Clip dem Tempo, zählt nur sein Originaltempo; sonst läuft er in Echtzeit ab dem
    // Anfang des Durchgangs, über die Tempo-Karte (OSY-23)
    let folgt = a.folgt();
    let inhalt = |s: f64, t: f64| match folgt {
        Some(q) => a.versatz_s + s * 60.0 / q,
        None => {
            let anfang = c.position + t - s;
            a.versatz_s + karte.dauer(anfang, anfang + s)
        }
    };
    let sr = u.abtastrate as f64;
    let laenge_frames = u.frames as f64;
    let schritt = 1.0 / ppp; // eine Spalte je physischem Pixel
    let mut flex_opt = None;

    for tile in tile_a..tile_b {
        let tx0 = malen::px(tile as f32 * WELLEN_TILE_PX, ppp);
        let tx1 = ((tile + 1) as f32 * WELLEN_TILE_PX).min(clip_w);
        if tx1 <= tx0 {
            continue;
        }
        let key = wellen_mesh_schluessel(hoehe_px, tile, c, a, u, px_pro_schlag, karte, farbe, ppp);
        let treffer: Option<Arc<Mesh>> = pa.ctx().data_mut(|d| {
            let cache = d.get_temp_mut_or_default::<WellenMeshCache>(cache_id);
            let e = cache.eintraege.get_mut(&key)?;
            cache.takt = cache.takt.wrapping_add(1);
            e.zuletzt = cache.takt;
            if e.zuletzt_pos == Some(origin_key)
                && let Some(ref v) = e.verschoben
            {
                return Some(Arc::clone(v));
            }
            if e.lokal.vertices.is_empty() {
                e.zuletzt_pos = Some(origin_key);
                e.verschoben = Some(Arc::clone(&e.lokal));
                return Some(Arc::clone(&e.lokal));
            }
            let mut kopie = (*e.lokal).clone();
            kopie.translate(vec2(origin_x, origin_y));
            let arc = Arc::new(kopie);
            e.zuletzt_pos = Some(origin_key);
            e.verschoben = Some(Arc::clone(&arc));
            Some(arc)
        });
        if let Some(netz) = treffer {
            WELLEN_CACHE_HITS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if !netz.vertices.is_empty() {
                pa_vis.add(egui::Shape::Mesh(netz));
            }
            continue;
        }
        WELLEN_CACHE_MISSES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

        let flex = flex_opt.get_or_insert_with(|| a.flex_abbildung());
        let est_spalten = ((tx1 - tx0).max(0.0) * ppp).ceil() as usize + 1;
        let mut mesh = Mesh::default();
        mesh.reserve_vertices(est_spalten * 4);
        mesh.reserve_triangles(est_spalten * 2);
        let mut lx = tx0;
        while lx < tx1 {
            let t0 = lx as f64 / px_pro_schlag;
            // Loop (OSY-11): Inhaltszeit im Durchgang; Blenden (OSY-10) skalieren die Wellenform mit
            let s0 = c.inhalt_bei(t0);
            let s1 = s0 + schritt as f64 / px_pro_schlag;
            let gain = gain * blenden_faktor(c, a, t0);
            let mut f0 = flex.quelle(inhalt(s0, t0)) * sr;
            let mut f1 = flex.quelle(inhalt(s1, t0 + (s1 - s0))) * sr;
            if a.wiederholen && laenge_frames > 0.0 && f0 >= laenge_frames {
                let k = (f0 / laenge_frames).floor() * laenge_frames;
                f0 -= k;
                f1 -= k;
            }
            let f1_eff = f1.max(f0 + 1.0);
            // OSY-130: Bei rückwärts abgespielten Audioclips wird die Wellenform exakt gespiegelt
            let (r0, r1) = if a.rueckwaerts && laenge_frames > 0.0 {
                ((laenge_frames - f1_eff).max(0.0), (laenge_frames - f0).min(laenge_frames))
            } else {
                (f0, f1_eff)
            };
            if let Some((lo, hi)) = u.min_max(r0, r1) {
                let y0 = mitte_lokal - (hi * gain).clamp(-1.0, 1.0) * halb;
                let y1 = mitte_lokal - (lo * gain).clamp(-1.0, 1.0) * halb;
                let y1 = y1.max(y0 + schritt);
                let i = mesh.vertices.len() as u32;
                mesh.colored_vertex(pos2(lx, y0), farbe);
                mesh.colored_vertex(pos2(lx + schritt, y0), farbe);
                mesh.colored_vertex(pos2(lx + schritt, y1), farbe);
                mesh.colored_vertex(pos2(lx, y1), farbe);
                mesh.add_triangle(i, i + 1, i + 2);
                mesh.add_triangle(i, i + 2, i + 3);
            }
            lx += schritt;
        }
        let lokal = Arc::new(mesh);
        let verschoben = if lokal.vertices.is_empty() {
            Arc::clone(&lokal)
        } else {
            let mut kopie = (*lokal).clone();
            kopie.translate(vec2(origin_x, origin_y));
            Arc::new(kopie)
        };
        pa.ctx().data_mut(|d| {
            let cache = d.get_temp_mut_or_default::<WellenMeshCache>(cache_id);
            cache.takt = cache.takt.wrapping_add(1);
            cache.begrenzen(key);
            cache.eintraege.insert(
                key,
                WellenCacheEintrag {
                    lokal,
                    zuletzt_pos: Some(origin_key),
                    verschoben: Some(Arc::clone(&verschoben)),
                    zuletzt: cache.takt,
                },
            );
        });
        if !verschoben.vertices.is_empty() {
            pa_vis.add(egui::Shape::Mesh(verschoben));
        }
    }
}

/// Verstärkung der Blenden an der Clipzeit `t` (Schläge), mit derselben Kurve wie in der
/// Engine (OSY-88).
fn blenden_faktor(c: &Clip, a: &osynth_modell::AudioClip, t: f64) -> f32 {
    crate::clipgriffe::blenden_faktor(c, a, t)
}

#[derive(Clone)]
struct MidiCacheEintrag {
    modell_gen: Option<u64>,
    noten_ptr: usize,
    noten_len: usize,
    noten_hash: u64,
    lokal: Arc<Mesh>,
    zuletzt_pos: Option<(u32, u32)>,
    verschoben: Option<Arc<Mesh>>,
    zuletzt: u64,
}

#[derive(Clone, Default)]
struct MidiMeshCache {
    eintraege: HashMap<u64, MidiCacheEintrag>,
    takt: u64,
}

impl MidiMeshCache {
    fn begrenzen(&mut self, behalten: u64) {
        if self.eintraege.len() >= MIDI_CACHE_MAX && !self.eintraege.contains_key(&behalten) {
            let mut alt: Vec<(u64, u64)> = self.eintraege.iter().map(|(&k, v)| (v.zuletzt, k)).collect();
            let entfernen = (MIDI_CACHE_MAX / 4).min(alt.len());
            if entfernen > 0 {
                alt.select_nth_unstable_by_key(entfernen - 1, |(t, _)| *t);
                for (_, k) in alt.into_iter().take(entfernen) {
                    self.eintraege.remove(&k);
                }
            }
        }
    }
}

fn midi_geom_schluessel(c: &Clip, hoehe_px: u32, tile: u32, px_pro_schlag: f64, farbe: Color32) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = Fnv64(0xcbf2_9ce4_8422_2325);
    c.id.hash(&mut h);
    c.laenge.to_bits().hash(&mut h);
    if let Some(s) = c.loop_werte() {
        1u8.hash(&mut h);
        s.laenge.to_bits().hash(&mut h);
        s.versatz.to_bits().hash(&mut h);
    } else {
        0u8.hash(&mut h);
    }
    hoehe_px.hash(&mut h);
    tile.hash(&mut h);
    px_pro_schlag.to_bits().hash(&mut h);
    farbe.to_array().hash(&mut h);
    h.finish()
}

fn midi_noten_hash(noten: &[osynth_modell::Note]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = Fnv64(0xcbf2_9ce4_8422_2325);
    noten.len().hash(&mut h);
    for n in noten {
        n.tonhoehe.hash(&mut h);
        n.start.to_bits().hash(&mut h);
        n.laenge.to_bits().hash(&mut h);
        n.stumm.hash(&mut h);
    }
    h.finish()
}

#[inline]
fn note_in_mesh(mesh: &mut Mesh, x: f32, y: f32, w: f32, h: f32, c: Color32) {
    let i = mesh.vertices.len() as u32;
    mesh.colored_vertex(pos2(x, y), c);
    mesh.colored_vertex(pos2(x + w, y), c);
    mesh.colored_vertex(pos2(x + w, y + h), c);
    mesh.colored_vertex(pos2(x, y + h), c);
    mesh.add_triangle(i, i + 1, i + 2);
    mesh.add_triangle(i, i + 2, i + 3);
}

pub fn noten_vorschau(pa: &Painter, koerper: Rect, sichtbar: Rect, c: &Clip, noten: &[osynth_modell::Note], px_pro_schlag: f64, farbe: Color32) {
    if noten.is_empty() || !sichtbar.is_positive() || koerper.height() <= 0.0 {
        return;
    }
    let ppp = pa.pixels_per_point();
    let pa_vis = pa.with_clip_rect(sichtbar.intersect(pa.clip_rect()));
    let origin_x = koerper.min.x;
    let origin_y = koerper.min.y;
    let origin_key = (origin_x.to_bits(), origin_y.to_bits());
    let hoehe_px = (koerper.height() * ppp).round().max(0.0) as u32;
    let clip_w = ((c.laenge * px_pro_schlag) as f32).ceil().max(koerper.width()).max(1.0);
    let vis_l0 = (sichtbar.min.x - origin_x).max(0.0);
    let vis_l1 = (sichtbar.max.x - origin_x).min(clip_w);
    if vis_l1 <= vis_l0 {
        return;
    }
    let tile_a = (vis_l0 / MIDI_TILE_PX).floor().max(0.0) as u32;
    let tile_b = (vis_l1 / MIDI_TILE_PX).ceil().max(0.0) as u32;

    let cache_id = midi_mesh_cache_id();
    let akt_gen: Option<u64> = pa.ctx().data(|d| d.get_temp::<u64>(modell_gen_id()));
    let noten_ptr = noten.as_ptr() as usize;
    let noten_len = noten.len();
    let mut noten_hash_opt: Option<u64> = None;
    let mut bereich_opt: Option<(u8, u8)> = None;

    for tile in tile_a..tile_b {
        let tx0 = tile as f32 * MIDI_TILE_PX;
        let tx1 = ((tile + 1) as f32 * MIDI_TILE_PX).min(clip_w);
        if tx1 <= tx0 {
            continue;
        }
        let key = midi_geom_schluessel(c, hoehe_px, tile, px_pro_schlag, farbe);
        // Schneller O(1)-Pfad bei unveränderter Modell-Generation; sonst exakter Inhalts-Hash
        let mut treffer: Option<Arc<Mesh>> = None;
        let mut pruefe_hash = false;
        pa.ctx().data_mut(|d| {
            let cache = d.get_temp_mut_or_default::<MidiMeshCache>(cache_id);
            if let Some(e) = cache.eintraege.get_mut(&key) {
                let schnell_ok = akt_gen.is_some()
                    && e.modell_gen == akt_gen
                    && e.noten_ptr == noten_ptr
                    && e.noten_len == noten_len;
                if schnell_ok {
                    cache.takt = cache.takt.wrapping_add(1);
                    e.zuletzt = cache.takt;
                    if e.zuletzt_pos == Some(origin_key)
                        && let Some(ref v) = e.verschoben
                    {
                        treffer = Some(Arc::clone(v));
                    } else if e.lokal.vertices.is_empty() {
                        e.zuletzt_pos = Some(origin_key);
                        e.verschoben = Some(Arc::clone(&e.lokal));
                        treffer = Some(Arc::clone(&e.lokal));
                    } else {
                        let mut kopie = (*e.lokal).clone();
                        kopie.translate(vec2(origin_x, origin_y));
                        let arc = Arc::new(kopie);
                        e.zuletzt_pos = Some(origin_key);
                        e.verschoben = Some(Arc::clone(&arc));
                        treffer = Some(arc);
                    }
                } else {
                    pruefe_hash = true;
                }
            }
        });
        if let Some(netz) = treffer {
            if !netz.vertices.is_empty() {
                pa_vis.add(egui::Shape::Mesh(netz));
            }
            continue;
        }
        let nhash = *noten_hash_opt.get_or_insert_with(|| midi_noten_hash(noten));
        if pruefe_hash {
            let treffer2: Option<Arc<Mesh>> = pa.ctx().data_mut(|d| {
                let cache = d.get_temp_mut_or_default::<MidiMeshCache>(cache_id);
                let e = cache.eintraege.get_mut(&key)?;
                if e.noten_hash != nhash {
                    return None;
                }
                e.modell_gen = akt_gen;
                e.noten_ptr = noten_ptr;
                e.noten_len = noten_len;
                cache.takt = cache.takt.wrapping_add(1);
                e.zuletzt = cache.takt;
                if e.zuletzt_pos == Some(origin_key)
                    && let Some(ref v) = e.verschoben
                {
                    return Some(Arc::clone(v));
                }
                if e.lokal.vertices.is_empty() {
                    e.zuletzt_pos = Some(origin_key);
                    e.verschoben = Some(Arc::clone(&e.lokal));
                    return Some(Arc::clone(&e.lokal));
                }
                let mut kopie = (*e.lokal).clone();
                kopie.translate(vec2(origin_x, origin_y));
                let arc = Arc::new(kopie);
                e.zuletzt_pos = Some(origin_key);
                e.verschoben = Some(Arc::clone(&arc));
                Some(arc)
            });
            if let Some(netz) = treffer2 {
                if !netz.vertices.is_empty() {
                    pa_vis.add(egui::Shape::Mesh(netz));
                }
                continue;
            }
        }

        let (lo, hi) = *bereich_opt.get_or_insert_with(|| noten.iter().fold((u8::MAX, 0u8), |(a, b), n| (a.min(n.tonhoehe), b.max(n.tonhoehe))));
        let umfang = (hi - lo) as f32;
        let pad = 3.0;
        let h = koerper.height();
        let nh = (h * 0.13).clamp(3.0, 6.0);
        let farbe_stumm = farbe.gamma_multiply(0.32);
        let deckend = farbe.a() == 255;
        let mut mesh = Mesh::default();
        let mut aktiv_zeilen: [Vec<(f32, f32)>; 128] = std::array::from_fn(|_| Vec::new());

        let mut ablegen = |x: f32, w: f32, ton: u8, stumm: bool| {
            let x0 = x.max(tx0);
            let x1 = (x + w).min(tx1);
            if x1 <= x0 {
                return;
            }
            if !stumm && deckend {
                aktiv_zeilen[(ton as usize).min(127)].push((x0, x1));
            } else {
                let rel = if umfang > 0.0 { (ton - lo) as f32 / umfang } else { 0.5 };
                let y = pad + (1.0 - rel) * (h - 2.0 * pad - nh);
                note_in_mesh(&mut mesh, x0, y, x1 - x0, nh, if stumm { farbe_stumm } else { farbe });
            }
        };

        // Loop (OSY-11): Noten jedes Durchgangs, abgeschnitten an der Grenze
        if c.schleife.is_some() {
            let durchgang = c.durchgang();
            for ab in c.abschnitte() {
                let xa = (ab.anfang * px_pro_schlag) as f32;
                let xe = (ab.ende * px_pro_schlag) as f32;
                if xe < tx0 {
                    continue;
                }
                if xa > tx1 {
                    break;
                }
                for n in noten {
                    if n.start < ab.inhalt || n.start >= durchgang || n.start >= ab.inhalt + (ab.ende - ab.anfang) {
                        continue;
                    }
                    let x = xa + ((n.start - ab.inhalt) * px_pro_schlag) as f32;
                    let w = (((n.laenge * px_pro_schlag) as f32 - 1.0).max(2.0)).min(xe - x - 1.0).max(1.0);
                    ablegen(x, w, n.tonhoehe, n.stumm);
                }
            }
        } else {
            for n in noten {
                if n.start + n.laenge < 0.0 || n.start > c.laenge {
                    continue;
                }
                let x = (n.start * px_pro_schlag) as f32;
                if x >= tx1 {
                    continue;
                }
                let w = ((n.laenge * px_pro_schlag) as f32 - 1.0).max(2.0);
                ablegen(x, w, n.tonhoehe, n.stumm);
            }
        }

        // Deckende Noten derselben Tonhöhe (identisches y & nh) zu überlappungsfreien Spannen verschmelzen
        // (100 % pixelgleich bei massiver Vertex-Reduktion auf dichten MIDI-Clips)
        if deckend {
            for (pitch, spannen) in aktiv_zeilen.iter_mut().enumerate() {
                if spannen.is_empty() {
                    continue;
                }
                spannen.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
                let rel = if umfang > 0.0 { (pitch as u8 - lo) as f32 / umfang } else { 0.5 };
                let y = pad + (1.0 - rel) * (h - 2.0 * pad - nh);
                let mut cur = spannen[0];
                for &(a, b) in &spannen[1..] {
                    if a <= cur.1 {
                        cur.1 = cur.1.max(b);
                    } else {
                        note_in_mesh(&mut mesh, cur.0, y, cur.1 - cur.0, nh, farbe);
                        cur = (a, b);
                    }
                }
                note_in_mesh(&mut mesh, cur.0, y, cur.1 - cur.0, nh, farbe);
            }
        }

        let lokal = Arc::new(mesh);
        let verschoben = if lokal.vertices.is_empty() {
            Arc::clone(&lokal)
        } else {
            let mut kopie = (*lokal).clone();
            kopie.translate(vec2(origin_x, origin_y));
            Arc::new(kopie)
        };
        pa.ctx().data_mut(|d| {
            let cache = d.get_temp_mut_or_default::<MidiMeshCache>(cache_id);
            cache.takt = cache.takt.wrapping_add(1);
            cache.begrenzen(key);
            cache.eintraege.insert(
                key,
                MidiCacheEintrag {
                    modell_gen: akt_gen,
                    noten_ptr,
                    noten_len,
                    noten_hash: nhash,
                    lokal,
                    zuletzt_pos: Some(origin_key),
                    verschoben: Some(Arc::clone(&verschoben)),
                    zuletzt: cache.takt,
                },
            );
        });
        if !verschoben.vertices.is_empty() {
            pa_vis.add(egui::Shape::Mesh(verschoben));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anfangs_zoom() {
        assert_eq!(anfangs_takte(0.0), 12.0);
        assert_eq!(anfangs_takte(2.0), 12.0);
        assert_eq!(anfangs_takte(12.5), 16.0);
        assert_eq!(anfangs_takte(32.0), 32.0);
        assert_eq!(anfangs_takte(33.0), 36.0);
    }

    #[test]
    fn zeilen() {
        let z = Zeilen::neu([68.0, 100.0, 40.0]);
        assert_eq!(z.anzahl(), 3);
        assert_eq!((z.y(1), z.h(1), z.ende()), (68.0, 100.0, 208.0));
        assert_eq!(z.bei(0.0), Some(0));
        assert_eq!(z.bei(67.9), Some(0));
        assert_eq!(z.bei(68.0), Some(1));
        assert_eq!(z.bei(207.0), Some(2));
        assert_eq!(z.bei(208.0), None);
        assert_eq!(z.bei(-1.0), None);
    }
}
