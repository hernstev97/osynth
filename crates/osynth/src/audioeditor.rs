//! Audio-Editor im unteren Reiter „Editor“ (Stevens Entscheidung vom 27.11., wie Logics
//! Audio-Spur-Editor): Wellenform des Clips auf der Zeitachse und eine Leiste mit
//! Stretch-Modus (Rhythmisch/Tonal), Halbtönen, Originaltempo und „folgt Tempo“.
//! Mit dem Schalter „Flex“ (OSY-55) zeigt der Clip Transienten und Flex-Marker, die sich
//! direkt setzen und ziehen lassen (Logic: Flex im Audio-Spur-Editor), siehe `flex.rs`.
use crate::aktion::Aktion;
use crate::arrangement::{clip_farben, wellenform_zeichnen};
use crate::bearbeiten as b;
use crate::malen::{self, GrpArt, Segment};
use crate::pianoroll::{LINEAL_H, editor_lineal, editor_raster};
use crate::raster::{RasterWahl, Zeitachse};
use crate::theme;
use crate::wellenform::Wellenformen;
use eframe::egui::{self, Align2, CursorIcon, Id, Rect, Sense, pos2, vec2};
use osynth_engine::{Befehl, Status};
use osynth_modell::{ClipInhalt, Projekt, SampleVerweis, StretchModus};
use std::path::PathBuf;

pub struct AudioEditor {
    pub achse: Zeitachse,
    angepasst_fuer: Option<String>,
    zieh_rest: f32,
    /// Raster für Flex-Marker (OSY-55): wie Logics Editor-Raster, Standard 1/16
    pub raster: RasterWahl,
    /// Fläche beim letzten Zeichnen (für Tests und Vorschaubilder)
    pub letzte_flaeche: Rect,
}

impl Default for AudioEditor {
    fn default() -> Self {
        AudioEditor { achse: Zeitachse { px_pro_schlag: 40.0, links: 0.0 }, angepasst_fuer: None, zieh_rest: 0.0, raster: RasterWahl::default(), letzte_flaeche: Rect::NOTHING }
    }
}

/// Ziehbarer Zahlenwert in einer Knopfgruppe („Halbtöne −2“) mit fester Mindestbreite, damit
/// die Leiste beim Ziehen nie springt. Liefert die Änderung in Schritten seit dem letzten Bild.
fn ziehwert(ui: &mut egui::Ui, id: Id, links: egui::Pos2, etikett: &str, wert: &str, min_b: f32, rest: &mut f32, px_pro_schritt: f32) -> (i32, egui::Response, Rect) {
    let seg = Segment { text: Some(wert.to_string()), klein: Some(etikett.to_string()), min_b: Some(min_b), ..Default::default() };
    let (rs, r) = malen::grp(ui, id, links, GrpArt::Klein, &[seg]);
    let resp = rs[0].clone().interact(Sense::click_and_drag()).on_hover_cursor(CursorIcon::ResizeVertical);
    let mut schritte = 0;
    if resp.drag_started() {
        *rest = 0.0;
    }
    if resp.dragged() {
        let dy = resp.drag_delta().y;
        if dy.is_finite() && px_pro_schritt.is_finite() && px_pro_schritt > 0.0 {
            if !rest.is_finite() {
                *rest = 0.0;
            }
            *rest -= dy;
            let n = (*rest / px_pro_schritt).trunc().clamp(-1000.0, 1000.0) as i32;
            if n != 0 {
                *rest -= n as f32 * px_pro_schritt;
                schritte += n;
            }
        }
    }
    (schritte, resp, r)
}

impl AudioEditor {
    /// `auswahl` = gewählte Clips im Arrangement: die Clip-Lautstärke ändert alle relativ (OSY-10).
    pub fn kopfleiste(&mut self, ui: &mut egui::Ui, r: Rect, p: &mut Projekt, clip_id: &str, auswahl: &[String]) {
        let Some((si, ci)) = b::clip_finden(p, clip_id) else { return };
        // „Projekttempo“ für diesen Clip: das Tempo der Karte an seinem Anfang (OSY-23)
        let tempo = b::tempo_bei(p, p.spuren[si].clips[ci].position);
        let spur_name = p.spuren[si].name.clone();
        let spur_farbe = p.spuren[si].farbe;
        let clip_name = p.spuren[si].clips[ci].name.clone();
        let clip_farbe = p.spuren[si].clips[ci].farbe;
        let datei = match &p.spuren[si].clips[ci].inhalt {
            ClipInhalt::Audio(a) => a.sample.datei.clone(),
            _ => return,
        };
        let pa = ui.painter().with_clip_rect(r);
        let ppp = ui.ctx().pixels_per_point();
        let cy = r.center().y;
        // Leiste rechts: Flex | Lautstärke · Stretch: Modus | Halbtöne | Originaltempo | folgt Tempo
        let c = &mut p.spuren[si].clips[ci];
        let ClipInhalt::Audio(a) = &mut c.inhalt else { return };
        let folgt = Segment::text("folgt Tempo").an(a.folgt_tempo && a.quell_tempo.is_some()).tipp("Clip folgt dem Projekttempo (braucht das Originaltempo)");
        let mut x = r.max.x - malen::grp_breite(&pa, GrpArt::Klein, std::slice::from_ref(&folgt));
        let (rs, _) = malen::grp(ui, Id::unique("ae-folgt"), pos2(x, cy), GrpArt::Klein, &[folgt]);
        if rs[0].clicked() {
            a.folgt_tempo = !a.folgt_tempo;
            if a.folgt_tempo && a.quell_tempo.is_none() {
                a.quell_tempo = Some(tempo);
            }
        }
        // Originaltempo (feste Breite für „120,00“, damit beim Ziehen nichts wackelt)
        let qt = match a.quell_tempo {
            Some(q) => theme::zahl(q, if q.fract() == 0.0 { 0 } else { 2 }),
            None => "–".into(),
        };
        let qt_probe = Segment { text: Some("120,00".into()), klein: Some("Originaltempo".into()), ..Default::default() };
        let qt_b = malen::grp_breite(&pa, GrpArt::Klein, std::slice::from_ref(&qt_probe));
        x -= theme::abstand::M + qt_b;
        let (d, resp, _) = ziehwert(ui, Id::unique("ae-tempo"), pos2(x, cy), "Originaltempo", &qt, qt_b, &mut self.zieh_rest, 3.0);
        if d != 0 {
            let fein = ui.input(|i| i.modifiers.shift);
            let q = a.quell_tempo.unwrap_or(tempo) + d as f64 * if fein { 0.1 } else { 1.0 };
            a.quell_tempo = Some((q * 100.0).round().clamp(2000.0, 40000.0) / 100.0);
        }
        resp.on_hover_text("Ziehen: ändern (Umschalt fein), Doppelklick: auf Projekttempo setzen").double_clicked().then(|| a.quell_tempo = Some(tempo));
        // Halbtöne (feste Breite für „−24“, damit beim Ziehen nichts wackelt)
        let ht = if a.halbtoene == 0.0 { "0".to_string() } else if a.halbtoene > 0.0 { format!("+{}", theme::zahl(a.halbtoene, 0)) } else { theme::zahl(a.halbtoene, 0) };
        let ht_probe = Segment { text: Some("−24".into()), klein: Some("Halbtöne".into()), ..Default::default() };
        let ht_b = malen::grp_breite(&pa, GrpArt::Klein, std::slice::from_ref(&ht_probe));
        x -= theme::abstand::M + ht_b;
        let (d, resp, _) = ziehwert(ui, Id::unique("ae-ht"), pos2(x, cy), "Halbtöne", &ht, ht_b, &mut self.zieh_rest, 6.0);
        if d != 0 {
            // beide Modi können transponieren (Entscheidung 21), der Modus bleibt
            a.halbtoene = (a.halbtoene + d as f64).clamp(-24.0, 24.0);
        }
        if resp.on_hover_text("Ziehen: Halbtöne, Doppelklick: 0").double_clicked() {
            a.halbtoene = 0.0;
        }
        // Modus
        let segs = [
            Segment::text("Rhythmisch").an(a.modus == StretchModus::Rhythmisch).tipp("Signalsmith Stretch: Drums und Perkussives"),
            Segment::text("Tonal").an(a.modus == StretchModus::Tonal).tipp("Rubber Band R3: Melodisches und jede Tonhöhenänderung"),
        ];
        x -= theme::abstand::M + malen::grp_breite(&pa, GrpArt::Klein, &segs);
        let (rs, _) = malen::grp(ui, Id::unique("ae-modus"), pos2(x, cy), GrpArt::Klein, &segs);
        if rs[0].clicked() {
            a.modus = StretchModus::Rhythmisch;
        }
        if rs[1].clicked() {
            a.modus = StretchModus::Tonal;
        }
        x -= theme::abstand::S;
        let st = pa.text(pos2(x, cy), Align2::RIGHT_CENTER, "Stretch", theme::schrift(theme::FS_TEXT), theme::t_3());
        x = st.min.x - theme::abstand::L;
        let x = self.pegel_feld(ui, &pa, x, cy, p, clip_id, auswahl);
        let x = flex_schalter(ui, &pa, x - theme::abstand::M, cy, p, clip_id);
        let rechts_kante = rueckwaerts_schalter(ui, &pa, x - theme::abstand::M, cy, p, clip_id);

        // Links: Farbpunkt, Clipname, Spur und Dateiname (sauber gekürzt vor den Werkzeugen)
        let fp = Rect::from_center_size(pos2(r.min.x + theme::abstand::S, cy), vec2(theme::ICON_S, theme::ICON_S));
        let fresp = ui.interact(fp.expand(theme::abstand::XS), Id::unique(("ae-clip-farbe", clip_id)), Sense::click()).on_hover_text("Clip-Farbe wählen");
        fresp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Clip-Farbe"));
        pa.rect_filled(fp, theme::ecke_s(), theme::spurfarbe(clip_farbe.unwrap_or(spur_farbe)));
        if fresp.hovered() {
            pa.rect_stroke(fp.expand(1.0), theme::ecke_m(), theme::strich(ppp, theme::t_hi()), egui::StrokeKind::Middle);
        }
        egui::Popup::menu(&fresp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside).show(|ui| {
            malen::menue_titel(ui, "Clip-Farbe");
            if let Some(neu) = crate::widgets::clip_farbwahl(ui, clip_farbe, spur_farbe) {
                if let Some(c) = b::clip_mut(p, clip_id) {
                    c.farbe = neu;
                }
                ui.close();
            }
        });
        let tx = fp.max.x + theme::abstand::M;
        let text_ende = (rechts_kante - theme::abstand::L).max(tx);
        if text_ende > tx + 16.0 {
            let nb = crate::widgets::text_gekuerzt(&pa, Rect::from_x_y_ranges(tx..=text_ende, r.min.y..=r.max.y), Align2::LEFT_CENTER, &clip_name, theme::schrift_semibold(theme::FS_BASIS), theme::t_hi());
            if tx + nb + 16.0 < text_ende {
                crate::widgets::text_gekuerzt(
                    &pa,
                    Rect::from_x_y_ranges(tx + nb..=text_ende, r.min.y..=r.max.y),
                    Align2::LEFT_CENTER,
                    &format!(" · {spur_name} · {datei}"),
                    theme::schrift(theme::FS_BASIS),
                    theme::t_2(),
                );
            }
        }
    }

    /// Clip-Lautstärke (OSY-10) als ziehbarer Wert wie Halbtöne: senkrecht ziehen 0,5 dB je
    /// Schritt (Umschalt 0,1 dB), Doppelklick 0 dB. Wirkt relativ auf alle gewählten Audioclips.
    /// Liefert den linken Rand des Feldes.
    #[allow(clippy::too_many_arguments)]
    fn pegel_feld(&mut self, ui: &mut egui::Ui, pa: &egui::Painter, rechts: f32, cy: f32, p: &mut Projekt, clip_id: &str, auswahl: &[String]) -> f32 {
        let Some(ClipInhalt::Audio(a)) = b::clip(p, clip_id).map(|c| &c.inhalt) else { return rechts };
        let text = crate::clipgriffe::pegel_text(a.pegel_db);
        // feste Breite (wie „−60,0 dB“), damit die Leiste beim Ziehen nicht springt
        let probe = Segment { text: Some("−60,0 dB".into()), klein: Some("Lautstärke".into()), ..Default::default() };
        let b = malen::grp_breite(pa, GrpArt::Klein, std::slice::from_ref(&probe));
        let x = rechts - b;
        let (d, resp, _) = ziehwert(ui, Id::unique("ae-pegel"), pos2(x, cy), "Lautstärke", &text, b, &mut self.zieh_rest, 2.0);
        let mut ids: Vec<String> = auswahl.to_vec();
        if !ids.iter().any(|i| i == clip_id) {
            ids = vec![clip_id.to_string()];
        }
        if d != 0 {
            let fein = ui.input(|i| i.modifiers.shift);
            b::pegel_relativ(p, &b::pegel_ausgang(p, &ids), d as f64 * if fein { 0.1 } else { 0.5 });
        }
        if resp.on_hover_text("Clip-Lautstärke: ziehen (Umschalt fein), Doppelklick 0 dB. Gilt für alle gewählten Clips").double_clicked() {
            let null: Vec<(String, f64)> = b::pegel_ausgang(p, &ids).into_iter().map(|(i, _)| (i, 0.0)).collect();
            b::pegel_relativ(p, &null, 0.0);
        }
        x
    }

    /// Lage des Clips (Position, Länge in Schlägen) in der Editorfläche `rect` (mit Lineal).
    pub fn clip_rect(&self, rect: Rect, position: f64, laenge: f64) -> Rect {
        let flaeche = Rect::from_min_max(pos2(rect.min.x, rect.min.y + LINEAL_H), rect.max);
        Rect::from_min_max(
            pos2(flaeche.min.x + self.achse.x(position), flaeche.min.y + 10.0),
            pos2(flaeche.min.x + self.achse.x(position + laenge), flaeche.max.y - 10.0),
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn zeichnen(
        &mut self,
        ui: &mut egui::Ui,
        rect: Rect,
        p: &mut Projekt,
        st: &Status,
        clip_id: &str,
        wellen: &mut Wellenformen,
        sample_pfad: &dyn Fn(&SampleVerweis) -> PathBuf,
        aktionen: &mut Vec<Aktion>,
    ) {
        let Some((si, ci)) = b::clip_finden(p, clip_id) else { return };
        self.letzte_flaeche = rect;
        let zk = p.zeitkarte();
        let t = &zk;
        // Tempo an der Stelle des Clips (OSY-23)
        let tempo = zk.tempo_bei(p.spuren[si].clips[ci].position.max(0.0));
        let pa = ui.painter().with_clip_rect(rect);
        let lineal_r = Rect::from_min_size(rect.min, vec2(rect.width(), LINEAL_H));
        let flaeche = Rect::from_min_max(pos2(rect.min.x, lineal_r.max.y), rect.max);
        let c = p.spuren[si].clips[ci].clone();
        let farbe = theme::spurfarbe(c.farbe.unwrap_or(p.spuren[si].farbe));
        if self.angepasst_fuer.as_deref() != Some(clip_id) && flaeche.width() > 50.0 {
            self.achse.px_pro_schlag = ((flaeche.width() - 40.0) as f64 / c.laenge.max(1.0)).clamp(2.0, 400.0);
            self.achse.links = (c.position - 0.02 * c.laenge).max(0.0);
            self.angepasst_fuer = Some(clip_id.to_string());
        }
        if let Some(m) = ui.ctx().pointer_hover_pos()
            && rect.contains(m)
            && ui.ui_contains_pointer()
        {
            let (scroll, zoom, mods) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers));
            let anker = m.x - flaeche.min.x;
            if zoom != 1.0 {
                self.achse.zoomen(zoom as f64, anker);
            } else if mods.ctrl || mods.command {
                if scroll.y != 0.0 {
                    self.achse.zoomen((scroll.y as f64 / 200.0).exp(), anker);
                }
            } else {
                let dx = scroll.x + scroll.y;
                self.achse.links = (self.achse.links - dx as f64 / self.achse.px_pro_schlag).max(0.0);
            }
        }
        pa.rect_filled(flaeche, 0.0, theme::panel());
        editor_raster(&pa.with_clip_rect(flaeche), flaeche, &self.achse, t);
        let cr = self.clip_rect(rect, c.position, c.laenge);
        let (kopf_f, koerper_f, inhalt_f) = clip_farben(farbe, c.stumm);
        let cp = pa.with_clip_rect(flaeche);
        cp.rect_filled(cr, theme::ecke_s(), koerper_f.gamma_multiply(0.75));
        cp.rect_filled(Rect::from_min_size(cr.min, vec2(cr.width(), 2.0)), 0.0, kopf_f);
        if let ClipInhalt::Audio(a) = &c.inhalt {
            let pfad = || sample_pfad(&a.sample);
            match wellen.holen(&a.sample.inhalt, pfad, ui.ctx()) {
                Some(u) => {
                    wellenform_zeichnen(&cp, cr, cr.intersect(flaeche), &c, a, &u, self.achse.px_pro_schlag, &zk, inhalt_f);
                    // Loop-Grenzen und Blenden wie im Arrangement (OSY-10/11)
                    crate::clipgriffe::ueberlagerung_mit_kopf(&cp.with_clip_rect(cr.intersect(flaeche)), cr, &c, self.achse.px_pro_schlag, 2.0);
                    // Sample-Länge und Dehnung als Text
                    let faktor = a.zeitfaktor(tempo);
                    let rev_zusatz = if a.rueckwaerts { " · Rückwärts" } else { "" };
                    let info = format!(
                        "{} s · {} kHz · Dehnung {} %{rev_zusatz}",
                        theme::zahl(u.dauer_s(), 2),
                        theme::zahl(u.abtastrate as f64 / 1000.0, 1),
                        theme::zahl(faktor * 100.0, 1)
                    );
                    cp.text(pos2(flaeche.max.x - theme::abstand::L, flaeche.max.y - theme::abstand::XS), Align2::RIGHT_BOTTOM, info, theme::schrift(theme::FS_NEBEN), theme::t_3());
                }
                None => {
                    let text = wellen.fehler(&a.sample.inhalt).map(|e| format!("Wellenform fehlt: {e}")).unwrap_or_else(|| "Wellenform wird berechnet …".into());
                    cp.text(cr.center(), Align2::CENTER_CENTER, text, theme::schrift(theme::FS_TEXT), theme::t_2());
                }
            }
        }
        malen::hlinie(&cp, flaeche.min.x, flaeche.max.x, cr.center().y, theme::deckend(theme::WEISS, 0.07));
        editor_lineal(&pa, lineal_r, &self.achse, t, Some((c.position, c.position + c.laenge, farbe)));
        let resp = ui.interact(rect, Id::unique("ae-flaeche"), Sense::click_and_drag());
        if (resp.clicked() || resp.dragged())
            && let Some(m) = resp.interact_pointer_pos()
        {
            aktionen.push(Aktion::Engine(Befehl::Springen(self.achse.schlag(m.x - flaeche.min.x).max(0.0))));
        }
        // Flex (OSY-55): Marker im Clip setzen und ziehen. Liegt über der Fläche, ein Klick in
        // den Clip springt dann nicht, sondern legt Marker an (wie Logic mit Flex an).
        if let ClipInhalt::Audio(a) = &c.inhalt
            && a.flex
        {
            let mut kind = ui.new_child(egui::UiBuilder::new().max_rect(flaeche));
            kind.set_clip_rect(flaeche.intersect(ui.clip_rect()));
            let d = crate::flex::FlexDaten { clip: &c, tempo, takte: &zk, px_pro_schlag: self.achse.px_pro_schlag, raster: self.raster, sample_pfad };
            if let Some(aend) = crate::flex::bedienen(&mut kind, cr, &d)
                && let ClipInhalt::Audio(a) = &mut p.spuren[si].clips[ci].inhalt
            {
                aend.anwenden(a);
            }
        }
        let px_ph = flaeche.min.x + self.achse.x(st.position);
        if px_ph >= rect.min.x && px_ph <= rect.max.x {
            malen::vstrich(&pa, px_ph, rect.min.y, rect.max.y, theme::t_hi());
        }
    }
}

/// Schalter „Flex“ in der Leiste (OSY-55), links neben der Lautstärke. Logic: Flex an/aus im
/// Audio-Spur-Editor; der Modus (Rhythmisch/Tonal) bleibt der Stretch-Modus des Clips.
fn flex_schalter(ui: &mut egui::Ui, pa: &egui::Painter, rechts: f32, cy: f32, p: &mut Projekt, clip_id: &str) -> f32 {
    let Some(ClipInhalt::Audio(a)) = b::clip_mut(p, clip_id).map(|c| &mut c.inhalt) else { return rechts };
    let seg = Segment::text("Flex").an(a.flex).tipp("Flex Time: Marker an Transienten setzen und ziehen (obere Hälfte mit Ankern, untere einzeln, Doppelklick entfernt)");
    let x = rechts - malen::grp_breite(pa, GrpArt::Klein, std::slice::from_ref(&seg));
    let (rs, _) = malen::grp(ui, Id::unique("ae-flex"), pos2(x, cy), GrpArt::Klein, &[seg]);
    if rs[0].clicked() {
        a.flex = !a.flex;
    }
    x
}

/// Schalter „Rückwärts“ in der Leiste (OSY-130), links neben „Flex“.
fn rueckwaerts_schalter(ui: &mut egui::Ui, pa: &egui::Painter, rechts: f32, cy: f32, p: &mut Projekt, clip_id: &str) -> f32 {
    let Some(ClipInhalt::Audio(a)) = b::clip_mut(p, clip_id).map(|c| &mut c.inhalt) else { return rechts };
    let seg = Segment::text("Rückwärts").an(a.rueckwaerts).tipp("Audio-Clip nicht-destruktiv rückwärts abspielen");
    let x = rechts - malen::grp_breite(pa, GrpArt::Klein, std::slice::from_ref(&seg));
    let (rs, _) = malen::grp(ui, Id::unique("ae-rueckwaerts"), pos2(x, cy), GrpArt::Klein, &[seg]);
    if rs[0].clicked() {
        a.rueckwaerts = !a.rueckwaerts;
    }
    x
}
