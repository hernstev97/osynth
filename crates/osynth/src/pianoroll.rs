//! Pianoroll im unteren Reiter „Editor“ (wie Logic): Klaviatur links, Lineal, Raster,
//! Noten zeichnen, verschieben, Länge und Anschlag ändern, Auswahl, Quantisieren,
//! Vorhören über `Befehl::NoteVorhoeren`.
//!
//! Werkzeuge (F zeigt keine; Logic-Lösung, leicht änderbar in [`RollWerkzeug`]):
//! Zeiger (auswählen, verschieben, Länge am rechten Rand, Anfang am linken Rand, Alt
//! kopiert, Doppelklick legt eine Note an), Stift (Klick legt Note an, Ziehen bestimmt die Länge), Anschlag
//! (senkrecht ziehen).
use crate::aktion::Aktion;
use crate::anschlagspur;
use crate::bearbeiten as b;
use crate::bildlauf::{self, Richtung};
use crate::malen::{self, GrpArt, Icon, Segment, schattieren};
use crate::raster::{Raster, RasterWahl, Zeitachse};
use crate::reglerspur;
use crate::tasten::Taste;
use crate::theme;
use eframe::egui::{self, Align2, Color32, CornerRadius, CursorIcon, Id, Mesh, Painter, PointerButton, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, pos2, vec2};
use osynth_engine::{Befehl, Status};
use osynth_modell::{ClipInhalt, GRUNDTOENE_DUR, GRUNDTOENE_MOLL, Note, Notenskala, Projekt, Taktart, TonleiterArt};

pub const KLAVIATUR_B: f32 = 64.0;
pub const LINEAL_H: f32 = 26.0;
/// Grenzen der Zeilenhöhe (senkrechter Zoom)
pub const ZEILE_MIN: f32 = 6.0;
pub const ZEILE_MAX: f32 = 28.0;
/// Anschlag-Spur (OSY-13, Stevens Entscheidung D): höchste Standardhöhe (sonst ein Fünftel
/// des Editors wie im Entwurf), Grenzen, Trenner
pub const ANSCHLAG_H: f32 = 120.0;
pub const ANSCHLAG_MIN: f32 = 48.0;
pub const TRENNER_H: f32 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RollWerkzeug {
    #[default]
    Zeiger,
    Stift,
    /// Schere (OSY-133): teilt Noten am Raster (Alt ohne Raster)
    Schere,
    /// Stumm (OSY-133): schaltet einzelne Noten stumm/aktiv (auch beim Ziehen)
    Stumm,
    /// Kleben (OSY-133): klebt ausgewählte Noten derselben Tonhöhe zusammen
    Kleben,
    Anschlag,
}

#[derive(Clone, Debug)]
enum Ziehen {
    Verschieben { start_schlag: f64, start_ton: i32, urspruenge: Vec<(usize, Note)>, gegriffen: usize },
    Laenge { start_schlag: f64, urspruenge: Vec<(usize, Note)>, gegriffen: usize },
    /// linke Kante (OSY-15): Anfang verschieben, Ende bleibt
    Anfang { start_schlag: f64, urspruenge: Vec<(usize, Note)>, gegriffen: usize },
    Anschlag { start_y: f32, urspruenge: Vec<(usize, u8)> },
    /// Stumm-Werkzeug über mehrere Noten ziehen (OSY-133)
    Stumm { ziel: bool, beruehrt: Vec<usize> },
    Neu { index: usize, anfang: f64 },
    Gummiband { start: Pos2, vorher: Vec<usize>, vorher_maske: Vec<bool> },
    /// Balken in der Anschlag-Spur ziehen (Auswahl relativ)
    Balken { urspruenge: Vec<(usize, u8)>, gegriffen: usize },
    /// Linie in der Anschlag-Spur zeichnen (Stift); `vorher` = alle Anschläge beim Druck
    Linie { start: (f64, f64), x0: f32, vorher: Vec<u8> },
    Taste,
}

/// Zuletzt gewählte Werte fürs Quantisieren (OSY-14). Q und der Knopf „Quantisieren“
/// benutzen sie; im Aufklappfeld wirkt jede Änderung sofort (af-02, [`QuantSitzung`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct QuantWerte {
    /// eigener Rasterwert; `None` = Raster des Editors
    pub raster: Option<Raster>,
    /// 0…1
    pub staerke: f64,
    /// 0,5 (gerade) … 0,75
    pub swing: f64,
    pub enden: bool,
}

impl Default for QuantWerte {
    fn default() -> Self {
        QuantWerte { raster: None, staerke: 1.0, swing: 0.5, enden: false }
    }
}

/// Eine Sitzung im Aufklappfeld „Quantisieren“ (af-02, OSY-14; Stevens Antwort vom 1.12.:
/// wie Logic wirkt jede Änderung sofort). Solange das Feld offen ist, gilt der Stand der
/// Noten beim Öffnen als Ausgang; jede Änderung quantisiert von dort neu, damit sich z. B.
/// die Stärke wieder zurücknehmen lässt. Die App hält den Rückgängig-Verlauf so lange an
/// ([`Pianoroll::quant_feld_offen`]): eine Sitzung = ein Schritt.
#[derive(Clone, Debug)]
struct QuantSitzung {
    clip: String,
    /// Noten und Cliplänge beim Öffnen des Felds
    ausgang: Vec<Note>,
    ausgang_laenge: f64,
    /// betroffene Noten: die Auswahl beim Öffnen, ohne Auswahl alle (wie bei Q)
    ziele: Vec<usize>,
    /// Werte, mit denen `stand` gerechnet ist
    rechnung: b::Quantisierung,
    /// Noten, wie die Sitzung sie zuletzt hinterlassen hat. Weichen die Noten des Clips
    /// davon ab (Q, Strg+Z, Entf bei offenem Feld), beginnt die Sitzung mit ihnen neu.
    stand: Vec<Note>,
    /// Bild, in dem das Feld zuletzt offen zu sehen war
    bild: u64,
}

/// Ausschnitt der Pianoroll: Zoom und Bildlauf, waagrecht und senkrecht.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ausschnitt {
    achse: Zeitachse,
    zeile_h: f32,
    oben: f32,
}

/// Merker für das zweite Z (af-08, OSY-3; Stevens Antwort vom 1.12.: wie Logic).
#[derive(Clone, Debug)]
struct ZoomMerker {
    /// Ausschnitt vor dem Z-Zoom
    vorher: Ausschnitt,
    /// Ausschnitt, den Z gesetzt hat
    gesetzt: Ausschnitt,
    /// Clip und Auswahl beim Z-Zoom
    clip: String,
    auswahl: Vec<usize>,
}

/// Rasterwerte im Aufklappfeld (ohne „Aus“ und „Takt“).
const QUANT_RASTER: [Raster; 6] = [Raster::Viertel, Raster::Achtel, Raster::Sechzehntel, Raster::Zweiunddreissigstel, Raster::AchtelTriole, Raster::SechzehntelTriole];

impl QuantWerte {
    /// Rechenwerte für `bearbeiten`; Triolen ohne Swing, „Aus“ quantisiert auf 1/16.
    pub fn rechnung(&self, editor: Raster, t: Taktart) -> b::Quantisierung {
        let r = self.raster.unwrap_or(editor);
        let triole = matches!(r, Raster::AchtelTriole | Raster::SechzehntelTriole);
        b::Quantisierung { schritt: r.schritt(t).unwrap_or(0.25), staerke: self.staerke, swing: if triole { 0.5 } else { self.swing }, enden: self.enden }
    }

    /// Kurztext für den Tooltip: „1/16 · 100 % · Swing 50 %“.
    pub fn text(&self, editor: Raster) -> String {
        let r = self.raster.unwrap_or(editor);
        let mut s = format!("{} · Stärke {} %", r.name(), (self.staerke * 100.0).round());
        if self.swing != 0.5 {
            s.push_str(&format!(" · Swing {} %", (self.swing * 100.0).round()));
        }
        if self.enden {
            s.push_str(" · mit Enden");
        }
        s
    }
}

/// Pianoroll-eigene Kürzel (OSY-7, OSY-3; Entscheidung 27), dieselbe Bedeutung wie im
/// Arrangement. Die Tasten stehen in `tasten.rs`; hat der Editor den Fokus, leitet die
/// Weiche sie über [`Pianoroll::taste`] hierher.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollKuerzel {
    /// Strg+X: gewählte Noten ausschneiden
    Ausschneiden,
    /// Z: auf die gewählten Noten zoomen, ohne Auswahl auf den Clip
    ZoomAufAuswahl,
}

/// Woher die gerade aktive Notenskala des MIDI-Editors kommt (Priorität: Clip > Spur > Projekt).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SkalaQuelle {
    Clip,
    Spur,
    Projekt,
    Keine,
}

/// Ziel im Aufklappfeld „Skala“: Welche Ebene gerade eingestellt wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SkalaZiel {
    Projekt,
    Spur,
    #[default]
    Clip,
}

pub struct Pianoroll {
    /// ID des Clips im Editor
    pub clip: Option<String>,
    pub achse: Zeitachse,
    /// Höhe einer Halbtonzeile
    pub zeile_h: f32,
    /// Tonhöhe am oberen Rand (darf gebrochen sein)
    pub oben: f32,
    pub werkzeug: RollWerkzeug,
    /// Rasterwert und Einrasten an/aus (eigenes, getrennt vom Arrangement)
    pub raster: RasterWahl,
    /// Notenskala-Einrasten (Entscheidung E vom 1.12.2026): Wenn aktiv, richten sich neu
    /// bewegte und gezeichnete MIDI-Noten nach der aktiven Skala (Clip > Spur > Projekt).
    pub skala_einrasten: bool,
    /// Zuletzt gewählte Ebene im Skala-Menü (Projekt, Spur oder Clip)
    skala_ziel: SkalaZiel,
    pub auswahl: Vec<usize>,
    /// Quantisieren (OSY-14)
    pub quant: QuantWerte,
    /// laufende Sitzung im Aufklappfeld „Quantisieren“ (af-02)
    quant_sitzung: Option<QuantSitzung>,
    /// Merker für das zweite Z (af-08)
    zoom_vorher: Option<ZoomMerker>,
    /// Playhead folgen (OSY-3). Die App setzt es vor jedem Bild aus dem Knopf „Mitlaufen“ im Arrangement;
    /// beim Zusammenführen liest die Pianoroll denselben Zustand.
    pub folgen: bool,
    /// Anschlag-Spur unter den Noten sichtbar (Knopf „Anschlag“, Standard an)
    pub anschlag_an: bool,
    /// Höhe der Anschlag-Spur (am Trenner ziehbar); 0 = beim ersten Zeichnen aus der
    /// Editorhöhe bestimmen
    pub anschlag_h: f32,
    /// Anschlag-Spur im letzten Bild
    anschlag_spur: Option<anschlagspur::Spur>,
    /// Regler-Bereich (OSY-24): was der Bereich unter den Noten zeigt (Anschlag oder ein
    /// Regler) und die gewählten Punkte
    pub regler: reglerspur::Zustand,
    /// Lage des Regler-Bereichs im letzten Bild (`None` = der Bereich zeigt den Anschlag)
    regler_flaeche: Option<reglerspur::Flaeche>,
    ziehen: Option<Ziehen>,
    letzte_laenge: f64,
    letzter_anschlag: u8,
    klingt: Option<(String, u8)>,
    angepasst_fuer: Option<String>,
    ablage: Vec<Note>,
    anschlag_rest: f32,
    /// Notenfläche im letzten Bild
    gitter: Rect,
    /// Streifen der Bildlaufleisten im letzten Bild (waagrecht, senkrecht)
    lauf: (Rect, Rect),
}

impl Default for Pianoroll {
    fn default() -> Self {
        Pianoroll {
            clip: None,
            achse: Zeitachse { px_pro_schlag: 60.0, links: 0.0 },
            zeile_h: 12.0,
            oben: 84.0,
            werkzeug: RollWerkzeug::Zeiger,
            raster: RasterWahl::default(),
            skala_einrasten: false,
            skala_ziel: SkalaZiel::Clip,
            auswahl: Vec::new(),
            quant: QuantWerte::default(),
            quant_sitzung: None,
            zoom_vorher: None,
            folgen: true,
            anschlag_an: true,
            anschlag_h: 0.0,
            anschlag_spur: None,
            regler: Default::default(),
            regler_flaeche: None,
            ziehen: None,
            letzte_laenge: 0.25,
            letzter_anschlag: 100,
            klingt: None,
            angepasst_fuer: None,
            ablage: Vec::new(),
            anschlag_rest: 0.0,
            gitter: Rect::NOTHING,
            lauf: (Rect::NOTHING, Rect::NOTHING),
        }
    }
}

impl Pianoroll {
    /// Bildschirmpunkt in der Mitte der Zeile `ton` bei `schlag` (absolut, im letzten Bild),
    /// für Vorführung und Tests.
    pub fn punkt(&self, ton: u8, schlag: f64) -> Pos2 {
        let y = self.gitter.min.y + (self.oben - ton as f32 - 1.0) * self.zeile_h + self.zeile_h / 2.0;
        pos2(self.gitter.min.x + self.achse.x(schlag), y)
    }

    pub fn gitter(&self) -> Rect {
        self.gitter
    }

    /// Streifen der Bildlaufleisten im letzten Bild (waagrecht am unteren Rand des Editors,
    /// senkrecht am rechten Rand der Noten), für Tests und Bilder. Die Leisten liegen über
    /// der Fläche und sind nur zu sehen, wenn gescrollt wird oder die Maus dort steht (af-09).
    pub fn bildlauf_lage(&self) -> (Rect, Rect) {
        self.lauf
    }

    /// Anschlag-Spur im letzten Bild (Fläche, Zeitachse, Clipanfang), `None` = ausgeblendet.
    pub fn anschlagspur(&self) -> Option<anschlagspur::Spur> {
        self.anschlag_spur
    }

    /// Regler-Bereich im letzten Bild (OSY-24), `None` = ausgeblendet oder er zeigt den Anschlag.
    pub fn reglerflaeche(&self) -> Option<reglerspur::Flaeche> {
        self.regler_flaeche
    }
}

/// Lineal mit Taktzahlen für die Editoren (Pianoroll, Audio).
pub fn editor_lineal(pa: &Painter, r: Rect, achse: &Zeitachse, t: &dyn osynth_modell::Takte, clip: Option<(f64, f64, Color32)>) {
    pa.rect_filled(r, 0.0, theme::head());
    if let Some((a, e, farbe)) = clip {
        let cr = Rect::from_min_max(pos2(r.min.x + achse.x(a), r.min.y + 18.0), pos2(r.min.x + achse.x(e), r.max.y - 1.0));
        pa.rect_filled(cr.intersect(r), 0.0, schattieren(farbe, -0.18));
    }
    // sichtbare Takte der Reihe nach (stimmt auch nach einem Taktartwechsel, OSY-23)
    if r.width() <= 0.0 || !achse.px_pro_schlag.is_finite() || achse.px_pro_schlag <= 0.0 {
        malen::hstrich(pa, r.min.x, r.max.x, r.max.y - 1.0, theme::line());
        return;
    }
    let bis = achse.schlag(r.width());
    let mut takte = Vec::new();
    let mut tk = t.takt_bei(achse.links.max(0.0));
    while tk.anfang <= bis + 1e-9 && takte.len() < 4096 {
        takte.push(tk);
        let naechster = t.takt(tk.nummer + 1);
        if naechster.anfang <= tk.anfang {
            break;
        }
        tk = naechster;
    }
    let kuerzester = takte.iter().map(|t| t.laenge()).fold(f64::MAX, f64::min).clamp(1e-3, 64.0);
    let mut schritt = 1i64;
    let breit = malen::textbreite(pa, &(takte.last().map(|t| t.nummer).unwrap_or(1) + 1).to_string(), theme::schrift(theme::FS_NEBEN)) as f64 + 14.0;
    while schritt < (1i64 << 40) && schritt as f64 * kuerzester * achse.px_pro_schlag < breit {
        schritt *= 2;
    }
    if achse.px_pro_schlag >= 10.0 {
        for tk in &takte {
            for q in 1..tk.taktart.zaehler {
                malen::vstrich(pa, r.min.x + achse.x(tk.anfang + q as f64 * tk.zaehlzeit()), r.max.y - 7.0, r.max.y - 1.0, theme::hair());
            }
        }
    }
    for tk in &takte {
        let x = r.min.x + achse.x(tk.anfang);
        if (tk.nummer - 1) % schritt == 0 {
            malen::vstrich(pa, x, r.min.y + theme::abstand::XS, r.max.y - 1.0, theme::ctl_hi());
            pa.text(pos2(x + theme::abstand::S, r.min.y + 10.0), Align2::LEFT_CENTER, tk.nummer.to_string(), theme::schrift(theme::FS_NEBEN), theme::t_2());
        }
    }
    malen::hstrich(pa, r.min.x, r.max.x, r.max.y - 1.0, theme::line());
}

/// Senkrechte Rasterlinien (Takt, Schlag, feiner) für Editoren (Audio-Editor: Sechzehntel).
pub fn editor_raster(pa: &Painter, r: Rect, achse: &Zeitachse, t: &dyn osynth_modell::Takte) {
    malen::raster(pa, r, achse, t, Raster::Sechzehntel, malen::RasterFlaeche::Editor);
}

pub struct RollDaten<'a> {
    pub projekt: &'a mut Projekt,
    pub status: &'a Status,
    pub aktionen: &'a mut Vec<Aktion>,
}

impl Pianoroll {
    /// Taktart am Anfang des offenen Clips (Schrittweiten für Raster „Takt“ und Quantisieren).
    fn taktart_am_clip(&self, p: &Projekt) -> Taktart {
        let pos = self.clip.as_deref().and_then(|id| b::clip(p, id)).map(|c| c.position.max(0.0)).unwrap_or(0.0);
        p.zeitkarte().taktart_bei(pos)
    }

    pub fn oeffnen(&mut self, clip: &str) {
        if self.clip.as_deref() != Some(clip) {
            self.clip = Some(clip.to_string());
            self.auswahl.clear();
            self.angepasst_fuer = None;
        }
    }

    /// Kopfzeile rechts neben den Reitern: Info, Werkzeuge, Raster, Quantisieren, Anschlag.
    pub fn kopfleiste(&mut self, ui: &mut egui::Ui, r: Rect, p: &mut Projekt) {
        let Some((si, ci)) = self.clip.as_deref().and_then(|id| b::clip_finden(p, id)) else { return };
        let pa = ui.painter().with_clip_rect(r);
        let ppp = ui.ctx().pixels_per_point();
        let cy = r.center().y;
        let spur_farbe = p.spuren[si].farbe;
        let spur_name = p.spuren[si].name.clone();
        let zk = p.zeitkarte();
        let clip_id = p.spuren[si].clips[ci].id.clone();
        let clip_name = p.spuren[si].clips[ci].name.clone();
        let clip_farbe = p.spuren[si].clips[ci].farbe;
        let c = &p.spuren[si].clips[ci];
        let takte = crate::raster::takte_zwischen(c.position, c.position + c.laenge, &zk);
        let takte = (takte * 1000.0).round() / 1000.0;
        let neben = format!(" · {spur_name} · {} {}", theme::zahl(takte, if takte.fract() == 0.0 { 0 } else { 1 }), if takte == 1.0 { "Takt" } else { "Takte" });

        // rechts nach links
        let mut x = r.max.x;
        // Anschlag der Auswahl (ziehen)
        let anschlag = {
            let ClipInhalt::Midi(m) = &c.inhalt else { return };
            let v: Vec<u8> = self.auswahl.iter().filter_map(|&i| m.noten.get(i).map(|n| n.anschlag)).collect();
            if v.is_empty() { None } else { Some((v.iter().map(|&a| a as u32).sum::<u32>() / v.len() as u32) as u8) }
        };
        // Knopf „Anschlag“ (Entscheidung D): Klick blendet die Anschlag-Spur ein und aus,
        // senkrecht ziehen ändert den Anschlag der Auswahl bzw. für neue Noten (Wert klein)
        // Der Pfeil daneben (OSY-24) wählt, was der Bereich zeigt: Anschlag, Pitchbend, CCs
        let regler_wahl = self.regler.wahl;
        let seg = Segment {
            text: Some(regler_wahl.name()),
            klein: regler_wahl.art().is_none().then(|| anschlag.unwrap_or(self.letzter_anschlag).to_string()),
            an: self.anschlag_an,
            tipp: Some(match regler_wahl.art() {
                None => "Anschlag-Spur ein/aus; senkrecht ziehen ändert den Anschlag der Auswahl bzw. für neue Noten".into(),
                Some(a) => format!("Bereich „{}“ unter den Noten ein/aus", a.name()),
            }),
            ..Default::default()
        };
        let segs = [seg, Segment { chevron: true, min_b: Some(24.0), tipp: Some(reglerspur::MENUE_TIPP.into()), ..Default::default() }];
        let bb = malen::grp_breite(&pa, GrpArt::Klein, &segs);
        x -= bb;
        let (rs, _) = malen::grp(ui, Id::unique("roll-anschlag"), pos2(x, cy), GrpArt::Klein, &segs);
        if rs[0].clicked() {
            self.anschlag_an = !self.anschlag_an;
        }
        let vorhanden = match &c.inhalt {
            ClipInhalt::Midi(m) => m.regler_arten(),
            ClipInhalt::Audio(_) | ClipInhalt::Muster(_) => Vec::new(),
        };
        egui::Popup::menu(&rs[1]).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            if reglerspur::menue(ui, &mut self.regler, &vorhanden) {
                self.anschlag_an = true;
                ui.close();
            }
        });
        let ar = rs[0].clone().interact(Sense::drag());
        if ar.dragged() && regler_wahl.art().is_none() {
            self.anschlag_rest -= ar.drag_delta().y;
            let d = (self.anschlag_rest / 2.0).trunc();
            if d != 0.0 {
                self.anschlag_rest -= d * 2.0;
                if let Some(ClipInhalt::Midi(m)) = p.spuren.get_mut(si).and_then(|s| s.clips.get_mut(ci)).map(|c| &mut c.inhalt) {
                    if self.auswahl.is_empty() {
                        self.letzter_anschlag = b::anschlag(self.letzter_anschlag as f64 + d as f64);
                    }
                    for &i in &self.auswahl {
                        if let Some(n) = m.noten.get_mut(i) {
                            n.anschlag = b::anschlag(n.anschlag as f64 + d as f64);
                        }
                    }
                }
            }
        }
        x -= theme::abstand::M;
        // Quantisieren und daneben das Aufklappfeld (OSY-14, Logic-nah, F zeigt nur den Knopf)
        let segs = [
            Segment { text: Some("Quantisieren".into()), tipp: Some(format!("Auswahl quantisieren: {} ({})", self.quant.text(self.raster.wert), crate::tasten::text(Taste::Quantisieren))), ..Default::default() },
            Segment { chevron: true, min_b: Some(24.0), tipp: Some("Quantisieren einstellen".into()), ..Default::default() },
        ];
        x -= malen::grp_breite(&pa, GrpArt::Klein, &segs);
        let (rs, _) = malen::grp(ui, Id::unique("roll-quant"), pos2(x, cy), GrpArt::Klein, &segs);
        if rs[0].clicked() {
            self.quantisieren(p);
        }
        // af-02: Solange das Feld offen ist, wirkt jede Änderung darin sofort auf die Noten
        let offen = egui::Popup::menu(&rs[1])
            .frame(malen::menue_rahmen().inner_margin(egui::Margin::same(QUANT_FELD_RAND as i8)))
            .gap(theme::abstand::XS)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| quant_feld(ui, &mut self.quant, self.raster.wert))
            .is_some();
        self.quant_sofort(ui.ctx(), p, offen);
        x -= theme::abstand::M;
        // Notenskalaquantisierung (Entscheidung E, 1.12.2026, Logic-nah, leicht änderbare Stelle):
        // 1. Knopf „Skala“: Einrasten beim Bewegen/Zeichnen umschalten
        // 2. Knopf „In Skala“: alle gewählten (sonst alle) Noten sofort in die aktive Skala bewegen
        // 3. Pfeil: eigene Skala für Clip, Spur oder Projekt wählen
        let (aktive_skala, quelle) = self.aktive_skala_mit_quelle(p);
        let skala_kurz = aktive_skala.map(|s| s.kurztext()).unwrap_or_else(|| "–".into());
        let quelle_hinweis = match quelle {
            SkalaQuelle::Clip => " (eigene Clip-Skala)",
            SkalaQuelle::Spur => " (eigene Spur-Skala)",
            SkalaQuelle::Projekt => " (Projekt-Tonart)",
            SkalaQuelle::Keine => "",
        };
        let skala_an = self.skala_einrasten && aktive_skala.is_some();
        let segs = [
            Segment {
                text: Some("Skala".into()),
                klein: Some(skala_kurz.clone()),
                an: skala_an,
                farbe: (!skala_an).then_some(theme::t_3()),
                tipp: Some(if aktive_skala.is_some() {
                    format!("Skalen-Einrasten an/aus: neu bewegte und gezeichnete Noten folgen {skala_kurz}{quelle_hinweis}")
                } else {
                    "Skalen-Einrasten: zuerst im Pfeil-Menü oder oben in der Kopfzeile eine Skala wählen".into()
                }),
                ..Default::default()
            },
            Segment {
                text: Some("In Skala".into()),
                aus: aktive_skala.is_none(),
                tipp: Some(if aktive_skala.is_some() {
                    format!("Ausgewählte Noten (ohne Auswahl: alle im Clip) in {skala_kurz} einpassen")
                } else {
                    "Erst eine Skala wählen".into()
                }),
                ..Default::default()
            },
            Segment { chevron: true, min_b: Some(24.0), tipp: Some("Skala einstellen".into()), ..Default::default() },
        ];
        x -= malen::grp_breite(&pa, GrpArt::Klein, &segs);
        let (rs, _) = malen::grp(ui, Id::unique("roll-skala"), pos2(x, cy), GrpArt::Klein, &segs);
        if rs[0].clicked() {
            if aktive_skala.is_some() {
                self.skala_einrasten = !self.skala_einrasten;
            } else {
                // Noch keine Skala gesetzt: Standard C-Dur als Projekt-Tonart setzen und aktivieren,
                // damit der Knopf sofort eine greifbare Wirkung hat (jederzeit im Pfeil-Menü änderbar)
                p.tonart = Some(Notenskala::neu(0, TonleiterArt::Dur).text());
                self.skala_einrasten = true;
            }
        }
        if rs[1].clicked() {
            self.skala_anwenden(p);
        }
        let mut skala_ziel = self.skala_ziel;
        egui::Popup::menu(&rs[2])
            .frame(malen::menue_rahmen().inner_margin(egui::Margin::same(QUANT_FELD_RAND as i8)))
            .gap(theme::abstand::XS)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                skala_feld(ui, p, si, ci, &mut skala_ziel);
            });
        self.skala_ziel = skala_ziel;
        x -= theme::abstand::M;
        x = malen::raster_knopf(ui, "roll-raster", pos2(x, cy), true, &mut self.raster).min.x;
        x -= theme::abstand::M;
        let segs = [
            Segment::icon(Icon::Pointer).an(self.werkzeug == RollWerkzeug::Zeiger).tipp("Zeiger: auswählen, verschieben, Länge am rechten Rand, Alt kopiert, Doppelklick legt Note an"),
            Segment::icon(Icon::Pencil).an(self.werkzeug == RollWerkzeug::Stift).tipp("Stift: Noten zeichnen"),
            Segment::icon(Icon::Scissors).an(self.werkzeug == RollWerkzeug::Schere).tipp("Schere: Noten teilen (Alt ohne Raster)"),
            Segment::icon(Icon::Stumm).an(self.werkzeug == RollWerkzeug::Stumm).tipp("Noten-Mute: einzelne Noten stummschalten, Ziehen über mehrere Noten"),
            Segment::icon(Icon::Kleben).an(self.werkzeug == RollWerkzeug::Kleben).tipp("Noten kleben: ausgewählte Noten derselben Tonhöhe verbinden"),
            Segment::icon(Icon::Anschlag).an(self.werkzeug == RollWerkzeug::Anschlag).tipp("Anschlag: senkrecht ziehen"),
        ];
        x -= malen::grp_breite(&pa, GrpArt::Klein, &segs);
        let (rs, _) = malen::grp(ui, Id::unique("roll-werkzeug"), pos2(x, cy), GrpArt::Klein, &segs);
        for (i, w) in [RollWerkzeug::Zeiger, RollWerkzeug::Stift, RollWerkzeug::Schere, RollWerkzeug::Stumm, RollWerkzeug::Kleben, RollWerkzeug::Anschlag].into_iter().enumerate() {
            if rs[i].clicked() {
                self.werkzeug = w;
            }
        }

        // Links: OSY-48 Farbpunkt, Clipname, Spur und Takte (sauber gekürzt vor den Werkzeugen)
        let fp = Rect::from_center_size(pos2(r.min.x + theme::abstand::S, cy), vec2(theme::ICON_S, theme::ICON_S));
        let fresp = ui.interact(fp.expand(theme::abstand::XS), Id::unique(("roll-clip-farbe", clip_id.as_str())), Sense::click()).on_hover_text("Clip-Farbe wählen");
        fresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Clip-Farbe"));
        pa.rect_filled(fp, theme::ecke_s(), theme::spurfarbe(clip_farbe.unwrap_or(spur_farbe)));
        if fresp.hovered() {
            pa.rect_stroke(fp.expand(1.0), theme::ecke_m(), theme::strich(ppp, theme::t_hi()), egui::StrokeKind::Middle);
        }
        egui::Popup::menu(&fresp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            malen::menue_titel(ui, "Clip-Farbe");
            if let Some(neu) = crate::widgets::clip_farbwahl(ui, clip_farbe, spur_farbe) {
                if let Some(c) = p.spuren.get_mut(si).and_then(|s| s.clips.get_mut(ci)) {
                    c.farbe = neu;
                }
                ui.close();
            }
        });
        let tx = fp.max.x + theme::abstand::M;
        let text_ende = (x - theme::abstand::L).max(tx);
        if text_ende > tx + 16.0 {
            let info_b = crate::widgets::text_gekuerzt(&pa, Rect::from_x_y_ranges(tx..=text_ende, r.min.y..=r.max.y), Align2::LEFT_CENTER, &clip_name, theme::schrift_semibold(theme::FS_BASIS), theme::t_hi());
            if tx + info_b + 16.0 < text_ende {
                crate::widgets::text_gekuerzt(&pa, Rect::from_x_y_ranges(tx + info_b..=text_ende, r.min.y..=r.max.y), Align2::LEFT_CENTER, &neben, theme::schrift(theme::FS_BASIS), theme::t_2());
            }
        }
    }

    /// Ausgewählte Noten (ohne Auswahl: alle Noten unter dem Playhead) am Playhead teilen (OSY-133).
    pub fn noten_teilen_am_playhead(&mut self, p: &mut Projekt, position: f64) {
        let Some(c) = self.clip.as_deref().and_then(|id| b::clip_mut(p, id)) else { return };
        let clip_pos = crate::clipgriffe::inhalt_bereich(c).0;
        let schnitt = position - clip_pos;
        let ClipInhalt::Midi(m) = &mut c.inhalt else { return };
        let ziele: Vec<usize> = if self.auswahl.is_empty() { (0..m.noten.len()).collect() } else { self.auswahl.clone() };
        let neu = b::noten_teilen(&mut m.noten, &ziele, schnitt);
        if !neu.is_empty() {
            self.auswahl = neu;
        }
    }

    /// Ausgewählte Noten stummschalten bzw. Stummschaltung aufheben (OSY-133).
    pub fn noten_stumm_umschalten(&mut self, p: &mut Projekt) {
        if self.auswahl.is_empty() {
            return;
        }
        if let Some(c) = self.clip.as_deref().and_then(|id| b::clip_mut(p, id))
            && let ClipInhalt::Midi(m) = &mut c.inhalt
        {
            b::noten_stumm_umschalten(&mut m.noten, &self.auswahl);
        }
    }

    /// Ausgewählte Noten derselben Tonhöhe kleben (OSY-133).
    pub fn noten_kleben(&mut self, p: &mut Projekt) {
        if self.auswahl.len() < 2 {
            return;
        }
        if let Some(c) = self.clip.as_deref().and_then(|id| b::clip_mut(p, id))
            && let ClipInhalt::Midi(m) = &mut c.inhalt
        {
            self.auswahl = b::noten_kleben(&mut m.noten, &self.auswahl);
        }
    }

    /// Auswahl (ohne Auswahl: alle Noten) mit den zuletzt gewählten Werten quantisieren.
    pub fn quantisieren(&mut self, p: &mut Projekt) {
        let q = self.quant.rechnung(self.raster.wert, self.taktart_am_clip(p));
        if let Some(c) = self.clip.as_deref().and_then(|id| b::clip_mut(p, id))
            && let ClipInhalt::Midi(m) = &mut c.inhalt
        {
            let alle: Vec<usize> = if self.auswahl.is_empty() { (0..m.noten.len()).collect() } else { self.auswahl.clone() };
            b::noten_quantisieren_mit(&mut m.noten, &alle, &q);
        }
    }

    /// Aktive Notenskala für den offenen Clip samt Herkunft (Clip > Spur > Projekt).
    pub fn aktive_skala_mit_quelle(&self, p: &Projekt) -> (Option<Notenskala>, SkalaQuelle) {
        let Some((si, ci)) = self.clip.as_deref().and_then(|id| b::clip_finden(p, id)) else {
            return match p.projekt_skala() {
                Some(s) => (Some(s), SkalaQuelle::Projekt),
                None => (None, SkalaQuelle::Keine),
            };
        };
        if let ClipInhalt::Midi(m) = &p.spuren[si].clips[ci].inhalt
            && let Some(s) = m.skala
        {
            return (Some(s), SkalaQuelle::Clip);
        }
        if let Some(s) = p.spuren[si].skala {
            return (Some(s), SkalaQuelle::Spur);
        }
        match p.projekt_skala() {
            Some(s) => (Some(s), SkalaQuelle::Projekt),
            None => (None, SkalaQuelle::Keine),
        }
    }

    /// Aktive Notenskala für den offenen Clip (Kurzform).
    pub fn aktive_skala(&self, p: &Projekt) -> Option<Notenskala> {
        self.aktive_skala_mit_quelle(p).0
    }

    /// Ein-Klick-Skalenquantisierung: ausgewählte Noten (ohne Auswahl: alle im offenen Clip)
    /// auf die jeweils nächstliegende Stufe der aktiven Skala bewegen (als ein Rückgängig-Schritt).
    pub fn skala_anwenden(&mut self, p: &mut Projekt) {
        let Some(sk) = self.aktive_skala(p) else { return };
        if let Some(c) = self.clip.as_deref().and_then(|id| b::clip_mut(p, id))
            && let ClipInhalt::Midi(m) = &mut c.inhalt
        {
            let ziele: Vec<usize> = if self.auswahl.is_empty() { (0..m.noten.len()).collect() } else { self.auswahl.clone() };
            for i in ziele {
                if let Some(n) = m.noten.get_mut(i) {
                    n.tonhoehe = sk.einrasten(n.tonhoehe);
                }
            }
        }
    }

    /// af-02: Sitzung im Aufklappfeld führen. `offen` = das Feld ist in diesem Bild zu sehen.
    /// Beim Öffnen ändert sich nichts; ab der ersten Änderung eines Werts stehen die Noten
    /// so, als wäre der Ausgang einmal mit den aktuellen Werten quantisiert worden.
    fn quant_sofort(&mut self, ctx: &egui::Context, p: &mut Projekt, offen: bool) {
        let clip_id = self.clip.clone().filter(|_| offen);
        let Some(id) = clip_id else {
            self.quant_sitzung = None;
            return;
        };
        let rechnung = self.quant.rechnung(self.raster.wert, self.taktart_am_clip(p));
        let Some(c) = b::clip_mut(p, &id) else {
            self.quant_sitzung = None;
            return;
        };
        let ClipInhalt::Midi(m) = &mut c.inhalt else {
            self.quant_sitzung = None;
            return;
        };
        let bild = ctx.cumulative_frame_nr();
        match &mut self.quant_sitzung {
            Some(s) if s.clip == id && s.stand == m.noten => {
                s.bild = bild;
                if s.rechnung != rechnung {
                    m.noten.clone_from(&s.ausgang);
                    b::noten_quantisieren_mit(&mut m.noten, &s.ziele, &rechnung);
                    s.rechnung = rechnung;
                    s.stand.clone_from(&m.noten);
                    // der Clip wächst beim Zeichnen wieder mit, wenn ein Notenende herausragt
                    c.laenge = s.ausgang_laenge;
                }
            }
            _ => {
                let ziele = if self.auswahl.is_empty() { (0..m.noten.len()).collect() } else { self.auswahl.clone() };
                self.quant_sitzung = Some(QuantSitzung { clip: id, ausgang: m.noten.clone(), ausgang_laenge: c.laenge, ziele, rechnung, stand: m.noten.clone(), bild });
            }
        }
    }

    /// Ist das Aufklappfeld „Quantisieren“ in diesem Bild offen (af-02)? Die App hält damit
    /// den Rückgängig-Verlauf an: Alle Änderungen einer Sitzung im Feld sind ein Schritt.
    pub fn quant_feld_offen(&self, ctx: &egui::Context) -> bool {
        self.quant_sitzung.as_ref().is_some_and(|s| s.bild == ctx.cumulative_frame_nr())
    }

    /// Tastenkürzel, wenn der Editor den Fokus hat.
    pub fn taste(&mut self, t: Taste, p: &mut Projekt, position: f64) {
        // Kürzel mit derselben Bedeutung wie im Arrangement (Weiche in `tasten.rs`)
        let roll = match t {
            Taste::Ausschneiden => Some(RollKuerzel::Ausschneiden),
            Taste::ZoomAuswahl => Some(RollKuerzel::ZoomAufAuswahl),
            _ => None,
        };
        if let Some(k) = roll {
            self.kuerzel(k, p);
            return;
        }
        let tk = self.taktart_am_clip(p);
        let schritt = self.raster.schritt(tk).unwrap_or(0.25);
        if t == Taste::Quantisieren {
            self.quantisieren(p);
            return;
        }
        if t == Taste::TeilenAmPlayhead {
            self.noten_teilen_am_playhead(p, position);
            return;
        }
        if t == Taste::ClipStumm {
            self.noten_stumm_umschalten(p);
            return;
        }
        if t == Taste::ClipKleben {
            self.noten_kleben(p);
            return;
        }
        if t == Taste::Einrasten {
            self.raster.umschalten();
            return;
        }
        let aktive_skala = self.skala_einrasten.then(|| self.aktive_skala(p)).flatten();
        let Some(c) = self.clip.as_deref().and_then(|id| b::clip_mut(p, id)) else { return };
        let clip_pos = crate::clipgriffe::inhalt_bereich(c).0; // mit Loop: Anfang des Durchgangs (OSY-11)
        let mit_loop = c.schleife.is_some();
        let ClipInhalt::Midi(m) = &mut c.inhalt else { return };
        // Punkte des Regler-Bereichs (OSY-24): Entf, Kopieren, Einfügen … wirken auf Noten und Punkte
        let noten_anfaenge: Vec<f64> = self.auswahl.iter().filter_map(|&i| m.noten.get(i).map(|n| n.start)).collect();
        self.regler.taste(t, m, &noten_anfaenge, schritt, (position - clip_pos).max(0.0));
        let transponieren = |m: &mut osynth_modell::MidiClip, auswahl: &[usize], d: i32| {
            for &i in auswahl {
                if let Some(n) = m.noten.get_mut(i) {
                    if let Some(sk) = aktive_skala {
                        n.tonhoehe = match d {
                            1 => sk.schritt(n.tonhoehe, 1),
                            -1 => sk.schritt(n.tonhoehe, -1),
                            _ => sk.einrasten((n.tonhoehe as i32 + d).clamp(0, 127) as u8),
                        };
                    } else {
                        n.tonhoehe = (n.tonhoehe as i32 + d).clamp(0, 127) as u8;
                    }
                }
            }
        };
        match t {
            Taste::Loeschen => {
                b::noten_loeschen(&mut m.noten, &self.auswahl);
                self.auswahl.clear();
            }
            Taste::AllesAuswaehlen => self.auswahl = (0..m.noten.len()).collect(),
            Taste::Hoch | Taste::HalbtonHoch => transponieren(m, &self.auswahl, 1),
            Taste::Runter | Taste::HalbtonRunter => transponieren(m, &self.auswahl, -1),
            Taste::OktaveHoch => transponieren(m, &self.auswahl, 12),
            Taste::OktaveRunter => transponieren(m, &self.auswahl, -12),
            Taste::Links | Taste::Rechts => {
                let d = if t == Taste::Links { -schritt } else { schritt };
                for &i in &self.auswahl {
                    if let Some(n) = m.noten.get_mut(i) {
                        n.start = (n.start + d).max(0.0);
                    }
                }
            }
            Taste::Kopieren => self.ablage = self.auswahl.iter().filter_map(|&i| m.noten.get(i).copied()).collect(),
            Taste::Einfuegen => {
                let a = self.ablage.iter().map(|n| n.start).fold(f64::MAX, f64::min);
                if a < f64::MAX {
                    self.auswahl.clear();
                    let ziel = (position - clip_pos).max(0.0);
                    for n in self.ablage.clone() {
                        m.noten.push(Note { start: ziel + n.start - a, ..n });
                        self.auswahl.push(m.noten.len() - 1);
                    }
                }
            }
            Taste::Duplizieren => {
                let (a, e) = self.auswahl.iter().filter_map(|&i| m.noten.get(i)).fold((f64::MAX, f64::MIN), |(a, e), n| (a.min(n.start), e.max(n.start + n.laenge)));
                if a < f64::MAX {
                    // gewählte Punkte gehen mit (OSY-24): gemeinsame Spanne, gleicher Abstand
                    let (a, e) = self.regler.spanne(m, a, e);
                    let d = ((e - a) / schritt).ceil() * schritt;
                    let neu = b::noten_kopieren(&mut m.noten, &self.auswahl);
                    for &i in &neu {
                        m.noten[i].start += d;
                    }
                    self.auswahl = neu;
                    self.regler.duplizieren(m, d);
                }
            }
            Taste::Abbrechen => self.auswahl.clear(),
            _ => {}
        }
        // Clip wächst mit, wenn Noten hinten herausragen
        let ende = m.noten.iter().map(|n| n.start + n.laenge).fold(0.0, f64::max);
        if ende > c.laenge && !mit_loop {
            let takt = tk.schlaege_pro_takt();
            c.laenge = (ende / takt).ceil() * takt;
        }
    }

    /// Pianoroll-Kürzel ausführen (OSY-7, OSY-3).
    pub fn kuerzel(&mut self, k: RollKuerzel, p: &mut Projekt) {
        match k {
            RollKuerzel::Ausschneiden => {
                let Some(c) = self.clip.as_deref().and_then(|id| b::clip_mut(p, id)) else { return };
                let ClipInhalt::Midi(m) = &mut c.inhalt else { return };
                // gewählte Punkte des Regler-Bereichs gehen mit (OSY-24)
                let noten_anfang = self.auswahl.iter().filter_map(|&i| m.noten.get(i).map(|n| n.start)).min_by(f64::total_cmp);
                let punkte = self.regler.ausschneiden(m, noten_anfang);
                if self.auswahl.is_empty() {
                    if punkte {
                        self.ablage.clear();
                    }
                    return;
                }
                self.ablage = self.auswahl.iter().filter_map(|&i| m.noten.get(i).copied()).collect();
                b::noten_loeschen(&mut m.noten, &self.auswahl);
                self.auswahl.clear();
            }
            RollKuerzel::ZoomAufAuswahl => self.zoom_auf_auswahl(p),
        }
    }

    /// Zeilenhöhe ändern, die Mitte bleibt stehen.
    pub fn zoom_senkrecht(&mut self, faktor: f32) {
        let h = self.gitter.height().max(1.0);
        let mitte = self.oben - h / self.zeile_h / 2.0;
        self.zeile_h = (self.zeile_h * faktor).clamp(ZEILE_MIN, ZEILE_MAX);
        self.oben = (mitte + h / self.zeile_h / 2.0).clamp((h / self.zeile_h).min(128.0), 128.0);
    }

    fn ausschnitt(&self) -> Ausschnitt {
        Ausschnitt { achse: self.achse, zeile_h: self.zeile_h, oben: self.oben }
    }

    /// Z (Logic): auf die gewählten Noten zoomen, ohne Auswahl auf den ganzen Clip
    /// (waagrecht auf seine Länge, senkrecht auf alle Noten darin). Noch einmal Z, ohne dass
    /// sich Ausschnitt oder Auswahl inzwischen geändert haben, holt den Ausschnitt von vor
    /// dem ersten Z zurück (af-08, wie im Arrangement).
    pub fn zoom_auf_auswahl(&mut self, p: &Projekt) {
        if let Some(z) = self.zoom_vorher.take()
            && z.gesetzt == self.ausschnitt()
            && Some(z.clip.as_str()) == self.clip.as_deref()
            && z.auswahl == self.auswahl
        {
            self.achse = z.vorher.achse;
            self.zeile_h = z.vorher.zeile_h;
            self.oben = z.vorher.oben;
            return;
        }
        let Some(c) = self.clip.as_deref().and_then(|id| b::clip(p, id)) else { return };
        let ClipInhalt::Midi(m) = &c.inhalt else { return };
        let gewaehlt: Vec<&Note> = self.auswahl.iter().filter_map(|&i| m.noten.get(i)).collect();
        let (a, e) = if gewaehlt.is_empty() {
            (c.position, c.position + c.laenge)
        } else {
            let a = gewaehlt.iter().map(|n| n.start).fold(f64::MAX, f64::min);
            let e = gewaehlt.iter().map(|n| n.start + n.laenge).fold(f64::MIN, f64::max);
            (c.position + a, c.position + e)
        };
        let noten: Vec<&Note> = if gewaehlt.is_empty() { m.noten.iter().collect() } else { gewaehlt };
        let toene = noten.iter().map(|n| n.tonhoehe).fold(None, |acc: Option<(u8, u8)>, t| Some(acc.map_or((t, t), |(lo, hi)| (lo.min(t), hi.max(t)))));
        let g = self.gitter;
        if g.width() < 10.0 || g.height() < 10.0 {
            return;
        }
        let vorher = self.ausschnitt();
        let laenge = (e - a).max(0.25);
        self.achse.px_pro_schlag = ((g.width() * 0.92) as f64 / laenge).clamp(crate::raster::ZOOM_MIN, crate::raster::ZOOM_MAX);
        self.achse.links = (a - laenge * 0.04).max(0.0);
        if let Some((lo, hi)) = toene {
            // zwei Zeilen Luft oben und unten
            let zeilen = (hi - lo) as f32 + 1.0 + 4.0;
            self.zeile_h = (g.height() / zeilen).clamp(ZEILE_MIN, ZEILE_MAX);
            let mitte = (lo as f32 + hi as f32 + 1.0) / 2.0;
            self.oben = (mitte + g.height() / self.zeile_h / 2.0).clamp((g.height() / self.zeile_h).min(128.0), 128.0);
        }
        self.zoom_vorher = Some(ZoomMerker { vorher, gesetzt: self.ausschnitt(), clip: self.clip.clone().unwrap_or_default(), auswahl: self.auswahl.clone() });
    }

    pub fn zeichnen(&mut self, ui: &mut egui::Ui, rect: Rect, d: RollDaten) {
        let ppp = ui.ctx().pixels_per_point();
        let pa = ui.painter().with_clip_rect(rect);
        let Some((si, ci)) = self.clip.as_deref().and_then(|id| b::clip_finden(d.projekt, id)) else {
            pa.text(rect.center(), Align2::CENTER_CENTER, "Doppelklick auf einen Clip öffnet ihn hier", theme::schrift(theme::FS_BASIS), theme::t_3());
            return;
        };
        // Takte über die Zeitkarte (OSY-23); feste Schrittweiten in der Taktart am Clipanfang
        let zk = d.projekt.zeitkarte();
        let t = &zk;
        let taktart = zk.taktart_bei(d.projekt.spuren[si].clips[ci].position.max(0.0));
        let takt = taktart.schlaege_pro_takt();
        let tempo = d.projekt.tempo;
        let spur_id = d.projekt.spuren[si].id.clone();
        let farbe = theme::spurfarbe(d.projekt.spuren[si].clips[ci].farbe.unwrap_or(d.projekt.spuren[si].farbe));
        let lineal_r = Rect::from_min_max(pos2(rect.min.x + KLAVIATUR_B, rect.min.y), pos2(rect.max.x, rect.min.y + LINEAL_H));
        // unter den Noten die Anschlag-Spur mit Trenner (OSY-13). Die Bildlaufleisten (OSY-3)
        // liegen über der Fläche und nehmen keinen Platz weg (af-09): senkrecht am rechten
        // Rand der Noten, waagrecht am unteren Rand des Editors
        let dicke = bildlauf::DICKE;
        let spur_h = if self.anschlag_an {
            if self.anschlag_h <= 0.0 {
                self.anschlag_h = (rect.height() * 0.2).round().clamp(ANSCHLAG_MIN, ANSCHLAG_H);
            }
            let max = ((rect.height() - LINEAL_H - TRENNER_H) * 0.6).max(ANSCHLAG_MIN);
            self.anschlag_h = self.anschlag_h.clamp(ANSCHLAG_MIN, max);
            self.anschlag_h + TRENNER_H
        } else {
            0.0
        };
        let noten_unten = rect.max.y - spur_h;
        let tasten_r = Rect::from_min_max(pos2(rect.min.x, rect.min.y + LINEAL_H), pos2(rect.min.x + KLAVIATUR_B, noten_unten));
        let gitter_r = Rect::from_min_max(pos2(rect.min.x + KLAVIATUR_B, rect.min.y + LINEAL_H), pos2(rect.max.x, noten_unten));
        let lauf_w = Rect::from_min_max(pos2(gitter_r.min.x, rect.max.y - dicke), pos2(gitter_r.max.x, rect.max.y));
        let lauf_s = Rect::from_min_max(pos2(gitter_r.max.x - dicke, gitter_r.min.y), gitter_r.max);
        self.lauf = (lauf_w, lauf_s);
        let trenner_r = Rect::from_min_max(pos2(rect.min.x, noten_unten), pos2(rect.max.x, noten_unten + TRENNER_H));
        let spur_r = Rect::from_min_max(pos2(gitter_r.min.x, trenner_r.max.y), pos2(gitter_r.max.x, rect.max.y));
        let skala_r = Rect::from_min_max(pos2(rect.min.x, spur_r.min.y), pos2(gitter_r.min.x, spur_r.max.y));
        self.gitter = gitter_r;

        // beim ersten Öffnen: Clip einpassen, Noten senkrecht mittig
        if self.angepasst_fuer.as_deref() != Some(&*self.clip.clone().unwrap_or_default()) && gitter_r.width() > 50.0 {
            let c = &d.projekt.spuren[si].clips[ci];
            let laenge = c.laenge.max(takt);
            self.achse.px_pro_schlag = ((gitter_r.width() - 40.0) as f64 / laenge).clamp(4.0, 400.0);
            self.achse.links = (c.position - 0.02 * laenge).max(0.0);
            if let ClipInhalt::Midi(m) = &c.inhalt {
                let mitte = if m.noten.is_empty() { 60.0 } else { m.noten.iter().map(|n| n.tonhoehe as f32).sum::<f32>() / m.noten.len() as f32 };
                self.oben = mitte + gitter_r.height() / self.zeile_h / 2.0;
            }
            self.angepasst_fuer = self.clip.clone();
        }

        // Scrollen und Zoomen
        if let Some(m) = ui.ctx().pointer_hover_pos()
            && rect.contains(m)
            && ui.ctx().layer_id_at(m) == Some(ui.layer_id())
        {
            let (scroll, zoom, mods) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers));
            let anker = (m.x - gitter_r.min.x).max(0.0);
            // Strg+Rad zoomt waagrecht, Strg+Alt+Rad und Strg+Umschalt+Rad senkrecht (OSY-56)
            if zoom != 1.0 && (mods.ctrl || mods.command) && (mods.alt || mods.shift) {
                self.zeile_h = (self.zeile_h * zoom).clamp(ZEILE_MIN, ZEILE_MAX);
            } else if zoom != 1.0 {
                self.achse.zoomen(zoom as f64, anker);
            } else if mods.ctrl || mods.command {
                if mods.shift {
                    self.zeile_h = (self.zeile_h * (scroll.y / 300.0).exp()).clamp(ZEILE_MIN, ZEILE_MAX);
                } else if scroll.y != 0.0 {
                    self.achse.zoomen((scroll.y as f64 / 200.0).exp(), anker);
                }
            } else {
                let (dx, dy) = if mods.shift { (scroll.y + scroll.x, 0.0) } else { (scroll.x, scroll.y) };
                self.achse.links = (self.achse.links - dx as f64 / self.achse.px_pro_schlag).max(0.0);
                // (OSY-78: passen alle 128 Zeilen ins Gitter, läge die untere Grenze über der oberen)
                self.oben = (self.oben + dy / self.zeile_h).clamp((gitter_r.height() / self.zeile_h).min(128.0), 128.0);
            }
        }
        self.oben = self.oben.clamp((gitter_r.height() / self.zeile_h).min(128.0), 128.0);

        let zh = self.zeile_h;
        let achse = self.achse;
        let oben = self.oben;
        let y_von = |ton: f32| gitter_r.min.y + (oben - ton - 1.0) * zh;
        let ton_bei = |y: f32| -> i32 { (oben - (y - gitter_r.min.y) / zh).floor() as i32 };
        let x0 = gitter_r.min.x;
        // mit Loop nur der Inhalt eines Durchgangs (OSY-11), das Lineal zeigt sein Ende
        let (clip_pos, clip_len) = crate::clipgriffe::inhalt_bereich(&d.projekt.spuren[si].clips[ci]);

        let aktive_skala = self.aktive_skala(d.projekt);
        let skala_fang = self.skala_einrasten.then_some(aktive_skala).flatten();
        // Gitter: Zeilen
        let gp = pa.with_clip_rect(gitter_r);
        gp.rect_filled(gitter_r, 0.0, theme::panel());
        let unten_ton = ton_bei(gitter_r.max.y).max(0);
        let oben_ton = (oben.ceil() as i32).min(127);
        for ton in unten_ton..=oben_ton {
            let y = y_von(ton as f32);
            let zr = Rect::from_min_size(pos2(gitter_r.min.x, y), vec2(gitter_r.width(), zh));
            malen::roll_zeile(&gp, zr, b::ist_schwarz(ton as u8), ton);
            // Dezente Markierung bei aktivem Skalen-Einrasten: Töne außerhalb abgedunkelt, Grundton warm
            if let Some(sk) = skala_fang {
                if !sk.enthaelt(ton as u8) {
                    gp.rect_filled(zr, 0.0, theme::deckend(theme::SCHWARZ, 0.14));
                } else if (ton as u8) % 12 == sk.grundton {
                    gp.rect_filled(zr, 0.0, theme::amber().gamma_multiply(0.06));
                }
            }
        }
        // außerhalb des Clips abdunkeln
        let ca = x0 + self.achse.x(clip_pos);
        let ce = x0 + self.achse.x(clip_pos + clip_len);
        malen::raster(&gp, gitter_r, &self.achse, t, self.raster.wert, malen::RasterFlaeche::Editor);
        let dunkel = theme::deckend(theme::SCHWARZ, 0.27);
        if ca > gitter_r.min.x {
            gp.rect_filled(Rect::from_min_max(gitter_r.min, pos2(ca, gitter_r.max.y)), 0.0, dunkel);
        }
        if ce < gitter_r.max.x {
            gp.rect_filled(Rect::from_min_max(pos2(ce, gitter_r.min.y), gitter_r.max), 0.0, dunkel);
        }

        // Noten (kein Clone je Bild; Auswahl-Bitmaske für O(1)-Abfrage)
        let noten: &[Note] = match &d.projekt.spuren[si].clips[ci].inhalt {
            ClipInhalt::Midi(m) => m.noten.as_slice(),
            ClipInhalt::Audio(_) | ClipInhalt::Muster(_) => &[],
        };
        let auswahl_maske: Vec<bool> = if self.auswahl.is_empty() {
            Vec::new()
        } else {
            let mut m = vec![false; noten.len()];
            for &idx in &self.auswahl {
                if let Some(b) = m.get_mut(idx) {
                    *b = true;
                }
            }
            m
        };
        let ist_gewaehlt = |i: usize| auswahl_maske.get(i).copied().unwrap_or(false);
        let note_rect = |n: &Note| -> Rect {
            let x = x0 + achse.x(clip_pos + n.start);
            let w = ((n.laenge * achse.px_pro_schlag) as f32).max(3.0);
            Rect::from_min_size(pos2(x, y_von(n.tonhoehe as f32) + 1.0), vec2(w, zh - 2.0))
        };
        let min_s = achse.schlag(0.0) - clip_pos - 1e-6;
        let max_s = achse.schlag(gitter_r.width()) - clip_pos + 1e-6;
        let min_w_s = 3.0 / achse.px_pro_schlag.max(1e-6);
        let ecke_s = theme::ecke_s();
        let strich_gew = theme::strich(ppp, theme::WEISS);
        let strich_stumm_gew = theme::strich(ppp, theme::t_hi());
        let strich_stumm_norm = theme::strich(ppp, theme::hair());
        let farbe_gew = schattieren(farbe, 0.45);
        let farbe_stumm_gew = theme::t_3();
        let farbe_stumm_norm = theme::t_aus();
        let linie_stumm = theme::t_2().gamma_multiply(0.55);
        let ar_farbe_gew = theme::deckend(theme::SCHWARZ, 0.47);
        let ar_farbe_norm = theme::deckend(theme::SCHWARZ, 0.31);
        let maus = ui.ctx().pointer_hover_pos().filter(|m| gitter_r.contains(*m));
        let mut treffer: Vec<(usize, Rect)> = Vec::new();
        let mut ar_mesh = Mesh::default();
        let mut max_x_je_ton = [f32::NEG_INFINITY; 128];
        let ar_rect = |mesh: &mut Mesh, r: Rect, c: Color32| {
            if r.width() <= 0.0 || r.height() <= 0.0 {
                return;
            }
            let idx = mesh.vertices.len() as u32;
            mesh.colored_vertex(r.left_top(), c);
            mesh.colored_vertex(r.right_top(), c);
            mesh.colored_vertex(r.right_bottom(), c);
            mesh.colored_vertex(r.left_bottom(), c);
            mesh.add_triangle(idx, idx + 1, idx + 2);
            mesh.add_triangle(idx, idx + 2, idx + 3);
        };
        for (i, n) in noten.iter().enumerate() {
            let ton = n.tonhoehe as i32;
            if ton < unten_ton - 1 || ton > oben_ton + 1 || n.start > max_s || n.start + n.laenge.max(min_w_s) < min_s {
                continue;
            }
            let nr = malen::px_rect(note_rect(n), ppp);
            if nr.max.x < gitter_r.min.x || nr.min.x > gitter_r.max.x || nr.max.y < gitter_r.min.y || nr.min.y > gitter_r.max.y {
                continue;
            }
            let ton_idx = (n.tonhoehe as usize).min(127);
            if nr.min.x < max_x_je_ton[ton_idx] && !ar_mesh.vertices.is_empty() {
                // Exakte Z-Reihenfolge bei überlappenden Noten derselben Tonhöhe bewahren
                gp.add(Shape::mesh(std::mem::take(&mut ar_mesh)));
            }
            if nr.max.x > max_x_je_ton[ton_idx] {
                max_x_je_ton[ton_idx] = nr.max.x;
            }
            treffer.push((i, nr));
            let gewaehlt = ist_gewaehlt(i);
            let anteil = n.anschlag as f32 / 127.0;
            let ausserhalb = n.start >= clip_len || n.start + n.laenge <= 0.0;
            if n.stumm {
                let basis = if gewaehlt { farbe_stumm_gew } else { farbe_stumm_norm };
                let f = if ausserhalb { basis.gamma_multiply(0.45) } else { basis.gamma_multiply(0.75) };
                let rand = if gewaehlt { strich_stumm_gew } else { strich_stumm_norm };
                gp.rect(nr, ecke_s, f, rand, StrokeKind::Inside);
                if nr.width() > 8.0 && zh >= 8.0 {
                    // Durchgestrichene Linie kennzeichnet stumme Noten in beiden Themes klar
                    malen::hlinie(&gp, nr.min.x + 2.0, nr.max.x - 2.0, nr.center().y, linie_stumm);
                }
            } else {
                let f = if gewaehlt { farbe_gew } else { schattieren(farbe, -0.35 * (1.0 - anteil)) };
                let f = if ausserhalb { f.gamma_multiply(0.4) } else { f };
                if gewaehlt {
                    gp.rect(nr, ecke_s, f, strich_gew, StrokeKind::Inside);
                } else {
                    gp.rect_filled(nr, ecke_s, f);
                }
                // Anschlag als Strich in der Note (Logic zeigt ihn als Helligkeit), als Mesh gebündelt
                if nr.width() > 10.0 && zh >= 9.0 {
                    if ar_mesh.vertices.len() >= 60_000 {
                        gp.add(Shape::mesh(std::mem::take(&mut ar_mesh)));
                    }
                    let ar = Rect::from_min_size(pos2(nr.min.x + 3.0, nr.center().y - 0.75), vec2((nr.width() - 6.0) * anteil, 1.5));
                    ar_rect(&mut ar_mesh, ar, if gewaehlt { ar_farbe_gew } else { ar_farbe_norm });
                }
            }
        }
        if !ar_mesh.vertices.is_empty() {
            gp.add(Shape::mesh(ar_mesh));
        }

        // Klaviatur
        let kp = pa.with_clip_rect(tasten_r);
        kp.rect_filled(tasten_r, 0.0, theme::klaviatur_weiss());
        let gedrueckt = self.klingt.as_ref().map(|k| k.1);
        for ton in unten_ton..=oben_ton {
            let y = y_von(ton as f32);
            let zr = Rect::from_min_size(pos2(tasten_r.min.x, y), vec2(KLAVIATUR_B, zh));
            let schwarz = b::ist_schwarz(ton as u8);
            if Some(ton as u8) == gedrueckt {
                kp.rect_filled(malen::px_rect(zr, ppp), 0.0, theme::amber());
            } else if schwarz {
                let rad_s = theme::RADIUS_S as u8;
                kp.rect_filled(malen::px_rect(Rect::from_min_size(zr.min, vec2(KLAVIATUR_B * 0.62, zh)), ppp), CornerRadius { nw: 0, sw: 0, ne: rad_s, se: rad_s }, theme::klaviatur_schwarz());
                malen::hstrich(&kp, zr.min.x + KLAVIATUR_B * 0.62, zr.max.x, zr.center().y, theme::klaviatur_linie());
            } else if matches!(ton % 12, 4 | 11) {
                malen::hstrich(&kp, zr.min.x, zr.max.x, zr.min.y, theme::klaviatur_linie());
            }
            if ton % 12 == 0 {
                let ts = theme::FS_MIKRO.min(zh - 1.0).max(7.0);
                kp.text(pos2(zr.max.x - theme::abstand::XS, zr.center().y), Align2::RIGHT_CENTER, b::notenname(ton as u8), theme::schrift_medium(ts), theme::klaviatur_text());
                malen::hstrich(&kp, zr.min.x, zr.max.x, zr.max.y - 1.0, theme::klaviatur_oktave());
            }
            if let Some(sk) = skala_fang
                && sk.enthaelt(ton as u8)
                && zh >= 8.0
            {
                let punkt_farbe = if (ton as u8) % 12 == sk.grundton { theme::amber() } else { theme::t_3() };
                kp.circle_filled(pos2(zr.min.x + 5.0, zr.center().y), 2.0, punkt_farbe);
            }
        }
        malen::vstrich(&pa, tasten_r.max.x - 1.0, tasten_r.min.y, tasten_r.max.y, theme::line());
        let kresp = ui.interact(tasten_r, Id::unique("roll-klaviatur"), Sense::click_and_drag());
        if kresp.is_pointer_button_down_on()
            && let Some(m) = kresp.interact_pointer_pos()
        {
            let ton = ton_bei(m.y).clamp(0, 127) as u8;
            self.ziehen = Some(Ziehen::Taste);
            self.vorhoeren(d.aktionen, &spur_id, Some(ton), self.letzter_anschlag);
        } else if matches!(self.ziehen, Some(Ziehen::Taste)) {
            self.ziehen = None;
            self.vorhoeren(d.aktionen, &spur_id, None, 0);
        }

        // Lineal
        editor_lineal(&pa, lineal_r, &self.achse, t, Some((clip_pos, clip_pos + clip_len, farbe)));
        let ecke = Rect::from_min_max(rect.min, pos2(lineal_r.min.x, lineal_r.max.y));
        pa.rect_filled(ecke, 0.0, theme::head());
        malen::hstrich(&pa, ecke.min.x, ecke.max.x, ecke.max.y - 1.0, theme::line());
        malen::vstrich(&pa, ecke.max.x - 1.0, ecke.min.y, ecke.max.y, theme::line());
        let lresp = ui.interact(lineal_r, Id::unique("roll-lineal"), Sense::click_and_drag());
        if (lresp.clicked() || lresp.dragged())
            && let Some(m) = lresp.interact_pointer_pos()
        {
            let s = self.raster.einrasten(self.achse.schlag(m.x - x0).max(0.0), t);
            d.aktionen.push(Aktion::Engine(Befehl::Springen(s)));
        }

        // Anschlag-Spur (OSY-13): Trenner, Skala 127/64/1, Balken in Notenbreite
        let clip_pos_spur = d.projekt.spuren[si].clips[ci].position;
        self.anschlag_spur = (self.anschlag_an && spur_r.height() > 8.0).then_some(anschlagspur::Spur { rect: spur_r.shrink2(vec2(0.0, 6.0)), achse: self.achse, clip_pos: clip_pos_spur });
        let regler_art = self.regler.wahl.art();
        self.regler_flaeche = regler_art.and_then(|art| self.anschlag_spur.map(|sp| reglerspur::Flaeche { rect: sp.rect, achse: self.achse, null: clip_pos, art }));
        if let Some(sp) = self.anschlag_spur {
            let tresp = ui.interact(trenner_r, Id::unique("roll-anschlag-trenner"), Sense::drag()).on_hover_cursor(CursorIcon::ResizeRow);
            tresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Splitter, true, "Trenner Anschlag"));
            if tresp.dragged() {
                self.anschlag_h -= tresp.drag_delta().y;
            }
            pa.rect_filled(trenner_r, 0.0, theme::panel());
            malen::hstrich(&pa, trenner_r.min.x, trenner_r.max.x, trenner_r.min.y, theme::line());
            malen::hstrich(&pa, trenner_r.min.x, trenner_r.max.x, trenner_r.max.y - 1.0, theme::line());
            let griff = Rect::from_center_size(pos2(gitter_r.center().x, trenner_r.center().y), vec2(28.0, 2.0));
            pa.rect_filled(malen::px_rect(griff, ppp), theme::ecke_s(), if tresp.hovered() || tresp.dragged() { theme::t_2() } else { theme::trenner_griff() });
            // Skala links (statt Klaviatur)
            pa.rect_filled(skala_r, 0.0, theme::well());
            malen::vstrich(&pa, skala_r.max.x - 1.0, skala_r.min.y, skala_r.max.y, theme::line());
            for (v, a) in [(127u8, Align2::RIGHT_TOP), (64, Align2::RIGHT_CENTER), (1, Align2::RIGHT_BOTTOM)].into_iter().filter(|_| regler_art.is_none()) {
                let y = match v {
                    127 => sp.rect.min.y - theme::abstand::XXS,
                    1 => sp.rect.max.y + theme::abstand::XXS,
                    _ => sp.y(v),
                };
                pa.text(pos2(skala_r.max.x - theme::abstand::S, y), a, v.to_string(), theme::schrift(theme::FS_KLEIN), theme::t_3());
            }
            // Fläche und Balken
            let sp_pa = pa.with_clip_rect(spur_r);
            sp_pa.rect_filled(spur_r, 0.0, theme::well());
            editor_raster(&sp_pa, spur_r, &self.achse, t);
            // Regler statt Anschlag (OSY-24): Punkte und Linien bzw. Blöcke
            if let Some(fl) = self.regler_flaeche {
                let spur = match &d.projekt.spuren[si].clips[ci].inhalt {
                    ClipInhalt::Midi(m) => m.regler_spur(fl.art),
                    ClipInhalt::Audio(_) | ClipInhalt::Muster(_) => None,
                };
                reglerspur::malen(&reglerspur::Bild { pa: &pa, ppp, skala: skala_r, bereich: spur_r, fl, clip_len, farbe }, spur, &self.regler);
            }
            if regler_art.is_none() {
                let sp_min_s = sp.schlag(spur_r.min.x) - 1e-6;
                let sp_max_s = sp.schlag(spur_r.max.x) + 1e-6;
                let stumm_fl = theme::t_aus().gamma_multiply(0.45);
                let stumm_kante = theme::t_3().gamma_multiply(0.75);
                let gew_fl = schattieren(farbe, 0.35).gamma_multiply(0.75);
                let gew_kante = schattieren(farbe, 0.65);
                let norm_fl = farbe.gamma_multiply(0.55);
                let norm_kante = farbe;
                let mut mesh = Mesh::default();
                let balken_rect = |mesh: &mut Mesh, r: Rect, c: Color32| {
                    if r.width() <= 0.0 || r.height() <= 0.0 {
                        return;
                    }
                    let idx = mesh.vertices.len() as u32;
                    mesh.colored_vertex(r.left_top(), c);
                    mesh.colored_vertex(r.right_top(), c);
                    mesh.colored_vertex(r.right_bottom(), c);
                    mesh.colored_vertex(r.left_bottom(), c);
                    mesh.add_triangle(idx, idx + 1, idx + 2);
                    mesh.add_triangle(idx, idx + 2, idx + 3);
                };
                for (i, n) in noten.iter().enumerate() {
                    if n.start > sp_max_s || n.start + n.laenge.max(min_w_s) < sp_min_s {
                        continue;
                    }
                    let x = sp.x(n);
                    let w = ((n.laenge * self.achse.px_pro_schlag) as f32 - 2.0).max(3.0);
                    if x + w < spur_r.min.x || x > spur_r.max.x {
                        continue;
                    }
                    let gewaehlt = ist_gewaehlt(i);
                    let br = malen::px_rect(Rect::from_min_max(pos2(x, sp.y(n.anschlag)), pos2(x + w, sp.rect.max.y)), ppp);
                    let (fl, kante) = if n.stumm {
                        (stumm_fl, stumm_kante)
                    } else if gewaehlt {
                        (gew_fl, gew_kante)
                    } else {
                        (norm_fl, norm_kante)
                    };
                    if mesh.vertices.len() >= 60_000 {
                        sp_pa.add(Shape::mesh(std::mem::take(&mut mesh)));
                    }
                    balken_rect(&mut mesh, br, fl);
                    balken_rect(&mut mesh, Rect::from_min_size(br.min, vec2(br.width(), 2.0)), kante);
                }
                if !mesh.vertices.is_empty() {
                    sp_pa.add(Shape::mesh(mesh));
                }
            }
            if let Some(Ziehen::Linie { start, x0: lx0, .. }) = &self.ziehen
                && let Some(m) = ui.ctx().pointer_latest_pos()
            {
                let von = pos2(*lx0, sp.y(b::anschlag(start.1)));
                let bis = pos2(m.x, sp.y(sp.anschlag(m.y)));
                sp_pa.line_segment([von, bis], Stroke::new(2.0, theme::amber()));
            }
        }

        // Playhead
        let px_ph = x0 + self.achse.x(d.status.position);
        if px_ph >= x0 && px_ph <= rect.max.x {
            malen::vstrich(&pa.with_clip_rect(Rect::from_min_max(pos2(x0, rect.min.y), rect.max)), px_ph, rect.min.y, rect.max.y, theme::t_hi());
        }
        if self.folgen && d.status.spielt && (px_ph > gitter_r.max.x - 10.0 || px_ph < x0) && self.ziehen.is_none() {
            self.achse.links = (d.status.position - 0.05 * gitter_r.width() as f64 / self.achse.px_pro_schlag).max(0.0);
        }

        // ---------- Bedienung im Gitter ----------
        let note_bei = |m: Pos2| treffer.iter().rev().find(|t| t.1.contains(m)).copied();
        let ueber = maus.and_then(note_bei);
        let resp = ui.interact(gitter_r, Id::unique("roll-gitter"), Sense::click_and_drag());
        let mods = ui.input(|i| i.modifiers);
        self.regler.gitter_klick(&resp, &mods);
        let schlag_bei = |x: f32| achse.schlag(x - x0) - clip_pos;
        let rechter_rand = |m: Pos2, nr: Rect| m.x >= nr.max.x - (nr.width() / 3.0).min(6.0);
        let linker_rand = |m: Pos2, nr: Rect| m.x <= nr.min.x + (nr.width() / 3.0).min(6.0);
        let schritt = self.raster.fang(taktart);
        let rast = |s: f64| match schritt {
            Some(q) => (s / q).round() * q,
            None => s,
        };
        let rast_ab = |s: f64| match schritt {
            Some(q) => ((s / q) + 1e-9).floor() * q,
            None => s,
        };
        if let (Some(m), Some((hi, nr))) = (maus, ueber)
            && self.ziehen.is_none()
        {
            let cursor = match self.werkzeug {
                RollWerkzeug::Anschlag => CursorIcon::ResizeVertical,
                RollWerkzeug::Schere => CursorIcon::Crosshair,
                RollWerkzeug::Stumm | RollWerkzeug::Kleben => CursorIcon::PointingHand,
                _ if rechter_rand(m, nr) || linker_rand(m, nr) => CursorIcon::ResizeHorizontal,
                _ => CursorIcon::Grab,
            };
            ui.ctx().set_cursor_icon(cursor);
            // Schere (OSY-133): Schnittlinie live auf den betroffenen Noten anzeigen
            if self.werkzeug == RollWerkzeug::Schere {
                let s = schlag_bei(m.x);
                let frei = crate::raster::fein_trim(&mods) || crate::raster::einrasten_aus(&mods);
                let schnitt = if frei { s } else { rast(s) };
                let sx = x0 + achse.x(clip_pos + schnitt);
                let ziele: Vec<usize> = if ist_gewaehlt(hi) { self.auswahl.clone() } else { vec![hi] };
                for zi in ziele {
                    if let Some(n) = noten.get(zi)
                        && schnitt >= n.start + b::MIN_NOTE_FEIN
                        && schnitt <= n.start + n.laenge - b::MIN_NOTE_FEIN
                    {
                        let zr = malen::px_rect(note_rect(n), ppp);
                        malen::vstrich(&gp, sx, zr.min.y, zr.max.y, theme::amber());
                    }
                }
            }
        }

        let ton_einrasten = |ton: i32| -> u8 {
            let t = ton.clamp(0, 127) as u8;
            match skala_fang {
                Some(sk) if !crate::raster::einrasten_aus(&mods) => sk.einrasten(t),
                _ => t,
            }
        };
        let Some(clip) = d.projekt.spuren.get_mut(si).and_then(|s| s.clips.get_mut(ci)) else { return };
        let ClipInhalt::Midi(midi) = &mut clip.inhalt else { return };
        let neue_note = |midi: &mut osynth_modell::MidiClip, s: f64, ton: i32, laenge: f64, anschlag: u8| -> usize {
            midi.noten.push(Note { tonhoehe: ton_einrasten(ton), start: s.max(0.0), laenge, anschlag, kanal: 0, stumm: false });
            midi.noten.len() - 1
        };

        // ---------- Bedienung im Regler-Bereich (OSY-24) ----------
        if let Some(fl) = self.regler_flaeche {
            let clip_id = self.clip.clone().unwrap_or_default();
            self.regler.bedienen(ui, spur_r, &fl, &clip_id, midi, self.werkzeug == RollWerkzeug::Stift, schritt, &mut self.auswahl);
        }

        // ---------- Bedienung in der Anschlag-Spur (OSY-13) ----------
        if let Some(sp) = self.anschlag_spur.filter(|_| self.regler_flaeche.is_none()) {
            let sresp = ui.interact(spur_r, Id::unique("roll-anschlag-spur"), Sense::click_and_drag());
            sresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Anschlag-Spur"));
            let stift = self.werkzeug == RollWerkzeug::Stift;
            if let Some(m) = sresp.hover_pos()
                && self.ziehen.is_none()
            {
                if stift {
                    ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
                } else if sp.treffer(&midi.noten, &self.auswahl, m).is_some() {
                    ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                }
            }
            let druck = ui.input(|i| i.pointer.press_origin());
            if (sresp.drag_started_by(PointerButton::Primary) || sresp.clicked())
                && self.ziehen.is_none()
                && let Some(m) = druck.or(sresp.interact_pointer_pos())
            {
                let hit = sp.treffer(&midi.noten, &self.auswahl, m);
                if stift {
                    // Linie: am Balken beginnt sie genau an dessen Note
                    let s0 = hit.map(|i| midi.noten[i].start).unwrap_or_else(|| sp.schlag(m.x));
                    let x0 = hit.map(|i| sp.x(&midi.noten[i])).unwrap_or(m.x);
                    self.ziehen = Some(Ziehen::Linie { start: (s0, sp.anschlag(m.y) as f64), x0, vorher: midi.noten.iter().map(|n| n.anschlag).collect() });
                } else if let Some(i) = hit {
                    if !self.auswahl.contains(&i) {
                        if !mods.shift {
                            self.auswahl.clear();
                        }
                        self.auswahl.push(i);
                    }
                    self.ziehen = Some(Ziehen::Balken { urspruenge: self.auswahl.iter().filter_map(|&j| midi.noten.get(j).map(|n| (j, n.anschlag))).collect(), gegriffen: i });
                } else if !mods.shift {
                    self.auswahl.clear();
                }
            }
            if (sresp.dragged() || sresp.clicked() || sresp.drag_stopped())
                && let Some(m) = sresp.interact_pointer_pos().or(ui.ctx().pointer_latest_pos())
            {
                match &self.ziehen {
                    Some(Ziehen::Balken { urspruenge, gegriffen }) => {
                        anschlagspur::balken_ziehen(&mut midi.noten, urspruenge, *gegriffen, sp.anschlag(m.y));
                        if let Some(n) = midi.noten.get(*gegriffen) {
                            self.letzter_anschlag = n.anschlag;
                        }
                        let a = self.letzter_anschlag;
                        egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), Id::unique("roll-anschlag-tipp"), egui::PopupAnchor::Pointer).show(|ui| {
                            ui.label(format!("Anschlag {a}"));
                        });
                    }
                    Some(Ziehen::Linie { start, x0, vorher }) => {
                        for (n, a) in midi.noten.iter_mut().zip(vorher) {
                            n.anschlag = *a;
                        }
                        // am Balken endet die Linie genau an dessen Note
                        let s1 = if (m.x - x0).abs() < anschlagspur::TREFFER_PX {
                            start.0
                        } else {
                            sp.treffer(&midi.noten, &[], m).map(|i| midi.noten[i].start).unwrap_or_else(|| sp.schlag(m.x))
                        };
                        anschlagspur::linie(&mut midi.noten, &[], *start, (s1, sp.anschlag(m.y) as f64));
                    }
                    _ => {}
                }
            }
            if (sresp.drag_stopped() || sresp.clicked()) && matches!(self.ziehen, Some(Ziehen::Balken { .. } | Ziehen::Linie { .. })) {
                self.ziehen = None;
            }
        }

        let druckpunkt = ui.input(|i| i.pointer.press_origin());
        if resp.drag_started_by(PointerButton::Primary)
            && let Some(m) = druckpunkt.or(resp.interact_pointer_pos())
        {
            let s = schlag_bei(m.x);
            let ton = ton_bei(m.y);
            match (note_bei(m), self.werkzeug) {
                (Some((i, _)), RollWerkzeug::Stumm) => {
                    if let Some(n) = midi.noten.get_mut(i) {
                        let ziel = !n.stumm;
                        n.stumm = ziel;
                        self.ziehen = Some(Ziehen::Stumm { ziel, beruehrt: vec![i] });
                    }
                }
                (Some(_), RollWerkzeug::Schere | RollWerkzeug::Kleben) => {}
                (Some((i, nr)), w) => {
                    if !self.auswahl.contains(&i) {
                        if !mods.shift {
                            self.auswahl.clear();
                        }
                        self.auswahl.push(i);
                    }
                    if w == RollWerkzeug::Anschlag {
                        self.ziehen = Some(Ziehen::Anschlag { start_y: m.y, urspruenge: self.auswahl.iter().filter_map(|&j| midi.noten.get(j).map(|n| (j, n.anschlag))).collect() });
                    } else if rechter_rand(m, nr) {
                        self.ziehen = Some(Ziehen::Laenge { start_schlag: s, urspruenge: self.auswahl.iter().filter_map(|&j| midi.noten.get(j).map(|n| (j, *n))).collect(), gegriffen: i });
                    } else if linker_rand(m, nr) {
                        self.ziehen = Some(Ziehen::Anfang { start_schlag: s, urspruenge: self.auswahl.iter().filter_map(|&j| midi.noten.get(j).map(|n| (j, *n))).collect(), gegriffen: i });
                    } else {
                        if mods.alt {
                            self.auswahl = b::noten_kopieren(&mut midi.noten, &self.auswahl);
                        }
                        let gegriffen = if mods.alt { *self.auswahl.first().unwrap_or(&i) } else { i };
                        let n = midi.noten[i];
                        self.letzte_laenge = n.laenge;
                        self.letzter_anschlag = n.anschlag;
                        self.ziehen = Some(Ziehen::Verschieben {
                            start_schlag: s,
                            start_ton: ton,
                            urspruenge: self.auswahl.iter().filter_map(|&j| midi.noten.get(j).map(|n| (j, *n))).collect(),
                            gegriffen,
                        });
                        self.vorhoeren(d.aktionen, &spur_id, Some(n.tonhoehe), n.anschlag);
                    }
                }
                (None, RollWerkzeug::Stift) => {
                    let a = rast_ab(s);
                    let l = schritt.unwrap_or(0.25);
                    let i = neue_note(midi, a, ton, l, self.letzter_anschlag);
                    self.auswahl = vec![i];
                    self.ziehen = Some(Ziehen::Neu { index: i, anfang: a });
                    self.vorhoeren(d.aktionen, &spur_id, Some(midi.noten[i].tonhoehe), self.letzter_anschlag);
                }
                (None, _) => {
                    let (vorher, vorher_maske) = if mods.shift && !self.auswahl.is_empty() {
                        let mut maske = vec![false; midi.noten.len()];
                        for &idx in &self.auswahl {
                            if let Some(b) = maske.get_mut(idx) {
                                *b = true;
                            }
                        }
                        (self.auswahl.clone(), maske)
                    } else {
                        (Vec::new(), Vec::new())
                    };
                    self.ziehen = Some(Ziehen::Gummiband { start: m, vorher, vorher_maske });
                }
            }
        }
        if resp.dragged()
            && let Some(m) = resp.interact_pointer_pos()
        {
            let s = schlag_bei(m.x);
            let mut ziehen = self.ziehen.take();
            match &mut ziehen {
                Some(Ziehen::Verschieben { start_schlag, start_ton, urspruenge, gegriffen }) => {
                    let dt = ton_bei(m.y) - *start_ton;
                    let g = urspruenge.iter().find(|u| u.0 == *gegriffen).map(|u| u.1).unwrap_or(urspruenge[0].1);
                    let ziel = if crate::raster::einrasten_aus(&mods) { g.start + s - *start_schlag } else { rast(g.start + s - *start_schlag) };
                    let ds = ziel - g.start;
                    for (j, n) in urspruenge.iter() {
                        if let Some(x) = midi.noten.get_mut(*j) {
                            x.start = (n.start + ds).max(0.0);
                            x.tonhoehe = ton_einrasten(n.tonhoehe as i32 + dt);
                        }
                    }
                    let neu_ton = ton_einrasten(g.tonhoehe as i32 + dt);
                    if self.klingt.as_ref().map(|k| k.1) != Some(neu_ton) {
                        self.vorhoeren(d.aktionen, &spur_id, Some(neu_ton), g.anschlag);
                    }
                }
                Some(Ziehen::Laenge { start_schlag, urspruenge, gegriffen }) => {
                    let fein = crate::raster::fein_trim(&mods);
                    let frei = fein || crate::raster::einrasten_aus(&mods);
                    let g = urspruenge.iter().find(|u| u.0 == *gegriffen).map(|u| u.1).unwrap_or(urspruenge[0].1);
                    let ende = if frei { g.start + g.laenge + s - *start_schlag } else { rast(g.start + g.laenge + s - *start_schlag) };
                    let dl = ende - (g.start + g.laenge);
                    let untergrenze = if fein { b::MIN_NOTE_FEIN } else { b::MIN_NOTE };
                    let schritt_min = if fein {
                        b::MIN_NOTE_FEIN
                    } else if !self.raster.an || frei {
                        b::MIN_NOTE
                    } else {
                        schritt.unwrap_or(b::MIN_NOTE)
                    };
                    for (j, n) in urspruenge.iter() {
                        if let Some(x) = midi.noten.get_mut(*j) {
                            x.laenge = (n.laenge + dl).max(schritt_min.min(n.laenge).max(untergrenze));
                        }
                    }
                    self.letzte_laenge = (g.laenge + dl).max(untergrenze);
                }
                Some(Ziehen::Anfang { start_schlag, urspruenge, gegriffen }) => {
                    let fein = crate::raster::fein_trim(&mods);
                    let frei = fein || crate::raster::einrasten_aus(&mods);
                    let g = urspruenge.iter().find(|u| u.0 == *gegriffen).map(|u| u.1).unwrap_or(urspruenge[0].1);
                    let ziel = if frei { g.start + s - *start_schlag } else { rast(g.start + s - *start_schlag) };
                    if fein {
                        b::noten_anfang_ziehen_fein(&mut midi.noten, urspruenge, ziel - g.start);
                    } else {
                        let min_l = if !self.raster.an || frei { b::MIN_NOTE } else { schritt.unwrap_or(b::MIN_NOTE) };
                        b::noten_anfang_ziehen(&mut midi.noten, urspruenge, ziel - g.start, min_l);
                    }
                    if let Some(x) = midi.noten.get(*gegriffen) {
                        self.letzte_laenge = x.laenge;
                    }
                }
                Some(Ziehen::Anschlag { start_y, urspruenge }) => {
                    let d_ = ((*start_y - m.y) / 2.0) as f64;
                    for (j, a) in urspruenge.iter() {
                        if let Some(x) = midi.noten.get_mut(*j) {
                            x.anschlag = b::anschlag(*a as f64 + d_);
                            self.letzter_anschlag = x.anschlag;
                        }
                    }
                    egui::Tooltip::always_open(ui.ctx().clone(), ui.layer_id(), Id::unique("roll-anschlag-tipp"), egui::PopupAnchor::Pointer).show(|ui| {
                        ui.label(format!("Anschlag {}", self.letzter_anschlag));
                    });
                }
                Some(Ziehen::Stumm { ziel, beruehrt }) => {
                    if let Some((j, _)) = note_bei(m)
                        && !beruehrt.contains(&j)
                    {
                        if let Some(x) = midi.noten.get_mut(j) {
                            x.stumm = *ziel;
                        }
                        beruehrt.push(j);
                    }
                }
                Some(Ziehen::Neu { index, anfang }) => {
                    let e = rast(s);
                    let l = (e - *anfang).max(schritt.unwrap_or(b::MIN_NOTE));
                    if let Some(x) = midi.noten.get_mut(*index) {
                        x.laenge = l;
                    }
                    self.letzte_laenge = l;
                }
                Some(Ziehen::Gummiband { start, vorher, vorher_maske }) => {
                    let g = Rect::from_two_pos(*start, m);
                    gp.rect_filled(g, 0.0, theme::deckend(theme::WEISS, 0.06));
                    gp.rect_stroke(g, 0.0, theme::strich(ppp, theme::deckend(theme::WEISS, 0.35)), StrokeKind::Inside);
                    self.auswahl.clear();
                    self.auswahl.extend_from_slice(vorher);
                    let g_min_ton = ton_bei(g.max.y).max(0) - 1;
                    let g_max_ton = ton_bei(g.min.y).min(127) + 1;
                    let g_min_s = schlag_bei(g.min.x) - 1e-6;
                    let g_max_s = schlag_bei(g.max.x) + 1e-6;
                    for (i, n) in midi.noten.iter().enumerate() {
                        let ton = n.tonhoehe as i32;
                        if ton < g_min_ton || ton > g_max_ton || n.start > g_max_s || n.start + n.laenge.max(min_w_s) < g_min_s {
                            continue;
                        }
                        if note_rect(n).intersects(g) && !vorher_maske.get(i).copied().unwrap_or(false) {
                            self.auswahl.push(i);
                        }
                    }
                }
                _ => {}
            }
            self.ziehen = ziehen;
            if m.x > gitter_r.max.x - 16.0 {
                self.achse.links += 6.0 / self.achse.px_pro_schlag;
            } else if m.x < gitter_r.min.x + 16.0 {
                self.achse.links = (self.achse.links - 6.0 / self.achse.px_pro_schlag).max(0.0);
            }
        }
        if resp.drag_stopped() {
            if matches!(self.ziehen, Some(Ziehen::Verschieben { .. } | Ziehen::Neu { .. })) {
                self.vorhoeren(d.aktionen, &spur_id, None, 0);
            }
            self.ziehen = None;
        }
        if resp.clicked()
            && let Some(m) = resp.interact_pointer_pos()
        {
            let s = schlag_bei(m.x);
            match (ueber, self.werkzeug) {
                (Some((i, _)), RollWerkzeug::Schere) => {
                    let frei = crate::raster::fein_trim(&mods) || crate::raster::einrasten_aus(&mods);
                    let schnitt = if frei { s } else { rast(s) };
                    let ziele: Vec<usize> = if self.auswahl.contains(&i) { self.auswahl.clone() } else { vec![i] };
                    let neu = b::noten_teilen(&mut midi.noten, &ziele, schnitt);
                    if !neu.is_empty() {
                        self.auswahl = neu;
                    }
                }
                (Some((i, _)), RollWerkzeug::Stumm) => {
                    if let Some(n) = midi.noten.get_mut(i) {
                        n.stumm = !n.stumm;
                    }
                }
                (Some((i, _)), RollWerkzeug::Kleben) => {
                    if self.auswahl.contains(&i) && self.auswahl.len() >= 2 {
                        self.auswahl = b::noten_kleben(&mut midi.noten, &self.auswahl);
                    } else if let Some(orig) = midi.noten.get(i).copied() {
                        let naechste = midi
                            .noten
                            .iter()
                            .enumerate()
                            .filter(|&(j, n)| j != i && n.tonhoehe == orig.tonhoehe && n.start >= orig.start)
                            .min_by(|(_, a), (_, b)| a.start.total_cmp(&b.start))
                            .map(|(j, _)| j);
                        if let Some(j) = naechste {
                            self.auswahl = b::noten_kleben(&mut midi.noten, &[i, j]);
                        } else {
                            self.auswahl = vec![i];
                        }
                    }
                }
                (Some((i, _)), _) => {
                    if mods.shift {
                        if let Some(k) = self.auswahl.iter().position(|&x| x == i) {
                            self.auswahl.remove(k);
                        } else {
                            self.auswahl.push(i);
                        }
                    } else {
                        self.auswahl = vec![i];
                    }
                    let n = midi.noten[i];
                    self.letzter_anschlag = n.anschlag;
                    self.letzte_laenge = n.laenge;
                    self.vorhoeren(d.aktionen, &spur_id, Some(n.tonhoehe), n.anschlag);
                }
                (None, RollWerkzeug::Stift) => {
                    let i = neue_note(midi, rast_ab(s), ton_bei(m.y), self.letzte_laenge.max(schritt.unwrap_or(b::MIN_NOTE)), self.letzter_anschlag);
                    self.auswahl = vec![i];
                    self.vorhoeren(d.aktionen, &spur_id, Some(midi.noten[i].tonhoehe), self.letzter_anschlag);
                }
                (None, _) => {
                    if !mods.shift {
                        self.auswahl.clear();
                    }
                }
            }
        } else if !resp.is_pointer_button_down_on() && self.ziehen.is_none() && self.klingt.is_some() && !kresp.is_pointer_button_down_on() {
            self.vorhoeren(d.aktionen, &spur_id, None, 0);
        }
        if resp.double_clicked()
            && let Some(m) = resp.interact_pointer_pos()
        {
            match ueber {
                Some((i, _)) if self.werkzeug == RollWerkzeug::Zeiger => {
                    // Doppelklick auf eine Note löscht sie (Ableton); Logic: Radiergummi
                    b::noten_loeschen(&mut midi.noten, &[i]);
                    self.auswahl.clear();
                }
                None if self.werkzeug == RollWerkzeug::Zeiger => {
                    let i = neue_note(midi, rast_ab(schlag_bei(m.x)), ton_bei(m.y), self.letzte_laenge.max(schritt.unwrap_or(b::MIN_NOTE)), self.letzter_anschlag);
                    self.auswahl = vec![i];
                }
                _ => {}
            }
        }
        // Kontextmenü
        if resp.secondary_clicked()
            && let Some((i, _)) = ueber
            && !self.auswahl.contains(&i)
        {
            self.auswahl = vec![i];
        }
        let mut taste = None;
        let mut skala_jetzt = false;
        let mut stumm_jetzt = false;
        let mut kleben_jetzt = false;
        egui::Popup::context_menu(&resp).frame(malen::menue_rahmen()).show(|ui| {
            ui.set_min_width(220.0);
            let hat_auswahl = !self.auswahl.is_empty();
            let alle_gewaehlt_stumm = hat_auswahl && self.auswahl.iter().filter_map(|&i| midi.noten.get(i)).all(|n| n.stumm);
            let kann_kleben = {
                let mut toene = [false; 128];
                let mut doppelt = false;
                for &i in &self.auswahl {
                    if let Some(n) = midi.noten.get(i) {
                        let t = (n.tonhoehe as usize).min(127);
                        if toene[t] {
                            doppelt = true;
                            break;
                        }
                        toene[t] = true;
                    }
                }
                doppelt
            };
            let stumm_name = if alle_gewaehlt_stumm { "Stummschaltung aufheben" } else { "Noten stummschalten" };
            if malen::menue_eintrag(ui, stumm_name, &crate::tasten::text(Taste::ClipStumm), hat_auswahl).clicked() {
                stumm_jetzt = true;
                ui.close();
            }
            if malen::menue_eintrag(ui, "Am Playhead teilen", &crate::tasten::text(Taste::TeilenAmPlayhead), true).clicked() {
                taste = Some(Taste::TeilenAmPlayhead);
                ui.close();
            }
            if malen::menue_eintrag(ui, "Noten kleben", &crate::tasten::text(Taste::ClipKleben), kann_kleben).clicked() {
                kleben_jetzt = true;
                ui.close();
            }
            malen::menue_trenner(ui);
            for (name, t_) in [("Quantisieren", Taste::Quantisieren), ("Duplizieren", Taste::Duplizieren), ("Alles auswählen", Taste::AllesAuswaehlen), ("Löschen", Taste::Loeschen)] {
                if malen::menue_eintrag(ui, name, &crate::tasten::text(t_), true).clicked() {
                    taste = Some(t_);
                    ui.close();
                }
            }
            if let Some(sk) = aktive_skala {
                malen::menue_trenner(ui);
                if malen::menue_eintrag(ui, &format!("In Skala einpassen ({})", sk.text()), "", true).clicked() {
                    skala_jetzt = true;
                    ui.close();
                }
            }
        });
        // Clip wächst mit, wenn Noten hinten herausragen (Logic)
        let ende = midi.noten.iter().map(|n| n.start + n.laenge).fold(0.0, f64::max);
        if ende > clip.laenge && self.ziehen.is_none() && clip.schleife.is_none() {
            clip.laenge = (ende / takt).ceil() * takt;
        }
        self.auswahl.retain(|&i| i < midi.noten.len());
        if stumm_jetzt {
            self.noten_stumm_umschalten(d.projekt);
        }
        if kleben_jetzt {
            self.noten_kleben(d.projekt);
        }
        if skala_jetzt {
            self.skala_anwenden(d.projekt);
        }
        if let Some(t_) = taste {
            self.taste(t_, d.projekt, d.status.position);
        }
        let _ = tempo;

        // Bildlaufleisten (OSY-3, af-09) zuletzt: Sie liegen über Noten, Anschlag-Spur und
        // Playhead und bekommen, solange sie sichtbar sind, den Klick in ihrem Streifen.
        // Waagrecht bis zwei Takte hinter dem Clip, senkrecht über alle 128 Töne (von oben)
        let inhalt_w = (0.0, (clip_pos + clip_len + 2.0 * takt).max(self.achse.links + 1.0));
        let sicht_w = (self.achse.links, gitter_r.width() as f64 / self.achse.px_pro_schlag);
        if let Some(neu) = bildlauf::bildlaufleiste(ui, lauf_w, Id::unique("roll-lauf-w"), Richtung::Waagrecht, inhalt_w, sicht_w) {
            self.achse.links = neu.max(0.0);
        }
        let zeilen = (gitter_r.height() / self.zeile_h) as f64;
        if let Some(neu) = bildlauf::bildlaufleiste(ui, lauf_s, Id::unique("roll-lauf-s"), Richtung::Senkrecht, (0.0, 128.0), (128.0 - self.oben as f64, zeilen)) {
            self.oben = (128.0 - neu as f32).clamp((gitter_r.height() / self.zeile_h).min(128.0), 128.0);
        }
    }

    /// Vorhören: alte Note aus, neue an (None = nur aus).
    fn vorhoeren(&mut self, aktionen: &mut Vec<Aktion>, spur: &str, ton: Option<u8>, anschlag: u8) {
        if let Some((s, t)) = self.klingt.take() {
            aktionen.push(Aktion::Engine(Befehl::NoteVorhoeren { spur_id: s, tonhoehe: t, anschlag: 0, an: false }));
        }
        if let Some(t) = ton {
            aktionen.push(Aktion::Engine(Befehl::NoteVorhoeren { spur_id: spur.to_string(), tonhoehe: t, anschlag, an: true }));
            self.klingt = Some((spur.to_string(), t));
        }
    }
}

// ---------------------------------------------------------------------------------------
// Aufklappfeld „Quantisieren“ (OSY-14)
// ---------------------------------------------------------------------------------------

/// Innenrand des Aufklappfelds: rundum gleich, die Bedienelemente fluchten mit dem Titel.
const QUANT_FELD_RAND: f32 = theme::abstand::L;
/// Breite der Bedienelemente im Aufklappfeld (mindestens; die Rastergruppe gibt sie vor,
/// wenn ihre Beschriftungen mehr brauchen)
const QUANT_FELD_B: f32 = 320.0;
/// Abstand zwischen zwei Zeilen des Aufklappfelds
const QUANT_FELD_ABSTAND: f32 = theme::abstand::S;

/// Inhalt des Aufklappfelds: Raster, Stärke, Swing, Enden. Jede Änderung wirkt sofort auf
/// die Noten ([`Pianoroll::quant_sofort`]) und gilt auch für Q und den Knopf.
fn quant_feld(ui: &mut egui::Ui, q: &mut QuantWerte, editor: Raster) {
    // Raster: „Editor“ folgt dem Raster der Pianoroll. Die Gruppe gibt die Breite des Felds
    // vor, alle Zeilen darunter sind genauso breit (gemeinsame Kanten links und rechts)
    let mut segs = vec![Segment::text("Editor").an(q.raster.is_none()).tipp(format!("Raster des Editors ({})", editor.name()))];
    segs.extend(QUANT_RASTER.iter().map(|r| Segment::text(r.name()).an(q.raster == Some(*r)).min_b(0.0)));
    let p = ui.painter().clone();
    let mut breiten: Vec<f32> = segs.iter().map(|s| malen::grp_breite(&p, GrpArt::Klein, std::slice::from_ref(s)).ceil()).collect();
    let natur: f32 = breiten.iter().sum();
    let b = QUANT_FELD_B.max(natur);
    // Rest gleichmäßig auf die Segmente verteilen (ganze Punkte), den Rundungsrest ans erste
    let je = ((b - natur) / segs.len() as f32).floor();
    breiten.iter_mut().for_each(|x| *x += je);
    breiten[0] += b - natur - je * segs.len() as f32;
    for (s, x) in segs.iter_mut().zip(&breiten) {
        s.min_b = Some(*x);
    }
    ui.set_width(b);
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    // Titel: Versalien bündig mit der linken Kante der Bedienelemente
    let (tr, _) = ui.allocate_exact_size(vec2(b, theme::H_XS), Sense::hover());
    malen::abschnittstitel(ui.painter(), pos2(tr.min.x, tr.center().y), Align2::LEFT_CENTER, "Quantisieren");
    ui.add_space(QUANT_FELD_ABSTAND);
    let (r, _) = ui.allocate_exact_size(vec2(b, theme::GRP_SM_H), Sense::hover());
    let (rs, _) = malen::grp(ui, Id::unique("quant-raster"), pos2(r.min.x, r.center().y), GrpArt::Klein, &segs);
    for (i, resp) in rs.iter().enumerate() {
        if resp.clicked() {
            q.raster = if i == 0 { None } else { Some(QUANT_RASTER[i - 1]) };
        }
    }
    ui.add_space(QUANT_FELD_ABSTAND);
    let triole = matches!(q.raster.unwrap_or(editor), Raster::AchtelTriole | Raster::SechzehntelTriole);
    wertleiste(ui, Id::unique("quant-staerke"), b, "Stärke", &mut q.staerke, 0.0, 1.0, 1.0, true);
    ui.add_space(QUANT_FELD_ABSTAND);
    wertleiste(ui, Id::unique("quant-swing"), b, "Swing", &mut q.swing, 0.5, 0.75, 0.5, !triole);
    ui.add_space(QUANT_FELD_ABSTAND);
    let seg = Segment::text("Notenenden").an(q.enden).tipp("Auch die Notenenden auf das Raster setzen").min_b(b);
    let (r, _) = ui.allocate_exact_size(vec2(b, theme::GRP_SM_H), Sense::hover());
    let (rs, _) = malen::grp(ui, Id::unique("quant-enden"), pos2(r.min.x, r.center().y), GrpArt::Klein, &[seg]);
    if rs[0].clicked() {
        q.enden = !q.enden;
    }
}

/// Flache Werteleiste (F-Stil): Fläche CTL, Anteil in CTL_HI, links der Name, rechts der
/// Wert in Prozent. Ziehen oder Klicken setzt den Wert, Doppelklick den Standard.
#[allow(clippy::too_many_arguments)]
fn wertleiste(ui: &mut egui::Ui, id: Id, breite: f32, name: &str, wert: &mut f64, min: f64, max: f64, standard: f64, aktiv: bool) -> egui::Response {
    let (r, _) = ui.allocate_exact_size(vec2(breite, theme::GRP_SM_H), Sense::hover());
    let ppp = ui.ctx().pixels_per_point();
    let r = malen::px_rect(r, ppp);
    let resp = ui.interact(r, id, if aktiv { Sense::click_and_drag() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, aktiv, name));
    if aktiv {
        if resp.double_clicked() {
            *wert = standard;
        } else if (resp.dragged() || resp.clicked())
            && let Some(m) = resp.interact_pointer_pos()
        {
            let a = ((m.x - r.min.x) / r.width()).clamp(0.0, 1.0) as f64;
            *wert = ((min + a * (max - min)) * 100.0).round() / 100.0;
        }
    }
    let pa = ui.painter();
    let rad = theme::ecke_m();
    let z = theme::Zustand::von(&resp).aus(!aktiv);
    let bg = theme::knopf_farben(theme::Knopf::Normal, z).0.unwrap_or(theme::ctl());
    pa.rect_filled(r, rad, bg);
    let anteil = ((*wert - min) / (max - min)).clamp(0.0, 1.0) as f32;
    if anteil > 0.0 {
        let fr = malen::px_rect(Rect::from_min_size(r.min, vec2(r.width() * anteil, r.height())), ppp);
        let fuell = if !aktiv { theme::ctl() } else if z.hover || resp.dragged() { theme::ctl_hi_hover() } else { theme::ctl_hi() };
        pa.rect_filled(fr, CornerRadius { nw: rad.nw, sw: rad.sw, ne: if anteil >= 1.0 { rad.ne } else { 0 }, se: if anteil >= 1.0 { rad.se } else { 0 } }, fuell);
    }
    let (f1, f2) = if aktiv { (theme::t_2(), theme::t_hi()) } else { (theme::t_aus(), theme::t_aus()) };
    pa.text(pos2(r.min.x + theme::abstand::M, r.center().y), Align2::LEFT_CENTER, name, theme::schrift_medium(theme::FS_TEXT), f1);
    let w = if aktiv { format!("{} %", (*wert * 100.0).round()) } else { "–".into() };
    pa.text(pos2(r.max.x - theme::abstand::M, r.center().y), Align2::RIGHT_CENTER, w, theme::schrift_medium(theme::FS_TEXT), f2);
    resp
}

// ---------------------------------------------------------------------------------------
// Aufklappfeld „Notenskala“ (Entscheidung E vom 1.12.2026)
// ---------------------------------------------------------------------------------------

/// Aufklappfeld für die Skalenwahl im MIDI-Editor: Ebene (Projekt, Spur oder Clip),
/// Grundton (12 Töne) und Tonleiterart (`TonleiterArt::ALLE`).
fn skala_feld(ui: &mut egui::Ui, p: &mut Projekt, si: usize, ci: usize, ziel: &mut SkalaZiel) {
    let b = 276.0f32;
    ui.set_width(b);
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

    // Titel
    let (tr, _) = ui.allocate_exact_size(vec2(b, theme::H_XS), Sense::hover());
    malen::abschnittstitel(ui.painter(), pos2(tr.min.x, tr.center().y), Align2::LEFT_CENTER, "Notenskala");
    ui.add_space(QUANT_FELD_ABSTAND);

    // Ebene wählen: Projekt / Spur / Clip
    let spur_hat = p.spuren.get(si).and_then(|s| s.skala).is_some();
    let clip_hat = p
        .spuren
        .get(si)
        .and_then(|s| s.clips.get(ci))
        .and_then(|c| match &c.inhalt {
            ClipInhalt::Midi(m) => m.skala,
            _ => None,
        })
        .is_some();
    let seg_b = (b / 3.0).floor();
    let z_segs = [
        Segment::text("Projekt").an(*ziel == SkalaZiel::Projekt).min_b(seg_b).tipp("Projekt-Tonart für alle Spuren und Clips"),
        Segment { text: Some("Spur".into()), klein: spur_hat.then(|| "•".into()), an: *ziel == SkalaZiel::Spur, min_b: Some(seg_b), tipp: Some("Eigene Skala für diese Spur".into()), ..Default::default() },
        Segment { text: Some("Clip".into()), klein: clip_hat.then(|| "•".into()), an: *ziel == SkalaZiel::Clip, min_b: Some(b - 2.0 * seg_b), tipp: Some("Eigene Skala nur für diesen Clip".into()), ..Default::default() },
    ];
    let (r, _) = ui.allocate_exact_size(vec2(b, theme::GRP_SM_H), Sense::hover());
    let (rs, _) = malen::grp(ui, Id::unique("roll-skala-ziel"), pos2(r.min.x, r.center().y), GrpArt::Klein, &z_segs);
    for (i, z) in [SkalaZiel::Projekt, SkalaZiel::Spur, SkalaZiel::Clip].into_iter().enumerate() {
        if rs[i].clicked() {
            *ziel = z;
        }
    }
    ui.add_space(QUANT_FELD_ABSTAND);

    // Aktuelle Skala auf der gewählten Ebene (und geerbte Basis als Vorschlag für Grundton/Art)
    let projekt_sk = p.projekt_skala();
    let spur_sk = p.spuren.get(si).and_then(|s| s.skala);
    let clip_sk = p.spuren.get(si).and_then(|s| s.clips.get(ci)).and_then(|c| match &c.inhalt {
        ClipInhalt::Midi(m) => m.skala,
        _ => None,
    });
    let eigene: Option<Notenskala> = match *ziel {
        SkalaZiel::Projekt => projekt_sk,
        SkalaZiel::Spur => spur_sk,
        SkalaZiel::Clip => clip_sk,
    };
    let basis = eigene.or(clip_sk).or(spur_sk).or(projekt_sk).unwrap_or_else(|| Notenskala::neu(0, TonleiterArt::Dur));

    let setzen = |p: &mut Projekt, neu: Option<Notenskala>| match *ziel {
        SkalaZiel::Projekt => p.tonart = neu.map(|s| s.text()),
        SkalaZiel::Spur => {
            if let Some(s) = p.spuren.get_mut(si) {
                s.skala = neu;
            }
        }
        SkalaZiel::Clip => {
            if let Some(c) = p.spuren.get_mut(si).and_then(|s| s.clips.get_mut(ci))
                && let ClipInhalt::Midi(m) = &mut c.inhalt
            {
                m.skala = neu;
            }
        }
    };

    // Grundton: 2 × 6 Raster (wie im Tonart-Menü der Kopfzeile)
    let namen = if basis.art.moll_namen() { &GRUNDTOENE_MOLL } else { &GRUNDTOENE_DUR };
    let zelle_b = (b / 6.0).floor();
    for reihe in 0..2 {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for spalte in 0..6 {
                let g = (reihe * 6 + spalte) as u8;
                let name = namen[g as usize];
                let (rr, rs) = ui.allocate_exact_size(vec2(zelle_b, theme::H_M), Sense::click());
                rs.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Grundton {name}")));
                let an = eigene.is_some_and(|s| s.grundton == g);
                let (bg, fg) = theme::knopf_farben(theme::Knopf::Still, theme::Zustand::von(&rs).an(an));
                if let Some(bg) = bg {
                    ui.painter().rect_filled(rr, theme::ecke_m(), bg);
                }
                ui.painter().text(rr.center(), Align2::CENTER_CENTER, name, theme::schrift_medium(theme::FS_TEXT), fg);
                if rs.clicked() {
                    setzen(p, Some(Notenskala::neu(g, basis.art)));
                }
            }
        });
    }
    ui.add_space(QUANT_FELD_ABSTAND);
    malen::menue_trenner(ui);

    // Tonleiterarten
    for art in TonleiterArt::ALLE {
        let an = eigene.is_some_and(|s| s.art == art);
        if malen::menue_eintrag(ui, art.name(), if an { malen::HAKEN } else { "" }, true).clicked() {
            setzen(p, Some(Notenskala::neu(basis.grundton, art)));
        }
    }

    // Zurücksetzen / Vererbung wiederherstellen
    malen::menue_trenner(ui);
    let (reset_text, reset_aktiv) = match *ziel {
        SkalaZiel::Projekt => ("Keine Projekt-Tonart", projekt_sk.is_some()),
        SkalaZiel::Spur => ("Wie Projekt", spur_sk.is_some()),
        SkalaZiel::Clip => (if spur_sk.is_some() { "Wie Spur" } else { "Wie Projekt" }, clip_sk.is_some()),
    };
    if malen::menue_eintrag(ui, reset_text, "", reset_aktiv).clicked() {
        setzen(p, None);
    }
}
