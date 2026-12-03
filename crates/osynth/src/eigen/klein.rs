//! Gemeinsame Bausteine der drei kleinen Geräte (OSY-108 Clipper, OSY-109 Transient-Shaper,
//! OSY-110 Dreiband-Kompressor), flach im Designsystem von OSYNTH: Schalter mit Automation,
//! der laufende Verlauf aus dem Audio-Thread, kleine Zeilen aus Name und Wert.
use super::bedien;
use super::{Umfeld, bedient, zeigen};
use crate::theme;
use crate::widgets;
use eframe::egui::{self, Align2, Color32, Id, Pos2, Rect, Ui, pos2};
use osynth_geraete::{LIMITER_VERLAUF_N, LimiterVerlauf};

/// Ein Punkt des Verlaufs, wie der Audio-Thread ihn schreibt: zwei Spitzen (linear) und ein
/// Wert in dB (abgeschnittener Pegel bzw. Pegeländerung).
pub type Punkt = (f32, f32, f32);

/// Punkte des Verlaufs je Sekunde (so schreiben Clipper und Transient-Shaper)
pub const PUNKTE_JE_S: f32 = 60.0;

/// Schalter eines Parameters mit Automation-Naht: zeigt den Wert der Kurve, meldet den Klick.
#[allow(clippy::too_many_arguments)]
pub fn auto_schalter(ui: &mut Ui, rect: Rect, id: Id, text: &str, hilfe: &str, u: &Umfeld, param_id: u32, wert: &mut bool) {
    let ctx = ui.ctx().clone();
    let gezeigt = zeigen(&ctx, u.plugin_id, param_id, if *wert { 1.0 } else { 0.0 });
    let an = gezeigt >= 0.5;
    let resp = bedien::schalter(ui, rect, id, text, hilfe, an);
    if resp.clicked() {
        let neu = !an;
        *wert = neu;
        bedient(&ctx, &resp, u.plugin_id, param_id, gezeigt, if neu { 1.0 } else { 0.0 });
    }
}

/// Die letzten `sekunden` des Verlaufs, alt → neu. Ohne laufendes Gerät leer.
pub fn verlauf_lesen(v: Option<&LimiterVerlauf>, sekunden: f32) -> Vec<Punkt> {
    let Some(v) = v else { return Vec::new() };
    let mut alle = [(0.0f32, 0.0f32, 0.0f32); LIMITER_VERLAUF_N];
    v.lesen(&mut alle);
    let n = ((sekunden * PUNKTE_JE_S).round() as usize).clamp(2, LIMITER_VERLAUF_N);
    alle[LIMITER_VERLAUF_N - n..].to_vec()
}

/// Ist im Verlauf etwas zu sehen? Dann läuft die Anzeige weiter (neu zeichnen), sonst ruht sie.
pub fn verlauf_bewegt(punkte: &[Punkt]) -> bool {
    punkte.iter().any(|p| p.0 > 1.0e-5 || p.1 > 1.0e-5 || p.2.abs() > 0.01)
}

/// Linearer Pegel → dBFS für die Anzeige (Stille = −144).
pub fn db_von(x: f32) -> f32 {
    widgets::lin_zu_db(x)
}

/// Kurve über die Breite von `feld`: Punkt `i` von `n` liegt bei `x`, sein Wert über `y`.
pub fn kurve_aus(feld: Rect, punkte: &[Punkt], y: impl Fn(&Punkt) -> f32) -> Vec<Pos2> {
    let n = punkte.len().max(2) as f32 - 1.0;
    punkte.iter().enumerate().map(|(i, q)| pos2(feld.left() + feld.width() * i as f32 / n, y(q))).collect()
}

/// Zeile aus Name (links, gedämpft) und Wert (rechts), für Messwerte neben den Reglern.
pub fn wertzeile(p: &egui::Painter, rect: Rect, name: &str, wert: &str, farbe: Color32) {
    p.text(pos2(rect.left(), rect.center().y), Align2::LEFT_CENTER, name, theme::schrift(theme::FS_KLEIN), theme::t_3());
    p.text(pos2(rect.right(), rect.center().y), Align2::RIGHT_CENTER, wert, theme::schrift_medium(theme::FS_NEBEN), farbe);
}

/// Name (gedämpft) und Wert direkt dahinter, rechtsbündig an `rechts`. Liefert die linke Kante.
pub fn wert_rechts(ui: &Ui, rechts: Pos2, name: &str, wert: &str, farbe: Color32) -> f32 {
    let p = ui.painter();
    let wb = widgets::textbreite(ui, wert, theme::schrift_medium(theme::FS_NEBEN));
    p.text(rechts, Align2::RIGHT_CENTER, wert, theme::schrift_medium(theme::FS_NEBEN), farbe);
    if name.is_empty() {
        return rechts.x - wb;
    }
    let x = rechts.x - wb - theme::abstand::S;
    p.text(pos2(x, rechts.y), Align2::RIGHT_CENTER, name, theme::schrift(theme::FS_NEBEN), theme::t_3());
    x - widgets::textbreite(ui, name, theme::schrift(theme::FS_NEBEN))
}

/// „+3,5 dB“, „−2,0 dB“, „0,0 dB“
pub fn db_mit_vorzeichen(db: f64) -> String {
    if db > 0.049 { format!("+{} dB", theme::zahl(db, 1)) } else { format!("{} dB", theme::zahl(db, 1)) }
}

/// „+50 %“, „−20 %“, „0 %“ für Regler, die um null liegen (Wert −1 … +1).
pub fn prozent_mit_vorzeichen(wert: f64) -> String {
    let p = (wert * 100.0).round();
    if p > 0.0 { format!("+{} %", theme::zahl(p, 0)) } else { format!("{} %", theme::zahl(p, 0)) }
}

/// Latenz als Text: „keine Latenz“ oder „Latenz 3,2 ms“.
pub fn latenz_text(samples: usize, abtastrate: f64) -> String {
    if samples == 0 { "keine Latenz".to_string() } else { format!("Latenz {} ms", theme::zahl(samples as f64 * 1000.0 / abtastrate.max(1.0), 1)) }
}

/// Abtastrate, mit der das Gerät rechnet; solange es nicht läuft, 48 kHz.
pub fn abtastrate(u: &Umfeld) -> f64 {
    let sr = u.geteilt.map(|g| g.anzeige.abtastrate.load(std::sync::atomic::Ordering::Relaxed)).unwrap_or(0);
    if sr == 0 { 48_000.0 } else { sr as f64 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn texte() {
        assert_eq!(db_mit_vorzeichen(3.5), "+3,5 dB");
        assert_eq!(db_mit_vorzeichen(-2.0), "−2,0 dB");
        assert_eq!(db_mit_vorzeichen(0.0), "0,0 dB");
        assert_eq!(prozent_mit_vorzeichen(0.5), "+50 %");
        assert_eq!(prozent_mit_vorzeichen(-0.2), "−20 %");
        assert_eq!(prozent_mit_vorzeichen(0.0), "0 %");
        assert_eq!(latenz_text(0, 48_000.0), "keine Latenz");
        assert_eq!(latenz_text(72, 48_000.0), "Latenz 1,5 ms");
    }

    #[test]
    fn verlauf_ohne_geraet_ist_leer_und_ruht() {
        assert!(verlauf_lesen(None, 4.0).is_empty());
        assert!(!verlauf_bewegt(&[(0.0, 0.0, 0.0); 8]));
        assert!(verlauf_bewegt(&[(0.0, 0.0, 0.0), (0.2, 0.1, 0.0)]));
        let feld = Rect::from_min_max(pos2(10.0, 0.0), pos2(110.0, 50.0));
        let k = kurve_aus(feld, &[(0.0, 0.0, 1.0), (0.0, 0.0, 2.0), (0.0, 0.0, 3.0)], |q| q.2);
        assert_eq!(k, vec![pos2(10.0, 1.0), pos2(60.0, 2.0), pos2(110.0, 3.0)]);
    }
}
