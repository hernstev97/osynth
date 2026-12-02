//! Die einzelnen Prüfungen: Ergebnis gegen Sollwert, mit den Grenzen aus
//! `docs/messplatz-toleranzen.md`.
use super::faelle::Pruefall;
use crate::aufnahme::{Aufnahme, Ausgaenge, Eingang, Plan, Quelle};
use crate::ergebnis::{Aliasprofil, Ergebnis, Frequenzgang, Harmonische, Kennlinie, Lautheit, Spitzen, Vorecho, Zeitverhalten, Zweiton};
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

/// Zeitverhalten eines Bands am Bandkompressor: Endwert gegen die Kennlinie, Zeitkonstante,
/// Zeit bis 63 %. `regelt` = false: Dieser Ausgang darf sich nicht bewegen (Auslöser liegt nur
/// auf dem anderen Kanal).
fn band(l: &mut Liste, fall: &Pruefall, erg: &Zeitverhalten, regelt: bool) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let (Referenz::Bandkompressor { attack_s, release_s, periode, kamm, .. }, Plan::Band { fenster, .. }) = (&fall.referenz, &fall.plan) else { return };
    let fs = fall.abtastrate as f64;
    l.genau(g, n, "Verfahren Demodulation", if erg.verfahren == "demodulation" { 0.0 } else { 1.0 }, "");
    if !regelt {
        let groesste = erg.spruenge.iter().map(|s| s.g_start_db.abs().max(s.g_ende_db.abs())).fold(0.0, f64::max);
        l.grenze(g, n, "Kanal ohne Auslöser: Verstärkung bleibt 0 dB", groesste, 1e-6, "dB");
        l.genau(g, n, "Kanal ohne Auslöser: keine Zeiten", erg.spruenge.iter().filter(|s| s.t63_s.is_some()).count() as f64, "");
        return;
    }
    // bis der Detektor den neuen Pegel sieht: Kammfilter und Viertelperiode; dazu das halbe Fenster
    let totzeit = (*kamm as f64 + *periode as f64 / 4.0 + *fenster as f64 / 2.0 + 2.0) / fs;
    for (i, s) in erg.spruenge.iter().enumerate() {
        let soll_ende = soll::sollminderung(&fall.referenz, s.nach_dbfs).unwrap_or(f64::NAN);
        l.grenze(g, n, &format!("Sprung {}: Verstärkung des Messtons am Ende gegen Kennlinie", i + 1), (s.g_ende_db - soll_ende).abs(), 1e-3, "dB");
        if (s.g_ende_db - s.g_start_db).abs() < 0.1 {
            continue;
        }
        let (tau, art) = if s.g_ende_db < s.g_start_db { (*attack_s, "Attack") } else { (*release_s, "Release") };
        match s.tau_s {
            Some(t) => l.grenze(g, n, &format!("Sprung {}: Zeitkonstante {art} (Exponential-Anpassung)", i + 1), (t / tau - 1.0).abs() * 100.0, 0.5, "%"),
            None => l.genau(g, n, &format!("Sprung {}: Zeitkonstante vorhanden", i + 1), 1.0, ""),
        }
        match s.t63_s {
            Some(t) => l.grenze(g, n, &format!("Sprung {}: Zeit bis 63 % ({art})", i + 1), (t - tau).abs() * 1000.0, (totzeit + 0.01 * tau) * 1000.0, "ms"),
            None => l.genau(g, n, &format!("Sprung {}: Zeit bis 63 % vorhanden", i + 1), 1.0, ""),
        }
    }
}

/// Größter Betrag des Kerns der genauen Interpolation ohne Fenster (Whittaker-Shannon) um die
/// gemeldete Lage herum: ±1 Sample in Schritten von 1/64.
fn shannon_spitze(x: &[f32], lage_samples: f64) -> f64 {
    let mitte = (lage_samples * 64.0).round() as i64;
    (-64..=64).map(|j| soll::shannon(x, (mitte + j) as f64 / 64.0).abs()).fold(0.0, f64::max)
}

fn spitzen(l: &mut Liste, fall: &Pruefall, a: &Aufnahme, erg: &Spitzen) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let Plan::Spitzen { quelle, .. } = &fall.plan else { return };
    let fs = fall.abtastrate as f64;
    // Genauer Wert gegen die Interpolation ohne Fenster an derselben Stelle (jeder Kanal der Antwort)
    let mut d = 0f64;
    for (k, x) in erg.aus.iter().zip([&a.antwort.l, &a.antwort.r]) {
        if k.genau_dbtp > crate::DB_BODEN {
            d = d.max((k.genau_dbtp - db(shannon_spitze(x, k.genau_lage_s * fs))).abs());
        }
    }
    l.grenze(g, n, "genauer True Peak gegen die Interpolation ohne Fenster an derselben Stelle", d, 1e-3, "dB");
    l.grenze(g, n, "genauer True Peak nicht unter der Sample-Spitze", (erg.aus_gesamt.sample_dbfs - erg.aus_gesamt.genau_dbtp).max(0.0), 1e-9, "dB");
    if let (Some(u), Some(deckel)) = (&erg.ueber, erg.deckel_dbtp) {
        let ueber = erg.aus_gesamt.true_peak_dbtp > deckel;
        l.genau(g, n, "Stellen über dem Deckel genau dann, wenn der True Peak (BS.1770) darüber liegt", if ueber == (u.anzahl > 0) { 0.0 } else { 1.0 }, "");
    }
    match (quelle, &fall.referenz) {
        (Quelle::Sinus { zaehler, nenner, phase_grad, abschnitte, .. }, Referenz::Durch) => {
            let amp = abschnitte.iter().map(|x| x.amplitude_l).fold(0.0, f64::max);
            // Sample-Spitze: größter Abtastwert des Sinus auf seinem Raster
            let raster = (0..*nenner).map(|r| (2.0 * std::f64::consts::PI * ((r * zaehler) % nenner) as f64 / *nenner as f64 + phase_grad.to_radians()).sin().abs()).fold(0.0, f64::max);
            l.grenze(g, n, "Sample-Spitze gegen Soll (größter Abtastwert des Sinus)", (erg.aus_gesamt.sample_dbfs - db(amp * raster)).abs(), 1e-6, "dB");
            l.grenze(g, n, "genauer True Peak gegen Soll (Amplitude des Sinus)", (erg.aus_gesamt.genau_dbtp - db(amp)).abs(), 1e-3, "dB");
            // Toleranz aus EBU Tech 3341 für die Fälle 15 bis 19: +0,2 / −0,4 dB um den Nennwert
            if n.contains("ebu") {
                let nenn = (db(amp) * 10.0).round() / 10.0;
                let daneben = (erg.aus_gesamt.true_peak_dbtp - nenn - 0.2).max(nenn - 0.4 - erg.aus_gesamt.true_peak_dbtp).max(0.0);
                l.genau(g, n, "True Peak nach BS.1770 in der Toleranz aus EBU Tech 3341 (+0,2 / −0,4 dB)", daneben, "dB");
            }
        }
        (Quelle::Wechsel { halb, amplitude, .. }, Referenz::Durch) => {
            l.grenze(g, n, "genauer True Peak gegen Soll (Summe der Interpolation in der Mitte)", (erg.aus_gesamt.genau_dbtp - db(soll::wechsel_spitze(*halb, *amplitude))).abs(), 1e-3, "dB");
        }
        (_, Referenz::Clip { schwelle }) => {
            l.grenze(g, n, "Clip: Sample-Spitze gleich der Clip-Grenze", (erg.aus_gesamt.sample_dbfs - db(*schwelle)).abs(), 1e-6, "dB");
            l.genau(g, n, "Clip: genauer True Peak liegt über der Clip-Grenze", if erg.aus_gesamt.genau_dbtp > db(*schwelle) + 0.1 { 0.0 } else { 1.0 }, "");
        }
        _ => {}
    }
    if matches!(fall.referenz, Referenz::Durch) {
        let d = (erg.aus_gesamt.genau_dbtp - erg.ein_gesamt.genau_dbtp).abs().max((erg.aus_gesamt.true_peak_dbtp - erg.ein_gesamt.true_peak_dbtp).abs());
        l.genau(g, n, "Durchleitung: Ausgang gleich Eingang", d, "dB");
    }
}

fn lautheit(l: &mut Liste, fall: &Pruefall, erg: &Lautheit) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let fehlt = f64::INFINITY;
    let nah = |wert: Option<f64>, soll: f64| wert.map(|w| (w - soll).abs()).unwrap_or(fehlt);
    // (Name, I, M und S, LRA) aus EBU Tech 3341 und Tech 3342
    let ebu: &[(&str, Option<f64>, bool, Option<f64>)] = &[
        ("ebu3341_1_", Some(-23.0), true, None),
        ("ebu3341_2_", Some(-33.0), true, None),
        ("ebu3341_3_", Some(-23.0), false, None),
        ("ebu3341_4_", Some(-23.0), false, None),
        ("ebu3341_5_", Some(-23.0), false, None),
        ("ebu3342_1_", None, false, Some(10.0)),
        ("ebu3342_2_", None, false, Some(5.0)),
        ("ebu3342_3_", None, false, Some(20.0)),
        ("ebu3342_4_", None, false, Some(15.0)),
    ];
    for (wer, w) in [("Eingang", &erg.ein), ("Ausgang", &erg.aus)] {
        for &(name, i, ms, lra) in ebu {
            if !n.contains(name) {
                continue;
            }
            if let Some(i) = i {
                l.grenze(g, n, &format!("{wer}: integrierte Lautheit gegen EBU Tech 3341"), nah(w.integriert_lufs, i), 0.1, "LU");
                if ms {
                    l.grenze(g, n, &format!("{wer}: Momentan-Lautheit gegen EBU Tech 3341"), nah(w.momentan_max_lufs, i), 0.1, "LU");
                    l.grenze(g, n, &format!("{wer}: Kurzzeit-Lautheit gegen EBU Tech 3341"), nah(w.kurzzeit_max_lufs, i), 0.1, "LU");
                }
            }
            if let Some(lra) = lra {
                l.grenze(g, n, &format!("{wer}: Lautheitsbereich gegen EBU Tech 3342"), nah(w.lra_lu, lra), 1.0, "LU");
            }
        }
    }
    let v = &erg.verlauf;
    if n.contains("ebu3341_9_") {
        // S = −23 LUFS, konstant nach 3 s: jedes Fenster von 3 s
        for (wer, s) in [("Eingang", &v.ein_kurzzeit_lufs), ("Ausgang", &v.aus_kurzzeit_lufs)] {
            let d = if s.is_empty() { fehlt } else { s.iter().map(|x| (x + 23.0).abs()).fold(0.0, f64::max) };
            l.grenze(g, n, &format!("{wer}: Kurzzeit-Lautheit gegen EBU Tech 3341 (jedes Fenster)"), d, 0.1, "LU");
        }
    }
    if n.contains("ebu3341_12_") {
        // M = −23 LUFS, konstant nach 1 s
        for (wer, m) in [("Eingang", &v.ein_momentan_lufs), ("Ausgang", &v.aus_momentan_lufs)] {
            let werte: Vec<f64> = v.momentan_zeit_s.iter().zip(m).filter(|(t, _)| **t >= 1.0).map(|(_, x)| (x + 23.0).abs()).collect();
            let d = if werte.is_empty() { fehlt } else { werte.into_iter().fold(0.0, f64::max) };
            l.grenze(g, n, &format!("{wer}: Momentan-Lautheit gegen EBU Tech 3341 (jedes Fenster ab 1 s)"), d, 0.1, "LU");
        }
    }
    // Ein Sinus mit festem Pegel: Lautheit aus der Formel (Pegel plus Verstärkung der K-Bewertung)
    if let Plan::Lautheit { quelle: Quelle::Sinus { zaehler, nenner, abschnitte, .. }, .. } = &fall.plan
        && abschnitte.len() == 1
    {
        let f = fall.abtastrate as f64 * *zaehler as f64 / *nenner as f64;
        let s = soll::lautheit_sinus(fall.abtastrate, f, abschnitte[0].amplitude_l, abschnitte[0].amplitude_r);
        l.grenze(g, n, "integrierte Lautheit eines Sinus gegen die Formel", nah(erg.aus.integriert_lufs, s), 0.01, "LU");
    }
    if matches!(fall.referenz, Referenz::Durch | Referenz::Verzoegerung { .. }) {
        let d = match (erg.ein.integriert_lufs, erg.aus.integriert_lufs) {
            (Some(a), Some(b)) => (a - b).abs(),
            _ => fehlt,
        };
        let dm = v.ein_momentan_lufs.iter().zip(&v.aus_momentan_lufs).map(|(a, b)| (a - b).abs()).fold(0.0, f64::max);
        l.grenze(g, n, "Ausgang gleich Eingang (integriert und jedes Fenster, nach Abzug der Latenz)", d.max(dm), 1e-9, "LU");
    }
    if let (Some(z), Some(u)) = (&erg.ziel, &erg.urteil) {
        let erwartet = erg.aus.integriert_lufs.is_some_and(|i| (i - z.lufs).abs() <= z.toleranz_lu) && erg.aus.true_peak_dbtp <= z.deckel_dbtp;
        l.genau(g, n, "Urteil zum Lautheitsziel passt zu den Zahlen", if u.eingehalten == erwartet { 0.0 } else { 1.0 }, "");
        if n.contains("getroffen") {
            l.genau(g, n, "Ziel −23 LUFS: eingehalten", if u.eingehalten { 0.0 } else { 1.0 }, "");
        }
        if n.contains("verfehlt") {
            l.genau(g, n, "Ziel −14 LUFS: nicht eingehalten", if u.eingehalten { 1.0 } else { 0.0 }, "");
            l.grenze(g, n, "Abstand zum Ziel −14 LUFS (Soll −9 LU)", (u.lautheit_abstand_lu + 9.0).abs(), 0.1, "LU");
        }
    }
    if n.contains("programm") {
        l.genau(g, n, "Programmsignal: Lautheit wechselt (Lautheitsbereich über 3 LU)", if erg.ein.lra_lu.is_some_and(|x| x > 3.0) { 0.0 } else { 1.0 }, "");
    }
}

fn vorecho(l: &mut Liste, fall: &Pruefall, erg: &Vorecho) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let fs = fall.abtastrate as f64;
    let in_samples = |s: f64| s * fs;
    match fall.referenz {
        Referenz::LinFir { samples, .. } => {
            l.genau(g, n, "Lage der Hauptspitze = halbe Länge des Filters", (erg.spitze as f64 - samples as f64).abs(), "Samples");
            l.genau(g, n, "gemeldete Latenz", (erg.latenz_bezug as f64 - samples as f64).abs(), "Samples");
            if let Some((vor, dauern)) = soll::vorecho_linfir(&fall.referenz, fall.abtastrate, &erg.schwellen_db) {
                l.grenze(g, n, "Energie vor der Spitze gegen Soll ((E − h_mitte²)/2)", (erg.breit.vor_energie_db - vor).abs(), 1e-4, "dB");
                l.grenze(g, n, "Energie nach der Spitze gegen Soll (gleich der davor)", (erg.breit.nach_energie_db - vor).abs(), 1e-4, "dB");
                l.grenze(g, n, "Energie vor der gemeldeten Latenz gegen Soll", (erg.vor_latenz_energie_db - vor).abs(), 1e-4, "dB");
                let d = erg.breit.vor_s.iter().zip(&dauern).map(|(a, b)| (in_samples(*a) - *b as f64).abs()).fold(0.0, f64::max);
                l.grenze(g, n, "Vorschwingen bis −60 / −80 / −100 dB gegen Soll aus den Koeffizienten", d, 1.0, "Samples");
            }
            let d = erg.breit.vor_s.iter().zip(&erg.breit.nach_s).map(|(a, b)| in_samples((a - b).abs())).fold(0.0, f64::max);
            l.grenze(g, n, "Vor- und Nachschwingen gleich lang (Symmetrie)", d, 1.0, "Samples");
            // Bänder, in denen der Tiefpass Energie hat: Spitze in der Mitte, Hüllkurve symmetrisch
            let Referenz::LinFir { f0, .. } = fall.referenz else { unreachable!() };
            for b in erg.baender.iter().filter(|b| b.mitte_hz <= 1.3 * f0) {
                l.genau(g, n, "Band: Spitze der Hüllkurve auf der Hauptspitze", b.spitze_versatz.abs() as f64, "Samples");
                let d = b.schwingen.vor_s.iter().zip(&b.schwingen.nach_s).map(|(x, y)| in_samples((x - y).abs())).fold(0.0, f64::max);
                l.grenze(g, n, "Band: Vor- und Nachschwingen gleich lang", d, 1.0, "Samples");
                l.grenze(g, n, "Band: Energie vor und nach der Spitze gleich", (b.schwingen.vor_energie_db - b.schwingen.nach_energie_db).abs(), 1e-6, "dB");
            }
        }
        Referenz::Glocke { .. } => {
            l.genau(g, n, "minimalphasig: Hauptspitze im ersten Sample", erg.spitze as f64, "Samples");
            l.genau(g, n, "minimalphasig: keine Energie vor der Spitze (digital null)", (erg.breit.vor_energie_db - crate::DB_BODEN).abs(), "dB");
            l.genau(g, n, "minimalphasig: kein Vorschwingen", erg.breit.vor_s.iter().map(|s| s.abs()).fold(0.0, f64::max), "s");
        }
        Referenz::Verzoegerung { samples } => {
            l.genau(g, n, "Lage der Hauptspitze = Verzögerung", (erg.spitze as f64 - samples as f64).abs(), "Samples");
            l.genau(g, n, "Verzögerung: keine Energie vor und nach der Spitze", (erg.breit.vor_energie_db - crate::DB_BODEN).abs().max((erg.breit.nach_energie_db - crate::DB_BODEN).abs()), "dB");
            l.genau(g, n, "Verzögerung: kein Vor- und Nachschwingen", erg.breit.vor_s.iter().chain(&erg.breit.nach_s).map(|s| s.abs()).fold(0.0, f64::max), "s");
            for b in &erg.baender {
                let d = b.schwingen.vor_s.iter().zip(&b.eigen_s).map(|(x, y)| in_samples((x - y).abs())).fold(0.0, f64::max);
                l.grenze(g, n, "Band: Vorschwingen gleich dem des Bandfilters allein", d, 1.0, "Samples");
                l.genau(g, n, "Band: Spitze der Hüllkurve auf der Hauptspitze", b.spitze_versatz.abs() as f64, "Samples");
                l.grenze(g, n, "Band: Energie vor der Spitze außerhalb des Bandfilters", b.schwingen.vor_energie_db, -60.0, "dB");
            }
        }
        _ => {}
    }
    if fall.referenz.latenz() == 0 {
        l.genau(g, n, "Latenz 0: keine Energie vor der gemeldeten Latenz", (erg.vor_latenz_energie_db - crate::DB_BODEN).abs(), "dB");
    }
}

/// Kennzahlen „neutral“ der Messung gegen dieselben Kennzahlen der Sollkurve.
fn neutral(l: &mut Liste, fall: &Pruefall, fg: &Frequenzgang) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let (Some(ist), Some(s)) = (&fg.neutral, soll_frequenzgang(&fall.referenz, fall.abtastrate, fg)) else {
        l.genau(g, n, "Kennzahlen zur Abweichung von 0 dB vorhanden", 1.0, "");
        return;
    };
    let soll_n = crate::analyse::neutral(&s);
    if soll_n.betrag_max_db >= 100.0 {
        // Kerbe: die Sollkurve geht auf null, die Messung so tief, wie 32 Bit es lassen
        l.genau(g, n, "Kerbe: Betrag fällt um mindestens 100 dB", if ist.betrag_max_db >= 100.0 { 0.0 } else { 1.0 }, "");
    } else {
        l.grenze(g, n, "größte Abweichung des Betrags von 0 dB gegen Soll", (ist.betrag_max_db - soll_n.betrag_max_db).abs(), 1e-3, "dB");
    }
    if soll_n.betrag_max_db > 1e-3 {
        l.genau(g, n, "Frequenz der größten Abweichung des Betrags", (ist.betrag_bei_hz - soll_n.betrag_bei_hz).abs(), "Hz");
    }
    l.grenze(g, n, "größte Abweichung der Phase von der reinen Verzögerung gegen Soll", (ist.phase_max_grad - soll_n.phase_max_grad).abs(), 1e-2, "°");
}

fn aliasprofil(l: &mut Liste, fall: &Pruefall, erg: &Aliasprofil) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let Plan::Aliasprofil { fenster, segmente } = &fall.plan else { return };
    let (mut d_alias, mut d_linie, mut d_thd, mut d_grund) = (0f64, 0f64, 0f64, 0f64);
    let mut stelle = vec![0usize; erg.pegel.len()];
    for seg in segmente {
        let Some(p) = erg.pegel.iter().position(|p| (p.pegel_ein_dbfs - db(seg.amplitude)).abs() < 1e-9) else {
            l.genau(g, n, "Pegel des Plans im Ergebnis", 1.0, "");
            return;
        };
        let i = stelle[p];
        stelle[p] += 1;
        let Some(s) = ton_soll(&fall.referenz, seg.amplitude, seg.bin, *fenster) else { return };
        let pegel = &erg.pegel[p];
        if i >= pegel.alias_db.len() {
            l.genau(g, n, "ein Wert je Ton", 1.0, "");
            return;
        }
        d_grund = d_grund.max((pegel.grundton_dbfs[i] - s.grundton_dbfs).abs());
        if s.alias_db >= -100.0 {
            d_alias = d_alias.max((pegel.alias_db[i] - s.alias_db).abs());
        }
        if s.thd_db >= -100.0 {
            d_thd = d_thd.max((pegel.thd_db[i] - s.thd_db).abs());
        }
        let staerkste = s.alias.iter().map(|&(_, j)| s.amplitude[j]).fold(0.0, f64::max);
        if db(staerkste) >= -100.0 {
            d_linie = d_linie.max((pegel.staerkste_dbc[i] - (db(staerkste) - s.grundton_dbfs)).abs());
        }
    }
    l.grenze(g, n, "Grundton gegen Soll", d_grund, 1e-3, "dB");
    l.grenze(g, n, "Alias-Summe gegen Soll (jeder Ton)", d_alias, 1e-2, "dB");
    l.grenze(g, n, "stärkste Alias-Linie gegen Soll (jeder Ton)", d_linie, 1e-3, "dB");
    l.grenze(g, n, "THD gegen Soll (jeder Ton)", d_thd, 1e-3, "dB");
}

fn zweiton(l: &mut Liste, fall: &Pruefall, erg: &Zweiton) {
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let Plan::Zweiton { fenster, bin_a, bin_b, amplitude_a, amplitude_b, .. } = fall.plan else { return };
    let s: Vec<f64> = match fall.referenz {
        Referenz::Kubik => soll::spektrum_zweiton_kubik(amplitude_a, amplitude_b, bin_a, bin_b, fenster),
        Referenz::Durch => {
            let mut s = vec![0.0; fenster / 2 + 1];
            s[bin_a] = amplitude_a;
            s[bin_b] = amplitude_b;
            s
        }
        _ => return,
    }
    .iter()
    .map(|x| x.abs())
    .collect();
    let d_ton = (erg.ton_a_dbfs - db(s[bin_a])).abs().max((erg.ton_b_dbfs - db(s[bin_b])).abs());
    l.grenze(g, n, "beide Töne gegen Soll", d_ton, 1e-3, "dB");
    let bezug = s[bin_a].max(s[bin_b]);
    let liste = crate::analyse::zweiton::produkte(bin_a, bin_b, fenster);
    let mut d_abs = 0f64;
    for &(_, _, j, _) in &liste {
        let ist = erg.produkte.iter().find(|p| p.bin as usize == j).map(|p| lin(p.pegel_dbfs)).unwrap_or(0.0);
        // Produkte unter −160 dBFS stehen nicht in der Liste
        if ist > 0.0 || s[j] > 1e-8 {
            d_abs = d_abs.max((ist - s[j]).abs());
        }
    }
    l.grenze(g, n, "alle Mischprodukte, absoluter Fehler", d_abs, 1e-8, "");
    let summe = |gefaltet: bool| liste.iter().filter(|p| p.3 == gefaltet).map(|p| s[p.2] * s[p.2]).sum::<f64>().sqrt();
    let (soll_falt, soll_unter) = (db(summe(true) / bezug), db(summe(false) / bezug));
    if soll_falt >= -100.0 {
        l.grenze(g, n, "Summe der Faltprodukte gegen Soll", (erg.falt_summe_dbc - soll_falt).abs(), 1e-2, "dB");
    } else {
        l.grenze(g, n, "keine Faltprodukte erwartet: Summe", erg.falt_summe_dbc, -140.0, "dBc");
    }
    if soll_unter >= -100.0 {
        l.grenze(g, n, "Summe der Produkte unter fs/2 gegen Soll", (erg.produkt_summe_dbc - soll_unter).abs(), 1e-2, "dB");
    } else {
        l.grenze(g, n, "keine Produkte unter fs/2 erwartet: Summe", erg.produkt_summe_dbc, -140.0, "dBc");
    }
    l.grenze(g, n, "Rest (weder Ton noch Produkt)", erg.rest_dbc, -140.0, "dBc");
}

/// Die Prüfungen zu einem Ergebnis, je nach Art.
fn art_pruefen(l: &mut Liste, fall: &Pruefall, aufnahme: &Aufnahme, ergebnis: &Ergebnis) {
    match ergebnis {
        Ergebnis::Frequenzgang(fg) => {
            frequenzgang(l, fall, aufnahme, fg);
            if fall.neutral {
                neutral(l, fall, fg);
            }
        }
        Ergebnis::Harmonische(h) => harmonische(l, fall, h),
        Ergebnis::Kennlinie(k) => kennlinie(l, fall, k),
        Ergebnis::Zeitverhalten(z) if matches!(fall.plan, Plan::Band { .. }) => band(l, fall, z, true),
        Ergebnis::Zeitverhalten(z) => zeitverhalten(l, fall, z),
        Ergebnis::Vorecho(v) => vorecho(l, fall, v),
        Ergebnis::Spitzen(s) => spitzen(l, fall, aufnahme, s),
        Ergebnis::Lautheit(x) => lautheit(l, fall, x),
        Ergebnis::Aliasprofil(a) => aliasprofil(l, fall, a),
        Ergebnis::Zweiton(z) => zweiton(l, fall, z),
    }
}

/// Alle Prüfungen eines Falls gegen die Sollwerte.
pub fn fall_pruefen(l: &mut Liste, fall: &Pruefall, aufnahme: &Aufnahme, ergebnis: &Ergebnis) {
    fall_pruefen_mit(l, fall, aufnahme, ergebnis, None);
}

/// Wie [`fall_pruefen`], bei einem Fall mit Kanal-Weg mit dem Ergebnis des zweiten Ausgangs.
/// Der Ausgang, an dem das Prüfgerät etwas zu rechnen bekommt, wird gegen den Sollwert geprüft;
/// der andere muss still sein (oder, bei gleichem Signal auf beiden Kanälen, dasselbe zeigen).
pub fn fall_pruefen_mit(l: &mut Liste, fall: &Pruefall, aufnahme: &Aufnahme, ergebnis: &Ergebnis, zweit: Option<&Ergebnis>) {
    let Some(k) = fall.kanaele else {
        art_pruefen(l, fall, aufnahme, ergebnis);
        return;
    };
    let (g, n) = (fall.gruppe, fall.name.as_str());
    let namen = k.aus.namen();
    let aktiv = match (k.ein, k.aus) {
        (Eingang::Links, Ausgaenge::Lr) => [true, false],
        (Eingang::Rechts, Ausgaenge::Lr) => [false, true],
        (Eingang::Mitte, Ausgaenge::Lr) => [true, true],
        (Eingang::Mitte, Ausgaenge::Ms) => [true, false],
        (Eingang::Seite, Ausgaenge::Ms) => [false, true],
        // gegenphasig in zwei gleiche Kanäle: links das Gerät, rechts dasselbe mit umgekehrtem Vorzeichen
        (Eingang::Seite, Ausgaenge::Lr) | (Eingang::Links | Eingang::Rechts, Ausgaenge::Ms) => [false, false],
    };
    let Some(zweit) = zweit else {
        l.genau(g, n, "Ergebnis des zweiten Ausgangs vorhanden", 1.0, "");
        return;
    };
    for (nr, erg) in [ergebnis, zweit].into_iter().enumerate() {
        if aktiv[nr] {
            let mut eigene = Liste::default();
            // Band-Messung mit Auslöser nur auf einem Kanal: der andere Kanal regelt nicht
            let regelt = match (&fall.plan, nr) {
                (Plan::Band { ausloeser, .. }, 0) => ausloeser.kanal != crate::aufnahme::AusloeserKanal::Rechts,
                (Plan::Band { ausloeser, .. }, _) => ausloeser.kanal != crate::aufnahme::AusloeserKanal::Links,
                _ => true,
            };
            match erg {
                Ergebnis::Zeitverhalten(z) if matches!(fall.plan, Plan::Band { .. }) => band(&mut eigene, fall, z, regelt),
                _ => art_pruefen(&mut eigene, fall, aufnahme, erg),
            }
            for mut p in eigene.0 {
                p.groesse = format!("Ausgang {}: {}", namen[nr], p.groesse);
                l.0.push(p);
            }
        } else {
            let (abgeleitet, _) = crate::analyse::ausgang(aufnahme, k, nr);
            let laut = abgeleitet.antwort.l.iter().filter(|v| **v != 0.0).count();
            l.genau(g, n, &format!("Ausgang {}: still (Samples ungleich 0)", namen[nr]), laut as f64, "Samples");
        }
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
            match (&a.neutral, &b.neutral) {
                (Some(x), Some(y)) => {
                    let d = db_abw(-x.betrag_max_db, -y.betrag_max_db).max((x.phase_max_grad - y.phase_max_grad).abs());
                    l.grenze(G, fall, "Python: Abweichung von 0 dB und von der reinen Verzögerung", d, 1e-6, "dB bzw. °");
                    l.genau(G, fall, "Python: Frequenzen der größten Abweichung", if x.betrag_bei_hz == y.betrag_bei_hz && x.phase_bei_hz == y.phase_bei_hz { 0.0 } else { 1.0 }, "");
                }
                (None, None) => {}
                _ => l.genau(G, fall, "Python: Kennzahlen „neutral“ auf beiden Seiten", 1.0, ""),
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
        (a, b) if a.art() == b.art() => match (a.tafel(), b.tafel()) {
            (Some(ta), Some(tb)) => tafeln_gegen_python(l, fall, &ta, &tb),
            _ => l.genau(G, fall, "Python: gleiche Art des Ergebnisses", 1.0, ""),
        },
        _ => l.genau(G, fall, "Python: gleiche Art des Ergebnisses", 1.0, ""),
    }
}

/// Neue Ergebnisarten: Kennzahl für Kennzahl und Kurve für Kurve über die Tafel.
fn tafeln_gegen_python(l: &mut Liste, fall: &str, a: &crate::ergebnis::Tafel, b: &crate::ergebnis::Tafel) {
    const G: u8 = 6;
    let namen_gleich = a.kennzahlen.len() == b.kennzahlen.len() && a.kennzahlen.iter().zip(&b.kennzahlen).all(|(x, y)| x.name == y.name && x.einheit == y.einheit);
    let kurven_gleich = a.bilder.len() == b.bilder.len() && a.bilder.iter().zip(&b.bilder).all(|(x, y)| x.kurven.len() == y.kurven.len() && x.kurven.iter().zip(&y.kurven).all(|(p, q)| p.name == q.name && p.x.len() == q.x.len() && p.y.len() == q.y.len()));
    if !namen_gleich || !kurven_gleich {
        l.genau(G, fall, "Python: gleiche Kennzahlen und Kurven", 1.0, "");
        return;
    }
    let (mut d_pegel, mut d_zeit, mut d_zahl) = (0f64, 0f64, 0f64);
    for (x, y) in a.kennzahlen.iter().zip(&b.kennzahlen) {
        match x.einheit.as_str() {
            "Samples" | "Stellen" | "Blöcke" => d_zahl = d_zahl.max((x.wert - y.wert).abs()),
            "ms" => d_zeit = d_zeit.max(if (x.wert - y.wert).abs() <= 1e-9 { 0.0 } else { rel(x.wert, y.wert) }),
            _ => d_pegel = d_pegel.max(db_abw(x.wert, y.wert)),
        }
    }
    let (mut d_x, mut d_y) = (0f64, 0f64);
    for (x, y) in a.bilder.iter().zip(&b.bilder).flat_map(|(x, y)| x.kurven.iter().zip(&y.kurven)) {
        for i in 0..x.x.len() {
            d_x = d_x.max(if (x.x[i] - y.x[i]).abs() <= 1e-9 { 0.0 } else { rel(x.x[i], y.x[i]) });
            d_y = d_y.max(db_abw(x.y[i], y.y[i]));
        }
    }
    l.grenze(G, fall, "Python: Kennzahlen (Pegel, Lautheit, Verhältnisse)", d_pegel, 1e-6, "dB");
    l.grenze(G, fall, "Python: Kennzahlen (Zeiten), relativ", d_zeit, 1e-6, "");
    l.genau(G, fall, "Python: Kennzahlen (Zählwerte, Lagen in Samples)", d_zahl, "");
    l.grenze(G, fall, "Python: Kurven, Stützstellen relativ", d_x, 1e-6, "");
    l.grenze(G, fall, "Python: Kurven, Werte", d_y, 1e-6, "dB");
}
