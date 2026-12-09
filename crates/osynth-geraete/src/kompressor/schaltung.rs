//! Die acht Stile als Tabelle (`OSY-58`, Schärfung `OSY-72`, Stile nach Messung `OSY-62`).
//! **Die eine Stelle, an der ein Stil nachjustiert wird.**
//!
//! Jede Zeile beschreibt, was einen Stil ausmacht: Topologie, Detektor (Spitze, RMS oder eine
//! Mischung), Knie, Ratio-Gesetz, Reduktionsgrenze, Zeitverhalten, Release & stil-eigenes
//! Auto-Release, Haltezeit und Detektor-Voicing. Signalweg-Voicing und Färbung (H2+H3+H5)
//! bleiben als Bausteine erhalten; die Stile nach OSY-62 nutzen sie nicht (das Vorbild färbt
//! nicht, siehe Messbericht).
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
    /// Wie `Regler(Weg::Linear)`, aber nie schmäler als diese Breite in dB (Stil „Klar“: das
    /// Vorbild hat auch bei Knie 0 ein weiches Knie von ~7,5 dB).
    ReglerMin(f64),
    /// Ratio-gekoppeltes Knie (SSL-G-Geist): weich bei 2:1 (~14 dB bei Knie 0,5) →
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
    /// Stil „Gesang“ (M), nur für die Ratio: `R' = 1 + 8 · (R − 1)`. Zusammen mit dem breiten
    /// festen Knie trifft das die gemessene Kennlinie des Vorbilds bei 4:1 und 10:1 auf 0,34 dB.
    Gesang,
}

impl Weg {
    pub fn normiert(self, n: f64) -> f64 {
        let n = n.clamp(0.0, 1.0);
        match self {
            Weg::Linear | Weg::Log | Weg::Gesang => n,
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
    /// Optozelle ([`crate::bausteine::huellkurve::OptoZelle`]) mit weichem S-Attack. Mit
    /// `gedaechtnis` das zweistufige T4B-Release (tiefe Haftstellen, länger nach langer Last),
    /// ohne nur der schnelle, exponentielle Zweig (Stil „Opto“ nach Messung OSY-62).
    OptoZelle { gedaechtnis: bool },
    /// Konkaves, beschleunigendes Release (`1 − (t / T)²`): hält kurz oben und zieht dann
    /// spürbar hoch (Stil „Pumpen“ nach Messung OSY-62: `tau_r2 ≈ 0,91`, 0 % nach ~1,15 · T).
    Pumpen { faktor: f64, auto_faktor: f64 },
}

/// Filterkontur im internen Detektorweg (hinter dem benutzerseitigen Sidechain-Filter).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DetektorVoicing {
    /// Frequenzlinear (0 dB, kein Filter)
    Durchlass,
    /// Tiefen-Shelf zweiter Ordnung (Butterworth)
    TiefenShelf { hz: f64, db: f64 },
    /// Tiefen-Shelf erster Ordnung: breite Neigung (Mittenfrequenz `hz`, Tiefen um `db`)
    TiefenShelf1 { hz: f64, db: f64 },
    /// Höhen-Shelf zweiter Ordnung (z. B. R37-Präsenz-Emphasis bei Opto)
    HoehenShelf { hz: f64, db: f64 },
    /// Glocke zweiter Ordnung (z. B. Mitten-Fokus bei FET)
    Glocke { hz: f64, db: f64, q: f64 },
    /// Sanfter Hochpass erster Ordnung (z. B. Sub-HPF bei VCA Bus gegen Kick-Pumpen)
    Hochpass { hz: f64 },
}

/// Subtiles Signalweg-Voicing eines Schaltungstyps (`DURCHLASS` ruht ohne Rechenkosten;
/// als Baustein für Stile mit Übertrager-/Schaltungs-Kontur, derzeit von keinem Stil genutzt;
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
    /// Bei Spitzenwert-Messung: Anteil der Spitze an der Detektorleistung, der Rest ist das
    /// RMS-Mittel (`P = a · Spitze² + (1 − a) · RMS²`). 1 = reine Spitze; ein Sinus misst
    /// dann `10 · log10(a + (1 − a) / 2)` dB unter seiner Spitze.
    pub spitze_anteil: f64,
    /// Zeitkonstante des RMS-Mittels in ms, das bei `spitze_anteil < 1` beigemischt wird
    pub mittel_ms: f64,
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
    /// Verzweigte Ballistik: Der Attack glättet nur das Ansteigen der Pegelminderung, das Release
    /// folgt allein dem Halter (sonst entkoppelt: der Attack-Tiefpass wirkt auch im Release).
    pub verzweigt: bool,
    /// Internes Detektor-Voicing
    pub detektor_voicing: DetektorVoicing,
    /// Subtiles Signalweg-Voicing (Option A: `Digital` = Durchlass)
    pub signal_voicing: SignalVoicing,
    /// Harmonische Färbung (H2 + H3 + H5 + Bass-Fluss + Pegel-Einfluss)
    pub klirr: Klirr,
}

/// Grenze aller Stile: 60 dB wie die größte Range des Vorbilds, hart (Messung OSY-62).
const GRENZE_60: Grenze = Grenze { db: 60.0, exponent: 0.0, weich: 0.0 };

/// Release-Form mit Übergang (Aufladen der langsamen Stufe) über das Dreifache des Reglers,
/// 100 ms … 2 s: nach 30 ms Last ist sie kaum geladen, nach 2 s voll.
const fn zweistufig(schnell: f64, langsam: f64) -> ReleaseForm {
    ReleaseForm { anteil: 1.0, schnell, langsam, uebergang: 3.0, uebergang_ms: (100.0, 2000.0) }
}

/// Einstufiges Release mit `faktor` · Regler.
const fn einstufig(faktor: f64) -> ReleaseForm {
    ReleaseForm { anteil: 0.0, schnell: faktor, langsam: faktor, uebergang: 1.0, uebergang_ms: (50.0, 1000.0) }
}

/// Die Tabelle, in der Reihenfolge von [`KompTyp::ALLE`].
///
/// Alle Zahlen **(M)**: Black-Box-Messung des Vorbilds am Messplatz (Audio rein, Audio raus,
/// `tools/messplatz/proc3_vergleich.py`), Bezug Schwelle −24 dB, 4:1, Knie 0, Attack 10 ms,
/// Release 100 ms, Sprung −40 → −6 dBFS. Die Zielwerte stehen je Zeile im Kommentar, die
/// erreichten in `docs/messungen/geraete/kompressor/proc3-vergleich.md`.
///
/// Das Vorbild färbt in keinem Stil (Signalweg bei 1:1 neutral, Obertöne nur aus der Regelung
/// selbst); darum haben alle Stile `SignalVoicing::DURCHLASS` und `Klirr::KEINER`. Färbung gibt
/// es über die Stufe „Verzerrung“.
pub static SCHALTUNGEN: [Schaltung; 8] = [
    // 0. Klar (Vorbild „Clean“): Detektor zwischen Spitze und RMS (Sinus misst ~2 dB unter der
    // Spitze), eigenes Mindestknie ~7,5 dB, Attack t63 5,9 ms, Release 36 ms nach 30 ms bzw.
    // 66 ms nach 2 s Last (1,8×), Auto 47 / 86 ms. Bei 1:1 bitgleich.
    Schaltung {
        typ: KompTyp::Klar,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Waehlbar { rms_ms: 20.0 },
        spitze_anteil: 0.26,
        mittel_ms: 8.0,
        knie: Knie::ReglerMin(7.5),
        ratio: Weg::Linear,
        grenze: GRENZE_60,
        zeiten: Zeiten::Regler { attack: 0.50, release: 1.0 },
        release: ReleaseArt::Standard(zweistufig(0.18, 0.52)),
        auto_release: zweistufig(0.30, 0.74),
        halten_ms: 0.0,
        verzweigt: false,
        detektor_voicing: DetektorVoicing::Durchlass,
        signal_voicing: SignalVoicing::DURCHLASS,
        klirr: Klirr::KEINER,
    },
    // 1. Punch (Vorbild „Punch“): Sinus misst ~1,1 dB unter der Spitze, Knie wie eingestellt,
    // Attack t63 6,4 ms, Release fest 61 ms (keine Programmabhängigkeit, rein exponentiell),
    // Auto 45 ms.
    Schaltung {
        typ: KompTyp::Punch,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Spitze,
        spitze_anteil: 0.55,
        mittel_ms: 6.0,
        knie: Knie::Regler(Weg::Linear),
        ratio: Weg::Linear,
        grenze: GRENZE_60,
        zeiten: Zeiten::Regler { attack: 0.58, release: 1.0 },
        release: ReleaseArt::Standard(einstufig(0.55)),
        auto_release: einstufig(0.38),
        halten_ms: 0.0,
        verzweigt: false,
        detektor_voicing: DetektorVoicing::Durchlass,
        signal_voicing: SignalVoicing::DURCHLASS,
        klirr: Klirr::KEINER,
    },
    // 2. Klassik (Vorbild „Classic“): rückgekoppelt, festes Knie ~4 dB (Regler wirkt nicht),
    // Sinus ~1 dB unter der Spitze, Attack t63 7,2 ms mit langem Auslauf (t10–90 32 ms),
    // Release 71 ms nach 30 ms, 398 ms nach 2 s (5,6×), Auto 74 / 363 ms.
    Schaltung {
        typ: KompTyp::Klassik,
        topologie: Topologie::Rueckwaerts,
        detektor: Detektor::Spitze,
        spitze_anteil: 0.59,
        mittel_ms: 24.0,
        knie: Knie::Fest(4.0),
        ratio: Weg::Linear,
        grenze: GRENZE_60,
        zeiten: Zeiten::Regler { attack: 2.4, release: 1.0 },
        release: ReleaseArt::Standard(ReleaseForm { anteil: 1.0, schnell: 0.56, langsam: 3.95, uebergang: 1.5, uebergang_ms: (70.0, 1500.0) }),
        auto_release: ReleaseForm { anteil: 1.0, schnell: 0.62, langsam: 3.55, uebergang: 1.5, uebergang_ms: (70.0, 1500.0) },
        halten_ms: 0.0,
        verzweigt: false,
        detektor_voicing: DetektorVoicing::Durchlass,
        signal_voicing: SignalVoicing::DURCHLASS,
        klirr: Klirr::KEINER,
    },
    // 3. Opto (Vorbild „Opto“): Optozelle mit weichem S-Attack (t63 7,7 ms, t10–90 25 ms),
    // Release 55 ms ohne Gedächtnis (2 s ÷ 30 ms = 1,04), Detektor geneigt: 50 Hz −1,2 dB,
    // 6 kHz +0,6 dB gegen 1 kHz (Tiefen-Shelf 1. Ordnung, 715 Hz, −1,55 dB).
    Schaltung {
        typ: KompTyp::Opto,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Spitze,
        spitze_anteil: 1.0,
        mittel_ms: 20.0,
        knie: Knie::Regler(Weg::Linear),
        ratio: Weg::Linear,
        grenze: GRENZE_60,
        zeiten: Zeiten::Regler { attack: 0.70, release: 0.78 },
        release: ReleaseArt::OptoZelle { gedaechtnis: false },
        auto_release: ReleaseForm::EINFACH,
        halten_ms: 4.0,
        verzweigt: false,
        detektor_voicing: DetektorVoicing::TiefenShelf1 { hz: 715.0, db: -1.55 },
        signal_voicing: SignalVoicing::DURCHLASS,
        klirr: Klirr::KEINER,
    },
    // 4. Gesang (Vorbild „Vocal“): Knie fest ~43 dB (setzt weit unter der Schwelle ein),
    // wirksame Ratio 1 + 8 · (R − 1), langsamer Attack (t63 18,7 ms, t10–90 123 ms), Release
    // 16 ms nach 30 ms, 142 ms nach 2 s (8,9×), Auto 12 / 115 ms.
    Schaltung {
        typ: KompTyp::Gesang,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Spitze,
        spitze_anteil: 1.0,
        mittel_ms: 20.0,
        knie: Knie::Fest(43.0),
        ratio: Weg::Gesang,
        grenze: GRENZE_60,
        zeiten: Zeiten::Regler { attack: 1.9, release: 1.0 },
        release: ReleaseArt::Standard(ReleaseForm { anteil: 1.0, schnell: 0.10, langsam: 1.4, uebergang: 2.0, uebergang_ms: (80.0, 1800.0) }),
        auto_release: ReleaseForm { anteil: 1.0, schnell: 0.07, langsam: 1.15, uebergang: 2.0, uebergang_ms: (80.0, 1800.0) },
        halten_ms: 5.0,
        verzweigt: true,
        detektor_voicing: DetektorVoicing::Durchlass,
        signal_voicing: SignalVoicing::DURCHLASS,
        klirr: Klirr::KEINER,
    },
    // 5. Master (Vorbild „Mastering“): genaue Kennlinie (Spitze, Knie wie eingestellt), Attack
    // t63 11 ms, Release langsam und ruhig: 196 ms nach 30 ms, 266 ms nach 2 s (1,4×), Auto
    // 207 / 278 ms, praktisch ohne Regel-Klirr (Haltezeit überbrückt tiefe Töne).
    Schaltung {
        typ: KompTyp::Master,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Spitze,
        spitze_anteil: 1.0,
        mittel_ms: 20.0,
        knie: Knie::Regler(Weg::Linear),
        ratio: Weg::Linear,
        grenze: GRENZE_60,
        zeiten: Zeiten::Regler { attack: 1.05, release: 1.0 },
        release: ReleaseArt::Standard(zweistufig(1.75, 2.45)),
        auto_release: zweistufig(1.85, 2.55),
        halten_ms: 12.0,
        verzweigt: false,
        detektor_voicing: DetektorVoicing::Durchlass,
        signal_voicing: SignalVoicing::DURCHLASS,
        klirr: Klirr::KEINER,
    },
    // 6. Bus (Vorbild „Bus“): genaue Kennlinie, schneller Attack (t63 4,3 ms), Release 59 ms
    // nach 30 ms, 353 ms nach 2 s (6×), Auto 55 / 354 ms, Detektor mit leicht zurückgenommenem
    // Bass (50 Hz −0,5 dB: Tiefen-Shelf 1. Ordnung, 150 Hz, −0,3 dB, dazu die Welligkeit bei 50 Hz).
    Schaltung {
        typ: KompTyp::Bus,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Spitze,
        spitze_anteil: 1.0,
        mittel_ms: 20.0,
        knie: Knie::Regler(Weg::Linear),
        ratio: Weg::Linear,
        grenze: GRENZE_60,
        zeiten: Zeiten::Regler { attack: 0.42, release: 1.0 },
        release: ReleaseArt::Standard(zweistufig(0.55, 3.45)),
        auto_release: zweistufig(0.50, 3.45),
        halten_ms: 1.0,
        verzweigt: false,
        detektor_voicing: DetektorVoicing::TiefenShelf1 { hz: 150.0, db: -0.3 },
        signal_voicing: SignalVoicing::DURCHLASS,
        klirr: Klirr::KEINER,
    },
    // 7. Pumpen (Vorbild „Pumping“): genaue Kennlinie, sehr schneller Attack (t63 2,7 ms, bei
    // Regler 1 ms 0,36 ms), festes Release 87 ms (Auto 99 ms), kaum Regel-Klirr, Detektor-
    // Hochpass ~9 Hz.
    Schaltung {
        typ: KompTyp::Pumpen,
        topologie: Topologie::Vorwaerts,
        detektor: Detektor::Spitze,
        spitze_anteil: 1.0,
        mittel_ms: 20.0,
        knie: Knie::Regler(Weg::Linear),
        ratio: Weg::Linear,
        grenze: GRENZE_60,
        zeiten: Zeiten::Regler { attack: 0.26, release: 1.0 },
        release: ReleaseArt::Pumpen { faktor: 1.05, auto_faktor: 1.20 },
        auto_release: ReleaseForm::EINFACH,
        halten_ms: 3.5,
        verzweigt: false,
        detektor_voicing: DetektorVoicing::Hochpass { hz: 9.0 },
        signal_voicing: SignalVoicing::DURCHLASS,
        klirr: Klirr::KEINER,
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
            Knie::ReglerMin(min) => (knee.clamp(0.0, 1.0) * KNIE_MAX_DB).max(min),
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
            Weg::Gesang => 1.0 + 8.0 * (r - 1.0),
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
        komp_param::KNEE => matches!(s.knie, Knie::Regler(_) | Knie::ReglerMin(_) | Knie::RatioGekoppelt),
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
            let s = Schaltung::von(t);
            assert!((0.0..=1.0).contains(&s.spitze_anteil), "{t:?}");
            // Das Vorbild färbt in keinem Stil
            assert!(!s.signal_voicing.aktiv() && !s.klirr.aktiv(), "{t:?} färbt");
        }
    }

    #[test]
    fn regler_je_typ() {
        use KompTyp::*;
        for t in KompTyp::ALLE {
            assert_eq!(regler_verfuegbar(t, komp_param::KNEE), !matches!(t, Klassik | Gesang), "{t:?} Knie");
            assert!(regler_verfuegbar(t, komp_param::ATTACK), "{t:?} Attack");
            assert!(regler_verfuegbar(t, komp_param::RELEASE));
            assert!(regler_verfuegbar(t, komp_param::AUTO_RELEASE));
            assert_eq!(regler_verfuegbar(t, komp_param::MESSART), t == Klar);
            for id in [komp_param::SCHWELLE, komp_param::RATIO, komp_param::MAKEUP, komp_param::MIX, komp_param::LIMITER, komp_param::SC_FILTER] {
                assert!(regler_verfuegbar(t, id));
            }
            assert!(!regler_verfuegbar(t, komp_param::ANZAHL));
        }
    }

    #[test]
    fn grenzen_wie_gemessen() {
        for t in KompTyp::ALLE {
            assert_eq!(Schaltung::von(t).grenze_db(30.0), 60.0, "{t:?}");
            assert_eq!(Schaltung::von(t).grenze_db(1.5), 60.0, "{t:?}");
        }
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
                assert!(w > vor, "{t:?}: {r} → {w}");
                vor = w;
            }
            assert!(s.steigung(30.0) <= STEIGUNG_MAX);
        }
        assert_eq!(Schaltung::von(KompTyp::Klar).ratio_wirksam(4.0), 4.0);
        // Gesang: 4:1 wirkt wie 25:1 (gemessen ~ 12 … 25:1 im oberen Knie)
        assert_eq!(Schaltung::von(KompTyp::Gesang).ratio_wirksam(4.0), 25.0);
    }

    #[test]
    fn knie_fest_regler_und_mindestknie() {
        assert_eq!(Schaltung::von(KompTyp::Klassik).knie_db(0.0, 4.0), 4.0);
        assert_eq!(Schaltung::von(KompTyp::Klassik).knie_db(1.0, 4.0), 4.0);
        assert_eq!(Schaltung::von(KompTyp::Gesang).knie_db(0.3, 10.0), 43.0);
        let klar = Schaltung::von(KompTyp::Klar);
        assert_eq!(klar.knie_db(0.0, 4.0), 7.5);
        assert!((klar.knie_db(0.4, 4.0) - 12.0).abs() < 1e-9);
        assert!((klar.knie_db(1.0, 4.0) - KNIE_MAX_DB).abs() < 1e-9);
        for t in [KompTyp::Punch, KompTyp::Opto, KompTyp::Master, KompTyp::Bus, KompTyp::Pumpen] {
            let s = Schaltung::von(t);
            assert_eq!(s.knie_db(0.0, 4.0), 0.0, "{t:?}");
            assert!((s.knie_db(0.4, 4.0) - 12.0).abs() < 1e-9, "{t:?}");
        }
        // Ratio-gekoppeltes Knie bleibt als Baustein: weich bei 2:1, hart bei 10:1
        let mut bus = *Schaltung::von(KompTyp::Bus);
        bus.knie = Knie::RatioGekoppelt;
        assert!((bus.knie_db(0.5, 2.0) - 14.0).abs() < 0.5);
        assert!(bus.knie_db(0.5, 10.0) < 2.5);
    }
}
