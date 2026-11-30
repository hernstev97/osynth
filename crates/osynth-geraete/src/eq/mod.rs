//! Kanal-EQ (OSY-29): bis zu 24 Bänder, jede Kurve entspricht bis zur halben Abtastrate ihrem
//! analogen Vorbild ([`soll`]), dynamische Bänder hören auf das eigene Signal oder die
//! externe Sidechain.
//!
//! PLATZHALTER: Dieses Gerät reicht das Signal durch und wendet nur den Ausgangspegel an. Das
//! Paket „EQ-DSP“ ersetzt es. Die Soll-Kurven in [`soll`] gelten schon (Vertrag für Oberfläche
//! und Messung).
use crate::{Anzeige, Geraet};
use osynth_modell::eq_param;

pub mod soll;

pub struct KanalEq {
    ausgang: f32,
    ziel: f32,
    schritt: f32,
}

impl KanalEq {
    pub fn neu(abtastrate: f64, max_block: usize) -> KanalEq {
        let _ = max_block;
        KanalEq { ausgang: 1.0, ziel: 1.0, schritt: (1.0 / (0.02 * abtastrate)) as f32 }
    }
}

impl Geraet for KanalEq {
    fn parameter(&mut self, id: u32, wert: f64) {
        if id == eq_param::AUSGANG {
            self.ziel = 10f64.powf(wert / 20.0) as f32;
        }
    }

    fn einrasten(&mut self) {
        self.ausgang = self.ziel;
    }

    fn prozess(&mut self, l: &mut [f32], r: &mut [f32], _sidechain: Option<[&[f32]; 2]>, _anzeige: &Anzeige) {
        for (a, b) in l.iter_mut().zip(r.iter_mut()) {
            let d = self.ziel - self.ausgang;
            self.ausgang += d.clamp(-self.schritt, self.schritt);
            *a *= self.ausgang;
            *b *= self.ausgang;
        }
    }

    fn zuruecksetzen(&mut self) {}
}
