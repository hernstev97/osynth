//! Berichte in Markdown: je Fall (`bericht.md`), je Vergleich (`vergleich.md`), die CPU-Messung
//! (`leistung.md`) und die Übersicht über viele Fälle. Deutsch, Dezimalkomma, keine Zeitstempel.
use super::bilder::{Datei, samples};
use super::vergleich::{HOERBEREICH, leitzahl, sprung_name};
use super::zahl::{db, dez, dez_vz, fein, hz, md, zeit};
use crate::aufnahme::{Fall, Plan};
use crate::ergebnis::{Ergebnis, Frequenzgang, Harmonische, Kennlinie, Kennzahl, Leistung, Messdatei, Vergleich, Zeitverhalten};
use std::fmt::Write as _;

/// Abklingen der Impulsantwort: darüber gilt die Kurve als abgeschnitten (Toleranzen, Abschnitt 3).
const ABKLING_GRENZE_DB: f64 = -140.0;
/// Drift eines Kennlinienpunkts und Streuung am Abschnittsende: darüber nicht eingeschwungen.
const EINSCHWING_GRENZE_DB: f64 = 0.01;
/// Unterschied der Kanäle: darüber steht eine Warnung im Bericht.
const KANAL_GRENZE_DBFS: f64 = -120.0;
/// Rest der Kennlinien-Anpassung: bis hier „passt“, bis zur zweiten Grenze „passt ungefähr“.
const REST_GUT_DB: f64 = 0.1;
const REST_GROB_DB: f64 = 0.5;

/// Abschnitt im Bericht eines Falls, wenn es eine CPU-Messung gibt. Fester Text ohne Zahlen.
pub(crate) const LEISTUNG_ABSCHNITT: &str =
    "## CPU-Last\n\nDie Rechenzeit steht in [leistung.md](leistung.md). Sie schwankt von Lauf zu Lauf und gehört deshalb nicht in diesen Bericht.\n";

/// Obertöne unter diesem Pegel nennt die Tabelle nicht als „stärkste“ (Rundungsrauschen).
const STARK_AB_DBFS: f64 = -140.0;

const FESTE_FREQUENZEN: [f64; 10] = [20.0, 50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10_000.0, 20_000.0];

/// Überschrift der Art eines Ergebnisses.
pub(crate) fn art_name(e: &Ergebnis) -> &'static str {
    match e {
        Ergebnis::Frequenzgang(f) if f.verfahren == "sweep" => "Frequenzgang (Sweep)",
        Ergebnis::Frequenzgang(_) => "Frequenzgang",
        Ergebnis::Harmonische(_) => "Obertöne",
        Ergebnis::Kennlinie(_) => "Kennlinie",
        Ergebnis::Zeitverhalten(z) if z.verfahren == "demodulation" => "Zeitverhalten eines Bands",
        Ergebnis::Zeitverhalten(_) => "Zeitverhalten",
        Ergebnis::Vorecho(_) => "Vor- und Nachschwingen",
        Ergebnis::Spitzen(_) => "Spitzenpegel und True Peak",
        Ergebnis::Lautheit(_) => "Lautheit",
        Ergebnis::Aliasprofil(_) => "Aliasing-Profil",
        Ergebnis::Zweiton(_) => "Zweiton",
        Ergebnis::Edc(_) => "Energy Decay Curve (EDC / RT60)",
    }
}

fn art_name_kurz(art: &str) -> &'static str {
    match art {
        "frequenzgang" => "Frequenzgang",
        "harmonische" => "Obertöne",
        "kennlinie" => "Kennlinie",
        "zeitverhalten" => "Zeitverhalten",
        "vorecho" => "Vor- und Nachschwingen",
        "spitzen" => "Spitzenpegel und True Peak",
        "lautheit" => "Lautheit",
        "aliasprofil" => "Aliasing-Profil",
        "zweiton" => "Zweiton",
        "edc" => "Energy Decay Curve (EDC / RT60)",
        _ => "Ergebnis",
    }
}

fn dbfs(x: f64) -> String {
    let s = db(x, 1);
    if s == "digital null" { s } else { format!("{s} dBFS") }
}

fn db_mit(x: f64, stellen: usize) -> String {
    let s = db(x, stellen);
    if s == "digital null" { s } else { format!("{s} dB") }
}

/// Verhältnis in dB und zusätzlich in Prozent, wie man THD gewohnt ist.
fn db_prozent(x: f64) -> String {
    let s = db(x, 1);
    if s == "digital null" {
        return s;
    }
    let p = 100.0 * 10f64.powf(x / 20.0);
    let stellen = if p >= 10.0 {
        1
    } else if p >= 0.1 {
        2
    } else {
        4
    };
    if p >= 0.000_05 { format!("{s} dB ({} %)", dez(p, stellen)) } else { format!("{s} dB") }
}

fn plan_text(fall: &Fall) -> String {
    let fs = fall.abtastrate as f64;
    match &fall.plan {
        Plan::Impuls { hoehe, laenge, .. } => {
            format!("Impuls der Höhe {}, Fenster {} Samples ({})", dez(*hoehe, 3), laenge, zeit(*laenge as f64 / fs))
        }
        Plan::Sweep { dauer, f_start, f_ende, amplitude, .. } => {
            format!("Sweep von {} bis {} über {}, Amplitude {}", hz(*f_start), hz(*f_ende), zeit(*dauer as f64 / fs), dez(*amplitude, 3))
        }
        Plan::Ton { fenster, segmente } => format!("{} Töne, Messfenster je {} Samples ({})", segmente.len(), fenster, zeit(*fenster as f64 / fs)),
        Plan::Kennlinie { periode, segmente } => {
            format!("Sinus {} in {} Pegelstufen", hz(fs / (*periode).max(1) as f64), segmente.len())
        }
        Plan::Sprung { periode, abschnitte } => {
            format!("Sinus {} in {} Abschnitten mit festem Pegel", hz(fs / (*periode).max(1) as f64), abschnitte.len())
        }
        Plan::Band { periode, amplitude, ausloeser, fenster, abschnitte } => {
            let wo = match (ausloeser.ziel, ausloeser.kanal) {
                (crate::aufnahme::AusloeserZiel::Haupt, _) if ausloeser.periode == *periode => "im Hauptsignal (der Messton selbst springt)".to_string(),
                (crate::aufnahme::AusloeserZiel::Haupt, _) => "im Hauptsignal".to_string(),
                (crate::aufnahme::AusloeserZiel::Sidechain, _) => "am Neben-Eingang (Sidechain)".to_string(),
            };
            let kanal = match ausloeser.kanal {
                crate::aufnahme::AusloeserKanal::Beide => "",
                crate::aufnahme::AusloeserKanal::Links => ", nur links",
                crate::aufnahme::AusloeserKanal::Rechts => ", nur rechts",
            };
            format!(
                "Messton {} mit {}, Auslöser {} {wo}{kanal} in {} Abschnitten, Fenster der Demodulation {} Samples ({})",
                hz(fs / (*periode).max(1) as f64),
                dbfs(crate::db(*amplitude)),
                hz(fs / ausloeser.periode.max(1) as f64),
                abschnitte.len(),
                fenster,
                zeit(*fenster as f64 / fs)
            )
        }
        Plan::Vorecho { hoehe, laenge, .. } => format!("Impuls der Höhe {}, Fenster {} Samples ({})", dez(*hoehe, 3), laenge, zeit(*laenge as f64 / fs)),
        Plan::Spitzen { quelle, .. } | Plan::Lautheit { quelle, .. } => quelle_text(quelle, fs),
        Plan::Aliasprofil { fenster, segmente } => format!("{} Töne, Messfenster je {} Samples ({})", segmente.len(), fenster, zeit(*fenster as f64 / fs)),
        Plan::Zweiton { fenster, bin_a, bin_b, amplitude_a, amplitude_b, .. } => format!(
            "zwei Töne: {} mit {} und {} mit {}, Messfenster {} Samples",
            hz(*bin_a as f64 * fs / (*fenster).max(1) as f64),
            dbfs(crate::db(*amplitude_a)),
            hz(*bin_b as f64 * fs / (*fenster).max(1) as f64),
            dbfs(crate::db(*amplitude_b)),
            fenster
        ),
        Plan::Edc { hoehe, laenge, .. } => format!("Impuls der Höhe {}, Fenster {} Samples ({})", dez(*hoehe, 3), laenge, zeit(*laenge as f64 / fs)),
    }
}

fn quelle_text(q: &crate::aufnahme::Quelle, fs: f64) -> String {
    use crate::aufnahme::Quelle;
    match q {
        Quelle::Sinus { zaehler, nenner, phase_grad, abschnitte, .. } => {
            let pegel: Vec<String> = abschnitte.iter().take(6).map(|a| format!("{} für {}", dbfs(crate::db(a.amplitude_l.max(a.amplitude_r))), zeit(a.laenge as f64 / fs))).collect();
            format!(
                "Sinus {} (fs · {zaehler}/{nenner}), Anfangsphase {}°, {} Abschnitte: {}{}",
                hz(fs * *zaehler as f64 / (*nenner).max(1) as f64),
                dez(*phase_grad, 1),
                abschnitte.len(),
                pegel.join(", "),
                if abschnitte.len() > 6 { " …" } else { "" }
            )
        }
        Quelle::Wechsel { halb, amplitude, .. } => format!("Folge +a, −a … mit Phasensprung, a = {}, zweimal {} Samples", dez(*amplitude, 4), halb),
        Quelle::Programm { laenge, pegel_db, saat } => format!("Programmsignal, {}, Pegel {} dB, Saat {saat}", zeit(*laenge as f64 / fs), dez_vz(*pegel_db, 1)),
        Quelle::RosaRauschen { laenge, pegel_dbfs, saat } => format!("Rosa Rauschen (−3 dB/Okt), {}, RMS {}, Saat {saat}", zeit(*laenge as f64 / fs), dbfs(*pegel_dbfs)),
        Quelle::Datei { name, laenge, sha256 } => format!("Datei „{name}“, {} (SHA-256 `{}`)", zeit(*laenge as f64 / fs), sha256),
    }
}

fn zeile(s: &mut String, was: &str, wert: &str) {
    let _ = writeln!(s, "| {} | {} |", md(was), md(wert));
}

fn tabelle_gemessen(s: &mut String, fall: &Fall) {
    s.push_str("## Was gemessen wurde\n\n| Was | Wert |\n|---|---|\n");
    zeile(s, "Fall", &format!("`{}`", fall.name));
    zeile(s, "Kandidat", &fall.kandidat.name);
    if !fall.kandidat.spec.is_empty() {
        zeile(s, "Geöffnet als", &format!("`{}`", fall.kandidat.spec));
    }
    if fall.kandidat.parameter.is_empty() {
        zeile(s, "Gesetzte Parameter", "keine");
    }
    for p in &fall.kandidat.parameter {
        let anzeige = if p.text.is_empty() { "ohne Anzeige".to_string() } else { p.text.clone() };
        zeile(s, &format!("Parameter „{}“", p.name), &format!("{anzeige} (normiert {})", dez(p.normiert, 4)));
    }
    if let Some(z) = &fall.kandidat.zustand_sha256 {
        zeile(s, "Geladener Zustand", &format!("SHA-256 `{z}`"));
    }
    zeile(s, "Abtastrate", &format!("{} Hz", fall.abtastrate));
    zeile(s, "Blockgröße", &format!("{} Samples", fall.blockgroesse));
    zeile(s, "Gemeldete Latenz", &format!("{} Samples ({})", fall.latenz_gemeldet, zeit(fall.latenz_gemeldet as f64 / fall.abtastrate.max(1) as f64)));
    zeile(s, "Testsignal", &plan_text(fall));
    if let Some(k) = fall.kanaele {
        let ein = match k.ein {
            crate::aufnahme::Eingang::Mitte => "links und rechts gleich (Mitte)",
            crate::aufnahme::Eingang::Links => "nur links",
            crate::aufnahme::Eingang::Rechts => "nur rechts",
            crate::aufnahme::Eingang::Seite => "links und rechts gegenphasig (Seite)",
        };
        zeile(s, "Kanäle des Testsignals", ein);
        if crate::analyse::hat_ausgaenge(&fall.plan) {
            let namen = k.aus.namen();
            zeile(s, "Ausgewerteter Ausgang", fall.ausgang.as_deref().unwrap_or(namen[0]));
        }
    }
    if !fall.teile.is_empty() {
        zeile(s, "Summe der Antworten von", &fall.teile.iter().map(|t| format!("`{t}`")).collect::<Vec<_>>().join(", "));
    }
    if let Some(soll) = &fall.soll
        && let Ok(text) = serde_json::to_string(soll)
    {
        zeile(s, "Prüfgerät", &format!("`{text}`"));
    }
    s.push('\n');
}

/// Warnungen zu einem Ergebnis, jede ein vollständiger Satz.
pub(crate) fn warnungen(e: &Ergebnis) -> Vec<String> {
    let mut w = Vec::new();
    let kanaele = |w: &mut Vec<String>, abweichung: f64| {
        if abweichung > KANAL_GRENZE_DBFS {
            w.push(format!(
                "Linker und rechter Kanal sind verschieden: Der größte Unterschied der Antworten liegt bei {}. Ausgewertet ist nur der linke Kanal.",
                dbfs(abweichung)
            ));
        }
    };
    match e {
        Ergebnis::Frequenzgang(f) => {
            if let Some(a) = f.abkling_db
                && a > ABKLING_GRENZE_DB
            {
                w.push(format!(
                    "Die Impulsantwort ist im Messfenster nicht abgeklungen: In den letzten 10 % stecken noch {} der Energie (Grenze {} dB). Die Kurve kann deshalb falsch sein; ein längeres Fenster hilft.",
                    db_mit(a, 1),
                    dez(ABKLING_GRENZE_DB, 0)
                ));
            }
            kanaele(&mut w, f.rechts_abweichung_dbfs);
        }
        Ergebnis::Harmonische(h) => kanaele(&mut w, h.rechts_abweichung_dbfs),
        Ergebnis::Kennlinie(k) => {
            let schlecht: Vec<&crate::ergebnis::KennPunkt> = k.punkte.iter().filter(|p| p.drift_db.abs() > EINSCHWING_GRENZE_DB).collect();
            if let Some(groesster) = schlecht.iter().max_by(|a, b| a.drift_db.abs().total_cmp(&b.drift_db.abs())) {
                w.push(format!(
                    "Nicht eingeschwungen: Bei {} von {} Pegeln ändert sich der Ausgangspegel im Messfenster noch um mehr als {} dB (am stärksten bei {} am Eingang: {} dB). Diese Punkte der Kennlinie sind ungenau; längeres Einschwingen hilft.",
                    schlecht.len(),
                    k.punkte.len(),
                    dez(EINSCHWING_GRENZE_DB, 2),
                    dbfs(groesster.ein_dbfs),
                    dez_vz(groesster.drift_db, 3)
                ));
            }
            if let Some(m) = &k.anpassung
                && m.rest_max_db > REST_GROB_DB
            {
                w.push(format!(
                    "Die Anpassung passt nicht: Das Modell eines Abwärtskompressors weicht um bis zu {} dB von der gemessenen Kennlinie ab. Schwelle, Ratio und Knie sagen dann wenig.",
                    dez(m.rest_max_db, 2)
                ));
            }
            kanaele(&mut w, k.rechts_abweichung_dbfs);
        }
        Ergebnis::Zeitverhalten(z) => {
            if z.streuung_db > EINSCHWING_GRENZE_DB {
                w.push(format!(
                    "Nicht eingeschwungen oder Phase gedreht: Am Ende der Abschnitte schwankt die punktweise Verstärkung noch um {} dB (Grenze {} dB). Die Zeiten stammen deshalb aus dem Träger-Verlauf, der über eine Periode des Testtons mittelt.",
                    dez(z.streuung_db, 3),
                    dez(EINSCHWING_GRENZE_DB, 2)
                ));
            }
            let ohne = z.spruenge.iter().filter(|s| s.t63_s.is_none()).count();
            if ohne > 0 && !z.spruenge.is_empty() {
                w.push(format!("Bei {ohne} von {} Sprüngen ändert sich die Verstärkung um weniger als 0,1 dB. Dort gibt es keine Zeiten.", z.spruenge.len()));
            }
            kanaele(&mut w, z.rechts_abweichung_dbfs);
        }
        Ergebnis::Vorecho(v) => kanaele(&mut w, v.rechts_abweichung_dbfs),
        Ergebnis::Aliasprofil(a) => kanaele(&mut w, a.rechts_abweichung_dbfs),
        Ergebnis::Zweiton(z) => kanaele(&mut w, z.rechts_abweichung_dbfs),
        Ergebnis::Edc(ed) => kanaele(&mut w, ed.rechts_abweichung_dbfs),
        Ergebnis::Spitzen(_) | Ergebnis::Lautheit(_) => {}
    }
    w
}

fn naechster_punkt(f: &Frequenzgang, ziel: f64) -> Option<usize> {
    let n = f.frequenz_hz.len().min(f.betrag_db.len()).min(f.phase_grad.len());
    let abstand = |i: usize| (f.frequenz_hz[i] / ziel).ln().abs();
    let i = (0..n).filter(|&i| f.frequenz_hz[i] > 0.0).min_by(|&a, &b| abstand(a).total_cmp(&abstand(b)))?;
    // Mehr als eine Sechstel-Oktave daneben heißt: Diese Frequenz gibt es in der Messung nicht.
    if abstand(i) > std::f64::consts::LN_2 / 6.0 { None } else { Some(i) }
}

fn kennzahlen_frequenzgang(s: &mut String, fall: &Fall, f: &Frequenzgang) {
    s.push_str("| Frequenz | Messpunkt | Betrag | Phase |\n|---:|---:|---:|---:|\n");
    for ziel in FESTE_FREQUENZEN {
        if let Some(i) = naechster_punkt(f, ziel) {
            let _ = writeln!(
                s,
                "| {} Hz | {} | {} dB | {}° |",
                dez(ziel, 0),
                hz(f.frequenz_hz[i]),
                dez_vz(f.betrag_db[i].max(crate::DB_BODEN), 2),
                dez_vz(f.phase_grad[i], 1)
            );
        }
    }
    s.push_str("\nDie Phase gilt nach Abzug der gemeldeten Latenz.\n\n| Kennzahl | Wert |\n|---|---|\n");
    let n = f.frequenz_hz.len().min(f.betrag_db.len());
    let im_band: Vec<usize> = (0..n).filter(|&i| (HOERBEREICH.0..=HOERBEREICH.1).contains(&f.frequenz_hz[i])).collect();
    if let Some(&i) = im_band.iter().max_by(|&&a, &&b| f.betrag_db[a].total_cmp(&f.betrag_db[b]).then(b.cmp(&a))) {
        zeile(s, "Größter Betrag (20 Hz bis 20 kHz)", &format!("{} dB bei {}", dez_vz(f.betrag_db[i], 2), hz(f.frequenz_hz[i])));
    }
    if let Some(&i) = im_band.iter().min_by(|&&a, &&b| f.betrag_db[a].total_cmp(&f.betrag_db[b]).then(a.cmp(&b))) {
        zeile(s, "Kleinster Betrag (20 Hz bis 20 kHz)", &format!("{} bei {}", db_mit(f.betrag_db[i], 2), hz(f.frequenz_hz[i])));
    }
    zeile(s, "Latenz gemeldet", &samples(f.latenz_bezug as f64));
    match f.latenz_spitze {
        Some(spitze) => zeile(s, "Latenz gemessen (Spitze der Impulsantwort)", &samples(spitze as f64)),
        None => zeile(s, "Latenz gemessen", "nicht bestimmt (nur beim Impulsverfahren)"),
    }
    if let Some(a) = f.abkling_db {
        zeile(s, "Abklingen (Energie in den letzten 10 % des Fensters)", &db_mit(a, 1));
    }
    zeile(s, "Unterschied links/rechts", &dbfs(f.rechts_abweichung_dbfs));
    if let Some(n) = &f.neutral {
        zeile(s, "Größte Abweichung des Betrags von 0 dB (20 Hz bis 20 kHz)", &format!("{} dB bei {}", fein(n.betrag_max_db), hz(n.betrag_bei_hz)));
        zeile(s, "Größte Abweichung der Phase von der reinen Verzögerung (gemeldete Latenz)", &format!("{}° bei {}", fein(n.phase_max_grad), hz(n.phase_bei_hz)));
    }
    zeile(s, "Frequenzpunkte", &format!("{} (FFT-Länge {}, Abtastrate {} Hz)", n, f.fft_laenge, fall.abtastrate));
    s.push('\n');
}

fn kennzahlen_harmonische(s: &mut String, h: &Harmonische) {
    s.push_str("| Ton | Frequenz | Eingang | Grundton | THD | THD+N | Alias-Summe | Stärkste Obertöne |\n|---:|---:|---:|---:|---:|---:|---:|---|\n");
    for (nr, t) in h.toene.iter().enumerate() {
        let mut starke: Vec<&crate::ergebnis::Oberton> = t.harmonische.iter().filter(|o| o.pegel_dbfs >= STARK_AB_DBFS).collect();
        starke.sort_by(|a, b| b.pegel_dbfs.total_cmp(&a.pegel_dbfs).then(a.ordnung.cmp(&b.ordnung)));
        let liste: Vec<String> = starke.iter().take(3).map(|o| format!("{}. Ordnung {} dBc", o.ordnung, dez(o.pegel_dbc, 1))).collect();
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} | {} | {} | {} |",
            nr + 1,
            hz(t.frequenz_hz),
            dbfs(t.pegel_ein_dbfs),
            dbfs(t.grundton_dbfs),
            db_prozent(t.thd_db),
            db_prozent(t.thd_n_db),
            db_mit(t.alias_db, 1),
            if liste.is_empty() { "keine".to_string() } else { liste.join("; ") }
        );
    }
    s.push_str(
        "\nTHD zählt nur die Obertöne unter der halben Abtastrate, THD+N alles außer dem Grundton. \
         Die Alias-Summe sind Obertöne über der halben Abtastrate, die zurückfalten. \
         dBc heißt: bezogen auf den Grundton.\n\n| Kennzahl | Wert |\n|---|---|\n",
    );
    zeile(s, "Messfenster", &format!("{} Samples", h.fenster));
    zeile(s, "Unterschied links/rechts", &dbfs(h.rechts_abweichung_dbfs));
    s.push('\n');
}

fn kennzahlen_kennlinie(s: &mut String, k: &Kennlinie) {
    s.push_str("| Kennzahl | Wert |\n|---|---|\n");
    zeile(s, "Testton", &hz(k.frequenz_hz));
    match &k.anpassung {
        Some(m) => {
            zeile(s, "Schwelle", &format!("{} dBFS", dez(m.schwelle_db, 2)));
            zeile(s, "Ratio", &format!("{} : 1", dez(m.ratio, 2)));
            zeile(s, "Knie", &format!("{} dB", dez(m.knie_db, 2)));
            zeile(s, "Aufholung", &format!("{} dB", dez_vz(m.aufholung_db, 2)));
            zeile(s, "Rest der Anpassung", &format!("{} dB im Mittel (RMS), höchstens {} dB", fein(m.rest_rms_db), fein(m.rest_max_db)));
        }
        None => zeile(s, "Anpassung", "keine"),
    }
    zeile(s, "Unterschied links/rechts", &dbfs(k.rechts_abweichung_dbfs));
    s.push('\n');
    match &k.anpassung {
        Some(m) if m.rest_max_db <= REST_GUT_DB => {
            s.push_str("Das Modell eines Abwärtskompressors (Schwelle, Ratio, Knie, Aufholung) passt zur gemessenen Kennlinie.\n\n");
        }
        Some(m) if m.rest_max_db <= REST_GROB_DB => {
            s.push_str("Das Modell eines Abwärtskompressors passt nur ungefähr. Schwelle, Ratio und Knie sind Näherungen.\n\n");
        }
        Some(_) => s.push_str("Das Modell eines Abwärtskompressors passt nicht zur gemessenen Kennlinie. Schwelle, Ratio und Knie sagen hier wenig.\n\n"),
        None => s.push_str("Für diese Kennlinie gibt es keine Anpassung an ein Modell.\n\n"),
    }
    if !k.punkte.is_empty() && k.punkte.len() <= 80 {
        s.push_str("| Eingang | Ausgang | Verstärkung | Drift im Messfenster |\n|---:|---:|---:|---:|\n");
        for p in &k.punkte {
            let _ = writeln!(
                s,
                "| {} | {} | {} dB | {} dB |",
                dbfs(p.ein_dbfs),
                dbfs(p.aus_dbfs),
                dez_vz(p.verstaerkung_db.max(crate::DB_BODEN), 2),
                fein(p.drift_db)
            );
        }
        s.push('\n');
    }
}

fn zeit_oder_strich(t: Option<f64>) -> String {
    t.map(zeit).unwrap_or_else(|| "–".into())
}

fn kennzahlen_zeitverhalten(s: &mut String, z: &Zeitverhalten) {
    if z.spruenge.is_empty() {
        s.push_str("Die Aufnahme enthält keinen Sprung.\n\n");
    } else {
        if z.verfahren == "demodulation" {
            s.push_str("„Pegel am Eingang“ ist hier der Pegel des Auslösers; die Verstärkung ist die des Messtons.\n\n");
        }
        s.push_str("| Sprung | Zeitpunkt | Pegel am Eingang | Verstärkung vorher | nachher | t63 | t10–90 | tau | Überschwingen |\n|---:|---:|---|---:|---:|---:|---:|---:|---:|\n");
        for (nr, sp) in z.spruenge.iter().enumerate() {
            let _ = writeln!(
                s,
                "| {} | {} s | {} → {} dBFS | {} dB | {} dB | {} | {} | {} | {} dB |",
                nr + 1,
                dez(sp.zeit_s, 3),
                db(sp.von_dbfs, 1),
                db(sp.nach_dbfs, 1),
                dez_vz(sp.g_start_db, 2),
                dez_vz(sp.g_ende_db, 2),
                zeit_oder_strich(sp.t63_s),
                zeit_oder_strich(sp.t10_90_s),
                zeit_oder_strich(sp.tau_s),
                dez(sp.ueberschwingen_db, 2)
            );
        }
        s.push_str(
            "\nt63: Zeit, bis 63 % der Änderung erreicht sind. t10–90: Zeit von 10 % bis 90 %. \
             tau: Zeitkonstante einer angepassten Exponentialkurve.\n\n",
        );
    }
    s.push_str("| Kennzahl | Wert |\n|---|---|\n");
    zeile(s, "Testton", &hz(z.frequenz_hz));
    let verfahren = match z.verfahren.as_str() {
        "punktweise" => "punktweise (Sample für Sample)",
        "traeger" => "Träger (über eine Periode gemittelt)",
        "demodulation" => "Demodulation des Messtons (gleitendes Fenster, Sample für Sample)",
        anderes => anderes,
    };
    zeile(s, "Verlauf für die Zeiten", verfahren);
    zeile(s, "Schwankung am Ende der Abschnitte", &format!("{} dB", fein(z.streuung_db)));
    zeile(s, "Unterschied links/rechts", &dbfs(z.rechts_abweichung_dbfs));
    s.push('\n');
}

/// Sätze und Tabelle einer Tafel (neue Ergebnisarten).
fn kennzahlen_tafel(s: &mut String, t: &crate::ergebnis::Tafel) {
    for satz in &t.saetze {
        let _ = writeln!(s, "{satz}\n");
    }
    s.push_str("| Kennzahl | Wert | Wo |\n|---|---:|---|\n");
    for kz in &t.kennzahlen {
        let ganz = matches!(kz.einheit.as_str(), "Samples" | "Stellen" | "Blöcke");
        let wert = if kz.einheit.starts_with("dB") && kz.wert <= crate::DB_BODEN + 1e-9 {
            "digital null".to_string()
        } else if ganz {
            format!("{} {}", dez(kz.wert, 0), kz.einheit)
        } else {
            format!("{} {}", dez(kz.wert, if kz.einheit == "ms" { 3 } else { 2 }), kz.einheit)
        };
        let _ = writeln!(s, "| {} | {} | {} |", md(&kz.name), wert, md(&kz.bei));
    }
    s.push('\n');
}

fn kennzahl_wert(kz: &Kennzahl) -> String {
    let ganz = matches!(kz.einheit.as_str(), "Samples" | "Punkte");
    let mit_vorzeichen = kz.name.contains("B − A");
    let zahl = if ganz {
        if mit_vorzeichen { dez_vz(kz.wert, 0) } else { dez(kz.wert, 0) }
    } else {
        let s = fein(kz.wert);
        if mit_vorzeichen && kz.wert > 0.0 { format!("+{s}") } else { s }
    };
    if kz.einheit.is_empty() { zahl } else { format!("{zahl} {}", kz.einheit) }
}

/// Tabelle der Kennzahlen eines Vergleichs. `ersetzen` benennt „B − A“ um, wenn die Seiten im
/// Bericht anders heißen.
fn tabelle_kennzahlen(s: &mut String, v: &Vergleich, ersetzen: Option<&str>) {
    s.push_str("| Kennzahl | Wert | Wo |\n|---|---:|---|\n");
    for kz in &v.kennzahlen {
        let name = match ersetzen {
            Some(neu) => kz.name.replace("B − A", neu),
            None => kz.name.clone(),
        };
        let _ = writeln!(s, "| {} | {} | {} |", md(&name), kennzahl_wert(kz), md(&kz.bei));
    }
    s.push('\n');
}

fn bilder_einbinden(s: &mut String, bilder: &[&Datei]) {
    for b in bilder {
        let _ = writeln!(s, "![{}]({})\n", md(&b.titel).replace(['[', ']'], ""), b.name);
    }
}

/// `bericht.md` eines Falls.
pub(crate) fn fall(fall: &Fall, e: &Ergebnis, bilder: &[Datei], bezug: Option<(&Vergleich, &[String])>, mit_leistung: bool) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# {}: {}\n", fall.kandidat.name, art_name(e));
    tabelle_gemessen(&mut s, fall);

    let warn = warnungen(e);
    if !warn.is_empty() {
        s.push_str("## Warnungen\n\n");
        for w in &warn {
            let _ = writeln!(s, "- {w}");
        }
        s.push('\n');
    }

    s.push_str("## Kennzahlen\n\n");
    match e {
        Ergebnis::Frequenzgang(f) => kennzahlen_frequenzgang(&mut s, fall, f),
        Ergebnis::Harmonische(h) => kennzahlen_harmonische(&mut s, h),
        Ergebnis::Kennlinie(k) => kennzahlen_kennlinie(&mut s, k),
        Ergebnis::Zeitverhalten(z) => kennzahlen_zeitverhalten(&mut s, z),
        andere => {
            if let Some(t) = andere.tafel() {
                kennzahlen_tafel(&mut s, &t);
            }
        }
    }
    if fall.kanaele.is_some() && fall.ausgang.is_none() && crate::analyse::hat_ausgaenge(&fall.plan) {
        let zweiter = fall.kanaele.map(|k| k.aus.namen()[1]).unwrap_or("rechts");
        let _ = writeln!(s, "Der zweite Ausgang ({zweiter}) ist getrennt ausgewertet: [{zweiter}/bericht.md]({zweiter}/bericht.md).\n");
    }

    let (abweichung, kurven): (Vec<&Datei>, Vec<&Datei>) = bilder.iter().partition(|b| b.name.starts_with("abweichung"));
    if !kurven.is_empty() {
        s.push_str("## Bilder\n\n");
        bilder_einbinden(&mut s, &kurven);
    }
    if matches!(e, Ergebnis::Edc(_)) {
        if kurven.is_empty() {
            s.push_str("## Bilder\n\n");
        }
        s.push_str("![Energy Decay Curve (PNG)](edc.png)\n\n");
        if fall.ausgang.is_none() {
            s.push_str("![Impulsantwort-Spektrogramm (PNG)](spektrogramm.png)\n\n");
        }
    }

    if let Some((v, hinweise)) = bezug {
        let _ = writeln!(s, "## Abweichung von {}\n", v.name_a);
        let _ = writeln!(s, "Verglichen ist die Messung mit „{}“. Alle Differenzen sind Messung minus Bezug.\n", v.name_a);
        let _ = writeln!(s, "{}\n", fazit(v));
        tabelle_kennzahlen(&mut s, v, Some("Messung − Bezug"));
        for h in hinweise {
            let _ = writeln!(s, "{h}\n");
        }
        bilder_einbinden(&mut s, &abweichung);
    }

    if mit_leistung {
        s.push_str(LEISTUNG_ABSCHNITT);
        s.push('\n');
    }
    s.truncate(s.trim_end().len());
    s.push('\n');
    s
}

/// Ein Satz: die größte Abweichung und wo sie liegt.
pub(crate) fn fazit(v: &Vergleich) -> String {
    let alles_null = v.kennzahlen.iter().filter(|kz| kz.einheit != "Punkte").all(|kz| kz.wert == 0.0);
    match leitzahl(v) {
        Some(_) if alles_null => "Die beiden Ergebnisse sind gleich: Alle Abweichungen sind exakt 0.".into(),
        Some((was, kz)) if kz.bei.is_empty() => {
            format!("Größte Abweichung {was}: {} {}.", fein(kz.wert), kz.einheit)
        }
        Some((was, kz)) => {
            // Bei den Obertönen steht der Ton im Namen der Kennzahl.
            let ort = match kz.name.split_once(": größter Unterschied") {
                Some((ton, _)) => format!("{ton}, {}", kz.bei),
                None => kz.bei.clone(),
            };
            format!("Größte Abweichung {was}: {} {} bei {ort}.", fein(kz.wert), kz.einheit)
        }
        None => "Für diese Art von Ergebnis gibt es keine Kennzahl der größten Abweichung.".into(),
    }
}

fn seite(s: &mut String, kuerzel: &str, name: &str, fall: &Fall) {
    let mut teile = vec![format!("Fall `{}`", fall.name)];
    if !fall.kandidat.spec.is_empty() {
        teile.push(format!("geöffnet als `{}`", fall.kandidat.spec));
    }
    for p in &fall.kandidat.parameter {
        teile.push(format!("{} = {}", p.name, if p.text.is_empty() { dez(p.normiert, 4) } else { p.text.clone() }));
    }
    teile.push(format!("gemeldete Latenz {} Samples", fall.latenz_gemeldet));
    zeile(s, &format!("{kuerzel}: {name}"), &teile.join("; "));
}

/// `vergleich.md`.
pub(crate) fn vergleich(a: &Messdatei, b: &Messdatei, v: &Vergleich, hinweise: &[String], bilder: &[Datei]) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# Vergleich: {} gegen {}\n", v.name_a, v.name_b);
    let _ = writeln!(s, "{}. A ist „{}“, B ist „{}“. Alle Differenzen sind B − A.\n", art_name_kurz(&v.art), v.name_a, v.name_b);
    let _ = writeln!(s, "**{}**\n", fazit(v));
    for h in hinweise {
        let _ = writeln!(s, "{h}\n");
    }
    s.push_str("## Kennzahlen\n\n");
    tabelle_kennzahlen(&mut s, v, None);
    if !v.harmonische_tabelle.is_empty() {
        s.push_str("## Harmonische (H2–H5)\n\n");
        for hv in &v.harmonische_tabelle {
            let _ = writeln!(s, "### {}\n", md(&hv.ton));
            let _ = writeln!(s, "| Ordnung | Frequenz | {} (dBc) | {} (dBc) | Abweichung B − A |", md(&v.name_a), md(&v.name_b));
            s.push_str("|---|---:|---:|---:|---:|\n");
            for z in &hv.zeilen {
                let _ = writeln!(
                    s,
                    "| H{} | {} | {} | {} | {} dB |",
                    z.ordnung,
                    hz(z.frequenz_hz),
                    db_mit(z.a_dbc, 1).replace(" dB", " dBc"),
                    db_mit(z.b_dbc, 1).replace(" dB", " dBc"),
                    dez_vz(z.abweichung_db, 2)
                );
            }
            if let (Some(ra), Some(rb), Some(rd)) = (hv.h2_h3_a_db, hv.h2_h3_b_db, hv.h2_h3_abweichung_db) {
                let _ = writeln!(s, "| **H2 / H3** | – | **{} dB** | **{} dB** | **{} dB** |", dez_vz(ra, 2), dez_vz(rb, 2), dez_vz(rd, 2));
            }
            s.push('\n');
        }
    }
    if let Some(mr) = &v.mr_stft {
        s.push_str("## Multi-Resolution STFT Loss (MR-STFT)\n\n");
        let _ = writeln!(
            s,
            "Sample-genaue Ausrichtung: Versatz **{} Samples**, gemeinsam ausgewertet **{} Samples**.\n",
            mr.versatz_samples, mr.verglichene_samples
        );
        let _ = writeln!(
            s,
            "**Gesamtverlust: {}** (Spectral Convergence: {}, Log-Magnitude-L1: {})\n",
            fein(mr.verlust_gesamt),
            fein(mr.sc_mittel),
            fein(mr.mag_l1_mittel)
        );
        s.push_str("| FFT-Fenster | Sprung | Rahmen | Spectral Convergence | Log-Magnitude-L1 | Gesamt |\n|---:|---:|---:|---:|---:|---:|\n");
        for a in &mr.aufloesungen {
            let _ = writeln!(
                s,
                "| {} | {} | {} | {} | {} | {} |",
                a.fft_groesse,
                a.sprung,
                a.rahmen,
                fein(a.spectral_convergence),
                fein(a.log_mag_l1),
                fein(a.gesamt)
            );
        }
        s.push('\n');
    }
    if !bilder.is_empty() {
        s.push_str("## Bilder\n\n");
        bilder_einbinden(&mut s, &bilder.iter().collect::<Vec<_>>());
    }
    s.push_str("## Was verglichen wurde\n\n| Was | Wert |\n|---|---|\n");
    seite(&mut s, "A", &v.name_a, &a.fall);
    seite(&mut s, "B", &v.name_b, &b.fall);
    zeile(&mut s, "Abtastrate", &format!("{} Hz", a.fall.abtastrate));
    zeile(&mut s, "Testsignal", &plan_text(&a.fall));
    s
}

/// `leistung.md`: die CPU-Messung in Worten. Schwankt von Lauf zu Lauf.
pub(crate) fn leistung(l: &Leistung) -> String {
    let mut s = String::from("# CPU-Last\n\n");
    let _ = writeln!(
        s,
        "Rechenzeit je Block von {} Samples bei {} Hz. Ein Block dauert in Echtzeit {} µs; die Last ist der Anteil davon. Gezählt sind {} Blöcke. Die Werte schwanken von Lauf zu Lauf.\n",
        l.blockgroesse,
        l.abtastrate,
        dez(l.block_dauer_ns / 1000.0, 0),
        l.bloecke
    );
    s.push_str("| Kennzahl | Zeit je Block | Last |\n|---|---:|---:|\n");
    let _ = writeln!(s, "| Median | {} µs | {} % |", dez(l.median_ns / 1000.0, 1), dez(l.last_median_prozent, 2));
    let last_mittel = if l.block_dauer_ns > 0.0 { 100.0 * l.mittel_ns / l.block_dauer_ns } else { f64::NAN };
    let _ = writeln!(s, "| Mittel | {} µs | {} % |", dez(l.mittel_ns / 1000.0, 1), dez(last_mittel, 2));
    let _ = writeln!(s, "| 99 % der Blöcke brauchen höchstens | {} µs | {} % |", dez(l.p99_ns / 1000.0, 1), dez(l.last_p99_prozent, 2));
    let _ = writeln!(s, "| Maximum | {} µs | {} % |", dez(l.max_ns / 1000.0, 1), dez(l.last_max_prozent, 2));
    if let Some(cpu) = l.cpu_sekunden {
        let _ = writeln!(s, "\nCPU-Zeit des Plugin-Prozesses über die ganze Messung: {} s.", dez(cpu, 3));
    }
    s
}

/// Zwei bis drei Kennzahlen eines Ergebnisses in einer Zeile, für die Übersicht.
pub(crate) fn kurzfassung(e: &Ergebnis) -> String {
    match e {
        Ergebnis::Frequenzgang(f) => {
            let n = f.frequenz_hz.len().min(f.betrag_db.len());
            let im_band: Vec<usize> = (0..n).filter(|&i| (HOERBEREICH.0..=HOERBEREICH.1).contains(&f.frequenz_hz[i])).collect();
            let mut teile = Vec::new();
            if let Some(&i) = im_band.iter().max_by(|&&a, &&b| f.betrag_db[a].total_cmp(&f.betrag_db[b]).then(b.cmp(&a))) {
                teile.push(format!("größter Betrag {} dB bei {}", dez_vz(f.betrag_db[i], 2), hz(f.frequenz_hz[i])));
            }
            if let Some(&i) = im_band.iter().min_by(|&&a, &&b| f.betrag_db[a].total_cmp(&f.betrag_db[b]).then(a.cmp(&b))) {
                teile.push(format!("kleinster {} bei {}", db_mit(f.betrag_db[i], 2), hz(f.frequenz_hz[i])));
            }
            teile.push(format!("Latenz {}", samples(f.latenz_bezug as f64)));
            teile.join("; ")
        }
        Ergebnis::Harmonische(h) => match h.toene.iter().max_by(|a, b| a.thd_db.total_cmp(&b.thd_db)) {
            Some(t) => format!(
                "{} Töne; höchster THD {} (THD+N {}) bei {}, {}",
                h.toene.len(),
                db_mit(t.thd_db, 1),
                db_mit(t.thd_n_db, 1),
                hz(t.frequenz_hz),
                dbfs(t.pegel_ein_dbfs)
            ),
            None => "keine Töne".into(),
        },
        Ergebnis::Kennlinie(k) => match &k.anpassung {
            Some(m) => format!(
                "Schwelle {} dBFS; Ratio {} : 1; Knie {} dB; Rest höchstens {} dB",
                dez(m.schwelle_db, 2),
                dez(m.ratio, 2),
                dez(m.knie_db, 2),
                fein(m.rest_max_db)
            ),
            None => format!("{} Punkte, keine Anpassung", k.punkte.len()),
        },
        Ergebnis::Zeitverhalten(z) => {
            let zeiten: Vec<String> = z
                .spruenge
                .iter()
                .enumerate()
                .filter_map(|(nr, s)| s.t63_s.map(|t| format!("{}: t63 {}", sprung_name(nr, s.von_dbfs, s.nach_dbfs), zeit(t))))
                .take(3)
                .collect();
            if zeiten.is_empty() { format!("{} Sprünge, keine Zeiten", z.spruenge.len()) } else { zeiten.join("; ") }
        }
        andere => match andere.tafel() {
            Some(t) => {
                let wichtig: Vec<String> = match andere {
                    Ergebnis::Vorecho(_) => vec!["Energie vor der Spitze".into(), "Vorschwingen bis −60 dB".into(), "Nachschwingen bis −60 dB".into()],
                    Ergebnis::Spitzen(_) => vec!["Ausgang: Sample-Spitze".into(), "Ausgang: True Peak nach BS.1770".into(), "Ausgang: True Peak genau".into()],
                    Ergebnis::Lautheit(_) => vec!["Ausgang: integrierte Lautheit".into(), "Ausgang: Lautheitsbereich (LRA)".into(), "Ausgang: True Peak nach BS.1770".into()],
                    Ergebnis::Zweiton(_) => vec!["Differenzton f_B − f_A".into(), "Summe der Faltprodukte (Aliasing)".into()],
                    Ergebnis::Edc(_) => vec!["Breitband: T20 (RT60)".into(), "Breitband: T30 (RT60)".into(), "Breitband: EDT".into()],
                    _ => t.kennzahlen.iter().take(3).map(|k| k.name.clone()).collect(),
                };
                let teile: Vec<String> = wichtig
                    .iter()
                    .filter_map(|name| t.kennzahlen.iter().find(|k| &k.name == name))
                    .map(|k| if k.einheit.starts_with("dB") && k.wert <= crate::DB_BODEN + 1e-9 { format!("{}: digital null", k.name) } else { format!("{}: {} {}", k.name, dez(k.wert, 2), k.einheit) })
                    .collect();
                teile.join("; ")
            }
            None => String::new(),
        },
    }
}

/// Zeile eines Vergleichs für die Übersicht: die größte Abweichung.
pub(crate) fn kurzfassung_vergleich(v: &Vergleich) -> String {
    fazit(v)
}
