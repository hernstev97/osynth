//! Plugins auf dem Rechner finden (CLAP und VST3, auch über yabridge).
//!
//! * VST3 mit `Contents/Resources/moduleinfo.json`: Name, Hersteller, Klassen-ID und
//!   Instrument/Effekt kommen aus der Datei, ohne das Plugin zu laden.
//! * Sonst (CLAP immer, VST3 ohne moduleinfo, yabridge) wird das Bundle **in einem eigenen
//!   Prozess** untersucht (`osynth-plugin-worker scan …`). Stürzt es dabei ab oder hängt es,
//!   fehlt nur dieses Bundle in der Liste.
//! * Ergebnis in `~/.cache/osynth/plugins.json`. Bei der nächsten Suche wird nur neu geprüft,
//!   was sich geändert hat (Änderungszeit und Größe von Bundle, Bibliothek und moduleinfo).
use crate::host::PluginInfo;
use osynth_modell::PluginFormat;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CACHE_VERSION: u32 = 1;

#[derive(Clone, Debug)]
pub struct SuchOptionen {
    pub vst3: Vec<PathBuf>,
    pub clap: Vec<PathBuf>,
    /// `None` = nicht zwischenspeichern
    pub cache: Option<PathBuf>,
    /// alles neu prüfen, Zwischenspeicher ignorieren
    pub alles_neu: bool,
}

impl Default for SuchOptionen {
    fn default() -> Self {
        let home = std::env::var("HOME").map(PathBuf::from).unwrap_or_default();
        let cache = std::env::var_os("XDG_CACHE_HOME").map(PathBuf::from).unwrap_or_else(|| home.join(".cache"));
        SuchOptionen {
            vst3: vec![home.join(".vst3"), "/usr/lib/vst3".into(), "/usr/local/lib/vst3".into()],
            clap: vec![home.join(".clap"), "/usr/lib/clap".into(), "/usr/local/lib/clap".into()],
            cache: Some(cache.join("osynth/plugins.json")),
            alles_neu: false,
        }
    }
}

/// Ergebnis einer Suche mit Angaben, was geprüft wurde.
#[derive(Clone, Debug, Default, serde::Serialize)]
pub struct SuchBericht {
    pub plugins: Vec<PluginInfo>,
    /// Bundles, die sich nicht untersuchen ließen (Pfad, Grund)
    pub fehler: Vec<(String, String)>,
    pub bundles: usize,
    pub aus_cache: usize,
    pub neu_geprueft: usize,
    pub ms: u64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
struct Eintrag {
    pfad: String,
    format: PluginFormat,
    fingerabdruck: String,
    plugins: Vec<PluginInfo>,
    #[serde(default)]
    fehler: Option<String>,
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
struct Cache {
    version: u32,
    bundles: Vec<Eintrag>,
}

/// Plugins auf dem Rechner suchen (CLAP und VST3, auch yabridge). Darf dauern; Ergebnis wird
/// zwischengespeichert. Ein Plugin, das beim Untersuchen abstürzt, reißt die Suche nicht mit.
pub fn suchen() -> Vec<PluginInfo> {
    suchen_mit(&SuchOptionen::default()).plugins
}

pub fn suchen_mit(opt: &SuchOptionen) -> SuchBericht {
    let t0 = Instant::now();
    let alt: Cache = match (&opt.cache, opt.alles_neu) {
        (Some(p), false) => std::fs::read(p).ok().and_then(|b| serde_json::from_slice::<Cache>(&b).ok()).filter(|c| c.version == CACHE_VERSION).unwrap_or_default(),
        _ => Cache::default(),
    };
    let mut bundles: Vec<(PathBuf, PluginFormat)> = Vec::new();
    for d in &opt.vst3 {
        finde(d, "vst3", 0, &mut bundles, PluginFormat::Vst3);
    }
    for d in &opt.clap {
        finde(d, "clap", 0, &mut bundles, PluginFormat::Clap);
    }
    bundles.sort_by(|a, b| a.0.cmp(&b.0));
    bundles.dedup_by(|a, b| a.0 == b.0);

    let mut bericht = SuchBericht { bundles: bundles.len(), ..Default::default() };
    let mut eintraege: Vec<Option<Eintrag>> = vec![None; bundles.len()];
    let mut zu_pruefen: Vec<usize> = Vec::new();
    for (i, (p, f)) in bundles.iter().enumerate() {
        let pfad = p.to_string_lossy().to_string();
        let fp = fingerabdruck(p, *f);
        match alt.bundles.iter().find(|e| e.pfad == pfad && e.fingerabdruck == fp && e.format == *f) {
            Some(e) => {
                eintraege[i] = Some(e.clone());
                bericht.aus_cache += 1;
            }
            None => zu_pruefen.push(i),
        }
    }
    bericht.neu_geprueft = zu_pruefen.len();
    // Neu prüfen, bis zu 4 gleichzeitig (jeweils ein eigener Prozess)
    for gruppe in zu_pruefen.chunks(4) {
        let ergebnisse: Vec<(usize, Eintrag)> = std::thread::scope(|s| {
            let hs: Vec<_> = gruppe
                .iter()
                .map(|&i| {
                    let (p, f) = bundles[i].clone();
                    s.spawn(move || (i, pruefen(&p, f)))
                })
                .collect();
            hs.into_iter().filter_map(|h| h.join().ok()).collect()
        });
        for (i, e) in ergebnisse {
            eintraege[i] = Some(e);
        }
    }
    let eintraege: Vec<Eintrag> = eintraege.into_iter().flatten().collect();
    for e in &eintraege {
        if let Some(f) = &e.fehler {
            bericht.fehler.push((e.pfad.clone(), f.clone()));
        }
        bericht.plugins.extend(e.plugins.iter().cloned());
    }
    if let Some(p) = &opt.cache {
        let c = Cache { version: CACHE_VERSION, bundles: eintraege };
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, serde_json::to_vec_pretty(&c).unwrap_or_default()).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
    bericht.ms = t0.elapsed().as_millis() as u64;
    bericht
}

fn finde(dir: &Path, ext: &str, tiefe: u32, out: &mut Vec<(PathBuf, PluginFormat)>, f: PluginFormat) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().map(|x| x == ext).unwrap_or(false) {
            out.push((p, f));
        } else if tiefe < 3 && p.is_dir() {
            // Unterordner wie ~/.vst3/yabridge oder Hersteller-Ordner
            finde(&p, ext, tiefe + 1, out, f);
        }
    }
}

fn stempel(p: &Path) -> String {
    match std::fs::metadata(p) {
        Ok(m) => {
            use std::os::unix::fs::MetadataExt;
            format!("{}.{}:{}", m.mtime(), m.mtime_nsec(), m.size())
        }
        Err(_) => "-".into(),
    }
}

fn fingerabdruck(p: &Path, f: PluginFormat) -> String {
    let mut s = stempel(p);
    if f == PluginFormat::Vst3 {
        if let Ok(so) = vst3_so(p) {
            s += &format!("|{}", stempel(&so));
        }
        s += &format!("|{}", stempel(&p.join("Contents/Resources/moduleinfo.json")));
        let win = p.join("Contents/x86_64-win");
        if win.exists() {
            if let Ok(rd) = std::fs::read_dir(&win) {
                for e in rd.flatten() {
                    let ziel = std::fs::canonicalize(e.path()).unwrap_or(e.path());
                    s += &format!("|{}", stempel(&ziel));
                }
            }
        }
    }
    s
}

fn vst3_so(bundle: &Path) -> Result<PathBuf, ()> {
    let name = bundle.file_stem().ok_or(())?.to_string_lossy().to_string();
    let p = bundle.join(format!("Contents/x86_64-linux/{name}.so"));
    if p.exists() { Ok(p) } else { Err(()) }
}

fn ist_yabridge(p: &Path) -> bool {
    p.join("Contents/x86_64-win").exists() || p.components().any(|c| c.as_os_str() == "yabridge")
}

/// `~/…` statt absolutem Pfad, damit Projekte zwischen Rechnern wandern können.
fn kurz(p: &Path) -> String {
    let s = p.to_string_lossy().to_string();
    match std::env::var("HOME") {
        Ok(h) if !h.is_empty() && s.starts_with(&format!("{h}/")) => format!("~/{}", &s[h.len() + 1..]),
        _ => s,
    }
}

fn pruefen(p: &Path, f: PluginFormat) -> Eintrag {
    let pfad = p.to_string_lossy().to_string();
    let yab = ist_yabridge(p);
    let mut e = Eintrag { pfad: pfad.clone(), format: f, fingerabdruck: fingerabdruck(p, f), plugins: Vec::new(), fehler: None };
    let roh = if f == PluginFormat::Vst3 {
        match moduleinfo(p) {
            Some(v) => Ok(v),
            None => im_prozess(p, f, yab),
        }
    } else {
        im_prozess(p, f, yab)
    };
    match roh {
        Ok(liste) => {
            for v in liste {
                e.plugins.push(PluginInfo {
                    name: v["name"].as_str().unwrap_or("").to_string(),
                    hersteller: v["hersteller"].as_str().unwrap_or("").to_string(),
                    format: f,
                    pfad: kurz(p),
                    plugin_id: v["plugin_id"].as_str().unwrap_or("").to_string(),
                    instrument: v["instrument"].as_bool().unwrap_or(false),
                    yabridge: yab,
                });
            }
        }
        Err(t) => e.fehler = Some(t),
    }
    e
}

/// moduleinfo.json lesen. Steinberg schreibt JSON5-artig mit Kommas vor `}`/`]`; die werden entfernt.
fn moduleinfo(bundle: &Path) -> Option<Vec<serde_json::Value>> {
    let roh = std::fs::read_to_string(bundle.join("Contents/Resources/moduleinfo.json")).ok()?;
    let v: serde_json::Value = serde_json::from_str(&ohne_schlusskommas(&roh)).ok()?;
    let fvendor = v["Factory Info"]["Vendor"].as_str().unwrap_or("").to_string();
    let mut out = Vec::new();
    for c in v["Classes"].as_array()? {
        if c["Category"].as_str() != Some("Audio Module Class") {
            continue;
        }
        let sub: Vec<&str> = c["Sub Categories"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        let vendor = c["Vendor"].as_str().filter(|s| !s.is_empty()).map(|s| s.to_string()).unwrap_or(fvendor.clone());
        out.push(serde_json::json!({
            "name": c["Name"].as_str().unwrap_or(""), "hersteller": vendor,
            "plugin_id": c["CID"].as_str().unwrap_or("").to_uppercase(),
            "instrument": sub.contains(&"Instrument"), "kategorien": sub.join("|"),
        }));
    }
    Some(out)
}

fn ohne_schlusskommas(s: &str) -> String {
    let b: Vec<char> = s.chars().collect();
    let mut out = String::with_capacity(s.len());
    let (mut in_str, mut esc) = (false, false);
    for i in 0..b.len() {
        let c = b[i];
        if in_str {
            out.push(c);
            if esc {
                esc = false;
            } else if c == '\\' {
                esc = true;
            } else if c == '"' {
                in_str = false;
            }
            continue;
        }
        if c == '"' {
            in_str = true;
        }
        if c == ',' {
            let next = b[i + 1..].iter().find(|x| !x.is_whitespace());
            if matches!(next, Some('}') | Some(']')) {
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// Bundle im eigenen Prozess untersuchen, mit Frist (yabridge: Wine-Start).
fn im_prozess(p: &Path, f: PluginFormat, yabridge: bool) -> Result<Vec<serde_json::Value>, String> {
    let fmt = if f == PluginFormat::Clap { "clap" } else { "vst3" };
    let mut child = Command::new(crate::worker::worker_binary())
        .arg("scan")
        .arg(fmt)
        .arg(p)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Start des Prüfprozesses: {e}"))?;
    let frist = Duration::from_secs(if yabridge { 90 } else { 20 });
    let mut stdout = child.stdout.take().unwrap();
    let leser = std::thread::spawn(move || {
        let mut s = String::new();
        let _ = stdout.read_to_string(&mut s);
        s
    });
    let t0 = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if t0.elapsed() > frist => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => break None,
        }
    };
    let text = leser.join().unwrap_or_default();
    let Some(status) = status else { return Err(format!("Zeitüberschreitung ({} s)", frist.as_secs())) };
    let zeile = text.lines().find_map(|l| l.strip_prefix("OSYNTH-SCAN "));
    match zeile {
        Some(j) => {
            let v: serde_json::Value = serde_json::from_str(j).map_err(|e| e.to_string())?;
            if let Some(f) = v["fehler"].as_str() {
                return Err(f.to_string());
            }
            Ok(v["plugins"].as_array().cloned().unwrap_or_default())
        }
        None => Err(format!("Prüfprozess ohne Ergebnis beendet ({status})")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schlusskommas() {
        let s = r#"{"a": [1, 2,], "b": "x,}", "c": {"d": 1,},}"#;
        let v: serde_json::Value = serde_json::from_str(&ohne_schlusskommas(s)).unwrap();
        assert_eq!(v["b"], "x,}");
        assert_eq!(v["a"][1], 2);
    }
}
