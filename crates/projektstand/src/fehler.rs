use std::io;
use std::path::PathBuf;

/// Alle Fehler, mit Meldungen, die man einem Menschen zeigen kann.
#[derive(Debug, thiserror::Error)]
pub enum Fehler {
    #[error("Problem mit der Datei ‚{pfad}‘: {quelle}")]
    Datei {
        pfad: PathBuf,
        #[source]
        quelle: io::Error,
    },
    #[error("Problem beim Lesen/Schreiben: {0}")]
    Io(#[from] io::Error),
    #[error("Datei ist kein gültiger Projektstand: {0}")]
    Json(#[from] serde_json::Error),
    #[error("In ‚{0}‘ liegt kein Projekt (es fehlt der Ordner ‚verlauf‘)")]
    KeinProjekt(PathBuf),
    #[error("‚{0}‘ gibt es schon und ist nicht leer – dort wird kein neues Projekt angelegt")]
    OrdnerBelegt(PathBuf),
    #[error("Version {0} gibt es nicht")]
    VersionFehlt(u32),
    #[error("Es gibt noch keine Version – erst einmal speichern")]
    NochKeineVersion,
    #[error("Variante „{0}“ gibt es nicht")]
    VarianteFehlt(String),
    #[error("Variante „{0}“ gibt es schon")]
    VarianteExistiert(String),
    #[error("Ungültiger Name für eine Variante: „{0}“")]
    VariantenameUngueltig(String),
    #[error("In Version {version} gibt es keine Spur ‚{spur}‘")]
    SpurFehlt { version: u32, spur: String },
    #[error("Sample ‚{0}‘ liegt nicht im Projekt – es muss zuerst übernommen werden")]
    SampleNichtAbgelegt(String),
    #[error("Der Plugin-Zustand von ‚{0}‘ liegt nicht im Projekt")]
    ZustandNichtAbgelegt(String),
    #[error("Gespeicherter Inhalt {0} ist beschädigt (Prüfsumme stimmt nicht)")]
    Beschaedigt(String),
    #[error(
        "Sicherungsplatte nicht erreichbar: ‚{0}‘ ist nicht angeschlossen oder nicht als Sicherungsziel eingerichtet"
    )]
    KeinSicherungsziel(PathBuf),
}

pub type Ergebnis<T> = Result<T, Fehler>;

/// Hängt einen Pfad an einen I/O-Fehler.
pub(crate) trait MitPfad<T> {
    fn mit_pfad(self, pfad: impl Into<PathBuf>) -> Ergebnis<T>;
}

impl<T> MitPfad<T> for io::Result<T> {
    fn mit_pfad(self, pfad: impl Into<PathBuf>) -> Ergebnis<T> {
        self.map_err(|quelle| Fehler::Datei {
            pfad: pfad.into(),
            quelle,
        })
    }
}
