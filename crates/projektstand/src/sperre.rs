//! Sperre gegen gleichzeitiges Schreiben aus zwei Programmen.
//!
//! `verlauf/sperre` wird mit `flock` (exklusiv, nicht blockierend) gesperrt, solange ein
//! Programm schreibt. Die Datei enthält, wer sie hält (Programm, Prozess, Rechner, seit wann),
//! damit die Meldung sagen kann, *wo* das Projekt offen ist.
//!
//! * **OSYNTH** hält die Sperre die ganze Sitzung lang ([`Projektspeicher::sperren`]).
//!   Ein zweites OSYNTH oder `projektstand speichern` bekommt dann [`Fehler::Gesperrt`].
//! * **Jede schreibende Funktion** (Speichern, Wiederherstellen, Variante …) nimmt sich die
//!   Sperre für ihre Dauer selbst, falls der Prozess sie nicht schon hält. Die
//!   Kommandozeile ist damit ohne Zutun geschützt.
//! * **Verwaiste Sperren** gibt es mit `flock` nicht: Stürzt ein Programm ab, gibt der
//!   Kernel die Sperre frei. Der Inhalt der Datei bleibt dann zwar stehen, zählt aber nicht.
//!   Kann das Dateisystem kein `flock` (manche Netzlaufwerke), gilt der Inhalt: Eine Sperre
//!   von diesem Rechner, deren Prozess nicht mehr läuft, wird als verwaist übernommen.
//!
//! Lesen (Status, Vergleich, Prüfung, Sicherung auf die zweite Platte) braucht keine Sperre.

use std::fs::{File, OpenOptions, TryLockError};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use chrono::{DateTime, FixedOffset, Local};
use serde::{Deserialize, Serialize};

use crate::fehler::{Ergebnis, Fehler, MitPfad};
use crate::speicher::Projektspeicher;

/// Wer das Projekt gerade zum Schreiben offen hat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Sperrinfo {
    pub programm: String,
    pub prozess: u32,
    pub rechner: String,
    pub seit: DateTime<FixedOffset>,
}

impl Sperrinfo {
    fn jetzt(programm: &str) -> Self {
        Sperrinfo {
            programm: programm.into(),
            prozess: std::process::id(),
            rechner: rechner(),
            seit: Local::now().fixed_offset(),
        }
    }

    /// Läuft der haltende Prozess noch? Nur auf demselben Rechner prüfbar.
    pub fn prozess_lebt(&self) -> Option<bool> {
        (self.rechner == rechner()).then(|| Path::new("/proc").join(self.prozess.to_string()).exists())
    }
}

fn rechner() -> String {
    std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|s| s.trim().to_string())
        .unwrap_or_default()
}

#[derive(Debug, Default)]
pub(crate) struct Zustand {
    datei: Option<File>,
    /// verschachtelte Schreibvorgänge dieses Prozesses
    tiefe: usize,
    /// bis `freigeben` gehalten (Sitzung), statt nur für einen Schreibvorgang
    dauerhaft: bool,
}

pub(crate) type Geteilt = Arc<Mutex<Zustand>>;

/// Hält die Sperre bis zum Ende eines Schreibvorgangs.
pub(crate) struct Schreibrecht {
    zustand: Geteilt,
}

impl Drop for Schreibrecht {
    fn drop(&mut self) {
        let mut z = self.zustand.lock().unwrap_or_else(|e| e.into_inner());
        z.tiefe = z.tiefe.saturating_sub(1);
        if z.tiefe == 0 && !z.dauerhaft {
            loesen(&mut z);
        }
    }
}

fn loesen(z: &mut Zustand) {
    if let Some(f) = z.datei.take() {
        // leer = frei; erst leeren, dann (durch Schließen) entsperren
        let _ = f.set_len(0);
        let _ = f.unlock();
    }
}

fn sperrdatei(s: &Projektspeicher) -> PathBuf {
    s.ordner().join("verlauf").join("sperre")
}

fn info_lesen(f: &mut File) -> Option<Sperrinfo> {
    let mut text = String::new();
    f.seek(SeekFrom::Start(0)).ok()?;
    f.read_to_string(&mut text).ok()?;
    serde_json::from_str(&text).ok()
}

fn oeffne_sperrdatei(pfad: &Path, anlegen: bool) -> std::io::Result<File> {
    let mut opts = OpenOptions::new();
    opts.read(true).write(true).create(anlegen).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.custom_flags(libc::O_NOFOLLOW);
    }
    let f = opts.open(pfad)?;
    if !f.metadata()?.is_file() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "Sperrdatei ist keine reguläre Datei",
        ));
    }
    Ok(f)
}

/// Nimmt die Sperre (ohne zu warten) und schreibt, wer sie hält.
fn nehmen(s: &Projektspeicher, programm: &str) -> Ergebnis<File> {
    s.keine_symlinks_im_speicher()?;
    let pfad = sperrdatei(s);
    let mut f = oeffne_sperrdatei(&pfad, true).mit_pfad(&pfad)?;
    match f.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => return Err(Fehler::Gesperrt(info_lesen(&mut f))),
        Err(TryLockError::Error(_)) => {
            // Kein flock auf diesem Dateisystem: nach dem Inhalt gehen.
            if let Some(info) = info_lesen(&mut f)
                && info.prozess != std::process::id()
                && info.prozess_lebt() != Some(false)
            {
                return Err(Fehler::Gesperrt(Some(info)));
            }
        }
    }
    let info = serde_json::to_vec_pretty(&Sperrinfo::jetzt(programm)).expect("serialisierbar");
    f.set_len(0).mit_pfad(&pfad)?;
    f.seek(SeekFrom::Start(0)).mit_pfad(&pfad)?;
    f.write_all(&info).mit_pfad(&pfad)?;
    Ok(f)
}

impl Projektspeicher {
    /// Hält die Sperre bis [`freigeben`](Self::freigeben) oder bis der letzte Klon dieses
    /// Speichers verschwindet (bzw. das Programm endet). Für die Sitzung der DAW.
    pub fn sperren(&self, programm: &str) -> Ergebnis<()> {
        let mut z = self.sperrzustand().lock().unwrap_or_else(|e| e.into_inner());
        if z.datei.is_none() {
            z.datei = Some(nehmen(self, programm)?);
        }
        z.dauerhaft = true;
        Ok(())
    }

    /// Gibt eine mit [`sperren`](Self::sperren) gehaltene Sperre frei.
    pub fn freigeben(&self) {
        let mut z = self.sperrzustand().lock().unwrap_or_else(|e| e.into_inner());
        z.dauerhaft = false;
        if z.tiefe == 0 {
            loesen(&mut z);
        }
    }

    /// Hält gerade ein *anderes* Programm die Sperre? (Dieser Prozess zählt nicht.)
    pub fn gesperrt_von(&self) -> Option<Sperrinfo> {
        if self.sperrzustand().lock().unwrap_or_else(|e| e.into_inner()).datei.is_some() {
            return None;
        }
        if self.keine_symlinks_im_speicher().is_err() {
            return None;
        }
        let mut f = oeffne_sperrdatei(&sperrdatei(self), false).ok()?;
        match f.try_lock() {
            Ok(()) => {
                let _ = f.unlock();
                None
            }
            Err(TryLockError::WouldBlock) => Some(info_lesen(&mut f).unwrap_or(Sperrinfo {
                programm: "unbekanntes Programm".into(),
                prozess: 0,
                rechner: String::new(),
                seit: Local::now().fixed_offset(),
            })),
            Err(TryLockError::Error(_)) => {
                info_lesen(&mut f).filter(|i| i.prozess != std::process::id() && i.prozess_lebt() != Some(false))
            }
        }
    }

    /// Schreibrecht für einen Schreibvorgang (verschachtelbar).
    pub(crate) fn schreibrecht(&self) -> Ergebnis<Schreibrecht> {
        let zustand = self.sperrzustand().clone();
        {
            let mut z = zustand.lock().unwrap_or_else(|e| e.into_inner());
            if z.datei.is_none() {
                z.datei = Some(nehmen(self, "projektstand")?);
            }
            z.tiefe += 1;
        }
        Ok(Schreibrecht { zustand })
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::fs;
    use std::os::unix::fs::symlink;

    #[test]
    fn oeffne_sperrdatei_weist_symlink_per_o_nofollow_ab() {
        let dir = tempfile::tempdir().unwrap();
        let opfer = dir.path().join("victim.txt");
        fs::write(&opfer, "geheim-inhalt").unwrap();

        let link = dir.path().join("sperre");
        symlink(&opfer, &link).unwrap();

        let err_create = oeffne_sperrdatei(&link, true).unwrap_err();
        assert_eq!(err_create.raw_os_error(), Some(libc::ELOOP));
        let err_open = oeffne_sperrdatei(&link, false).unwrap_err();
        assert_eq!(err_open.raw_os_error(), Some(libc::ELOOP));
        assert_eq!(fs::read_to_string(&opfer).unwrap(), "geheim-inhalt");

        // Auch ein hängender Symlink wird nicht angelegt und nicht verfolgt.
        let nicht_da = dir.path().join("nicht-erstellen.txt");
        let haengend = dir.path().join("sperre-haengend");
        symlink(&nicht_da, &haengend).unwrap();
        let err_dangling = oeffne_sperrdatei(&haengend, true).unwrap_err();
        assert_eq!(err_dangling.raw_os_error(), Some(libc::ELOOP));
        assert!(!nicht_da.exists());
    }
}
