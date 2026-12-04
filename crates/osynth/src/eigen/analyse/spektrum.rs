//! Modul 1 von OSYNTH Analyse (`OSY-111`): Spektrum & Mid/Side-Frequenzansicht
//! (Voxengo-SPAN- / Dan-Worrall-Stil in der OSYNTH-A-Linie).
//!
//! * Deckungsgleiche **Mid- und Side-Kurven** auf derselben Log-Frequenz- & dB-Achse,
//!   inkl. klarer roter Warn-Markierung überall dort, wo **`Side > Mid`** (Mono-Wegbruch).
//! * Umschaltbar auf `Mid/Side`, `Stereo (L+R)`, `L / R getrennt`, `Mono`.
//! * Neigung (`0` / `3` / `4,5 dB/Okt`, Standard `4,5 dB/Okt`), FFT (`2048`…`16384`),
//!   Oktav-Glättung (`Keine` / `1/12` / `1/6` / `1/3 Okt`), Abfall, **Hold** & **Peak-Hold** + Reset.
//! * **Cursor-Leiste im Display:** Frequenz (`Hz`/`kHz`), musikalische Note + Cent (`G8 −10 ct`),
//!   Pegel (`dB`) und **`Delta`** (`Mid − Side` bzw. `Side > Mid` in dB an der Cursor-Frequenz).
use super::zustand::AnalyseUiZustand;
use crate::eigen::eq::klavier;
use crate::eigen::{Umfeld, kurve};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Mesh, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};
use osynth_geraete::analyse::{SPEKTRUM_BODEN_DB, SpektrumSpur};
use osynth_modell::analyse::{AnalyseEinstellung, SpektrumKanal};

const F_MIN: f32 = 20.0;
const F_MAX: f32 = 20_000.0;
const DB_OBEN: f32 = 0.0;
const DB_UNTEN: f32 = -90.0;

const FREQ_HAUPT: [f32; 10] = [20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0];
const FREQ_FEIN: [f32; 14] = [30.0, 40.0, 60.0, 80.0, 150.0, 300.0, 400.0, 600.0, 800.0, 1500.0, 3000.0, 4000.0, 6000.0, 8000.0];

#[inline]
fn x_von_f(feld: Rect, f: f32) -> f32 {
    let t = (f.clamp(F_MIN, F_MAX) / F_MIN).ln() / (F_MAX / F_MIN).ln();
    feld.left() + feld.width() * t
}

#[inline]
fn f_von_x(feld: Rect, x: f32) -> f32 {
    let t = ((x - feld.left()) / feld.width().max(1.0)).clamp(0.0, 1.0);
    F_MIN * (F_MAX / F_MIN).powf(t)
}

#[inline]
fn y_von_db(feld: Rect, db: f32) -> f32 {
    let t = ((DB_OBEN - db) / (DB_OBEN - DB_UNTEN)).clamp(0.0, 1.0);
    feld.top() + feld.height() * t
}

#[inline]
fn db_von_y(feld: Rect, y: f32) -> f32 {
    let t = ((y - feld.top()) / feld.height().max(1.0)).clamp(0.0, 1.0);
    DB_OBEN - t * (DB_OBEN - DB_UNTEN)
}

fn freq_text(f: f32) -> String {
    if f >= 10_000.0 {
        format!("{} kHz", theme::zahl(f as f64 / 1000.0, 1))
    } else if f >= 1000.0 {
        format!("{} kHz", theme::zahl(f as f64 / 1000.0, 2))
    } else if f >= 100.0 {
        format!("{} Hz", theme::zahl(f as f64, 0))
    } else {
        format!("{} Hz", theme::zahl(f as f64, 1))
    }
}

fn note_cent_text(f: f32) -> String {
    let t = klavier::ton_von(f as f64);
    let n = t.round();
    let cent = ((t - n) * 100.0).round() as i32;
    let vz = if cent < 0 { "−" } else { "+" };
    format!("{} {vz}{:02} ct", klavier::tonname(n as i32), cent.abs())
}

fn db_kurz_text(db: f32) -> String {
    if db <= SPEKTRUM_BODEN_DB + 1.0 {
        "−∞ dB".to_string()
    } else {
        format!("{} dB", theme::zahl(db as f64, 1))
    }
}

fn delta_text(delta: f32) -> String {
    if delta >= 0.05 {
        format!("+{} dB", theme::zahl(delta as f64, 1))
    } else {
        format!("{} dB", theme::zahl(delta as f64, 1))
    }
}

/// Füllt die Differenzfläche zwischen `oben_pts` und `unten_pts` nur dort, wo `oben_pts[i].y < unten_pts[i].y`
/// (in Bildschirmkoordinaten: also überall, wo `Side > Mid`!).
fn flaeche_ueber(p: &egui::Painter, side_pts: &[Pos2], mid_pts: &[Pos2], fill: Color32, kante: Color32) {
    let n = side_pts.len().min(mid_pts.len());
    if n < 2 {
        return;
    }
    let mut mesh = Mesh::default();
    let mut kante_seg: Vec<Pos2> = Vec::new();

    for i in 0..n - 1 {
        let s0 = side_pts[i];
        let s1 = side_pts[i + 1];
        let m0 = mid_pts[i];
        let m1 = mid_pts[i + 1];
        let u0 = s0.y < m0.y - 0.3;
        let u1 = s1.y < m1.y - 0.3;
        if u0 || u1 {
            let y_top0 = s0.y.min(m0.y);
            let y_bot0 = m0.y;
            let y_top1 = s1.y.min(m1.y);
            let y_bot1 = m1.y;
            let base = mesh.vertices.len() as u32;
            mesh.colored_vertex(pos2(s0.x, y_top0), fill);
            mesh.colored_vertex(pos2(s0.x, y_bot0), fill);
            mesh.colored_vertex(pos2(s1.x, y_top1), fill);
            mesh.colored_vertex(pos2(s1.x, y_bot1), fill);
            mesh.add_triangle(base, base + 1, base + 2);
            mesh.add_triangle(base + 1, base + 3, base + 2);

            if kante_seg.is_empty() {
                kante_seg.push(pos2(s0.x, y_top0));
            }
            kante_seg.push(pos2(s1.x, y_top1));
        } else if kante_seg.len() >= 2 {
            p.add(Shape::line(std::mem::take(&mut kante_seg), Stroke::new(2.0, kante)));
        } else {
            kante_seg.clear();
        }
    }
    if !mesh.indices.is_empty() {
        p.add(Shape::mesh(mesh));
    }
    if kante_seg.len() >= 2 {
        p.add(Shape::line(kante_seg, Stroke::new(2.0, kante)));
    }
}

/// Zeichnet die Spektrum- & Mid/Side-Frequenzansicht in `rect`.
pub fn zeichnen(ui: &mut Ui, rect: Rect, id: Id, e: &AnalyseEinstellung, z: &AnalyseUiZustand, u: &Umfeld) {
    let ppp = ui.pixels_per_point();
    let rect = kurve::auf_pixel(rect, ppp);
    let p_out = ui.painter().clone();
    p_out.rect_filled(rect, theme::ecke_m(), theme::oled());
    if rect.width() < 80.0 || rect.height() < 56.0 {
        p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
        return;
    }

    let p = kurve::beschnitten(ui, rect);
    let gross = rect.width() >= 340.0 && rect.height() >= 150.0;
    let kopf_h = if rect.height() >= 115.0 { 20.0 } else { 15.0 };
    let achse_b_h = if rect.height() >= 96.0 { 15.0 } else { 4.0 };
    let achse_r_b = if rect.width() >= 200.0 { 26.0 } else { 4.0 };

    let kopf_r = Rect::from_min_size(rect.min, vec2(rect.width(), kopf_h));
    let feld = Rect::from_min_max(
        pos2(rect.left() + theme::abstand::XS, kopf_r.bottom() + 1.0),
        pos2(rect.right() - achse_r_b, rect.bottom() - achse_b_h),
    );
    if feld.width() < 32.0 || feld.height() < 24.0 {
        p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
        return;
    }

    let resp = ui.interact(feld, id.with("spektrum-feld"), Sense::hover());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Canvas, true, "Spektrum Anzeige"));

    // 1. Frequenz- & dB-Raster
    for f in FREQ_FEIN {
        if gross {
            let x = x_von_f(feld, f);
            widgets::linie_v(&p, x, feld.top(), feld.bottom(), theme::kurve_raster_fein());
        }
    }
    for f in FREQ_HAUPT {
        let x = x_von_f(feld, f);
        widgets::linie_v(&p, x, feld.top(), feld.bottom(), theme::kurve_raster());
        if achse_b_h >= 12.0 {
            let zeigen = gross || matches!(f as u32, 20 | 100 | 500 | 1000 | 5000 | 20_000);
            if zeigen {
                let align = if f <= 21.0 {
                    Align2::LEFT_BOTTOM
                } else if f >= 19_500.0 {
                    Align2::RIGHT_BOTTOM
                } else {
                    Align2::CENTER_BOTTOM
                };
                p.text(
                    pos2(x, rect.bottom() - 1.5),
                    align,
                    kurve::frequenz_kurz(f as f64),
                    theme::schrift(theme::FS_MIKRO),
                    theme::OLED_DIM,
                );
            }
        }
    }

    let db_schritt = if feld.height() >= 160.0 { 12.0 } else { 18.0 };
    let mut db_linie = 0.0f32;
    while db_linie >= DB_UNTEN {
        let y = y_von_db(feld, db_linie);
        let farbe = if db_linie == 0.0 || (db_linie + 12.0).abs() < 0.1 {
            theme::kurve_raster_null()
        } else {
            theme::kurve_raster()
        };
        widgets::linie_h(&p, feld.left(), feld.right(), y, farbe);
        if achse_r_b >= 20.0 && db_linie < -1.0 && db_linie > DB_UNTEN + 4.0 {
            p.text(
                pos2(rect.right() - 3.0, y),
                Align2::RIGHT_CENTER,
                kurve::db_kurz(db_linie as f64),
                theme::schrift(theme::FS_MIKRO),
                theme::OLED_DIM,
            );
        }
        db_linie -= db_schritt;
    }

    // 2. Kurven berechnen (auf Pixelraster ausgedünnt, 2-pt-Schritte für seidige Kurven)
    let dimm = if u.umgangen { 0.35 } else { 1.0 };
    let neigung = e.spektrum_neigung.db_pro_oktave();
    let glatt = e.spektrum_glaettung;
    let spalten = ((feld.width() / 2.0).ceil() as usize).clamp(48, 420);

    let kurve_punkte = |spur: SpektrumSpur, peak: bool| -> Vec<Pos2> {
        let mut pts = Vec::with_capacity(spalten + 1);
        for i in 0..=spalten {
            let t0 = (i as f32 - 0.5).max(0.0) / spalten as f32;
            let t1 = (i as f32 + 0.5).min(spalten as f32) / spalten as f32;
            let f0 = F_MIN * (F_MAX / F_MIN).powf(t0);
            let f1 = F_MIN * (F_MAX / F_MIN).powf(t1);
            let d = z.spektrum.db_bereich(spur, f0, f1, neigung, glatt, peak);
            let x = feld.left() + feld.width() * (i as f32 / spalten as f32);
            let y = y_von_db(feld, d);
            pts.push(pos2(x, y));
        }
        pts
    };

    let y_basis = feld.bottom();
    let dicke = if gross { 1.7 } else { 1.4 };

    match e.spektrum_kanal {
        SpektrumKanal::MidSide => {
            let mid_pts = kurve_punkte(SpektrumSpur::Mid, false);
            let side_pts = kurve_punkte(SpektrumSpur::Side, false);
            // Mid-Fläche + Side-Fläche deckungsgleich übereinander
            kurve::flaeche(&p, &mid_pts, y_basis, theme::deckend(theme::ANALYSE_MID, 0.24 * dimm));
            kurve::flaeche(&p, &side_pts, y_basis, theme::deckend(theme::ANALYSE_SIDE, 0.24 * dimm));
            // Klare farbliche Warn-Markierung überall dort, wo Side > Mid!
            flaeche_ueber(
                &p,
                &side_pts,
                &mid_pts,
                theme::deckend(theme::ANALYSE_SIDE_UEBER, 0.44 * dimm),
                theme::deckend(theme::ANALYSE_SIDE_UEBER, 0.95 * dimm),
            );
            kurve::linie(&p, &mid_pts, dicke, theme::deckend(theme::ANALYSE_MID, 0.94 * dimm));
            kurve::linie(&p, &side_pts, dicke, theme::deckend(theme::ANALYSE_SIDE, 0.92 * dimm));

            if e.spektrum_peak_hold {
                let mid_pk = kurve_punkte(SpektrumSpur::Mid, true);
                let side_pk = kurve_punkte(SpektrumSpur::Side, true);
                kurve::linie(&p, &mid_pk, theme::linie(ppp), theme::deckend(theme::ANALYSE_MID, 0.48 * dimm));
                kurve::linie(&p, &side_pk, theme::linie(ppp), theme::deckend(theme::ANALYSE_SIDE, 0.48 * dimm));
            }
        }
        SpektrumKanal::Stereo => {
            let st_pts = kurve_punkte(SpektrumSpur::Stereo, false);
            kurve::flaeche(&p, &st_pts, y_basis, theme::deckend(theme::ANALYSE_STEREO, 0.18 * dimm));
            kurve::linie(&p, &st_pts, dicke, theme::deckend(theme::ANALYSE_STEREO, 0.92 * dimm));
            if e.spektrum_peak_hold {
                let pk = kurve_punkte(SpektrumSpur::Stereo, true);
                kurve::linie(&p, &pk, theme::linie(ppp), theme::deckend(theme::ANALYSE_PEAK, 0.62 * dimm));
            }
        }
        SpektrumKanal::LinksRechts => {
            let l_pts = kurve_punkte(SpektrumSpur::Links, false);
            let r_pts = kurve_punkte(SpektrumSpur::Rechts, false);
            kurve::flaeche(&p, &l_pts, y_basis, theme::deckend(theme::ANALYSE_LINKS, 0.20 * dimm));
            kurve::flaeche(&p, &r_pts, y_basis, theme::deckend(theme::ANALYSE_RECHTS, 0.20 * dimm));
            kurve::linie(&p, &l_pts, dicke, theme::deckend(theme::ANALYSE_LINKS, 0.92 * dimm));
            kurve::linie(&p, &r_pts, dicke, theme::deckend(theme::ANALYSE_RECHTS, 0.92 * dimm));
            if e.spektrum_peak_hold {
                let l_pk = kurve_punkte(SpektrumSpur::Links, true);
                let r_pk = kurve_punkte(SpektrumSpur::Rechts, true);
                kurve::linie(&p, &l_pk, theme::linie(ppp), theme::deckend(theme::ANALYSE_LINKS, 0.45 * dimm));
                kurve::linie(&p, &r_pk, theme::linie(ppp), theme::deckend(theme::ANALYSE_RECHTS, 0.45 * dimm));
            }
        }
        SpektrumKanal::Mono => {
            let m_pts = kurve_punkte(SpektrumSpur::Mid, false);
            kurve::flaeche(&p, &m_pts, y_basis, theme::deckend(theme::ANALYSE_MID, 0.22 * dimm));
            kurve::linie(&p, &m_pts, dicke, theme::deckend(theme::ANALYSE_MID, 0.94 * dimm));
            if e.spektrum_peak_hold {
                let pk = kurve_punkte(SpektrumSpur::Mid, true);
                kurve::linie(&p, &pk, theme::linie(ppp), theme::deckend(theme::ANALYSE_PEAK, 0.58 * dimm));
            }
        }
    }

    // 3. Cursor-Fadenkreuz & Telemetrie-Kopfzeile (Hz · Note + Cent · Delta · dB)
    widgets::linie_h(&p, rect.left(), rect.right(), kopf_r.bottom(), theme::OLED_DIV);
    let hover = resp.hover_pos().filter(|pos| feld.contains(*pos));
    let cy = kopf_r.center().y;

    let (anzeige_f, cursor_db_opt) = if let Some(pos) = hover {
        let fx = f_von_x(feld, pos.x);
        let dy = db_von_y(feld, pos.y);
        // Fadenkreuz
        widgets::linie_v(&p, pos.x, feld.top(), feld.bottom(), theme::deckend(theme::ANALYSE_PEAK, 0.45));
        widgets::linie_h(&p, feld.left(), feld.right(), pos.y, theme::deckend(theme::ANALYSE_PEAK, 0.35));
        // Punkte auf den Kurven an der Cursor-Frequenz
        match e.spektrum_kanal {
            SpektrumKanal::MidSide => {
                let dm = z.spektrum.db_bei(SpektrumSpur::Mid, fx, neigung, glatt, false);
                let ds = z.spektrum.db_bei(SpektrumSpur::Side, fx, neigung, glatt, false);
                p.circle_filled(pos2(pos.x, y_von_db(feld, dm)), 3.2, theme::ANALYSE_MID);
                p.circle_filled(pos2(pos.x, y_von_db(feld, ds)), 3.2, if ds > dm { theme::ANALYSE_SIDE_UEBER } else { theme::ANALYSE_SIDE });
            }
            SpektrumKanal::LinksRechts => {
                let dl = z.spektrum.db_bei(SpektrumSpur::Links, fx, neigung, glatt, false);
                let dr = z.spektrum.db_bei(SpektrumSpur::Rechts, fx, neigung, glatt, false);
                p.circle_filled(pos2(pos.x, y_von_db(feld, dl)), 3.0, theme::ANALYSE_LINKS);
                p.circle_filled(pos2(pos.x, y_von_db(feld, dr)), 3.0, theme::ANALYSE_RECHTS);
            }
            SpektrumKanal::Stereo => {
                let d = z.spektrum.db_bei(SpektrumSpur::Stereo, fx, neigung, glatt, false);
                p.circle_filled(pos2(pos.x, y_von_db(feld, d)), 3.0, theme::ANALYSE_STEREO);
            }
            SpektrumKanal::Mono => {
                let d = z.spektrum.db_bei(SpektrumSpur::Mid, fx, neigung, glatt, false);
                p.circle_filled(pos2(pos.x, y_von_db(feld, d)), 3.0, theme::ANALYSE_MID);
            }
        }
        (Some(fx), Some(dy))
    } else {
        let haupt_spur = match e.spektrum_kanal {
            SpektrumKanal::MidSide | SpektrumKanal::Mono => SpektrumSpur::Mid,
            SpektrumKanal::Stereo => SpektrumSpur::Stereo,
            SpektrumKanal::LinksRechts => SpektrumSpur::Links,
        };
        (z.spektrum.spitzen_frequenz(haupt_spur, neigung).map(|(f, _)| f), None)
    };

    let mut lx = kopf_r.left() + theme::abstand::S;
    let font_val = theme::schrift_semibold(theme::FS_MIKRO);
    let font_dim = theme::schrift(theme::FS_MIKRO);

    if let Some(f) = anzeige_f {
        let ft = freq_text(f);
        let fr = p.text(pos2(lx, cy), Align2::LEFT_CENTER, &ft, font_val.clone(), theme::OLED_TEXT);
        lx = fr.right() + theme::abstand::M;

        if kopf_r.width() >= 210.0 {
            let nt = note_cent_text(f);
            let nr = p.text(pos2(lx, cy), Align2::LEFT_CENTER, &nt, font_dim.clone(), theme::ANALYSE_PEAK);
            lx = nr.right() + theme::abstand::M;
        }

        // Delta M−S bzw. L−R in dB an der Cursor-/Spitzen-Frequenz
        if kopf_r.width() >= 270.0 {
            match e.spektrum_kanal {
                SpektrumKanal::MidSide => {
                    let dm = z.spektrum.db_bei(SpektrumSpur::Mid, f, neigung, glatt, false);
                    let ds = z.spektrum.db_bei(SpektrumSpur::Side, f, neigung, glatt, false);
                    if dm > SPEKTRUM_BODEN_DB + 1.0 || ds > SPEKTRUM_BODEN_DB + 1.0 {
                        let diff = dm - ds;
                        let (lbl, col) = if diff < 0.0 {
                            (format!("Δ S>M {}", delta_text(-diff)), theme::ANALYSE_SIDE_UEBER)
                        } else {
                            (format!("Δ M−S {}", delta_text(diff)), theme::ANALYSE_MID)
                        };
                        let dr = p.text(pos2(lx, cy), Align2::LEFT_CENTER, &lbl, font_val.clone(), col);
                        lx = dr.right() + theme::abstand::M;
                    }
                }
                SpektrumKanal::LinksRechts => {
                    let dl = z.spektrum.db_bei(SpektrumSpur::Links, f, neigung, glatt, false);
                    let dr_v = z.spektrum.db_bei(SpektrumSpur::Rechts, f, neigung, glatt, false);
                    if dl > SPEKTRUM_BODEN_DB + 1.0 || dr_v > SPEKTRUM_BODEN_DB + 1.0 {
                        let lbl = format!("Δ L−R {}", delta_text(dl - dr_v));
                        let rr = p.text(pos2(lx, cy), Align2::LEFT_CENTER, &lbl, font_val.clone(), theme::ANALYSE_LINKS);
                        lx = rr.right() + theme::abstand::M;
                    }
                }
                _ => {}
            }
        }

        // Rechter Pegel-Wert (Cursor-dB oder Kurvenpegel an Spitzenfrequenz)
        let db_val = cursor_db_opt.unwrap_or_else(|| {
            let sp = match e.spektrum_kanal {
                SpektrumKanal::MidSide | SpektrumKanal::Mono => SpektrumSpur::Mid,
                SpektrumKanal::Stereo => SpektrumSpur::Stereo,
                SpektrumKanal::LinksRechts => SpektrumSpur::Links,
            };
            z.spektrum.db_bei(sp, f, neigung, glatt, false)
        });
        let db_r = p.text(
            pos2(kopf_r.right() - theme::abstand::S, cy),
            Align2::RIGHT_CENTER,
            db_kurz_text(db_val),
            font_val.clone(),
            theme::OLED_TEXT,
        );

        // Farblegende rechts vor dem Pegel, wenn genug Platz ist
        if e.spektrum_kanal == SpektrumKanal::MidSide && db_r.left() - lx >= 112.0 {
            let mut rx = db_r.left() - theme::abstand::L;
            for &(txt, col) in &[("S>M", theme::ANALYSE_SIDE_UEBER), ("SIDE", theme::ANALYSE_SIDE), ("MID", theme::ANALYSE_MID)] {
                let tr = p.text(pos2(rx, cy), Align2::RIGHT_CENTER, txt, font_val.clone(), col);
                rx = tr.left() - theme::abstand::S;
            }
        } else if e.spektrum_kanal == SpektrumKanal::LinksRechts && db_r.left() - lx >= 64.0 {
            let mut rx = db_r.left() - theme::abstand::L;
            for &(txt, col) in &[("R", theme::ANALYSE_RECHTS), ("L", theme::ANALYSE_LINKS)] {
                let tr = p.text(pos2(rx, cy), Align2::RIGHT_CENTER, txt, font_val.clone(), col);
                rx = tr.left() - theme::abstand::S;
            }
        }
    } else {
        // Ruhe-Anzeige ohne Signal
        let info = format!(
            "{} · {} · {} · {}",
            e.spektrum_kanal.kurz(),
            e.spektrum_neigung.kurz(),
            e.spektrum_fft.kurz(),
            e.spektrum_glaettung.kurz()
        );
        p.text(pos2(lx, cy), Align2::LEFT_CENTER, info, font_dim, theme::OLED_DIM);
        if e.spektrum_kanal == SpektrumKanal::MidSide && kopf_r.width() >= 220.0 {
            let mut rx = kopf_r.right() - theme::abstand::S;
            for &(txt, col) in &[("S>M", theme::ANALYSE_SIDE_UEBER), ("SIDE", theme::ANALYSE_SIDE), ("MID", theme::ANALYSE_MID)] {
                let tr = p.text(pos2(rx, cy), Align2::RIGHT_CENTER, txt, font_val.clone(), col);
                rx = tr.left() - theme::abstand::S;
            }
        }
    }

    if e.spektrum_hold {
        let hr = Rect::from_min_size(pos2(feld.left() + theme::abstand::S, feld.top() + theme::abstand::XS), vec2(40.0, 15.0));
        p.rect_filled(hr, theme::ecke_s(), theme::deckend(theme::akzent(), 0.25));
        p.rect_stroke(hr, theme::ecke_s(), theme::strich(ppp, theme::akzent()), StrokeKind::Inside);
        p.text(hr.center(), Align2::CENTER_CENTER, "HOLD", theme::schrift_semibold(theme::FS_MIKRO), theme::akzent());
    }

    p_out.rect_stroke(rect, theme::ecke_m(), theme::strich(ppp, theme::oled_bezel()), StrokeKind::Inside);
}
