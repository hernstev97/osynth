//! Profile der Hüllstufe je Stil an die Messungen des Vorbilds ausgleichen (Paket L, OSY-60).
//!
//! Rechnet für jeden Fall aus `ausgleich.txt` (`tools/messplatz/l_limiter_ziele.py`) die
//! Anforderung so, wie der Limiter sie bildet (Spitzendetektor der Hauptstufe, gehalten über den
//! Lookahead-Regler), lässt die **echte** Hüllstufe darüber laufen und vergleicht ihren Stand an
//! den Punkten der Datei mit dem Vorbild. Eine koordinatenweise Suche stellt die Zahlen der
//! Folger so, dass die Abweichung klein wird.
//!
//! ```text
//! cargo run --release -p osynth-geraete --example limiter_ausgleich -- \
//!     docs/messungen/messplatz/l-limiter/referenz/ausgleich.txt target/messplatz/l-limiter/referenz transparent
//! ```
//! Schalter: `--pruefen` (nur die Abweichung des Profils aus `stil.rs`), `--laeufe=N`, `--hoch`
//! (auch die Exponenten), `--mehr` (ungenutzte Folger anbieten), `--mittelt=0|1`,
//! `--zweipolig=abc` (je Folger 0 oder 1), `--attack-aus=ms`, `--halten-min=ms`, `--saat=N`,
//! `--ohne=fall,fall` (Fälle weglassen), `--gewicht=fall:zahl,…`.
//!
//! Die Stimuli (`stimulus.wav`) liegen nur lokal, nach einer Messreihe mit Rohdaten. Für den
//! eigenen Limiter erzeugt `tools/messplatz/l_limiter_alles.sh` dieselben Dateien.
use osynth_geraete::bausteine::huellkurve::{GleitMaximum, db};
use osynth_geraete::limiter::huellstufe::{FOLGER, Folger, HuellProfil, Huellstufe};
use osynth_geraete::limiter::nachbetonung::{self, Nachbetonung};
use osynth_geraete::limiter::spitzen::{Hauptspitze, VERZUG_HAUPT};
use osynth_geraete::limiter::stil::StilProfil;
use osynth_modell::LimiterStil;
use std::path::{Path, PathBuf};

const FS: f64 = 48_000.0;

struct Punkt {
    /// Schritt, an dem der Stand der Hüllstufe für diesen Punkt gilt
    schritt: usize,
    soll: f64,
    ms_nach: f64,
    ueber: f64,
    nach: bool,
}

struct Fall {
    name: String,
    attack: f64,
    release: f64,
    lookahead: f64,
    /// Anforderung in dB je Schritt, ungehalten
    u: Vec<f32>,
    /// gehalten über den Lookahead-Regler (je nach `halten_min_ms` neu)
    v: Vec<f32>,
    /// nächster Schritt mit Anforderung > 0 (zum Überspringen stiller Strecken)
    naechster: Vec<u32>,
    punkte: Vec<Punkt>,
    gewicht: f64,
}

fn wav_lesen(pfad: &Path) -> Result<Vec<f32>, String> {
    let b = std::fs::read(pfad).map_err(|e| format!("{}: {e}", pfad.display()))?;
    let finden = |marke: &[u8]| b.windows(4).position(|w| w == marke).ok_or_else(|| format!("{}: kein Abschnitt {}", pfad.display(), String::from_utf8_lossy(marke)));
    let fmt = finden(b"fmt ")?;
    let kanaele = u16::from_le_bytes([b[fmt + 10], b[fmt + 11]]) as usize;
    let daten = finden(b"data")?;
    let n = (u32::from_le_bytes([b[daten + 4], b[daten + 5], b[daten + 6], b[daten + 7]]) as usize).min(b.len() - daten - 8);
    Ok(b[daten + 8..daten + 8 + n].chunks_exact(4 * kanaele).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
}

fn stimulus(wurzel: &Path, ordner: &str) -> Result<Vec<f32>, String> {
    let o = wurzel.join(ordner);
    let mut unter: Vec<PathBuf> = std::fs::read_dir(&o).map_err(|e| format!("{}: {e}", o.display()))?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_dir()).collect();
    unter.sort();
    wav_lesen(&unter.first().ok_or_else(|| format!("{}: kein Kandidat", o.display()))?.join("stimulus.wav"))
}

fn eigen(stil: &str) -> Option<LimiterStil> {
    Some(match stil {
        "transparent" => LimiterStil::Transparent,
        "punchy" => LimiterStil::Wuchtig,
        "dynamic" => LimiterStil::Druckvoll,
        "allround" => LimiterStil::Ausgewogen,
        "aggressive" => LimiterStil::Laut,
        "modern" => LimiterStil::Klar,
        "bus" => LimiterStil::Gruppe,
        "safe" => LimiterStil::Sanft,
        _ => return None,
    })
}

fn faelle_lesen(datei: &Path, wurzel: &Path, stil: &str) -> Result<Vec<Fall>, String> {
    let text = std::fs::read_to_string(datei).map_err(|e| format!("{}: {e}", datei.display()))?;
    let mut aus: Vec<Fall> = Vec::new();
    let mut dabei = false;
    for zeile in text.lines() {
        let t: Vec<&str> = zeile.split_whitespace().collect();
        match t.first() {
            Some(&"F") => {
                dabei = t[1] == stil;
                if !dabei {
                    continue;
                }
                let zahl = |i: usize| t[i].parse::<f64>().map_err(|_| format!("Zahl erwartet: {zeile}"));
                let verstaerkung = 10f64.powf(zahl(7)? / 20.0);
                let x = stimulus(wurzel, t[6])?;
                // Anforderung wie im Limiter: Spitze des Stücks ab dem Sample, das VERZUG zurückliegt
                let mut spitze = Hauptspitze::neu();
                let u: Vec<f32> = x
                    .iter()
                    .chain(std::iter::repeat_n(&0.0f32, VERZUG_HAUPT))
                    .map(|s| {
                        let p = spitze.schritt(*s as f64 * verstaerkung);
                        if p > 1.0 { db(p) as f32 } else { 0.0 }
                    })
                    .collect();
                aus.push(Fall { name: t[2].to_string(), attack: zahl(3)?, release: zahl(4)?, lookahead: zahl(5)?, u, v: Vec::new(), naechster: Vec::new(), punkte: Vec::new(), gewicht: 1.0 });
            }
            Some(&"P") if dabei => {
                let zahl = |i: usize| t[i].parse::<f64>().map_err(|_| format!("Zahl erwartet: {zeile}"));
                let f = aus.last_mut().ok_or("Punkt ohne Fall")?;
                let schritt = zahl(2)? as usize + VERZUG_HAUPT;
                if schritt < f.u.len() {
                    f.punkte.push(Punkt { schritt, soll: zahl(3)?, ms_nach: zahl(4)?, ueber: zahl(5)?, nach: t[1] == "N" });
                }
            }
            _ => {}
        }
    }
    for f in aus.iter_mut() {
        f.punkte.sort_by_key(|p| p.schritt);
    }
    Ok(aus)
}

/// Anforderung über den Lookahead-Regler halten (wie `huell_halten` im Limiter).
fn halten(f: &mut Fall, halten_min_ms: f64) {
    let fenster = ((f.lookahead.max(halten_min_ms) * 0.001 * FS).round() as usize).min((5.0 * 0.001 * FS).ceil() as usize) + 1;
    let mut g = GleitMaximum::neu(fenster);
    g.fenster(fenster);
    f.v = f.u.iter().map(|u| g.schritt(*u as f64) as f32).collect();
    let n = f.v.len();
    f.naechster = vec![n as u32; n + 1];
    for i in (0..n).rev() {
        f.naechster[i] = if f.v[i] > 0.0 { i as u32 } else { f.naechster[i + 1] };
    }
}

/// Quadratischer Fehler und Zahl der gültigen Punkte eines Falls.
fn fall_fehler(p: &StilProfil, f: &Fall, drucken: bool) -> (f64, usize) {
    let mut h = Huellstufe::neu();
    h.einstellen(&p.huell, f.attack, f.release, FS);
    let k_nach = nachbetonung::staerke(p.nachbetonung, f.attack);
    let mut nb = Nachbetonung::neu(FS);
    nb.einstellen(k_nach);
    // nach so vielen Schritten ohne Anforderung ist auch die Nachbetonung vorbei
    let nb_ruhe = ((nachbetonung::HALTEN_S + nachbetonung::RAMPE_S) * FS) as usize + 2;
    let la_trans = p.lookahead_ms(f.lookahead);
    let frei_ab = la_trans + p.trans_halten_ms + if la_trans < 1.0 { 1.0 } else { 2.0 };
    let (mut summe, mut anzahl) = (0.0f64, 0usize);
    let mut i = 0usize;
    let mut ruhe = usize::MAX / 2;
    let n = f.v.len();
    let mut punkt = f.punkte.iter().peekable();
    let werten = |pt: &Punkt, ist: f64, summe: &mut f64, anzahl: &mut usize| {
        if pt.nach && pt.ms_nach < frei_ab {
            return;
        }
        // Mehr als die Anforderung nimmt das Modell nie; eine Anhebung kennt nur die Nachbetonung
        let soll = pt.soll.min(pt.ueber + 0.1).max(if k_nach > 0.0 { -20.0 } else { 0.0 });
        let d = ist - soll;
        *summe += d * d;
        *anzahl += 1;
        if drucken {
            println!("      {} {:8.1} ms: Vorbild {:6.2}, Modell {:6.2}", if pt.nach { "nach" } else { "tief" }, pt.ms_nach, pt.soll, ist);
        }
    };
    while i < n {
        if punkt.peek().is_none() {
            // hinter dem letzten Punkt braucht es nichts mehr
            break;
        }
        if f.v[i] <= 0.0 && h.wert(0) == 0.0 && ruhe > nb_ruhe {
            // still: bis zur nächsten Anforderung springen; Punkte dazwischen stehen bei 0
            let ziel = f.naechster[i] as usize;
            while let Some(pt) = punkt.peek() {
                if pt.schritt >= ziel {
                    break;
                }
                werten(pt, 0.0, &mut summe, &mut anzahl);
                punkt.next();
            }
            if ziel >= n {
                break;
            }
            i = ziel;
        }
        let v = f.v[i] as f64;
        let s = h.schritt(0, v);
        let b = if k_nach > 0.0 { nb.schritt(0, v - s) } else { 0.0 };
        ruhe = if v > 0.0 { 0 } else { ruhe.saturating_add(1) };
        while let Some(pt) = punkt.peek() {
            if pt.schritt > i {
                break;
            }
            werten(pt, s - b, &mut summe, &mut anzahl);
            punkt.next();
        }
        i += 1;
    }
    (summe, anzahl)
}

/// Abweichung über alle Fälle: jeder Fall zählt gleich (sein mittlerer quadratischer Fehler).
fn fehler(p: &StilProfil, faelle: &[Fall]) -> f64 {
    let (mut summe, mut gewicht) = (0.0, 0.0);
    for f in faelle {
        let (s, n) = fall_fehler(p, f, false);
        if n > 0 {
            summe += f.gewicht * s / n as f64;
            gewicht += f.gewicht;
        }
    }
    (summe / gewicht.max(1e-9)).sqrt()
}

// --- Profil ↔ Vektor -------------------------------------------------------------------------------
#[derive(Clone, Copy, PartialEq)]
enum Ort {
    Folger(usize, usize),
    Mangel,
    MangelMs,
}

fn feld(f: &mut Folger, idx: usize) -> &mut f64 {
    match idx {
        0 => &mut f.anteil,
        1..=3 => &mut f.an[idx - 1],
        4..=6 => &mut f.ab[idx - 4],
        7..=9 => &mut f.halt[idx - 7],
        _ => &mut f.halt_lade_ms,
    }
}

fn logit(q: f64) -> f64 {
    let q = q.clamp(1e-4, 1.0 - 1e-4);
    (q / (1.0 - q)).ln()
}

fn sigma(w: f64) -> f64 {
    1.0 / (1.0 + (-w).exp())
}

fn in_vektor(p: &HuellProfil, frei: &[Ort]) -> Vec<f64> {
    let mut p = *p;
    frei.iter()
        .map(|o| match *o {
            Ort::Mangel => logit(p.mangel / 0.6),
            Ort::MangelMs => p.mangel_ms.max(1e-3).ln(),
            Ort::Folger(i, 0) => logit(p.folger[i].anteil),
            Ort::Folger(i, idx @ (3 | 6 | 9)) => logit((*feld(&mut p.folger[i], idx) - 0.3) / 1.2),
            Ort::Folger(i, idx) => (feld(&mut p.folger[i], idx).max(0.0) + 1e-3).ln(),
        })
        .collect()
}

fn aus_vektor(x: &[f64], frei: &[Ort], basis: &HuellProfil) -> HuellProfil {
    let mut p = *basis;
    for (w, o) in x.iter().zip(frei) {
        match *o {
            Ort::Mangel => p.mangel = sigma(*w) * 0.6,
            Ort::MangelMs => p.mangel_ms = w.exp(),
            Ort::Folger(i, 0) => p.folger[i].anteil = sigma(*w),
            Ort::Folger(i, idx @ (3 | 6 | 9)) => *feld(&mut p.folger[i], idx) = 0.3 + 1.2 * sigma(*w),
            Ort::Folger(i, idx) => *feld(&mut p.folger[i], idx) = (w.exp() - 1e-3).max(0.0),
        }
    }
    p
}

/// Zufallszahl −1 … 1 (kleiner Generator, damit die Läufe wiederholbar sind)
fn zufall(zustand: &mut u64) -> f64 {
    *zustand = zustand.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*zustand >> 11) as f64 / (1u64 << 52) as f64 - 1.0
}

fn suchen(start: &StilProfil, frei: &[Ort], faelle: &[Fall], streuung: f64, saat: &mut u64) -> (StilProfil, f64) {
    let mut x = in_vektor(&start.huell, frei);
    if streuung > 0.0 {
        for w in x.iter_mut() {
            *w += streuung * (zufall(saat) + zufall(saat) + zufall(saat)) * 0.6;
        }
    }
    let profil = |x: &[f64]| StilProfil { huell: aus_vektor(x, frei, &start.huell), ..*start };
    let mut best = fehler(&profil(&x), faelle);
    let mut schritt = vec![0.8f64; x.len()];
    for _ in 0..40 {
        let mut besser = false;
        for i in 0..x.len() {
            let mut gefunden = false;
            for richtung in [1.0, -1.0] {
                let mut y = x.clone();
                y[i] += richtung * schritt[i];
                let f = fehler(&profil(&y), faelle);
                if f < best - 1e-6 {
                    x = y;
                    best = f;
                    besser = true;
                    gefunden = true;
                    schritt[i] *= 1.4;
                    break;
                }
            }
            if !gefunden {
                schritt[i] *= 0.5;
            }
        }
        if !besser && schritt.iter().cloned().fold(0.0, f64::max) < 1e-3 {
            break;
        }
    }
    (profil(&x), best)
}

fn z(v: f64) -> String {
    if v.abs() < 1e-4 {
        return "0.0".into();
    }
    let ziffern = (3 - v.abs().log10().floor() as i32).clamp(0, 6) as usize;
    let s = format!("{v:.ziffern$}");
    let s = if s.contains('.') { s.trim_end_matches('0').to_string() } else { s };
    if s.ends_with('.') { s + "0" } else if s.contains('.') { s } else { s + ".0" }
}

fn drucken(p: &HuellProfil) -> String {
    let teile: Vec<String> = p
        .folger
        .iter()
        .map(|f| {
            if f.anteil <= 1e-3 {
                "Folger::AUS".to_string()
            } else {
                format!(
                    "f({}, [{}, {}, {}], [{}, {}, {}], [{}, {}, {}], {}){}",
                    z(f.anteil), z(f.an[0]), z(f.an[1]), z(f.an[2]), z(f.ab[0]), z(f.ab[1]), z(f.ab[2]), z(f.halt[0]), z(f.halt[1]), z(f.halt[2]), z(f.halt_lade_ms),
                    if f.zweipolig { ".zweipolig()" } else { "" }
                )
            }
        })
        .collect();
    format!("huell: HuellProfil {{ folger: [{}], mangel: {}, mangel_ms: {}, mittelt: {}, attack_aus_ms: {} }},", teile.join(", "), z(p.mangel), z(p.mangel_ms), p.mittelt, z(p.attack_aus_ms))
}

fn bericht(p: &StilProfil, faelle: &[Fall]) -> String {
    faelle
        .iter()
        .map(|f| {
            let (s, n) = fall_fehler(p, f, false);
            format!("{} {:.2}", f.name, (s / n.max(1) as f64).sqrt())
        })
        .collect::<Vec<_>>()
        .join("  ")
}

fn main() -> Result<(), String> {
    let alle: Vec<String> = std::env::args().skip(1).collect();
    let orte: Vec<&String> = alle.iter().filter(|a| !a.starts_with("--")).collect();
    let schalter = |name: &str| alle.iter().any(|a| a == name);
    let wert = |name: &str| alle.iter().find_map(|a| a.strip_prefix(name).and_then(|r| r.strip_prefix('=')).map(str::to_string));
    if orte.len() < 3 {
        return Err("Aufruf: limiter_ausgleich <ausgleich.txt> <Ordner der Messreihe> <stil> [Schalter]".into());
    }
    let stil_name = orte[2].as_str();
    let stil = eigen(stil_name).ok_or_else(|| format!("Stil „{stil_name}“ gibt es nicht"))?;
    let mut start = StilProfil::von(stil);
    if let Some(v) = wert("--mittelt") {
        start.huell.mittelt = v == "1";
    }
    if let Some(v) = wert("--zweipolig") {
        for (f, c) in start.huell.folger.iter_mut().zip(v.chars()) {
            f.zweipolig = c == '1';
        }
    }
    if let Some(v) = wert("--attack-aus") {
        start.huell.attack_aus_ms = v.parse().map_err(|_| "--attack-aus: Zahl erwartet")?;
    }
    if let Some(v) = wert("--halten-min") {
        start.halten_min_ms = v.parse().map_err(|_| "--halten-min: Zahl erwartet")?;
    }
    let mut faelle = faelle_lesen(Path::new(orte[0]), Path::new(orte[1]), stil_name)?;
    if let Some(v) = wert("--ohne") {
        let weg: Vec<&str> = v.split(',').collect();
        faelle.retain(|f| !weg.contains(&f.name.as_str()));
    }
    if let Some(v) = wert("--gewicht") {
        for teil in v.split(',') {
            let (name, g) = teil.split_once(':').ok_or("--gewicht: fall:zahl erwartet")?;
            let g: f64 = g.parse().map_err(|_| "--gewicht: Zahl erwartet")?;
            for f in faelle.iter_mut().filter(|f| f.name == name || (name == "tief" && f.punkte.first().is_some_and(|p| !p.nach))) {
                f.gewicht = g;
            }
        }
    }
    for f in faelle.iter_mut() {
        halten(f, start.halten_min_ms);
    }
    let rms0 = fehler(&start, &faelle);
    println!("== {stil_name} → {stil:?}: {} Fälle, Abweichung des Startprofils {rms0:.3} dB", faelle.len());
    println!("   {}", bericht(&start, &faelle));
    if let Some(name) = wert("--zeigen") {
        for f in faelle.iter().filter(|f| f.name == name) {
            println!("   {}:", f.name);
            fall_fehler(&start, f, true);
        }
    }
    if schalter("--pruefen") {
        return Ok(());
    }
    if schalter("--mehr") {
        // ungenutzte Plätze als Angebot: ein schneller und ein träger Folger
        let mut angebot = vec![
            Folger { anteil: 0.5, an: [150.0, 0.05, 1.0], ab: [50.0, 0.8, 1.0], halt: [0.0, 0.0, 1.0], halt_lade_ms: 0.0, zweipolig: false },
            Folger { anteil: 0.2, an: [2.0, 0.0, 1.0], ab: [8.0, 0.01, 1.0], halt: [0.0, 0.0, 1.0], halt_lade_ms: 0.0, zweipolig: false },
        ];
        for f in start.huell.folger.iter_mut() {
            if f.anteil <= 1e-3 {
                if let Some(a) = angebot.pop() {
                    let zweipolig = f.zweipolig;
                    *f = a;
                    f.zweipolig = zweipolig;
                }
            }
        }
    }
    let mut frei: Vec<Ort> = Vec::new();
    for i in 0..FOLGER {
        if start.huell.folger[i].anteil > 1e-3 {
            frei.extend([0, 1, 2, 4, 5, 7, 8, 10].map(|k| Ort::Folger(i, k)));
            if schalter("--hoch") {
                frei.extend([3, 6].map(|k| Ort::Folger(i, k)));
            }
        }
    }
    frei.extend([Ort::Mangel, Ort::MangelMs]);
    let laeufe: usize = wert("--laeufe").and_then(|v| v.parse().ok()).unwrap_or(6);
    let mut saat: u64 = wert("--saat").and_then(|v| v.parse().ok()).unwrap_or(1);
    let (mut bestes, mut bester) = (start, rms0);
    for lauf in 0..laeufe {
        let von = if lauf % 2 == 0 { bestes } else { start };
        let (p, f) = suchen(&von, &frei, &faelle, if lauf == 0 { 0.0 } else { 1.0 }, &mut saat);
        if f < bester {
            bestes = p;
            bester = f;
        }
        eprintln!("   Lauf {lauf}: {f:.3} dB (bestes {bester:.3})");
    }
    println!("   ausgeglichen: {bester:.3} dB");
    println!("   {}", bericht(&bestes, &faelle));
    println!("   {}", drucken(&bestes.huell));
    println!("   halten_min_ms: {}", z(bestes.halten_min_ms));
    Ok(())
}
