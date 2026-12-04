//! OSYNTH Analyse (`OSY-111`): Modulares Metering- & Visualisierungs-Plugin in der OSYNTH-A-Linie.
//!
//! Vereint fünf spezialisierte Analyse-Module in einem frei konfigurierbaren Raster (`1×1`, `2×1`,
//! `1×2`, `1+2`, `2×2`) mit Ein-Klick-Vollbild pro Modul, drei Inline-Rack-Breiten (`Schmal`,
//! `Breit`, `Extra-Breit`) und temporären Abhör-Tastern (`Stereo`, `Mono`, `Mid`, `Side`):
//!
//! * **Spektrum & Mid/Side** (SPAN-/Dan-Worrall-Stil): deckungsgleiche Mid- und Side-Kurven mit
//!   Warn-Hervorhebung bei `Side > Mid`, Neigung `0 / 3 / 4,5 dB/Okt`, FFT `2048..16384`,
//!   Oktav-Glättung `Keine / 1/12 / 1/6 / 1/3`, Abfall, Hold & Peak-Hold, Cursor-Leiste mit
//!   Frequenz, Note + Cent, Pegel und Mid/Side-Delta.
//! * **Goniometer / Vectorscope**: umschaltbar zwischen **Raute (Lissajous)** und **Halbkreis
//!   (Polar)** (je Slot unabhängig konfigurierbar für Raute+Polar nebeneinander!), Korrelation
//!   `+1 / 0 / −1`, L/C/R-Balance, Nachleucht-Dauer (`Kurz / Mittel / Lang`) und Autoscale.
//! * **Loudness Meter** (EBU R128 / ITU-R BS.1770-4): Momentary (400 ms), Short-Term (3 s),
//!   Integrated (mit Gating), LRA, True Peak (dBTP, 4× Überabtastung), Verlaufskurve & Ziel-Linie.
//! * **Spektrogramm**: laufende Log-Frequenz-Heatmap (`20 Hz – 20 kHz`), Quelle `Stereo / Mid /
//!   Side`, einstellbarer Dynamikbereich (`Boden` / `Decke`).
//! * **Oszilloskop**: Tempo-Sync (`1/16 .. 2 Takte`), Nulldurchgangs-/Pitch-Trigger & Freilauf,
//!   Darstellung `Stereo (L/R)` oder `Mid/Side`, Zoom/Gain & Freeze.
//!
//! Im Standard-Abhörmodus (`Stereo`) arbeitet das Plugin **bitgenau transparent** (`aus == ein`).
use crate::geraete::{ParamBereich, ParamEinheit};
use serde::{Deserialize, Serialize};

/// `Plugin::plugin_id` von OSYNTH Analyse (`OSY-111`).
pub const ANALYSE_KENNUNG: &str = "osynth.analyse";
/// Anzeigename von OSYNTH Analyse.
pub const ANALYSE_NAME: &str = "Analyse";

fn ist_wahr(b: &bool) -> bool {
    *b
}
fn ist_falsch(b: &bool) -> bool {
    !*b
}
fn ist_null(x: &f64) -> bool {
    *x == 0.0
}
fn ist_standard<T: Default + PartialEq>(x: &T) -> bool {
    *x == T::default()
}
fn wahr() -> bool {
    true
}

// ---------------------------------------------------------------------------
// Abhör-Modus, modulares Raster & Inline-Breiten
// ---------------------------------------------------------------------------

/// Abhör-Matrix am Ausgang von OSYNTH Analyse.
/// Im Standard (`Stereo`) bleibt das Audiosignal bitgenau unverändert (`aus == ein`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalyseAbhoeren {
    /// Bitgenaues Pass-Through (Standard)
    #[default]
    Stereo,
    /// Mono-Summe `(L + R) / 2` auf beiden Kanälen (Mono-Kompatibilität prüfen)
    Mono,
    /// Mitten-Anteil `M = (L + R) / 2` solo abhören
    Mid,
    /// Seiten-Anteil `S = (L − R) / 2` solo abhören (`+S` links, `−S` rechts)
    Side,
}

impl AnalyseAbhoeren {
    pub const ALLE: [AnalyseAbhoeren; 4] = [
        AnalyseAbhoeren::Stereo,
        AnalyseAbhoeren::Mono,
        AnalyseAbhoeren::Mid,
        AnalyseAbhoeren::Side,
    ];
    pub const NAMEN: [&'static str; 4] = ["Stereo", "Mono", "Mid", "Side"];
    pub const KURZ: [&'static str; 4] = ["St", "Mono", "Mid", "Side"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    /// Ist ein temporärer Abhör-Modus aktiv (Warn-LED im Header)?
    pub const fn ist_warnung(self) -> bool {
        !matches!(self, AnalyseAbhoeren::Stereo)
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(AnalyseAbhoeren::Stereo)
    }
}

/// Frei zusammenbaubares Raster-Layout von OSYNTH Analyse.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalyseLayout {
    /// Eine einzelne Ansicht auf voller Fläche
    Eins,
    /// Zwei Ansichten nebeneinander
    ZweiNebeneinander,
    /// Zwei Ansichten übereinander
    ZweiUebereinander,
    /// Eine Hauptansicht links + zwei gestapelte Seitenpanels rechts (Standard)
    #[default]
    HauptUndZwei,
    /// Vierer-Raster (2×2)
    Vierer,
}

impl AnalyseLayout {
    pub const ALLE: [AnalyseLayout; 5] = [
        AnalyseLayout::Eins,
        AnalyseLayout::ZweiNebeneinander,
        AnalyseLayout::ZweiUebereinander,
        AnalyseLayout::HauptUndZwei,
        AnalyseLayout::Vierer,
    ];
    pub const NAMEN: [&'static str; 5] = ["1×1", "2×1", "1×2", "1+2", "2×2"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn anzahl_slots(self) -> usize {
        match self {
            AnalyseLayout::Eins => 1,
            AnalyseLayout::ZweiNebeneinander | AnalyseLayout::ZweiUebereinander => 2,
            AnalyseLayout::HauptUndZwei => 3,
            AnalyseLayout::Vierer => 4,
        }
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(AnalyseLayout::HauptUndZwei)
    }
}

/// Einzelnes Analyse-Modul für jeden Slot des Rasters.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalyseModul {
    /// Spektrum & Mid/Side-Frequenzansicht (SPAN-/Dan-Worrall-Stil)
    #[default]
    Spektrum,
    /// Goniometer / Vectorscope (Raute & Halbkreis + Korrelation + Balance)
    Goniometer,
    /// Loudness Meter (EBU R128 / ITU-R BS.1770-4 + True Peak + Verlauf)
    Lautheit,
    /// Spektrogramm (laufende Log-Frequenz-Heatmap)
    Spektrogramm,
    /// Oszilloskop (Tempo-Sync, Trigger & Freilauf)
    Oszilloskop,
}

impl AnalyseModul {
    pub const ALLE: [AnalyseModul; 5] = [
        AnalyseModul::Spektrum,
        AnalyseModul::Goniometer,
        AnalyseModul::Lautheit,
        AnalyseModul::Spektrogramm,
        AnalyseModul::Oszilloskop,
    ];
    pub const NAMEN: [&'static str; 5] = [
        "Spektrum",
        "Goniometer",
        "Loudness",
        "Spektrogramm",
        "Oszilloskop",
    ];
    pub const KURZ: [&'static str; 5] = ["SPEKTRUM", "GONIO", "LOUDNESS", "SONOGRAM", "SCOPE"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(AnalyseModul::Spektrum)
    }
}

/// Drei Breitenstufen für die Inline-Darstellung im Geräte-Rack (`Schmal` / `Breit` / `Extra-Breit`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnalyseRackBreite {
    /// Kompakte Einzelansicht im Rack (360 pt)
    Schmal,
    /// Breite Ansicht für Spektrum oder 2er-Kombi (600 pt, Standard)
    #[default]
    Breit,
    /// Extra-Breite Ansicht für komplettes Kombi-Cockpit direkt im Rack (880 pt)
    ExtraBreit,
}

impl AnalyseRackBreite {
    pub const ALLE: [AnalyseRackBreite; 3] = [
        AnalyseRackBreite::Schmal,
        AnalyseRackBreite::Breit,
        AnalyseRackBreite::ExtraBreit,
    ];
    pub const NAMEN: [&'static str; 3] = ["Schmal", "Breit", "Extra-Breit"];
    pub const KURZ: [&'static str; 3] = ["S", "B", "XL"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub const fn breite_pt(self) -> f32 {
        match self {
            AnalyseRackBreite::Schmal => 360.0,
            AnalyseRackBreite::Breit => 600.0,
            AnalyseRackBreite::ExtraBreit => 880.0,
        }
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(AnalyseRackBreite::Breit)
    }
}

// ---------------------------------------------------------------------------
// Modul-Einstellungen: Spektrum, Goniometer, Loudness, Spektrogramm, Scope
// ---------------------------------------------------------------------------

/// Kanalkombination im Spektrum-Analyzer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpektrumKanal {
    /// Mid & Side deckungsgleich übereinander (Standard, Dan-Worrall-Stil)
    #[default]
    MidSide,
    /// Stereo-Gesamtpegel (Leistungsmittel aus L und R)
    Stereo,
    /// Links und Rechts getrennt übereinander
    LinksRechts,
    /// Mono-Summe `(L + R) / 2`
    Mono,
}

impl SpektrumKanal {
    pub const ALLE: [SpektrumKanal; 4] = [
        SpektrumKanal::MidSide,
        SpektrumKanal::Stereo,
        SpektrumKanal::LinksRechts,
        SpektrumKanal::Mono,
    ];
    pub const NAMEN: [&'static str; 4] = ["Mid/Side", "Stereo (L+R)", "L / R getrennt", "Mono"];
    pub const KURZ: [&'static str; 4] = ["M/S", "St", "L/R", "Mono"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(SpektrumKanal::MidSide)
    }
}

/// Anzeige-Neigung des Spektrums um 1 kHz (`0` / `3` / `4,5 dB/Okt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpektrumNeigung {
    /// Flach (`0 dB/Okt`, weißes Rauschen waagerecht)
    Db0,
    /// Rosa-Rauschen waagerecht (`3 dB/Okt`)
    Db3,
    /// Dan-Worrall-/SPAN-Standard (`4,5 dB/Okt`)
    #[default]
    Db4_5,
}

impl SpektrumNeigung {
    pub const ALLE: [SpektrumNeigung; 3] = [
        SpektrumNeigung::Db0,
        SpektrumNeigung::Db3,
        SpektrumNeigung::Db4_5,
    ];
    pub const NAMEN: [&'static str; 3] = ["0 dB/Okt", "3 dB/Okt", "4,5 dB/Okt"];
    pub const KURZ: [&'static str; 3] = ["0", "3", "4,5"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub const fn db_pro_oktave(self) -> f32 {
        match self {
            SpektrumNeigung::Db0 => 0.0,
            SpektrumNeigung::Db3 => 3.0,
            SpektrumNeigung::Db4_5 => 4.5,
        }
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(SpektrumNeigung::Db4_5)
    }
}

/// FFT-Größe des Spektrum-Analyzers (`2048` / `4096` / `8192` / `16384`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpektrumFft {
    N2048,
    N4096,
    #[default]
    N8192,
    N16384,
}

impl SpektrumFft {
    pub const ALLE: [SpektrumFft; 4] = [
        SpektrumFft::N2048,
        SpektrumFft::N4096,
        SpektrumFft::N8192,
        SpektrumFft::N16384,
    ];
    pub const NAMEN: [&'static str; 4] = ["2048", "4096", "8192", "16384"];
    pub const KURZ: [&'static str; 4] = ["2K", "4K", "8K", "16K"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub const fn groesse(self) -> usize {
        match self {
            SpektrumFft::N2048 => 2048,
            SpektrumFft::N4096 => 4096,
            SpektrumFft::N8192 => 8192,
            SpektrumFft::N16384 => 16384,
        }
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(SpektrumFft::N8192)
    }
}

/// Oktav-Glättung der Spektrum-Kurve (`Keine` / `1/12` / `1/6` / `1/3 Okt`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpektrumGlaettung {
    Keine,
    Okt12,
    #[default]
    Okt6,
    Okt3,
}

impl SpektrumGlaettung {
    pub const ALLE: [SpektrumGlaettung; 4] = [
        SpektrumGlaettung::Keine,
        SpektrumGlaettung::Okt12,
        SpektrumGlaettung::Okt6,
        SpektrumGlaettung::Okt3,
    ];
    pub const NAMEN: [&'static str; 4] = ["Keine", "1/12 Okt", "1/6 Okt", "1/3 Okt"];
    pub const KURZ: [&'static str; 4] = ["Aus", "1/12", "1/6", "1/3"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    /// Bruchteil einer Oktave (`None` = ungeglättet).
    pub const fn oktav_bruchteil(self) -> Option<f32> {
        match self {
            SpektrumGlaettung::Keine => None,
            SpektrumGlaettung::Okt12 => Some(1.0 / 12.0),
            SpektrumGlaettung::Okt6 => Some(1.0 / 6.0),
            SpektrumGlaettung::Okt3 => Some(1.0 / 3.0),
        }
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(SpektrumGlaettung::Okt6)
    }
}

/// Abfallgeschwindigkeit der Spektrum-Kurve.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpektrumAbfall {
    /// Schnell (`36 dB/s`)
    Schnell,
    /// Mittel (`18 dB/s`, Standard)
    #[default]
    Mittel,
    /// Langsam (`8 dB/s`)
    Langsam,
    /// Unendlich (Maximum halten bis Reset)
    Unendlich,
}

impl SpektrumAbfall {
    pub const ALLE: [SpektrumAbfall; 4] = [
        SpektrumAbfall::Schnell,
        SpektrumAbfall::Mittel,
        SpektrumAbfall::Langsam,
        SpektrumAbfall::Unendlich,
    ];
    pub const NAMEN: [&'static str; 4] = ["Schnell (36 dB/s)", "Mittel (18 dB/s)", "Langsam (8 dB/s)", "Unendlich (Hold)"];
    pub const KURZ: [&'static str; 4] = ["36", "18", "8", "∞"];

    pub const fn db_je_s(self) -> f32 {
        match self {
            SpektrumAbfall::Schnell => 36.0,
            SpektrumAbfall::Mittel => 18.0,
            SpektrumAbfall::Langsam => 8.0,
            SpektrumAbfall::Unendlich => 0.0,
        }
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(SpektrumAbfall::Mittel)
    }
}

/// Darstellung des Goniometers / Vectorscopes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoniometerModus {
    /// 45°-gedrehte Lissajous-Raute im Kreis (`M` vertikal, `S` horizontal, `L`/`R` diagonal)
    #[default]
    Raute,
    /// Polar-Halbkreis (`L` −45°, `C` 0° oben, `R` +45°, Gegenphase > ±45° bis ±90°)
    Halbkreis,
}

impl GoniometerModus {
    pub const ALLE: [GoniometerModus; 2] = [GoniometerModus::Raute, GoniometerModus::Halbkreis];
    pub const NAMEN: [&'static str; 2] = ["Raute", "Halbkreis (Polar)"];
    pub const KURZ: [&'static str; 2] = ["Raute", "Polar"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(GoniometerModus::Raute)
    }
}

/// Nachleucht-Dauer (Phosphor-Trail) im Goniometer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoniometerTrail {
    Kurz,
    #[default]
    Mittel,
    Lang,
}

impl GoniometerTrail {
    pub const ALLE: [GoniometerTrail; 3] = [
        GoniometerTrail::Kurz,
        GoniometerTrail::Mittel,
        GoniometerTrail::Lang,
    ];
    pub const NAMEN: [&'static str; 3] = ["Kurz", "Mittel", "Lang"];
    pub const KURZ: [&'static str; 3] = ["K", "M", "L"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub const fn dauer_s(self) -> f32 {
        match self {
            GoniometerTrail::Kurz => 0.14,
            GoniometerTrail::Mittel => 0.32,
            GoniometerTrail::Lang => 0.70,
        }
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(GoniometerTrail::Mittel)
    }
}

/// Ziel-Linie im EBU-R128-Loudness-Meter.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LautheitZiel {
    Ebu23,
    Apple16,
    #[default]
    Streaming14,
    Club9,
    Edm6,
}

impl LautheitZiel {
    pub const ALLE: [LautheitZiel; 5] = [
        LautheitZiel::Ebu23,
        LautheitZiel::Apple16,
        LautheitZiel::Streaming14,
        LautheitZiel::Club9,
        LautheitZiel::Edm6,
    ];
    pub const NAMEN: [&'static str; 5] = ["−23 LUFS (EBU)", "−16 LUFS", "−14 LUFS", "−9 LUFS", "−6 LUFS"];
    pub const KURZ: [&'static str; 5] = ["−23", "−16", "−14", "−9", "−6"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub const fn lufs(self) -> f32 {
        match self {
            LautheitZiel::Ebu23 => -23.0,
            LautheitZiel::Apple16 => -16.0,
            LautheitZiel::Streaming14 => -14.0,
            LautheitZiel::Club9 => -9.0,
            LautheitZiel::Edm6 => -6.0,
        }
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(LautheitZiel::Streaming14)
    }
}

/// Signalquelle für das Spektrogramm.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpektrogrammQuelle {
    #[default]
    Stereo,
    Mid,
    Side,
}

impl SpektrogrammQuelle {
    pub const ALLE: [SpektrogrammQuelle; 3] = [
        SpektrogrammQuelle::Stereo,
        SpektrogrammQuelle::Mid,
        SpektrogrammQuelle::Side,
    ];
    pub const NAMEN: [&'static str; 3] = ["Stereo", "Mid", "Side"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(SpektrogrammQuelle::Stereo)
    }
}

/// Trigger-Modus des Oszilloskops.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OszilloskopModus {
    /// Tempo-synchrones Takt-/Schlagfenster (ideal für EDM Kick/Sub-Phasenabgleich)
    #[default]
    TempoSync,
    /// Steigender Nulldurchgangs-/Pitch-Trigger
    Trigger,
    /// Freilaufende Wellenform
    Freilauf,
}

impl OszilloskopModus {
    pub const ALLE: [OszilloskopModus; 3] = [
        OszilloskopModus::TempoSync,
        OszilloskopModus::Trigger,
        OszilloskopModus::Freilauf,
    ];
    pub const NAMEN: [&'static str; 3] = ["Tempo-Sync", "Trigger", "Freilauf"];
    pub const KURZ: [&'static str; 3] = ["Sync", "Trig", "Frei"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(OszilloskopModus::TempoSync)
    }
}

/// Musikalische Fensterlänge im Tempo-Sync-Oszilloskop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OszilloskopTeilung {
    Sechzehntel,
    Achtel,
    #[default]
    Viertel,
    Halbe,
    Takt1,
    Takt2,
}

impl OszilloskopTeilung {
    pub const ALLE: [OszilloskopTeilung; 6] = [
        OszilloskopTeilung::Sechzehntel,
        OszilloskopTeilung::Achtel,
        OszilloskopTeilung::Viertel,
        OszilloskopTeilung::Halbe,
        OszilloskopTeilung::Takt1,
        OszilloskopTeilung::Takt2,
    ];
    pub const NAMEN: [&'static str; 6] = ["1/16", "1/8", "1/4", "1/2", "1 Takt", "2 Takte"];
    pub const KURZ: [&'static str; 6] = ["1/16", "1/8", "1/4", "1/2", "1T", "2T"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    /// Länge des Fensters in Viertelschlägen (Beats).
    pub const fn schlaege(self) -> f64 {
        match self {
            OszilloskopTeilung::Sechzehntel => 0.25,
            OszilloskopTeilung::Achtel => 0.5,
            OszilloskopTeilung::Viertel => 1.0,
            OszilloskopTeilung::Halbe => 2.0,
            OszilloskopTeilung::Takt1 => 4.0,
            OszilloskopTeilung::Takt2 => 8.0,
        }
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(OszilloskopTeilung::Viertel)
    }
}

/// Kanal-Darstellung im Oszilloskop.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OszilloskopKanal {
    #[default]
    Stereo,
    MidSide,
}

impl OszilloskopKanal {
    pub const ALLE: [OszilloskopKanal; 2] = [OszilloskopKanal::Stereo, OszilloskopKanal::MidSide];
    pub const NAMEN: [&'static str; 2] = ["Stereo (L/R)", "Mid/Side"];
    pub const KURZ: [&'static str; 2] = ["L/R", "M/S"];

    pub const fn name(self) -> &'static str {
        Self::NAMEN[self as usize]
    }

    pub const fn kurz(self) -> &'static str {
        Self::KURZ[self as usize]
    }

    pub fn aus_index(i: usize) -> Self {
        Self::ALLE.get(i).copied().unwrap_or(OszilloskopKanal::Stereo)
    }
}

// ---------------------------------------------------------------------------
// Haupteinstellung (im Projekt gespeichert)
// ---------------------------------------------------------------------------

fn slots_std() -> [AnalyseModul; 4] {
    [
        AnalyseModul::Spektrum,
        AnalyseModul::Goniometer,
        AnalyseModul::Lautheit,
        AnalyseModul::Oszilloskop,
    ]
}
fn ist_slots_std(s: &[AnalyseModul; 4]) -> bool {
    *s == slots_std()
}

fn slot_gonio_std() -> [GoniometerModus; 4] {
    [
        GoniometerModus::Raute,
        GoniometerModus::Raute,
        GoniometerModus::Halbkreis,
        GoniometerModus::Raute,
    ]
}
fn ist_slot_gonio_std(s: &[GoniometerModus; 4]) -> bool {
    *s == slot_gonio_std()
}

fn spektro_boden_std() -> f64 {
    -84.0
}
fn ist_spektro_boden_std(x: &f64) -> bool {
    *x == -84.0
}

const PRESET_STD: &str = "Master · Studio Cockpit (1+2)";
fn preset_std() -> String {
    PRESET_STD.to_string()
}
fn ist_preset_std(s: &String) -> bool {
    s == PRESET_STD
}

/// Einstellungen von OSYNTH Analyse (`OSY-111`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AnalyseEinstellung {
    /// Abhör-Matrix (`Stereo` = bitgenau transparent; `Mono`/`Mid`/`Side` mit Warn-LED)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub abhoeren: AnalyseAbhoeren,
    /// Modulares Raster-Layout (`1×1`, `2×1`, `1×2`, `1+2`, `2×2`)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub layout: AnalyseLayout,
    /// Zugewiesenes Modul je Slot (bis zu 4 Slots)
    #[serde(default = "slots_std", skip_serializing_if = "ist_slots_std")]
    pub slots: [AnalyseModul; 4],
    /// Goniometer-Ansicht je Slot (`Raute` vs. `Halbkreis`), erlaubt auch Raute + Polar zugleich
    #[serde(default = "slot_gonio_std", skip_serializing_if = "ist_slot_gonio_std")]
    pub slot_goniometer: [GoniometerModus; 4],
    /// Optional auf Vollbild (1×1) vergrößerter Slot (`0..=3`)
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vollbild_slot: Option<u8>,
    /// Inline-Breite in der Geräte-Ansicht im Rack (`Schmal` / `Breit` / `Extra-Breit`)
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub rack_breite: AnalyseRackBreite,

    // --- Spektrum & Mid/Side ---
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub spektrum_kanal: SpektrumKanal,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub spektrum_neigung: SpektrumNeigung,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub spektrum_fft: SpektrumFft,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub spektrum_glaettung: SpektrumGlaettung,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub spektrum_abfall: SpektrumAbfall,
    /// Aktuelle Spektrum-Kurve einfrieren (Hold)
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub spektrum_hold: bool,
    /// Dünne Peak-Hold-Hüllkurve zusätzlich anzeigen
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub spektrum_peak_hold: bool,

    // --- Goniometer / Vectorscope ---
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub goniometer_trail: GoniometerTrail,
    #[serde(default = "wahr", skip_serializing_if = "ist_wahr")]
    pub goniometer_autoscale: bool,

    // --- Loudness Meter (EBU R128 / ITU-R BS.1770-4) ---
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub lautheit_ziel: LautheitZiel,

    // --- Spektrogramm ---
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub spektrogramm_quelle: SpektrogrammQuelle,
    /// Unterer Dynamikrand in dB (`−108…−48 dB`, Standard `−84 dB`)
    #[serde(default = "spektro_boden_std", skip_serializing_if = "ist_spektro_boden_std")]
    pub spektrogramm_boden_db: f64,
    /// Oberer Dynamikrand in dB (`−24…0 dB`, Standard `0 dB`)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub spektrogramm_decke_db: f64,

    // --- Oszilloskop ---
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub oszi_modus: OszilloskopModus,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub oszi_teilung: OszilloskopTeilung,
    #[serde(default, skip_serializing_if = "ist_standard")]
    pub oszi_kanal: OszilloskopKanal,
    /// Vertikaler Zoom / Gain (`−12…+18 dB`, Standard `0 dB`)
    #[serde(default, skip_serializing_if = "ist_null")]
    pub oszi_gain_db: f64,
    /// Wellenform einfrieren
    #[serde(default, skip_serializing_if = "ist_falsch")]
    pub oszi_freeze: bool,

    /// Zuletzt geladenes Werks-Preset (nur Anzeige)
    #[serde(default = "preset_std", skip_serializing_if = "ist_preset_std")]
    pub preset_name: String,
}

impl Default for AnalyseEinstellung {
    fn default() -> Self {
        AnalyseEinstellung {
            abhoeren: AnalyseAbhoeren::Stereo,
            layout: AnalyseLayout::HauptUndZwei,
            slots: slots_std(),
            slot_goniometer: slot_gonio_std(),
            vollbild_slot: None,
            rack_breite: AnalyseRackBreite::Breit,
            spektrum_kanal: SpektrumKanal::MidSide,
            spektrum_neigung: SpektrumNeigung::Db4_5,
            spektrum_fft: SpektrumFft::N8192,
            spektrum_glaettung: SpektrumGlaettung::Okt6,
            spektrum_abfall: SpektrumAbfall::Mittel,
            spektrum_hold: false,
            spektrum_peak_hold: true,
            goniometer_trail: GoniometerTrail::Mittel,
            goniometer_autoscale: true,
            lautheit_ziel: LautheitZiel::Streaming14,
            spektrogramm_quelle: SpektrogrammQuelle::Stereo,
            spektrogramm_boden_db: spektro_boden_std(),
            spektrogramm_decke_db: 0.0,
            oszi_modus: OszilloskopModus::TempoSync,
            oszi_teilung: OszilloskopTeilung::Viertel,
            oszi_kanal: OszilloskopKanal::Stereo,
            oszi_gain_db: 0.0,
            oszi_freeze: false,
            preset_name: preset_std(),
        }
    }
}

// ---------------------------------------------------------------------------
// Parameter-IDs (fester Vertrag für Automation, Engine & Versionsvergleich)
// ---------------------------------------------------------------------------

pub mod analyse_param {
    use super::*;

    pub const ABHOEREN: u32 = 0;
    pub const LAYOUT: u32 = 1;
    pub const RACK_BREITE: u32 = 2;
    pub const SPEKTRUM_KANAL: u32 = 3;
    pub const SPEKTRUM_NEIGUNG: u32 = 4;
    pub const SPEKTRUM_FFT: u32 = 5;
    pub const SPEKTRUM_GLAETTUNG: u32 = 6;
    pub const SPEKTRUM_ABFALL: u32 = 7;
    pub const SPEKTRUM_HOLD: u32 = 8;
    pub const SPEKTRUM_PEAK_HOLD: u32 = 9;
    pub const GONIO_MODUS: u32 = 10;
    pub const GONIO_TRAIL: u32 = 11;
    pub const GONIO_AUTOSCALE: u32 = 12;
    pub const LAUTHEIT_ZIEL: u32 = 13;
    pub const SPEKTROGRAMM_QUELLE: u32 = 14;
    pub const SPEKTROGRAMM_BODEN_DB: u32 = 15;
    pub const SPEKTROGRAMM_DECKE_DB: u32 = 16;
    pub const OSZI_MODUS: u32 = 17;
    pub const OSZI_TEILUNG: u32 = 18;
    pub const OSZI_KANAL: u32 = 19;
    pub const OSZI_GAIN_DB: u32 = 20;
    pub const OSZI_FREEZE: u32 = 21;
    pub const ANZAHL: u32 = 22;

    pub fn bereich(id: u32) -> Option<ParamBereich> {
        use ParamEinheit::*;
        Some(match id {
            ABHOEREN => ParamBereich::auswahl(&AnalyseAbhoeren::NAMEN, 0),
            LAYOUT => ParamBereich::auswahl(&AnalyseLayout::NAMEN, 3),
            RACK_BREITE => ParamBereich::auswahl(&AnalyseRackBreite::NAMEN, 1),
            SPEKTRUM_KANAL => ParamBereich::auswahl(&SpektrumKanal::NAMEN, 0),
            SPEKTRUM_NEIGUNG => ParamBereich::auswahl(&SpektrumNeigung::NAMEN, 2),
            SPEKTRUM_FFT => ParamBereich::auswahl(&SpektrumFft::NAMEN, 2),
            SPEKTRUM_GLAETTUNG => ParamBereich::auswahl(&SpektrumGlaettung::NAMEN, 2),
            SPEKTRUM_ABFALL => ParamBereich::auswahl(&SpektrumAbfall::NAMEN, 1),
            SPEKTRUM_HOLD => ParamBereich::schalter(false),
            SPEKTRUM_PEAK_HOLD => ParamBereich::schalter(true),
            GONIO_MODUS => ParamBereich::auswahl(&GoniometerModus::NAMEN, 0),
            GONIO_TRAIL => ParamBereich::auswahl(&GoniometerTrail::NAMEN, 1),
            GONIO_AUTOSCALE => ParamBereich::schalter(true),
            LAUTHEIT_ZIEL => ParamBereich::auswahl(&LautheitZiel::NAMEN, 2),
            SPEKTROGRAMM_QUELLE => ParamBereich::auswahl(&SpektrogrammQuelle::NAMEN, 0),
            SPEKTROGRAMM_BODEN_DB => ParamBereich::linear(-108.0, -48.0, -84.0, Db),
            SPEKTROGRAMM_DECKE_DB => ParamBereich::linear(-24.0, 0.0, 0.0, Db),
            OSZI_MODUS => ParamBereich::auswahl(&OszilloskopModus::NAMEN, 0),
            OSZI_TEILUNG => ParamBereich::auswahl(&OszilloskopTeilung::NAMEN, 2),
            OSZI_KANAL => ParamBereich::auswahl(&OszilloskopKanal::NAMEN, 0),
            OSZI_GAIN_DB => ParamBereich::linear(-12.0, 18.0, 0.0, Db),
            OSZI_FREEZE => ParamBereich::schalter(false),
            _ => return None,
        })
    }

    pub fn name(id: u32) -> Option<&'static str> {
        Some(match id {
            ABHOEREN => "Abhören",
            LAYOUT => "Layout",
            RACK_BREITE => "Rack-Breite",
            SPEKTRUM_KANAL => "Spektrum Kanal",
            SPEKTRUM_NEIGUNG => "Spektrum Neigung",
            SPEKTRUM_FFT => "Spektrum FFT",
            SPEKTRUM_GLAETTUNG => "Spektrum Glättung",
            SPEKTRUM_ABFALL => "Spektrum Abfall",
            SPEKTRUM_HOLD => "Spektrum Hold",
            SPEKTRUM_PEAK_HOLD => "Spektrum Peak-Hold",
            GONIO_MODUS => "Goniometer Modus",
            GONIO_TRAIL => "Goniometer Nachleuchten",
            GONIO_AUTOSCALE => "Goniometer Autoscale",
            LAUTHEIT_ZIEL => "Loudness Ziel",
            SPEKTROGRAMM_QUELLE => "Spektrogramm Quelle",
            SPEKTROGRAMM_BODEN_DB => "Spektrogramm Boden",
            SPEKTROGRAMM_DECKE_DB => "Spektrogramm Decke",
            OSZI_MODUS => "Oszilloskop Modus",
            OSZI_TEILUNG => "Oszilloskop Teilung",
            OSZI_KANAL => "Oszilloskop Kanal",
            OSZI_GAIN_DB => "Oszilloskop Zoom",
            OSZI_FREEZE => "Oszilloskop Freeze",
            _ => return None,
        })
    }
}

impl AnalyseEinstellung {
    /// Primärer Goniometer-Slot (erster sichtbarer Goniometer-Slot oder Slot 0).
    pub fn haupt_gonio_slot(&self) -> usize {
        if let Some(v) = self.vollbild_slot
            && (v as usize) < 4
            && self.slots[v as usize] == AnalyseModul::Goniometer
        {
            return v as usize;
        }
        let n = self.layout.anzahl_slots();
        (0..n).find(|&i| self.slots[i] == AnalyseModul::Goniometer).unwrap_or(0)
    }

    pub fn wert(&self, id: u32) -> Option<f64> {
        use analyse_param::*;
        Some(match id {
            ABHOEREN => self.abhoeren as u8 as f64,
            LAYOUT => self.layout as u8 as f64,
            RACK_BREITE => self.rack_breite as u8 as f64,
            SPEKTRUM_KANAL => self.spektrum_kanal as u8 as f64,
            SPEKTRUM_NEIGUNG => self.spektrum_neigung as u8 as f64,
            SPEKTRUM_FFT => self.spektrum_fft as u8 as f64,
            SPEKTRUM_GLAETTUNG => self.spektrum_glaettung as u8 as f64,
            SPEKTRUM_ABFALL => self.spektrum_abfall as u8 as f64,
            SPEKTRUM_HOLD => usize::from(self.spektrum_hold) as f64,
            SPEKTRUM_PEAK_HOLD => usize::from(self.spektrum_peak_hold) as f64,
            GONIO_MODUS => self.slot_goniometer[self.haupt_gonio_slot()] as u8 as f64,
            GONIO_TRAIL => self.goniometer_trail as u8 as f64,
            GONIO_AUTOSCALE => usize::from(self.goniometer_autoscale) as f64,
            LAUTHEIT_ZIEL => self.lautheit_ziel as u8 as f64,
            SPEKTROGRAMM_QUELLE => self.spektrogramm_quelle as u8 as f64,
            SPEKTROGRAMM_BODEN_DB => self.spektrogramm_boden_db,
            SPEKTROGRAMM_DECKE_DB => self.spektrogramm_decke_db,
            OSZI_MODUS => self.oszi_modus as u8 as f64,
            OSZI_TEILUNG => self.oszi_teilung as u8 as f64,
            OSZI_KANAL => self.oszi_kanal as u8 as f64,
            OSZI_GAIN_DB => self.oszi_gain_db,
            OSZI_FREEZE => usize::from(self.oszi_freeze) as f64,
            _ => return None,
        })
    }

    pub fn setzen(&mut self, id: u32, w: f64) {
        use analyse_param::*;
        match id {
            ABHOEREN => self.abhoeren = AnalyseAbhoeren::aus_index(w.round() as usize),
            LAYOUT => {
                self.layout = AnalyseLayout::aus_index(w.round() as usize);
                self.vollbild_slot = None;
            }
            RACK_BREITE => self.rack_breite = AnalyseRackBreite::aus_index(w.round() as usize),
            SPEKTRUM_KANAL => self.spektrum_kanal = SpektrumKanal::aus_index(w.round() as usize),
            SPEKTRUM_NEIGUNG => self.spektrum_neigung = SpektrumNeigung::aus_index(w.round() as usize),
            SPEKTRUM_FFT => self.spektrum_fft = SpektrumFft::aus_index(w.round() as usize),
            SPEKTRUM_GLAETTUNG => self.spektrum_glaettung = SpektrumGlaettung::aus_index(w.round() as usize),
            SPEKTRUM_ABFALL => self.spektrum_abfall = SpektrumAbfall::aus_index(w.round() as usize),
            SPEKTRUM_HOLD => self.spektrum_hold = w >= 0.5,
            SPEKTRUM_PEAK_HOLD => self.spektrum_peak_hold = w >= 0.5,
            GONIO_MODUS => {
                let idx = self.haupt_gonio_slot();
                self.slot_goniometer[idx] = GoniometerModus::aus_index(w.round() as usize);
            }
            GONIO_TRAIL => self.goniometer_trail = GoniometerTrail::aus_index(w.round() as usize),
            GONIO_AUTOSCALE => self.goniometer_autoscale = w >= 0.5,
            LAUTHEIT_ZIEL => self.lautheit_ziel = LautheitZiel::aus_index(w.round() as usize),
            SPEKTROGRAMM_QUELLE => self.spektrogramm_quelle = SpektrogrammQuelle::aus_index(w.round() as usize),
            SPEKTROGRAMM_BODEN_DB => self.spektrogramm_boden_db = w.clamp(-108.0, -48.0),
            SPEKTROGRAMM_DECKE_DB => self.spektrogramm_decke_db = w.clamp(-24.0, 0.0),
            OSZI_MODUS => self.oszi_modus = OszilloskopModus::aus_index(w.round() as usize),
            OSZI_TEILUNG => self.oszi_teilung = OszilloskopTeilung::aus_index(w.round() as usize),
            OSZI_KANAL => self.oszi_kanal = OszilloskopKanal::aus_index(w.round() as usize),
            OSZI_GAIN_DB => self.oszi_gain_db = w.clamp(-12.0, 18.0),
            OSZI_FREEZE => self.oszi_freeze = w >= 0.5,
            _ => {}
        }
    }
}

// ---------------------------------------------------------------------------
// 16 durchdachte Werks-Layouts in 5 Kategorien (Zwei-Spalten-Preset-Browser)
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct AnalyseWerksPresetInfo {
    pub name: &'static str,
    pub gruppe: &'static str,
    pub kurz: &'static str,
}

pub const ANALYSE_WERKS_GRUPPEN: [&str; 5] = [
    "Vollbild",
    "Master & Mix",
    "Mono & Phase",
    "EDM & Low-End",
    "Spektral",
];

pub const ANALYSE_WERKS_PRESETS: [AnalyseWerksPresetInfo; 16] = [
    // Vollbild (5)
    AnalyseWerksPresetInfo { name: "Vollbild · Mid/Side Spektrum (4,5 dB)", gruppe: "Vollbild", kurz: "Mid/Side Spektrum (4,5 dB)" },
    AnalyseWerksPresetInfo { name: "Vollbild · Goniometer Raute", gruppe: "Vollbild", kurz: "Goniometer Raute" },
    AnalyseWerksPresetInfo { name: "Vollbild · Polar Halbkreis", gruppe: "Vollbild", kurz: "Polar Halbkreis" },
    AnalyseWerksPresetInfo { name: "Vollbild · Loudness R128", gruppe: "Vollbild", kurz: "Loudness R128" },
    AnalyseWerksPresetInfo { name: "Vollbild · Spektrogramm Voll", gruppe: "Vollbild", kurz: "Spektrogramm Voll" },
    // Master & Mix (4)
    AnalyseWerksPresetInfo { name: "Master · Studio Cockpit (1+2)", gruppe: "Master & Mix", kurz: "Studio Cockpit (1+2)" },
    AnalyseWerksPresetInfo { name: "Master · Master Check", gruppe: "Master & Mix", kurz: "Master Check (2×2)" },
    AnalyseWerksPresetInfo { name: "Master · Streaming & Club (−9 LUFS)", gruppe: "Master & Mix", kurz: "Streaming & Club (−9 LUFS)" },
    AnalyseWerksPresetInfo { name: "Master · Mastering Präzision (16K)", gruppe: "Master & Mix", kurz: "Mastering Präzision (16K)" },
    // Mono & Phase (3)
    AnalyseWerksPresetInfo { name: "Phase · Dan-Worrall Mono-Prüfung", gruppe: "Mono & Phase", kurz: "Dan-Worrall Mono-Prüfung" },
    AnalyseWerksPresetInfo { name: "Phase · Stereo-Raute + Polar", gruppe: "Mono & Phase", kurz: "Stereo-Raute + Polar" },
    AnalyseWerksPresetInfo { name: "Phase · Side-Energie & Korrelation", gruppe: "Mono & Phase", kurz: "Side-Energie & Korrelation" },
    // EDM & Low-End (2)
    AnalyseWerksPresetInfo { name: "EDM · EDM Kick & Sub", gruppe: "EDM & Low-End", kurz: "EDM Kick & Sub" },
    AnalyseWerksPresetInfo { name: "EDM · Club-Master (−6 LUFS)", gruppe: "EDM & Low-End", kurz: "Club-Master (−6 LUFS)" },
    // Spektral (2)
    AnalyseWerksPresetInfo { name: "Spektral · Spektrum + Spektrogramm", gruppe: "Spektral", kurz: "Spektrum + Spektrogramm" },
    AnalyseWerksPresetInfo { name: "Spektral · Side-Spektrogramm + Scope", gruppe: "Spektral", kurz: "Side-Spektrogramm + Scope" },
];

/// Lädt ein Werks-Layout-Preset nach kanonischem Namen.
/// Bewahrt den aktuellen Abhör-Modus (`Stereo`) sicherheitshalber stets auf `Stereo`.
pub fn analyse_werks_preset(name: &str) -> Option<AnalyseEinstellung> {
    use AnalyseLayout::*;
    use AnalyseModul::*;
    let mut e = AnalyseEinstellung {
        abhoeren: AnalyseAbhoeren::Stereo,
        vollbild_slot: None,
        preset_name: name.to_string(),
        ..Default::default()
    };
    match name {
        // --- Vollbild ---
        "Vollbild · Mid/Side Spektrum (4,5 dB)" => {
            e.layout = Eins;
            e.slots = [Spektrum, Goniometer, Lautheit, Oszilloskop];
            e.spektrum_kanal = SpektrumKanal::MidSide;
            e.spektrum_neigung = SpektrumNeigung::Db4_5;
            e.spektrum_fft = SpektrumFft::N8192;
            e.spektrum_glaettung = SpektrumGlaettung::Okt6;
            e.spektrum_peak_hold = true;
        }
        "Vollbild · Goniometer Raute" => {
            e.layout = Eins;
            e.slots = [Goniometer, Spektrum, Lautheit, Oszilloskop];
            e.slot_goniometer[0] = GoniometerModus::Raute;
            e.goniometer_trail = GoniometerTrail::Mittel;
            e.goniometer_autoscale = true;
        }
        "Vollbild · Polar Halbkreis" => {
            e.layout = Eins;
            e.slots = [Goniometer, Spektrum, Lautheit, Oszilloskop];
            e.slot_goniometer[0] = GoniometerModus::Halbkreis;
            e.goniometer_trail = GoniometerTrail::Lang;
            e.goniometer_autoscale = true;
        }
        "Vollbild · Loudness R128" => {
            e.layout = Eins;
            e.slots = [Lautheit, Spektrum, Goniometer, Oszilloskop];
            e.lautheit_ziel = LautheitZiel::Streaming14;
        }
        "Vollbild · Spektrogramm Voll" => {
            e.layout = Eins;
            e.slots = [Spektrogramm, Spektrum, Goniometer, Lautheit];
            e.spektrogramm_quelle = SpektrogrammQuelle::Stereo;
            e.spektrogramm_boden_db = -84.0;
            e.spektrogramm_decke_db = 0.0;
        }
        // --- Master & Mix ---
        "Master · Studio Cockpit (1+2)" => {
            e.layout = HauptUndZwei;
            e.slots = [Spektrum, Goniometer, Lautheit, Oszilloskop];
            e.slot_goniometer[1] = GoniometerModus::Raute;
            e.spektrum_kanal = SpektrumKanal::MidSide;
            e.spektrum_neigung = SpektrumNeigung::Db4_5;
            e.lautheit_ziel = LautheitZiel::Streaming14;
        }
        "Master · Master Check" => {
            e.layout = Vierer;
            e.slots = [Spektrum, Goniometer, Lautheit, Oszilloskop];
            e.slot_goniometer[1] = GoniometerModus::Raute;
            e.spektrum_kanal = SpektrumKanal::MidSide;
            e.spektrum_neigung = SpektrumNeigung::Db4_5;
            e.lautheit_ziel = LautheitZiel::Streaming14;
            e.oszi_modus = OszilloskopModus::TempoSync;
            e.oszi_teilung = OszilloskopTeilung::Viertel;
        }
        "Master · Streaming & Club (−9 LUFS)" => {
            e.layout = HauptUndZwei;
            e.slots = [Lautheit, Spektrum, Goniometer, Oszilloskop];
            e.slot_goniometer[2] = GoniometerModus::Raute;
            e.lautheit_ziel = LautheitZiel::Club9;
            e.spektrum_kanal = SpektrumKanal::MidSide;
        }
        "Master · Mastering Präzision (16K)" => {
            e.layout = ZweiNebeneinander;
            e.slots = [Spektrum, Lautheit, Goniometer, Spektrogramm];
            e.spektrum_kanal = SpektrumKanal::MidSide;
            e.spektrum_fft = SpektrumFft::N16384;
            e.spektrum_neigung = SpektrumNeigung::Db3;
            e.spektrum_glaettung = SpektrumGlaettung::Okt12;
            e.spektrum_abfall = SpektrumAbfall::Langsam;
            e.lautheit_ziel = LautheitZiel::Ebu23;
        }
        // --- Mono & Phase ---
        "Phase · Dan-Worrall Mono-Prüfung" => {
            e.layout = ZweiNebeneinander;
            e.slots = [Spektrum, Goniometer, Lautheit, Oszilloskop];
            e.slot_goniometer[1] = GoniometerModus::Raute;
            e.spektrum_kanal = SpektrumKanal::MidSide;
            e.spektrum_neigung = SpektrumNeigung::Db4_5;
            e.spektrum_fft = SpektrumFft::N8192;
            e.spektrum_glaettung = SpektrumGlaettung::Okt6;
            e.spektrum_peak_hold = true;
            e.goniometer_trail = GoniometerTrail::Lang;
        }
        "Phase · Stereo-Raute + Polar" => {
            e.layout = ZweiNebeneinander;
            e.slots = [Goniometer, Goniometer, Spektrum, Lautheit];
            e.slot_goniometer[0] = GoniometerModus::Raute;
            e.slot_goniometer[1] = GoniometerModus::Halbkreis;
            e.goniometer_trail = GoniometerTrail::Mittel;
            e.goniometer_autoscale = true;
        }
        "Phase · Side-Energie & Korrelation" => {
            e.layout = HauptUndZwei;
            e.slots = [Spektrum, Spektrogramm, Goniometer, Lautheit];
            e.slot_goniometer[2] = GoniometerModus::Halbkreis;
            e.spektrum_kanal = SpektrumKanal::MidSide;
            e.spektrogramm_quelle = SpektrogrammQuelle::Side;
        }
        // --- EDM & Low-End ---
        "EDM · EDM Kick & Sub" => {
            e.layout = HauptUndZwei;
            e.slots = [Oszilloskop, Spektrum, Goniometer, Lautheit];
            e.slot_goniometer[2] = GoniometerModus::Raute;
            e.oszi_modus = OszilloskopModus::TempoSync;
            e.oszi_teilung = OszilloskopTeilung::Viertel;
            e.oszi_kanal = OszilloskopKanal::Stereo;
            e.spektrum_kanal = SpektrumKanal::MidSide;
            e.spektrum_neigung = SpektrumNeigung::Db4_5;
            e.spektrum_fft = SpektrumFft::N8192;
        }
        "EDM · Club-Master (−6 LUFS)" => {
            e.layout = Vierer;
            e.slots = [Spektrum, Goniometer, Lautheit, Oszilloskop];
            e.slot_goniometer[1] = GoniometerModus::Raute;
            e.spektrum_kanal = SpektrumKanal::MidSide;
            e.spektrum_neigung = SpektrumNeigung::Db4_5;
            e.lautheit_ziel = LautheitZiel::Edm6;
            e.oszi_modus = OszilloskopModus::TempoSync;
            e.oszi_teilung = OszilloskopTeilung::Viertel;
        }
        // --- Spektral ---
        "Spektral · Spektrum + Spektrogramm" => {
            e.layout = ZweiUebereinander;
            e.slots = [Spektrum, Spektrogramm, Goniometer, Lautheit];
            e.spektrum_kanal = SpektrumKanal::MidSide;
            e.spektrum_neigung = SpektrumNeigung::Db4_5;
            e.spektrogramm_quelle = SpektrogrammQuelle::Stereo;
        }
        "Spektral · Side-Spektrogramm + Scope" => {
            e.layout = ZweiNebeneinander;
            e.slots = [Spektrogramm, Oszilloskop, Spektrum, Goniometer];
            e.spektrogramm_quelle = SpektrogrammQuelle::Side;
            e.oszi_modus = OszilloskopModus::Trigger;
            e.oszi_kanal = OszilloskopKanal::MidSide;
        }
        _ => return None,
    }
    Some(e)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alle_16_werks_presets_vollstaendig_und_json_rundlauf() {
        assert_eq!(ANALYSE_WERKS_PRESETS.len(), 16);
        assert_eq!(ANALYSE_WERKS_GRUPPEN.len(), 5);
        for info in ANALYSE_WERKS_PRESETS {
            assert!(ANALYSE_WERKS_GRUPPEN.contains(&info.gruppe), "unbekannte Gruppe {}", info.gruppe);
            let p = analyse_werks_preset(info.name).expect(info.name);
            assert_eq!(p.preset_name, info.name);
            assert_eq!(p.abhoeren, AnalyseAbhoeren::Stereo, "Werks-Presets starten immer bitgenau in Stereo");
            let json = serde_json::to_string(&p).unwrap();
            let geladen: AnalyseEinstellung = serde_json::from_str(&json).unwrap();
            assert_eq!(p, geladen, "Rundlauf für {}", info.name);
        }
        // Stereo-Raute + Polar zeigt tatsächlich Raute & Halbkreis gleichzeitig
        let rp = analyse_werks_preset("Phase · Stereo-Raute + Polar").unwrap();
        assert_eq!(rp.layout, AnalyseLayout::ZweiNebeneinander);
        assert_eq!(rp.slots[0], AnalyseModul::Goniometer);
        assert_eq!(rp.slots[1], AnalyseModul::Goniometer);
        assert_eq!(rp.slot_goniometer[0], GoniometerModus::Raute);
        assert_eq!(rp.slot_goniometer[1], GoniometerModus::Halbkreis);
    }

    #[test]
    fn parameter_rundlauf_und_defaults() {
        let mut e = AnalyseEinstellung::default();
        assert_eq!(e.abhoeren, AnalyseAbhoeren::Stereo);
        assert_eq!(e.spektrum_neigung, SpektrumNeigung::Db4_5);
        for id in 0..analyse_param::ANZAHL {
            let b = analyse_param::bereich(id).expect("Bereich");
            let _ = analyse_param::name(id).expect("Name");
            let w0 = e.wert(id).expect("Wert");
            assert!(w0 >= b.min - 1e-9 && w0 <= b.max + 1e-9, "ID {id}: {w0}");
            let ziel = b.wert(0.75);
            e.setzen(id, ziel);
            let w1 = e.wert(id).unwrap();
            assert!((w1 - b.begrenzen(ziel)).abs() < 1e-6, "ID {id}: {w1} != {}", b.begrenzen(ziel));
        }
        // Leeres JSON lädt mit allen Werkseinstellungen (Rückwärtskompatibilität)
        let leer: AnalyseEinstellung = serde_json::from_str("{}").unwrap();
        assert_eq!(leer, AnalyseEinstellung::default());
    }
}
