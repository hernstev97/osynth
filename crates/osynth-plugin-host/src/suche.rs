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
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const CACHE_VERSION: u32 = 1;
/// Maximale stdout-Ausgabe eines Prüfprozesses (4 MiB): verhindert OOM durch fehlerhafte Plugins.
const MAX_SCAN_STDOUT: usize = 4 * 1024 * 1024;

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
        if win.exists()
            && let Ok(rd) = std::fs::read_dir(&win) {
                for e in rd.flatten() {
                    let ziel = std::fs::canonicalize(e.path()).unwrap_or(e.path());
                    s += &format!("|{}", stempel(&ziel));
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
    let mut cmd = Command::new(crate::worker::worker_binary());
    cmd.arg("scan").arg(fmt).arg(p);
    let frist = Duration::from_secs(if yabridge { 90 } else { 20 });
    scan_prozess_ausfuehren(cmd, frist)
}

fn scan_prozess_ausfuehren(mut cmd: Command, frist: Duration) -> Result<Vec<serde_json::Value>, String> {
    cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    // Eigene Prozessgruppe, damit bei Zeitüberschreitung auch Enkelprozesse beendet werden,
    // die sonst stdout offen halten und den Scanner dauerhaft blockieren könnten.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setpgid(0, 0) != 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn().map_err(|e| format!("Start des Prüfprozesses: {e}"))?;
    let pid = child.id() as libc::pid_t;
    let kill_gruppe = || {
        if pid > 0 {
            unsafe { libc::kill(-pid, libc::SIGKILL) };
        }
    };
    let stdout = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let _leser = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.take((MAX_SCAN_STDOUT + 1) as u64).read_to_end(&mut buf);
        let _ = tx.send(buf);
    });
    let t0 = Instant::now();
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) if t0.elapsed() > frist => {
                kill_gruppe();
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => {
                kill_gruppe();
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let Some(status) = status else {
        // Leser-Thread nicht unbegrenzt joinen (schützt auch gegen Enkel mit eigenem setsid).
        return Err(format!("Zeitüberschreitung ({} s)", frist.as_secs()));
    };
    let rest = frist.saturating_sub(t0.elapsed()).min(Duration::from_secs(2)).max(Duration::from_millis(50));
    let buf = match rx.recv_timeout(rest) {
        Ok(b) => b,
        Err(_) => {
            kill_gruppe();
            match rx.recv_timeout(Duration::from_millis(200)) {
                Ok(b) => b,
                Err(_) => return Err(format!("Zeitüberschreitung beim Lesen der Ausgabe ({} s)", frist.as_secs())),
            }
        }
    };
    if buf.len() > MAX_SCAN_STDOUT {
        return Err(format!("Ausgabe des Prüfprozesses überschreitet {} MiB", MAX_SCAN_STDOUT / (1024 * 1024)));
    }
    let text = String::from_utf8_lossy(&buf);
    let zeile = text.lines().rev().find_map(|l| l.strip_prefix("OSYNTH-SCAN "));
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

    #[test]
    fn scan_prozess_nimmt_letzte_zeile_gegen_spoofing() {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg(
            "echo 'OSYNTH-SCAN {\"plugins\":[{\"name\":\"Gefaelscht\"}]}'; \
             echo 'OSYNTH-SCAN {\"plugins\":[{\"name\":\"Echt\"}]}'",
        );
        let res = scan_prozess_ausfuehren(cmd, Duration::from_secs(5)).unwrap();
        assert_eq!(res.len(), 1);
        assert_eq!(res[0]["name"], "Echt");
    }

    #[test]
    fn scan_prozess_begrenzt_stdout_gegen_oom() {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg(
            "echo 'OSYNTH-SCAN {\"plugins\":[{\"name\":\"Gefaelscht\"}]}'; \
             head -c 5242880 /dev/zero | tr '\\0' 'A'; \
             echo ''; \
             echo 'OSYNTH-SCAN {\"plugins\":[]}'",
        );
        let res = scan_prozess_ausfuehren(cmd, Duration::from_secs(5));
        assert!(res.is_err(), "Ausgabe > 4 MiB muss abgelehnt werden: {res:?}");
    }

    #[test]
    fn scan_prozess_beendet_enkel_bei_zeitueberschreitung_ohne_deadlock() {
        let pid_datei = std::env::temp_dir().join(format!("osynth-scan-enkel-{}.pid", std::process::id()));
        let _ = std::fs::remove_file(&pid_datei);
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg(format!("(sleep 30) & echo $! > '{}'; sleep 30", pid_datei.display()));
        let t0 = Instant::now();
        let res = scan_prozess_ausfuehren(cmd, Duration::from_millis(250));
        let dauer = t0.elapsed();
        assert!(res.is_err(), "Zeitüberschreitung muss Fehler liefern");
        assert!(dauer < Duration::from_secs(2), "Scanner darf nicht am Enkel-stdout hängen: {dauer:?}");
        if let Ok(s) = std::fs::read_to_string(&pid_datei)
            && let Ok(enkel_pid) = s.trim().parse::<libc::pid_t>()
        {
            std::thread::sleep(Duration::from_millis(50));
            let lebt = unsafe { libc::kill(enkel_pid, 0) } == 0;
            if lebt {
                unsafe { libc::kill(enkel_pid, libc::SIGKILL) };
            }
            assert!(!lebt, "Enkelprozess {enkel_pid} muss über die Prozessgruppe beendet worden sein");
        }
        let _ = std::fs::remove_file(&pid_datei);
    }

    #[test]
    fn scan_prozess_blockiert_nicht_wenn_enkel_nach_exit_stdout_haelt() {
        let mut cmd = Command::new("/bin/sh");
        cmd.arg("-c").arg("(sleep 30) & echo 'OSYNTH-SCAN {\"plugins\":[{\"name\":\"OK\"}]}'");
        let t0 = Instant::now();
        let res = scan_prozess_ausfuehren(cmd, Duration::from_millis(250));
        let dauer = t0.elapsed();
        assert!(dauer < Duration::from_secs(2), "Darf nach Kind-Exit nicht dauerhaft an Enkel-stdout hängen: {dauer:?}");
        assert_eq!(res.unwrap()[0]["name"], "OK");
    }
}
