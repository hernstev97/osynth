//! Inhaltsadressierter Speicher („Objektlager“).
//!
//! Jede Datei (Sample, Plugin-Zustand, Projektstand) wird unter ihrer BLAKE3-Prüfsumme
//! abgelegt: `objekte/ab/cdef…`. Gleicher Inhalt ⇒ gleicher Name ⇒ nur einmal gespeichert.
//! Beim Lesen lässt sich jederzeit nachrechnen, ob der Inhalt noch stimmt.
//! Objekte werden nie verändert, nur neu angelegt (und schreibgeschützt abgelegt).

use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::datei;
use crate::fehler::{Ergebnis, Fehler, MitPfad};

pub use osynth_modell::Inhalt;

fn aus_hash(h: blake3::Hash) -> Inhalt {
    Inhalt::aus_hex(h.to_hex().as_str()).expect("BLAKE3 liefert 64 Hex-Zeichen")
}

/// Zustand eines Objekts bei der Prüfung.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Objektzustand {
    InOrdnung { bytes: u64 },
    Fehlt,
    Beschaedigt,
}

/// Ergebnis einer Kopie zwischen zwei Lagern.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kopie {
    Neu { bytes: u64 },
    SchonDa,
    QuelleBeschaedigt,
}

#[derive(Clone, Debug)]
pub struct Objektlager {
    verlauf: PathBuf,
}

const PUFFER: usize = 1 << 20;

impl Objektlager {
    pub(crate) fn neu(verlauf: &Path) -> Self {
        Objektlager {
            verlauf: verlauf.to_path_buf(),
        }
    }

    fn tmp(&self) -> PathBuf {
        self.verlauf.join("tmp")
    }

    fn objekte(&self) -> PathBuf {
        self.verlauf.join("objekte")
    }

    /// Wo das Objekt liegt (z. B. damit die DAW ein Sample direkt abspielen kann).
    pub fn pfad(&self, inhalt: &Inhalt) -> PathBuf {
        let h = inhalt.hex();
        debug_assert!(
            Inhalt::aus_hex(h).is_some(),
            "Inhalt muss immer 64 Hex-Zeichen enthalten"
        );
        if Inhalt::aus_hex(h).is_none() {
            return self.objekte().join("_ungueltig");
        }
        self.objekte().join(&h[..2]).join(&h[2..])
    }

    pub fn hat(&self, inhalt: &Inhalt) -> bool {
        self.pfad(inhalt).is_file()
    }

    /// Legt Bytes ab. Gibt die Prüfsumme zurück und ob das Objekt neu war.
    pub fn ablegen_bytes(&self, bytes: &[u8]) -> Ergebnis<(Inhalt, bool)> {
        let inhalt = Inhalt::von_bytes(bytes);
        let neu = self.ablegen_bytes_mit_inhalt(bytes, &inhalt)?;
        Ok((inhalt, neu))
    }

    /// Wie [`ablegen_bytes`](Self::ablegen_bytes), aber mit bereits berechneter Prüfsumme
    /// (spart erneutes BLAKE3-Hashen derselben Bytes).
    pub fn ablegen_bytes_mit_inhalt(&self, bytes: &[u8], inhalt: &Inhalt) -> Ergebnis<bool> {
        debug_assert_eq!(Inhalt::von_bytes(bytes), *inhalt);
        if self.pruefen(inhalt)
            == (Objektzustand::InOrdnung {
                bytes: bytes.len() as u64,
            })
        {
            return Ok(false);
        }
        let (tmp, mut f) = datei::tmp_datei(&self.tmp()).mit_pfad(self.tmp())?;
        let ziel = self.pfad(inhalt);
        let r = f
            .write_all(bytes)
            .and_then(|_| datei::abschliessen(&tmp, f, &ziel, true));
        if r.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        r.mit_pfad(&ziel)?;
        Ok(true)
    }

    /// Übernimmt eine Datei (z. B. ein Sample) ins Lager. Wird beim Kopieren gleich
    /// gehasht, die Datei also nur einmal gelesen.
    /// Gibt Prüfsumme, Größe und „war neu“ zurück.
    pub fn ablegen_datei(&self, quelle: &Path) -> Ergebnis<(Inhalt, u64, bool)> {
        let mut ein = File::open(quelle).mit_pfad(quelle)?;
        let (tmp, mut aus) = datei::tmp_datei(&self.tmp()).mit_pfad(self.tmp())?;
        let ergebnis = (|| -> io::Result<(Inhalt, u64)> {
            let mut hasher = blake3::Hasher::new();
            let mut puffer = vec![0u8; PUFFER];
            let mut gesamt = 0u64;
            loop {
                let n = ein.read(&mut puffer)?;
                if n == 0 {
                    break;
                }
                hasher.update(&puffer[..n]);
                aus.write_all(&puffer[..n])?;
                gesamt += n as u64;
            }
            Ok((aus_hash(hasher.finalize()), gesamt))
        })();
        let (inhalt, bytes) = match ergebnis {
            Ok(x) => x,
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(Fehler::Datei {
                    pfad: quelle.to_path_buf(),
                    quelle: e,
                });
            }
        };
        // Schon vorhanden und heil? Dann reicht die vorhandene Kopie.
        if self.pruefen(&inhalt) == (Objektzustand::InOrdnung { bytes }) {
            drop(aus);
            let _ = fs::remove_file(&tmp);
            return Ok((inhalt, bytes, false));
        }
        let ziel = self.pfad(&inhalt);
        if let Err(e) = datei::abschliessen(&tmp, aus, &ziel, true) {
            let _ = fs::remove_file(&tmp);
            return Err(Fehler::Datei {
                pfad: ziel,
                quelle: e,
            });
        }
        Ok((inhalt, bytes, true))
    }

    /// Liest ein Objekt und prüft dabei die Prüfsumme.
    pub fn lesen(&self, inhalt: &Inhalt) -> Ergebnis<Vec<u8>> {
        let pfad = self.pfad(inhalt);
        let bytes = fs::read(&pfad).mit_pfad(&pfad)?;
        if Inhalt::von_bytes(&bytes) != *inhalt {
            return Err(Fehler::Beschaedigt(inhalt.kurz().to_string()));
        }
        Ok(bytes)
    }

    /// Rechnet die Prüfsumme nach (liest das ganze Objekt).
    pub fn pruefen(&self, inhalt: &Inhalt) -> Objektzustand {
        let Ok(mut f) = File::open(self.pfad(inhalt)) else {
            return Objektzustand::Fehlt;
        };
        let mut hasher = blake3::Hasher::new();
        let mut puffer = vec![0u8; PUFFER];
        let mut gesamt = 0u64;
        loop {
            match f.read(&mut puffer) {
                Ok(0) => break,
                Ok(n) => {
                    hasher.update(&puffer[..n]);
                    gesamt += n as u64;
                }
                Err(_) => return Objektzustand::Beschaedigt,
            }
        }
        if hasher.finalize().to_hex().as_str() == inhalt.hex() {
            Objektzustand::InOrdnung { bytes: gesamt }
        } else {
            Objektzustand::Beschaedigt
        }
    }

    /// Schnellprüfung: nur „ist da“, ohne den Inhalt nachzurechnen.
    pub fn vorhanden(&self, inhalt: &Inhalt) -> Objektzustand {
        match fs::metadata(self.pfad(inhalt)) {
            Ok(m) if m.is_file() => Objektzustand::InOrdnung { bytes: m.len() },
            _ => Objektzustand::Fehlt,
        }
    }

    /// Alle abgelegten Objekte.
    pub fn alle(&self) -> Ergebnis<Vec<Inhalt>> {
        let mut liste = Vec::new();
        let wurzel = self.objekte();
        let Ok(ordner) = fs::read_dir(&wurzel) else {
            return Ok(liste);
        };
        for eintrag in ordner {
            let eintrag = eintrag.mit_pfad(&wurzel)?;
            let vorne = eintrag.file_name().to_string_lossy().to_string();
            if vorne.len() != 2 || !eintrag.path().is_dir() {
                continue;
            }
            for datei in fs::read_dir(eintrag.path()).mit_pfad(eintrag.path())? {
                let datei = datei.mit_pfad(eintrag.path())?;
                let hinten = datei.file_name().to_string_lossy().to_string();
                if let Some(i) = Inhalt::aus_hex(&format!("{vorne}{hinten}")) {
                    liste.push(i);
                }
            }
        }
        liste.sort();
        Ok(liste)
    }

    /// Kopiert ein Objekt in ein anderes Lager. Die Quelle wird beim Kopieren nachgerechnet:
    /// Ein beschädigtes Objekt wird nie weitergegeben (und überschreibt nie eine gute Kopie).
    /// `ersetzen`: auch kopieren, wenn das Ziel schon (z. B. beschädigt) vorhanden ist.
    pub fn kopieren_nach(
        &self,
        inhalt: &Inhalt,
        ziel: &Objektlager,
        ersetzen: bool,
    ) -> Ergebnis<Kopie> {
        if !ersetzen && ziel.hat(inhalt) {
            return Ok(Kopie::SchonDa);
        }
        let quelle = self.pfad(inhalt);
        let Ok(mut ein) = File::open(&quelle) else {
            return Ok(Kopie::QuelleBeschaedigt);
        };
        let (tmp, mut aus) = datei::tmp_datei(&ziel.tmp()).mit_pfad(ziel.tmp())?;
        let ergebnis = (|| -> io::Result<(blake3::Hash, u64)> {
            let mut hasher = blake3::Hasher::new();
            let mut puffer = vec![0u8; PUFFER];
            let mut gesamt = 0u64;
            loop {
                let n = ein.read(&mut puffer)?;
                if n == 0 {
                    break;
                }
                hasher.update(&puffer[..n]);
                aus.write_all(&puffer[..n])?;
                gesamt += n as u64;
            }
            Ok((hasher.finalize(), gesamt))
        })();
        let (hash, bytes) = match ergebnis {
            Ok(x) => x,
            Err(e) => {
                let _ = fs::remove_file(&tmp);
                return Err(Fehler::Datei {
                    pfad: quelle,
                    quelle: e,
                });
            }
        };
        if hash.to_hex().as_str() != inhalt.hex() {
            drop(aus);
            let _ = fs::remove_file(&tmp);
            return Ok(Kopie::QuelleBeschaedigt);
        }
        let zielpfad = ziel.pfad(inhalt);
        if let Err(e) = datei::abschliessen(&tmp, aus, &zielpfad, true) {
            let _ = fs::remove_file(&tmp);
            return Err(Fehler::Datei {
                pfad: zielpfad,
                quelle: e,
            });
        }
        Ok(Kopie::Neu { bytes })
    }
}
