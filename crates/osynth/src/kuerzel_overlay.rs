//! Übersicht aller Tastenkürzel als Overlay (OSY-93).
//!
//! Alle Einträge kommen live aus der änderbaren Belegung (`crate::kuerzel::belegung` und
//! `crate::kuerzel::AKTIONEN`) sowie der Werkzeugliste (`crate::arrangement::werkzeuge::MENUE`),
//! sodass die Übersicht auch nach Umbelegungen in den Einstellungen immer stimmt.
//!
//! Gestaltung nach Version F (`theme.rs`): flach, keine Verläufe oder Schatten, 1-px-Linien
//! mit `theme::snap`, Tastenkappen in `theme::ctl()` mit `theme::hair()`-Rand; geänderte Kürzel
//! tragen einen dezenten Bernstein-Rahmen.
//!
//! Bedien-Entscheidung (klar getrennt, leicht änderbar): Standardtaste ist `F1`
//! (`Taste::KuerzelUebersicht` in `tasten.rs`), außerdem Eintrag „Tastenkürzel …“ im Projektmenü.
use crate::aktion::Aktion;
use crate::arrangement::werkzeuge::{MENUE, Werkzeug};
use crate::einstellungen::Einstellungen;
use crate::einstellungen_dialog::Reiter;
use crate::kuerzel;
use crate::malen;
use crate::tasten::{Kuerzel, Taste};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Id, Key, Rect, Sense, Ui, pos2, vec2};
use std::collections::BTreeMap;

const BREITE_3: f32 = 1080.0;
const BREITE_2: f32 = 740.0;

/// Eine einzelne Zeile im Overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Eintrag {
    pub name: String,
    pub tasten: Vec<String>,
    pub geaendert: bool,
}

/// Eine benannte Gruppe von Einträgen im Overlay.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gruppe {
    pub name: String,
    pub eintraege: Vec<Eintrag>,
}

/// Gruppen aus der aktuellen Belegung + Werkzeugmenü bauen und optional nach `suche` filtern.
pub fn gruppen_bauen(belegung: &[Kuerzel], eigene: &BTreeMap<String, Vec<String>>, suche: &str) -> Vec<Gruppe> {
    let q = suche.trim().to_lowercase();
    let mut gruppen: Vec<Gruppe> = Vec::new();

    for a in kuerzel::alle_aktionen() {
        let gruppe_name = kuerzel::AKTIONEN.iter().find(|x| x.0 == a).map(|x| x.2).unwrap_or("Weitere");
        let aktion_name = kuerzel::name(a);
        let tasten: Vec<String> = kuerzel::von_aktion(belegung, a).into_iter().map(kuerzel::text_von).collect();
        let geaendert = kuerzel::geaendert(eigene, a);

        if !q.is_empty() {
            let passt = aktion_name.to_lowercase().contains(&q)
                || gruppe_name.to_lowercase().contains(&q)
                || tasten.iter().any(|t| t.to_lowercase().contains(&q));
            if !passt {
                continue;
            }
        }

        if let Some(g) = gruppen.iter_mut().find(|g| g.name == gruppe_name) {
            g.eintraege.push(Eintrag { name: aktion_name, tasten, geaendert });
        } else {
            gruppen.push(Gruppe {
                name: gruppe_name.to_string(),
                eintraege: vec![Eintrag { name: aktion_name, tasten, geaendert }],
            });
        }
    }

    // Werkzeugmenü (offen via T / Umschalt+T, OSY-92): Ziffern 1–9 + Buchstaben live aus MENUE
    let wz_gruppe = "Werkzeugmenü (offen)";
    let mut wz_eintraege = Vec::new();
    for w in MENUE {
        let mut tasten = Vec::new();
        if let Some(z) = w.ziffer() {
            tasten.push(z.to_string());
        }
        tasten.push(w.buchstabe().name().to_string());
        let name = w.name().to_string();
        if !q.is_empty() {
            let passt = name.to_lowercase().contains(&q)
                || wz_gruppe.to_lowercase().contains(&q)
                || tasten.iter().any(|t| t.to_lowercase().contains(&q));
            if !passt {
                continue;
            }
        }
        wz_eintraege.push(Eintrag { name, tasten, geaendert: false });
    }
    if !wz_eintraege.is_empty() {
        gruppen.push(Gruppe { name: wz_gruppe.to_string(), eintraege: wz_eintraege });
    }

    gruppen
}

/// Verteilt Gruppen ausgewogen nach Zeilenzahl auf `anzahl` Spalten (größte Gruppen zuerst).
fn spalten_aufteilen(gruppen: &[Gruppe], anzahl: usize) -> Vec<Vec<usize>> {
    let n = anzahl.max(1);
    let mut spalten: Vec<Vec<usize>> = (0..n).map(|_| Vec::new()).collect();
    let mut hoehen: Vec<usize> = vec![0; n];
    let mut ordnung: Vec<usize> = (0..gruppen.len()).collect();
    ordnung.sort_by(|&a, &b| gruppen[b].eintraege.len().cmp(&gruppen[a].eintraege.len()).then(a.cmp(&b)));
    for i in ordnung {
        let gewicht = gruppen[i].eintraege.len() + 2;
        let ziel = hoehen.iter().enumerate().min_by_key(|(_, h)| **h).map(|(idx, _)| idx).unwrap_or(0);
        spalten[ziel].push(i);
        hoehen[ziel] += gewicht;
    }
    for s in &mut spalten {
        s.sort();
    }
    spalten
}

#[derive(Default)]
pub struct KuerzelOverlay {
    pub offen: bool,
    suche: String,
    fokus_setzen: bool,
}

impl KuerzelOverlay {
    pub fn oeffnen(&mut self) {
        self.offen = true;
        self.suche.clear();
        self.fokus_setzen = false;
    }

    pub fn schliessen(&mut self) {
        self.offen = false;
        self.suche.clear();
        self.fokus_setzen = false;
    }

    pub fn umschalten(&mut self) {
        if self.offen {
            self.schliessen();
        } else {
            self.oeffnen();
        }
    }

    pub fn zeichnen(&mut self, ctx: &egui::Context, einst: &Einstellungen, aktionen: &mut Vec<Aktion>) {
        if !self.offen {
            return;
        }
        let belegung = kuerzel::belegung();
        let mut zu = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));

        // Umschalten mit dem eigenen Kürzel (z. B. F1) schließt wieder, solange nicht getippt wird
        if !zu && !ctx.text_edit_focused() {
            let eigene_tasten = kuerzel::von_aktion(&belegung, Taste::KuerzelUebersicht);
            let mut erneut = false;
            ctx.input_mut(|i| {
                i.events.retain(|e| {
                    let egui::Event::Key { key, pressed: true, modifiers, .. } = e else { return true };
                    let strg = modifiers.ctrl || modifiers.command;
                    if eigene_tasten.iter().any(|k| k.taste == *key && k.strg == strg && k.alt == modifiers.alt && k.umschalt == modifiers.shift) {
                        erneut = true;
                        false
                    } else {
                        true
                    }
                });
            });
            if erneut {
                zu = true;
            }
        }

        let bildschirm = ctx.content_rect();
        let drei_spalten = bildschirm.width() >= BREITE_3 + 80.0;
        let ziel_b = if drei_spalten { BREITE_3 } else { BREITE_2 };
        let breite = ziel_b.min((bildschirm.width() - 48.0).max(480.0));
        let inhalt_h = (bildschirm.height() - 160.0).clamp(320.0, 660.0);
        let gruppen = gruppen_bauen(&belegung, &einst.kuerzel, &self.suche);
        let eig_kuerzel_text = crate::tasten::text(Taste::KuerzelUebersicht);

        let antwort = egui::Modal::new(Id::unique("osynth-kuerzel-overlay"))
            .frame(malen::dialog_rahmen())
            .backdrop_color(theme::SCHLEIER)
            .show(ctx, |ui| {
                ui.set_width(breite);
                ui.spacing_mut().item_spacing = vec2(0.0, 0.0);

                // ---------------- Einheitliche Kopfzeile mit Suchfeld ----------------
                let (platz, geklickt_zu) = malen::dialog_kopf_mit_platz(ui, "Tastenkürzel", Some("Tastenkürzel schließen"));
                if geklickt_zu {
                    zu = true;
                }
                let suche_b = 224.0f32.min(platz.width()).max(120.0);
                let suche_rect = Rect::from_min_size(pos2(platz.max.x - suche_b, platz.center().y - theme::H_M / 2.0), vec2(suche_b, theme::H_M));
                let sr = malen::eingabefeld(ui, suche_rect, Id::unique("osynth-ko-suche"), &mut self.suche, "Suchen …", theme::schrift(theme::FS_TEXT), true);
                sr.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, "Tastenkürzel suchen"));
                if self.fokus_setzen {
                    sr.request_focus();
                    self.fokus_setzen = false;
                }

                // ---------------- Inhalt (zwei- oder dreispaltig) ----------------
                let (mitte, _) = ui.allocate_exact_size(vec2(breite, inhalt_h), Sense::hover());
                let innen = mitte.shrink2(vec2(theme::abstand::XL, theme::abstand::L));
                let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(innen).layout(egui::Layout::top_down(egui::Align::Min)));
                kind.set_clip_rect(innen.expand(theme::abstand::XXS));
                egui::ScrollArea::vertical().id_salt("osynth-ko-scroll").auto_shrink([false, false]).show(&mut kind, |ui| {
                    if gruppen.is_empty() {
                        ui.add_space(theme::abstand::XXXL);
                        ui.vertical_centered(|ui| {
                            ui.label(egui::RichText::new("Keine passenden Kürzel gefunden.").font(theme::schrift(theme::FS_BASIS)).color(theme::t_3()));
                        });
                        return;
                    }
                    let spalten_n = if drei_spalten && gruppen.len() >= 3 { 3 } else if gruppen.len() >= 2 { 2 } else { 1 };
                    let spalten = spalten_aufteilen(&gruppen, spalten_n);
                    let luecke = theme::abstand::XXL;
                    let spalte_b = ((ui.available_width() - luecke * (spalten_n.saturating_sub(1)) as f32) / spalten_n as f32).floor().max(180.0);
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = luecke;
                        for spalte in spalten {
                            ui.allocate_ui_with_layout(vec2(spalte_b, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                                for i in spalte {
                                    gruppe_zeichnen(ui, &gruppen[i], spalte_b);
                                }
                            });
                        }
                    });
                });

                // ---------------- Einheitliche Fußzeile ----------------
                let hinweis = if eig_kuerzel_text.is_empty() {
                    "Esc schließt · Eigene Belegungen in Bernstein".to_string()
                } else {
                    format!("Esc oder {eig_kuerzel_text} schließt · Eigene Belegungen in Bernstein")
                };
                malen::dialog_fuss(ui, Some(&hinweis), |ui| {
                    if malen::knopf(ui, "Kürzel ändern …", false).clicked() {
                        zu = true;
                        aktionen.push(Aktion::Einstellungen(Some(Reiter::Kuerzel)));
                    }
                });
            });

        if zu || antwort.should_close() {
            self.schliessen();
        }
    }
}

fn gruppe_zeichnen(ui: &mut Ui, g: &Gruppe, breite: f32) {
    let (kopf, _) = ui.allocate_exact_size(vec2(breite, theme::H_S), Sense::hover());
    let p = ui.painter();
    let ppp = p.pixels_per_point();
    malen::abschnittstitel(p, pos2(kopf.min.x, kopf.center().y), Align2::LEFT_CENTER, &g.name);
    malen::hstrich(p, kopf.min.x, kopf.max.x, kopf.max.y - theme::linie(ppp), theme::hair());
    ui.add_space(theme::abstand::XS);

    for e in &g.eintraege {
        let (r, resp) = ui.allocate_exact_size(vec2(breite, theme::H_M), Sense::hover());
        let tasten_label = if e.tasten.is_empty() { "–".to_string() } else { e.tasten.join(" · ") };
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, format!("{}: {tasten_label}", e.name)));
        let p = ui.painter();

        // Tastenkappen rechtsbündig
        let mut rx = r.max.x;
        if e.tasten.is_empty() {
            p.text(pos2(rx - theme::abstand::XS, r.center().y), Align2::RIGHT_CENTER, "–", theme::schrift(theme::FS_TEXT), theme::t_3());
            rx -= theme::H_XS;
        } else {
            for (idx, t) in e.tasten.iter().rev().enumerate() {
                if idx > 0 {
                    rx -= theme::abstand::XS;
                }
                let kr = malen::taste_chip(p, pos2(rx, r.center().y), t, e.geaendert);
                rx = kr.min.x;
            }
        }

        // Aktionsname links (sauber mit Auslassungspunkten gekürzt)
        let name_rect = Rect::from_min_max(r.min, pos2((rx - theme::abstand::M).max(r.min.x + 60.0), r.max.y));
        widgets::text_gekuerzt(p, name_rect, Align2::LEFT_CENTER, &e.name, theme::schrift(theme::FS_TEXT), theme::t());
    }
    ui.add_space(theme::abstand::L);
}

/// Hilfsfunktion für Tests: alle Werkzeug-Kurztexte (Ziffer + Buchstabe).
pub fn werkzeug_kurztexte() -> Vec<(Werkzeug, Option<u8>, String)> {
    MENUE.iter().map(|&w| (w, w.ziffer(), w.buchstabe().name().to_string())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlay_spiegelt_geaenderte_belegung_und_filtert() {
        let mut eigene = BTreeMap::new();
        kuerzel::belegen(&mut eigene, Taste::Export, kuerzel::Kombination { taste: Key::E, strg: true, alt: false, umschalt: true });
        let belegung = kuerzel::berechnen(&eigene);

        let alle = gruppen_bauen(&belegung, &eigene, "");
        let projekt = alle.iter().find(|g| g.name == "Projekt").expect("Gruppe Projekt");
        let exp = projekt.eintraege.iter().find(|e| e.name.to_lowercase().contains("exportieren")).expect("Export-Eintrag");
        assert_eq!(exp.tasten, vec!["Strg+Umschalt+E"]);
        assert!(exp.geaendert);

        // Werkzeugmenü-Gruppe enthält Ziffern 1–9
        let wz = alle.iter().find(|g| g.name.starts_with("Werkzeugmenü")).expect("Werkzeugmenü-Gruppe");
        assert_eq!(wz.eintraege.len(), MENUE.len());
        assert_eq!(wz.eintraege[0].tasten, vec!["1", "T"]);
        assert_eq!(wz.eintraege[8].tasten, vec!["9", "U"]);
        assert_eq!(wz.eintraege[10].tasten, vec!["R"]);

        // Suche nach Taste findet genau den geänderten Eintrag
        let gefiltert = gruppen_bauen(&belegung, &eigene, "strg+umschalt+e");
        assert_eq!(gefiltert.len(), 1);
        assert_eq!(gefiltert[0].eintraege.len(), 1);
        assert!(gefiltert[0].eintraege[0].name.to_lowercase().contains("exportieren"));
    }
}
