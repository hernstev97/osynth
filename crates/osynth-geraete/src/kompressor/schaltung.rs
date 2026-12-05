//! Die sieben Schaltungstypen als Tabelle (`OSY-58` / Schärfung `OSY-72`). **Die eine Stelle,
//! an der ein Typ nachjustiert wird.**
//!
//! Jede Zeile beschreibt, was einen Typ ausmacht: Topologie, Detektor, Knie, Ratio-Gesetz,
//! Reduktionsgrenze, Zeitverhalten, Release & typ-spezifisches Auto-Release, Detektor-Voicing,
//! subtiles Signalweg-Voicing (Option A: `Klar Digital` 100 % neutral & bitgleich, die sechs
//! Analog-Typen mit subtilen Übertrager-/Schaltungs-Konturen ab Einschalten, Stille exakt `0.0`)
//! und H2+H3+H5-Färbung mit Bass-Fluss- & Pegel-Abhängigkeit.
//!
//! ## Kennzeichnung
//! * **(B)** belegt (Handbuch / veröffentlichte Schaltungsdaten),
//! * **(M)** Messung Dritter am Vorbild / Akustik-Zielwerte (`docs/research/0308`),
//! * **(A)** Annahme / musikalische Abstimmung, hier zentral änderbar.
use osynth_modell::{KompTyp, komp_param};

/// Wo der Detektor abgreift.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topologie {
    /// Feed-forward: Der Detektor sieht das Eingangs- bzw. Sidechain-Signal.
    Vorwaerts,
    /// Feedback: Der Detektor sieht den geregelten Pegel. Folge: Der Attack wird mit
    /// steigender Ratio und größerem Pegelsprung schneller, die Kompression setzt weicher ein.
    Rueckwaerts,
}

/// Was der Detektor misst.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Detektor {
    /// Spitzenwert oder RMS nach dem Schalter „Messart“ (nur der Digital-Typ)
    Waehlbar { rms_ms: f64 },
    /// Spitzenwert (`WahreSpitze`)
    Spitze,
    /// RMS als Leistungsmittel mit dieser Zeitkonstante in ms. Mit [`Zeiten::Automatik`] ist
    /// dieses Mittel zugleich die ganze Ballistik (dbx-160-Geist).
    Rms { rms_ms: f64 },
}

/// Knie der Kennlinie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Knie {
    /// Der Regler „Knie“ (0 … 1) bestimmt die Breite: `weg(knie) · KNIE_MAX_DB`.
    Regler(Weg),
    /// Ratio-gekoppeltes Knie (`VCA Bus`, SSL-G-Geist): weich bei 2:1 (~14 dB bei Knie 0,5) →
    /// hart bei 10:1 (~2 dB bei Knie 0,5); der Knie-Regler skaliert weiter von 0 (hart) bis 1.
    RatioGekoppelt,
    /// Festes Knie dieser Breite in dB, der Regler wirkt nicht.
    Fest(f64),
}

/// Wie ein Nennwert (auf 0 … 1 normiert) auf die Wirkung abgebildet wird.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weg {
    /// Wirkung proportional zum Nennwert
    Linear,
    /// „Umgekehrte Glockenkurve“ (M): Der Regler wirkt an den Enden stärker als in der Mitte.
    Glocke,
    /// „Sanft logarithmisch“ (M), nur für die Ratio: `R' = 1 + 20 · ln(1 + (R − 1) / 20)`.
    Log,
}

impl Weg {
    pub fn normiert(self, n: f64) -> f64 {
        let n = n.clamp(0.0, 1.0);
        match self {
            Weg::Linear | Weg::Log => n,
            Weg::Glocke => n + 0.5 * (std::f64::consts::TAU * n).sin() / std::f64::consts::TAU,
        }
    }
}

/// Obergrenze der Pegelminderung.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grenze {
    /// größte Pegelminderung in dB bei Ratio 30:1 (M)
    pub db: f64,
    /// Abhängigkeit von der Ratio: `db · ((1 − 1/R) / (1 − 1/30))^exponent`.
    pub exponent: f64,
    /// Anteil der Grenze, über den die Kennlinie exponentiell einläuft (0 = hart, 1 = sehr weich).
    pub weich: f64,
}

/// Zeitverhalten.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Zeiten {
    /// Lineare Skalierung der Reglerwerte (`attack_ms * attack`, `release_ms * release`).
    Regler { attack: f64, release: f64 },
    /// Nichtlineare FET-Attack-Skalierung (1176-Mikrosekunden-Fenster): `0…20 ms` am Regler
    /// löst fein ~`0,05…4 ms` auf, darüber sanfter Übergang bis 200 ms.
    FetRegler { attack_faktor: f64, release: f64 },
    /// Keine Zeitregler: Die Zeiten folgen allein dem RMS-Detektor ([`Detektor::Rms`]).
    Automatik,
}

/// Form des Release (für [`ZweiStufen`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ReleaseForm {
    /// Anteil der Pegelminderung, den die langsame Stufe hält (0 = einstufig)
    pub anteil: f64,
    /// Release der schnellen Stufe = Reglerwert · dieser Faktor
    pub schnell: f64,
    /// Release der langsamen Stufe = Reglerwert · dieser Faktor
    pub langsam: f64,
    /// Übergangszeit (Aufladen der langsamen Stufe) = Reglerwert · dieser Faktor, begrenzt auf `uebergang_ms`
    pub uebergang: f64,
    /// Grenzen der Übergangszeit in ms (kleinste, größte)
    pub uebergang_ms: (f64, f64),
}

impl ReleaseForm {
    pub const EINFACH: ReleaseForm = ReleaseForm { anteil: 0.0, schnell: 1.0, langsam: 1.0, uebergang: 1.0, uebergang_ms: (50.0, 1000.0) };
}

/// Standard-Auto-Release (`Digital`-Referenz).
pub const AUTO_RELEASE: ReleaseForm = ReleaseForm { anteil: 1.0, schnell: 0.5, langsam: 4.0, uebergang: 3.0, uebergang_ms: (100.0, 2000.0) };

/// Welcher Ballistik-Halter den Release formt.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ReleaseArt {
    /// Ein- oder zweistufiger Halter ([`ZweiStufen`])
    Standard(ReleaseForm),
    /// Physikalische T4B-Optozelle ([`crate::bausteine::huellkurve::OptoZelle`]) mit 50/50-Abfall
    /// und Ladungsgedächtnis (bleibt auch bei Auto-Release aktiv!).
    OptoZelle,
}

/// Filterkontur im internen Detektorweg (hinter dem benutzerseitigen Sidechain-Filter).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DetektorVoicing {
    /// Frequenzlinear (0 dB, kein Filter)
    Durchlass,
    /// Tiefen-Shelf zweiter Ordnung (Butterworth)
    TiefenShelf { hz: f64, db: f64 },
    /// Höhen-Shelf zweiter Ordnung (z. B. R37-Präsenz-Emphasis bei Opto)
    HoehenShelf { hz: f64, db: f64 },
    /// Glocke zweiter Ordnung (z. B. Mitten-Fokus bei FET)
    Glocke { hz: f64, db: f64, q: f64 },
    /// Sanfter Hochpass erster Ordnung (z. B. Sub-HPF bei VCA Bus gegen Kick-Pumpen)
    Hochpass { hz: f64 },
}

/// Subtiles Signalweg-Voicing eines Schaltungstyps (Option A: `Klar Digital` ist Durchlass,
/// die 6 Analog-Typen bringen ihre Übertrager-/Schaltungs-Kontur ab Einschalten mit;
/// 0 Samples Latenz, Stille exakt `0.0`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SignalVoicing {
    /// Optionaler 1-Pol-Hochpass (Sub-Kontur, `0.0` = aus)
    pub hp_hz: f64,
    /// Optionaler 1-Pol-Tiefpass (seidiger Höhen-Roll-Off, `0.0` = aus)
    pub lp_hz: f64,
    /// Optionale Glocke oder Shelf (`db == 0.0` = aus)
    pub ton_art: SignalTonArt,
    pub ton_hz: f64,
    pub ton_db: f64,
    pub ton_q: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalTonArt {
    Aus,
    Glocke,
    HoehenShelf,
}

impl SignalVoicing {
    pub const DURCHLASS: SignalVoicing = SignalVoicing {
        hp_hz: 0.0,
        lp_hz: 0.0,
        ton_art: SignalTonArt::Aus,
        ton_hz: 1000.0,
        ton_db: 0.0,
        ton_q: 0.707,
    };

    pub fn aktiv(&self) -> bool {
        self.hp_hz > 0.0 || self.lp_hz > 0.0 || (self.ton_art != SignalTonArt::Aus && self.ton_db.abs() > 0.001)
    }
}

/// Färbung (H2 + H3 + H5) mit Bass-Fluss- & Eingangspegel-Abhängigkeit (`OSY-72` P0).
///
/// * `h2 = min(h2_max, h2_grund + h2_fest · min(1, GR) + h2_je_db · GR)`
/// * `h3 = min(h3_max, h3_grund + h3_fest · min(1, GR) + h3_je_db · GR + einsatz_je_db · (GR − GR_träge)₊)`
/// * `h5 = h3 · h5`
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Klirr {
    /// Grund-Wärme H2 ab Einschalten (Option A: `0.0` für Digital)
    pub h2_grund: f64,
    /// Fester H2-Anteil, sobald komprimiert wird
    pub h2_fest: f64,
    /// H2-Anteil je dB Pegelminderung
    pub h2_je_db: f64,
    /// Obergrenze für H2
    pub h2_max: f64,
    /// Grund-Wärme H3 ab Einschalten (Option A: `0.0` für Digital)
    pub h3_grund: f64,
    /// Fester H3-Anteil, sobald komprimiert wird
    pub fest: f64,
    /// H3-Anteil je dB Pegelminderung
    pub je_db: f64,
    /// Zusätzlicher H3-Anteil beim Einsetzen der Reduktion
    pub einsatz_je_db: f64,
    /// 5. Harmonische im Verhältnis zur 3. (0 = keine H5)
    pub h5: f64,
    /// Obergrenze für H3
    pub max: f64,
    /// Eingangspegel-Einfluss `0..=1` (0 = rein hüllkurvennormiert, 1 = stark pegelabhängig)
    pub pegel_einfluss: f64,
    /// Übertrager-Bass-Fluss-Vorbetonung: Eckfrequenz in Hz (`0` = aus)
    pub fluss_hz: f64,
    /// Übertrager-Bass-Fluss-Vorbetonung: Anhebung in dB (`0` = aus)
    pub fluss_db: f64,
    /// Seidiger Oberton-Roll-Off hinter der Nichtlinearität in Hz (`0` = aus)
    pub hoehen_daempfung_hz: f64,
}

impl Klirr {
    pub const KEINER: Klirr = Klirr {
        h2_grund: 0.0,
        h2_fest: 0.0,
        h2_je_db: 0.0,
        h2_max: 0.0,
        h3_grund: 0.0,
        fest: 0.0,
        je_db: 0.0,
        einsatz_je_db: 0.0,
        h5: 0.0,
        max: 0.0,
        pegel_einfluss: 0.0,
        fluss_hz: 0.0,
        fluss_db: 0.0,
        hoehen_daempfung_hz: 0.0,
    };

    pub fn aktiv(&self) -> bool {
        self.max > 0.0 || self.h2_max > 0.0
    }
}

/// Ein Schaltungstyp.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Schaltung {
    pub typ: KompTyp,
    pub topologie: Topologie,
    pub detektor: Detektor,
    pub knie: Knie,
    pub ratio: Weg,
    pub grenze: Grenze,
    pub zeiten: Zeiten,
    /// Release ohne „Release automatisch“
    pub release: ReleaseArt,
    /// Typ-spezifisches Auto-Release (behebt den Einheits-Auto-Bug aus OSY-58)
    pub auto_release: ReleaseForm,
    /// Haltezeit in ms (gleitendes Maximum)
    pub halten_ms: f64,
    /// Internes Detektor-Voicing
    pub detektor_voicing: DetektorVoicing,
    /// Subtiles Signalweg-Voicing (Option A: `Digital` = Durchlass)
    pub signal_voicing: SignalVoicing,
    /// Harmonische Färbung (H2 + H3 + H5 + Bass-Fluss + Pegel-Einfluss)
    pub klirr: Klirr,
}

/// Die Tabelle, in der Reihenfolge von [`KompTyp::ALLE`].
pub static SCHALTUNGEN: [Schaltung; 7] = [
    // 0. Klar Digital: 100 % klinisch neutral, bei Ratio 1:1 bitgleich, THD < −140 dB.
    Schaltung {
        typ: KompTyp::Digital,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Waehlbar { rms_ms: 20.0 },
        knie: Knie::Regler(Weg::Glocke),
        ratio: Weg::Linear,
        grenze: Grenze { db: 48.0, exponent: 0.15, weich: 0.1 },
        zeiten: Zeiten::Regler { attack: 1.0, release: 1.0 },
        release: ReleaseArt::Standard(ReleaseForm::EINFACH),
        auto_release: AUTO_RELEASE,
        halten_ms: 15.0,
        detektor_voicing: DetektorVoicing::Durchlass,
        signal_voicing: SignalVoicing::DURCHLASS,
        klirr: Klirr::KEINER,
    },
    // 1. VCA Studio (Focusrite-Red-3-Geist): schneller, moderner, druckvoller Feedback-VCA.
    // Attack ~2–4 ms @ 10 ms / 4:1, weiches 12-dB-Knie, straff H3-betont (H3 > H2 + 6 dB),
    // leicht offener (+0,75 dB @ 5,5 kHz).
    Schaltung {
        typ: KompTyp::StudioVca,
        topologie: Topologie::Rueckwaerts,
        detektor: Detektor::Spitze,
        knie: Knie::Fest(12.0),
        ratio: Weg::Glocke,
        grenze: Grenze { db: 36.0, exponent: 1.35, weich: 0.2 },
        zeiten: Zeiten::Regler { attack: 1.10, release: 0.52 },
        release: ReleaseArt::Standard(ReleaseForm::EINFACH),
        auto_release: ReleaseForm { anteil: 0.90, schnell: 0.45, langsam: 3.2, uebergang: 2.2, uebergang_ms: (90.0, 1500.0) },
        halten_ms: 2.2,
        detektor_voicing: DetektorVoicing::TiefenShelf { hz: 150.0, db: 1.5 },
        signal_voicing: SignalVoicing {
            hp_hz: 0.0,
            lp_hz: 0.0,
            ton_art: SignalTonArt::HoehenShelf,
            ton_hz: 5_500.0,
            ton_db: 0.75,
            ton_q: 0.707,
        },
        klirr: Klirr {
            h2_grund: 0.0003,
            h2_fest: 0.0002,
            h2_je_db: 0.00018,
            h2_max: 0.005,
            h3_grund: 0.0014,
            fest: 0.0012,
            je_db: 0.00095,
            einsatz_je_db: 0.0,
            h5: 0.25,
            max: 0.025,
            pegel_einfluss: 0.35,
            fluss_hz: 200.0,
            fluss_db: 2.2,
            hoehen_daempfung_hz: 13_000.0,
        },
    },
    // 2. FET Studio (1176 Blackface D/E): ultra-schneller Transienten-Snap (< 1 ms @ 10 ms / 4:1),
    // kurzes Halten 0,8 ms, deutlich H2 + H3 (~−34/−36 dBc), straffer Sub-Cut 30 Hz + Präsenz @ 3,2 kHz.
    Schaltung {
        typ: KompTyp::StudioFet,
        topologie: Topologie::Rueckwaerts,
        detektor: Detektor::Spitze,
        knie: Knie::Fest(6.0),
        ratio: Weg::Linear,
        grenze: Grenze { db: 26.0, exponent: 0.6, weich: 0.2 },
        zeiten: Zeiten::FetRegler { attack_faktor: 0.18, release: 0.58 },
        release: ReleaseArt::Standard(ReleaseForm::EINFACH),
        auto_release: ReleaseForm { anteil: 0.85, schnell: 0.35, langsam: 2.8, uebergang: 1.8, uebergang_ms: (60.0, 1200.0) },
        halten_ms: 0.9,
        detektor_voicing: DetektorVoicing::Glocke { hz: 2_600.0, db: 1.4, q: 0.80 },
        signal_voicing: SignalVoicing {
            hp_hz: 26.0,
            lp_hz: 0.0,
            ton_art: SignalTonArt::Glocke,
            ton_hz: 3_200.0,
            ton_db: 0.9,
            ton_q: 0.90,
        },
        klirr: Klirr {
            h2_grund: 0.0025,
            h2_fest: 0.0020,
            h2_je_db: 0.0014,
            h2_max: 0.040,
            h3_grund: 0.0030,
            fest: 0.0025,
            je_db: 0.0018,
            einsatz_je_db: 0.0,
            h5: 0.28,
            max: 0.045,
            pegel_einfluss: 0.45,
            fluss_hz: 220.0,
            fluss_db: 2.8,
            hoehen_daempfung_hz: 12_000.0,
        },
    },
    // 3. VCA Klassik (dbx-160-Punch): Feed-Forward RMS 28 ms, straffes 3,5-dB-Knie,
    // markanter Transienten-Durchlass, trockener Punch (+0,8 dB @ 100 Hz), straffe H3 + RMS-Ripple.
    Schaltung {
        typ: KompTyp::KlassikVca,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Rms { rms_ms: 28.0 },
        knie: Knie::Fest(3.5),
        ratio: Weg::Linear,
        grenze: Grenze { db: 44.0, exponent: 0.15, weich: 0.1 },
        zeiten: Zeiten::Automatik,
        release: ReleaseArt::Standard(ReleaseForm::EINFACH),
        auto_release: ReleaseForm::EINFACH,
        halten_ms: 0.0,
        detektor_voicing: DetektorVoicing::TiefenShelf { hz: 120.0, db: 1.0 },
        signal_voicing: SignalVoicing {
            hp_hz: 0.0,
            lp_hz: 0.0,
            ton_art: SignalTonArt::Glocke,
            ton_hz: 100.0,
            ton_db: 1.0,
            ton_q: 0.85,
        },
        klirr: Klirr {
            h2_grund: 0.0005,
            h2_fest: 0.0003,
            h2_je_db: 0.00018,
            h2_max: 0.006,
            h3_grund: 0.0022,
            fest: 0.0020,
            je_db: 0.0011,
            einsatz_je_db: 0.0,
            h5: 0.18,
            max: 0.025,
            pegel_einfluss: 0.35,
            fluss_hz: 180.0,
            fluss_db: 2.2,
            hoehen_daempfung_hz: 12_500.0,
        },
    },
    // 4. VCA Bus (SSL G-Bus): Feed-Forward Peak, ratio-gekoppeltes Knie (weich bei 2:1 → hart bei 10:1),
    // echtes SSL-Auto-Release, Sub-HPF im Detektor (~75 Hz, damit Kicks den Mixbus nicht zerdrücken!),
    // symmetrische H3-Glue-Sättigung (H3 > H2 + 6 dB) mit Bass-Fluss + seidige Air (+0,7 dB @ 10 kHz).
    Schaltung {
        typ: KompTyp::BusVca,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Spitze,
        knie: Knie::RatioGekoppelt,
        ratio: Weg::Linear,
        grenze: Grenze { db: 48.0, exponent: 0.0, weich: 0.1 },
        zeiten: Zeiten::Regler { attack: 0.92, release: 0.80 },
        release: ReleaseArt::Standard(ReleaseForm::EINFACH),
        auto_release: ReleaseForm { anteil: 0.94, schnell: 0.38, langsam: 9.5, uebergang: 1.15, uebergang_ms: (75.0, 1400.0) },
        halten_ms: 2.5,
        detektor_voicing: DetektorVoicing::Hochpass { hz: 75.0 },
        signal_voicing: SignalVoicing {
            hp_hz: 24.0,
            lp_hz: 0.0,
            ton_art: SignalTonArt::HoehenShelf,
            ton_hz: 10_000.0,
            ton_db: 0.7,
            ton_q: 0.707,
        },
        klirr: Klirr {
            h2_grund: 0.0008,
            h2_fest: 0.0020,
            h2_je_db: 0.00012,
            h2_max: 0.007,
            h3_grund: 0.0038,
            fest: 0.0110,
            je_db: 0.00055,
            einsatz_je_db: 0.0,
            h5: 0.25,
            max: 0.030,
            pegel_einfluss: 0.40,
            fluss_hz: 240.0,
            fluss_db: 4.0,
            hoehen_daempfung_hz: 12_000.0,
        },
    },
    // 5. FET Vintage (1176 Blue Stripe / Rev A): rauer, aggressiver Rock-/Parallel-Smash!
    // Ultra-schnell (< 0,8 ms @ 10 ms / 4:1), aggressives Release, kurzes Halten 0,5 ms,
    // stärkster Klirr aller 7 Typen (H2 + H3 + H5, THD ∈ [−30, −22] dBc), Mitten-Biss +1,6 dB @ 2 kHz,
    // HPF 38 Hz + LP 13 kHz.
    Schaltung {
        typ: KompTyp::VintageFet,
        topologie: Topologie::Rueckwaerts,
        detektor: Detektor::Spitze,
        knie: Knie::Regler(Weg::Linear),
        ratio: Weg::Linear,
        grenze: Grenze { db: 19.0, exponent: 0.0, weich: 0.55 },
        zeiten: Zeiten::FetRegler { attack_faktor: 0.10, release: 0.30 },
        release: ReleaseArt::Standard(ReleaseForm::EINFACH),
        auto_release: ReleaseForm { anteil: 0.80, schnell: 0.30, langsam: 3.6, uebergang: 1.5, uebergang_ms: (60.0, 1200.0) },
        halten_ms: 0.5,
        detektor_voicing: DetektorVoicing::Glocke { hz: 1_650.0, db: 2.6, q: 0.78 },
        signal_voicing: SignalVoicing {
            hp_hz: 42.0,
            lp_hz: 11_500.0,
            ton_art: SignalTonArt::Glocke,
            ton_hz: 2_000.0,
            ton_db: 1.75,
            ton_q: 0.82,
        },
        klirr: Klirr {
            h2_grund: 0.0120,
            h2_fest: 0.0230,
            h2_je_db: 0.0032,
            h2_max: 0.085,
            h3_grund: 0.0100,
            fest: 0.0190,
            je_db: 0.0032,
            einsatz_je_db: 0.0,
            h5: 0.32,
            max: 0.075,
            pegel_einfluss: 0.55,
            fluss_hz: 280.0,
            fluss_db: 4.5,
            hoehen_daempfung_hz: 9_500.0,
        },
    },
    // 6. Opto Röhre (LA-2A-Geist): Feedback + 12 ms RMS-Detektor + physikalische T4B-OptoZelle
    // (weicher S-Attack > 14 ms @ 10 ms / 4:1, 50/50-Abfall + Gedächtnis-Release, bleibt auch bei
    // Auto-Release aktiv!), stark H2-dominant (H2 ≥ H3 + 8 dB, H2 ∈ [−36, −26] dBc),
    // R37-Präsenz-Emphasis im Detektor, warme Tiefmitten (+1,3 dB @ 220 Hz) + seidiger LP 14 kHz.
    Schaltung {
        typ: KompTyp::Opto,
        topologie: Topologie::Rueckwaerts,
        detektor: Detektor::Rms { rms_ms: 12.0 },
        knie: Knie::Regler(Weg::Linear),
        ratio: Weg::Log,
        grenze: Grenze { db: 41.0, exponent: 0.0, weich: 0.3 },
        zeiten: Zeiten::Regler { attack: 4.8, release: 1.0 },
        release: ReleaseArt::OptoZelle,
        auto_release: ReleaseForm::EINFACH,
        halten_ms: 0.0,
        detektor_voicing: DetektorVoicing::HoehenShelf { hz: 2_400.0, db: 4.0 },
        signal_voicing: SignalVoicing {
            hp_hz: 0.0,
            lp_hz: 14_000.0,
            ton_art: SignalTonArt::Glocke,
            ton_hz: 220.0,
            ton_db: 1.3,
            ton_q: 0.70,
        },
        klirr: Klirr {
            h2_grund: 0.0075,
            h2_fest: 0.0110,
            h2_je_db: 0.0020,
            h2_max: 0.065,
            h3_grund: 0.0014,
            fest: 0.0024,
            je_db: 0.00045,
            einsatz_je_db: 0.0012,
            h5: 0.20,
            max: 0.015,
            pegel_einfluss: 0.50,
            fluss_hz: 260.0,
            fluss_db: 4.6,
            hoehen_daempfung_hz: 9_000.0,
        },
    },
];

/// Größte Kniebreite in dB (Regler „Knie“ auf 1).
pub const KNIE_MAX_DB: f64 = 30.0;

/// Größte wirksame Steigung `1 − 1/R` (hält die Schleifenverstärkung der Feedback-Typen endlich).
pub const STEIGUNG_MAX: f64 = 0.98;

impl Schaltung {
    pub fn von(typ: KompTyp) -> &'static Schaltung {
        &SCHALTUNGEN[typ as usize]
    }

    /// Wirksame Kniebreite in dB zum Regler `knee` (0 … 1) und zur `ratio`.
    pub fn knie_db(&self, knee: f64, ratio: f64) -> f64 {
        match self.knie {
            Knie::Regler(weg) => weg.normiert(knee) * KNIE_MAX_DB,
            Knie::RatioGekoppelt => {
                // SSL-G-Bus: weiches Knie bei 2:1 (Faktor 1,0 → ~14 dB bei knee 0,5),
                // mittel bei 4:1 (~10 dB), hart bei 10:1+ (Faktor 0,14 → ~2 dB bei knee 0,5).
                let r_t = ((ratio.clamp(1.0, 30.0) - 2.0) / 8.0).clamp(0.0, 1.0);
                let ratio_fak = 1.0 - 0.86 * r_t;
                knee.clamp(0.0, 1.0) * 28.0 * ratio_fak
            }
            Knie::Fest(db) => db,
        }
    }

    /// Wirksame Ratio zum Nennwert `ratio` (≥ 1).
    pub fn ratio_wirksam(&self, ratio: f64) -> f64 {
        let r = ratio.max(1.0);
        match self.ratio {
            Weg::Linear => r,
            Weg::Glocke => match komp_param::bereich(komp_param::RATIO) {
                Some(b) => b.wert(Weg::Glocke.normiert(b.normiert(r))),
                None => r,
            },
            Weg::Log => 1.0 + 20.0 * (1.0 + (r - 1.0) / 20.0).ln(),
        }
    }

    /// Steigung der Pegelminderung oberhalb des Knies, `1 − 1/R'` (0 = keine Kompression).
    pub fn steigung(&self, ratio: f64) -> f64 {
        (1.0 - 1.0 / self.ratio_wirksam(ratio)).clamp(0.0, STEIGUNG_MAX)
    }

    /// Reduktionsgrenze in dB zum Nennwert `ratio`.
    pub fn grenze_db(&self, ratio: f64) -> f64 {
        let r = ratio.max(1.0);
        if self.grenze.exponent <= 0.0 {
            return self.grenze.db;
        }
        self.grenze.db * (((1.0 - 1.0 / r) / (1.0 - 1.0 / 30.0)).clamp(0.0, 1.0)).powf(self.grenze.exponent)
    }

    /// Zeitkonstanten (Sekunden, 63 %) zu den Reglern in ms: Attack, Release.
    pub fn zeiten_s(&self, attack_ms: f64, release_ms: f64) -> (f64, f64) {
        match self.zeiten {
            Zeiten::Regler { attack, release } => (attack_ms.max(0.0) * attack / 1000.0, release_ms.max(1.0) * release / 1000.0),
            Zeiten::FetRegler { attack_faktor, release } => {
                // Nichtlineare FET-Attack-Abbildung: 0…20 ms löst fein das Mikrosekunden- bis
                // 4-ms-Fenster auf; Richtung 200 ms wächst die Zeit sanft mit.
                let a = attack_ms.max(0.0);
                let norm = (a / 200.0).clamp(0.0, 1.0);
                let a_eff_ms = a * (attack_faktor + (1.0 - attack_faktor) * norm * norm.sqrt());
                (a_eff_ms / 1000.0, release_ms.max(1.0) * release / 1000.0)
            }
            Zeiten::Automatik => (0.0, 0.0),
        }
    }

    /// Zeitkonstante des RMS-Detektors in Sekunden, wenn der Typ mit diesen Einstellungen RMS
    /// misst.
    pub fn rms_s(&self, rms_gewaehlt: bool) -> Option<f64> {
        match self.detektor {
            Detektor::Waehlbar { rms_ms } if rms_gewaehlt => Some(rms_ms / 1000.0),
            Detektor::Rms { rms_ms } => Some(rms_ms / 1000.0),
            _ => None,
        }
    }
}

/// Wirkt dieser Regler bei diesem Schaltungstyp?
pub fn regler_verfuegbar(typ: KompTyp, param_id: u32) -> bool {
    let s = Schaltung::von(typ);
    match param_id {
        komp_param::KNEE => matches!(s.knie, Knie::Regler(_) | Knie::RatioGekoppelt),
        komp_param::ATTACK | komp_param::RELEASE | komp_param::AUTO_RELEASE => matches!(s.zeiten, Zeiten::Regler { .. } | Zeiten::FetRegler { .. }),
        komp_param::MESSART => matches!(s.detektor, Detektor::Waehlbar { .. }),
        id => id < komp_param::ANZAHL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tabelle_folgt_der_reihenfolge_der_typen() {
        for t in KompTyp::ALLE {
            assert_eq!(Schaltung::von(t).typ, t);
        }
    }

    #[test]
    fn regler_je_typ() {
        use KompTyp::*;
        for t in KompTyp::ALLE {
            assert_eq!(regler_verfuegbar(t, komp_param::KNEE), matches!(t, Digital | BusVca | VintageFet | Opto), "{t:?} Knie");
            assert_eq!(regler_verfuegbar(t, komp_param::ATTACK), t != KlassikVca, "{t:?} Attack");
            assert_eq!(regler_verfuegbar(t, komp_param::RELEASE), t != KlassikVca);
            assert_eq!(regler_verfuegbar(t, komp_param::AUTO_RELEASE), t != KlassikVca);
            assert_eq!(regler_verfuegbar(t, komp_param::MESSART), t == Digital);
            for id in [komp_param::SCHWELLE, komp_param::RATIO, komp_param::MAKEUP, komp_param::MIX, komp_param::LIMITER, komp_param::SC_FILTER] {
                assert!(regler_verfuegbar(t, id));
            }
            assert!(!regler_verfuegbar(t, komp_param::ANZAHL));
        }
    }

    #[test]
    fn grenzen_wie_gemessen() {
        let soll = [48.0, 36.0, 26.0, 44.0, 48.0, 19.0, 41.0];
        for (t, g) in KompTyp::ALLE.into_iter().zip(soll) {
            assert!((Schaltung::von(t).grenze_db(30.0) - g).abs() < 1e-9, "{t:?}");
        }
        let g = Schaltung::von(KompTyp::StudioVca).grenze_db(1.3);
        assert!((g - 5.0).abs() < 0.3, "Studio-VCA bei 1,3:1: {g} dB");
        assert_eq!(Schaltung::von(KompTyp::VintageFet).grenze_db(1.5), 19.0);
        assert_eq!(Schaltung::von(KompTyp::Digital).grenze_db(1.0), 0.0);
    }

    #[test]
    fn wege_sind_monoton_und_treffen_die_enden() {
        for weg in [Weg::Linear, Weg::Glocke] {
            assert_eq!(weg.normiert(0.0), 0.0);
            assert!((weg.normiert(1.0) - 1.0).abs() < 1e-12);
            let mut vor = 0.0;
            for i in 1..=100 {
                let y = weg.normiert(i as f64 / 100.0);
                assert!(y > vor);
                vor = y;
            }
        }
        for t in KompTyp::ALLE {
            let s = Schaltung::von(t);
            assert!((s.ratio_wirksam(1.0) - 1.0).abs() < 1e-9, "{t:?}: 1:1 bleibt 1:1");
            assert_eq!(s.steigung(1.0), 0.0);
            let mut vor = 1.0;
            for r in [1.4, 2.0, 3.0, 5.0, 8.0, 12.0, 20.0, 30.0] {
                let w = s.ratio_wirksam(r);
                assert!(w > vor && w <= 30.0 + 1e-9, "{t:?}: {r} → {w}");
                vor = w;
            }
            assert!(s.steigung(30.0) <= STEIGUNG_MAX);
        }
        assert_eq!(Schaltung::von(KompTyp::Digital).ratio_wirksam(4.0), 4.0);
        let o = Schaltung::von(KompTyp::Opto);
        assert!((o.ratio_wirksam(2.0) - 2.0).abs() < 0.05 && o.ratio_wirksam(30.0) < 20.0);
    }

    #[test]
    fn knie_fest_regler_und_bus_ratio_gekoppelt() {
        assert_eq!(Schaltung::von(KompTyp::StudioVca).knie_db(0.0, 4.0), 12.0);
        assert_eq!(Schaltung::von(KompTyp::StudioVca).knie_db(1.0, 4.0), 12.0);
        assert_eq!(Schaltung::von(KompTyp::KlassikVca).knie_db(0.5, 4.0), 3.5);
        // BusVca: weich bei 2:1, hart bei 10:1
        let bus = Schaltung::von(KompTyp::BusVca);
        assert!((bus.knie_db(0.5, 2.0) - 14.0).abs() < 0.5);
        assert!(bus.knie_db(0.5, 10.0) < 2.5);
        assert_eq!(bus.knie_db(0.0, 2.0), 0.0);
        let d = Schaltung::von(KompTyp::Digital);
        assert_eq!(d.knie_db(0.0, 4.0), 0.0);
        assert!((d.knie_db(1.0, 4.0) - KNIE_MAX_DB).abs() < 1e-9);
        assert!((d.knie_db(0.5, 4.0) - 15.0).abs() < 1e-9);
        assert!(d.knie_db(0.1, 4.0) > 3.0);
    }
}
