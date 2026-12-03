//! Einstellungen-Dialog (OSY-16, Paket E) nach Stevens Entscheidung B vom 30.11.
//! (Variante „B Ableton“, Entwurf `design/arbeitsfluss/einstellungen.html`, rechte Hälfte):
//!
//! * Dialog über dem OSYNTH-Fenster (kein eigenes Fenster), Titelzeile mit ✕.
//! * Reiter als Liste links: Allgemein, Audio, MIDI, Kürzel (Platz für später: Plugins,
//!   Bibliothek). Rechts der Inhalt mit Abschnittsüberschriften.
//! * Öffnet über „Einstellungen …“ im Projektmenü (Strg+,) und per Klick auf „48 kHz ·
//!   Puffer 256“ in der Kopfzeile (dann Reiter Audio).
//! * Schließen mit ✕ oder Esc. Änderungen wirken sofort und landen in der Einstellungsdatei.
use crate::aktion::Aktion;
use crate::einstellungen::{Einstellungen, PUFFER, schutz_grenze_begrenzen};
use crate::kuerzel::{self, Kombination};
use crate::lautheit::{self, KOPFHOERER_DECKEL_MAX_DB, KOPFHOERER_DECKEL_MIN_DB, KOPFHOERER_DECKEL_STANDARD_DB};
use crate::malen;
use crate::tasten::Taste;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, CornerRadius, CursorIcon, Id, Rect, Sense, StrokeKind, Ui, pos2, vec2};
use osynth_engine::{Befehl, Engine, Geraete, SCHUTZ_GRENZE_MAX_DB, SCHUTZ_GRENZE_MIN_DB, SCHUTZ_GRENZE_STANDARD_DB, Status};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reiter {
    #[default]
    Allgemein,
    Audio,
    Midi,
    Kuerzel,
}

const REITER: [(Reiter, &str); 4] = [(Reiter::Allgemein, "Allgemein"), (Reiter::Audio, "Audio"), (Reiter::Midi, "MIDI"), (Reiter::Kuerzel, "Kürzel")];

// Maße im Designsystem
const BREITE: f32 = 696.0;
const NAV_B: f32 = 152.0;
const INHALT_H: f32 = 472.0;
const LABEL_B: f32 = 124.0;
const ZEILE_H: f32 = 36.0;

#[derive(Default)]
pub struct Dialog {
    pub offen: bool,
    pub reiter: Reiter,
    /// Kürzel: wartet auf eine Taste für diese Aktion
    aufnehmen: Option<Taste>,
    /// Kürzel: Kombination ist schon belegt → nachfragen (Aktion, Kombination, bisheriger Besitzer)
    frage: Option<(Taste, Kombination, Taste)>,
}

/// Was der Dialog braucht. Änderungen schreibt er direkt in `einst` und an die Engine.
pub struct Daten<'a> {
    pub einst: &'a mut Einstellungen,
    pub engine: Option<&'a Engine>,
    pub status: &'a Status,
    pub geraete: &'a Geraete,
    /// Pfad der Einstellungsdatei, `None` = nur für diese Sitzung (Demo, Vorführung)
    pub datei: Option<&'a std::path::Path>,
    pub aktionen: &'a mut Vec<Aktion>,
    /// Stand des gehaltenen Leistungsprofils als Hinweis hinter dem Schalter (OSY-90)
    pub leistungsprofil: &'a str,
}

impl Dialog {
    pub fn oeffnen(&mut self, r: Option<Reiter>) {
        self.offen = true;
        if let Some(r) = r {
            self.reiter = r;
        }
        self.aufnehmen = None;
        self.frage = None;
    }

    pub fn schliessen(&mut self) {
        self.offen = false;
        self.aufnehmen = None;
        self.frage = None;
    }

    /// Zeichnen. Gibt `true` zurück, wenn sich eine Einstellung geändert hat (sichern).
    pub fn zeichnen(&mut self, ctx: &egui::Context, mut d: Daten) -> bool {
        if !self.offen {
            return false;
        }
        let mut geaendert = false;
        let mut zu = false;
        // Tasten zuerst: eine laufende Kürzel-Aufnahme bekommt Esc, sonst schließt Esc
        if self.reiter == Reiter::Kuerzel && self.aufnehmen.is_some() {
            geaendert |= self.taste_aufnehmen(ctx, d.einst);
        } else if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.frage.is_some() {
                self.frage = None;
            } else {
                zu = true;
            }
        }
        egui::Modal::new(Id::unique("osynth-e-einstellungen"))
            .frame(malen::dialog_rahmen())
            .backdrop_color(theme::SCHLEIER)
            .show(ctx, |ui| {
                ui.set_width(BREITE);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                // Einheitliche Titelzeile
                if malen::dialog_kopf(ui, "Einstellungen", Some("Einstellungen schließen")) {
                    zu = true;
                }
                // Liste links, Inhalt rechts
                let (unten, _) = ui.allocate_exact_size(vec2(BREITE, INHALT_H), Sense::hover());
                let p = ui.painter().clone();
                let ppp = p.pixels_per_point();
                let nav = Rect::from_min_size(unten.min, vec2(NAV_B, INHALT_H));
                let r_l = theme::RADIUS_L as u8;
                p.rect_filled(nav, CornerRadius { nw: 0, ne: 0, sw: r_l, se: 0 }, theme::head());
                malen::vstrich(&p, nav.max.x - theme::linie(ppp), nav.min.y, nav.max.y, theme::line());
                let mut y = nav.min.y + theme::abstand::M;
                for (r, name) in REITER {
                    let zr = malen::px_rect(Rect::from_min_size(pos2(nav.min.x + theme::abstand::M, y), vec2(NAV_B - 2.0 * theme::abstand::M, theme::H_M + theme::abstand::XS)), ppp);
                    let resp = ui.interact(zr, Id::unique(("osynth-e-reiter", name)), Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, self.reiter == r, name));
                    let an = self.reiter == r;
                    let (bg, fg) = theme::knopf_farben(theme::Knopf::Still, theme::Zustand::von(&resp).an(an));
                    if let Some(bg) = bg {
                        p.rect_filled(zr, theme::ecke_m(), bg);
                    }
                    p.text(pos2(zr.min.x + theme::abstand::M, zr.center().y), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_BASIS), fg);
                    if resp.clicked() && !an {
                        self.reiter = r;
                        self.aufnehmen = None;
                        self.frage = None;
                    }
                    y += theme::H_M + theme::abstand::S;
                }
                let inhalt = Rect::from_min_max(pos2(nav.max.x, unten.min.y), unten.max).shrink2(vec2(theme::abstand::XXL, theme::abstand::XL));
                let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(inhalt).layout(egui::Layout::top_down(egui::Align::Min)));
                kind.set_clip_rect(inhalt.expand(theme::abstand::XS));
                kind.spacing_mut().item_spacing = vec2(0.0, 0.0);
                geaendert |= match self.reiter {
                    Reiter::Allgemein => allgemein(&mut kind, &mut d),
                    Reiter::Audio => audio(&mut kind, d.einst, d.engine, d.status, d.geraete, d.aktionen, d.leistungsprofil),
                    Reiter::Midi => midi(&mut kind, d.einst, d.engine, d.geraete, d.aktionen),
                    Reiter::Kuerzel => self.kuerzel(&mut kind, d.einst),
                };
            });
        if zu {
            self.schliessen();
        }
        geaendert
    }

    // ---------------------------------------------------------------- Kürzel

    fn taste_aufnehmen(&mut self, ctx: &egui::Context, einst: &mut Einstellungen) -> bool {
        let Some(a) = self.aufnehmen else { return false };
        let mut gedrueckt = None;
        ctx.input_mut(|i| {
            i.events.retain(|e| {
                let egui::Event::Key { key, pressed, modifiers, .. } = e else { return true };
                if *pressed && gedrueckt.is_none() {
                    gedrueckt = Some((*key, *modifiers));
                }
                false
            });
        });
        let Some((key, m)) = gedrueckt else { return false };
        if key == egui::Key::Escape && !m.ctrl && !m.shift {
            self.aufnehmen = None;
            return false;
        }
        if m.alt {
            // Alt nimmt die Tastenabfrage nicht an
            return false;
        }
        let k = Kombination { taste: key, strg: m.ctrl || m.command, umschalt: m.shift };
        self.aufnehmen = None;
        let b = kuerzel::berechnen(&einst.kuerzel);
        if kuerzel::von_aktion(&b, a) == [k] {
            return false;
        }
        if let Some(andere) = kuerzel::belegt_von(&b, k, a) {
            self.frage = Some((a, k, andere));
            return false;
        }
        kuerzel::belegen(&mut einst.kuerzel, a, k);
        kuerzel::anwenden(&einst.kuerzel);
        true
    }

    fn kuerzel(&mut self, ui: &mut Ui, einst: &mut Einstellungen) -> bool {
        let mut geaendert = false;
        let breite = ui.available_width();
        // Kopf: Hinweis und „Alle zurücksetzen“
        let (kopf, _) = ui.allocate_exact_size(vec2(breite, theme::H_L), Sense::hover());
        let p = ui.painter().clone();
        p.text(kopf.left_center(), Align2::LEFT_CENTER, "Klick auf ein Kürzel, dann die neue Taste drücken.", theme::schrift(theme::FS_TEXT), theme::t_3());
        let eigene = !einst.kuerzel.is_empty();
        let kr = Rect::from_min_size(pos2(kopf.max.x - 132.0, kopf.center().y - theme::H_M / 2.0), vec2(132.0, theme::H_M));
        if knopf(ui, kr, "Alle zurücksetzen", eigene, Id::unique("osynth-e-kuerzel-alle")).clicked() {
            einst.kuerzel.clear();
            kuerzel::anwenden(&einst.kuerzel);
            self.frage = None;
            geaendert = true;
        }
        ui.add_space(theme::abstand::S);
        let b = kuerzel::berechnen(&einst.kuerzel);
        let doppelt: Vec<Taste> = kuerzel::konflikte(&b).into_iter().flat_map(|(_, v)| v).collect();
        egui::ScrollArea::vertical().id_salt("osynth-e-kuerzel-liste").auto_shrink([false, false]).show(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
            let mut gruppe = "";
            for a in kuerzel::alle_aktionen() {
                let g = kuerzel::AKTIONEN.iter().find(|x| x.0 == a).map(|x| x.2).unwrap_or("Weitere");
                if g != gruppe {
                    if !gruppe.is_empty() {
                        trenner(ui);
                    }
                    abschnitt(ui, g);
                    gruppe = g;
                }
                let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_L), Sense::hover());
                let p = ui.painter().clone();
                let ppp = p.pixels_per_point();
                let name_r = Rect::from_min_max(z.min, pos2(z.min.x + 196.0, z.max.y));
                widgets::text_gekuerzt(&p, name_r, Align2::LEFT_CENTER, &kuerzel::name(a), theme::schrift(theme::FS_BASIS), theme::t_2());
                let kombis = kuerzel::von_aktion(&b, a);
                let text = if self.aufnehmen == Some(a) {
                    "Taste drücken …".to_string()
                } else if kombis.is_empty() {
                    "–".to_string()
                } else {
                    kombis.iter().map(|k| kuerzel::text_von(*k)).collect::<Vec<_>>().join(" · ")
                };
                let feld = malen::px_rect(Rect::from_min_size(pos2(z.min.x + 204.0, z.center().y - theme::H_M / 2.0), vec2(156.0, theme::H_M)), ppp);
                let resp = ui.interact(feld, Id::unique(("osynth-e-kuerzel", kuerzel::aktion_id(a))), Sense::click());
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Kürzel {}: {text}", kuerzel::name(a))));
                let wartet = self.aufnehmen == Some(a);
                let ist_eigen = kuerzel::geaendert(&einst.kuerzel, a);
                let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&resp).an(wartet));
                p.rect_filled(feld, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
                if wartet {
                    p.rect_stroke(feld, theme::ecke_m(), theme::strich_stark(ppp, theme::akzent()), StrokeKind::Inside);
                } else if ist_eigen {
                    malen::rahmen(&p, feld, theme::RADIUS_M, theme::akzent());
                }
                p.text(
                    pos2(feld.min.x + theme::abstand::M, feld.center().y),
                    Align2::LEFT_CENTER,
                    &text,
                    theme::schrift_medium(theme::FS_TEXT),
                    if wartet || ist_eigen { theme::akzent() } else { fg },
                );
                if resp.clicked() {
                    self.aufnehmen = if wartet { None } else { Some(a) };
                    self.frage = None;
                }
                let mut hx = feld.max.x + theme::abstand::M;
                if doppelt.contains(&a) {
                    let r = p.text(pos2(hx, z.center().y), Align2::LEFT_CENTER, "doppelt", theme::schrift(theme::FS_NEBEN), theme::red());
                    hx = r.max.x + theme::abstand::S;
                }
                if ist_eigen {
                    let rr = Rect::from_min_size(pos2(hx, z.center().y - theme::H_S / 2.0), vec2(64.0, theme::H_S));
                    if textknopf(ui, rr, "Vorgabe", Id::unique(("osynth-e-kuerzel-vorgabe", kuerzel::aktion_id(a)))).on_hover_text("Auf den Logic-Standard zurücksetzen").clicked() {
                        kuerzel::zuruecksetzen(&mut einst.kuerzel, a);
                        kuerzel::anwenden(&einst.kuerzel);
                        geaendert = true;
                    }
                }
                // Nachfrage bei belegter Taste
                if let Some((fa, k, andere)) = self.frage
                    && fa == a
                {
                    let (f, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_L + theme::abstand::XS), Sense::hover());
                    let p = ui.painter().clone();
                    let box_r = malen::px_rect(f.shrink2(vec2(0.0, theme::abstand::XXS)), ppp);
                    p.rect_filled(box_r, theme::ecke_m(), theme::head());
                    malen::rahmen(&p, box_r, theme::RADIUS_M, theme::akzent());
                    let frage = format!("„{}“ gehört schon zu „{}“.", kuerzel::text_von(k), kuerzel::name(andere));
                    ui.interact(f, Id::unique("osynth-e-kuerzel-frage"), Sense::hover()).widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &frage));
                    let ab = Rect::from_min_size(pos2(box_r.max.x - theme::abstand::M - 84.0, box_r.center().y - theme::H_S / 2.0), vec2(84.0, theme::H_S));
                    let er = Rect::from_min_size(pos2(ab.min.x - theme::abstand::S - 78.0, ab.min.y), vec2(78.0, theme::H_S));
                    let frage_r = Rect::from_min_max(pos2(box_r.min.x + theme::abstand::M, box_r.min.y), pos2(er.min.x - theme::abstand::M, box_r.max.y));
                    widgets::text_gekuerzt(&p, frage_r, Align2::LEFT_CENTER, &frage, theme::schrift(theme::FS_TEXT), theme::akzent());
                    if knopf_akzent(ui, er, "Ersetzen", Id::unique("osynth-e-kuerzel-ersetzen")).clicked() {
                        kuerzel::belegen(&mut einst.kuerzel, a, k);
                        kuerzel::anwenden(&einst.kuerzel);
                        self.frage = None;
                        geaendert = true;
                    }
                    if knopf(ui, ab, "Abbrechen", true, Id::unique("osynth-e-kuerzel-abbrechen")).clicked() {
                        self.frage = None;
                    }
                }
            }
            ui.add_space(theme::abstand::M);
        });
        geaendert
    }
}

// ---------------------------------------------------------------------------
// Reiter
// ---------------------------------------------------------------------------

fn allgemein(ui: &mut Ui, d: &mut Daten) -> bool {
    let mut geaendert = darstellung(ui, d.einst);
    trenner(ui);
    geaendert |= bearbeiten(ui, d.einst);
    trenner(ui);
    geaendert |= kanal_eq(ui, d.einst);
    trenner(ui);
    abschnitt(ui, "Projekte");
    zeile_text(ui, "Neue Projekte", &crate::sitzung::standard_ordner().display().to_string(), "");
    zeile_text(ui, "Autosicherung", "alle 30 s", "Arbeitsstand, ohne Version");
    zeile_text(ui, "Beim Beenden", "Änderungen als Version sichern", "");
    trenner(ui);
    abschnitt(ui, "Einstellungen");
    match d.datei {
        Some(p) => zeile_text(ui, "Datei", &p.display().to_string(), ""),
        None => zeile_text(ui, "Datei", "nur für diese Sitzung", "Demo"),
    }
    geaendert
}

/// Abschnitt „Darstellung“: Dual-Theme live umschaltbar (`Nacht-Alu` | `Alu-Hell`).
fn darstellung(ui: &mut Ui, einst: &mut Einstellungen) -> bool {
    use crate::theme::OberflaechenThema;
    let mut geaendert = false;
    abschnitt(ui, "Darstellung");
    let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), ZEILE_H), Sense::hover());
    label(ui, z, "Oberfläche");
    let teile = [
        widgets::GrpTeil::text(OberflaechenThema::NachtAlu.name(), einst.thema == OberflaechenThema::NachtAlu),
        widgets::GrpTeil::text(OberflaechenThema::AluHell.name(), einst.thema == OberflaechenThema::AluHell),
    ];
    let gr_r = Rect::from_min_size(pos2(z.min.x + LABEL_B, z.center().y - theme::H_M / 2.0), vec2(210.0, theme::H_M));
    let mut sub = ui.new_child(egui::UiBuilder::new().max_rect(gr_r).layout(egui::Layout::left_to_right(egui::Align::Center)));
    let (klick, resp) = widgets::gruppe(&mut sub, Id::unique("osynth-e-thema"), &teile, true);
    if let Some(i) = klick {
        let neu = if i == 0 { OberflaechenThema::NachtAlu } else { OberflaechenThema::AluHell };
        if einst.thema != neu {
            einst.thema = neu;
            theme::thema_setzen(ui.ctx(), neu);
            geaendert = true;
        }
    }
    hinweis(ui, resp.rect.max.x + theme::abstand::M, z.max.x, z.center().y, "wirkt sofort");
    geaendert
}

/// Abschnitt „Kanal-EQ“: wie Q gezählt wird (OSY-83). Gilt für Anzeige und Eingabe in allen
/// Fenstern des Kanal-EQ; Projekte und Automation speichern immer die eigene Zählung.
fn kanal_eq(ui: &mut Ui, einst: &mut Einstellungen) -> bool {
    use osynth_modell::EqGueteZaehlung;
    let mut geaendert = false;
    abschnitt(ui, "Kanal-EQ");
    let wahl = [EqGueteZaehlung::Eigen, EqGueteZaehlung::Vorbild];
    let jetzt = EqGueteZaehlung::NAMEN[einst.eq_guete as usize];
    let r = zeile_auswahl(ui, "Q-Zählung", jetzt, 200.0, "Anzeige und Eingabe");
    egui::Popup::menu(&r).frame(malen::menue_rahmen()).gap(4.0).show(|ui| {
        ui.set_width(260.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        for z in wahl {
            if malen::menue_eintrag(ui, EqGueteZaehlung::NAMEN[z as usize], if einst.eq_guete == z { malen::HAKEN } else { "" }, true).clicked() {
                einst.eq_guete = z;
                geaendert = true;
                ui.close();
            }
        }
    });
    geaendert
}

/// Abschnitt „Bearbeiten“ (OSY-54): rechte Maustaste als Kontextmenü oder drittes Werkzeug
/// (Logic: Einstellungen › Allgemein › Bearbeiten › „Rechte Maustaste“).
fn bearbeiten(ui: &mut Ui, einst: &mut Einstellungen) -> bool {
    use crate::arrangement::werkzeuge::{self, Werkzeug};
    let mut geaendert = false;
    abschnitt(ui, "Bearbeiten");
    let jetzt = match einst.rechte_maustaste {
        None => "Kontextmenü".to_string(),
        Some(w) => format!("Werkzeug: {}", w.name()),
    };
    let hinweis = if einst.rechte_maustaste.is_some() { "Strg+Rechtsklick: Kontextmenü" } else { "" };
    let r = zeile_auswahl(ui, "Rechte Maustaste", &jetzt, 200.0, hinweis);
    egui::Popup::menu(&r).frame(malen::menue_rahmen()).gap(4.0).show(|ui| {
        ui.set_width(240.0);
        ui.spacing_mut().item_spacing.y = 0.0;
        let haken = |an: bool| if an { malen::HAKEN } else { "" };
        if malen::menue_eintrag(ui, "Kontextmenü", haken(einst.rechte_maustaste.is_none()), true).clicked() {
            einst.rechte_maustaste = None;
            geaendert = true;
            ui.close();
        }
        malen::menue_trenner(ui);
        malen::menue_titel(ui, "Werkzeug");
        for w in werkzeuge::MENUE.into_iter().filter(|w: &Werkzeug| w.gesperrt().is_none()) {
            if malen::menue_eintrag(ui, w.name(), haken(einst.rechte_maustaste == Some(w)), true).clicked() {
                einst.rechte_maustaste = Some(w);
                geaendert = true;
                ui.close();
            }
        }
    });
    geaendert
}

fn audio(ui: &mut Ui, einst: &mut Einstellungen, engine: Option<&Engine>, status: &Status, g: &Geraete, aktionen: &mut Vec<Aktion>, leistungsprofil: &str) -> bool {
    let mut geaendert = false;
    abschnitt(ui, "Ausgabe");
    if g.verbunden {
        // Ausgang: Paare je Gerät
        let paare = ausgang_paare(g);
        let jetzt = g.ausgang.as_ref().and_then(|a| paare.iter().find(|(_, p)| p == a)).map(|(n, _)| n.clone()).unwrap_or_else(|| "–".into());
        let r = zeile_auswahl(ui, "Ausgang", &jetzt, 260.0, "");
        egui::Popup::menu(&r).frame(malen::menue_rahmen()).gap(4.0).show(|ui| {
            ui.set_width(300.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            let auto = einst.audio.ausgang.is_none();
            if malen::menue_eintrag(ui, "Automatisch (erstes Gerät)", if auto { malen::HAKEN } else { "" }, true).clicked() {
                einst.audio.ausgang = None;
                geaendert = true;
                ui.close();
            }
            malen::menue_trenner(ui);
            for (name, p) in &paare {
                let an = !auto && g.ausgang.as_ref() == Some(p);
                if malen::menue_eintrag(ui, name, if an { malen::HAKEN } else { "" }, true).clicked() {
                    einst.audio.ausgang = Some(p.clone());
                    geaendert = true;
                    ui.close();
                }
            }
        });
        // Puffer
        let ms = |n: u32| theme::zahl(n as f64 * 1000.0 / g.abtastrate.max(1) as f64, 1);
        let hinweis = match einst.audio.puffer {
            Some(_) => format!("{} ms · gilt, solange OSYNTH läuft", ms(g.puffer)),
            None => format!("{} ms · Vorgabe von PipeWire", ms(g.puffer)),
        };
        let r = zeile_auswahl(ui, "Puffergröße", &g.puffer.to_string(), 76.0, &hinweis);
        egui::Popup::menu(&r).frame(malen::menue_rahmen()).gap(4.0).show(|ui| {
            ui.set_width(220.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            for n in PUFFER {
                let an = einst.audio.puffer == Some(n);
                if malen::menue_eintrag(ui, &format!("{n} Samples"), &if an { malen::HAKEN.to_string() } else { format!("{} ms", ms(n)) }, true).clicked() {
                    einst.audio.puffer = Some(n);
                    if let Some(e) = engine
                        && let Err(f) = e.puffer_setzen(n)
                    {
                        aktionen.push(Aktion::Fehler(f));
                    }
                    geaendert = true;
                    ui.close();
                }
            }
            malen::menue_trenner(ui);
            let an = einst.audio.puffer.is_none();
            let r = malen::menue_eintrag(ui, "Vorgabe von PipeWire", if an { malen::HAKEN } else { "" }, true).on_hover_text("Gilt ab dem nächsten Start von OSYNTH");
            if r.clicked() {
                einst.audio.puffer = None;
                geaendert = true;
                ui.close();
            }
        });
        let khz = theme::zahl(g.abtastrate as f64 / 1000.0, if g.abtastrate % 1000 == 0 { 0 } else { 1 });
        zeile_text(ui, "Abtastrate", &format!("{khz} kHz"), "vom Audio-Server (PipeWire)");
        // OSY-90: Leistungsprofil des Systems halten, solange OSYNTH läuft
        if let Some(an) = zeile_schalter(
            ui,
            "Leistungsprofil",
            einst.audio.leistungsprofil,
            "Hält das System auf „Leistung“, solange OSYNTH läuft: Der Prozessor taktet dann bei Audio-Last hoch, Plugins rechnen etwa doppelt so schnell. Nichts wird dauerhaft verstellt.",
            leistungsprofil,
        ) {
            einst.audio.leistungsprofil = an;
            geaendert = true;
        }
        trenner(ui);
        abschnitt(ui, "Eingabe");
        let mut geraete: Vec<&str> = Vec::new();
        for p in &g.audio_ein {
            if !geraete.contains(&p.geraet.as_str()) {
                geraete.push(&p.geraet);
            }
        }
        let jetzt = match &einst.audio.eingangsgeraet {
            None => "Wie Ausgang".to_string(),
            Some(x) => crate::eingangswahl::geraet_kurz(x).to_string(),
        };
        // bei „Wie Ausgang“ zeigen, welches Gerät das gerade ist (dort beginnt „Eingang 1“)
        let erstes = match (&einst.audio.eingangsgeraet, g.audio_ein.first()) {
            (None, Some(p)) => format!("= {}", crate::eingangswahl::geraet_kurz(&p.geraet)),
            _ => String::new(),
        };
        let r = zeile_auswahl(ui, "Eingangsgerät", &jetzt, 160.0, &erstes);
        egui::Popup::menu(&r).frame(malen::menue_rahmen()).gap(4.0).show(|ui| {
            ui.set_width(300.0);
            ui.spacing_mut().item_spacing.y = 0.0;
            if malen::menue_eintrag(ui, "Wie Ausgang", if einst.audio.eingangsgeraet.is_none() { malen::HAKEN } else { "" }, true).clicked() {
                einst.audio.eingangsgeraet = None;
                geaendert = true;
                ui.close();
            }
            malen::menue_trenner(ui);
            for x in &geraete {
                let an = einst.audio.eingangsgeraet.as_deref() == Some(*x);
                if malen::menue_eintrag(ui, crate::eingangswahl::geraet_kurz(x), if an { malen::HAKEN } else { "" }, true).on_hover_text(*x).clicked() {
                    einst.audio.eingangsgeraet = Some(x.to_string());
                    geaendert = true;
                    ui.close();
                }
            }
        });
    } else {
        let r = zeile_knopf(ui, "Audio-Server", "Nicht verbunden", "Neu verbinden");
        if r.clicked() {
            aktionen.push(Aktion::EngineNeuStarten);
        }
        zeile_text(ui, "Abtastrate", "–", "kommt vom Audio-Server (PipeWire)");
    }
    if geaendert && let Some(e) = engine {
        e.verkabelung_setzen(einst.verkabelung());
    }
    trenner(ui);
    abschnitt(ui, "Schutz");
    let k = einst.kopfhoerer();
    if let Some(neu) = zeile_kopfhoerer(ui, k) {
        einst.kopfhoerer_setzen(neu);
        if let Some(e) = engine {
            lautheit::kopfhoerer_setzen(ui.ctx(), e, neu);
        }
        geaendert = true;
    }
    let _ = status;
    if let Some(neu_db) = zeile_schutzgrenze(ui, einst.schutz_grenze_db()) {
        einst.schutz_grenze_setzen(neu_db);
        if let Some(e) = engine {
            e.befehl(Befehl::SchutzGrenze(neu_db));
        }
        geaendert = true;
    }
    geaendert
}

fn midi(ui: &mut Ui, einst: &mut Einstellungen, engine: Option<&Engine>, g: &Geraete, aktionen: &mut Vec<Aktion>) -> bool {
    let mut geaendert = false;
    abschnitt(ui, "Eingänge");
    if !g.verbunden {
        let r = zeile_knopf(ui, "Audio-Server", "Nicht verbunden", "Neu verbinden");
        if r.clicked() {
            aktionen.push(Aktion::EngineNeuStarten);
        }
        return false;
    }
    if g.midi_ein.is_empty() {
        zeile_text(ui, "", "Kein MIDI-Gerät gefunden", "");
    }
    for (p, _) in &g.midi_ein {
        // an/aus aus den Einstellungen (die Engine übernimmt sie beim Verkabeln)
        let an = &!einst.midi.aus.contains(&p.name);
        let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), ZEILE_H), Sense::hover());
        let name = if p.kanal.is_empty() { p.geraet.clone() } else { format!("{} · {}", p.geraet, p.kanal) };
        let sw = Rect::from_min_size(pos2(z.min.x, z.center().y - 8.0), vec2(30.0, 16.0));
        let resp = ui.interact(sw.expand(theme::abstand::XS), Id::unique(("osynth-e-midi", p.name.as_str())), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, *an, &name));
        widgets::kippschalter_zeichnen(ui.painter(), sw, theme::Zustand::von(&resp).an(*an));
        ui.painter().text(pos2(sw.max.x + theme::abstand::L, z.center().y), Align2::LEFT_CENTER, &name, theme::schrift(theme::FS_BASIS), if *an { theme::t() } else { theme::t_3() });
        if resp.clicked() {
            if *an {
                einst.midi.aus.push(p.name.clone());
            } else {
                einst.midi.aus.retain(|x| x != &p.name);
            }
            geaendert = true;
        }
    }
    trenner(ui);
    let r = ui.painter().layout(
        "Neue Geräte sind an. Welche Spur welchen Eingang hört, stellst du im Reiter „Geräte“ unter „Eingang“ ein.".into(),
        theme::schrift(theme::FS_TEXT),
        theme::t_3(),
        ui.available_width(),
    );
    let (z, _) = ui.allocate_exact_size(r.size() + vec2(0.0, theme::abstand::M), Sense::hover());
    ui.painter().galley(z.min + vec2(0.0, theme::abstand::XS), r, theme::t_3());
    if geaendert && let Some(e) = engine {
        e.verkabelung_setzen(einst.verkabelung());
    }
    geaendert
}

/// Wiedergabe-Ports als Stereopaare je Gerät: („Komplete Audio 6 MK2 · 1–2“, [L, R]).
pub fn ausgang_paare(g: &Geraete) -> Vec<(String, [String; 2])> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < g.audio_aus.len() {
        let geraet = &g.audio_aus[i].geraet;
        let n = g.audio_aus[i..].iter().take_while(|p| &p.geraet == geraet).count();
        let mut j = 0;
        while j + 1 < n {
            out.push((format!("{} · {}–{}", crate::eingangswahl::geraet_kurz(geraet), j + 1, j + 2), [g.audio_aus[i + j].name.clone(), g.audio_aus[i + j + 1].name.clone()]));
            j += 2;
        }
        i += n;
    }
    out
}

// ---------------------------------------------------------------------------
// Bausteine (Designsystem: flach, einheitliche Zustände und Abstände)
// ---------------------------------------------------------------------------

fn abschnitt(ui: &mut Ui, titel: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_M), Sense::hover());
    malen::abschnittstitel(ui.painter(), pos2(r.min.x, r.center().y + theme::abstand::XXS), Align2::LEFT_CENTER, titel);
}

fn trenner(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), theme::abstand::XL), Sense::hover());
    malen::hstrich(ui.painter(), r.min.x, r.max.x, r.center().y, theme::hair());
}

fn label(ui: &Ui, z: Rect, text: &str) {
    ui.painter().text(pos2(z.min.x, z.center().y), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_BASIS), theme::t_2());
}

fn hinweis(ui: &Ui, x: f32, max_x: f32, y: f32, text: &str) {
    if !text.is_empty() && max_x > x + 16.0 {
        widgets::text_gekuerzt(ui.painter(), Rect::from_min_max(pos2(x, y - 10.0), pos2(max_x, y + 10.0)), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_NEBEN), theme::t_3());
    }
}

fn zeile_text(ui: &mut Ui, name: &str, wert: &str, h: &str) {
    let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), ZEILE_H), Sense::hover());
    label(ui, z, name);
    let font = theme::schrift(theme::FS_BASIS);
    let max_b = z.max.x - z.min.x - LABEL_B;
    let galley = ui.painter().layout_no_wrap(wert.to_string(), font.clone(), theme::t());
    let r = if galley.size().x > max_b {
        widgets::text_gekuerzt(ui.painter(), Rect::from_x_y_ranges(z.min.x + LABEL_B..=z.max.x, z.y_range()), Align2::LEFT_CENTER, wert, font, theme::t());
        z
    } else {
        ui.painter().text(pos2(z.min.x + LABEL_B, z.center().y), Align2::LEFT_CENTER, wert, font, theme::t())
    };
    hinweis(ui, r.max.x + theme::abstand::M, z.max.x, z.center().y, h);
}

/// Zeile mit Auswahlfeld (Text + Pfeil); das Menü hängt der Aufrufer an die Antwort.
fn zeile_auswahl(ui: &mut Ui, name: &str, wert: &str, min_b: f32, h: &str) -> egui::Response {
    let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), ZEILE_H), Sense::hover());
    label(ui, z, name);
    let font = theme::schrift_medium(theme::FS_TEXT);
    let tb = widgets::textbreite(ui, wert, font.clone());
    let b = (tb + 2.0 * theme::abstand::L + theme::ICON_S + theme::abstand::S).max(min_b).min(z.max.x - z.min.x - LABEL_B);
    let ppp = ui.ctx().pixels_per_point();
    let feld = malen::px_rect(Rect::from_min_size(pos2(z.min.x + LABEL_B, z.center().y - theme::H_M / 2.0), vec2(b, theme::H_M)), ppp);
    let resp = ui.interact(feld, Id::unique(("osynth-e-auswahl", name)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, format!("{name}: {wert}")));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&resp).an(offen));
    let p = ui.painter();
    p.rect_filled(feld, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    widgets::text_gekuerzt(p, Rect::from_x_y_ranges(feld.min.x + theme::abstand::M..=feld.max.x - theme::abstand::XXL, feld.y_range()), Align2::LEFT_CENTER, wert, font, fg);
    malen::icon(p, malen::Icon::Chevron, pos2(feld.max.x - theme::abstand::L, feld.center().y), theme::ICON_S, if offen || resp.hovered() { theme::t() } else { theme::t_2() });
    hinweis(ui, feld.max.x + theme::abstand::M, z.max.x, z.center().y, h);
    resp
}

fn zeile_knopf(ui: &mut Ui, name: &str, wert: &str, knopf_text: &str) -> egui::Response {
    let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), ZEILE_H), Sense::hover());
    label(ui, z, name);
    let r = ui.painter().text(pos2(z.min.x + LABEL_B, z.center().y), Align2::LEFT_CENTER, wert, theme::schrift(theme::FS_BASIS), theme::t());
    let b = widgets::textbreite(ui, knopf_text, theme::schrift_medium(theme::FS_TEXT)) + 2.0 * theme::abstand::L;
    let kr = Rect::from_min_size(pos2(r.max.x + theme::abstand::L, z.center().y - theme::H_M / 2.0), vec2(b, theme::H_M));
    knopf(ui, kr, knopf_text, true, Id::unique(("osynth-e-knopf", name)))
}

fn knopf(ui: &mut Ui, r: Rect, text: &str, aktiv: bool, id: Id) -> egui::Response {
    let resp = ui.interact(r, id, if aktiv { Sense::click() } else { Sense::hover() });
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, aktiv, text));
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&resp).aus(!aktiv));
    let p = ui.painter();
    p.rect_filled(r, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    p.text(r.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_TEXT), fg);
    resp
}

fn knopf_akzent(ui: &mut Ui, r: Rect, text: &str, id: Id) -> egui::Response {
    let resp = ui.interact(r, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Akzent, theme::Zustand::von(&resp));
    let p = ui.painter();
    p.rect_filled(r, theme::ecke_m(), bg.unwrap_or(theme::akzent()));
    p.text(r.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_TEXT), fg);
    resp
}

/// Kleiner Text-Knopf ohne Fläche (erst beim Überfahren).
fn textknopf(ui: &mut Ui, r: Rect, text: &str, id: Id) -> egui::Response {
    let resp = ui.interact(r, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Still, theme::Zustand::von(&resp));
    if let Some(bg) = bg {
        ui.painter().rect_filled(r, theme::ecke_m(), bg);
    }
    ui.painter().text(r.center(), Align2::CENTER_CENTER, text, theme::schrift(theme::FS_NEBEN), fg);
    resp
}

/// Zeile mit einem Schalter und einem Hinweis dahinter. `Some(neu)`, wenn umgeschaltet wurde.
fn zeile_schalter(ui: &mut Ui, name: &str, an: bool, tipp: &str, h: &str) -> Option<bool> {
    let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), ZEILE_H), Sense::hover());
    label(ui, z, name);
    let sw = Rect::from_min_size(pos2(z.min.x + LABEL_B, z.center().y - 8.0), vec2(30.0, 16.0));
    let r = ui.interact(sw.expand(theme::abstand::XS), Id::unique(("osynth-e-schalter", name)), Sense::click()).on_hover_text(tipp);
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, an, name));
    widgets::kippschalter_zeichnen(ui.painter(), sw, theme::Zustand::von(&r).an(an));
    hinweis(ui, sw.max.x + theme::abstand::L, z.max.x, z.center().y, h);
    r.clicked().then_some(!an)
}

/// Kopfhörer: Schalter und Deckel (ziehen, Mausrad, Doppelklick = −12 dB wie im Mixer).
fn zeile_kopfhoerer(ui: &mut Ui, k: lautheit::Kopfhoerer) -> Option<lautheit::Kopfhoerer> {
    let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), ZEILE_H), Sense::hover());
    label(ui, z, "Kopfhörer");
    let mut neu = k;
    let sw = Rect::from_min_size(pos2(z.min.x + LABEL_B, z.center().y - 8.0), vec2(30.0, 16.0));
    let r = ui.interact(sw.expand(theme::abstand::XS), Id::unique("osynth-e-kopfhoerer"), Sense::click()).on_hover_text("Fester Lautstärkedeckel am Ausgang; unabhängig von der Schutzgrenze darunter");
    r.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, k.an, "Kopfhörer-Modus"));
    widgets::kippschalter_zeichnen(ui.painter(), sw, theme::Zustand::von(&r).an(k.an));
    if r.clicked() {
        neu.an = !k.an;
    }
    let text = format!("{} dB", widgets::db_zahl(k.deckel_db));
    // feste Breite für den breitesten Wert („−36,0 dB“), damit das Feld beim Ziehen nicht wackelt
    let b = (widgets::textbreite(ui, "−36,0 dB", theme::schrift_medium(theme::FS_TEXT)) + 2.0 * theme::abstand::L).round().max(80.0);
    let feld = Rect::from_min_size(pos2(sw.max.x + theme::abstand::L, z.center().y - theme::H_M / 2.0), vec2(b, theme::H_M));
    let r = ui.interact(feld, Id::unique("osynth-e-deckel"), Sense::click_and_drag()).on_hover_text("Lautstärkedeckel: ziehen oder Mausrad, Doppelklick: −12 dB");
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, format!("Lautstärkedeckel {text}")));
    if r.hovered() || r.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&r).an(r.dragged()).aus(!k.an));
    let p = ui.painter();
    p.rect_filled(feld, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    p.text(feld.center(), Align2::CENTER_CENTER, &text, theme::schrift_medium(theme::FS_TEXT), fg);
    if r.dragged() {
        let rid = Id::unique("osynth-e-deckel-roh");
        let mut roh: f64 = ui.ctx().data(|d| d.get_temp(rid)).unwrap_or(k.deckel_db);
        if r.drag_started() {
            roh = k.deckel_db;
        }
        let d = r.drag_delta();
        let fein = ui.input(|i| i.modifiers.shift);
        roh = (roh + ((d.x - d.y) as f64) * if fein { 0.025 } else { 0.125 }).clamp(KOPFHOERER_DECKEL_MIN_DB, KOPFHOERER_DECKEL_MAX_DB);
        ui.ctx().data_mut(|dd| dd.insert_temp(rid, roh));
        neu.deckel_db = lautheit::deckel_begrenzen(roh);
    }
    let rad = widgets::mausrad(ui, &r);
    if rad != 0.0 {
        neu.deckel_db = lautheit::deckel_begrenzen(k.deckel_db + rad.signum() as f64 * 0.5);
    }
    if r.double_clicked() {
        neu.deckel_db = KOPFHOERER_DECKEL_STANDARD_DB;
    }
    (neu != k).then_some(neu)
}

/// Ausgangsschutz-Grenze im Mix (Entscheidung 1.12.2026: Standard +18 dBFS, einstellbar 0…+36 dBFS).
/// Ziehen, Mausrad oder Doppelklick (+18 dBFS); NaN/Inf-Schutz und Einblendung bleiben fest.
fn zeile_schutzgrenze(ui: &mut Ui, grenze_db: f64) -> Option<f64> {
    let (z, _) = ui.allocate_exact_size(vec2(ui.available_width(), ZEILE_H), Sense::hover());
    label(ui, z, "Ausgangsschutz");
    let mut neu = grenze_db;
    let text = format!("{} dBFS", widgets::db_zahl(grenze_db));
    let b = (widgets::textbreite(ui, "+36,0 dBFS", theme::schrift_medium(theme::FS_TEXT)) + 2.0 * theme::abstand::L).round().max(96.0);
    let feld = Rect::from_min_size(pos2(z.min.x + LABEL_B, z.center().y - theme::H_M / 2.0), vec2(b, theme::H_M));
    let r = ui
        .interact(feld, Id::unique("osynth-e-schutzgrenze"), Sense::click_and_drag())
        .on_hover_text("Grenze des Ausgangsschutzes im Mix (0…+36 dBFS): ziehen oder Mausrad, Doppelklick: +18 dBFS.\nNaN/Inf-Schutz, Einblendung und Kopfhörer-Deckel bleiben immer aktiv.");
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::SpinButton, true, format!("Ausgangsschutz {text}")));
    if r.hovered() || r.dragged() {
        ui.ctx().set_cursor_icon(CursorIcon::ResizeVertical);
    }
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, theme::Zustand::von(&r).an(r.dragged()));
    let p = ui.painter();
    p.rect_filled(feld, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    p.text(feld.center(), Align2::CENTER_CENTER, &text, theme::schrift_medium(theme::FS_TEXT), fg);
    hinweis(ui, feld.max.x + theme::abstand::M, z.max.x, z.center().y, "Standard +18 dBFS · NaN/Inf immer geschützt");
    if r.dragged() {
        let rid = Id::unique("osynth-e-schutzgrenze-roh");
        let mut roh: f64 = ui.ctx().data(|d| d.get_temp(rid)).unwrap_or(grenze_db);
        if r.drag_started() {
            roh = grenze_db;
        }
        let d = r.drag_delta();
        let fein = ui.input(|i| i.modifiers.shift);
        roh = (roh + ((d.x - d.y) as f64) * if fein { 0.05 } else { 0.2 }).clamp(SCHUTZ_GRENZE_MIN_DB, SCHUTZ_GRENZE_MAX_DB);
        ui.ctx().data_mut(|dd| dd.insert_temp(rid, roh));
        neu = schutz_grenze_begrenzen(roh);
    }
    let rad = widgets::mausrad(ui, &r);
    if rad != 0.0 {
        let schritt = if ui.input(|i| i.modifiers.shift) { 0.5 } else { 1.0 };
        neu = schutz_grenze_begrenzen(grenze_db + rad.signum() as f64 * schritt);
    }
    if r.double_clicked() {
        neu = SCHUTZ_GRENZE_STANDARD_DB;
    }
    ((neu - grenze_db).abs() > 1e-9).then_some(neu)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ausgaenge_als_paare() {
        let g = crate::eingangswahl::beispiel_geraete();
        let p = ausgang_paare(&g);
        let namen: Vec<&str> = p.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(namen, ["Komplete Audio 6 MK2 · 1–2", "Komplete Audio 6 MK2 · 3–4", "Komplete Audio 6 MK2 · 5–6", "Internes Audio Pro · 1–2"]);
        assert_eq!(p[1].1[0], "Komplete Audio 6 MK2 Analog Stereo 1/2:playback_AUX0");
    }
}
