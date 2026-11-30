//! Rückgängig und Wiederholen über Schnappschüsse des Projekts.
//!
//! Die Oberfläche ändert das Projekt direkt (auch Teile von C2: Fader, Pan …). Am Ende
//! jedes Bildes vergleicht [`Verlauf::bild_ende`] das Projekt mit dem letzten festen Stand.
//! Hat es sich geändert und ist keine Maustaste mehr gedrückt, wird der alte Stand zu einem
//! Schritt. Ein Ziehen über viele Bilder ergibt so genau einen Schritt.
use osynth_modell::{Inhalt, Projekt};

/// Höchstens so viele Schritte zurück.
pub const MAX_SCHRITTE: usize = 300;

#[derive(Debug)]
pub struct Verlauf {
    stand: Projekt,
    zurueck: Vec<Projekt>,
    vor: Vec<Projekt>,
}

impl Verlauf {
    pub fn neu(projekt: &Projekt) -> Self {
        Verlauf { stand: projekt.clone(), zurueck: Vec::new(), vor: Vec::new() }
    }

    /// Verlauf verwerfen (neues Projekt geöffnet, Version wiederhergestellt).
    pub fn zuruecksetzen(&mut self, projekt: &Projekt) {
        *self = Verlauf::neu(projekt);
    }

    /// Am Ende jedes Bildes aufrufen. `haelt` = gerade wird gezogen oder getippt; dann
    /// wartet der Verlauf, bis die Geste fertig ist. Liefert true, wenn ein Schritt entstand.
    pub fn bild_ende(&mut self, projekt: &Projekt, haelt: bool) -> bool {
        if haelt || *projekt == self.stand {
            return false;
        }
        let alt = std::mem::replace(&mut self.stand, projekt.clone());
        self.zurueck.push(alt);
        if self.zurueck.len() > MAX_SCHRITTE {
            self.zurueck.remove(0);
        }
        self.vor.clear();
        true
    }

    /// Plugin-Zustand, den die Engine geliefert hat, aus dem Projekt übernehmen, ohne einen
    /// Schritt anzulegen (OSY-53: Strg+Z nach dem Löschen einer Spur bringt ihre Plugins mit
    /// dem Zustand von eben zurück). Siehe [`Verlauf::zustand_uebernehmen`].
    pub fn plugin_zustand_uebernehmen(&mut self, projekt: &Projekt, plugin_id: &str) {
        let neu = projekt.kanaele().flat_map(|(_, k)| k.geraete.iter()).find(|g| g.id == plugin_id).and_then(|g| g.zustand.clone());
        if let Some(z) = neu {
            self.zustand_uebernehmen(plugin_id, &z);
        }
    }

    /// Neuer Zustand eines Plugins, vom Plugin selbst geholt (OSY-51): gilt in allen Schritten,
    /// legt keinen eigenen an. Rückgängig nimmt so nie einen Plugin-Zustand zurück (das Plugin
    /// behält seinen Stand, das Modell soll ihn nicht verlieren), und das regelmäßige Holen
    /// füllt den Verlauf nicht mit leeren Schritten.
    pub fn zustand_uebernehmen(&mut self, plugin_id: &str, inhalt: &Inhalt) {
        for p in std::iter::once(&mut self.stand).chain(self.zurueck.iter_mut()).chain(self.vor.iter_mut()) {
            let kanaele = p.spuren.iter_mut().map(|s| &mut s.kanal).chain(p.busse.iter_mut().map(|b| &mut b.kanal)).chain(std::iter::once(&mut p.master));
            for g in kanaele.flat_map(|k| k.geraete.iter_mut()).filter(|g| g.id == plugin_id) {
                g.zustand = Some(inhalt.clone());
            }
        }
    }

    pub fn kann_zurueck(&self) -> bool {
        !self.zurueck.is_empty()
    }

    pub fn kann_vor(&self) -> bool {
        !self.vor.is_empty()
    }

    /// Einen Schritt zurück. Noch nicht festgehaltene Änderungen im Projekt werden vorher
    /// selbst zu einem Schritt, damit „Wiederholen“ sie zurückbringt.
    pub fn zurueck(&mut self, projekt: &mut Projekt) -> bool {
        self.bild_ende(projekt, false);
        let Some(alt) = self.zurueck.pop() else { return false };
        self.vor.push(std::mem::replace(&mut self.stand, alt));
        *projekt = self.stand.clone();
        true
    }

    pub fn vor(&mut self, projekt: &mut Projekt) -> bool {
        self.bild_ende(projekt, false);
        let Some(neu) = self.vor.pop() else { return false };
        self.zurueck.push(std::mem::replace(&mut self.stand, neu));
        *projekt = self.stand.clone();
        true
    }

    pub fn schritte(&self) -> (usize, usize) {
        (self.zurueck.len(), self.vor.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ziehen_ist_ein_schritt() {
        let mut p = Projekt::neu("T", 120.0);
        let mut v = Verlauf::neu(&p);
        // Ziehen über mehrere Bilder
        for t in [121.0, 122.0, 125.0] {
            p.tempo = t;
            assert!(!v.bild_ende(&p, true));
        }
        assert!(v.bild_ende(&p, false));
        assert_eq!(v.schritte(), (1, 0));
        // nichts geändert: kein Schritt
        assert!(!v.bild_ende(&p, false));
        assert!(v.zurueck(&mut p));
        assert_eq!(p.tempo, 120.0);
        assert!(v.vor(&mut p));
        assert_eq!(p.tempo, 125.0);
        assert!(!v.vor(&mut p));
    }

    /// OSY-51: Ein geholter Plugin-Zustand ist kein Schritt, und Rückgängig nimmt ihn nicht zurück.
    #[test]
    fn plugin_zustand_kein_schritt() {
        let mut p = Projekt::neu("T", 120.0);
        let id = p.spur_hinzufuegen("Synth", osynth_modell::SpurArt::Midi).kanal.plugin_hinzufuegen(osynth_modell::PluginFormat::Clap, "x.clap", "x", "X").id.clone();
        let mut v = Verlauf::neu(&p);
        p.tempo = 100.0;
        v.bild_ende(&p, false);
        // Zustand kommt vom Plugin (wie App bei `Ereignis::PluginZustand`)
        let z = Inhalt::von_bytes(b"zustand 1");
        p.spuren[0].kanal.geraete[0].zustand = Some(z.clone());
        v.zustand_uebernehmen(&id, &z);
        assert!(!v.bild_ende(&p, false), "kein eigener Schritt");
        assert_eq!(v.schritte(), (1, 0));
        // Rückgängig: Tempo zurück, Zustand bleibt
        v.zurueck(&mut p);
        assert_eq!(p.tempo, 120.0);
        assert_eq!(p.spuren[0].kanal.geraete[0].zustand, Some(z.clone()));
        v.vor(&mut p);
        assert_eq!(p.spuren[0].kanal.geraete[0].zustand, Some(z));
    }

    #[test]
    fn plugin_zustand_ohne_schritt() {
        use osynth_modell::{Inhalt, PluginFormat, SpurArt};
        let mut p = Projekt::neu("T", 120.0);
        let id = p.spur_hinzufuegen("Bass", SpurArt::Midi).kanal.plugin_hinzufuegen(PluginFormat::Clap, "/s", "serum", "Serum").id.clone();
        let mut v = Verlauf::neu(&p);
        // Engine liefert den Zustand: kein Schritt
        p.spuren[0].kanal.geraete[0].zustand = Some(Inhalt::von_bytes(b"jetzt"));
        v.plugin_zustand_uebernehmen(&p, &id);
        assert!(!v.bild_ende(&p, false), "Plugin-Zustand darf kein Schritt sein");
        // Spur löschen, Strg+Z: Plugin mit dem Zustand von eben
        p.spuren.clear();
        assert!(v.bild_ende(&p, false));
        assert!(v.zurueck(&mut p));
        assert_eq!(p.spuren[0].kanal.geraete[0].zustand, Some(Inhalt::von_bytes(b"jetzt")));
        assert!(!v.kann_zurueck());
    }

    #[test]
    fn neue_aenderung_verwirft_vor() {
        let mut p = Projekt::neu("T", 120.0);
        let mut v = Verlauf::neu(&p);
        p.spur_hinzufuegen("A", osynth_modell::SpurArt::Audio);
        v.bild_ende(&p, false);
        p.tempo = 90.0;
        v.bild_ende(&p, false);
        v.zurueck(&mut p);
        assert_eq!(p.tempo, 120.0);
        assert_eq!(p.spuren.len(), 1);
        p.titel = "X".into();
        v.bild_ende(&p, false);
        assert!(!v.kann_vor());
        v.zurueck(&mut p);
        v.zurueck(&mut p);
        assert!(p.spuren.is_empty());
        assert_eq!(p.titel, "T");
    }

    #[test]
    fn offene_aenderung_beim_zurueck() {
        let mut p = Projekt::neu("T", 120.0);
        let mut v = Verlauf::neu(&p);
        p.tempo = 100.0; // noch nicht festgehalten
        v.zurueck(&mut p);
        assert_eq!(p.tempo, 120.0);
        v.vor(&mut p);
        assert_eq!(p.tempo, 100.0);
    }
}
