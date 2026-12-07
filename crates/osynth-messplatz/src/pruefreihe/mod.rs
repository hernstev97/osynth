//! Die Prüfreihe: Der Messplatz misst Geräte, deren Antwort man ausrechnen kann, und muss die
//! Grenzen aus `docs/messplatz-toleranzen.md` einhalten. Was er hier nicht besteht, wird nicht
//! benutzt.
//!
//! Ablauf eines Laufs ([`laufen`]): alle Fälle aus [`faelle::alle`] aufnehmen, auswerten, gegen
//! die Sollwerte prüfen und in `<aus>/<gruppe>/<fall>/` ablegen; dann die zweite Rechnung in
//! Python über denselben Ordner laufen lassen und ihre Ergebnisse vergleichen; zuletzt CPU-Messung
//! und Vergleichsfunktion prüfen. [`zweimal`] macht zwei Läufe und vergleicht sie Byte für Byte.
pub mod faelle;
pub mod pruefen;

use crate::aufnahme::{Aufnahme, Plan};
use crate::ergebnis::{Ergebnis, Messdatei};
use crate::kandidat::{Kandidat, oeffnen};
use crate::referenz::Referenz;
use crate::{analyse, ausgabe, messung};
use faelle::{Pruefall, Weg};
use pruefen::{Liste, Pruefung};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub struct Optionen {
    /// Zielordner eines Laufs
    pub aus: PathBuf,
    /// Bundle des Prüf-Plugins (`libosynth_messplatz_pruefplugin.so`)
    pub pruefplugin: PathBuf,
    /// kleine Auswahl an Fällen
    pub schnell: bool,
    /// Python der venv und das Skript der Gegenprobe; `None` = ohne zweite Rechnung
    pub python: Option<(PathBuf, PathBuf)>,
    pub jobs: usize,
}

/// Boden der Auswertung bei einem Pegel (aus den Durchleitungs-Tönen).
#[derive(Clone, Debug, serde::Serialize)]
pub struct Boden {
    pub abtastrate: u32,
    pub pegel_dbfs: f64,
    pub thd_n_db: f64,
    pub staerkster_anteil_dbfs: f64,
}

#[derive(Default, serde::Serialize)]
pub struct Lauf {
    pub faelle: usize,
    pub faelle_je_gruppe: BTreeMap<u8, usize>,
    pub pruefungen: Vec<Pruefung>,
    pub boden: Vec<Boden>,
    /// Zeilen zur CPU-Prüfung (schwanken von Lauf zu Lauf)
    pub cpu: Vec<String>,
    /// Fälle, die gar nicht liefen (Fehlertext)
    pub fehler: Vec<String>,
}

impl Lauf {
    pub fn bestanden(&self) -> bool {
        self.fehler.is_empty() && self.pruefungen.iter().all(|p| p.bestanden)
    }
}

pub const GRUPPEN: [(u8, &str); 16] = [
    (1, "Durchleitung"),
    (2, "Reine Verzögerung"),
    (3, "Filter mit geschlossener Formel"),
    (4, "Statische Verzerrer"),
    (5, "Kompressor"),
    (6, "Zweite Rechnung in Python"),
    (7, "Wiederholbarkeit"),
    (8, "CPU-Last und Vergleich"),
    (9, "Gegenkontrolle: verstimmte Geräte fallen durch"),
    (10, "Zeitverhalten dynamischer Bänder (Auslöser im Hauptsignal und an der Sidechain)"),
    (11, "Kanäle (links, rechts, Mitte, Seite)"),
    (12, "True Peak"),
    (13, "Lautheit (EBU Tech 3341 und 3342)"),
    (14, "Vor- und Nachschwingen"),
    (15, "Summe der Frequenzweichen"),
    (16, "Aliasing-Profil und Zweiton"),
];

fn gruppen_ordner(g: u8) -> &'static str {
    match g {
        1 => "1-durchleitung",
        2 => "2-verzoegerung",
        3 => "3-filter",
        4 => "4-verzerrer",
        5 => "5-kompressor",
        10 => "10-band",
        11 => "11-kanaele",
        12 => "12-true-peak",
        13 => "13-lautheit",
        14 => "14-vorecho",
        15 => "15-weichen",
        16 => "16-aliasing",
        _ => "8-sonstiges",
    }
}

/// Blockgröße je Fall: wechselt, damit Blockgrenzen an verschiedenen Stellen liegen.
fn blockgroesse(index: usize) -> usize {
    [512, 64, 4096, 333][index % 4]
}

/// Kandidat für einen Fall öffnen.
pub fn kandidat(fall: &Pruefall, block: usize, pruefplugin: &Path) -> Result<Box<dyn Kandidat>, String> {
    kandidat_fuer(&fall.referenz, fall.weg, fall.abtastrate, block, pruefplugin)
}

/// Kandidat für ein Prüfgerät auf dem verlangten Weg.
pub fn kandidat_fuer(referenz: &Referenz, weg: Weg, abtastrate: u32, block: usize, pruefplugin: &Path) -> Result<Box<dyn Kandidat>, String> {
    struct F<'a> {
        referenz: &'a Referenz,
        weg: Weg,
        abtastrate: u32,
    }
    let fall = F { referenz, weg, abtastrate };
    let json = serde_json::to_string(fall.referenz).map_err(|e| e.to_string())?;
    match fall.weg {
        Weg::Echo => oeffnen("echo", fall.abtastrate, block),
        Weg::Programm => oeffnen(&format!("referenz:{json}"), fall.abtastrate, block),
        Weg::Plugin => match *fall.referenz {
            // Verzögerungen sind feste Plugins: der Plugin-Prozess liest die Latenz nur beim Laden
            Referenz::Verzoegerung { samples } => oeffnen(&format!("clap:{}#osynth.messplatz.verzoegerung-{samples}", pruefplugin.display()), fall.abtastrate, block),
            _ => {
                let mut k = oeffnen(&format!("clap:{}#{}", pruefplugin.display(), PRUEFPLUGIN_ID), fall.abtastrate, block)?;
                k.zustand_setzen(json.as_bytes())?;
                Ok(k)
            }
        },
    }
}

/// Dateien, die von Lauf zu Lauf schwanken dürfen (CPU-Messung).
pub const AUSNAHMEN: &[&str] = &["leistung.json", "leistung.md"];

/// Markierungsdatei im Zielordner eines Laufs.
pub const MARKE: &str = ".messplatz-pruefreihe";

/// CLAP-ID des Prüf-Plugins.
pub const PRUEFPLUGIN_ID: &str = "osynth.messplatz.pruefgeraet";

/// Sollwert als zweites Ergebnis für die Bilder (wo es einen gibt).
fn bezug(fall: &Pruefall, e: &Ergebnis) -> Option<Ergebnis> {
    match e {
        Ergebnis::Frequenzgang(fg) => pruefen::soll_frequenzgang(&fall.referenz, fall.abtastrate, fg).map(Ergebnis::Frequenzgang),
        Ergebnis::Kennlinie(k) => {
            let mut s = k.clone();
            for p in &mut s.punkte {
                p.aus_dbfs = crate::soll::kennlinie(&fall.referenz, p.ein_dbfs)?;
                p.verstaerkung_db = p.aus_dbfs - p.ein_dbfs;
                p.drift_db = 0.0;
            }
            s.anpassung = None;
            Some(Ergebnis::Kennlinie(s))
        }
        _ => None,
    }
}

fn ein_fall(fall: &Pruefall, index: usize, opt: &Optionen, l: &mut Liste, boden: &mut Vec<Boden>) -> Result<(), String> {
    let zusatz = messung::Zusatz { kanaele: fall.kanaele, stimulus: None, neutral: fall.neutral };
    let aufnahme: Aufnahme = if fall.summe.is_empty() {
        let mut k = kandidat(fall, blockgroesse(index), &opt.pruefplugin)?;
        messung::aufnehmen_mit(k.as_mut(), &fall.name, fall.plan.clone(), Some(fall.referenz.clone()), &zusatz)?
    } else {
        // Jedes Teil einzeln messen (eigener Ordner unter dem Fall), dann die Antworten addieren
        let mut teile = Vec::new();
        for (nr, teil) in fall.summe.iter().enumerate() {
            let mut k = kandidat_fuer(teil, fall.weg, fall.abtastrate, blockgroesse(index + nr), &opt.pruefplugin)?;
            let name = format!("{}_teil{}", fall.name, nr + 1);
            let a = messung::aufnehmen_mit(k.as_mut(), &name, fall.plan.clone(), Some(teil.clone()), &messung::Zusatz::default())?;
            let e = analyse::auswerten(&a)?;
            let ordner = opt.aus.join(gruppen_ordner(fall.gruppe)).join(&name);
            ausgabe::fall_schreiben(&ordner, &a, &e)?;
            teile.push(a);
        }
        let mut a = messung::summieren(&fall.name, &teile.iter().collect::<Vec<_>>())?;
        a.fall.soll = Some(fall.referenz.clone());
        a
    };
    let ergebnis = analyse::auswerten(&aufnahme)?;
    let zweit = analyse::auswerten_zweit(&aufnahme)?;
    let ordner = opt.aus.join(gruppen_ordner(fall.gruppe)).join(&fall.name);
    let b = bezug(fall, &ergebnis);
    ausgabe::fall_schreiben_mit_bezug(&ordner, &aufnahme, &ergebnis, b.as_ref().map(|b| ("Soll (Formel)", b)))?;
    if let Some((name, e)) = &zweit {
        ausgabe::zweiten_ausgang_schreiben(&ordner.join(name), &aufnahme.fall, name, e)?;
    }
    pruefen::fall_pruefen_mit(l, fall, &aufnahme, &ergebnis, zweit.as_ref().map(|z| &z.1));
    if let (Referenz::Durch, Ergebnis::Harmonische(h), Plan::Ton { segmente, .. }) = (&fall.referenz, &ergebnis, &fall.plan) {
        for (seg, ton) in segmente.iter().zip(&h.toene) {
            boden.push(Boden {
                abtastrate: fall.abtastrate,
                pegel_dbfs: crate::db(seg.amplitude),
                thd_n_db: ton.thd_n_db,
                staerkster_anteil_dbfs: ton.spitzen.first().map(|s| s.pegel_dbfs).unwrap_or(crate::DB_BODEN),
            });
        }
    }
    Ok(())
}

#[derive(serde::Deserialize)]
struct Gegenprobe {
    ergebnis: Ergebnis,
    #[serde(default)]
    ergebnis_zweit: Option<Ergebnis>,
    #[serde(default)]
    soll: Option<serde_json::Value>,
}

fn zahlen(v: &serde_json::Value, feld: &str) -> Option<Vec<f64>> {
    v.get(feld)?.as_array()?.iter().map(|x| x.as_f64()).collect()
}

/// Sollwerte aus Python (scipy bzw. numerische Fourier-Reihe) gegen die Sollwerte aus Rust.
fn soll_gegen_python(l: &mut Liste, fall: &Pruefall, rust: &Ergebnis, soll: &serde_json::Value) {
    let n = fall.name.as_str();
    match rust {
        Ergebnis::Frequenzgang(fg) => {
            let (Some(s), Some(b), Some(p)) = (pruefen::soll_frequenzgang(&fall.referenz, fall.abtastrate, fg), zahlen(soll, "betrag_db"), zahlen(soll, "phase_grad")) else {
                l.genau(6, n, "Python: Sollkurve vorhanden", 1.0, "");
                return;
            };
            if b.len() != s.betrag_db.len() || p.len() != s.phase_grad.len() {
                l.genau(6, n, "Python: Sollkurve auf gleichem Raster", 1.0, "");
                return;
            }
            let (mut d_db, mut d_grad) = (0f64, 0f64);
            for i in 0..b.len() {
                if s.betrag_db[i] >= -200.0 {
                    d_db = d_db.max((s.betrag_db[i] - b[i]).abs());
                    d_grad = d_grad.max(crate::wickeln(s.phase_grad[i] - p[i]).abs());
                }
            }
            l.grenze(6, n, "Sollkurve Rust gegen scipy: Betrag", d_db, 1e-7, "dB");
            l.grenze(6, n, "Sollkurve Rust gegen scipy: Phase", d_grad, 1e-7, "°");
        }
        Ergebnis::Harmonische(_) => {
            let (Plan::Ton { fenster, segmente }, Some(liste)) = (&fall.plan, soll.get("toene").and_then(|t| t.as_array())) else {
                l.genau(6, n, "Python: Sollspektrum vorhanden", 1.0, "");
                return;
            };
            let mut d = 0f64;
            for (seg, py) in segmente.iter().zip(liste) {
                let Some(s) = pruefen::ton_soll(&fall.referenz, seg.amplitude, seg.bin, *fenster) else { continue };
                let lin = |x: f64| 10f64.powf(x / 20.0);
                if let Some(g) = py.get("grundton_dbfs").and_then(|x| x.as_f64()) {
                    d = d.max((lin(g) - s.amplitude[seg.bin]).abs());
                }
                for ob in py.get("harmonische").and_then(|x| x.as_array()).into_iter().flatten() {
                    if let (Some(o), Some(p)) = (ob.get("ordnung").and_then(|x| x.as_u64()), ob.get("pegel_dbfs").and_then(|x| x.as_f64())) {
                        d = d.max((lin(p) - s.amplitude[o as usize * seg.bin]).abs());
                    }
                }
                for al in py.get("alias").and_then(|x| x.as_array()).into_iter().flatten() {
                    if let (Some(j), Some(p)) = (al.get("bin").and_then(|x| x.as_u64()), al.get("pegel_dbfs").and_then(|x| x.as_f64())) {
                        d = d.max((lin(p) - s.amplitude[j as usize]).abs());
                    }
                }
            }
            l.grenze(6, n, "Sollspektrum Formel (Rust) gegen numerische Fourier-Reihe (Python), absolut", d, 1e-9, "");
        }
        Ergebnis::Kennlinie(k) => {
            let Some(aus) = zahlen(soll, "aus_dbfs") else {
                l.genau(6, n, "Python: Sollkennlinie vorhanden", 1.0, "");
                return;
            };
            let d = k.punkte.iter().zip(&aus).map(|(p, a)| (crate::soll::kennlinie(&fall.referenz, p.ein_dbfs).unwrap_or(f64::NAN) - a).abs()).fold(0.0, f64::max);
            l.grenze(6, n, "Sollkennlinie Rust gegen Python", d, 1e-9, "dB");
        }
        Ergebnis::Zeitverhalten(_) => {}
        Ergebnis::Spitzen(s) => {
            // Python rechnet den wahren Höchstwert der Antwort auf eigenem Weg (ganze Aufnahme über die FFT)
            if let Some(py) = soll.get("aus_genau_dbtp").and_then(|x| x.as_f64()) {
                l.grenze(6, n, "genauer True Peak (Rust) gegen die Interpolation der ganzen Aufnahme über die FFT (Python)", (s.aus_gesamt.genau_dbtp - py).abs(), 1e-3, "dB");
            }
        }
        Ergebnis::Vorecho(v) => {
            if let (Some(py), Some((rust, _))) = (soll.get("vor_energie_db").and_then(|x| x.as_f64()), crate::soll::vorecho_linfir(&fall.referenz, fall.abtastrate, &v.schwellen_db)) {
                l.grenze(6, n, "Soll der Energie vor der Spitze: Rust gegen Python", (rust - py).abs(), 1e-9, "dB");
            }
        }
        Ergebnis::Zweiton(_) => {
            if let (Plan::Zweiton { fenster, bin_a, bin_b, amplitude_a, amplitude_b, .. }, Some(py), Referenz::Kubik) = (&fall.plan, zahlen(soll, "amplitude"), &fall.referenz) {
                let rust = crate::soll::spektrum_zweiton_kubik(*amplitude_a, *amplitude_b, *bin_a, *bin_b, *fenster);
                let d = if py.len() == rust.len() { rust.iter().zip(&py).map(|(a, b)| (a.abs() - b).abs()).fold(0.0, f64::max) } else { f64::INFINITY };
                l.grenze(6, n, "Sollspektrum zweier Töne: Formel (Rust) gegen FFT der Kennlinie (Python), absolut", d, 1e-9, "");
            }
        }
        Ergebnis::Aliasprofil(_) => {
            let (Plan::Aliasprofil { fenster, segmente }, Some(py)) = (&fall.plan, zahlen(soll, "alias_db")) else { return };
            let mut d = 0f64;
            for (seg, p) in segmente.iter().zip(&py) {
                if let Some(s) = pruefen::ton_soll(&fall.referenz, seg.amplitude, seg.bin, *fenster)
                    && s.alias_db >= -100.0
                {
                    d = d.max((s.alias_db - p).abs());
                }
            }
            l.grenze(6, n, "Soll der Alias-Summe: Formel (Rust) gegen numerische Fourier-Reihe (Python)", d, 1e-7, "dB");
        }
        Ergebnis::Lautheit(_) | Ergebnis::Edc(_) => {}
    }
}

/// Ein vollständiger Lauf der Prüfreihe nach `opt.aus`.
pub fn laufen(opt: &Optionen) -> Result<Lauf, String> {
    // Der Zielordner wird geleert. Damit das nie einen fremden Ordner trifft, löschen wir nur
    // Ordner, die wir selbst angelegt haben (Markierungsdatei) oder die leer sind.
    let marke = opt.aus.join(MARKE);
    if opt.aus.exists() {
        let leer = std::fs::read_dir(&opt.aus).map_err(|e| e.to_string())?.next().is_none();
        if !leer && !marke.is_file() {
            return Err(format!("{} ist nicht leer und kein Ordner der Prüfreihe (Datei {MARKE} fehlt); nichts gelöscht", opt.aus.display()));
        }
        std::fs::remove_dir_all(&opt.aus).map_err(|e| format!("{}: {e}", opt.aus.display()))?;
    }
    std::fs::create_dir_all(&opt.aus).map_err(|e| e.to_string())?;
    std::fs::write(&marke, "Ordner der Messplatz-Prüfreihe, wird bei jedem Lauf geleert.\n").map_err(|e| e.to_string())?;
    let faelle = faelle::alle(opt.schnell);
    let mut lauf = Lauf { faelle: faelle.len(), ..Default::default() };
    let mut l = Liste::default();
    for (i, fall) in faelle.iter().enumerate() {
        *lauf.faelle_je_gruppe.entry(fall.gruppe).or_default() += 1;
        if let Err(e) = ein_fall(fall, i, opt, &mut l, &mut lauf.boden) {
            lauf.fehler.push(format!("{}: {e}", fall.name));
        }
        if (i + 1) % 25 == 0 || i + 1 == faelle.len() {
            eprintln!("Prüfreihe: {}/{} Fälle", i + 1, faelle.len());
        }
    }

    // 6. zweite Rechnung in Python
    if let Some((python, skript)) = &opt.python {
        let status = std::process::Command::new(python)
            .arg(skript)
            .arg(&opt.aus)
            .arg("--jobs")
            .arg(opt.jobs.max(1).to_string())
            .status()
            .map_err(|e| format!("Python starten ({}): {e}", python.display()))?;
        if !status.success() {
            lauf.fehler.push(format!("Gegenprobe in Python endete mit {status}"));
        }
        for fall in &faelle {
            let ordner = opt.aus.join(gruppen_ordner(fall.gruppe)).join(&fall.name);
            let rust = match ausgabe::messdatei_lesen(&ordner) {
                Ok(m) => m,
                Err(_) => continue, // Fall lief nicht, steht schon unter Fehler
            };
            let text = match std::fs::read_to_string(ordner.join("gegenprobe.json")) {
                Ok(t) => t,
                Err(e) => {
                    lauf.fehler.push(format!("{}: gegenprobe.json fehlt ({e})", fall.name));
                    continue;
                }
            };
            match serde_json::from_str::<Gegenprobe>(&text) {
                Ok(g) => {
                    pruefen::gegen_python(&mut l, &fall.name, &rust.ergebnis, &g.ergebnis);
                    if let Some(k) = fall.kanaele.filter(|_| analyse::hat_ausgaenge(&fall.plan)) {
                        let name = k.aus.namen()[1];
                        match (ausgabe::messdatei_lesen(&ordner.join(name)), &g.ergebnis_zweit) {
                            (Ok(r), Some(py)) => pruefen::gegen_python(&mut l, &format!("{} ({name})", fall.name), &r.ergebnis, py),
                            _ => l.genau(6, &fall.name, "Python: Ergebnis des zweiten Ausgangs vorhanden", 1.0, ""),
                        }
                    }
                    if let Some(s) = &g.soll {
                        soll_gegen_python(&mut l, fall, &rust.ergebnis, s);
                    }
                }
                Err(e) => lauf.fehler.push(format!("{}: gegenprobe.json nicht lesbar ({e})", fall.name)),
            }
        }
    }

    // 8. CPU-Last gegen künstliche Last, Vergleich mit bekannter Antwort
    for last_us in [100u64, 500] {
        match oeffnen(&format!("echo:{last_us}"), 48_000, 512).and_then(|mut k| messung::leistung(k.as_mut())) {
            Ok(le) => {
                let soll_ns = last_us as f64 * 1000.0;
                let ueber = le.median_ns - soll_ns;
                l.grenze(8, &format!("echo_{last_us}us"), "CPU: Median der Blockzeit über der eingestellten Last", ueber, 5000.0 + 0.01 * soll_ns, "ns");
                l.grenze(8, &format!("echo_{last_us}us"), "CPU: Median unter der eingestellten Last", (-ueber).max(0.0), 0.0, "ns");
                lauf.cpu.push(format!(
                    "| {last_us} µs | {} µs | {} µs | {} µs | {} µs |",
                    de((le.median_ns / 100.0).round() / 10.0),
                    de((le.mittel_ns / 100.0).round() / 10.0),
                    de((le.p99_ns / 100.0).round() / 10.0),
                    de((le.max_ns / 100.0).round() / 10.0)
                ));
            }
            Err(e) => lauf.fehler.push(format!("CPU-Messung echo:{last_us}: {e}")),
        }
    }
    if let Err(e) = vergleich_pruefen(opt, &mut l) {
        lauf.fehler.push(format!("Vergleich: {e}"));
    }
    // 15. Summe der Teile gegen das ganze Gerät
    for fall in faelle.iter().filter(|f| !f.summe.is_empty()) {
        let gruppe = opt.aus.join(gruppen_ordner(fall.gruppe));
        let ganz = fall.name.replace("_summe_", "_gesamt_");
        match (ausgabe::messdatei_lesen(&gruppe.join(&ganz)), ausgabe::messdatei_lesen(&gruppe.join(&fall.name))) {
            (Ok(a), Ok(b)) => match ausgabe::vergleich_schreiben(&gruppe.join(format!("{}_vergleich", fall.name)), &a, &b) {
                Ok(v) => {
                    // Betrag nur, wo beide Seiten mindestens −60 dB haben (in einer Kerbe steht dort Rundung)
                    let zahl = |ende: &str| v.kennzahlen.iter().find(|k| k.name.ends_with(ende)).map(|k| k.wert.abs()).unwrap_or(f64::INFINITY);
                    l.grenze(15, &fall.name, "Summe der Teile gegen das ganze Gerät: Betrag (wo beide ≥ −60 dB)", zahl("Betrag, wo beide über −60 dB liegen: größte Abweichung"), 1e-4, "dB");
                    l.grenze(15, &fall.name, "Summe der Teile gegen das ganze Gerät: Phase", zahl("Phase: größte Abweichung"), 1e-3, "°");
                }
                Err(e) => lauf.fehler.push(format!("{}: Vergleich mit dem ganzen Gerät: {e}", fall.name)),
            },
            _ => lauf.fehler.push(format!("{}: Messung des ganzen Geräts ({ganz}) fehlt", fall.name)),
        }
    }
    if let Err(e) = verstimmt_pruefen(&mut l) {
        lauf.fehler.push(format!("Gegenkontrolle: {e}"));
    }
    lauf.pruefungen = l.0;
    Ok(lauf)
}

/// Zwei Glocken mit 0,5 dB Unterschied: Der Vergleich muss 0,5 dB bei der Mittenfrequenz melden.
fn vergleich_pruefen(opt: &Optionen, l: &mut Liste) -> Result<(), String> {
    let fs = 48_000u32;
    // Mittenfrequenz genau auf einen Punkt des Rasters legen (der nächste bei 1 kHz), sonst
    // liegt die größte Abweichung neben der Mitte und ist kleiner als 0,5 dB.
    let Plan::Impuls { laenge, .. } = faelle::plan_impuls(fs) else { unreachable!() };
    let n = laenge.next_power_of_two() as f64;
    let k = crate::runden(10.0 * 2f64.powf(320.0 / 48.0) * n / fs as f64);
    let f0 = k * fs as f64 / n;
    let mut dateien = Vec::new();
    for (name, gain) in [("vergleich_glocke_6p0", 6.0), ("vergleich_glocke_6p5", 6.5)] {
        let r = Referenz::Glocke { f0, q: 1.0, gain_db: gain };
        let mut k = oeffnen(&format!("referenz:{}", serde_json::to_string(&r).unwrap()), fs, 512)?;
        let a = messung::aufnehmen(k.as_mut(), name, faelle::plan_impuls(fs), Some(r))?;
        let e = analyse::auswerten(&a)?;
        let ordner = opt.aus.join(gruppen_ordner(8)).join(name);
        ausgabe::fall_schreiben(&ordner, &a, &e)?;
        dateien.push(Messdatei { schema: crate::aufnahme::SCHEMA, fall: a.fall, ergebnis: e });
    }
    let ordner = opt.aus.join(gruppen_ordner(8)).join("vergleich");
    let v = ausgabe::vergleich_schreiben(&ordner, &dateien[0], &dateien[1])?;
    let groesste = v.kennzahlen.iter().find(|k| k.einheit == "dB" && k.name.contains("größte")).ok_or("Kennzahl „größte Abweichung“ fehlt")?;
    l.grenze(8, "vergleich", "Vergleich: größte Abweichung zweier Glocken (Soll 0,5 dB)", (groesste.wert.abs() - 0.5).abs(), 1e-3, "dB");
    let f: f64 = groesste.bei.split_whitespace().next().and_then(|s| s.replace(',', ".").parse().ok()).unwrap_or(f64::NAN);
    // Die Anzeige rundet die Frequenz, deshalb 0,1 % Spielraum (Rasterabstand ist 1,5 %)
    l.grenze(8, "vergleich", "Vergleich: Ort der größten Abweichung (Mittenfrequenz der Glocken)", (f / f0 - 1.0).abs() * 100.0, 0.1, "%");
    let selbst = ausgabe::vergleichen(&dateien[0], &dateien[0])?;
    let max = selbst.kennzahlen.iter().map(|k| k.wert.abs()).fold(0.0, f64::max).max(selbst.kurven.iter().flat_map(|k| k.y.iter()).map(|y| y.abs()).fold(0.0, f64::max));
    l.genau(8, "vergleich", "Vergleich: Kandidat gegen sich selbst", max, "");
    Ok(())
}

/// Gegenkontrolle: Ein Gerät, das absichtlich knapp neben seiner Beschreibung liegt, muss an der
/// passenden Prüfung scheitern. Besteht es, wäre die Prüfreihe zu grob und ihr „bestanden“ wertlos.
fn verstimmt_pruefen(l: &mut Liste) -> Result<(), String> {
    let fs = 48_000u32;
    let p = faelle::komp_periode(fs);
    let komp = |schwelle_db: f64, ratio: f64, attack_s: f64| Referenz::Kompressor { schwelle_db, ratio, knie_db: 6.0, attack_s, release_s: 0.05, aufholung_db: 0.0, periode: p as u32 };
    let kennlinie = || faelle::plan_kennlinie(fs, p, -60.0, 0.0, 2.0, 0.2, 0.1);
    let ton = |a: f64| faelle::plan_ton(fs, &[(1000.0, a)]);
    // (Name, angebliches Gerät, wirkliches Gerät, Plan, Prüfung, die scheitern muss)
    let proben: Vec<(&str, Referenz, Referenz, Plan, &str)> = vec![
        ("Glocke mit 6,002 statt 6 dB", Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 6.0 }, Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 6.002 }, faelle::plan_impuls(fs), "Betrag gegen Soll"),
        ("Glocke bei 1000,5 statt 1000 Hz", Referenz::Glocke { f0: 1000.0, q: 4.0, gain_db: 6.0 }, Referenz::Glocke { f0: 1000.5, q: 4.0, gain_db: 6.0 }, faelle::plan_impuls(fs), "Phase gegen Soll"),
        ("Tiefpass bei 2001 statt 2000 Hz", Referenz::Tiefpass { f0: 2000.0, ordnung: 4 }, Referenz::Tiefpass { f0: 2001.0, ordnung: 4 }, faelle::plan_impuls(fs), "Betrag gegen Soll"),
        ("Verzögerung 65 statt 64 Samples", Referenz::Verzoegerung { samples: 64 }, Referenz::Verzoegerung { samples: 65 }, faelle::plan_impuls(fs), "gemessene Latenz"),
        ("Clip bei 0,5002 statt 0,5", Referenz::Clip { schwelle: 0.5 }, Referenz::Clip { schwelle: 0.5002 }, ton(1.0), "Grundton und Obertöne"),
        ("Tanh mit drive 1,0005 statt 1", Referenz::Tanh { drive: 1.0 }, Referenz::Tanh { drive: 1.0005 }, ton(1.0), "THD gegen Soll"),
        ("Kompressor mit Ratio 4,01 statt 4", komp(-30.0, 4.0, 0.01), komp(-30.0, 4.01, 0.01), kennlinie(), "Ratio aus der Anpassung"),
        ("Kompressor mit Schwelle −30,02 statt −30 dB", komp(-30.0, 4.0, 0.01), komp(-30.02, 4.0, 0.01), kennlinie(), "Schwelle aus der Anpassung"),
        ("Kompressor mit Attack 10,05 statt 10 ms", komp(-30.0, 4.0, 0.01), komp(-30.0, 4.0, 0.01005), faelle::plan_sprung(fs, p, &[-40.0, -6.0, -40.0], &[0.1, 0.3, 1.0]), "Zeitkonstante Attack"),
        // Messarten ab Verfahren 8
        (
            "Bandkompressor mit Attack 10,1 statt 10 ms (Auslöser an der Sidechain)",
            faelle::bandkompressor(0.01, 0.1, p, 0, true),
            faelle::bandkompressor(0.0101, 0.1, p, 0, true),
            faelle::plan_band(fs, p, 0.1, crate::aufnahme::Ausloeser { periode: p, ziel: crate::aufnahme::AusloeserZiel::Sidechain, kanal: Default::default() }, None, &[-50.0, -10.0, -50.0], &[0.2, 0.3, 2.0]),
            "Zeitkonstante Attack",
        ),
        (
            "Bandkompressor mit Schwelle −30,02 statt −30 dB (Auslöser im Hauptsignal)",
            faelle::bandkompressor(0.05, 0.2, 4 * p, p, false),
            Referenz::Bandkompressor { schwelle_db: -30.02, ratio: 4.0, knie_db: 6.0, attack_s: 0.05, release_s: 0.2, periode: 4 * p as u32, kamm: p as u32, sidechain: false },
            faelle::plan_band(fs, p, 0.5, crate::aufnahme::Ausloeser { periode: 4 * p, ziel: crate::aufnahme::AusloeserZiel::Haupt, kanal: Default::default() }, None, &[-50.0, -16.0, -50.0], &[2.0, 1.0, 4.0]),
            "Verstärkung des Messtons am Ende",
        ),
        ("Linearphasiger Tiefpass bei 201 statt 200 Hz", Referenz::LinFir { f0: 200.0, samples: 1500 }, Referenz::LinFir { f0: 201.0, samples: 1500 }, Plan::Vorecho { vorlauf: 64, hoehe: 0.25, laenge: fs as usize }, "Energie vor der Spitze gegen Soll"),
        ("Linearphasiger Tiefpass mit 1499 statt 1500 Samples Latenz", Referenz::LinFir { f0: 200.0, samples: 1500 }, Referenz::LinFir { f0: 200.0, samples: 1499 }, Plan::Vorecho { vorlauf: 64, hoehe: 0.25, laenge: fs as usize }, "Lage der Hauptspitze"),
        ("Weiche (Linkwitz-Riley 4.) bei 1005 statt 1000 Hz", Referenz::Weiche { f0: 1000.0, typ: 2, zweig: 3 }, Referenz::Weiche { f0: 1005.0, typ: 2, zweig: 3 }, faelle::plan_impuls(fs), "größte Abweichung der Phase von der reinen Verzögerung"),
        ("Weiche: Butterworth 2. statt Linkwitz-Riley 4. Ordnung", Referenz::Weiche { f0: 1000.0, typ: 2, zweig: 3 }, Referenz::Weiche { f0: 1000.0, typ: 0, zweig: 4 }, faelle::plan_impuls(fs), "größte Abweichung des Betrags von 0 dB"),
        ("True Peak: Clip bei 0,5002 statt 0,5", Referenz::Clip { schwelle: 0.5 }, Referenz::Clip { schwelle: 0.5002 }, Plan::Spitzen { quelle: faelle::quelle_sinus(fs, 5, 32, 10.0, 1.0, 0.5), deckel_dbtp: Some(-6.0) }, "Sample-Spitze gleich der Clip-Grenze"),
        ("Lautheit: +0,2 dB bei 1 kHz statt Durchleitung", Referenz::Durch, Referenz::Glocke { f0: 1000.0, q: 1.0, gain_db: 0.2 }, Plan::Lautheit { quelle: faelle::quelle_ebu(fs, &[(-23.0, 20.0)], 1), ziel: None }, "Ausgang gleich Eingang"),
        ("Aliasing-Profil: Clip bei 0,502 statt 0,5", Referenz::Clip { schwelle: 0.5 }, Referenz::Clip { schwelle: 0.502 }, faelle::plan_aliasprofil(fs, 16_384, &faelle::alias_frequenzen(fs), &[0.0]), "stärkste Alias-Linie"),
        ("Zweiton: Tanh statt Kubik", Referenz::Kubik, Referenz::Tanh { drive: 1.0 }, faelle::plan_zweiton(fs, faelle::TON_FENSTER, 18_000.0, 19_000.0, 0.5, 0.5), "alle Mischprodukte"),
    ];
    for (name, angeblich, wirklich, plan, muss_scheitern) in proben {
        let mut k = oeffnen(&format!("referenz:{}", serde_json::to_string(&wirklich).unwrap()), fs, 512)?;
        let neutral = matches!(angeblich, Referenz::Weiche { .. });
        let a = messung::aufnehmen_mit(k.as_mut(), "verstimmt", plan.clone(), Some(angeblich.clone()), &messung::Zusatz { neutral, ..Default::default() })?;
        let e = analyse::auswerten(&a)?;
        let fall = Pruefall { gruppe: 9, name: name.to_string(), referenz: angeblich, weg: Weg::Programm, abtastrate: fs, plan, neutral, ..Pruefall::leer() };
        let mut probe = Liste::default();
        pruefen::fall_pruefen(&mut probe, &fall, &a, &e);
        let passend: Vec<&Pruefung> = probe.0.iter().filter(|x| x.groesse.contains(muss_scheitern)).collect();
        let erkannt = !passend.is_empty() && passend.iter().any(|x| !x.bestanden);
        l.genau(9, name, &format!("erkannt an „{muss_scheitern}“ (0 = erkannt)"), if erkannt { 0.0 } else { 1.0 }, "");
    }
    Ok(())
}

/// Ergebnis des Byte-Vergleichs zweier Läufe.
#[derive(Default, serde::Serialize)]
pub struct Bitgleich {
    pub dateien: usize,
    pub verschieden: Vec<String>,
    /// SHA-256 über die sortierte Liste aller (Pfad, Hash) des ersten Laufs
    pub gesamt_sha256: String,
}

/// Zwei Läufe nach `<aus>/lauf1` und `<aus>/lauf2`, dann Byte-Vergleich aller Dateien außer
/// `leistung.json`.
pub fn zweimal(opt: &Optionen) -> Result<(Lauf, Lauf, Bitgleich), String> {
    let lauf_opt = |n: &str| Optionen { aus: opt.aus.join(n), pruefplugin: opt.pruefplugin.clone(), schnell: opt.schnell, python: opt.python.clone(), jobs: opt.jobs };
    let (o1, o2) = (lauf_opt("lauf1"), lauf_opt("lauf2"));
    let mut a = laufen(&o1)?;
    let b = laufen(&o2)?;
    let (h1, h2) = (ausgabe::hashes(&o1.aus, AUSNAHMEN)?, ausgabe::hashes(&o2.aus, AUSNAHMEN)?);
    let mut bit = Bitgleich { dateien: h1.len(), ..Default::default() };
    for (pfad, hash) in &h1 {
        if h2.get(pfad) != Some(hash) {
            bit.verschieden.push(pfad.clone());
        }
    }
    for pfad in h2.keys() {
        if !h1.contains_key(pfad) {
            bit.verschieden.push(pfad.clone());
        }
    }
    use sha2::Digest;
    let mut s = sha2::Sha256::new();
    for (pfad, hash) in &h1 {
        s.update(pfad.as_bytes());
        s.update(b"\0");
        s.update(hash.as_bytes());
        s.update(b"\n");
    }
    bit.gesamt_sha256 = s.finalize().iter().map(|b| format!("{b:02x}")).collect();
    a.pruefungen.push(Pruefung {
        gruppe: 7,
        fall: "lauf1 gegen lauf2".into(),
        groesse: format!("Dateien, die sich zwischen zwei Läufen unterscheiden (von {})", bit.dateien),
        wert: bit.verschieden.len() as f64,
        grenze: 0.0,
        einheit: "Dateien".into(),
        bestanden: bit.verschieden.is_empty() && bit.dateien > 0,
    });
    Ok((a, b, bit))
}

// ---------------------------------------------------------------------------------------------
// Bericht

fn de(x: f64) -> String {
    let s = if x == 0.0 {
        "0".to_string()
    } else if x.abs() >= 0.001 && x.abs() < 100_000.0 {
        let t = format!("{x:.4}");
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        format!("{x:.2e}")
    };
    s.replace('.', ",")
}

fn groesse_kurz(g: &str) -> String {
    // „Sprung 3: Zeitkonstante …“ → „Zeitkonstante …“, damit gleiche Prüfungen zusammenfallen
    match g.strip_prefix("Sprung ") {
        Some(rest) => rest.split_once(": ").map(|(_, r)| r.to_string()).unwrap_or_else(|| g.to_string()),
        None => g.to_string(),
    }
}

/// Bericht der Prüfreihe als Markdown.
pub fn bericht(lauf: &Lauf, bit: Option<&Bitgleich>, stand: &str, schnell: bool, anmerkung: &str) -> String {
    let mut t = String::new();
    let p = |t: &mut String, s: &str| {
        t.push_str(s);
        t.push('\n');
    };
    p(&mut t, "# Messplatz: Bericht der Prüfreihe");
    p(&mut t, "");
    p(&mut t, &format!("Stand {stand} (OSY-63). Erzeugt von `osynth-messplatz pruefreihe`; nicht von Hand ändern."));
    p(&mut t, "Die Grenzen stehen in `docs/messplatz-toleranzen.md`, die Rechenwege in `docs/messplatz-verfahren.md`.");
    if schnell {
        p(&mut t, "");
        p(&mut t, "**Achtung: Das ist ein Probelauf mit kleiner Auswahl (`--schnell`), keine Abnahme.**");
    }
    p(&mut t, "");
    let gesamt = lauf.pruefungen.len();
    let ok = lauf.pruefungen.iter().filter(|x| x.bestanden).count();
    p(&mut t, "## Ergebnis");
    p(&mut t, "");
    if lauf.bestanden() {
        p(&mut t, &format!("**Bestanden.** {} Fälle, {gesamt} Prüfungen, alle innerhalb der Grenzen.", lauf.faelle));
    } else {
        p(&mut t, &format!("**Nicht bestanden.** {} Fälle, {gesamt} Prüfungen, davon {} außerhalb der Grenzen; {} Fälle liefen gar nicht.", lauf.faelle, gesamt - ok, lauf.fehler.len()));
    }
    p(&mut t, "");
    p(&mut t, "| Abschnitt | Fälle | Prüfungen | bestanden |");
    p(&mut t, "|---|---:|---:|---:|");
    for (g, name) in GRUPPEN {
        let pr: Vec<&Pruefung> = lauf.pruefungen.iter().filter(|x| x.gruppe == g).collect();
        if pr.is_empty() {
            continue;
        }
        let faelle = lauf.faelle_je_gruppe.get(&g).map(|n| n.to_string()).unwrap_or_else(|| "–".into());
        p(&mut t, &format!("| {g}. {name} | {faelle} | {} | {} |", pr.len(), pr.iter().filter(|x| x.bestanden).count()));
    }
    for (g, name) in GRUPPEN {
        let pr: Vec<&Pruefung> = lauf.pruefungen.iter().filter(|x| x.gruppe == g).collect();
        if pr.is_empty() {
            continue;
        }
        p(&mut t, "");
        p(&mut t, &format!("## {g}. {name}"));
        p(&mut t, "");
        p(&mut t, "| Größe | Grenze | größter Wert | bei Fall | Prüfungen | bestanden |");
        p(&mut t, "|---|---:|---:|---|---:|---:|");
        let mut nach: BTreeMap<String, Vec<&Pruefung>> = BTreeMap::new();
        for x in &pr {
            nach.entry(groesse_kurz(&x.groesse)).or_default().push(x);
        }
        for (groesse, liste) in &nach {
            let schlimmster = liste.iter().fold(liste[0], |a, b| if b.wert > a.wert || !b.wert.is_finite() { b } else { a });
            let grenzen: Vec<f64> = liste.iter().map(|x| x.grenze).collect();
            let grenze = if grenzen.iter().all(|g| *g == grenzen[0]) { format!("{} {}", de(grenzen[0]), schlimmster.einheit) } else { "je Fall".to_string() };
            p(
                &mut t,
                &format!(
                    "| {groesse} | {} | {} {} | `{}` | {} | {} |",
                    grenze.trim(),
                    de(schlimmster.wert),
                    schlimmster.einheit,
                    schlimmster.fall,
                    liste.len(),
                    liste.iter().filter(|x| x.bestanden).count()
                ),
            );
        }
        if g == 3 {
            p(&mut t, "");
            p(&mut t, "Größter Fehler des Betrags je Filterart und Abtastrate (dB, Hörbereich, Soll ≥ −40 dB):");
            p(&mut t, "");
            let mut tab: BTreeMap<String, BTreeMap<String, f64>> = BTreeMap::new();
            for x in pr.iter().filter(|x| x.groesse.starts_with("Betrag gegen Soll")) {
                let art = x.fall.split('_').next().unwrap_or("").to_string();
                let rate = x.fall.rsplit('_').next().unwrap_or("").to_string();
                let z = tab.entry(art).or_default().entry(rate).or_insert(0.0);
                *z = z.max(x.wert);
            }
            let raten: Vec<String> = tab.values().flat_map(|m| m.keys().cloned()).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
            p(&mut t, &format!("| Filter | {} |", raten.iter().map(|r| format!("{r} Hz")).collect::<Vec<_>>().join(" | ")));
            p(&mut t, &format!("|---|{}|", raten.iter().map(|_| "---:").collect::<Vec<_>>().join("|")));
            for (art, m) in &tab {
                p(&mut t, &format!("| {art} | {} |", raten.iter().map(|r| m.get(r).map(|v| de(*v)).unwrap_or_else(|| "–".into())).collect::<Vec<_>>().join(" | ")));
            }
        }
        if g == 1 && !lauf.boden.is_empty() {
            p(&mut t, "");
            p(&mut t, "Boden der Auswertung, gemessen an der Durchleitung (Testton 997 Hz, 32 Bit Gleitkomma). Der Weg selbst rauscht nicht: Ausgang und Eingang sind bitgleich, die Differenz ist digital null. Was hier steht, ist die Rundung des Testtons auf 32 Bit.");
            p(&mut t, "");
            p(&mut t, "| Abtastrate | Pegel | THD+N | stärkster einzelner Anteil |");
            p(&mut t, "|---:|---:|---:|---:|");
            for b in &lauf.boden {
                p(&mut t, &format!("| {} Hz | {} dBFS | {} dB | {} dBFS |", b.abtastrate, de(b.pegel_dbfs), de((b.thd_n_db * 10.0).round() / 10.0), de((b.staerkster_anteil_dbfs * 10.0).round() / 10.0)));
            }
        }
        if g == 7 {
            if let Some(b) = bit {
                p(&mut t, "");
                p(&mut t, &format!("Verglichen: {} Dateien je Lauf (Rohaufnahmen, JSON, Bilder, Berichte, Ergebnisse der Python-Rechnung), ohne die CPU-Messung (`leistung.json`, `leistung.md`). SHA-256 über alle Datei-Hashes des ersten Laufs: `{}`.", b.dateien, b.gesamt_sha256));
                for v in b.verschieden.iter().take(50) {
                    p(&mut t, &format!("- verschieden: `{v}`"));
                }
            }
        }
        if g == 8 && !lauf.cpu.is_empty() {
            p(&mut t, "");
            p(&mut t, "CPU-Messung gegen künstliche Last im Plugin-Prozess (Blockzeiten; diese Zahlen schwanken von Lauf zu Lauf):");
            p(&mut t, "");
            p(&mut t, "| eingestellte Last | Median | Mittel | 99 % | Maximum |");
            p(&mut t, "|---:|---:|---:|---:|---:|");
            for z in &lauf.cpu {
                p(&mut t, z);
            }
        }
    }
    if !anmerkung.trim().is_empty() {
        p(&mut t, "");
        p(&mut t, anmerkung.trim());
    }
    let durchgefallen: Vec<&Pruefung> = lauf.pruefungen.iter().filter(|x| !x.bestanden).collect();
    p(&mut t, "");
    p(&mut t, "## Nicht bestanden");
    p(&mut t, "");
    if durchgefallen.is_empty() && lauf.fehler.is_empty() {
        p(&mut t, "Nichts.");
    } else {
        for f in &lauf.fehler {
            p(&mut t, &format!("- Fall lief nicht: {f}"));
        }
        if !durchgefallen.is_empty() {
            p(&mut t, "");
            p(&mut t, "| Abschnitt | Fall | Größe | Wert | Grenze |");
            p(&mut t, "|---:|---|---|---:|---:|");
            for x in durchgefallen.iter().take(200) {
                p(&mut t, &format!("| {} | `{}` | {} | {} {} | {} {} |", x.gruppe, x.fall, x.groesse, de(x.wert), x.einheit, de(x.grenze), x.einheit));
            }
            if durchgefallen.len() > 200 {
                p(&mut t, &format!("\n… und {} weitere.", durchgefallen.len() - 200));
            }
        }
    }
    t
}
