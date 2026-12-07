//! `osynth-messplatz`: Kommandozeile des Messplatzes (OSY-63).
use osynth_messplatz::kandidat::oeffnen;
use osynth_messplatz::messreihe::{self, KandidatAngabe, MessAngabe, Messreihe, QuellAngabe, Schritt};
use osynth_messplatz::{abnahme, ausgabe, messung, pruefreihe};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const HILFE: &str = "osynth-messplatz – misst Plugins und eigene Geräte offline (ersetzt Plugin Doctor)

Aufruf:
  osynth-messplatz parameter <kandidat> [--rate 48000]
      Parameter des Kandidaten auflisten (ID, Name, Wert, Anzeige).

  osynth-messplatz messen <art> --kandidat <kandidat> --aus <ordner> [Optionen]
      Eine Messung. <art>: frequenzgang | sweep | harmonische | kennlinie | sprung |
                           band | vorecho | spitzen | lautheit | aliasprofil | zweiton | edc
      --rate 48000  --block 512  --name <name>  --rohdaten (WAV behalten)  --leistung (CPU dazu)
      --kanaele links|rechts|mitte|seite   Testsignal nur auf einen Kanal, gleich oder gegenphasig;
                                   beide Ausgänge werden einzeln ausgewertet (zweiter im Unterordner)
      --ausgaenge lr|ms            welches Paar: links/rechts oder Mitte/Seite
      --neutral                    Frequenzgang: Abweichung von 0 dB und der reinen Verzögerung
      --zustand <datei>            gespeicherten Plugin-Zustand laden
      --setze '<p>=<anzeige>'      Parameter nach Anzeige setzen, z. B. --setze 'Band 1 Gain=+6 dB'
      --normiert '<p>=<0…1>'       Parameter normiert setzen; <p> ist ID oder genauer Name
      frequenzgang: --laenge 2 (Sekunden)
      harmonische:  --frequenzen 100,1000,5000  --pegel -20,-10,0
      kennlinie:    --von -60 --bis 0 --schritt 1 --einschwingen 1.0 [--fenster 0.1] [--periode 48]
      sprung:       --pegel -40,-6,-40  --dauer 0.2,1,2 [--periode 48]
      band:         --f-mess 1000 [--pegel-mess -20] [--f-ausloeser 250] [--ziel haupt|sidechain]
                    [--ausloeser-kanal beide|links|rechts] --pegel -60,-10,-60 --dauer 0.3,1,2 [--fenster N]
      vorecho:      --laenge 2 (Sekunden)
      spitzen:      <quelle> [--deckel -1]
      lautheit:     <quelle> [--ziel -14 [--toleranz 1] [--deckel -1]]
        <quelle>:   --quelle sinus --frequenz 12000 [--phase 45] --pegel -6 --dauer 1
                    --quelle programm --dauer 30 [--pegel 0] [--saat 1]
                    --quelle rosa --dauer 10 [--pegel -20] [--saat 1]
                    --quelle wechsel --pegel -12
                    --stimulus <datei.wav>      (Mono oder Stereo, Abtastrate wie --rate)
      aliasprofil:  --pegel -12,0 [--frequenzen 1000,5000,…] [--fenster 16384]
      zweiton:      --f-a 18000 --f-b 19000 --pegel -6 [--fenster 65536]
      edc:          --laenge 4 (Sekunden; ISO-3382 T20/T30 + edc.png + spektrogramm.png)

  osynth-messplatz edc <kandidat> --aus <ordner> [--rate 48000] [--block 512] [--laenge 4]
      Kurzform für `messen edc` (Schroeder-EDC, T20/T30 breitbandig + Oktavbänder, PNGs).

  osynth-messplatz abnahme <kandidat> [--aus <ordner>] [--raten 44100,48000,96000] [--bloecke 64,256,512]
      Zentrales Sammel-Gate: prüft Stabilität (NaN/Inf/Denormals, Stille), DC-Offset (< −80 dBFS),
      HF-Aliasing/THD+N (5–15 kHz) + Sweep-Spektrogramm, Zipper-Noise + Spektrogramm sowie
      Latenz-/Phasen-Konsistenz. Exit-Code 0 bei bestandenem Gate, 1 bei Verstößen.
      Optionen: --dc-grenze -80  --alias-grenze -40  [--thdn-grenze dB]  --zipper-grenze -70
                --latenz-toleranz 4  --sweep-param <id|name>  --edc-laenge 2.5

  osynth-messplatz spektrogramm <datei.wav> --aus <bild.png> [--skala log|linear] [--fft 2048] [--sprung 512]
      2D-Spektrogramm-PNG (Magma-Farbskala, dBFS-Farbbalken) aus einer WAV-Datei.

  osynth-messplatz vergleichen-wav <ref.wav> <kandidat.wav> --aus <ordner> [--versatz N] [--max-versatz 4096]
      Sample-genaue Latenz-Ausrichtung + Multi-Resolution STFT Loss (64..2048) + Spektrogramme.

  osynth-messplatz summe <ordner Teil 1> <ordner Teil 2> … --aus <ordner> [--ganz <ordner>]
      Antworten mehrerer Frequenzgang-Messungen addieren (jede mit --rohdaten gemessen) und als
      eigene Messung auswerten; mit --ganz dazu der Vergleich Summe − ganzes Gerät.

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
  eigen:kanal-eq    eigen:kompressor    eigen:limiter    eigen:werkzeug    eigen:multiband
  eigen:sampler     eigen:clipper       eigen:transient  eigen:auf-ab      eigen:raumhall
  eigen:echo        eigen:chorus        eigen:flanger    eigen:phaser      eigen:l-faux
  eigen:analyse     eigen:modular
  referenz:<json>
";

struct Args {
    frei: Vec<String>,
    opt: Vec<(String, Option<String>)>,
}

const SCHALTER: [&str; 7] = ["--rohdaten", "--leistung", "--schnell", "--einmal", "--ohne-python", "--hilfe", "--neutral"];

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

/// Testsignal für `spitzen` und `lautheit` aus den Optionen.
fn quell_angabe(a: &Args) -> Result<QuellAngabe, String> {
    if let Some(datei) = a.wert("--stimulus") {
        return Ok(QuellAngabe::Datei { pfad: PathBuf::from(datei) });
    }
    Ok(match a.wert("--quelle") {
        Some("sinus") => QuellAngabe::Sinus { frequenz_hz: a.zahl("--frequenz", 1000.0)?, phase_grad: a.zahl("--phase", 0.0)?, pegel_dbfs: a.zahl("--pegel", -6.0)?, dauer_s: a.zahl("--dauer", 1.0)? },
        Some("programm") => QuellAngabe::Programm { dauer_s: a.zahl("--dauer", 30.0)?, pegel_db: a.zahl("--pegel", 0.0)?, saat: a.zahl("--saat", 1u64)? },
        Some("rosa") => QuellAngabe::Rosa { dauer_s: a.zahl("--dauer", 10.0)?, pegel_dbfs: a.zahl("--pegel", -20.0)?, saat: a.zahl("--saat", 1u64)? },
        Some("wechsel") => QuellAngabe::Wechsel { halb: None, pegel_dbfs: a.zahl("--pegel", -12.0)? },
        Some(andere) => return Err(format!("--quelle „{andere}“: erlaubt sind sinus, programm, rosa, wechsel (oder --stimulus <datei.wav>)")),
        None => return Err("Testsignal fehlt: --quelle sinus|programm|rosa|wechsel oder --stimulus <datei.wav>".into()),
    })
}

fn mess_angabe(art: &str, a: &Args) -> Result<MessAngabe, String> {
    let wahl = |name: &str| -> Result<Option<f64>, String> {
        match a.wert(name) {
            Some(w) => w.parse().map(Some).map_err(|_| format!("{name}: „{w}“ ist keine gültige Zahl")),
            None => Ok(None),
        }
    };
    let fenster = match a.wert("--fenster") {
        Some(_) if matches!(art, "band" | "aliasprofil" | "zweiton") => Some(a.zahl("--fenster", 0usize)?),
        _ => None,
    };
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
        "band" => MessAngabe::Band {
            f_mess_hz: a.zahl("--f-mess", 1000.0)?,
            pegel_mess_dbfs: wahl("--pegel-mess")?,
            f_ausloeser_hz: wahl("--f-ausloeser")?,
            ziel: a.wert("--ziel").map(str::to_string),
            kanal: a.wert("--ausloeser-kanal").map(str::to_string),
            pegel_dbfs: a.liste("--pegel")?,
            dauer_s: a.liste("--dauer")?,
            fenster,
        },
        "vorecho" => MessAngabe::Vorecho { laenge_s: Some(a.zahl("--laenge", 2.0)?), hoehe: None },
        "spitzen" => MessAngabe::Spitzen { quelle: quell_angabe(a)?, deckel_dbtp: wahl("--deckel")? },
        "lautheit" => MessAngabe::Lautheit { quelle: quell_angabe(a)?, ziel_lufs: wahl("--ziel")?, toleranz_lu: wahl("--toleranz")?, deckel_dbtp: wahl("--deckel")? },
        "aliasprofil" => MessAngabe::Aliasprofil { frequenzen_hz: if a.wert("--frequenzen").is_some() { Some(a.liste("--frequenzen")?) } else { None }, pegel_dbfs: a.liste("--pegel")?, fenster },
        "zweiton" => MessAngabe::Zweiton { f_a_hz: a.zahl("--f-a", 18_000.0)?, f_b_hz: a.zahl("--f-b", 19_000.0)?, pegel_dbfs: a.zahl("--pegel", -6.0)?, pegel_b_dbfs: wahl("--pegel-b")?, fenster },
        "edc" => MessAngabe::Edc { laenge_s: Some(a.zahl("--laenge", 4.0)?), hoehe: None },
        andere => return Err(format!("unbekannte Art „{andere}“ (frequenzgang, sweep, harmonische, kennlinie, sprung, band, vorecho, spitzen, lautheit, aliasprofil, zweiton, edc)")),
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
    let (plan, stimulus) = mess_angabe(art, a)?.vorbereiten(fs)?;
    let zusatz = messung::Zusatz { kanaele: messreihe::kanaele_lesen(a.wert("--kanaele"), a.wert("--ausgaenge"))?, stimulus, neutral: a.hat("--neutral") };
    let name = a.wert("--name").map(str::to_string).unwrap_or_else(|| aus.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| art.to_string()));
    let mut k = messreihe::kandidat_oeffnen(&angabe, fs, block)?;
    let g = messreihe::messen_voll(k.as_mut(), &angabe, &[], &name, plan, &zusatz, &aus, a.hat("--rohdaten"))?;
    drop(k);
    let m = g.erste;
    println!("{}: {} gemessen, Latenz {} Samples. Bericht: {}", m.fall.kandidat.name, m.ergebnis.art(), m.fall.latenz_gemeldet, aus.join("bericht.md").display());
    if let Some(z) = &g.zweite {
        let ausgang = z.fall.ausgang.clone().unwrap_or_default();
        println!("Zweiter Ausgang ({ausgang}): {}", aus.join(&ausgang).join("bericht.md").display());
    }
    if let Some(t) = m.ergebnis.tafel() {
        for satz in &t.saetze {
            if satz.contains("**") {
                println!("{}", satz.replace("**", ""));
            }
        }
    }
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
    let aus = PathBuf::from(a.pflicht("--aus")?);
    let v = ausgabe::vergleich_ordner_schreiben(Path::new(x), Path::new(y), &aus)?;
    println!("{} gegen {} ({}):", v.name_b, v.name_a, v.art);
    for k in &v.kennzahlen {
        println!("  {:<50} {:>12.6} {} {}", k.name, k.wert, k.einheit, if k.bei.is_empty() { String::new() } else { format!("bei {}", k.bei) });
    }
    if let Some(mr) = &v.mr_stft {
        println!("  {:<50} {:>12.6} (SC {:.6}, L1 {:.6}, Versatz {} Samples)", "MR-STFT Loss gesamt", mr.verlust_gesamt, mr.sc_mittel, mr.mag_l1_mittel, mr.versatz_samples);
    }
    println!("Bericht: {}", aus.join("vergleich.md").display());
    Ok(())
}

fn cmd_vergleichen_wav(a: &Args) -> Result<(), String> {
    let (Some(x), Some(y)) = (a.frei.get(1), a.frei.get(2)) else { return Err("zwei WAV-Dateien erwartet".into()) };
    let aus = PathBuf::from(a.pflicht("--aus")?);
    let versatz = match a.wert("--versatz") {
        Some(w) => Some(w.parse::<i64>().map_err(|_| format!("--versatz: „{w}“ ist keine ganze Zahl"))?),
        None => None,
    };
    let max_versatz = a.zahl("--max-versatz", 4096usize)?;
    let mr = ausgabe::vergleich_wav_schreiben(Path::new(x), Path::new(y), &aus, versatz, max_versatz)?;
    println!(
        "MR-STFT: gesamt {:.6} (SC {:.6}, Log-Mag-L1 {:.6}), Versatz {} Samples, {} Samples verglichen. Bericht: {}",
        mr.verlust_gesamt,
        mr.sc_mittel,
        mr.mag_l1_mittel,
        mr.versatz_samples,
        mr.verglichene_samples,
        aus.join("vergleich.md").display()
    );
    Ok(())
}

fn cmd_spektrogramm(a: &Args) -> Result<(), String> {
    let quelle = a.frei.get(1).ok_or("WAV-Datei fehlt")?;
    let aus = PathBuf::from(a.pflicht("--aus")?);
    let (stereo, fs, _) = osynth_messplatz::signal::wav_lesen(Path::new(quelle))?;
    let mut opt = match a.wert("--skala").unwrap_or("log") {
        "linear" => osynth_messplatz::analyse::spektrogramm::SpektrogrammOptionen::linear(),
        "log" => osynth_messplatz::analyse::spektrogramm::SpektrogrammOptionen::logarithmisch(),
        andere => return Err(format!("--skala „{andere}“: erlaubt sind log und linear")),
    };
    opt.fft_groesse = a.zahl("--fft", 2048usize)?;
    opt.sprung = a.zahl("--sprung", opt.fft_groesse / 4)?;
    let spek = osynth_messplatz::analyse::spektrogramm::berechnen(&stereo.l, fs, &opt);
    let titel = a.wert("--titel").map(str::to_string).unwrap_or_else(|| format!("Spektrogramm · {quelle}"));
    let untertitel = format!("fs={fs} Hz | FFT={} | Sprung={}", spek.fft_groesse, spek.sprung);
    let bytes = ausgabe::png::spektrogramm_png(&spek, &titel, &untertitel, &opt)?;
    if let Some(eltern) = aus.parent()
        && !eltern.as_os_str().is_empty()
    {
        std::fs::create_dir_all(eltern).map_err(|e| format!("{}: {e}", eltern.display()))?;
    }
    std::fs::write(&aus, bytes).map_err(|e| format!("{}: {e}", aus.display()))?;
    println!("Spektrogramm geschrieben: {}", aus.display());
    Ok(())
}

fn cmd_edc(a: &Args) -> Result<(), String> {
    let spec = match a.wert("--kandidat") {
        Some(s) => s.to_string(),
        None => a.frei.get(1).ok_or("Kandidat fehlt")?.to_string(),
    };
    let angabe = KandidatAngabe { spec, zustand: a.wert("--zustand").map(PathBuf::from), grundeinstellung: schritte(a)?, halten: false };
    let aus = PathBuf::from(a.pflicht("--aus")?);
    let (fs, block) = (a.zahl("--rate", 48_000u32)?, a.zahl("--block", 512usize)?);
    let (plan, stimulus) = MessAngabe::Edc { laenge_s: Some(a.zahl("--laenge", 4.0)?), hoehe: None }.vorbereiten(fs)?;
    let zusatz = messung::Zusatz { kanaele: None, stimulus, neutral: false };
    let name = a.wert("--name").map(str::to_string).unwrap_or_else(|| aus.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "edc".into()));
    let mut k = messreihe::kandidat_oeffnen(&angabe, fs, block)?;
    let g = messreihe::messen_voll(k.as_mut(), &angabe, &[], &name, plan, &zusatz, &aus, a.hat("--rohdaten"))?;
    drop(k);
    println!("{}: EDC/RT60 gemessen. Bericht: {}, PNG: {}", g.erste.fall.kandidat.name, aus.join("bericht.md").display(), aus.join("edc.png").display());
    if let Some(t) = g.erste.ergebnis.tafel() {
        for satz in &t.saetze {
            println!("{}", satz.replace("**", ""));
        }
    }
    Ok(())
}

fn cmd_abnahme(a: &Args) -> Result<bool, String> {
    let spec = match a.wert("--kandidat") {
        Some(s) => s.to_string(),
        None => a.frei.get(1).ok_or("Kandidat fehlt (z. B. eigen:clipper)")?.to_string(),
    };
    let angabe = KandidatAngabe { spec: spec.clone(), zustand: a.wert("--zustand").map(PathBuf::from), grundeinstellung: schritte(a)?, halten: false };
    let aus = match a.wert("--aus") {
        Some(o) => PathBuf::from(o),
        None => PathBuf::from(format!("target/messplatz/abnahme_{}", abnahme::slug(&spec))),
    };
    let mut opt = abnahme::AbnahmeOptionen::standard(angabe, aus.clone());
    if a.wert("--raten").is_some() {
        opt.raten = a.liste("--raten")?.into_iter().map(|v| v.round() as u32).collect();
    }
    if a.wert("--bloecke").is_some() {
        opt.bloecke = a.liste("--bloecke")?.into_iter().map(|v| v.round() as usize).collect();
    }
    opt.dc_grenze_dbfs = a.zahl("--dc-grenze", opt.dc_grenze_dbfs)?;
    opt.alias_grenze_db = a.zahl("--alias-grenze", opt.alias_grenze_db)?;
    if let Some(w) = a.wert("--thdn-grenze") {
        opt.thdn_grenze_db = Some(w.parse().map_err(|_| format!("--thdn-grenze: „{w}“ ist keine gültige Zahl"))?);
    }
    opt.zipper_grenze_dbfs = a.zahl("--zipper-grenze", opt.zipper_grenze_dbfs)?;
    opt.latenz_toleranz_samples = a.zahl("--latenz-toleranz", opt.latenz_toleranz_samples)?;
    opt.edc_laenge_s = a.zahl("--edc-laenge", opt.edc_laenge_s)?;
    for (name, wert) in &a.opt {
        if name == "--sweep-param"
            && let Some(w) = wert
        {
            opt.sweep_parameter.push(w.clone());
        }
    }

    let bericht = abnahme::laufen(&opt)?;
    let status = if bericht.bestanden { "BESTANDEN" } else { "NICHT BESTANDEN" };
    println!("Abnahme-Gate {}: {}", bericht.kandidat_name, status);
    for g in &bericht.gates {
        println!("  [{}] {:<32} {} (Grenze: {})", if g.bestanden { "PASS" } else { "FAIL" }, g.name, g.messwert, g.grenze);
    }
    if !bericht.bestanden {
        for f in abnahme::fehler_zusammenfassung(&bericht) {
            eprintln!("{f}");
        }
    }
    println!("Bericht: {} | JSON: {}", aus.join("abnahme.md").display(), aus.join("abnahme.json").display());
    Ok(bericht.bestanden)
}

fn cmd_summe(a: &Args) -> Result<(), String> {
    if a.frei.len() < 2 {
        return Err("mindestens ein Ordner mit einer Messung erwartet".into());
    }
    let mut teile = Vec::new();
    for ordner in &a.frei[1..] {
        teile.push(ausgabe::aufnahme_lesen(Path::new(ordner)).map_err(|e| format!("{e} (Teile für die Summe mit --rohdaten messen)"))?);
    }
    let aus = PathBuf::from(a.pflicht("--aus")?);
    let name = a.wert("--name").map(str::to_string).unwrap_or_else(|| aus.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_else(|| "summe".to_string()));
    let ganz = match a.wert("--ganz") {
        Some(o) => Some(ausgabe::messdatei_lesen(Path::new(o))?),
        None => None,
    };
    let (m, kennzahlen) = messreihe::summe_schreiben(&name, &teile.iter().collect::<Vec<_>>(), ganz.as_ref(), &aus, &aus.join("gegen_ganz"), a.hat("--rohdaten"))?;
    if let osynth_messplatz::ergebnis::Ergebnis::Frequenzgang(f) = &m.ergebnis
        && let Some(n) = &f.neutral
    {
        println!("Summe von {} Messungen: Betrag höchstens {:.6} dB von 0 dB entfernt (bei {:.1} Hz), Phase höchstens {:.4}° von der reinen Verzögerung (bei {:.1} Hz).", teile.len(), n.betrag_max_db, n.betrag_bei_hz, n.phase_max_grad, n.phase_bei_hz);
    }
    for k in &kennzahlen {
        println!("  Summe − Ganzes: {:<50} {:>12.6} {} {}", k.name, k.wert, k.einheit, if k.bei.is_empty() { String::new() } else { format!("bei {}", k.bei) });
    }
    println!("Bericht: {}", aus.join("bericht.md").display());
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
        "vergleichen-wav" => cmd_vergleichen_wav(&a).map(|_| true),
        "spektrogramm" => cmd_spektrogramm(&a).map(|_| true),
        "edc" => cmd_edc(&a).map(|_| true),
        "abnahme" => cmd_abnahme(&a),
        "summe" => cmd_summe(&a).map(|_| true),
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
