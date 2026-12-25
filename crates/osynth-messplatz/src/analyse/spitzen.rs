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

/// Transponierte, vorwärts-indizierte BS.1770-Koeffizienten: `BS1770_TAPS[k][p] = BS1770_PHASEN[p][11 - k]`,
/// sodass alle 4 Phasen für ein Sample-Fenster `x[n-11..=n]` gleichzeitig in einem 4-Wide-Vektor laufen.
const BS1770_TAPS: [[f64; 4]; 12] = {
    let mut t = [[0.0f64; 4]; 12];
    let mut k = 0;
    while k < 12 {
        let mut p = 0;
        while p < 4 {
            t[k][p] = BS1770_PHASEN[p][11 - k];
            p += 1;
        }
        k += 1;
    }
    t
};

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
const SUCH_LAENGE: usize = 2 * SUCH_HALB;
const FEIN_LAENGE: usize = 2 * FEIN_HALB;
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

/// Sicherheitsabstand beim exakten Dreiecksungleichungs-Abschneiden.
const SCHWELLE_RAND: f64 = 1e-6;

/// Zerlegung des 8192-Tap-Feinkerns für die 17 Punkte um `q0` (`|dt| <= 0,125`):
/// - Innenbereich `n in [g0 - 512 .. g0 + 512)` (1024 Taps, L1-resident): direkt exakt.
/// - Äußerer Glattbereich `n in [g0 - 4080 .. g0 - 512)` und `[g0 + 512 .. g0 + 4080)` (2 * 3568 = 7136 Taps):
///   exakte Kubik-Basis (4 Vektoren) in `s = j / 8 in [-1, 1]` mit Fehler `0,25*(0,125/512)^4 < 9e-16`.
/// - Äußerste Randtaps `n in [g0 - 4096 .. g0 - 4080)` und `[g0 + 4080 ..= g0 + 4096]` (33 Taps): direkt exakt.
const FEIN_NAH_HALB: usize = 256;
const FEIN_RAND_AB: usize = 4080;
const FEIN_AUSSEN_HALB: usize = FEIN_RAND_AB - FEIN_NAH_HALB; // 3824 (Vielfaches von 16)
const FEIN_AUSSEN_LEN: usize = 2 * FEIN_AUSSEN_HALB; // 7648

/// Nahfeld-Halbbreite für die exakte Whittaker-Shannon-Aufspaltung:
/// Bei |dt| <= 4/64 = 0,0625 und |d| > 4096 ist der Rest der 4-Term-Taylor-Reihe
/// (0,0625/4096)^4 = 5,4e-20 < f64::EPSILON (exakt auf alle 53 Mantissenbits).
const SHANNON_NAH_HALB: i64 = 4096;
/// Blockgröße und Fernfeld-Abstand der Multipol-Entwicklung (|15,5/16384|^6 = 7,2e-19 < eps).
const SHANNON_BLOCK: usize = 32;
const SHANNON_FERN_AB: f64 = 16_384.0;
const SHANNON_MULTIPOL_AB: usize = 32_768;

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

/// Glatter Teil des Feinkerns ohne den Faktor `sin(π(f0/64 + dt))`:
/// `(-1)^m · Kaiser(u / FEIN_HALB; FEIN_BETA) / (π · u)` mit `u = f0/64 + dt - m`.
fn fein_huelle(u: f64, m: i64, i0_beta: f64) -> f64 {
    let r = u / FEIN_HALB as f64;
    if r.abs() >= 1.0 {
        return 0.0;
    }
    let sign = if (m & 1) == 0 { 1.0 } else { -1.0 };
    sign * bessel_i0(FEIN_BETA * (1.0 - r * r).sqrt()) / (i0_beta * PI * u)
}

#[inline]
fn bs1770_rand(x: &[f32], n: usize) -> [f64; 4] {
    let n_ein = x.len();
    let mut out = [0.0f64; 4];
    for (p, phase) in BS1770_PHASEN.iter().enumerate() {
        let mut summe = 0.0f64;
        for (j, &c) in phase.iter().enumerate() {
            if n >= j && n - j < n_ein {
                summe += c * x[n - j] as f64;
            }
        }
        out[p] = summe;
    }
    out
}

/// Berechnet BS.1770-Ausgabepunkte für einen inneren Bereich `n_von..n_bis` (`11 <= n_von <= n_bis <= x.len()`)
/// direkt in `dst[0 .. 4*(n_bis - n_von)]` und liefert den größten Betrag in diesem Bereich.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn bs1770_bereich_avx2(x: &[f32], n_von: usize, n_bis: usize, dst: &mut [f64]) -> f64 {
    use std::arch::x86_64::*;
    let mut taps = [_mm256_setzero_pd(); 12];
    for k in 0..12 {
        taps[k] = unsafe { _mm256_loadu_pd(BS1770_TAPS[k].as_ptr()) };
    }
    let sign_mask = _mm256_set1_pd(-0.0);
    let mut vmax = _mm256_setzero_pd();
    let x_ptr = x.as_ptr();
    let y_ptr = dst.as_mut_ptr();
    for (i, n) in (n_von..n_bis).enumerate() {
        let base = unsafe { x_ptr.add(n - 11) };
        let mut acc = _mm256_mul_pd(_mm256_set1_pd(unsafe { *base } as f64), taps[0]);
        for k in 1..12 {
            let xv = _mm256_set1_pd(unsafe { *base.add(k) } as f64);
            acc = _mm256_fmadd_pd(xv, taps[k], acc);
        }
        vmax = _mm256_max_pd(vmax, _mm256_andnot_pd(sign_mask, acc));
        unsafe { _mm256_storeu_pd(y_ptr.add(4 * i), acc) };
    }
    let mut lanes = [0.0f64; 4];
    unsafe { _mm256_storeu_pd(lanes.as_mut_ptr(), vmax) };
    lanes[0].max(lanes[1]).max(lanes[2]).max(lanes[3])
}

fn bs1770_bereich_skalar(x: &[f32], n_von: usize, n_bis: usize, dst: &mut [f64]) -> f64 {
    let mut best = 0.0f64;
    for (i, n) in (n_von..n_bis).enumerate() {
        let w = &x[n - 11..=n];
        let (mut a0, mut a1, mut a2, mut a3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for k in 0..12 {
            let xv = w[k] as f64;
            let t = BS1770_TAPS[k];
            a0 += xv * t[0];
            a1 += xv * t[1];
            a2 += xv * t[2];
            a3 += xv * t[3];
        }
        let d = &mut dst[4 * i..4 * i + 4];
        d[0] = a0;
        d[1] = a1;
        d[2] = a2;
        d[3] = a3;
        best = best.max(a0.abs()).max(a1.abs()).max(a2.abs()).max(a3.abs());
    }
    best
}

/// 4-fach überabgetastetes Signal nach BS.1770: y4[4n + p] = Σ_j c[p][j] · x[n − j] für
/// n = 0 … N + 11 (x außerhalb 0). Länge 4 · (N + 12).
pub fn bs1770_ueberabtasten(x: &[f32]) -> Vec<f64> {
    let n_ein = x.len();
    let total = n_ein + 12;
    let mut y = vec![0.0f64; 4 * total];

    let vor_ende = 11.min(total);
    for n in 0..vor_ende {
        y[4 * n..4 * n + 4].copy_from_slice(&bs1770_rand(x, n));
    }
    if n_ein > 11 {
        let dst = &mut y[4 * 11..4 * n_ein];
        #[cfg(target_arch = "x86_64")]
        {
            if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") {
                unsafe { bs1770_bereich_avx2(x, 11, n_ein, dst) };
            } else {
                bs1770_bereich_skalar(x, 11, n_ein, dst);
            }
        }
        #[cfg(not(target_arch = "x86_64"))]
        {
            bs1770_bereich_skalar(x, 11, n_ein, dst);
        }
    }
    let nach_ab = n_ein.max(vor_ende);
    for n in nach_ab..total {
        y[4 * n..4 * n + 4].copy_from_slice(&bs1770_rand(x, n));
    }
    y
}

/// Ergebnis der streaming-basierten BS.1770-Auswertung eines Kanals (ohne 4·N-f64-Puffer).
struct Bs1770Strom {
    tp: f64,
    tp_lage: usize,
    block_max: Vec<f64>,
    ueber: Vec<(usize, usize, f64)>,
}

/// Wertet BS.1770-True-Peak, Lage, Block-Maxima (für `verlauf`) und optional `stellen_ueber`
/// in einem einzigen block-ausgerichteten L1-Streaming-Durchlauf aus (0 MB Zwischenspeicher).
fn bs1770_analysieren(x: &[f32], block: usize, deckel: Option<(f64, usize)>) -> Bs1770Strom {
    let n_ein = x.len();
    let total = n_ein + 12;
    let laenge_y4 = 4 * total;
    let block_samples = block.max(1);
    let je = 4 * block_samples;
    let n_bloecke = laenge_y4.div_ceil(je);
    let mut block_max = vec![0.0f64; n_bloecke];
    let mut ueber: Vec<(usize, usize, f64)> = Vec::new();
    let mut tp = 0.0f64;
    let mut tp_lage = 0usize;

    #[cfg(target_arch = "x86_64")]
    let avx2 = std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma");
    #[cfg(not(target_arch = "x86_64"))]
    let avx2 = false;

    let chunk_cap = block_samples.clamp(16, 2048);
    let mut buf = vec![0.0f64; 4 * chunk_cap];

    let scan_rand = |start_m: usize,
                     slice: &[f64],
                     block_max: &mut [f64],
                     tp: &mut f64,
                     tp_lage: &mut usize,
                     ueber: &mut Vec<(usize, usize, f64)>| {
        for (j, &v) in slice.iter().enumerate() {
            let m = start_m + j;
            let a = v.abs();
            let b = m / je;
            if a > block_max[b] {
                block_max[b] = a;
            }
            if a > *tp {
                *tp = a;
                *tp_lage = m;
            }
            if let Some((grenze, luecke)) = deckel
                && a > grenze
            {
                match ueber.last_mut() {
                    Some(l) if m - l.1 - 1 <= luecke => {
                        l.1 = m;
                        if a > l.2 {
                            l.2 = a;
                        }
                    }
                    _ => ueber.push((m, m, a)),
                }
            }
        }
    };

    // Vorlauf (n = 0 .. 11.min(total))
    let vor_ende = 11.min(total);
    for n in 0..vor_ende {
        buf[4 * n..4 * n + 4].copy_from_slice(&bs1770_rand(x, n));
    }
    if vor_ende > 0 {
        scan_rand(0, &buf[..4 * vor_ende], &mut block_max, &mut tp, &mut tp_lage, &mut ueber);
    }

    // Innerer Bereich: genau an `block_samples`-Grenzen ausgerichtet, sodass jeder Chunk in
    // genau einem `verlauf`-Block liegt. Dadurch entfällt der skalare Scan immer dann, wenn
    // `chunk_max` weder `tp` noch `grenze` übersteigt (~99 % der Blöcke!).
    let mut n = 11usize;
    while n < n_ein {
        let b = n / block_samples;
        let block_ende = (b + 1) * block_samples;
        let bis = (n + chunk_cap).min(block_ende).min(n_ein);
        let cnt = bis - n;
        let slice = &mut buf[..4 * cnt];
        let cmax = {
            #[cfg(target_arch = "x86_64")]
            {
                if avx2 {
                    unsafe { bs1770_bereich_avx2(x, n, bis, slice) }
                } else {
                    bs1770_bereich_skalar(x, n, bis, slice)
                }
            }
            #[cfg(not(target_arch = "x86_64"))]
            {
                bs1770_bereich_skalar(x, n, bis, slice)
            }
        };
        if cmax > block_max[b] {
            block_max[b] = cmax;
        }
        let need_tp = cmax > tp;
        let need_ueber = deckel.is_some_and(|(grenze, _)| cmax > grenze);
        if need_tp || need_ueber {
            let start_m = 4 * n;
            if let Some((grenze, luecke)) = deckel.filter(|_| need_ueber) {
                for (j, &v) in slice.iter().enumerate() {
                    let a = v.abs();
                    let m = start_m + j;
                    if a > tp {
                        tp = a;
                        tp_lage = m;
                    }
                    if a > grenze {
                        match ueber.last_mut() {
                            Some(l) if m - l.1 - 1 <= luecke => {
                                l.1 = m;
                                if a > l.2 {
                                    l.2 = a;
                                }
                            }
                            _ => ueber.push((m, m, a)),
                        }
                    }
                }
            } else {
                for (j, &v) in slice.iter().enumerate() {
                    let a = v.abs();
                    if a > tp {
                        tp = a;
                        tp_lage = start_m + j;
                    }
                }
            }
        }
        n = bis;
    }

    // Nachlauf (n = n_ein.max(vor_ende) .. total)
    let nach_ab = n_ein.max(vor_ende);
    let nach_cnt = total - nach_ab;
    for i in 0..nach_cnt {
        buf[4 * i..4 * i + 4].copy_from_slice(&bs1770_rand(x, nach_ab + i));
    }
    if nach_cnt > 0 {
        scan_rand(4 * nach_ab, &buf[..4 * nach_cnt], &mut block_max, &mut tp, &mut tp_lage, &mut ueber);
    }

    Bs1770Strom { tp, tp_lage, block_max, ueber }
}

/// Größter Betrag und seine Lage (erste bei Gleichstand).
fn groesster(werte: impl Iterator<Item = f64>) -> (f64, usize) {
    let (mut wert, mut lage) = (0.0f64, 0usize);
    for (i, v) in werte.enumerate() {
        let a = v.abs();
        if a > wert {
            wert = a;
            lage = i;
        }
    }
    (wert, lage)
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn bs1770_max_innen_avx2(x: &[f32]) -> f64 {
    use std::arch::x86_64::*;
    let n_ein = x.len();
    let mut taps = [_mm256_setzero_pd(); 12];
    for k in 0..12 {
        taps[k] = unsafe { _mm256_loadu_pd(BS1770_TAPS[k].as_ptr()) };
    }
    let sign_mask = _mm256_set1_pd(-0.0);
    let mut vmax = _mm256_setzero_pd();
    let x_ptr = x.as_ptr();
    for n in 11..n_ein {
        let base = unsafe { x_ptr.add(n - 11) };
        let mut acc = _mm256_mul_pd(_mm256_set1_pd(unsafe { *base } as f64), taps[0]);
        for k in 1..12 {
            let xv = _mm256_set1_pd(unsafe { *base.add(k) } as f64);
            acc = _mm256_fmadd_pd(xv, taps[k], acc);
        }
        vmax = _mm256_max_pd(vmax, _mm256_andnot_pd(sign_mask, acc));
    }
    let mut lanes = [0.0f64; 4];
    unsafe { _mm256_storeu_pd(lanes.as_mut_ptr(), vmax) };
    lanes[0].max(lanes[1]).max(lanes[2]).max(lanes[3])
}

/// True Peak nach BS.1770 eines Kanals: linearer Höchstwert des 4-fach überabgetasteten Signals.
/// Rechnet ohne Zwischenpuffer in O(1)-Speicher.
pub fn bs1770_true_peak(x: &[f32]) -> f64 {
    let n_ein = x.len();
    let total = n_ein + 12;
    let mut best = 0.0f64;
    let vor_ende = 11.min(total);
    for n in 0..vor_ende {
        for v in bs1770_rand(x, n) {
            best = best.max(v.abs());
        }
    }
    if n_ein > 11 {
        let innen = {
            #[cfg(target_arch = "x86_64")]
            {
                if std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma") {
                    unsafe { bs1770_max_innen_avx2(x) }
                } else {
                    bs1770_max_innen_skalar(x)
                }
            }
            #[cfg(not(target_arch = "x86_64"))]
            {
                bs1770_max_innen_skalar(x)
            }
        };
        best = best.max(innen);
    }
    let nach_ab = n_ein.max(vor_ende);
    for n in nach_ab..total {
        for v in bs1770_rand(x, n) {
            best = best.max(v.abs());
        }
    }
    best
}

fn bs1770_max_innen_skalar(x: &[f32]) -> f64 {
    let mut best = 0.0f64;
    for n in 11..x.len() {
        let w = &x[n - 11..=n];
        let (mut a0, mut a1, mut a2, mut a3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for k in 0..12 {
            let xv = w[k] as f64;
            let t = BS1770_TAPS[k];
            a0 += xv * t[0];
            a1 += xv * t[1];
            a2 += xv * t[2];
            a3 += xv * t[3];
        }
        best = best.max(a0.abs()).max(a1.abs()).max(a2.abs()).max(a3.abs());
    }
    best
}

/// Vorberechnete Kubik-Basis (c0..c3) für den äußeren glatten Teil von `fein` (`7136` Taps)
/// für einen festen Raster-Versatz `f0 = 8 * b` (`b = 0..8`).
struct FeinAussenBasis {
    c0: Vec<f64>,
    c1: Vec<f64>,
    c2: Vec<f64>,
    c3: Vec<f64>,
}

/// Vorwärts-indizierte Tabellen der Kerne.
struct Kerne {
    /// Transponierte Such-Koeffizienten `such_t[j][p] = kern(p/8 + (63 − j) − 32)` für `j = 0..64`,
    /// sodass alle 7 Phasen eines Taps in einer einzigen 64-Byte-Cachezeile liegen.
    such_t: [[f64; SUCH_FAKTOR]; SUCH_LAENGE],
    such_l1_max: f64,
    such_l1_outer8: [f64; SUCH_FAKTOR],
    such_l1_outer16: [f64; SUCH_FAKTOR],
    /// Vollständiger vorwärts-indizierter Feinkern `fein_rev[f][j]` (für Nachrücken bei `q0 & 7 != 0`).
    fein_rev: Vec<Vec<f64>>,
    /// Innenbereich (1024 Taps, L2-resident) für den schnellen Schritt-2-Pfad:
    /// `fein_nah[b][j_idx][k]` = exakter Feinkern an `n = g0 - 512 + k` (`k = 0..1024`).
    fein_nah: Vec<Vec<Vec<f64>>>,
    /// Randbereich (16 linke + 17 rechte Taps = 33 Taps) je `(b, j_idx)`.
    fein_rand: Vec<Vec<[f64; 33]>>,
    /// Äußerer glatter Bereich (`7136` Taps) als 4-Vektor-Kubik-Basis je `b = 0..8` (L2-resident: 228 KB/Bucket).
    fein_aussen: Vec<FeinAussenBasis>,
}

fn kerne() -> &'static Kerne {
    static K: OnceLock<Kerne> = OnceLock::new();
    K.get_or_init(|| {
        let i0_such = bessel_i0(SUCH_BETA);
        let mut such_t = [[0.0f64; SUCH_FAKTOR]; SUCH_LAENGE];
        let mut such_l1_max = 0.0f64;
        let mut such_l1_outer8 = [0.0f64; SUCH_FAKTOR];
        let mut such_l1_outer16 = [0.0f64; SUCH_FAKTOR];
        for p in 0..SUCH_FAKTOR {
            let mut l1_all = 0.0f64;
            let mut l1_o8 = 0.0f64;
            let mut l1_o16 = 0.0f64;
            for j in 0..SUCH_LAENGE {
                let i = SUCH_LAENGE - 1 - j;
                let v = kern_mit(p as f64 / SUCH_FAKTOR as f64 + i as f64 - SUCH_HALB as f64, SUCH_HALB, SUCH_BETA, i0_such);
                such_t[j][p] = v;
                let a = v.abs();
                l1_all += a;
                if !(28..36).contains(&j) {
                    l1_o8 += a;
                }
                if !(24..40).contains(&j) {
                    l1_o16 += a;
                }
            }
            if p > 0 {
                such_l1_max = such_l1_max.max(l1_all);
                such_l1_outer8[p] = l1_o8;
                such_l1_outer16[p] = l1_o16;
            }
        }

        // Feinkern mit Symmetrie `fein_rev[64 - f][j] = fein_rev[f][8191 - j]`.
        let i0_fein = bessel_i0(FEIN_BETA);
        let mut fein_rev = vec![Vec::new(); FEIN_TEILE];
        for f in 1..=(FEIN_TEILE / 2) {
            let mut tab = vec![0.0f64; FEIN_LAENGE];
            if f * 2 == FEIN_TEILE {
                for j in 0..FEIN_HALB {
                    let i = FEIN_LAENGE - 1 - j;
                    let v = kern_mit(0.5 + i as f64 - FEIN_HALB as f64, FEIN_HALB, FEIN_BETA, i0_fein);
                    tab[j] = v;
                    tab[FEIN_LAENGE - 1 - j] = v;
                }
                fein_rev[f] = tab;
            } else {
                let mut mirror = vec![0.0f64; FEIN_LAENGE];
                let frac = f as f64 / FEIN_TEILE as f64;
                for j in 0..FEIN_LAENGE {
                    let i = FEIN_LAENGE - 1 - j;
                    let v = kern_mit(frac + i as f64 - FEIN_HALB as f64, FEIN_HALB, FEIN_BETA, i0_fein);
                    tab[j] = v;
                    mirror[FEIN_LAENGE - 1 - j] = v;
                }
                fein_rev[f] = tab;
                fein_rev[FEIN_TEILE - f] = mirror;
            }
        }

        // Schnelle Schritt-2-Zerlegung für alle 8 Raster-Ausrichtungen `f0 = 8 * b` (b = 0..8)
        let mut fein_nah = Vec::with_capacity(SUCH_FAKTOR);
        let mut fein_rand = Vec::with_capacity(SUCH_FAKTOR);
        let mut fein_aussen = Vec::with_capacity(SUCH_FAKTOR);

        for b in 0..SUCH_FAKTOR {
            let f0 = (b * (FEIN_TEILE / SUCH_FAKTOR)) as i64;
            let f0_frac = f0 as f64 / FEIN_TEILE as f64;

            // Äußere Kubik-Basis über `m in [-4080..-512)` (3568) und `[512..4080)` (3568)
            // an den 4 symmetrischen Knoten `s in {-1, -0.5, +0.5, +1}` (`dt = s / 8`).
            let mut c0 = Vec::with_capacity(FEIN_AUSSEN_LEN);
            let mut c1 = Vec::with_capacity(FEIN_AUSSEN_LEN);
            let mut c2 = Vec::with_capacity(FEIN_AUSSEN_LEN);
            let mut c3 = Vec::with_capacity(FEIN_AUSSEN_LEN);
            let push_m = |m: i64, c0: &mut Vec<f64>, c1: &mut Vec<f64>, c2: &mut Vec<f64>, c3: &mut Vec<f64>| {
                let u0 = f0_frac - m as f64;
                let ym2 = fein_huelle(u0 - 0.125, m, i0_fein);
                let ym1 = fein_huelle(u0 - 0.0625, m, i0_fein);
                let yp1 = fein_huelle(u0 + 0.0625, m, i0_fein);
                let yp2 = fein_huelle(u0 + 0.125, m, i0_fein);
                let a1 = 0.5 * (yp1 + ym1);
                let a2 = 0.5 * (yp2 + ym2);
                let d1 = 0.5 * (yp1 - ym1);
                let d2 = 0.5 * (yp2 - ym2);
                c0.push((4.0 * a1 - a2) / 3.0);
                c2.push(4.0 * (a2 - a1) / 3.0);
                c1.push((8.0 * d1 - d2) / 3.0);
                c3.push((4.0 * d2 - 8.0 * d1) / 3.0);
            };
            for m in -(FEIN_RAND_AB as i64)..-(FEIN_NAH_HALB as i64) {
                push_m(m, &mut c0, &mut c1, &mut c2, &mut c3);
            }
            for m in (FEIN_NAH_HALB as i64)..(FEIN_RAND_AB as i64) {
                push_m(m, &mut c0, &mut c1, &mut c2, &mut c3);
            }
            fein_aussen.push(FeinAussenBasis { c0, c1, c2, c3 });

            // Exakte Nah- (1024) und Rand-Koeffizienten (16 + 17 = 33) für jeden der 17 Offsets j = -8..=8
            let mut nah_b = Vec::with_capacity(17);
            let mut rand_b = Vec::with_capacity(17);
            for j in -8i64..=8 {
                let q = f0 + j;
                if (q & 63) == 0 {
                    nah_b.push(Vec::new());
                    rand_b.push([0.0f64; 33]);
                    continue;
                }
                let dg = q >> 6; // -1 oder 0
                let bruch = (q & 63) as usize;
                let rev = &fein_rev[bruch];
                // Sample `n = g0 + m` hat in `fein_rev[bruch]` Index `m - (dg - 4095)`
                let coeff_at = |m: i64| -> f64 {
                    let idx = m - (dg - FEIN_HALB as i64 + 1);
                    if idx >= 0 && (idx as usize) < FEIN_LAENGE { rev[idx as usize] } else { 0.0 }
                };
                let mut nah = Vec::with_capacity(2 * FEIN_NAH_HALB);
                for m in -(FEIN_NAH_HALB as i64)..(FEIN_NAH_HALB as i64) {
                    nah.push(coeff_at(m));
                }
                let mut rand = [0.0f64; 33];
                for (i, m) in (-(FEIN_HALB as i64)..-(FEIN_RAND_AB as i64)).enumerate() {
                    rand[i] = coeff_at(m);
                }
                for (i, m) in ((FEIN_RAND_AB as i64)..=(FEIN_HALB as i64)).enumerate() {
                    rand[16 + i] = coeff_at(m);
                }
                nah_b.push(nah);
                rand_b.push(rand);
            }
            fein_nah.push(nah_b);
            fein_rand.push(rand_b);
        }

        Kerne { such_t, such_l1_max, such_l1_outer8, such_l1_outer16, fein_rev, fein_nah, fein_rand, fein_aussen }
    })
}

/// 4-Wege-Skalarprodukt gleicher Länge (Vielfaches von 8) mit AVX2+FMA.
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn dot4_f64_avx2(x: &[f64], k0: &[f64], k1: &[f64], k2: &[f64], k3: &[f64]) -> [f64; 4] {
    use std::arch::x86_64::*;
    let len = x.len();
    debug_assert_eq!(len % 8, 0);
    let (mut a0, mut a1, mut a2, mut a3) = (_mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd());
    let (mut b0, mut b1, mut b2, mut b3) = (_mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd());
    let xp = x.as_ptr();
    let (p0, p1, p2, p3) = (k0.as_ptr(), k1.as_ptr(), k2.as_ptr(), k3.as_ptr());
    let mut i = 0usize;
    while i < len {
        let xv0 = unsafe { _mm256_loadu_pd(xp.add(i)) };
        let xv1 = unsafe { _mm256_loadu_pd(xp.add(i + 4)) };
        a0 = _mm256_fmadd_pd(xv0, unsafe { _mm256_loadu_pd(p0.add(i)) }, a0);
        b0 = _mm256_fmadd_pd(xv1, unsafe { _mm256_loadu_pd(p0.add(i + 4)) }, b0);
        a1 = _mm256_fmadd_pd(xv0, unsafe { _mm256_loadu_pd(p1.add(i)) }, a1);
        b1 = _mm256_fmadd_pd(xv1, unsafe { _mm256_loadu_pd(p1.add(i + 4)) }, b1);
        a2 = _mm256_fmadd_pd(xv0, unsafe { _mm256_loadu_pd(p2.add(i)) }, a2);
        b2 = _mm256_fmadd_pd(xv1, unsafe { _mm256_loadu_pd(p2.add(i + 4)) }, b2);
        a3 = _mm256_fmadd_pd(xv0, unsafe { _mm256_loadu_pd(p3.add(i)) }, a3);
        b3 = _mm256_fmadd_pd(xv1, unsafe { _mm256_loadu_pd(p3.add(i + 4)) }, b3);
        i += 8;
    }
    let hsum = |v: __m256d| -> f64 {
        let mut buf = [0.0f64; 4];
        unsafe { _mm256_storeu_pd(buf.as_mut_ptr(), v) };
        (buf[0] + buf[2]) + (buf[1] + buf[3])
    };
    [hsum(_mm256_add_pd(a0, b0)), hsum(_mm256_add_pd(a1, b1)), hsum(_mm256_add_pd(a2, b2)), hsum(_mm256_add_pd(a3, b3))]
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn dot1_f64_avx2(x: &[f64], k: &[f64]) -> f64 {
    use std::arch::x86_64::*;
    let len = x.len();
    debug_assert_eq!(len % 16, 0);
    let (mut s0, mut s1, mut s2, mut s3) = (_mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd());
    let (xp, kp) = (x.as_ptr(), k.as_ptr());
    let mut i = 0usize;
    while i < len {
        s0 = _mm256_fmadd_pd(unsafe { _mm256_loadu_pd(xp.add(i)) }, unsafe { _mm256_loadu_pd(kp.add(i)) }, s0);
        s1 = _mm256_fmadd_pd(unsafe { _mm256_loadu_pd(xp.add(i + 4)) }, unsafe { _mm256_loadu_pd(kp.add(i + 4)) }, s1);
        s2 = _mm256_fmadd_pd(unsafe { _mm256_loadu_pd(xp.add(i + 8)) }, unsafe { _mm256_loadu_pd(kp.add(i + 8)) }, s2);
        s3 = _mm256_fmadd_pd(unsafe { _mm256_loadu_pd(xp.add(i + 12)) }, unsafe { _mm256_loadu_pd(kp.add(i + 12)) }, s3);
        i += 16;
    }
    let sum = _mm256_add_pd(_mm256_add_pd(s0, s1), _mm256_add_pd(s2, s3));
    let mut buf = [0.0f64; 4];
    unsafe { _mm256_storeu_pd(buf.as_mut_ptr(), sum) };
    (buf[0] + buf[2]) + (buf[1] + buf[3])
}

/// 4-Wege-Skalarprodukt direkt auf `f32`-Samples mit on-the-fly `f32->f64`-Wandlung (halbe Speicherbandbreite, kein Kopieren!).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn dot4_f32_avx2(x: &[f32], k0: &[f64], k1: &[f64], k2: &[f64], k3: &[f64]) -> [f64; 4] {
    use std::arch::x86_64::*;
    let len = x.len();
    debug_assert_eq!(len % 8, 0);
    let (mut a0, mut a1, mut a2, mut a3) = (_mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd());
    let (mut b0, mut b1, mut b2, mut b3) = (_mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd());
    let xp = x.as_ptr();
    let (p0, p1, p2, p3) = (k0.as_ptr(), k1.as_ptr(), k2.as_ptr(), k3.as_ptr());
    let mut i = 0usize;
    while i < len {
        let xv0 = _mm256_cvtps_pd(unsafe { _mm_loadu_ps(xp.add(i)) });
        let xv1 = _mm256_cvtps_pd(unsafe { _mm_loadu_ps(xp.add(i + 4)) });
        a0 = _mm256_fmadd_pd(xv0, unsafe { _mm256_loadu_pd(p0.add(i)) }, a0);
        b0 = _mm256_fmadd_pd(xv1, unsafe { _mm256_loadu_pd(p0.add(i + 4)) }, b0);
        a1 = _mm256_fmadd_pd(xv0, unsafe { _mm256_loadu_pd(p1.add(i)) }, a1);
        b1 = _mm256_fmadd_pd(xv1, unsafe { _mm256_loadu_pd(p1.add(i + 4)) }, b1);
        a2 = _mm256_fmadd_pd(xv0, unsafe { _mm256_loadu_pd(p2.add(i)) }, a2);
        b2 = _mm256_fmadd_pd(xv1, unsafe { _mm256_loadu_pd(p2.add(i + 4)) }, b2);
        a3 = _mm256_fmadd_pd(xv0, unsafe { _mm256_loadu_pd(p3.add(i)) }, a3);
        b3 = _mm256_fmadd_pd(xv1, unsafe { _mm256_loadu_pd(p3.add(i + 4)) }, b3);
        i += 8;
    }
    let hsum = |v: __m256d| -> f64 {
        let mut buf = [0.0f64; 4];
        unsafe { _mm256_storeu_pd(buf.as_mut_ptr(), v) };
        (buf[0] + buf[2]) + (buf[1] + buf[3])
    };
    [hsum(_mm256_add_pd(a0, b0)), hsum(_mm256_add_pd(a1, b1)), hsum(_mm256_add_pd(a2, b2)), hsum(_mm256_add_pd(a3, b3))]
}

fn dot4_f32(x: &[f32], k0: &[f64], k1: &[f64], k2: &[f64], k3: &[f64], avx2: bool) -> [f64; 4] {
    #[cfg(target_arch = "x86_64")]
    if avx2 {
        return unsafe { dot4_f32_avx2(x, k0, k1, k2, k3) };
    }
    let _ = avx2;
    let (mut a0, mut a1, mut a2, mut a3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for i in 0..x.len() {
        let xv = x[i] as f64;
        a0 += xv * k0[i];
        a1 += xv * k1[i];
        a2 += xv * k2[i];
        a3 += xv * k3[i];
    }
    [a0, a1, a2, a3]
}

fn dot4_f64(x: &[f64], k0: &[f64], k1: &[f64], k2: &[f64], k3: &[f64], avx2: bool) -> [f64; 4] {
    #[cfg(target_arch = "x86_64")]
    if avx2 {
        return unsafe { dot4_f64_avx2(x, k0, k1, k2, k3) };
    }
    let _ = avx2;
    let (mut a0, mut a1, mut a2, mut a3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    for i in 0..x.len() {
        let xv = x[i];
        a0 += xv * k0[i];
        a1 += xv * k1[i];
        a2 += xv * k2[i];
        a3 += xv * k3[i];
    }
    [a0, a1, a2, a3]
}

fn dot1_f64(x: &[f64], k: &[f64], avx2: bool) -> f64 {
    #[cfg(target_arch = "x86_64")]
    if avx2 {
        return unsafe { dot1_f64_avx2(x, k) };
    }
    let _ = avx2;
    let (mut s0, mut s1, mut s2, mut s3) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut i = 0usize;
    while i + 4 <= x.len() {
        s0 += x[i] * k[i];
        s1 += x[i + 1] * k[i + 1];
        s2 += x[i + 2] * k[i + 2];
        s3 += x[i + 3] * k[i + 3];
        i += 4;
    }
    (s0 + s1) + (s2 + s3)
}

/// Schritt-1-Kern: berechnet für 4 aufeinanderfolgende ganze Samples (`g, g+1, g+2, g+3`) alle
/// 7 Phasen `1..8` mit 2-stufigem exaktem Dreiecksungleichungs-Abbruch (8 -> 16 -> 64 Taps).
#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn grob_4x7_avx2(x64: &[f64], k: &Kerne, local_max: f64, schwelle_lb: f64, x_abs: [f64; 4], out: &mut [[f64; 4]; 7]) -> bool {
    use std::arch::x86_64::*;
    let xp = x64.as_ptr();
    let sign_mask = _mm256_set1_pd(-0.0);

    let (mut a1, mut a2, mut a3, mut a4, mut a5, mut a6, mut a7) = (
        _mm256_setzero_pd(),
        _mm256_setzero_pd(),
        _mm256_setzero_pd(),
        _mm256_setzero_pd(),
        _mm256_setzero_pd(),
        _mm256_setzero_pd(),
        _mm256_setzero_pd(),
    );

    macro_rules! accum_range {
        ($from:expr, $to:expr) => {
            let mut j = $from;
            while j < $to {
                let xv = unsafe { _mm256_loadu_pd(xp.add(j)) };
                let row = &k.such_t[j];
                a1 = _mm256_fmadd_pd(xv, _mm256_set1_pd(row[1]), a1);
                a2 = _mm256_fmadd_pd(xv, _mm256_set1_pd(row[2]), a2);
                a3 = _mm256_fmadd_pd(xv, _mm256_set1_pd(row[3]), a3);
                a4 = _mm256_fmadd_pd(xv, _mm256_set1_pd(row[4]), a4);
                a5 = _mm256_fmadd_pd(xv, _mm256_set1_pd(row[5]), a5);
                a6 = _mm256_fmadd_pd(xv, _mm256_set1_pd(row[6]), a6);
                a7 = _mm256_fmadd_pd(xv, _mm256_set1_pd(row[7]), a7);
                j += 1;
            }
        };
    }

    let any_sample = x_abs[0] >= schwelle_lb || x_abs[1] >= schwelle_lb || x_abs[2] >= schwelle_lb || x_abs[3] >= schwelle_lb;

    // Stufe A: 8 zentrale Taps (j = 28..36)
    accum_range!(28, 36);
    if !any_sample {
        let mut hit = 0i32;
        macro_rules! check_bound {
            ($acc:expr, $rem:expr) => {
                let ab = _mm256_andnot_pd(sign_mask, $acc);
                let lim = _mm256_set1_pd(schwelle_lb - local_max * $rem);
                hit |= _mm256_movemask_pd(_mm256_cmp_pd::<_CMP_GE_OQ>(ab, lim));
            };
        }
        check_bound!(a1, k.such_l1_outer8[1]);
        check_bound!(a2, k.such_l1_outer8[2]);
        check_bound!(a3, k.such_l1_outer8[3]);
        check_bound!(a4, k.such_l1_outer8[4]);
        check_bound!(a5, k.such_l1_outer8[5]);
        check_bound!(a6, k.such_l1_outer8[6]);
        check_bound!(a7, k.such_l1_outer8[7]);
        if hit == 0 {
            return false;
        }
    }

    // Stufe B: weitere 8 Taps (j = 24..28 und 36..40 -> 16 zentrale Taps)
    accum_range!(24, 28);
    accum_range!(36, 40);
    if !any_sample {
        let mut hit = 0i32;
        macro_rules! check_bound16 {
            ($acc:expr, $rem:expr) => {
                let ab = _mm256_andnot_pd(sign_mask, $acc);
                let lim = _mm256_set1_pd(schwelle_lb - local_max * $rem);
                hit |= _mm256_movemask_pd(_mm256_cmp_pd::<_CMP_GE_OQ>(ab, lim));
            };
        }
        check_bound16!(a1, k.such_l1_outer16[1]);
        check_bound16!(a2, k.such_l1_outer16[2]);
        check_bound16!(a3, k.such_l1_outer16[3]);
        check_bound16!(a4, k.such_l1_outer16[4]);
        check_bound16!(a5, k.such_l1_outer16[5]);
        check_bound16!(a6, k.such_l1_outer16[6]);
        check_bound16!(a7, k.such_l1_outer16[7]);
        if hit == 0 {
            return false;
        }
    }

    // Stufe C: restliche 48 Taps -> exaktes 64-Tap-Ergebnis
    accum_range!(0, 24);
    accum_range!(40, SUCH_LAENGE);

    unsafe {
        _mm256_storeu_pd(out[0].as_mut_ptr(), _mm256_andnot_pd(sign_mask, a1));
        _mm256_storeu_pd(out[1].as_mut_ptr(), _mm256_andnot_pd(sign_mask, a2));
        _mm256_storeu_pd(out[2].as_mut_ptr(), _mm256_andnot_pd(sign_mask, a3));
        _mm256_storeu_pd(out[3].as_mut_ptr(), _mm256_andnot_pd(sign_mask, a4));
        _mm256_storeu_pd(out[4].as_mut_ptr(), _mm256_andnot_pd(sign_mask, a5));
        _mm256_storeu_pd(out[5].as_mut_ptr(), _mm256_andnot_pd(sign_mask, a6));
        _mm256_storeu_pd(out[6].as_mut_ptr(), _mm256_andnot_pd(sign_mask, a7));
    }
    true
}

fn grob_4x7_skalar(x64: &[f64], k: &Kerne, local_max: f64, schwelle_lb: f64, x_abs: [f64; 4], out: &mut [[f64; 4]; 7]) -> bool {
    let mut a = [[0.0f64; 4]; 7];
    let accum = |a: &mut [[f64; 4]; 7], from: usize, to: usize| {
        for j in from..to {
            let x0 = x64[j];
            let x1 = x64[j + 1];
            let x2 = x64[j + 2];
            let x3 = x64[j + 3];
            let row = &k.such_t[j];
            for p in 0..7 {
                let c = row[p + 1];
                a[p][0] += x0 * c;
                a[p][1] += x1 * c;
                a[p][2] += x2 * c;
                a[p][3] += x3 * c;
            }
        }
    };
    let any_sample = x_abs.iter().any(|&v| v >= schwelle_lb);
    accum(&mut a, 28, 36);
    if !any_sample {
        let mut hit = false;
        for p in 0..7 {
            let lim = schwelle_lb - local_max * k.such_l1_outer8[p + 1];
            if a[p].iter().any(|&v| v.abs() >= lim) {
                hit = true;
                break;
            }
        }
        if !hit {
            return false;
        }
    }
    accum(&mut a, 24, 28);
    accum(&mut a, 36, 40);
    if !any_sample {
        let mut hit = false;
        for p in 0..7 {
            let lim = schwelle_lb - local_max * k.such_l1_outer16[p + 1];
            if a[p].iter().any(|&v| v.abs() >= lim) {
                hit = true;
                break;
            }
        }
        if !hit {
            return false;
        }
    }
    accum(&mut a, 0, 24);
    accum(&mut a, 40, SUCH_LAENGE);
    for p in 0..7 {
        for lane in 0..4 {
            out[p][lane] = a[p][lane].abs();
        }
    }
    true
}

/// Vorberechnete Block-32-Momente des Signals für exakte Fernfeld-Shannon-Auswertung.
struct ShannonMomente {
    n_blocks: usize,
    p0: Vec<f64>,
    p1: Vec<f64>,
    p2: Vec<f64>,
    p3: Vec<f64>,
    p4: Vec<f64>,
    p5: Vec<f64>,
}

impl ShannonMomente {
    fn bauen(x: &[f32]) -> Self {
        let n_blocks = x.len() / SHANNON_BLOCK;
        let mut p0 = Vec::with_capacity(n_blocks);
        let mut p1 = Vec::with_capacity(n_blocks);
        let mut p2 = Vec::with_capacity(n_blocks);
        let mut p3 = Vec::with_capacity(n_blocks);
        let mut p4 = Vec::with_capacity(n_blocks);
        let mut p5 = Vec::with_capacity(n_blocks);

        let mut d1 = [0.0f64; SHANNON_BLOCK];
        let mut d2 = [0.0f64; SHANNON_BLOCK];
        let mut d3 = [0.0f64; SHANNON_BLOCK];
        let mut d4 = [0.0f64; SHANNON_BLOCK];
        let mut d5 = [0.0f64; SHANNON_BLOCK];
        for i in 0..SHANNON_BLOCK {
            let d = i as f64 - 15.5;
            d1[i] = d;
            d2[i] = d * d;
            d3[i] = d2[i] * d;
            d4[i] = d2[i] * d2[i];
            d5[i] = d4[i] * d;
        }

        for b in 0..n_blocks {
            let slice = &x[b * SHANNON_BLOCK..(b + 1) * SHANNON_BLOCK];
            let (mut s0, mut s1, mut s2, mut s3, mut s4, mut s5) = (0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64, 0.0f64);
            let mut i = 0usize;
            while i < SHANNON_BLOCK {
                let ve = slice[i] as f64;
                let vo = -(slice[i + 1] as f64);
                s0 += ve + vo;
                s1 += ve * d1[i] + vo * d1[i + 1];
                s2 += ve * d2[i] + vo * d2[i + 1];
                s3 += ve * d3[i] + vo * d3[i + 1];
                s4 += ve * d4[i] + vo * d4[i + 1];
                s5 += ve * d5[i] + vo * d5[i + 1];
                i += 2;
            }
            p0.push(s0);
            p1.push(s1);
            p2.push(s2);
            p3.push(s3);
            p4.push(s4);
            p5.push(s5);
        }
        Self { n_blocks, p0, p1, p2, p3, p4, p5 }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn shannon_bloecke_avx2(mom: &ShannonMomente, t0: f64, b_von: usize, b_bis: usize, m: &mut [f64; 4]) {
    use std::arch::x86_64::*;
    let one = _mm256_set1_pd(1.0);
    let c2 = _mm256_set1_pd(2.0);
    let c3 = _mm256_set1_pd(3.0);
    let c4 = _mm256_set1_pd(4.0);
    let c5 = _mm256_set1_pd(5.0);
    let c6 = _mm256_set1_pd(6.0);
    let c10 = _mm256_set1_pd(10.0);
    let step = _mm256_set1_pd(128.0);
    let vt0 = _mm256_set1_pd(t0);

    let (mut vm0, mut vm1, mut vm2, mut vm3) = (_mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd());
    let mut b = b_von;
    let base_nb = (b as f64) * 32.0 + 15.5;
    let mut vnb = _mm256_set_pd(base_nb + 96.0, base_nb + 64.0, base_nb + 32.0, base_nb);

    let (pp0, pp1, pp2, pp3, pp4, pp5) = (
        mom.p0.as_ptr(),
        mom.p1.as_ptr(),
        mom.p2.as_ptr(),
        mom.p3.as_ptr(),
        mom.p4.as_ptr(),
        mom.p5.as_ptr(),
    );

    while b + 4 <= b_bis {
        let d = _mm256_sub_pd(vt0, vnb);
        let inv1 = _mm256_div_pd(one, d);
        let inv2 = _mm256_mul_pd(inv1, inv1);
        let inv3 = _mm256_mul_pd(inv2, inv1);
        let inv4 = _mm256_mul_pd(inv2, inv2);
        let inv5 = _mm256_mul_pd(inv4, inv1);
        let inv6 = _mm256_mul_pd(inv4, inv2);

        let q0 = unsafe { _mm256_loadu_pd(pp0.add(b)) };
        let q1 = unsafe { _mm256_loadu_pd(pp1.add(b)) };
        let q2 = unsafe { _mm256_loadu_pd(pp2.add(b)) };
        let q3 = unsafe { _mm256_loadu_pd(pp3.add(b)) };
        let q4 = unsafe { _mm256_loadu_pd(pp4.add(b)) };
        let q5 = unsafe { _mm256_loadu_pd(pp5.add(b)) };

        vm0 = _mm256_fmadd_pd(q0, inv1, vm0);
        vm0 = _mm256_fmadd_pd(q1, inv2, vm0);
        vm0 = _mm256_fmadd_pd(q2, inv3, vm0);
        vm0 = _mm256_fmadd_pd(q3, inv4, vm0);
        vm0 = _mm256_fmadd_pd(q4, inv5, vm0);
        vm0 = _mm256_fmadd_pd(q5, inv6, vm0);

        vm1 = _mm256_fmadd_pd(q0, inv2, vm1);
        vm1 = _mm256_fmadd_pd(_mm256_mul_pd(c2, q1), inv3, vm1);
        vm1 = _mm256_fmadd_pd(_mm256_mul_pd(c3, q2), inv4, vm1);
        vm1 = _mm256_fmadd_pd(_mm256_mul_pd(c4, q3), inv5, vm1);
        vm1 = _mm256_fmadd_pd(_mm256_mul_pd(c5, q4), inv6, vm1);

        vm2 = _mm256_fmadd_pd(q0, inv3, vm2);
        vm2 = _mm256_fmadd_pd(_mm256_mul_pd(c3, q1), inv4, vm2);
        vm2 = _mm256_fmadd_pd(_mm256_mul_pd(c6, q2), inv5, vm2);
        vm2 = _mm256_fmadd_pd(_mm256_mul_pd(c10, q3), inv6, vm2);

        vm3 = _mm256_fmadd_pd(q0, inv4, vm3);
        vm3 = _mm256_fmadd_pd(_mm256_mul_pd(c4, q1), inv5, vm3);
        vm3 = _mm256_fmadd_pd(_mm256_mul_pd(c10, q2), inv6, vm3);

        vnb = _mm256_add_pd(vnb, step);
        b += 4;
    }

    let hsum = |v: __m256d| -> f64 {
        let mut buf = [0.0f64; 4];
        unsafe { _mm256_storeu_pd(buf.as_mut_ptr(), v) };
        (buf[0] + buf[2]) + (buf[1] + buf[3])
    };
    m[0] += hsum(vm0);
    m[1] += hsum(vm1);
    m[2] += hsum(vm2);
    m[3] += hsum(vm3);

    while b < b_bis {
        let inv1 = 1.0 / (t0 - ((b as f64) * 32.0 + 15.5));
        let inv2 = inv1 * inv1;
        let inv3 = inv2 * inv1;
        let inv4 = inv2 * inv2;
        let inv5 = inv4 * inv1;
        let inv6 = inv4 * inv2;
        let (q0, q1, q2, q3, q4, q5) = (mom.p0[b], mom.p1[b], mom.p2[b], mom.p3[b], mom.p4[b], mom.p5[b]);
        m[0] += q0 * inv1 + q1 * inv2 + q2 * inv3 + q3 * inv4 + q4 * inv5 + q5 * inv6;
        m[1] += q0 * inv2 + 2.0 * q1 * inv3 + 3.0 * q2 * inv4 + 4.0 * q3 * inv5 + 5.0 * q4 * inv6;
        m[2] += q0 * inv3 + 3.0 * q1 * inv4 + 6.0 * q2 * inv5 + 10.0 * q3 * inv6;
        m[3] += q0 * inv4 + 4.0 * q1 * inv5 + 10.0 * q2 * inv6;
        b += 1;
    }
}

fn shannon_bloecke(mom: &ShannonMomente, t0: f64, b_von: usize, b_bis: usize, m: &mut [f64; 4], avx2: bool) {
    if b_von >= b_bis {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if avx2 {
        unsafe { shannon_bloecke_avx2(mom, t0, b_von, b_bis, m) };
        return;
    }
    let _ = avx2;
    for b in b_von..b_bis {
        let inv1 = 1.0 / (t0 - ((b as f64) * 32.0 + 15.5));
        let inv2 = inv1 * inv1;
        let inv3 = inv2 * inv1;
        let inv4 = inv2 * inv2;
        let inv5 = inv4 * inv1;
        let inv6 = inv4 * inv2;
        let (q0, q1, q2, q3, q4, q5) = (mom.p0[b], mom.p1[b], mom.p2[b], mom.p3[b], mom.p4[b], mom.p5[b]);
        m[0] += q0 * inv1 + q1 * inv2 + q2 * inv3 + q3 * inv4 + q4 * inv5 + q5 * inv6;
        m[1] += q0 * inv2 + 2.0 * q1 * inv3 + 3.0 * q2 * inv4 + 4.0 * q3 * inv5 + 5.0 * q4 * inv6;
        m[2] += q0 * inv3 + 3.0 * q1 * inv4 + 6.0 * q2 * inv5 + 10.0 * q3 * inv6;
        m[3] += q0 * inv4 + 4.0 * q1 * inv5 + 10.0 * q2 * inv6;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn shannon_samples_momente_avx2(x: &[f32], t0: f64, von: usize, bis: usize, m: &mut [f64; 4]) {
    use std::arch::x86_64::*;
    let mut n = von;
    if n < bis && (n & 1) == 1 {
        let v = -(x[n] as f64);
        let inv = 1.0 / (t0 - n as f64);
        let inv2 = inv * inv;
        m[0] += v * inv;
        m[1] += v * inv2;
        m[2] += v * inv2 * inv;
        m[3] += v * inv2 * inv2;
        n += 1;
    }
    let sign = _mm256_set_pd(-1.0, 1.0, -1.0, 1.0);
    let vt0 = _mm256_set1_pd(t0);
    let step = _mm256_set1_pd(4.0);
    let mut vn = _mm256_set_pd((n + 3) as f64, (n + 2) as f64, (n + 1) as f64, n as f64);
    let (mut vm0, mut vm1, mut vm2, mut vm3) = (_mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd(), _mm256_setzero_pd());
    let xp = x.as_ptr();
    while n + 4 <= bis {
        let vf = unsafe { _mm_loadu_ps(xp.add(n)) };
        let sv = _mm256_mul_pd(_mm256_cvtps_pd(vf), sign);
        let inv = _mm256_div_pd(_mm256_set1_pd(1.0), _mm256_sub_pd(vt0, vn));
        let inv2 = _mm256_mul_pd(inv, inv);
        vm0 = _mm256_fmadd_pd(sv, inv, vm0);
        vm1 = _mm256_fmadd_pd(sv, inv2, vm1);
        vm2 = _mm256_fmadd_pd(sv, _mm256_mul_pd(inv2, inv), vm2);
        vm3 = _mm256_fmadd_pd(sv, _mm256_mul_pd(inv2, inv2), vm3);
        vn = _mm256_add_pd(vn, step);
        n += 4;
    }
    let hsum = |v: __m256d| -> f64 {
        let mut buf = [0.0f64; 4];
        unsafe { _mm256_storeu_pd(buf.as_mut_ptr(), v) };
        (buf[0] + buf[2]) + (buf[1] + buf[3])
    };
    m[0] += hsum(vm0);
    m[1] += hsum(vm1);
    m[2] += hsum(vm2);
    m[3] += hsum(vm3);

    while n < bis {
        let v = if (n & 1) == 0 { x[n] as f64 } else { -(x[n] as f64) };
        let inv = 1.0 / (t0 - n as f64);
        let inv2 = inv * inv;
        m[0] += v * inv;
        m[1] += v * inv2;
        m[2] += v * inv2 * inv;
        m[3] += v * inv2 * inv2;
        n += 1;
    }
}

fn shannon_samples_momente(x: &[f32], t0: f64, von: usize, bis: usize, m: &mut [f64; 4], avx2: bool) {
    if von >= bis {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if avx2 {
        unsafe { shannon_samples_momente_avx2(x, t0, von, bis, m) };
        return;
    }
    let _ = avx2;
    for n in von..bis {
        let v = if (n & 1) == 0 { x[n] as f64 } else { -(x[n] as f64) };
        let inv = 1.0 / (t0 - n as f64);
        let inv2 = inv * inv;
        m[0] += v * inv;
        m[1] += v * inv2;
        m[2] += v * inv2 * inv;
        m[3] += v * inv2 * inv2;
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn shannon_nah_avx2(x: &[f32], von: usize, bis: usize, ts: &[f64], sums: &mut [f64]) {
    use std::arch::x86_64::*;
    let mut n = von;
    if n < bis && (n & 1) == 1 {
        let v = -(x[n] as f64);
        let nf = n as f64;
        for (k, &t) in ts.iter().enumerate() {
            sums[k] += v / (t - nf);
        }
        n += 1;
    }
    let sign = _mm256_set_pd(-1.0, 1.0, -1.0, 1.0);
    let step = _mm256_set1_pd(4.0);
    let mut vn = _mm256_set_pd((n + 3) as f64, (n + 2) as f64, (n + 1) as f64, n as f64);
    let mut vts = [_mm256_setzero_pd(); 9];
    let mut vacc = [_mm256_setzero_pd(); 9];
    let count = ts.len();
    for k in 0..count {
        vts[k] = _mm256_set1_pd(ts[k]);
    }
    let xp = x.as_ptr();
    while n + 4 <= bis {
        let sv = _mm256_mul_pd(_mm256_cvtps_pd(unsafe { _mm_loadu_ps(xp.add(n)) }), sign);
        for k in 0..count {
            vacc[k] = _mm256_add_pd(vacc[k], _mm256_div_pd(sv, _mm256_sub_pd(vts[k], vn)));
        }
        vn = _mm256_add_pd(vn, step);
        n += 4;
    }
    for k in 0..count {
        let mut buf = [0.0f64; 4];
        unsafe { _mm256_storeu_pd(buf.as_mut_ptr(), vacc[k]) };
        sums[k] += (buf[0] + buf[2]) + (buf[1] + buf[3]);
    }
    while n < bis {
        let v = if (n & 1) == 0 { x[n] as f64 } else { -(x[n] as f64) };
        let nf = n as f64;
        for (k, &t) in ts.iter().enumerate() {
            sums[k] += v / (t - nf);
        }
        n += 1;
    }
}

fn shannon_nah(x: &[f32], von: usize, bis: usize, ts: &[f64], sums: &mut [f64], avx2: bool) {
    if von >= bis || ts.is_empty() {
        return;
    }
    #[cfg(target_arch = "x86_64")]
    if avx2 {
        unsafe { shannon_nah_avx2(x, von, bis, ts, sums) };
        return;
    }
    let _ = avx2;
    for n in von..bis {
        let v = if (n & 1) == 0 { x[n] as f64 } else { -(x[n] as f64) };
        let nf = n as f64;
        for (k, &t) in ts.iter().enumerate() {
            sums[k] += v / (t - nf);
        }
    }
}

fn shannon_batch_9(x: &[f32], mom: Option<&ShannonMomente>, q0: i64, avx2: bool) -> [f64; 9] {
    let n_len = x.len();
    let t0 = q0 as f64 / FEIN_TEILE as f64;
    let center = t0.round() as i64;
    let near_lo = (center - SHANNON_NAH_HALB).clamp(0, n_len as i64) as usize;
    let near_hi = (center + SHANNON_NAH_HALB + 1).clamp(0, n_len as i64) as usize;

    let mut m = [0.0f64; 4];
    if let Some(mom) = mom {
        let b_lo = ((t0 - SHANNON_FERN_AB - 15.5) / SHANNON_BLOCK as f64).floor() as i64;
        let b_mid_lo = b_lo.max(0).min((near_lo / SHANNON_BLOCK) as i64) as usize;
        let b_hi = ((t0 + SHANNON_FERN_AB - 15.5) / SHANNON_BLOCK as f64).ceil() as i64;
        let b_mid_hi = b_hi.max(near_hi.div_ceil(SHANNON_BLOCK) as i64).min(mom.n_blocks as i64) as usize;

        shannon_bloecke(mom, t0, 0, b_mid_lo, &mut m, avx2);
        shannon_samples_momente(x, t0, b_mid_lo * SHANNON_BLOCK, near_lo, &mut m, avx2);
        shannon_samples_momente(x, t0, near_hi, b_mid_hi * SHANNON_BLOCK, &mut m, avx2);
        shannon_bloecke(mom, t0, b_mid_hi, mom.n_blocks, &mut m, avx2);
        let tail_start = (mom.n_blocks * SHANNON_BLOCK).max(near_hi);
        shannon_samples_momente(x, t0, tail_start, n_len, &mut m, avx2);
    } else {
        shannon_samples_momente(x, t0, 0, near_lo, &mut m, avx2);
        shannon_samples_momente(x, t0, near_hi, n_len, &mut m, avx2);
    }

    let mut ts = [0.0f64; 9];
    let mut idx_map = [0usize; 9];
    let mut n_frac = 0usize;
    let mut out = [0.0f64; 9];
    for j in -4i64..=4 {
        let slot = (j + 4) as usize;
        let q = q0 + j;
        if (q & 63) == 0 {
            let idx = q >> 6;
            out[slot] = if idx >= 0 && (idx as usize) < n_len { (x[idx as usize] as f64).abs() } else { 0.0 };
        } else {
            ts[n_frac] = q as f64 / FEIN_TEILE as f64;
            idx_map[n_frac] = slot;
            n_frac += 1;
        }
    }

    let mut near_sums = [0.0f64; 9];
    shannon_nah(x, near_lo, near_hi, &ts[..n_frac], &mut near_sums[..n_frac], avx2);
    for k in 0..n_frac {
        let slot = idx_map[k];
        let dt = (slot as i64 - 4) as f64 / FEIN_TEILE as f64;
        let s_far = m[0] - dt * (m[1] - dt * (m[2] - dt * m[3]));
        let val = (PI * ts[k]).sin() / PI * (near_sums[k] + s_far);
        out[slot] = val.abs();
    }
    out
}

/// Wert der idealen bandbegrenzten Interpolation (Whittaker-Shannon) eines endlichen Signals
/// an der Stelle `t` (in Samples): Σ x[n] · si(t − n) über alle Samples, ohne Fenster.
/// Gerechnet als sin(πt)/π · Σ (−1)^n · x[n] / (t − n); auf einem Sample ist es das Sample.
pub fn shannon(x: &[f32], t: f64) -> f64 {
    if t == t.floor() {
        return if t >= 0.0 && (t as usize) < x.len() { x[t as usize] as f64 } else { 0.0 };
    }
    let mut summe = 0.0f64;
    let mut n = 0usize;
    let len = x.len();
    while n + 1 < len {
        let ve = x[n];
        let vo = x[n + 1];
        if ve != 0.0 {
            summe += ve as f64 / (t - n as f64);
        }
        if vo != 0.0 {
            summe -= vo as f64 / (t - (n + 1) as f64);
        }
        n += 2;
    }
    if n < len && x[n] != 0.0 {
        summe += x[n] as f64 / (t - n as f64);
    }
    (PI * t).sin() / PI * summe
}

#[inline]
fn gipfel_schritt(werte: &[f64], q0: i64, weite: i64) -> Result<(f64, f64), (i64, f64, f64)> {
    let (v, i) = groesster(werte.iter().copied());
    let mut wert = v;
    let mut lage = (q0 + i as i64 - weite) as f64;
    if i == 0 || i + 1 == werte.len() {
        return Err((q0 + i as i64 - weite, wert, lage));
    }
    let (a, b, c) = (werte[i - 1], werte[i], werte[i + 1]);
    let nenner = a - 2.0 * b + c;
    if nenner < 0.0 {
        let p = 0.5 * (a - c) / nenner;
        wert = b - 0.25 * (a - c) * p;
        lage += p;
    }
    Ok((wert, lage))
}

fn fuelle_win64(x: &[f32], win_start: i64, win64: &mut [f64]) {
    let n_ein = x.len() as i64;
    let len = win64.len() as i64;
    let win_end = win_start + len;
    if win_end <= 0 || win_start >= n_ein {
        win64.fill(0.0);
        return;
    }
    let pre = (-win_start).max(0) as usize;
    if pre > 0 {
        win64[..pre].fill(0.0);
    }
    let x_lo = win_start.max(0) as usize;
    let x_hi = win_end.min(n_ein) as usize;
    let count = x_hi - x_lo;
    for i in 0..count {
        win64[pre + i] = x[x_lo + i] as f64;
    }
    let post = pre + count;
    if post < win64.len() {
        win64[post..].fill(0.0);
    }
}

/// Schnelle, 53-Bit-exakte Auswertung aller 17 Punkte `q0 - 8 ..= q0 + 8` für `q0` auf dem
/// 8er-Raster (`q0 & 7 == 0`) direkt auf `x: &[f32]` (im Inneren ganz ohne `win64`-Kopie!).
fn fein_werte_17_raster_innen(x: &[f32], k: &Kerne, q0: i64, avx2: bool) -> [f64; 17] {
    let g0 = (q0 >> 6) as usize;
    let f0 = (q0 & 63) as usize;
    let bucket = f0 >> 3;
    let basis = &k.fein_aussen[bucket];
    let nah_tab = &k.fein_nah[bucket];
    let rand_tab = &k.fein_rand[bucket];

    let off_l_edge = g0 - FEIN_HALB;
    let off_l_out = g0 - FEIN_RAND_AB;
    let off_nah = g0 - FEIN_NAH_HALB;
    let off_r_out = g0 + FEIN_NAH_HALB;
    let off_r_edge = g0 + FEIN_RAND_AB;

    // Äußere 7648 Taps direkt aus `x: &[f32]` mit on-the-fly `cvtps_pd` (0 Schreibzugriffe!)
    let ml = dot4_f32(
        &x[off_l_out..off_l_out + FEIN_AUSSEN_HALB],
        &basis.c0[..FEIN_AUSSEN_HALB],
        &basis.c1[..FEIN_AUSSEN_HALB],
        &basis.c2[..FEIN_AUSSEN_HALB],
        &basis.c3[..FEIN_AUSSEN_HALB],
        avx2,
    );
    let mr = dot4_f32(
        &x[off_r_out..off_r_out + FEIN_AUSSEN_HALB],
        &basis.c0[FEIN_AUSSEN_HALB..],
        &basis.c1[FEIN_AUSSEN_HALB..],
        &basis.c2[FEIN_AUSSEN_HALB..],
        &basis.c3[FEIN_AUSSEN_HALB..],
        avx2,
    );
    let (m0, m1, m2, m3) = (ml[0] + mr[0], ml[1] + mr[1], ml[2] + mr[2], ml[3] + mr[3]);

    // Nur den kleinen 512-Sample-Innenbereich (4 KB, L1-resident!) einmalig nach f64 wandeln
    let mut x_nah = [0.0f64; 2 * FEIN_NAH_HALB];
    for (dst, &src) in x_nah.iter_mut().zip(&x[off_nah..off_nah + 2 * FEIN_NAH_HALB]) {
        *dst = src as f64;
    }
    let x_l_edge = &x[off_l_edge..off_l_edge + 16];
    let x_r_edge = &x[off_r_edge..off_r_edge + 17];

    let mut out = [0.0f64; 17];
    let mut active = [0usize; 17];
    let mut n_act = 0usize;
    for slot in 0..17 {
        let j = slot as i64 - 8;
        let q = q0 + j;
        if (q & 63) == 0 {
            out[slot] = (x[(q >> 6) as usize] as f64).abs();
        } else {
            active[n_act] = slot;
            n_act += 1;
        }
    }

    let mut nah_vals = [0.0f64; 17];
    let mut a = 0usize;
    while a + 4 <= n_act {
        let (s0, s1, s2, s3) = (active[a], active[a + 1], active[a + 2], active[a + 3]);
        let r = dot4_f64(&x_nah, &nah_tab[s0], &nah_tab[s1], &nah_tab[s2], &nah_tab[s3], avx2);
        nah_vals[s0] = r[0];
        nah_vals[s1] = r[1];
        nah_vals[s2] = r[2];
        nah_vals[s3] = r[3];
        a += 4;
    }
    while a < n_act {
        let s0 = active[a];
        nah_vals[s0] = dot1_f64(&x_nah, &nah_tab[s0], avx2);
        a += 1;
    }

    for &slot in &active[..n_act] {
        let j = slot as i64 - 8;
        let s = j as f64 / 8.0;
        let huelle = ((m3 * s + m2) * s + m1) * s + m0;
        let sin_f = (PI * (f0 as i64 + j) as f64 / FEIN_TEILE as f64).sin();
        let rand = &rand_tab[slot];
        let mut rsum = 0.0f64;
        for i in 0..16 {
            rsum += x_l_edge[i] as f64 * rand[i];
        }
        for i in 0..17 {
            rsum += x_r_edge[i] as f64 * rand[16 + i];
        }
        out[slot] = (nah_vals[slot] + sin_f * huelle + rsum).abs();
    }
    out
}

/// Rand-Version (mit zero-gepaddetem `win64`) für Kandidaten innerhalb von 4096 Samples vom Signalrand.
fn fein_werte_17_raster(win64: &[f64], win_start: i64, k: &Kerne, q0: i64, avx2: bool) -> [f64; 17] {
    let g0 = q0 >> 6;
    let f0 = (q0 & 63) as usize;
    let bucket = f0 >> 3;
    let basis = &k.fein_aussen[bucket];
    let nah_tab = &k.fein_nah[bucket];
    let rand_tab = &k.fein_rand[bucket];

    // Indizes in `win64` relativ zu `g0`
    let off_l_edge = (g0 - FEIN_HALB as i64 - win_start) as usize; // m = -4096 (16 Taps)
    let off_l_out = off_l_edge + (FEIN_HALB - FEIN_RAND_AB); // m = -4080 (3568 Taps)
    let off_nah = off_l_out + FEIN_AUSSEN_HALB; // m = -512 (1024 Taps)
    let off_r_out = off_nah + 2 * FEIN_NAH_HALB; // m = +512 (3568 Taps)
    let off_r_edge = off_r_out + FEIN_AUSSEN_HALB; // m = +4080 (17 Taps)

    // Äußere 7136 Taps in genau 2x `dot4_f64` (ein einziger Durchlauf über das Fenster!)
    let ml = dot4_f64(
        &win64[off_l_out..off_l_out + FEIN_AUSSEN_HALB],
        &basis.c0[..FEIN_AUSSEN_HALB],
        &basis.c1[..FEIN_AUSSEN_HALB],
        &basis.c2[..FEIN_AUSSEN_HALB],
        &basis.c3[..FEIN_AUSSEN_HALB],
        avx2,
    );
    let mr = dot4_f64(
        &win64[off_r_out..off_r_out + FEIN_AUSSEN_HALB],
        &basis.c0[FEIN_AUSSEN_HALB..],
        &basis.c1[FEIN_AUSSEN_HALB..],
        &basis.c2[FEIN_AUSSEN_HALB..],
        &basis.c3[FEIN_AUSSEN_HALB..],
        avx2,
    );
    let (m0, m1, m2, m3) = (ml[0] + mr[0], ml[1] + mr[1], ml[2] + mr[2], ml[3] + mr[3]);

    let x_nah = &win64[off_nah..off_nah + 2 * FEIN_NAH_HALB];
    let x_l_edge = &win64[off_l_edge..off_l_edge + 16];
    let x_r_edge = &win64[off_r_edge..off_r_edge + 17];

    // Nicht-ganzzahlige Offsets sammeln und die 1024 inneren Taps in 4er-Gruppen auswerten
    let mut out = [0.0f64; 17];
    let mut active = [0usize; 17];
    let mut n_act = 0usize;
    for slot in 0..17 {
        let j = slot as i64 - 8;
        let q = q0 + j;
        if (q & 63) == 0 {
            let idx = ((q >> 6) - win_start) as usize;
            out[slot] = win64[idx].abs();
        } else {
            active[n_act] = slot;
            n_act += 1;
        }
    }

    let mut nah_vals = [0.0f64; 17];
    let mut a = 0usize;
    while a + 4 <= n_act {
        let (s0, s1, s2, s3) = (active[a], active[a + 1], active[a + 2], active[a + 3]);
        let r = dot4_f64(x_nah, &nah_tab[s0], &nah_tab[s1], &nah_tab[s2], &nah_tab[s3], avx2);
        nah_vals[s0] = r[0];
        nah_vals[s1] = r[1];
        nah_vals[s2] = r[2];
        nah_vals[s3] = r[3];
        a += 4;
    }
    while a < n_act {
        let s0 = active[a];
        nah_vals[s0] = dot1_f64(x_nah, &nah_tab[s0], avx2);
        a += 1;
    }

    for &slot in &active[..n_act] {
        let j = slot as i64 - 8;
        let s = j as f64 / 8.0;
        let huelle = ((m3 * s + m2) * s + m1) * s + m0;
        let sin_f = (PI * (f0 as i64 + j) as f64 / FEIN_TEILE as f64).sin();
        let rand = &rand_tab[slot];
        let mut rsum = 0.0f64;
        for i in 0..16 {
            rsum += x_l_edge[i] * rand[i];
        }
        for i in 0..17 {
            rsum += x_r_edge[i] * rand[16 + i];
        }
        out[slot] = (nah_vals[slot] + sin_f * huelle + rsum).abs();
    }
    out
}

/// Schritt-2-Auswertung der 17 Punkte `q0 - 8 ..= q0 + 8` mit Nachrücken.
fn fein_gipfel(x: &[f32], k: &Kerne, mut q0: i64, win64: &mut [f64], win_start: &mut i64, avx2: bool) -> (f64, f64) {
    const WEITE: i64 = (FEIN_TEILE / SUCH_FAKTOR) as i64; // 8
    const FENSTER_PUNKTE: usize = (2 * WEITE + 1) as usize; // 17
    let halb = FEIN_HALB as i64;
    let mut wert = 0.0f64;
    let mut lage = q0 as f64;

    let n_ein = x.len() as i64;
    for _ in 0..=NACHRUECKEN_MAX {
        let g0 = q0 >> 6;
        let werte = if (q0 & 7) == 0 && g0 >= halb && g0 + halb < n_ein {
            fein_werte_17_raster_innen(x, k, q0, avx2)
        } else {
            let need_lo = g0 - halb;
            let need_hi = g0 + halb + 2;
            if need_lo < *win_start || need_hi > *win_start + win64.len() as i64 {
                let base = g0 - halb - 8;
                fuelle_win64(x, base, win64);
                *win_start = base;
            }
            if (q0 & 7) == 0 {
                fein_werte_17_raster(win64, *win_start, k, q0, avx2)
            } else {
                // Seltener Nachrück-Fall mit `q0 & 7 != 0`: volle 8192-Tap-Auswertung
                let g_min = (q0 - WEITE) >> 6;
                let g_max = (q0 + WEITE) >> 6;
                let mut w = [0.0f64; FENSTER_PUNKTE];
                let mut grp_a: [(usize, usize); FENSTER_PUNKTE] = [(0, 0); FENSTER_PUNKTE];
                let mut grp_b: [(usize, usize); FENSTER_PUNKTE] = [(0, 0); FENSTER_PUNKTE];
                let (mut na, mut nb) = (0usize, 0usize);
                for j in -WEITE..=WEITE {
                    let slot = (j + WEITE) as usize;
                    let q = q0 + j;
                    let ganz = q >> 6;
                    let bruch = (q & 63) as usize;
                    if bruch == 0 {
                        w[slot] = win64[(ganz - *win_start) as usize].abs();
                    } else if ganz == g_min {
                        grp_a[na] = (slot, bruch);
                        na += 1;
                    } else {
                        grp_b[nb] = (slot, bruch);
                        nb += 1;
                    }
                }
                let eval_grp = |ganz: i64, grp: &[(usize, usize)], w: &mut [f64; FENSTER_PUNKTE]| {
                    let off = (ganz - halb + 1 - *win_start) as usize;
                    let slice = &win64[off..off + FEIN_LAENGE];
                    let mut idx = 0usize;
                    while idx + 4 <= grp.len() {
                        let r = dot4_f64(
                            slice,
                            &k.fein_rev[grp[idx].1],
                            &k.fein_rev[grp[idx + 1].1],
                            &k.fein_rev[grp[idx + 2].1],
                            &k.fein_rev[grp[idx + 3].1],
                            avx2,
                        );
                        w[grp[idx].0] = r[0].abs();
                        w[grp[idx + 1].0] = r[1].abs();
                        w[grp[idx + 2].0] = r[2].abs();
                        w[grp[idx + 3].0] = r[3].abs();
                        idx += 4;
                    }
                    while idx < grp.len() {
                        w[grp[idx].0] = dot1_f64(slice, &k.fein_rev[grp[idx].1], avx2).abs();
                        idx += 1;
                    }
                };
                if na > 0 {
                    eval_grp(g_min, &grp_a[..na], &mut w);
                }
                if nb > 0 {
                    eval_grp(g_max, &grp_b[..nb], &mut w);
                }
                w
            }
        };

        match gipfel_schritt(&werte, q0, WEITE) {
            Ok((w, l)) => return (w, l),
            Err((neu_q0, w, l)) => {
                q0 = neu_q0;
                wert = w;
                lage = l;
            }
        }
    }
    (wert, lage)
}

/// Genauer True Peak eines Kanals in drei Schritten: grobe Suche auf dem 8-fachen Raster,
/// Verfeinerung der höchsten Stellen mit dem langen Fensterkern, zum Schluss die höchsten
/// [`SHANNON_STELLEN`] davon mit der Interpolation ohne Fenster ([`shannon`]).
/// (linearer Wert, Lage in Samples, verfeinerte Stellen, Obergrenze erreicht).
pub fn genau(x: &[f32]) -> (f64, f64, u32, bool) {
    if x.is_empty() {
        return (0.0, 0.0, 0, false);
    }

    // Pass 0: Sample-Spitze und Block-Maxima (Block = 32 Samples) für exaktes Block-Abschneiden.
    const BLK: usize = 32;
    let n_blk = x.len().div_ceil(BLK);
    let mut blk_max = Vec::with_capacity(n_blk);
    let mut max_sample = 0.0f64;
    for chunk in x.chunks(BLK) {
        let mut bm = 0.0f32;
        for &v in chunk {
            let a = v.abs();
            if a > bm {
                bm = a;
            }
        }
        blk_max.push(bm as f64);
        if (bm as f64) > max_sample {
            max_sample = bm as f64;
        }
    }
    if max_sample <= 0.0 {
        return (0.0, 0.0, 0, false);
    }

    #[cfg(target_arch = "x86_64")]
    let avx2 = std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma");
    #[cfg(not(target_arch = "x86_64"))]
    let avx2 = false;

    let k = kerne();
    let n_ein = x.len() as i64;
    let (faktor, halb) = (SUCH_FAKTOR as i64, SUCH_HALB as i64);

    // Schritt 1: Grobe Suche auf dem 8-fachen Raster (streaming ohne 8*N-Puffer).
    const CHUNK_G: usize = 1024;
    let mut x64_chunk = vec![0.0f64; CHUNK_G + SUCH_LAENGE + 4];
    let mut hoechst = 0.0f64;
    let mut lage_hoechst = 0usize;
    let mut prev2 = 0.0f64;
    let mut prev1 = 0.0f64;
    let mut has_prev1 = false;
    let mut prev1_m = 0usize;
    let mut roh_kandidaten: Vec<(usize, f64)> = Vec::new();

    let push_pt = |m: usize,
                   cur: f64,
                   hoechst: &mut f64,
                   lage_hoechst: &mut usize,
                   prev2: &mut f64,
                   prev1: &mut f64,
                   has_prev1: &mut bool,
                   prev1_m: &mut usize,
                   roh: &mut Vec<(usize, f64)>| {
        if cur > *hoechst {
            *hoechst = cur;
            *lage_hoechst = m;
        }
        let schwelle_lb = (KANDIDATEN_AB - SCHWELLE_RAND) * (*hoechst).max(max_sample);
        if *has_prev1 && *prev1 >= schwelle_lb && (*prev1_m == 0 || *prev1 > *prev2) && *prev1 >= cur {
            roh.push((*prev1_m, *prev1));
        }
        *prev2 = *prev1;
        *prev1 = cur;
        *has_prev1 = true;
        *prev1_m = m;
    };

    let flush_gap = |hoechst: f64, prev2: &mut f64, prev1: &mut f64, has_prev1: &mut bool, prev1_m: usize, roh: &mut Vec<(usize, f64)>| {
        if *has_prev1 {
            let schwelle_lb = (KANDIDATEN_AB - SCHWELLE_RAND) * hoechst.max(max_sample);
            if *prev1 >= schwelle_lb && (prev1_m == 0 || *prev1 > *prev2) {
                roh.push((prev1_m, *prev1));
            }
            *prev2 = 0.0;
            *prev1 = 0.0;
            *has_prev1 = false;
        }
    };

    let mut g_base = -halb;
    let g_end_all = n_ein + halb;
    let mut phase_out = [[0.0f64; 4]; 7];

    while g_base < g_end_all {
        let g_count = (g_end_all - g_base).min(CHUNK_G as i64) as usize;
        let win_lo_g = g_base - halb + 1;
        let win_hi_g = g_base + g_count as i64 + halb;
        let b_first = (win_lo_g.max(0) as usize) / BLK;
        let b_last = ((win_hi_g.min(n_ein) - 1).max(0) as usize) / BLK;
        let chunk_max = if win_hi_g <= 0 || win_lo_g >= n_ein {
            0.0
        } else {
            blk_max[b_first..=b_last.min(n_blk - 1)].iter().copied().fold(0.0f64, f64::max)
        };
        let schwelle_lb = (KANDIDATEN_AB - SCHWELLE_RAND) * hoechst.max(max_sample);
        if chunk_max * k.such_l1_max < schwelle_lb {
            flush_gap(hoechst, &mut prev2, &mut prev1, &mut has_prev1, prev1_m, &mut roh_kandidaten);
            g_base += g_count as i64;
            continue;
        }

        let x64_len = g_count + SUCH_LAENGE + 3;
        fuelle_win64(x, win_lo_g, &mut x64_chunk[..x64_len]);

        let mut off = 0usize;
        while off < g_count {
            let rem = g_count - off;
            let step = rem.min(4);
            let g0 = g_base + off as i64;

            let s_lo = g0 - halb + 1;
            let s_hi = g0 + step as i64 - 1 + halb;
            let local_max = if s_hi < 0 || s_lo >= n_ein {
                0.0
            } else {
                let bl = (s_lo.max(0) as usize) / BLK;
                let bh = ((s_hi.min(n_ein - 1)) as usize) / BLK;
                let mut lm = 0.0f64;
                for &bm in &blk_max[bl..=bh] {
                    if bm > lm {
                        lm = bm;
                    }
                }
                lm
            };

            let schwelle_lb = (KANDIDATEN_AB - SCHWELLE_RAND) * hoechst.max(max_sample);
            if local_max * k.such_l1_max < schwelle_lb {
                flush_gap(hoechst, &mut prev2, &mut prev1, &mut has_prev1, prev1_m, &mut roh_kandidaten);
                off += step;
                continue;
            }

            let x_abs = [
                x64_chunk[off + (SUCH_HALB - 1)].abs(),
                x64_chunk[off + SUCH_HALB].abs(),
                x64_chunk[off + SUCH_HALB + 1].abs(),
                x64_chunk[off + SUCH_HALB + 2].abs(),
            ];

            let active = {
                #[cfg(target_arch = "x86_64")]
                {
                    if avx2 {
                        unsafe { grob_4x7_avx2(&x64_chunk[off..off + SUCH_LAENGE + 3], k, local_max, schwelle_lb, x_abs, &mut phase_out) }
                    } else {
                        grob_4x7_skalar(&x64_chunk[off..off + SUCH_LAENGE + 3], k, local_max, schwelle_lb, x_abs, &mut phase_out)
                    }
                }
                #[cfg(not(target_arch = "x86_64"))]
                {
                    grob_4x7_skalar(&x64_chunk[off..off + SUCH_LAENGE + 3], k, local_max, schwelle_lb, x_abs, &mut phase_out)
                }
            };

            if !active {
                flush_gap(hoechst, &mut prev2, &mut prev1, &mut has_prev1, prev1_m, &mut roh_kandidaten);
                off += step;
                continue;
            }

            for lane in 0..step {
                let g = g0 + lane as i64;
                let m0 = ((g + halb) * faktor) as usize;
                push_pt(m0, x_abs[lane], &mut hoechst, &mut lage_hoechst, &mut prev2, &mut prev1, &mut has_prev1, &mut prev1_m, &mut roh_kandidaten);
                for p in 0..7 {
                    push_pt(
                        m0 + p + 1,
                        phase_out[p][lane],
                        &mut hoechst,
                        &mut lage_hoechst,
                        &mut prev2,
                        &mut prev1,
                        &mut has_prev1,
                        &mut prev1_m,
                        &mut roh_kandidaten,
                    );
                }
            }
            off += step;
        }
        g_base += g_count as i64;
    }

    if has_prev1 {
        let schwelle_lb = (KANDIDATEN_AB - SCHWELLE_RAND) * hoechst.max(max_sample);
        if prev1 >= schwelle_lb && (prev1_m == 0 || prev1 > prev2) {
            roh_kandidaten.push((prev1_m, prev1));
        }
    }

    if hoechst <= 0.0 {
        return (0.0, 0.0, 0, false);
    }

    let schwelle = KANDIDATEN_AB * hoechst;
    roh_kandidaten.retain(|&(_, v)| v >= schwelle);
    roh_kandidaten.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
    let begrenzt = roh_kandidaten.len() > KANDIDATEN_MAX;
    roh_kandidaten.truncate(KANDIDATEN_MAX);

    // Schritt 2: Kandidaten nach ihrem 8er-Raster-Bucket (`m & 7`) gruppieren, damit die
    // 228-KB-Basisvektoren je Bucket im L2-Cache bleiben; Ergebnis wird anschließend sortiert.
    let schritt = (FEIN_TEILE / SUCH_FAKTOR) as i64;
    let mut buckets: [Vec<usize>; SUCH_FAKTOR] = std::array::from_fn(|_| Vec::new());
    for &(m, _) in &roh_kandidaten {
        buckets[m & 7].push(m);
    }
    let mut win64 = vec![0.0f64; FEIN_LAENGE + 32];
    let mut win_start = i64::MIN / 2;
    let mut fein: Vec<(f64, f64)> = Vec::with_capacity(roh_kandidaten.len());
    for b in &buckets {
        for &m in b {
            fein.push(fein_gipfel(x, k, (m as i64 - halb * faktor) * schritt, &mut win64, &mut win_start, avx2));
        }
    }
    fein.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.total_cmp(&b.1)));

    // Schritt 3: die höchsten SHANNON_STELLEN ohne Fenster nachrechnen (exakte Nah-/Fernfeld-Taylor + Multipol).
    let momente = (x.len() >= SHANNON_MULTIPOL_AB).then(|| ShannonMomente::bauen(x));
    let (mut bester, mut beste_lage) = (hoechst, lage_hoechst as f64 / faktor as f64 - halb as f64);
    for &(_, lage) in fein.iter().take(SHANNON_STELLEN) {
        let mut q0 = crate::runden(lage) as i64;
        let (mut wert, mut q_best) = (0.0f64, q0 as f64);
        for _ in 0..=NACHRUECKEN_MAX {
            let werte = shannon_batch_9(x, momente.as_ref(), q0, avx2);
            match gipfel_schritt(&werte, q0, 4) {
                Ok((w, l)) => {
                    wert = w;
                    q_best = l;
                    break;
                }
                Err((neu_q0, w, l)) => {
                    q0 = neu_q0;
                    wert = w;
                    q_best = l;
                }
            }
        }
        if wert > bester {
            bester = wert;
            beste_lage = q_best / FEIN_TEILE as f64;
        }
    }
    (bester, beste_lage, roh_kandidaten.len() as u32, begrenzt)
}

fn kanal_mit_bs(x: &[f32], tp: f64, tp_lage: usize, fs: f64) -> KanalSpitze {
    let (sample, sample_lage) = groesster(x.iter().map(|v| *v as f64));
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

fn verlauf_db(max_l: &[f64], max_r: Option<&[f64]>) -> Vec<f64> {
    if let Some(r) = max_r {
        max_l.iter().zip(r).map(|(&a, &b)| db(a.max(b))).collect()
    } else {
        max_l.iter().map(|&a| db(a)).collect()
    }
}

pub(super) fn auswerten(aufnahme: &Aufnahme, deckel_dbtp: Option<f64>) -> Spitzen {
    let fs_u = aufnahme.fall.abtastrate as usize;
    let fs = fs_u as f64;
    let block = fs_u / 50;

    // Eingang (Dual-Mono-Deduplizierung, Streaming-BS.1770 ohne 4·N-Puffer)
    let (ein, v_ein) = {
        let s: &Stereo = &aufnahme.stimulus;
        let bs_l = bs1770_analysieren(&s.l, block, None);
        let k_l = kanal_mit_bs(&s.l, bs_l.tp, bs_l.tp_lage, fs);
        if s.l == s.r {
            let v = verlauf_db(&bs_l.block_max, None);
            (vec![k_l.clone(), k_l], v)
        } else {
            let bs_r = bs1770_analysieren(&s.r, block, None);
            let k_r = kanal_mit_bs(&s.r, bs_r.tp, bs_r.tp_lage, fs);
            let v = verlauf_db(&bs_l.block_max, Some(&bs_r.block_max));
            (vec![k_l, k_r], v)
        }
    };

    // Ausgang (Dual-Mono-Deduplizierung, Streaming-BS.1770 inkl. Überschreitungs-Läufen)
    let deckel_param = deckel_dbtp.map(|deckel| (10f64.powf(deckel / 20.0), 4 * (fs_u / 1000)));
    let aus_stereo: &Stereo = &aufnahme.antwort;
    let aus_dual_mono = aus_stereo.l == aus_stereo.r;
    let bs_aus_l = bs1770_analysieren(&aus_stereo.l, block, deckel_param);
    let k_aus_l = kanal_mit_bs(&aus_stereo.l, bs_aus_l.tp, bs_aus_l.tp_lage, fs);
    let (ueber_r, aus, v_aus) = if aus_dual_mono {
        let v = verlauf_db(&bs_aus_l.block_max, None);
        (None, vec![k_aus_l.clone(), k_aus_l], v)
    } else {
        let bs_r = bs1770_analysieren(&aus_stereo.r, block, deckel_param);
        let k_r = kanal_mit_bs(&aus_stereo.r, bs_r.tp, bs_r.tp_lage, fs);
        let v = verlauf_db(&bs_aus_l.block_max, Some(&bs_r.block_max));
        (Some(bs_r.ueber), vec![k_aus_l, k_r], v)
    };

    let (ein_gesamt, aus_gesamt) = (gesamt(&ein), gesamt(&aus));
    let ueber = deckel_dbtp.map(|deckel| {
        let mut alle: Vec<(usize, u32, usize, f64)> = Vec::new();
        if let Some(stellen_r) = ueber_r {
            alle.extend(bs_aus_l.ueber.into_iter().map(|(von, bis, spitze)| (von, 0u32, bis, spitze)));
            alle.extend(stellen_r.into_iter().map(|(von, bis, spitze)| (von, 1u32, bis, spitze)));
            alle.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
        } else {
            alle.reserve(bs_aus_l.ueber.len() * 2);
            for (von, bis, spitze) in bs_aus_l.ueber {
                alle.push((von, 0, bis, spitze));
                alle.push((von, 1, bis, spitze));
            }
        }
        let dauer = |von: usize, bis: usize| (bis - von + 1) as f64 / (4.0 * fs);
        Ueber {
            ueberschreitung_db: aus_gesamt.true_peak_dbtp - deckel,
            ueberschreitung_genau_db: aus_gesamt.genau_dbtp - deckel,
            anzahl: alle.len() as u32,
            dauer_s: alle.iter().map(|s| dauer(s.0, s.2)).sum(),
            stellen: alle
                .iter()
                .take(STELLEN_MAX)
                .map(|&(von, c, bis, spitze)| UeberStelle {
                    kanal: c,
                    zeit_s: (von as f64 - BS1770_MITTE) / 4.0 / fs,
                    dauer_s: dauer(von, bis),
                    spitze_dbtp: db(spitze),
                })
                .collect(),
        }
    });
    Spitzen {
        ein,
        aus,
        ein_gesamt,
        aus_gesamt,
        deckel_dbtp,
        ueber,
        verlauf: SpitzenVerlauf {
            zeit_s: (0..v_aus.len()).map(|b| (b * block.max(1)) as f64 / fs).collect(),
            ein_dbtp: v_ein,
            aus_dbtp: v_aus,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bessel_und_kern() {
        assert_eq!(bessel_i0(0.0), 1.0);
        assert!((bessel_i0(1.0) - 1.266_065_877_752_008_4).abs() < 1e-15);
        assert!((bessel_i0(12.0) - 18_948.925_349_296_31).abs() / 18_948.9 < 1e-13);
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
            let summe: f64 = BS1770_PHASEN[p].iter().sum();
            assert!((summe - 1.0).abs() < 0.03, "Phase {p}: {summe}");
        }
    }

    #[test]
    fn sinus_fs_viertel_45_grad() {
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

    #[test]
    fn fein_kubik_basis_stimmt_mit_direkter_summe_auf_1e13() {
        let n = 12_000usize;
        let x: Vec<f32> = (0..n).map(|i| ((i as f64 * 0.43).sin() * 0.6 + (i as f64 * 1.91).cos() * 0.35) as f32).collect();
        let k = kerne();
        let mut win64 = vec![0.0f64; FEIN_LAENGE + 32];
        #[cfg(target_arch = "x86_64")]
        let avx2 = std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma");
        #[cfg(not(target_arch = "x86_64"))]
        let avx2 = false;

        let fein_direkt = |q: i64| -> f64 {
            let ganz = q.div_euclid(FEIN_TEILE as i64);
            let bruch = q.rem_euclid(FEIN_TEILE as i64) as usize;
            if bruch == 0 {
                return if ganz >= 0 && (ganz as usize) < x.len() { (x[ganz as usize] as f64).abs() } else { 0.0 };
            }
            let tab = &k.fein_rev[bruch];
            let n0 = ganz - FEIN_HALB as i64 + 1;
            let mut sum = 0.0f64;
            for j in 0..FEIN_LAENGE {
                let idx = n0 + j as i64;
                if idx >= 0 && (idx as usize) < x.len() {
                    sum += x[idx as usize] as f64 * tab[j];
                }
            }
            sum.abs()
        };

        for g0 in [-5i64, 0, 100, 6000, n as i64 - 1, n as i64 + 3] {
            let base = g0 - FEIN_HALB as i64 - 8;
            fuelle_win64(&x, base, &mut win64);
            for b in 0..SUCH_FAKTOR {
                let q0 = g0 * FEIN_TEILE as i64 + (b * (FEIN_TEILE / SUCH_FAKTOR)) as i64;
                let fast = fein_werte_17_raster(&win64, base, k, q0, avx2);
                let fast_in = (g0 >= FEIN_HALB as i64 && g0 + (FEIN_HALB as i64) < n as i64)
                    .then(|| fein_werte_17_raster_innen(&x, k, q0, avx2));
                for slot in 0..17 {
                    let exact = fein_direkt(q0 + slot as i64 - 8);
                    assert!(
                        (fast[slot] - exact).abs() < 1e-13,
                        "g0={g0} b={b} slot={slot}: fast={} exact={} diff={:e}",
                        fast[slot],
                        exact,
                        (fast[slot] - exact).abs()
                    );
                    if let Some(fi) = fast_in {
                        assert!(
                            (fi[slot] - exact).abs() < 1e-13,
                            "innen g0={g0} b={b} slot={slot}: fast={} exact={} diff={:e}",
                            fi[slot],
                            exact,
                            (fi[slot] - exact).abs()
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn shannon_multipol_stimmt_mit_direkter_summe_auf_1e13() {
        let n = 65_555usize;
        let x: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f64;
                (0.4 * (0.37 * t).sin() + 0.35 * (1.13 * t + 0.5).cos() + 0.2 * ((i * 7919) % 101) as f64 / 100.0 - 0.1) as f32
            })
            .collect();
        let mom = ShannonMomente::bauen(&x);
        #[cfg(target_arch = "x86_64")]
        let avx2 = std::arch::is_x86_feature_detected!("avx2") && std::arch::is_x86_feature_detected!("fma");
        #[cfg(not(target_arch = "x86_64"))]
        let avx2 = false;

        for q0 in [-128i64, 0, 32, 4096 * 64 + 17, 32_000 * 64 + 31, (n as i64 - 5) * 64 + 29, (n as i64 + 2) * 64 + 5] {
            let fast = shannon_batch_9(&x, Some(&mom), q0, avx2);
            let fast_no_mom = shannon_batch_9(&x, None, q0, avx2);
            for j in -4i64..=4 {
                let slot = (j + 4) as usize;
                let exact = shannon(&x, (q0 + j) as f64 / FEIN_TEILE as f64).abs();
                assert!((fast[slot] - exact).abs() < 1e-13, "q0={q0} j={j}: multipol {} vs exakt {}", fast[slot], exact);
                assert!((fast_no_mom[slot] - exact).abs() < 1e-13, "q0={q0} j={j}: taylor {} vs exakt {}", fast_no_mom[slot], exact);
            }
        }
    }

    #[test]
    fn bs1770_streaming_und_ueberabtasten_sind_identisch_zu_referenz() {
        let x: Vec<f32> = (0..2537).map(|i| ((i as f64 * 0.71).sin() * 0.7 + (i as f64 * 1.9).cos() * 0.25) as f32).collect();
        let y4 = bs1770_ueberabtasten(&x);
        assert_eq!(y4.len(), 4 * (x.len() + 12));
        let mut ref_max = 0.0f64;
        let mut ref_lage = 0usize;
        for n in 0..x.len() + 12 {
            for (p, phase) in BS1770_PHASEN.iter().enumerate() {
                let mut summe = 0.0f64;
                for (j, &c) in phase.iter().enumerate() {
                    if n >= j && n - j < x.len() {
                        summe += c * x[n - j] as f64;
                    }
                }
                assert!((y4[4 * n + p] - summe).abs() < 1e-14, "n={n} p={p}");
                if summe.abs() > ref_max {
                    ref_max = summe.abs();
                    ref_lage = 4 * n + p;
                }
            }
        }
        assert!((bs1770_true_peak(&x) - ref_max).abs() < 1e-14);
        let strom = bs1770_analysieren(&x, 960, Some((0.5, 192)));
        assert!((strom.tp - ref_max).abs() < 1e-14);
        assert_eq!(strom.tp_lage, ref_lage);
    }

    #[test]
    fn fein_symmetrie_exakt() {
        let k = kerne();
        let i0_fein = bessel_i0(FEIN_BETA);
        for f in [1usize, 7, 32, 33, 63] {
            for j in [0usize, 1, 100, 4095, 4096, 8191] {
                let i = FEIN_LAENGE - 1 - j;
                let soll = kern_mit(f as f64 / FEIN_TEILE as f64 + i as f64 - FEIN_HALB as f64, FEIN_HALB, FEIN_BETA, i0_fein);
                assert!((k.fein_rev[f][j] - soll).abs() < 1e-15, "f={f} j={j}");
            }
        }
    }
}
