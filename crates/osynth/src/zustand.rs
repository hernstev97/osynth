//! Zustand der Oberfläche, den mehrere Teile teilen (nicht Teil des Projekts).

/// Was ausgewählt ist.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Auswahl {
    /// ausgewählte Spur (ID); bestimmt Geräte-Kette und Editor
    pub spur: Option<String>,
    /// ausgewählte Clips (IDs)
    pub clips: Vec<String>,
    /// ausgewählter Bus (ID), wenn im Mixer ein Bus angeklickt ist
    pub bus: Option<String>,
    /// ausgewählter Drum-Kit-Zeilenkanal (Spur-ID, Klang-ID) im Mixer / Geräte-Reiter (OSY-91)
    pub kit_zeile: Option<(String, String)>,
}

/// Reiter des unteren Bereichs (Version F: Mixer · Geräte · Editor).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UntenReiter {
    #[default]
    Mixer,
    Geraete,
    Editor,
}
