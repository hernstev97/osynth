//! Zeit und Raster ohne Bild: Schläge ↔ Pixel, Schläge ↔ Takt/Schlag/Teil/Tick, Raster
//! und Einrasten. Alles hier ist reine Rechnung und mit Unit-Tests belegt.
//!
//! Zählung wie in Logic: 960 Ticks pro Viertel, „Teil“ = Sechzehntel (240 Ticks),
//! Takt, Schlag, Teil und Tick beginnen bei 1.
use osynth_modell::Taktart;

/// Ticks pro Viertelnote (Logic).
pub const TICKS_PRO_SCHLAG: i64 = 960;
/// Ticks pro Teil (Sechzehntel).
pub const TICKS_PRO_TEIL: i64 = 240;

/// Position zur Anzeige in der LCD-Anzeige.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaktPosition {
    pub takt: i64,
    pub schlag: i64,
    pub teil: i64,
    pub tick: i64,
}

/// Schläge (Viertel ab Songanfang) → Takt/Schlag/Teil/Tick. „Schlag“ zählt in der Einheit
/// des Nenners (6/8 → Achtel).
pub fn takt_position(schlaege: f64, taktart: Taktart) -> TaktPosition {
    // Die Engine rechnet in Samples; ein Sample ist bei 128 BPM/48 kHz rund 0,04 Ticks.
    // Eine Toleranz von 0,05 Tick verhindert, dass „120“ als „119“ erscheint.
    let ticks = (schlaege.max(0.0) * TICKS_PRO_SCHLAG as f64 + 0.05).floor() as i64;
    let pro_schlag = 4 * TICKS_PRO_SCHLAG / taktart.nenner.max(1) as i64;
    let pro_takt = pro_schlag * taktart.zaehler.max(1) as i64;
    let takt = ticks / pro_takt;
    let rest = ticks - takt * pro_takt;
    let schlag = rest / pro_schlag;
    let rest = rest - schlag * pro_schlag;
    let teil = rest / TICKS_PRO_TEIL;
    let tick = rest - teil * TICKS_PRO_TEIL;
    TaktPosition { takt: takt + 1, schlag: schlag + 1, teil: teil + 1, tick: tick + 1 }
}

/// Umkehrung von [`takt_position`].
pub fn aus_takt_position(p: TaktPosition, taktart: Taktart) -> f64 {
    let pro_schlag = 4 * TICKS_PRO_SCHLAG / taktart.nenner.max(1) as i64;
    let pro_takt = pro_schlag * taktart.zaehler.max(1) as i64;
    let ticks = (p.takt - 1) * pro_takt + (p.schlag - 1) * pro_schlag + (p.teil - 1) * TICKS_PRO_TEIL + (p.tick - 1);
    ticks as f64 / TICKS_PRO_SCHLAG as f64
}

/// Takt (1-basiert) → Schläge.
pub fn takt_zu_schlaegen(takt: f64, taktart: Taktart) -> f64 {
    (takt - 1.0) * taktart.schlaege_pro_takt()
}

/// Zeitanzeige wie in F: „0:00:31,406“ (h:mm:ss,mmm).
pub fn zeit_text(sekunden: f64) -> String {
    let ms_gesamt = (sekunden.max(0.0) * 1000.0).round() as i64;
    let ms = ms_gesamt % 1000;
    let s = (ms_gesamt / 1000) % 60;
    let m = (ms_gesamt / 60_000) % 60;
    let h = ms_gesamt / 3_600_000;
    format!("{h}:{m:02}:{s:02},{ms:03}")
}

/// Raster für Einrasten und Quantisieren.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Raster {
    Aus,
    Takt,
    Halbe,
    Viertel,
    Achtel,
    #[default]
    Sechzehntel,
    Zweiunddreissigstel,
    AchtelTriole,
    SechzehntelTriole,
}

impl Raster {
    pub const ALLE: [Raster; 9] = [
        Raster::Takt,
        Raster::Halbe,
        Raster::Viertel,
        Raster::Achtel,
        Raster::Sechzehntel,
        Raster::Zweiunddreissigstel,
        Raster::AchtelTriole,
        Raster::SechzehntelTriole,
        Raster::Aus,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Raster::Aus => "Aus",
            Raster::Takt => "Takt",
            Raster::Halbe => "1/2",
            Raster::Viertel => "1/4",
            Raster::Achtel => "1/8",
            Raster::Sechzehntel => "1/16",
            Raster::Zweiunddreissigstel => "1/32",
            Raster::AchtelTriole => "1/8 T",
            Raster::SechzehntelTriole => "1/16 T",
        }
    }

    /// Schrittweite in Schlägen. `None` = kein Raster.
    pub fn schritt(self, taktart: Taktart) -> Option<f64> {
        Some(match self {
            Raster::Aus => return None,
            Raster::Takt => taktart.schlaege_pro_takt(),
            Raster::Halbe => 2.0,
            Raster::Viertel => 1.0,
            Raster::Achtel => 0.5,
            Raster::Sechzehntel => 0.25,
            Raster::Zweiunddreissigstel => 0.125,
            Raster::AchtelTriole => 1.0 / 3.0,
            Raster::SechzehntelTriole => 1.0 / 6.0,
        })
    }

    /// Auf das nächste Rasterfeld runden.
    pub fn einrasten(self, schlaege: f64, taktart: Taktart) -> f64 {
        match self.schritt(taktart) {
            Some(s) => (schlaege / s).round() * s,
            None => schlaege,
        }
    }

    /// Auf den Anfang des Rasterfelds abrunden (Klick mit dem Stift, Schere).
    pub fn abrunden(self, schlaege: f64, taktart: Taktart) -> f64 {
        match self.schritt(taktart) {
            Some(s) => ((schlaege / s) + 1e-9).floor() * s,
            None => schlaege,
        }
    }
}

/// Sichtbarer Ausschnitt einer Zeitachse: Zoom und horizontales Scrollen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Zeitachse {
    /// Pixel (logische Punkte) pro Schlag
    pub px_pro_schlag: f64,
    /// Schlag am linken Rand
    pub links: f64,
}

pub const ZOOM_MIN: f64 = 1.5;
pub const ZOOM_MAX: f64 = 480.0;

impl Default for Zeitachse {
    fn default() -> Self {
        Zeitachse { px_pro_schlag: 14.0, links: 0.0 }
    }
}

impl Zeitachse {
    /// Schlag → x relativ zum linken Rand der Fläche.
    pub fn x(&self, schlaege: f64) -> f32 {
        ((schlaege - self.links) * self.px_pro_schlag) as f32
    }

    /// x relativ zum linken Rand → Schlag.
    pub fn schlag(&self, x: f32) -> f64 {
        self.links + x as f64 / self.px_pro_schlag
    }

    /// Zoomen und dabei den Schlag unter `anker_x` festhalten.
    pub fn zoomen(&mut self, faktor: f64, anker_x: f32) {
        let s = self.schlag(anker_x);
        self.px_pro_schlag = (self.px_pro_schlag * faktor).clamp(ZOOM_MIN, ZOOM_MAX);
        self.links = (s - anker_x as f64 / self.px_pro_schlag).max(0.0);
    }

    /// Zoom als Reglerstellung 0…1 (logarithmisch).
    pub fn regler(&self) -> f32 {
        ((self.px_pro_schlag / ZOOM_MIN).ln() / (ZOOM_MAX / ZOOM_MIN).ln()) as f32
    }

    pub fn regler_setzen(&mut self, r: f32, anker_x: f32) {
        let ziel = ZOOM_MIN * (ZOOM_MAX / ZOOM_MIN).powf(r.clamp(0.0, 1.0) as f64);
        self.zoomen(ziel / self.px_pro_schlag, anker_x);
    }

    /// Feinste Unterteilung, deren Linien mindestens `min_px` auseinander liegen
    /// (Takt, Schlag, Sechzehntel …). Liefert Schrittweite in Schlägen.
    pub fn linien_schritt(&self, taktart: Taktart, min_px: f64) -> f64 {
        let takt = taktart.schlaege_pro_takt();
        for s in [0.25, 0.5, 1.0] {
            if s * self.px_pro_schlag >= min_px {
                return s;
            }
        }
        let mut n = 1.0;
        while n * takt * self.px_pro_schlag < min_px {
            n *= 2.0;
        }
        n * takt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIER: Taktart = Taktart { zaehler: 4, nenner: 4 };

    #[test]
    fn position_wie_in_f() {
        // F zeigt 17 3 2 120: Takt 17, Schlag 3, Teil 2, Tick 120
        let b = aus_takt_position(TaktPosition { takt: 17, schlag: 3, teil: 2, tick: 120 }, VIER);
        assert_eq!(takt_position(b, VIER), TaktPosition { takt: 17, schlag: 3, teil: 2, tick: 120 });
        assert_eq!(takt_position(0.0, VIER), TaktPosition { takt: 1, schlag: 1, teil: 1, tick: 1 });
        assert_eq!(takt_position(4.0, VIER).takt, 2);
        assert_eq!(takt_position(4.25, VIER), TaktPosition { takt: 2, schlag: 1, teil: 2, tick: 1 });
        // ein Sample zu früh (48 kHz, 128 BPM) zeigt trotzdem denselben Tick
        let b = aus_takt_position(TaktPosition { takt: 17, schlag: 3, teil: 2, tick: 120 }, VIER);
        assert_eq!(takt_position(b - 128.0 / 60.0 / 48000.0, VIER).tick, 120);
    }

    #[test]
    fn position_sechs_achtel() {
        let t = Taktart { zaehler: 6, nenner: 8 };
        // 6/8: ein Takt = 3 Viertel, Schlag = Achtel
        assert_eq!(takt_position(3.0, t).takt, 2);
        assert_eq!(takt_position(0.5, t).schlag, 2);
        assert_eq!(takt_position(0.75, t), TaktPosition { takt: 1, schlag: 2, teil: 2, tick: 1 });
        for b in [0.0, 0.1, 1.7, 2.99, 3.0, 17.123] {
            let p = takt_position(b, t);
            assert!((aus_takt_position(p, t) - b).abs() < 1.0 / 960.0 + 1e-9, "{b}");
        }
    }

    #[test]
    fn zeitanzeige() {
        assert_eq!(zeit_text(31.406), "0:00:31,406");
        assert_eq!(zeit_text(3725.5), "1:02:05,500");
        assert_eq!(zeit_text(-1.0), "0:00:00,000");
    }

    #[test]
    fn raster() {
        assert_eq!(Raster::Sechzehntel.einrasten(1.13, VIER), 1.25);
        assert_eq!(Raster::Takt.einrasten(5.9, VIER), 4.0);
        assert_eq!(Raster::Takt.einrasten(6.1, VIER), 8.0);
        assert_eq!(Raster::Aus.einrasten(1.13, VIER), 1.13);
        assert_eq!(Raster::Viertel.abrunden(2.99, VIER), 2.0);
        assert_eq!(Raster::Viertel.abrunden(3.0, VIER), 3.0);
        let t = Raster::AchtelTriole.einrasten(0.34, VIER);
        assert!((t - 1.0 / 3.0).abs() < 1e-12);
        assert_eq!(Raster::Takt.schritt(Taktart { zaehler: 7, nenner: 8 }), Some(3.5));
    }

    #[test]
    fn zeitachse() {
        let mut a = Zeitachse { px_pro_schlag: 10.0, links: 4.0 };
        assert_eq!(a.x(4.0), 0.0);
        assert_eq!(a.x(6.0), 20.0);
        assert_eq!(a.schlag(20.0), 6.0);
        // Zoom hält den Punkt unter dem Zeiger fest
        a.zoomen(2.0, 100.0);
        assert!((a.schlag(100.0) - 14.0).abs() < 1e-9);
        assert_eq!(a.px_pro_schlag, 20.0);
        // Regler hin und zurück
        let r = a.regler();
        let mut b = a;
        b.regler_setzen(r, 0.0);
        assert!((b.px_pro_schlag - a.px_pro_schlag).abs() < 1e-6);
        // Linienabstand
        let z = Zeitachse { px_pro_schlag: 14.0, links: 0.0 };
        assert_eq!(z.linien_schritt(VIER, 10.0), 1.0);
        let z = Zeitachse { px_pro_schlag: 2.0, links: 0.0 };
        assert_eq!(z.linien_schritt(VIER, 10.0), 8.0);
    }
}
