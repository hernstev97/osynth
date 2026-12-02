//! Warten auf die aktuellen Plugin-Zustände (OSY-51).
//!
//! Was den Projektstand auf die Platte bringt oder ersetzt, holt vorher die Zustände der
//! laufenden Plugins (`Befehl::PluginZustaendeHolen`): Strg+S, Beenden, Projektwechsel, Spur
//! duplizieren und hier die Autosicherung und das Wiederherstellen einer Version. Die Antworten
//! kommen als `Ereignis::PluginZustand`; gewartet wird höchstens [`FRIST`], ohne die Oberfläche
//! anzuhalten. Ein Plugin, das nicht rechtzeitig antwortet, behält seinen zuletzt abgelegten
//! Zustand.
use osynth_engine::PluginZustand;
use osynth_modell::Projekt;
use std::collections::HashSet;
use std::time::{Duration, Instant};

/// So lange höchstens auf die Plugins warten.
pub const FRIST: Duration = Duration::from_secs(2);

/// IDs der laufenden Plugins, deren Zustand sich holen lässt (`plugins` = `Status::plugins`).
/// Eigene Geräte (OSY-29, `Plugin::eigen`) zählen nicht: Die Engine meldet sie als `Laeuft`,
/// sie haben aber keinen Plugin-Zustand (ihre Einstellungen stehen im Projekt), und auf
/// `Befehl::PluginZustaendeHolen` käme für sie nie eine Antwort.
pub fn laufende(plugins: &[(String, PluginZustand)], projekt: &Projekt) -> Vec<String> {
    let eigen: HashSet<&str> = projekt.plugins().filter(|(_, g)| g.eigen.is_some()).map(|(_, g)| g.id.as_str()).collect();
    plugins.iter().filter(|(id, z)| *z == PluginZustand::Laeuft && !eigen.contains(id.as_str())).map(|(id, _)| id.clone()).collect()
}

/// Ein Vorgang, der auf Plugin-Zustände wartet; `danach` sagt, was dann geschieht.
#[derive(Debug)]
pub struct Warten<T> {
    pub danach: T,
    offen: Vec<String>,
    seit: Instant,
}

impl<T> Warten<T> {
    pub fn neu(danach: T, offen: Vec<String>) -> Self {
        Warten { danach, offen, seit: Instant::now() }
    }

    /// Zustand von `plugin_id` ist angekommen.
    pub fn da(&mut self, plugin_id: &str) {
        self.offen.retain(|id| id != plugin_id);
    }

    pub fn wartet_auf(&self, plugin_id: &str) -> bool {
        self.offen.iter().any(|id| id == plugin_id)
    }

    pub fn fertig(&self) -> bool {
        self.offen.is_empty() || self.seit.elapsed() > FRIST
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fertig_wenn_alle_da() {
        let mut w = Warten::neu(7u32, vec!["a".into(), "b".into()]);
        assert!(!w.fertig());
        w.da("a");
        assert!(!w.fertig());
        w.da("x");
        w.da("b");
        assert!(w.fertig());
        assert_eq!(w.danach, 7);
        assert!(Warten::neu((), Vec::new()).fertig());
    }

    /// OSY-29: Eigene Geräte sind `Laeuft`, haben aber keinen Zustand zum Holen. Zählten sie
    /// mit, wartete jedes Sichern die volle Frist auf eine Antwort, die nie kommt.
    #[test]
    fn eigene_geraete_zaehlen_nicht() {
        use osynth_modell::{EigenArt, PluginFormat, SpurArt};
        let mut p = Projekt::neu("t", 120.0);
        let s = p.spur_hinzufuegen("A", SpurArt::Audio);
        let eq = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::KanalEq).id.clone();
        let fremd = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/x.clap", "x", "X").id.clone();
        let laedt = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, "/y.clap", "y", "Y").id.clone();
        let komp = p.master.eigenes_geraet_hinzufuegen(EigenArt::Kompressor).id.clone();
        let status = vec![
            (eq, PluginZustand::Laeuft),
            (fremd.clone(), PluginZustand::Laeuft),
            (laedt, PluginZustand::Laedt),
            (komp, PluginZustand::Laeuft),
        ];
        assert_eq!(laufende(&status, &p), vec![fremd]);
        // nur eigene Geräte: nichts zu holen, das Sichern wartet nicht
        assert!(Warten::neu((), laufende(&status[..1], &p)).fertig());
    }
}
