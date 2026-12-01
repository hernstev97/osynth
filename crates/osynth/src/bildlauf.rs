//! Bildlaufleiste der Pianoroll (OSY-3) als dünne Hülle um die gemeinsame Leiste aus
//! [`crate::widgets::bildlaufleiste`]: gleiche Optik wie im Arrangement. Die Pianoroll rechnet
//! mit Bereichen (Anfang, Ende) und Ausschnitten (Anfang, Länge); hier wird das auf Länge und
//! Versatz der gemeinsamen Leiste umgerechnet.
use crate::widgets;
use eframe::egui::{self, Id, Rect};

/// Breite des Streifens am Rand, in dem die Leiste liegt (wie im Arrangement).
pub const DICKE: f32 = widgets::BILDLAUF_B;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Richtung {
    Waagrecht,
    Senkrecht,
}

/// Gesamtbereich (Anfang, Länge) und Versatz des Ausschnitts darin.
fn umrechnen(inhalt: (f64, f64), sichtbar: (f64, f64)) -> (f64, f64, f64) {
    let a = inhalt.0.min(sichtbar.0);
    let e = inhalt.1.max(sichtbar.0 + sichtbar.1);
    (a, (e - a).max(0.0), sichtbar.0 - a)
}

/// Lage des Griffs entlang der Leiste (Anfang, Länge in Punkten) für `laenge` Punkte Bahn
/// ([`bahn`] rechnet den Streifen in die Bahn um).
/// `inhalt` = (anfang, ende) des ganzen Bereichs, `sichtbar` = (anfang, länge) des
/// Ausschnitts, beides in derselben Einheit (z. B. Schläge oder Halbtöne).
pub fn griff(laenge: f32, inhalt: (f64, f64), sichtbar: (f64, f64)) -> (f32, f32) {
    let (_, l, v) = umrechnen(inhalt, sichtbar);
    widgets::griff_lage(laenge, l, sichtbar.1, v)
}

/// Bahn des Griffs in einem Streifen der Länge `streifen`: (Abstand vom Anfang, Länge).
pub fn bahn(streifen: f32) -> (f32, f32) {
    (widgets::bahn_anfang(), widgets::bahn_laenge(streifen))
}

/// Umkehrung von [`griff`]: Griffanfang in Punkten → Anfang des Ausschnitts.
pub fn versatz(laenge: f32, inhalt: (f64, f64), sichtbar: (f64, f64), griff_x: f32) -> f64 {
    let (a, l, _) = umrechnen(inhalt, sichtbar);
    a + widgets::griff_zu_versatz(laenge, l, sichtbar.1, griff_x)
}

/// Leiste im Streifen `rect` zeichnen und bedienen (gemeinsame Leiste: liegt über der Fläche
/// und blendet sich aus, af-09). Liefert den neuen Anfang des Ausschnitts, wenn er sich
/// ändern soll.
pub fn bildlaufleiste(ui: &mut egui::Ui, rect: Rect, id: Id, richtung: Richtung, inhalt: (f64, f64), sichtbar: (f64, f64)) -> Option<f64> {
    let (a, l, v) = umrechnen(inhalt, sichtbar);
    let r = match richtung {
        Richtung::Waagrecht => widgets::Richtung::Waagerecht,
        Richtung::Senkrecht => widgets::Richtung::Senkrecht,
    };
    widgets::bildlaufleiste(ui, rect, id, r, l, sichtbar.1, v).map(|x| a + x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn griff_und_versatz_passen_zusammen() {
        // 100 Schläge Inhalt, 25 sichtbar ab 50, Leiste 400 Punkte: Griff 100 lang bei 200
        let (x, g) = griff(400.0, (0.0, 100.0), (50.0, 25.0));
        assert!((g - 100.0).abs() < 1e-3 && (x - 200.0).abs() < 1e-3, "{x} {g}");
        assert!((versatz(400.0, (0.0, 100.0), (50.0, 25.0), x) - 50.0).abs() < 1e-4);
        assert_eq!(versatz(400.0, (0.0, 100.0), (50.0, 25.0), -30.0), 0.0);
        assert!((versatz(400.0, (0.0, 100.0), (50.0, 25.0), 1000.0) - 75.0).abs() < 1e-6);
        // alles sichtbar: Griff füllt die Leiste
        assert_eq!(griff(400.0, (0.0, 10.0), (0.0, 20.0)), (0.0, 400.0));
        // Mindestlänge des Griffs
        assert_eq!(griff(400.0, (0.0, 100_000.0), (0.0, 1.0)).1, 24.0);
        // Ausschnitt mit Anfang vor dem Inhalt (Pianoroll senkrecht)
        let (x, _) = griff(400.0, (10.0, 110.0), (10.0, 50.0));
        assert_eq!(x, 0.0);
    }
}
