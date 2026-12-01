//! Naht zu den Bausteinen von Paket Q (Filter ohne Cramping, Parameter-Glättung).
//!
//! Der Kompressor braucht zwei Dinge, die Paket Q baut: gleitende Parameter und Filter für
//! die Sidechain. Der Rechenkern spricht beides nur über die Typen in dieser Datei an
//! ([`Gleiter`], [`SeitenFilter`], [`Tiefenregal`]). So lässt sich hier in einer Datei auf die
//! Bausteine `bausteine::glaettung` und `bausteine::filter` umstellen, sobald sie im Branch
//! sind, ohne den Kern anzufassen.
//!
//! **Stand:** vorläufige, bewusst kleine Fassung (lineare Rampe; Biquad nach dem bekannten
//! „Audio EQ Cookbook“). Sie ist keine zweite Bibliothek, sondern der Platzhalter dieser Naht.
//! Die Filter liegen nur im Detektorweg (und beim Abhören am Ausgang), nie im Nutzsignal.
use osynth_modell::ScFilterTyp;
use std::f64::consts::PI;

/// Ein Wert, der linear in fester Zeit auf sein Ziel gleitet.
#[derive(Clone, Copy, Debug)]
pub struct Gleiter {
    wert: f64,
    ziel: f64,
    schritt: f64,
    rest: u32,
    dauer: u32,
}

impl Gleiter {
    /// `dauer_s`: Zeit für eine Fahrt, `start`: Anfangswert
    pub fn neu(dauer_s: f64, abtastrate: f64, start: f64) -> Gleiter {
        Gleiter { wert: start, ziel: start, schritt: 0.0, rest: 0, dauer: ((dauer_s * abtastrate).round() as u32).max(1) }
    }

    #[inline]
    pub fn ziel(&mut self, ziel: f64) {
        if ziel != self.ziel {
            self.ziel = ziel;
            self.rest = self.dauer;
            self.schritt = (ziel - self.wert) / self.dauer as f64;
        }
    }

    pub fn einrasten(&mut self) {
        self.wert = self.ziel;
        self.rest = 0;
    }

    /// Wert für das nächste Sample
    #[inline(always)]
    pub fn naechster(&mut self) -> f64 {
        if self.rest > 0 {
            self.rest -= 1;
            self.wert = if self.rest == 0 { self.ziel } else { self.wert + self.schritt };
        }
        self.wert
    }

    #[inline(always)]
    pub fn wert(&self) -> f64 {
        self.wert
    }

    #[inline(always)]
    pub fn gleitet(&self) -> bool {
        self.rest > 0
    }
}

/// Ein Pegel in dB, der gleitet, mit dem linearen Faktor dazu. Der Faktor wird nur während
/// der Fahrt neu gerechnet; in Ruhe ist er exakt der Faktor des Ziels (0 dB = genau 1).
#[derive(Clone, Copy, Debug)]
pub struct PegelGleiter {
    db: Gleiter,
    faktor: f64,
}

impl PegelGleiter {
    pub fn neu(dauer_s: f64, abtastrate: f64, start_db: f64) -> PegelGleiter {
        PegelGleiter { db: Gleiter::neu(dauer_s, abtastrate, start_db), faktor: faktor(start_db) }
    }

    pub fn ziel(&mut self, db: f64) {
        self.db.ziel(db);
    }

    pub fn einrasten(&mut self) {
        self.db.einrasten();
        self.faktor = faktor(self.db.wert());
    }

    /// linearer Faktor für das nächste Sample
    #[inline(always)]
    pub fn naechster(&mut self) -> f64 {
        if self.db.gleitet() {
            self.faktor = faktor(self.db.naechster());
        }
        self.faktor
    }
}

#[inline]
fn faktor(db: f64) -> f64 {
    if db == 0.0 { 1.0 } else { 10f64.powf(db / 20.0) }
}

/// Biquad in transponierter Direktform II, zwei Kanäle.
#[derive(Clone, Copy, Debug)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    z: [[f64; 2]; 2],
}

impl Biquad {
    const DURCH: Biquad = Biquad { b: [1.0, 0.0, 0.0], a: [0.0, 0.0], z: [[0.0; 2]; 2] };

    #[inline(always)]
    fn schritt(&mut self, k: usize, x: f64) -> f64 {
        let y = self.b[0] * x + self.z[k][0];
        self.z[k][0] = self.b[1] * x - self.a[0] * y + self.z[k][1];
        self.z[k][1] = self.b[2] * x - self.a[1] * y;
        y
    }

    fn zuruecksetzen(&mut self) {
        self.z = [[0.0; 2]; 2];
    }

    fn beruhigen(&mut self) {
        for v in self.z.iter_mut().flatten() {
            if v.abs() < 1.0e-30 {
                *v = 0.0;
            }
        }
    }

    fn setzen(&mut self, b: [f64; 3], a: [f64; 3]) {
        self.b = [b[0] / a[0], b[1] / a[0], b[2] / a[0]];
        self.a = [a[1] / a[0], a[2] / a[0]];
    }

    /// Betrag der Übertragungsfunktion bei `f` (bezogen auf die Abtastrate)
    #[cfg(test)]
    fn betrag(&self, f: f64) -> f64 {
        let w = 2.0 * PI * f;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let zr = self.b[0] + self.b[1] * c1 + self.b[2] * c2;
        let zi = -(self.b[1] * s1 + self.b[2] * s2);
        let nr = 1.0 + self.a[0] * c1 + self.a[1] * c2;
        let ni = -(self.a[0] * s1 + self.a[1] * s2);
        ((zr * zr + zi * zi) / (nr * nr + ni * ni)).sqrt()
    }
}

/// Sidechain-Filter des Kompressors: Tiefpass, Bandpass, Hochpass (je 12 dB/Oktave), Glocke,
/// Höhen-Shelf. Gain wirkt nur bei Glocke und Höhen-Shelf. Frequenz, Q und Gain gleiten.
#[derive(Clone, Copy, Debug)]
pub struct SeitenFilter {
    abtastrate: f64,
    typ: ScFilterTyp,
    frequenz: Gleiter,
    q: Gleiter,
    gain_db: Gleiter,
    filter: Biquad,
    zaehler: u32,
}

/// Abstand in Samples, in dem die Koeffizienten während einer Fahrt neu gerechnet werden
const FILTER_TAKT: u32 = 16;

impl SeitenFilter {
    pub fn neu(abtastrate: f64) -> SeitenFilter {
        let mut f = SeitenFilter {
            abtastrate,
            typ: ScFilterTyp::Hochpass,
            // die Frequenz gleitet logarithmisch
            frequenz: Gleiter::neu(0.03, abtastrate, 100f64.ln()),
            q: Gleiter::neu(0.03, abtastrate, 0.71),
            gain_db: Gleiter::neu(0.03, abtastrate, 0.0),
            filter: Biquad::DURCH,
            zaehler: 0,
        };
        f.rechnen();
        f
    }

    pub fn einstellen(&mut self, typ: ScFilterTyp, frequenz: f64, q: f64, gain_db: f64) {
        if typ != self.typ {
            self.typ = typ;
            self.rechnen();
        }
        self.frequenz.ziel(frequenz.clamp(10.0, 0.49 * self.abtastrate).ln());
        self.q.ziel(q.clamp(0.05, 20.0));
        self.gain_db.ziel(gain_db);
    }

    pub fn einrasten(&mut self) {
        self.frequenz.einrasten();
        self.q.einrasten();
        self.gain_db.einrasten();
        self.rechnen();
    }

    fn rechnen(&mut self) {
        let f = self.frequenz.wert().exp().min(0.49 * self.abtastrate);
        let (q, a) = (self.q.wert(), 10f64.powf(self.gain_db.wert() / 40.0));
        let w = 2.0 * PI * f / self.abtastrate;
        let (c, s) = (w.cos(), w.sin());
        let alpha = s / (2.0 * q);
        match self.typ {
            ScFilterTyp::Tiefpass => self.filter.setzen([(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0], [1.0 + alpha, -2.0 * c, 1.0 - alpha]),
            ScFilterTyp::Hochpass => self.filter.setzen([(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0], [1.0 + alpha, -2.0 * c, 1.0 - alpha]),
            ScFilterTyp::Bandpass => self.filter.setzen([alpha, 0.0, -alpha], [1.0 + alpha, -2.0 * c, 1.0 - alpha]),
            ScFilterTyp::Glocke => self.filter.setzen([1.0 + alpha * a, -2.0 * c, 1.0 - alpha * a], [1.0 + alpha / a, -2.0 * c, 1.0 - alpha / a]),
            ScFilterTyp::HoehenRegal => {
                let k = 2.0 * a.sqrt() * alpha;
                self.filter.setzen(
                    [a * ((a + 1.0) + (a - 1.0) * c + k), -2.0 * a * ((a - 1.0) + (a + 1.0) * c), a * ((a + 1.0) + (a - 1.0) * c - k)],
                    [(a + 1.0) - (a - 1.0) * c + k, 2.0 * ((a - 1.0) - (a + 1.0) * c), (a + 1.0) - (a - 1.0) * c - k],
                );
            }
        }
    }

    /// Ein Stereo-Sample filtern.
    #[inline(always)]
    pub fn schritt(&mut self, l: f64, r: f64) -> (f64, f64) {
        if self.frequenz.gleitet() || self.q.gleitet() || self.gain_db.gleitet() {
            self.frequenz.naechster();
            self.q.naechster();
            self.gain_db.naechster();
            self.zaehler += 1;
            if self.zaehler >= FILTER_TAKT || !(self.frequenz.gleitet() || self.q.gleitet() || self.gain_db.gleitet()) {
                self.zaehler = 0;
                self.rechnen();
            }
        }
        (self.filter.schritt(0, l), self.filter.schritt(1, r))
    }

    pub fn zuruecksetzen(&mut self) {
        self.filter.zuruecksetzen();
    }

    pub fn beruhigen(&mut self) {
        self.filter.beruhigen();
    }

    /// Betrag bei der Frequenz `hz` (für Tests und Messungen)
    #[cfg(test)]
    pub fn betrag(&self, hz: f64) -> f64 {
        self.filter.betrag(hz / self.abtastrate)
    }
}

/// Tiefen-Shelf im Detektorweg (Bassgewichtung der Schaltungstypen). Der Hub gleitet.
#[derive(Clone, Copy, Debug)]
pub struct Tiefenregal {
    abtastrate: f64,
    hz: f64,
    db: Gleiter,
    filter: Biquad,
    zaehler: u32,
}

impl Tiefenregal {
    pub fn neu(abtastrate: f64) -> Tiefenregal {
        Tiefenregal { abtastrate, hz: 150.0, db: Gleiter::neu(0.03, abtastrate, 0.0), filter: Biquad::DURCH, zaehler: 0 }
    }

    pub fn einstellen(&mut self, hz: f64, db: f64) {
        if hz != self.hz {
            self.hz = hz;
            self.rechnen();
        }
        self.db.ziel(db);
    }

    pub fn einrasten(&mut self) {
        self.db.einrasten();
        self.rechnen();
    }

    /// Wirkt das Filter (oder gleitet es noch)? Bei 0 dB kann der Aufrufer es überspringen.
    #[inline(always)]
    pub fn aktiv(&self) -> bool {
        self.db.wert() != 0.0 || self.db.gleitet()
    }

    fn rechnen(&mut self) {
        let a = 10f64.powf(self.db.wert() / 40.0);
        let w = 2.0 * PI * self.hz.min(0.45 * self.abtastrate) / self.abtastrate;
        let (c, s) = (w.cos(), w.sin());
        // Shelf mit Steilheit 1 (Q = 0,707)
        let k = 2.0 * a.sqrt() * (s / 2.0 * 2f64.sqrt());
        self.filter.setzen(
            [a * ((a + 1.0) - (a - 1.0) * c + k), 2.0 * a * ((a - 1.0) - (a + 1.0) * c), a * ((a + 1.0) - (a - 1.0) * c - k)],
            [(a + 1.0) + (a - 1.0) * c + k, -2.0 * ((a - 1.0) + (a + 1.0) * c), (a + 1.0) + (a - 1.0) * c - k],
        );
    }

    #[inline(always)]
    pub fn schritt(&mut self, l: f64, r: f64) -> (f64, f64) {
        if self.db.gleitet() {
            self.db.naechster();
            self.zaehler += 1;
            if self.zaehler >= FILTER_TAKT || !self.db.gleitet() {
                self.zaehler = 0;
                self.rechnen();
            }
        }
        (self.filter.schritt(0, l), self.filter.schritt(1, r))
    }

    pub fn zuruecksetzen(&mut self) {
        self.filter.zuruecksetzen();
    }

    pub fn beruhigen(&mut self) {
        self.filter.beruhigen();
    }

    #[cfg(test)]
    pub fn betrag(&self, hz: f64) -> f64 {
        self.filter.betrag(hz / self.abtastrate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gleiter_faehrt_linear_und_kommt_genau_an() {
        let mut g = Gleiter::neu(0.01, 48_000.0, 1.0);
        assert!(!g.gleitet());
        g.ziel(3.0);
        let mut vor = 1.0;
        for _ in 0..480 {
            let w = g.naechster();
            assert!(w > vor && w - vor < 2.0 / 480.0 + 1e-12);
            vor = w;
        }
        assert_eq!(g.wert(), 3.0);
        assert!(!g.gleitet());
        assert_eq!(g.naechster(), 3.0);
        g.ziel(-1.0);
        g.einrasten();
        assert_eq!(g.naechster(), -1.0);
    }

    #[test]
    fn pegel_gleiter_ist_in_ruhe_exakt() {
        let mut p = PegelGleiter::neu(0.01, 48_000.0, 0.0);
        assert_eq!(p.naechster(), 1.0);
        p.ziel(-6.0);
        let mut vor = 1.0;
        for _ in 0..480 {
            let f = p.naechster();
            assert!(f < vor);
            vor = f;
        }
        assert!((vor - 10f64.powf(-0.3)).abs() < 1e-15);
        p.ziel(0.0);
        for _ in 0..480 {
            p.naechster();
        }
        assert_eq!(p.naechster(), 1.0, "0 dB ist genau 1");
    }

    #[test]
    fn seitenfilter_fuenf_arten() {
        let mut f = SeitenFilter::neu(48_000.0);
        let db = |x: f64| 20.0 * x.log10();
        f.einstellen(ScFilterTyp::Hochpass, 200.0, 0.707, 0.0);
        f.einrasten();
        assert!((db(f.betrag(200.0)) + 3.0).abs() < 0.1 && db(f.betrag(50.0)) < -23.0 && db(f.betrag(5000.0)).abs() < 0.05);
        f.einstellen(ScFilterTyp::Tiefpass, 2000.0, 0.707, 0.0);
        f.einrasten();
        assert!((db(f.betrag(2000.0)) + 3.0).abs() < 0.1 && db(f.betrag(8000.0)) < -23.0 && db(f.betrag(100.0)).abs() < 0.05);
        f.einstellen(ScFilterTyp::Bandpass, 1000.0, 2.0, 0.0);
        f.einrasten();
        assert!(db(f.betrag(1000.0)).abs() < 0.05 && db(f.betrag(100.0)) < -20.0 && db(f.betrag(10_000.0)) < -20.0);
        f.einstellen(ScFilterTyp::Glocke, 1000.0, 1.0, 12.0);
        f.einrasten();
        assert!((db(f.betrag(1000.0)) - 12.0).abs() < 0.05 && db(f.betrag(50.0)).abs() < 0.2 && db(f.betrag(15_000.0)).abs() < 0.3);
        f.einstellen(ScFilterTyp::HoehenRegal, 2000.0, 0.707, -9.0);
        f.einrasten();
        assert!((db(f.betrag(18_000.0)) + 9.0).abs() < 0.2 && db(f.betrag(100.0)).abs() < 0.1 && (db(f.betrag(2000.0)) + 4.5).abs() < 0.3);
        // Fahrt der Frequenz bleibt stabil und endet am Ziel
        f.einstellen(ScFilterTyp::Hochpass, 5000.0, 0.707, 0.0);
        let mut spitze: f64 = 0.0;
        for n in 0..4800 {
            let (a, _) = f.schritt((n as f64 * 0.3).sin(), 0.0);
            spitze = spitze.max(a.abs());
        }
        assert!(spitze < 3.0);
        assert!((db(f.betrag(5000.0)) + 3.0).abs() < 0.1);
    }

    #[test]
    fn tiefenregal_hebt_nur_die_tiefen() {
        let mut t = Tiefenregal::neu(48_000.0);
        assert!(!t.aktiv());
        t.einstellen(150.0, 4.0);
        assert!(t.aktiv());
        t.einrasten();
        let db = |x: f64| 20.0 * x.log10();
        assert!((db(t.betrag(20.0)) - 4.0).abs() < 0.15, "{}", db(t.betrag(20.0)));
        assert!((db(t.betrag(150.0)) - 2.0).abs() < 0.2);
        assert!(db(t.betrag(2000.0)).abs() < 0.05);
    }
}
