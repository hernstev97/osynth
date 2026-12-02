//! Eigene Geräte von OSYNTH (OSY-29 Kanal-EQ, OSY-58 Kompressor): Einstellungen als reine Daten.
//!
//! Ein eigenes Gerät steht wie ein fremdes Plugin als [`Plugin`](crate::Plugin) in der
//! Geräte-Kette, mit `format == PluginFormat::Eigen` und den Einstellungen in `Plugin::eigen`.
//! Es läuft in der Engine selbst (Crate `osynth-geraete`), nicht in einem eigenen Prozess, und
//! hat keinen opaken Zustand: **Die Einstellungen im Modell sind die Wahrheit.** Speichern,
//! Versionen und Undo wirken damit ohne Zutun.
//!
//! ## Parameter
//! Jede automatisierbare Einstellung hat eine feste **Parameter-ID** (`u32`) und einen
//! [`ParamBereich`] (natürlicher Wertebereich, Skala, Einheit). Darüber sprechen Automation,
//! Makros und der Audio-Thread mit dem Gerät:
//!
//! * [`EigenGeraet::wert`] / [`EigenGeraet::setzen`]: natürlicher Wert (dB, Hz, ms, Stufe …).
//! * [`ParamBereich::normiert`] / [`ParamBereich::wert`]: Umrechnung auf 0…1 wie bei fremden
//!   Plugins (`AutomationsZiel::Parameter`, `Befehl::PluginParameter`).
//! * [`param_bereich`] ist frei von Speicherreservierung (Audio-Thread).
//!
//! IDs sind Vertrag und bleiben für immer: neue Parameter bekommen neue Nummern.
//!
//! ## Namen
//! Eigene Namen, keine von Apple oder FabFilter. Alle sichtbaren Namen stehen in diesem Modul
//! an einer Stelle (`name()`-Funktionen) und sind leicht zu ändern.
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` des Kanal-EQ
pub const EQ_KENNUNG: &str = "osynth.kanal-eq";
/// `Plugin::plugin_id` des Kompressors
pub const KOMP_KENNUNG: &str = "osynth.kompressor";
/// `Plugin::plugin_id` des Kanal-Werkzeugs (OSY-30)
pub const WERKZEUG_KENNUNG: &str = "osynth.werkzeug";
/// `Plugin::plugin_id` des Limiters (OSY-60)
pub const LIMITER_KENNUNG: &str = "osynth.limiter";
/// `Plugin::hersteller` der eigenen Geräte
pub const EIGEN_HERSTELLER: &str = "OSYNTH";

/// Einstellungen eines eigenen Geräts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum EigenGeraet {
    KanalEq(EqEinstellung),
    Kompressor(KompEinstellung),
    Werkzeug(WerkzeugEinstellung),
    Limiter(LimiterEinstellung),
}

/// Art eines eigenen Geräts ohne Einstellungen (für Tabellen und den Audio-Thread).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EigenArt {
    KanalEq,
    Kompressor,
    Werkzeug,
    Limiter,
}

impl EigenArt {
    pub const ALLE: [EigenArt; 4] = [EigenArt::KanalEq, EigenArt::Kompressor, EigenArt::Werkzeug, EigenArt::Limiter];

    pub fn kennung(self) -> &'static str {
        match self {
            EigenArt::KanalEq => EQ_KENNUNG,
            EigenArt::Kompressor => KOMP_KENNUNG,
            EigenArt::Werkzeug => WERKZEUG_KENNUNG,
            EigenArt::Limiter => LIMITER_KENNUNG,
        }
    }

    pub fn aus_kennung(k: &str) -> Option<EigenArt> {
        EigenArt::ALLE.into_iter().find(|a| a.kennung() == k)
    }

    /// Anzeigename (Plugin-Menü, Gerätekopf, Insert).
    pub fn name(self) -> &'static str {
        match self {
            EigenArt::KanalEq => "Kanal-EQ",
            EigenArt::Kompressor => "Kompressor",
            EigenArt::Werkzeug => "Kanal-Werkzeug",
            EigenArt::Limiter => "Limiter",
        }
    }

    /// Gerät mit Werkseinstellungen.
    pub fn standard(self) -> EigenGeraet {
        match self {
            EigenArt::KanalEq => EigenGeraet::KanalEq(EqEinstellung::default()),
            EigenArt::Kompressor => EigenGeraet::Kompressor(KompEinstellung::default()),
            EigenArt::Werkzeug => EigenGeraet::Werkzeug(WerkzeugEinstellung::default()),
            EigenArt::Limiter => EigenGeraet::Limiter(LimiterEinstellung::default()),
        }
    }

    /// Anzahl der Parameter-IDs (IDs sind `0..anzahl`, nicht jede ist belegt: siehe [`param_bereich`]).
    pub fn param_anzahl(self) -> u32 {
        match self {
            EigenArt::KanalEq => eq_param::ANZAHL,
            EigenArt::Kompressor => komp_param::ANZAHL,
            EigenArt::Werkzeug => werkzeug_param::ANZAHL,
            EigenArt::Limiter => limiter_param::ANZAHL,
        }
    }
}

impl EigenGeraet {
    pub fn art(&self) -> EigenArt {
        match self {
            EigenGeraet::KanalEq(_) => EigenArt::KanalEq,
            EigenGeraet::Kompressor(_) => EigenArt::Kompressor,
            EigenGeraet::Werkzeug(_) => EigenArt::Werkzeug,
            EigenGeraet::Limiter(_) => EigenArt::Limiter,
        }
    }

    /// Natürlicher Wert eines Parameters (dB, Hz, ms, Stufe, 0/1). `None` = ID nicht belegt.
    /// Parameter eines nicht angelegten EQ-Bands liefern die Werkseinstellung des Bands.
    pub fn wert(&self, id: u32) -> Option<f64> {
        match self {
            EigenGeraet::KanalEq(e) => e.wert(id),
            EigenGeraet::Kompressor(k) => k.wert(id),
            EigenGeraet::Werkzeug(w) => w.wert(id),
            EigenGeraet::Limiter(l) => l.wert(id),
        }
    }

    /// Parameter setzen (natürlicher Wert, wird auf den Bereich begrenzt, Stufen gerundet).
    /// Liefert `false`, wenn die ID nicht belegt ist. Beim EQ legt das Setzen eines
    /// Band-Parameters das Band an, falls es fehlt (außer bei [`eq_param::BENUTZT`] = 0).
    pub fn setzen(&mut self, id: u32, wert: f64) -> bool {
        let Some(b) = param_bereich(self.art(), id) else { return false };
        let w = b.begrenzen(wert);
        match self {
            EigenGeraet::KanalEq(e) => e.setzen(id, w),
            EigenGeraet::Kompressor(k) => k.setzen(id, w),
            EigenGeraet::Werkzeug(g) => g.setzen(id, w),
            EigenGeraet::Limiter(l) => l.setzen(id, w),
        }
        true
    }

    /// Normierter Wert 0…1 eines Parameters (wie ein fremdes Plugin ihn meldet).
    pub fn normiert(&self, id: u32) -> Option<f64> {
        let b = param_bereich(self.art(), id)?;
        Some(b.normiert(self.wert(id)?))
    }

    pub fn setzen_normiert(&mut self, id: u32, n: f64) -> bool {
        match param_bereich(self.art(), id) {
            Some(b) => self.setzen(id, b.wert(n)),
            None => false,
        }
    }

    /// Alle belegten Parameter mit Namen, in der Reihenfolge der IDs. Beim EQ nur die globalen
    /// und die der angelegten Bänder (für die Parameterwahl der Automation).
    pub fn parameter(&self) -> Vec<ParamBeschreibung> {
        let art = self.art();
        (0..art.param_anzahl())
            .filter(|&id| match self {
                EigenGeraet::KanalEq(e) => match eq_param::zerlegen(id) {
                    Some((band, _)) => e.band(band).is_some(),
                    None => true,
                },
                EigenGeraet::Kompressor(_) | EigenGeraet::Werkzeug(_) | EigenGeraet::Limiter(_) => true,
            })
            .filter_map(|id| Some(ParamBeschreibung { id, name: param_name(art, id)?, bereich: param_bereich(art, id)? }))
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Parameter: Bereich, Skala, Einheit
// ---------------------------------------------------------------------------

/// Wie der natürliche Wert auf 0…1 liegt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamSkala {
    Linear,
    /// logarithmisch (nur für `min > 0`)
    Log,
    /// ganze Stufen `min..=max` (Auswahl, Schalter)
    Stufen,
    /// stückweise linear über Stützpunkte `(normiert, wert)`, beide aufsteigend, erster bei 0,
    /// letzter bei 1. So liegen Reglerwege wie am Gerät (z. B. Ratio 1 … 30).
    Stuetzen(&'static [(f64, f64)]),
}

/// Einheit für die Anzeige.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamEinheit {
    Keine,
    Db,
    Hz,
    Ms,
    Prozent,
    /// „4:1“
    Verhaeltnis,
    /// dB je Oktave
    DbProOktave,
    /// Auswahl mit Namen je Stufe
    Auswahl(&'static [&'static str]),
    /// Aus / An
    Schalter,
}

/// Wertebereich eines Parameters. `Copy`, ohne Speicherreservierung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParamBereich {
    pub min: f64,
    pub max: f64,
    pub standard: f64,
    pub skala: ParamSkala,
    pub einheit: ParamEinheit,
}

impl ParamBereich {
    pub const fn linear(min: f64, max: f64, standard: f64, einheit: ParamEinheit) -> ParamBereich {
        ParamBereich { min, max, standard, skala: ParamSkala::Linear, einheit }
    }

    pub const fn log(min: f64, max: f64, standard: f64, einheit: ParamEinheit) -> ParamBereich {
        ParamBereich { min, max, standard, skala: ParamSkala::Log, einheit }
    }

    pub const fn schalter(standard: bool) -> ParamBereich {
        ParamBereich { min: 0.0, max: 1.0, standard: if standard { 1.0 } else { 0.0 }, skala: ParamSkala::Stufen, einheit: ParamEinheit::Schalter }
    }

    pub const fn auswahl(namen: &'static [&'static str], standard: usize) -> ParamBereich {
        ParamBereich { min: 0.0, max: (namen.len() - 1) as f64, standard: standard as f64, skala: ParamSkala::Stufen, einheit: ParamEinheit::Auswahl(namen) }
    }

    pub const fn stuetzen(punkte: &'static [(f64, f64)], standard: f64, einheit: ParamEinheit) -> ParamBereich {
        ParamBereich { min: punkte[0].1, max: punkte[punkte.len() - 1].1, standard, skala: ParamSkala::Stuetzen(punkte), einheit }
    }

    /// Auf den Bereich begrenzen, Stufen runden, NaN → Standard.
    pub fn begrenzen(&self, wert: f64) -> f64 {
        if !wert.is_finite() {
            return self.standard;
        }
        let w = wert.clamp(self.min, self.max);
        if self.skala == ParamSkala::Stufen { w.round() } else { w }
    }

    /// Natürlicher Wert → 0…1.
    pub fn normiert(&self, wert: f64) -> f64 {
        let w = self.begrenzen(wert);
        let n = match self.skala {
            ParamSkala::Linear | ParamSkala::Stufen => {
                if self.max > self.min { (w - self.min) / (self.max - self.min) } else { 0.0 }
            }
            ParamSkala::Log => (w / self.min).ln() / (self.max / self.min).ln(),
            ParamSkala::Stuetzen(p) => {
                let mut n = 1.0;
                for i in 1..p.len() {
                    if w <= p[i].1 {
                        let (a, b) = (p[i - 1], p[i]);
                        n = if b.1 > a.1 { a.0 + (w - a.1) / (b.1 - a.1) * (b.0 - a.0) } else { a.0 };
                        break;
                    }
                }
                n
            }
        };
        n.clamp(0.0, 1.0)
    }

    /// 0…1 → natürlicher Wert.
    pub fn wert(&self, normiert: f64) -> f64 {
        let n = if normiert.is_finite() { normiert.clamp(0.0, 1.0) } else { return self.standard };
        let w = match self.skala {
            ParamSkala::Linear => self.min + n * (self.max - self.min),
            ParamSkala::Stufen => (self.min + n * (self.max - self.min)).round(),
            ParamSkala::Log => self.min * (self.max / self.min).powf(n),
            ParamSkala::Stuetzen(p) => {
                let mut w = p[p.len() - 1].1;
                for i in 1..p.len() {
                    if n <= p[i].0 {
                        let (a, b) = (p[i - 1], p[i]);
                        w = if b.0 > a.0 { a.1 + (n - a.0) / (b.0 - a.0) * (b.1 - a.1) } else { a.1 };
                        break;
                    }
                }
                w
            }
        };
        w.clamp(self.min, self.max)
    }

    /// Anzahl Stufen (0 = stufenlos), wie `ParamInfo::stufen` fremder Plugins.
    pub fn stufen(&self) -> u32 {
        if self.skala == ParamSkala::Stufen { (self.max - self.min).round() as u32 + 1 } else { 0 }
    }

    /// Wert als Text mit Einheit, deutsches Komma, echtes Minuszeichen („−12,0 dB“, „1,80 kHz“).
    pub fn text(&self, wert: f64) -> String {
        let w = self.begrenzen(wert);
        let zahl = |x: f64, stellen: usize| format!("{x:.stellen$}").replace('.', ",").replace('-', "−");
        match self.einheit {
            ParamEinheit::Keine => zahl(w, 2),
            ParamEinheit::Db => format!("{} dB", zahl(w, 1)),
            ParamEinheit::Hz => {
                if w >= 10_000.0 {
                    format!("{} kHz", zahl(w / 1000.0, 1))
                } else if w >= 1000.0 {
                    format!("{} kHz", zahl(w / 1000.0, 2))
                } else if w >= 100.0 {
                    format!("{} Hz", zahl(w, 0))
                } else {
                    format!("{} Hz", zahl(w, 1))
                }
            }
            ParamEinheit::Ms => {
                if w >= 1000.0 {
                    format!("{} s", zahl(w / 1000.0, 2))
                } else if w >= 100.0 {
                    format!("{} ms", zahl(w, 0))
                } else {
                    format!("{} ms", zahl(w, 1))
                }
            }
            ParamEinheit::Prozent => format!("{} %", zahl(w * 100.0, 0)),
            ParamEinheit::Verhaeltnis => format!("{}:1", zahl(w, if w < 10.0 { 1 } else { 0 })),
            ParamEinheit::DbProOktave => format!("{} dB/Okt", zahl(w, 0)),
            ParamEinheit::Auswahl(namen) => namen.get(w as usize).copied().unwrap_or("?").to_string(),
            ParamEinheit::Schalter => if w >= 0.5 { "An" } else { "Aus" }.to_string(),
        }
    }
}

/// Ein Parameter mit Namen (für Listen in der Oberfläche).
#[derive(Clone, Debug, PartialEq)]
pub struct ParamBeschreibung {
    pub id: u32,
    pub name: String,
    pub bereich: ParamBereich,
}

/// Bereich eines Parameters; `None` = ID nicht belegt. Ohne Speicherreservierung.
pub fn param_bereich(art: EigenArt, id: u32) -> Option<ParamBereich> {
    match art {
        EigenArt::KanalEq => eq_param::bereich(id),
        EigenArt::Kompressor => komp_param::bereich(id),
        EigenArt::Werkzeug => werkzeug_param::bereich(id),
        EigenArt::Limiter => limiter_param::bereich(id),
    }
}

/// Name eines Parameters („Band 3 Frequenz“, „Schwelle“); `None` = ID nicht belegt.
pub fn param_name(art: EigenArt, id: u32) -> Option<String> {
    match art {
        EigenArt::KanalEq => eq_param::name(id),
        EigenArt::Kompressor => komp_param::name(id).map(str::to_string),
        EigenArt::Werkzeug => werkzeug_param::name(id).map(str::to_string),
        EigenArt::Limiter => limiter_param::name(id).map(str::to_string),
    }
}

fn wahr() -> bool {
    true
}

fn ist_wahr(b: &bool) -> bool {
    *b
}

fn ist_null(x: &f64) -> bool {
    *x == 0.0
}

fn ist_eins(x: &f64) -> bool {
    *x == 1.0
}

fn ist_standard<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}

// ---------------------------------------------------------------------------
// Kanal-EQ
// ---------------------------------------------------------------------------

/// Höchstzahl der Bänder (Plätze 0…23). Fest, weil jede Parameter-ID einen Platz nennt.
pub const EQ_BAENDER: usize = 24;

/// Filterart eines Bands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqTyp {
    /// Glocke (Bell, Peak)
    #[default]
    Glocke,
    /// Tiefen-Kuhschwanz (Low Shelf)
    TiefenRegal,
    /// Höhen-Kuhschwanz (High Shelf)
    HoehenRegal,
    /// Hochpass (Low Cut): schneidet die Tiefen ab
    Hochpass,
    /// Tiefpass (High Cut): schneidet die Höhen ab
    Tiefpass,
    /// Kerbe (Notch)
    Kerbe,
    /// Bandpass
    Bandpass,
    /// Kippe (Tilt): unterhalb −Gain, oberhalb +Gain
    Kippe,
}

impl EqTyp {
    pub const ALLE: [EqTyp; 8] =
        [EqTyp::Glocke, EqTyp::TiefenRegal, EqTyp::HoehenRegal, EqTyp::Hochpass, EqTyp::Tiefpass, EqTyp::Kerbe, EqTyp::Bandpass, EqTyp::Kippe];
    pub const NAMEN: [&'static str; 8] = ["Glocke", "Tiefen-Shelf", "Höhen-Shelf", "Hochpass", "Tiefpass", "Kerbe", "Bandpass", "Kippe"];

    pub fn name(self) -> &'static str {
        EqTyp::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> EqTyp {
        EqTyp::ALLE[i.min(EqTyp::ALLE.len() - 1)]
    }

    /// Hat die Art einen Gain (Glocke, Shelf, Kippe)? Sonst wirkt `gain_db` nicht.
    pub fn hat_gain(self) -> bool {
        matches!(self, EqTyp::Glocke | EqTyp::TiefenRegal | EqTyp::HoehenRegal | EqTyp::Kippe)
    }

    /// Hat die Art eine wählbare Flankensteilheit (Shelf, Hoch- und Tiefpass)?
    pub fn hat_flanke(self) -> bool {
        matches!(self, EqTyp::TiefenRegal | EqTyp::HoehenRegal | EqTyp::Hochpass | EqTyp::Tiefpass)
    }

    /// Kann das Band dynamisch sein (Gain folgt dem Pegel)? Glocke und Shelf, wie bei Pro-Q.
    pub fn kann_dynamik(self) -> bool {
        matches!(self, EqTyp::Glocke | EqTyp::TiefenRegal | EqTyp::HoehenRegal)
    }
}

/// Flankensteilheiten in dB je Oktave (Stufen des Parameters [`eq_param::FLANKE`]).
pub const EQ_FLANKEN: [u32; 8] = [6, 12, 18, 24, 36, 48, 72, 96];
const EQ_FLANKEN_NAMEN: [&str; 8] = ["6 dB/Okt", "12 dB/Okt", "18 dB/Okt", "24 dB/Okt", "36 dB/Okt", "48 dB/Okt", "72 dB/Okt", "96 dB/Okt"];

/// Auf welchen Teil des Stereosignals ein Band wirkt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EqKanal {
    #[default]
    Stereo,
    Links,
    Rechts,
    Mitte,
    Seite,
}

impl EqKanal {
    pub const ALLE: [EqKanal; 5] = [EqKanal::Stereo, EqKanal::Links, EqKanal::Rechts, EqKanal::Mitte, EqKanal::Seite];
    pub const NAMEN: [&'static str; 5] = ["Stereo", "Links", "Rechts", "Mitte", "Seite"];

    pub fn name(self) -> &'static str {
        EqKanal::NAMEN[self as usize]
    }
}

/// Worauf ein dynamisches Band hört.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DynQuelle {
    /// das eigene Signal des Kanals
    #[default]
    Eigen,
    /// die externe Sidechain des Geräts (`Plugin::sidechain`)
    Sidechain,
}

impl DynQuelle {
    pub const NAMEN: [&'static str; 2] = ["Eigenes Signal", "Sidechain"];
}

/// Ein Band des Kanal-EQ.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqBand {
    /// Platz 0…23, eindeutig im Gerät. Bestimmt die Parameter-IDs des Bands und bleibt beim
    /// Löschen anderer Bänder stehen (Automation zeigt weiter auf dasselbe Band).
    pub platz: u8,
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub an: bool,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub typ: EqTyp,
    /// Hz
    pub frequenz: f64,
    /// dB (nur Glocke, Shelf, Kippe)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub gain_db: f64,
    /// Güte. Glocke, Kerbe, Bandpass: Bandbreite. Shelf, Hoch- und Tiefpass: Überhöhung an der
    /// Eckfrequenz, 0,707 = ohne (Butterworth).
    #[serde(default = "q_standard")]
    pub q: f64,
    /// Flankensteilheit in dB je Oktave (einer aus [`EQ_FLANKEN`]); nur Shelf, Hoch- und Tiefpass
    #[serde(default = "flanke_standard", skip_serializing_if = "ist_flanke_standard")]
    pub flanke: u32,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub kanal: EqKanal,
    /// Dynamik in dB, 0 = statisches Band. Über der Schwelle wandert der Gain des Bands bis zu
    /// `gain_db + dynamik_db`: negativ = das Band senkt ab, wenn es laut wird (wie ein
    /// Kompressor nur für dieses Band), positiv = es hebt an (Expander).
    #[serde(default, skip_serializing_if = "ist_null")]
    pub dynamik_db: f64,
    /// Schwelle in dBFS, ab der die Dynamik einsetzt (nur ohne `schwelle_auto`)
    #[serde(default = "schwelle_standard", skip_serializing_if = "ist_schwelle_standard")]
    pub schwelle_db: f64,
    /// Schwelle automatisch aus dem Pegel im Band wählen
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub schwelle_auto: bool,
    /// Ansprechzeit der Dynamik, ms
    #[serde(default = "dyn_attack_standard", skip_serializing_if = "ist_dyn_attack_standard")]
    pub attack_ms: f64,
    /// Rücklaufzeit der Dynamik, ms
    #[serde(default = "dyn_release_standard", skip_serializing_if = "ist_dyn_release_standard")]
    pub release_ms: f64,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub dyn_quelle: DynQuelle,
}

fn q_standard() -> f64 {
    1.0
}
fn flanke_standard() -> u32 {
    12
}
fn ist_flanke_standard(x: &u32) -> bool {
    *x == 12
}
fn schwelle_standard() -> f64 {
    -30.0
}
fn ist_schwelle_standard(x: &f64) -> bool {
    *x == -30.0
}
fn dyn_attack_standard() -> f64 {
    20.0
}
fn ist_dyn_attack_standard(x: &f64) -> bool {
    *x == 20.0
}
fn dyn_release_standard() -> f64 {
    150.0
}
fn ist_dyn_release_standard(x: &f64) -> bool {
    *x == 150.0
}

impl EqBand {
    /// Neues Band mit Werkseinstellungen (Glocke, 0 dB, Q 1) auf `platz` bei `frequenz`.
    pub fn neu(platz: u8, frequenz: f64) -> EqBand {
        EqBand {
            platz,
            an: true,
            typ: EqTyp::Glocke,
            frequenz,
            gain_db: 0.0,
            q: q_standard(),
            flanke: flanke_standard(),
            kanal: EqKanal::Stereo,
            dynamik_db: 0.0,
            schwelle_db: schwelle_standard(),
            schwelle_auto: true,
            attack_ms: dyn_attack_standard(),
            release_ms: dyn_release_standard(),
            dyn_quelle: DynQuelle::Eigen,
        }
    }

    /// Ordnung des Filters aus der Flankensteilheit (6 dB/Okt je Ordnung), 1…16.
    pub fn ordnung(&self) -> usize {
        ((self.flanke as usize + 3) / 6).clamp(1, 16)
    }

    /// Ist das Band dynamisch (Dynamik gesetzt und die Art kann es)?
    pub fn dynamisch(&self) -> bool {
        self.dynamik_db != 0.0 && self.typ.kann_dynamik()
    }
}

/// Was der Analyzer des EQ zeigt (Ansicht, kein Klang; wird mit dem Projekt gespeichert).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqAnalyzer {
    /// Spektrum vor dem EQ
    pub vor: bool,
    /// Spektrum nach dem EQ
    pub nach: bool,
    /// Spektrum der externen Sidechain
    pub sidechain: bool,
}

impl Default for EqAnalyzer {
    fn default() -> Self {
        EqAnalyzer { vor: true, nach: true, sidechain: true }
    }
}

/// Einstellungen des Kanal-EQ.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EqEinstellung {
    /// Angelegte Bänder, nach `platz` aufsteigend, jeder Platz höchstens einmal
    #[serde(default)]
    pub baender: Vec<EqBand>,
    /// Ausgangspegel in dB
    #[serde(default, skip_serializing_if = "ist_null")]
    pub ausgang_db: f64,
    /// Skaliert die Gains aller Bänder (0 … 2, 1 = wie eingestellt)
    #[serde(default = "eins", skip_serializing_if = "ist_eins")]
    pub skalierung: f64,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub analyzer: EqAnalyzer,
    /// Anzeigebereich der Kurve in dB (±3, ±6, ±12, ±30); nur Ansicht
    #[serde(default = "eq_bereich_standard", skip_serializing_if = "ist_eq_bereich_standard")]
    pub bereich_db: f64,
}

fn eins() -> f64 {
    1.0
}
fn eq_bereich_standard() -> f64 {
    12.0
}
fn ist_eq_bereich_standard(x: &f64) -> bool {
    *x == 12.0
}

impl Default for EqEinstellung {
    fn default() -> Self {
        EqEinstellung { baender: Vec::new(), ausgang_db: 0.0, skalierung: 1.0, analyzer: EqAnalyzer::default(), bereich_db: eq_bereich_standard() }
    }
}

impl EqEinstellung {
    pub fn band(&self, platz: u8) -> Option<&EqBand> {
        self.baender.iter().find(|b| b.platz == platz)
    }

    pub fn band_mut(&mut self, platz: u8) -> Option<&mut EqBand> {
        self.baender.iter_mut().find(|b| b.platz == platz)
    }

    /// Kleinster freier Platz, `None` wenn alle 24 belegt sind.
    pub fn freier_platz(&self) -> Option<u8> {
        (0..EQ_BAENDER as u8).find(|p| self.band(*p).is_none())
    }

    /// Band auf dem kleinsten freien Platz anlegen. Liefert den Platz.
    pub fn band_anlegen(&mut self, frequenz: f64) -> Option<u8> {
        let platz = self.freier_platz()?;
        self.baender.push(EqBand::neu(platz, frequenz));
        self.baender.sort_by_key(|b| b.platz);
        Some(platz)
    }

    pub fn band_entfernen(&mut self, platz: u8) -> Option<EqBand> {
        let i = self.baender.iter().position(|b| b.platz == platz)?;
        Some(self.baender.remove(i))
    }

    fn band_oder_anlegen(&mut self, platz: u8) -> &mut EqBand {
        if self.band(platz).is_none() {
            self.baender.push(EqBand::neu(platz, 1000.0));
            self.baender.sort_by_key(|b| b.platz);
        }
        self.band_mut(platz).expect("gerade angelegt")
    }

    fn wert(&self, id: u32) -> Option<f64> {
        use eq_param::*;
        if let Some((platz, k)) = zerlegen(id) {
            bereich(id)?;
            let standard = EqBand::neu(platz, 1000.0);
            let b = self.band(platz);
            if k == BENUTZT {
                return Some(if b.is_some() { 1.0 } else { 0.0 });
            }
            let b = b.unwrap_or(&standard);
            return Some(match k {
                AN => b.an as u8 as f64,
                TYP => b.typ as u8 as f64,
                FREQUENZ => b.frequenz,
                GAIN => b.gain_db,
                Q => b.q,
                FLANKE => EQ_FLANKEN.iter().position(|&f| f == b.flanke).unwrap_or(1) as f64,
                KANAL => b.kanal as u8 as f64,
                DYNAMIK => b.dynamik_db,
                SCHWELLE => b.schwelle_db,
                SCHWELLE_AUTO => b.schwelle_auto as u8 as f64,
                ATTACK => b.attack_ms,
                RELEASE => b.release_ms,
                DYN_QUELLE => b.dyn_quelle as u8 as f64,
                _ => return None,
            });
        }
        match id {
            AUSGANG => Some(self.ausgang_db),
            SKALIERUNG => Some(self.skalierung),
            _ => None,
        }
    }

    /// `w` ist schon begrenzt und gerundet.
    fn setzen(&mut self, id: u32, w: f64) {
        use eq_param::*;
        if let Some((platz, k)) = zerlegen(id) {
            if k == BENUTZT {
                if w >= 0.5 {
                    self.band_oder_anlegen(platz);
                } else {
                    self.band_entfernen(platz);
                }
                return;
            }
            let b = self.band_oder_anlegen(platz);
            match k {
                AN => b.an = w >= 0.5,
                TYP => b.typ = EqTyp::aus_index(w as usize),
                FREQUENZ => b.frequenz = w,
                GAIN => b.gain_db = w,
                Q => b.q = w,
                FLANKE => b.flanke = EQ_FLANKEN[(w as usize).min(EQ_FLANKEN.len() - 1)],
                KANAL => b.kanal = EqKanal::ALLE[(w as usize).min(EqKanal::ALLE.len() - 1)],
                DYNAMIK => b.dynamik_db = w,
                SCHWELLE => b.schwelle_db = w,
                SCHWELLE_AUTO => b.schwelle_auto = w >= 0.5,
                ATTACK => b.attack_ms = w,
                RELEASE => b.release_ms = w,
                DYN_QUELLE => b.dyn_quelle = if w >= 0.5 { DynQuelle::Sidechain } else { DynQuelle::Eigen },
                _ => {}
            }
            return;
        }
        match id {
            AUSGANG => self.ausgang_db = w,
            SKALIERUNG => self.skalierung = w,
            _ => {}
        }
    }
}

/// Parameter-IDs des Kanal-EQ. Global: `0..16`. Band auf Platz `p`: `16 + p·16 + k` mit den
/// Konstanten `k` unten ([`eq_param::band`]).
pub mod eq_param {
    use super::*;

    pub const AUSGANG: u32 = 0;
    pub const SKALIERUNG: u32 = 1;
    /// erste Band-ID
    pub const BAND_BASIS: u32 = 16;
    /// IDs je Band (nicht alle belegt)
    pub const JE_BAND: u32 = 16;
    pub const ANZAHL: u32 = BAND_BASIS + JE_BAND * EQ_BAENDER as u32;

    /// 1 = Band angelegt
    pub const BENUTZT: u32 = 0;
    pub const AN: u32 = 1;
    pub const TYP: u32 = 2;
    pub const FREQUENZ: u32 = 3;
    pub const GAIN: u32 = 4;
    pub const Q: u32 = 5;
    pub const FLANKE: u32 = 6;
    pub const KANAL: u32 = 7;
    pub const DYNAMIK: u32 = 8;
    pub const SCHWELLE: u32 = 9;
    pub const SCHWELLE_AUTO: u32 = 10;
    pub const ATTACK: u32 = 11;
    pub const RELEASE: u32 = 12;
    pub const DYN_QUELLE: u32 = 13;
    /// belegte IDs je Band
    pub const BELEGT: u32 = 14;

    pub const FREQ_MIN: f64 = 10.0;
    pub const FREQ_MAX: f64 = 30_000.0;
    pub const GAIN_MAX: f64 = 30.0;
    pub const Q_MIN: f64 = 0.025;
    pub const Q_MAX: f64 = 40.0;

    /// Parameter-ID des Parameters `k` von Band `platz`.
    pub const fn band(platz: u8, k: u32) -> u32 {
        BAND_BASIS + platz as u32 * JE_BAND + k
    }

    /// ID → (Platz, Parameter im Band); `None` für globale IDs und außerhalb.
    pub fn zerlegen(id: u32) -> Option<(u8, u32)> {
        if (BAND_BASIS..ANZAHL).contains(&id) {
            let r = id - BAND_BASIS;
            Some(((r / JE_BAND) as u8, r % JE_BAND))
        } else {
            None
        }
    }

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        if let Some((_, k)) = zerlegen(id) {
            return Some(match k {
                BENUTZT => ParamBereich::schalter(false),
                AN => ParamBereich::schalter(true),
                TYP => ParamBereich::auswahl(&EqTyp::NAMEN, 0),
                FREQUENZ => ParamBereich::log(FREQ_MIN, FREQ_MAX, 1000.0, Hz),
                GAIN => ParamBereich::linear(-GAIN_MAX, GAIN_MAX, 0.0, Db),
                Q => ParamBereich::log(Q_MIN, Q_MAX, 1.0, Keine),
                FLANKE => ParamBereich::auswahl(&EQ_FLANKEN_NAMEN, 1),
                KANAL => ParamBereich::auswahl(&EqKanal::NAMEN, 0),
                DYNAMIK => ParamBereich::linear(-GAIN_MAX, GAIN_MAX, 0.0, Db),
                SCHWELLE => ParamBereich::linear(-80.0, 0.0, -30.0, Db),
                SCHWELLE_AUTO => ParamBereich::schalter(true),
                ATTACK => ParamBereich::log(0.1, 500.0, 20.0, Ms),
                RELEASE => ParamBereich::log(5.0, 5000.0, 150.0, Ms),
                DYN_QUELLE => ParamBereich::auswahl(&DynQuelle::NAMEN, 0),
                _ => return None,
            });
        }
        match id {
            AUSGANG => Some(ParamBereich::linear(-36.0, 36.0, 0.0, Db)),
            SKALIERUNG => Some(ParamBereich::linear(0.0, 2.0, 1.0, Prozent)),
            _ => None,
        }
    }

    pub fn name(id: u32) -> Option<String> {
        if let Some((platz, k)) = zerlegen(id) {
            let n = match k {
                BENUTZT => "angelegt",
                AN => "an",
                TYP => "Art",
                FREQUENZ => "Frequenz",
                GAIN => "Gain",
                Q => "Q",
                FLANKE => "Flanke",
                KANAL => "Kanal",
                DYNAMIK => "Dynamik",
                SCHWELLE => "Schwelle",
                SCHWELLE_AUTO => "Schwelle automatisch",
                ATTACK => "Attack",
                RELEASE => "Release",
                DYN_QUELLE => "Dynamik-Quelle",
                _ => return None,
            };
            return Some(format!("Band {} {n}", platz + 1));
        }
        match id {
            AUSGANG => Some("Ausgang".into()),
            SKALIERUNG => Some("Gain-Skalierung".into()),
            _ => None,
        }
    }
}

// ---------------------------------------------------------------------------
// Kompressor
// ---------------------------------------------------------------------------

/// Schaltungstyp des Kompressors. Eigene Namen (keine von Apple); die Reihenfolge ist die der
/// Knöpfe am Gerät. Die Vorbilder aus der Recherche stehen in `docs/geraete-recherche/`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KompTyp {
    /// sauber und neutral, ohne Färbung
    #[default]
    Digital,
    /// VCA, klar und schnell
    StudioVca,
    /// FET, schnell und druckvoll
    StudioFet,
    /// VCA mit hartem Knie und festen, programmabhängigen Zeiten
    KlassikVca,
    /// VCA als Bus-Kompressor
    BusVca,
    /// FET, älter und dunkler
    VintageFet,
    /// Opto mit Röhrenstufe, weich und träge
    Opto,
}

impl KompTyp {
    pub const ALLE: [KompTyp; 7] =
        [KompTyp::Digital, KompTyp::StudioVca, KompTyp::StudioFet, KompTyp::KlassikVca, KompTyp::BusVca, KompTyp::VintageFet, KompTyp::Opto];
    /// Namen der Knöpfe am Gerät: erste Zeile, zweite Zeile. **Die eine Stelle für die Namen.**
    pub const NAMEN_ZEILEN: [(&'static str, &'static str); 7] =
        [("Klar", "Digital"), ("VCA", "Studio"), ("FET", "Studio"), ("VCA", "Klassik"), ("VCA", "Bus"), ("FET", "Vintage"), ("Opto", "Röhre")];
    /// Namen in einer Zeile (Parameterlisten, Automation, Versionsvergleich)
    pub const NAMEN: [&'static str; 7] = ["Klar Digital", "VCA Studio", "FET Studio", "VCA Klassik", "VCA Bus", "FET Vintage", "Opto Röhre"];

    pub fn name(self) -> &'static str {
        KompTyp::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> KompTyp {
        KompTyp::ALLE[i.min(KompTyp::ALLE.len() - 1)]
    }
}

/// Auto Gain: Lautheit nach der Kompression automatisch ausgleichen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoGain {
    #[default]
    Aus,
    /// gleicht auf 0 dBFS aus
    NullDb,
    /// gleicht auf −12 dBFS aus
    Minus12Db,
}

impl AutoGain {
    pub const ALLE: [AutoGain; 3] = [AutoGain::Aus, AutoGain::NullDb, AutoGain::Minus12Db];
    pub const NAMEN: [&'static str; 3] = ["Aus", "0 dB", "−12 dB"];
}

/// Verzerrung hinter der Kompression.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verzerrung {
    #[default]
    Aus,
    Weich,
    Hart,
    Clip,
}

impl Verzerrung {
    pub const ALLE: [Verzerrung; 4] = [Verzerrung::Aus, Verzerrung::Weich, Verzerrung::Hart, Verzerrung::Clip];
    pub const NAMEN: [&'static str; 4] = ["Aus", "Weich", "Hart", "Clip"];
}

/// Wie der Detektor Stereo zusammenfasst.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Erkennung {
    /// der lautere Kanal bestimmt
    #[default]
    Max,
    /// die Summe beider Kanäle bestimmt
    Summe,
}

impl Erkennung {
    pub const NAMEN: [&'static str; 2] = ["Max", "Summe"];
}

/// Peak oder RMS im Detektor.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Messart {
    #[default]
    Peak,
    Rms,
}

impl Messart {
    pub const NAMEN: [&'static str; 2] = ["Peak", "RMS"];
}

/// Filter im Sidechain-Weg des Kompressors.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScFilterTyp {
    Tiefpass,
    Bandpass,
    #[default]
    Hochpass,
    /// parametrische Glocke
    Glocke,
    /// Höhen-Shelf
    HoehenRegal,
}

impl ScFilterTyp {
    pub const ALLE: [ScFilterTyp; 5] = [ScFilterTyp::Tiefpass, ScFilterTyp::Bandpass, ScFilterTyp::Hochpass, ScFilterTyp::Glocke, ScFilterTyp::HoehenRegal];
    pub const NAMEN: [&'static str; 5] = ["Tiefpass", "Bandpass", "Hochpass", "Glocke", "Höhen-Shelf"];
}

/// Was die große Anzeige des Kompressors zeigt (Ansicht, kein Klang).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KompAnzeige {
    /// Zeigerinstrument für die Pegelminderung
    #[default]
    Zeiger,
    /// Kennlinie mit Verlauf
    Kurve,
}

/// Welche Seite des rechten Bedienfelds offen ist (Ansicht, kein Klang).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KompSeite {
    Sidechain,
    #[default]
    Ausgang,
}

/// Einstellungen des Kompressors. Wertebereiche: [`komp_param::bereich`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct KompEinstellung {
    pub typ: KompTyp,
    /// dBFS
    pub schwelle_db: f64,
    /// 1 … 30 (:1)
    pub ratio: f64,
    /// dB
    pub makeup_db: f64,
    /// 0 = hartes Knie … 1 = weichstes
    pub knee: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub auto_release: bool,
    pub auto_gain: AutoGain,
    /// Pegel vor der Kompression, dB
    pub eingang_db: f64,
    /// Pegel am Ausgang, dB
    pub ausgang_db: f64,
    /// 0 = nur Eingang (trocken), 1 = nur komprimiert
    pub mix: f64,
    pub limiter: bool,
    /// dBFS
    pub limiter_schwelle_db: f64,
    pub verzerrung: Verzerrung,
    pub erkennung: Erkennung,
    pub messart: Messart,
    pub sc_filter: bool,
    pub sc_filter_typ: ScFilterTyp,
    /// Hz
    pub sc_frequenz: f64,
    pub sc_q: f64,
    /// dB (nur Glocke und Höhen-Shelf)
    pub sc_gain_db: f64,
    /// Sidechain abhören: Am Ausgang liegt das Signal, auf das der Detektor hört
    pub abhoeren: bool,
    pub anzeige: KompAnzeige,
    pub seite: KompSeite,
}

impl Default for KompEinstellung {
    fn default() -> Self {
        KompEinstellung {
            typ: KompTyp::Digital,
            schwelle_db: -20.0,
            ratio: 2.0,
            makeup_db: 0.0,
            knee: 0.7,
            attack_ms: 10.0,
            release_ms: 50.0,
            auto_release: false,
            auto_gain: AutoGain::Aus,
            eingang_db: 0.0,
            ausgang_db: 0.0,
            mix: 1.0,
            limiter: false,
            limiter_schwelle_db: 0.0,
            verzerrung: Verzerrung::Aus,
            erkennung: Erkennung::Max,
            messart: Messart::Peak,
            sc_filter: false,
            sc_filter_typ: ScFilterTyp::Hochpass,
            sc_frequenz: 100.0,
            sc_q: 0.71,
            sc_gain_db: 0.0,
            abhoeren: false,
            anzeige: KompAnzeige::Zeiger,
            seite: KompSeite::Ausgang,
        }
    }
}

impl KompEinstellung {
    fn wert(&self, id: u32) -> Option<f64> {
        use komp_param::*;
        Some(match id {
            TYP => self.typ as u8 as f64,
            SCHWELLE => self.schwelle_db,
            RATIO => self.ratio,
            MAKEUP => self.makeup_db,
            KNEE => self.knee,
            ATTACK => self.attack_ms,
            RELEASE => self.release_ms,
            AUTO_RELEASE => self.auto_release as u8 as f64,
            AUTO_GAIN => self.auto_gain as u8 as f64,
            EINGANG => self.eingang_db,
            AUSGANG => self.ausgang_db,
            MIX => self.mix,
            LIMITER => self.limiter as u8 as f64,
            LIMITER_SCHWELLE => self.limiter_schwelle_db,
            VERZERRUNG => self.verzerrung as u8 as f64,
            ERKENNUNG => self.erkennung as u8 as f64,
            MESSART => self.messart as u8 as f64,
            SC_FILTER => self.sc_filter as u8 as f64,
            SC_FILTER_TYP => self.sc_filter_typ as u8 as f64,
            SC_FREQUENZ => self.sc_frequenz,
            SC_Q => self.sc_q,
            SC_GAIN => self.sc_gain_db,
            ABHOEREN => self.abhoeren as u8 as f64,
            _ => return None,
        })
    }

    /// `w` ist schon begrenzt und gerundet.
    fn setzen(&mut self, id: u32, w: f64) {
        use komp_param::*;
        let i = w as usize;
        match id {
            TYP => self.typ = KompTyp::aus_index(i),
            SCHWELLE => self.schwelle_db = w,
            RATIO => self.ratio = w,
            MAKEUP => self.makeup_db = w,
            KNEE => self.knee = w,
            ATTACK => self.attack_ms = w,
            RELEASE => self.release_ms = w,
            AUTO_RELEASE => self.auto_release = w >= 0.5,
            AUTO_GAIN => self.auto_gain = AutoGain::ALLE[i.min(2)],
            EINGANG => self.eingang_db = w,
            AUSGANG => self.ausgang_db = w,
            MIX => self.mix = w,
            LIMITER => self.limiter = w >= 0.5,
            LIMITER_SCHWELLE => self.limiter_schwelle_db = w,
            VERZERRUNG => self.verzerrung = Verzerrung::ALLE[i.min(3)],
            ERKENNUNG => self.erkennung = if w >= 0.5 { Erkennung::Summe } else { Erkennung::Max },
            MESSART => self.messart = if w >= 0.5 { Messart::Rms } else { Messart::Peak },
            SC_FILTER => self.sc_filter = w >= 0.5,
            SC_FILTER_TYP => self.sc_filter_typ = ScFilterTyp::ALLE[i.min(4)],
            SC_FREQUENZ => self.sc_frequenz = w,
            SC_Q => self.sc_q = w,
            SC_GAIN => self.sc_gain_db = w,
            ABHOEREN => self.abhoeren = w >= 0.5,
            _ => {}
        }
    }
}

/// Parameter-IDs des Kompressors.
pub mod komp_param {
    use super::*;

    pub const TYP: u32 = 0;
    pub const SCHWELLE: u32 = 1;
    pub const RATIO: u32 = 2;
    pub const MAKEUP: u32 = 3;
    pub const KNEE: u32 = 4;
    pub const ATTACK: u32 = 5;
    pub const RELEASE: u32 = 6;
    pub const AUTO_RELEASE: u32 = 7;
    pub const AUTO_GAIN: u32 = 8;
    pub const EINGANG: u32 = 9;
    pub const AUSGANG: u32 = 10;
    pub const MIX: u32 = 11;
    pub const LIMITER: u32 = 12;
    pub const LIMITER_SCHWELLE: u32 = 13;
    pub const VERZERRUNG: u32 = 14;
    pub const ERKENNUNG: u32 = 15;
    pub const MESSART: u32 = 16;
    pub const SC_FILTER: u32 = 17;
    pub const SC_FILTER_TYP: u32 = 18;
    pub const SC_FREQUENZ: u32 = 19;
    pub const SC_Q: u32 = 20;
    pub const SC_GAIN: u32 = 21;
    pub const ABHOEREN: u32 = 22;
    pub const ANZAHL: u32 = 23;

    /// Reglerweg der Ratio wie am Gerät: 1 · 1,4 · 2 · 3 · 5 · 8 · 12 · 20 · 30 in gleichen Schritten
    pub const RATIO_WEG: [(f64, f64); 9] =
        [(0.0, 1.0), (0.125, 1.4), (0.25, 2.0), (0.375, 3.0), (0.5, 5.0), (0.625, 8.0), (0.75, 12.0), (0.875, 20.0), (1.0, 30.0)];
    /// Make-up: −20 · −15 · −10 · −5 · 0 · 5 · 10 · 15 · 20 · 30 · 40 · 50 dB in gleichen Schritten
    pub const MAKEUP_WEG: [(f64, f64); 12] = [
        (0.0, -20.0),
        (1.0 / 11.0, -15.0),
        (2.0 / 11.0, -10.0),
        (3.0 / 11.0, -5.0),
        (4.0 / 11.0, 0.0),
        (5.0 / 11.0, 5.0),
        (6.0 / 11.0, 10.0),
        (7.0 / 11.0, 15.0),
        (8.0 / 11.0, 20.0),
        (9.0 / 11.0, 30.0),
        (10.0 / 11.0, 40.0),
        (1.0, 50.0),
    ];
    /// Attack: 0 · 5 · 10 · 15 · 20 · 50 · 80 · 120 · 160 · 200 ms in gleichen Schritten
    pub const ATTACK_WEG: [(f64, f64); 10] = [
        (0.0, 0.0),
        (1.0 / 9.0, 5.0),
        (2.0 / 9.0, 10.0),
        (3.0 / 9.0, 15.0),
        (4.0 / 9.0, 20.0),
        (5.0 / 9.0, 50.0),
        (6.0 / 9.0, 80.0),
        (7.0 / 9.0, 120.0),
        (8.0 / 9.0, 160.0),
        (1.0, 200.0),
    ];
    /// Release: 5 · 10 · 20 · 50 · 100 · 200 · 500 · 1000 · 2000 · 5000 ms in gleichen Schritten
    pub const RELEASE_WEG: [(f64, f64); 10] = [
        (0.0, 5.0),
        (1.0 / 9.0, 10.0),
        (2.0 / 9.0, 20.0),
        (3.0 / 9.0, 50.0),
        (4.0 / 9.0, 100.0),
        (5.0 / 9.0, 200.0),
        (6.0 / 9.0, 500.0),
        (7.0 / 9.0, 1000.0),
        (8.0 / 9.0, 2000.0),
        (1.0, 5000.0),
    ];

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        let d = KompEinstellung::default();
        Some(match id {
            TYP => ParamBereich::auswahl(&KompTyp::NAMEN, 0),
            SCHWELLE => ParamBereich::linear(-50.0, 0.0, d.schwelle_db, Db),
            RATIO => ParamBereich::stuetzen(&RATIO_WEG, d.ratio, Verhaeltnis),
            MAKEUP => ParamBereich::stuetzen(&MAKEUP_WEG, d.makeup_db, Db),
            KNEE => ParamBereich::linear(0.0, 1.0, d.knee, Keine),
            ATTACK => ParamBereich::stuetzen(&ATTACK_WEG, d.attack_ms, Ms),
            RELEASE => ParamBereich::stuetzen(&RELEASE_WEG, d.release_ms, Ms),
            AUTO_RELEASE => ParamBereich::schalter(d.auto_release),
            AUTO_GAIN => ParamBereich::auswahl(&AutoGain::NAMEN, 0),
            EINGANG => ParamBereich::linear(-30.0, 30.0, 0.0, Db),
            AUSGANG => ParamBereich::linear(-30.0, 30.0, 0.0, Db),
            MIX => ParamBereich::linear(0.0, 1.0, 1.0, Prozent),
            LIMITER => ParamBereich::schalter(false),
            LIMITER_SCHWELLE => ParamBereich::linear(-10.0, 0.0, 0.0, Db),
            VERZERRUNG => ParamBereich::auswahl(&Verzerrung::NAMEN, 0),
            ERKENNUNG => ParamBereich::auswahl(&Erkennung::NAMEN, 0),
            MESSART => ParamBereich::auswahl(&Messart::NAMEN, 0),
            SC_FILTER => ParamBereich::schalter(false),
            SC_FILTER_TYP => ParamBereich::auswahl(&ScFilterTyp::NAMEN, 2),
            SC_FREQUENZ => ParamBereich::log(20.0, 20_000.0, d.sc_frequenz, Hz),
            SC_Q => ParamBereich::log(0.1, 10.0, d.sc_q, Keine),
            SC_GAIN => ParamBereich::linear(-18.0, 18.0, 0.0, Db),
            ABHOEREN => ParamBereich::schalter(false),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            TYP => "Schaltung",
            SCHWELLE => "Schwelle",
            RATIO => "Ratio",
            MAKEUP => "Make-up",
            KNEE => "Knie",
            ATTACK => "Attack",
            RELEASE => "Release",
            AUTO_RELEASE => "Release automatisch",
            AUTO_GAIN => "Auto Gain",
            EINGANG => "Eingang",
            AUSGANG => "Ausgang",
            MIX => "Mix",
            LIMITER => "Limiter",
            LIMITER_SCHWELLE => "Limiter Schwelle",
            VERZERRUNG => "Verzerrung",
            ERKENNUNG => "Erkennung",
            MESSART => "Messart",
            SC_FILTER => "Sidechain-Filter",
            SC_FILTER_TYP => "Sidechain-Filter Art",
            SC_FREQUENZ => "Sidechain-Filter Frequenz",
            SC_Q => "Sidechain-Filter Q",
            SC_GAIN => "Sidechain-Filter Gain",
            ABHOEREN => "Sidechain abhören",
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Kanal-Werkzeug (OSY-30): Gain, Stereo-Breite, Mono, Phase, Balance, DC
// ---------------------------------------------------------------------------

fn bass_mono_hz_std() -> f64 {
    120.0
}

fn ist_bass_mono_hz_std(x: &f64) -> bool {
    *x == 120.0
}

fn breite_std() -> f64 {
    1.0
}

/// Einstellungen des Kanal-Werkzeugs (OSY-30).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WerkzeugEinstellung {
    /// Verstärkung in dB (−96…+24 dB; ≤ −95,9 dB = Stille)
    #[serde(skip_serializing_if = "ist_null")]
    pub gain_db: f64,
    /// Stereo-Breite als Faktor: 0 = Mono, 1 = Original (100 %), 2 = doppelt breit (200 %)
    #[serde(default = "breite_std", skip_serializing_if = "ist_eins")]
    pub breite: f64,
    /// Stereo-Balance: −1 = ganz links, 0 = Mitte, +1 = ganz rechts
    #[serde(skip_serializing_if = "ist_null")]
    pub balance: f64,
    /// Mono-Schalter (summiert L+R zu Mitte, behält die eingestellte Breite zum Zurückschalten)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub mono: bool,
    /// Polarität linker Kanal umkehren (× −1)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub phase_l: bool,
    /// Polarität rechter Kanal umkehren (× −1)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub phase_r: bool,
    /// Linken und rechten Kanal tauschen
    #[serde(skip_serializing_if = "ist_falsch")]
    pub tausch: bool,
    /// Gleichspannungs-Filter (~5 Hz Hochpass 1. Ordnung)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub dc_filter: bool,
    /// Tiefen unterhalb von `bass_mono_hz` auf Mono bündeln (Hochpass im Seitensignal)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub bass_mono: bool,
    /// Trennfrequenz für Bass-Mono in Hz (20…500 Hz)
    #[serde(default = "bass_mono_hz_std", skip_serializing_if = "ist_bass_mono_hz_std")]
    pub bass_mono_hz: f64,
}

fn ist_falsch(b: &bool) -> bool {
    !*b
}

impl Default for WerkzeugEinstellung {
    fn default() -> Self {
        WerkzeugEinstellung {
            gain_db: 0.0,
            breite: 1.0,
            balance: 0.0,
            mono: false,
            phase_l: false,
            phase_r: false,
            tausch: false,
            dc_filter: false,
            bass_mono: false,
            bass_mono_hz: 120.0,
        }
    }
}

impl WerkzeugEinstellung {
    fn wert(&self, id: u32) -> Option<f64> {
        use werkzeug_param::*;
        Some(match id {
            GAIN => self.gain_db,
            BREITE => self.breite,
            BALANCE => self.balance,
            MONO => self.mono as u8 as f64,
            PHASE_L => self.phase_l as u8 as f64,
            PHASE_R => self.phase_r as u8 as f64,
            TAUSCH => self.tausch as u8 as f64,
            DC_FILTER => self.dc_filter as u8 as f64,
            BASS_MONO => self.bass_mono as u8 as f64,
            BASS_MONO_HZ => self.bass_mono_hz,
            _ => return None,
        })
    }

    fn setzen(&mut self, id: u32, w: f64) {
        use werkzeug_param::*;
        match id {
            GAIN => self.gain_db = w,
            BREITE => self.breite = w,
            BALANCE => self.balance = w,
            MONO => self.mono = w >= 0.5,
            PHASE_L => self.phase_l = w >= 0.5,
            PHASE_R => self.phase_r = w >= 0.5,
            TAUSCH => self.tausch = w >= 0.5,
            DC_FILTER => self.dc_filter = w >= 0.5,
            BASS_MONO => self.bass_mono = w >= 0.5,
            BASS_MONO_HZ => self.bass_mono_hz = w,
            _ => {}
        }
    }
}

/// Parameter-IDs des Kanal-Werkzeugs (OSY-30).
pub mod werkzeug_param {
    use super::*;

    pub const GAIN: u32 = 0;
    pub const BREITE: u32 = 1;
    pub const BALANCE: u32 = 2;
    pub const MONO: u32 = 3;
    pub const PHASE_L: u32 = 4;
    pub const PHASE_R: u32 = 5;
    pub const TAUSCH: u32 = 6;
    pub const DC_FILTER: u32 = 7;
    pub const BASS_MONO: u32 = 8;
    pub const BASS_MONO_HZ: u32 = 9;
    pub const ANZAHL: u32 = 10;

    /// Reglerweg für Gain: Mitte (0,5) = 0 dB, fein zwischen −24 und +24 dB, ganz links −96 dB (Stille).
    pub const GAIN_WEG: [(f64, f64); 5] = [(0.0, -96.0), (0.25, -24.0), (0.5, 0.0), (0.75, 12.0), (1.0, 24.0)];

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        let d = WerkzeugEinstellung::default();
        Some(match id {
            GAIN => ParamBereich::stuetzen(&GAIN_WEG, d.gain_db, Db),
            BREITE => ParamBereich::linear(0.0, 2.0, d.breite, Prozent),
            BALANCE => ParamBereich::linear(-1.0, 1.0, d.balance, Prozent),
            MONO => ParamBereich::schalter(d.mono),
            PHASE_L => ParamBereich::schalter(d.phase_l),
            PHASE_R => ParamBereich::schalter(d.phase_r),
            TAUSCH => ParamBereich::schalter(d.tausch),
            DC_FILTER => ParamBereich::schalter(d.dc_filter),
            BASS_MONO => ParamBereich::schalter(d.bass_mono),
            BASS_MONO_HZ => ParamBereich::log(20.0, 500.0, d.bass_mono_hz, Hz),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            GAIN => "Gain",
            BREITE => "Breite",
            BALANCE => "Balance",
            MONO => "Mono",
            PHASE_L => "Phase L",
            PHASE_R => "Phase R",
            TAUSCH => "L/R tauschen",
            DC_FILTER => "DC-Filter",
            BASS_MONO => "Bass-Mono",
            BASS_MONO_HZ => "Bass-Mono Frequenz",
            _ => return None,
        })
    }
}

// ---------------------------------------------------------------------------
// Limiter (OSY-60): True-Peak-Lookahead-Limiter mit eigenen Charakter-Stilen
// ---------------------------------------------------------------------------

/// Charakter-Stil des Limiters (OSY-60, eigene Namen).
///
/// Die Reihenfolge der Varianten ist die Stufe des Parameters [`limiter_param::STIL`] und
/// bleibt: Neue Stile kommen hinten dazu. Die ersten fünf gab es schon vor dem Ausbau; sie
/// laden aus alten Projekten unter demselben Namen. Für die Anzeige gibt es
/// [`LimiterStil::REIHENFOLGE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterStil {
    /// Der Allzweck-Stil: sehr sauber, sehr laut, auch mit fast keinem Lookahead
    #[default]
    Klar,
    /// Bleibt dem Klang treu, vermeidet Pumpen und Färbung
    Transparent,
    /// Hebt Transienten vor der Begrenzung an: erhält Druck und Klarheit
    Druckvoll,
    /// Begrenzt angriffslustig, nah am Clipping
    Laut,
    /// Nie Verzerrung: für leise, akustische Musik und einzelne Instrumente
    Sanft,
    /// Deutlich hörbar: kernig, pumpt etwas, für einzelne Spuren und Beats
    Wuchtig,
    /// Guter Mittelweg zwischen Lautheit und Durchsichtigkeit
    Ausgewogen,
    /// Für Gruppen und einzelne Spuren: klebt, pumpt, drückt zusammen
    Gruppe,
}

impl LimiterStil {
    pub const ALLE: [LimiterStil; 8] = [
        LimiterStil::Klar,
        LimiterStil::Transparent,
        LimiterStil::Druckvoll,
        LimiterStil::Laut,
        LimiterStil::Sanft,
        LimiterStil::Wuchtig,
        LimiterStil::Ausgewogen,
        LimiterStil::Gruppe,
    ];
    pub const NAMEN: [&'static str; 8] = ["Klar", "Transparent", "Druckvoll", "Laut", "Sanft", "Wuchtig", "Ausgewogen", "Gruppe"];
    /// Reihenfolge für die Auswahl in der Oberfläche: erst die vier klassischen Stile (die
    /// Transientenstufe regelt jede Halbwelle), dann die vier klirrarmen.
    pub const REIHENFOLGE: [LimiterStil; 8] = [
        LimiterStil::Transparent,
        LimiterStil::Wuchtig,
        LimiterStil::Druckvoll,
        LimiterStil::Ausgewogen,
        LimiterStil::Laut,
        LimiterStil::Klar,
        LimiterStil::Gruppe,
        LimiterStil::Sanft,
    ];

    pub fn name(self) -> &'static str {
        LimiterStil::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> LimiterStil {
        LimiterStil::ALLE[i.min(LimiterStil::ALLE.len() - 1)]
    }

    /// Ein Satz für die Oberfläche (Tooltip, Auswahlliste).
    pub fn beschreibung(self) -> &'static str {
        match self {
            LimiterStil::Klar => "Allzweck: sehr sauber und laut, auch mit fast keinem Lookahead",
            LimiterStil::Transparent => "Bleibt dem Klang treu, ohne Pumpen und Färbung",
            LimiterStil::Druckvoll => "Hebt Transienten vor der Begrenzung an, erhält Druck und Klarheit",
            LimiterStil::Laut => "Angriffslustig, nah am Clipping, für dichte Master",
            LimiterStil::Sanft => "Nie Verzerrung: für akustische Musik und einzelne Instrumente",
            LimiterStil::Wuchtig => "Kernig und hörbar, pumpt etwas: für Spuren und Beats",
            LimiterStil::Ausgewogen => "Mittelweg zwischen Lautheit und Durchsichtigkeit",
            LimiterStil::Gruppe => "Für Gruppen: klebt, pumpt, drückt zusammen",
        }
    }

    /// Klirrarme Stile: Die Minderung bleibt über die Schwingung eines Tons konstant, auch im
    /// Bass. Die anderen vier regeln jede Halbwelle (lauter, kantiger, mehr Klirr bei tiefen Tönen).
    pub fn klirrarm(self) -> bool {
        matches!(self, LimiterStil::Klar | LimiterStil::Laut | LimiterStil::Sanft | LimiterStil::Gruppe)
    }
}

/// Überabtastung im Limiter. Neue Stufen kommen hinten dazu.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterUeberabtastung {
    #[default]
    Aus,
    X2,
    X4,
    X8,
    X16,
    X32,
}

impl LimiterUeberabtastung {
    pub const ALLE: [LimiterUeberabtastung; 6] =
        [LimiterUeberabtastung::Aus, LimiterUeberabtastung::X2, LimiterUeberabtastung::X4, LimiterUeberabtastung::X8, LimiterUeberabtastung::X16, LimiterUeberabtastung::X32];
    pub const NAMEN: [&'static str; 6] = ["Aus", "2×", "4×", "8×", "16×", "32×"];

    pub fn faktor(self) -> usize {
        1 << (self as usize)
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE[i.min(Self::ALLE.len() - 1)]
    }
}

/// Wortbreite, auf die der Ausgang gerundet wird (mit TPDF-Dither). Die Reihenfolge der
/// Varianten ist die Stufe des Parameters und bleibt; für die Anzeige gibt es
/// [`LimiterDither::REIHENFOLGE`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterDither {
    #[default]
    Aus,
    Bit16,
    Bit24,
    Bit18,
    Bit20,
    Bit22,
}

impl LimiterDither {
    pub const ALLE: [LimiterDither; 6] = [LimiterDither::Aus, LimiterDither::Bit16, LimiterDither::Bit24, LimiterDither::Bit18, LimiterDither::Bit20, LimiterDither::Bit22];
    pub const NAMEN: [&'static str; 6] = ["Aus", "16 Bit", "24 Bit", "18 Bit", "20 Bit", "22 Bit"];
    /// Reihenfolge für die Auswahl in der Oberfläche
    pub const REIHENFOLGE: [LimiterDither; 6] = [LimiterDither::Aus, LimiterDither::Bit24, LimiterDither::Bit22, LimiterDither::Bit20, LimiterDither::Bit18, LimiterDither::Bit16];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE[i.min(Self::ALLE.len() - 1)]
    }

    /// Wortbreite in Bit; `None` = kein Dither, kein Runden.
    pub fn bits(self) -> Option<u32> {
        match self {
            LimiterDither::Aus => None,
            LimiterDither::Bit16 => Some(16),
            LimiterDither::Bit18 => Some(18),
            LimiterDither::Bit20 => Some(20),
            LimiterDither::Bit22 => Some(22),
            LimiterDither::Bit24 => Some(24),
        }
    }

    pub fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }
}

/// Rauschformung des Dithers: verschiebt das Rundungsrauschen dorthin, wo das Ohr es weniger hört.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterDitherForm {
    /// keine Formung: weißes Rauschen
    Flach,
    /// senkt das Rauschen im Ganzen um ein paar dB, hebt es über etwa 6 kHz
    Einfach,
    /// stärker: noch weniger Rauschen im Ganzen, über etwa 10 kHz deutlich mehr
    #[default]
    Optimiert,
    /// nach der Empfindlichkeit des Ohrs bei leisem Hören gewichtet (gedacht für 44,1 kHz)
    Gewichtet,
}

impl LimiterDitherForm {
    pub const ALLE: [LimiterDitherForm; 4] = [LimiterDitherForm::Flach, LimiterDitherForm::Einfach, LimiterDitherForm::Optimiert, LimiterDitherForm::Gewichtet];
    pub const NAMEN: [&'static str; 4] = ["Flach", "Einfach", "Optimiert", "Gewichtet"];
    /// Kennbuchstabe neben der Wortbreite („16 Bit (O)“)
    pub const KUERZEL: [&'static str; 4] = ["F", "E", "O", "G"];

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE[i.min(Self::ALLE.len() - 1)]
    }

    pub fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }
}

/// Ziel der Lautheitsanzeige (integrierte Lautheit in LUFS).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterLautheitsZiel {
    /// −9 LUFS: üblich für Audio-CDs
    Cd,
    /// −14 LUFS: etwa das Ziel der Streaming-Dienste
    #[default]
    Streaming,
    /// −23 LUFS: EBU R 128 (Rundfunk)
    Ebu,
    /// −24 LUFS: ATSC A/85, TR-B32
    Atsc,
    /// freier Wert, siehe [`LimiterLautheit::ziel_eigen_lufs`]
    Eigen,
}

impl LimiterLautheitsZiel {
    pub const ALLE: [LimiterLautheitsZiel; 5] = [LimiterLautheitsZiel::Cd, LimiterLautheitsZiel::Streaming, LimiterLautheitsZiel::Ebu, LimiterLautheitsZiel::Atsc, LimiterLautheitsZiel::Eigen];
    pub const NAMEN: [&'static str; 5] = ["−9 (CD)", "−14 (Streaming)", "−23 (EBU R 128)", "−24 (ATSC A/85)", "Eigenes Ziel"];

    pub fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    /// Fester Zielwert in LUFS; `None` bei [`LimiterLautheitsZiel::Eigen`].
    pub fn lufs(self) -> Option<f64> {
        match self {
            LimiterLautheitsZiel::Cd => Some(-9.0),
            LimiterLautheitsZiel::Streaming => Some(-14.0),
            LimiterLautheitsZiel::Ebu => Some(-23.0),
            LimiterLautheitsZiel::Atsc => Some(-24.0),
            LimiterLautheitsZiel::Eigen => None,
        }
    }

    /// Deckel in dBTP, den die Norm oder der Dienst zu diesem Ziel verlangt oder empfiehlt
    /// (CD −0,1, Streaming und EBU R 128 −1, ATSC A/85 −2); `None` beim eigenen Ziel.
    pub fn deckel_dbtp(self) -> Option<f64> {
        match self {
            LimiterLautheitsZiel::Cd => Some(-0.1),
            LimiterLautheitsZiel::Streaming | LimiterLautheitsZiel::Ebu => Some(-1.0),
            LimiterLautheitsZiel::Atsc => Some(-2.0),
            LimiterLautheitsZiel::Eigen => None,
        }
    }
}

/// Skala der Lautheitsanzeige: so viele LU über dem Ziel reicht sie (nach unten das Doppelte,
/// wie die Skalen „EBU +9“ und „EBU +18“ aus EBU Tech 3341).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterLautheitsSkala {
    #[default]
    Plus9,
    Plus18,
}

impl LimiterLautheitsSkala {
    pub const ALLE: [LimiterLautheitsSkala; 2] = [LimiterLautheitsSkala::Plus9, LimiterLautheitsSkala::Plus18];
    pub const NAMEN: [&'static str; 2] = ["Ziel +9", "Ziel +18"];

    /// (LU unter dem Ziel, LU über dem Ziel)
    pub fn bereich_lu(self) -> (f64, f64) {
        match self {
            LimiterLautheitsSkala::Plus9 => (-18.0, 9.0),
            LimiterLautheitsSkala::Plus18 => (-36.0, 18.0),
        }
    }
}

/// Welche Lautheit die Anzeige groß zeigt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LimiterLautheitsZeit {
    /// 400 ms
    Momentan,
    /// 3 s
    #[default]
    Kurzzeit,
    /// alles seit dem Zurücksetzen, mit beiden Toren
    Integriert,
}

impl LimiterLautheitsZeit {
    pub const ALLE: [LimiterLautheitsZeit; 3] = [LimiterLautheitsZeit::Momentan, LimiterLautheitsZeit::Kurzzeit, LimiterLautheitsZeit::Integriert];
    pub const NAMEN: [&'static str; 3] = ["Momentan", "Kurzzeit", "Integriert"];
}

fn lim_ziel_eigen_std() -> f64 {
    -16.0
}
fn ist_lim_ziel_eigen_std(x: &f64) -> bool {
    *x == -16.0
}

/// Einstellungen der Lautheitsanzeige des Limiters. Reine Anzeige: ändert den Klang nicht und
/// hat keine Parameter-ID. Gemessen wird immer alles (siehe `osynth_geraete::limiter::LimiterAnzeige`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LimiterLautheit {
    #[serde(skip_serializing_if = "ist_standard")]
    pub ziel: LimiterLautheitsZiel,
    /// Zielwert in LUFS bei [`LimiterLautheitsZiel::Eigen`] (−60…0)
    #[serde(default = "lim_ziel_eigen_std", skip_serializing_if = "ist_lim_ziel_eigen_std")]
    pub ziel_eigen_lufs: f64,
    #[serde(skip_serializing_if = "ist_standard")]
    pub skala: LimiterLautheitsSkala,
    /// Werte bezogen auf das Ziel zeigen (LU, das Ziel ist 0) statt in LUFS
    #[serde(skip_serializing_if = "ist_falsch")]
    pub relativ: bool,
    #[serde(skip_serializing_if = "ist_standard")]
    pub zeit: LimiterLautheitsZeit,
    /// Bei „Integriert“: als Höchstwert den der Kurzzeit-Lautheit zeigen (sonst den momentanen)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub hoechstwert_kurzzeit: bool,
}

impl Default for LimiterLautheit {
    fn default() -> Self {
        LimiterLautheit { ziel: LimiterLautheitsZiel::default(), ziel_eigen_lufs: -16.0, skala: LimiterLautheitsSkala::default(), relativ: false, zeit: LimiterLautheitsZeit::default(), hoechstwert_kurzzeit: false }
    }
}

impl LimiterLautheit {
    /// Zielwert in LUFS
    pub fn ziel_lufs(&self) -> f64 {
        self.ziel.lufs().unwrap_or(self.ziel_eigen_lufs.clamp(-60.0, 0.0))
    }

    /// Bereich der Skala in LUFS (unten, oben)
    pub fn bereich_lufs(&self) -> (f64, f64) {
        let (u, o) = self.skala.bereich_lu();
        (self.ziel_lufs() + u, self.ziel_lufs() + o)
    }

    /// Gibt es zur Messung eine Toleranz der Norm? EBU R 128: ±1 LU um das Ziel (für
    /// Live-Programm; ±0,5 LU sonst).
    pub fn toleranz_lu(&self) -> f64 {
        1.0
    }
}

fn lim_deckel_std() -> f64 { -1.0 }
fn ist_lim_deckel_std(x: &f64) -> bool { *x == -1.0 }
fn lim_lookahead_std() -> f64 { 1.5 }
fn ist_lim_lookahead_std(x: &f64) -> bool { *x == 1.5 }
fn lim_attack_std() -> f64 { 250.0 }
fn ist_lim_attack_std(x: &f64) -> bool { *x == 250.0 }
fn lim_release_std() -> f64 { 200.0 }
fn ist_lim_release_std(x: &f64) -> bool { *x == 200.0 }

/// Einstellungen des Limiters (OSY-60).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LimiterEinstellung {
    /// Eingangsverstärkung in dB (0…+30 dB)
    #[serde(skip_serializing_if = "ist_null")]
    pub verstaerkung_db: f64,
    /// Ausgangsdeckel in dBTP (−30…0 dB, Standard −1,0 dBTP)
    #[serde(default = "lim_deckel_std", skip_serializing_if = "ist_lim_deckel_std")]
    pub deckel_db: f64,
    /// Charakter-Stil
    #[serde(skip_serializing_if = "ist_standard")]
    pub stil: LimiterStil,
    /// Vorausschau der Transientenstufe in ms (0…5 ms). Ändert die Latenz nicht.
    #[serde(default = "lim_lookahead_std", skip_serializing_if = "ist_lim_lookahead_std")]
    pub lookahead_ms: f64,
    /// Attack der Hüllstufe in ms (0…10 s): wie schnell sie nach einer Überschreitung einsetzt
    #[serde(default = "lim_attack_std", skip_serializing_if = "ist_lim_attack_std")]
    pub attack_ms: f64,
    /// Release der Hüllstufe in ms (0…10 s)
    #[serde(default = "lim_release_std", skip_serializing_if = "ist_lim_release_std")]
    pub release_ms: f64,
    /// Stereo-Kopplung der Transientenstufe (0 = getrennt, 1 = 100 % gekoppelt)
    #[serde(default = "breite_std", skip_serializing_if = "ist_eins")]
    pub kopplung_transienten: f64,
    /// Stereo-Kopplung der Hüllstufe (0 = getrennt, 1 = 100 % gekoppelt)
    #[serde(default = "breite_std", skip_serializing_if = "ist_eins")]
    pub kopplung_release: f64,
    /// Interne Überabtastung (Aus, 2× … 32×)
    #[serde(skip_serializing_if = "ist_standard")]
    pub ueberabtastung: LimiterUeberabtastung,
    /// True-Peak-Begrenzung: der Deckel gilt auch zwischen den Samples (Standard An)
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub true_peak: bool,
    /// DC-Filter (1,46 Hz Hochpass 1. Ordnung)
    #[serde(skip_serializing_if = "ist_falsch")]
    pub dc_filter: bool,
    /// Wortbreite des Ausgangs (TPDF-Dither und Runden)
    #[serde(skip_serializing_if = "ist_standard")]
    pub dither: LimiterDither,
    /// 1:1 Abhören: nimmt die Verstärkung am Ausgang wieder weg, zum Vergleich bei gleicher Lautstärke
    #[serde(skip_serializing_if = "ist_falsch")]
    pub einheit_abhoeren: bool,
    /// Differenz abhören: nur das, was der Limiter wegnimmt
    #[serde(skip_serializing_if = "ist_falsch")]
    pub differenz_abhoeren: bool,
    /// Rauschformung des Dithers
    #[serde(skip_serializing_if = "ist_standard")]
    pub dither_form: LimiterDitherForm,
    /// Die externe Sidechain löst die Begrenzung aus (statt des eigenen Signals), z. B. für Stems
    #[serde(skip_serializing_if = "ist_falsch")]
    pub sidechain_ausloeser: bool,
    /// Lautheitsanzeige: Ziel, Skala, Zeitmaß (ohne Einfluss auf den Klang)
    #[serde(skip_serializing_if = "ist_standard")]
    pub lautheit: LimiterLautheit,
}

impl Default for LimiterEinstellung {
    fn default() -> Self {
        LimiterEinstellung {
            verstaerkung_db: 0.0,
            deckel_db: -1.0,
            stil: LimiterStil::Klar,
            lookahead_ms: 1.5,
            attack_ms: 250.0,
            release_ms: 200.0,
            kopplung_transienten: 1.0,
            kopplung_release: 1.0,
            ueberabtastung: LimiterUeberabtastung::Aus,
            true_peak: true,
            dc_filter: false,
            dither: LimiterDither::Aus,
            einheit_abhoeren: false,
            differenz_abhoeren: false,
            dither_form: LimiterDitherForm::default(),
            sidechain_ausloeser: false,
            lautheit: LimiterLautheit::default(),
        }
    }
}

impl LimiterEinstellung {
    fn wert(&self, id: u32) -> Option<f64> {
        use limiter_param::*;
        Some(match id {
            VERSTAERKUNG => self.verstaerkung_db,
            DECKEL => self.deckel_db,
            STIL => self.stil as u8 as f64,
            LOOKAHEAD => self.lookahead_ms,
            ATTACK => self.attack_ms,
            RELEASE => self.release_ms,
            KOPPLUNG_TRANSIENTEN => self.kopplung_transienten,
            KOPPLUNG_RELEASE => self.kopplung_release,
            UEBERABTASTUNG => self.ueberabtastung as u8 as f64,
            TRUE_PEAK => self.true_peak as u8 as f64,
            DC_FILTER => self.dc_filter as u8 as f64,
            DITHER => self.dither as u8 as f64,
            EINHEIT => self.einheit_abhoeren as u8 as f64,
            DIFFERENZ => self.differenz_abhoeren as u8 as f64,
            DITHER_FORM => self.dither_form as u8 as f64,
            SIDECHAIN => self.sidechain_ausloeser as u8 as f64,
            _ => return None,
        })
    }

    fn setzen(&mut self, id: u32, w: f64) {
        use limiter_param::*;
        let i = w as usize;
        match id {
            VERSTAERKUNG => self.verstaerkung_db = w,
            DECKEL => self.deckel_db = w,
            STIL => self.stil = LimiterStil::aus_index(i),
            LOOKAHEAD => self.lookahead_ms = w,
            ATTACK => self.attack_ms = w,
            RELEASE => self.release_ms = w,
            KOPPLUNG_TRANSIENTEN => self.kopplung_transienten = w,
            KOPPLUNG_RELEASE => self.kopplung_release = w,
            UEBERABTASTUNG => self.ueberabtastung = LimiterUeberabtastung::aus_index(i),
            TRUE_PEAK => self.true_peak = w >= 0.5,
            DC_FILTER => self.dc_filter = w >= 0.5,
            DITHER => self.dither = LimiterDither::aus_index(i),
            EINHEIT => self.einheit_abhoeren = w >= 0.5,
            DIFFERENZ => self.differenz_abhoeren = w >= 0.5,
            DITHER_FORM => self.dither_form = LimiterDitherForm::aus_index(i),
            SIDECHAIN => self.sidechain_ausloeser = w >= 0.5,
            _ => {}
        }
    }
}

/// Parameter-IDs des Limiters (OSY-60). IDs 0 bis 12 gab es schon vor dem Ausbau.
pub mod limiter_param {
    use super::*;

    pub const VERSTAERKUNG: u32 = 0;
    pub const DECKEL: u32 = 1;
    pub const STIL: u32 = 2;
    pub const LOOKAHEAD: u32 = 3;
    pub const ATTACK: u32 = 4;
    pub const RELEASE: u32 = 5;
    pub const KOPPLUNG_TRANSIENTEN: u32 = 6;
    pub const KOPPLUNG_RELEASE: u32 = 7;
    pub const UEBERABTASTUNG: u32 = 8;
    pub const TRUE_PEAK: u32 = 9;
    pub const DC_FILTER: u32 = 10;
    pub const DITHER: u32 = 11;
    pub const EINHEIT: u32 = 12;
    /// Differenz abhören (nur was der Limiter wegnimmt)
    pub const DIFFERENZ: u32 = 13;
    /// Rauschformung des Dithers
    pub const DITHER_FORM: u32 = 14;
    /// Die externe Sidechain löst aus
    pub const SIDECHAIN: u32 = 15;
    pub const ANZAHL: u32 = 16;

    /// Reglerweg von Attack: `10 s · n⁴` an den Stützstellen (0 ms, 1 ms, 16 ms, 81 ms, 256 ms,
    /// 625 ms, 1,3 s, 2,4 s, 4,1 s, 6,6 s, 10 s), dazwischen gerade.
    pub static ATTACK_WEG: [(f64, f64); 11] =
        [(0.0, 0.0), (0.1, 1.0), (0.2, 16.0), (0.3, 81.0), (0.4, 256.0), (0.5, 625.0), (0.6, 1296.0), (0.7, 2401.0), (0.8, 4096.0), (0.9, 6561.0), (1.0, 10000.0)];
    /// Reglerweg von Release: `(19 · n)³ ms` an den Stützstellen bis n = 0,9 (5 s), dann gerade
    /// bis 10 s.
    pub static RELEASE_WEG: [(f64, f64); 11] =
        [(0.0, 0.0), (0.1, 6.859), (0.2, 54.872), (0.3, 185.193), (0.4, 438.976), (0.5, 857.375), (0.6, 1481.544), (0.7, 2352.637), (0.8, 3511.808), (0.9, 5000.211), (1.0, 10000.0)];

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        let d = LimiterEinstellung::default();
        Some(match id {
            VERSTAERKUNG => ParamBereich::linear(0.0, 30.0, d.verstaerkung_db, Db),
            DECKEL => ParamBereich::linear(-30.0, 0.0, d.deckel_db, Db),
            STIL => ParamBereich::auswahl(&LimiterStil::NAMEN, 0),
            LOOKAHEAD => ParamBereich::linear(0.0, 5.0, d.lookahead_ms, Ms),
            ATTACK => ParamBereich::stuetzen(&ATTACK_WEG, d.attack_ms, Ms),
            RELEASE => ParamBereich::stuetzen(&RELEASE_WEG, d.release_ms, Ms),
            KOPPLUNG_TRANSIENTEN => ParamBereich::linear(0.0, 1.0, d.kopplung_transienten, Prozent),
            KOPPLUNG_RELEASE => ParamBereich::linear(0.0, 1.0, d.kopplung_release, Prozent),
            UEBERABTASTUNG => ParamBereich::auswahl(&LimiterUeberabtastung::NAMEN, 0),
            TRUE_PEAK => ParamBereich::schalter(d.true_peak),
            DC_FILTER => ParamBereich::schalter(d.dc_filter),
            DITHER => ParamBereich::auswahl(&LimiterDither::NAMEN, 0),
            EINHEIT => ParamBereich::schalter(d.einheit_abhoeren),
            DIFFERENZ => ParamBereich::schalter(d.differenz_abhoeren),
            DITHER_FORM => ParamBereich::auswahl(&LimiterDitherForm::NAMEN, LimiterDitherForm::Optimiert as usize),
            SIDECHAIN => ParamBereich::schalter(d.sidechain_ausloeser),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            VERSTAERKUNG => "Verstärkung",
            DECKEL => "Deckel",
            STIL => "Stil",
            LOOKAHEAD => "Lookahead",
            ATTACK => "Attack",
            RELEASE => "Release",
            KOPPLUNG_TRANSIENTEN => "Kopplung Transienten",
            KOPPLUNG_RELEASE => "Kopplung Release",
            UEBERABTASTUNG => "Überabtastung",
            TRUE_PEAK => "True Peak",
            DC_FILTER => "DC-Filter",
            DITHER => "Dithering",
            EINHEIT => "1:1 Abhören",
            DIFFERENZ => "Differenz abhören",
            DITHER_FORM => "Rauschformung",
            SIDECHAIN => "Sidechain löst aus",
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bereiche_hin_und_zurueck() {
        for art in EigenArt::ALLE {
            for id in 0..art.param_anzahl() {
                let Some(b) = param_bereich(art, id) else { continue };
                assert!(param_name(art, id).is_some(), "{art:?} {id} ohne Namen");
                assert!(b.min <= b.standard && b.standard <= b.max, "{art:?} {id}: Standard außerhalb");
                for i in 0..=20 {
                    let n = i as f64 / 20.0;
                    let w = b.wert(n);
                    assert!(w >= b.min && w <= b.max);
                    if b.stufen() == 0 {
                        assert!((b.normiert(w) - n).abs() < 1e-9, "{art:?} {id}: {n} → {w} → {}", b.normiert(w));
                    }
                }
                assert_eq!(b.wert(0.0), b.min);
                assert_eq!(b.wert(1.0), b.max);
                assert_eq!(b.begrenzen(f64::NAN), b.standard);
                assert!(!b.text(b.standard).is_empty());
            }
        }
    }

    #[test]
    fn werte_lesen_und_setzen() {
        for art in EigenArt::ALLE {
            let mut g = art.standard();
            for id in 0..art.param_anzahl() {
                let Some(b) = param_bereich(art, id) else {
                    assert_eq!(g.wert(id), None);
                    assert!(!g.setzen(id, 1.0));
                    continue;
                };
                for n in [0.0, 0.3, 1.0] {
                    assert!(g.setzen_normiert(id, n));
                    let w = g.wert(id).unwrap();
                    assert!((w - b.wert(n)).abs() < 1e-9, "{art:?} {id}: gesetzt {} gelesen {w}", b.wert(n));
                }
            }
        }
    }

    #[test]
    fn eq_baender_und_plaetze() {
        let mut e = EqEinstellung::default();
        assert_eq!(e.band_anlegen(100.0), Some(0));
        assert_eq!(e.band_anlegen(1000.0), Some(1));
        assert_eq!(e.band_anlegen(5000.0), Some(2));
        e.band_entfernen(1);
        // Band 3 bleibt auf Platz 2, das nächste neue nimmt den freien Platz 1
        assert_eq!(e.baender.iter().map(|b| b.platz).collect::<Vec<_>>(), vec![0, 2]);
        assert_eq!(e.band_anlegen(300.0), Some(1));
        assert_eq!(e.baender.iter().map(|b| b.platz).collect::<Vec<_>>(), vec![0, 1, 2]);
        let mut g = EigenGeraet::KanalEq(e);
        // Parameter eines Bands setzen legt es an, BENUTZT = 0 löscht es
        assert!(g.setzen(eq_param::band(7, eq_param::GAIN), 6.0));
        assert_eq!(g.wert(eq_param::band(7, eq_param::BENUTZT)), Some(1.0));
        assert_eq!(g.wert(eq_param::band(7, eq_param::GAIN)), Some(6.0));
        assert!(g.setzen(eq_param::band(7, eq_param::BENUTZT), 0.0));
        assert_eq!(g.wert(eq_param::band(7, eq_param::BENUTZT)), Some(0.0));
        let EigenGeraet::KanalEq(e) = &g else { unreachable!() };
        assert!(e.band(7).is_none());
        // Parameterliste: nur globale und angelegte Bänder
        let liste = g.parameter();
        assert_eq!(liste.len(), 2 + 3 * eq_param::BELEGT as usize);
        assert_eq!(liste[2].name, "Band 1 angelegt");
        // voll: kein Platz mehr
        let mut voll = EqEinstellung::default();
        for _ in 0..EQ_BAENDER {
            assert!(voll.band_anlegen(1000.0).is_some());
        }
        assert_eq!(voll.band_anlegen(1000.0), None);
    }

    #[test]
    fn json_schlank_und_rundlauf() {
        let mut e = EqEinstellung::default();
        e.band_anlegen(120.0);
        let g = EigenGeraet::KanalEq(e);
        let j = serde_json::to_string(&g).unwrap();
        assert_eq!(j, r#"{"art":"kanal_eq","baender":[{"platz":0,"frequenz":120.0,"q":1.0}]}"#);
        assert_eq!(serde_json::from_str::<EigenGeraet>(&j).unwrap(), g);
        let k = EigenGeraet::Kompressor(KompEinstellung { typ: KompTyp::Opto, ratio: 4.0, ..Default::default() });
        let j = serde_json::to_string(&k).unwrap();
        assert_eq!(serde_json::from_str::<EigenGeraet>(&j).unwrap(), k);
        // fehlende Felder: Werkseinstellung
        let k: EigenGeraet = serde_json::from_str(r#"{"art":"kompressor","ratio":8.0}"#).unwrap();
        assert_eq!(k, EigenGeraet::Kompressor(KompEinstellung { ratio: 8.0, ..Default::default() }));
    }

    #[test]
    fn texte() {
        let b = komp_param::bereich(komp_param::SCHWELLE).unwrap();
        assert_eq!(b.text(-12.0), "−12,0 dB");
        assert_eq!(komp_param::bereich(komp_param::RATIO).unwrap().text(4.0), "4,0:1");
        assert_eq!(komp_param::bereich(komp_param::RELEASE).unwrap().text(2000.0), "2,00 s");
        assert_eq!(eq_param::bereich(eq_param::band(0, eq_param::FREQUENZ)).unwrap().text(1800.0), "1,80 kHz");
        assert_eq!(eq_param::bereich(eq_param::band(0, eq_param::TYP)).unwrap().text(3.0), "Hochpass");
        // Reglerweg der Ratio: Mitte = 5:1
        assert!((komp_param::bereich(komp_param::RATIO).unwrap().wert(0.5) - 5.0).abs() < 1e-12);
    }

    #[test]
    fn limiter_alte_projekte_laden_unveraendert() {
        // So stand ein Limiter in Projekten vor dem Ausbau (Stand r521): fünf Stile, Überabtastung
        // bis 8×, Dither 16/24 Bit. Alles lädt mit denselben Werten; was neu ist, hat seine Vorgabe.
        let alt = r#"{"art":"limiter","verstaerkung_db":6.5,"deckel_db":-0.3,"stil":"laut","lookahead_ms":2.0,"attack_ms":120.0,"release_ms":80.0,"kopplung_transienten":0.5,"kopplung_release":0.75,"ueberabtastung":"x8","true_peak":false,"dc_filter":true,"dither":"bit16","einheit_abhoeren":true}"#;
        let EigenGeraet::Limiter(l) = serde_json::from_str::<EigenGeraet>(alt).unwrap() else { panic!("kein Limiter") };
        assert_eq!((l.verstaerkung_db, l.deckel_db, l.lookahead_ms, l.attack_ms, l.release_ms), (6.5, -0.3, 2.0, 120.0, 80.0));
        assert_eq!((l.kopplung_transienten, l.kopplung_release), (0.5, 0.75));
        assert_eq!((l.stil, l.ueberabtastung, l.dither), (LimiterStil::Laut, LimiterUeberabtastung::X8, LimiterDither::Bit16));
        assert!(!l.true_peak && l.dc_filter && l.einheit_abhoeren);
        assert!(!l.differenz_abhoeren && !l.sidechain_ausloeser);
        assert_eq!(l.dither_form, LimiterDitherForm::Optimiert);
        assert_eq!(l.lautheit, LimiterLautheit::default());
        // alle fünf alten Stile und Stufen tragen ihre alten Namen und Nummern
        for (name, stil, nr) in [("klar", LimiterStil::Klar, 0), ("transparent", LimiterStil::Transparent, 1), ("druckvoll", LimiterStil::Druckvoll, 2), ("laut", LimiterStil::Laut, 3), ("sanft", LimiterStil::Sanft, 4)] {
            assert_eq!(serde_json::from_str::<LimiterStil>(&format!("\"{name}\"")).unwrap(), stil);
            assert_eq!(stil as usize, nr);
            assert_eq!(LimiterStil::aus_index(nr), stil);
        }
        for (name, stufe, nr) in [("aus", LimiterUeberabtastung::Aus, 0), ("x2", LimiterUeberabtastung::X2, 1), ("x4", LimiterUeberabtastung::X4, 2), ("x8", LimiterUeberabtastung::X8, 3)] {
            assert_eq!(serde_json::from_str::<LimiterUeberabtastung>(&format!("\"{name}\"")).unwrap(), stufe);
            assert_eq!(stufe as usize, nr);
        }
        for (name, d, nr) in [("aus", LimiterDither::Aus, 0), ("bit16", LimiterDither::Bit16, 1), ("bit24", LimiterDither::Bit24, 2)] {
            assert_eq!(serde_json::from_str::<LimiterDither>(&format!("\"{name}\"")).unwrap(), d);
            assert_eq!(d as usize, nr);
        }
        // die Parameter-IDs 0 bis 12 bedeuten dasselbe wie vorher, neue stehen dahinter
        use limiter_param::*;
        assert_eq!([VERSTAERKUNG, DECKEL, STIL, LOOKAHEAD, ATTACK, RELEASE, KOPPLUNG_TRANSIENTEN, KOPPLUNG_RELEASE, UEBERABTASTUNG, TRUE_PEAK, DC_FILTER, DITHER, EINHEIT], [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]);
        assert_eq!([DIFFERENZ, DITHER_FORM, SIDECHAIN, ANZAHL], [13, 14, 15, 16]);
        let g = EigenGeraet::Limiter(l);
        assert_eq!(g.wert(STIL), Some(3.0));
        assert_eq!(g.wert(UEBERABTASTUNG), Some(3.0));
        assert_eq!(g.wert(DITHER), Some(1.0));
        // ein unveränderter Limiter bleibt im Projekt eine Zeile, und ein neuer Rundlauf stimmt
        assert_eq!(serde_json::to_string(&EigenArt::Limiter.standard()).unwrap(), r#"{"art":"limiter"}"#);
        let neu = EigenGeraet::Limiter(LimiterEinstellung {
            stil: LimiterStil::Gruppe,
            ueberabtastung: LimiterUeberabtastung::X32,
            dither: LimiterDither::Bit20,
            dither_form: LimiterDitherForm::Gewichtet,
            differenz_abhoeren: true,
            sidechain_ausloeser: true,
            lautheit: LimiterLautheit { ziel: LimiterLautheitsZiel::Eigen, ziel_eigen_lufs: -11.5, skala: LimiterLautheitsSkala::Plus18, relativ: true, zeit: LimiterLautheitsZeit::Integriert, hoechstwert_kurzzeit: true },
            ..Default::default()
        });
        let j = serde_json::to_string(&neu).unwrap();
        assert_eq!(serde_json::from_str::<EigenGeraet>(&j).unwrap(), neu);
        assert!(j.contains(r#""stil":"gruppe""#) && j.contains(r#""ueberabtastung":"x32""#) && j.contains(r#""dither":"bit20""#) && j.contains(r#""dither_form":"gewichtet""#));
    }

    #[test]
    fn limiter_listen_bereiche_und_lautheitsziele() {
        // acht Stile, jeder mit Namen und Beschreibung; die Anzeige-Reihenfolge nennt jeden einmal
        assert_eq!(LimiterStil::ALLE.len(), 8);
        let mut gesehen = [false; 8];
        for s in LimiterStil::REIHENFOLGE {
            assert!(!s.name().is_empty() && !s.beschreibung().is_empty());
            assert!(!std::mem::replace(&mut gesehen[s as usize], true), "{s:?} doppelt");
        }
        assert_eq!(LimiterStil::ALLE.iter().filter(|s| s.klirrarm()).count(), 4);
        assert_eq!(LimiterStil::default(), LimiterStil::Klar);
        // Überabtastung bis 32×
        assert_eq!(LimiterUeberabtastung::ALLE.map(|u| u.faktor()), [1, 2, 4, 8, 16, 32]);
        assert_eq!(LimiterUeberabtastung::NAMEN[5], "32×");
        // Wortbreiten 16 bis 24 Bit, vier Formen
        assert_eq!(LimiterDither::REIHENFOLGE.map(|d| d.bits()), [None, Some(24), Some(22), Some(20), Some(18), Some(16)]);
        assert_eq!(LimiterDither::Bit18.name(), "18 Bit");
        assert_eq!(LimiterDitherForm::ALLE.map(|f| f.name()), ["Flach", "Einfach", "Optimiert", "Gewichtet"]);
        // Bereiche wie das Vorbild: Lookahead 0…5 ms, Attack und Release 0…10 s, Deckel −30…0 dB
        use limiter_param::*;
        let b = |id| bereich(id).unwrap();
        assert_eq!((b(LOOKAHEAD).min, b(LOOKAHEAD).max), (0.0, 5.0));
        assert_eq!((b(ATTACK).min, b(ATTACK).max, b(ATTACK).standard), (0.0, 10_000.0, 250.0));
        assert_eq!((b(RELEASE).min, b(RELEASE).max, b(RELEASE).standard), (0.0, 10_000.0, 200.0));
        assert_eq!((b(DECKEL).min, b(DECKEL).max, b(DECKEL).standard), (-30.0, 0.0, -1.0));
        assert_eq!((b(VERSTAERKUNG).min, b(VERSTAERKUNG).max), (0.0, 30.0));
        // Reglerweg von Attack: 10 s · n⁴ (Mitte 625 ms, Viertel 39 ms wie am Vorbild abgelesen)
        assert!((b(ATTACK).wert(0.5) - 625.0).abs() < 1e-9);
        assert!((b(ATTACK).wert(0.25) - 48.5).abs() < 0.01, "zwischen den Stützstellen gerade: {}", b(ATTACK).wert(0.25));
        assert!((b(ATTACK).normiert(250.0) - 0.3976).abs() < 0.003);
        // Reglerweg von Release: (19 · n)³ ms (Mitte 857 ms), Ende 10 s
        assert!((b(RELEASE).wert(0.5) - 857.375).abs() < 1e-9);
        assert_eq!(b(RELEASE).wert(1.0), 10_000.0);
        assert_eq!(b(ATTACK).text(0.0), "0,0 ms");
        assert_eq!(b(RELEASE).text(10_000.0), "10,00 s");
        assert_eq!(b(STIL).stufen(), 8);
        assert_eq!(b(UEBERABTASTUNG).stufen(), 6);
        assert_eq!(b(DITHER).stufen(), 6);
        assert_eq!(b(DITHER_FORM).standard, 2.0);
        // Lautheitsziele: −9, −14, −23, −24 LUFS und ein eigenes
        assert_eq!(LimiterLautheitsZiel::ALLE.map(|z| z.lufs()), [Some(-9.0), Some(-14.0), Some(-23.0), Some(-24.0), None]);
        assert_eq!(LimiterLautheitsZiel::Ebu.deckel_dbtp(), Some(-1.0));
        assert_eq!(LimiterLautheitsZiel::Atsc.deckel_dbtp(), Some(-2.0));
        let mut l = LimiterLautheit::default();
        assert_eq!((l.ziel, l.ziel_lufs(), l.zeit), (LimiterLautheitsZiel::Streaming, -14.0, LimiterLautheitsZeit::Kurzzeit));
        assert_eq!(l.bereich_lufs(), (-32.0, -5.0));
        l.ziel = LimiterLautheitsZiel::Ebu;
        l.skala = LimiterLautheitsSkala::Plus18;
        assert_eq!(l.bereich_lufs(), (-59.0, -5.0));
        l.ziel = LimiterLautheitsZiel::Eigen;
        l.ziel_eigen_lufs = -90.0;
        assert_eq!(l.ziel_lufs(), -60.0, "eigenes Ziel bleibt im Bereich −60…0");
        assert!(!LimiterLautheitsZiel::NAMEN.iter().chain(&LimiterLautheitsSkala::NAMEN).chain(&LimiterLautheitsZeit::NAMEN).any(|n| n.is_empty()));
    }
}
