//! Kleines Kommandozeilen-Werkzeug zum Ausprobieren. Die DAW benutzt später direkt die
//! Bibliothek; die Befehle hier entsprechen den Knöpfen der geplanten Oberfläche.

mod demo;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use projektstand::sicherung::{alle_sichern, ziel_einrichten};
use projektstand::text::groesse;
use projektstand::vergleich::als_text;
use projektstand::{Fehler, Projekt, ProjektBearbeiten, Projektspeicher, SpurArt, SpurBearbeiten};

const HILFE: &str = "\
projektstand – Versionen, Varianten und Sicherung für Musikprojekte

Projekt
  neu <ordner> [--titel T] [--tempo 120]     neues Projekt anlegen
  status <ordner>                            Überblick: Variante, letzte Version, Sicherung
  sample-uebernehmen <ordner> <datei> --spur <name> [--takt 1] [--laenge 4]
                                             Sample ins Projekt holen und als Clip einfügen
                                             (Takt ab 1, Länge in Takten)
  speichern <ordner> [--name \"Mixdown 1\"]    aktuellen Stand (projekt.json) als Version speichern

Versionen
  verlauf <ordner> [--variante V]            Zeitleiste (neueste zuerst)
  vergleichen <ordner> <alt> [<neu>]         Unterschiede in Klartext (ohne <neu>: mit aktuellem Stand)
  wiederherstellen <ordner> <version>        alten Stand zurückholen (als neue Version)
  spur-suchen <ordner> <spur>                in welchen Versionen gibt es diese Spur?
  spur-zurueckholen <ordner> <version> <spur>  eine Spur aus einer alten Version zurückholen

Varianten
  varianten <ordner>                         alle Varianten anzeigen
  variante-anlegen <ordner> <name> [--von <version>]
  variante-wechseln <ordner> <name>

Sicherheit
  pruefen <ordner> [--schnell]               Ist alles gesichert? (Prüfsummen aller Versionen)
  ziel-einrichten <ordner>                   Ordner/Platte als Sicherungsziel markieren
  sichern <ordner> <ziel> [--gruendlich]     Projekt auf die Sicherungsplatte spiegeln
  alle-sichern <projekte-ordner> <ziel>      alle Projekte eines Ordners sichern (für Timer)
  reparieren <ordner> <sicherungskopie>      beschädigte Teile aus der Sicherung zurückholen

  demo [<arbeitsordner>]                     ganzes Szenario vorführen

Rückgabewerte: 0 = in Ordnung, 1 = Fehler, 2 = Sicherungsplatte nicht angeschlossen,
               3 = Prüfung hat Probleme gefunden
";

struct Argumente {
    frei: Vec<String>,
    optionen: Vec<(String, Option<String>)>,
}

impl Argumente {
    fn lesen(args: Vec<String>) -> Self {
        let schalter = ["--schnell", "--gruendlich"];
        let mut frei = Vec::new();
        let mut optionen = Vec::new();
        let mut it = args.into_iter();
        while let Some(a) = it.next() {
            if a.starts_with("--") {
                if schalter.contains(&a.as_str()) {
                    optionen.push((a, None));
                } else {
                    let w = it.next();
                    optionen.push((a, w));
                }
            } else {
                frei.push(a);
            }
        }
        Argumente { frei, optionen }
    }

    fn frei(&self, i: usize, was: &str) -> Result<&str, String> {
        self.frei
            .get(i)
            .map(String::as_str)
            .ok_or_else(|| format!("Es fehlt: {was}  (‚projektstand hilfe‘ zeigt alle Befehle)"))
    }

    fn option(&self, name: &str) -> Option<&str> {
        self.optionen
            .iter()
            .find(|(n, _)| n == name)
            .and_then(|(_, w)| w.as_deref())
    }

    fn schalter(&self, name: &str) -> bool {
        self.optionen.iter().any(|(n, _)| n == name)
    }

    fn zahl<T: std::str::FromStr>(&self, wert: &str, was: &str) -> Result<T, String> {
        wert.trim()
            .trim_start_matches("Version")
            .trim()
            .replace(',', ".")
            .parse()
            .map_err(|_| format!("‚{wert}‘ ist keine gültige Angabe für {was}"))
    }
}

enum Abbruch {
    Text(String),
    Fehler(Fehler),
    PruefungFehlgeschlagen,
}

impl From<Fehler> for Abbruch {
    fn from(f: Fehler) -> Self {
        Abbruch::Fehler(f)
    }
}
impl From<String> for Abbruch {
    fn from(s: String) -> Self {
        Abbruch::Text(s)
    }
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.is_empty() {
        print!("{HILFE}");
        return ExitCode::SUCCESS;
    }
    let befehl = args.remove(0);
    match ausfuehren(&befehl, Argumente::lesen(args)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Abbruch::Text(t)) => {
            eprintln!("Fehler: {t}");
            ExitCode::from(1)
        }
        Err(Abbruch::Fehler(f @ Fehler::KeinSicherungsziel(_))) => {
            eprintln!("⚠ {f}");
            eprintln!(
                "  Bitte die Sicherungsplatte anschließen. Beim nächsten Mal wird nachgeholt, was fehlt."
            );
            ExitCode::from(2)
        }
        Err(Abbruch::Fehler(f)) => {
            eprintln!("Fehler: {f}");
            ExitCode::from(1)
        }
        Err(Abbruch::PruefungFehlgeschlagen) => ExitCode::from(3),
    }
}

fn oeffnen(a: &Argumente) -> Result<Projektspeicher, Abbruch> {
    Ok(Projektspeicher::oeffnen(Path::new(
        a.frei(0, "der Projektordner")?,
    ))?)
}

fn ausfuehren(befehl: &str, a: Argumente) -> Result<(), Abbruch> {
    match befehl {
        "hilfe" | "--help" | "-h" => print!("{HILFE}"),
        "neu" => {
            let ordner = PathBuf::from(a.frei(0, "der Projektordner")?);
            let titel = a.option("--titel").map(String::from).unwrap_or_else(|| {
                ordner
                    .file_name()
                    .map(|n| n.to_string_lossy().to_string())
                    .unwrap_or_else(|| "Neues Projekt".into())
            });
            let tempo = match a.option("--tempo") {
                Some(t) => a.zahl(t, "das Tempo")?,
                None => 120.0,
            };
            Projektspeicher::anlegen(&ordner, &Projekt::neu(&titel, tempo))?;
            println!("Projekt „{titel}“ angelegt in {}", ordner.display());
        }
        "status" => print!("{}", status(&oeffnen(&a)?)?),
        "sample-uebernehmen" => {
            let s = oeffnen(&a)?;
            let datei = PathBuf::from(a.frei(1, "die Sample-Datei")?);
            let spurname = a
                .option("--spur")
                .ok_or("Es fehlt: --spur <name>".to_string())?;
            let takt: f64 = match a.option("--takt") {
                Some(t) => a.zahl(t, "den Takt")?,
                None => 1.0,
            };
            let laenge = match a.option("--laenge") {
                Some(t) => a.zahl(t, "die Länge")?,
                None => 4.0,
            };
            let (verweis, neu) = s.sample_uebernehmen_mit_info(&datei)?;
            let mut p = s.arbeitsstand()?;
            if p.spur_nach_name(spurname).is_none() {
                p.spur_hinzufuegen(spurname, SpurArt::Audio);
            }
            // Takt und Länge über die Zeitkarte (stimmt auch nach Taktartwechseln, OSY-23)
            let (anfang, spt) = {
                use osynth_modell::Takte;
                let t = p.zeitkarte().takt(takt.floor() as i64);
                (t.anfang + (takt - takt.floor()) * t.laenge(), t.laenge())
            };
            p.spur_nach_name_mut(spurname)
                .expect("gerade angelegt")
                .audioclip_hinzufuegen(verweis.clone(), anfang, laenge * spt);
            s.arbeitsstand_schreiben(&p)?;
            println!("{}", sample_text(&verweis.datei, verweis.bytes, neu));
            println!("Clip auf ‚{spurname}‘ eingefügt (noch nicht gespeichert)");
        }
        "speichern" => {
            let s = oeffnen(&a)?;
            let p = s.arbeitsstand()?;
            println!("{}", s.speichern(&p, a.option("--name"))?.text());
        }
        "verlauf" => {
            let s = oeffnen(&a)?;
            let name = match a.option("--variante") {
                Some(v) => v.to_string(),
                None => s.aktive_variante()?.name,
            };
            print!("{}", zeitleiste(&s, &name)?);
        }
        "vergleichen" => {
            let s = oeffnen(&a)?;
            let alt: u32 = a.zahl(a.frei(1, "die erste Version")?, "eine Version")?;
            match a.frei.get(2) {
                Some(neu) => {
                    let neu: u32 = a.zahl(neu, "eine Version")?;
                    println!("Von Version {alt} zu Version {neu}:");
                    println!("{}", als_text(&s.vergleichen(alt, neu)?));
                }
                None => {
                    println!("Von Version {alt} zum aktuellen Stand:");
                    let jetzt = s.arbeitsstand()?;
                    println!(
                        "{}",
                        als_text(&projektstand::vergleiche(&s.version_laden(alt)?, &jetzt))
                    );
                }
            }
        }
        "wiederherstellen" => {
            let s = oeffnen(&a)?;
            let n: u32 = a.zahl(a.frei(1, "die Version")?, "eine Version")?;
            let vorher = s.letzte_version()?.map(|v| v.nummer);
            let r = s.wiederherstellen(n)?;
            println!("{}", wiederherstellen_text(n, &r));
            if let (Some(v), Some(neu)) = (vorher, r.version())
                && v != neu
            {
                println!("Version {v} und alles davor bleiben erhalten.");
            }
        }
        "spur-suchen" => {
            let s = oeffnen(&a)?;
            let spur = a.frei(1, "der Spurname")?;
            println!("{}", spur_suchen_text(&s, spur)?);
        }
        "spur-zurueckholen" => {
            let s = oeffnen(&a)?;
            let n: u32 = a.zahl(a.frei(1, "die Version")?, "eine Version")?;
            let spur = a.frei(2, "der Spurname")?;
            let r = s.spur_zurueckholen(n, spur)?;
            match r {
                projektstand::Speicherergebnis::NeueVersion(v) => {
                    println!("Spur ‚{spur}‘ aus Version {n} zurückgeholt → Version {v}")
                }
                _ => println!("Spur ‚{spur}‘ ist schon genau so im aktuellen Stand"),
            }
        }
        "varianten" => print!("{}", varianten_text(&oeffnen(&a)?)?),
        "variante-anlegen" => {
            let s = oeffnen(&a)?;
            let name = a.frei(1, "der Name der Variante")?;
            let von = match a.option("--von") {
                Some(v) => Some(a.zahl(v, "eine Version")?),
                None => None,
            };
            s.variante_anlegen(name, von)?;
            let v = s.aktive_variante()?;
            println!(
                "Variante „{name}“ von Version {} angelegt – du arbeitest jetzt in „{name}“",
                v.abgezweigt_von.unwrap_or(0)
            );
        }
        "variante-wechseln" => {
            let s = oeffnen(&a)?;
            let name = a.frei(1, "der Name der Variante")?;
            s.variante_wechseln(name)?;
            let v = s.aktive_variante()?;
            match v.spitze {
                Some(n) => println!("Gewechselt zu „{name}“ (Stand von Version {n})"),
                None => println!("Gewechselt zu „{name}“"),
            }
        }
        "pruefen" => {
            let s = oeffnen(&a)?;
            let b = s.pruefen(!a.schalter("--schnell"))?;
            print!("{b}");
            if !b.alles_gesichert() {
                println!(
                    "  Tipp: ‚projektstand reparieren <projekt> <sicherung>‘ holt beschädigte Teile aus der Sicherung zurück."
                );
                return Err(Abbruch::PruefungFehlgeschlagen);
            }
        }
        "reparieren" => {
            let s = oeffnen(&a)?;
            let quelle = Projektspeicher::oeffnen(Path::new(
                a.frei(1, "die Sicherungskopie des Projekts")?,
            ))?;
            print!("{}", s.reparieren(&quelle)?);
            let b = s.pruefen(true)?;
            print!("{b}");
            if !b.alles_gesichert() {
                return Err(Abbruch::PruefungFehlgeschlagen);
            }
        }
        "ziel-einrichten" => {
            let ordner = PathBuf::from(a.frei(0, "der Ordner auf der Sicherungsplatte")?);
            ziel_einrichten(&ordner)?;
            println!("‚{}‘ ist jetzt ein Sicherungsziel", ordner.display());
        }
        "sichern" => {
            let s = oeffnen(&a)?;
            let ziel = PathBuf::from(a.frei(1, "das Sicherungsziel")?);
            let b = s.sichern(&ziel, a.schalter("--gruendlich"))?;
            print!("{b}");
            if !b.erfolgreich() {
                return Err(Abbruch::PruefungFehlgeschlagen);
            }
        }
        "alle-sichern" => {
            let projekte = PathBuf::from(a.frei(0, "der Ordner mit den Projekten")?);
            let ziel = PathBuf::from(a.frei(1, "das Sicherungsziel")?);
            let mut alles_ok = true;
            for (p, r) in alle_sichern(&projekte, &ziel)? {
                let name = p.file_name().unwrap_or_default().to_string_lossy();
                match r {
                    Ok(b) => {
                        alles_ok &= b.erfolgreich();
                        println!(
                            "{} {name}: {} neu ({})",
                            if b.erfolgreich() { "✓" } else { "✗" },
                            b.neue_objekte,
                            groesse(b.neue_bytes)
                        );
                    }
                    Err(e) => {
                        alles_ok = false;
                        println!("✗ {name}: {e}");
                    }
                }
            }
            if !alles_ok {
                return Err(Abbruch::PruefungFehlgeschlagen);
            }
        }
        "demo" => {
            let ordner = a
                .frei
                .first()
                .map(PathBuf::from)
                .unwrap_or_else(|| "target/projektstand-demo".into());
            demo::vorfuehren(&ordner)?;
        }
        andere => {
            return Err(Abbruch::Text(format!(
                "Unbekannter Befehl ‚{andere}‘ – ‚projektstand hilfe‘ zeigt alle Befehle"
            )));
        }
    }
    Ok(())
}

// ---------- Textbausteine (auch von der Demo benutzt) ----------

pub(crate) fn sample_text(datei: &str, bytes: u64, neu: bool) -> String {
    if neu {
        format!(
            "Sample ‚{datei}‘ ins Projekt übernommen ({})",
            groesse(bytes)
        )
    } else {
        format!(
            "Sample ‚{datei}‘: gleicher Inhalt liegt schon im Projekt – kein zusätzlicher Platz"
        )
    }
}

pub(crate) fn wiederherstellen_text(n: u32, r: &projektstand::Speicherergebnis) -> String {
    match r {
        projektstand::Speicherergebnis::NeueVersion(v) => {
            format!("Stand von Version {n} wiederhergestellt → als Version {v} gespeichert")
        }
        _ => format!("Der aktuelle Stand entspricht schon Version {n} – nichts zu tun"),
    }
}

pub(crate) fn zeitleiste(s: &Projektspeicher, variante: &str) -> Result<String, Abbruch> {
    let aktiv = s.aktive_variante()?.name;
    let versionen = s.zeitleiste(variante)?;
    let mut t = format!(
        "Zeitleiste „{variante}“{}, neueste zuerst:\n",
        if aktiv == variante { " (aktiv)" } else { "" }
    );
    if versionen.is_empty() {
        t.push_str("  (noch keine Version gespeichert)\n");
    }
    for v in versionen {
        let herkunft = if v.variante != variante {
            format!("  · aus „{}“", v.variante)
        } else {
            String::new()
        };
        t.push_str(&format!("  {}{herkunft}\n", v.zeile()));
    }
    Ok(t)
}

pub(crate) fn varianten_text(s: &Projektspeicher) -> Result<String, Abbruch> {
    let aktiv = s.aktive_variante()?.name;
    let mut t = String::from("Varianten:\n");
    for v in s.varianten()? {
        let marke = if v.name == aktiv { "▶" } else { " " };
        let spitze = v
            .spitze
            .map(|n| format!("neueste: Version {n}"))
            .unwrap_or_else(|| "noch nicht gespeichert".into());
        let ab = v
            .abgezweigt_von
            .map(|n| format!(", abgezweigt von Version {n}"))
            .unwrap_or_default();
        t.push_str(&format!("  {marke} {:<14} {spitze}{ab}\n", v.name));
    }
    Ok(t)
}

pub(crate) fn spur_suchen_text(s: &Projektspeicher, spur: &str) -> Result<String, Abbruch> {
    let treffer = s.spur_suchen(spur)?;
    if treffer.is_empty() {
        return Ok(format!("Eine Spur ‚{spur}‘ gibt es in keiner Version"));
    }
    let nummern = projektstand::text::nummernliste(treffer.iter().map(|v| v.nummer));
    let jetzt = s.arbeitsstand()?;
    let da = if jetzt
        .spuren
        .iter()
        .any(|x| x.name.eq_ignore_ascii_case(spur))
    {
        "Im aktuellen Stand ist sie da."
    } else {
        "Im aktuellen Stand fehlt sie – mit ‚spur-zurueckholen‘ holst du sie zurück."
    };
    Ok(format!(
        "Spur ‚{spur}‘ gibt es in {} {nummern}. {da}",
        if treffer.len() == 1 {
            "Version"
        } else {
            "den Versionen"
        }
    ))
}

pub(crate) fn status(s: &Projektspeicher) -> Result<String, Abbruch> {
    let p = s.arbeitsstand()?;
    let v = s.aktive_variante()?;
    let mut t = format!("Projekt „{}“ – Variante „{}“\n", p.titel, v.name);
    if let Some(i) = s.gesperrt_von() {
        t.push_str(&format!(
            "  Gerade geöffnet in „{}“ (Prozess {}, seit {}) – speichern geht nur dort\n",
            i.programm,
            i.prozess,
            projektstand::text::zeit(&i.seit)
        ));
    }
    match s.letzte_version()? {
        Some(l) => t.push_str(&format!("  Letzte Version: {}\n", l.zeile())),
        None => t.push_str("  Noch keine Version gespeichert\n"),
    }
    let offen = s.ungesicherte_aenderungen()?;
    if offen.is_empty() {
        t.push_str("  Keine ungespeicherten Änderungen\n");
    } else {
        t.push_str(&format!(
            "  {}:\n",
            projektstand::text::anzahl(
                offen.len(),
                "ungespeicherte Änderung",
                "ungespeicherte Änderungen"
            )
        ));
        for a in offen {
            t.push_str(&format!("    • {a}\n"));
        }
    }
    t.push_str(&format!("  {}\n", s.sicherungsstatus()));
    Ok(t)
}
