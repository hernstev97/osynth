//! Das Erweitert-Feld des Limiters (`aussehen-limiter.md`, Abschnitt 4): ein Feld links unten
//! über dem Verlauf, das seitlich herausfährt. Von links: `«`, Stil-Wahl, Lookahead, Attack,
//! Release, Kanal-Kopplung für Transienten und Release, rechts die Lasche mit `»`.
//!
//! Zugeklappt bleibt nur die Lasche am linken Fensterrand sichtbar. Die Bewegung dauert 150 ms.
//!
//! Der plastische Regler ([`regler`]) hat die Form des Vorbilds: Kappe mit senkrechtem Verlauf,
//! dunkle Fuge, Ring von 7:30 bis 4:30 Uhr mit Teilstrichen alle 30°, heller Keil in
//! Blattform am Kappenrand mit dunklem Strich. Er gehört nach `vorbild.rs`, sobald dort niemand
//! mehr parallel arbeitet (der Regler der Multiband-Dynamik in `multiband/teile.rs` ist seine
//! graue Schwester).
use super::{LASCHE_B, PAL, Plan, Zustand, aendern, gezeigt, hundertstel, lesen};
use crate::eigen::multiband::teile;
use crate::eigen::vorbild::{self, Symbol, deck, heller, hex, misch};
use crate::eigen::{Umfeld, bedien, rack};
use crate::malen;
use crate::theme;
use eframe::egui::{self, Align2, Color32, Id, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2, pos2, vec2};
use osynth_modell::{LimiterEinstellung, LimiterStil, limiter_param as lp};

/// Dauer der Bewegung beim Auf- und Zuklappen
const BEWEGUNG_S: f32 = 0.15;
/// Lookahead unter diesem Wert: roter Bereich am Ring (sehr kurze Vorschau klingt hart)
const LOOKAHEAD_ROT_MS: f64 = 0.25;

pub(crate) fn bewegung_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-limiter-feld-bewegung", plugin_id))
}

fn polar(c: Pos2, r: f32, grad: f32) -> Pos2 {
    let a = (grad - 90.0).to_radians();
    pos2(c.x + r * a.cos(), c.y + r * a.sin())
}

fn bogen_flach(p: &Painter, c: Pos2, r: f32, von: f32, bis: f32, breite: f32, farbe: Color32) {
    let n = (((bis - von).abs() / 3.0).ceil() as usize).max(2);
    p.add(Shape::line((0..=n).map(|i| polar(c, r, von + (bis - von) * i as f32 / n as f32)).collect(), Stroke::new(breite, farbe)));
}

/// Plastischen Regler des Limiters zeichnen (`wert` 0…1). `rot_bis`: Der Ring ist vom linken
/// Ende bis zu dieser Stellung dunkelrot.
pub(crate) fn regler_zeichnen(p: &Painter, mitte: Pos2, d: f32, ring_d: f32, wert: f32, betont: bool, rot_bis: Option<f32>) {
    let (r, rr) = (d * 0.5, ring_d * 0.5);
    // Ring: dunkle Bahn mit feinem hellem Rand und Teilstrichen alle 30°
    let breite = (rr - r - 1.5).max(2.0);
    let rm = rr - breite * 0.5;
    bogen_flach(p, mitte, rm, -135.0, 135.0, breite, if betont { heller(PAL.ring, 10) } else { PAL.ring });
    if let Some(bis) = rot_bis {
        bogen_flach(p, mitte, rm, -135.0, vorbild::regler_winkel(bis), breite, hex(0x6a3741));
    }
    let strich = Stroke::new(1.0, if betont { heller(PAL.ring_strich, 34) } else { heller(PAL.ring_strich, 10) });
    bogen_flach(p, mitte, rr, -135.0, 135.0, strich.width, strich.color);
    for k in 0..=9 {
        let grad = -135.0 + 30.0 * k as f32;
        p.line_segment([polar(mitte, r + 2.0, grad), polar(mitte, rr, grad)], strich);
    }
    // Kappe: Schatten, dunkle Fuge, Verlauf von oben hell nach unten dunkel
    vorbild::schatten(p, Rect::from_center_size(mitte, Vec2::splat(d)), r, vec2(0.0, 2.5), 8.0, Color32::from_black_alpha(120));
    p.circle_filled(mitte, r + 1.5, PAL.bahn_rand);
    let auf = if betont { 12 } else { 0 };
    let (hell, dunkel) = (heller(PAL.kuppe[0], auf), heller(PAL.kuppe[1], auf));
    rack::verlauf_kreis(p, mitte, r, 3, |q| {
        let t = ((q.y + 1.0) * 0.5).clamp(0.0, 1.0);
        // unten eine Spur heller Rückschein, am Rand etwas dunkler (Wölbung)
        let rand = (q.length() - 0.8).max(0.0) / 0.2;
        heller(misch(hell, dunkel, t * t * (3.0 - 2.0 * t)), -(rand * rand * 10.0) as i16)
    });
    // Keil in Blattform: Bogen am Kappenrand (58°), zur Mitte hin rund zulaufend
    let av = vorbild::regler_winkel(wert);
    let aussen = r - 0.8;
    let mut wolke = Vec::with_capacity(40);
    for i in 0..=14 {
        wolke.push(polar(mitte, aussen, av - 32.0 + 64.0 * i as f32 / 14.0));
    }
    let innen = polar(mitte, r * 0.49, av);
    for i in 0..20 {
        wolke.push(polar(innen, r * 0.23, 18.0 * i as f32));
    }
    let umriss = teile::huelle(wolke);
    p.add(Shape::convex_polygon(umriss.iter().map(|q| *q + vec2(0.0, 0.8)).collect(), Color32::from_black_alpha(60), Stroke::NONE));
    let spitze = polar(mitte, r * 0.26, av);
    let lang = (polar(mitte, aussen, av) - spitze).length().max(1.0);
    rack::verlauf_flaeche(p, &umriss, 1, |q| misch(heller(PAL.keil, -22), PAL.keil, ((q - spitze).length() / lang).clamp(0.0, 1.0)));
    p.add(Shape::closed_line(umriss, Stroke::new(1.0, deck(hex(0x4a4f68), 0.7))));
    p.line_segment([polar(mitte, r * 0.48, av), polar(mitte, r * 0.8, av)], Stroke::new(1.4, PAL.keil_strich));
}

/// Plastischer Regler: bedienen ([`vorbild::regler_bedienen`]: senkrecht ziehen, Umschalt fein,
/// Mausrad, Strg-Klick Standard) und zeichnen. Wie im Vorbild lässt er sich auch am Keil im
/// Kreis führen: Wer außerhalb der inneren Hälfte der Kappe greift, dreht auf den Winkel zur Maus.
#[allow(clippy::too_many_arguments)]
pub(crate) fn regler(ui: &mut Ui, id: Id, mitte: Pos2, d: f32, ring_d: f32, name: &str, info_wert: f64, wert: f64, standard: f64, rot_bis: Option<f32>) -> (Response, f64) {
    let flaeche = Rect::from_center_size(mitte, Vec2::splat(ring_d + 4.0));
    let (mut resp, mut neu) = vorbild::regler_bedienen(ui, id, flaeche, name, info_wert, wert, standard);
    let kid = id.with("kreis");
    if resp.drag_started() {
        let am_keil = ui.input(|i| i.pointer.press_origin()).is_some_and(|o| (o - mitte).length() > d * 0.25);
        ui.ctx().data_mut(|dd| dd.insert_temp(kid, am_keil));
    }
    if resp.dragged()
        && ui.ctx().data(|dd| dd.get_temp::<bool>(kid)).unwrap_or(false)
        && let Some(m) = ui.input(|i| i.pointer.interact_pos())
    {
        let v = m - mitte;
        if v.length() > 4.0 {
            // Winkel ab 12 Uhr im Uhrzeigersinn, −180…180
            let grad = v.x.atan2(-v.y).to_degrees();
            neu = ((grad.clamp(-135.0, 135.0) + 135.0) / 270.0) as f64;
            if neu != wert {
                resp.mark_changed();
            }
        }
    }
    regler_zeichnen(ui.painter(), mitte, d, ring_d, neu as f32, resp.hovered() || resp.dragged(), rot_bis);
    (resp, neu)
}

/// Ein Regler des Limiters mit allem, was dazugehört: Automation-Naht, Wertfeld beim
/// Überfahren, Doppelklick tippt den Wert. `runden`: Wert vor dem Schreiben runden.
#[allow(clippy::too_many_arguments)]
pub(crate) fn param_regler(ui: &mut Ui, id: Id, mitte: Pos2, d: f32, ring_d: f32, l: &mut LimiterEinstellung, u: &Umfeld, param: u32, rot_bis: Option<f32>, anker: Pos2) -> Response {
    let ctx = ui.ctx().clone();
    let b = lp::bereich(param).expect("Parameter des Limiters");
    let name = lp::name(param).unwrap_or("");
    let modell = lesen(l, param);
    let gez = crate::eigen::zeigen(&ctx, u.plugin_id, param, b.normiert(modell));
    let zahl = id.with("zahl");
    let (resp, neu) = regler(ui, id, mitte, d, ring_d, name, modell, gez, b.normiert(b.standard), rot_bis);
    if resp.changed() {
        let fein = ui.input(|i| i.modifiers.shift);
        let w = b.wert(neu);
        // glatte Werte: Prozent und Millisekunden auf eine sinnvolle Stelle gerundet
        let w = match param {
            lp::KOPPLUNG_TRANSIENTEN | lp::KOPPLUNG_RELEASE => hundertstel(w),
            lp::LOOKAHEAD => hundertstel(w),
            _ if w >= 100.0 && !fein => w.round(),
            _ => (w * 10.0).round() / 10.0,
        };
        aendern(&ctx, l, u, &resp, param, w);
    }
    if resp.double_clicked() {
        bedien::eingabe_starten(&ctx, zahl, &bedien::eingabe_text(modell, &b));
    }
    if bedien::eingabe_bei(&ctx, zahl) {
        if let Some(w) = bedien::zahlenfeld(ui, Rect::from_center_size(mitte, vec2(60.0, 20.0)), zahl, name, "", modell, &b, PAL.text_hell).wert {
            aendern(&ctx, l, u, &resp, param, w);
        }
    } else if resp.hovered() || resp.dragged() {
        vorbild::wertfeld(ui, &PAL, anker, &[name, &b.text(gezeigt(&ctx, u, l, param))]);
    }
    resp
}

/// Stil-Knopf: Fläche mit blaugrauem Verlauf, Name mittig; Klick öffnet die Liste der Stile in
/// der Reihenfolge des Vorbilds ([`LimiterStil::REIHENFOLGE`]).
fn stil_knopf(ui: &mut Ui, rect: Rect, id: Id, l: &mut LimiterEinstellung, u: &Umfeld) {
    let ctx = ui.ctx().clone();
    let b = lp::bereich(lp::STIL_VOLL).expect("Stil");
    let stufe = b.wert(crate::eigen::zeigen(&ctx, u.plugin_id, lp::STIL_VOLL, b.normiert(l.stil as u8 as f64))).round() as usize;
    let stil = LimiterStil::aus_index(stufe);
    let resp = ui.interact(rect, id, Sense::click());
    let name = format!("Stil: {}", stil.name());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, true, &name));
    let offen = egui::Popup::is_id_open(&ctx, egui::Popup::default_response_id(&resp));
    let p = ui.painter();
    let auf = if resp.hovered() || offen { 12 } else { 0 };
    vorbild::schatten(p, rect, 4.0, vec2(0.0, 1.5), 4.0, Color32::from_black_alpha(120));
    p.rect_filled(rect.expand(1.0), 5.0, hex(0x1d1c24));
    rack::flaeche_senkrecht(p, rect, 4.0, heller(PAL.schalter[0], auf), heller(PAL.schalter[1], auf));
    p.line_segment([pos2(rect.left() + 4.0, rect.top() + 0.5), pos2(rect.right() - 4.0, rect.top() + 0.5)], Stroke::new(1.0, heller(PAL.schalter[0], auf + 20)));
    p.text(rect.center(), Align2::CENTER_CENTER, stil.name(), theme::schrift(theme::FS_NEBEN), PAL.text);
    let mut wahl = None;
    egui::Popup::menu(&resp).frame(malen::menue_rahmen()).gap(theme::abstand::XS).width(330.0).show(|ui| {
        malen::menue_buendig(ui);
        ui.set_min_width(330.0 - theme::abstand::L);
        malen::menue_titel(ui, "Stil");
        for s in LimiterStil::REIHENFOLGE {
            if bedien::eintrag(ui, s.name(), s == stil).on_hover_text(s.beschreibung()).clicked() {
                wahl = Some(s);
                ui.close();
            }
        }
    });
    if let Some(s) = wahl {
        aendern(&ctx, l, u, &resp, lp::STIL_VOLL, s as u8 as f64);
    }
    resp.on_hover_text(stil.beschreibung());
}

/// Das Erweitert-Feld zeichnen und bedienen.
pub(crate) fn erweitert(ui: &mut Ui, plan: &Plan, l: &mut LimiterEinstellung, u: &Umfeld, z: &mut Zustand) {
    let ctx = ui.ctx().clone();
    let id = Id::unique(("osynth-limiter-feld", u.plugin_id));
    let t = ctx.animate_bool_with_time(bewegung_id(u.plugin_id), z.erweitert, BEWEGUNG_S);
    let t = t * t * (3.0 - 2.0 * t);
    let voll = plan.feld();
    let rect = voll.translate(vec2(-(1.0 - t) * (voll.width() - LASCHE_B), 0.0));
    let sicht = Rect::from_min_max(plan.verlauf.min, pos2(plan.gesamt.right(), plan.fuss.top()));
    let p = ui.painter().with_clip_rect(sicht.intersect(ui.clip_rect()));
    let sichtbar = rect.intersect(plan.gesamt);
    // die Fläche fängt Klicks und Ziehen ab (der Verstärkungsregler liegt nicht darunter, aber der Verlauf)
    ui.interact(sichtbar, id.with("flaeche"), Sense::click_and_drag());

    // --- Fläche: links bündig am Fensterrand, rechts runde Ecken, helle Oberkante
    vorbild::schatten(&p, rect, 8.0, vec2(0.0, 4.0), 18.0, Color32::from_black_alpha(140));
    let aussen = Rect::from_min_max(pos2(rect.left() - 12.0, rect.top()), rect.max);
    rack::flaeche_senkrecht(&p, aussen, 8.0, deck(PAL.tafel[0], PAL.tafel_deck), deck(PAL.tafel[1], PAL.tafel_deck));
    p.line_segment([pos2(rect.left(), rect.top() + 0.5), pos2(rect.right() - 7.0, rect.top() + 0.5)], Stroke::new(1.0, deck(PAL.tafel_kante, 0.8)));

    // --- Lasche rechts: klappt auf und zu
    let lasche = Rect::from_min_max(pos2(rect.right() - LASCHE_B, rect.top() + 1.0), rect.max);
    let lr = ui.interact(lasche.intersect(plan.gesamt), id.with("lasche"), Sense::click());
    let offen = z.erweitert;
    lr.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, offen, "Erweitert"));
    let aktiv = lr.hovered();
    p.rect_filled(lasche, egui::CornerRadius { nw: 0, sw: 0, ne: 8, se: 8 }, if aktiv { heller(hex(0x26252a), 12) } else { hex(0x26252a) });
    // wie im Vorbild steht auf der Lasche immer „»“ (das „«“ links im Feld klappt zu)
    vorbild::symbol(&p, Symbol::DoppelRechts, pos2(lasche.center().x, rect.top() + 12.5), 9.0, if aktiv { PAL.text_hell } else { PAL.zeichen });
    // senkrechter Text, von oben nach unten zu lesen
    let mut job = egui::text::LayoutJob::default();
    job.append("ERWEITERT", 0.0, egui::TextFormat { font_id: theme::schrift_medium(theme::FS_MIKRO), color: if aktiv { PAL.text_hell } else { PAL.zeichen }, extra_letter_spacing: 0.9, ..Default::default() });
    let g = p.layout_job(job);
    let gs = g.size();
    let ort = pos2(lasche.center().x + gs.y * 0.5, rect.top() + 24.0 + ((rect.height() - 30.0 - gs.x) * 0.5).max(0.0));
    p.add(egui::epaint::TextShape::new(ort, g, PAL.zeichen).with_angle(std::f32::consts::FRAC_PI_2));
    if lr.clicked() {
        z.erweitert = !z.erweitert;
    }
    lr.on_hover_text(if offen { "Erweitert-Feld zuklappen" } else { "Erweitert: Stil, Lookahead, Attack, Release, Kanal-Kopplung" });
    if t < 0.02 {
        return;
    }

    // --- Inhalt (Lagen wie im Vorbild, bei schmalem Fenster waagerecht gestaucht)
    let f = (voll.width() / super::FELD_B).min(1.0);
    let at = |x: f32, y: f32| pos2(rect.left() + x * f, rect.top() + y);
    let titel = |p: &Painter, x: f32, text: &str| {
        malen::text_gesperrt(p, at(x, 12.5), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_KLEIN), PAL.text_hell, 0.6);
    };
    let unter = |p: &Painter, x: f32, text: &str| {
        malen::text_gesperrt(p, at(x, 28.0), Align2::CENTER_CENTER, text, theme::schrift(theme::FS_MIKRO), PAL.mikro, 0.5);
    };
    let enden = |p: &Painter, x: f32, halb: f32, links: &str, rechts: &str| {
        let schrift = theme::schrift(theme::FS_MIKRO);
        p.text(at(x, 93.5) - vec2(halb, 0.0), Align2::CENTER_CENTER, links, schrift.clone(), PAL.mikro);
        p.text(at(x, 93.5) + vec2(halb, 0.0), Align2::CENTER_CENTER, rechts, schrift, PAL.mikro);
    };
    for x in [207.0, 377.5] {
        p.line_segment([at(x, 17.0), at(x, 92.0)], Stroke::new(1.0, deck(hex(0x5c5b63), 0.9)));
    }
    // «: zuklappen
    let zu = Rect::from_center_size(at(9.5, 12.5), Vec2::splat(15.0));
    if vorbild::symbolknopf(ui, &PAL, id.with("zu"), zu, Symbol::DoppelLinks, "Erweitert-Feld zuklappen", Some(PAL.zeichen), false).clicked() {
        z.erweitert = false;
    }
    // Wertfeld beim Überfahren: über dem Feld
    let anker = pos2(rect.left() + voll.width() * 0.5, rect.top() - 40.0);

    titel(&p, 67.0, "STIL");
    let kb = (89.0 * f).max(64.0);
    stil_knopf(ui, Rect::from_center_size(at(66.5, 56.5), vec2(kb, 21.0)), id.with("stil"), l, u);

    // bei schmalem Fenster rücken die Regler zusammen und werden etwas kleiner
    let g = f.clamp(0.8, 1.0);
    let eng = f < 0.93;
    titel(&p, 160.0, "LOOKAHEAD");
    let b_la = lp::bereich(lp::LOOKAHEAD).expect("Lookahead");
    param_regler(ui, id.with("lookahead"), at(160.0, 57.5), 54.0 * g, 67.0 * g, l, u, lp::LOOKAHEAD, Some(b_la.normiert(LOOKAHEAD_ROT_MS) as f32), anker);
    enden(&p, 160.0, 21.0 * g, "0 ms", "5 ms");

    titel(&p, 252.0, "ATTACK");
    param_regler(ui, id.with("attack"), at(252.0, 57.5), 54.0 * g, 67.0 * g, l, u, lp::ATTACK_VOLL, None, anker);
    enden(&p, 252.0, 21.0 * g, "0 s", "10 s");

    titel(&p, 331.5, "RELEASE");
    param_regler(ui, id.with("release"), at(331.5, 57.5), 54.0 * g, 67.0 * g, l, u, lp::RELEASE_VOLL, None, anker);
    enden(&p, 331.5, 21.0 * g, "0 s", "10 s");

    titel(&p, 446.0, "KOPPLUNG");
    unter(&p, 415.5, if eng { "TRANS." } else { "TRANSIENTEN" });
    param_regler(ui, id.with("kopplung-t"), at(415.5, 64.0), 38.0 * g, 49.0 * g, l, u, lp::KOPPLUNG_TRANSIENTEN, None, anker);
    unter(&p, 476.5, if eng { "REL." } else { "RELEASE" });
    param_regler(ui, id.with("kopplung-r"), at(476.5, 64.0), 38.0 * g, 49.0 * g, l, u, lp::KOPPLUNG_RELEASE, None, anker);
    if eng {
        // ein gemeinsames Paar Skalenenden unter beiden Reglern
        enden(&p, 446.0, 40.0 * f, "0 %", "100 %");
    } else {
        enden(&p, 415.5, 17.0, "0 %", "100 %");
        enden(&p, 476.5, 17.0, "0 %", "100 %");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polar_ab_zwoelf_uhr() {
        let c = pos2(10.0, 10.0);
        assert!((polar(c, 5.0, 0.0) - pos2(10.0, 5.0)).length() < 1e-4);
        assert!((polar(c, 5.0, 90.0) - pos2(15.0, 10.0)).length() < 1e-4);
        assert!((polar(c, 5.0, -135.0) - pos2(10.0 - 3.5355, 10.0 + 3.5355)).length() < 1e-3);
    }
}
