//! Oberfläche des Limiters (OSY-60).
//!
//! Zwei Orte:
//! * [`fenster`]: das große Fenster im Aussehen des Vorbilds Pro-L 2 (bewusste Ausnahme vom
//!   Designsystem, siehe `AGENTS.md` und [`super::vorbild`]). Maße, Farben und Verhalten:
//!   `docs/geraete-recherche/aussehen-limiter.md`; Beschreibung mit Gestentabelle:
//!   `docs/limiter-oberflaeche.md`.
//! * [`kurz`]: Pegelminderung und kleine Wellenform in der Geräte-Kette (Designsystem von OSYNTH).
//!
//! ## Aufteilung
//! * dieses Modul: Maße, Farbwelt ([`PAL`]), Maßstäbe der Anzeige ([`Massstab`], [`Skala`]),
//!   Anzeigearten ([`Anzeigeart`]), Zustand der Bedienung, Zugriff auf das Modell durch die
//!   Automation-Naht ([`super::zeigen`], [`super::bedient`]).
//! * [`verlauf`]: Speicher der laufenden Pegelanzeige, Zacken und Schilder, ohne egui.
//! * [`anzeige`]: die laufende Pegelanzeige (Hintergrund, Raster, Eingang, Ausgang,
//!   Pegelminderung, Lautheitslinie, Schilder, dB-Skala), der Verstärkungsregler und die
//!   Knopfgruppe für True-Peak-Messung, Anzeigeart und Maßstab.
//! * [`meter`]: Ausgangspegel und Pegelminderung in Segmenten, das Lautheitsfeld.
//! * [`feld`]: das Erweitert-Feld mit Stil-Wahl und den fünf Reglern.
//! * [`leisten`]: Kopfleiste, Fußleiste, Dither- und Ausgangsfeld.
//! * [`klein`]: Kurzfassung.
//!
//! ## Was die Anzeige kostet
//! Sie liest nur Atomics aus `osynth_geraete::limiter::LimiterAnzeige` (je Bild die neuen
//! Punkte des Verlaufs, höchstens ein paar Dutzend), fasst die sichtbaren Punkte zu Spalten
//! zusammen (einige tausend Vergleiche) und fordert nur dann ein neues Bild an, wenn im
//! sichtbaren Bereich etwas läuft oder eine Anzeige noch ausklingt.
use super::Umfeld;
use super::vorbild::{Palette, hex};
use crate::widgets::Spitzenhaltung;
use eframe::egui::{self, Color32, Id, Rect, Response, Sense, Ui, pos2, vec2};
use osynth_geraete::limiter::VerlaufPunkt;
use osynth_modell::{EigenGeraet, LimiterAnsicht, LimiterEinstellung, LimiterLautheit, LimiterLautheitsZeit, limiter_param as lp};
use std::sync::Arc;

pub mod anzeige;
mod feld;
mod klein;
mod leisten;
mod meter;
pub mod verlauf;

pub use klein::kurz;

/// Breite der Kurzfassung in der Geräte-Kette (OSY-118: Verlauf + direkte Bedienung)
pub const KURZ_BREITE: f32 = 384.0;
/// Größe des großen Fensters beim ersten Öffnen: die mittlere Größe des Vorbilds (5 : 3)
pub const GRUNDGROESSE: egui::Vec2 = vec2(950.0, 570.0);
/// Kleinste Größe: Erweitert-Feld und Lautheitsfeld passen noch nebeneinander.
pub const MINDESTGROESSE: egui::Vec2 = vec2(720.0, 430.0);

/// Höhe von Kopf- und Fußleiste (Punkte, fest)
pub const KOPF_H: f32 = 33.0;
pub const FUSS_H: f32 = 25.0;
/// Abstand der 0-dB-Linie zur Kopfleiste
pub const NULL_AB: f32 = 24.0;
/// Breite der beiden Meter rechts am Verlauf (Ausgang 2 × 16, Pegelminderung 2 × 14, Ränder)
pub const METER_B: f32 = 66.0;
/// Breite des Lautheitsfelds (nur beim Maßstab „Lautheit“)
pub const LAUT_B: f32 = 198.0;
/// Größe des Erweitert-Felds (fest) und Breite seiner Lasche
pub const FELD_B: f32 = 533.0;
pub const FELD_H: f32 = 104.0;
pub const LASCHE_B: f32 = 19.0;

/// Geschwindigkeit der laufenden Anzeige in Punkten je Sekunde. Das Handbuch des Vorbilds nennt
/// keine Zahlen; geschätzt aus der großen Herstelleransicht (S). Leicht änderbare Stelle.
pub const TEMPO_SCHNELL: f32 = 110.0;
pub const TEMPO_LANGSAM: f32 = 37.0;
/// „Langsam bis voll“: Das Bild läuft nur mit diesem Anteil der Geschwindigkeit von „Schnell“;
/// das Signal schreibt sich deshalb nach rechts vor. Am rechten Rand springt das Bild so weit
/// zurück, dass der Schreibkopf bei [`RUECKSPRUNG_AUF`] der Breite steht.
pub const LANGSAM_ANTEIL: f64 = 0.25;
pub const RUECKSPRUNG_AUF: f64 = 0.4;
/// Dauer des Rücksprungs in Sekunden
pub const RUECKSPRUNG_S: f32 = 0.3;
/// Mindestabstand zweier Spitzenschilder in Punkten
pub const SCHILD_ABSTAND: f32 = 150.0;

/// Farbwelt des Fensters (OSYNTH A-Linie): tiefschwarzes OLED-Feld (#090A0D), gefrästes
/// Aluminium-Chassis (#16181D), Signal-Orange (#FF5A1F), Warmweiß (#F3F0E6) und Ocker (#D99B26).
pub const PAL: Palette = Palette {
    grund: [hex(0x090a0d), hex(0x0b0d12), hex(0x090a0d)],
    grund_mitte: Color32::TRANSPARENT,
    raster: Color32::from_rgba_premultiplied(24, 26, 32, 24),
    leiste: hex(0x16181d),
    leiste_kante: hex(0x2a2e38),
    lasche: hex(0x1d2027),
    lasche_rand: hex(0x2f3440),
    feld: hex(0x121419),
    tafel: [hex(0x1f222a), hex(0x171920)],
    tafel_kante: hex(0x323744),
    tafel_deck: 0.97,
    klappe: hex(0x1a1d24),
    knopf: hex(0x242832),
    knopf_hell: hex(0x313644),
    knopf_klein: hex(0x222630),
    schalter: [hex(0x373c4a), hex(0x282c36)],
    schaltfeld_aus: hex(0x4c5262),
    kappe: [hex(0x2e333e), hex(0x22262e)],
    kappe_rand: hex(0x484f5f),
    bahn: hex(0x121419),
    bahn_rand: hex(0x2a2e38),
    kuppe: [hex(0x353b47), hex(0x232730)],
    keil: hex(0xf3f0e6),
    keil_strich: hex(0x16181d),
    ring: hex(0x20242d),
    ring_strich: hex(0x464d5c),
    text: hex(0xe2e5ec),
    text_hell: hex(0xf3f0e6),
    text_matt: hex(0x9ca2b0),
    text_schwach: hex(0x7d8392),
    text_aus: hex(0x4d5260),
    skala: hex(0x9aa0ae),
    mikro: hex(0x737988),
    zeichen: hex(0xc7ccd6),
    akzent: hex(0xff5a1f),
    rot: hex(0xc62d26),
    rot_hell: hex(0xff3b30),
    blau: hex(0x4c82f7),
    orange: hex(0xff5a1f),
    kennfarbe: hex(0xff5a1f),
    meter: [hex(0x178f63), hex(0x1bb37d), hex(0xf3f0e6)],
    meter_spitze: hex(0xf3f0e6),
    schacht: hex(0x0b0c0e),
    schacht_kante: hex(0x22252b),
    segment_aus: hex(0x1b1d21),
    wertfeld: hex(0xf3f0e6),
    wertfeld_text: hex(0x121418),
    schild: [hex(0xff5a1f), hex(0xd94b16)],
    schild_text: hex(0xffffff),
};

/// Weitere Farben der OSYNTH A-Linie für den Limiter-Verlauf und die Meter.
pub(crate) mod farbe {
    use super::*;
    /// 0-dB- / Deckel-Bezugslinie (Ocker)
    pub const NULL: Color32 = hex(0xd99b26);
    /// Ausgang (hinten): Warmweiß-Silber
    pub const AUS: [Color32; 2] = [hex(0xd4d1c7), hex(0x3a3e48)];
    /// Eingang (vorn): kühles Schiefer-Silber
    pub const EIN: [Color32; 3] = [hex(0xf3f0e6), hex(0x9aa0ae), hex(0x313642)];
    /// Pegelminderung (Signal-Orange / Signalrot von oben)
    pub const MINDERUNG: [Color32; 3] = [hex(0xff5a1f), hex(0xe04814), hex(0x9c2c0e)];
    /// Lautheit: unter dem Ziel (Ocker), am und über dem Ziel (Signalrot)
    pub const LAUT_UNTER: Color32 = hex(0xd99b26);
    pub const LAUT_UEBER: Color32 = hex(0xff3b30);
    /// True Peak an (Studio-Grün)
    pub const GRUEN: Color32 = hex(0x1bb37d);
    /// Zahl über dem Ausgangsmeter bei True-Peak-Messung
    pub const TP_ZAHL: Color32 = hex(0x1bb37d);
    /// Zahlen über den Metern, „LUFS“
    pub const ZAHL_GRAU: Color32 = hex(0x8e93a0);
    #[allow(dead_code)]
    pub const EINHEIT: Color32 = hex(0x8e93a0);
    /// 1:1 Abhören an: Ausgangsmeter in Ocker
    pub const EINHEIT_GELB: [Color32; 2] = [hex(0xa3741c), hex(0xe6af3c)];
    /// Lautheitsmeter vom Ziel abwärts: (LU unter dem Ziel, Farbe)
    pub const LAUT_VERLAUF: [(f32, Color32); 8] = [(0.0, hex(0xff5a1f)), (2.7, hex(0xd99b26)), (5.3, hex(0xebd28a)), (8.0, hex(0xe8e4d8)), (10.6, hex(0xb8c0d4)), (13.3, hex(0x7d8ba8)), (16.0, hex(0x4c82f7)), (17.3, hex(0x3258a8))];
    pub const LAUT_ROT: Color32 = hex(0xff3b30);
    pub const LAUT_AUS: Color32 = hex(0x181a1f);
    pub const LAUT_AUS_ROT: Color32 = hex(0x2d1a1c);
}

// ---------------------------------------------------------------------------
// Anzeigeart und Maßstab
// ---------------------------------------------------------------------------

/// Wie die laufende Pegelanzeige läuft und in welchem Maßstab: Beides ist Ansicht und steht
/// im Projekt ([`LimiterEinstellung::ansicht`]), hier nur unter kürzerem Namen.
pub use osynth_modell::{LimiterAnzeigeart as Anzeigeart, LimiterMassstab as Massstab};

/// Punkte der Anzeige je Sekunde Signal (`None`: läuft nicht).
pub fn tempo(art: Anzeigeart) -> Option<f32> {
    match art {
        Anzeigeart::LangsamBisVoll | Anzeigeart::Schnell => Some(TEMPO_SCHNELL),
        Anzeigeart::Langsam => Some(TEMPO_LANGSAM),
        Anzeigeart::Alles | Anzeigeart::Aus => None,
    }
}

/// Bei den K-Maßstäben: so viele dB unter Vollaussteuerung liegt ihre 0.
pub(crate) fn massstab_k(m: Massstab) -> Option<f32> {
    m.k_db().map(|k| k as f32)
}

/// Anteil der Höhe, den der gedehnte obere Teil der Maßstäbe 16, 32 und 48 dB belegt, und die
/// Krümmung des gestauchten Teils darunter. Gemessen an der Handbuchabbildung des Maßstabs
/// 32 dB (0 bis −9 dB in gleichen Abständen, −12 dB bei 72 %, −16 dB bei 81 %, −24 dB bei 93 %
/// der Höhe); für 16 und 48 dB angenommen (S).
const DEHNUNG_ANTEIL: f32 = 0.65;
const STAUCHUNG: f32 = 1.6;

/// Senkrechte Skala von Verlauf und Metern: 0 dBFS bei `oben`, `boden_db` bei `unten`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Skala {
    pub art: Massstab,
    pub oben: f32,
    pub unten: f32,
    /// Pegel am unteren Rand in dBFS (negativ)
    pub boden_db: f32,
    /// so viele dB unter 0 sind gedehnt (nur 16, 32, 48 dB)
    gedehnt_db: f32,
    /// Lautheit: Ziel in LUFS und Schritt der Beschriftung
    ziel: f32,
    oben_lu: f32,
}

impl Skala {
    pub fn neu(art: Massstab, oben: f32, unten: f32, laut: &LimiterLautheit) -> Skala {
        let ziel = laut.ziel_lufs() as f32;
        let (lu_unten, lu_oben) = laut.skala.bereich_lu();
        let (boden_db, gedehnt_db) = match art {
            Massstab::Db16 => (-16.0, 5.0),
            Massstab::Db32 => (-32.0, 10.0),
            Massstab::Db48 => (-48.0, 15.0),
            // K-Maßstäbe: linear, 40 dB unter ihre 0 (S)
            Massstab::K12 | Massstab::K14 | Massstab::K20 => (-(massstab_k(art).unwrap_or(0.0) + 40.0), 0.0),
            // Lautheit: linear bis 6 dB unter das Ende der Lautheitsskala (am Vorbild: Ziel −14,
            // Skala +9, unterer Rand etwa −38 dB)
            Massstab::Lautheit => ((ziel + lu_unten as f32 - 6.0).min(-12.0), 0.0),
        };
        Skala { art, oben, unten: unten.max(oben + 1.0), boden_db, gedehnt_db, ziel, oben_lu: lu_oben as f32 }
    }

    /// Lage eines Pegels als Anteil der Höhe: 0 = oben (0 dBFS), 1 = unten.
    pub fn anteil(&self, db: f32) -> f32 {
        let d = if db.is_finite() { (-db).clamp(0.0, -self.boden_db) } else { -self.boden_db };
        if self.gedehnt_db <= 0.0 {
            return d / -self.boden_db;
        }
        if d <= self.gedehnt_db {
            return DEHNUNG_ANTEIL * d / self.gedehnt_db;
        }
        let u = (d - self.gedehnt_db) / (-self.boden_db - self.gedehnt_db);
        DEHNUNG_ANTEIL + (1.0 - DEHNUNG_ANTEIL) * (1.0 - (-STAUCHUNG * u).exp()) / (1.0 - (-STAUCHUNG).exp())
    }

    /// y eines Pegels in dBFS.
    pub fn y(&self, db: f32) -> f32 {
        self.oben + self.anteil(db) * (self.unten - self.oben)
    }

    /// Beschriftete Pegel von oben nach unten: (dBFS, Text). Stehen sie enger als 13 Punkte,
    /// bleibt nur jeder zweite.
    pub fn marken(&self) -> Vec<(f32, String)> {
        let zahl = |v: f32| crate::theme::zahl(v as f64, 0);
        let mut m: Vec<(f32, String)> = match self.art {
            Massstab::Db16 => [0.0, -1.0, -2.0, -3.0, -4.0, -5.0, -6.0, -8.0, -12.0].iter().map(|d| (*d, format!("{} dB", zahl(*d)))).collect(),
            Massstab::Db32 => [0.0, -1.0, -2.0, -3.0, -4.0, -5.0, -6.0, -7.0, -8.0, -9.0, -12.0, -16.0, -24.0].iter().map(|d| (*d, format!("{} dB", zahl(*d)))).collect(),
            Massstab::Db48 => [0.0, -3.0, -6.0, -9.0, -12.0, -15.0, -18.0, -24.0, -32.0, -40.0].iter().map(|d| (*d, format!("{} dB", zahl(*d)))).collect(),
            Massstab::K12 | Massstab::K14 | Massstab::K20 => {
                // in Einheiten des K-Systems: oben die Aussteuerungsreserve, 0 bei −K dBFS
                let k = massstab_k(self.art).unwrap_or(0.0);
                let mut v = Vec::new();
                let mut d = 0.0;
                while d > self.boden_db + 2.0 {
                    let wert = d + k;
                    v.push((d, if wert > 0.0 { format!("+{} dB", zahl(wert)) } else { format!("{} dB", zahl(wert)) }));
                    d -= 4.0;
                }
                v
            }
            Massstab::Lautheit => {
                // 0 dB, darunter im Raster der Lautheitsskala rechts (am Ziel ausgerichtet), auch
                // über deren oberes Ende hinaus; näher als 4 dB an der 0 steht keine Zahl
                let schritt = if self.oben_lu > 9.5 { 6.0 } else { 3.0 };
                let mut v = vec![(0.0, "0 dB".to_string())];
                let mut d = self.ziel + ((-4.0 - self.ziel) / schritt).floor() * schritt;
                while d > self.boden_db + 1.5 {
                    v.push((d, format!("{} dB", zahl(d))));
                    d -= schritt;
                }
                v
            }
        };
        let eng = m.windows(2).any(|w| (self.y(w[1].0) - self.y(w[0].0)) < 13.0);
        if eng {
            let mut i = 0;
            m.retain(|_| {
                i += 1;
                i % 2 == 1
            });
        }
        m
    }
}

/// Aufteilung des Fensters (alle Maße in Punkten, siehe `aussehen-limiter.md`, Abschnitt 1).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Plan {
    pub gesamt: Rect,
    pub kopf: Rect,
    pub fuss: Rect,
    /// laufende Pegelanzeige: zwischen Kopf- und Fußleiste, links der Meter
    pub verlauf: Rect,
    /// Ausgangspegel und Pegelminderung
    pub meter: Rect,
    /// Lautheitsfeld (nur beim Maßstab „Lautheit“)
    pub laut: Option<Rect>,
    pub skala: Skala,
}

impl Plan {
    pub fn neu(gesamt: Rect, massstab: Massstab, laut: &LimiterLautheit, ppp: f32) -> Plan {
        let gesamt = super::kurve::auf_pixel(gesamt, ppp);
        let kopf = Rect::from_min_max(gesamt.min, pos2(gesamt.right(), gesamt.top() + KOPF_H));
        let fuss = Rect::from_min_max(pos2(gesamt.left(), gesamt.bottom() - FUSS_H), gesamt.max);
        let laut_b = if massstab == Massstab::Lautheit { LAUT_B } else { 0.0 };
        let x_meter = (gesamt.right() - laut_b - METER_B).max(gesamt.left() + 120.0);
        let verlauf = Rect::from_min_max(pos2(gesamt.left(), kopf.bottom()), pos2(x_meter, fuss.top()));
        let meter = Rect::from_min_max(pos2(x_meter, kopf.bottom()), pos2(x_meter + METER_B, fuss.top()));
        let laut_r = (laut_b > 0.0).then(|| Rect::from_min_max(pos2(meter.right(), kopf.bottom()), pos2(gesamt.right(), fuss.top())));
        let skala = Skala::neu(massstab, kopf.bottom() + NULL_AB, fuss.top(), laut);
        Plan { gesamt, kopf, fuss, verlauf, meter, laut: laut_r, skala }
    }

    /// x bei einem Anteil der Fensterbreite (Lagen der Kopf- und der Fußleiste)
    pub fn x(&self, anteil: f32) -> f32 {
        self.gesamt.left() + self.gesamt.width() * anteil
    }

    /// Fläche des Erweitert-Felds, ganz herausgefahren
    pub fn feld(&self) -> Rect {
        let b = FELD_B.min(self.verlauf.width() - 4.0);
        Rect::from_min_size(pos2(self.gesamt.left(), self.fuss.top() - 20.0 - FELD_H), vec2(b, FELD_H))
    }

    /// Schacht des Verstärkungsreglers
    pub fn schacht(&self) -> Rect {
        let unten = (self.feld().top() - 35.0).max(self.kopf.bottom() + 80.0);
        Rect::from_min_max(pos2(self.gesamt.left() + 18.0, self.kopf.bottom() + 4.0), pos2(self.gesamt.left() + 70.0, unten))
    }
}

// ---------------------------------------------------------------------------
// Messwerte für Meter und Zahlen (einmal je Bild gelesen, für Fenster und Kurzfassung)
// ---------------------------------------------------------------------------

/// Pegel, unter dem die Meter als ausgeklungen gelten
const BODEN_DB: f32 = -100.0;
/// Rücklauf der Pegelminderung im Meter (dB je Sekunde)
const MINDERUNG_RUECKLAUF: f32 = 30.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Messung {
    /// Zeit des letzten Lesens (Sekunden der Oberfläche)
    zeit: f64,
    /// Spitze am Ausgang je Kanal mit Rücklauf: Sample-Spitze, wahre Spitze (dB)
    pub aus_db: [[f32; 2]; 2],
    pub aus_halt: [[Spitzenhaltung; 2]; 2],
    /// höchste Spitze seit dem Zurücksetzen der Zahl: Sample, wahr
    pub aus_hoechst: [f32; 2],
    /// K-bewerteter Pegel je Kanal über 400 ms (der helle Teil des Ausgangsmeters)
    pub kanal_db: [f32; 2],
    /// Pegelminderung je Kanal mit Rücklauf, dB ≥ 0
    pub minderung_db: [f32; 2],
    /// gehaltene Spitze der Minderung je Kanal, dB ≥ 0
    pub minderung_halt: [Spitzenhaltung; 2],
    pub minderung_hoechst: f32,
    /// Lautheit momentan, Kurzzeit, integriert (LUFS; unter −100: keine)
    pub lufs: [f32; 3],
    pub lufs_hoechst: [f32; 2],
    pub bereich_lu: f32,
    /// untere und obere Grenze des Lautheitsbereichs in LUFS (unter −100: keine)
    pub bereich_grenzen: [f32; 2],
    /// irgendetwas bewegt sich noch (dann braucht es ein weiteres Bild)
    pub aktiv: bool,
}

impl Default for Messung {
    fn default() -> Self {
        Messung {
            zeit: f64::NEG_INFINITY,
            aus_db: [[-200.0; 2]; 2],
            aus_halt: Default::default(),
            aus_hoechst: [-200.0; 2],
            kanal_db: [-200.0; 2],
            minderung_db: [0.0; 2],
            minderung_halt: Default::default(),
            minderung_hoechst: 0.0,
            lufs: [-200.0; 3],
            lufs_hoechst: [-200.0; 2],
            bereich_lu: 0.0,
            bereich_grenzen: [-200.0; 2],
            aktiv: false,
        }
    }
}

impl Messung {
    /// Größte gehaltene Pegelminderung in dB ≥ 0.
    pub fn minderung_gehalten(&self, k: usize) -> f32 {
        self.minderung_halt[k].db.max(0.0)
    }

    /// Größte Pegelminderung im Augenblick über beide Kanäle.
    pub fn minderung(&self) -> f32 {
        self.minderung_db[0].max(self.minderung_db[1])
    }

    fn lesen(&mut self, a: &osynth_geraete::limiter::LimiterAnzeige, dt: f32) {
        let vorher = *self;
        let neu_min = [a.minderung_db[0].lesen().max(0.0), a.minderung_db[1].lesen().max(0.0)];
        let seit = a.minderung_max_db.tauschen(0.0).max(0.0);
        let groesste = neu_min[0].max(neu_min[1]);
        for k in 0..2 {
            let roh = [a.aus_spitze_db[k].tauschen(-200.0), a.aus_wahre_spitze_db[k].tauschen(-200.0)];
            for (art, db) in roh.into_iter().enumerate() {
                let db = if db.is_finite() { db.max(-200.0) } else { 6.0 };
                self.aus_db[art][k] = crate::widgets::ruecklauf(self.aus_db[art][k], db, dt).max(db);
                self.aus_halt[art][k].schritt(db.max(-144.0), dt);
                self.aus_hoechst[art] = self.aus_hoechst[art].max(db);
            }
            self.kanal_db[k] = a.kanal_momentan[k].lesen();
            // zwischen zwei Bildern kann mehr gemindert worden sein, als im Augenblick anliegt
            let m = if groesste > 0.01 { neu_min[k] * (seit / groesste).max(1.0) } else { seit };
            self.minderung_db[k] = m.max(self.minderung_db[k] - MINDERUNG_RUECKLAUF * dt).max(0.0);
            self.minderung_halt[k].schritt(m, dt);
        }
        self.minderung_hoechst = self.minderung_hoechst.max(seit).max(groesste);
        self.lufs = [a.lufs_momentan.lesen(), a.lufs_kurzzeit.lesen(), a.lufs_integriert.lesen()];
        self.lufs_hoechst = [a.lufs_momentan_hoechst.lesen(), a.lufs_kurzzeit_hoechst.lesen()];
        self.bereich_lu = a.lautheitsbereich_lu.lesen();
        self.bereich_grenzen = [a.lautheitsbereich_von_lufs.lesen(), a.lautheitsbereich_bis_lufs.lesen()];
        let klingt = self.aus_db.iter().flatten().any(|d| *d > BODEN_DB) || self.aus_halt.iter().flatten().any(|h| h.db > BODEN_DB) || self.minderung_db.iter().any(|m| *m > 0.02) || self.minderung_halt.iter().any(|h| h.db > 0.02);
        let aendert = self.lufs != vorher.lufs || self.kanal_db != vorher.kanal_db || self.bereich_lu != vorher.bereich_lu || self.bereich_grenzen != vorher.bereich_grenzen;
        self.aktiv = klingt || aendert;
    }

    /// Höchstwerte der Zahlen über den Metern zurücksetzen.
    pub fn zahlen_zuruecksetzen(&mut self, ausgang: bool, minderung: bool) {
        if ausgang {
            self.aus_hoechst = [-200.0; 2];
        }
        if minderung {
            self.minderung_hoechst = 0.0;
        }
    }
}

// ---------------------------------------------------------------------------
// Zustand der Bedienung (nicht im Projekt)
// ---------------------------------------------------------------------------

/// Verstärkung und Deckel beim Beginn eines Ziehens (für das gekoppelte Ziehen mit Alt)
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Zieh {
    pub verstaerkung: f64,
    pub deckel: f64,
    /// Weg seit Beginn in dB
    pub weg: f64,
}

#[derive(Clone)]
pub(crate) struct Zustand {
    /// Erweitert-Feld herausgefahren
    pub erweitert: bool,
    /// Anzeigeart, Maßstab und True-Peak-Messung des Ausgangsmeters (der Knopf „TP“; begrenzt
    /// wird davon unabhängig): Spiegel der Ansicht im Projekt ([`LimiterEinstellung::ansicht`]).
    /// Das Fenster holt sie vor dem Zeichnen aus dem Modell und legt Änderungen danach dort ab
    /// ([`ansicht_holen`], [`ansicht_ablegen`]).
    pub anzeigeart: Anzeigeart,
    pub massstab: Massstab,
    pub tp_messen: bool,
    /// Bilder und Tests haben über `…_setzen` eine Ansicht verlangt: Sie geht beim nächsten
    /// Zeichnen ins Modell, statt von dort überschrieben zu werden.
    pub ansicht_wunsch: bool,
    /// die Reihe der Anzeigearten ist aufgeklappt
    pub art_offen: bool,
    /// der andere Zustand des A/B-Vergleichs und ob gerade B zu hören ist
    pub ab: Option<LimiterEinstellung>,
    pub ab_b: bool,
    /// Ausgang beim Presetwechsel festhalten (Schloss in der Kopfleiste)
    pub sperre: bool,
    pub zieh: Option<Zieh>,
    pub messung: Messung,
    pub speicher: Arc<egui::mutex::Mutex<verlauf::Speicher>>,
}

impl Default for Zustand {
    fn default() -> Self {
        Zustand {
            erweitert: false,
            anzeigeart: Anzeigeart::default(),
            massstab: Massstab::default(),
            tp_messen: true,
            ansicht_wunsch: false,
            art_offen: false,
            ab: None,
            ab_b: false,
            sperre: false,
            zieh: None,
            messung: Messung::default(),
            speicher: Arc::new(egui::mutex::Mutex::new(verlauf::Speicher::default())),
        }
    }
}

fn zustand_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-limiter-zustand", plugin_id))
}

pub(crate) fn zustand(ctx: &egui::Context, plugin_id: &str) -> Zustand {
    ctx.data(|d| d.get_temp(zustand_id(plugin_id))).unwrap_or_default()
}

pub(crate) fn zustand_setzen(ctx: &egui::Context, plugin_id: &str, z: Zustand) {
    ctx.data_mut(|d| d.insert_temp(zustand_id(plugin_id), z));
}

fn zustand_aendern(ctx: &egui::Context, plugin_id: &str, f: impl FnOnce(&mut Zustand)) {
    let mut z = zustand(ctx, plugin_id);
    f(&mut z);
    zustand_setzen(ctx, plugin_id, z);
}

/// Erweitert-Feld auf- oder zuklappen (Bilder, Tests; in der Oberfläche die Lasche).
pub fn erweitert_setzen(ctx: &egui::Context, plugin_id: &str, offen: bool) {
    zustand_aendern(ctx, plugin_id, |z| z.erweitert = offen);
    // ohne Bewegung: Bilder zeigen das Feld sofort ganz
    ctx.animate_bool_with_time(feld::bewegung_id(plugin_id), offen, 0.0);
}

pub fn erweitert_offen(ctx: &egui::Context, plugin_id: &str) -> bool {
    zustand(ctx, plugin_id).erweitert
}

/// Anzeigeart wählen (Bilder, Tests; in der Oberfläche der Knopf unten rechts im Verlauf).
pub fn anzeigeart_setzen(ctx: &egui::Context, plugin_id: &str, art: Anzeigeart) {
    zustand_aendern(ctx, plugin_id, |z| {
        art_waehlen(z, art);
        z.ansicht_wunsch = true;
    });
}

pub fn anzeigeart(ctx: &egui::Context, plugin_id: &str) -> Anzeigeart {
    zustand(ctx, plugin_id).anzeigeart
}

pub fn massstab_setzen(ctx: &egui::Context, plugin_id: &str, m: Massstab) {
    zustand_aendern(ctx, plugin_id, |z| {
        z.massstab = m;
        z.ansicht_wunsch = true;
    });
}

pub fn massstab(ctx: &egui::Context, plugin_id: &str) -> Massstab {
    zustand(ctx, plugin_id).massstab
}

/// Misst das Ausgangsmeter wahre Spitzen (Knopf „TP“)?
pub fn tp_messung(ctx: &egui::Context, plugin_id: &str) -> bool {
    zustand(ctx, plugin_id).tp_messen
}

/// So viele Punkte des Verlaufs hat die Oberfläche gelesen (Tests).
pub fn gelesen(ctx: &egui::Context, plugin_id: &str) -> u64 {
    zustand(ctx, plugin_id).speicher.lock().ende()
}

/// Zacken der Pegelminderung, die gerade ein Schild tragen: (Punkt, dB). Für Tests.
pub fn schilder(ctx: &egui::Context, plugin_id: &str) -> Vec<(u64, f32)> {
    ctx.data(|d| d.get_temp::<Vec<(u64, f32)>>(Id::unique(("osynth-limiter-schilder", plugin_id)))).unwrap_or_default()
}

pub(crate) fn schilder_merken(ctx: &egui::Context, plugin_id: &str, s: Vec<(u64, f32)>) {
    ctx.data_mut(|d| d.insert_temp(Id::unique(("osynth-limiter-schilder", plugin_id)), s));
}

/// IDs der beiden Aufklappfelder über der Fußleiste ([`super::vorbild::klappe_setzen`]).
pub fn dither_feld_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-limiter-klappe-dither", plugin_id))
}
pub fn ausgang_feld_id(plugin_id: &str) -> Id {
    Id::unique(("osynth-limiter-klappe-ausgang", plugin_id))
}

pub(crate) fn art_waehlen(z: &mut Zustand, art: Anzeigeart) {
    if z.anzeigeart != art {
        z.anzeigeart = art;
        let mut s = z.speicher.lock();
        s.alles_an = art == Anzeigeart::Alles;
        if s.alles_an {
            let ende = s.ende();
            s.alles.beginnen(ende);
        }
        s.ruecksprung = None;
        s.anker = 0.0;
    }
}

/// Ansicht vor dem Zeichnen aus dem Projekt holen. Was Bilder und Tests verlangt haben
/// ([`Zustand::ansicht_wunsch`]), geht stattdessen ins Projekt.
pub(crate) fn ansicht_holen(z: &mut Zustand, l: &mut LimiterEinstellung) {
    if std::mem::take(&mut z.ansicht_wunsch) {
        ansicht_ablegen(z, l);
        return;
    }
    if z.anzeigeart != l.ansicht.anzeigeart {
        // (auch nach Rückgängig oder dem Öffnen eines Projekts: die Sammlung für „Alles“ beginnt)
        art_waehlen(z, l.ansicht.anzeigeart);
    }
    z.massstab = l.ansicht.massstab;
    z.tp_messen = l.ansicht.tp_messen;
}

/// Ansicht nach dem Zeichnen im Projekt ablegen, wenn ein Knopf sie geändert hat.
pub(crate) fn ansicht_ablegen(z: &Zustand, l: &mut LimiterEinstellung) {
    let ansicht = LimiterAnsicht { anzeigeart: z.anzeigeart, massstab: z.massstab, tp_messen: z.tp_messen };
    if l.ansicht != ansicht {
        l.ansicht = ansicht;
    }
}

/// Die Wiedergabe beginnt: bei jedem Limiter des Projekts, dessen Lautheitsmessung dann neu
/// anfangen soll ([`LimiterLautheit::auto_reset`], wie im Vorbild abschaltbar), integrierte
/// Lautheit, Lautheitsbereich und Höchstwerte zurücksetzen. `geteilt` liefert den Zustand eines
/// Geräts (in der Anwendung `Engine::geraet`). Der Rechenkern selbst sieht den
/// Transport nicht; die Anwendung ruft das, bevor sie den Start an die Engine gibt. Liefert die
/// Zahl der zurückgesetzten Limiter.
pub fn messungen_bei_start_zuruecksetzen(projekt: &osynth_modell::Projekt, geteilt: impl Fn(&str) -> Option<Arc<osynth_geraete::Geteilt>>) -> usize {
    let mut anzahl = 0;
    for (_, pl) in projekt.plugins() {
        if let Some(EigenGeraet::Limiter(l)) = &pl.eigen
            && l.lautheit.auto_reset
            && let Some(g) = geteilt(&pl.id)
        {
            g.anzeige.limiter.zuruecksetzen();
            anzahl += 1;
        }
    }
    anzahl
}

/// Messwerte und Verlauf dieses Limiters auf den Stand des Rechenkerns bringen. Höchstens
/// einmal je Bild, gleich wer zuerst fragt (Fenster oder Kurzfassung): Die Spitzen „seit dem
/// letzten Lesen“ gibt der Rechenkern nur einmal her.
pub(crate) fn auffrischen(ctx: &egui::Context, u: &Umfeld, z: &mut Zustand) {
    let jetzt = ctx.input(|i| i.time);
    let dt = jetzt - z.messung.zeit;
    if dt.abs() < 0.004 {
        return;
    }
    z.messung.zeit = jetzt;
    let dt = dt.clamp(0.0, 0.25) as f32;
    match u.geteilt {
        Some(g) => {
            z.messung.lesen(&g.anzeige.limiter, dt);
            let mut puffer: Vec<VerlaufPunkt> = Vec::new();
            z.speicher.lock().lesen(&g.anzeige.limiter.verlauf, &mut puffer);
        }
        None => z.messung.aktiv = false,
    }
}

// ---------------------------------------------------------------------------
// Modell lesen und ändern (durch die Automation-Naht)
// ---------------------------------------------------------------------------

/// Parameter im Modell setzen (begrenzt, Stufen gerundet, wie `EigenGeraet::setzen`).
pub(crate) fn setzen(l: &mut LimiterEinstellung, id: u32, wert: f64) {
    let mut g = EigenGeraet::Limiter(std::mem::take(l));
    g.setzen(id, wert);
    if let EigenGeraet::Limiter(neu) = g {
        *l = neu;
    }
}

pub(crate) fn lesen(l: &LimiterEinstellung, id: u32) -> f64 {
    EigenGeraet::Limiter(l.clone()).wert(id).unwrap_or(0.0)
}

/// Wert eines Parameters, wie er gezeigt wird (Naht `eigen::zeigen`): mit Automation im Modus
/// Read der Wert der Kurve.
pub(crate) fn gezeigt(ctx: &egui::Context, u: &Umfeld, l: &LimiterEinstellung, id: u32) -> f64 {
    let modell = lesen(l, id);
    let Some(b) = lp::bereich(id) else { return modell };
    let n = b.normiert(modell);
    let g = super::zeigen(ctx, u.plugin_id, id, n);
    if g == n { modell } else { b.wert(g) }
}

/// Ein Bedienelement hat einen Parameter bewegt: der Automation melden und ins Modell schreiben.
pub(crate) fn aendern(ctx: &egui::Context, l: &mut LimiterEinstellung, u: &Umfeld, resp: &Response, id: u32, wert: f64) {
    let Some(b) = lp::bereich(id) else { return };
    let alt = lesen(l, id);
    let neu = b.begrenzen(wert);
    if neu == alt {
        return;
    }
    let gezeigt = super::zeigen(ctx, u.plugin_id, id, b.normiert(alt));
    super::bedient(ctx, resp, u.plugin_id, id, gezeigt, b.normiert(neu));
    setzen(l, id, neu);
}

pub(crate) fn zehntel(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub(crate) fn hundertstel(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// „+10,5“ bzw. „−1,0“ (immer mit Vorzeichen, eine Stelle)
pub(crate) fn mit_vorzeichen(db: f64) -> String {
    let t = crate::theme::zahl(db, 1);
    if db >= 0.0 && !t.starts_with('−') { format!("+{t}") } else { t }
}

/// Pegel als Zahl über einem Meter („−1,0“, ohne Signal „−∞“)
pub(crate) fn pegel_text(db: f32) -> String {
    if db <= -120.0 || !db.is_finite() { "−∞".to_string() } else { crate::theme::zahl(db as f64, 1) }
}

/// Welche Lautheit die Anzeige groß zeigt, als Index in [`Messung::lufs`].
pub(crate) fn zeit_index(z: LimiterLautheitsZeit) -> usize {
    match z {
        LimiterLautheitsZeit::Momentan => 0,
        LimiterLautheitsZeit::Kurzzeit => 1,
        LimiterLautheitsZeit::Integriert => 2,
    }
}

// ---------------------------------------------------------------------------
// Fenster
// ---------------------------------------------------------------------------

/// Inhalt des großen Fensters: füllt `ui.available_rect_before_wrap()`. Der Limiter zeichnet
/// seine Kopfleiste selbst (wie das Vorbild). Liefert `true`, wenn der Schließen-Knopf geklickt
/// wurde.
pub fn fenster(ui: &mut Ui, d: &mut super::Inhalt) -> bool {
    let gesamt = ui.available_rect_before_wrap();
    ui.allocate_rect(gesamt, Sense::hover());
    let ctx = ui.ctx().clone();
    let plugin_id = d.pl.id.clone();
    let u = Umfeld { plugin_id: &plugin_id, geteilt: d.geteilt, sidechain_gewaehlt: !d.pl.sidechain.is_empty(), umgangen: d.pl.umgangen };
    let mut z = zustand(&ctx, u.plugin_id);
    let mut umgehen = false;
    let mut plan = None;
    if let Some(EigenGeraet::Limiter(l)) = &mut d.pl.eigen {
        ansicht_holen(&mut z, l);
        auffrischen(&ctx, &u, &mut z);
        let pl = Plan::neu(gesamt, z.massstab, &l.lautheit, ui.pixels_per_point());
        let laeuft = anzeige::zeichnen(ui, &pl, l, &u, &mut z);
        meter::zeichnen(ui, &pl, l, &u, &mut z);
        anzeige::verstaerkung(ui, &pl, l, &u, &mut z);
        feld::erweitert(ui, &pl, l, &u, &mut z);
        anzeige::knopfgruppe(ui, &pl, &u, &mut z);
        if u.umgangen {
            // umgangen: Anzeige und Meter dunkeln ab (die Leisten bleiben hell)
            super::vorbild::abdunkeln(ui.painter(), Rect::from_min_max(pl.verlauf.min, pos2(pl.gesamt.right(), pl.fuss.top())), 0.45);
        }
        if laeuft || z.messung.aktiv {
            ctx.request_repaint();
        }
        plan = Some(pl);
    }
    let Some(plan) = plan else { return false };
    let zu = leisten::kopf(ui, &plan, d, &u, &mut z);
    umgehen |= leisten::fuss(ui, &plan, d, &u, &mut z);
    // die aufgeklappte Reihe der Anzeigearten liegt über der Fußleiste
    anzeige::art_reihe(ui, &plan, &u, &mut z);
    if umgehen {
        d.pl.umgangen = !d.pl.umgangen;
    }
    if let Some(EigenGeraet::Limiter(l)) = &mut d.pl.eigen {
        ansicht_ablegen(&z, l);
    }
    zustand_setzen(&ctx, &plugin_id, z);
    zu
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{LimiterLautheitsSkala, LimiterLautheitsZiel};

    fn skala(art: Massstab, laut: &LimiterLautheit) -> Skala {
        // wie im Fenster der Vorgabe-Größe: 0 dB bei y 57, unterer Rand bei 545
        Skala::neu(art, 57.0, 545.0, laut)
    }

    #[test]
    fn massstab_lautheit_wie_im_vorbild() {
        // Ziel −14, Skala +9: 12,7 Punkte je dB, −5 dB bei y 120,5, unterer Rand −38 dB
        let s = skala(Massstab::Lautheit, &LimiterLautheit::default());
        assert_eq!(s.boden_db, -38.0);
        for (db, y) in [(0.0, 57.0), (-5.0, 121.2), (-14.0, 236.8), (-35.0, 506.5)] {
            assert!((s.y(db) - y).abs() < 1.0, "{db} dB liegt bei {} statt {y}", s.y(db));
        }
        let m: Vec<f32> = s.marken().iter().map(|m| m.0).collect();
        assert_eq!(m, [0.0, -5.0, -8.0, -11.0, -14.0, -17.0, -20.0, -23.0, -26.0, -29.0, -32.0, -35.0]);
        assert_eq!(s.marken()[1].1, "−5 dB");
        // EBU: Ziel −23, die Zahlen folgen dem Ziel
        let ebu = LimiterLautheit { ziel: LimiterLautheitsZiel::Ebu, ..Default::default() };
        let m: Vec<f32> = skala(Massstab::Lautheit, &ebu).marken().iter().map(|m| m.0).collect();
        assert_eq!(&m[..5], [0.0, -5.0, -8.0, -11.0, -14.0]);
        // Skala +18: in 6er-Schritten
        let weit = LimiterLautheit { skala: LimiterLautheitsSkala::Plus18, ..Default::default() };
        let s = skala(Massstab::Lautheit, &weit);
        assert_eq!(s.boden_db, -56.0);
        assert_eq!(s.marken().iter().map(|m| m.0).take(4).collect::<Vec<_>>(), [0.0, -8.0, -14.0, -20.0]);
        // kleines Fenster: nur jede zweite Zahl
        let klein = Skala::neu(Massstab::Lautheit, 57.0, 200.0, &LimiterLautheit::default());
        assert_eq!(klein.marken().iter().map(|m| m.0).take(3).collect::<Vec<_>>(), [0.0, -8.0, -14.0]);
    }

    #[test]
    fn massstab_32_db_oben_gedehnt_unten_gestaucht() {
        let s = skala(Massstab::Db32, &LimiterLautheit::default());
        // gemessen an der Handbuchabbildung: −9 dB bei 58,7 % der Höhe, −12 bei 71,8 %, −16 bei 81,5 %, −24 bei 92,7 %
        for (db, anteil) in [(0.0, 0.0), (-9.0, 0.587), (-12.0, 0.718), (-16.0, 0.815), (-24.0, 0.927), (-32.0, 1.0)] {
            assert!((s.anteil(db) - anteil).abs() < 0.03, "{db} dB bei {} statt {anteil}", s.anteil(db));
        }
        // monoton, begrenzt, ohne Zahl am Boden
        let mut vorher = -1.0;
        for i in 0..=400 {
            let a = s.anteil(-(i as f32) * 0.1);
            assert!(a >= vorher && (0.0..=1.0).contains(&a));
            vorher = a;
        }
        assert_eq!((s.anteil(6.0), s.anteil(-200.0), s.anteil(f32::NAN)), (0.0, 1.0, 1.0));
        assert_eq!(s.marken().len(), 13);
        // 16 dB: die obersten 5 dB gedehnt; 48 dB: weiter Überblick
        assert!((skala(Massstab::Db16, &LimiterLautheit::default()).anteil(-5.0) - 0.65).abs() < 1e-6);
        assert!((skala(Massstab::Db48, &LimiterLautheit::default()).anteil(-15.0) - 0.65).abs() < 1e-6);
    }

    #[test]
    fn k_massstab_zaehlt_ab_seiner_null() {
        let s = skala(Massstab::K14, &LimiterLautheit::default());
        assert_eq!(s.boden_db, -54.0);
        let m = s.marken();
        assert_eq!((m[0].0, m[0].1.as_str()), (0.0, "+14 dB"));
        assert!(m.iter().any(|x| x.1 == "+2 dB") && m.iter().any(|x| x.1 == "−2 dB"));
        assert!((s.anteil(-27.0) - 0.5).abs() < 1e-6, "K-Maßstäbe sind linear");
    }

    #[test]
    fn aufteilung_wie_im_vorbild() {
        let gesamt = Rect::from_min_size(pos2(0.0, 0.0), GRUNDGROESSE);
        let p = Plan::neu(gesamt, Massstab::Lautheit, &LimiterLautheit::default(), 1.0);
        // Verlauf x 0 … 686, y 33 … 545; 0 dB bei y 57; Meter bis 752; Lautheitsfeld bis 950
        assert_eq!((p.verlauf.left(), p.verlauf.right(), p.verlauf.top(), p.verlauf.bottom()), (0.0, 686.0, 33.0, 545.0));
        assert_eq!((p.skala.oben, p.meter.right(), p.laut.map(|r| r.width())), (57.0, 752.0, Some(198.0)));
        // Erweitert-Feld x 0 … 533, y 421 … 525; Schacht x 18 … 70, y 37 … 386
        let f = p.feld();
        assert_eq!((f.left(), f.right(), f.top(), f.bottom()), (0.0, 533.0, 421.0, 525.0));
        let s = p.schacht();
        assert_eq!((s.left(), s.right(), s.top(), s.bottom()), (18.0, 70.0, 37.0, 386.0));
        // ohne Lautheit reicht der Verlauf bis an die Meter am rechten Rand
        let p = Plan::neu(gesamt, Massstab::Db32, &LimiterLautheit::default(), 1.0);
        assert_eq!((p.verlauf.right(), p.meter.right(), p.laut), (884.0, 950.0, None));
    }

    #[test]
    fn modell_lesen_und_setzen() {
        let mut l = LimiterEinstellung::default();
        setzen(&mut l, lp::VERSTAERKUNG, 99.0);
        assert_eq!(l.verstaerkung_db, 30.0, "auf den Bereich begrenzt");
        setzen(&mut l, lp::STIL_VOLL, 3.0);
        assert_eq!(l.stil, osynth_modell::LimiterStil::Laut);
        assert_eq!(lesen(&l, lp::DECKEL_VOLL), -1.0);
        assert_eq!((mit_vorzeichen(10.5), mit_vorzeichen(0.0), mit_vorzeichen(-1.0)), ("+10,5".to_string(), "+0,0".to_string(), "−1,0".to_string()));
        assert_eq!((pegel_text(-1.04), pegel_text(-200.0)), ("−1,0".to_string(), "−∞".to_string()));
    }

    #[test]
    fn messung_liest_einmal_und_klingt_aus() {
        let t = osynth_geraete::Geteilt::neu(&osynth_modell::EigenArt::Limiter.standard());
        let a = &t.anzeige.limiter;
        let mut m = Messung::default();
        m.lesen(a, 1.0 / 60.0);
        assert!(!m.aktiv, "ohne Signal bewegt sich nichts");
        a.aus_spitze_db[0].setzen(-3.0);
        a.aus_wahre_spitze_db[0].setzen(-2.5);
        a.minderung_db[0].setzen(4.0);
        a.minderung_max_db.setzen(6.0);
        a.lufs_kurzzeit.setzen(-13.0);
        m.lesen(a, 1.0 / 60.0);
        assert!(m.aktiv);
        assert_eq!((m.aus_db[0][0], m.aus_db[1][0], m.aus_hoechst), (-3.0, -2.5, [-3.0, -2.5]));
        // zwischen den Bildern lag mehr an als im Augenblick: Das Meter zeigt die größere Minderung
        assert_eq!((m.minderung_db[0], m.minderung_hoechst, m.minderung_gehalten(0)), (6.0, 6.0, 6.0));
        assert_eq!(m.lufs[1], -13.0);
        // die Spitzen „seit dem letzten Lesen“ sind abgeholt
        assert_eq!(a.aus_spitze_db[0].lesen(), -200.0);
        // Signal weg: Die Meter fallen und kommen zur Ruhe, die Höchstwerte bleiben
        a.minderung_db[0].setzen(0.0);
        let mut bilder = 0;
        while m.aktiv {
            m.lesen(a, 1.0 / 60.0);
            bilder += 1;
            assert!(bilder < 900, "die Messung kommt nicht zur Ruhe");
        }
        assert!(bilder > 30);
        assert_eq!((m.aus_hoechst, m.minderung_hoechst), ([-3.0, -2.5], 6.0));
        m.zahlen_zuruecksetzen(true, false);
        assert_eq!((m.aus_hoechst, m.minderung_hoechst), ([-200.0; 2], 6.0));
    }
}
