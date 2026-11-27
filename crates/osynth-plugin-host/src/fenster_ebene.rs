//! Plugin-Fenster über dem OSYNTH-Fenster halten (wie Logic), aber nicht über anderen Programmen.
//!
//! Die Plugin-Fenster sind X11-Fenster (XWayland) in eigenen Prozessen, OSYNTH ist ein
//! Wayland-Fenster. X11 kennt „transient for“ nur zwischen X11-Fenstern; einen Wayland-Elternteil
//! kann ein X11-Fenster nicht haben. Bleibt `_NET_WM_STATE_ABOVE`, und das hielte das Plugin auch
//! über dem Browser.
//!
//! Unter KWin lädt der Host deshalb beim ersten Plugin-Fenster ein kleines KWin-Skript (D-Bus,
//! `org.kde.kwin.Scripting`). Es setzt `keepAbove` für Plugin-Fenster (`WM_CLASS` osynth-plugin)
//! nur, solange ein OSYNTH-Fenster oder ein Plugin-Fenster aktiv ist. Wechselt der Nutzer in ein
//! anderes Programm, verlieren die Plugin-Fenster `keepAbove` und liegen normal darunter.
//! Ohne KWin bleibt „über allem“ (`_NET_WM_STATE_ABOVE`, setzt der Worker).
use std::process::Command;
use std::sync::Mutex;

const SKRIPT_NAME: &str = "osynth-plugin-fenster";

const SKRIPT: &str = r#"// OSYNTH: Plugin-Fenster über OSYNTH halten (wie Logic), aber nicht über anderen Programmen.
function istPlugin(w) { return !!w && w.resourceName === "osynth-plugin"; }
function istOsynth(w) {
    if (!w || istPlugin(w)) return false;
    return w.desktopFileName === "osynth" || String(w.resourceClass).indexOf("osynth") === 0;
}
function aktualisieren() {
    const a = workspace.activeWindow;
    const oben = istOsynth(a) || istPlugin(a);
    for (const w of workspace.windowList()) {
        if (istPlugin(w) && w.keepAbove !== oben) w.keepAbove = oben;
    }
}
workspace.windowActivated.connect(aktualisieren);
workspace.windowAdded.connect(function (w) { if (istPlugin(w)) aktualisieren(); });
aktualisieren();
"#;

/// Wie die Plugin-Fenster über OSYNTH gehalten werden.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FensterEbene {
    /// KWin-Skript: über OSYNTH, nicht über anderen Programmen
    UeberOsynth,
    /// kein KWin: `_NET_WM_STATE_ABOVE`, über allen Fenstern
    UeberAllem,
}

static STAND: Mutex<(Option<FensterEbene>, u32)> = Mutex::new((None, 0));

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
    let pfad = dir.join("kwin-plugin-fenster.js");
    if std::fs::write(&pfad, SKRIPT).is_err() {
        return false;
    }
    let svc = "org.kde.KWin";
    // altes Skript (eigene frühere Fassung, anderer OSYNTH-Lauf) ersetzen
    if busctl(&["call", svc, "/Scripting", "org.kde.kwin.Scripting", "isScriptLoaded", "s", SKRIPT_NAME]).as_deref() == Some("b true") {
        let _ = busctl(&["call", svc, "/Scripting", "org.kde.kwin.Scripting", "unloadScript", "s", SKRIPT_NAME]);
    }
    let Some(antwort) = busctl(&["call", svc, "/Scripting", "org.kde.kwin.Scripting", "loadScript", "ss", &pfad.to_string_lossy(), SKRIPT_NAME]) else {
        return false;
    };
    // Antwort „i <id>“
    let Some(id) = antwort.strip_prefix("i ").and_then(|s| s.trim().parse::<i32>().ok()).filter(|id| *id >= 0) else {
        return false;
    };
    let obj = format!("/Scripting/Script{id}");
    busctl(&["call", svc, &obj, "org.kde.kwin.Script", "run"]).is_some()
}

/// Einmal pro Programm: KWin-Skript laden, falls möglich. Gibt an, wie Plugin-Fenster oben bleiben.
/// `OSYNTH_PLUGIN_FENSTER=ueber-allem` erzwingt den Ersatzweg.
pub(crate) fn einrichten() -> FensterEbene {
    let mut st = STAND.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(e) = st.0 {
        return e;
    }
    let e = if std::env::var("OSYNTH_PLUGIN_FENSTER").as_deref() != Ok("ueber-allem") && skript_laden() {
        FensterEbene::UeberOsynth
    } else {
        FensterEbene::UeberAllem
    };
    st.0 = Some(e);
    e
}

/// Ein Host mehr (zählt, damit der letzte das Skript wieder entlädt).
pub(crate) fn anmelden() {
    STAND.lock().unwrap_or_else(|e| e.into_inner()).1 += 1;
}

/// Ein Host weniger; der letzte entlädt das KWin-Skript.
pub(crate) fn abmelden() {
    let mut st = STAND.lock().unwrap_or_else(|e| e.into_inner());
    st.1 = st.1.saturating_sub(1);
    if st.1 == 0 && st.0 == Some(FensterEbene::UeberOsynth) {
        let _ = busctl(&["call", "org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting", "unloadScript", "s", SKRIPT_NAME]);
        st.0 = None;
    }
}
