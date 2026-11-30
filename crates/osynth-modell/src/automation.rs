//! Automation wie in Logic (OSY-21): Kurven je Kanal (Spur, Bus, Master) für Lautstärke, Pan,
//! Stumm, jeden Send und jeden Plugin-Parameter, dazu der Modus des Kanals.
//!
//! ## Werte
//! Jeder Punkt hat einen **normierten Wert 0…1 auf der Skala seines Ziels** ([`Skala`]):
//!
//! * Lautstärke und Send-Pegel: Weg des Faders (0 = −∞, 1 = +6 dB), dieselbe Kennlinie wie der
//!   Fader der Oberfläche. Eine gerade Linie in der Unterspur ist damit auch eine gerade
//!   Fahrt des Faders (wie in Logic), und ein Ausblenden bis −∞ ist eine Linie nach 0.
//! * Pan: 0 = ganz links, 0,5 = Mitte, 1 = ganz rechts.
//! * Stumm: ab 0,5 stumm.
//! * Plugin-Parameter: der normierte Wert des Plugins.
//!
//! [`Skala::natuerlich`] und [`Skala::normiert`] rechnen in dB, −1…+1 bzw. 0/1 um.
//!
//! ## Zeit
//! Punkte stehen in Schlägen ab Songanfang, aufsteigend sortiert. Zwei Punkte auf demselben
//! Schlag sind ein Sprung: Davor gilt der erste, ab dem Schlag der letzte. Vor dem ersten und
//! hinter dem letzten Punkt gilt dessen Wert. Die [`Kurvenform`] eines Punkts beschreibt den
//! Verlauf **bis zum nächsten Punkt**.
//!
//! ## Wirkung
//! Eine Kurve ohne Punkte ist nur eine leere Unterspur. Eine Kurve mit Punkten ersetzt beim
//! Abspielen den festen Wert des Kanals (`Kanal::lautstaerke_db` usw.), solange der Modus
//! nicht [`AutomationsModus::Aus`] ist. Alte Projekte haben das Feld nicht und bleiben beim
//! Speichern bytegleich.
use serde::{Deserialize, Serialize};

/// Automationsmodus eines Kanals wie in Logic.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutomationsModus {
    /// Kurven bleiben stehen, wirken aber nicht
    Aus,
    /// Kurven werden abgespielt (Logic-Standard für jeden Kanal)
    #[default]
    Read,
    /// wie Read; solange ein Regler gehalten wird, schreibt er, danach gilt wieder die Kurve
    Touch,
    /// wie Touch, hält aber nach dem Loslassen den letzten Wert und schreibt bis Stop weiter
    Latch,
    /// überschreibt ab Start alles, was auf dem Kanal schon Automation hat
    Write,
}

impl AutomationsModus {
    pub const ALLE: [AutomationsModus; 5] =
        [AutomationsModus::Aus, AutomationsModus::Read, AutomationsModus::Touch, AutomationsModus::Latch, AutomationsModus::Write];

    /// Name im Spurkopf und im Versionsvergleich (wie in Logic nicht übersetzt).
    pub fn name(self) -> &'static str {
        match self {
            AutomationsModus::Aus => "Aus",
            AutomationsModus::Read => "Read",
            AutomationsModus::Touch => "Touch",
            AutomationsModus::Latch => "Latch",
            AutomationsModus::Write => "Write",
        }
    }

    /// Werden Kurven abgespielt?
    pub fn liest(self) -> bool {
        self != AutomationsModus::Aus
    }

    /// Schreiben bewegte Regler bei laufender Wiedergabe Punkte?
    pub fn schreibt(self) -> bool {
        matches!(self, AutomationsModus::Touch | AutomationsModus::Latch | AutomationsModus::Write)
    }

    fn ist_standard(&self) -> bool {
        *self == AutomationsModus::default()
    }
}

/// Was eine Kurve steuert.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum AutomationsZiel {
    Lautstaerke,
    Pan,
    Stumm,
    /// Pegel eines Sends (`Send::id`)
    Send { send: String },
    /// Parameter eines Plugins der Geräte-Kette (`Plugin::id`, Parameter-ID des Plugins)
    Parameter { plugin: String, param: u32 },
}

impl AutomationsZiel {
    pub fn skala(&self) -> Skala {
        match self {
            AutomationsZiel::Lautstaerke | AutomationsZiel::Send { .. } => Skala::Pegel,
            AutomationsZiel::Pan => Skala::Pan,
            AutomationsZiel::Stumm => Skala::Schalter,
            AutomationsZiel::Parameter { .. } => Skala::Normiert,
        }
    }
}

/// Oberes Ende der Pegel-Skala (Fader ganz oben)
pub const PEGEL_MAX_DB: f64 = 6.0;
/// Unteres Ende der Pegel-Skala; darunter ist −∞
pub const PEGEL_BODEN_DB: f64 = -60.0;
/// Wert für „−∞“ im Modell (`db_zu_faktor` macht daraus 0)
pub const PEGEL_STILLE_DB: f64 = -144.0;
/// Krümmung der Fader-Kennlinie (wie der Fader der Oberfläche, Version F)
const PEGEL_KURVE: f64 = 1.8;

/// Wie der normierte Wert 0…1 eines Punkts zu lesen ist.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skala {
    /// Faderweg: dB = −60 + 66 · wert^(1/1,8), wert 0 = −∞
    Pegel,
    /// −1 … +1
    Pan,
    /// aus/an, ab 0,5 an
    Schalter,
    /// 0 … 1 (Plugin-Parameter)
    Normiert,
}

impl Skala {
    /// Normiert 0…1 → natürlicher Wert: dB (−∞ als [`PEGEL_STILLE_DB`]), Pan −1…+1, 0/1, 0…1.
    #[allow(clippy::neg_cmp_op_on_partial_ord)] // `!(x > a)` fängt NaN mit ab
    pub fn natuerlich(self, wert: f64) -> f64 {
        let w = if wert.is_finite() { wert.clamp(0.0, 1.0) } else { 0.0 };
        match self {
            Skala::Pegel => {
                if !(w > 0.0) {
                    PEGEL_STILLE_DB
                } else {
                    PEGEL_BODEN_DB + w.powf(1.0 / PEGEL_KURVE) * (PEGEL_MAX_DB - PEGEL_BODEN_DB)
                }
            }
            Skala::Pan => w * 2.0 - 1.0,
            Skala::Schalter => {
                if w >= 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            Skala::Normiert => w,
        }
    }

    /// Natürlicher Wert → normiert 0…1 (Umkehrung von [`Skala::natuerlich`]).
    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub fn normiert(self, natuerlich: f64) -> f64 {
        match self {
            Skala::Pegel => {
                if !(natuerlich > PEGEL_BODEN_DB) {
                    0.0
                } else {
                    ((natuerlich - PEGEL_BODEN_DB) / (PEGEL_MAX_DB - PEGEL_BODEN_DB)).min(1.0).powf(PEGEL_KURVE)
                }
            }
            Skala::Pan => {
                if natuerlich.is_finite() {
                    (0.5 + natuerlich / 2.0).clamp(0.0, 1.0)
                } else {
                    0.5
                }
            }
            Skala::Schalter => {
                if natuerlich >= 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            Skala::Normiert => {
                if natuerlich.is_finite() {
                    natuerlich.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            }
        }
    }
}

/// Verlauf von einem Punkt zum nächsten.
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "art", rename_all = "snake_case")]
pub enum Kurvenform {
    /// gerade Linie
    #[default]
    Linear,
    /// Wert halten, am nächsten Punkt springen
    Sprung,
    /// gebogen (Logics Kurven-Werkzeug, senkrecht gezogen): `biegung` −1…+1.
    /// Positiv: beginnt flach und endet steil; negativ: umgekehrt; 0 = gerade.
    Bogen { biegung: f64 },
    /// S-förmig (Kurven-Werkzeug, waagrecht gezogen): `biegung` −1…+1.
    /// Positiv: flach an beiden Enden, steil in der Mitte; negativ: umgekehrt.
    SBogen { biegung: f64 },
}

/// Stärkste Krümmung bei `biegung` ±1 (Exponent der e-Funktion)
const BOGEN_MAX: f64 = 6.0;

fn bogen(t: f64, biegung: f64) -> f64 {
    let b = if biegung.is_finite() { biegung.clamp(-1.0, 1.0) } else { 0.0 };
    let k = b * BOGEN_MAX;
    if k.abs() < 1e-6 {
        return t;
    }
    ((k * t).exp() - 1.0) / (k.exp() - 1.0)
}

impl Kurvenform {
    /// Anteil des Wegs zum nächsten Punkt (0…1) zur Zeit `t` (0…1) zwischen beiden Punkten.
    pub fn anteil(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Kurvenform::Linear => t,
            Kurvenform::Sprung => 0.0,
            Kurvenform::Bogen { biegung } => bogen(t, biegung),
            Kurvenform::SBogen { biegung } => {
                if t < 0.5 {
                    0.5 * bogen(2.0 * t, biegung)
                } else {
                    1.0 - 0.5 * bogen(2.0 * (1.0 - t), biegung)
                }
            }
        }
    }

    fn ist_linear(&self) -> bool {
        *self == Kurvenform::Linear
    }
}

/// Ein Punkt einer Kurve.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Punkt {
    /// Schläge ab Songanfang
    pub schlag: f64,
    /// normiert 0…1 auf der Skala des Ziels
    pub wert: f64,
    /// Verlauf bis zum nächsten Punkt
    #[serde(default, skip_serializing_if = "Kurvenform::ist_linear")]
    pub form: Kurvenform,
}

impl Punkt {
    pub fn neu(schlag: f64, wert: f64) -> Punkt {
        Punkt { schlag, wert, form: Kurvenform::Linear }
    }
}

/// Die Kurve eines Ziels auf einem Kanal. Im Arrangement eine Unterspur.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kurve {
    pub ziel: AutomationsZiel,
    /// aufsteigend nach `schlag` (gleiche Schläge in Reihenfolge des Sprungs)
    #[serde(default)]
    pub punkte: Vec<Punkt>,
}

impl Kurve {
    pub fn neu(ziel: AutomationsZiel) -> Kurve {
        Kurve { ziel, punkte: Vec::new() }
    }

    /// Wert der Kurve bei `schlag`, normiert. `None` ohne Punkte.
    pub fn wert_bei(&self, schlag: f64) -> Option<f64> {
        wert_bei(&self.punkte, schlag)
    }

    /// Punkte nach Schlag ordnen (stabil: Sprünge behalten ihre Reihenfolge) und Unsinn
    /// (NaN, Werte außerhalb 0…1, negative Schläge) richten.
    pub fn ordnen(&mut self) {
        self.punkte.retain(|p| p.schlag.is_finite() && p.wert.is_finite());
        for p in &mut self.punkte {
            p.schlag = p.schlag.max(0.0);
            p.wert = p.wert.clamp(0.0, 1.0);
        }
        self.punkte.sort_by(|a, b| a.schlag.total_cmp(&b.schlag));
    }

    /// Punkt einfügen (hinter gleichen Schlägen) und seinen Index liefern.
    pub fn einfuegen(&mut self, p: Punkt) -> usize {
        let i = self.punkte.partition_point(|q| q.schlag <= p.schlag);
        self.punkte.insert(i, p);
        i
    }

    /// Alle Punkte mit `von < schlag ≤ bis` entfernen (der Bereich einer Aufzeichnung).
    pub fn bereich_leeren(&mut self, von: f64, bis: f64) {
        self.punkte.retain(|p| !(p.schlag > von && p.schlag <= bis));
    }

    /// Punkte in `[von, bis]` ausdünnen (Ramer-Douglas-Peucker auf Schlag und Wert): Es bleiben
    /// so wenige Punkte, dass die Kurve nirgends mehr als `toleranz` (normiert) vom Aufgezeichneten
    /// abweicht. Sprünge (zwei Punkte auf einem Schlag, Form `Sprung`) und Bögen bleiben stehen.
    /// Liefert, wie viele Punkte entfernt wurden.
    pub fn ausduennen(&mut self, von: f64, bis: f64, toleranz: f64) -> usize {
        let a = self.punkte.partition_point(|p| p.schlag < von);
        let e = self.punkte.partition_point(|p| p.schlag <= bis);
        if e <= a + 2 {
            return 0;
        }
        let stueck = &self.punkte[a..e];
        let mut behalten = vec![false; stueck.len()];
        // feste Punkte: Ränder, Sprünge, alles mit eigener Form
        let fest = |i: usize| -> bool {
            let p = &stueck[i];
            i == 0
                || i + 1 == stueck.len()
                || p.form != Kurvenform::Linear
                || stueck[i - 1].form != Kurvenform::Linear
                || stueck[i - 1].schlag == p.schlag
                || stueck[i + 1].schlag == p.schlag
        };
        let feste: Vec<usize> = (0..stueck.len()).filter(|&i| fest(i)).collect();
        for &i in &feste {
            behalten[i] = true;
        }
        for w in feste.windows(2) {
            rdp(stueck, w[0], w[1], toleranz.max(0.0), &mut behalten);
        }
        let vorher = self.punkte.len();
        let mut i = 0;
        self.punkte.retain(|_| {
            let k = i;
            i += 1;
            k < a || k >= e || behalten[k - a]
        });
        vorher - self.punkte.len()
    }
}

/// Ramer-Douglas-Peucker zwischen den festen Punkten `a` und `e` (senkrechter Abstand im Wert,
/// weil die Zeitachse fest ist).
fn rdp(p: &[Punkt], a: usize, e: usize, toleranz: f64, behalten: &mut [bool]) {
    if e <= a + 1 {
        return;
    }
    let (pa, pe) = (p[a], p[e]);
    let dauer = pe.schlag - pa.schlag;
    let mut max = 0.0;
    let mut bei = a;
    for (i, q) in p.iter().enumerate().take(e).skip(a + 1) {
        let linie = if dauer > 0.0 { pa.wert + (pe.wert - pa.wert) * (q.schlag - pa.schlag) / dauer } else { pa.wert };
        let d = (q.wert - linie).abs();
        if d > max {
            max = d;
            bei = i;
        }
    }
    if max > toleranz {
        behalten[bei] = true;
        rdp(p, a, bei, toleranz, behalten);
        rdp(p, bei, e, toleranz, behalten);
    }
}

/// Wert einer Punktfolge bei `schlag` (siehe Moduldoku). Ohne Speicherreservierung; die Engine
/// benutzt dieselbe Funktion im Audio-Thread.
#[inline]
pub fn wert_bei(punkte: &[Punkt], schlag: f64) -> Option<f64> {
    let n = punkte.len();
    if n == 0 {
        return None;
    }
    // Anzahl der Punkte, die bei `schlag` schon gelten
    let i = punkte.partition_point(|p| p.schlag <= schlag);
    if i == 0 {
        return Some(punkte[0].wert);
    }
    if i == n {
        return Some(punkte[n - 1].wert);
    }
    let (a, b) = (&punkte[i - 1], &punkte[i]);
    let t = (schlag - a.schlag) / (b.schlag - a.schlag);
    Some(a.wert + (b.wert - a.wert) * a.form.anteil(t))
}

/// Erster Sprung der Punktfolge mit `von < schlag ≤ bis`: Stelle und Wert danach. Ein Sprung ist
/// ein Punkt, an dem der Wert unstetig ist (zwei Punkte auf einem Schlag oder das Ende einer
/// Strecke mit [`Kurvenform::Sprung`]). Für zeitgenaue Parameter-Ereignisse der Engine.
#[inline]
pub fn sprung_in(punkte: &[Punkt], von: f64, bis: f64) -> Option<(f64, f64)> {
    let n = punkte.len();
    let mut i = punkte.partition_point(|p| p.schlag <= von);
    while i < n && punkte[i].schlag <= bis {
        let s = punkte[i].schlag;
        // alle Punkte auf diesem Schlag: der letzte gilt danach
        let mut j = i;
        while j + 1 < n && punkte[j + 1].schlag == s {
            j += 1;
        }
        let danach = punkte[j].wert;
        // Wert unmittelbar davor: Ende der Strecke vom vorigen Punkt bzw. der erste Punkt
        let davor = match i.checked_sub(1).map(|v| &punkte[v]) {
            Some(v) => v.wert + (punkte[i].wert - v.wert) * v.form.anteil(1.0),
            None => punkte[i].wert,
        };
        if danach != davor {
            return Some((s, danach));
        }
        i = j + 1;
    }
    None
}

/// Automation eines Kanals.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
pub struct Automation {
    #[serde(default, skip_serializing_if = "AutomationsModus::ist_standard")]
    pub modus: AutomationsModus,
    /// Kurven in der Reihenfolge der Unterspuren
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kurven: Vec<Kurve>,
}

impl Automation {
    /// Nichts zu speichern (Modus Read, keine Kurven): altes Projekt bleibt bytegleich.
    pub fn ist_leer(&self) -> bool {
        self.modus.ist_standard() && self.kurven.is_empty()
    }

    pub fn kurve(&self, ziel: &AutomationsZiel) -> Option<&Kurve> {
        self.kurven.iter().find(|k| &k.ziel == ziel)
    }

    pub fn kurve_mut(&mut self, ziel: &AutomationsZiel) -> Option<&mut Kurve> {
        self.kurven.iter_mut().find(|k| &k.ziel == ziel)
    }

    /// Kurve für `ziel`, bei Bedarf neu angelegt (hinten, als neue Unterspur).
    pub fn kurve_oder_neu(&mut self, ziel: &AutomationsZiel) -> &mut Kurve {
        let i = match self.kurven.iter().position(|k| &k.ziel == ziel) {
            Some(i) => i,
            None => {
                self.kurven.push(Kurve::neu(ziel.clone()));
                self.kurven.len() - 1
            }
        };
        &mut self.kurven[i]
    }

    /// Wert, den die Automation für `ziel` bei `schlag` vorgibt (normiert). `None`: keine Kurve
    /// mit Punkten oder Modus Aus, dann gilt der feste Wert des Kanals.
    pub fn wert(&self, ziel: &AutomationsZiel, schlag: f64) -> Option<f64> {
        if !self.modus.liest() {
            return None;
        }
        self.kurve(ziel)?.wert_bei(schlag)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::*;

    fn p(s: f64, w: f64) -> Punkt {
        Punkt::neu(s, w)
    }

    #[test]
    fn werte_zwischen_punkten() {
        let mut k = Kurve::neu(AutomationsZiel::Lautstaerke);
        assert_eq!(k.wert_bei(1.0), None, "leere Unterspur wirkt nicht");
        k.punkte = vec![p(4.0, 0.2), p(8.0, 1.0)];
        assert_eq!(k.wert_bei(0.0), Some(0.2), "vor dem ersten Punkt gilt sein Wert");
        assert_eq!(k.wert_bei(4.0), Some(0.2));
        assert!((k.wert_bei(6.0).unwrap() - 0.6).abs() < 1e-12);
        assert_eq!(k.wert_bei(8.0), Some(1.0));
        assert_eq!(k.wert_bei(100.0), Some(1.0), "hinter dem letzten Punkt gilt sein Wert");
    }

    #[test]
    fn sprung_und_formen() {
        // zwei Punkte auf einem Schlag: davor der erste, ab dem Schlag der letzte
        let k = Kurve { ziel: AutomationsZiel::Pan, punkte: vec![p(0.0, 0.0), p(4.0, 0.0), p(4.0, 1.0), p(8.0, 1.0)] };
        assert_eq!(k.wert_bei(3.999), Some(0.0));
        assert_eq!(k.wert_bei(4.0), Some(1.0));
        assert_eq!(sprung_in(&k.punkte, 3.0, 5.0), Some((4.0, 1.0)));
        assert_eq!(sprung_in(&k.punkte, 4.0, 5.0), None, "der Sprung liegt nicht hinter 4");
        assert_eq!(sprung_in(&k.punkte, 0.0, 3.9), None);
        // Form Sprung: Wert halten bis zum nächsten Punkt
        let k = Kurve { ziel: AutomationsZiel::Pan, punkte: vec![Punkt { schlag: 0.0, wert: 0.25, form: Kurvenform::Sprung }, p(2.0, 0.75)] };
        assert_eq!(k.wert_bei(1.999), Some(0.25));
        assert_eq!(k.wert_bei(2.0), Some(0.75));
        assert_eq!(sprung_in(&k.punkte, 1.0, 2.0), Some((2.0, 0.75)));
        // gerade Strecke: kein Sprung
        assert_eq!(sprung_in(&[p(0.0, 0.0), p(2.0, 1.0)], 0.0, 4.0), None);
        // Bögen: Enden fest, Mitte verschoben, spiegelbildlich
        let auf = Kurvenform::Bogen { biegung: 0.5 };
        let ab = Kurvenform::Bogen { biegung: -0.5 };
        assert_eq!(auf.anteil(0.0), 0.0);
        assert!((auf.anteil(1.0) - 1.0).abs() < 1e-12);
        assert!(auf.anteil(0.5) < 0.3 && ab.anteil(0.5) > 0.7);
        assert!((auf.anteil(0.3) + ab.anteil(0.7) - 1.0).abs() < 1e-12);
        assert_eq!(Kurvenform::Bogen { biegung: 0.0 }.anteil(0.3), 0.3);
        let s = Kurvenform::SBogen { biegung: 0.6 };
        assert!((s.anteil(0.5) - 0.5).abs() < 1e-12);
        assert!(s.anteil(0.25) < 0.15 && s.anteil(0.75) > 0.85);
        // steigt überall
        for form in [auf, ab, s, Kurvenform::SBogen { biegung: -1.0 }, Kurvenform::Bogen { biegung: 1.0 }] {
            let mut v = -1.0;
            for i in 0..=100 {
                let x = form.anteil(i as f64 / 100.0);
                assert!(x >= v, "{form:?} fällt bei {i}");
                v = x;
            }
        }
    }

    #[test]
    fn skalen_hin_und_zurueck() {
        let s = Skala::Pegel;
        assert_eq!(s.natuerlich(0.0), PEGEL_STILLE_DB);
        assert!((s.natuerlich(1.0) - 6.0).abs() < 1e-12);
        assert!((s.natuerlich(s.normiert(0.0)) - 0.0).abs() < 1e-9);
        assert!((s.natuerlich(s.normiert(-12.5)) + 12.5).abs() < 1e-9);
        assert_eq!(s.normiert(-144.0), 0.0);
        assert_eq!(s.normiert(f64::NAN), 0.0);
        assert_eq!(s.normiert(40.0), 1.0);
        assert_eq!(Skala::Pan.natuerlich(0.5), 0.0);
        assert_eq!(Skala::Pan.normiert(-1.0), 0.0);
        assert_eq!(Skala::Schalter.natuerlich(0.49), 0.0);
        assert_eq!(Skala::Schalter.natuerlich(0.5), 1.0);
        assert_eq!(Skala::Normiert.natuerlich(1.7), 1.0);
        assert_eq!(AutomationsZiel::Send { send: "s".into() }.skala(), Skala::Pegel);
    }

    #[test]
    fn ausduennen_laesst_die_kurve_stehen() {
        // 200 Punkte auf einer Rampe mit Knick, leicht verrauscht (wie ein gezogener Fader)
        let mut k = Kurve::neu(AutomationsZiel::Lautstaerke);
        for i in 0..200 {
            let s = i as f64 * 0.05;
            let w = if s < 5.0 { 0.2 + 0.1 * s } else { 0.7 - 0.05 * (s - 5.0) };
            k.punkte.push(p(s, w + 0.002 * ((i * 7 % 5) as f64 - 2.0)));
        }
        let vorher = k.clone();
        let weg = k.ausduennen(0.0, 10.0, 0.01);
        assert!(k.punkte.len() <= 6, "{} Punkte bleiben", k.punkte.len());
        assert_eq!(weg, 200 - k.punkte.len());
        for q in &vorher.punkte {
            assert!((k.wert_bei(q.schlag).unwrap() - q.wert).abs() <= 0.0101, "bei {}", q.schlag);
        }
        // außerhalb des Bereichs bleibt alles stehen, Sprünge bleiben
        let mut k = Kurve { ziel: AutomationsZiel::Pan, punkte: vec![p(0.0, 0.5), p(1.0, 0.5), p(2.0, 0.5), p(2.0, 0.9), p(3.0, 0.9), p(4.0, 0.9), p(5.0, 0.9), p(6.0, 0.9)] };
        k.ausduennen(0.0, 5.0, 0.01);
        assert_eq!(k.punkte, vec![p(0.0, 0.5), p(2.0, 0.5), p(2.0, 0.9), p(5.0, 0.9), p(6.0, 0.9)]);
    }

    #[test]
    fn einfuegen_und_leeren() {
        let mut k = Kurve::neu(AutomationsZiel::Stumm);
        k.einfuegen(p(4.0, 1.0));
        k.einfuegen(p(1.0, 0.0));
        let i = k.einfuegen(p(4.0, 0.0));
        assert_eq!(i, 2, "gleicher Schlag kommt dahinter");
        assert_eq!(k.punkte.iter().map(|q| q.schlag).collect::<Vec<_>>(), vec![1.0, 4.0, 4.0]);
        k.bereich_leeren(1.0, 4.0);
        assert_eq!(k.punkte, vec![p(1.0, 0.0)]);
        k.punkte.push(p(f64::NAN, 0.5));
        k.punkte.push(p(-3.0, 7.0));
        k.ordnen();
        assert_eq!(k.punkte, vec![p(0.0, 1.0), p(1.0, 0.0)]);
    }

    /// Alte Projekte laden unverändert und bleiben bytegleich; mit Automation geht alles hin und zurück.
    #[test]
    fn feld_additiv() {
        let mut pr = Projekt::neu("Test", 120.0);
        let bus = pr.bus_hinzufuegen("Hall").id.clone();
        let s = pr.spur_hinzufuegen("Bass", SpurArt::Midi);
        s.kanal.sends.push(Send { id: "send-1".into(), ziel: bus, pegel_db: -6.0, vor_fader: false, aus: false });
        let plugin = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "x.clap", "x", "X").id.clone();
        let j = pr.als_json();
        assert!(!j.contains("automation"), "ohne Automation kein neues Feld: {j}");
        // JSON von vor OSY-21 (ohne das Feld) lädt und ergibt beim Speichern dieselben Bytes
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(q.spuren[0].kanal.automation, Automation::default());
        assert_eq!(q.als_json(), j);
        // nur der Modus geändert: nur der Modus steht drin
        pr.master.automation.modus = AutomationsModus::Touch;
        let j = pr.als_json();
        assert!(j.contains("\"modus\": \"touch\"") && !j.contains("kurven"), "{j}");
        // alle Ziele, Formen und ein Sprung
        let a = &mut pr.spuren[0].kanal.automation;
        a.modus = AutomationsModus::Latch;
        a.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![p(0.0, 0.5), Punkt { schlag: 4.0, wert: 1.0, form: Kurvenform::Bogen { biegung: -0.4 } }, p(8.0, 0.0)];
        a.kurve_oder_neu(&AutomationsZiel::Pan).punkte = vec![Punkt { schlag: 0.0, wert: 0.0, form: Kurvenform::Sprung }, p(2.0, 1.0)];
        a.kurve_oder_neu(&AutomationsZiel::Stumm).punkte = vec![p(1.0, 0.0), p(1.0, 1.0)];
        a.kurve_oder_neu(&AutomationsZiel::Send { send: "send-1".into() }).punkte = vec![Punkt { schlag: 0.0, wert: 0.3, form: Kurvenform::SBogen { biegung: 0.5 } }, p(4.0, 0.9)];
        a.kurve_oder_neu(&AutomationsZiel::Parameter { plugin: plugin.clone(), param: 7 });
        pr.busse[0].kanal.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![p(0.0, 0.7)];
        let j = pr.als_json();
        let q = Projekt::aus_json(&j).unwrap();
        assert_eq!(pr, q);
        assert_eq!(j, q.als_json());
        assert!(j.contains("\"art\": \"parameter\"") && j.contains("\"art\": \"s_bogen\"") && j.contains("\"modus\": \"latch\""), "{j}");
        // gerade Punkte schreiben keine Form
        assert_eq!(j.matches("\"form\"").count(), 3);
        // Kurve ohne Punkte (leere Unterspur) bleibt erhalten und wirkt nicht
        let a = &q.spuren[0].kanal.automation;
        assert_eq!(a.kurven.len(), 5);
        assert_eq!(a.wert(&AutomationsZiel::Parameter { plugin, param: 7 }, 1.0), None);
        assert_eq!(a.wert(&AutomationsZiel::Stumm, 1.0), Some(1.0));
        let mut aus = a.clone();
        aus.modus = AutomationsModus::Aus;
        assert_eq!(aus.wert(&AutomationsZiel::Stumm, 1.0), None, "Modus Aus: Kurven wirken nicht");
    }
}
