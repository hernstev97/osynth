//! Analyzer der Multiband-Dynamik: Spektren vor und nach der Bearbeitung und der Sidechain auf
//! der grauen Skala (fest 0 bis −100 dB, wie im Vorbild).
//!
//! Die Oberfläche rechnet die Spektren aus den Abgriffen der Engine
//! (`osynth_geraete::bausteine::spektrum`), je Bild höchstens einmal, und die Spalten der Anzeige
//! nur dann neu, wenn neue Samples kamen, eine Kurve noch abfällt oder sich Fenster oder
//! Einstellungen geändert haben. Läuft nichts, fordert der Analyzer kein neues Bild an.
use super::anzeige::Plan;
use super::{PAL, zustand};
use crate::eigen::Umfeld;
use crate::eigen::kurve;
use crate::eigen::vorbild::{self, deck, hex};
use eframe::egui::{self, Id, Pos2, Stroke, Ui, pos2};
use osynth_geraete::AbgriffOrt;
use osynth_geraete::bausteine::spektrum::{self, Spektrum};
use osynth_modell::{EQ_ANALYZER_ABFALL, EQ_ANALYZER_PUNKTE, MbEinstellung};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

/// Abstand der Spalten der Anzeige in Punkten
const SPALTE: f32 = 2.0;
/// Linie des Spektrums nach der Bearbeitung
const NACH: egui::Color32 = hex(0x82857f);
/// Spektrum der Sidechain (im Vorbild nicht belegt): helles Türkis, nur Umriss
const SIDECHAIN: egui::Color32 = hex(0x5fc9c0);
/// Unterster Pegel der grauen Skala in dB
pub const BODEN_DB: f32 = -100.0;

struct Speicher {
    /// vor, nach, Sidechain
    spektren: [Spektrum; 3],
    punkte: usize,
    bild: u64,
    /// geglättete dB je Spalte (mit der gewählten Neigung); leer = nichts zu zeigen
    spalten: [Vec<f32>; 3],
    /// wofür `spalten` gerechnet wurde: (linker Rand, Breite, Neigung, Anzahl, Achse von, bis)
    lage: (f32, f32, f64, usize, f64, f64),
    /// je Quelle: Ohne neue Samples hat sich zuletzt nichts mehr bewegt (ausgeklungen)
    ruht: [bool; 3],
}

fn speicher_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-mb-analyzer", plugin_id))
}

fn speicher(ctx: &egui::Context, plugin_id: &str, punkte: usize) -> Arc<Mutex<Speicher>> {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(speicher_id(plugin_id), || {
            Arc::new(Mutex::new(Speicher {
                spektren: [Spektrum::neu(punkte), Spektrum::neu(punkte), Spektrum::neu(punkte)],
                punkte,
                bild: u64::MAX,
                spalten: Default::default(),
                lage: (0.0, 0.0, 0.0, 0, 0.0, 0.0),
                ruht: [false; 3],
            }))
        })
        .clone()
    })
}

/// y eines Pegels auf der grauen Skala: 0 dB auf der Höhe von +Bereich, −60 dB auf der Höhe von
/// −Bereich, −100 dB am unteren Rand des Kurvenfelds.
pub(crate) fn y_grau(plan: &Plan, db: f32) -> f32 {
    plan.a.oben + (plan.feld_unten - plan.a.oben) * (db / BODEN_DB)
}

/// Zeigt der Analyzer gerade etwas (für Tests: Das Spektrum ist angekommen)?
pub fn zeigt(ctx: &egui::Context, plugin_id: &str) -> [bool; 3] {
    ctx.data(|d| d.get_temp::<Arc<Mutex<Speicher>>>(speicher_id(plugin_id)))
        .and_then(|s| s.lock().ok().map(|s| std::array::from_fn(|i| s.spalten[i].iter().any(|d| *d > BODEN_DB - 10.0))))
        .unwrap_or([false; 3])
}

/// Spektren holen und zeichnen.
pub(crate) fn zeichnen(ui: &Ui, p: &egui::Painter, plan: &Plan, m: &MbEinstellung, u: &Umfeld) {
    let Some(t) = u.geteilt else { return };
    let sr = t.anzeige.abtastrate.load(Ordering::Relaxed) as f32;
    if sr <= 0.0 {
        return;
    }
    let ctx = ui.ctx();
    let az = &m.analyzer;
    let z = zustand(ctx, u);
    let punkte = EQ_ANALYZER_PUNKTE[(az.aufloesung as usize).min(EQ_ANALYZER_PUNKTE.len() - 1)];
    let zeiger = speicher(ctx, u.plugin_id, punkte);
    let Ok(mut s) = zeiger.lock() else { return };
    if s.punkte != punkte {
        s.spektren = [Spektrum::neu(punkte), Spektrum::neu(punkte), Spektrum::neu(punkte)];
        s.punkte = punkte;
        s.lage.3 = 0;
    }
    let an = [az.vor, az.nach, az.sidechain && t.anzeige.sidechain_da.load(Ordering::Relaxed)];
    let bild = ctx.cumulative_frame_nr();
    let links = plan.display.left();
    let breite = plan.display.width();
    let n = (breite / SPALTE).ceil().max(2.0) as usize;
    let mut lebt = false;
    if s.bild != bild {
        s.bild = bild;
        // Tempo: Der Abfall des Spektrums ist auf 24 dB/s gebaut; über die Zeit gestreckt gibt
        // das die gewählte Geschwindigkeit. Eingefroren fällt nichts (das Maximum bleibt stehen).
        let dt = ctx.input(|i| i.stable_dt).clamp(0.0, 0.1);
        let abfall = EQ_ANALYZER_ABFALL[(az.tempo as usize).min(EQ_ANALYZER_ABFALL.len() - 1)] as f32;
        let dt = if z.eingefroren { 0.0 } else { dt * abfall / spektrum::ABFALL_DB_S };
        let lage = (links, breite, az.neigung, n, plan.a.f_min, plan.a.f_max);
        let neu_lage = s.lage != lage;
        s.lage = lage;
        for i in 0..3 {
            if !an[i] {
                s.spalten[i].clear();
                s.ruht[i] = false;
                continue;
            }
            let abgriff = t.anzeige.abgriff([AbgriffOrt::Vor, AbgriffOrt::Nach, AbgriffOrt::Sidechain][i]);
            let neu = s.spektren[i].aktualisieren(abgriff, sr, dt);
            lebt |= neu;
            if neu || neu_lage || s.spalten[i].len() != n + 1 || (!s.ruht[i] && dt > 0.0) {
                let sp = &s.spektren[i];
                let zusatz = (az.neigung as f32) - spektrum::NEIGUNG_DB_OKT;
                let roh: Vec<f32> = (0..=n)
                    .map(|k| {
                        let x = links + SPALTE * k as f32;
                        let (f0, f1) = (plan.a.f_von(x - SPALTE * 0.5) as f32, plan.a.f_von(x + SPALTE * 0.5) as f32);
                        sp.db_bereich(f0, f1) + zusatz * (((f0 + f1) * 0.5).max(1.0) / 1000.0).log2()
                    })
                    .collect();
                let neue_spalten = kurve::glaetten(&roh, 2);
                let bewegt = neue_spalten != s.spalten[i];
                s.ruht[i] = !neu && !bewegt;
                lebt |= bewegt && !neu_lage;
                s.spalten[i] = neue_spalten;
            }
        }
    }

    let boden = plan.display.bottom();
    let y_von = |db: f32| y_grau(plan, db).min(boden + 2.0);
    let linie = |spalten: &[f32]| -> Vec<Pos2> { spalten.iter().enumerate().map(|(k, d)| pos2(links + SPALTE * k as f32, y_von(*d))).collect() };
    let leer = |spalten: &[f32]| spalten.is_empty() || spalten.iter().all(|d| *d <= BODEN_DB - 6.0);
    let dimm = if u.umgangen { 0.5 } else { 1.0 };
    // vor der Bearbeitung: nur Fläche, sehr schwach, mit heller Kante
    if !leer(&s.spalten[0]) {
        let l = linie(&s.spalten[0]);
        vorbild::flaeche_unter(p, &l, boden, deck(egui::Color32::WHITE, 0.045 * dimm), deck(egui::Color32::WHITE, 0.03 * dimm));
        p.add(egui::Shape::line(l, Stroke::new(1.0, deck(egui::Color32::WHITE, 0.16 * dimm))));
    }
    // nach der Bearbeitung: Fläche und helle Linie
    if !leer(&s.spalten[1]) {
        let l = linie(&s.spalten[1]);
        vorbild::flaeche_unter(p, &l, boden, deck(egui::Color32::WHITE, 0.10 * dimm), deck(egui::Color32::WHITE, 0.06 * dimm));
        p.add(egui::Shape::line(l, Stroke::new(1.0, deck(NACH, dimm))));
    }
    if !leer(&s.spalten[2]) {
        p.add(egui::Shape::line(linie(&s.spalten[2]), Stroke::new(1.0, deck(SIDECHAIN, 0.8 * dimm))));
    }
    if lebt {
        ctx.request_repaint();
    }
    let _ = PAL;
}
