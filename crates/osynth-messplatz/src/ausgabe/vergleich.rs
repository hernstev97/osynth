//! Vergleich zweier Ergebnisse derselben Art nach `docs/messplatz-verfahren.md`, Abschnitt 7.
//!
//! Alle Differenzen sind B − A. „Größte Abweichung“ und „mittlere Abweichung“ sind Beträge
//! (nie negativ), Kennzahlen mit „B − A“ im Namen tragen ein Vorzeichen. Ein Ergebnis gegen sich
//! selbst ergibt überall exakt 0.
use super::zahl::{db, dez, hz, hz_kurz};
use crate::aufnahme::SCHEMA;
use crate::ergebnis::{Ergebnis, Frequenzgang, Harmonische, HarmonischeVergleich, HarmonischeZeile, Kennlinie, Kennzahl, Kurve, Ton, Vergleich, Zeitverhalten};
use crate::wickeln;

/// Hörbereich, in dem die Abweichungen des Frequenzgangs zählen.
pub(crate) const HOERBEREICH: (f64, f64) = (20.0, 20_000.0);
/// Die Phase wird nur verglichen, wo beide Beträge mindestens so groß sind.
const PHASE_AB_DB: f64 = -60.0;
/// Obertöne unter diesem Pegel zählen wie dieser Pegel.
pub(crate) const OBERTON_AB_DBFS: f64 = -120.0;

struct Sammler {
    kennzahlen: Vec<Kennzahl>,
    kurven: Vec<Kurve>,
    hinweise: Vec<String>,
    harmonische_tabelle: Vec<HarmonischeVergleich>,
}

impl Sammler {
    fn zahl(&mut self, name: impl Into<String>, wert: f64, einheit: &str, bei: impl Into<String>) {
        self.kennzahlen.push(Kennzahl { name: name.into(), wert, einheit: einheit.into(), bei: bei.into() });
    }
    fn kurve(&mut self, name: impl Into<String>, x_einheit: &str, y_einheit: &str, x: Vec<f64>, y: Vec<f64>) {
        self.kurven.push(Kurve { name: name.into(), x_einheit: x_einheit.into(), y_einheit: y_einheit.into(), x, y });
    }
    /// Größte und mittlere Abweichung einer Differenzreihe. `bei` beschreibt die Stelle.
    fn abweichung(&mut self, was: &str, einheit: &str, x: &[f64], d: &[f64], bei: impl Fn(f64) -> String) {
        let mut groesste = 0.0f64;
        let mut ort = None;
        let mut summe = 0.0;
        for (xi, di) in x.iter().zip(d) {
            if di.abs() > groesste {
                groesste = di.abs();
                ort = Some(*xi);
            }
            summe += di * di;
        }
        let rms = if d.is_empty() { 0.0 } else { (summe / d.len() as f64).sqrt() };
        self.zahl(format!("{was}: größte Abweichung"), groesste, einheit, ort.map(&bei).unwrap_or_default());
        self.zahl(format!("{was}: mittlere Abweichung (RMS)"), rms, einheit, "");
    }
}

/// Name eines Tons für Kennzahlen und Bildtitel.
pub(crate) fn ton_name(nr: usize, ton: &Ton) -> String {
    format!("Ton {} ({}, {} dBFS)", nr + 1, hz_kurz(ton.frequenz_hz), dez(ton.pegel_ein_dbfs, 1))
}

/// Name eines Sprungs für Kennzahlen und Bildtitel.
pub(crate) fn sprung_name(nr: usize, von_dbfs: f64, nach_dbfs: f64) -> String {
    format!("Sprung {} ({} → {} dBFS)", nr + 1, db(von_dbfs, 1), db(nach_dbfs, 1))
}

/// Zwei Ergebnisse vergleichen. Liefert den Vergleich und Hinweise in Sätzen (z. B. dass nur ein
/// Teil der Punkte verglichen werden konnte).
pub(crate) fn ergebnisse(name_a: &str, a: &Ergebnis, name_b: &str, b: &Ergebnis) -> Result<(Vergleich, Vec<String>), String> {
    let mut s = Sammler { kennzahlen: Vec::new(), kurven: Vec::new(), hinweise: Vec::new(), harmonische_tabelle: Vec::new() };
    match (a, b) {
        (Ergebnis::Frequenzgang(a), Ergebnis::Frequenzgang(b)) => frequenzgang(&mut s, a, b)?,
        (Ergebnis::Harmonische(a), Ergebnis::Harmonische(b)) => harmonische(&mut s, a, b)?,
        (Ergebnis::Kennlinie(a), Ergebnis::Kennlinie(b)) => kennlinie(&mut s, a, b)?,
        (Ergebnis::Zeitverhalten(a), Ergebnis::Zeitverhalten(b)) => zeitverhalten(&mut s, a, b)?,
        (a, b) if a.art() == b.art() && a.tafel().is_some() => {
            let (ta, tb) = (a.tafel().expect("eben geprüft"), b.tafel().ok_or("Ergebnis ohne Tafel")?);
            tafeln(&mut s, &ta, &tb);
        }
        _ => {
            return Err(format!("Vergleich nicht möglich: „{name_a}“ ist ein Ergebnis der Art {}, „{name_b}“ der Art {}", a.art(), b.art()));
        }
    }
    let v = Vergleich {
        schema: SCHEMA,
        art: a.art().into(),
        name_a: name_a.into(),
        name_b: name_b.into(),
        kennzahlen: s.kennzahlen,
        kurven: s.kurven,
        harmonische_tabelle: s.harmonische_tabelle,
        mr_stft: None,
    };
    Ok((v, s.hinweise))
}

fn frequenzgang(s: &mut Sammler, a: &Frequenzgang, b: &Frequenzgang) -> Result<(), String> {
    let na = a.bin.len().min(a.frequenz_hz.len()).min(a.betrag_db.len()).min(a.phase_grad.len());
    let nb = b.bin.len().min(b.frequenz_hz.len()).min(b.betrag_db.len()).min(b.phase_grad.len());
    // Gemeinsame Punkte: gleiche Frequenz, also bin_a / N_a = bin_b / N_b (ganzzahlig geprüft).
    let (fa, fb) = (a.fft_laenge as u128, b.fft_laenge as u128);
    let mut paare = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < na && j < nb {
        let (links, rechts) = (a.bin[i] as u128 * fb, b.bin[j] as u128 * fa);
        if links == rechts {
            paare.push((i, j));
            i += 1;
            j += 1;
        } else if links < rechts {
            i += 1;
        } else {
            j += 1;
        }
    }
    if paare.is_empty() {
        return Err("Vergleich nicht möglich: die beiden Frequenzgänge haben keinen gemeinsamen Frequenzpunkt".into());
    }
    if paare.len() != na || paare.len() != nb {
        s.zahl("Raster: gemeinsame Punkte", paare.len() as f64, "Punkte", format!("A hat {na}, B hat {nb}"));
        s.hinweise
            .push(format!("Die Raster sind verschieden (A hat {na} Punkte, B hat {nb}). Verglichen sind nur die {} gemeinsamen Frequenzpunkte.", paare.len()));
    }

    let f: Vec<f64> = paare.iter().map(|&(i, _)| a.frequenz_hz[i]).collect();
    let d_betrag: Vec<f64> = paare.iter().map(|&(i, j)| b.betrag_db[j] - a.betrag_db[i]).collect();
    let im_band = |f: f64| (HOERBEREICH.0..=HOERBEREICH.1).contains(&f);
    let (bf, bd): (Vec<f64>, Vec<f64>) = f.iter().zip(&d_betrag).filter(|(f, _)| im_band(**f)).map(|(f, d)| (*f, *d)).unzip();
    if bf.is_empty() {
        s.hinweise.push("Kein gemeinsamer Frequenzpunkt liegt im Hörbereich (20 Hz bis 20 kHz); die Abweichungen sind deshalb 0.".into());
    }
    s.abweichung("Betrag", "dB", &bf, &bd, hz);
    // Dasselbe ohne tiefe Sperrbereiche: Dort sind ein paar dB Unterschied unhörbar, würden aber
    // bei steilen Filtern die größte Abweichung bestimmen.
    let (sf, sd): (Vec<f64>, Vec<f64>) = paare
        .iter()
        .filter(|&&(i, j)| im_band(a.frequenz_hz[i]) && a.betrag_db[i] >= PHASE_AB_DB && b.betrag_db[j] >= PHASE_AB_DB)
        .map(|&(i, j)| (a.frequenz_hz[i], b.betrag_db[j] - a.betrag_db[i]))
        .unzip();
    s.abweichung("Betrag, wo beide über −60 dB liegen", "dB", &sf, &sd, hz);

    let mut pf = Vec::new();
    let mut pd = Vec::new();
    for &(i, j) in &paare {
        if a.betrag_db[i] >= PHASE_AB_DB && b.betrag_db[j] >= PHASE_AB_DB {
            pf.push(a.frequenz_hz[i]);
            pd.push(wickeln(b.phase_grad[j] - a.phase_grad[i]));
        }
    }
    let (qf, qd): (Vec<f64>, Vec<f64>) = pf.iter().zip(&pd).filter(|(f, _)| im_band(**f)).map(|(f, d)| (*f, *d)).unzip();
    s.abweichung("Phase", "Grad", &qf, &qd, hz);

    s.zahl("Latenz gemeldet: B − A", b.latenz_bezug as f64 - a.latenz_bezug as f64, "Samples", "");
    if let (Some(sa), Some(sb)) = (a.latenz_spitze, b.latenz_spitze) {
        s.zahl("Latenz gemessen: B − A", sb as f64 - sa as f64, "Samples", "");
    }
    s.kurve("Betrag B − A", "Hz", "dB", f, d_betrag);
    s.kurve("Phase B − A", "Hz", "Grad", pf, pd);
    Ok(())
}

fn harmonische(s: &mut Sammler, a: &Harmonische, b: &Harmonische) -> Result<(), String> {
    let gleich = a.fenster == b.fenster && a.toene.len() == b.toene.len() && a.toene.iter().zip(&b.toene).all(|(x, y)| x.bin == y.bin);
    if !gleich {
        return Err("Vergleich nicht möglich: die beiden Obertonmessungen haben verschiedene Töne oder Fenster".into());
    }
    for (nr, (ta, tb)) in a.toene.iter().zip(&b.toene).enumerate() {
        let name = ton_name(nr, ta);
        s.zahl(format!("{name}: Grundton B − A"), tb.grundton_dbfs - ta.grundton_dbfs, "dB", "");
        s.zahl(format!("{name}: THD B − A"), tb.thd_db - ta.thd_db, "dB", "");
        s.zahl(format!("{name}: THD+N B − A"), tb.thd_n_db - ta.thd_n_db, "dB", "");
        s.zahl(format!("{name}: Alias-Summe B − A"), tb.alias_db - ta.alias_db, "dB", "");

        // Kurve über der Ordnung, Ordnung 1 ist der Grundton.
        let boden = |p: f64| p.max(OBERTON_AB_DBFS);
        let mut x = vec![1.0];
        let mut y = vec![boden(tb.grundton_dbfs) - boden(ta.grundton_dbfs)];
        let mut groesster = 0.0f64;
        let mut ort = String::new();
        for oa in &ta.harmonische {
            let Some(ob) = tb.harmonische.iter().find(|o| o.ordnung == oa.ordnung) else {
                continue;
            };
            if oa.pegel_dbfs.max(ob.pegel_dbfs) < OBERTON_AB_DBFS {
                continue;
            }
            let d = boden(ob.pegel_dbfs) - boden(oa.pegel_dbfs);
            x.push(oa.ordnung as f64);
            y.push(d);
            if d.abs() > groesster {
                groesster = d.abs();
                ort = format!("Ordnung {}, {}", oa.ordnung, hz(oa.frequenz_hz));
            }
        }
        s.zahl(format!("{name}: größter Unterschied eines Obertons"), groesster, "dB", ort);
        s.kurve(format!("{name}: Obertöne B − A"), "Ordnung", "dB", x, y);

        // Kompakte H2..H5-Harmonischen-Verhältnis-Tabelle (dBc + H2/H3-Verhältnis)
        let norm_null = |v: f64| if v == 0.0 { 0.0 } else { v };
        let mut zeilen = Vec::new();
        for ord in 2u32..=5 {
            let (Some(oa), Some(ob)) = (ta.harmonische.iter().find(|o| o.ordnung == ord), tb.harmonische.iter().find(|o| o.ordnung == ord)) else {
                continue;
            };
            let diff = norm_null(boden(ob.pegel_dbc) - boden(oa.pegel_dbc));
            zeilen.push(HarmonischeZeile { ordnung: ord, frequenz_hz: oa.frequenz_hz, a_dbc: oa.pegel_dbc, b_dbc: ob.pegel_dbc, abweichung_db: diff });
        }
        if !zeilen.is_empty() {
            let h2 = zeilen.iter().find(|z| z.ordnung == 2);
            let h3 = zeilen.iter().find(|z| z.ordnung == 3);
            let (h2_h3_a_db, h2_h3_b_db, h2_h3_abweichung_db) = match (h2, h3) {
                (Some(z2), Some(z3)) => {
                    let ra = norm_null(boden(z2.a_dbc) - boden(z3.a_dbc));
                    let rb = norm_null(boden(z2.b_dbc) - boden(z3.b_dbc));
                    (Some(ra), Some(rb), Some(norm_null(rb - ra)))
                }
                _ => (None, None, None),
            };
            s.harmonische_tabelle.push(HarmonischeVergleich {
                ton: name,
                frequenz_hz: ta.frequenz_hz,
                pegel_ein_dbfs: ta.pegel_ein_dbfs,
                zeilen,
                h2_h3_a_db,
                h2_h3_b_db,
                h2_h3_abweichung_db,
            });
        }
    }
    Ok(())
}

fn kennlinie(s: &mut Sammler, a: &Kennlinie, b: &Kennlinie) -> Result<(), String> {
    let mut x = Vec::new();
    let mut d = Vec::new();
    for pa in &a.punkte {
        if let Some(pb) = b.punkte.iter().find(|p| p.ein_dbfs == pa.ein_dbfs) {
            x.push(pa.ein_dbfs);
            d.push(pb.aus_dbfs - pa.aus_dbfs);
        }
    }
    if x.is_empty() && !(a.punkte.is_empty() && b.punkte.is_empty()) {
        return Err("Vergleich nicht möglich: die beiden Kennlinien haben keinen gemeinsamen Eingangspegel".into());
    }
    if x.len() != a.punkte.len() || x.len() != b.punkte.len() {
        s.zahl("Raster: gemeinsame Punkte", x.len() as f64, "Punkte", format!("A hat {}, B hat {}", a.punkte.len(), b.punkte.len()));
        s.hinweise.push(format!(
            "Die Eingangspegel sind verschieden (A hat {} Punkte, B hat {}). Verglichen sind nur die {} gemeinsamen Pegel.",
            a.punkte.len(),
            b.punkte.len(),
            x.len()
        ));
    }
    s.abweichung("Ausgangspegel", "dB", &x, &d, |ein| format!("{} dBFS am Eingang", dez(ein, 1)));
    match (&a.anpassung, &b.anpassung) {
        (Some(ma), Some(mb)) => {
            s.zahl("Schwelle B − A", mb.schwelle_db - ma.schwelle_db, "dB", "");
            s.zahl("Ratio B − A", mb.ratio - ma.ratio, "", "");
            s.zahl("Knie B − A", mb.knie_db - ma.knie_db, "dB", "");
            s.zahl("Aufholung B − A", mb.aufholung_db - ma.aufholung_db, "dB", "");
        }
        (None, None) => {}
        _ => s.hinweise.push("Nur eines der beiden Ergebnisse hat eine Anpassung; Schwelle, Ratio und Knie sind deshalb nicht verglichen.".into()),
    }
    s.kurve("Ausgangspegel B − A", "dBFS", "dB", x, d);
    Ok(())
}

fn zeitverhalten(s: &mut Sammler, a: &Zeitverhalten, b: &Zeitverhalten) -> Result<(), String> {
    if a.spruenge.len() != b.spruenge.len() {
        return Err(format!("Vergleich nicht möglich: die beiden Messungen haben verschieden viele Sprünge ({} und {})", a.spruenge.len(), b.spruenge.len()));
    }
    for (nr, (sa, sb)) in a.spruenge.iter().zip(&b.spruenge).enumerate() {
        let name = sprung_name(nr, sa.von_dbfs, sa.nach_dbfs);
        let mut zeit = |was: &str, za: Option<f64>, zb: Option<f64>| match (za, zb) {
            (Some(za), Some(zb)) => s.zahl(format!("{name}: {was} B − A"), (zb - za) * 1000.0, "ms", ""),
            (None, None) => {}
            _ => s.hinweise.push(format!("{name}: {was} gibt es nur bei einem der beiden Ergebnisse.")),
        };
        zeit("t63", sa.t63_s, sb.t63_s);
        zeit("t10–90", sa.t10_90_s, sb.t10_90_s);
        zeit("tau", sa.tau_s, sb.tau_s);
        s.zahl(format!("{name}: Endwert B − A"), sb.g_ende_db - sa.g_ende_db, "dB", "");
    }
    // Verläufe an gemeinsamen Zeitpunkten
    let na = a.verlauf.zeit_s.len().min(a.verlauf.verstaerkung_db.len());
    let nb = b.verlauf.zeit_s.len().min(b.verlauf.verstaerkung_db.len());
    let mut t = Vec::new();
    let mut d = Vec::new();
    let (mut i, mut j) = (0, 0);
    while i < na && j < nb {
        let (ta, tb) = (a.verlauf.zeit_s[i], b.verlauf.zeit_s[j]);
        if ta == tb {
            t.push(ta);
            d.push(b.verlauf.verstaerkung_db[j] - a.verlauf.verstaerkung_db[i]);
            i += 1;
            j += 1;
        } else if ta < tb {
            i += 1;
        } else if ta > tb {
            j += 1;
        } else {
            // nicht vergleichbar (NaN): beide weiter
            i += 1;
            j += 1;
        }
    }
    if t.len() != na || t.len() != nb {
        s.hinweise.push(format!("Die Verläufe haben verschiedene Zeitpunkte (A hat {na}, B hat {nb}). Verglichen sind nur die {} gemeinsamen.", t.len()));
    }
    s.abweichung("Verlauf", "dB", &t, &d, |t| format!("{} s", dez(t, 4)));
    s.kurve("Verstärkung B − A", "s", "dB", t, d);
    Ok(())
}

/// Name der Differenzkurve zu einer Kurve eines Tafel-Bilds.
pub(crate) fn tafel_kurve_name(datei: &str, kurve: &str) -> String {
    format!("{datei}: {kurve} B − A")
}

/// Zwei Tafeln derselben Art: Kennzahlen mit gleichem Namen als Differenz B − A, Kurven mit
/// gleichem Bild und Namen an gemeinsamen x-Werten.
fn tafeln(s: &mut Sammler, a: &crate::ergebnis::Tafel, b: &crate::ergebnis::Tafel) {
    for bild_a in &a.bilder {
        let Some(bild_b) = b.bilder.iter().find(|x| x.datei == bild_a.datei) else { continue };
        for ka in &bild_a.kurven {
            let Some(kb) = bild_b.kurven.iter().find(|x| x.name == ka.name) else { continue };
            let (mut x, mut d) = (Vec::new(), Vec::new());
            let (mut i, mut j) = (0, 0);
            while i < ka.x.len().min(ka.y.len()) && j < kb.x.len().min(kb.y.len()) {
                if ka.x[i] == kb.x[j] {
                    x.push(ka.x[i]);
                    d.push(kb.y[j] - ka.y[i]);
                    i += 1;
                    j += 1;
                } else if ka.x[i] < kb.x[j] {
                    i += 1;
                } else if ka.x[i] > kb.x[j] {
                    j += 1;
                } else {
                    i += 1;
                    j += 1;
                }
            }
            if x.len() != ka.x.len() || x.len() != kb.x.len() {
                s.hinweise.push(format!("{} ({}): A hat {} Punkte, B hat {}. Verglichen sind nur die {} gemeinsamen.", bild_a.titel, ka.name, ka.x.len(), kb.x.len(), x.len()));
            }
            let einheit = ka.x_einheit.clone();
            s.abweichung(&format!("{} ({})", bild_a.titel, ka.name), &ka.y_einheit, &x, &d, |v| format!("{} {einheit}", dez(v, if v.abs() >= 100.0 { 0 } else { 3 })));
            s.kurve(tafel_kurve_name(&bild_a.datei, &ka.name), &ka.x_einheit, &ka.y_einheit, x, d);
        }
    }
    for za in &a.kennzahlen {
        if let Some(zb) = b.kennzahlen.iter().find(|x| x.name == za.name && x.einheit == za.einheit) {
            s.zahl(format!("{} B − A", za.name), zb.wert - za.wert, &za.einheit, "");
        }
    }
}

/// Die Kennzahl, die das Fazit trägt: die größte Abweichung der wichtigsten Kurve.
pub(crate) fn leitzahl(v: &Vergleich) -> Option<(&'static str, &Kennzahl)> {
    let (was, ende) = match v.art.as_str() {
        "frequenzgang" => ("des Betrags", "Betrag: größte Abweichung"),
        "harmonische" => ("eines Obertons", "größter Unterschied eines Obertons"),
        "kennlinie" => ("des Ausgangspegels", "Ausgangspegel: größte Abweichung"),
        "zeitverhalten" => ("im Verlauf der Verstärkung", "Verlauf: größte Abweichung"),
        // Tafel-Arten: die erste Kurve trägt das Fazit
        _ => return v.kennzahlen.iter().find(|kz| kz.name.ends_with(": größte Abweichung")).map(|kz| ("der ersten Kurve", kz)),
    };
    let mut beste: Option<&Kennzahl> = None;
    for kz in v.kennzahlen.iter().filter(|kz| kz.name.ends_with(ende)) {
        if beste.is_none_or(|b| kz.wert > b.wert) {
            beste = Some(kz);
        }
    }
    beste.map(|kz| (was, kz))
}
