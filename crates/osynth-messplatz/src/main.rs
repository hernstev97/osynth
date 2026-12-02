//! `osynth-messplatz`: Kommandozeile des Messplatzes (OSY-63).
use osynth_messplatz::kandidat::oeffnen;
use osynth_messplatz::messreihe::{self, KandidatAngabe, MessAngabe, Messreihe, Schritt};
use osynth_messplatz::{ausgabe, messung, pruefreihe};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HILFE: &str = "osynth-messplatz – misst Plugins und eigene Geräte offline (ersetzt Plugin Doctor)

Aufruf:
  osynth-messplatz parameter <kandidat> [--rate 48000]
      Parameter des Kandidaten auflisten (ID, Name, Wert, Anzeige).

  osynth-messplatz messen <art> --kandidat <kandidat> --aus <ordner> [Optionen]
      Eine Messung. <art>: frequenzgang | sweep | harmonische | kennlinie | sprung
      --rate 48000  --block 512  --name <name>  --rohdaten (WAV behalten)  --leistung (CPU dazu)
      --zustand <datei>            gespeicherten Plugin-Zustand laden
      --setze '<p>=<anzeige>'      Parameter nach Anzeige setzen, z. B. --setze 'Band 1 Gain=+6 dB'
      --normiert '<p>=<0…1>'       Parameter normiert setzen; <p> ist ID oder genauer Name
      frequenzgang: --laenge 2 (Sekunden)
      harmonische:  --frequenzen 100,1000,5000  --pegel -20,-10,0
      kennlinie:    --von -60 --bis 0 --schritt 1 --einschwingen 1.0 [--fenster 0.1] [--periode 48]
      sprung:       --pegel -40,-6,-40  --dauer 0.2,1,2 [--periode 48]

  osynth-messplatz leistung --kandidat <kandidat> [--rate 48000] [--block 512] [--aus <ordner>]
      CPU-Last je Block (schwankt von Lauf zu Lauf).

  osynth-messplatz vergleichen <ordner A> <ordner B> --aus <ordner>
      Zwei Messungen derselben Art übereinanderlegen, Abweichung B − A.

  osynth-messplatz reihe <datei.json> [--nur <teil des fallnamens>]
      Messreihe aus einer Datei: viele Fälle, mehrere Kandidaten, Vergleich je Fall.

  osynth-messplatz pruefreihe --aus <ordner> [--schnell] [--einmal] [--ohne-python]
                              [--bericht docs/messplatz-pruefung.md] [--stand <text>] [--jobs 8]
                              [--anmerkung <datei.md>]   (Text, der in den Bericht übernommen wird)
      Abnahme mit Prüfgeräten bekannter Antwort. Ohne --einmal laufen zwei Läufe und werden
      Byte für Byte verglichen. Der Ordner wird geleert.

Kandidaten:
  clap:<pfad>[#<plugin-id>]    vst3:<pfad>[#<klassen-id>]    echo[:<µs>]
  eigen:kanal-eq    eigen:kompressor    eigen:multiband    referenz:<json>
";

struct Args {
    frei: Vec<String>,
    opt: Vec<(String, Option<String>)>,
}

const SCHALTER: [&str; 6] = ["--rohdaten", "--leistung", "--schnell", "--einmal", "--ohne-python", "--hilfe"];

impl Args {
    fn lesen(roh: &[String]) -> Result<Args, String> {
        let mut a = Args { frei: Vec::new(), opt: Vec::new() };
        let mut i = 0;
        while i < roh.len() {
            let x = &roh[i];
            if x.starts_with("--") {
                if SCHALTER.contains(&x.as_str()) {
                    a.opt.push((x.clone(), None));
                } else {
                    let w = roh.get(i + 1).ok_or_else(|| format!("{x} braucht einen Wert"))?;
                    a.opt.push((x.clone(), Some(w.clone())));
                    i += 1;
                }
            } else {
                a.frei.push(x.clone());
            }
            i += 1;
        }
        Ok(a)
    }
    fn wert(&self, name: &str) -> Option<&str> {
        self.opt.iter().rev().find(|(n, _)| n == name).and_then(|(_, w)| w.as_deref())
    }
    fn hat(&self, name: &str) -> bool {
        self.opt.iter().any(|(n, _)| n == name)
    }
    fn zahl<T: std::str::FromStr>(&self, name: &str, vorgabe: T) -> Result<T, String> {
        match self.wert(name) {
            Some(w) => w.parse().map_err(|_| format!("{name}: „{w}“ ist keine gültige Zahl")),
            None => Ok(vorgabe),
        }
    }
    fn pflicht(&self, name: &str) -> Result<&str, String> {
        self.wert(name).ok_or_else(|| format!("{name} fehlt"))
    }
    fn liste(&self, name: &str) -> Result<Vec<f64>, String> {
        self.pflicht(name)?.split(',').map(|s| s.trim().parse::<f64>().map_err(|_| format!("{name}: „{s}“ ist keine Zahl"))).collect()
    }
}

fn schritte(a: &Args) -> Result<Vec<Schritt>, String> {
    // Reihenfolge wie auf der Kommandozeile
    let mut v = Vec::new();
    for (name, wert) in &a.opt {
        let (Some(w), true) = (wert, name == "--setze" || name == "--normiert") else { continue };
        let (p, rest) = w.split_once('=').ok_or_else(|| format!("{name} '{w}': Form ist <parameter>=<wert>"))?;
        let p = serde_json::Value::String(p.trim().to_string());
        if name == "--setze" {
            v.push(Schritt { p, text: Some(serde_json::Value::String(rest.trim().to_string())), normiert: None });
        } else {
            let n: f64 = rest.trim().parse().map_err(|_| format!("--normiert '{w}': Zahl erwartet"))?;
            v.push(Schritt { p, text: None, normiert: Some(n) });
        }
    }
    Ok(v)
}

fn mess_angabe(art: &str, a: &Args) -> Result<MessAngabe, String> {
    let periode = match a.wert("--periode") {
        Some(_) => Some(a.zahl("--periode", 48usize)?),
        None => None,
    };
    Ok(match art {
        "frequenzgang" => MessAngabe::Frequenzgang { laenge_s: Some(a.zahl("--laenge", 2.0)?), hoehe: None },
        "sweep" => MessAngabe::Sweep { amplitude: None },
        "harmonische" => MessAngabe::Harmonische { frequenzen_hz: a.liste("--frequenzen")?, pegel_dbfs: a.liste("--pegel")? },
        "kennlinie" => MessAngabe::Kennlinie {
            periode,
            von_dbfs: a.zahl("--von", -60.0)?,
            bis_dbfs: a.zahl("--bis", 0.0)?,
            schritt_db: a.zahl("--schritt", 1.0)?,
            einschwingen_s: a.zahl("--einschwingen", 1.0)?,
            fenster_s: Some(a.zahl("--fenster", 0.1)?),
        },
        "sprung" => {
            let (pegel, dauer) = (a.liste("--pegel")?, a.liste("--dauer")?);
            if pegel.len() != dauer.len() || pegel.len() < 2 {
                return Err("sprung: --pegel und --dauer brauchen gleich viele Werte, mindestens zwei".into());
            }
            MessAngabe::Sprung { periode, pegel_dbfs: pegel, dauer_s: dauer }
        }
        andere => return Err(format!("unbekannte Art „{andere}“ (frequenzgang, sweep, harmonische, kennlinie, sprung)")),
    })
}

fn kandidat_angabe(a: &Args) -> Result<KandidatAngabe, String> {
    Ok(KandidatAngabe { spec: a.pflicht("--kandidat")?.to_string(), zustand: a.wert("--zustand").map(PathBuf::from), grundeinstellung: schritte(a)?, halten: false })
}

fn cmd_parameter(a: &Args) -> Result<(), String> {
    let spec = a.frei.get(1).ok_or("Kandidat fehlt")?;
    let mut k = oeffnen(spec, a.zahl("--rate", 48_000u32)?, 512)?;
    println!("Latenz: {} Samples", k.latenz());
    println!("{:>10}  {:<40} {:>9} {:>9} {:>6}  Anzeige", "ID", "Name", "Wert", "Standard", "Stufen");
    for p in k.parameter()? {
        println!("{:>10}  {:<40} {:>9.6} {:>9.6} {:>6}  {}", p.id, p.name, p.wert, p.standard, p.stufen, p.text);
    }
    Ok(())
}

fn leistung_zeigen(l: &osynth_messplatz::ergebnis::Leistung) {
    println!(
        "CPU je Block ({} Samples bei {} Hz, {} Blöcke): Median {:.1} µs ({:.2} %), 99 % {:.1} µs ({:.2} %), Maximum {:.1} µs ({:.2} %)",
        l.blockgroesse,
        l.abtastrate,
        l.bloecke,
        l.median_ns / 1000.0,
        l.last_median_prozent,
        l.p99_ns / 1000.0,
        l.last_p99_prozent,
        l.max_ns / 1000.0,
        l.last_max_prozent
    );
}

fn cmd_messen(a: &Args) -> Result<(), String> {
    let art = a.frei.get(1).ok_or("Art der Messung fehlt")?;
    let angabe = kandidat_angabe(a)?;
    let aus = PathBuf::from(a.pflicht("--aus")?);
    let (fs, block) = (a.zahl("--rate", 48_000u32)?, a.zahl("--block", 512usize)?);
    let plan = mess_angabe(art, a)?.plan(fs);
    let name = a.wert("--name").map(str::to_string).unwrap_or_else(|| aus.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| art.to_string()));
    let m = messreihe::messen(&angabe, None, fs, block, &name, plan, &aus, a.hat("--rohdaten"))?;
    println!("{}: {} gemessen, Latenz {} Samples. Bericht: {}", m.fall.kandidat.name, m.ergebnis.art(), m.fall.latenz_gemeldet, aus.join("bericht.md").display());
    if a.hat("--leistung") {
        let mut k = oeffnen(&angabe.spec, fs, block)?;
        if let Some(z) = &angabe.zustand {
            k.zustand_setzen(&std::fs::read(z).map_err(|e| format!("{}: {e}", z.display()))?)?;
        }
        messreihe::einstellen(k.as_mut(), &angabe.grundeinstellung)?;
        let l = messung::leistung(k.as_mut())?;
        ausgabe::leistung_schreiben(&aus, &l)?;
        leistung_zeigen(&l);
    }
    Ok(())
}

fn cmd_leistung(a: &Args) -> Result<(), String> {
    let angabe = kandidat_angabe(a)?;
    let mut k = oeffnen(&angabe.spec, a.zahl("--rate", 48_000u32)?, a.zahl("--block", 512usize)?)?;
    if let Some(z) = &angabe.zustand {
        k.zustand_setzen(&std::fs::read(z).map_err(|e| format!("{}: {e}", z.display()))?)?;
    }
    messreihe::einstellen(k.as_mut(), &angabe.grundeinstellung)?;
    let l = messung::leistung(k.as_mut())?;
    leistung_zeigen(&l);
    if let Some(aus) = a.wert("--aus") {
        std::fs::create_dir_all(aus).map_err(|e| e.to_string())?;
        ausgabe::leistung_schreiben(Path::new(aus), &l)?;
    }
    Ok(())
}

fn cmd_vergleichen(a: &Args) -> Result<(), String> {
    let (Some(x), Some(y)) = (a.frei.get(1), a.frei.get(2)) else { return Err("zwei Ordner erwartet".into()) };
    let (da, db) = (ausgabe::messdatei_lesen(Path::new(x))?, ausgabe::messdatei_lesen(Path::new(y))?);
    let aus = PathBuf::from(a.pflicht("--aus")?);
    let v = ausgabe::vergleich_schreiben(&aus, &da, &db)?;
    println!("{} gegen {} ({}):", v.name_b, v.name_a, v.art);
    for k in &v.kennzahlen {
        println!("  {:<50} {:>12.6} {} {}", k.name, k.wert, k.einheit, if k.bei.is_empty() { String::new() } else { format!("bei {}", k.bei) });
    }
    println!("Bericht: {}", aus.join("vergleich.md").display());
    Ok(())
}

fn cmd_reihe(a: &Args) -> Result<bool, String> {
    let datei = a.frei.get(1).ok_or("Datei der Messreihe fehlt")?;
    let text = std::fs::read_to_string(datei).map_err(|e| format!("{datei}: {e}"))?;
    let reihe: Messreihe = serde_json::from_str(&text).map_err(|e| format!("{datei}: {e}"))?;
    let zeilen = messreihe::laufen(&reihe, a.wert("--nur"))?;
    let titel = if reihe.titel.is_empty() { "Messreihe".to_string() } else { reihe.titel.clone() };
    if a.wert("--nur").is_none() {
        ausgabe::uebersicht_schreiben(&reihe.aus, &titel, &reihe.einleitung)?;
    }
    let fehler = zeilen.iter().filter(|z| z.fehler.is_some()).count();
    println!("{} Fälle, {} mit Fehler. Übersicht: {}", zeilen.len(), fehler, reihe.aus.join("uebersicht.md").display());
    Ok(fehler == 0)
}

fn repo_wurzel() -> PathBuf {
    // target/<profil>/osynth-messplatz → Wurzel ist drei Ebenen darüber
    std::env::current_exe().ok().and_then(|p| p.ancestors().nth(3).map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."))
}

fn cmd_pruefreihe(a: &Args) -> Result<bool, String> {
    let wurzel = repo_wurzel();
    let exe_ordner = std::env::current_exe().map_err(|e| e.to_string())?.parent().map(Path::to_path_buf).unwrap_or_default();
    let pruefplugin = a.wert("--pruefplugin").map(PathBuf::from).unwrap_or_else(|| exe_ordner.join("libosynth_messplatz_pruefplugin.so"));
    if !pruefplugin.is_file() {
        return Err(format!("Prüf-Plugin fehlt: {} (bauen mit cargo build --release -p osynth-messplatz-pruefplugin)", pruefplugin.display()));
    }
    let python = if a.hat("--ohne-python") {
        None
    } else {
        let venv = wurzel.join("tools/messplatz-gegenprobe/.venv/bin/python");
        let skript = wurzel.join("tools/messplatz-gegenprobe/gegenprobe.py");
        if !venv.is_file() || !skript.is_file() {
            return Err(format!("Python-Gegenprobe fehlt ({}). Einrichten mit tools/messplatz-gegenprobe/einrichten.sh oder --ohne-python angeben.", venv.display()));
        }
        Some((venv, skript))
    };
    let opt = pruefreihe::Optionen { aus: PathBuf::from(a.pflicht("--aus")?), pruefplugin, schnell: a.hat("--schnell"), python, jobs: a.zahl("--jobs", 8usize)? };
    let stand = a.wert("--stand").unwrap_or("ohne Datum");
    let (lauf, bit) = if a.hat("--einmal") {
        (pruefreihe::laufen(&opt)?, None)
    } else {
        let (l1, l2, bit) = pruefreihe::zweimal(&opt)?;
        if !l2.bestanden() {
            eprintln!("Achtung: der zweite Lauf hat Prüfungen nicht bestanden, die der erste bestand.");
        }
        (l1, Some(bit))
    };
    let anmerkung = match a.wert("--anmerkung") {
        Some(datei) => std::fs::read_to_string(datei).map_err(|e| format!("{datei}: {e}"))?,
        None => String::new(),
    };
    let text = pruefreihe::bericht(&lauf, bit.as_ref(), stand, opt.schnell, &anmerkung);
    let ziel = a.wert("--bericht").map(PathBuf::from).unwrap_or_else(|| opt.aus.join("pruefung.md"));
    std::fs::write(&ziel, &text).map_err(|e| format!("{}: {e}", ziel.display()))?;
    std::fs::write(opt.aus.join("pruefungen.json"), serde_json::to_string(&lauf).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let nicht = lauf.pruefungen.iter().filter(|p| !p.bestanden).count();
    println!(
        "Prüfreihe: {} Fälle, {} Prüfungen, {} nicht bestanden, {} Fälle liefen nicht. {}. Bericht: {}",
        lauf.faelle,
        lauf.pruefungen.len(),
        nicht,
        lauf.fehler.len(),
        if lauf.bestanden() { "BESTANDEN" } else { "NICHT BESTANDEN" },
        ziel.display()
    );
    Ok(lauf.bestanden())
}

fn main() -> ExitCode {
    let roh: Vec<String> = std::env::args().skip(1).collect();
    let a = match Args::lesen(&roh) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("Fehler: {e}");
            return ExitCode::from(2);
        }
    };
    if a.frei.is_empty() || a.hat("--hilfe") {
        print!("{HILFE}");
        return ExitCode::from(if a.frei.is_empty() && !a.hat("--hilfe") { 2 } else { 0 });
    }
    let ergebnis = match a.frei[0].as_str() {
        "parameter" => cmd_parameter(&a).map(|_| true),
        "messen" => cmd_messen(&a).map(|_| true),
        "leistung" => cmd_leistung(&a).map(|_| true),
        "vergleichen" => cmd_vergleichen(&a).map(|_| true),
        "reihe" => cmd_reihe(&a),
        "pruefreihe" => cmd_pruefreihe(&a),
        andere => Err(format!("unbekannter Befehl „{andere}“ (--hilfe zeigt die Befehle)")),
    };
    match ergebnis {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(e) => {
            eprintln!("Fehler: {e}");
            ExitCode::from(2)
        }
    }
}
