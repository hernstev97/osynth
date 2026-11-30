//! Klartext für Änderungen an der Automation eines Kanals (OSY-21): Modus, neue, geänderte und
//! gelöschte Kurven. Kurven werden über ihr Ziel einander zugeordnet.
use super::{Ort, Sammler};
use osynth_modell::{AutomationsZiel, Kanal, Kurve};

/// „5 Punkte“ / „1 Punkt“
fn punkte(n: usize) -> String {
    if n == 1 { "1 Punkt".into() } else { format!("{n} Punkte") }
}

impl Sammler<'_> {
    /// Name eines Ziels: „Lautstärke“, „Send → ‚Hall‘“, „‚Serum 2‘ › Filter Cutoff“.
    fn automation_ziel(&self, ziel: &AutomationsZiel, alt: &Kanal, neu: &Kanal) -> String {
        match ziel {
            AutomationsZiel::Lautstaerke => "Lautstärke".into(),
            AutomationsZiel::Pan => "Pan".into(),
            AutomationsZiel::Stumm => "Stumm".into(),
            AutomationsZiel::Send { send } => {
                let s = neu.sends.iter().chain(alt.sends.iter()).find(|s| &s.id == send);
                match s {
                    Some(s) => format!("Send → {}", self.busname(&s.ziel)),
                    None => "Send".into(),
                }
            }
            AutomationsZiel::Parameter { plugin, param } => {
                let Some(g) = neu.geraete.iter().chain(alt.geraete.iter()).find(|g| &g.id == plugin) else {
                    return format!("Parameter {param}");
                };
                let name = g.parameter.iter().find(|p| p.id == *param).map(|p| p.name.as_str()).filter(|n| !n.is_empty());
                match name {
                    Some(n) => format!("‚{}‘ › {n}", g.name),
                    None => format!("‚{}‘ › Parameter {param}", g.name),
                }
            }
        }
    }

    pub(super) fn automation(&mut self, ort: &Ort, alt: &Kanal, neu: &Kanal) {
        let (a, n) = (&alt.automation, &neu.automation);
        if a.modus != n.modus {
            self.geaendert(format!("Automation {}: Modus {} → {}", ort.auf, a.modus.name(), n.modus.name()));
        }
        for k in &n.kurven {
            let ziel = self.automation_ziel(&k.ziel, alt, neu);
            match a.kurve(&k.ziel) {
                None if k.punkte.is_empty() => self.neu(format!("Automation {ziel} {}: Unterspur angelegt", ort.auf)),
                None => self.neu(format!("Automation {ziel} {} neu ({})", ort.auf, punkte(k.punkte.len()))),
                Some(v) if v.punkte != k.punkte => {
                    let was = match (v.punkte.len(), k.punkte.len()) {
                        (0, m) => format!("{} gezeichnet", punkte(m)),
                        (_, 0) => "alle Punkte gelöscht".into(),
                        (x, m) if x == m => punkte(m),
                        (x, m) => format!("{} statt {x}", punkte(m)),
                    };
                    self.geaendert(format!("Automation {ziel} {} geändert ({was})", ort.auf));
                }
                Some(_) => {}
            }
        }
        for k in &a.kurven {
            if n.kurve(&k.ziel).is_none() {
                let ziel = self.automation_ziel(&k.ziel, alt, neu);
                self.geloescht(format!("Automation {ziel} {} gelöscht", ort.auf));
            }
        }
        // nur die Reihenfolge der Unterspuren
        let gemeinsam = |x: &[Kurve], y: &[Kurve]| -> Vec<AutomationsZiel> { x.iter().filter(|k| y.iter().any(|q| q.ziel == k.ziel)).map(|k| k.ziel.clone()).collect() };
        if gemeinsam(&a.kurven, &n.kurven) != gemeinsam(&n.kurven, &a.kurven) {
            self.geaendert(format!("Automation {}: Reihenfolge der Unterspuren geändert", ort.auf));
        }
    }
}
