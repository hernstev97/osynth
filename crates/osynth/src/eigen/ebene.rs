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
use std::process::Command;

const SKRIPT_NAME: &str = "osynth-geraete-fenster";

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

fn skript_laden() -> bool {
    let dir = std::env::var_os("XDG_CACHE_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".cache")))
        .unwrap_or_else(std::env::temp_dir)
        .join("osynth");
    let _ = std::fs::create_dir_all(&dir);
    let pfad = dir.join("kwin-geraete-fenster.js");
    if std::fs::write(&pfad, SKRIPT).is_err() {
        return false;
    }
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
