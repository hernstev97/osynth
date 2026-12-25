//! Absturzsicheres Schreiben.
//!
//! Regel: Eine Datei wird nie „an Ort und Stelle“ überschrieben. Sie entsteht in `tmp/`,
//! wird mit `fsync` auf die Platte gezwungen und erst dann per `rename` an ihren Platz
//! gelegt (das ist unter Linux atomar). Danach wird auch der Ordner ge-`fsync`t, damit der
//! neue Name selbst einen Stromausfall übersteht. Stürzt das Programm mittendrin ab,
//! liegt höchstens ein Rest in `tmp/` – die alte Datei bleibt unversehrt.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static ZAEHLER: AtomicU64 = AtomicU64::new(0);

/// Eindeutiger Name für eine Zwischendatei.
fn tmp_name() -> String {
    let n = ZAEHLER.fetch_add(1, Ordering::Relaxed);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{}-{}-{}.tmp", std::process::id(), nanos, n)
}

/// Legt eine neue, leere Zwischendatei in `tmp_ordner` an.
pub(crate) fn tmp_datei(tmp_ordner: &Path) -> io::Result<(PathBuf, File)> {
    if fs::symlink_metadata(tmp_ordner).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Temp-Ordner darf kein Symlink sein",
        ));
    }
    fs::create_dir_all(tmp_ordner)?;
    loop {
        let pfad = tmp_ordner.join(tmp_name());
        match OpenOptions::new().write(true).create_new(true).open(&pfad) {
            Ok(f) => return Ok((pfad, f)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
}

/// Bei relativen Pfaden ist der „Eltern-Ordner“ leer – gemeint ist dann der aktuelle Ordner.
fn oder_punkt(ordner: &Path) -> &Path {
    if ordner.as_os_str().is_empty() {
        Path::new(".")
    } else {
        ordner
    }
}

/// Zwingt einen Ordner-Eintrag (neue/umbenannte Datei) auf die Platte.
pub(crate) fn ordner_sync(ordner: &Path) -> io::Result<()> {
    File::open(oder_punkt(ordner))?.sync_all()
}

/// Legt einen Ordner an (samt Eltern) und macht den neuen Eintrag dauerhaft.
pub(crate) fn ordner_anlegen(ordner: &Path) -> io::Result<()> {
    let ordner = oder_punkt(ordner);
    if ordner.is_dir() {
        return Ok(());
    }
    if let Some(eltern) = ordner.parent() {
        ordner_anlegen(eltern)?;
    }
    match fs::create_dir(ordner) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(()),
        Err(e) => return Err(e),
    }
    if let Some(eltern) = ordner.parent() {
        ordner_sync(eltern)?;
    }
    Ok(())
}

/// Schließt eine Zwischendatei ab: fsync, ggf. schreibgeschützt, an den Zielort umbenennen,
/// Ordner fsync. Ein vorhandenes Ziel wird dabei atomar ersetzt.
pub(crate) fn abschliessen(
    tmp: &Path,
    datei: File,
    ziel: &Path,
    nur_lesen: bool,
) -> io::Result<()> {
    datei.sync_all()?;
    drop(datei);
    if nur_lesen {
        fs::set_permissions(tmp, fs::Permissions::from_mode(0o444))?;
    }
    if fs::symlink_metadata(ziel).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Zieldatei darf kein Symlink sein",
        ));
    }
    let ordner = ziel.parent().ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "Zielpfad hat keinen Elternordner"))?;
    ordner_anlegen(ordner)?;
    fs::rename(tmp, ziel)?;
    ordner_sync(ordner)
}

/// Schreibt `inhalt` absturzsicher nach `ziel`.
pub(crate) fn atomar_schreiben(tmp_ordner: &Path, ziel: &Path, inhalt: &[u8]) -> io::Result<()> {
    let (tmp, mut f) = tmp_datei(tmp_ordner)?;
    let ergebnis = f
        .write_all(inhalt)
        .and_then(|_| abschliessen(&tmp, f, ziel, false));
    if ergebnis.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    ergebnis
}

/// Schreibt nur, wenn sich der Inhalt unterscheidet. Gibt zurück, ob geschrieben wurde.
pub(crate) fn schreiben_falls_anders(
    tmp_ordner: &Path,
    ziel: &Path,
    inhalt: &[u8],
) -> io::Result<bool> {
    if let Ok(meta) = fs::symlink_metadata(ziel) {
        if meta.file_type().is_symlink() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "Zieldatei darf kein Symlink sein",
            ));
        }
        if meta.len() == inhalt.len() as u64
            && let Ok(alt) = fs::read(ziel)
            && alt == inhalt
        {
            return Ok(false);
        }
    }
    atomar_schreiben(tmp_ordner, ziel, inhalt).map(|_| true)
}
