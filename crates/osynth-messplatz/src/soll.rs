//! Sollwerte der Prüfgeräte, gerechnet aus den Formeln in `docs/messplatz-verfahren.md`
//! (Abschnitt „Sollwerte“), nicht aus dem Zeitbereich. Paket Referenz.
//!
//! Kein Sollwert entsteht, indem ein Gerät aus [`crate::referenz`] läuft:
//!
//! * [`frequenzgang`]: Übertragungsfunktion der Koeffizienten auf dem Einheitskreis
//! * [`spektrum`]: Fourier-Koeffizienten der Kennlinie, auf die Frequenzpunkte gefaltet
//! * [`kennlinie`], [`sollminderung`]: Formel der statischen Kennlinie
//! * [`minderung_nach_sprung`], [`zeitkonstanten`]: exponentieller Verlauf nach einem Pegelsprung
use crate::referenz::Referenz;
use crate::referenz::filter::{Biquad, kette, linfir, weiche};
use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use std::f64::consts::PI;

/// Komplexe Zahl (Real, Imaginär).
pub type Komplex = (f64, f64);

fn mal(a: Komplex, b: Komplex) -> Komplex {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

fn durch(a: Komplex, b: Komplex) -> Komplex {
    let n = b.0 * b.0 + b.1 * b.1;
    ((a.0 * b.0 + a.1 * b.1) / n, (a.1 * b.0 - a.0 * b.1) / n)
}

/// a + b + c ohne Auslöschung: Summe mit mitgeführtem Rundungsfehler (TwoSum nach Knuth).
fn summe3(a: f64, b: f64, c: f64) -> f64 {
    fn zwei(a: f64, b: f64) -> (f64, f64) {
        let s = a + b;
        let bb = s - a;
        (s, (a - (s - bb)) + (b - bb))
    }
    let (s, e1) = zwei(a, b);
    let (s, e2) = zwei(s, c);
    s + (e1 + e2)
}

/// c0 + c1·z⁻¹ + c2·z⁻² bei z = e^(jω), ω = 2π·x mit x = f/fs.
///
/// Direkt eingesetzt löscht sich die Summe tief im Sperrbereich aus (Hochpass bei tiefen
/// Frequenzen: (1 − z⁻¹)² ist winzig gegen die Einzelwerte). Deshalb wird das Polynom unterhalb
/// von fs/4 nach u = 1 − z⁻¹ entwickelt und darüber nach v = 1 + z⁻¹; u und v kommen aus dem
/// halben Winkel und sind auch nahe 0 genau.
fn polynom(c0: f64, c1: f64, c2: f64, x: f64) -> Komplex {
    if x <= 0.25 {
        let (s, c) = (PI * x).sin_cos();
        // u = 1 − e^(−jω) = 2·sin(ω/2)·(sin(ω/2) + j·cos(ω/2))
        let u = (2.0 * s * s, 2.0 * s * c);
        let u2 = mal(u, u);
        let (k0, k1) = (summe3(c0, c1, c2), summe3(c1, c2, c2));
        (k0 - k1 * u.0 + c2 * u2.0, -k1 * u.1 + c2 * u2.1)
    } else {
        let s = (PI * x).sin();
        // cos(ω/2) = sin(π·(1/2 − x)): nahe fs/2 genau, weil die Differenz exakt ist
        let c = (PI * (0.5 - x)).sin();
        // v = 1 + e^(−jω) = 2·cos(ω/2)·(cos(ω/2) − j·sin(ω/2))
        let v = (2.0 * c * c, -2.0 * c * s);
        let v2 = mal(v, v);
        let (k0, k1) = (summe3(c0, -c1, c2), summe3(c1, -c2, -c2));
        (k0 + k1 * v.0 + c2 * v2.0, k1 * v.1 + c2 * v2.1)
    }
}

/// H(e^(jω)) eines Abschnitts bei x = f/fs.
fn abschnitt(b: &Biquad, x: f64) -> Komplex {
    durch(polynom(b.b0, b.b1, b.b2, x), polynom(1.0, b.a1, b.a2, x))
}

/// H(e^(jω)) eines linearen Prüfgeräts an den Frequenzen `frequenz_hz`, **ohne** Abzug einer
/// Latenz (die Verzögerung liefert also e^(−jωN)). `None` für nichtlineare Geräte und für
/// Geräte mit ungültigen Werten.
pub fn frequenzgang(geraet: &Referenz, abtastrate: u32, frequenz_hz: &[f64]) -> Option<Vec<Komplex>> {
    geraet.pruefen(abtastrate).ok()?;
    let fs = abtastrate as f64;
    match *geraet {
        Referenz::Durch => Some(vec![(1.0, 0.0); frequenz_hz.len()]),
        Referenz::Verzoegerung { samples } => Some(
            frequenz_hz
                .iter()
                .map(|f| {
                    // Winkel −2π·f·N/fs; ganze Umdrehungen fallen vor dem Sinus weg
                    let umdrehungen = f / fs * samples as f64;
                    let w = -2.0 * PI * (umdrehungen - umdrehungen.floor());
                    (w.cos(), w.sin())
                })
                .collect(),
        ),
        Referenz::Glocke { .. } | Referenz::TiefenShelf { .. } | Referenz::HoehenShelf { .. } | Referenz::Hochpass { .. } | Referenz::Tiefpass { .. } => {
            let k = kette(geraet, abtastrate).ok()??;
            Some(frequenz_hz.iter().map(|f| k.abschnitte().iter().fold((1.0, 0.0), |h, b| mal(h, abschnitt(b, f / fs)))).collect())
        }
        Referenz::LinFir { f0, samples } => {
            let mut h = vec![0.0; 2 * samples as usize + 1];
            linfir(f0, samples as usize, fs, &mut h);
            Some(
                frequenz_hz
                    .iter()
                    .map(|f| {
                        // Σ h[i] · e^(−jωi), der Winkel aus dem ganzzahligen Rest gebildet
                        let x = f / fs;
                        h.iter().enumerate().fold((0.0, 0.0), |(re, im), (i, c)| {
                            let u = x * i as f64;
                            let w = -2.0 * PI * (u - u.floor());
                            (re + c * w.cos(), im + c * w.sin())
                        })
                    })
                    .collect(),
            )
        }
        Referenz::Weiche { f0, typ, zweig } => {
            let (t, h) = (weiche(false, typ, f0, fs), weiche(true, typ, f0, fs));
            let (g_tief, g_hoch) = crate::referenz::weichen_anteile(zweig);
            let kette_h = |k: &crate::referenz::filter::Kette, x: f64| k.abschnitte().iter().fold((1.0, 0.0), |h, b| mal(h, abschnitt(b, x)));
            Some(
                frequenz_hz
                    .iter()
                    .map(|f| {
                        let (ht, hh) = (kette_h(&t, f / fs), kette_h(&h, f / fs));
                        (g_tief * ht.0 + g_hoch * hh.0, g_tief * ht.1 + g_hoch * hh.1)
                    })
                    .collect(),
            )
        }
        Referenz::Kubik | Referenz::Clip { .. } | Referenz::Tanh { .. } | Referenz::Kompressor { .. } | Referenz::Bandkompressor { .. } => None,
    }
}

/// Verstärkung der K-Bewertung (beide Stufen) bei der Frequenz `frequenz_hz`, in dB.
pub fn k_bewertung_db(abtastrate: u32, frequenz_hz: f64) -> f64 {
    let x = frequenz_hz / abtastrate as f64;
    let h = crate::analyse::lautheit::k_bewertung(abtastrate).iter().fold((1.0, 0.0), |h, b| mal(h, abschnitt(b, x)));
    crate::db((h.0 * h.0 + h.1 * h.1).sqrt())
}

/// Lautheit eines eingeschwungenen Sinus mit den Spitzen-Amplituden `amplitude_l` und
/// `amplitude_r` in LUFS: −0,691 + 10·log10((a_l² + a_r²)/2) + Verstärkung der K-Bewertung.
pub fn lautheit_sinus(abtastrate: u32, frequenz_hz: f64, amplitude_l: f64, amplitude_r: f64) -> f64 {
    crate::analyse::lautheit::VERSATZ + crate::db_leistung((amplitude_l * amplitude_l + amplitude_r * amplitude_r) / 2.0) + k_bewertung_db(abtastrate, frequenz_hz)
}

/// Sollwerte des Vor- und Nachschwingens eines linearphasigen FIR aus seinen Koeffizienten:
/// (Energie vor der Spitze in dB, Dauern vor der Spitze in Samples je Schwelle). Die Antwort ist
/// um die Mitte symmetrisch, die Energie davor also (E − h_mitte²)/2; nach der Spitze dasselbe.
pub fn vorecho_linfir(geraet: &Referenz, abtastrate: u32, schwellen_db: &[f64]) -> Option<(f64, Vec<usize>)> {
    let Referenz::LinFir { f0, samples } = *geraet else { return None };
    geraet.pruefen(abtastrate).ok()?;
    let halb = samples as usize;
    let mut h = vec![0.0; 2 * halb + 1];
    linfir(f0, halb, abtastrate as f64, &mut h);
    let gesamt: f64 = h.iter().map(|v| v * v).sum();
    let mitte = h[halb];
    let vor = crate::db_leistung((gesamt - mitte * mitte) / 2.0 / gesamt);
    let dauern = schwellen_db.iter().map(|s| halb - h.iter().position(|v| v.abs() >= mitte.abs() * 10f64.powf(s / 20.0)).unwrap_or(halb).min(halb)).collect();
    Some((vor, dauern))
}

/// Wert der idealen bandbegrenzten Interpolation (Whittaker-Shannon) eines endlichen Signals
/// an der Stelle `t` (in Samples): Σ x[n] · si(t − n) über alle Samples, ohne Fenster.
pub fn shannon(x: &[f32], t: f64) -> f64 {
    if t == t.floor() {
        return if t >= 0.0 && (t as usize) < x.len() { x[t as usize] as f64 } else { 0.0 };
    }
    // sin(π(t − n)) = sin(πt) · (−1)^n
    let mut summe = 0.0f64;
    for (n, v) in x.iter().enumerate() {
        if *v != 0.0 {
            let glied = *v as f64 / (t - n as f64);
            summe += if n % 2 == 0 { glied } else { -glied };
        }
    }
    (PI * t).sin() / PI * summe
}

/// Höchster Wert zwischen den Samples der Folge „Wechsel“ (+a, −a … mit Phasensprung nach
/// `halb` Samples): in der Mitte zwischen den beiden gleichen Samples addieren sich alle
/// Glieder der Interpolation, (4a/π) · Σ_{k<halb} 1/(2k + 1).
pub fn wechsel_spitze(halb: usize, amplitude: f64) -> f64 {
    4.0 * amplitude / PI * (0..halb).map(|k| 1.0 / (2 * k + 1) as f64).sum::<f64>()
}

/// Sollspektrum des Verzerrers `kubik` (y = x − x³/3) für zwei Töne
/// `amplitude_a · sin(2π·bin_a·n/M) + amplitude_b · sin(2π·bin_b·n/M)`: Sinus-Amplitude mit
/// Vorzeichen je Frequenzpunkt 0 … M/2, gefaltete Anteile eingerechnet.
///
/// Mit A und B als Phasen der Töne: y enthält (a − a³/4 − ab²/2)·sin A, (b − b³/4 − a²b/2)·sin B,
/// a³/12·sin 3A, b³/12·sin 3B, a²b/4·[sin(2A + B) − sin(2A − B)], ab²/4·[sin(2B + A) − sin(2B − A)].
pub fn spektrum_zweiton_kubik(amplitude_a: f64, amplitude_b: f64, bin_a: usize, bin_b: usize, fenster: usize) -> Vec<f64> {
    let (a, b) = (amplitude_a, amplitude_b);
    let mut soll = vec![0.0; fenster / 2 + 1];
    let mut lege = |p: i64, q: i64, wert: f64| {
        let roh = p * bin_a as i64 + q * bin_b as i64;
        // sin(−x) = −sin(x)
        let (betrag, vz) = (roh.unsigned_abs() as usize, if roh < 0 { -1.0 } else { 1.0 });
        let j = betrag % fenster;
        if j == 0 || 2 * j == fenster {
            return;
        }
        if 2 * j > fenster { soll[fenster - j] -= vz * wert } else { soll[j] += vz * wert }
    };
    lege(1, 0, a - a * a * a / 4.0 - a * b * b / 2.0);
    lege(0, 1, b - b * b * b / 4.0 - a * a * b / 2.0);
    lege(3, 0, a * a * a / 12.0);
    lege(0, 3, b * b * b / 12.0);
    lege(2, 1, a * a * b / 4.0);
    lege(2, -1, -a * a * b / 4.0);
    lege(1, 2, a * b * b / 4.0);
    lege(-1, 2, -a * b * b / 4.0);
    soll
}

/// Fourier-Koeffizient b_m (m ungerade) des harten Clips bei ±`schwelle` für einen Sinus der
/// Amplitude `a` > `schwelle`, θ0 = arcsin(schwelle/a):
///
/// b_m = (2a / (π·m)) · [ sin((m−1)θ0)/(m−1) + sin((m+1)θ0)/(m+1) ], für m = 1 ist der erste
/// Bruch θ0.
///
/// Das ist dieselbe Zahl wie die Formel im Verfahren, nur ohne Auslöschung bei hohen Ordnungen
/// (dort heben sich die Glieder der Größe 1/m gegenseitig auf, übrig bleibt 1/m²).
pub fn clip_koeffizient(a: f64, schwelle: f64, m: usize) -> f64 {
    let t = (schwelle / a).asin();
    let mf = m as f64;
    let erster = if m == 1 { t } else { ((mf - 1.0) * t).sin() / (mf - 1.0) };
    2.0 * a / (PI * mf) * (erster + ((mf + 1.0) * t).sin() / (mf + 1.0))
}

/// Anzahl der Stützstellen K, mit der [`tanh_koeffizienten`] für das Produkt `ga` = drive ·
/// Amplitude auf Rundungsgenauigkeit kommt.
///
/// tanh(ga·sin θ) ist in einem Streifen um die reelle Achse analytisch; die nächsten Pole liegen
/// bei Im θ = ± arsinh(π/(2·ga)). Die Koeffizienten fallen deshalb wie e^(−m·arsinh(π/(2·ga))),
/// und ab m = 48/arsinh(…) liegen sie unter 10⁻²⁰. K ist die nächste Zweierpotenz darüber,
/// mindestens 64, höchstens 2²².
pub fn tanh_stuetzstellen(ga: f64) -> usize {
    let rate = (PI / (2.0 * ga.abs())).asinh();
    let noetig = if rate > 0.0 { (48.0 / rate).ceil() } else { f64::INFINITY };
    let noetig = noetig.clamp(64.0, (1u64 << 22) as f64) as usize;
    noetig.next_power_of_two()
}

/// Fourier-Koeffizienten b_m = (2/π)·∫₀^π tanh(ga·sin θ)·sin(mθ) dθ für m = 0 … K − 1
/// (Index = Ordnung, gerade Ordnungen sind 0), mit der Trapezregel auf K gleichen Abständen
/// über [0, π]. Gerechnet als Fourier-Transformation der ungerade fortgesetzten Funktion
/// (2K Punkte über eine Periode); das ist dieselbe Summe.
///
/// Der Fehler der Trapezregel ist die Summe der Koeffizienten jenseits von K (sie falten
/// zurück), mit K aus [`tanh_stuetzstellen`] also unter der Rundung.
pub fn tanh_koeffizienten(ga: f64, stuetzstellen: usize) -> Vec<f64> {
    let k = stuetzstellen.max(2);
    let n = 2 * k;
    let mut puffer: Vec<Complex<f64>> = (0..n)
        .map(|i| {
            // sin(π·i/K) symmetrisch gebildet, damit die Funktion exakt ungerade ist
            let j = if i < k { i } else { i - k };
            let j = if 2 * j > k { k - j } else { j };
            let s = (PI * j as f64 / k as f64).sin();
            let s = if i < k { s } else { -s };
            Complex::new((ga * s).tanh(), 0.0)
        })
        .collect();
    FftPlanner::new().plan_fft_forward(n).process(&mut puffer);
    // Σ g[i]·e^(−jπ·m·i/K) = −j·K·b_m
    (0..k).map(|m| if m % 2 == 1 { -puffer[m].im / k as f64 } else { 0.0 }).collect()
}

/// Ordnung m auf ihren Frequenzpunkt legen: j = (m·bin) mod fenster; über fenster/2 landet der
/// Anteil mit umgekehrtem Vorzeichen auf fenster − j. Auf j = 0 und j = fenster/2 ist der
/// abgetastete Sinus überall 0 und trägt nichts bei.
fn falten(soll: &mut [f64], bin: usize, fenster: usize, m: usize, b: f64) {
    let j = ((m as u128 * bin as u128) % fenster as u128) as usize;
    if j == 0 || 2 * j == fenster {
        return;
    }
    if 2 * j > fenster {
        soll[fenster - j] -= b;
    } else {
        soll[j] += b;
    }
}

/// Sollspektrum eines statischen Verzerrers für den Ton `amplitude · sin(2π · bin · n / fenster)`:
/// Sinus-Amplitude mit Vorzeichen je Frequenzpunkt j = 0 … fenster/2 (Index = Punkt), gefaltete
/// Anteile eingerechnet (Ordnungen bis 4 · fenster). `None` für Geräte mit Gedächtnis.
///
/// Der Ausgang im Messfenster ist damit Σ_j soll[j] · sin(2π · j · n / fenster); Cosinus-Anteile
/// gibt es nicht, weil alle Kennlinien ungerade sind.
pub fn spektrum(geraet: &Referenz, amplitude: f64, bin: usize, fenster: usize) -> Option<Vec<f64>> {
    if fenster < 2 || !fenster.is_multiple_of(2) || !amplitude.is_finite() {
        return None;
    }
    geraet.pruefen(1).ok()?;
    let mut soll = vec![0.0; fenster / 2 + 1];
    let a = amplitude.abs();
    let vorzeichen = if amplitude < 0.0 { -1.0 } else { 1.0 };
    let hoechste = 4 * fenster;
    match *geraet {
        Referenz::Durch => falten(&mut soll, bin, fenster, 1, amplitude),
        Referenz::Kubik => {
            falten(&mut soll, bin, fenster, 1, amplitude - amplitude * amplitude * amplitude / 4.0);
            falten(&mut soll, bin, fenster, 3, amplitude * amplitude * amplitude / 12.0);
        }
        Referenz::Clip { schwelle } => {
            if a <= schwelle {
                falten(&mut soll, bin, fenster, 1, amplitude);
            } else {
                for m in (1..=hoechste).step_by(2) {
                    falten(&mut soll, bin, fenster, m, vorzeichen * clip_koeffizient(a, schwelle, m));
                }
            }
        }
        Referenz::Tanh { drive } => {
            let ga = drive * amplitude;
            let b = tanh_koeffizienten(ga, tanh_stuetzstellen(ga));
            for m in (1..=hoechste.min(b.len() - 1)).step_by(2) {
                falten(&mut soll, bin, fenster, m, b[m]);
            }
        }
        _ => return None,
    }
    Some(soll)
}

/// Sollminderung c (≤ 0, ohne Aufholverstärkung) der statischen Kennlinie des
/// Kompressor-Prüfgeräts für den Eingangspegel `ein_dbfs`: c = y(x) − x mit der Kennlinie aus
/// Abschnitt 4 des Verfahrens. `None` für andere Geräte.
pub fn sollminderung(geraet: &Referenz, ein_dbfs: f64) -> Option<f64> {
    let (Referenz::Kompressor { schwelle_db: t, ratio, knie_db: w, .. } | Referenz::Bandkompressor { schwelle_db: t, ratio, knie_db: w, .. }) = *geraet else { return None };
    let s = 1.0 / ratio;
    let x = ein_dbfs;
    let y = if x <= t - w / 2.0 {
        x
    } else if x < t + w / 2.0 {
        x + (s - 1.0) * (x - t + w / 2.0).powi(2) / (2.0 * w)
    } else {
        t + s * (x - t)
    };
    Some(y - x)
}

/// Ausgangspegel der statischen Kennlinie des Kompressor-Prüfgeräts für den Eingangspegel
/// `ein_dbfs` (Spitze eines Sinus der Prüffrequenz), einschließlich Aufholverstärkung.
/// `None` für andere Geräte.
pub fn kennlinie(geraet: &Referenz, ein_dbfs: f64) -> Option<f64> {
    let Referenz::Kompressor { aufholung_db, .. } = *geraet else { return None };
    Some(ein_dbfs + sollminderung(geraet, ein_dbfs)? + aufholung_db)
}

/// Zeitkonstanten des Kompressor-Prüfgeräts in Sekunden: (Attack, Release). Mit ihnen läuft die
/// Pegelminderung in dB exponentiell auf ihren Sollwert zu: Attack, wenn die Minderung zunimmt,
/// Release, wenn sie abnimmt. `None` für andere Geräte.
pub fn zeitkonstanten(geraet: &Referenz) -> Option<(f64, f64)> {
    let (Referenz::Kompressor { attack_s, release_s, .. } | Referenz::Bandkompressor { attack_s, release_s, .. }) = *geraet else { return None };
    Some((attack_s, release_s))
}

/// Pegelminderung g (dB, ≤ 0, ohne Aufholverstärkung) des Kompressor-Prüfgeräts `n` Samples,
/// nachdem der Detektor den neuen Pegel `pegel_dbfs` vollständig sieht.
///
/// `g_start_db` ist die Minderung am letzten Sample davor. Sieht der Detektor den neuen Pegel
/// ab Sample n0 (eine Viertelperiode nach dem Sprung), dann ist `g_start_db` = g[n0 − 1] und das
/// Ergebnis g[n0 − 1 + n] = c + (g_start − c) · e^(−n / (tau · fs)), mit der Sollminderung c
/// zum neuen Pegel und tau = Attack für c < g_start, sonst Release. `None` für andere Geräte.
pub fn minderung_nach_sprung(geraet: &Referenz, abtastrate: u32, g_start_db: f64, pegel_dbfs: f64, n: usize) -> Option<f64> {
    let c = sollminderung(geraet, pegel_dbfs)?;
    let (attack, release) = zeitkonstanten(geraet)?;
    let tau = if c < g_start_db { attack } else { release };
    Some(c + (g_start_db - c) * (-(n as f64) / (tau * abtastrate as f64)).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Die auslöschungsfreie Form des Clip-Koeffizienten ist die Formel aus dem Verfahren.
    #[test]
    fn clip_koeffizient_ist_die_formel_des_verfahrens() {
        for (a, s) in [(0.75f64, 0.5f64), (1.0, 0.5), (2.0, 0.1), (0.50001, 0.5)] {
            let t = (s / a).asin();
            let b1 = 2.0 * a / PI * (t + t.sin() * t.cos());
            assert!((clip_koeffizient(a, s, 1) - b1).abs() < 1e-15, "b1 bei a={a}");
            for m in (3..2000usize).step_by(2) {
                let mf = m as f64;
                let verfahren = 4.0 / PI * (a * (((mf - 1.0) * t).sin() / (2.0 * (mf - 1.0)) - ((mf + 1.0) * t).sin() / (2.0 * (mf + 1.0))) + s * (mf * t).cos() / mf);
                assert!((clip_koeffizient(a, s, m) - verfahren).abs() < 1e-15, "b{m} bei a={a}: {} gegen {verfahren}", clip_koeffizient(a, s, m));
            }
        }
    }

    /// Das Polynom in u und v ist dasselbe wie direkt eingesetzt (wo direkt genau genug ist).
    #[test]
    fn polynom_wie_direkt_eingesetzt() {
        for (c0, c1, c2) in [(0.3, -0.7, 0.9), (1.0, -1.9, 0.95), (0.2, 0.4, 0.2)] {
            for i in 1..200 {
                let x = i as f64 / 400.0;
                let w = 2.0 * PI * x;
                let direkt = (c0 + c1 * w.cos() + c2 * (2.0 * w).cos(), -c1 * w.sin() - c2 * (2.0 * w).sin());
                let p = polynom(c0, c1, c2, x);
                assert!((p.0 - direkt.0).abs() < 1e-14 && (p.1 - direkt.1).abs() < 1e-14, "x={x}: {p:?} gegen {direkt:?}");
            }
        }
    }
}
