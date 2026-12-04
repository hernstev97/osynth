//! Flache Bedienelemente der eigenen Geräte (Version F): Regler mit Zahlenfeld, Auswahlfeld,
//! kleine Schalter. Jeder Regler geht durch die Automation-Naht (`eigen::zeigen`,
//! `eigen::bedient`), der Aufrufer schreibt nur noch den neuen Wert ins Modell.
use crate::malen;
use crate::theme;
use crate::widgets::{self, ReglerStil};
use eframe::egui::{self, Align2, Color32, Id, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use osynth_modell::{ParamBereich, ParamEinheit};

/// Höhe eines Reglers mit Zahlenfeld
pub const REGLER_H: f32 = 34.0;
/// Höhe von Auswahlfeldern und Schaltern (Designsystem: `H_M`)
pub const FELD_H: f32 = theme::H_M;

// ---------------------------------------------------------------------------
// Werteingabe
// ---------------------------------------------------------------------------

#[derive(Clone, Default)]
struct Eingabe {
    feld: Option<Id>,
    text: String,
    neu: bool,
}

fn eingabe_id() -> Id {
    Id::unique("osynth-eigen-werteingabe")
}

/// Werteingabe in einem Zahlenfeld beginnen (Doppelklick aufs Feld, Doppelklick auf einen Punkt).
pub fn eingabe_starten(ctx: &egui::Context, feld: Id, text: &str) {
    ctx.data_mut(|d| d.insert_temp(eingabe_id(), Eingabe { feld: Some(feld), text: text.to_string(), neu: true }));
}

/// Wird in irgendeinem Zahlenfeld gerade getippt?
pub fn eingabe_laeuft(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<Eingabe>(eingabe_id())).is_some_and(|e| e.feld.is_some())
}

/// Läuft die Werteingabe gerade in diesem Feld?
pub fn eingabe_bei(ctx: &egui::Context, feld: Id) -> bool {
    ctx.data(|d| d.get_temp::<Eingabe>(eingabe_id())).is_some_and(|e| e.feld == Some(feld))
}

/// Text → natürlicher Wert. Versteht deutsches Komma, echtes Minus und Einheiten: „1,2k“,
/// „1200 Hz“, „−3,5 dB“, „120 ms“, „2 s“, „80 %“. Bei Frequenzen auch Noten („A4“, „C#2+13“),
/// bei Pegeln ein Faktor („2x“ = +6 dB). `None`, wenn keine Zahl darin steht.
pub fn wert_lesen(text: &str, b: &ParamBereich) -> Option<f64> {
    if b.einheit == ParamEinheit::Hz
        && let Some(f) = super::eq::klavier::note_lesen(text)
    {
        return Some(b.begrenzen(f));
    }
    let t = text.trim().to_lowercase().replace('−', "-").replace(',', ".").replace(' ', "");
    if b.einheit == ParamEinheit::Db
        && let Some(faktor) = t.strip_suffix('x').and_then(|z| z.parse::<f64>().ok())
        && faktor > 0.0
    {
        return Some(b.begrenzen(20.0 * faktor.log10()));
    }
    let (zahl, faktor) = match b.einheit {
        ParamEinheit::Hz => {
            if let Some(z) = t.strip_suffix("khz").or_else(|| t.strip_suffix('k')) {
                (z, 1000.0)
            } else {
                (t.strip_suffix("hz").unwrap_or(&t), 1.0)
            }
        }
        ParamEinheit::Ms => {
            if let Some(z) = t.strip_suffix("ms") {
                (z, 1.0)
            } else if let Some(z) = t.strip_suffix('s') {
                (z, 1000.0)
            } else {
                (t.as_str(), 1.0)
            }
        }
        ParamEinheit::Db => (t.strip_suffix("db").unwrap_or(&t), 1.0),
        ParamEinheit::Prozent => (t.strip_suffix('%').unwrap_or(&t), 0.01),
        ParamEinheit::Grad => (
            t.strip_suffix('°').or_else(|| t.strip_suffix("grad")).or_else(|| t.strip_suffix("deg")).unwrap_or(&t),
            1.0,
        ),
        ParamEinheit::Verhaeltnis => (t.strip_suffix(":1").unwrap_or(&t), 1.0),
        _ => (t.as_str(), 1.0),
    };
    let v: f64 = zahl.trim_start_matches('+').parse().ok()?;
    v.is_finite().then(|| b.begrenzen(v * faktor))
}

/// Text, mit dem die Werteingabe beginnt: der Wert ohne Einheit („1200“, „−3,5“).
pub fn eingabe_text(wert: f64, b: &ParamBereich) -> String {
    let stellen = match b.einheit {
        ParamEinheit::Hz => if wert >= 100.0 { 0 } else { 1 },
        ParamEinheit::Prozent => return theme::zahl(wert * 100.0, 0),
        ParamEinheit::Grad => 0,
        ParamEinheit::Keine => 2,
        _ => 1,
    };
    theme::zahl(wert, stellen)
}

/// Was ein Zahlenfeld in diesem Bild meldet.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FeldAntwort {
    /// neuer natürlicher Wert (Eingabe bestätigt)
    pub wert: Option<f64>,
    /// Eingabe mit Tab beendet: das nächste Feld soll weitermachen
    pub tab: bool,
}

/// Zahlenfeld: zeigt `text`; Doppelklick tippt den Wert ein (Enter übernimmt, Esc bricht ab,
/// Tab übernimmt und meldet `tab`).
#[allow(clippy::too_many_arguments)]
pub fn zahlenfeld(ui: &mut Ui, rect: Rect, id: Id, name: &str, text: &str, wert: f64, b: &ParamBereich, farbe: Color32) -> FeldAntwort {
    let mut aus = FeldAntwort::default();
    let mut z: Eingabe = ui.ctx().data(|d| d.get_temp(eingabe_id())).unwrap_or_default();
    if z.feld == Some(id) {
        let feld = Rect::from_min_max(pos2(rect.left() - theme::abstand::XS, rect.top() - 1.0), pos2(rect.right(), rect.bottom() + 1.0));
        let te_id = id.with("eingabe");
        ui.painter().rect_filled(feld, theme::ecke_m(), theme::well());
        malen::rahmen(ui.painter(), feld, theme::RADIUS_M, theme::akzent());
        let te = egui::TextEdit::singleline(&mut z.text).id(te_id).font(theme::schrift(theme::FS_TEXT)).frame(egui::Frame::NONE).margin(vec2(theme::abstand::XS, 1.0)).text_color(theme::t_hi());
        let resp = ui.put(feld, te);
        if z.neu {
            // alles markiert: Tippen ersetzt den alten Wert
            resp.request_focus();
            let mut st = egui::TextEdit::load_state(ui.ctx(), te_id).unwrap_or_default();
            st.cursor.set_char_range(Some(egui::text::CCursorRange::select_all_str(&z.text)));
            egui::TextEdit::store_state(ui.ctx(), te_id, st);
            z.neu = false;
        }
        // Tasten verbrauchen: Tab soll nur ein Feld weitergehen, Esc nicht auch das Fenster schließen
        let (esc, enter, tab) = ui.input_mut(|i| {
            let k = |i: &mut egui::InputState, key| i.consume_key(egui::Modifiers::NONE, key);
            (k(i, egui::Key::Escape), k(i, egui::Key::Enter), k(i, egui::Key::Tab))
        });
        if esc {
            z.feld = None;
        } else if enter || tab || resp.lost_focus() {
            aus.wert = wert_lesen(&z.text, b);
            aus.tab = tab;
            z.feld = None;
        }
        ui.ctx().data_mut(|d| d.insert_temp(eingabe_id(), z));
        return aus;
    }
    let resp = ui.interact(rect, id, Sense::click());
    let beschriftung = format!("{name}: {text}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::TextInput, true, &beschriftung));
    widgets::text_gekuerzt(ui.painter(), rect, Align2::LEFT_CENTER, text, theme::schrift(theme::FS_TEXT), if resp.hovered() { theme::t_hi() } else { farbe });
    if resp.double_clicked() {
        eingabe_starten(ui.ctx(), id, &eingabe_text(wert, b));
    }
    resp.on_hover_text("Doppelklick: Wert eintippen");
    aus
}

// ---------------------------------------------------------------------------
// Regler mit Beschriftung und Zahlenfeld
// ---------------------------------------------------------------------------

/// Ein Parameter eines eigenen Geräts, wie ihn ein Regler braucht.
pub struct ReglerDaten<'a> {
    /// `Plugin::id` (für die Automation-Naht)
    pub plugin_id: &'a str,
    pub param_id: u32,
    /// Beschriftung über dem Wert („Frequenz“)
    pub name: &'a str,
    /// voller Name für Bedienhilfen und Tests („Band 2 Frequenz“)
    pub hilfe: &'a str,
    pub bereich: ParamBereich,
    /// natürlicher Wert im Modell
    pub modell: f64,
    /// Farbe des Wertebogens
    pub farbe: Color32,
    pub zweipolig: bool,
    pub gedimmt: bool,
    /// Text statt des Werts (z. B. „Auto“)
    pub ersatz: Option<&'a str>,
}

/// Was ein Regler in diesem Bild meldet.
pub struct ReglerAntwort {
    /// neuer natürlicher Wert: Der Aufrufer schreibt ihn ins Modell
    pub neu: Option<f64>,
    pub tab: bool,
    /// ID des Zahlenfelds (für Tab zum nächsten Feld und Doppelklick auf einen Punkt)
    pub feld: Id,
    pub resp: Response,
}

/// Breite, die ein Regler mit Zahlenfeld braucht
pub const REGLER_B: f32 = 104.0;

/// Drehregler (30 Punkte) links, rechts daneben die Beschriftung über dem Zahlenfeld.
/// Ziehen senkrecht, Umschalt = fein, Mausrad, Doppelklick oder Strg-Klick auf den Regler =
/// Standardwert (wie alle Regler in OSYNTH); Doppelklick auf die Zahl = eintippen.
pub fn regler(ui: &mut Ui, rect: Rect, id: Id, d: &ReglerDaten) -> ReglerAntwort {
    let ctx = ui.ctx().clone();
    let b = d.bereich;
    let gezeigt = super::zeigen(&ctx, d.plugin_id, d.param_id, b.normiert(d.modell));
    let roh_id = id.with("roh");
    let mut v = ctx.data(|d| d.get_temp::<f64>(roh_id)).unwrap_or(gezeigt);
    let mitte = pos2(rect.left() + 15.0, rect.center().y);
    let flaeche = Rect::from_center_size(mitte, vec2(30.0, rect.height()));
    let stil = ReglerStil { groesse: 30.0, breite: 2.6, wert_farbe: d.farbe, kappe: true, zweipolig: d.zweipolig, gedimmt: d.gedimmt };
    let resp = widgets::regler(ui, flaeche, mitte, id, &mut v, b.normiert(b.standard), &stil);
    if resp.dragged() {
        ctx.data_mut(|d| d.insert_temp(roh_id, v));
    } else {
        ctx.data_mut(|d| d.remove::<f64>(roh_id));
    }
    let mut neu = None;
    if resp.changed() {
        super::bedient(&ctx, &resp, d.plugin_id, d.param_id, gezeigt, v);
        neu = Some(b.wert(v));
    }
    let wert = b.wert(v);
    let (hilfe, text) = (d.hilfe.to_string(), b.text(wert));
    resp.widget_info(|| egui::WidgetInfo::slider(true, wert, &hilfe));
    let tx = rect.left() + 38.0;
    let p = ui.painter();
    p.text(pos2(tx, rect.top() + 9.0), Align2::LEFT_CENTER, d.name, theme::schrift(theme::FS_KLEIN), theme::t_3());
    let feld_r = Rect::from_min_max(pos2(tx, rect.top() + 17.0), pos2(rect.right(), rect.bottom()));
    let feld = id.with("zahl");
    let anzeige = d.ersatz.map(str::to_string).unwrap_or(text);
    let fa = zahlenfeld(ui, feld_r, feld, d.hilfe, &anzeige, wert, &b, if d.gedimmt { theme::t_3() } else { theme::t() });
    if let Some(w) = fa.wert {
        super::bedient(&ctx, &resp, d.plugin_id, d.param_id, gezeigt, b.normiert(w));
        neu = Some(w);
    }
    ReglerAntwort { neu, tab: fa.tab, feld, resp }
}

// ---------------------------------------------------------------------------
// Auswahlfeld, Schalter, Knöpfe
// ---------------------------------------------------------------------------

/// Auswahlfeld mit Menü („Glocke ⌄“). Gibt den gewählten Index zurück.
pub fn auswahl(ui: &mut Ui, rect: Rect, id: Id, name: &str, namen: &[&str], aktuell: usize) -> Option<usize> {
    let resp = ui.interact(rect, id, Sense::click());
    let text = namen.get(aktuell).copied().unwrap_or("?");
    let beschriftung = format!("{name}: {text}");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &beschriftung));
    let offen = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    let z = theme::Zustand::von(&resp).an(offen);
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
    p.rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    let pfeil = Rect::from_center_size(pos2(rect.right() - 11.0, rect.center().y), vec2(theme::ICON_S, theme::ICON_S));
    widgets::text_gekuerzt(p, Rect::from_x_y_ranges(rect.left() + theme::abstand::M..=pfeil.left() - theme::abstand::XXS, rect.y_range()), Align2::LEFT_CENTER, text, theme::schrift(theme::FS_TEXT), fg);
    widgets::icon(p, pfeil, widgets::Icon::Pfeil, if offen { fg } else if z.hover { theme::t_hi() } else { theme::t_2() });
    let mut wahl = None;
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(rect.width().max(156.0)).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(rect.width().max(156.0) - theme::abstand::L);
        malen::menue_titel(ui, name);
        for (i, n) in namen.iter().enumerate() {
            if eintrag(ui, n, i == aktuell).clicked() {
                wahl = Some(i);
                ui.close();
            }
        }
    });
    wahl
}

/// Menüeintrag in der Breite des Menüs, mit Haken für die aktuelle Wahl.
pub fn eintrag(ui: &mut Ui, text: &str, gewaehlt: bool) -> Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), theme::H_M), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, gewaehlt, text));
    let p = ui.painter();
    let z = theme::Zustand::von(&resp);
    if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, z) {
        p.rect_filled(rect, theme::ecke_m(), bg);
    }
    if gewaehlt {
        haken(p, pos2(rect.left() + theme::abstand::L, rect.center().y), theme::akzent());
    }
    let text_r = Rect::from_x_y_ranges((rect.left() + 26.0)..=(rect.right() - theme::abstand::S).max(rect.left() + 30.0), rect.y_range());
    widgets::text_gekuerzt(
        p,
        text_r,
        Align2::LEFT_CENTER,
        text,
        theme::schrift(theme::FS_BASIS),
        if gewaehlt || z.hover || z.gedrueckt { theme::t_hi() } else { theme::t() },
    );
    resp
}

/// Ein Eintrag im kategorisierten Zwei-Spalten-Preset-Browser ([`kategorie_preset_popup`]).
#[derive(Clone, Copy, Debug)]
pub struct PresetEintrag<'a> {
    /// Eindeutiger kanonischer Preset-Name (wird bei Klick zurückgegeben)
    pub name: &'a str,
    /// Kategoriename (entspricht einem Element aus `gruppen`)
    pub gruppe: &'a str,
    /// Kurzer Anzeigename in der rechten Spalte
    pub kurz: &'a str,
}

/// Gemeinsamer Zwei-Spalten-Preset-Browser für alle eigenen Plugins mit kategorisierten
/// Werks-Presets (`Raumhall`, `Echo`, `L-Faux` sowie kommende Effekte).
///
/// Beide Spalten liegen nebeneinander in einem **einzigen** `egui::Popup`-Container:
/// * **Linke Spalte:** feste Kategorien-Liste (Hover oder Klick wechselt sofort die rechte Spalte).
/// * **Rechte Spalte:** zugehörige Presets in einer `ScrollArea` direkt daneben; Klick lädt das
///   Preset und schließt das Popup. `Esc` und Außenklick schließen sauber.
///
/// Dadurch überdeckt die Preset-Spalte die Kategorien-Spalte niemals — weder im Popout-Fenster
/// noch ganz rechts im Inline-Geräte-Rack, in `Nacht-Alu` wie in `Alu-Hell`.
pub fn kategorie_preset_popup<'a>(
    resp: &Response,
    id: Id,
    titel: &str,
    gruppen: &[&'a str],
    eintraege: &[PresetEintrag<'a>],
    aktiv_name: &str,
) -> Option<&'a str> {
    if gruppen.is_empty() {
        return None;
    }
    let ctx = resp.ctx.clone();
    let popup_id = egui::Popup::default_response_id(resp);
    let offen = egui::Popup::is_id_open(&ctx, popup_id);
    let kat_id = id.with("kat-browser-idx");

    let aktiv_gruppe_idx = eintraege
        .iter()
        .find(|e| e.name == aktiv_name)
        .and_then(|e| gruppen.iter().position(|&g| g == e.gruppe))
        .unwrap_or(0);

    // Beim Schließen zurücksetzen, damit das Menü beim nächsten Öffnen stets auf der aktiven Kategorie startet
    if !offen {
        ctx.data_mut(|d| d.remove::<usize>(kat_id));
    }

    let vp = ctx.content_rect();
    let gesamt_b = (vp.width() - theme::abstand::XL).clamp(320.0, 464.0);
    // Innenbreite abzüglich menue_rahmen()-Ränder (2 * 6 px)
    let innen_b = (gesamt_b - 2.0 * theme::abstand::M).max(296.0);
    let trenner_b = theme::abstand::L;
    let kat_b = (innen_b * 0.46).clamp(150.0, 208.0);
    let preset_b = (innen_b - kat_b - trenner_b).max(132.0);
    let max_liste_h = (vp.height() - 96.0).clamp(156.0, 312.0);
    let titel_h = theme::H_M;

    // Ausrichtung passend zur Lage im Viewport wählen (rechtsbündig, wenn linksbündig rechts anstoßen würde)
    let passt_rechts = resp.rect.left() + gesamt_b <= vp.right() - theme::abstand::M;
    let ausrichtungen = if passt_rechts {
        [egui::RectAlign::BOTTOM_START, egui::RectAlign::TOP_START, egui::RectAlign::BOTTOM_END, egui::RectAlign::TOP_END]
    } else {
        [egui::RectAlign::BOTTOM_END, egui::RectAlign::TOP_END, egui::RectAlign::BOTTOM_START, egui::RectAlign::TOP_START]
    };

    let mut wahl: Option<&'a str> = None;
    egui::Popup::menu(resp)
        .frame(malen::menue_rahmen())
        .gap(theme::abstand::XS)
        .align(ausrichtungen[0])
        .align_alternatives(&ausrichtungen[1..])
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .width(gesamt_b)
        .show(|ui| {
            malen::menue_buendig(ui);
            let mut angezeigt_idx = ctx
                .data(|d| d.get_temp::<usize>(kat_id))
                .filter(|&i| i < gruppen.len())
                .unwrap_or(aktiv_gruppe_idx);
            let mut neu_idx = angezeigt_idx;
            let mut trenner_x = 0.0f32;
            let links_h = titel_h + (gruppen.len() as f32) * theme::H_M;

            let zeile = ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 0.0;

                // --- Linke Spalte: feste Kategorien-Liste
                ui.allocate_ui_with_layout(
                    vec2(kat_b, links_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(kat_b);
                        ui.set_max_width(kat_b);
                        malen::menue_titel(ui, titel);
                        for (idx, &gruppe) in gruppen.iter().enumerate() {
                            let anzahl = eintraege.iter().filter(|e| e.gruppe == gruppe).count();
                            let hat_aktiv = eintraege.iter().any(|e| e.gruppe == gruppe && e.name == aktiv_name);
                            let ist_gewaehlt = idx == angezeigt_idx;
                            let beschriftung = format!("{gruppe} ({anzahl})");

                            let (r, kr) = ui.allocate_exact_size(vec2(kat_b, theme::H_M), Sense::click());
                            kr.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, ist_gewaehlt, &beschriftung));
                            if kr.hovered() || kr.clicked() {
                                neu_idx = idx;
                            }
                            let p = ui.painter();
                            let hover = kr.hovered();
                            if ist_gewaehlt {
                                p.rect_filled(r, theme::ecke_m(), theme::ctl_hi());
                                let akz_r = Rect::from_min_max(
                                    pos2(r.left() + theme::abstand::XXS, r.top() + theme::abstand::XS),
                                    pos2(r.left() + theme::abstand::XXS + 2.5, r.bottom() - theme::abstand::XS),
                                );
                                p.rect_filled(akz_r, theme::ecke_s(), theme::akzent());
                            } else if hover {
                                p.rect_filled(r, theme::ecke_m(), theme::ctl_hover());
                            }

                            // Rechter Pfeil „›“ deutet auf die Preset-Spalte daneben
                            let pfeil_x = r.right() - theme::abstand::M;
                            let cy = r.center().y;
                            let pfeil_col = if ist_gewaehlt { theme::akzent() } else if hover { theme::t() } else { theme::t_3() };
                            p.add(egui::Shape::line(
                                vec![pos2(pfeil_x - 2.5, cy - 3.5), pos2(pfeil_x + 1.5, cy), pos2(pfeil_x - 2.5, cy + 3.5)],
                                Stroke::new(1.4, pfeil_col),
                            ));

                            let text_r = Rect::from_x_y_ranges(
                                (r.left() + theme::abstand::M + theme::abstand::XXS)..=(pfeil_x - theme::abstand::S).max(r.left() + 24.0),
                                r.y_range(),
                            );
                            let fg = if hat_aktiv {
                                theme::akzent()
                            } else if ist_gewaehlt || hover {
                                theme::t_hi()
                            } else {
                                theme::t()
                            };
                            widgets::text_gekuerzt(
                                p,
                                text_r,
                                Align2::LEFT_CENTER,
                                &beschriftung,
                                if ist_gewaehlt { theme::schrift_semibold(theme::FS_TEXT) } else { theme::schrift_medium(theme::FS_TEXT) },
                                fg,
                            );
                        }
                    },
                );

                // Abstandhalter für die vertikale Trennlinie
                let (tr_r, _) = ui.allocate_exact_size(vec2(trenner_b, theme::H_M), Sense::hover());
                trenner_x = tr_r.center().x;

                // Sofort beim Hovern im selben Frame die richtige Spalte anzeigen
                angezeigt_idx = neu_idx;
                let aktive_gruppe = gruppen[angezeigt_idx];
                let aktive_anzahl = eintraege.iter().filter(|e| e.gruppe == aktive_gruppe).count();
                let inhalt_h = (aktive_anzahl as f32) * theme::H_M;
                let braucht_scroll = inhalt_h > max_liste_h;
                let liste_h = inhalt_h.min(max_liste_h);
                let rechts_h = (titel_h + liste_h).max(links_h);

                // --- Rechte Spalte: Presets der gewählten Kategorie (volle Höhe, bei Bedarf scrollbar)
                ui.allocate_ui_with_layout(
                    vec2(preset_b, rechts_h),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(preset_b);
                        ui.set_max_width(preset_b);
                        malen::menue_titel(ui, aktive_gruppe);
                        if braucht_scroll {
                            egui::ScrollArea::vertical()
                                .id_salt(id.with(("preset-scroll", angezeigt_idx)))
                                .min_scrolled_height(liste_h)
                                .max_height(max_liste_h)
                                .auto_shrink([false, true])
                                .show(ui, |ui| {
                                    ui.set_min_width(preset_b);
                                    for info in eintraege.iter().filter(|e| e.gruppe == aktive_gruppe) {
                                        if eintrag(ui, info.kurz, aktiv_name == info.name).clicked() {
                                            wahl = Some(info.name);
                                            ui.close();
                                        }
                                    }
                                });
                        } else {
                            for info in eintraege.iter().filter(|e| e.gruppe == aktive_gruppe) {
                                if eintrag(ui, info.kurz, aktiv_name == info.name).clicked() {
                                    wahl = Some(info.name);
                                    ui.close();
                                }
                            }
                        }
                    },
                );
            });

            // Vertikale Trennlinie sauber über die volle Höhe beider Spalten ziehen
            let yr = zeile.response.rect.y_range();
            widgets::linie_v(ui.painter(), trenner_x, yr.min + theme::abstand::XXS, yr.max - theme::abstand::XXS, theme::hair());
            ctx.data_mut(|d| d.insert_temp(kat_id, angezeigt_idx));
        });
    wahl
}

/// Haken (die Inter-Schnitte haben kein „✓“ in passender Stärke).
pub fn haken(p: &egui::Painter, c: egui::Pos2, farbe: Color32) {
    p.add(egui::Shape::line(vec![c + vec2(-3.5, 0.0), c + vec2(-1.0, 2.5), c + vec2(4.0, -3.0)], Stroke::new(1.6, farbe)));
}

/// Kleiner Schalter mit Text („Auto“, „Dynamik“): an = hell hinterlegt.
pub fn schalter(ui: &mut Ui, rect: Rect, id: Id, text: &str, hilfe: &str, an: bool) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, hilfe));
    let z = theme::Zustand::von(&resp).an(an);
    let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
    ui.painter().rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::ctl()));
    let fg = if an || z.hover || z.gedrueckt { fg } else { theme::t_2() };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_NEBEN), fg);
    resp
}

/// Zwei- oder mehrteiliger Umschalter („Eigenes Signal | Sidechain“). Gibt den geklickten Teil zurück.
pub fn umschalter(ui: &mut Ui, rect: Rect, id: Id, name: &str, namen: &[&str], aktuell: usize) -> Option<usize> {
    let p = ui.painter().clone();
    p.rect_filled(rect, theme::ecke_m(), theme::ctl());
    let font = theme::schrift_medium(theme::FS_NEBEN);
    let breiten: Vec<f32> = namen.iter().map(|n| widgets::textbreite(ui, n, font.clone()) + 14.0).collect();
    let summe: f32 = breiten.iter().sum();
    let mut x = rect.left();
    let mut wahl = None;
    for (i, (n, b)) in namen.iter().zip(&breiten).enumerate() {
        let b = b * rect.width() / summe.max(1.0);
        let r = Rect::from_min_size(pos2(x, rect.top()), vec2(b, rect.height()));
        let resp = ui.interact(r, id.with(i), Sense::click());
        let beschriftung = format!("{name}: {n}");
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, i == aktuell, &beschriftung));
        let an = i == aktuell;
        let z = theme::Zustand::von(&resp).an(an);
        let (bg, fg) = theme::knopf_farben(theme::Knopf::Normal, z);
        if an || z.hover || z.gedrueckt {
            p.rect_filled(r, theme::ecke_m(), bg.unwrap_or(theme::ctl_hi()));
        }
        let fg = if an || z.hover || z.gedrueckt { fg } else { theme::t_2() };
        widgets::text_gekuerzt(&p, r.shrink2(vec2(theme::abstand::XXS, 0.0)), Align2::CENTER_CENTER, n, font.clone(), fg);
        if resp.clicked() && !an {
            wahl = Some(i);
        }
        x += b;
    }
    wahl
}

/// Welches Zeichen ein kleiner Knopf trägt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Zeichen {
    Power,
    /// „×“: Löschen, Schließen
    Kreuz,
}

/// Kleiner Knopf nur mit Zeichen (Ein/Aus, Löschen, Schließen).
pub fn zeichen_knopf(ui: &mut Ui, rect: Rect, id: Id, zeichen: Zeichen, hilfe: &str, farbe: Color32) -> Response {
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, hilfe));
    let p = ui.painter();
    let z = theme::Zustand::von(&resp);
    if let (Some(bg), _) = theme::knopf_farben(theme::Knopf::Still, z) {
        p.rect_filled(rect, theme::ecke_m(), bg);
    }
    let f = if (z.hover || z.gedrueckt) && zeichen == Zeichen::Kreuz { theme::t_hi() } else { farbe };
    match zeichen {
        Zeichen::Power => widgets::icon(p, Rect::from_center_size(rect.center(), vec2(theme::ICON_M, theme::ICON_M)), widgets::Icon::Power, f),
        Zeichen::Kreuz => {
            let c = rect.center();
            let s = Stroke::new(1.5, f);
            p.line_segment([c + vec2(-4.0, -4.0), c + vec2(4.0, 4.0)], s);
            p.line_segment([c + vec2(-4.0, 4.0), c + vec2(4.0, -4.0)], s);
        }
    }
    resp.on_hover_text(hilfe)
}

/// Senkrechte Trennlinie in einer Leiste.
pub fn trenner(ui: &Ui, x: f32, y0: f32, y1: f32) {
    widgets::linie_v(ui.painter(), x, y0, y1, theme::hair());
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{EigenArt, eq_param, param_bereich};

    #[test]
    fn werte_lesen() {
        let b = |k| param_bereich(EigenArt::KanalEq, eq_param::band(0, k)).unwrap();
        let f = b(eq_param::FREQUENZ);
        assert_eq!(wert_lesen("1200", &f), Some(1200.0));
        assert_eq!(wert_lesen("1,2k", &f), Some(1200.0));
        assert_eq!(wert_lesen("1.2 kHz", &f), Some(1200.0));
        assert_eq!(wert_lesen("80 Hz", &f), Some(80.0));
        assert_eq!(wert_lesen("5", &f), Some(10.0), "auf den Bereich begrenzt");
        assert_eq!(wert_lesen("abc", &f), None);
        // Noten und Faktoren, wie im Vorbild
        assert_eq!(wert_lesen("A4", &f), Some(440.0));
        assert!((wert_lesen("c#2+13", &f).unwrap() - 69.82).abs() < 0.01);
        assert_eq!(wert_lesen("2k", &f), Some(2000.0));
        let g = b(eq_param::GAIN);
        assert_eq!(wert_lesen("−3,5 dB", &g), Some(-3.5));
        assert_eq!(wert_lesen("+4", &g), Some(4.0));
        assert_eq!(wert_lesen("-99", &g), Some(-30.0));
        assert!((wert_lesen("2x", &g).unwrap() - 6.0206).abs() < 1e-3);
        assert!((wert_lesen("0,5x", &g).unwrap() + 6.0206).abs() < 1e-3);
        let a = b(eq_param::ATTACK);
        assert_eq!(wert_lesen("120 ms", &a), Some(120.0));
        assert_eq!(wert_lesen("0,2 s", &a), Some(200.0));
        let s = param_bereich(EigenArt::KanalEq, eq_param::SKALIERUNG).unwrap();
        assert_eq!(wert_lesen("150 %", &s), Some(1.5));
        assert_eq!(eingabe_text(1234.4, &f), "1234");
        assert_eq!(eingabe_text(-3.5, &g), "−3,5");
        assert_eq!(eingabe_text(1.5, &s), "150");
        assert_eq!(wert_lesen(&eingabe_text(0.71, &b(eq_param::Q)), &b(eq_param::Q)), Some(0.71));
    }
}
