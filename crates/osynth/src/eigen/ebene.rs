//! Geräte-Fenster über dem OSYNTH-Fenster halten (Stevens Entscheidung 19, wie die Fenster
//! fremder Plugins), aber nicht über anderen Programmen.
//!
//! Wayland kennt für gewöhnliche Fenster kein „immer oben“, und winit kann unter Wayland kein
//! Elternfenster setzen (`set_window_level` ist dort leer). Der Weg ist derselbe wie bei den
//! Plugin-Fenstern (`osynth-plugin-host/src/fenster_ebene.rs`): ein kleines KWin-Skript über
//! D-Bus (`org.kde.kwin.Scripting`). Es setzt `keepAbove` für Fenster mit der `app_id`
//! [`super::FENSTER_APP_ID`], solange ein OSYNTH-Fenster, ein Geräte-Fenster oder ein
//! Plugin-Fenster aktiv ist. Das Skript der Plugin-Fenster hält OSYNTH-Fenster für alles, was
//! mit „osynth“ beginnt und kein Plugin ist: Plugin-Fenster bleiben also auch oben, wenn ein
//! Geräte-Fenster aktiv ist.
//!
//! Ohne KWin geschieht nichts: Die Geräte-Fenster sind dann gewöhnliche Fenster.
use std::ffi::OsStr;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;

const SKRIPT_NAME: &str = "osynth-geraete-fenster";
const SKRIPT_DATEI: &str = "kwin-geraete-fenster.js";

const SKRIPT: &str = r#"// OSYNTH: Geräte-Fenster über OSYNTH halten, aber nicht über anderen Programmen.
function istGeraet(w) { return !!w && (w.desktopFileName === "osynth-geraet" || w.resourceClass === "osynth-geraet" || w.resourceName === "osynth-geraet"); }
function istPlugin(w) { return !!w && w.resourceName === "osynth-plugin"; }
function istOsynth(w) {
    if (!w) return false;
    return w.desktopFileName === "osynth" || String(w.resourceClass).indexOf("osynth") === 0;
}
function aktualisieren() {
    const a = workspace.activeWindow;
    const oben = istOsynth(a) || istGeraet(a) || istPlugin(a);
    for (const w of workspace.windowList()) {
        if (istGeraet(w) && w.keepAbove !== oben) w.keepAbove = oben;
    }
}
workspace.windowActivated.connect(aktualisieren);
workspace.windowAdded.connect(function (w) { if (istGeraet(w)) aktualisieren(); });
aktualisieren();
"#;

fn busctl(args: &[&str]) -> Option<String> {
    let o = Command::new("busctl").arg("--user").args(args).output().ok()?;
    o.status.success().then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

fn nicht_leer_absolut(wert: Option<&OsStr>) -> Option<PathBuf> {
    let p = PathBuf::from(wert.filter(|v| !v.is_empty())?);
    p.is_absolute().then_some(p)
}

fn skript_ordner_aus(
    xdg_cache: Option<&OsStr>,
    home: Option<&OsStr>,
    xdg_runtime: Option<&OsStr>,
) -> Option<PathBuf> {
    let basis = nicht_leer_absolut(xdg_cache)
        .or_else(|| nicht_leer_absolut(home).map(|h| h.join(".cache")))
        .or_else(|| nicht_leer_absolut(xdg_runtime))?;
    Some(basis.join("osynth"))
}

fn skript_ordner() -> Option<PathBuf> {
    let xdg_cache = std::env::var_os("XDG_CACHE_HOME");
    let home = std::env::var_os("HOME");
    let xdg_runtime = std::env::var_os("XDG_RUNTIME_DIR");
    skript_ordner_aus(xdg_cache.as_deref(), home.as_deref(), xdg_runtime.as_deref())
}

fn sicher_erstellen_und_schreiben(dir: &Path, dateiname: &str, inhalt: &str) -> Option<PathBuf> {
    match fs::symlink_metadata(dir) {
        Ok(m) => {
            if m.file_type().is_symlink() || !m.file_type().is_dir() {
                return None;
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            if let Some(eltern) = dir.parent() {
                fs::create_dir_all(eltern).ok()?;
            }
            let mut b = fs::DirBuilder::new();
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                b.mode(0o700);
            }
            match b.create(dir) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(_) => return None,
            }
        }
        Err(_) => return None,
    }
    let dir_meta = fs::symlink_metadata(dir).ok()?;
    if dir_meta.file_type().is_symlink() || !dir_meta.file_type().is_dir() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // SAFETY: geteuid hat keine Vorbedingungen und liefert die effektive UID.
        if dir_meta.uid() != unsafe { libc::geteuid() } {
            return None;
        }
    }

    let pfad = dir.join(dateiname);
    if let Ok(m) = fs::symlink_metadata(&pfad)
        && (m.file_type().is_symlink() || !m.file_type().is_file())
    {
        return None;
    }
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600).custom_flags(libc::O_NOFOLLOW);
    }
    let mut f = opts.open(&pfad).ok()?;
    let meta = f.metadata().ok()?;
    if !meta.is_file() {
        return None;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        // SAFETY: geteuid hat keine Vorbedingungen und liefert die effektive UID.
        if meta.uid() != unsafe { libc::geteuid() } {
            return None;
        }
    }
    f.set_len(0).ok()?;
    f.write_all(inhalt.as_bytes()).ok()?;
    Some(pfad)
}

fn skript_laden() -> bool {
    let Some(dir) = skript_ordner() else {
        return false;
    };
    let Some(pfad) = sicher_erstellen_und_schreiben(&dir, SKRIPT_DATEI, SKRIPT) else {
        return false;
    };
    let svc = "org.kde.KWin";
    if busctl(&["call", svc, "/Scripting", "org.kde.kwin.Scripting", "isScriptLoaded", "s", SKRIPT_NAME]).as_deref() == Some("b true") {
        let _ = busctl(&["call", svc, "/Scripting", "org.kde.kwin.Scripting", "unloadScript", "s", SKRIPT_NAME]);
    }
    let Some(antwort) = busctl(&["call", svc, "/Scripting", "org.kde.kwin.Scripting", "loadScript", "ss", &pfad.to_string_lossy(), SKRIPT_NAME]) else {
        return false;
    };
    let Some(id) = antwort.strip_prefix("i ").and_then(|s| s.trim().parse::<i32>().ok()).filter(|id| *id >= 0) else {
        return false;
    };
    busctl(&["call", svc, &format!("/Scripting/Script{id}"), "org.kde.kwin.Script", "run"]).is_some()
}

/// Beim ersten echten Geräte-Fenster: Fensterregel laden, im Hintergrund (D-Bus kann dauern).
/// `OSYNTH_GERAETE_FENSTER=normal` lässt es bleiben.
pub fn einrichten() {
    if std::env::var("OSYNTH_GERAETE_FENSTER").as_deref() == Ok("normal") {
        return;
    }
    let _ = std::thread::Builder::new().name("geraete-fenster-ebene".into()).spawn(|| {
        if !skript_laden() {
            eprintln!("osynth: Geräte-Fenster bleiben nicht über dem OSYNTH-Fenster (kein KWin oder Skript nicht geladen)");
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skript_ordner_faellt_nicht_auf_tmp_zurueck() {
        assert_eq!(skript_ordner_aus(None, None, None), None);
        assert_eq!(
            skript_ordner_aus(Some(OsStr::new("")), Some(OsStr::new("")), Some(OsStr::new(""))),
            None
        );
        assert_eq!(
            skript_ordner_aus(Some(OsStr::new("relativ")), None, None),
            None
        );
        assert_eq!(
            skript_ordner_aus(
                Some(OsStr::new("/cache")),
                Some(OsStr::new("/home/u")),
                Some(OsStr::new("/run/user/1000"))
            ),
            Some(PathBuf::from("/cache/osynth"))
        );
        assert_eq!(
            skript_ordner_aus(
                None,
                Some(OsStr::new("/home/u")),
                Some(OsStr::new("/run/user/1000"))
            ),
            Some(PathBuf::from("/home/u/.cache/osynth"))
        );
        assert_eq!(
            skript_ordner_aus(None, None, Some(OsStr::new("/run/user/1000"))),
            Some(PathBuf::from("/run/user/1000/osynth"))
        );
    }

    #[cfg(unix)]
    #[test]
    fn skript_schreiben_weist_symlinks_ab_und_schreibt_in_echten_ordner() {
        use std::os::unix::fs::symlink;

        let tmp = tempfile::tempdir().unwrap();
        let opfer = tmp.path().join("victim.txt");
        fs::write(&opfer, "geheim-inhalt").unwrap();

        // 1. Symlink als Zielordner wird abgewiesen
        let aussen = tmp.path().join("aussen");
        fs::create_dir(&aussen).unwrap();
        let link_dir = tmp.path().join("osynth-dir-link");
        symlink(&aussen, &link_dir).unwrap();
        assert!(sicher_erstellen_und_schreiben(&link_dir, SKRIPT_DATEI, SKRIPT).is_none());
        assert!(!aussen.join(SKRIPT_DATEI).exists());

        // 2. Symlink als Skriptdatei wird abgewiesen und überschreibt Ziel nicht
        let echt_dir = tmp.path().join("osynth");
        fs::create_dir(&echt_dir).unwrap();
        let link_skript = echt_dir.join(SKRIPT_DATEI);
        symlink(&opfer, &link_skript).unwrap();
        assert!(sicher_erstellen_und_schreiben(&echt_dir, SKRIPT_DATEI, SKRIPT).is_none());
        assert_eq!(fs::read_to_string(&opfer).unwrap(), "geheim-inhalt");

        // 3. Hängender Symlink als Skriptdatei erzeugt keine Zieldatei
        fs::remove_file(&link_skript).unwrap();
        let neu_ziel = tmp.path().join("darf-nicht-entstehen.js");
        symlink(&neu_ziel, &link_skript).unwrap();
        assert!(sicher_erstellen_und_schreiben(&echt_dir, SKRIPT_DATEI, SKRIPT).is_none());
        assert!(!neu_ziel.exists());

        // 4. Regulärer Ordner + Datei funktioniert
        fs::remove_file(&link_skript).unwrap();
        let geschrieben = sicher_erstellen_und_schreiben(&echt_dir, SKRIPT_DATEI, SKRIPT).unwrap();
        assert_eq!(geschrieben, link_skript);
        assert_eq!(fs::read_to_string(&geschrieben).unwrap(), SKRIPT);
    }
}
