//! Tempo und Taktart an einer Stelle ändern (OSY-23): die Rechnung hinter den Feldern der
//! Kopfzeile, ohne Bild. Wie in Logic ändert das Feld den Wert, der an der Abspielposition
//! gilt: den letzten Tempopunkt bzw. Taktartwechsel davor, sonst den Wert am Songanfang.
use osynth_modell::{Projekt, Taktart, Takte};

/// Der Tempowert, den das Tempo-Feld an der Stelle `schlag` ändert: der des letzten Punkts bei
/// oder vor `schlag`, sonst das Tempo am Songanfang. (Mitten in einer Rampe zeigt die
/// Kopfzeile das laufende Tempo; geändert wird der Punkt, von dem die Rampe ausgeht.)
pub fn tempo_wert(p: &Projekt, schlag: f64) -> f64 {
    match tempo_punkt(p, schlag) {
        Some(i) => p.tempo_punkte[i].bpm,
        None => osynth_modell::tempo::tempo_gueltig(p.tempo),
    }
}

/// Index des letzten Tempopunkts bei oder vor `schlag`.
pub fn tempo_punkt(p: &Projekt, schlag: f64) -> Option<usize> {
    p.tempo_punkte
        .iter()
        .enumerate()
        .filter(|(_, x)| x.schlag.is_finite() && x.schlag > 0.0 && x.schlag <= schlag + 1e-9)
        .max_by(|a, b| a.1.schlag.total_cmp(&b.1.schlag).then(a.0.cmp(&b.0)))
        .map(|(i, _)| i)
}

/// Tempo setzen, das an der Stelle `schlag` gilt.
pub fn tempo_setzen(p: &mut Projekt, schlag: f64, bpm: f64) {
    match tempo_punkt(p, schlag) {
        Some(i) => p.tempo_punkte[i].bpm = bpm,
        None => p.tempo = bpm,
    }
}

/// Taktart setzen, die an der Stelle `schlag` gilt (der Wechsel davor oder der Songanfang).
pub fn taktart_setzen(p: &mut Projekt, schlag: f64, t: Taktart) {
    let zk = p.zeitkarte();
    let hier = zk.takt_bei(schlag.max(0.0));
    let takt = zk.taktarten().filter(|a| a.nummer <= hier.nummer).last().map(|a| a.nummer).unwrap_or(1);
    p.taktart_setzen(takt.max(1) as u32, t);
}

/// Nenner, durch die das Taktart-Feld beim Ziehen läuft.
pub const NENNER: [u8; 5] = [2, 4, 8, 16, 32];

/// Ein Schritt am Taktart-Feld: Zähler ±1 (1 bis 32) oder der nächste Nenner.
pub fn taktart_schritt(t: Taktart, nenner: bool, schritt: i32) -> Taktart {
    if nenner {
        let i = NENNER.iter().position(|&n| n >= t.nenner).unwrap_or(NENNER.len() - 1) as i32;
        Taktart { zaehler: t.zaehler, nenner: NENNER[(i + schritt).clamp(0, NENNER.len() as i32 - 1) as usize] }
    } else {
        Taktart { zaehler: (t.zaehler as i32 + schritt).clamp(1, 32) as u8, nenner: t.nenner }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{Taktwechsel, TempoPunkt};

    #[test]
    fn tempo_an_der_stelle() {
        let mut p = Projekt::neu("T", 120.0);
        p.tempo_punkte = vec![TempoPunkt { schlag: 8.0, bpm: 90.0, rampe: false }, TempoPunkt { schlag: 16.0, bpm: 140.0, rampe: true }];
        assert_eq!(tempo_wert(&p, 4.0), 120.0);
        assert_eq!(tempo_wert(&p, 8.0), 90.0);
        assert_eq!(tempo_wert(&p, 12.0), 90.0, "in der Rampe: der Punkt, von dem sie ausgeht");
        tempo_setzen(&mut p, 12.0, 100.0);
        assert_eq!((p.tempo, p.tempo_punkte[0].bpm, p.tempo_punkte[1].bpm), (120.0, 100.0, 140.0));
        tempo_setzen(&mut p, 0.0, 111.0);
        assert_eq!(p.tempo, 111.0);
        tempo_setzen(&mut p, 99.0, 150.0);
        assert_eq!(p.tempo_punkte[1].bpm, 150.0);
    }

    #[test]
    fn taktart_an_der_stelle() {
        let mut p = Projekt::neu("T", 120.0);
        p.taktwechsel = vec![Taktwechsel { takt: 3, zaehler: 3, nenner: 4 }];
        // Schlag 9 liegt in Takt 3 (ab Schlag 8): der Wechsel dort wird geändert
        taktart_setzen(&mut p, 9.0, Taktart { zaehler: 7, nenner: 8 });
        assert_eq!(p.taktwechsel, vec![Taktwechsel { takt: 3, zaehler: 7, nenner: 8 }]);
        assert_eq!(p.taktart, Taktart::default());
        // davor: die Taktart am Songanfang
        taktart_setzen(&mut p, 2.0, Taktart { zaehler: 6, nenner: 8 });
        assert_eq!(p.taktart, Taktart { zaehler: 6, nenner: 8 });
        assert_eq!(p.taktwechsel.len(), 1);
    }

    /// Der gemeldete Fehler: Am Taktart-Feld ließ sich nur der Zähler ändern.
    #[test]
    fn zaehler_und_nenner() {
        let t = Taktart { zaehler: 4, nenner: 4 };
        assert_eq!(taktart_schritt(t, false, 1), Taktart { zaehler: 5, nenner: 4 });
        assert_eq!(taktart_schritt(t, true, 1), Taktart { zaehler: 4, nenner: 8 });
        assert_eq!(taktart_schritt(t, true, -1), Taktart { zaehler: 4, nenner: 2 });
        assert_eq!(taktart_schritt(Taktart { zaehler: 4, nenner: 32 }, true, 1).nenner, 32);
        assert_eq!(taktart_schritt(Taktart { zaehler: 4, nenner: 2 }, true, -1).nenner, 2);
        assert_eq!(taktart_schritt(Taktart { zaehler: 32, nenner: 4 }, false, 1).zaehler, 32);
        assert_eq!(taktart_schritt(Taktart { zaehler: 1, nenner: 4 }, false, -1).zaehler, 1);
    }
}
