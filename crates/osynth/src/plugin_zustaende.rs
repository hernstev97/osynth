//! Warten auf die aktuellen Plugin-Zustände (OSY-51).
//!
//! Was den Projektstand auf die Platte bringt oder ersetzt, holt vorher die Zustände der
//! laufenden Plugins (`Befehl::PluginZustaendeHolen`): Strg+S, Beenden, Projektwechsel, Spur
//! duplizieren und hier die Autosicherung und das Wiederherstellen einer Version. Die Antworten
//! kommen als `Ereignis::PluginZustand`; gewartet wird höchstens [`FRIST`], ohne die Oberfläche
//! anzuhalten. Ein Plugin, das nicht rechtzeitig antwortet, behält seinen zuletzt abgelegten
//! Zustand.
use std::time::{Duration, Instant};

/// So lange höchstens auf die Plugins warten.
pub const FRIST: Duration = Duration::from_secs(2);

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
}
