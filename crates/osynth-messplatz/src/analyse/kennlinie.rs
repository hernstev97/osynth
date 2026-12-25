//! Verfahren 4: statische Kennlinie und die Anpassung des Kompressor-Modells.
//!
//! ## Wie die Anpassung sucht
//!
//! Das Modell ist y = x + M + (s − 1) · φ(x; T, W) mit
//! φ = 0 unter dem Knie, (x − T + W/2)² / (2W) im Knie, x − T darüber. Bei festem T und W ist es
//! linear in M und s; die beiden folgen also aus einer Ausgleichsgeraden in geschlossener Form.
//! Übrig bleibt eine Suche über T und W:
//!
//! 1. Hartes Knie (W = 0) exakt: für jede Teilung der Punkte in „unter“ und „über der Schwelle“
//!    eine Konstante und eine Gerade, die Schwelle ist ihr Schnittpunkt.
//! 2. Raster über T und W als Startwerte.
//! 3. Nelder-Mead von den besten Startwerten aus, mit festen Schrittweiten und Abbruchregeln,
//!    danach ein Feinschliff mit Levenberg-Marquardt über alle vier Größen.
//! 4. Zusätzliche Starts bei den Kniebreiten, bei denen gerade ein Messpunkt ins Knie rückt.
//! 5. Passt das harte Knie praktisch gleich gut (RMS-Rest höchstens 10⁻⁵ dB schlechter), gilt
//!    W = 0. Liegt kein Messpunkt im Knie, ist W sonst nicht bestimmt.
//!
//! Grenzen: T im Bereich der gemessenen Eingangspegel, 0 ≤ W ≤ 4 · (Spanne der Eingangspegel),
//! 0,001 ≤ s ≤ 1000.
//!
//! Kein Zufall, feste Reihenfolge: gleiche Punkte ergeben gleiche Bits.
use super::{Traeger, rechts_abweichung};
use crate::aufnahme::{Aufnahme, PegelSegment};
use crate::db;
use crate::ergebnis::{Anpassung, KennPunkt, Kennlinie};
use std::cell::RefCell;

/// Kleinste und größte Steigung s = 1/Ratio (Ratio höchstens 1000, mindestens 1/1000).
const S_MIN: f64 = 1e-3;
const S_MAX: f64 = 1.0;
/// Das harte Knie gewinnt, wenn sein RMS-Rest höchstens so viel über dem besten liegt.
const HARTES_KNIE_VORZUG_DB: f64 = 1e-5;
/// Mindestens so viele Punkte braucht die Anpassung (vier Unbekannte).
const MIN_PUNKTE: usize = 5;

pub(super) fn auswerten(aufnahme: &Aufnahme, periode: usize, segmente: &[PegelSegment]) -> Kennlinie {
    let fall = &aufnahme.fall;
    let latenz = fall.latenz_gemeldet as usize;
    let traeger = Traeger::neu(periode);
    let antwort = &aufnahme.antwort.l;
    let punkte: Vec<KennPunkt> = segmente
        .iter()
        .map(|s| {
            let anfang = s.start + s.einschwingen + latenz;
            let w = &antwort[anfang..anfang + s.fenster];
            let ein_dbfs = db(s.amplitude);
            let aus_dbfs = db(traeger.amplitude(w));
            let (erste, zweite) = w.split_at(s.fenster / 2);
            KennPunkt { ein_dbfs, aus_dbfs, verstaerkung_db: aus_dbfs - ein_dbfs, drift_db: db(traeger.amplitude(zweite)) - db(traeger.amplitude(erste)) }
        })
        .collect();
    let ein: Vec<f64> = punkte.iter().map(|p| p.ein_dbfs).collect();
    let aus: Vec<f64> = punkte.iter().map(|p| p.aus_dbfs).collect();
    Kennlinie {
        periode: periode as u32,
        frequenz_hz: fall.abtastrate as f64 / periode as f64,
        // Ein stiller Ausgang (alle Pegel am Boden) hat keine Kennlinie, also keine Anpassung
        anpassung: if aus.iter().all(|a| *a <= crate::DB_BODEN) { None } else { anpassen(&ein, &aus) },
        punkte,
        rechts_abweichung_dbfs: rechts_abweichung(&aufnahme.antwort),
    }
}

/// φ(x; T, W): Anteil der Kennlinie, der mit (s − 1) skaliert.
fn phi(x: f64, t: f64, w: f64) -> f64 {
    let u = x - t;
    if u <= -w / 2.0 {
        0.0
    } else if u >= w / 2.0 {
        u
    } else {
        let v = u + w / 2.0;
        v * v / (2.0 * w)
    }
}

/// Kennlinie des Modells: Ausgangspegel für den Eingangspegel `x` (beides dB), mit Schwelle `t`,
/// Steigung `s` = 1/Ratio, Kniebreite `w` und Aufholverstärkung `m`.
pub fn modell(x: f64, t: f64, s: f64, w: f64, m: f64) -> f64 {
    x + m + (s - 1.0) * phi(x, t, w)
}

/// Bestes M und s bei festem T und W.
#[derive(Clone, Copy)]
struct Loesung {
    t: f64,
    w: f64,
    s: f64,
    m: f64,
    /// Summe der Fehlerquadrate
    kosten: f64,
}

struct Aufgabe {
    x: Vec<f64>,
    /// y − x
    d: Vec<f64>,
    /// (y − x) − d_mittel, einmalig vorberechnet
    d_zentriert: Vec<f64>,
    /// Präfixsumme von `d_zentriert` (nur genutzt, wenn `x` aufsteigend sortiert ist)
    pre_dz: Vec<f64>,
    sortiert: bool,
    d_mittel: f64,
    inv_n: f64,
    x_min: f64,
    x_max: f64,
    w_max: f64,
    /// Wiederverwendeter Puffer für `phi_werte` (einmalig allokiert, 0 Heap-Allokationen in `loesen`)
    scratch: RefCell<Vec<f64>>,
}

impl Aufgabe {
    fn neu(ein_db: &[f64], aus_db: &[f64], x_min: f64, x_max: f64, w_max: f64) -> Self {
        let n = ein_db.len();
        let inv_n = 1.0 / n as f64;
        let d: Vec<f64> = ein_db.iter().zip(aus_db).map(|(x, y)| y - x).collect();
        let d_mittel = d.iter().sum::<f64>() * inv_n;
        let d_zentriert: Vec<f64> = d.iter().map(|v| v - d_mittel).collect();
        let sortiert = ein_db.windows(2).all(|w| w[0] <= w[1]);
        let mut pre_dz = Vec::with_capacity(n + 1);
        pre_dz.push(0.0);
        let mut acc = 0.0f64;
        for &v in &d_zentriert {
            acc += v;
            pre_dz.push(acc);
        }
        Self {
            x: ein_db.to_vec(),
            d,
            d_zentriert,
            pre_dz,
            sortiert,
            d_mittel,
            inv_n,
            x_min,
            x_max,
            w_max,
            scratch: RefCell::new(vec![0.0f64; n]),
        }
    }

    /// Ausgleich in M und s bei festem T und W (beide vorher in ihre Grenzen geholt).
    /// Null Heap-Allokationen; bei sortiertem `x` (Regelfall) zerlegt in 3 verzweigungsfreie Bereiche.
    fn loesen(&self, t: f64, w: f64) -> Loesung {
        let t = t.clamp(self.x_min, self.x_max);
        let w = w.abs().min(self.w_max);
        let n = self.x.len();
        let mut guard = self.scratch.borrow_mut();
        let phi_werte = &mut guard[..n];

        if self.sortiert {
            let (i_lo, i_hi) = if w == 0.0 {
                let idx = self.x.partition_point(|&xv| xv <= t);
                (idx, idx)
            } else {
                let halb = 0.5 * w;
                let lo = t - halb;
                let hi = t + halb;
                let i_lo = self.x.partition_point(|&xv| xv <= lo);
                let i_hi = i_lo + self.x[i_lo..].partition_point(|&xv| xv < hi);
                (i_lo, i_hi)
            };

            let mut phi_sum = 0.0f64;
            if i_lo < i_hi {
                let lo = t - 0.5 * w;
                let zwei_w = 2.0 * w;
                for i in i_lo..i_hi {
                    let v = self.x[i] - lo;
                    let p = v * v / zwei_w;
                    phi_werte[i] = p;
                    phi_sum += p;
                }
            }
            for i in i_hi..n {
                let p = self.x[i] - t;
                phi_werte[i] = p;
                phi_sum += p;
            }
            let phi_mittel = phi_sum * self.inv_n;

            // Bereich 0..i_lo hat φ = 0 -> (0 - phi_mittel)^2 in O(1), (0 - phi_mittel)*dz über Präfixsumme!
            let mut s_pp = (i_lo as f64) * phi_mittel * phi_mittel;
            let mut s_pd = -phi_mittel * self.pre_dz[i_lo];
            for i in i_lo..n {
                let dp = phi_werte[i] - phi_mittel;
                s_pp += dp * dp;
                s_pd += dp * self.d_zentriert[i];
            }
            let s_frei = if s_pp > 0.0 { 1.0 + s_pd / s_pp } else { 1.0 };
            let s = if s_frei.is_finite() { s_frei.clamp(S_MIN, S_MAX) } else { 1.0 };
            let u = s - 1.0;
            let m = self.d_mittel - u * phi_mittel;

            let mut kosten = 0.0f64;
            for &d in &self.d[..i_lo] {
                let r = d - m;
                kosten += r * r;
            }
            for i in i_lo..n {
                let r = self.d[i] - m - u * phi_werte[i];
                kosten += r * r;
            }
            return Loesung { t, w, s, m, kosten };
        }

        let mut phi_sum = 0.0f64;
        if w == 0.0 {
            for (dst, &xv) in phi_werte.iter_mut().zip(&self.x) {
                let p = if xv <= t { 0.0 } else { xv - t };
                *dst = p;
                phi_sum += p;
            }
        } else {
            let lo = t - 0.5 * w;
            let hi = t + 0.5 * w;
            let zwei_w = 2.0 * w;
            for (dst, &xv) in phi_werte.iter_mut().zip(&self.x) {
                let p = if xv <= lo {
                    0.0
                } else if xv >= hi {
                    xv - t
                } else {
                    let v = xv - lo;
                    v * v / zwei_w
                };
                *dst = p;
                phi_sum += p;
            }
        }
        let phi_mittel = phi_sum * self.inv_n;
        let (mut s_pp, mut s_pd) = (0.0f64, 0.0f64);
        for (&p, &dz) in phi_werte.iter().zip(&self.d_zentriert) {
            let dp = p - phi_mittel;
            s_pp += dp * dp;
            s_pd += dp * dz;
        }
        let s_frei = if s_pp > 0.0 { 1.0 + s_pd / s_pp } else { 1.0 };
        let s = if s_frei.is_finite() { s_frei.clamp(S_MIN, S_MAX) } else { 1.0 };
        let u = s - 1.0;
        let m = self.d_mittel - u * phi_mittel;
        let mut kosten = 0.0f64;
        for (&p, &d) in phi_werte.iter().zip(&self.d) {
            let r = d - m - u * p;
            kosten += r * r;
        }
        Loesung { t, w, s, m, kosten }
    }

    /// Bestes hartes Knie: jede Teilung der nach x geordneten Punkte, dazu jeder Punkt selbst
    /// als Schwelle.
    fn hartes_knie(&self) -> Loesung {
        let mut ordnung: Vec<usize> = (0..self.x.len()).collect();
        ordnung.sort_by(|a, b| self.x[*a].total_cmp(&self.x[*b]).then(a.cmp(b)));
        let xs: Vec<f64> = ordnung.iter().map(|i| self.x[*i]).collect();
        let ds: Vec<f64> = ordnung.iter().map(|i| self.d[*i]).collect();
        let n = xs.len();
        let bessere = |beste: Loesung, t: f64| {
            let l = self.loesen(t, 0.0);
            if l.kosten < beste.kosten { l } else { beste }
        };
        let mut beste = self.loesen(xs[0], 0.0);
        for x in &xs {
            beste = bessere(beste, *x);
        }
        for j in 1..n.saturating_sub(1) {
            // unter der Schwelle: Punkte 0 … j − 1 (Konstante), darüber: j … n − 1 (Gerade)
            let m_unten = ds[..j].iter().sum::<f64>() / j as f64;
            let anzahl = (n - j) as f64;
            let x_mittel = xs[j..].iter().sum::<f64>() / anzahl;
            let d_mittel = ds[j..].iter().sum::<f64>() / anzahl;
            let (mut s_xx, mut s_xd) = (0.0f64, 0.0f64);
            for (x, d) in xs[j..].iter().zip(&ds[j..]) {
                s_xx += (x - x_mittel) * (x - x_mittel);
                s_xd += (x - x_mittel) * (d - d_mittel);
            }
            if s_xx <= 0.0 {
                continue;
            }
            let u = s_xd / s_xx;
            // Gerade d = c + u·x schneidet die Konstante bei T = (M − c) / u
            let t = (m_unten - (d_mittel - u * x_mittel)) / u;
            if t.is_finite() && t >= xs[j - 1] && t <= xs[j] {
                beste = bessere(beste, t);
            }
        }
        // Die Grenze der Steigung kann die Schwelle leicht verschieben: in der Nähe nachsuchen.
        let schritt = if n > 1 { (self.x_max - self.x_min) / (n - 1) as f64 } else { 0.0 };
        let nachgesucht = goldener_schnitt(|t| self.loesen(t, 0.0).kosten, (beste.t - schritt).max(self.x_min), (beste.t + schritt).min(self.x_max));
        bessere(beste, nachgesucht)
    }
}

impl Aufgabe {
    /// Summe der Fehlerquadrate für T, W, u = s − 1 und M.
    fn kosten(&self, p: [f64; 4]) -> f64 {
        let (t, w, u, m) = (p[0], p[1], p[2], p[3]);
        let mut sum = 0.0f64;
        if w == 0.0 {
            for (&xv, &d) in self.x.iter().zip(&self.d) {
                let ph = if xv <= t { 0.0 } else { xv - t };
                let r = d - m - u * ph;
                sum += r * r;
            }
        } else {
            let lo = t - 0.5 * w;
            let hi = t + 0.5 * w;
            let zwei_w = 2.0 * w;
            for (&xv, &d) in self.x.iter().zip(&self.d) {
                let ph = if xv <= lo {
                    0.0
                } else if xv >= hi {
                    xv - t
                } else {
                    let v = xv - lo;
                    v * v / zwei_w
                };
                let r = d - m - u * ph;
                sum += r * r;
            }
        }
        sum
    }

    /// Feinschliff mit Levenberg-Marquardt über alle vier Größen, mit den Ableitungen des
    /// Modells. Nelder-Mead kommt in einem flachen Tal nur langsam voran (etwa wenn ein einziger
    /// Messpunkt im Knie liegt); von seiner Lösung aus läuft dieses Verfahren schnell ins Minimum.
    /// Höchstens 200 Schritte, Abbruch wenn der Schritt unter 10⁻¹³ fällt. Nur für W > 0.
    fn feinschliff(&self, start: Loesung) -> Loesung {
        if start.w <= 0.0 {
            return start;
        }
        let mut p = [start.t, start.w, start.s - 1.0, start.m];
        let mut kosten = self.kosten(p);
        let mut lambda = 1e-3f64;
        for _ in 0..200 {
            // Normalgleichungen JᵀJ · δ = −Jᵀr mit r = d − M − u·φ
            let mut jtj = [[0.0f64; 4]; 4];
            let mut jtr = [0.0f64; 4];
            let (t, w, u, m) = (p[0], p[1], p[2], p[3]);
            let halb = 0.5 * w;
            let inv_w = if w > 0.0 { 1.0 / w } else { 0.0 };
            let inv_2w = 0.5 * inv_w;
            let inv_2ww = inv_2w * inv_w;
            for (x, d) in self.x.iter().zip(&self.d) {
                let abstand = x - t;
                let (phi_wert, phi_t, phi_w) = if abstand <= -halb {
                    (0.0, 0.0, 0.0)
                } else if abstand >= halb {
                    (abstand, -1.0, 0.0)
                } else {
                    let v = abstand + halb;
                    (v * v * inv_2w, -v * inv_w, v * (w - v) * inv_2ww)
                };
                let r = d - m - u * phi_wert;
                let zeile = [-u * phi_t, -u * phi_w, -phi_wert, -1.0];
                for i in 0..4 {
                    jtr[i] += zeile[i] * r;
                    for k in 0..4 {
                        jtj[i][k] += zeile[i] * zeile[k];
                    }
                }
            }
            let mut verbessert = false;
            // Dämpfung erhöhen, bis ein Schritt die Kosten senkt
            while lambda <= 1e12 {
                let mut a = jtj;
                for i in 0..4 {
                    a[i][i] += lambda * jtj[i][i].max(1e-300);
                }
                let rechts = [-jtr[0], -jtr[1], -jtr[2], -jtr[3]];
                if let Some(delta) = loesen_4(a, rechts) {
                    let neu = [(p[0] + delta[0]).clamp(self.x_min, self.x_max), (p[1] + delta[1]).clamp(0.0, self.w_max), (p[2] + delta[2]).clamp(S_MIN - 1.0, S_MAX - 1.0), p[3] + delta[3]];
                    let kosten_neu = self.kosten(neu);
                    if kosten_neu < kosten {
                        let schritt = (0..4).fold(0.0f64, |g, i| g.max((neu[i] - p[i]).abs()));
                        p = neu;
                        kosten = kosten_neu;
                        lambda = (lambda / 4.0).max(1e-12);
                        verbessert = schritt >= 1e-13;
                        break;
                    }
                }
                lambda *= 4.0;
            }
            if !verbessert {
                break;
            }
        }
        // M und s zum gefundenen T und W noch einmal geschlossen ausgleichen
        let l = self.loesen(p[0], p[1]);
        if l.kosten < start.kosten { l } else { start }
    }
}

/// Lineares Gleichungssystem mit vier Unbekannten, Gauß mit Spaltenpivot. `None`, wenn es
/// (numerisch) keine eindeutige Lösung hat.
fn loesen_4(mut a: [[f64; 4]; 4], mut b: [f64; 4]) -> Option<[f64; 4]> {
    for spalte in 0..4 {
        let mut pivot = spalte;
        for zeile in spalte + 1..4 {
            if a[zeile][spalte].abs() > a[pivot][spalte].abs() {
                pivot = zeile;
            }
        }
        if a[pivot][spalte].abs() < 1e-300 {
            return None;
        }
        a.swap(spalte, pivot);
        b.swap(spalte, pivot);
        for zeile in spalte + 1..4 {
            let faktor = a[zeile][spalte] / a[spalte][spalte];
            for k in spalte..4 {
                a[zeile][k] -= faktor * a[spalte][k];
            }
            b[zeile] -= faktor * b[spalte];
        }
    }
    let mut x = [0.0f64; 4];
    for zeile in (0..4).rev() {
        let summe: f64 = (zeile + 1..4).map(|k| a[zeile][k] * x[k]).sum();
        x[zeile] = (b[zeile] - summe) / a[zeile][zeile];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Minimum einer Funktion auf [a, b] mit dem goldenen Schnitt, feste Zahl von Schritten.
fn goldener_schnitt(f: impl Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let g = (5f64.sqrt() - 1.0) / 2.0;
    let mut c = b - g * (b - a);
    let mut d = a + g * (b - a);
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..90 {
        if fc <= fd {
            b = d;
            d = c;
            fd = fc;
            c = b - g * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + g * (b - a);
            fd = f(d);
        }
    }
    if fc <= fd { c } else { d }
}

/// Nelder-Mead in zwei Veränderlichen mit den üblichen Faktoren (1, 2, ½, ½). Bricht ab, wenn
/// das Dreieck kleiner als 10⁻¹⁰ ist, spätestens nach 400 Schritten.
fn nelder_mead(f: impl Fn([f64; 2]) -> f64, start: [f64; 2], schritt: f64) -> [f64; 2] {
    let mut ecken = [start, [start[0] + schritt, start[1]], [start[0], start[1] + schritt]];
    let mut werte = [f(ecken[0]), f(ecken[1]), f(ecken[2])];
    for _ in 0..400 {
        // ordnen: bester zuerst; bei Gleichstand bleibt die Reihenfolge
        let mut folge = [0usize, 1, 2];
        folge.sort_by(|a, b| werte[*a].total_cmp(&werte[*b]).then(a.cmp(b)));
        ecken = [ecken[folge[0]], ecken[folge[1]], ecken[folge[2]]];
        werte = [werte[folge[0]], werte[folge[1]], werte[folge[2]]];
        let groesse = (1..3).flat_map(|i| (0..2).map(move |k| (i, k))).fold(0.0f64, |g, (i, k)| g.max((ecken[i][k] - ecken[0][k]).abs()));
        if groesse < 1e-10 {
            break;
        }
        let mitte = [(ecken[0][0] + ecken[1][0]) / 2.0, (ecken[0][1] + ecken[1][1]) / 2.0];
        let auf = |faktor: f64| [mitte[0] + faktor * (ecken[2][0] - mitte[0]), mitte[1] + faktor * (ecken[2][1] - mitte[1])];
        let gespiegelt = auf(-1.0);
        let f_gespiegelt = f(gespiegelt);
        if f_gespiegelt < werte[0] {
            let gestreckt = auf(-2.0);
            let f_gestreckt = f(gestreckt);
            if f_gestreckt < f_gespiegelt {
                ecken[2] = gestreckt;
                werte[2] = f_gestreckt;
            } else {
                ecken[2] = gespiegelt;
                werte[2] = f_gespiegelt;
            }
        } else if f_gespiegelt < werte[1] {
            ecken[2] = gespiegelt;
            werte[2] = f_gespiegelt;
        } else {
            let gestaucht = if f_gespiegelt < werte[2] { auf(-0.5) } else { auf(0.5) };
            let f_gestaucht = f(gestaucht);
            if f_gestaucht < werte[2].min(f_gespiegelt) {
                ecken[2] = gestaucht;
                werte[2] = f_gestaucht;
            } else {
                // schrumpfen zum besten Punkt
                for i in 1..3 {
                    ecken[i] = [(ecken[0][0] + ecken[i][0]) / 2.0, (ecken[0][1] + ecken[i][1]) / 2.0];
                    werte[i] = f(ecken[i]);
                }
            }
        }
    }
    let mut bester = 0;
    for i in 1..3 {
        if werte[i] < werte[bester] {
            bester = i;
        }
    }
    ecken[bester]
}

/// Kompressor-Modell an die Punkte (Eingangs- und Ausgangspegel in dB) anpassen, kleinste
/// Quadrate. `None` bei weniger als fünf Punkten, wenn alle Eingangspegel gleich sind oder wenn
/// die Verstärkung über alle Punkte um weniger als 0,01 dB schwankt (dann gibt es nichts anzupassen).
pub fn anpassen(ein_db: &[f64], aus_db: &[f64]) -> Option<Anpassung> {
    if ein_db.len() != aus_db.len() || ein_db.len() < MIN_PUNKTE {
        return None;
    }
    if ein_db.iter().chain(aus_db).any(|v| !v.is_finite()) {
        return None;
    }
    let x_min = ein_db.iter().copied().fold(f64::INFINITY, f64::min);
    let x_max = ein_db.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let spanne = x_max - x_min;
    if spanne <= 0.0 {
        return None;
    }
    let (g_min, g_max) = ein_db.iter().zip(aus_db).map(|(x, y)| y - x).fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), g| (lo.min(g), hi.max(g)));
    if g_max - g_min < 0.01 {
        return None;
    }
    let aufgabe = Aufgabe::neu(ein_db, aus_db, x_min, x_max, 4.0 * spanne);

    let hart = aufgabe.hartes_knie();

    // Raster: je Kniebreite die beste Schwelle, davon die drei besten als Startwerte
    const T_SCHRITTE: usize = 240;
    const BREITEN: [f64; 20] = [0.25, 0.5, 1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0, 20.0, 24.0, 32.0, 40.0, 48.0, 64.0, 96.0, 128.0];
    let mut starts: Vec<Loesung> = Vec::new();
    for w in BREITEN.iter().copied().filter(|w| *w <= aufgabe.w_max) {
        let mut beste = aufgabe.loesen(x_min, w);
        for i in 1..=T_SCHRITTE {
            let l = aufgabe.loesen(x_min + spanne * i as f64 / T_SCHRITTE as f64, w);
            if l.kosten < beste.kosten {
                beste = l;
            }
        }
        starts.push(beste);
    }
    // stabil nach Kosten ordnen: bei Gleichstand gewinnt das schmalere Knie
    starts.sort_by(|a, b| a.kosten.total_cmp(&b.kosten));
    starts.truncate(3);
    starts.push(Loesung { w: 0.0, ..hart });

    let kosten = |p: [f64; 2]| aufgabe.loesen(p[0], p[1]).kosten;
    let mut frei = hart;
    for start in &starts {
        let mut punkt = [start.t, start.w];
        for schritt in [0.5, 0.05, 0.005] {
            punkt = nelder_mead(kosten, punkt, schritt);
        }
        let l = aufgabe.feinschliff(aufgabe.loesen(punkt[0], punkt[1]));
        if l.kosten < frei.kosten {
            frei = l;
        }
    }

    // Knie, in dem gerade ein einziger Messpunkt liegt: Unter der Breite 2 · |x − T| merkt die
    // Summe nichts vom Knie, knapp darüber liegt ein schmales Tal, das die Suche oben leicht
    // überspringt. Deshalb von den vier Punkten, die der Schwelle des harten Knies am nächsten
    // liegen, eigens starten.
    let mut abstaende: Vec<f64> = aufgabe.x.iter().map(|x| (x - hart.t).abs()).filter(|a| *a > 0.0).collect();
    abstaende.sort_by(f64::total_cmp);
    for abstand in abstaende.iter().take(4) {
        let l = aufgabe.feinschliff(aufgabe.loesen(hart.t, 2.0 * abstand * 1.02 + 1e-3));
        if l.kosten < frei.kosten {
            frei = l;
        }
    }

    let n = ein_db.len() as f64;
    let rms = |l: &Loesung| (l.kosten / n).sqrt();
    let beste = if rms(&hart) <= rms(&frei) + HARTES_KNIE_VORZUG_DB { hart } else { frei };

    let rest_max_db = aufgabe.x.iter().zip(&aufgabe.d).fold(0.0f64, |g, (x, d)| g.max((d - beste.m - (beste.s - 1.0) * phi(*x, beste.t, beste.w)).abs()));
    let ergebnis = Anpassung { schwelle_db: beste.t, ratio: (1.0 / beste.s).clamp(1.0 / S_MAX, 1.0 / S_MIN), knie_db: beste.w, aufholung_db: beste.m, rest_rms_db: rms(&beste), rest_max_db };
    let endlich = [ergebnis.schwelle_db, ergebnis.ratio, ergebnis.knie_db, ergebnis.aufholung_db, ergebnis.rest_rms_db, ergebnis.rest_max_db].iter().all(|v| v.is_finite());
    endlich.then_some(ergebnis)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pegel(von: f64, bis: f64, schritt: f64) -> Vec<f64> {
        let anzahl = ((bis - von) / schritt + 1e-9).floor() as usize + 1;
        (0..anzahl).map(|i| von + i as f64 * schritt).collect()
    }

    fn pruefen(t: f64, ratio: f64, w: f64, m: f64) -> Anpassung {
        let x = pegel(-60.0, 0.0, 0.5);
        let y: Vec<f64> = x.iter().map(|x| modell(*x, t, 1.0 / ratio, w, m)).collect();
        let a = anpassen(&x, &y).expect("Anpassung");
        assert!((a.schwelle_db - t).abs() < 1e-6, "T {t} R {ratio} W {w}: Schwelle {}", a.schwelle_db);
        assert!((a.ratio / ratio - 1.0).abs() < 1e-6, "T {t} R {ratio} W {w}: Ratio {}", a.ratio);
        assert!((a.knie_db - w).abs() < 1e-5, "T {t} R {ratio} W {w}: Knie {}", a.knie_db);
        assert!((a.aufholung_db - m).abs() < 1e-7, "T {t} R {ratio} W {w}: Aufholung {}", a.aufholung_db);
        assert!(a.rest_rms_db < 1e-7 && a.rest_max_db < 1e-6, "T {t} R {ratio} W {w}: Rest {} / {}", a.rest_rms_db, a.rest_max_db);
        a
    }

    #[test]
    fn modell_ist_stetig_und_trifft_die_drei_bereiche() {
        let (t, s, w, m) = (-20.0, 0.25, 6.0, 3.0);
        assert_eq!(modell(-40.0, t, s, w, m), -37.0);
        assert_eq!(modell(-10.0, t, s, w, m), -20.0 + 0.25 * 10.0 + 3.0);
        let unten = modell(t - w / 2.0, t, s, w, m);
        assert!((unten - (t - w / 2.0 + m)).abs() < 1e-12);
        let oben = modell(t + w / 2.0 - 1e-9, t, s, w, m);
        assert!((oben - (t + s * w / 2.0 + m)).abs() < 1e-8);
        // hartes Knie
        assert_eq!(modell(-20.0, t, s, 0.0, 0.0), -20.0);
        assert_eq!(modell(-12.0, t, s, 0.0, 0.0), -18.0);
    }

    #[test]
    fn findet_exakte_modelle_wieder() {
        for (t, ratio, w, m) in [
            (-20.0, 4.0, 0.0, 0.0),
            (-20.0, 4.0, 6.0, 0.0),
            (-18.3, 2.0, 12.0, 4.5),
            (-30.0, 20.0, 0.0, 6.0),
            (-24.7, 20.0, 3.0, 0.0),
            (-12.0, 1000.0, 0.0, 0.0),
            (-12.0, 1000.0, 10.0, 2.0),
            (-35.0, 1.5, 24.0, -3.0),
            (-6.0, 8.0, 2.0, 0.0),
            (-45.0, 3.0, 1.0, 0.0),
        ] {
            pruefen(t, ratio, w, m);
        }
    }

    #[test]
    fn hartes_knie_zwischen_den_pegeln() {
        // Schwelle zwischen zwei Messpunkten: kein Punkt liegt im Knie, also gilt W = 0
        let a = pruefen(-20.25, 4.0, 0.0, 1.0);
        assert_eq!(a.knie_db, 0.0);
        let a = pruefen(-33.1, 20.0, 0.0, 0.0);
        assert_eq!(a.knie_db, 0.0);
    }

    #[test]
    fn begrenzer_ergibt_ratio_1000() {
        let x = pegel(-60.0, 0.0, 0.5);
        let y: Vec<f64> = x.iter().map(|x| x.min(-10.0)).collect();
        let a = anpassen(&x, &y).unwrap();
        assert_eq!(a.ratio, 1000.0);
        assert!((a.schwelle_db + 10.0).abs() < 0.02, "{}", a.schwelle_db);
        assert!(a.rest_max_db < 0.02);
    }

    #[test]
    fn ohne_kompression_gibt_es_keine_anpassung() {
        // reine Verstärkung: nichts anzupassen (Schwelle und Knie wären beliebig)
        let x = pegel(-60.0, 0.0, 1.0);
        let y: Vec<f64> = x.iter().map(|x| x + 2.0).collect();
        assert!(anpassen(&x, &y).is_none());
        // zu wenige Punkte
        let y: Vec<f64> = x.iter().map(|x| modell(*x, -20.0, 0.25, 0.0, 0.0)).collect();
        assert!(anpassen(&x[..4], &y[..4]).is_none());
        assert!(anpassen(&x, &y).is_some());
    }

    #[test]
    fn zweimal_ergibt_dieselben_bits() {
        let x = pegel(-60.0, 0.0, 0.5);
        let y: Vec<f64> = x.iter().map(|x| modell(*x, -21.3, 0.3, 5.0, 1.0) + 0.01 * (x * 1.7).sin()).collect();
        assert_eq!(anpassen(&x, &y), anpassen(&x, &y));
    }
}
