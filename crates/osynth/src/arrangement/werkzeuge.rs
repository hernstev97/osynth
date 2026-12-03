//! Werkzeuge im Arrangement wie in Logic (OSY-54, Stevens Entscheidungen 30–32 vom 30.11.).
//!
//! * **Zwei Werkzeugmenüs** in der Werkzeugleiste: links das Linksklick-Werkzeug, daneben das
//!   **Strg+Klick-Werkzeug** (Logic: Cmd-Klick, Standard Marquee). Jedes zeigt sein Symbol mit ⌄
//!   und öffnet eine flache Liste mit Symbol, Name und Kürzelbuchstabe. Beide Werkzeuge stehen in
//!   den Programmeinstellungen und überdauern den Neustart (af-60, `Einstellungen::werkzeuge_merken`,
//!   abgeglichen in `App::einstellungen_abgleichen`).
//! * **T** öffnet dieselbe Liste an der Maus (Logic), ein Buchstabe wählt das Linksklick-Werkzeug.
//! * **Rechte Maustaste** als drittes Werkzeug laut Einstellung (`Einstellungen::rechte_maustaste`,
//!   Standard Kontextmenü). Ist ein Werkzeug belegt, öffnet Strg+Rechtsklick weiter das Kontextmenü.
//! * Automation-Auswahl und Automation-Kurve (OSY-21) wirken in den Unterspuren der Automation
//!   (`crate::automation::kurvenpunkte`), auf Clips wie der Zeiger. Flex (OSY-55, `flex.rs`)
//!   bedient Audioclips über `flex::arrangement_bedienen`.
//!
//! Was die Werkzeuge tun, steht bei [`Werkzeug::tipp`]. Bediendetails, die Version F nicht
//! zeigt, sind die Logic-Lösung und hier an einer Stelle änderbar: Zuordnung der Tasten in
//! [`werkzeug_fuer`], Buchstaben in [`Werkzeug::buchstabe`], Gesten in `Arrangement::geste_*`.
//! Der Marquee-Bereich steht in `marquee.rs`.
use super::{Arrangement, SPUR_H_MIN};
use crate::aktion::Aktion;
use crate::bearbeiten as b;
use crate::malen::{self, GrpArt, Icon, Segment};
use crate::theme;
use crate::zustand::Auswahl;
use eframe::egui::{self, Align2, CursorIcon, Id, Key, Modifiers, Painter, Pos2, Rect, Sense, StrokeKind, Ui, pos2, vec2};
use osynth_engine::Befehl;
use osynth_modell::{AudioClip, Clip, ClipInhalt, MidiClip, Note, Projekt, neue_id};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Werkzeug {
    #[default]
    Zeiger,
    Stift,
    Schere,
    Kleben,
    Solo,
    Stumm,
    Zoom,
    Blende,
    AutomationAuswahl,
    AutomationKurve,
    Marquee,
    Flex,
    /// Slip-Editing (OSY-149): Clip-Inhalt bei festen Clip-Grenzen verschieben
    Slip,
}

/// Reihenfolge im Menü (wie Logic, ohne Radiergummi und Text).
pub const MENUE: [Werkzeug; 13] = [
    Werkzeug::Zeiger,
    Werkzeug::Stift,
    Werkzeug::Schere,
    Werkzeug::Kleben,
    Werkzeug::Solo,
    Werkzeug::Stumm,
    Werkzeug::Zoom,
    Werkzeug::Blende,
    Werkzeug::AutomationAuswahl,
    Werkzeug::AutomationKurve,
    Werkzeug::Marquee,
    Werkzeug::Flex,
    Werkzeug::Slip,
];

/// Standard des Strg+Klick-Werkzeugs (Logic: Marquee).
pub const STRG_STANDARD: Werkzeug = Werkzeug::Marquee;

/// Zifferntasten 1 bis 9 für die ersten neun Werkzeuge im offenen Menü (OSY-92).
pub const ZIFFERN: [Key; 9] = [
    Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9,
];

/// Welches Werkzeug das per T / Umschalt+T geöffnete Menü an der Maus setzt (OSY-92).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenueZiel {
    Links,
    Strg,
}

impl Werkzeug {
    pub fn name(self) -> &'static str {
        match self {
            Werkzeug::Zeiger => "Zeiger",
            Werkzeug::Stift => "Stift",
            Werkzeug::Schere => "Schere",
            Werkzeug::Kleben => "Kleben",
            Werkzeug::Solo => "Solo",
            Werkzeug::Stumm => "Stumm",
            Werkzeug::Zoom => "Zoom",
            Werkzeug::Blende => "Blende",
            Werkzeug::AutomationAuswahl => "Automation-Auswahl",
            Werkzeug::AutomationKurve => "Automation-Kurve",
            Werkzeug::Marquee => "Marquee",
            Werkzeug::Flex => "Flex",
            Werkzeug::Slip => "Slip",
        }
    }

    /// Kürzelbuchstabe im Menü und im T-Menü (Logics Buchstaben).
    pub fn buchstabe(self) -> Key {
        match self {
            Werkzeug::Zeiger => Key::T,
            Werkzeug::Stift => Key::P,
            Werkzeug::Schere => Key::I,
            Werkzeug::Kleben => Key::G,
            Werkzeug::Solo => Key::S,
            Werkzeug::Stumm => Key::M,
            Werkzeug::Zoom => Key::Z,
            Werkzeug::Blende => Key::A,
            Werkzeug::AutomationAuswahl => Key::U,
            Werkzeug::AutomationKurve => Key::W,
            Werkzeug::Marquee => Key::R,
            Werkzeug::Flex => Key::F,
            Werkzeug::Slip => Key::V,
        }
    }

    /// Direkte Ziffer (1–9) im offenen Werkzeugmenü, falls unter den ersten neun (OSY-92).
    pub fn ziffer(self) -> Option<u8> {
        MENUE.iter().take(ZIFFERN.len()).position(|&w| w == self).map(|i| (i + 1) as u8)
    }

    pub fn icon(self) -> Icon {
        match self {
            Werkzeug::Zeiger => Icon::Pointer,
            Werkzeug::Stift => Icon::Pencil,
            Werkzeug::Schere => Icon::Scissors,
            Werkzeug::Kleben => Icon::Kleben,
            Werkzeug::Solo => Icon::Solo,
            Werkzeug::Stumm => Icon::Stumm,
            Werkzeug::Zoom => Icon::Lupe,
            Werkzeug::Blende => Icon::Blende,
            Werkzeug::AutomationAuswahl => Icon::AutomationAuswahl,
            Werkzeug::AutomationKurve => Icon::AutomationKurve,
            Werkzeug::Marquee => Icon::Marquee,
            Werkzeug::Flex => Icon::Flex,
            Werkzeug::Slip => Icon::Slip,
        }
    }

    /// Noch nicht wählbar: Hinweis im Menü (Stevens Entscheidung 32; Flex baut OSY-55).
    pub fn gesperrt(self) -> Option<&'static str> {
        match self {
            // Automation-Auswahl und Automation-Kurve sind seit OSY-21 frei.
            // OSY-55 (Branch feat/osy-55-flex) baut `crate::flex`; beim Zusammenführen hier
            // freigeben und unten in `geste_druecken` `crate::flex::arrangement_bedienen(…)` aufrufen.
            _ => None,
        }
    }

    /// Werkzeug, das wirklich wirkt (gesperrte wirken wie der Zeiger).
    pub fn wirksam(self) -> Werkzeug {
        if self.gesperrt().is_some() { Werkzeug::Zeiger } else { self }
    }

    pub fn tipp(self) -> &'static str {
        match self {
            Werkzeug::Zeiger => "auswählen, verschieben, Länge ändern (Alt fein); Alt kopiert, Alt+Umschalt ohne Raster, Strg+Alt schiebt Clip-Inhalt (Slip)",
            Werkzeug::Stift => "neuen MIDI-Clip zeichnen",
            Werkzeug::Schere => "Clip teilen, Alt+Klick teilt in gleiche Stücke",
            Werkzeug::Kleben => "Klick auf gewählte Clips fügt sie je Spur zusammen",
            Werkzeug::Solo => "gedrückt halten spielt nur diesen Clip ab der Klickstelle",
            Werkzeug::Stumm => "Clip stumm schalten, Ziehen über mehrere Clips",
            Werkzeug::Zoom => "Rechteck ziehen zoomt hinein, Klick zoomt zurück",
            Werkzeug::Blende => "an Anfang oder Ende ziehen setzt die Blende, über die Grenze zweier Clips überblenden, in der Blende senkrecht ziehen biegt sie (Doppelklick: gerade), Alt+Klick entfernt",
            Werkzeug::AutomationAuswahl => "in den Unterspuren der Automation (Taste A): Punkte eines Zeitbereichs wählen und verschieben",
            Werkzeug::AutomationKurve => "in den Unterspuren der Automation (Taste A): eine Strecke ziehen biegt sie, Doppelklick macht sie gerade",
            Werkzeug::Marquee => "Zeitbereich über Spuren wählen, Klick setzt den Playhead",
            Werkzeug::Flex => "Flex Time: Marker an Transienten ziehen",
            Werkzeug::Slip => "Slip-Editing: Audio- oder MIDI-Inhalt im Clip bei festen Grenzen verschieben (Alt ohne Raster)",
        }
    }

    /// Die alten Werkzeuge laufen über das Ziehen/Klicken in `arrangement.rs`, die neuen über
    /// die Gesten hier.
    pub(super) fn ueber_geste(self) -> bool {
        // die Automation-Werkzeuge wirken in den Unterspuren, auf Clips wie der Zeiger
        !matches!(self, Werkzeug::Zeiger | Werkzeug::Stift | Werkzeug::Schere | Werkzeug::Kleben | Werkzeug::Slip | Werkzeug::AutomationAuswahl | Werkzeug::AutomationKurve)
    }
}

/// Welches Werkzeug ein Druck auslöst (Logic): links = Linksklick-Werkzeug, Strg+links =
/// Strg+Klick-Werkzeug, rechts = Werkzeug der rechten Maustaste aus den Einstellungen. `None` =
/// kein Werkzeug (rechts ohne Belegung oder Strg+rechts: Kontextmenü).
pub fn werkzeug_fuer(links: Werkzeug, strg: Werkzeug, rechts: Option<Werkzeug>, sekundaer: bool, mods: &Modifiers) -> Option<Werkzeug> {
    let strg_gedrueckt = mods.ctrl || mods.command;
    if sekundaer {
        if strg_gedrueckt { None } else { rechts.map(Werkzeug::wirksam) }
    } else if strg_gedrueckt {
        Some(strg.wirksam())
    } else {
        Some(links.wirksam())
    }
}

// -------------------------------------------------------------------------------------
// Menüs
// -------------------------------------------------------------------------------------

/// Breite der Werkzeugliste
const LISTE_B: f32 = 300.0;
const ZEILE_H: f32 = theme::H_M;

/// Flache Liste aller Werkzeuge (Symbol, Name, Ziffer 1–9 und Buchstabe; gesperrte grau mit Hinweis).
/// Ein Klick, eine Ziffer (1–9, OSY-92) oder der Buchstabe wählt. Liefert das gewählte Werkzeug.
pub fn liste(ui: &mut Ui, aktuell: Werkzeug) -> Option<Werkzeug> {
    let mut neu = None;
    ui.spacing_mut().item_spacing.y = 0.0;
    ui.set_width(LISTE_B);
    for w in MENUE {
        let gesperrt = w.gesperrt();
        let (rect, resp) = ui.allocate_exact_size(vec2(LISTE_B, ZEILE_H), if gesperrt.is_none() { Sense::click() } else { Sense::hover() });
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, gesperrt.is_none(), w == aktuell, w.name()));
        let p = ui.painter();
        let an = w == aktuell;
        let z = theme::Zustand::von(&resp).an(an).aus(gesperrt.is_some());
        let (bg, farbe) = theme::knopf_farben(theme::Knopf::Still, z);
        if let Some(bg) = bg {
            p.rect_filled(rect, theme::ecke_m(), bg);
        }
        let farbe = if gesperrt.is_some() { theme::t_aus() } else if an || z.hover || z.gedrueckt { theme::t_hi() } else { farbe };
        malen::icon(p, w.icon(), pos2(rect.min.x + 16.0, rect.center().y), theme::ICON_M, farbe);
        p.text(pos2(rect.min.x + 34.0, rect.center().y), Align2::LEFT_CENTER, w.name(), theme::schrift(theme::FS_BASIS), farbe);
        match gesperrt {
            Some(h) => {
                p.text(pos2(rect.max.x - theme::abstand::M, rect.center().y), Align2::RIGHT_CENTER, h, theme::schrift(theme::FS_NEBEN), theme::t_aus());
            }
            None => {
                let kuerzel = match w.ziffer() {
                    Some(z) => format!("{z} · {}", w.buchstabe().name()),
                    None => w.buchstabe().name().to_string(),
                };
                p.text(pos2(rect.max.x - theme::abstand::M, rect.center().y), Align2::RIGHT_CENTER, kuerzel, theme::schrift_medium(theme::FS_TEXT), theme::t_3());
            }
        }
        if resp.clicked() {
            neu = Some(w);
        }
        if let Some(h) = gesperrt {
            resp.on_hover_text(h);
        }
    }
    // Ziffern 1–9 direkt (OSY-92), dann Buchstaben wie in Logic
    if neu.is_none() {
        neu = ui.input_mut(|i| {
            ZIFFERN
                .into_iter()
                .enumerate()
                .find(|(_, key)| i.consume_key(Modifiers::NONE, *key) || i.consume_key(Modifiers::SHIFT, *key))
                .and_then(|(idx, _)| MENUE.get(idx).copied())
                .filter(|w| w.gesperrt().is_none())
                .or_else(|| MENUE.into_iter().filter(|w| w.gesperrt().is_none()).find(|w| i.consume_key(Modifiers::NONE, w.buchstabe())))
        });
    }
    neu
}

/// Werkzeugknopf `[Symbol ⌄]` mit Menü. `rolle` ist der feste Name („Linksklick-Werkzeug“).
/// Liefert das Rechteck und ob das Menü offen ist.
pub fn knopf(ui: &mut Ui, id: &str, links: Pos2, w: &mut Werkzeug, rolle: &str, kuerzel: &str) -> (Rect, bool) {
    let seg = Segment { icon: Some(w.icon()), chevron: true, tipp: Some(rolle.to_string()), ..Default::default() };
    let (rs, rect) = malen::grp(ui, Id::unique(id), links, GrpArt::Klein, &[seg]);
    let tipp = if kuerzel.is_empty() {
        format!("{}: {}", w.name(), w.tipp())
    } else {
        format!("{} ({kuerzel}): {}", w.name(), w.tipp())
    };
    let resp = rs[0].clone().on_hover_text(tipp);
    let mut offen = false;
    // ein Klick auf einen gesperrten Eintrag lässt das Menü offen
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(4.0).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
        offen = true;
        ui.set_width(LISTE_B);
        malen::menue_titel(ui, rolle);
        if let Some(neu) = liste(ui, *w) {
            *w = neu;
            ui.close();
        }
    });
    (rect, offen)
}

impl Arrangement {
    /// Ist eines der Werkzeugmenüs offen? Dann gehen Tasten an das Menü, nicht an die Kürzel.
    pub fn werkzeugmenue_offen(&self) -> bool {
        self.wz.menue_offen || self.wz.t_menue.is_some()
    }

    /// Für Tests: Welches T-Menü an der Maus ist offen (`Links` bei T, `Strg` bei Umschalt+T)?
    pub fn t_menue_ziel(&self) -> Option<MenueZiel> {
        self.wz.t_menue.map(|(_, z)| z)
    }

    /// T-Menü (Logic, OSY-92): Liste an der Maus, wählt bei T das Linksklick-Werkzeug und bei
    /// Umschalt+T das Strg+Klick-Werkzeug. Esc oder ein Klick daneben schließt.
    pub(super) fn t_menue_zeigen(&mut self, ctx: &egui::Context) {
        let Some((pos, ziel)) = self.wz.t_menue else { return };
        let mut zu = ctx.input(|i| i.key_pressed(Key::Escape));
        let (titel, aktuell) = match ziel {
            MenueZiel::Links => (LINKS_NAME, self.werkzeug),
            MenueZiel::Strg => (STRG_NAME, self.werkzeug_strg),
        };
        let inner = egui::Area::new(Id::unique("arr-t-menue")).order(egui::Order::Foreground).fixed_pos(pos).constrain(true).show(ctx, |ui| {
            malen::menue_rahmen().show(ui, |ui| {
                ui.set_width(LISTE_B);
                malen::menue_titel(ui, titel);
                liste(ui, aktuell)
            })
        });
        if let Some(w) = inner.inner.inner {
            match ziel {
                MenueZiel::Links => self.werkzeug = w,
                MenueZiel::Strg => self.werkzeug_strg = w,
            }
            zu = true;
        }
        let rect = inner.response.rect;
        let daneben = ctx.input(|i| i.pointer.any_pressed() && i.pointer.interact_pos().is_some_and(|m| !rect.contains(m)));
        if zu || daneben {
            self.wz.t_menue = None;
        }
    }

    /// Werkzeugleiste: die beiden Werkzeugmenüs ab `x`; liefert das rechte Ende.
    pub(super) fn werkzeug_knoepfe(&mut self, ui: &mut Ui, x: f32, cy: f32) -> f32 {
        let k_links = crate::tasten::text(crate::tasten::Taste::Werkzeugmenue);
        let k_strg = crate::tasten::text(crate::tasten::Taste::StrgWerkzeugmenue);
        let (r1, o1) = knopf(ui, "arr-werkzeug-links", pos2(x, cy), &mut self.werkzeug, LINKS_NAME, &k_links);
        let (r2, o2) = knopf(ui, "arr-werkzeug-strg", pos2(r1.max.x + 6.0, cy), &mut self.werkzeug_strg, STRG_NAME, &k_strg);
        self.wz.menue_offen = o1 || o2;
        r2.max.x
    }
}

// -------------------------------------------------------------------------------------
// Gesten der neuen Werkzeuge (Marquee, Zoom, Stumm, Solo, Blende)
// -------------------------------------------------------------------------------------

/// Zustand der Werkzeuge zwischen den Bildern.
#[derive(Default)]
pub struct Zustand {
    /// Marquee-Bereich (bleibt stehen, bis Esc, ein Klick daneben oder ein neuer Bereich)
    pub marquee: Option<super::marquee::Marquee>,
    /// T- / Umschalt+T-Menü offen an dieser Stelle (OSY-92)
    pub t_menue: Option<(Pos2, MenueZiel)>,
    pub menue_offen: bool,
    /// Werkzeug der laufenden Geste und ob mit der rechten Maustaste
    pub(super) druck: Option<(Werkzeug, bool)>,
    pub(super) geste: Option<Geste>,
    /// Zoom-Werkzeug: Ansichten vor jedem Hineinzoomen (Klick kehrt zurück)
    pub(super) zoom_stapel: Vec<super::Ansicht>,
    /// letzte Mausposition über den Spuren (T-Menü)
    pub(super) maus: Option<Pos2>,
}

#[derive(Clone, Debug)]
pub(super) enum Geste {
    /// `erweitern`: Spuren des bestehenden Bereichs (Umschalt), die erhalten bleiben
    Marquee { anker: f64, anker_spur: usize, erweitern: Option<(usize, usize)>, start: Pos2, bewegt: bool },
    Zoom { start: Pos2 },
    Stumm { an: bool },
    Solo { letzte: f64 },
    /// `material`: je Clip in `ursprung`, wie viel Ton er außerhalb seiner Grenzen hat (af-58).
    /// `biegen`: der Druck sitzt im Inneren einer Blende (OSY-88); `modus` entscheidet sich mit
    /// den ersten Punkten der Bewegung ab `start`.
    Blende { spur: usize, anker: f64, ursprung: Vec<Clip>, material: Vec<(f64, f64)>, biegen: Option<BiegeZiel>, start: Pos2, modus: BlendeModus },
}

/// Die Blende, in der ein Druck mit dem Blende-Werkzeug sitzt: Clip (Index in der Spur),
/// Einblende (`anfang`) oder Ausblende, und ihre Biegung beim Start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct BiegeZiel {
    clip: usize,
    anfang: bool,
    ausgang: f64,
}

/// Was eine Geste mit dem Blende-Werkzeug tut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BlendeModus {
    /// im Inneren einer Blende gedrückt, noch nicht weit genug bewegt
    Offen,
    /// waagrecht: Blende bzw. Überblendung in der Länge ziehen
    Laenge,
    /// senkrecht im Inneren einer Blende: biegen
    Biegen,
}

impl Arrangement {
    pub(super) fn schlag_bei(&self, m: Pos2) -> f64 {
        self.achse.schlag(m.x - self.spuren_rect.min.x).max(0.0)
    }

    pub(super) fn spur_bei(&self, m: Pos2, anzahl: usize) -> Option<usize> {
        self.zeilen.bei(m.y - self.spuren_rect.min.y + self.scroll_y).filter(|&i| i < anzahl)
    }

    /// Spur unter der Maus, oberhalb/unterhalb auf die erste/letzte begrenzt.
    fn spur_begrenzt(&self, m: Pos2, anzahl: usize) -> usize {
        let ry = m.y - self.spuren_rect.min.y + self.scroll_y;
        if ry < 0.0 {
            return 0;
        }
        self.zeilen.bei(ry).unwrap_or(anzahl.saturating_sub(1)).min(anzahl.saturating_sub(1))
    }

    fn rasten(&self, s: f64, mods: &Modifiers, p: &Projekt) -> f64 {
        if crate::raster::einrasten_aus(mods) { s } else { self.raster.einrasten(s, &p.zeitkarte()) }
    }

    /// Druck mit einem Gesten-Werkzeug über den Spuren beginnen. `clip` = Clip unter der Maus.
    /// `dauer` = Länge des Samples eines Audioclips in Sekunden, soweit bekannt (Blende: af-58).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn geste_druecken(&mut self, w: Werkzeug, m: Pos2, mods: &Modifiers, clip: Option<&(String, Rect, usize)>, p: &mut Projekt, auswahl: &mut Auswahl, aktionen: &mut Vec<Aktion>, dauer: &mut dyn FnMut(&AudioClip) -> Option<f64>) {
        self.wz.geste = self.geste_anfang(w, m, mods, clip, p, auswahl, aktionen, dauer);
    }

    #[allow(clippy::too_many_arguments)]
    fn geste_anfang(&mut self, w: Werkzeug, m: Pos2, mods: &Modifiers, clip: Option<&(String, Rect, usize)>, p: &mut Projekt, auswahl: &mut Auswahl, aktionen: &mut Vec<Aktion>, dauer: &mut dyn FnMut(&AudioClip) -> Option<f64>) -> Option<Geste> {
        let n = p.spuren.len();
        let s = self.schlag_bei(m);
        match w {
            Werkzeug::Marquee => {
                if n == 0 {
                    return None;
                }
                let si = self.spur_begrenzt(m, n);
                // Klick wählt die Spur (Logic)
                auswahl.spur = Some(p.spuren[si].id.clone());
                // Umschalt erweitert den bestehenden Bereich: Anker ist dessen entferntes Ende,
                // die Spuren kommen dazu
                let (anker, erweitern) = match (&self.wz.marquee, mods.shift) {
                    (Some(mq), true) => {
                        let anker = if (s - mq.a).abs() > (s - mq.e).abs() { mq.a } else { mq.e };
                        (anker, mq.spur_spanne(p))
                    }
                    _ => (self.rasten(s, mods, p), None),
                };
                Some(Geste::Marquee { anker, anker_spur: si, erweitern, start: m, bewegt: false })
            }
            Werkzeug::Zoom => Some(Geste::Zoom { start: m }),
            Werkzeug::Stumm => {
                let (id, _, _) = clip.cloned()?;
                let an = !b::clip(p, &id).is_some_and(|c| c.stumm);
                if let Some(c) = b::clip_mut(p, &id) {
                    c.stumm = an;
                }
                Some(Geste::Stumm { an })
            }
            Werkzeug::Solo => {
                let (id, _, _) = clip.cloned()?;
                aktionen.push(Aktion::ClipSolo { clip: Some(id), schlag: s });
                Some(Geste::Solo { letzte: s })
            }
            Werkzeug::Blende => {
                let si = self.spur_bei(m, n)?;
                if mods.alt && !mods.shift {
                    // Alt+Klick entfernt die Blende (bzw. Überblendung) auf der Seite des Clips
                    if let Some((id, cr, _)) = clip {
                        let links = m.x < cr.center().x;
                        blende_entfernen(p, id, links);
                    }
                    return None;
                }
                let ursprung = p.spuren[si].clips.clone();
                // af-58: Material außerhalb der Clipgrenzen einmal je Geste bestimmen
                let karte = p.zeitkarte();
                let material = ursprung
                    .iter()
                    .map(|c| match &c.inhalt {
                        ClipInhalt::Audio(a) => material(c, a, dauer(a), &karte),
                        _ => (0.0, 0.0),
                    })
                    .collect();
                // OSY-88: Sitzt der Druck im Inneren einer Blende, kann er sie biegen
                let biegen = clip.and_then(|(id, cr, _)| {
                    let ci = ursprung.iter().position(|c| &c.id == id)?;
                    let anfang = crate::clipgriffe::blende_bei(m, *cr, &ursprung[ci], self.achse.px_pro_schlag)?;
                    Some(BiegeZiel { clip: ci, anfang, ausgang: biegung(&ursprung[ci], anfang) })
                });
                let modus = if biegen.is_some() { BlendeModus::Offen } else { BlendeModus::Laenge };
                Some(Geste::Blende { spur: si, anker: s, ursprung, material, biegen, start: m, modus })
            }
            // Flex (OSY-55): hier `crate::flex::arrangement_bedienen(…)` für Audioclips aufrufen
            Werkzeug::Flex => None,
            _ => None,
        }
    }

    /// Laufende Geste führen (jedes Bild, solange gedrückt) und beim Loslassen abschließen.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn geste_fuehren(&mut self, ui: &Ui, pa: &Painter, m: Pos2, mods: &Modifiers, los: bool, treffer: &[(String, Rect, usize)], p: &mut Projekt, auswahl: &mut Auswahl, aktionen: &mut Vec<Aktion>) {
        let Some(geste) = self.wz.geste.clone() else { return };
        let n = p.spuren.len();
        let s = self.schlag_bei(m);
        match geste {
            Geste::Marquee { anker, anker_spur, erweitern, start, bewegt } => {
                let bewegt = bewegt || m.distance(start) > 3.0;
                let setzen = |this: &mut Self, p: &Projekt| {
                    let e = this.rasten(s, mods, p);
                    let si = this.spur_begrenzt(m, n);
                    let (s0, s1) = match erweitern {
                        Some((a0, a1)) => (a0.min(si), a1.max(si)),
                        None => (anker_spur.min(si), anker_spur.max(si)),
                    };
                    let (a, e) = (anker.min(e), anker.max(e));
                    if e - a > 1e-9 {
                        this.wz.marquee = super::marquee::Marquee::neu(p, a, e, s0, s1);
                    }
                };
                if bewegt {
                    setzen(self, p);
                    self.wz.geste = Some(Geste::Marquee { anker, anker_spur, erweitern, start, bewegt });
                }
                if los && !bewegt {
                    if erweitern.is_some() {
                        // Umschalt+Klick: bis hierher erweitern
                        setzen(self, p);
                    } else {
                        // Klick setzt den Playhead/Startmarker (Logic)
                        self.wz.marquee = None;
                        aktionen.push(Aktion::Engine(Befehl::Springen(self.rasten(s, mods, p))));
                    }
                }
            }
            Geste::Zoom { start } => {
                let g = Rect::from_two_pos(start, m);
                if m.distance(start) > 6.0 {
                    let ppp = pa.pixels_per_point();
                    let gp = malen::px_rect(g, ppp);
                    pa.rect_filled(gp, 0.0, theme::deckend(theme::WEISS, 0.07));
                    pa.rect_stroke(gp, 0.0, theme::strich(ppp, theme::deckend(theme::WEISS, 0.63)), StrokeKind::Inside);
                }
                if los {
                    if m.distance(start) > 6.0 && n > 0 {
                        let a = self.schlag_bei(g.left_top());
                        let e = self.schlag_bei(g.right_bottom());
                        let s0 = self.spur_begrenzt(g.left_top(), n);
                        let s1 = self.spur_begrenzt(g.right_bottom(), n);
                        self.wz.zoom_stapel.push(self.ansicht());
                        self.zoom_auf(p, a, e, s0, s1);
                    } else if let Some(v) = self.wz.zoom_stapel.pop() {
                        self.ansicht_setzen(v);
                    } else {
                        // nichts mehr zurück: ganzes Projekt
                        self.zoom_vorher = None;
                        self.zoom_auf_auswahl(p, &Auswahl::default());
                        self.zoom_vorher = None;
                    }
                }
            }
            Geste::Stumm { an } => {
                if let Some((id, _, _)) = treffer.iter().rev().find(|t| t.1.contains(m))
                    && let Some(c) = b::clip_mut(p, id)
                {
                    c.stumm = an;
                }
            }
            Geste::Solo { letzte } => {
                // waagrecht ziehen springt mit (Logic)
                if (s - letzte).abs() * self.achse.px_pro_schlag >= 4.0 && !los {
                    aktionen.push(Aktion::ClipSoloSpringen(s));
                    self.wz.geste = Some(Geste::Solo { letzte: s });
                }
                if los {
                    aktionen.push(Aktion::ClipSolo { clip: None, schlag: 0.0 });
                }
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            }
            Geste::Blende { spur, anker, ursprung, material, biegen, start, modus } => {
                // OSY-88: Im Inneren einer Blende entscheidet die Richtung der ersten Punkte:
                // senkrecht biegt, waagrecht ändert wie überall die Länge
                let d = m - start;
                let modus = match (modus, biegen) {
                    (BlendeModus::Offen, Some(_)) if d.length() >= BIEGE_SCHWELLE => {
                        if d.y.abs() > d.x.abs() { BlendeModus::Biegen } else { BlendeModus::Laenge }
                    }
                    (x, _) => x,
                };
                if let Some(sp) = p.spuren.get_mut(spur) {
                    match (modus, biegen) {
                        (BlendeModus::Laenge, _) => {
                            sp.clips = ursprung.clone();
                            if (s - anker).abs() * self.achse.px_pro_schlag >= 2.0 {
                                blende_ziehen(&mut sp.clips, anker.min(s), anker.max(s), &material);
                            }
                        }
                        (BlendeModus::Biegen, Some(z)) => {
                            sp.clips = ursprung.clone();
                            // nach oben bauchig, nach unten hohl
                            blende_biegen(&mut sp.clips, z.clip, z.anfang, z.ausgang - (d.y / BIEGE_WEG) as f64);
                            ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
                            if let Some(c) = sp.clips.get(z.clip)
                                && let Some((_, cr, _)) = treffer.iter().find(|t| t.0 == c.id)
                            {
                                crate::clipgriffe::biegung_zeigen(&pa.with_clip_rect(cr.intersect(pa.clip_rect())), *cr, c, self.achse.px_pro_schlag, z.anfang);
                            }
                        }
                        // Doppelklick in die Blende, ohne zu ziehen: gerade
                        (BlendeModus::Offen, Some(z)) if los && ui.input(|i| i.pointer.button_double_clicked(egui::PointerButton::Primary)) => {
                            blende_biegen(&mut sp.clips, z.clip, z.anfang, 0.0);
                        }
                        _ => {}
                    }
                }
                if !los {
                    self.wz.geste = Some(Geste::Blende { spur, anker, ursprung, material, biegen, start, modus });
                }
            }
        }
        if los {
            self.wz.geste = None;
        }
        let _ = auswahl;
    }

    /// Mauszeiger des Werkzeugs über den Spuren.
    pub(super) fn werkzeug_zeiger(&self, ctx: &egui::Context, w: Werkzeug, ueber_clip: bool) {
        let z = match w {
            Werkzeug::Marquee => Some(CursorIcon::Crosshair),
            Werkzeug::Zoom => Some(CursorIcon::ZoomIn),
            Werkzeug::Blende | Werkzeug::Slip if ueber_clip => Some(CursorIcon::ResizeHorizontal),
            Werkzeug::Stumm | Werkzeug::Solo | Werkzeug::Kleben if ueber_clip => Some(CursorIcon::PointingHand),
            _ => None,
        };
        if let Some(z) = z {
            ctx.set_cursor_icon(z);
        }
    }

    /// Ansicht auf den Bereich `a..e` (Schläge) und die Spuren `s0..=s1` setzen (Z, Zoom-Werkzeug).
    pub(super) fn zoom_auf(&mut self, p: &Projekt, a: f64, e: f64, s0: usize, s1: usize) {
        let (breite, h) = (self.spuren_rect.width(), self.spuren_rect.height());
        if p.spuren.is_empty() || breite < 20.0 || h < 20.0 {
            return;
        }
        let s1 = s1.min(p.spuren.len() - 1);
        let s0 = s0.min(s1);
        let dauer = (e - a).max(0.25);
        self.achse.px_pro_schlag = (breite as f64 / (dauer * (1.0 + 2.0 * super::Z_RAND))).clamp(crate::raster::ZOOM_MIN, crate::raster::ZOOM_MAX);
        self.achse.links = (a - dauer * super::Z_RAND).max(0.0);
        let basis = |s: &osynth_modell::Spur| s.hoehe.unwrap_or(theme::SPUR_H);
        let summe: f32 = p.spuren[s0..=s1].iter().map(basis).sum();
        self.v_zoom = (h / summe.max(1.0)).clamp(super::V_ZOOM_MIN, super::V_ZOOM_MAX);
        self.scroll_y = p.spuren[..s0].iter().map(|s| (basis(s) * self.v_zoom).max(SPUR_H_MIN)).sum();
        self.angepasst = true;
    }

    pub(super) fn ansicht_setzen(&mut self, v: super::Ansicht) {
        self.achse = v.achse;
        self.v_zoom = v.v_zoom;
        self.scroll_y = v.scroll_y;
        self.angepasst = true;
    }
}

// -------------------------------------------------------------------------------------
// Blende (Logic: Fade-Werkzeug)
// -------------------------------------------------------------------------------------

/// Abstand, unter dem zwei Clips als angrenzend gelten (Schläge)
const NAH: f64 = 1e-6;

// OSY-88 Blenden biegen. Version F und Stevens Antwort legen die Bedienung nicht fest (Logic:
// Ctrl+Umschalt+Ziehen in der Blende; Strg ist bei uns das zweite Werkzeug). Gebaut ist:
// senkrechtes Ziehen im Inneren einer Blende mit dem Blende-Werkzeug biegt, Doppelklick macht
// sie gerade. Alles Weitere an diesen Konstanten und in `Geste::Blende`.

/// Senkrechter Weg (Punkte) für eine ganze Biegung, von gerade bis ganz bauchig bzw. hohl.
pub const BIEGE_WEG: f32 = 60.0;
/// So weit (Punkte) muss die Maus im Inneren einer Blende laufen, bevor sich entscheidet, ob
/// sie biegt (senkrecht) oder die Länge ändert (waagrecht).
const BIEGE_SCHWELLE: f32 = 4.0;
/// Stufen der Biegung beim Ziehen zwischen gerade und ganz gebogen (100 = Schritte von 1 %)
pub const BIEGE_STUFEN: f64 = 100.0;
/// Beide Seiten einer Überblendung bekommen beim Biegen dieselbe Biegung (bei +0,5 mit gleicher
/// Leistung). `false`: jede Blende biegt für sich.
pub const UEBERBLENDUNG_GEMEINSAM_BIEGEN: bool = true;

/// Biegung der Einblende (`anfang`) oder Ausblende eines Clips.
fn biegung(c: &Clip, anfang: bool) -> f64 {
    match &c.inhalt {
        ClipInhalt::Audio(a) if anfang => a.einblenden_biegung,
        ClipInhalt::Audio(a) => a.ausblenden_biegung,
        _ => 0.0,
    }
}

/// Die Einblende (`anfang`) oder Ausblende von `clips[i]` biegen (−1 hohl … +1 bauchig, auf
/// 1 % gerundet). Gehört sie zu einer Überblendung, bekommt die andere Seite dieselbe Biegung.
pub fn blende_biegen(clips: &mut [Clip], i: usize, anfang: bool, wert: f64) {
    let wert = (osynth_modell::blende_biegung_begrenzen(wert) * BIEGE_STUFEN).round() / BIEGE_STUFEN;
    let partner = if UEBERBLENDUNG_GEMEINSAM_BIEGEN { ueber_partner(clips, i, anfang) } else { None };
    for (k, anfang) in [(Some(i), anfang), (partner, !anfang)] {
        if let Some(ClipInhalt::Audio(a)) = k.and_then(|k| clips.get_mut(k)).map(|c| &mut c.inhalt) {
            if anfang {
                a.einblenden_biegung = wert;
            } else {
                a.ausblenden_biegung = wert;
            }
        }
    }
}

/// af-58 (Stevens Antwort vom 1.12., wie Logics Vorgabe): Eine Überblendung liegt immer mittig
/// auf der Grenze der beiden Clips. `false` = so, wie gezogen (auch asymmetrisch, Stand bis 1.12.).
/// Die einzige Stelle, die das entscheidet.
pub const UEBERBLENDUNG_MITTIG: bool = true;

/// Kürzere Überblendungen (Schläge je Seite) entstehen nicht: Fehlt auf einer Seite das Material
/// ganz, bleibt an der Grenze alles, wie es war.
const UEBER_MIN: f64 = 1e-6;

/// Wie viel Ton ein Audioclip außerhalb seiner Grenzen hat, in Schlägen: (vor dem Anfang, hinter
/// dem Ende). Dieselbe Rechnung wie in der Engine (`osynth_engine`: `clips::ueberblendung`,
/// `tempoclips::plan`), die beim Abspielen genauso begrenzt. `dauer_s` = Länge des Samples; ist
/// sie unbekannt (Datei fehlt oder lädt noch), gilt hinten: kein Material.
pub fn material(c: &Clip, a: &AudioClip, dauer_s: Option<f64>, karte: &osynth_modell::Zeitkarte) -> (f64, f64) {
    // Loop: davor klingt der vorige, danach der nächste Durchgang
    if c.schleife.is_some() {
        return (c.position.max(0.0), f64::INFINITY);
    }
    let versatz = a.versatz_s.max(0.0);
    let vor = (c.position - karte.inhalt_schlag(a, c.position, -versatz)).min(c.position).max(0.0);
    let nach = if a.wiederholen {
        f64::INFINITY
    } else {
        match dauer_s {
            Some(d) if d.is_finite() && d > 0.0 => (karte.inhalt_schlag(a, c.position, a.flex_ziel(d) - versatz) - (c.position + c.laenge)).max(0.0),
            _ => 0.0,
        }
    };
    (if vor.is_finite() { vor } else { 0.0 }, if nach.is_nan() { 0.0 } else { nach })
}

/// Blende-Werkzeug über `lo..hi` (Schläge) auf den Clips einer Spur: Liegt die Grenze zweier
/// angrenzender Audioclips im Bereich, entsteht eine Überblendung; sonst am Anfang eines Clips
/// die Einblende bis `hi`, am Ende die Ausblende ab `lo`.
///
/// Überblendung (af-58): Die gezogene Strecke bestimmt nur die Länge, je die Hälfte liegt links
/// und rechts der Grenze. `material` = je Clip, wie viel Ton er vor seinem Anfang und hinter
/// seinem Ende hat ([`material`]); reicht es auf einer Seite nicht, wird die Überblendung so weit
/// gekürzt, dass sie mittig bleibt. Vorhandene Überblendungen in gespeicherten Projekten rührt
/// nichts an, sie bleiben bis zum nächsten Ziehen, wie sie sind.
pub fn blende_ziehen(clips: &mut [Clip], lo: f64, hi: f64, material: &[(f64, f64)]) {
    let audio = |c: &Clip| matches!(c.inhalt, ClipInhalt::Audio(_));
    // Überblendung: Grenze im Bereich
    let paar = (0..clips.len()).flat_map(|i| (0..clips.len()).map(move |j| (i, j))).find(|&(i, j)| {
        let (a, c) = (&clips[i], &clips[j]);
        i != j && audio(a) && audio(c) && !a.stumm && !c.stumm && ((a.position + a.laenge) - c.position).abs() < NAH && c.position > lo && c.position < hi
    });
    if let Some((i, j)) = paar {
        let grenze = clips[j].position;
        let (links, rechts) = if UEBERBLENDUNG_MITTIG {
            // der linke Clip klingt `halb` über sein Ende hinaus, der rechte setzt `halb` früher ein
            let nach_links = material.get(i).map_or(0.0, |m| m.1);
            let vor_rechts = material.get(j).map_or(0.0, |m| m.0);
            let halb = ueber_halb(&clips[i], &clips[j], (hi - lo) / 2.0, nach_links, vor_rechts);
            if halb < UEBER_MIN {
                return;
            }
            (halb, halb)
        } else {
            (grenze - lo, hi - grenze)
        };
        ueberblendung_setzen(clips, i, j, links, rechts);
        return;
    }
    // sonst: Clip, in dem der Bereich beginnt bzw. endet
    let mitte = (lo + hi) / 2.0;
    if let Some(c) = clips.iter_mut().find(|c| audio(c) && c.position <= mitte && c.position + c.laenge >= mitte) {
        let ende = c.position + c.laenge;
        if mitte - c.position <= ende - mitte {
            b::einblenden_setzen(c, hi.min(ende) - c.position);
        } else {
            b::ausblenden_setzen(c, ende - lo.max(c.position));
        }
    }
}

/// Überblendung zwischen zwei angrenzenden Audioclips eintragen: `links`/`rechts` Schläge vor
/// und hinter der Grenze (mittig: beide gleich).
fn ueberblendung_setzen(clips: &mut [Clip], i: usize, j: usize, links: f64, rechts: f64) {
    b::ausblenden_setzen(&mut clips[i], links);
    b::einblenden_setzen(&mut clips[j], rechts);
    if let ClipInhalt::Audio(a) = &mut clips[i].inhalt {
        a.ueber_ende = rechts;
    }
    if let ClipInhalt::Audio(c) = &mut clips[j].inhalt {
        c.ueber_anfang = links;
    }
}

/// Der Clip, mit dem `clips[i]` an seinem Anfang (`anfang`) bzw. Ende überblendet: der direkt
/// angrenzende, nicht stumme Audioclip, wenn beide Seiten die Überblendung tragen.
pub fn ueber_partner(clips: &[Clip], i: usize, anfang: bool) -> Option<usize> {
    let c = clips.get(i)?;
    let ClipInhalt::Audio(a) = &c.inhalt else { return None };
    if c.stumm || !(if anfang { a.ueber_anfang } else { a.ueber_ende } > 0.0) {
        return None;
    }
    let kante = if anfang { c.position } else { c.position + c.laenge };
    clips.iter().position(|d| {
        let ClipInhalt::Audio(x) = &d.inhalt else { return false };
        let (d_kante, d_ueber) = if anfang { (d.position + d.laenge, x.ueber_ende) } else { (d.position, x.ueber_anfang) };
        d.id != c.id && !d.stumm && (d_kante - kante).abs() < NAH && d_ueber > 0.0
    })
}

/// Blendengriff am Clip (Zeiger) an einer Überblendung (af-58): Beide Seiten folgen, die
/// Überblendung bleibt mittig. `links`/`rechts` = die beiden Clips beim Start des Ziehens,
/// `wunsch` = gewünschte Länge je Seite; 0 hebt die Überblendung auf.
pub fn ueberblendung_griff(p: &mut Projekt, links: &Clip, rechts: &Clip, wunsch: f64, nach_links: f64, vor_rechts: f64) {
    let (Some((si, i)), Some((sj, j))) = (b::clip_finden(p, &links.id), b::clip_finden(p, &rechts.id)) else { return };
    if si != sj || i == j {
        return;
    }
    let mut halb = ueber_halb(links, rechts, wunsch, nach_links, vor_rechts);
    if halb < UEBER_MIN {
        halb = 0.0;
    }
    ueberblendung_setzen(&mut p.spuren[si].clips, i, j, halb, halb);
}

/// Halbe Länge einer mittigen Überblendung (Schläge je Seite der Grenze): der Wunsch, begrenzt
/// durch das Material (`nach_links` hinter dem Ende des linken, `vor_rechts` vor dem Anfang des
/// rechten Clips) und durch den Platz in beiden Clips neben ihrer anderen Blende.
fn ueber_halb(links: &Clip, rechts: &Clip, wunsch: f64, nach_links: f64, vor_rechts: f64) -> f64 {
    let platz = |c: &Clip, andere: fn(&AudioClip) -> f64| match &c.inhalt {
        ClipInhalt::Audio(a) => (c.laenge - andere(a).max(0.0)).max(0.0),
        _ => 0.0,
    };
    let halb = wunsch.min(nach_links).min(vor_rechts).min(platz(links, |a| a.einblenden)).min(platz(rechts, |a| a.ausblenden));
    if halb.is_finite() { halb.max(0.0) } else { 0.0 }
}

/// Alt+Klick mit der Blende: Blende am Anfang (`links`) bzw. Ende entfernen, eine Überblendung
/// auf beiden Seiten.
pub fn blende_entfernen(p: &mut Projekt, id: &str, links: bool) {
    let Some((si, ci)) = b::clip_finden(p, id) else { return };
    let clips = &mut p.spuren[si].clips;
    let (pos, ende) = (clips[ci].position, clips[ci].position + clips[ci].laenge);
    for (k, c) in clips.iter_mut().enumerate() {
        let ClipInhalt::Audio(a) = &mut c.inhalt else { continue };
        let c_ende = c.position + c.laenge;
        // OSY-88: mit der Blende geht ihre Biegung, eine neue beginnt gerade
        if k == ci {
            if links {
                a.einblenden = 0.0;
                a.ueber_anfang = 0.0;
                a.einblenden_biegung = 0.0;
            } else {
                a.ausblenden = 0.0;
                a.ueber_ende = 0.0;
                a.ausblenden_biegung = 0.0;
            }
        } else if links && (c_ende - pos).abs() < NAH && a.ueber_ende > 0.0 {
            a.ausblenden = 0.0;
            a.ueber_ende = 0.0;
            a.ausblenden_biegung = 0.0;
        } else if !links && (c.position - ende).abs() < NAH && a.ueber_anfang > 0.0 {
            a.einblenden = 0.0;
            a.ueber_anfang = 0.0;
            a.einblenden_biegung = 0.0;
        }
    }
}

// -------------------------------------------------------------------------------------
// Schere: Alt+Klick teilt in gleiche Stücke (Logic)
// -------------------------------------------------------------------------------------

/// Clip in gleich lange Stücke teilen: Länge = Abstand vom Clipanfang zu `schlag`. Liefert die
/// IDs aller Stücke.
pub fn in_stuecke_teilen(p: &mut Projekt, id: &str, schlag: f64) -> Vec<String> {
    let Some(c) = b::clip(p, id) else { return Vec::new() };
    let (anfang, ende) = (c.position, c.position + c.laenge);
    let stueck = schlag - anfang;
    let mut ids = vec![id.to_string()];
    if stueck < b::MIN_CLIP || stueck >= c.laenge - b::MIN_CLIP / 2.0 {
        return ids;
    }
    let mut rest = id.to_string();
    let mut k = 1.0;
    // höchstens 256 Stücke, damit ein Fehlklick nicht tausende Clips anlegt
    while anfang + k * stueck < ende - b::MIN_CLIP / 2.0 && k <= 256.0 {
        match b::clip_teilen(p, &rest, anfang + k * stueck) {
            Some(r) => {
                ids.push(r.clone());
                rest = r;
            }
            None => break,
        }
        k += 1.0;
    }
    ids
}

// -------------------------------------------------------------------------------------
// Kleben (Logic: Glue)
// -------------------------------------------------------------------------------------

/// Ergebnis von [`kleben`].
#[derive(Debug, Default, PartialEq)]
pub struct Geklebt {
    /// IDs der neuen Clips (MIDI und Audio ohne Rendern)
    pub neu: Vec<String>,
    /// Audioclips je Spur, die erst offline in eine neue Datei gerendert werden müssen
    /// ([`audio_kleben_rendern`])
    pub rendern: Vec<Vec<String>>,
}

/// Stevens Antwort af-53 (1.12.): Stumme Clips der Gruppe gehen in den geklebten Clip ein, als
/// wären sie nicht stumm (MIDI und Muster: Noten und Regler; Audio: ihr Klang). Der geklebte Clip
/// ist nie stumm, auch wenn alle Clips der Gruppe stumm waren. `false` = stumme Clips tragen
/// nichts bei (Stand vor dem 1.12.).
pub const KLEBEN_MIT_STUMMEN: bool = true;

/// Trägt der Clip zum geklebten Ergebnis bei? ([`KLEBEN_MIT_STUMMEN`])
pub fn klebt_mit(c: &Clip) -> bool {
    KLEBEN_MIT_STUMMEN || !c.stumm
}

/// Gewählte Clips je Spur zu einem Clip zusammenfügen (mindestens zwei auf einer Spur).
/// MIDI: Noten aller Durchgänge an ihre Stelle im neuen Clip. Audio: Liegen die Clips lückenlos
/// hintereinander im selben Sample mit gleichen Einstellungen und ohne Blende dazwischen, wird
/// nur der erste verlängert; sonst kommen sie in `rendern`. Stumme Clips klingen im Ergebnis
/// mit, das Ergebnis ist nicht stumm (af-53, [`KLEBEN_MIT_STUMMEN`]).
pub fn kleben(p: &mut Projekt, ids: &[String]) -> Geklebt {
    let mut aus = Geklebt::default();
    for si in 0..p.spuren.len() {
        let mut gruppe: Vec<Clip> = p.spuren[si].clips.iter().filter(|c| ids.contains(&c.id)).cloned().collect();
        if gruppe.len() < 2 {
            continue;
        }
        gruppe.sort_by(|a, b| a.position.total_cmp(&b.position));
        let a = gruppe[0].position;
        let e = gruppe.iter().map(|c| c.position + c.laenge).fold(f64::MIN, f64::max);
        let erste = &gruppe[0];
        let neu = match &erste.inhalt {
            // OSY-26: Muster-Clips werden beim Kleben zu Noten (wie Logics Pattern-Regionen)
            ClipInhalt::Midi(_) | ClipInhalt::Muster(_) => {
                let mut noten = Vec::new();
                for c in gruppe.iter().filter(|c| klebt_mit(c)) {
                    if let Some(eigene) = p.clip_noten(c) {
                        noten.extend(midi_noten_im_song(c, &MidiClip { noten: eigene.into_owned(), ..Default::default() }).into_iter().map(|mut n| {
                            n.start += c.position - a;
                            n
                        }));
                    }
                }
                noten.sort_by(|x, y| x.start.total_cmp(&y.start).then(x.tonhoehe.cmp(&y.tonhoehe)));
                let erste_skala = match &erste.inhalt {
                    ClipInhalt::Midi(m) => m.skala,
                    _ => None,
                };
                Clip { id: neue_id("clip"), name: erste.name.clone(), position: a, laenge: e - a, farbe: erste.farbe, stumm: false, inhalt: ClipInhalt::Midi(MidiClip { noten, regler: crate::reglerspur::kleben(&gruppe, a), skala: erste_skala }), schleife: None }
            }
            ClipInhalt::Audio(_) => match audio_anschluss(&gruppe, b::tempo_bei(p, gruppe[0].position)) {
                Some(mut c) => {
                    c.id = neue_id("clip");
                    c
                }
                None => {
                    aus.rendern.push(gruppe.iter().map(|c| c.id.clone()).collect());
                    continue;
                }
            },
        };
        let spur = &mut p.spuren[si];
        let stelle = spur.clips.iter().position(|c| ids.contains(&c.id)).unwrap_or(spur.clips.len());
        spur.clips.retain(|c| !gruppe.iter().any(|g| g.id == c.id));
        aus.neu.push(neu.id.clone());
        spur.clips.insert(stelle.min(spur.clips.len()), neu);
    }
    aus
}

// `!(x >= y)` fängt NaN ab (wie in der Engine)
#[allow(clippy::neg_cmp_op_on_partial_ord)]
/// Noten eines MIDI-Clips, wie die Engine sie spielt (Schläge ab Clip-Anfang): alle Durchgänge
/// eines Loops, Noten am Durchgang bzw. Clipende gekürzt, Noten vor dem Anfang weggelassen.
pub fn midi_noten_im_song(c: &Clip, m: &MidiClip) -> Vec<Note> {
    let durchgang = c.durchgang();
    let mut v = Vec::new();
    for ab in c.abschnitte() {
        let bis = ab.inhalt + (ab.ende - ab.anfang);
        for n in &m.noten {
            if !(n.start >= ab.inhalt) || n.start >= bis || n.start >= durchgang || !(n.laenge > 0.0) {
                continue;
            }
            let start = ab.anfang + (n.start - ab.inhalt);
            let ende = (ab.anfang + (n.start + n.laenge - ab.inhalt)).min(ab.ende);
            v.push(Note { start, laenge: (ende - start).max(b::MIN_NOTE), ..*n });
        }
    }
    v
}

/// Audioclips, die ohne Rendern zusammenpassen: verlängerter erster Clip, sonst `None`.
fn audio_anschluss(gruppe: &[Clip], tempo: f64) -> Option<Clip> {
    let audio = |c: &Clip| match &c.inhalt {
        ClipInhalt::Audio(a) => Some(a.clone()),
        _ => None,
    };
    let erste = audio(&gruppe[0])?;
    let gleich = |x: &AudioClip| {
        x.sample.inhalt == erste.sample.inhalt
            && x.quell_tempo == erste.quell_tempo
            && x.folgt_tempo == erste.folgt_tempo
            && x.modus == erste.modus
            && x.halbtoene == erste.halbtoene
            && x.pegel_db == erste.pegel_db
            && x.wiederholen == erste.wiederholen
            && x.ohne_kantenblende == erste.ohne_kantenblende
            && x.rueckwaerts == erste.rueckwaerts
    };
    let sps = b::sample_sekunden_pro_schlag(&erste, tempo);
    for (i, c) in gruppe.iter().enumerate() {
        let a = audio(c)?;
        if !gleich(&a) || c.schleife.is_some() || !klebt_mit(c) {
            return None;
        }
        if i + 1 < gruppe.len() {
            let n = &gruppe[i + 1];
            let na = audio(n)?;
            let lueckenlos = ((c.position + c.laenge) - n.position).abs() < NAH;
            let im_sample = ((a.versatz_s + c.laenge * sps) - na.versatz_s).abs() < 1e-6;
            let ohne_blende = a.ausblenden == 0.0 && a.ueber_ende == 0.0 && na.einblenden == 0.0 && na.ueber_anfang == 0.0;
            if !(lueckenlos && im_sample && ohne_blende) {
                return None;
            }
        }
    }
    let letzte = audio(gruppe.last()?)?;
    let mut c = gruppe[0].clone();
    // af-53: Der geklebte Clip ist nicht stumm, auch wenn der erste (oder alle) es waren
    c.stumm = false;
    c.laenge = gruppe.iter().map(|c| c.position + c.laenge).fold(f64::MIN, f64::max) - c.position;
    if let ClipInhalt::Audio(a) = &mut c.inhalt {
        a.ausblenden = letzte.ausblenden;
        a.ueber_ende = letzte.ueber_ende;
        a.ausblenden_biegung = letzte.ausblenden_biegung;
    }
    Some(c)
}

/// Audioclips einer Spur offline in eine neue Audiodatei im Projekt rendern und durch einen
/// Clip über die Gesamtlänge ersetzen (Logic legt beim Kleben ebenfalls eine neue Datei an).
/// Gerendert wird mit derselben Engine wie Wiedergabe und Export: Blenden, Clip-Lautstärke,
/// Stretch, Tonhöhe und Loops klingen also wie vorher; Spur-Fader, Pan und Effekte nicht (die
/// wirken weiter auf der Spur). Stumme Clips klingen mit, als wären sie nicht stumm (af-53,
/// [`KLEBEN_MIT_STUMMEN`]). Liefert die ID des neuen Clips.
pub fn audio_kleben_rendern(s: &mut crate::sitzung::Sitzung, ids: &[String], abtastrate: u32) -> Result<String, String> {
    let p = &s.projekt;
    let mut clips: Vec<Clip> = Vec::new();
    let mut spur_id = None;
    for id in ids {
        let (si, ci) = b::clip_finden(p, id).ok_or("Clip gibt es nicht mehr")?;
        if spur_id.get_or_insert(p.spuren[si].id.clone()) != &p.spuren[si].id {
            return Err("Kleben geht nur innerhalb einer Spur".into());
        }
        clips.push(p.spuren[si].clips[ci].clone());
    }
    let spur_id = spur_id.ok_or("Nichts zu kleben")?;
    clips.sort_by(|a, b| a.position.total_cmp(&b.position));
    let a = clips[0].position;
    let e = clips.iter().map(|c| c.position + c.laenge).fold(f64::MIN, f64::max);
    // Projekt nur mit diesen Clips: eine Spur ohne Effekte, Fader 0 dB, Master 0 dB
    let mut q = Projekt::neu("Kleben", p.tempo);
    q.taktart = p.taktart;
    // dieselbe Tempo-Karte: gedehnte Clips kleben so, wie sie im Song klingen (OSY-23)
    q.tempo_punkte = p.tempo_punkte.clone();
    q.taktwechsel = p.taktwechsel.clone();
    let t = q.spur_hinzufuegen("Kleben", osynth_modell::SpurArt::Audio);
    // die Engine überspringt stumme Clips: für das Rendern gelten sie als nicht stumm (af-53)
    t.clips = clips.iter().filter(|c| klebt_mit(c)).cloned().map(|c| Clip { stumm: false, ..c }).collect();
    // eine Überblendung von außen (Nachbar nicht dabei) wirkt hier nicht; innen bleibt sie
    let ziel = s.ordner().join(format!(".kleben-{}.wav", neue_id("k")));
    let export = osynth_engine::Export { ziel: ziel.clone(), bereich: Some((a, e)), abtastrate, bits: 32, ausklang_s: 0.0 };
    let quelle = s.sample_quelle();
    let datei = osynth_engine::Engine::exportieren(&q, &*quelle, &export, &mut |_| {})?;
    let info = s.sample_importieren(&datei);
    let _ = std::fs::remove_file(&datei);
    let info = info?;
    let erste = &clips[0];
    let mut audio = AudioClip::neu(info.sample);
    // Die neue Datei ist im Tempo des Bereichs gerechnet. Bleibt es dort gleich, folgt der Clip
    // künftig dem Tempo; wechselt es im Bereich, gibt es kein einzelnes Originaltempo, dann
    // läuft er in Echtzeit (und passt damit genau auf die Karte, wie sie jetzt ist).
    audio.quell_tempo = s.projekt.zeitkarte().tempo_im_bereich(a, e);
    audio.folgt_tempo = audio.quell_tempo.is_some();
    if let ClipInhalt::Audio(x) = &erste.inhalt {
        audio.modus = x.modus;
    }
    let neu = Clip { id: neue_id("clip"), name: erste.name.clone(), position: a, laenge: e - a, farbe: erste.farbe, stumm: false, inhalt: ClipInhalt::Audio(audio), schleife: None };
    let nid = neu.id.clone();
    let spur = s.projekt.spur_mut(&spur_id).ok_or("Spur gibt es nicht mehr")?;
    let stelle = spur.clips.iter().position(|c| ids.contains(&c.id)).unwrap_or(spur.clips.len());
    spur.clips.retain(|c| !ids.contains(&c.id));
    spur.clips.insert(stelle.min(spur.clips.len()), neu);
    Ok(nid)
}

/// Was in `app.rs` zu den Werkzeugen läuft: Wiedergabe eines Marquee-Bereichs und Solo.
#[derive(Debug, Default)]
pub struct Lauf {
    /// Leertaste mit Marquee: am Ende dieses Schlags stoppen
    pub bereich_ende: Option<f64>,
    /// die Wiedergabe des Bereichs hat begonnen (danach beendet ein Stop von Hand sie)
    pub bereich_lief: bool,
    /// Solo-Werkzeug hält gerade einen Clip
    pub solo: bool,
}

impl Lauf {
    /// `true`, wenn die Wiedergabe des Bereichs jetzt stoppen soll.
    pub fn bereich_pruefen(&mut self, st: &osynth_engine::Status) -> bool {
        let Some(e) = self.bereich_ende else { return false };
        if !st.spielt || st.nimmt_auf {
            // vor dem ersten Bild mit Wiedergabe abwarten; danach war es ein Stop von Hand
            if self.bereich_lief || st.nimmt_auf {
                self.bereich_ende = None;
            }
            return false;
        }
        self.bereich_lief = true;
        if st.position >= e - 1e-9 {
            self.bereich_ende = None;
            return true;
        }
        false
    }
}

/// Namen der beiden Werkzeugknöpfe in der Bedienungshilfe (Tests, Bilder, Vorführung).
pub const LINKS_NAME: &str = "Linksklick-Werkzeug";
pub const STRG_NAME: &str = "Strg+Klick-Werkzeug";

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{Inhalt, SampleVerweis, Schleife, SpurArt};

    fn sample() -> SampleVerweis {
        SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 }
    }

    fn werkzeuge_alle_frei() -> bool {
        MENUE.iter().all(|w| w.gesperrt().is_none())
    }

    #[test]
    fn werkzeug_nach_taste() {
        let (l, s) = (Werkzeug::Zeiger, Werkzeug::Marquee);
        let strg = Modifiers { ctrl: true, command: true, ..Default::default() };
        assert_eq!(werkzeug_fuer(l, s, None, false, &Modifiers::NONE), Some(Werkzeug::Zeiger));
        assert_eq!(werkzeug_fuer(l, s, None, false, &strg), Some(Werkzeug::Marquee));
        assert_eq!(werkzeug_fuer(l, s, None, true, &Modifiers::NONE), None, "rechts ohne Belegung: Kontextmenü");
        assert_eq!(werkzeug_fuer(l, s, Some(Werkzeug::Stumm), true, &Modifiers::NONE), Some(Werkzeug::Stumm));
        assert_eq!(werkzeug_fuer(l, s, Some(Werkzeug::Stumm), true, &strg), None, "Strg+Rechtsklick: Kontextmenü");
        // die Automation-Werkzeuge sind freigeschaltet (OSY-21)
        assert_eq!(werkzeug_fuer(Werkzeug::AutomationAuswahl, s, None, false, &Modifiers::NONE), Some(Werkzeug::AutomationAuswahl));
        assert!(werkzeuge_alle_frei());
        // Flex ist freigeschaltet (OSY-55)
        assert_eq!(werkzeug_fuer(Werkzeug::Flex, s, None, false, &Modifiers::NONE), Some(Werkzeug::Flex));
        // Buchstaben eindeutig
        for (i, a) in MENUE.iter().enumerate() {
            for b in &MENUE[i + 1..] {
                assert_ne!(a.buchstabe(), b.buchstabe());
            }
        }
    }

    #[test]
    fn midi_kleben_mit_loop() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("M", SpurArt::Midi);
        let n = |t: u8, start: f64, laenge: f64| Note { tonhoehe: t, start, laenge, anschlag: 100, kanal: 0, stumm: false };
        let a = s.clip_hinzufuegen("A", 0.0, 2.0, ClipInhalt::Midi(MidiClip { noten: vec![n(60, 0.0, 0.5), n(62, 1.5, 2.0)], ..Default::default() })).id.clone();
        // Loop über 4 Schläge, ein Durchgang 1 Schlag
        let c = s.clip_hinzufuegen("B", 4.0, 3.0, ClipInhalt::Midi(MidiClip { noten: vec![n(64, 0.25, 0.25)], ..Default::default() }));
        c.schleife = Some(Schleife { laenge: 1.0, versatz: 0.0 });
        let bid = c.id.clone();
        let stumm = s.clip_hinzufuegen("C", 2.0, 1.0, ClipInhalt::Midi(MidiClip { noten: vec![n(70, 0.0, 0.5)], ..Default::default() }));
        stumm.stumm = true;
        let cid = stumm.id.clone();
        let g = kleben(&mut p, &[a, bid, cid]);
        assert_eq!(g.neu.len(), 1);
        assert!(g.rendern.is_empty());
        let s = &p.spuren[0];
        assert_eq!(s.clips.len(), 1);
        let c = &s.clips[0];
        assert_eq!((c.position, c.laenge, c.name.as_str()), (0.0, 7.0, "A"));
        let ClipInhalt::Midi(m) = &c.inhalt else { panic!() };
        let v: Vec<(u8, f64, f64)> = m.noten.iter().map(|n| (n.tonhoehe, n.start, n.laenge)).collect();
        // 62 am Clipende (2) gekürzt, 64 in drei Durchgängen; die 70 aus dem stummen Clip ist
        // dabei (af-53), der geklebte Clip ist nicht stumm
        assert_eq!(v, vec![(60, 0.0, 0.5), (62, 1.5, 0.5), (70, 2.0, 0.5), (64, 4.25, 0.25), (64, 5.25, 0.25), (64, 6.25, 0.25)]);
        assert!(!c.stumm);
    }

    /// af-53: Sind alle Clips der Gruppe stumm, klingt das Ergebnis (MIDI, Muster-Weg gleich).
    #[test]
    fn midi_kleben_alle_stumm() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("M", SpurArt::Midi);
        let n = |t: u8| Note { tonhoehe: t, start: 0.0, laenge: 0.5, anschlag: 100, kanal: 0, stumm: false };
        let mut ids = Vec::new();
        for (i, t) in [60u8, 62].into_iter().enumerate() {
            let c = s.clip_hinzufuegen("A", i as f64 * 2.0, 2.0, ClipInhalt::Midi(MidiClip { noten: vec![n(t)], ..Default::default() }));
            c.stumm = true;
            ids.push(c.id.clone());
        }
        let g = kleben(&mut p, &ids);
        assert_eq!(g.neu.len(), 1);
        let c = &p.spuren[0].clips[0];
        assert!(!c.stumm, "der geklebte Clip ist nicht stumm");
        let ClipInhalt::Midi(m) = &c.inhalt else { panic!() };
        assert_eq!(m.noten.iter().map(|n| (n.tonhoehe, n.start)).collect::<Vec<_>>(), vec![(60, 0.0), (62, 2.0)]);
    }

    #[test]
    fn audio_kleben_ohne_rendern_und_mit() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("A", SpurArt::Audio);
        let mut x = AudioClip::neu(sample());
        x.quell_tempo = Some(120.0);
        let a = s.clip_hinzufuegen("A", 0.0, 4.0, ClipInhalt::Audio(x)).id.clone();
        let bid = b::clip_teilen(&mut p, &a, 2.0).unwrap();
        // geteilt und wieder geklebt: ein Clip, keine neue Datei
        let g = kleben(&mut p, &[a.clone(), bid.clone()]);
        assert_eq!((g.neu.len(), g.rendern.len()), (1, 0));
        let c = &p.spuren[0].clips[0];
        assert_eq!((c.position, c.laenge), (0.0, 4.0));
        // mit Blende in der Mitte: muss gerendert werden, nichts geändert
        let id = c.id.clone();
        let r = b::clip_teilen(&mut p, &id, 2.0).unwrap();
        b::ausblenden_setzen(b::clip_mut(&mut p, &id).unwrap(), 0.5);
        let vorher = p.clone();
        let g = kleben(&mut p, &[id.clone(), r.clone()]);
        assert_eq!(g.rendern, vec![vec![id.clone(), r.clone()]]);
        assert_eq!(p, vorher);
        // af-53: ohne die Blende, beide Teile stumm: ein Clip ohne Rendern, nicht stumm
        b::ausblenden_setzen(b::clip_mut(&mut p, &id).unwrap(), 0.0);
        for c in &mut p.spuren[0].clips {
            c.stumm = true;
        }
        let g = kleben(&mut p, &[id, r]);
        assert_eq!((g.neu.len(), g.rendern.len()), (1, 0));
        let c = &p.spuren[0].clips[0];
        assert_eq!((c.position, c.laenge, c.stumm), (0.0, 4.0, false));
    }

    #[test]
    fn blende_und_ueberblendung() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("A", SpurArt::Audio);
        let a = s.clip_hinzufuegen("A", 0.0, 4.0, ClipInhalt::Audio(AudioClip::neu(sample()))).id.clone();
        let bid = s.clip_hinzufuegen("B", 4.0, 4.0, ClipInhalt::Audio(AudioClip::neu(sample()))).id.clone();
        let audio = |p: &Projekt, id: &str| match &b::clip(p, id).unwrap().inhalt {
            ClipInhalt::Audio(a) => a.clone(),
            _ => panic!(),
        };
        // am Anfang des ersten Clips: Einblende bis zum Ende des Bereichs
        blende_ziehen(&mut p.spuren[0].clips, 0.0, 1.0, &[]);
        assert_eq!(audio(&p, &a).einblenden, 1.0);
        let ueber = |p: &Projekt| {
            let (x, y) = (audio(p, &a), audio(p, &bid));
            (x.ausblenden, x.ueber_ende, y.einblenden, y.ueber_anfang)
        };
        // af-58: über die Grenze (bei 4) schief gezogen, 3,5 bis 5: Die Strecke bestimmt nur die
        // Länge (1,5), je die Hälfte liegt links und rechts der Grenze
        let genug = [(0.0, 2.0), (2.0, 0.0)];
        blende_ziehen(&mut p.spuren[0].clips, 3.5, 5.0, &genug);
        assert_eq!(ueber(&p), (0.75, 0.75, 0.75, 0.75));
        // Material reicht auf einer Seite nicht (A hat nur 0,25 Schläge hinter seinem Ende): so weit
        // gekürzt, dass sie mittig bleibt
        blende_ziehen(&mut p.spuren[0].clips, 3.5, 5.0, &[(0.0, 0.25), (2.0, 0.0)]);
        assert_eq!(ueber(&p), (0.25, 0.25, 0.25, 0.25));
        // ebenso, wenn B vor seinem Anfang nur 0,5 Schläge hat
        blende_ziehen(&mut p.spuren[0].clips, 2.0, 5.0, &[(0.0, 2.0), (0.5, 0.0)]);
        assert_eq!(ueber(&p), (0.5, 0.5, 0.5, 0.5));
        // gar kein Material auf einer Seite: Es entsteht keine Überblendung, alles bleibt
        blende_ziehen(&mut p.spuren[0].clips, 3.5, 5.0, &[(0.0, 2.0), (0.0, 0.0)]);
        assert_eq!(ueber(&p), (0.5, 0.5, 0.5, 0.5));
        // die andere Blende des Clips begrenzt ebenfalls (A: 4 Schläge, 1 davon Einblende)
        blende_ziehen(&mut p.spuren[0].clips, 0.5, 9.0, &[(0.0, 9.0), (9.0, 0.0)]);
        assert_eq!(ueber(&p), (3.0, 3.0, 3.0, 3.0));
        blende_ziehen(&mut p.spuren[0].clips, 3.5, 5.0, &genug);
        // am Ende des zweiten: Ausblende
        blende_ziehen(&mut p.spuren[0].clips, 7.0, 8.0, &[]);
        assert_eq!(audio(&p, &bid).ausblenden, 1.0);
        // Alt+Klick links auf B entfernt die Überblendung auf beiden Seiten
        blende_entfernen(&mut p, &bid, true);
        let (x, y) = (audio(&p, &a), audio(&p, &bid));
        assert_eq!((x.ausblenden, x.ueber_ende, y.einblenden, y.ueber_anfang), (0.0, 0.0, 0.0, 0.0));
        assert_eq!(audio(&p, &a).einblenden, 1.0, "die Einblende von A bleibt");
    }

    /// OSY-88: Biegen einer Blende, in einer Überblendung auf beiden Seiten; Entfernen und
    /// Teilen nehmen die Biegung mit.
    #[test]
    fn blende_biegen_und_entfernen() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("A", SpurArt::Audio);
        let a = s.clip_hinzufuegen("A", 0.0, 4.0, ClipInhalt::Audio(AudioClip::neu(sample()))).id.clone();
        let bid = s.clip_hinzufuegen("B", 4.0, 4.0, ClipInhalt::Audio(AudioClip::neu(sample()))).id.clone();
        let kurven = |p: &Projekt| {
            let f = |id: &str| match &b::clip(p, id).unwrap().inhalt {
                ClipInhalt::Audio(x) => (x.einblenden_biegung, x.ausblenden_biegung),
                _ => panic!(),
            };
            (f(&a), f(&bid))
        };
        blende_ziehen(&mut p.spuren[0].clips, 0.0, 1.0, &[]);
        // auf 1 % gerundet, auf −1 … +1 begrenzt, Unsinn = gerade
        blende_biegen(&mut p.spuren[0].clips, 0, true, 0.7049);
        assert_eq!(kurven(&p), ((0.7, 0.0), (0.0, 0.0)));
        blende_biegen(&mut p.spuren[0].clips, 0, true, -3.0);
        assert_eq!(kurven(&p).0.0, -1.0);
        blende_biegen(&mut p.spuren[0].clips, 0, true, f64::NAN);
        assert_eq!(kurven(&p).0.0, 0.0);
        blende_biegen(&mut p.spuren[0].clips, 0, true, 0.25);
        // Überblendung: beide Seiten bekommen dieselbe Biegung, egal an welcher gezogen wird
        blende_ziehen(&mut p.spuren[0].clips, 3.0, 5.0, &[(0.0, 2.0), (2.0, 0.0)]);
        blende_biegen(&mut p.spuren[0].clips, 1, true, 0.5);
        assert_eq!(kurven(&p), ((0.25, 0.5), (0.5, 0.0)));
        blende_biegen(&mut p.spuren[0].clips, 0, false, -0.3);
        assert_eq!(kurven(&p), ((0.25, -0.3), (-0.3, 0.0)));
        // Alt+Klick entfernt die Überblendung samt Biegung, die Einblende von A bleibt gebogen
        blende_entfernen(&mut p, &bid, true);
        assert_eq!(kurven(&p), ((0.25, 0.0), (0.0, 0.0)));
        // Teilen: am Schnitt gibt es keine Blende, also auch keine Biegung
        blende_ziehen(&mut p.spuren[0].clips, 3.0, 4.0, &[]);
        blende_biegen(&mut p.spuren[0].clips, 0, false, 0.8);
        let r = b::clip_teilen(&mut p, &a, 2.0).unwrap();
        let f = |id: &str| match &b::clip(&p, id).unwrap().inhalt {
            ClipInhalt::Audio(x) => (x.einblenden_biegung, x.ausblenden_biegung),
            _ => panic!(),
        };
        assert_eq!((f(&a), f(&r)), ((0.25, 0.0), (0.0, 0.8)));
    }

    /// af-58: Material außerhalb der Clipgrenzen wie in der Engine.
    #[test]
    fn material_ausserhalb_der_grenzen() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("A", SpurArt::Audio);
        // Sample 8 s bei 120 BPM = 16 Schläge; der Clip zeigt die Schläge 4 bis 10 davon
        let mut x = AudioClip::neu(sample());
        x.quell_tempo = Some(120.0);
        x.versatz_s = 2.0;
        let id = s.clip_hinzufuegen("A", 20.0, 6.0, ClipInhalt::Audio(x)).id.clone();
        let m = |p: &Projekt, dauer: Option<f64>| {
            let c = b::clip(p, &id).unwrap();
            let ClipInhalt::Audio(a) = &c.inhalt else { panic!() };
            material(c, a, dauer, &p.zeitkarte())
        };
        assert_eq!(m(&p, Some(8.0)), (4.0, 6.0));
        assert_eq!(m(&p, None), (4.0, 0.0), "Länge unbekannt: hinten kein Material");
        // folgt dem Tempo: bei 60 BPM im Projekt bleibt es in Schlägen gleich
        p.tempo = 60.0;
        assert_eq!(m(&p, Some(8.0)), (4.0, 6.0));
        // folgt nicht: Echtzeit, 2 s sind bei 60 BPM 2 Schläge
        if let ClipInhalt::Audio(a) = &mut b::clip_mut(&mut p, &id).unwrap().inhalt {
            a.folgt_tempo = false;
        }
        let (vor, nach) = m(&p, Some(8.0));
        assert!((vor - 2.0).abs() < 1e-9 && (nach - 0.0).abs() < 1e-9, "{vor} {nach}");
        // vor dem Songanfang gibt es nichts
        b::clip_mut(&mut p, &id).unwrap().position = 1.0;
        assert!((m(&p, Some(8.0)).0 - 1.0).abs() < 1e-9);
        // Loop und Wiederholen: hinten klingt immer etwas
        b::clip_mut(&mut p, &id).unwrap().schleife = Some(Schleife { laenge: 2.0, versatz: 0.0 });
        assert_eq!(m(&p, Some(8.0)), (1.0, f64::INFINITY));
    }

    #[test]
    fn schere_gleiche_stuecke() {
        let mut p = Projekt::neu("T", 120.0);
        let s = p.spur_hinzufuegen("M", SpurArt::Midi);
        let id = s.clip_hinzufuegen("A", 2.0, 8.0, ClipInhalt::Midi(MidiClip::default())).id.clone();
        let ids = in_stuecke_teilen(&mut p, &id, 4.0);
        assert_eq!(ids.len(), 4);
        let mut lagen: Vec<(f64, f64)> = p.spuren[0].clips.iter().map(|c| (c.position, c.laenge)).collect();
        lagen.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(lagen, vec![(2.0, 2.0), (4.0, 2.0), (6.0, 2.0), (8.0, 2.0)]);
    }
}
