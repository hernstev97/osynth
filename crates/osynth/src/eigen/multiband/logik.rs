//! Lage der Bänder im Spektrum: schieben, stauchen, einrasten, teilen, lösen.
//!
//! Alles hier rechnet in Oktaven (`log2` der Frequenz) auf einer Liste [`Lage`], die von unten
//! nach oben geordnet ist und sich nicht überlappt, so wie der Rechenkern die Bänder legt
//! (`osynth_geraete::multiband::geordnet`). Jede Handlung liefert eine neue, wieder gültige
//! Liste; die Oberfläche schreibt die geänderten Grenzen danach durch die Automation-Naht ins
//! Modell. Ohne egui, damit sich das Verhalten für sich prüfen lässt.
//!
//! Regeln (Vorbild: Handbuch „Display and workflow“):
//! * Ein Band ist mindestens [`MIN_OKT`] breit (der Rechenkern verlangt 0,8 Oktaven).
//! * Stoßen zwei Bänder aneinander, teilen sie sich die Grenze. Wer ein Band auf einen Nachbarn
//!   zuschiebt, rastet erst an ihm ein, staucht ihn dann bis zur Mindestbreite und schiebt ihn
//!   schließlich vor sich her.
//! * Bandgrenzen liegen zwischen 30 Hz und 30 kHz; ein Band am Rand ist dort offen.
use osynth_geraete::multiband::geordnet;
use osynth_modell::{MB_BAENDER, MbEinstellung, multiband_param as mp};

/// Kleinste Breite eines Bands in Oktaven: knapp über den 0,8 Oktaven des Rechenkerns, damit
/// das Runden der Frequenzen sie nicht unterschreitet.
pub const MIN_OKT: f64 = 0.802;
/// Breite eines neuen Bands in Oktaven (das Vorbild nennt nur „eine Standardbreite“)
pub const STANDARD_OKT: f64 = 2.0;
/// Lücke, die „Lösen“ zwischen zwei Bändern öffnet, in Oktaven
pub const LUECKE_OKT: f64 = 0.16;
/// Bleibt neben einem neuen Band weniger als das frei, füllt es die Lücke ganz
const REST_OKT: f64 = 0.25;
/// Zwei Grenzen gelten als dieselbe (der Rechenkern: Faktor 1,0005)
pub const GLEICH_OKT: f64 = 8.0e-4;

/// Ein Band: Platz und Grenzen in Oktaven.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lage {
    pub platz: u8,
    pub von: f64,
    pub bis: f64,
}

impl Lage {
    pub fn breite(&self) -> f64 {
        self.bis - self.von
    }

    pub fn mitte(&self) -> f64 {
        0.5 * (self.von + self.bis)
    }
}

/// Untere und obere Grenze des Bereichs in Oktaven.
pub fn unten() -> f64 {
    mp::FREQ_MIN.log2()
}

pub fn oben() -> f64 {
    mp::FREQ_MAX.log2()
}

/// Die Bänder, wie der Rechenkern sie legt, von unten nach oben.
pub fn lagen(m: &MbEinstellung) -> Vec<Lage> {
    let mut v: Vec<Lage> = geordnet(m)
        .iter()
        .enumerate()
        .filter_map(|(i, g)| g.map(|g| Lage { platz: i as u8, von: g.von.log2().clamp(unten(), oben()), bis: g.bis.log2().clamp(unten(), oben()) }))
        .collect();
    v.sort_by(|a, b| a.von.total_cmp(&b.von));
    v
}

/// Bänder, die im Modell stehen, beim Ordnen aber keinen Platz bekommen haben (sie liegen über
/// einem Band, das bis ganz oben reicht; das entsteht über Automation oder in alten Projekten).
/// Mit den Grenzen aus dem Modell, in den Bereich gebracht und mindestens [`MIN_OKT`] breit.
pub fn ohne_platz(m: &MbEinstellung) -> Vec<Lage> {
    let ordnung = geordnet(m);
    m.baender
        .iter()
        .filter(|b| usize::from(b.platz) < MB_BAENDER && ordnung[usize::from(b.platz)].is_none())
        .map(|b| {
            let f0 = if b.von_hz.is_finite() { b.von_hz.clamp(mp::FREQ_MIN, mp::FREQ_MAX) } else { mp::FREQ_MIN };
            let f1 = if b.bis_hz.is_finite() { b.bis_hz.clamp(mp::FREQ_MIN, mp::FREQ_MAX) } else { mp::FREQ_MAX };
            let (lo, hi) = (f0.min(f1).log2(), f0.max(f1).log2());
            let von = lo.clamp(unten(), oben() - MIN_OKT);
            Lage { platz: b.platz, von, bis: hi.clamp(von + MIN_OKT, oben()) }
        })
        .collect()
}

/// Dem Band `neu` an seiner Stelle Platz schaffen: Das Band darunter gibt den Bereich ab (es
/// endet an der unteren Grenze von `neu`, behält aber seine Mindestbreite; dann rückt `neu`
/// entsprechend hinauf), Bänder darüber werden gestaucht und geschoben wie beim Verschieben.
/// `None`, wenn es bis zum oberen Rand nicht reicht.
pub fn einfuegen(l: &[Lage], neu: Lage) -> Option<Vec<Lage>> {
    let mut aus: Vec<Lage> = l.iter().copied().filter(|x| x.platz != neu.platz).collect();
    let mut von = neu.von.clamp(unten(), oben() - MIN_OKT);
    let mut bis = neu.bis.clamp(von + MIN_OKT, oben());
    // das letzte Band, das unter `von` beginnt: Es endet jetzt spätestens dort
    let stelle = match aus.iter().rposition(|x| x.von < von - GLEICH_OKT) {
        Some(i) => {
            if aus[i].bis > von {
                let min = aus[i].von + kleinste(&aus[i]);
                if min > von {
                    von = min;
                    bis = bis.max(von + MIN_OKT);
                }
                aus[i].bis = von;
            }
            i + 1
        }
        None => 0,
    };
    if bis > oben() + 1.0e-9 {
        return None;
    }
    aus.insert(stelle, Lage { platz: neu.platz, von, bis });
    let mut grenze = bis;
    for x in aus.iter_mut().skip(stelle + 1) {
        if x.von < grenze {
            let min = kleinste(x);
            x.von = grenze;
            if x.bis - x.von < min {
                x.bis = x.von + min;
            }
        }
        grenze = x.bis;
    }
    (grenze <= oben() + 1.0e-9).then_some(aus)
}

/// Frequenz einer Grenze in Hz: auf vier Stellen gerundet, an den Rändern genau der Rand.
pub fn hz(okt: f64) -> f64 {
    if okt <= unten() + GLEICH_OKT {
        return mp::FREQ_MIN;
    }
    if okt >= oben() - GLEICH_OKT {
        return mp::FREQ_MAX;
    }
    let f = 2f64.powf(okt);
    let k = 10f64.powi(3 - f.log10().floor() as i32);
    (f * k).round() / k
}

/// Teilen sich Band `i` und das nächste die Grenze?
pub fn geteilt(l: &[Lage], i: usize) -> bool {
    i + 1 < l.len() && (l[i + 1].von - l[i].bis).abs() < GLEICH_OKT
}

fn spiegeln(l: &[Lage]) -> Vec<Lage> {
    let s = unten() + oben();
    l.iter().rev().map(|x| Lage { platz: x.platz, von: s - x.bis, bis: s - x.von }).collect()
}

/// So schmal darf dieses Band werden (ein Band, das schon schmaler ist, wird nicht breiter gemacht).
fn kleinste(b: &Lage) -> f64 {
    MIN_OKT.min(b.breite())
}

/// Die Bänder `wahl` um `d` Oktaven verschieben (positiv: nach oben). Die anderen Bänder werden
/// erst gestaucht, dann mitgeschoben; am Rand ist Schluss. `snap`: Fangweite in Oktaven, mit der
/// die vordere Kante am nächsten Nachbarn oder am Rand einrastet.
pub fn verschieben(l: &[Lage], wahl: &[u8], d: f64, snap: f64) -> Vec<Lage> {
    if d < 0.0 {
        return spiegeln(&verschieben(&spiegeln(l), wahl, -d, snap));
    }
    let n = l.len();
    let gewaehlt: Vec<bool> = l.iter().map(|x| wahl.contains(&x.platz)).collect();
    if d == 0.0 || !gewaehlt.iter().any(|g| *g) {
        return l.to_vec();
    }
    // nächstes Hindernis vor einer gewählten Kante: dort rastet die Bewegung ein
    let mut hindernis: Option<f64> = None;
    for i in 0..n {
        if gewaehlt[i] && (i + 1 == n || !gewaehlt[i + 1]) {
            let g = if i + 1 < n { l[i + 1].von } else { oben() } - l[i].bis;
            if g > GLEICH_OKT {
                hindernis = Some(hindernis.map_or(g, |h: f64| h.min(g)));
            }
        }
    }
    let mut d = d;
    if let Some(g) = hindernis {
        if (d - g).abs() < snap {
            d = g;
        } else if d > g {
            d -= snap;
        }
    }
    // weiter als der Platz reicht, geht es nicht: Alles darüber steht dann in Mindestbreite am Rand
    let mut d_max = f64::INFINITY;
    for i in 0..n {
        if gewaehlt[i] {
            let darueber: f64 = (i + 1..n).map(|j| if gewaehlt[j] { l[j].breite() } else { kleinste(&l[j]) }).sum();
            d_max = d_max.min(oben() - l[i].bis - darueber);
        }
    }
    let d = d.min(d_max).max(0.0);
    let mut aus = l.to_vec();
    let mut grenze = f64::NEG_INFINITY;
    for i in 0..n {
        if gewaehlt[i] {
            aus[i].von += d;
            aus[i].bis += d;
        } else if aus[i].von < grenze {
            let min = kleinste(&l[i]);
            aus[i].von = grenze;
            if aus[i].bis - aus[i].von < min {
                aus[i].bis = aus[i].von + min;
            }
        }
        grenze = aus[i].bis;
    }
    aus
}

/// Eine Grenze des Bands `platz` auf `ziel` Oktaven ziehen (`obere`: die obere Grenze). Eine
/// geteilte Grenze nimmt den Nachbarn mit; eine freie rastet am Nachbarn oder am Rand ein und
/// geht nicht darüber hinaus.
pub fn grenze_ziehen(l: &[Lage], platz: u8, obere: bool, ziel: f64, snap: f64) -> Vec<Lage> {
    if !obere {
        return spiegeln(&grenze_ziehen(&spiegeln(l), platz, true, unten() + oben() - ziel, snap));
    }
    let Some(i) = l.iter().position(|x| x.platz == platz) else { return l.to_vec() };
    let mut aus = l.to_vec();
    let min = l[i].von + kleinste(&l[i]);
    if geteilt(l, i) {
        let max = l[i + 1].bis - kleinste(&l[i + 1]);
        let z = ziel.clamp(min, max.max(min));
        aus[i].bis = z;
        aus[i + 1].von = z;
    } else {
        let max = if i + 1 < l.len() { l[i + 1].von } else { oben() };
        let z = if (ziel - max).abs() < snap { max } else { ziel };
        aus[i].bis = z.clamp(min, max.max(min));
    }
    aus
}

/// Die Bänder `wahl` um ihre Mitte breiter (`d` > 0) oder schmaler machen, je Seite um `d`
/// Oktaven. Nachbarn und Ränder begrenzen.
pub fn breite_aendern(l: &[Lage], wahl: &[u8], d: f64) -> Vec<Lage> {
    let mut aus = l.to_vec();
    for i in 0..l.len() {
        if !wahl.contains(&l[i].platz) {
            continue;
        }
        let lo = if i > 0 { aus[i - 1].bis } else { unten() };
        let hi = if i + 1 < l.len() { l[i + 1].von } else { oben() };
        let halb = (0.5 * l[i].breite() + d).max(0.5 * kleinste(&l[i]));
        let (von, bis) = ((l[i].mitte() - halb).max(lo), (l[i].mitte() + halb).min(hi));
        if bis - von >= kleinste(&l[i]) - 1.0e-9 {
            (aus[i].von, aus[i].bis) = (von, bis);
        }
    }
    aus
}

/// Platz für ein neues Band an der Stelle `x` (Oktaven): Grenzen des neuen Bands, wenn `x` in
/// einer Lücke liegt, die breit genug ist.
pub fn luecke_bei(l: &[Lage], x: f64, breite: f64) -> Option<(f64, f64)> {
    if l.iter().any(|b| x > b.von + GLEICH_OKT && x < b.bis - GLEICH_OKT) {
        return None;
    }
    let lo = l.iter().filter(|b| b.bis <= x + GLEICH_OKT).map(|b| b.bis).fold(unten(), f64::max);
    let hi = l.iter().filter(|b| b.von >= x - GLEICH_OKT).map(|b| b.von).fold(oben(), f64::min);
    if hi - lo < MIN_OKT {
        return None;
    }
    let breite = breite.max(MIN_OKT);
    let mut von = (x - 0.5 * breite).max(lo);
    let mut bis = (x + 0.5 * breite).min(hi);
    if bis - von < breite {
        // an einer Seite angestoßen: zur anderen hin auf die volle Breite, soweit die Lücke reicht
        if von <= lo {
            bis = (von + breite).min(hi);
        } else {
            von = (bis - breite).max(lo);
        }
    }
    // keine unbrauchbar schmalen Reste neben dem neuen Band
    if von - lo < REST_OKT {
        von = lo;
    }
    if hi - bis < REST_OKT {
        bis = hi;
    }
    Some((von, bis))
}

/// Wie viel ein Band abgeben kann, ohne unter die Mindestbreite zu fallen.
fn frei(b: &Lage) -> f64 {
    (b.breite() - MIN_OKT).max(0.0)
}

/// „Teilen“ an der gemeinsamen Grenze von Band `i` und dem nächsten: Ein neues Band entsteht
/// dazwischen und nimmt sich von beiden Nachbarn ein Stück. Liefert die neue Liste (die
/// Nachbarn sind schmaler) und die Grenzen des neuen Bands.
pub fn teilen_zwischen(l: &[Lage], i: usize) -> Option<(Vec<Lage>, (f64, f64))> {
    if !geteilt(l, i) {
        return None;
    }
    let (fa, fb) = (frei(&l[i]), frei(&l[i + 1]));
    if fa + fb < MIN_OKT {
        return None;
    }
    let mut wa = (l[i].breite() / 3.0).min(1.0).min(fa);
    let mut wb = (l[i + 1].breite() / 3.0).min(1.0).min(fb);
    let fehlt = MIN_OKT - (wa + wb);
    if fehlt > 0.0 {
        let (ra, rb) = (fa - wa, fb - wb);
        let summe = (ra + rb).max(1.0e-12);
        wa += fehlt * ra / summe;
        wb += fehlt * rb / summe;
    }
    let x = l[i].bis;
    let mut aus = l.to_vec();
    aus[i].bis = x - wa;
    aus[i + 1].von = x + wb;
    Some((aus, (x - wa, x + wb)))
}

/// Band `i` an der Stelle `x` in zwei teilen: Es behält den unteren Teil, das neue Band bekommt
/// den oberen. Geht nur, wenn beide Teile die Mindestbreite haben.
pub fn teilen_in(l: &[Lage], i: usize, x: f64) -> Option<(Vec<Lage>, (f64, f64))> {
    let b = *l.get(i)?;
    if b.breite() < 2.0 * MIN_OKT {
        return None;
    }
    let x = x.clamp(b.von + MIN_OKT, b.bis - MIN_OKT);
    let mut aus = l.to_vec();
    aus[i].bis = x;
    Some((aus, (x, b.bis)))
}

/// „Lösen“ an der gemeinsamen Grenze von Band `i` und dem nächsten: Beide weichen etwas
/// zurück, dazwischen bleibt eine kleine Lücke.
pub fn loesen(l: &[Lage], i: usize) -> Option<Vec<Lage>> {
    if !geteilt(l, i) {
        return None;
    }
    let (fa, fb) = (frei(&l[i]), frei(&l[i + 1]));
    if fa + fb < LUECKE_OKT {
        return None;
    }
    let a = (0.5 * LUECKE_OKT).min(fa);
    let b = (LUECKE_OKT - a).min(fb);
    let a = (LUECKE_OKT - b).min(fa);
    let mut aus = l.to_vec();
    aus[i].bis -= a;
    aus[i + 1].von += b;
    Some(aus)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn okt(hz: f64) -> f64 {
        hz.log2()
    }

    fn l(v: &[(u8, f64, f64)]) -> Vec<Lage> {
        v.iter().map(|(p, a, b)| Lage { platz: *p, von: okt(*a), bis: okt(*b) }).collect()
    }

    fn gueltig(l: &[Lage]) {
        for (i, b) in l.iter().enumerate() {
            assert!(b.von >= unten() - 1e-9 && b.bis <= oben() + 1e-9, "außerhalb des Bereichs: {b:?}");
            assert!(b.breite() >= 0.8 - 1e-9, "zu schmal: {b:?}");
            if i > 0 {
                assert!(b.von >= l[i - 1].bis - 1e-9, "überlappt: {:?} und {b:?}", l[i - 1]);
            }
        }
    }

    #[test]
    fn lagen_aus_dem_modell() {
        let mut m = MbEinstellung::default();
        m.band_anlegen(2000.0, 8000.0);
        m.band_anlegen(100.0, 400.0);
        let v = lagen(&m);
        assert_eq!(v.iter().map(|x| x.platz).collect::<Vec<_>>(), [1, 0], "von unten nach oben");
        assert!((v[0].von - okt(100.0)).abs() < 1e-9 && (v[1].bis - okt(8000.0)).abs() < 1e-9);
        // Ränder genau, sonst vier Stellen
        assert_eq!(hz(unten()), 30.0);
        assert_eq!(hz(oben()), 30_000.0);
        assert_eq!(hz(okt(1234.56)), 1235.0);
        assert_eq!(hz(okt(87.654)), 87.65);
    }

    #[test]
    fn baender_ohne_platz_finden_und_einfuegen() {
        // Band 1 reicht bis ganz oben, Band 2 beginnt darin: Der Rechenkern lässt es weg
        let mut m = MbEinstellung::default();
        m.band_anlegen(1000.0, 30_000.0);
        m.band_anlegen(5000.0, 10_000.0);
        let da = lagen(&m);
        assert_eq!(da.iter().map(|x| x.platz).collect::<Vec<_>>(), [0], "nur Band 1 hat einen Platz");
        let ohne = ohne_platz(&m);
        assert_eq!(ohne.len(), 1);
        assert!(ohne[0].platz == 1 && (ohne[0].von - okt(5000.0)).abs() < 1e-9 && (ohne[0].bis - okt(10_000.0)).abs() < 1e-9);
        // Platz schaffen: Band 1 endet an der unteren Grenze von Band 2, darüber ist frei
        let v = einfuegen(&da, ohne[0]).unwrap();
        assert_eq!(v.iter().map(|x| x.platz).collect::<Vec<_>>(), [0, 1]);
        assert!(geteilt(&v, 0) && (v[0].bis - okt(5000.0)).abs() < 1e-9 && (v[1].bis - okt(10_000.0)).abs() < 1e-9);
        gueltig(&v);
        // zu nah am Anfang des unteren Bands: Es behält seine Mindestbreite, das neue rückt hinauf
        let eng = einfuegen(&da, Lage { platz: 1, von: okt(1100.0), bis: okt(4000.0) }).unwrap();
        assert!((eng[0].breite() - MIN_OKT).abs() < 1e-9 && geteilt(&eng, 0) && (eng[1].bis - okt(4000.0)).abs() < 1e-9);
        gueltig(&eng);
        // Bänder darüber werden gestaucht
        let oben_voll = l(&[(0, 100.0, 4000.0), (2, 4000.0, 30_000.0)]);
        let v = einfuegen(&oben_voll, Lage { platz: 1, von: okt(2000.0), bis: okt(8000.0) }).unwrap();
        assert_eq!(v.iter().map(|x| x.platz).collect::<Vec<_>>(), [0, 1, 2]);
        assert!((v[0].bis - okt(2000.0)).abs() < 1e-9 && (v[2].von - okt(8000.0)).abs() < 1e-9 && (v[2].bis - oben()).abs() < 1e-9);
        gueltig(&v);
        // kein Platz bis zum oberen Rand: nichts
        let voll = l(&[(0, 30.0, 9000.0), (2, 9000.0, 16_000.0), (3, 16_000.0, 30_000.0)]);
        assert!(einfuegen(&voll, Lage { platz: 1, von: okt(8900.0), bis: okt(20_000.0) }).is_none());
        // ohne Bänder ohne Platz ist die Liste leer
        let mut m = MbEinstellung::default();
        m.band_anlegen(100.0, 400.0);
        assert!(ohne_platz(&m).is_empty());
    }

    #[test]
    fn verschieben_rastet_staucht_und_schiebt() {
        let start = l(&[(0, 100.0, 400.0), (1, 800.0, 6400.0)]);
        let snap = 0.1;
        // frei bewegen
        let v = verschieben(&start, &[0], 0.5, snap);
        assert!((v[0].von - (okt(100.0) + 0.5)).abs() < 1e-9 && v[1] == start[1]);
        // kurz vor dem Nachbarn (Lücke 1 Oktave): rastet ein, beide teilen die Grenze
        for d in [0.93, 1.0, 1.07] {
            let v = verschieben(&start, &[0], d, snap);
            assert!(geteilt(&v, 0), "bei {d} nicht eingerastet: {v:?}");
            assert!((v[0].bis - okt(800.0)).abs() < 1e-9 && v[1] == start[1]);
        }
        // weiter: Der Nachbar wird gestaucht (seine obere Grenze bleibt) …
        let v = verschieben(&start, &[0], 1.6, snap);
        assert!(geteilt(&v, 0) && (v[1].bis - okt(6400.0)).abs() < 1e-9 && v[1].breite() < 3.0 - 0.4);
        gueltig(&v);
        // … bis zur Mindestbreite, dann mitgeschoben
        let v = verschieben(&start, &[0], 3.6, snap);
        assert!((v[1].breite() - MIN_OKT).abs() < 1e-9 && v[1].bis > okt(6400.0) + 0.1, "{v:?}");
        gueltig(&v);
        // am Rand ist Schluss: das geschobene Band steht in Mindestbreite am oberen Rand
        let v = verschieben(&start, &[0], 30.0, snap);
        assert!((v[1].bis - oben()).abs() < 1e-9 && (v[0].breite() - 2.0).abs() < 1e-9);
        gueltig(&v);
        // nach unten genauso (gespiegelt): Band 1 rastet an Band 0 ein
        let v = verschieben(&start, &[1], -1.02, snap);
        assert!(geteilt(&v, 0) && (v[1].von - okt(400.0)).abs() < 1e-9 && (v[1].breite() - 3.0).abs() < 1e-9);
        // und am unteren Rand rastet das unterste Band ein
        let v = verschieben(&start, &[0], -(okt(100.0) - unten()) + 0.04, snap);
        assert!((v[0].von - unten()).abs() < 1e-9);
        // weg vom eingerasteten Nachbarn: Die Grenze löst sich, der Nachbar bleibt
        let eng = l(&[(0, 100.0, 400.0), (1, 400.0, 3200.0)]);
        let v = verschieben(&eng, &[1], 0.5, snap);
        assert!(!geteilt(&v, 0) && v[0] == eng[0]);
    }

    #[test]
    fn mehrere_gemeinsam_verschieben() {
        let start = l(&[(0, 100.0, 200.0), (1, 200.0, 400.0), (2, 1600.0, 6400.0)]);
        let v = verschieben(&start, &[0, 1], 1.0, 0.05);
        assert!(geteilt(&v, 0), "die beiden gewählten bleiben aneinander");
        assert!((v[0].von - okt(200.0)).abs() < 1e-9 && (v[1].bis - okt(800.0)).abs() < 1e-9 && v[2] == start[2]);
        gueltig(&v);
    }

    #[test]
    fn grenzen_ziehen() {
        let start = l(&[(0, 100.0, 400.0), (1, 800.0, 6400.0)]);
        // freie obere Grenze: folgt, rastet am Nachbarn ein, geht nicht darüber
        let v = grenze_ziehen(&start, 0, true, okt(600.0), 0.05);
        assert!((v[0].bis - okt(600.0)).abs() < 1e-9);
        let v = grenze_ziehen(&start, 0, true, okt(790.0), 0.05);
        assert!(geteilt(&v, 0));
        let v = grenze_ziehen(&start, 0, true, okt(2000.0), 0.05);
        assert!(geteilt(&v, 0) && v[1] == start[1]);
        // nicht schmaler als die Mindestbreite
        let v = grenze_ziehen(&start, 0, true, okt(110.0), 0.05);
        assert!((v[0].breite() - MIN_OKT).abs() < 1e-9);
        // untere Grenze des oberen Bands
        let v = grenze_ziehen(&start, 1, false, okt(1000.0), 0.05);
        assert!((v[1].von - okt(1000.0)).abs() < 1e-9 && (v[1].bis - okt(6400.0)).abs() < 1e-9);
        let v = grenze_ziehen(&start, 1, false, okt(405.0), 0.05);
        assert!(geteilt(&v, 0));
        // geteilte Grenze: beide Bänder folgen, jedes behält seine Mindestbreite
        let eng = l(&[(0, 100.0, 400.0), (1, 400.0, 3200.0)]);
        let v = grenze_ziehen(&eng, 0, true, okt(1000.0), 0.05);
        assert!(geteilt(&v, 0) && (v[0].bis - okt(1000.0)).abs() < 1e-9);
        let v = grenze_ziehen(&eng, 1, false, okt(20.0), 0.05);
        assert!(geteilt(&v, 0) && (v[0].breite() - MIN_OKT).abs() < 1e-9);
        gueltig(&v);
        // oberer Rand: rastet ein, das Band ist dann nach oben offen
        let v = grenze_ziehen(&start, 1, true, oben() - 0.03, 0.05);
        assert_eq!(hz(v[1].bis), 30_000.0);
    }

    #[test]
    fn breite_um_die_mitte() {
        let start = l(&[(0, 100.0, 400.0), (1, 800.0, 6400.0)]);
        let v = breite_aendern(&start, &[0], 0.25);
        assert!((v[0].breite() - 2.5).abs() < 1e-9 && (v[0].mitte() - start[0].mitte()).abs() < 1e-9);
        // schmaler bis zur Mindestbreite
        let v = breite_aendern(&start, &[0], -5.0);
        assert!((v[0].breite() - MIN_OKT).abs() < 1e-9);
        // breiter bis an den Nachbarn
        let v = breite_aendern(&start, &[0], 3.0);
        assert!(geteilt(&v, 0) && (v[0].von - unten()).abs() < 1e-9);
        gueltig(&v);
    }

    #[test]
    fn neues_band_in_der_luecke() {
        // leer: Standardbreite um die Stelle
        let (von, bis) = luecke_bei(&[], okt(1000.0), STANDARD_OKT).unwrap();
        assert!((von - okt(500.0)).abs() < 1e-9 && (bis - okt(2000.0)).abs() < 1e-9);
        // am Rand: volle Breite, aber nicht über den Rand
        let (von, bis) = luecke_bei(&[], okt(35.0), STANDARD_OKT).unwrap();
        assert!((von - unten()).abs() < 1e-9 && (bis - von - STANDARD_OKT).abs() < 1e-9);
        let start = l(&[(0, 100.0, 400.0), (1, 1600.0, 6400.0)]);
        // in einem Band: kein Platz
        assert!(luecke_bei(&start, okt(200.0), STANDARD_OKT).is_none());
        // Lücke von zwei Oktaven: Das neue Band füllt sie und teilt beide Grenzen
        let (von, bis) = luecke_bei(&start, okt(900.0), STANDARD_OKT).unwrap();
        assert!((von - okt(400.0)).abs() < 1e-9 && (bis - okt(1600.0)).abs() < 1e-9);
        // zu schmale Lücke
        let eng = l(&[(0, 100.0, 400.0), (1, 500.0, 6400.0)]);
        assert!(luecke_bei(&eng, okt(450.0), STANDARD_OKT).is_none());
        // über dem obersten Band
        let (von, bis) = luecke_bei(&start, okt(12_000.0), STANDARD_OKT).unwrap();
        assert!((von - okt(6400.0)).abs() < 1e-9 && (bis - oben()).abs() < 0.3, "{von} {bis}");
    }

    #[test]
    fn teilen_und_loesen() {
        let eng = l(&[(0, 100.0, 800.0), (1, 800.0, 6400.0)]);
        let (v, (von, bis)) = teilen_zwischen(&eng, 0).unwrap();
        assert!((v[0].bis - von).abs() < 1e-9 && (v[1].von - bis).abs() < 1e-9, "das neue Band liegt genau dazwischen");
        assert!(bis - von >= MIN_OKT - 1e-9 && von < okt(800.0) && bis > okt(800.0));
        gueltig(&v);
        // zwei Bänder in Mindestbreite: kein Platz zum Teilen
        let knapp = l(&[(0, 100.0, 175.0), (1, 175.0, 306.0)]);
        assert!(teilen_zwischen(&knapp, 0).is_none());
        // nur eines kann abgeben: Es gibt alles
        let schief = l(&[(0, 100.0, 175.0), (1, 175.0, 6400.0)]);
        let (v, (von, bis)) = teilen_zwischen(&schief, 0).unwrap();
        assert!((von - okt(175.0)).abs() < 0.01 && bis - von >= MIN_OKT - 1e-9);
        gueltig(&v);
        // nicht aneinander: nichts zu teilen
        assert!(teilen_zwischen(&l(&[(0, 100.0, 400.0), (1, 800.0, 6400.0)]), 0).is_none());
        // ein Band an einer Stelle teilen
        let eins = l(&[(0, 100.0, 6400.0)]);
        let (v, (von, bis)) = teilen_in(&eins, 0, okt(800.0)).unwrap();
        assert!((v[0].bis - okt(800.0)).abs() < 1e-9 && (von - okt(800.0)).abs() < 1e-9 && (bis - okt(6400.0)).abs() < 1e-9);
        assert!(teilen_in(&l(&[(0, 100.0, 250.0)]), 0, okt(150.0)).is_none());
        // lösen: kleine Lücke, beide geben die Hälfte
        let v = loesen(&eng, 0).unwrap();
        assert!(!geteilt(&v, 0) && (v[1].von - v[0].bis - LUECKE_OKT).abs() < 1e-9);
        assert!((okt(800.0) - v[0].bis - 0.5 * LUECKE_OKT).abs() < 1e-9);
        gueltig(&v);
        assert!(loesen(&knapp, 0).is_none());
    }
}
