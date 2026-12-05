//! Inspektor wie in Logic Pro (OSY-119): feste Spalte ganz links (rechts neben der schmalen
//! 60-pt-Symbolleiste) mit optionalem Clip-Kopfbereich (Stumm, Loop, Transponieren) und zwei
//! Kanalzügen nebeneinander: links die gewählte Spur (bzw. Bus/Master), rechts ihr Ausgangsziel
//! oder — nach Klick auf einen Send im linken Kanalzug — dieser Send-Bus.
use crate::bearbeiten as b;
use crate::dotmatrix::{self, LedFarbe};
use crate::malen;
use crate::mixer::{self, KanalId};
use crate::theme;
use crate::widgets;
use crate::zustand::Auswahl;
use eframe::egui::{self, Align2, Id, Rect, Sense, Ui, pos2, vec2};
use osynth_engine::{Engine, Status};
use osynth_modell::{Ausgang, ClipInhalt, Projekt};

/// Gesamtbreite der Inspektor-Spalte (zwei volle Kanalzüge nebeneinander + Rahmen).
pub const BREITE: f32 = 204.0;

/// Zustand des Inspektors (offen/zu, gerade im rechten Kanalzug gezeigter Send-Bus).
#[derive(Clone, Debug)]
pub struct Inspektor {
    /// Spalte sichtbar (umschaltbar per freier Taste `B` oder Knopf in der Symbolleiste)
    pub offen: bool,
    /// Nach Klick auf einen Send im linken Kanalzug zeigt der rechte diesen Bus;
    /// `None` zeigt das Ausgangsziel (Summen-Stapel, Bus oder Master).
    pub send_bus: Option<String>,
    /// Zuletzt links gezeigter Kanal: Wechselt die Spur, springt der rechte Zug zurück aufs Ziel.
    letzter_links: Option<KanalId>,
    /// Clip-Abschnitt oben aufgeklappt
    pub clip_offen: bool,
}

impl Default for Inspektor {
    fn default() -> Self {
        Inspektor { offen: true, send_bus: None, letzter_links: None, clip_offen: true }
    }
}

/// Welchen Kanal zeigt der linke Kanalzug des Inspektors?
pub fn links_kanal(projekt: &Projekt, auswahl: &Auswahl) -> KanalId {
    KanalId::aus_auswahl(auswahl)
        .filter(|k| mixer::kanal(projekt, k).is_some())
        .or_else(|| projekt.spuren.first().map(|s| KanalId::Spur(s.id.clone())))
        .unwrap_or(KanalId::Master)
}

/// Welchen Kanal zeigt der rechte Kanalzug des Inspektors?
/// Bei aktivem Send-Klick (`send_bus`) diesen Bus (falls vorhanden), sonst das Ausgangsziel
/// von `links` (Summen-Stapel, Drum-Kit-Spur, Ziel-Bus oder Master). Beim Master `None`.
pub fn ziel_kanal(projekt: &Projekt, links: &KanalId, send_bus: Option<&str>) -> Option<KanalId> {
    if let Some(bus_id) = send_bus
        && projekt.bus(bus_id).is_some()
        && *links != KanalId::Bus(bus_id.to_string())
    {
        return Some(KanalId::Bus(bus_id.to_string()));
    }
    match links {
        KanalId::Spur(id) => {
            let s = projekt.spur(id)?;
            if let Some(eltern) = projekt.summen_eltern(s) {
                return Some(KanalId::Spur(eltern.id.clone()));
            }
            if s.ist_ordner_stapel() {
                return Some(KanalId::Master);
            }
            Some(ausgang_zu_kanal(projekt, &s.kanal.ausgang))
        }
        KanalId::KitZeile { spur, .. } => projekt.spur(spur).map(|_| KanalId::Spur(spur.clone())),
        KanalId::NebenAusgang { spur, ausgang } => {
            let na = projekt.neben_ausgang(spur, ausgang)?;
            Some(ausgang_zu_kanal(projekt, &na.kanal.ausgang))
        }
        KanalId::Bus(id) => {
            let b = projekt.bus(id)?;
            Some(ausgang_zu_kanal(projekt, &b.kanal.ausgang))
        }
        KanalId::Master => None,
    }
}

fn ausgang_zu_kanal(projekt: &Projekt, ausgang: &Ausgang) -> KanalId {
    match ausgang {
        Ausgang::Master => KanalId::Master,
        Ausgang::Bus(b) if projekt.bus(b).is_some() => KanalId::Bus(b.clone()),
        Ausgang::Bus(_) => KanalId::Master,
    }
}

impl Inspektor {
    /// Nach Projektwechsel Send-Auswahl zurücksetzen; Sichtbarkeit bleibt erhalten.
    pub fn projekt_zuruecksetzen(&mut self) {
        self.send_bus = None;
        self.letzter_links = None;
    }

    /// Inspektor in `rect` zeichnen (Panel in F-Optik).
    pub fn zeichnen(&mut self, ui: &mut Ui, rect: Rect, projekt: &mut Projekt, status: &Status, engine: Option<&Engine>, auswahl: &mut Auswahl) {
        let p = ui.painter().with_clip_rect(rect);
        let ppp = p.pixels_per_point();
        let lb = theme::linie(ppp);
        let rl = theme::RADIUS_L as u8;
        p.rect_filled(rect, theme::ecke_l(), theme::panel());
        let innen = rect.shrink(lb);

        // Kopfzeile (gleiche Höhe wie Arrangement-Werkzeugleiste & Seitenleiste)
        let kopf = Rect::from_min_size(innen.min, vec2(innen.width(), theme::WERKZEUG_H));
        p.rect_filled(kopf, egui::CornerRadius { nw: rl, ne: rl, sw: 0, se: 0 }, theme::head());
        malen::hstrich(&p, kopf.min.x, kopf.max.x, kopf.max.y - lb, theme::line());
        p.text(pos2(kopf.min.x + theme::abstand::L, kopf.center().y), Align2::LEFT_CENTER, "Inspektor", theme::schrift_semibold(theme::FS_BASIS), theme::t_hi());

        let links = links_kanal(projekt, auswahl);
        if self.letzter_links.as_ref() != Some(&links) {
            self.send_bus = None;
            self.letzter_links = Some(links.clone());
        }
        if let Some(ref b) = self.send_bus
            && projekt.bus(b).is_none()
        {
            self.send_bus = None;
        }

        // Wenn ein Send rechts angezeigt wird: dezenten „Send“-Hinweis mit Zurück-Klick in der Kopfzeile
        if let Some(ref sb) = self.send_bus.clone()
            && let Some(bus) = projekt.bus(sb)
        {
            let txt = format!("Send: {}", mixer::send_name(&bus.name));
            let tb = widgets::textbreite(ui, &txt, theme::schrift(theme::FS_KLEIN)) + theme::abstand::XL;
            let br = Rect::from_min_size(pos2((kopf.right() - tb - theme::abstand::M).max(kopf.left() + 80.0), kopf.center().y - theme::H_XS * 0.5), vec2(tb.min(kopf.width() - 88.0), theme::H_XS));
            let resp = ui.interact(br, Id::unique("inspektor-send-zurueck"), Sense::click());
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Inspektor Ausgang zeigen"));
            let z = theme::Zustand::von(&resp).an(true);
            p.rect_filled(br, theme::ecke_s(), if z.hover { theme::ctl_hover() } else { theme::ctl() });
            widgets::text_gekuerzt(&p, br.shrink2(vec2(theme::abstand::S, 0.0)), Align2::CENTER_CENTER, &txt, theme::schrift_medium(theme::FS_KLEIN), theme::akzent());
            if resp.on_hover_text("Klick zeigt wieder den Ausgangskanal").clicked() {
                self.send_bus = None;
            }
        }

        let mut y = kopf.max.y;

        // --- Eingelassener OLED-/Dot-Matrix-Statusstreifen des Inspektors (<SPUR> · LOOP · <ZIEL>)
        let dm_h = 26.0;
        let dm_r = Rect::from_min_size(pos2(innen.left() + theme::abstand::S, y + theme::abstand::XS), vec2(innen.width() - 2.0 * theme::abstand::S, dm_h - theme::abstand::S));
        let links_name = kanal_kurzname(projekt, &links, 9);
        let rechts_status = inspektor_matrix_rechts(projekt, &links, self.send_bus.as_deref(), auswahl);
        let rechts_farbe = if self.send_bus.is_some() { LedFarbe::Orange } else { LedFarbe::Weiss };
        dotmatrix::leiste(&p, ui.ctx(), dm_r, 1.7, &[(&links_name, LedFarbe::Orange)], &[(&rechts_status, rechts_farbe)]);
        y += dm_h;
        malen::hstrich(&p, innen.left(), innen.right(), y - lb, theme::hair());

        // --- Optionaler kompakter Clip-Bereich (wie Logic „Region“), wenn Clips markiert sind
        if !auswahl.clips.is_empty() && innen.height() >= 520.0 {
            y = self.clip_abschnitt(ui, Rect::from_min_max(pos2(innen.left(), y), innen.max), projekt, auswahl);
        }

        // --- Zwei Kanalzüge nebeneinander
        let zuege_r = Rect::from_min_max(pos2(innen.left(), y), innen.max);
        if zuege_r.height() < 120.0 {
            malen::panel_rand(&p, rect);
            return;
        }
        let Some(engine) = engine else {
            p.text(zuege_r.center(), Align2::CENTER_CENTER, "Ohne Audio-Engine", theme::schrift(theme::FS_NEBEN), theme::t_3());
            malen::panel_rand(&p, rect);
            return;
        };

        let halb = (zuege_r.width() * 0.5).floor();
        let links_r = Rect::from_min_size(zuege_r.min, vec2(halb, zuege_r.height()));
        let rechts_r = Rect::from_min_max(pos2(links_r.right(), zuege_r.top()), zuege_r.max);

        // Linker Kanalzug: gewählte Spur / Bus / Master
        let mut links_ui = ui.new_child(egui::UiBuilder::new().max_rect(links_r));
        links_ui.set_clip_rect(links_r.intersect(ui.clip_rect()));
        let antwort = mixer::einzel_kanalzug(
            &mut links_ui,
            links_r,
            &links,
            projekt,
            status,
            engine,
            auswahl,
            true,
            "inspektor-l",
            self.send_bus.as_deref(),
            false,
        );
        if let Some(bus) = antwort.send_geklickt {
            self.send_bus = Some(bus);
        } else if antwort.ausgang_geklickt {
            self.send_bus = None;
        }

        // Nach dem linken Kanalzug ggf. neues Ziel neu berechnen (z. B. nach Send-Klick oder Ausgangswechsel)
        let rechts = ziel_kanal(projekt, &links, self.send_bus.as_deref());
        if let Some(rk) = rechts {
            let mut rechts_ui = ui.new_child(egui::UiBuilder::new().max_rect(rechts_r));
            rechts_ui.set_clip_rect(rechts_r.intersect(ui.clip_rect()));
            let _ = mixer::einzel_kanalzug(&mut rechts_ui, rechts_r, &rk, projekt, status, engine, auswahl, false, "inspektor-r", None, true);
        } else {
            let rp = ui.painter().with_clip_rect(rechts_r);
            rp.rect_filled(rechts_r, 0.0, theme::panel());
            rp.text(rechts_r.center(), Align2::CENTER_CENTER, "Ausgang 1–2", theme::schrift(theme::FS_KLEIN), theme::t_3());
        }

        malen::panel_rand(&p, rect);
    }

    /// Kompakter Clip-Abschnitt oben im Inspektor (wie Logic „Region“): Stumm, Loop (OSY-122) und
    /// Transponieren (OSY-123) für alle gewählten Clips.
    fn clip_abschnitt(&mut self, ui: &mut Ui, bereich: Rect, projekt: &mut Projekt, auswahl: &Auswahl) -> f32 {
        let p = ui.painter().clone();
        let ppp = p.pixels_per_point();
        let lb = theme::linie(ppp);
        let kopf_h = theme::H_S;
        let kopf_r = Rect::from_min_size(bereich.min, vec2(bereich.width(), kopf_h));
        let kopf_resp = ui.interact(kopf_r, Id::unique("inspektor-clip-kopf"), Sense::click());
        p.rect_filled(kopf_r, 0.0, theme::head());
        let n = auswahl.clips.len();
        let titel = if n == 1 {
            b::clip(projekt, &auswahl.clips[0]).map(|c| format!("Clip: {}", c.name)).unwrap_or_else(|| "Clip".into())
        } else {
            format!("Region: {n} Clips")
        };
        let m = pos2(kopf_r.left() + theme::abstand::M + 3.5, kopf_r.center().y);
        let pts = if self.clip_offen {
            vec![pos2(m.x - 3.0, m.y - 1.5), pos2(m.x, m.y + 2.0), pos2(m.x + 3.0, m.y - 1.5)]
        } else {
            vec![pos2(m.x - 1.5, m.y - 3.0), pos2(m.x + 2.0, m.y), pos2(m.x - 1.5, m.y + 3.0)]
        };
        p.add(egui::Shape::line(pts, egui::Stroke::new(1.3, theme::t_3())));
        widgets::text_gekuerzt(
            &p,
            Rect::from_x_y_ranges(kopf_r.left() + 18.0..=kopf_r.right() - theme::abstand::M, kopf_r.y_range()),
            Align2::LEFT_CENTER,
            &titel,
            theme::schrift_medium(theme::FS_KLEIN),
            theme::t_2(),
        );
        if kopf_resp.clicked() {
            self.clip_offen = !self.clip_offen;
        }
        malen::hstrich(&p, kopf_r.left(), kopf_r.right(), kopf_r.bottom() - lb, theme::hair());
        if !self.clip_offen {
            return kopf_r.bottom();
        }

        // Zustand der gewählten Clips in einem Durchgang lesen (O(N) statt O(|Auswahl| × |Clips|))
        let mut alle_stumm = true;
        let mut alle_loop = true;
        let mut hat_audio = false;
        let mut alle_rev = true;
        let mut audio_ht: Option<f64> = None;
        let mut anzahl = 0usize;
        let gewaehlt: std::collections::HashSet<&str> = auswahl.clips.iter().map(String::as_str).collect();
        for c in projekt.spuren.iter().flat_map(|s| s.clips.iter()) {
            if !gewaehlt.contains(c.id.as_str()) {
                continue;
            }
            anzahl += 1;
            alle_stumm &= c.stumm;
            alle_loop &= b::clip_geloopt(c);
            if let ClipInhalt::Audio(a) = &c.inhalt {
                hat_audio = true;
                alle_rev &= a.rueckwaerts;
                audio_ht = match audio_ht {
                    None => Some(a.halbtoene),
                    Some(v) if (v - a.halbtoene).abs() < 0.01 => Some(v),
                    Some(_) => Some(f64::NAN),
                };
            }
        }
        if anzahl == 0 {
            return kopf_r.bottom();
        }

        let zeile_h = theme::H_XS;
        let pad = theme::abstand::M;
        let gap = theme::abstand::XS;
        let inhalt_h = pad + zeile_h + gap + zeile_h + pad;
        let box_r = Rect::from_min_size(pos2(bereich.left(), kopf_r.bottom()), vec2(bereich.width(), inhalt_h));
        p.rect_filled(box_r, 0.0, theme::panel());

        // Zeile 1: Stumm | Loop | Rückwärts (bei Audioclips, OSY-130)
        let y1 = box_r.top() + pad;
        let teile = if hat_audio { 3.0 } else { 2.0 };
        let hb = (box_r.width() - 2.0 * pad - (teile - 1.0) * gap) / teile;
        let stumm_r = Rect::from_min_size(pos2(box_r.left() + pad, y1), vec2(hb, zeile_h));
        let loop_r = Rect::from_min_size(pos2(stumm_r.right() + gap, y1), vec2(hb, zeile_h));
        if crate::eigen::bedien::schalter(ui, stumm_r, Id::unique("inspektor-clip-stumm"), "Stumm", "Inspektor Clip Stumm", alle_stumm).clicked() {
            let neu = !alle_stumm;
            for id in &auswahl.clips {
                if let Some(c) = b::clip_mut(projekt, id) {
                    c.stumm = neu;
                }
            }
        }
        if crate::eigen::bedien::schalter(ui, loop_r, Id::unique("inspektor-clip-loop"), "Loop", "Inspektor Clip Loop", alle_loop).clicked() {
            b::schleife_umschalten(projekt, &auswahl.clips);
        }
        if hat_audio {
            let rev_r = Rect::from_min_size(pos2(loop_r.right() + gap, y1), vec2(hb, zeile_h));
            if crate::eigen::bedien::schalter(ui, rev_r, Id::unique("inspektor-clip-rev"), "Rev", "Inspektor Clip Rückwärts", alle_rev).clicked() {
                b::clips_rueckwaerts_umschalten(projekt, &auswahl.clips);
            }
        }

        // Zeile 2: Transponieren (−12, −1, Anzeige, +1, +12)
        let y2 = y1 + zeile_h + gap;
        let transp_r = Rect::from_min_size(pos2(box_r.left() + pad, y2), vec2(box_r.width() - 2.0 * pad, zeile_h));
        let kn_b = 24.0;
        let mut x = transp_r.left();
        let label_r = Rect::from_min_size(pos2(x, y2), vec2(44.0, zeile_h));
        let transp_txt = match audio_ht {
            Some(v) if hat_audio && v.is_finite() => {
                let r = v.round() as i32;
                if r > 0 { format!("+{r} HT") } else { format!("{r} HT") }
            }
            Some(_) if hat_audio => "± HT".into(),
            _ => "Transp.".into(),
        };
        p.text(label_r.left_center(), Align2::LEFT_CENTER, transp_txt, theme::schrift(theme::FS_KLEIN), theme::t_3());
        x = label_r.right() + gap;
        let kn_b = ((transp_r.right() - x - 3.0 * gap) / 4.0).max(kn_b);
        for (lbl, hilfe, delta) in [
            ("−12", "Inspektor Oktave tiefer", -12),
            ("−1", "Inspektor Halbton tiefer", -1),
            ("+1", "Inspektor Halbton höher", 1),
            ("+12", "Inspektor Oktave höher", 12),
        ] {
            let kr = Rect::from_min_size(pos2(x, y2), vec2(kn_b, zeile_h));
            if crate::eigen::bedien::schalter(ui, kr, Id::unique(("inspektor-transp", delta)), lbl, hilfe, false).clicked() {
                b::clips_transponieren(projekt, &auswahl.clips, delta);
            }
            x += kn_b + gap;
        }

        malen::hstrich(&p, box_r.left(), box_r.right(), box_r.bottom() - lb, theme::line());
        box_r.bottom()
    }
}

fn kanal_kurzname(projekt: &Projekt, k: &KanalId, max_z: usize) -> String {
    let raw = match k {
        KanalId::Spur(id) => projekt.spur(id).map(|s| s.name.as_str()).unwrap_or("SPUR"),
        KanalId::KitZeile { spur, klang } => projekt.kit_klang(spur, klang).map(|k| k.name.as_str()).unwrap_or("KIT"),
        KanalId::NebenAusgang { spur, ausgang } => projekt
            .neben_ausgang(spur, ausgang)
            .map(|n| n.name.as_str())
            .unwrap_or("OUT"),
        KanalId::Bus(id) => projekt.bus(id).map(|b| b.name.as_str()).unwrap_or("BUS"),
        KanalId::Master => "MASTER",
    };
    raw.to_uppercase().chars().take(max_z).collect()
}

fn inspektor_matrix_rechts(projekt: &Projekt, links: &KanalId, send_bus: Option<&str>, auswahl: &Auswahl) -> String {
    if let Some(sb) = send_bus
        && let Some(bus) = projekt.bus(sb)
    {
        return format!("SND {}", mixer::send_name(&bus.name).to_uppercase().chars().take(5).collect::<String>());
    }
    if let Some(cid) = auswahl.clips.first()
        && let Some(c) = b::clip(projekt, cid)
    {
        let mut teile = Vec::new();
        if b::clip_geloopt(c) {
            teile.push("LOOP".to_string());
        }
        if let ClipInhalt::Audio(a) = &c.inhalt {
            if a.rueckwaerts {
                teile.push("REV".to_string());
            }
            if a.halbtoene.abs() >= 0.05 {
                let vz = if a.halbtoene > 0.0 { "+" } else { "" };
                teile.push(format!("{vz}{:.0}ST", a.halbtoene));
            }
        }
        if !teile.is_empty() {
            return teile.join(" · ");
        }
    }
    match ziel_kanal(projekt, links, None) {
        Some(KanalId::Master) => "→ MST".into(),
        Some(z) => format!("→ {}", kanal_kurzname(projekt, &z, 6)),
        None => "OUT 1-2".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::SpurArt;

    #[test]
    fn ziel_kanal_routing_und_send() {
        let mut p = Projekt::neu("T", 120.0);
        let s1 = p.spur_hinzufuegen("Bass", SpurArt::Audio).id.clone();
        let bus_grp = p.bus_hinzufuegen("Drums Bus").id.clone();
        let bus_hall = p.bus_hinzufuegen("Hall").id.clone();
        p.busse.iter_mut().find(|b| b.id == bus_hall).unwrap().ist_return = true;

        // Standard: Spur → Master
        assert_eq!(ziel_kanal(&p, &KanalId::Spur(s1.clone()), None), Some(KanalId::Master));
        // Spur auf Bus geleitet → zeigt Bus
        p.spur_mut(&s1).unwrap().kanal.ausgang = Ausgang::Bus(bus_grp.clone());
        assert_eq!(ziel_kanal(&p, &KanalId::Spur(s1.clone()), None), Some(KanalId::Bus(bus_grp.clone())));
        // Klick auf Send → zeigt Send-Bus statt Ausgang
        assert_eq!(ziel_kanal(&p, &KanalId::Spur(s1.clone()), Some(&bus_hall)), Some(KanalId::Bus(bus_hall.clone())));
        // Bus → Master
        assert_eq!(ziel_kanal(&p, &KanalId::Bus(bus_grp.clone()), None), Some(KanalId::Master));
        // Master → kein Ziel rechts
        assert_eq!(ziel_kanal(&p, &KanalId::Master, None), None);
    }
}
