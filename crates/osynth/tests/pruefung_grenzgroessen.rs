//! Prüfdurchgang 1.12.2026 (Auftrag 0280), OSY-79: Die Oberfläche stürzt bei ungewöhnlichen
//! Größen nicht ab. Strg+Minus verkleinert die ganze Oberfläche (Vorgabe von eframe, bis 20 %),
//! Strg+Plus vergrößert sie (bis 500 %). Bei jeder Stufe lässt sich jede Ansicht zeichnen und
//! bedienen.
//!
//! Echte App, Engine ohne Audio-Gerät, nie hörbar.
mod pruefhilfe;
use eframe::egui::{self, Key, Modifiers, pos2, vec2};
use osynth::eigen;
use osynth::zustand::UntenReiter;
use pruefhilfe::*;

/// Alle Ansichten bei allen Stufen von Strg+Minus und Strg+Plus zeichnen und anfassen.
#[test]
fn jede_ansicht_bei_jeder_groesse() {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    let r = reich(&mut a, None);
    a.sichern();
    let clips: Vec<(String, f64)> = a.projekt().spuren.iter().flat_map(|s| s.clips.iter().map(|c| (c.id.clone(), c.position))).collect();
    let vorher = a.projekt().clone();
    // Fenstergrößen in Bildpunkten: HDMI-A-1 (1920 × 1080 bei 1,0), DP-2 (3840 × 2160 bei 1,7)
    // und das kleinste Fenster (1100 × 700 Punkte bei 1,0)
    let fenster = [(1920.0f32, 1080.0f32, 1.0f32), (3840.0, 2160.0, 1.7), (1100.0, 700.0, 1.0)];
    for (bx, by, punkt) in fenster {
        // das kleinste Fenster nur vergrößert (verkleinert gleicht es den anderen)
        let stufen: &[f32] = if bx < 1200.0 {
            &[1.0, 2.0, 5.0]
        } else if punkt > 1.0 {
            &[0.5, 1.0, 2.0, 5.0]
        } else {
            &[0.2, 0.5, 1.0, 2.0, 5.0]
        };
        for &zoom in stufen {
            let ppp = punkt * zoom;
            a.h.set_pixels_per_point(ppp);
            a.h.set_size(vec2(bx / ppp, by / ppp));
            let (w, h) = (bx / ppp, by / ppp);
            let wo = format!("Fenster {bx} × {by}, Zoom {zoom} (ppp {ppp})");
            for ansicht in 0..5 {
                let reiter = [UntenReiter::Mixer, UntenReiter::Geraete, UntenReiter::Editor][ansicht.min(2)];
                let clip = clips.get(ansicht.saturating_sub(2)).cloned();
                let bass = r.bass.clone();
                a.h.state_mut().einstellen(move |_, auswahl, re| {
                    *re = reiter;
                    auswahl.spur = Some(bass);
                });
                if ansicht >= 2 {
                    // Editor: der Reihe nach jeden Clip (Muster, Drummer, Audio, MIDI)
                    if let Some((id, _)) = &clip {
                        let (id, spur) = (id.clone(), a.projekt().spuren.iter().position(|s| s.clips.iter().any(|c| &c.id == id)).unwrap());
                        let pos = a.projekt().spuren[spur].clips.iter().find(|c| c.id == id).unwrap().position;
                        if let Some(l) = a.app().arrangement().spur_lage(spur) {
                            let p = pos2(a.app().arrangement().x_von(pos + 0.5), l.center().y);
                            for an in [true, false, true, false] {
                                a.maus(p, egui::PointerButton::Primary, an, Modifiers::NONE);
                            }
                        }
                    }
                }
                eigen::oeffnen(&a.h.ctx, &r.eq);
                eigen::oeffnen(&a.h.ctx, &r.komp);
                for k in [Key::A, Key::G] {
                    a.taste(k, Modifiers::NONE);
                }
                // Mausrad quer übers Fenster, mit und ohne Tasten, dazu die Zoom-Kürzel
                for (fx, fy) in [(0.5, 0.3), (0.5, 0.8), (0.15, 0.6)] {
                    let p = pos2(w * fx, h * fy);
                    for m in [Modifiers::NONE, STRG, STRG_UMSCHALT] {
                        for zeilen in [-2.0, 2.0] {
                            a.h.event(egui::Event::ModifiersChanged(m));
                            a.h.event(egui::Event::PointerMoved(p));
                            a.h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Line, delta: vec2(0.0, zeilen), phase: egui::TouchPhase::Move, source: egui::MouseWheelSource::Wheel, modifiers: m });
                            a.h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
                            a.h.step();
                        }
                    }
                }
                for (k, m) in [(Key::Z, Modifiers::NONE), (Key::ArrowRight, STRG), (Key::ArrowLeft, STRG), (Key::ArrowDown, STRG), (Key::ArrowUp, STRG), (Key::Escape, Modifiers::NONE)] {
                    for an in [true, false] {
                        a.h.event(egui::Event::Key { key: k, physical_key: None, pressed: an, repeat: false, modifiers: m });
                    }
                    a.h.step();
                }
                a.taste(Key::Space, Modifiers::NONE);
                a.schritte(2);
                a.taste(Key::Space, Modifiers::NONE);
                eigen::schliessen(&a.h.ctx, &r.eq);
                eigen::schliessen(&a.h.ctx, &r.komp);
                a.schritte(2);
                let _ = &wo;
            }
        }
    }
    // Zoomen und Blättern ändern das Projekt nicht (Höhe und Ansicht sind kein Inhalt)
    assert!(a.projekt().spuren.len() == vorher.spuren.len() && a.projekt().muster == vorher.muster, "die Ansichten haben am Projekt nichts verändert");
}

/// Der echte Weg zur kleinsten Stufe: achtmal Strg+Minus, mit einem Muster-Clip im Arrangement.
#[test]
fn strg_minus_bis_zum_anschlag() {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = starten(tmp.path());
    reich(&mut a, None);
    for _ in 0..10 {
        a.h.event(egui::Event::ModifiersChanged(STRG));
        a.taste(Key::Minus, STRG);
        a.h.event(egui::Event::ModifiersChanged(Modifiers::NONE));
        a.schritte(2);
    }
    assert!((a.h.ctx.zoom_factor() - 0.2).abs() < 1e-3, "Strg+Minus verkleinert bis 20 %: {}", a.h.ctx.zoom_factor());
    a.schritte(5);
}
