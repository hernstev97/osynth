//! Zustand der Oberfläche, den mehrere Teile teilen (nicht Teil des Projekts).

/// Was ausgewählt ist.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Auswahl {
    /// ausgewählte Spur (ID); bestimmt Geräte-Kette und Editor
    pub spur: Option<String>,
    /// Mehrfachauswahl von Spuren (OSY-31, z. B. für Strg+Umschalt+D Stapel anlegen)
    pub spuren: Vec<String>,
    /// ausgewählte Clips (IDs)
    pub clips: Vec<String>,
    /// ausgewählter Bus (ID), wenn im Mixer ein Bus angeklickt ist
    pub bus: Option<String>,
    /// ausgewählter Drum-Kit-Zeilenkanal (Spur-ID, Klang-ID) im Mixer / Geräte-Reiter (OSY-91)
    pub kit_zeile: Option<(String, String)>,
    /// ausgewählter Multi-Out-Neben-Ausgang (Spur-ID, Ausgang-ID) im Mixer / Geräte-Reiter (OSY-34)
    pub neben_ausgang: Option<(String, String)>,
}

impl Auswahl {
    /// Ist die Spur `id` (allein oder als Teil einer Mehrfachauswahl) ausgewählt?
    pub fn ist_spur_gewaehlt(&self, id: &str) -> bool {
        self.spur.as_deref() == Some(id) || self.spuren.iter().any(|x| x == id)
    }

    /// Alle gewählten Spuren (Mehrfachauswahl, sonst `[spur]`).
    pub fn gewaehlte_spuren(&self) -> Vec<String> {
        let mut v = self.spuren.clone();
        if let Some(s) = &self.spur
            && !v.iter().any(|x| x == s)
        {
            v.push(s.clone());
        }
        v
    }

    /// Einzelne Spur wählen (hebt Mehrfachauswahl auf).
    pub fn spur_setzen(&mut self, id: String) {
        self.spuren = vec![id.clone()];
        self.spur = Some(id);
        self.bus = None;
        self.kit_zeile = None;
        self.neben_ausgang = None;
    }

    /// Spur zur Mehrfachauswahl hinzufügen oder daraus entfernen (Strg+Klick).
    pub fn spur_umschalten(&mut self, id: String) {
        if let Some(s) = self.spur.clone()
            && !self.spuren.iter().any(|x| x == &s)
        {
            self.spuren.push(s);
        }
        if let Some(pos) = self.spuren.iter().position(|x| x == &id) {
            self.spuren.remove(pos);
            if self.spur.as_deref() == Some(id.as_str()) {
                self.spur = self.spuren.last().cloned();
            }
        } else {
            self.spuren.push(id.clone());
            self.spur = Some(id);
        }
        self.bus = None;
        self.kit_zeile = None;
        self.neben_ausgang = None;
    }

    /// Bereich von Anker-Spur bis Ziel-Spur wählen (Umschalt+Klick).
    pub fn spur_bereich(&mut self, alle_ids: &[String], ziel: &str) {
        let Some(b) = alle_ids.iter().position(|id| id == ziel) else {
            self.spur_setzen(ziel.to_string());
            return;
        };
        let a = self.spur.as_deref().and_then(|s| alle_ids.iter().position(|id| id == s)).unwrap_or(b);
        let (von, bis) = if a <= b { (a, b) } else { (b, a) };
        self.spuren = alle_ids[von..=bis].to_vec();
        self.spur = Some(ziel.to_string());
        self.bus = None;
        self.kit_zeile = None;
        self.neben_ausgang = None;
    }
}

/// Reiter des unteren Bereichs (Version F: Mixer · Geräte · Editor).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UntenReiter {
    #[default]
    Mixer,
    Geraete,
    Editor,
}
