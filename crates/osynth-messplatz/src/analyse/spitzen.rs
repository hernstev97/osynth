//! Verfahren 10: Sample-Spitze, True Peak nach ITU-R BS.1770 (Anhang 2, 4-fache Überabtastung
//! mit dem dort genannten Filter) und ein genauer Wert aus bandbegrenzter Interpolation.
use crate::aufnahme::{Aufnahme, Stereo};
use crate::db;
use crate::ergebnis::{KanalSpitze, Spitzen, SpitzenVerlauf, SpitzenWerte, Ueber, UeberStelle};
use std::f64::consts::PI;
use std::sync::OnceLock;

/// Koeffizienten des Interpolationsfilters aus ITU-R BS.1770-5, Anhang 2 (48 Werte, 4 Phasen
/// zu je 12). (B) Tabelle der Empfehlung.
pub const BS1770_PHASEN: [[f64; 12]; 4] = [
    [0.0017089843750, 0.0109863281250, -0.0196533203125, 0.0332031250000, -0.0594482421875, 0.1373291015625, 0.9721679687500, -0.1022949218750, 0.0476074218750, -0.0266113281250, 0.0148925781250, -0.0083007812500],
    [-0.0291748046875, 0.0292968750000, -0.0517578125000, 0.0891113281250, -0.1665039062500, 0.4650878906250, 0.7797851562500, -0.2003173828125, 0.1015625000000, -0.0582275390625, 0.0330810546875, -0.0189208984375],
    [-0.0189208984375, 0.0330810546875, -0.0582275390625, 0.1015625000000, -0.2003173828125, 0.7797851562500, 0.4650878906250, -0.1665039062500, 0.0891113281250, -0.0517578125000, 0.0292968750000, -0.0291748046875],
    [-0.0083007812500, 0.0148925781250, -0.0266113281250, 0.0476074218750, -0.1022949218750, 0.9721679687500, 0.1373291015625, -0.0594482421875, 0.0332031250000, -0.0196533203125, 0.0109863281250, 0.0017089843750],
];
/// Mitte des 48-Punkte-Filters in Samples der 4-fachen Rate: Punkt m liegt bei (m − 23,5)/4.
pub const BS1770_MITTE: f64 = 23.5;

/// Grobe Suche: Kaiser-Spaltfunktion mit dieser halben Breite (in Samples) und diesem Beta,
/// auf dem 8-fachen Raster.
pub const SUCH_HALB: usize = 32;
pub const SUCH_BETA: f64 = 10.0;
pub const SUCH_FAKTOR: usize = 8;
/// Verfeinerung: halbe Breite und Beta des Kerns, Teilung des feinen Rasters je Sample.
pub const FEIN_HALB: usize = 4096;
pub const FEIN_BETA: f64 = 12.0;
pub const FEIN_TEILE: usize = 64;
/// Verfeinert werden die höchsten Stellen der groben Suche: ab diesem Anteil des Höchstwerts,
/// höchstens so viele.
pub const KANDIDATEN_AB: f64 = 0.9;
pub const KANDIDATEN_MAX: usize = 1024;
/// So viele der höchsten verfeinerten Stellen werden zum Schluss ohne Fenster nachgerechnet.
pub const SHANNON_STELLEN: usize = 8;
/// Verfeinerung: so oft darf der Ausschnitt dem Anstieg nachrücken.
pub const NACHRUECKEN_MAX: usize = 8;
/// So viele Stellen über dem Deckel nennt das Ergebnis.
const STELLEN_MAX: usize = 32;

/// Modifizierte Bessel-Funktion I0 als Reihe Σ ((x/2)^k / k!)².
pub fn bessel_i0(x: f64) -> f64 {
    let viertel = x * x / 4.0;
    let (mut summe, mut glied) = (1.0f64, 1.0f64);
    for k in 1..500 {
        glied *= viertel / (k as f64 * k as f64);
        summe += glied;
        if glied < summe * 1e-17 {
            break;
        }
    }
    summe
}

/// Kern der bandbegrenzten Interpolation: si(t) · Kaiser-Fenster über |t| < `halb`.
pub fn kern(t: f64, halb: usize, beta: f64) -> f64 {
    kern_mit(t, halb, beta, bessel_i0(beta))
}

/// Wie [`kern`], mit schon ausgerechnetem I0(beta).
fn kern_mit(t: f64, halb: usize, beta: f64, i0_beta: f64) -> f64 {
    let u = t / halb as f64;
    if u.abs() >= 1.0 {
        return 0.0;
    }
    let si = if t == 0.0 { 1.0 } else { (PI * t).sin() / (PI * t) };
    si * bessel_i0(beta * (1.0 - u * u).sqrt()) / i0_beta
}

/// 4-fach überabgetastetes Signal nach BS.1770: y4[4n + p] = Σ_j c[p][j] · x[n − j] für
/// n = 0 … N + 11 (x außerhalb 0). Länge 4 · (N + 12).
pub fn bs1770_ueberabtasten(x: &[f32]) -> Vec<f64> {
    let n_ein = x.len();
    let mut y = Vec::with_capacity(4 * (n_ein + 12));
    for n in 0..n_ein + 12 {
        for phase in &BS1770_PHASEN {
            let mut summe = 0.0f64;
            for (j, c) in phase.iter().enumerate() {
                if n >= j && n - j < n_ein {
                    summe += c * x[n - j] as f64;
                }
            }
            y.push(summe);
        }
    }
    y
}

/// Größter Betrag und seine Lage (erste bei Gleichstand).
fn groesster(werte: impl Iterator<Item = f64>) -> (f64, usize) {
    let (mut wert, mut lage) = (0.0f64, 0usize);
    for (i, v) in werte.enumerate() {
        if v.abs() > wert {
            wert = v.abs();
            lage = i;
        }
    }
    (wert, lage)
}

/// True Peak nach BS.1770 eines Kanals: linearer Höchstwert des 4-fach überabgetasteten Signals.
pub fn bs1770_true_peak(x: &[f32]) -> f64 {
    groesster(bs1770_ueberabtasten(x).into_iter()).0
}

/// Tabellen der Kerne: Suchkern je Phase des 8-fachen Rasters, Feinkern je Bruchteil 1/64.
struct Kerne {
    /// such[p][i] = kern(p/8 + i − SUCH_HALB) für i = 0 … 2·SUCH_HALB − 1
    such: Vec<Vec<f64>>,
    /// fein[f][i] = kern(f/64 + i − FEIN_HALB) für i = 0 … 2·FEIN_HALB − 1
    fein: Vec<Vec<f64>>,
}

fn kerne() -> &'static Kerne {
    static K: OnceLock<Kerne> = OnceLock::new();
    K.get_or_init(|| {
        let tabelle = |teile: usize, halb: usize, beta: f64| -> Vec<Vec<f64>> {
            let i0_beta = bessel_i0(beta);
            (0..teile).map(|f| (0..2 * halb).map(|i| kern_mit(f as f64 / teile as f64 + i as f64 - halb as f64, halb, beta, i0_beta)).collect()).collect()
        };
        Kerne { such: tabelle(SUCH_FAKTOR, SUCH_HALB, SUCH_BETA), fein: tabelle(FEIN_TEILE, FEIN_HALB, FEIN_BETA) }
    })
}

/// Wert der bandbegrenzten Interpolation an der Stelle q/64 Samples (q darf negativ sein):
/// Σ_n x[n] · kern(q/64 − n) mit dem Feinkern.
fn fein_wert(x: &[f32], q: i64) -> f64 {
    let teile = FEIN_TEILE as i64;
    let ganz = q.div_euclid(teile);
    let bruch = q.rem_euclid(teile) as usize;
    let k = &kerne().fein[bruch];
    // t − n = bruch/64 + (ganz − n); Tabellenindex i = ganz − n + FEIN_HALB
    let halb = FEIN_HALB as i64;
    let n_von = (ganz - halb + 1).max(0);
    let n_bis = (ganz + halb).min(x.len() as i64 - 1);
    let mut summe = 0.0f64;
    let mut n = n_von;
    while n <= n_bis {
        summe += x[n as usize] as f64 * k[(ganz - n + halb) as usize];
        n += 1;
    }
    summe
}

/// Wert der idealen bandbegrenzten Interpolation (Whittaker-Shannon) eines endlichen Signals
/// an der Stelle `t` (in Samples): Σ x[n] · si(t − n) über alle Samples, ohne Fenster.
/// Gerechnet als sin(πt)/π · Σ (−1)^n · x[n] / (t − n); auf einem Sample ist es das Sample.
pub fn shannon(x: &[f32], t: f64) -> f64 {
    if t == t.floor() {
        return if t >= 0.0 && (t as usize) < x.len() { x[t as usize] as f64 } else { 0.0 };
    }
    let mut summe = 0.0f64;
    for (n, v) in x.iter().enumerate() {
        if *v != 0.0 {
            let glied = *v as f64 / (t - n as f64);
            summe += if n % 2 == 0 { glied } else { -glied };
        }
    }
    (PI * t).sin() / PI * summe
}

/// Höchster Betrag einer Funktion auf dem Raster q/64 in der Nähe von `q0`: Ausschnitt von
/// ±`weite` Punkten; liegt der höchste am Rand, rückt der Ausschnitt nach (höchstens
/// [`NACHRUECKEN_MAX`]-mal). Dann Parabel durch den höchsten Punkt und seine Nachbarn.
/// Liefert (Wert, Lage in 1/64 Samples).
fn gipfel(f: impl Fn(i64) -> f64, mut q0: i64, weite: i64) -> (f64, f64) {
    let (mut wert, mut lage) = (0.0f64, q0 as f64);
    for _ in 0..=NACHRUECKEN_MAX {
        let werte: Vec<f64> = (-weite..=weite).map(|j| f(q0 + j).abs()).collect();
        let (v, i) = groesster(werte.iter().copied());
        (wert, lage) = (v, (q0 + i as i64 - weite) as f64);
        if i == 0 || i + 1 == werte.len() {
            q0 += i as i64 - weite;
            continue;
        }
        let (a, b, c) = (werte[i - 1], werte[i], werte[i + 1]);
        let nenner = a - 2.0 * b + c;
        if nenner < 0.0 {
            let p = 0.5 * (a - c) / nenner;
            wert = b - 0.25 * (a - c) * p;
            lage += p;
        }
        break;
    }
    (wert, lage)
}

/// Genauer True Peak eines Kanals in drei Schritten: grobe Suche auf dem 8-fachen Raster,
/// Verfeinerung der höchsten Stellen mit dem langen Fensterkern, zum Schluss die höchsten
/// [`SHANNON_STELLEN`] davon mit der Interpolation ohne Fenster ([`shannon`]).
/// (linearer Wert, Lage in Samples, verfeinerte Stellen,
/// Obergrenze erreicht).
pub fn genau(x: &[f32]) -> (f64, f64, u32, bool) {
    let n_ein = x.len() as i64;
    let k = kerne();
    let (faktor, halb) = (SUCH_FAKTOR as i64, SUCH_HALB as i64);
    // Grobe Suche auf dem 8-fachen Raster über die Zeiten −halb … N + halb (in Samples).
    let punkte = ((n_ein + 2 * halb) * faktor) as usize;
    let mut grob = vec![0.0f64; punkte];
    for (m, platz) in grob.iter_mut().enumerate() {
        let (ganz, phase) = ((m as i64).div_euclid(faktor) - halb, (m as i64).rem_euclid(faktor) as usize);
        let tab = &k.such[phase];
        // Zeit = ganz + phase/8; t − n = phase/8 + (ganz − n); Tabellenindex i = ganz − n + halb
        let n_von = (ganz - halb + 1).max(0);
        let n_bis = (ganz + halb).min(n_ein - 1);
        let mut summe = 0.0f64;
        let mut n = n_von;
        while n <= n_bis {
            summe += x[n as usize] as f64 * tab[(ganz - n + halb) as usize];
            n += 1;
        }
        *platz = summe.abs();
    }
    let (hoechst, lage_hoechst) = groesster(grob.iter().copied());
    if hoechst <= 0.0 {
        return (0.0, 0.0, 0, false);
    }
    // Stellen: örtliche Höchstwerte ab dem Anteil KANDIDATEN_AB, die höchsten zuerst
    let schwelle = KANDIDATEN_AB * hoechst;
    let mut stellen: Vec<usize> = (0..punkte).filter(|&m| grob[m] >= schwelle && (m == 0 || grob[m] > grob[m - 1]) && (m + 1 == punkte || grob[m] >= grob[m + 1])).collect();
    stellen.sort_by(|a, b| grob[*b].total_cmp(&grob[*a]).then(a.cmp(b)));
    let begrenzt = stellen.len() > KANDIDATEN_MAX;
    stellen.truncate(KANDIDATEN_MAX);
    let schritt = (FEIN_TEILE / SUCH_FAKTOR) as i64; // feine Punkte je grobem Punkt
    // Schritt 2: jede Stelle mit dem Fensterkern verfeinern
    let mut fein: Vec<(f64, f64)> = stellen.iter().map(|&m| gipfel(|q| fein_wert(x, q), (m as i64 - halb * faktor) * schritt, schritt)).collect();
    fein.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));
    // Schritt 3: die höchsten ohne Fenster nachrechnen
    let (mut bester, mut beste_lage) = (hoechst, lage_hoechst as f64 / faktor as f64 - halb as f64);
    for &(_, lage) in fein.iter().take(SHANNON_STELLEN) {
        let (wert, q) = gipfel(|q| shannon(x, q as f64 / FEIN_TEILE as f64), crate::runden(lage) as i64, 4);
        if wert > bester {
            bester = wert;
            beste_lage = q / FEIN_TEILE as f64;
        }
    }
    (bester, beste_lage, stellen.len() as u32, begrenzt)
}

fn kanal(x: &[f32], y4: &[f64], fs: f64) -> KanalSpitze {
    let (sample, sample_lage) = groesster(x.iter().map(|v| *v as f64));
    let (tp, tp_lage) = groesster(y4.iter().copied());
    let (g, g_lage, kandidaten, begrenzt) = genau(x);
    KanalSpitze {
        sample_dbfs: db(sample),
        sample_lage_s: sample_lage as f64 / fs,
        true_peak_dbtp: db(tp),
        true_peak_lage_s: (tp_lage as f64 - BS1770_MITTE) / 4.0 / fs,
        genau_dbtp: db(g),
        genau_lage_s: g_lage / fs,
        kandidaten,
        begrenzt,
    }
}

fn gesamt(k: &[KanalSpitze]) -> SpitzenWerte {
    let max = |f: fn(&KanalSpitze) -> f64| k.iter().map(f).fold(crate::DB_BODEN, f64::max);
    SpitzenWerte { sample_dbfs: max(|k| k.sample_dbfs), true_peak_dbtp: max(|k| k.true_peak_dbtp), genau_dbtp: max(|k| k.genau_dbtp) }
}

/// True Peak (BS.1770) je Block von fs/50 Samples: Höchstwert beider Kanäle in dBTP.
fn verlauf(y4: &[Vec<f64>; 2], block: usize) -> Vec<f64> {
    let je = 4 * block.max(1);
    let laenge = y4[0].len();
    (0..laenge.div_ceil(je)).map(|b| db(y4.iter().flat_map(|k| k[b * je..((b + 1) * je).min(laenge)].iter()).fold(0.0f64, |a, v| a.max(v.abs())))).collect()
}

/// Stellen eines Kanals, an denen |y4| über `grenze` liegt; Läufe mit höchstens `luecke`
/// Punkten Abstand zählen als eine Stelle. Liefert (erster Punkt, letzter Punkt, Höchstwert).
fn stellen_ueber(y4: &[f64], grenze: f64, luecke: usize) -> Vec<(usize, usize, f64)> {
    let mut aus: Vec<(usize, usize, f64)> = Vec::new();
    for (m, v) in y4.iter().enumerate() {
        if v.abs() > grenze {
            match aus.last_mut() {
                Some(l) if m - l.1 - 1 <= luecke => {
                    l.1 = m;
                    l.2 = l.2.max(v.abs());
                }
                _ => aus.push((m, m, v.abs())),
            }
        }
    }
    aus
}

pub(super) fn auswerten(aufnahme: &Aufnahme, deckel_dbtp: Option<f64>) -> Spitzen {
    let fs_u = aufnahme.fall.abtastrate as usize;
    let fs = fs_u as f64;
    let seite = |s: &Stereo| -> ([Vec<f64>; 2], Vec<KanalSpitze>) {
        let y4 = [bs1770_ueberabtasten(&s.l), bs1770_ueberabtasten(&s.r)];
        let k = vec![kanal(&s.l, &y4[0], fs), kanal(&s.r, &y4[1], fs)];
        (y4, k)
    };
    let (y4_ein, ein) = seite(&aufnahme.stimulus);
    let (y4_aus, aus) = seite(&aufnahme.antwort);
    let block = fs_u / 50;
    let v_ein = verlauf(&y4_ein, block);
    let v_aus = verlauf(&y4_aus, block);
    let (ein_gesamt, aus_gesamt) = (gesamt(&ein), gesamt(&aus));
    let ueber = deckel_dbtp.map(|deckel| {
        let grenze = 10f64.powf(deckel / 20.0);
        let luecke = 4 * (fs_u / 1000);
        let mut alle: Vec<(usize, u32, usize, f64)> = Vec::new();
        for (c, y) in y4_aus.iter().enumerate() {
            alle.extend(stellen_ueber(y, grenze, luecke).into_iter().map(|(von, bis, spitze)| (von, c as u32, bis, spitze)));
        }
        alle.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        let dauer = |von: usize, bis: usize| (bis - von + 1) as f64 / (4.0 * fs);
        Ueber {
            ueberschreitung_db: aus_gesamt.true_peak_dbtp - deckel,
            ueberschreitung_genau_db: aus_gesamt.genau_dbtp - deckel,
            anzahl: alle.len() as u32,
            dauer_s: alle.iter().map(|s| dauer(s.0, s.2)).sum(),
            stellen: alle.iter().take(STELLEN_MAX).map(|&(von, c, bis, spitze)| UeberStelle { kanal: c, zeit_s: (von as f64 - BS1770_MITTE) / 4.0 / fs, dauer_s: dauer(von, bis), spitze_dbtp: db(spitze) }).collect(),
        }
    });
    Spitzen {
        ein,
        aus,
        ein_gesamt,
        aus_gesamt,
        deckel_dbtp,
        ueber,
        verlauf: SpitzenVerlauf { zeit_s: (0..v_aus.len()).map(|b| (b * block.max(1)) as f64 / fs).collect(), ein_dbtp: v_ein, aus_dbtp: v_aus },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bessel_und_kern() {
        // I0(0) = 1, I0(1) = 1,2660658777520084 (Abramowitz/Stegun)
        assert_eq!(bessel_i0(0.0), 1.0);
        assert!((bessel_i0(1.0) - 1.266_065_877_752_008_4).abs() < 1e-15);
        assert!((bessel_i0(12.0) - 18_948.925_349_296_31).abs() / 18_948.9 < 1e-13);
        // Der Kern trifft die Samples: 1 bei 0, 0 an allen anderen ganzen Stellen
        assert_eq!(kern(0.0, 16, 9.0), 1.0);
        for n in 1..16 {
            assert!(kern(n as f64, 16, 9.0).abs() < 1e-15);
        }
        assert_eq!(kern(16.0, 16, 9.0), 0.0);
    }

    #[test]
    fn bs1770_filter_ist_symmetrisch_und_hat_verstaerkung_eins() {
        for p in 0..4 {
            for j in 0..12 {
                assert_eq!(BS1770_PHASEN[p][j], BS1770_PHASEN[3 - p][11 - j]);
            }
            // Gleichanteil je Phase nahe 1 (die Tabelle der Empfehlung hat 1,0016 und 0,9730)
            let summe: f64 = BS1770_PHASEN[p].iter().sum();
            assert!((summe - 1.0).abs() < 0.03, "Phase {p}: {summe}");
        }
    }

    #[test]
    fn sinus_fs_viertel_45_grad() {
        // Samples liegen bei ±A/√2, der wahre Höchstwert ist A.
        let a = 0.5f64;
        let n = 4000usize;
        let x: Vec<f32> = (0..n)
            .map(|i| {
                let blende = (i.min(n - 1 - i) as f64 / 480.0).min(1.0);
                let glatt = 0.5 * (1.0 - (PI * blende).cos());
                (a * glatt * (PI / 2.0 * i as f64 + PI / 4.0).sin()) as f32
            })
            .collect();
        let sample = x.iter().fold(0.0f32, |m, v| m.max(v.abs())) as f64;
        assert!((db(sample) - (db(a) - 3.0103)).abs() < 1e-3);
        let (g, _, _, _) = genau(&x);
        assert!((db(g) - db(a)).abs() < 1e-4, "genau {} dB gegen {} dB", db(g), db(a));
        let tp = bs1770_true_peak(&x);
        assert!((db(tp) - db(a)).abs() < 0.1, "BS.1770 {} dB", db(tp));
    }
}
