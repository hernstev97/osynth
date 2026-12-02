//! Die drei kleinen Geräte aus OSY-106: Clipper (OSY-108), Transient-Shaper (OSY-109) und der
//! Dreiband-Kompressor für auf- und abwärts (OSY-110). Einstellungen und Parameterbereiche als
//! reine Daten, wie in [`crate::geraete`].
//!
//! Alle drei folgen derselben Linie: wenige Regler, jeder wirkt sofort hörbar, keine Seiten
//! und keine Menüs hinter Menüs. Alle sichtbaren Namen stehen hier an einer Stelle.
use crate::geraete::{LimiterUeberabtastung, ParamBereich, ParamEinheit};
use serde::{Deserialize, Serialize};

fn ist_null(x: &f64) -> bool {
    *x == 0.0
}

fn ist_eins(x: &f64) -> bool {
    *x == 1.0
}

fn eins() -> f64 {
    1.0
}

fn ist_falsch(b: &bool) -> bool {
    !*b
}

// ---------------------------------------------------------------------------
// Clipper (OSY-108)
// ---------------------------------------------------------------------------

/// `Plugin::plugin_id` des Clippers (OSY-108)
pub const CLIPPER_KENNUNG: &str = "osynth.clipper";

/// Überabtastung des Clippers: dieselben Stufen wie im Limiter (Aus, 2× … 32×).
pub type ClipUeberabtastung = LimiterUeberabtastung;

fn clip_ueberabtastung_std() -> ClipUeberabtastung {
    ClipUeberabtastung::X4
}

fn ist_clip_ueberabtastung_std(u: &ClipUeberabtastung) -> bool {
    *u == ClipUeberabtastung::X4
}

/// Einstellungen des Clippers (OSY-108): schneidet ab, was über die Decke geht, von hart bis
/// weich.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClipEinstellung {
    /// Verstärkung vor dem Abschneiden in dB (−24 … +24): schiebt das Signal in die Decke
    #[serde(skip_serializing_if = "ist_null")]
    pub eingang_db: f64,
    /// Decke in dBFS (−24 … 0): Kein Sample des Ausgangs liegt darüber (vor „Ausgang“)
    #[serde(skip_serializing_if = "ist_null")]
    pub decke_db: f64,
    /// Form der Kennlinie: 0 = hart (Knick an der Decke), 1 = ganz weich (die Rundung beginnt
    /// bei null und erreicht die Decke beim doppelten Pegel)
    #[serde(skip_serializing_if = "ist_null")]
    pub weichheit: f64,
    /// Verstärkung nach dem Abschneiden in dB (−24 … +24)
    #[serde(skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    /// Überabtastung (Aus, 2× … 32×). Bestimmt die Latenz; „Aus“ hat keine.
    #[serde(default = "clip_ueberabtastung_std", skip_serializing_if = "ist_clip_ueberabtastung_std")]
    pub ueberabtastung: ClipUeberabtastung,
    /// Pegel angleichen: nimmt die Eingangsverstärkung am Ausgang wieder weg. So hört man beim
    /// Drehen am Eingang nur, was das Abschneiden tut, und nicht „lauter“.
    #[serde(skip_serializing_if = "ist_falsch")]
    pub angleichen: bool,
}

impl Default for ClipEinstellung {
    fn default() -> Self {
        ClipEinstellung { eingang_db: 0.0, decke_db: 0.0, weichheit: 0.0, ausgang_db: 0.0, ueberabtastung: ClipUeberabtastung::X4, angleichen: false }
    }
}

impl ClipEinstellung {
    pub(crate) fn wert(&self, id: u32) -> Option<f64> {
        use clip_param::*;
        Some(match id {
            EINGANG => self.eingang_db,
            DECKE => self.decke_db,
            WEICHHEIT => self.weichheit,
            AUSGANG => self.ausgang_db,
            UEBERABTASTUNG => self.ueberabtastung as u8 as f64,
            ANGLEICHEN => self.angleichen as u8 as f64,
            _ => return None,
        })
    }

    pub(crate) fn setzen(&mut self, id: u32, w: f64) {
        use clip_param::*;
        match id {
            EINGANG => self.eingang_db = w,
            DECKE => self.decke_db = w,
            WEICHHEIT => self.weichheit = w,
            AUSGANG => self.ausgang_db = w,
            UEBERABTASTUNG => self.ueberabtastung = ClipUeberabtastung::aus_index(w as usize),
            ANGLEICHEN => self.angleichen = w >= 0.5,
            _ => {}
        }
    }

    /// Kennlinie für die Anzeige: Ausgangspegel (linear, vor „Ausgang“) zu einem Eingangspegel
    /// (linear, nach „Eingang“). Dieselbe Formel wie im Rechenkern (`KnieClip`).
    pub fn kennlinie(&self, x: f64) -> f64 {
        let decke = 10f64.powf(self.decke_db / 20.0);
        decke * clip_kennlinie(x / decke, self.weichheit)
    }
}

/// Kennlinie des Clippers mit der Decke ±1 und der Weichheit `w` (0 … 1): bis `1 − w`
/// unverändert, dazwischen eine Parabel mit stetiger Steigung, die bei `1 + w` waagrecht die
/// Decke erreicht, darüber ±1.
pub fn clip_kennlinie(x: f64, w: f64) -> f64 {
    let k = w.clamp(0.0, 1.0);
    let (a, b) = (1.0 - k, 1.0 + k);
    let u = x.abs();
    if u <= a {
        x
    } else if u >= b {
        x.signum()
    } else {
        (u - (u - a) * (u - a) / (2.0 * (b - a))).copysign(x)
    }
}

/// Parameter-IDs des Clippers (OSY-108).
pub mod clip_param {
    use super::*;

    pub const EINGANG: u32 = 0;
    pub const DECKE: u32 = 1;
    pub const WEICHHEIT: u32 = 2;
    pub const AUSGANG: u32 = 3;
    pub const UEBERABTASTUNG: u32 = 4;
    pub const ANGLEICHEN: u32 = 5;
    pub const ANZAHL: u32 = 6;

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        let d = ClipEinstellung::default();
        Some(match id {
            EINGANG => ParamBereich::linear(-24.0, 24.0, d.eingang_db, Db),
            DECKE => ParamBereich::linear(-24.0, 0.0, d.decke_db, Db),
            WEICHHEIT => ParamBereich::linear(0.0, 1.0, d.weichheit, Prozent),
            AUSGANG => ParamBereich::linear(-24.0, 24.0, d.ausgang_db, Db),
            UEBERABTASTUNG => ParamBereich::auswahl(&ClipUeberabtastung::NAMEN, d.ueberabtastung as usize),
            ANGLEICHEN => ParamBereich::schalter(d.angleichen),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            EINGANG => "Eingang",
            DECKE => "Decke",
            WEICHHEIT => "Weichheit",
            AUSGANG => "Ausgang",
            UEBERABTASTUNG => "Überabtastung",
            ANGLEICHEN => "Pegel angleichen",
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Transient-Shaper (OSY-109)
// ---------------------------------------------------------------------------

/// `Plugin::plugin_id` des Transient-Shapers (OSY-109)
pub const TRANSIENT_KENNUNG: &str = "osynth.transient";

/// Größte Pegeländerung des Anschlags bei ±100 % in dB
pub const TRANSIENT_ATTACK_MAX_DB: f64 = 15.0;
/// Größte Pegeländerung des Ausklangs bei ±100 % in dB
pub const TRANSIENT_SUSTAIN_MAX_DB: f64 = 24.0;

/// Einstellungen des Transient-Shapers (OSY-109): Anschlag und Ausklang getrennt lauter oder
/// leiser, unabhängig vom Pegel (keine Schwelle).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct TransientEinstellung {
    /// Anschlag: −1 = so weich wie möglich, 0 = unverändert, +1 = so knackig wie möglich
    #[serde(skip_serializing_if = "ist_null")]
    pub attack: f64,
    /// Ausklang: −1 = so kurz wie möglich, 0 = unverändert, +1 = so lang wie möglich
    #[serde(skip_serializing_if = "ist_null")]
    pub sustain: f64,
    /// Ausgang in dB (−24 … +24)
    #[serde(skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    /// Anteil des bearbeiteten Signals (0 = nur das Original, 1 = nur bearbeitet). Das Original
    /// läuft dabei durch dieselbe Verzögerung, es gibt keinen Kammfilter.
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub mix: f64,
}

impl Default for TransientEinstellung {
    fn default() -> Self {
        TransientEinstellung { attack: 0.0, sustain: 0.0, ausgang_db: 0.0, mix: 1.0 }
    }
}

impl TransientEinstellung {
    pub(crate) fn wert(&self, id: u32) -> Option<f64> {
        use transient_param::*;
        Some(match id {
            ATTACK => self.attack,
            SUSTAIN => self.sustain,
            AUSGANG => self.ausgang_db,
            MIX => self.mix,
            _ => return None,
        })
    }

    pub(crate) fn setzen(&mut self, id: u32, w: f64) {
        use transient_param::*;
        match id {
            ATTACK => self.attack = w,
            SUSTAIN => self.sustain = w,
            AUSGANG => self.ausgang_db = w,
            MIX => self.mix = w,
            _ => {}
        }
    }
}

/// Parameter-IDs des Transient-Shapers (OSY-109).
pub mod transient_param {
    use super::*;

    pub const ATTACK: u32 = 0;
    pub const SUSTAIN: u32 = 1;
    pub const AUSGANG: u32 = 2;
    pub const MIX: u32 = 3;
    pub const ANZAHL: u32 = 4;

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        let d = TransientEinstellung::default();
        Some(match id {
            ATTACK => ParamBereich::linear(-1.0, 1.0, d.attack, Prozent),
            SUSTAIN => ParamBereich::linear(-1.0, 1.0, d.sustain, Prozent),
            AUSGANG => ParamBereich::linear(-24.0, 24.0, d.ausgang_db, Db),
            MIX => ParamBereich::linear(0.0, 1.0, d.mix, Prozent),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            ATTACK => "Anschlag",
            SUSTAIN => "Ausklang",
            AUSGANG => "Ausgang",
            MIX => "Mix",
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Dreiband-Kompressor auf- und abwärts (OSY-110)
// ---------------------------------------------------------------------------

/// `Plugin::plugin_id` des Dreiband-Kompressors (OSY-110)
pub const AUFAB_KENNUNG: &str = "osynth.auf-ab";

/// Anzeigename des Dreiband-Kompressors. **Die eine Stelle für den Namen** (Frage an Steven):
/// ein eigener Name für „over the top“.
pub const AUFAB_NAME: &str = "Überdreht";

/// Zahl der Bänder
pub const AUFAB_BAENDER: usize = 3;

/// Namen der Bänder, von unten nach oben (Index wie in [`aufab_param::band`])
pub const AUFAB_BAND_NAMEN: [&str; AUFAB_BAENDER] = ["Tiefen", "Mitten", "Höhen"];

/// Trennfrequenzen der drei Bänder in Hz (fest, wie in der bekannten Voreinstellung)
pub const AUFAB_TRENNUNG_HZ: [f64; 2] = [88.3, 2500.0];

/// Ein Band des Dreiband-Kompressors.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AufAbBand {
    /// Anteil der Kompression nach oben (leise Stellen anheben), 0 … 1
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub auf: f64,
    /// Anteil der Kompression nach unten (laute Stellen absenken), 0 … 1
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub ab: f64,
    /// Pegel des Bands am Ausgang in dB (−24 … +24); wirkt unabhängig von der Tiefe
    #[serde(skip_serializing_if = "ist_null")]
    pub pegel_db: f64,
}

impl Default for AufAbBand {
    fn default() -> Self {
        AufAbBand { auf: 1.0, ab: 1.0, pegel_db: 0.0 }
    }
}

fn ist_band_std(b: &AufAbBand) -> bool {
    *b == AufAbBand::default()
}

fn aufab_tiefe_std() -> f64 {
    0.5
}

fn ist_aufab_tiefe_std(x: &f64) -> bool {
    *x == 0.5
}

/// Einstellungen des Dreiband-Kompressors (OSY-110): drei feste Bänder, die jeweils zugleich
/// nach oben und nach unten komprimieren.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AufAbEinstellung {
    /// Tiefe: wie viel der Kompression wirkt (0 = nichts, 1 = die volle Voreinstellung)
    #[serde(default = "aufab_tiefe_std", skip_serializing_if = "ist_aufab_tiefe_std")]
    pub tiefe: f64,
    /// Zeit: Faktor auf Attack und Release aller Bänder (0,1 … 10; 1 = 100 %)
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub zeit: f64,
    /// Eingang in dB (−24 … +24): schiebt das Signal gegen die festen Schwellen
    #[serde(skip_serializing_if = "ist_null")]
    pub eingang_db: f64,
    /// Ausgang in dB (−24 … +24)
    #[serde(skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    #[serde(skip_serializing_if = "ist_band_std")]
    pub tiefen: AufAbBand,
    #[serde(skip_serializing_if = "ist_band_std")]
    pub mitten: AufAbBand,
    #[serde(skip_serializing_if = "ist_band_std")]
    pub hoehen: AufAbBand,
}

impl Default for AufAbEinstellung {
    fn default() -> Self {
        AufAbEinstellung { tiefe: 0.5, zeit: 1.0, eingang_db: 0.0, ausgang_db: 0.0, tiefen: AufAbBand::default(), mitten: AufAbBand::default(), hoehen: AufAbBand::default() }
    }
}

impl AufAbEinstellung {
    /// Band nach Index (0 = Tiefen, 1 = Mitten, 2 = Höhen).
    pub fn band(&self, i: usize) -> &AufAbBand {
        match i {
            0 => &self.tiefen,
            1 => &self.mitten,
            _ => &self.hoehen,
        }
    }

    pub fn band_mut(&mut self, i: usize) -> &mut AufAbBand {
        match i {
            0 => &mut self.tiefen,
            1 => &mut self.mitten,
            _ => &mut self.hoehen,
        }
    }

    pub(crate) fn wert(&self, id: u32) -> Option<f64> {
        use aufab_param::*;
        Some(match id {
            TIEFE => self.tiefe,
            ZEIT => self.zeit,
            EINGANG => self.eingang_db,
            AUSGANG => self.ausgang_db,
            _ => {
                let (b, k) = zerlegen(id)?;
                let band = self.band(b);
                match k {
                    AUF => band.auf,
                    AB => band.ab,
                    PEGEL => band.pegel_db,
                    _ => return None,
                }
            }
        })
    }

    pub(crate) fn setzen(&mut self, id: u32, w: f64) {
        use aufab_param::*;
        match id {
            TIEFE => self.tiefe = w,
            ZEIT => self.zeit = w,
            EINGANG => self.eingang_db = w,
            AUSGANG => self.ausgang_db = w,
            _ => {
                if let Some((b, k)) = zerlegen(id) {
                    let band = self.band_mut(b);
                    match k {
                        AUF => band.auf = w,
                        AB => band.ab = w,
                        PEGEL => band.pegel_db = w,
                        _ => {}
                    }
                }
            }
        }
    }
}

/// Parameter-IDs des Dreiband-Kompressors (OSY-110): vier globale, dann je Band drei.
pub mod aufab_param {
    use super::*;

    pub const TIEFE: u32 = 0;
    pub const ZEIT: u32 = 1;
    pub const EINGANG: u32 = 2;
    pub const AUSGANG: u32 = 3;
    /// erste ID der Bänder
    pub const BAND_BASIS: u32 = 4;
    /// IDs je Band
    pub const JE_BAND: u32 = 3;
    /// Anteil nach oben (innerhalb eines Bands)
    pub const AUF: u32 = 0;
    /// Anteil nach unten
    pub const AB: u32 = 1;
    /// Bandpegel
    pub const PEGEL: u32 = 2;
    pub const ANZAHL: u32 = BAND_BASIS + JE_BAND * AUFAB_BAENDER as u32;

    /// Parameter `k` ([`AUF`], [`AB`], [`PEGEL`]) des Bands `band` (0 = Tiefen, 1 = Mitten, 2 = Höhen).
    pub const fn band(band: usize, k: u32) -> u32 {
        BAND_BASIS + JE_BAND * band as u32 + k
    }

    /// `(Band, k)` zu einer ID der Bänder.
    pub fn zerlegen(id: u32) -> Option<(usize, u32)> {
        (BAND_BASIS..ANZAHL).contains(&id).then(|| (((id - BAND_BASIS) / JE_BAND) as usize, (id - BAND_BASIS) % JE_BAND))
    }

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        let d = AufAbEinstellung::default();
        Some(match id {
            TIEFE => ParamBereich::linear(0.0, 1.0, d.tiefe, Prozent),
            ZEIT => ParamBereich::log(0.1, 10.0, d.zeit, Prozent),
            EINGANG => ParamBereich::linear(-24.0, 24.0, d.eingang_db, Db),
            AUSGANG => ParamBereich::linear(-24.0, 24.0, d.ausgang_db, Db),
            _ => match zerlegen(id)?.1 {
                AUF => ParamBereich::linear(0.0, 1.0, 1.0, Prozent),
                AB => ParamBereich::linear(0.0, 1.0, 1.0, Prozent),
                PEGEL => ParamBereich::linear(-24.0, 24.0, 0.0, Db),
                _ => return None,
            },
        })
    }

    pub fn name(id: u32) -> Option<String> {
        Some(match id {
            TIEFE => "Tiefe".to_string(),
            ZEIT => "Zeit".to_string(),
            EINGANG => "Eingang".to_string(),
            AUSGANG => "Ausgang".to_string(),
            _ => {
                let (b, k) = zerlegen(id)?;
                let was = match k {
                    AUF => "Aufwärts",
                    AB => "Abwärts",
                    PEGEL => "Pegel",
                    _ => return None,
                };
                format!("{} {was}", AUFAB_BAND_NAMEN[b])
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_kennlinie_hart_bis_weich() {
        // hart: bis zur Decke unverändert, darüber die Decke
        assert_eq!(clip_kennlinie(0.5, 0.0), 0.5);
        assert_eq!(clip_kennlinie(1.0, 0.0), 1.0);
        assert_eq!(clip_kennlinie(3.0, 0.0), 1.0);
        assert_eq!(clip_kennlinie(-3.0, 0.0), -1.0);
        // weich: unter dem Knie unverändert, stetig, monoton, nie über der Decke
        for w in [0.1, 0.5, 1.0] {
            assert_eq!(clip_kennlinie(0.5 * (1.0 - w), w), 0.5 * (1.0 - w));
            let mut vorher = -1.0;
            for i in 0..=4000 {
                let x = -2.5 + i as f64 * 5.0 / 4000.0;
                let y = clip_kennlinie(x, w);
                assert!(y >= vorher - 1e-12 && y.abs() <= 1.0, "w = {w}, x = {x}");
                assert!((y - vorher).abs() < 2.0e-3 || i == 0, "Sprung bei w = {w}, x = {x}");
                assert_eq!(clip_kennlinie(-x, w), -y, "punktsymmetrisch");
                vorher = y;
            }
            assert_eq!(clip_kennlinie(1.0 + w, w), 1.0, "die Decke wird bei 1 + w erreicht");
        }
        // die Decke skaliert die Kennlinie
        let e = ClipEinstellung { decke_db: -6.0, ..Default::default() };
        assert!((e.kennlinie(2.0) - 10f64.powf(-0.3)).abs() < 1e-12);
        assert_eq!(e.kennlinie(0.1), 0.1);
    }

    #[test]
    fn werkseinstellungen_sind_leer_im_projekt_und_alte_felder_laden() {
        // nur was vom Standard abweicht, steht im Projekt
        assert_eq!(serde_json::to_string(&ClipEinstellung::default()).unwrap(), "{}");
        assert_eq!(serde_json::to_string(&TransientEinstellung::default()).unwrap(), "{}");
        assert_eq!(serde_json::to_string(&AufAbEinstellung::default()).unwrap(), "{}");
        // und ein leeres Objekt ist die Werkseinstellung
        assert_eq!(serde_json::from_str::<ClipEinstellung>("{}").unwrap(), ClipEinstellung::default());
        assert_eq!(serde_json::from_str::<TransientEinstellung>("{}").unwrap(), TransientEinstellung::default());
        assert_eq!(serde_json::from_str::<AufAbEinstellung>("{}").unwrap(), AufAbEinstellung::default());
        // hin und zurück mit lauter eigenen Werten
        let c = ClipEinstellung { eingang_db: 6.0, decke_db: -1.0, weichheit: 0.4, ausgang_db: -2.0, ueberabtastung: ClipUeberabtastung::Aus, angleichen: true };
        assert_eq!(serde_json::from_str::<ClipEinstellung>(&serde_json::to_string(&c).unwrap()).unwrap(), c);
        let t = TransientEinstellung { attack: 0.5, sustain: -0.25, ausgang_db: 1.5, mix: 0.8 };
        assert_eq!(serde_json::from_str::<TransientEinstellung>(&serde_json::to_string(&t).unwrap()).unwrap(), t);
        let mut a = AufAbEinstellung { tiefe: 1.0, zeit: 2.0, eingang_db: 3.0, ausgang_db: -4.0, ..Default::default() };
        a.mitten = AufAbBand { auf: 0.3, ab: 0.6, pegel_db: 2.0 };
        let text = serde_json::to_string(&a).unwrap();
        assert!(text.contains("mitten") && !text.contains("tiefen") && !text.contains("hoehen"), "{text}");
        assert_eq!(serde_json::from_str::<AufAbEinstellung>(&text).unwrap(), a);
    }

    #[test]
    fn band_parameter_des_dreiband_kompressors() {
        use aufab_param::*;
        assert_eq!(ANZAHL, 13);
        assert_eq!(zerlegen(TIEFE), None);
        assert_eq!(zerlegen(band(0, AUF)), Some((0, AUF)));
        assert_eq!(zerlegen(band(2, PEGEL)), Some((2, PEGEL)));
        assert_eq!(zerlegen(ANZAHL), None);
        assert_eq!(name(band(1, AB)).as_deref(), Some("Mitten Abwärts"));
        assert_eq!(name(band(2, PEGEL)).as_deref(), Some("Höhen Pegel"));
        let mut e = AufAbEinstellung::default();
        e.setzen(band(2, PEGEL), 3.0);
        e.setzen(band(0, AUF), 0.25);
        assert_eq!(e.hoehen.pegel_db, 3.0);
        assert_eq!(e.tiefen.auf, 0.25);
        assert_eq!(e.wert(band(0, AUF)), Some(0.25));
        assert_eq!(e.wert(ANZAHL), None);
        // die Zeit zeigt Prozent: 1 = 100 %
        assert_eq!(bereich(ZEIT).unwrap().text(1.0), "100 %");
        assert_eq!(bereich(ZEIT).unwrap().text(0.1), "10 %");
    }
}
