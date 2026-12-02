//! Welche Bilder es je Art des Ergebnisses gibt und was sie zeigen.
//!
//! Drei Fälle: ein Ergebnis allein, ein Ergebnis mit Bezug (zweite Linie in jedem Bild, dazu
//! eigene Bilder der Abweichung) und der Vergleich zweier Kandidaten (beide Kurven oben, die
//! Differenz B − A darunter). Die erste Reihe ist immer blau und durchgezogen, die zweite orange
//! und gestrichelt.
use super::svg::{Achse, BLAU, Bild, Eintrag, FARBEN, Feld, GRAU, Kopf, Marke, ORANGE, STRICH, TINTE, VIOLETT, Zeichen};
use super::vergleich::{HOERBEREICH, sprung_name, ton_name};
use super::zahl::{dez, hz_kurz, zeit};
use crate::ergebnis::{Anpassung, Ergebnis, Frequenzgang, Harmonische, Kennlinie, Kurve, Ton, Vergleich, Zeitverhalten};
use crate::wickeln;

/// Ein fertiges Bild mit Dateiname und Titel (der Titel wird im Bericht zum Alternativtext).
pub(crate) struct Datei {
    pub name: String,
    pub titel: String,
    pub svg: String,
}

fn datei(name: impl Into<String>, bild: Bild) -> Datei {
    Datei { name: name.into(), titel: bild.titel.clone(), svg: bild.svg() }
}

const STIL: [(&str, Option<&str>); 2] = [(BLAU, None), (ORANGE, Some(STRICH))];
const PUNKTIERT: &str = "2 4";
/// Unter diesem Betrag sind Phase und Gruppenlaufzeit nur noch Rundungsrauschen.
const PHASE_AB_DB: f64 = -120.0;

fn titel(was: &str, namen: &[&str]) -> String {
    if namen.len() == 1 { format!("{was} · {}", namen[0]) } else { was.to_string() }
}

fn legende(namen: &[&str]) -> Vec<Eintrag> {
    if namen.len() < 2 {
        return Vec::new();
    }
    namen.iter().zip(STIL).map(|(n, (farbe, strich))| Eintrag::linie(n, farbe, strich)).collect()
}

fn bereich(werte: impl Iterator<Item = f64>) -> (f64, f64) {
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for w in werte.filter(|w| w.is_finite()) {
        lo = lo.min(w);
        hi = hi.max(w);
    }
    if lo > hi { (0.0, 0.0) } else { (lo, hi) }
}

fn linie(x: Vec<f64>, y: Vec<f64>, nr: usize, punkte: bool) -> Marke {
    Marke::Linie { x, y, farbe: STIL[nr.min(1)].0, breite: 2.0, strich: STIL[nr.min(1)].1, punkte }
}

/// Feld mit einer Differenzkurve, y-Achse fein an die Kurve angepasst.
fn feld_differenz(kurve: Option<&Kurve>, xa: Achse, y_titel: &str, min_spanne: f64) -> Feld {
    let (x, y) = kurve.map(|k| (k.x.clone(), k.y.clone())).unwrap_or_default();
    let (lo, hi) = bereich(x.iter().zip(&y).filter(|(x, _)| xa.enthaelt(**x)).map(|(_, y)| *y));
    let ya = Achse::linear(lo.min(0.0), hi.max(0.0), min_spanne, 4, y_titel);
    let punkte = x.len() <= 40;
    Feld { xa, ya, marken: vec![Marke::Linie { x, y, farbe: VIOLETT, breite: 1.5, strich: None, punkte }] }
}

fn kurve<'a>(v: &'a Vergleich, name: &str) -> Option<&'a Kurve> {
    v.kurven.iter().find(|k| k.name == name)
}

fn differenz_eintrag(v: &Vergleich) -> Eintrag {
    Eintrag::linie(&format!("Differenz: {} − {}", v.name_b, v.name_a), VIOLETT, None)
}

// ---------------------------------------------------------------------------------------------
// Frequenzgang
// ---------------------------------------------------------------------------------------------

/// Abtastrate, zurückgerechnet aus Frequenz und Punkt.
fn abtastrate(f: &Frequenzgang) -> f64 {
    for (b, hz) in f.bin.iter().zip(&f.frequenz_hz) {
        if *b > 0 && *hz > 0.0 && f.fft_laenge > 0 {
            return hz * f.fft_laenge as f64 / *b as f64;
        }
    }
    48_000.0
}

fn frequenzachse(reihen: &[&Frequenzgang]) -> Achse {
    let fs = reihen.iter().map(|f| abtastrate(f)).fold(f64::INFINITY, f64::min);
    Achse::frequenz(HOERBEREICH.0, HOERBEREICH.1.min(0.5 * fs))
}

/// Phase für das Bild: von der Stelle des größten Betrags aus nach beiden Seiten entfaltet.
/// Wo der Betrag unter −120 dB liegt, bleibt eine Lücke.
pub(crate) fn phase_entfaltet(f: &Frequenzgang) -> Vec<f64> {
    let n = f.phase_grad.len().min(f.betrag_db.len());
    let gilt = |i: usize| f.betrag_db[i] >= PHASE_AB_DB && f.phase_grad[i].is_finite();
    let mut aus = vec![f64::NAN; n];
    let mut anker = None;
    for i in 0..n {
        if gilt(i) && anker.is_none_or(|a: usize| f.betrag_db[i] > f.betrag_db[a]) {
            anker = Some(i);
        }
    }
    let Some(anker) = anker else { return aus };
    aus[anker] = f.phase_grad[anker];
    let mut letzter = anker;
    for i in anker + 1..n {
        if gilt(i) {
            aus[i] = aus[letzter] + wickeln(f.phase_grad[i] - f.phase_grad[letzter]);
            letzter = i;
        }
    }
    letzter = anker;
    for i in (0..anker).rev() {
        if gilt(i) {
            aus[i] = aus[letzter] + wickeln(f.phase_grad[i] - f.phase_grad[letzter]);
            letzter = i;
        }
    }
    aus
}

fn feld_ueber_frequenz(reihen: &[&Frequenzgang], werte: &[Vec<f64>], ya: impl Fn(f64, f64) -> Achse) -> Feld {
    let xa = frequenzachse(reihen);
    let (lo, hi) = bereich(reihen.iter().zip(werte).flat_map(|(f, w)| f.frequenz_hz.iter().zip(w).filter(|(hz, _)| xa.enthaelt(**hz)).map(|(_, w)| *w)));
    let marken = reihen.iter().zip(werte).enumerate().map(|(nr, (f, w))| linie(f.frequenz_hz.clone(), w.clone(), nr, false)).collect();
    Feld { xa, ya: ya(lo, hi), marken }
}

fn feld_betrag(reihen: &[&Frequenzgang]) -> Feld {
    let werte: Vec<Vec<f64>> = reihen.iter().map(|f| f.betrag_db.clone()).collect();
    feld_ueber_frequenz(reihen, &werte, |lo, hi| {
        // Sperrbereiche unten abschneiden, sonst drückt ein Hochpass die ganze Kurve an den Rand.
        let schnitt = (-90.0f64).min(hi - 90.0);
        Achse::linear(lo.max(schnitt), hi, 1.0, 6, "Betrag in dB")
    })
}

fn feld_phase(reihen: &[&Frequenzgang]) -> Feld {
    let werte: Vec<Vec<f64>> = reihen.iter().map(|f| phase_entfaltet(f)).collect();
    feld_ueber_frequenz(reihen, &werte, |lo, hi| Achse::winkel(lo, hi, 10.0, 6, "Phase in Grad"))
}

fn feld_gruppenlaufzeit(reihen: &[&Frequenzgang]) -> Feld {
    let werte: Vec<Vec<f64>> = reihen
        .iter()
        .map(|f| {
            let fs = abtastrate(f);
            f.gruppenlaufzeit_samples.iter().zip(&f.betrag_db).map(|(g, b)| if *b >= PHASE_AB_DB { g / fs * 1000.0 } else { f64::NAN }).collect()
        })
        .collect();
    feld_ueber_frequenz(reihen, &werte, |lo, hi| Achse::linear(lo, hi, 0.1, 6, "Gruppenlaufzeit in ms"))
}

/// Anfang der Impulsantwort: so viele Samples, bis sie auf ein Tausendstel der Spitze gefallen ist.
fn feld_impuls(reihen: &[&Frequenzgang]) -> Option<Feld> {
    let mut n = 0usize;
    for f in reihen {
        let spitze = f.impulsantwort.iter().fold(0.0f64, |m, h| m.max(h.abs()));
        let letzter = f.impulsantwort.iter().rposition(|h| h.abs() >= 1e-3 * spitze && h.abs() > 0.0).unwrap_or(0);
        n = n.max(((letzter + 1) as f64 * 1.25).ceil() as usize).max(32).min(f.impulsantwort.len());
    }
    if n == 0 {
        return None;
    }
    let (lo, hi) = bereich(reihen.iter().flat_map(|f| f.impulsantwort.iter().take(n).copied()));
    let xa = Achse::ganz(-0.02 * n as f64, n as f64 - 1.0 + 0.02 * n as f64, 8, "Zeit in Samples (0 = Impuls)");
    let ya = Achse::linear(lo.min(0.0), hi.max(0.0), 0.02, 6, "Impulsantwort");
    let mut marken = Vec::new();
    for (nr, f) in reihen.iter().enumerate() {
        let m = n.min(f.impulsantwort.len());
        let x: Vec<f64> = (0..m).map(|i| i as f64).collect();
        let y: Vec<f64> = f.impulsantwort[..m].to_vec();
        if n <= 96 {
            if nr == 0 {
                marken.push(Marke::Stiele { x, y, farbe: BLAU, breite: 1.5, versatz: 0.0, kopf: Kopf::Voll, basis: Some(0.0) });
            } else {
                marken.push(Marke::Punkte { x, y, farbe: ORANGE, hohl: true, radius: 4.5 });
            }
        } else {
            marken.push(linie(x, y, nr, false));
        }
    }
    Some(Feld { xa, ya, marken })
}

fn frequenzgang_fall(namen: &[&str], reihen: &[&Frequenzgang]) -> Vec<Datei> {
    let mut aus = vec![
        datei("betrag.svg", Bild { titel: titel("Betrag", namen), legende: legende(namen), felder: vec![feld_betrag(reihen)] }),
        datei("phase.svg", Bild { titel: titel("Phase (nach Abzug der gemeldeten Latenz)", namen), legende: legende(namen), felder: vec![feld_phase(reihen)] }),
        datei("gruppenlaufzeit.svg", Bild { titel: titel("Gruppenlaufzeit", namen), legende: legende(namen), felder: vec![feld_gruppenlaufzeit(reihen)] }),
    ];
    if !reihen[0].impulsantwort.is_empty() {
        let mit: Vec<&Frequenzgang> = reihen.iter().copied().filter(|f| !f.impulsantwort.is_empty()).collect();
        let namen_mit: Vec<&str> = namen.iter().zip(reihen).filter(|(_, f)| !f.impulsantwort.is_empty()).map(|(n, _)| *n).collect();
        if let Some(feld) = feld_impuls(&mit) {
            let mut leg = Vec::new();
            if mit.len() == 2 {
                let stiele = feld.marken.iter().any(|m| matches!(m, Marke::Stiele { .. }));
                if stiele {
                    leg.push(Eintrag { name: namen_mit[0].into(), farbe: BLAU, zeichen: Zeichen::Stiel { kopf: Kopf::Voll } });
                    leg.push(Eintrag { name: namen_mit[1].into(), farbe: ORANGE, zeichen: Zeichen::Punkt { hohl: true } });
                } else {
                    leg = legende(&namen_mit);
                }
            }
            aus.push(datei("impulsantwort.svg", Bild { titel: titel("Impulsantwort (Anfang)", &namen_mit), legende: leg, felder: vec![feld] }));
        }
    }
    aus
}

fn frequenzgang_abweichung(reihen: &[&Frequenzgang], v: &Vergleich) -> Datei {
    let xa = frequenzachse(reihen);
    datei(
        "abweichung.svg",
        Bild {
            titel: format!("Abweichung von {}", v.name_a),
            legende: vec![differenz_eintrag(v)],
            felder: vec![
                feld_differenz(kurve(v, "Betrag B − A"), xa.clone(), "Betrag in dB", 0.002),
                feld_differenz(kurve(v, "Phase B − A"), xa, "Phase in Grad", 0.02),
            ],
        },
    )
}

fn frequenzgang_vergleich(namen: &[&str], reihen: &[&Frequenzgang], v: &Vergleich) -> Vec<Datei> {
    let xa = frequenzachse(reihen);
    let mut leg = legende(namen);
    leg.push(differenz_eintrag(v));
    vec![
        datei(
            "betrag.svg",
            Bild {
                titel: "Betrag: beide Kurven und Differenz".into(),
                legende: leg.clone(),
                felder: vec![feld_betrag(reihen), feld_differenz(kurve(v, "Betrag B − A"), xa.clone(), "Differenz in dB", 0.002)],
            },
        ),
        datei(
            "phase.svg",
            Bild {
                titel: "Phase: beide Kurven und Differenz".into(),
                legende: leg,
                felder: vec![feld_phase(reihen), feld_differenz(kurve(v, "Phase B − A"), xa, "Differenz in Grad", 0.02)],
            },
        ),
        datei("gruppenlaufzeit.svg", Bild { titel: "Gruppenlaufzeit".into(), legende: legende(namen), felder: vec![feld_gruppenlaufzeit(reihen)] }),
    ]
}

// ---------------------------------------------------------------------------------------------
// Obertöne
// ---------------------------------------------------------------------------------------------

/// Tiefster Pegel, der in Spektren und THD-Bildern noch gezeichnet wird.
const PEGEL_BODEN: f64 = -200.0;

#[derive(Clone, Copy, PartialEq)]
enum Zweit {
    Keins,
    /// zweites Ergebnis als hohle Punkte (Sollwerte)
    Bezug,
    /// zweites Ergebnis als zweite Reihe von Stielen
    Kandidat,
}

fn spektrum_achsen(toene: &[&Ton], fenster: usize) -> (Achse, Achse) {
    let t = toene[0];
    let fs = if t.bin > 0 { t.frequenz_hz * fenster as f64 / t.bin as f64 } else { 48_000.0 };
    let von = if t.frequenz_hz < 12.0 {
        2.0
    } else if t.frequenz_hz < 25.0 {
        10.0
    } else {
        20.0
    };
    let xa = Achse::frequenz(von, 0.5 * fs);
    let pegel = toene.iter().flat_map(|t| {
        std::iter::once(t.grundton_dbfs)
            .chain(t.harmonische.iter().map(|o| o.pegel_dbfs))
            .chain(t.alias.iter().map(|a| a.pegel_dbfs))
            .chain(t.spitzen.iter().map(|s| s.pegel_dbfs))
    });
    let (lo, hi) = bereich(pegel.filter(|p| *p > PEGEL_BODEN));
    let oben = ((hi.max(-20.0) / 20.0) - 1e-9).ceil() * 20.0;
    let unten = (((lo - 5.0) / 20.0).floor() * 20.0).clamp(PEGEL_BODEN, oben - 60.0);
    let schritt = if oben - unten > 160.0 { 40.0 } else { 20.0 };
    let unten = ((unten / schritt).floor() * schritt).max(PEGEL_BODEN);
    (xa, Achse::schritte(unten, oben, schritt, "Pegel in dBFS"))
}

/// `beschriften`: Ordnungen der Obertöne anschreiben, die über diesem Pegel liegen.
fn stiele_eines_tons(marken: &mut Vec<Marke>, t: &Ton, farbe: &'static str, alias_farbe: &'static str, versatz: f64, beschriften: Option<f64>) {
    let dicht = t.harmonische.len() > 60;
    let kopf = |hohl: bool| {
        if dicht {
            Kopf::Kein
        } else if hohl {
            Kopf::Hohl
        } else {
            Kopf::Voll
        }
    };
    marken.push(Marke::Stiele {
        x: t.alias.iter().map(|a| a.frequenz_hz).collect(),
        y: t.alias.iter().map(|a| a.pegel_dbfs).collect(),
        farbe: alias_farbe,
        breite: if dicht { 1.0 } else { 1.5 },
        versatz,
        kopf: kopf(true),
        basis: None,
    });
    marken.push(Marke::Stiele {
        x: t.harmonische.iter().map(|o| o.frequenz_hz).collect(),
        y: t.harmonische.iter().map(|o| o.pegel_dbfs).collect(),
        farbe,
        breite: if dicht { 1.0 } else { 1.5 },
        versatz,
        kopf: kopf(false),
        basis: None,
    });
    marken.push(Marke::Stiele { x: vec![t.frequenz_hz], y: vec![t.grundton_dbfs], farbe, breite: 2.5, versatz, kopf: Kopf::Voll, basis: None });
    if let Some(boden) = beschriften {
        marken.push(Marke::Text { x: t.frequenz_hz, y: t.grundton_dbfs, text: "Grundton".into() });
        for o in t.harmonische.iter().filter(|o| o.ordnung <= 9 && o.pegel_dbfs > boden) {
            marken.push(Marke::Text { x: o.frequenz_hz, y: o.pegel_dbfs, text: o.ordnung.to_string() });
        }
    }
}

fn feld_spektrum(namen: &[&str], toene: &[&Ton], fenster: usize, zweit: Zweit) -> (Feld, Vec<Eintrag>) {
    let (xa, ya) = spektrum_achsen(toene, fenster);
    let t = toene[0];
    let mut marken = Vec::new();
    let mut leg = Vec::new();
    let stiel = |name: &str, farbe: &'static str, kopf: Kopf| Eintrag { name: name.into(), farbe, zeichen: Zeichen::Stiel { kopf } };
    if zweit == Zweit::Kandidat && toene.len() == 2 {
        stiele_eines_tons(&mut marken, t, BLAU, BLAU, -2.5, Some(ya.von));
        stiele_eines_tons(&mut marken, toene[1], ORANGE, ORANGE, 2.5, None);
        leg.push(stiel(namen[0], BLAU, Kopf::Voll));
        leg.push(stiel(namen[1], ORANGE, Kopf::Voll));
        if toene.iter().any(|t| t.alias.iter().any(|a| a.pegel_dbfs > ya.von)) {
            leg.push(Eintrag::hinweis("hohler Kopf: Alias-Anteil"));
        }
        leg.push(Eintrag::hinweis("Zahlen: Ordnung"));
    } else {
        // Sonstige Spitzen, soweit sie nicht schon als Alias gezeichnet sind
        let sonst: Vec<_> = t.spitzen.iter().filter(|s| !t.alias.iter().any(|a| a.bin == s.bin)).collect();
        let sonst_sichtbar = sonst.iter().any(|s| s.pegel_dbfs > ya.von + 0.04 * (ya.bis - ya.von));
        marken.push(Marke::Stiele {
            x: sonst.iter().map(|s| s.frequenz_hz).collect(),
            y: sonst.iter().map(|s| s.pegel_dbfs).collect(),
            farbe: GRAU,
            breite: 1.0,
            versatz: 0.0,
            kopf: Kopf::Kein,
            basis: None,
        });
        stiele_eines_tons(&mut marken, t, BLAU, ORANGE, 0.0, Some(ya.von));
        leg.push(stiel("Grundton und Obertöne", BLAU, Kopf::Voll));
        if t.alias.iter().any(|a| a.pegel_dbfs > ya.von) {
            leg.push(stiel("Alias-Anteile", ORANGE, Kopf::Hohl));
        }
        if sonst_sichtbar {
            leg.push(stiel("sonstige Spitzen", GRAU, Kopf::Kein));
        }
        if zweit == Zweit::Bezug && toene.len() == 2 {
            let b = toene[1];
            let mut x = vec![b.frequenz_hz];
            let mut y = vec![b.grundton_dbfs];
            for (f, p) in b.harmonische.iter().map(|o| (o.frequenz_hz, o.pegel_dbfs)).chain(b.alias.iter().map(|a| (a.frequenz_hz, a.pegel_dbfs))) {
                if p > ya.von {
                    x.push(f);
                    y.push(p);
                }
            }
            marken.push(Marke::Punkte { x, y, farbe: TINTE, hohl: true, radius: 5.0 });
            leg.push(Eintrag { name: namen[1].into(), farbe: TINTE, zeichen: Zeichen::Punkt { hohl: true } });
        }
        leg.push(Eintrag::hinweis("Zahlen: Ordnung"));
    }
    (Feld { xa, ya, marken }, leg)
}

fn feld_oberton_differenz(k: Option<&Kurve>, ton: &Ton, xa: Achse) -> Feld {
    let (x, y): (Vec<f64>, Vec<f64>) = k.map(|k| (k.x.iter().map(|o| o * ton.frequenz_hz).collect(), k.y.clone())).unwrap_or_default();
    let (lo, hi) = bereich(y.iter().copied());
    let ya = Achse::linear(lo.min(0.0), hi.max(0.0), 0.002, 4, "Differenz in dB");
    Feld { xa, ya, marken: vec![Marke::Stiele { x, y, farbe: VIOLETT, breite: 1.5, versatz: 0.0, kopf: Kopf::Voll, basis: Some(0.0) }] }
}

/// THD und THD+N über dem Pegel oder der Frequenz. `None` bei weniger als zwei Tönen.
fn bild_thd(namen: &[&str], reihen: &[&Harmonische]) -> Option<Bild> {
    let h = reihen[0];
    if h.toene.len() < 2 {
        return None;
    }
    let mut bins: Vec<u32> = h.toene.iter().map(|t| t.bin).collect();
    bins.sort_unstable();
    bins.dedup();
    let mut pegel: Vec<f64> = h.toene.iter().map(|t| t.pegel_ein_dbfs).collect();
    pegel.sort_by(f64::total_cmp);
    pegel.dedup();
    let ueber_frequenz = bins.len() > 1 && pegel.len() == 1;

    // Gruppen: eine Linie je Frequenz (über dem Pegel) oder eine einzige (über der Frequenz)
    let gruppen: Vec<Option<u32>> = if ueber_frequenz { vec![None] } else { bins.iter().take(FARBEN.len()).map(|b| Some(*b)).collect() };
    let punkte = |h: &Harmonische, gruppe: Option<u32>, wert: fn(&Ton) -> f64| -> (Vec<f64>, Vec<f64>) {
        let mut p: Vec<(f64, f64)> = h
            .toene
            .iter()
            .filter(|t| gruppe.is_none_or(|b| t.bin == b))
            .map(|t| (if ueber_frequenz { t.frequenz_hz } else { t.pegel_ein_dbfs }, wert(t).max(PEGEL_BODEN)))
            .collect();
        p.sort_by(|a, b| a.0.total_cmp(&b.0));
        p.into_iter().unzip()
    };
    let thd: fn(&Ton) -> f64 = |t| t.thd_db;
    let thd_n: fn(&Ton) -> f64 = |t| t.thd_n_db;

    let mut marken = Vec::new();
    let mut leg = Vec::new();
    let mut alle = Vec::new();
    let mut zug = |x: Vec<f64>, y: Vec<f64>, farbe: &'static str, strich: Option<&'static str>, breite: f64| {
        alle.extend(y.iter().copied());
        marken.push(Marke::Linie { x, y, farbe, breite, strich, punkte: true });
    };
    let frequenz_name = |b: Option<u32>| {
        let f = h.toene.iter().find(|t| Some(t.bin) == b).map(|t| t.frequenz_hz).unwrap_or(0.0);
        hz_kurz(f)
    };
    match (gruppen.len(), reihen.len()) {
        (1, 1) => {
            let (x, y) = punkte(h, gruppen[0], thd);
            zug(x, y, BLAU, None, 2.0);
            let (x, y) = punkte(h, gruppen[0], thd_n);
            zug(x, y, ORANGE, Some(STRICH), 2.0);
            leg.push(Eintrag::linie("THD (nur Obertöne)", BLAU, None));
            leg.push(Eintrag::linie("THD+N (alles außer dem Grundton)", ORANGE, Some(STRICH)));
        }
        (1, _) => {
            for (nr, r) in reihen.iter().enumerate().take(2) {
                let (x, y) = punkte(r, gruppen[0], thd);
                zug(x, y, STIL[nr].0, STIL[nr].1, 2.0);
                let (x, y) = punkte(r, gruppen[0], thd_n);
                zug(x, y, STIL[nr].0, Some(PUNKTIERT), 1.5);
                leg.push(Eintrag::linie(namen[nr], STIL[nr].0, STIL[nr].1));
            }
            leg.push(Eintrag::hinweis("dicke Linie: THD, dünn gepunktet: THD+N"));
        }
        (_, 1) => {
            for (nr, g) in gruppen.iter().enumerate() {
                let (x, y) = punkte(h, *g, thd);
                zug(x, y, FARBEN[nr], None, 2.0);
                let (x, y) = punkte(h, *g, thd_n);
                zug(x, y, FARBEN[nr], Some(PUNKTIERT), 1.5);
                leg.push(Eintrag::linie(&frequenz_name(*g), FARBEN[nr], None));
            }
            leg.push(Eintrag::hinweis("durchgezogen: THD, gepunktet: THD+N"));
        }
        _ => {
            for (nr, g) in gruppen.iter().enumerate() {
                let (x, y) = punkte(h, *g, thd);
                zug(x, y, FARBEN[nr], None, 2.0);
                let (x, y) = punkte(reihen[1], *g, thd);
                zug(x, y, FARBEN[nr], Some(STRICH), 2.0);
                leg.push(Eintrag::linie(&frequenz_name(*g), FARBEN[nr], None));
            }
            leg.push(Eintrag::hinweis(&format!("nur THD; durchgezogen: {}, gestrichelt: {}", namen[0], namen[1])));
        }
    }
    if bins.len() > gruppen.len() && !ueber_frequenz {
        leg.push(Eintrag::hinweis(&format!("weitere {} Frequenzen nur in der Tabelle", bins.len() - gruppen.len())));
    }
    let (lo, hi) = bereich(alle.into_iter());
    let ya = Achse::linear(lo, hi, 10.0, 6, "Verhältnis zum Grundton in dB");
    let xa = if ueber_frequenz {
        let t = &h.toene[0];
        let fs = if t.bin > 0 { t.frequenz_hz * h.fenster as f64 / t.bin as f64 } else { 48_000.0 };
        Achse::frequenz(20.0, (0.5 * fs).min(20_000.0))
    } else {
        Achse::rand(pegel[0], pegel[pegel.len() - 1], 6.0, 8, "Eingangspegel in dBFS")
    };
    let was = if ueber_frequenz { "THD und THD+N über der Frequenz" } else { "THD und THD+N über dem Eingangspegel" };
    Some(Bild { titel: titel(was, namen), legende: leg, felder: vec![Feld { xa, ya, marken }] })
}

fn harmonische_bilder(namen: &[&str], reihen: &[&Harmonische], zweit: Zweit, v: Option<&Vergleich>) -> Vec<Datei> {
    let h = reihen[0];
    let mut aus = Vec::new();
    for (nr, ton) in h.toene.iter().enumerate() {
        let name = ton_name(nr, ton);
        let mut toene = vec![ton];
        let mut namen_hier = vec![namen[0]];
        if let Some(zweiter) = reihen.get(1).and_then(|r| r.toene.get(nr)) {
            toene.push(zweiter);
            namen_hier.push(namen[1]);
        }
        let (feld, mut leg) = feld_spektrum(&namen_hier, &toene, h.fenster, zweit);
        let k = v.and_then(|v| kurve(v, &format!("{name}: Obertöne B − A")));
        let nummer = format!("{:02}", nr + 1);
        match (zweit, v) {
            (Zweit::Kandidat, Some(v)) => {
                leg.push(Eintrag { name: format!("Differenz: {} − {}", v.name_b, v.name_a), farbe: VIOLETT, zeichen: Zeichen::Stiel { kopf: Kopf::Voll } });
                let unten = feld_oberton_differenz(k, ton, feld.xa.clone());
                aus.push(datei(format!("spektrum_{nummer}.svg"), Bild { titel: format!("Spektrum, {name}"), legende: leg, felder: vec![feld, unten] }));
            }
            _ => {
                let xa = feld.xa.clone();
                aus.push(datei(format!("spektrum_{nummer}.svg"), Bild { titel: format!("Spektrum, {name} · {}", namen[0]), legende: leg, felder: vec![feld] }));
                if let (Zweit::Bezug, Some(v)) = (zweit, v) {
                    aus.push(datei(
                        format!("abweichung_{nummer}.svg"),
                        Bild {
                            titel: format!("Abweichung von {}, {name}", v.name_a),
                            legende: vec![
                                Eintrag {
                                    name: format!("Differenz der Pegel: {} − {}", v.name_b, v.name_a),
                                    farbe: VIOLETT,
                                    zeichen: Zeichen::Stiel { kopf: Kopf::Voll },
                                },
                                Eintrag::hinweis("Grundton und Obertöne ab −120 dBFS"),
                            ],
                            felder: vec![feld_oberton_differenz(k, ton, xa)],
                        },
                    ));
                }
            }
        }
    }
    if let Some(bild) = bild_thd(namen, reihen) {
        aus.push(datei("thd.svg", bild));
    }
    aus
}

// ---------------------------------------------------------------------------------------------
// Kennlinie
// ---------------------------------------------------------------------------------------------

/// Modell der Kennlinie aus dem Verfahren, Abschnitt 4: Ausgangspegel für den Eingangspegel `x`.
pub(crate) fn modell(m: &Anpassung, x: f64) -> f64 {
    let s = if m.ratio > 0.0 { 1.0 / m.ratio } else { 1.0 };
    let (t, w) = (m.schwelle_db, m.knie_db.max(0.0));
    if x <= t - 0.5 * w {
        x + m.aufholung_db
    } else if x < t + 0.5 * w {
        x + (s - 1.0) * (x - t + 0.5 * w).powi(2) / (2.0 * w) + m.aufholung_db
    } else {
        t + s * (x - t) + m.aufholung_db
    }
}

fn kennlinie_achse_ein(reihen: &[&Kennlinie]) -> Achse {
    let (lo, hi) = bereich(reihen.iter().flat_map(|k| k.punkte.iter().map(|p| p.ein_dbfs)));
    Achse::rand(lo, hi, 6.0, 8, "Eingangspegel in dBFS")
}

/// `verstaerkung`: statt des Ausgangspegels die Verstärkung zeichnen.
fn feld_kennlinie(reihen: &[&Kennlinie], verstaerkung: bool, mit_modell: bool) -> Feld {
    let xa = kennlinie_achse_ein(reihen);
    let wert = |ein: f64, aus: f64| if verstaerkung { aus - ein } else { aus };
    let (lo, hi) = bereich(reihen.iter().flat_map(|k| k.punkte.iter().map(|p| wert(p.ein_dbfs, p.aus_dbfs))));
    let lo = lo.max(hi - 120.0);
    let ya = if verstaerkung {
        Achse::linear(lo.min(0.0), hi.max(0.0), 1.0, 6, "Verstärkung in dB")
    } else {
        Achse::linear(lo, hi, 6.0, 6, "Ausgangspegel in dBFS")
    };
    let mut marken = Vec::new();
    // Bezugslinie: ohne Bearbeitung
    marken.push(Marke::Linie {
        x: vec![xa.von, xa.bis],
        y: vec![wert(xa.von, xa.von), wert(xa.bis, xa.bis)],
        farbe: GRAU,
        breite: 1.0,
        strich: None,
        punkte: false,
    });
    for (nr, k) in reihen.iter().enumerate() {
        marken.push(linie(k.punkte.iter().map(|p| p.ein_dbfs).collect(), k.punkte.iter().map(|p| wert(p.ein_dbfs, p.aus_dbfs)).collect(), nr, nr == 0));
    }
    if mit_modell && let Some(m) = &reihen[0].anpassung {
        let x: Vec<f64> = (0..=240).map(|i| xa.von + (xa.bis - xa.von) * i as f64 / 240.0).collect();
        let y = x.iter().map(|x| wert(*x, modell(m, *x))).collect();
        marken.push(Marke::Linie { x, y, farbe: TINTE, breite: 1.0, strich: None, punkte: false });
    }
    Feld { xa, ya, marken }
}

fn kennlinie_legende(namen: &[&str], reihen: &[&Kennlinie], mit_modell: bool) -> Vec<Eintrag> {
    let mut leg: Vec<Eintrag> = if namen.len() == 1 { vec![Eintrag::linie("gemessen", BLAU, None)] } else { legende(namen) };
    if mit_modell && reihen[0].anpassung.is_some() {
        leg.push(Eintrag { name: "angepasstes Modell".into(), farbe: TINTE, zeichen: Zeichen::Linie { breite: 1.0, strich: None } });
    }
    leg.push(Eintrag { name: "ohne Bearbeitung".into(), farbe: GRAU, zeichen: Zeichen::Linie { breite: 1.0, strich: None } });
    leg
}

fn kennlinie_bilder(namen: &[&str], reihen: &[&Kennlinie], zweit: Zweit, v: Option<&Vergleich>) -> Vec<Datei> {
    // Das Modell nur, wenn das Ergebnis allein steht: Mit einer zweiten Kurve lägen drei Linien
    // aufeinander, und die Werte der Anpassung stehen ohnehin im Bericht.
    let mit_modell = zweit == Zweit::Keins;
    let leg = kennlinie_legende(namen, reihen, mit_modell);
    let diff = |min_spanne: f64| feld_differenz(v.and_then(|v| kurve(v, "Ausgangspegel B − A")), kennlinie_achse_ein(reihen), "Differenz in dB", min_spanne);
    let mut aus = Vec::new();
    match (zweit, v) {
        (Zweit::Kandidat, Some(v)) => {
            let mut leg2 = leg.clone();
            leg2.push(differenz_eintrag(v));
            aus.push(datei(
                "kennlinie.svg",
                Bild {
                    titel: "Kennlinie: beide Kurven und Differenz".into(),
                    legende: leg2,
                    felder: vec![feld_kennlinie(reihen, false, mit_modell), diff(0.002)],
                },
            ));
        }
        _ => aus.push(datei(
            "kennlinie.svg",
            Bild { titel: titel("Kennlinie", &namen[..1]), legende: leg.clone(), felder: vec![feld_kennlinie(reihen, false, mit_modell)] },
        )),
    }
    aus.push(datei(
        "verstaerkung.svg",
        Bild {
            titel: titel("Verstärkung über dem Eingangspegel", if zweit == Zweit::Kandidat { namen } else { &namen[..1] }),
            legende: leg,
            felder: vec![feld_kennlinie(reihen, true, mit_modell)],
        },
    ));
    if let (Zweit::Bezug, Some(v)) = (zweit, v) {
        aus.push(datei(
            "abweichung.svg",
            Bild { titel: format!("Abweichung von {}: Ausgangspegel", v.name_a), legende: vec![differenz_eintrag(v)], felder: vec![diff(0.002)] },
        ));
    }
    aus
}

// ---------------------------------------------------------------------------------------------
// Zeitverhalten
// ---------------------------------------------------------------------------------------------

/// Anteil der Änderung, an dem t63 abgelesen wird.
const ANTEIL_63: f64 = 1.0 - 1.0 / std::f64::consts::E;

fn zeit_einheit(spanne_s: f64) -> (f64, &'static str) {
    if spanne_s < 1.0 { (1000.0, "ms") } else { (1.0, "s") }
}

fn verlauf_bereich(reihen: &[&Zeitverhalten], von_s: f64, bis_s: f64) -> (f64, f64) {
    let (lo, hi) = bereich(
        reihen.iter().flat_map(|z| z.verlauf.zeit_s.iter().zip(&z.verlauf.verstaerkung_db).filter(move |(t, _)| **t >= von_s && **t <= bis_s).map(|(_, g)| *g)),
    );
    (lo.max(hi - 80.0), hi)
}

fn punkte_63(marken: &mut Vec<Marke>, z: &Zeitverhalten, nr: usize, x: impl Fn(f64) -> f64, nur: Option<usize>) {
    let mut px = Vec::new();
    let mut py = Vec::new();
    for (i, s) in z.spruenge.iter().enumerate() {
        if nur.is_some_and(|n| n != i) {
            continue;
        }
        let Some(t63) = s.t63_s else { continue };
        let g = s.g_start_db + ANTEIL_63 * (s.g_ende_db - s.g_start_db);
        px.push(x(s.zeit_s + t63));
        py.push(g);
        marken.push(Marke::Text { x: x(s.zeit_s + t63), y: g, text: format!("63 % nach {}", zeit(t63)) });
    }
    marken.push(Marke::Punkte { x: px, y: py, farbe: STIL[nr.min(1)].0, hohl: false, radius: 4.5 });
}

fn verlauf_legende(namen: &[&str]) -> Vec<Eintrag> {
    let mut leg = if namen.len() == 1 { vec![Eintrag::linie("Verstärkung", BLAU, None)] } else { legende(namen) };
    leg.push(Eintrag { name: "Pegelsprung am Eingang".into(), farbe: GRAU, zeichen: Zeichen::Linie { breite: 1.0, strich: None } });
    leg.push(Eintrag { name: "63 % der Änderung erreicht".into(), farbe: BLAU, zeichen: Zeichen::Punkt { hohl: false } });
    leg
}

fn feld_verlauf(reihen: &[&Zeitverhalten]) -> Feld {
    let ende = reihen.iter().flat_map(|z| z.verlauf.zeit_s.last().copied()).fold(0.0f64, f64::max);
    let ende = reihen.iter().flat_map(|z| z.spruenge.iter().map(|s| s.zeit_s)).fold(ende, f64::max);
    let (faktor, einheit) = zeit_einheit(ende);
    let xa = Achse::fest(0.0, if ende > 0.0 { ende * faktor } else { 1.0 }, 8, &format!("Zeit in {einheit}"));
    let (lo, hi) = verlauf_bereich(reihen, f64::NEG_INFINITY, f64::INFINITY);
    let ya = Achse::linear(lo, hi, 1.0, 6, "Verstärkung in dB");
    let mut marken = Vec::new();
    for s in &reihen[0].spruenge {
        marken.push(Marke::Senkrechte { x: s.zeit_s * faktor, farbe: GRAU });
    }
    for (nr, z) in reihen.iter().enumerate() {
        marken.push(linie(z.verlauf.zeit_s.iter().map(|t| t * faktor).collect(), z.verlauf.verstaerkung_db.clone(), nr, false));
    }
    for (nr, z) in reihen.iter().enumerate() {
        punkte_63(&mut marken, z, nr, |t| t * faktor, None);
    }
    Feld { xa, ya, marken }
}

/// Ausschnitt um einen Sprung: von kurz davor bis etwa fünfmal t63 danach, Zeit ab dem Sprung.
fn feld_sprung(reihen: &[&Zeitverhalten], nr_sprung: usize) -> Option<Feld> {
    let s0 = reihen[0].spruenge.get(nr_sprung)?;
    let t63 = reihen.iter().filter_map(|z| z.spruenge.get(nr_sprung).and_then(|s| s.t63_s)).fold(0.0f64, f64::max);
    if t63.is_nan() || t63 <= 0.0 {
        return None;
    }
    let t0 = s0.zeit_s;
    // Schrittweite des Verlaufs, damit der Ausschnitt nie leer ist
    let zeiten = &reihen[0].verlauf.zeit_s;
    let schritt = if zeiten.len() >= 2 { (zeiten[zeiten.len() - 1] - zeiten[0]) / (zeiten.len() - 1) as f64 } else { 0.0 };
    let naechster = reihen[0].spruenge.get(nr_sprung + 1).map(|s| s.zeit_s).or(zeiten.last().copied()).unwrap_or(t0 + 6.0 * t63);
    let mut weite = (6.0 * t63).max(12.0 * schritt);
    if naechster > t0 {
        weite = weite.min(naechster - t0);
    }
    let davor = 0.15 * weite;
    let (faktor, einheit) = zeit_einheit(weite);
    let xa = Achse::fest(-davor * faktor, weite * faktor, 8, &format!("Zeit nach dem Sprung in {einheit}"));
    let (lo, hi) = verlauf_bereich(reihen, t0 - davor, t0 + weite);
    let (lo, hi) = reihen.iter().filter_map(|z| z.spruenge.get(nr_sprung)).fold((lo, hi), |(lo, hi), s| (lo.min(s.g_ende_db), hi.max(s.g_ende_db)));
    let ya = Achse::linear(lo, hi, 0.5, 6, "Verstärkung in dB");
    let mut marken = vec![Marke::Senkrechte { x: 0.0, farbe: GRAU }];
    for (nr, z) in reihen.iter().enumerate() {
        if let Some(s) = z.spruenge.get(nr_sprung) {
            marken.push(Marke::Waagerechte { y: s.g_ende_db, farbe: STIL[nr.min(1)].0, strich: Some(PUNKTIERT) });
        }
    }
    for (nr, z) in reihen.iter().enumerate() {
        let (x, y): (Vec<f64>, Vec<f64>) = z
            .verlauf
            .zeit_s
            .iter()
            .zip(&z.verlauf.verstaerkung_db)
            .filter(|(t, _)| **t >= t0 - davor - 2.0 * schritt && **t <= t0 + weite + 2.0 * schritt)
            .map(|(t, g)| ((t - t0) * faktor, *g))
            .unzip();
        marken.push(linie(x, y, nr, true));
    }
    for (nr, z) in reihen.iter().enumerate() {
        punkte_63(&mut marken, z, nr, |t| (t - t0) * faktor, Some(nr_sprung));
    }
    Some(Feld { xa, ya, marken })
}

fn zeitverhalten_bilder(namen: &[&str], reihen: &[&Zeitverhalten], zweit: Zweit, v: Option<&Vergleich>) -> Vec<Datei> {
    let leg = verlauf_legende(namen);
    let oben = feld_verlauf(reihen);
    let diff = |xa: &Achse| {
        // Die Kurve steht in Sekunden, die Achse des Bilds vielleicht in Millisekunden.
        let faktor = if xa.titel.ends_with("ms") { 1000.0 } else { 1.0 };
        let k = v.and_then(|v| kurve(v, "Verstärkung B − A")).map(|k| Kurve { x: k.x.iter().map(|t| t * faktor).collect(), ..k.clone() });
        feld_differenz(k.as_ref(), xa.clone(), "Differenz in dB", 0.002)
    };
    let mut aus = Vec::new();
    match (zweit, v) {
        (Zweit::Kandidat, Some(v)) => {
            let unten = diff(&oben.xa);
            let mut leg2 = leg.clone();
            leg2.push(differenz_eintrag(v));
            aus.push(datei(
                "verlauf.svg",
                Bild { titel: "Verstärkung über der Zeit: beide Kurven und Differenz".into(), legende: leg2, felder: vec![oben, unten] },
            ));
        }
        _ => {
            let unten = diff(&oben.xa);
            aus.push(datei("verlauf.svg", Bild { titel: titel("Verstärkung über der Zeit", &namen[..1]), legende: leg.clone(), felder: vec![oben] }));
            if let (Zweit::Bezug, Some(v)) = (zweit, v) {
                aus.push(datei(
                    "abweichung.svg",
                    Bild {
                        titel: format!("Abweichung von {}: Verstärkung über der Zeit", v.name_a), legende: vec![differenz_eintrag(v)], felder: vec![unten]
                    },
                ));
            }
        }
    }
    for (nr, s) in reihen[0].spruenge.iter().enumerate() {
        if let Some(feld) = feld_sprung(reihen, nr) {
            let mut leg = leg.clone();
            leg.push(Eintrag { name: "Endwert".into(), farbe: BLAU, zeichen: Zeichen::Linie { breite: 1.0, strich: Some(PUNKTIERT) } });
            let was = sprung_name(nr, s.von_dbfs, s.nach_dbfs);
            aus.push(datei(
                format!("sprung_{:02}.svg", nr + 1),
                Bild { titel: titel(&was, if zweit == Zweit::Kandidat { namen } else { &namen[..1] }), legende: leg, felder: vec![feld] },
            ));
        }
    }
    aus
}

// ---------------------------------------------------------------------------------------------
// Einstieg
// ---------------------------------------------------------------------------------------------

/// Bilder eines Falls. Mit `bezug` (Name, Ergebnis derselben Art, Vergleich mit A = Bezug und
/// B = Ergebnis) kommt der Bezug als zweite Linie dazu und die Abweichung als eigenes Bild.
pub(crate) fn fall(name: &str, ergebnis: &Ergebnis, bezug: Option<(&str, &Ergebnis, &Vergleich)>) -> Vec<Datei> {
    let v = bezug.map(|b| b.2);
    let zweit = if bezug.is_some() { Zweit::Bezug } else { Zweit::Keins };
    let mut namen = vec![name];
    if let Some((n, _, _)) = bezug {
        namen.push(n);
    }
    match (ergebnis, bezug.map(|b| b.1)) {
        (Ergebnis::Frequenzgang(f), b) => {
            let mut reihen = vec![f];
            if let Some(Ergebnis::Frequenzgang(g)) = b {
                reihen.push(g);
            }
            let mut aus = frequenzgang_fall(&namen[..reihen.len()], &reihen);
            if let (2, Some(v)) = (reihen.len(), v) {
                aus.push(frequenzgang_abweichung(&reihen, v));
            }
            aus
        }
        (Ergebnis::Harmonische(h), b) => {
            let mut reihen = vec![h];
            if let Some(Ergebnis::Harmonische(g)) = b {
                reihen.push(g);
            }
            harmonische_bilder(&namen[..reihen.len()], &reihen, zweit, v)
        }
        (Ergebnis::Kennlinie(k), b) => {
            let mut reihen = vec![k];
            if let Some(Ergebnis::Kennlinie(g)) = b {
                reihen.push(g);
            }
            kennlinie_bilder(&namen[..reihen.len()], &reihen, zweit, v)
        }
        (Ergebnis::Zeitverhalten(z), b) => {
            let mut reihen = vec![z];
            if let Some(Ergebnis::Zeitverhalten(g)) = b {
                reihen.push(g);
            }
            zeitverhalten_bilder(&namen[..reihen.len()], &reihen, zweit, v)
        }
        (e, b) => {
            let Some(t) = e.tafel() else { return Vec::new() };
            match b.filter(|b| b.art() == e.art()).and_then(|b| b.tafel()) {
                Some(tb) => tafel_bilder(&namen, &[&t, &tb], v),
                None => tafel_bilder(&namen[..1], &[&t], None),
            }
        }
    }
}

/// Bilder einer Tafel. Eine Reihe: jede Kurve des Bilds in eigener Farbe. Zwei Reihen (Bezug
/// oder Vergleich): je Kurve des Bilds ein eigenes Bild mit beiden Reihen und, wenn es den
/// Vergleich gibt, der Differenz darunter.
fn tafel_bilder(namen: &[&str], reihen: &[&crate::ergebnis::Tafel], v: Option<&Vergleich>) -> Vec<Datei> {
    let mut aus = Vec::new();
    let achsen = |kurven: &[&Kurve], x_log: bool| -> (Achse, Achse) {
        let (xlo, xhi) = bereich(kurven.iter().flat_map(|k| k.x.iter().copied()).filter(|x| !x_log || *x > 0.0));
        let x_einheit = kurven.first().map(|k| k.x_einheit.as_str()).unwrap_or("");
        let y_einheit = kurven.first().map(|k| k.y_einheit.as_str()).unwrap_or("");
        let xa = if x_log { Achse::frequenz(xlo.max(1.0), xhi.max(xlo.max(1.0) * 2.0)) } else { Achse::fest(xlo, if xhi > xlo { xhi } else { xlo + 1.0 }, 8, &achsen_titel(x_einheit)) };
        let (lo, hi) = bereich(kurven.iter().flat_map(|k| k.x.iter().zip(&k.y).filter(|(x, _)| xa.enthaelt(**x)).map(|(_, y)| *y)));
        // tiefe Böden abschneiden, sonst drückt „digital null“ die Kurve an den Rand
        let schnitt = (hi - 140.0).min(-140.0f64.max(lo));
        let ya = Achse::linear(lo.max(schnitt.min(hi - 1.0)), hi, 1.0, 6, &achsen_titel(y_einheit));
        (xa, ya)
    };
    let marke = |k: &Kurve, farbe: &'static str, strich: Option<&'static str>, stiele: bool| -> Marke {
        if stiele {
            Marke::Stiele { x: k.x.clone(), y: k.y.clone(), farbe, breite: 2.0, versatz: 0.0, kopf: Kopf::Voll, basis: None }
        } else {
            Marke::Linie { x: k.x.clone(), y: k.y.clone(), farbe, breite: 2.0, strich, punkte: k.x.len() <= 40 }
        }
    };
    for bild in &reihen[0].bilder {
        if reihen.len() == 1 {
            let kurven: Vec<&Kurve> = bild.kurven.iter().collect();
            let (xa, ya) = achsen(&kurven, bild.x_log);
            let marken = kurven.iter().enumerate().map(|(i, k)| marke(k, FARBEN[i % FARBEN.len()], None, bild.stiele)).collect();
            let legende = if kurven.len() > 1 { kurven.iter().enumerate().map(|(i, k)| Eintrag::linie(&k.name, FARBEN[i % FARBEN.len()], None)).collect() } else { Vec::new() };
            aus.push(datei(format!("{}.svg", bild.datei), Bild { titel: titel(&bild.titel, namen), legende, felder: vec![Feld { xa, ya, marken }] }));
            continue;
        }
        let Some(bild_b) = reihen[1].bilder.iter().find(|b| b.datei == bild.datei) else { continue };
        for (nr, ka) in bild.kurven.iter().enumerate() {
            let Some(kb) = bild_b.kurven.iter().find(|k| k.name == ka.name) else { continue };
            let (xa, ya) = achsen(&[ka, kb], bild.x_log);
            let oben = Feld { xa: xa.clone(), ya, marken: vec![marke(ka, STIL[0].0, STIL[0].1, bild.stiele), marke(kb, STIL[1].0, STIL[1].1, bild.stiele)] };
            let mut felder = vec![oben];
            let mut legende = legende(namen);
            if let Some(v) = v {
                let d = kurve(v, &super::vergleich::tafel_kurve_name(&bild.datei, &ka.name));
                felder.push(feld_differenz(d, xa, &format!("Differenz in {}", ka.y_einheit), 0.01));
                legende.push(differenz_eintrag(v));
            }
            let name = if bild.kurven.len() > 1 { format!("{}_{:02}.svg", bild.datei, nr + 1) } else { format!("{}.svg", bild.datei) };
            let was = if bild.kurven.len() > 1 { format!("{} ({})", bild.titel, ka.name) } else { bild.titel.clone() };
            aus.push(datei(name, Bild { titel: was, legende, felder }));
        }
    }
    aus
}

fn achsen_titel(einheit: &str) -> String {
    match einheit {
        "s" => "Zeit in s".into(),
        "ms" => "Zeit in ms".into(),
        "Hz" => "Frequenz in Hz".into(),
        "dB" => "Pegel in dB".into(),
        "dBc" => "Pegel in dBc (bezogen auf den Ton)".into(),
        "dBFS" => "Pegel in dBFS".into(),
        "dBTP" => "True Peak in dBTP".into(),
        "LUFS" => "Lautheit in LUFS".into(),
        andere => andere.into(),
    }
}

/// Bilder eines Vergleichs: A und B übereinander, darunter die Differenz B − A.
pub(crate) fn vergleich(a: &Ergebnis, b: &Ergebnis, v: &Vergleich) -> Vec<Datei> {
    let namen = [v.name_a.as_str(), v.name_b.as_str()];
    match (a, b) {
        (Ergebnis::Frequenzgang(a), Ergebnis::Frequenzgang(b)) => frequenzgang_vergleich(&namen, &[a, b], v),
        (Ergebnis::Harmonische(a), Ergebnis::Harmonische(b)) => harmonische_bilder(&namen, &[a, b], Zweit::Kandidat, Some(v)),
        (Ergebnis::Kennlinie(a), Ergebnis::Kennlinie(b)) => kennlinie_bilder(&namen, &[a, b], Zweit::Kandidat, Some(v)),
        (Ergebnis::Zeitverhalten(a), Ergebnis::Zeitverhalten(b)) => zeitverhalten_bilder(&namen, &[a, b], Zweit::Kandidat, Some(v)),
        (a, b) if a.art() == b.art() => match (a.tafel(), b.tafel()) {
            (Some(ta), Some(tb)) => tafel_bilder(&namen, &[&ta, &tb], Some(v)),
            _ => Vec::new(),
        },
        _ => Vec::new(),
    }
}

/// Namen für die beiden Seiten eines Vergleichs; gleiche Namen bekommen einen Zusatz.
pub(crate) fn seiten_namen(name_a: &str, fall_a: &str, name_b: &str, fall_b: &str) -> (String, String) {
    if name_a != name_b {
        (name_a.into(), name_b.into())
    } else if fall_a != fall_b {
        (format!("{name_a} [{fall_a}]"), format!("{name_b} [{fall_b}]"))
    } else {
        (format!("{name_a} (A)"), format!("{name_b} (B)"))
    }
}

/// Kurzer Satz zu einer Zahl von Samples, für Bildunterschriften und Tabellen.
pub(crate) fn samples(n: f64) -> String {
    format!("{} Samples", dez(n, 0))
}
