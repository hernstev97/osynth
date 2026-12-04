//! Zeit und Raster ohne Bild: Schläge ↔ Pixel, Schläge ↔ Takt/Schlag/Teil/Tick, Raster
//! und Einrasten. Alles hier ist reine Rechnung und mit Unit-Tests belegt.
//!
//! Zählung wie in Logic: 960 Ticks pro Viertel, „Teil“ = Sechzehntel (240 Ticks),
//! Takt, Schlag, Teil und Tick beginnen bei 1.
//!
//! Wo die Takte liegen, sagt ein [`Takte`]: die feste [`Taktart`] oder die Zeitkarte des
//! Projekts (`projekt.zeitkarte()`, OSY-23). Mit der Zeitkarte stimmen Raster, Einrasten und
//! Anzeigen auch nach einem Taktartwechsel; das Raster beginnt in jedem Takt neu (Logic).
use osynth_modell::Taktart;
pub use osynth_modell::tempo::{TICKS_PRO_SCHLAG, TICKS_PRO_TEIL};
pub use osynth_modell::{TaktPosition, Takte};

/// Schläge (Viertel ab Songanfang) → Takt/Schlag/Teil/Tick. „Schlag“ zählt in der Einheit
/// des Nenners (6/8 → Achtel).
pub fn takt_position(schlaege: f64, takte: impl Takte) -> TaktPosition {
    takte.position(schlaege)
}

/// Umkehrung von [`takt_position`].
pub fn aus_takt_position(p: TaktPosition, takte: impl Takte) -> f64 {
    takte.schlaege(p)
}

/// Takt (1-basiert) → Schläge.
pub fn takt_zu_schlaegen(takt: f64, takte: impl Takte) -> f64 {
    let ganz = takt.floor();
    let t = takte.takt(ganz as i64);
    t.anfang + (takt - ganz) * t.laenge()
}

/// Anfang des Takts vor `schlag` (Taste „Takt zurück“) und des Takts danach („Takt vor“).
pub fn takt_zurueck(schlag: f64, takte: impl Takte) -> f64 {
    let t = takte.takt_bei(schlag);
    if schlag - t.anfang > 1e-6 { t.anfang } else { takte.takt(t.nummer - 1).anfang.max(0.0) }
}

pub fn takt_vor(schlag: f64, takte: impl Takte) -> f64 {
    takte.takt_bei(schlag).ende()
}

/// Takte (mit Bruchteil) vom Songanfang bis `schlag`.
pub fn takte_bis(schlag: f64, takte: impl Takte) -> f64 {
    let t = takte.takt_bei(schlag);
    (t.nummer - 1) as f64 + (schlag - t.anfang) / t.laenge()
}

/// Länge des Bereichs `[von, bis]` in Takten (mit Bruchteil), auch über Taktartwechsel.
pub fn takte_zwischen(von: f64, bis: f64, takte: impl Takte) -> f64 {
    takte_bis(bis, &takte) - takte_bis(von, &takte)
}

/// Ende des Takts, in dem `schlag` endet (auf die nächste Taktgrenze aufrunden).
pub fn takt_aufrunden(schlag: f64, takte: impl Takte) -> f64 {
    let t = takte.takt_bei(schlag);
    if schlag - t.anfang < 1e-9 { t.anfang } else { t.ende() }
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

    /// Schrittweite an der Stelle `schlaege` (der Rasterwert „Takt“ hängt an der Taktart dort).
    pub fn schritt_bei(self, schlaege: f64, takte: impl Takte) -> Option<f64> {
        self.schritt(takte.takt_bei(schlaege).taktart)
    }

    /// Auf das nächste Rasterfeld runden. Das Raster beginnt in jedem Takt neu und endet an
    /// der nächsten Taktgrenze (wichtig nach Taktartwechseln und in Takten wie 7/8).
    pub fn einrasten(self, schlaege: f64, takte: impl Takte) -> f64 {
        let t = takte.takt_bei(schlaege);
        match self.schritt(t.taktart) {
            Some(s) => {
                let (rel, l) = (schlaege - t.anfang, t.laenge());
                let g = ((rel / s).round() * s).min(l);
                // die Taktgrenze ist immer eine Rasterlinie, auch wenn der Takt nicht aufgeht
                t.anfang + if (l - rel).abs() < (g - rel).abs() { l } else { g }
            }
            None => schlaege,
        }
    }

    /// Auf den Anfang des Rasterfelds abrunden (Klick mit dem Stift, Schere).
    pub fn abrunden(self, schlaege: f64, takte: impl Takte) -> f64 {
        let t = takte.takt_bei(schlaege);
        match self.schritt(t.taktart) {
            Some(s) => t.anfang + (((schlaege - t.anfang) / s) + 1e-9).floor() * s,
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
        let px = if self.px_pro_schlag.is_finite() && self.px_pro_schlag > 0.0 { self.px_pro_schlag } else { ZOOM_MIN };
        let links = if self.links.is_finite() { self.links } else { 0.0 };
        let xf = if x.is_finite() { x as f64 } else { 0.0 };
        links + xf / px
    }

    /// Zoomen und dabei den Schlag unter `anker_x` festhalten.
    pub fn zoomen(&mut self, faktor: f64, anker_x: f32) {
        if !faktor.is_finite() || faktor <= 0.0 {
            return;
        }
        let anker_x = if anker_x.is_finite() { anker_x } else { 0.0 };
        let s = self.schlag(anker_x);
        let alt = if self.px_pro_schlag.is_finite() && self.px_pro_schlag > 0.0 { self.px_pro_schlag } else { ZOOM_MIN };
        self.px_pro_schlag = (alt * faktor).clamp(ZOOM_MIN, ZOOM_MAX);
        self.links = (s - anker_x as f64 / self.px_pro_schlag).max(0.0);
    }

    /// Zoom als Reglerstellung 0…1 (logarithmisch).
    pub fn regler(&self) -> f32 {
        let px = if self.px_pro_schlag.is_finite() { self.px_pro_schlag.clamp(ZOOM_MIN, ZOOM_MAX) } else { ZOOM_MIN };
        ((px / ZOOM_MIN).ln() / (ZOOM_MAX / ZOOM_MIN).ln()) as f32
    }

    pub fn regler_setzen(&mut self, r: f32, anker_x: f32) {
        if !r.is_finite() {
            return;
        }
        let ziel = ZOOM_MIN * (ZOOM_MAX / ZOOM_MIN).powf(r.clamp(0.0, 1.0) as f64);
        let alt = if self.px_pro_schlag.is_finite() && self.px_pro_schlag > 0.0 { self.px_pro_schlag } else { ZOOM_MIN };
        self.zoomen(ziel / alt, anker_x);
    }

    /// Feinste Unterteilung, deren Linien mindestens `min_px` auseinander liegen
    /// (Takt, Schlag, Sechzehntel …). Liefert Schrittweite in Schlägen.
    pub fn linien_schritt(&self, taktart: Taktart, min_px: f64) -> f64 {
        let px = if self.px_pro_schlag.is_finite() && self.px_pro_schlag > 0.0 { self.px_pro_schlag } else { ZOOM_MIN };
        let min_px = if min_px.is_finite() { min_px.max(1.0) } else { 8.0 };
        let takt = taktart.schlaege_pro_takt().max(1e-3);
        for s in [0.25, 0.5, 1.0] {
            if s * px >= min_px {
                return s;
            }
        }
        let mut n = 1.0;
        while n < 1.0e9 && n * takt * px < min_px {
            n *= 2.0;
        }
        n * takt
    }
}

/// Einrasten beim Ziehen vorübergehend aufheben: **Alt+Umschalt** (Stevens Entscheidung 31 vom
/// 30.11., vorher Strg; Strg wählt jetzt das zweite Werkzeug). Alt allein kopiert weiter.
/// Gilt in Arrangement, Clip-Griffen, Pianoroll und Werkzeugen an einer Stelle.
pub fn einrasten_aus(m: &eframe::egui::Modifiers) -> bool {
    m.alt && m.shift
}

/// Einrasten & Mindestschrittweite beim Trimmen von Kanten (Clip-Anfang/-Ende, MIDI-Noten-Anfang/-Ende)
/// aufheben: **Alt** (OSY-226; auf Kanten wird nicht kopiert, deshalb reicht Alt allein).
pub fn fein_trim(m: &eframe::egui::Modifiers) -> bool {
    m.alt
}

/// Raster eines Editors (OSY-4): Rasterwert und Einrasten an/aus (Magnet-Knopf, Kürzel N).
/// Arrangement und Pianoroll haben je ein eigenes, wie in Logic. Die Methoden heißen wie die
/// von [`Raster`]; `einrasten` und `abrunden` lassen die Lage ohne Einrasten unverändert.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RasterWahl {
    /// Rasterwert (Menü); bestimmt auch die feinen Linien, Quantisieren und Längen
    pub wert: Raster,
    /// Einrasten an (Magnet hinterlegt) oder aus (Magnet gedimmt)
    pub an: bool,
}

impl Default for RasterWahl {
    fn default() -> Self {
        RasterWahl { wert: Raster::Sechzehntel, an: true }
    }
}

impl RasterWahl {
    pub fn name(self) -> &'static str {
        self.wert.name()
    }

    /// Schrittweite des Rasterwerts, auch ohne Einrasten (Quantisieren, Länge neuer Clips).
    pub fn schritt(self, taktart: Taktart) -> Option<f64> {
        self.wert.schritt(taktart)
    }

    /// Schrittweite zum Einrasten: `None`, wenn Einrasten aus ist.
    pub fn fang(self, taktart: Taktart) -> Option<f64> {
        if self.an { self.wert.schritt(taktart) } else { None }
    }

    pub fn einrasten(self, schlaege: f64, takte: impl Takte) -> f64 {
        if self.an { self.wert.einrasten(schlaege, takte) } else { schlaege }
    }

    pub fn abrunden(self, schlaege: f64, takte: impl Takte) -> f64 {
        if self.an { self.wert.abrunden(schlaege, takte) } else { schlaege }
    }

    /// Schrittweite des Rasterwerts an der Stelle `schlaege`.
    pub fn schritt_bei(self, schlaege: f64, takte: impl Takte) -> Option<f64> {
        self.wert.schritt_bei(schlaege, takte)
    }

    /// Magnet-Knopf und Kürzel N.
    pub fn umschalten(&mut self) {
        self.an = !self.an;
    }
}

/// Stufe einer senkrechten Rasterlinie.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stufe {
    Takt,
    Schlag,
    /// Rasterwert (1/16, 1/8 T …), feiner als ein Schlag
    Fein,
}

/// Eine senkrechte Rasterlinie: Lage in Schlägen, Stufe und Deckung 0…1 (zu dichte
/// Stufen blenden aus, statt plötzlich zu verschwinden).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rasterlinie {
    pub schlag: f64,
    pub stufe: Stufe,
    pub deckung: f32,
}

/// Mindestabstand (Punkte), ab dem eine Stufe erscheint; voll sichtbar ab dem doppelten.
pub const MIN_ABSTAND_TAKT: f64 = 8.0;
pub const MIN_ABSTAND_SCHLAG: f64 = 6.0;
pub const MIN_ABSTAND_FEIN: f64 = 5.0;

fn deckung(abstand: f64, min: f64) -> f32 {
    ((abstand - min) / min).clamp(0.0, 1.0) as f32
}

/// Senkrechte Rasterlinien im sichtbaren Bereich (`breite` Punkte ab `achse.links`).
/// Takt, Schlag (Einheit des Nenners) und Rasterwert; jede Lage nur in der höchsten Stufe.
/// Ist der Rasterwert zu dicht, zeigt die feine Stufe das nächstgröbere Vielfache, solange
/// es feiner als ein Schlag bleibt. `Raster::Aus` zeigt Sechzehntel. Gerechnet wird Takt für
/// Takt, damit die Linien nach einem Taktartwechsel stimmen.
pub fn rasterlinien(achse: &Zeitachse, breite: f32, takte: impl Takte, raster: Raster) -> Vec<Rasterlinie> {
    if !breite.is_finite() || breite <= 0.0 || !achse.px_pro_schlag.is_finite() || achse.px_pro_schlag <= 0.0 {
        return Vec::new();
    }
    let tps = TICKS_PRO_SCHLAG;
    let px_pro_tick = achse.px_pro_schlag / tps as f64;
    let von = if achse.links.is_finite() { achse.links.max(0.0) } else { 0.0 };
    let bis = achse.schlag(breite);
    if !bis.is_finite() || bis < von {
        return Vec::new();
    }
    let mut linien = Vec::new();
    // Takte; zu dicht → nur jeder 2., 4., … Takt (nach der Taktlänge am linken Rand)
    let mut jeder = 1i64;
    let erste_laenge = (takte.takt_bei(von).laenge() * tps as f64).round().max(1.0);
    while jeder < (1i64 << 40) && jeder as f64 * erste_laenge * px_pro_tick < MIN_ABSTAND_TAKT {
        jeder *= 2;
    }
    let mut t = takte.takt_bei(von);
    let mut schritte = 0usize;
    while t.anfang <= bis + 1e-9 && schritte < 16_384 {
        schritte += 1;
        let schlag_t = 4 * tps / t.taktart.nenner.max(1) as i64;
        let takt_t = schlag_t * t.taktart.zaehler.max(1) as i64;
        let lage = |tick: i64| t.anfang + tick as f64 / tps as f64;
        let sichtbar = |b: f64| b >= von - 1e-9 && b <= bis + 1e-9;
        if (t.nummer - 1).rem_euclid(jeder) == 0 && sichtbar(t.anfang) {
            linien.push(Rasterlinie { schlag: t.anfang, stufe: Stufe::Takt, deckung: 1.0 });
        }
        // Schläge
        let d = deckung(schlag_t as f64 * px_pro_tick, MIN_ABSTAND_SCHLAG);
        if schlag_t < takt_t && d > 0.0 {
            for k in 1..t.taktart.zaehler.max(1) as i64 {
                if sichtbar(lage(k * schlag_t)) {
                    linien.push(Rasterlinie { schlag: lage(k * schlag_t), stufe: Stufe::Schlag, deckung: d });
                }
            }
        }
        // Rasterwert
        let fein = match raster {
            Raster::Aus => Some(TICKS_PRO_TEIL),
            r => r.schritt(t.taktart).map(|s| (s * tps as f64).round() as i64),
        };
        if let Some(mut fein) = fein.filter(|&f| f > 0 && f < schlag_t) {
            while (fein as f64) * px_pro_tick < MIN_ABSTAND_FEIN && fein * 2 < schlag_t && schlag_t % (fein * 2) == 0 {
                fein *= 2;
            }
            let d = deckung(fein as f64 * px_pro_tick, MIN_ABSTAND_FEIN);
            if d > 0.0 {
                let mut tick = fein;
                while tick < takt_t {
                    if tick % schlag_t != 0 && sichtbar(lage(tick)) {
                        linien.push(Rasterlinie { schlag: lage(tick), stufe: Stufe::Fein, deckung: d });
                    }
                    tick += fein;
                }
            }
        }
        t = takte.takt(t.nummer + 1);
    }
    linien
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
    /// Nach einem Taktartwechsel: Linien, Einrasten und Position rechnen über die Zeitkarte.
    #[test]
    fn nach_taktartwechsel() {
        use osynth_modell::{Taktwechsel, Zeitkarte};
        // 4/4, ab Takt 2 7/8 (3,5 Schläge), ab Takt 4 3/4
        let zk = Zeitkarte::neu(120.0, VIER, &[], &[Taktwechsel { takt: 2, zaehler: 7, nenner: 8 }, Taktwechsel { takt: 4, zaehler: 3, nenner: 4 }]);
        let a = Zeitachse { px_pro_schlag: 40.0, links: 0.0 };
        let l = rasterlinien(&a, 14.0 * 40.0 - 1.0, &zk, Raster::Sechzehntel);
        let takte: Vec<f64> = l.iter().filter(|x| x.stufe == Stufe::Takt).map(|x| x.schlag).collect();
        assert_eq!(takte, vec![0.0, 4.0, 7.5, 11.0]);
        // im 7/8-Takt sechs Achtel-Schläge zwischen den Taktlinien
        let schlaege: Vec<f64> = l.iter().filter(|x| x.stufe == Stufe::Schlag && x.schlag > 4.0 && x.schlag < 7.5).map(|x| x.schlag).collect();
        assert_eq!(schlaege, vec![4.5, 5.0, 5.5, 6.0, 6.5, 7.0]);
        // Einrasten auf Takte: die Grenzen der Karte, nicht Vielfache von 4
        assert_eq!(Raster::Takt.einrasten(6.0, &zk), 7.5);
        assert_eq!(Raster::Takt.einrasten(5.0, &zk), 4.0);
        assert_eq!(Raster::Takt.abrunden(10.9, &zk), 7.5);
        assert_eq!(Raster::Takt.schritt_bei(8.0, &zk), Some(3.5));
        // Viertel-Raster beginnt im Takt neu: nach dem 7/8-Takt liegen die Viertel auf x,5
        assert_eq!(Raster::Viertel.einrasten(8.4, &zk), 8.5);
        assert_eq!(Raster::Viertel.einrasten(7.4, &zk), 7.5, "am Taktende auf die Taktgrenze");
        assert_eq!(takt_position(7.5, &zk), TaktPosition { takt: 3, schlag: 1, teil: 1, tick: 1 });
        assert_eq!(aus_takt_position(TaktPosition { takt: 4, schlag: 2, teil: 1, tick: 1 }, &zk), 12.0);
        assert_eq!(takt_zu_schlaegen(3.0, &zk), 7.5);
        assert_eq!(takt_vor(5.0, &zk), 7.5);
        assert_eq!(takt_zurueck(7.5, &zk), 4.0);
        assert_eq!(takt_zurueck(8.0, &zk), 7.5);
        assert_eq!(takt_aufrunden(8.0, &zk), 11.0);
        assert_eq!(takt_aufrunden(11.0, &zk), 11.0);
    }

    #[test]
    fn einrasten_an_aus() {
        let mut w = RasterWahl::default();
        assert_eq!((w.wert, w.an), (Raster::Sechzehntel, true));
        assert_eq!(w.einrasten(1.13, VIER), 1.25);
        assert_eq!(w.abrunden(1.13, VIER), 1.0);
        w.umschalten();
        assert_eq!(w.einrasten(1.13, VIER), 1.13);
        assert_eq!(w.abrunden(1.13, VIER), 1.13);
        assert_eq!(w.fang(VIER), None);
        // der Rasterwert gilt weiter (Quantisieren, Linien)
        assert_eq!(w.schritt(VIER), Some(0.25));
        w.umschalten();
        assert_eq!(w.fang(VIER), Some(0.25));
    }

    #[test]
    fn rasterstufen() {
        let zahl = |l: &[Rasterlinie], st: Stufe| l.iter().filter(|x| x.stufe == st).count();
        // 40 px pro Schlag, 1/16: zwei Takte sichtbar → 2 Taktlinien (+ Rand), 6 Schläge, 24 Sechzehntel
        let a = Zeitachse { px_pro_schlag: 40.0, links: 0.0 };
        let l = rasterlinien(&a, 319.0, VIER, Raster::Sechzehntel);
        assert_eq!(zahl(&l, Stufe::Takt), 2);
        assert_eq!(zahl(&l, Stufe::Schlag), 6);
        assert_eq!(zahl(&l, Stufe::Fein), 24);
        assert!(l.iter().all(|x| x.deckung == 1.0));
        // keine Lage doppelt
        let mut lagen: Vec<i64> = l.iter().map(|x| (x.schlag * 960.0).round() as i64).collect();
        lagen.sort();
        lagen.dedup();
        assert_eq!(lagen.len(), l.len());
        // 1/8 T: zwei Linien je Schlag zwischen den Schlägen
        let l = rasterlinien(&a, 159.0, VIER, Raster::AchtelTriole);
        assert_eq!(zahl(&l, Stufe::Fein), 8);
        // Rasterwert Takt: keine feine Stufe
        assert_eq!(zahl(&rasterlinien(&a, 319.0, VIER, Raster::Takt), Stufe::Fein), 0);
        // 14 px pro Schlag: 1/32 zu dicht → Sechzehntel (3,5 px) auch zu dicht → Achtel (7 px), halb deckend
        let a = Zeitachse { px_pro_schlag: 14.0, links: 0.0 };
        let l = rasterlinien(&a, 111.0, VIER, Raster::Zweiunddreissigstel);
        let f: Vec<_> = l.iter().filter(|x| x.stufe == Stufe::Fein).collect();
        assert!(f.iter().all(|x| (x.schlag * 2.0).fract() == 0.0 && (x.deckung - 0.4).abs() < 1e-6), "{f:?}");
        // weit herausgezoomt: Schläge weg, nur jeder 2. Takt
        let a = Zeitachse { px_pro_schlag: 1.5, links: 0.0 };
        let l = rasterlinien(&a, 100.0, VIER, Raster::Sechzehntel);
        assert!(l.iter().all(|x| x.stufe == Stufe::Takt && (x.schlag / 8.0).fract() == 0.0));
        // 6/8: Schlag = Achtel, Takt = 3 Viertel; 2,975 Viertel sichtbar → 1 Takt, 5 Schläge
        let a = Zeitachse { px_pro_schlag: 40.0, links: 0.0 };
        let l = rasterlinien(&a, 119.0, Taktart { zaehler: 6, nenner: 8 }, Raster::Sechzehntel);
        assert_eq!(zahl(&l, Stufe::Takt), 1);
        assert_eq!(zahl(&l, Stufe::Schlag), 5);
        assert_eq!(zahl(&l, Stufe::Fein), 6);
    }
}
