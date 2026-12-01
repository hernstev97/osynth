//! Die einzelnen Prüfungen: Ergebnis gegen Sollwert, mit den Grenzen aus
//! `docs/messplatz-toleranzen.md`.
use super::faelle::Pruefall;
use crate::aufnahme::{Aufnahme, Plan};
use crate::ergebnis::{Ergebnis, Frequenzgang, Harmonische, Kennlinie, Zeitverhalten};
use crate::referenz::Referenz;
use crate::{db, soll, wickeln};

/// Eine Prüfung: ein Wert gegen eine Grenze.
#[derive(Clone, Debug, serde::Serialize)]
pub struct Pruefung {
    pub gruppe: u8,
    pub fall: String,
    /// was geprüft wurde, z. B. „Betrag gegen Soll“
    pub groesse: String,
    /// gemessene Abweichung (Betrag)
    pub wert: f64,
    pub grenze: f64,
    pub einheit: String,
    pub bestanden: bool,
}

#[derive(Default)]
pub struct Liste(pub Vec<Pruefung>);

impl Liste {
    /// Prüfung „wert ≤ grenze“ eintragen. Nicht endliche Werte gelten als nicht bestanden.
    pub fn grenze(&mut self, gruppe: u8, fall: &str, groesse: &str, wert: f64, grenze: f64, einheit: &str) {
        let bestanden = wert.is_finite() && wert <= grenze;
        self.0.push(Pruefung { gruppe, fall: fall.into(), groesse: groesse.into(), wert, grenze, einheit: einheit.into(), bestanden });
    }
    /// Prüfung „muss genau stimmen“: `abweichung` muss 0 sein.
    pub fn genau(&mut self, gruppe: u8, fall: &str, groesse: &str, abweichung: f64, einheit: &str) {
        self.grenze(gruppe, fall, groesse, abweichung, 0.0, einheit);
    }
}

pub const HOERBEREICH: (f64, f64) = (20.0, 20_000.0);

fn im_hoerbereich(f: f64) -> bool {
    f >= HOERBEREICH.0 && f <= HOERBEREICH.1
}

fn lin(db_wert: f64) -> f64 {
    10f64.powf(db_wert / 20.0)
}

/// Sollkurve eines linearen Prüfgeräts auf dem Raster von `fg`, Phase nach Abzug von
/// `fg.latenz_bezug` wie im Ergebnis.
pub fn soll_frequenzgang(geraet: &Referenz, fs: u32, fg: &Frequenzgang) -> Option<Frequenzgang> {
    let h = soll::frequenzgang(geraet, fs, &fg.frequenz_hz)?;
    let mut s = fg.clone();
    for (i, &(re, im)) in h.iter().enumerate() {
        let w = 2.0 * std::f64::consts::PI * fg.frequenz_hz[i] / fs as f64;
        s.betrag_db[i] = db((re * re + im * im).sqrt());
        s.phase_grad[i] = wickeln((im.atan2(re) + w * fg.latenz_bezug as f64).to_degrees());
    }
    Some(s)
}

/// Größte Abweichungen eines Frequenzgangs von der Sollkurve im Hörbereich:
/// (Betrag in dB und Phase in Grad, beide nur wo Soll ≥ −40 dB; absoluter Fehler |H − H_soll|).
pub fn abweichung_frequenzgang(ist: &Frequenzgang, soll: &Frequenzgang) -> (f64, f64, f64) {
    let (mut d_db, mut d_grad, mut d_abs) = (0f64, 0f64, 0f64);
    for i in 0..ist.frequenz_hz.len() {
        if !im_hoerbereich(ist.frequenz_hz[i]) {
            continue;
        }
        let (a, b) = (lin(ist.betrag_db[i]), lin(soll.betrag_db[i]));
        let dphi = wickeln(ist.phase_grad[i] - soll.phase_grad[i]);
        let r = dphi.to_radians();
        d_abs = d_abs.max((a * a + b * b - 2.0 * a * b * r.cos()).max(0.0).sqrt());
        if soll.betrag_db[i] >= -40.0 {
            d_db = d_db.max((ist.betrag_db[i] - soll.betrag_db[i]).abs());
            d_grad = d_grad.max(dphi.abs());
        }
    }
    (d_db, d_grad, d_abs)
}

fn frequenzgang(l: &mut Liste, fall: &Pruefall, a: &Aufnahme, fg: &Frequenzgang) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let Some(s) = soll_frequenzgang(&fall.referenz, fall.abtastrate, fg) else {
        l.genau(g, n, "Sollkurve vorhanden", 1.0, "");
        return;
    };
    let (d_db, d_grad, d_abs) = abweichung_frequenzgang(fg, &s);
    let sweep = fg.verfahren == "sweep";
    match fall.referenz {
        Referenz::Durch => {
            let ungleich = a.stimulus.l.iter().zip(&a.antwort.l).chain(a.stimulus.r.iter().zip(&a.antwort.r)).filter(|(x, y)| x.to_bits() != y.to_bits()).count();
            l.genau(g, n, "Ausgang bitgleich zum Eingang (abweichende Samples)", ungleich as f64, "Samples");
            let (gb, gp) = if sweep { (1e-6, 1e-6) } else { (1e-9, 1e-9) };
            l.grenze(g, n, if sweep { "Betrag (Sweep)" } else { "Betrag (Impuls)" }, d_db, gb, "dB");
            l.grenze(g, n, if sweep { "Phase (Sweep)" } else { "Phase (Impuls)" }, d_grad, gp, "°");
        }
        Referenz::Verzoegerung { samples } => {
            l.genau(g, n, "gemeldete Latenz", (a.fall.latenz_gemeldet as f64 - samples as f64).abs(), "Samples");
            if let Some(sp) = fg.latenz_spitze {
                l.genau(g, n, "gemessene Latenz (Spitze der Impulsantwort)", (sp as f64 - samples as f64).abs(), "Samples");
            }
            let (gb, gp) = if sweep { (1e-3, 1e-3) } else { (1e-9, 1e-6) };
            l.grenze(g, n, if sweep { "Betrag (Sweep)" } else { "Betrag" }, d_db, gb, "dB");
            l.grenze(g, n, if sweep { "Phase nach Abzug der Latenz (Sweep)" } else { "Phase nach Abzug der Latenz = Abweichung von der Geraden" }, d_grad, gp, "°");
            if !sweep {
                let glz = fg.frequenz_hz.iter().zip(&fg.gruppenlaufzeit_samples).filter(|(f, _)| im_hoerbereich(**f)).map(|(_, t)| (t - samples as f64).abs()).fold(0.0, f64::max);
                l.grenze(g, n, "Gruppenlaufzeit", glz, 1e-6, "Samples");
            }
        }
        _ => {
            l.grenze(g, n, if sweep { "Betrag gegen Soll (Sweep)" } else { "Betrag gegen Soll" }, d_db, 1e-3, "dB");
            l.grenze(g, n, if sweep { "Phase gegen Soll (Sweep)" } else { "Phase gegen Soll" }, d_grad, 1e-2, "°");
            l.grenze(g, n, "absoluter Fehler |H − H_soll|", d_abs, 1e-6, "");
            if let Some(ab) = fg.abkling_db {
                l.grenze(g, n, "Abklingen im Messfenster", ab, -140.0, "dB");
            }
        }
    }
}

/// Sollwerte eines Tons aus dem Sollspektrum: (Grundton, THD, THD+N, Alias-Summe) in dB und die
/// Amplituden je Frequenzpunkt (Betrag).
pub struct TonSoll {
    pub amplitude: Vec<f64>,
    pub grundton_dbfs: f64,
    pub thd_db: f64,
    pub thd_n_db: f64,
    pub alias_db: f64,
    /// Punkte der Obertöne unter fs/2 (Ordnung, Punkt)
    pub obertoene: Vec<(u32, usize)>,
    /// Alias-Punkte (Ordnung, Punkt), jeder Punkt einmal
    pub alias: Vec<(u32, usize)>,
}

pub fn ton_soll(geraet: &Referenz, amplitude: f64, k0: usize, m: usize) -> Option<TonSoll> {
    let s: Vec<f64> = soll::spektrum(geraet, amplitude, k0, m)?.iter().map(|x| x.abs()).collect();
    let halb = m / 2;
    let mut obertoene = Vec::new();
    let mut h = 2usize;
    while h * k0 < halb {
        obertoene.push((h as u32, h * k0));
        h += 1;
    }
    let mut belegt = vec![false; halb + 1];
    belegt[0] = true;
    belegt[k0] = true;
    for &(_, j) in &obertoene {
        belegt[j] = true;
    }
    let mut alias = Vec::new();
    for ord in h..=512 {
        let mut j = (ord * k0) % m;
        if j > halb {
            j = m - j;
        }
        if !belegt[j] {
            belegt[j] = true;
            alias.push((ord as u32, j));
        }
    }
    let a1 = s[k0];
    let p_ob: f64 = obertoene.iter().map(|&(_, j)| s[j] * s[j]).sum();
    let p_alle: f64 = (1..=halb).map(|j| s[j] * s[j]).sum();
    let p_alias: f64 = alias.iter().map(|&(_, j)| s[j] * s[j]).sum();
    Some(TonSoll {
        grundton_dbfs: db(a1),
        thd_db: db(p_ob.sqrt() / a1),
        thd_n_db: db((p_alle - a1 * a1).max(0.0).sqrt() / a1),
        alias_db: db(p_alias.sqrt() / a1),
        amplitude: s,
        obertoene,
        alias,
    })
}

fn harmonische(l: &mut Liste, fall: &Pruefall, erg: &Harmonische) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let Plan::Ton { fenster, segmente } = &fall.plan else { return };
    for (seg, ton) in segmente.iter().zip(&erg.toene) {
        let Some(s) = ton_soll(&fall.referenz, seg.amplitude, seg.bin, *fenster) else {
            l.genau(g, n, "Sollspektrum vorhanden", 1.0, "");
            return;
        };
        // Grundton und Obertöne: in dB ab −100 dBFS, absolut für alle
        let mut d_db = (ton.grundton_dbfs - s.grundton_dbfs).abs();
        let mut d_abs = (lin(ton.grundton_dbfs) - s.amplitude[seg.bin]).abs();
        for ob in &ton.harmonische {
            let soll_a = s.amplitude[ob.ordnung as usize * seg.bin];
            d_abs = d_abs.max((lin(ob.pegel_dbfs) - soll_a).abs());
            if db(soll_a) >= -100.0 {
                d_db = d_db.max((ob.pegel_dbfs - db(soll_a)).abs());
            }
        }
        for al in &ton.alias {
            d_abs = d_abs.max((lin(al.pegel_dbfs) - s.amplitude[al.bin as usize]).abs());
        }
        // vorhergesagte Alias-Anteile, die in der Messung fehlen würden
        for &(_, j) in &s.alias {
            if db(s.amplitude[j]) >= -159.0 && !ton.alias.iter().any(|a| a.bin as usize == j) {
                d_abs = d_abs.max(s.amplitude[j]);
            }
        }
        l.grenze(g, n, "Grundton und Obertöne ab −100 dBFS gegen Soll", d_db, 1e-3, "dB");
        l.grenze(g, n, "alle berechneten Anteile, absoluter Fehler", d_abs, 1e-8, "");
        if matches!(fall.referenz, Referenz::Durch) {
            // Boden der Auswertung: nur bei 0 dBFS gibt es eine Grenze, der Rest wird dokumentiert
            if seg.amplitude == 1.0 {
                l.grenze(g, n, "THD+N des Testtons bei 0 dBFS (Boden der Auswertung)", ton.thd_n_db, -150.0, "dB");
            }
            continue;
        }
        if s.thd_db >= -100.0 {
            l.grenze(g, n, "THD gegen Soll", (ton.thd_db - s.thd_db).abs(), 1e-3, "dB");
        }
        if s.thd_n_db >= -100.0 {
            l.grenze(g, n, "THD+N gegen Soll", (ton.thd_n_db - s.thd_n_db).abs(), 1e-2, "dB");
        }
        if s.alias_db >= -100.0 {
            l.grenze(g, n, "Alias-Summe gegen Soll", (ton.alias_db - s.alias_db).abs(), 1e-2, "dB");
        }
        // Wo die Rechnung nichts erwartet, darf nichts sein
        let erwartet_nichts = s.amplitude.iter().enumerate().all(|(j, &a)| j == seg.bin || s.obertoene.iter().any(|&(_, o)| o == j) || a < 1e-9);
        if erwartet_nichts {
            let spitze = ton.spitzen.first().map(|s| s.pegel_dbfs).unwrap_or(crate::DB_BODEN);
            l.grenze(g, n, "stärkster nicht erwarteter Anteil", spitze, -150.0, "dBFS");
            let ob_max = ton.harmonische.iter().filter(|o| s.amplitude[o.ordnung as usize * seg.bin] < 1e-9).map(|o| o.pegel_dbfs).fold(crate::DB_BODEN, f64::max);
            l.grenze(g, n, "stärkster nicht erwarteter Oberton", ob_max, -150.0, "dBFS");
        }
    }
}

fn kennlinie(l: &mut Liste, fall: &Pruefall, erg: &Kennlinie) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let Referenz::Kompressor { schwelle_db, ratio, knie_db, aufholung_db, .. } = fall.referenz else { return };
    let d = erg.punkte.iter().map(|p| (p.aus_dbfs - soll::kennlinie(&fall.referenz, p.ein_dbfs).unwrap_or(f64::NAN)).abs()).fold(0.0, f64::max);
    l.grenze(g, n, "Punkte der Kennlinie gegen Soll", d, 1e-3, "dB");
    let drift = erg.punkte.iter().map(|p| p.drift_db.abs()).fold(0.0, f64::max);
    l.grenze(g, n, "eingeschwungen (Drift im Messfenster)", drift, 1e-3, "dB");
    match &erg.anpassung {
        Some(a) => {
            l.grenze(g, n, "Schwelle aus der Anpassung", (a.schwelle_db - schwelle_db).abs(), 0.01, "dB");
            l.grenze(g, n, "Ratio aus der Anpassung", (a.ratio / ratio - 1.0).abs() * 100.0, 0.1, "%");
            l.grenze(g, n, "Kniebreite aus der Anpassung", (a.knie_db - knie_db).abs(), 0.05, "dB");
            l.grenze(g, n, "Aufholverstärkung aus der Anpassung", (a.aufholung_db - aufholung_db).abs(), 1e-3, "dB");
        }
        None => l.genau(g, n, "Anpassung vorhanden", 1.0, ""),
    }
}

fn zeitverhalten(l: &mut Liste, fall: &Pruefall, erg: &Zeitverhalten) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let Referenz::Kompressor { attack_s, release_s, periode, .. } = fall.referenz else { return };
    let fs = fall.abtastrate as f64;
    l.genau(g, n, "Verfahren punktweise", if erg.verfahren == "punktweise" { 0.0 } else { 1.0 }, "");
    for (i, s) in erg.spruenge.iter().enumerate() {
        let soll_ende = soll::kennlinie(&fall.referenz, s.nach_dbfs).unwrap_or(f64::NAN) - s.nach_dbfs;
        l.grenze(g, n, &format!("Sprung {}: Verstärkung am Ende gegen Kennlinie", i + 1), (s.g_ende_db - soll_ende).abs(), 1e-3, "dB");
        if (s.g_ende_db - s.g_start_db).abs() < 0.1 {
            continue;
        }
        // mehr Minderung = Attack, weniger = Release
        let tau = if s.g_ende_db < s.g_start_db { attack_s } else { release_s };
        let art = if s.g_ende_db < s.g_start_db { "Attack" } else { "Release" };
        match s.tau_s {
            Some(t) => l.grenze(g, n, &format!("Sprung {}: Zeitkonstante {art} (Exponential-Anpassung)", i + 1), (t / tau - 1.0).abs() * 100.0, 0.1, "%"),
            None => l.genau(g, n, &format!("Sprung {}: Zeitkonstante vorhanden", i + 1), 1.0, ""),
        }
        match s.t63_s {
            Some(t) => {
                let grenze = (periode as f64 / 4.0 + 2.0) / fs + 0.01 * tau;
                l.grenze(g, n, &format!("Sprung {}: Zeit bis 63 % ({art})", i + 1), (t - tau).abs() * 1000.0, grenze * 1000.0, "ms");
            }
            None => l.genau(g, n, &format!("Sprung {}: Zeit bis 63 % vorhanden", i + 1), 1.0, ""),
        }
    }
}

/// Alle Prüfungen eines Falls gegen die Sollwerte.
pub fn fall_pruefen(l: &mut Liste, fall: &Pruefall, aufnahme: &Aufnahme, ergebnis: &Ergebnis) {
    match ergebnis {
        Ergebnis::Frequenzgang(fg) => frequenzgang(l, fall, aufnahme, fg),
        Ergebnis::Harmonische(h) => harmonische(l, fall, h),
        Ergebnis::Kennlinie(k) => kennlinie(l, fall, k),
        Ergebnis::Zeitverhalten(z) => zeitverhalten(l, fall, z),
    }
}

// ---------------------------------------------------------------------------------------------
// Rust gegen Python (Toleranzen Abschnitt 6)

/// Unterschied zweier dB-Werte. Unter −100 dB zählt der lineare Unterschied: bis 1e-12 gilt er als 0.
fn db_abw(a: f64, b: f64) -> f64 {
    if a.max(b) < -100.0 && (lin(a) - lin(b)).abs() <= 1e-12 { 0.0 } else { (a - b).abs() }
}

fn rel(a: f64, b: f64) -> f64 {
    if a == b { 0.0 } else { (a - b).abs() / a.abs().max(b.abs()) }
}

fn opt_rel(a: Option<f64>, b: Option<f64>) -> f64 {
    match (a, b) {
        (Some(a), Some(b)) => rel(a, b),
        (None, None) => 0.0,
        _ => f64::INFINITY,
    }
}

/// Ergebnis des Messplatzes gegen das Ergebnis der Python-Rechnung.
pub fn gegen_python(l: &mut Liste, fall: &str, rust: &Ergebnis, python: &Ergebnis) {
    const G: u8 = 6;
    match (rust, python) {
        (Ergebnis::Frequenzgang(a), Ergebnis::Frequenzgang(b)) => {
            if a.bin != b.bin || a.fft_laenge != b.fft_laenge {
                l.genau(G, fall, "Python: gleiches Raster", 1.0, "");
                return;
            }
            let (mut d_db, mut d_grad, mut d_glz) = (0f64, 0f64, 0f64);
            for i in 0..a.bin.len() {
                d_db = d_db.max(db_abw(a.betrag_db[i], b.betrag_db[i]));
                if a.betrag_db[i] >= -40.0 {
                    d_grad = d_grad.max(wickeln(a.phase_grad[i] - b.phase_grad[i]).abs());
                    d_glz = d_glz.max((a.gruppenlaufzeit_samples[i] - b.gruppenlaufzeit_samples[i]).abs());
                }
            }
            l.grenze(G, fall, "Python: Betrag", d_db, 1e-6, "dB");
            l.grenze(G, fall, "Python: Phase", d_grad, 1e-6, "°");
            l.grenze(G, fall, "Python: Gruppenlaufzeit", d_glz, 1e-6, "Samples");
            l.genau(G, fall, "Python: Latenz", if a.latenz_spitze == b.latenz_spitze && a.latenz_bezug == b.latenz_bezug { 0.0 } else { 1.0 }, "");
            if let (Some(x), Some(y)) = (a.abkling_db, b.abkling_db) {
                l.grenze(G, fall, "Python: Abklingen", (x - y).abs(), 1e-6, "dB");
            }
        }
        (Ergebnis::Harmonische(a), Ergebnis::Harmonische(b)) => {
            if a.toene.len() != b.toene.len() {
                l.genau(G, fall, "Python: gleiche Anzahl Töne", 1.0, "");
                return;
            }
            let (mut d_pegel, mut d_kenn, mut d_phase, mut d_liste) = (0f64, 0f64, 0f64, 0f64);
            for (x, y) in a.toene.iter().zip(&b.toene) {
                d_pegel = d_pegel.max(db_abw(x.grundton_dbfs, y.grundton_dbfs)).max(db_abw(x.dc_dbfs, y.dc_dbfs));
                d_phase = d_phase.max(wickeln(x.grundton_phase_grad - y.grundton_phase_grad).abs());
                // Verhältnisse zum Grundton: auf den absoluten Pegel umrechnen, damit sehr kleine Reste nicht stören
                for (p, q) in [(x.thd_db, y.thd_db), (x.thd_n_db, y.thd_n_db), (x.rest_db, y.rest_db), (x.alias_db, y.alias_db)] {
                    d_kenn = d_kenn.max(db_abw(p + x.grundton_dbfs, q + y.grundton_dbfs));
                }
                if x.harmonische.len() != y.harmonische.len() || x.alias.len() != y.alias.len() || x.spitzen.len() != y.spitzen.len() {
                    d_liste = 1.0;
                    continue;
                }
                for (p, q) in x.harmonische.iter().zip(&y.harmonische) {
                    d_pegel = d_pegel.max(db_abw(p.pegel_dbfs, q.pegel_dbfs));
                    if p.ordnung != q.ordnung {
                        d_liste = 1.0;
                    }
                    if p.pegel_dbfs >= -100.0 {
                        d_phase = d_phase.max(wickeln(p.phase_grad - q.phase_grad).abs());
                    }
                }
                for (p, q) in x.alias.iter().zip(&y.alias) {
                    d_pegel = d_pegel.max(db_abw(p.pegel_dbfs, q.pegel_dbfs));
                    if p.bin != q.bin || p.ordnung != q.ordnung {
                        d_liste = 1.0;
                    }
                }
            }
            l.grenze(G, fall, "Python: Pegel von Grundton, Obertönen, Alias-Anteilen", d_pegel, 1e-6, "dB");
            l.grenze(G, fall, "Python: THD, THD+N, Rest, Alias-Summe", d_kenn, 1e-6, "dB");
            l.grenze(G, fall, "Python: Phase (Anteile ab −100 dBFS)", d_phase, 1e-6, "°");
            l.genau(G, fall, "Python: gleiche Listen (Ordnungen, Punkte)", d_liste, "");
        }
        (Ergebnis::Kennlinie(a), Ergebnis::Kennlinie(b)) => {
            if a.punkte.len() != b.punkte.len() {
                l.genau(G, fall, "Python: gleiche Anzahl Punkte", 1.0, "");
                return;
            }
            let d = a.punkte.iter().zip(&b.punkte).map(|(x, y)| db_abw(x.aus_dbfs, y.aus_dbfs).max((x.ein_dbfs - y.ein_dbfs).abs())).fold(0.0, f64::max);
            l.grenze(G, fall, "Python: Punkte der Kennlinie", d, 1e-6, "dB");
            match (&a.anpassung, &b.anpassung) {
                (Some(x), Some(y)) => {
                    l.grenze(G, fall, "Python: Schwelle", (x.schwelle_db - y.schwelle_db).abs(), 1e-3, "dB");
                    l.grenze(G, fall, "Python: Ratio", rel(x.ratio, y.ratio) * 100.0, 0.01, "%");
                    l.grenze(G, fall, "Python: Kniebreite", (x.knie_db - y.knie_db).abs(), 5e-3, "dB");
                    l.grenze(G, fall, "Python: Aufholverstärkung", (x.aufholung_db - y.aufholung_db).abs(), 1e-3, "dB");
                }
                (None, None) => {}
                _ => l.genau(G, fall, "Python: Anpassung auf beiden Seiten", 1.0, ""),
            }
        }
        (Ergebnis::Zeitverhalten(a), Ergebnis::Zeitverhalten(b)) => {
            if a.spruenge.len() != b.spruenge.len() || a.verfahren != b.verfahren {
                l.genau(G, fall, "Python: gleiche Sprünge und gleiches Verfahren", 1.0, "");
                return;
            }
            let (mut d_g, mut d_t) = (0f64, 0f64);
            for (x, y) in a.spruenge.iter().zip(&b.spruenge) {
                d_g = d_g.max((x.g_start_db - y.g_start_db).abs()).max((x.g_ende_db - y.g_ende_db).abs()).max((x.ueberschwingen_db - y.ueberschwingen_db).abs());
                d_t = d_t.max(opt_rel(x.t63_s, y.t63_s)).max(opt_rel(x.t10_90_s, y.t10_90_s)).max(opt_rel(x.tau_s, y.tau_s));
            }
            l.grenze(G, fall, "Python: Verstärkung vor und nach dem Sprung", d_g, 1e-6, "dB");
            l.grenze(G, fall, "Python: Zeiten (63 %, 10–90 %, tau), relativ", d_t, 1e-6, "");
            let d_v = if a.verlauf.zeit_s.len() == b.verlauf.zeit_s.len() {
                a.verlauf.verstaerkung_db.iter().zip(&b.verlauf.verstaerkung_db).map(|(x, y)| db_abw(*x, *y)).fold(0.0, f64::max)
            } else {
                f64::INFINITY
            };
            l.grenze(G, fall, "Python: Träger-Verlauf", d_v, 1e-6, "dB");
        }
        _ => l.genau(G, fall, "Python: gleiche Art des Ergebnisses", 1.0, ""),
    }
}
