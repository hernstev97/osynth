//! Verfahren 11: Lautheit nach ITU-R BS.1770 und EBU R 128: Momentan- und Kurzzeit-Lautheit,
//! integrierte Lautheit mit absolutem und relativem Tor, Lautheitsbereich nach EBU Tech 3342,
//! höchster True Peak. Jeweils für Testsignal und Antwort.
use super::spitzen::bs1770_true_peak;
use crate::aufnahme::{Aufnahme, Ziel};
use crate::ergebnis::{LautVerlauf, LautWerte, Lautheit, Urteil};
use crate::referenz::filter::Biquad;
use crate::{DB_BODEN, db, runden};
use std::f64::consts::PI;

/// Absolutes Tor in LUFS.
pub const TOR_ABSOLUT: f64 = -70.0;
/// Relatives Tor der integrierten Lautheit in LU unter dem Wert nach dem absoluten Tor.
pub const TOR_RELATIV: f64 = -10.0;
/// Relatives Tor des Lautheitsbereichs.
pub const TOR_RELATIV_LRA: f64 = -20.0;
/// Perzentile des Lautheitsbereichs.
pub const LRA_UNTEN: f64 = 10.0;
pub const LRA_OBEN: f64 = 95.0;
/// Konstante aus BS.1770: hebt die Verstärkung der K-Bewertung bei 997 Hz auf.
pub const VERSATZ: f64 = -0.691;

/// Die zwei Stufen der K-Bewertung für eine Abtastrate.
///
/// (B) Bei 48 kHz die Koeffizienten aus ITU-R BS.1770-5, Tabellen 1 und 2. (A) Für andere
/// Abtastraten nennt die Empfehlung keine Werte („same frequency response“); hier entstehen sie
/// aus den analogen Kennwerten, die die Tabellenwerte bei 48 kHz wiedergeben (Kuhglocke bei
/// 1681,97 Hz mit +4,0 dB und Güte 0,7072; Hochpass bei 38,14 Hz mit Güte 0,5003), über die
/// bilineare Transformation mit Vorverzerrung. So rechnet auch die verbreitete Bibliothek
/// libebur128. Der Test `k_bewertung_bei_48k_ist_die_tabelle` belegt die Übereinstimmung.
pub fn k_bewertung(abtastrate: u32) -> [Biquad; 2] {
    if abtastrate == 48_000 {
        return [
            Biquad { b0: 1.53512485958697, b1: -2.69169618940638, b2: 1.19839281085285, a1: -1.69065929318241, a2: 0.73248077421585 },
            Biquad { b0: 1.0, b1: -2.0, b2: 1.0, a1: -1.99004745483398, a2: 0.99007225036621 },
        ];
    }
    k_bewertung_formel(abtastrate as f64)
}

/// K-Bewertung aus den analogen Kennwerten (siehe [`k_bewertung`]).
pub fn k_bewertung_formel(fs: f64) -> [Biquad; 2] {
    let (f0, g_db, q) = (1681.974450955533, 3.999843853973347, 0.7071752369554196);
    let k = (PI * f0 / fs).tan();
    let vh = 10f64.powf(g_db / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let stufe1 = Biquad { b0: (vh + vb * k / q + k * k) / a0, b1: 2.0 * (k * k - vh) / a0, b2: (vh - vb * k / q + k * k) / a0, a1: 2.0 * (k * k - 1.0) / a0, a2: (1.0 - k / q + k * k) / a0 };
    let (f0, q) = (38.13547087602444, 0.5003270373238773);
    let k = (PI * f0 / fs).tan();
    let a0 = 1.0 + k / q + k * k;
    let stufe2 = Biquad { b0: 1.0, b1: -2.0, b2: 1.0, a1: 2.0 * (k * k - 1.0) / a0, a2: (1.0 - k / q + k * k) / a0 };
    [stufe1, stufe2]
}

/// Laufende Summe der Quadrate des K-bewerteten Kanals: s[n] = Σ_{i<n} y[i]².
fn quadratsumme(x: &[f32], filter: &[Biquad; 2]) -> Vec<f64> {
    let mut z = [[0.0f64; 2]; 2];
    let mut s = Vec::with_capacity(x.len() + 1);
    let mut summe = 0.0f64;
    s.push(0.0);
    for v in x {
        let mut y = *v as f64;
        for (f, z) in filter.iter().zip(z.iter_mut()) {
            y = f.schritt(z, y);
        }
        summe += y * y;
        s.push(summe);
    }
    s
}

/// Lautheit eines mittleren Quadrats (Summe über die Kanäle) in LUFS.
fn lufs(z: f64) -> f64 {
    if z > 0.0 { (VERSATZ + 10.0 * z.log10()).max(DB_BODEN) } else { DB_BODEN }
}

/// Mittleres Quadrat (Summe beider Kanäle) je Fenster der Länge `fenster`, alle `schritt` Samples.
fn bloecke(s: &[Vec<f64>; 2], fenster: usize, schritt: usize) -> Vec<f64> {
    let n = s[0].len() - 1;
    if fenster == 0 || schritt == 0 || n < fenster {
        return Vec::new();
    }
    (0..=(n - fenster) / schritt).map(|j| s.iter().map(|k| (k[j * schritt + fenster] - k[j * schritt]) / fenster as f64).sum()).collect()
}

/// Integrierte Lautheit nach BS.1770 aus den mittleren Quadraten der 400-ms-Blöcke:
/// (Lautheit, Blöcke nach beiden Toren).
pub fn integriert(z: &[f64]) -> (Option<f64>, u32) {
    let ueber_absolut: Vec<f64> = z.iter().copied().filter(|z| lufs(*z) > TOR_ABSOLUT).collect();
    if ueber_absolut.is_empty() {
        return (None, 0);
    }
    let schwelle = lufs(ueber_absolut.iter().sum::<f64>() / ueber_absolut.len() as f64) + TOR_RELATIV;
    let im_tor: Vec<f64> = ueber_absolut.iter().copied().filter(|z| lufs(*z) > schwelle).collect();
    if im_tor.is_empty() {
        return (None, 0);
    }
    (Some(lufs(im_tor.iter().sum::<f64>() / im_tor.len() as f64)), im_tor.len() as u32)
}

/// Lautheitsbereich nach EBU Tech 3342 aus den Kurzzeit-Lautheiten (3 s, alle 100 ms) in LUFS.
pub fn lautheitsbereich(kurzzeit_lufs: &[f64]) -> Option<f64> {
    let ueber_absolut: Vec<f64> = kurzzeit_lufs.iter().copied().filter(|l| *l >= TOR_ABSOLUT).collect();
    if ueber_absolut.is_empty() {
        return None;
    }
    let leistung = ueber_absolut.iter().map(|l| 10f64.powf(l / 10.0)).sum::<f64>() / ueber_absolut.len() as f64;
    let schwelle = 10.0 * leistung.log10() + TOR_RELATIV_LRA;
    let mut im_tor: Vec<f64> = ueber_absolut.into_iter().filter(|l| *l >= schwelle).collect();
    if im_tor.is_empty() {
        return None;
    }
    im_tor.sort_by(f64::total_cmp);
    let n = im_tor.len();
    let stelle = |prozent: f64| runden((n - 1) as f64 * prozent / 100.0) as usize;
    Some(im_tor[stelle(LRA_OBEN).min(n - 1)] - im_tor[stelle(LRA_UNTEN).min(n - 1)])
}

struct Seite {
    werte: LautWerte,
    momentan: Vec<f64>,
    kurzzeit: Vec<f64>,
}

fn seite(l: &[f32], r: &[f32], abtastrate: u32) -> Seite {
    let filter = k_bewertung(abtastrate);
    let s = [quadratsumme(l, &filter), quadratsumme(r, &filter)];
    let fs = abtastrate as f64;
    let (block, schritt, lang) = (runden(0.4 * fs) as usize, runden(0.1 * fs) as usize, runden(3.0 * fs) as usize);
    let z = bloecke(&s, block, schritt);
    let momentan: Vec<f64> = z.iter().map(|z| lufs(*z)).collect();
    let kurzzeit: Vec<f64> = bloecke(&s, lang, schritt).iter().map(|z| lufs(*z)).collect();
    let (integriert_lufs, bloecke_im_tor) = integriert(&z);
    let groesster = |w: &[f64]| w.iter().copied().reduce(f64::max);
    let werte = LautWerte {
        integriert_lufs,
        momentan_max_lufs: groesster(&momentan),
        kurzzeit_max_lufs: groesster(&kurzzeit),
        lra_lu: lautheitsbereich(&kurzzeit),
        true_peak_dbtp: db(bs1770_true_peak(l).max(bs1770_true_peak(r))),
        bloecke: z.len() as u32,
        bloecke_im_tor,
    };
    Seite { werte, momentan, kurzzeit }
}

pub(super) fn auswerten(aufnahme: &Aufnahme, ziel: Option<&Ziel>) -> Lautheit {
    let fall = &aufnahme.fall;
    let fs = fall.abtastrate as f64;
    let latenz = fall.latenz_gemeldet as usize;
    // Testsignal ohne die angehängte Stille, Antwort um die gemeldete Latenz verschoben
    let n = aufnahme.stimulus.len() - latenz;
    let ein = seite(&aufnahme.stimulus.l[..n], &aufnahme.stimulus.r[..n], fall.abtastrate);
    let aus = seite(&aufnahme.antwort.l[latenz..], &aufnahme.antwort.r[latenz..], fall.abtastrate);
    let urteil = ziel.map(|z| {
        let lautheit_abstand_lu = aus.werte.integriert_lufs.unwrap_or(DB_BODEN) - z.lufs;
        let true_peak_abstand_db = aus.werte.true_peak_dbtp - z.deckel_dbtp;
        let lautheit_ok = aus.werte.integriert_lufs.is_some() && lautheit_abstand_lu.abs() <= z.toleranz_lu;
        let true_peak_ok = true_peak_abstand_db <= 0.0;
        Urteil { lautheit_abstand_lu, lautheit_ok, true_peak_abstand_db, true_peak_ok, eingehalten: lautheit_ok && true_peak_ok }
    });
    let (block, schritt, lang) = (runden(0.4 * fs), runden(0.1 * fs), runden(3.0 * fs));
    let zeit = |anzahl: usize, fenster: f64| (0..anzahl).map(|j| (j as f64 * schritt + fenster) / fs).collect::<Vec<f64>>();
    Lautheit {
        ziel: ziel.cloned(),
        urteil,
        verlauf: LautVerlauf {
            momentan_zeit_s: zeit(ein.momentan.len(), block),
            ein_momentan_lufs: ein.momentan,
            aus_momentan_lufs: aus.momentan,
            kurzzeit_zeit_s: zeit(ein.kurzzeit.len(), lang),
            ein_kurzzeit_lufs: ein.kurzzeit,
            aus_kurzzeit_lufs: aus.kurzzeit,
        },
        ein: ein.werte,
        aus: aus.werte,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn k_bewertung_bei_48k_ist_die_tabelle() {
        let (t, f) = (k_bewertung(48_000), k_bewertung_formel(48_000.0));
        for (a, b) in t.iter().zip(&f) {
            for (x, y) in [(a.b0, b.b0), (a.b1, b.b1), (a.b2, b.b2), (a.a1, b.a1), (a.a2, b.a2)] {
                assert!((x - y).abs() < 2e-9, "{x} gegen {y}");
            }
        }
    }

    #[test]
    fn perzentile_wie_im_matlab_text() {
        // 21 Werte 0 … 20 (alle im Tor): Stellen runden(20·0,10) = 2 und runden(20·0,95) = 19
        let werte: Vec<f64> = (0..21).map(|i| -30.0 + i as f64).collect();
        assert_eq!(lautheitsbereich(&werte), Some(17.0));
        assert_eq!(lautheitsbereich(&[-80.0, -90.0]), None);
    }

    #[test]
    fn tore_der_integrierten_lautheit() {
        // 10 laute Blöcke, 10 Blöcke 30 LU darunter: das relative Tor lässt nur die lauten
        let laut = 10f64.powf((-23.0 - VERSATZ) / 10.0);
        let leise = laut * 1e-3;
        let mut z = vec![laut; 10];
        z.extend(vec![leise; 10]);
        let (i, im_tor) = integriert(&z);
        assert!((i.unwrap() + 23.0).abs() < 1e-12);
        assert_eq!(im_tor, 10);
        assert_eq!(integriert(&[0.0, 1e-12]), (None, 0));
    }
}
