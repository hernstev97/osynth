//! Oberfläche des OSYNTH Limiters (OSY-60): flach nach Version F, nach der FabFilter-Philosophie
//! („extrem einfache UI, extrem einfache Benutzung, extrem starke Features, klare Klangqualität“)
//! mit eigener Gestaltung und eigenen Namen.
//!
//! Aufbau:
//! - Oben links: Großer Echtzeit-Wellenform- und Gain-Reduction-Verlauf (Eingang grau, Ausgang
//!   hell, Gain-Reduction als präzise Amber-/Rot-Kurve von 0 dB nach unten, Deckel-Linie).
//! - Oben rechts: Ausgangs-True-Peak-Meter (L/R), digitale Anzeigen für True Peak (dBTP),
//!   Kurzzeit-Lautheit (LUFS) und maximale Pegelminderung (GR dB).
//! - Hauptleiste: Verstärkung (Gain), Deckel (Ceiling), Stil-Knöpfe (alle Stile aus
//!   `LimiterStil::NAMEN`), 1:1-Abhören und „Erweitert“-Schalter.
//! - Ausklappbare Experten-Leiste: Lookahead, Attack, Release, Stereo-Kopplung (Transienten &
//!   Release), Überabtastung (Aus bis 32×), True Peak, DC-Filter, Dithering (Aus, 16 bis 24 Bit).
//!
//! Stand Paket L (Rechenkern, OSY-60): Diese Oberfläche ist die bisherige und zeigt nur, was sie
//! schon zeigte; die neuen Stile und Stufen stehen in ihren Auswahllisten. Differenz abhören,
//! Rauschformung, Sidechain-Auslöser, Lautheit und der Verlauf in hoher Auflösung
//! (`Anzeige::limiter`) kommen mit der neuen Oberfläche.
use super::bedien::{self, FELD_H, REGLER_H, ReglerDaten};
use super::kurve;
use super::{Umfeld, bedient, zeigen};
use crate::malen;
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};
use osynth_geraete::LIMITER_VERLAUF_N;
use osynth_modell::{LimiterDither, LimiterEinstellung, LimiterStil, LimiterUeberabtastung, limiter_param};

/// Grundgröße des Fensters (ohne Fensterkopf)
pub const GRUNDGROESSE: egui::Vec2 = vec2(740.0, 388.0);
/// Mindestgröße (ohne Fensterkopf)
pub const MINDESTGROESSE: egui::Vec2 = vec2(620.0, 326.0);
/// Breite der Kurzfassung in der Geräte-Kette
pub const KURZ_BREITE: f32 = 224.0;

#[derive(Clone, Copy, Default)]
struct MeterStand {
    aus_l: f32,
    aus_r: f32,
    tp_db: f32,
    lufs: f32,
    gr_db: f32,
    gr_max_db: f32,
}

fn meter_lesen(ctx: &egui::Context, u: &Umfeld) -> MeterStand {
    let id = Id::unique(("limiter-meter", u.plugin_id));
    let mut s: MeterStand = ctx.data(|d| d.get_temp(id)).unwrap_or(MeterStand { tp_db: -200.0, lufs: -200.0, ..Default::default() });
    if let Some(g) = u.geteilt {
        let nl = g.anzeige.aus_spitze[0].tauschen(0.0);
        let nr = g.anzeige.aus_spitze[1].tauschen(0.0);
        let tp = g.anzeige.limiter_tp_db.tauschen(-200.0);
        let lufs = g.anzeige.limiter_lufs_kurz.lesen();
        let gr = g.anzeige.minderung_db.lesen();
        let grm = g.anzeige.minderung_max_db.tauschen(0.0);
        s.aus_l = nl.max(s.aus_l * 0.88);
        s.aus_r = nr.max(s.aus_r * 0.88);
        if tp > -199.0 {
            s.tp_db = tp.max(s.tp_db - 0.35);
        } else {
            s.tp_db = (s.tp_db - 0.6).max(-200.0);
        }
        s.lufs = lufs;
        s.gr_db = gr.max(s.gr_db * 0.86);
        s.gr_max_db = grm.max(s.gr_max_db * 0.992);
    } else {
        s.aus_l *= 0.85;
        s.aus_r *= 0.85;
        s.gr_db *= 0.85;
    }
    ctx.data_mut(|d| d.insert_temp(id, s));
    s
}

fn erweitert_id(plugin_id: &str) -> Id {
    Id::unique(("limiter-erweitert", plugin_id))
}

/// Experten-Leiste im Limiter-Fenster auf-/zuklappen (auch für Ansichten/Tests).
pub fn erweitert_setzen(ctx: &egui::Context, plugin_id: &str, offen: bool) {
    ctx.data_mut(|d| d.insert_temp(erweitert_id(plugin_id), offen));
}

fn ist_erweitert(ctx: &egui::Context, plugin_id: &str) -> bool {
    ctx.data(|d| d.get_temp::<bool>(erweitert_id(plugin_id))).unwrap_or(false)
}

fn db_anzeige(v: f32, einheit: &str) -> String {
    if v <= -120.0 || !v.is_finite() {
        format!("−∞ {einheit}")
    } else {
        format!("{} {einheit}", theme::zahl(v as f64, 1))
    }
}

fn auto_schalter(ui: &mut Ui, rect: Rect, id: Id, text: &str, hilfe: &str, u: &Umfeld, param_id: u32, wert: &mut bool, akzent: bool) {
    let ctx = ui.ctx().clone();
    let gezeigt = zeigen(&ctx, u.plugin_id, param_id, if *wert { 1.0 } else { 0.0 });
    let an = gezeigt >= 0.5;
    let resp = ui.interact(rect, id, Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, an, hilfe));
    let z = theme::Zustand::von(&resp).an(an);
    let art = if an && akzent { theme::Knopf::Akzent } else { theme::Knopf::Normal };
    let (bg, fg) = theme::knopf_farben(art, z);
    let fg = if an || z.hover || z.gedrueckt { fg } else { theme::T_2 };
    ui.painter().rect_filled(rect, theme::ecke_m(), bg.unwrap_or(theme::CTL));
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, text, theme::schrift_medium(theme::FS_NEBEN), fg);
    if resp.clicked() {
        let neu = !an;
        *wert = neu;
        bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, if neu { 1.0 } else { 0.0 });
    }
}

/// Großes Fenster des Limiters.
pub fn fenster(ui: &mut Ui, l: &mut LimiterEinstellung, u: &Umfeld) {
    let gesamt = ui.max_rect();
    let p = ui.painter().clone();
    let id = Id::unique(("osynth-limiter", u.plugin_id));
    let stand = meter_lesen(ui.ctx(), u);
    let erweitert = ist_erweitert(ui.ctx(), u.plugin_id);

    let pad = theme::abstand::L;
    let haupt_h = 52.0;
    let erw_h = if erweitert { 84.0 } else { 0.0 };
    let fuss_h = theme::H_M;
    let unten_h = haupt_h + erw_h + fuss_h + theme::abstand::XL;

    let meter_b = 92.0;
    let oben_unten = (gesamt.bottom() - unten_h).max(gesamt.top() + 90.0);
    let anzeige_r = Rect::from_min_max(pos2(gesamt.left() + pad, gesamt.top() + pad), pos2(gesamt.right() - pad - meter_b - theme::abstand::L, oben_unten));
    let meter_r = Rect::from_min_max(pos2(anzeige_r.right() + theme::abstand::L, anzeige_r.top()), pos2(gesamt.right() - pad, anzeige_r.bottom()));

    // 1. Echtzeit-Wellenform & Gain-Reduction-Verlauf
    verlauf_zeichnen(&p, anzeige_r, l, u, stand.gr_db);

    // 2. Ausgangs-True-Peak-Meter + TP / LUFS / GR Kennzahlen rechts
    meter_spalte_zeichnen(&p, meter_r, l.deckel_db as f32, stand, u.umgangen);

    // 3. Hauptleiste (Verstärkung, Deckel, Stil, 1:1, Erweitert): alle Elemente enden bündig auf `y_unten`
    let y_haupt = anzeige_r.bottom() + theme::abstand::M;
    let y_knob = y_haupt + theme::abstand::M;
    let y_feld = y_knob + (REGLER_H - FELD_H);
    let x0 = gesamt.left() + pad;
    let x1 = gesamt.right() - pad;

    let g_b = limiter_param::bereich(limiter_param::VERSTAERKUNG).unwrap();
    let g_txt = format!("+{} dB", theme::zahl(l.verstaerkung_db, 1));
    let r_gain = Rect::from_min_size(pos2(x0, y_knob), vec2(bedien::REGLER_B, REGLER_H));
    let ag = bedien::regler(
        ui,
        r_gain,
        id.with("gain"),
        &ReglerDaten {
            plugin_id: u.plugin_id,
            param_id: limiter_param::VERSTAERKUNG,
            name: "Verstärkung",
            hilfe: "Verstärkung",
            bereich: g_b,
            modell: l.verstaerkung_db,
            farbe: theme::AKZENT,
            zweipolig: false,
            gedimmt: u.umgangen,
            ersatz: Some(&g_txt),
        },
    );
    if let Some(v) = ag.neu {
        l.verstaerkung_db = v;
    }

    let d_b = limiter_param::bereich(limiter_param::DECKEL).unwrap();
    let d_txt = format!("{} dBTP", theme::zahl(l.deckel_db, 1));
    let r_deck = Rect::from_min_size(pos2(r_gain.right() + theme::abstand::M, y_knob), vec2(bedien::REGLER_B, REGLER_H));
    let ad = bedien::regler(
        ui,
        r_deck,
        id.with("deckel"),
        &ReglerDaten {
            plugin_id: u.plugin_id,
            param_id: limiter_param::DECKEL,
            name: "Deckel",
            hilfe: "Ausgangsdeckel",
            bereich: d_b,
            modell: l.deckel_db,
            farbe: theme::KNOB_VALUE,
            zweipolig: false,
            gedimmt: u.umgangen,
            ersatz: Some(&d_txt),
        },
    );
    if let Some(v) = ad.neu {
        l.deckel_db = v;
    }

    // Rechts in der Hauptleiste: 1:1 + Erweitert (knapp bemessen, damit Stil auch bei 620 px passt)
    let r_erw = Rect::from_min_size(pos2(x1 - 76.0, y_feld), vec2(76.0, FELD_H));
    let resp_erw = bedien::schalter(ui, r_erw, id.with("erweitert"), "Erweitert", "Erweiterte Parameter ein-/ausblenden", erweitert);
    if resp_erw.clicked() {
        erweitert_setzen(ui.ctx(), u.plugin_id, !erweitert);
    }

    let r_1zu1 = Rect::from_min_size(pos2(r_erw.left() - theme::abstand::S - 38.0, y_feld), vec2(38.0, FELD_H));
    auto_schalter(ui, r_1zu1, id.with("einheit"), "1:1", "1:1 Abhören (Unity Gain)", u, limiter_param::EINHEIT, &mut l.einheit_abhoeren, true);

    // Mitte der Hauptleiste: Stil-Umschalter (Klar | Transparent | Druckvoll | Laut | Sanft)
    let stil_x0 = r_deck.right() + theme::abstand::L;
    let stil_x1 = r_1zu1.left() - theme::abstand::L;
    if stil_x1 - stil_x0 > 120.0 {
        p.text(pos2(stil_x0, y_knob + 2.0), Align2::LEFT_CENTER, "Stil", theme::schrift(theme::FS_KLEIN), theme::T_3);
        let r_stil = Rect::from_min_max(pos2(stil_x0, y_feld), pos2(stil_x1, y_feld + FELD_H));
        let ctx = ui.ctx().clone();
        let b_stil = limiter_param::bereich(limiter_param::STIL).unwrap();
        let gezeigt = zeigen(&ctx, u.plugin_id, limiter_param::STIL, b_stil.normiert(l.stil as u8 as f64));
        let akt = b_stil.wert(gezeigt).round() as usize;
        if let Some(wahl) = bedien::umschalter(ui, r_stil, id.with("stil"), "Stil", &LimiterStil::NAMEN, akt) {
            l.stil = LimiterStil::aus_index(wahl);
            let resp = ui.interact(r_stil, id.with("stil-auto"), Sense::hover());
            bedient(&ctx, &resp, u.plugin_id, limiter_param::STIL, gezeigt, b_stil.normiert(wahl as f64));
        }
    }

    // 4. Optionale Experten-Leiste (Lookahead, Attack, Release, Kopplung Transienten & Release)
    // Dithering und Überabtastung starten an derselben Spaltenkante (`spalte_label`), damit beide
    // Umschalter senkrecht fluchten.
    let spalte_label = 92.0;
    let mut y_fuss = y_haupt + haupt_h + theme::abstand::XS;
    if erweitert {
        let y_l = y_haupt + haupt_h;
        widgets::linie_h(&p, x0, x1, y_l, theme::HAIR);
        let y_r = y_l + theme::abstand::M;
        let breite_5 = ((x1 - x0) - 4.0 * theme::abstand::M) / 5.0;
        let pos_k = |i: usize| Rect::from_min_size(pos2(x0 + i as f32 * (breite_5 + theme::abstand::M), y_r), vec2(breite_5, REGLER_H));

        let la_b = limiter_param::bereich(limiter_param::LOOKAHEAD).unwrap();
        if let Some(v) = bedien::regler(
            ui,
            pos_k(0),
            id.with("lookahead"),
            &ReglerDaten { plugin_id: u.plugin_id, param_id: limiter_param::LOOKAHEAD, name: "Lookahead", hilfe: "Lookahead", bereich: la_b, modell: l.lookahead_ms, farbe: theme::KNOB_VALUE, zweipolig: false, gedimmt: u.umgangen, ersatz: None },
        ).neu {
            l.lookahead_ms = v;
        }
        let att_b = limiter_param::bereich(limiter_param::ATTACK).unwrap();
        if let Some(v) = bedien::regler(
            ui,
            pos_k(1),
            id.with("attack"),
            &ReglerDaten { plugin_id: u.plugin_id, param_id: limiter_param::ATTACK, name: "Attack", hilfe: "Attack", bereich: att_b, modell: l.attack_ms, farbe: theme::KNOB_VALUE, zweipolig: false, gedimmt: u.umgangen, ersatz: None },
        ).neu {
            l.attack_ms = v;
        }
        let rel_b = limiter_param::bereich(limiter_param::RELEASE).unwrap();
        if let Some(v) = bedien::regler(
            ui,
            pos_k(2),
            id.with("release"),
            &ReglerDaten { plugin_id: u.plugin_id, param_id: limiter_param::RELEASE, name: "Release", hilfe: "Release", bereich: rel_b, modell: l.release_ms, farbe: theme::KNOB_VALUE, zweipolig: false, gedimmt: u.umgangen, ersatz: None },
        ).neu {
            l.release_ms = v;
        }
        let kt_b = limiter_param::bereich(limiter_param::KOPPLUNG_TRANSIENTEN).unwrap();
        if let Some(v) = bedien::regler(
            ui,
            pos_k(3),
            id.with("kopp_t"),
            &ReglerDaten { plugin_id: u.plugin_id, param_id: limiter_param::KOPPLUNG_TRANSIENTEN, name: "Trans.-Kopp.", hilfe: "Kopplung Transienten", bereich: kt_b, modell: l.kopplung_transienten, farbe: theme::KNOB_VALUE, zweipolig: false, gedimmt: u.umgangen, ersatz: None },
        ).neu {
            l.kopplung_transienten = v;
        }
        let kr_b = limiter_param::bereich(limiter_param::KOPPLUNG_RELEASE).unwrap();
        if let Some(v) = bedien::regler(
            ui,
            pos_k(4),
            id.with("kopp_r"),
            &ReglerDaten { plugin_id: u.plugin_id, param_id: limiter_param::KOPPLUNG_RELEASE, name: "Rel.-Kopp.", hilfe: "Kopplung Release", bereich: kr_b, modell: l.kopplung_release, farbe: theme::KNOB_VALUE, zweipolig: false, gedimmt: u.umgangen, ersatz: None },
        ).neu {
            l.kopplung_release = v;
        }

        // Zweite Zeile im Expertenbereich: Dithering-Auswahl
        let y_d = y_r + REGLER_H + theme::abstand::M;
        p.text(pos2(x0, y_d + theme::H_S / 2.0), Align2::LEFT_CENTER, "Dithering", theme::schrift(theme::FS_NEBEN), theme::T_3);
        // sechs Wortbreiten (Aus, 16 … 24 Bit): so breit, wie Platz ist
        let r_dith = Rect::from_min_size(pos2(x0 + spalte_label, y_d), vec2((x1 - x0 - spalte_label).min(330.0), theme::H_S));
        if let Some(w) = bedien::umschalter(ui, r_dith, id.with("dither"), "Dithering", &LimiterDither::NAMEN, l.dither as usize) {
            l.dither = LimiterDither::aus_index(w);
        }
        y_fuss = y_l + erw_h;
    }

    // 5. Fußzeile: Überabtastung, True Peak, DC-Filter, Latenz
    widgets::linie_h(&p, x0, x1, y_fuss - theme::abstand::XS, theme::HAIR);
    let yf = y_fuss + theme::abstand::XXS;
    p.text(pos2(x0, yf + theme::H_S / 2.0), Align2::LEFT_CENTER, "Überabtastung", theme::schrift(theme::FS_NEBEN), theme::T_3);
    // sechs Stufen (Aus, 2× … 32×)
    let r_os = Rect::from_min_size(pos2(x0 + spalte_label, yf), vec2(216.0, theme::H_S));
    if let Some(w) = bedien::umschalter(ui, r_os, id.with("os"), "Überabtastung", &LimiterUeberabtastung::NAMEN, l.ueberabtastung as usize) {
        l.ueberabtastung = LimiterUeberabtastung::aus_index(w);
    }

    let r_tp = Rect::from_min_size(pos2(r_os.right() + theme::abstand::M, yf), vec2(78.0, theme::H_S));
    auto_schalter(ui, r_tp, id.with("tp"), "True Peak", "True-Peak-Schutz", u, limiter_param::TRUE_PEAK, &mut l.true_peak, false);

    let r_dc = Rect::from_min_size(pos2(r_tp.right() + theme::abstand::S, yf), vec2(42.0, theme::H_S));
    auto_schalter(ui, r_dc, id.with("dc"), "DC", "DC-Filter (1,5 Hz)", u, limiter_param::DC_FILTER, &mut l.dc_filter, false);

    // Latenz: fest je Abtastrate (unabhängig von jeder Einstellung); gezeigt, sobald das Gerät rechnet
    let latenz_text = u
        .geteilt
        .map(|g| (g.anzeige.limiter.latenz_samples.load(std::sync::atomic::Ordering::Relaxed), g.anzeige.abtastrate.load(std::sync::atomic::Ordering::Relaxed)))
        .filter(|(_, rate)| *rate > 0)
        .map(|(samples, rate)| format!("Latenz {} ms", theme::zahl(samples as f64 * 1000.0 / rate as f64, 1)))
        .unwrap_or_else(|| "Latenz 7,5 ms".to_string());
    p.text(pos2(x1, yf + theme::H_S / 2.0), Align2::RIGHT_CENTER, &latenz_text, theme::schrift(theme::FS_NEBEN), theme::T_3);
}

fn verlauf_zeichnen(p: &egui::Painter, rect: Rect, l: &LimiterEinstellung, u: &Umfeld, akt_gr: f32) {
    let ppp = p.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    p.rect_filled(rect, theme::ecke_m(), theme::WELL);

    // Gitterlinien: −6, −12, −18, −24, −30 dB (Linien unter der Wellenform, Beschriftung darüber)
    let min_db = -36.0f32;
    let y_von_db = |db: f32| -> f32 {
        let t = ((db - min_db) / (0.0 - min_db)).clamp(0.0, 1.0);
        rect.bottom() - t * rect.height()
    };
    for &db_marke in &[-6.0f32, -12.0, -18.0, -24.0, -30.0] {
        let y = theme::snap(y_von_db(db_marke), ppp);
        p.line_segment([pos2(rect.left() + 1.0, y), pos2(rect.right() - 1.0, y)], theme::strich(ppp, theme::GRID));
    }

    // Verlaufsdaten als durchgängige Flächen (verhindert senkrechte Moiré-Streifen)
    let mut ring = [(0.0f32, 0.0f32, 0.0f32); LIMITER_VERLAUF_N];
    if let Some(g) = u.geteilt {
        g.anzeige.limiter_verlauf.lesen(&mut ring);
    }

    let innen = rect.shrink2(vec2(1.0, 1.0));
    let dx = innen.width() / (LIMITER_VERLAUF_N - 1) as f32;
    let mut ein_punkte: Vec<Pos2> = Vec::with_capacity(LIMITER_VERLAUF_N);
    let mut aus_punkte: Vec<Pos2> = Vec::with_capacity(LIMITER_VERLAUF_N);
    let mut gr_punkte: Vec<Pos2> = Vec::with_capacity(LIMITER_VERLAUF_N);

    for (i, &(ein, aus, gr)) in ring.iter().enumerate() {
        let x = innen.left() + i as f32 * dx;
        let ye = if ein > 1e-4 { y_von_db((20.0 * ein.log10()).clamp(min_db, 0.0)) } else { innen.bottom() };
        let ya = if aus > 1e-4 { y_von_db((20.0 * aus.log10()).clamp(min_db, 0.0)) } else { innen.bottom() };
        ein_punkte.push(pos2(x, ye));
        aus_punkte.push(pos2(x, ya));
        gr_punkte.push(pos2(x, y_von_db(-gr.max(0.0))));
    }

    let p_innen = p.with_clip_rect(innen.intersect(p.clip_rect()));
    kurve::flaeche(&p_innen, &ein_punkte, innen.bottom(), theme::deckend(theme::LIMITER_EIN, 0.25));
    kurve::flaeche(&p_innen, &aus_punkte, innen.bottom(), theme::deckend(theme::LIMITER_AUS, if u.umgangen { 0.24 } else { 0.46 }));
    if !u.umgangen {
        kurve::flaeche(&p_innen, &gr_punkte, innen.top(), theme::deckend(theme::AKZENT, 0.18));
    }

    // Deckel-Linie (Ceiling)
    let y_deck = theme::snap(y_von_db(l.deckel_db as f32), ppp);
    p_innen.line_segment([pos2(innen.left(), y_deck), pos2(innen.right(), y_deck)], theme::strich(ppp, theme::deckend(theme::AKZENT, 0.55)));

    // GR-Kurve oben
    if !u.umgangen && gr_punkte.len() >= 2 {
        p_innen.add(Shape::line(gr_punkte, Stroke::new(1.8, theme::AKZENT)));
    }

    // dB-Skalenbeschriftung über der Wellenform (mit dezenter Hinterlegung für klaren Kontrast)
    let skala_font = theme::schrift(theme::FS_MIKRO);
    for &db_marke in &[-6.0f32, -12.0, -18.0, -24.0, -30.0] {
        let y = y_von_db(db_marke);
        let txt = format!("{} dB", theme::zahl(db_marke as f64, 0));
        let tb = malen::textbreite(&p_innen, &txt, skala_font.clone());
        let pill = Rect::from_min_size(pos2(innen.left() + theme::abstand::XS, y - 13.0), vec2(tb + theme::abstand::S, 12.0));
        p_innen.rect_filled(pill, theme::ecke_s(), theme::deckend(theme::WELL, 0.72));
        p_innen.text(pill.center(), Align2::CENTER_CENTER, &txt, skala_font.clone(), theme::T_2);
    }

    // Aktuelle GR-Zahl oben rechts im Verlauf (hinterlegt, damit die gelbe GR-Kurve nie durchläuft)
    if akt_gr > 0.05 && !u.umgangen {
        let txt = format!("−{} dB", theme::zahl(akt_gr as f64, 1));
        let font = theme::schrift_semibold(theme::FS_TEXT);
        let tb = malen::textbreite(&p_innen, &txt, font.clone());
        let pill = Rect::from_min_size(pos2(innen.right() - theme::abstand::S - tb - theme::abstand::M, innen.top() + theme::abstand::XS), vec2(tb + theme::abstand::M, theme::H_XS));
        p_innen.rect_filled(pill, theme::ecke_s(), theme::deckend(theme::WELL, 0.80));
        p_innen.text(pill.center(), Align2::CENTER_CENTER, &txt, font, theme::AKZENT);
    }

    malen::rahmen(p, rect, theme::RADIUS_M, theme::LINE);
}

fn meter_spalte_zeichnen(p: &egui::Painter, rect: Rect, deckel_db: f32, stand: MeterStand, umgangen: bool) {
    let ppp = p.pixels_per_point();
    let zahlen_h = 62.0;
    let kopf_h = 14.0;
    let balken_r = Rect::from_min_max(pos2(rect.left(), rect.top() + kopf_h), pos2(rect.right(), (rect.bottom() - zahlen_h).max(rect.top() + kopf_h + 40.0)));
    let zahlen_r = Rect::from_min_max(pos2(rect.left(), balken_r.bottom() + theme::abstand::S), rect.max);

    // 3 Balken nebeneinander: Ausgang L, Ausgang R (einheitlich grün/gelb/rot), GR (Bernstein von oben)
    let b = ((balken_r.width() - 2.0 * theme::abstand::XS) / 3.0).max(8.0);
    for (i, (label, val)) in [("L", stand.aus_l), ("R", stand.aus_r)].into_iter().enumerate() {
        let col = Rect::from_min_size(pos2(balken_r.left() + i as f32 * (b + theme::abstand::XS), balken_r.top()), vec2(b, balken_r.height()));
        p.text(pos2(col.center().x, rect.top() + 5.0), Align2::CENTER_CENTER, label, theme::schrift(theme::FS_KLEIN), theme::T_3);
        let anteil = if umgangen { 0.0 } else { widgets::pegel_anteil(widgets::lin_zu_db(val)) };
        widgets::pegel_senkrecht(p, col, anteil, 0.0);
        // Deckel-Marke auf derselben Skala
        let dn = widgets::pegel_anteil(deckel_db);
        let dy = theme::snap(col.bottom() - dn * col.height(), ppp);
        p.line_segment([pos2(col.left(), dy), pos2(col.right(), dy)], theme::strich_stark(ppp, theme::AKZENT));
    }

    // GR-Meter (rechts, wächst von oben nach unten bis 24 dB)
    let gr_col = Rect::from_min_size(pos2(balken_r.left() + 2.0 * (b + theme::abstand::XS), balken_r.top()), vec2(b, balken_r.height()));
    p.text(pos2(gr_col.center().x, rect.top() + 5.0), Align2::CENTER_CENTER, "GR", theme::schrift(theme::FS_KLEIN), theme::T_3);
    p.rect_filled(gr_col, 0.0, theme::WELL);
    if !umgangen && stand.gr_db > 0.05 {
        let norm = (stand.gr_db / 24.0).clamp(0.0, 1.0);
        let fill = Rect::from_min_size(gr_col.min, vec2(gr_col.width(), gr_col.height() * norm));
        p.rect_filled(fill, 0.0, theme::AKZENT);
    }

    // Digitale Kennzahlen unten rechts: TP, LUFS, GR
    let zeile = |idx: usize, name: &str, wert: String, farbe: Color32| {
        let y = zahlen_r.top() + idx as f32 * 19.0 + 8.0;
        p.text(pos2(zahlen_r.left(), y), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_KLEIN), theme::T_3);
        p.text(pos2(zahlen_r.right(), y), Align2::RIGHT_CENTER, &wert, theme::schrift_medium(theme::FS_NEBEN), if umgangen { theme::T_3 } else { farbe });
    };
    zeile(0, "TP", db_anzeige(stand.tp_db, "dB"), if stand.tp_db > deckel_db + 0.05 { theme::RED } else { theme::T_HI });
    zeile(1, "LUFS", db_anzeige(stand.lufs, ""), theme::T);
    zeile(2, "GR", format!("−{} dB", theme::zahl(stand.gr_max_db as f64, 1)), if stand.gr_max_db > 0.05 { theme::AKZENT } else { theme::T_2 });
}

/// Kurzfassung des Limiters in der Geräte-Kette.
pub fn kurz(ui: &mut Ui, rect: Rect, l: &mut LimiterEinstellung, u: &Umfeld) {
    let p = ui.painter().clone();
    let stand = meter_lesen(ui.ctx(), u);
    let r = rect.shrink2(vec2(theme::abstand::M, theme::abstand::S));
    if r.height() < 36.0 {
        return;
    }

    let gain_txt = format!("+{} dB", theme::zahl(l.verstaerkung_db, 1));
    let deck_txt = format!("{} dBTP", theme::zahl(l.deckel_db, 1));
    let farbe = if u.umgangen { theme::T_3 } else { theme::T_HI };

    p.text(pos2(r.left(), r.top() + 7.0), Align2::LEFT_CENTER, "Verstärkung", theme::schrift(theme::FS_KLEIN), theme::T_3);
    p.text(pos2(r.right(), r.top() + 7.0), Align2::RIGHT_CENTER, &gain_txt, theme::schrift_semibold(theme::FS_TEXT), farbe);

    p.text(pos2(r.left(), r.top() + 24.0), Align2::LEFT_CENTER, "Deckel", theme::schrift(theme::FS_KLEIN), theme::T_3);
    p.text(pos2(r.right(), r.top() + 24.0), Align2::RIGHT_CENTER, &deck_txt, theme::schrift_medium(theme::FS_NEBEN), if u.umgangen { theme::T_3 } else { theme::T });

    let mut zusatz = l.stil.name().to_string();
    if l.true_peak {
        zusatz.push_str(" · TP");
    }
    if l.ueberabtastung != LimiterUeberabtastung::Aus {
        zusatz.push_str(" · ");
        zusatz.push_str(LimiterUeberabtastung::NAMEN[l.ueberabtastung as usize]);
    }
    if l.einheit_abhoeren {
        zusatz.push_str(" · 1:1");
    }
    p.text(pos2(r.left(), r.top() + 42.0), Align2::LEFT_CENTER, &zusatz, theme::schrift(theme::FS_KLEIN), if u.umgangen { theme::T_3 } else { theme::AKZENT });

    // Mini-GR-Balken unten
    let gr_r = Rect::from_min_max(pos2(r.left(), r.bottom() - 10.0), pos2(r.right(), r.bottom()));
    p.rect_filled(gr_r, theme::ecke_s(), theme::WELL);
    if !u.umgangen && stand.gr_db > 0.05 {
        let norm = (stand.gr_db / 18.0).clamp(0.0, 1.0);
        let fill = Rect::from_min_size(pos2(gr_r.right() - gr_r.width() * norm, gr_r.top()), vec2(gr_r.width() * norm, gr_r.height()));
        p.rect_filled(fill, theme::ecke_s(), theme::AKZENT);
    }
}
