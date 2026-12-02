//! Verfahren 12: Aliasing über Frequenz und Pegel. Jeder Ton wird wie bei den Obertönen
//! (Verfahren 3) ausgewertet; das Profil ordnet Alias-Summe und stärkste Alias-Linie nach
//! Eingangspegel und Frequenz.
use super::{harmonische, rechts_abweichung};
use crate::aufnahme::{Aufnahme, TonSegment};
use crate::ergebnis::{AliasPegel, Aliasprofil};
use crate::{DB_BODEN, db};

pub(super) fn auswerten(aufnahme: &Aufnahme, fenster: usize, segmente: &[TonSegment]) -> Aliasprofil {
    let fall = &aufnahme.fall;
    let mut pegel: Vec<(f64, AliasPegel)> = Vec::new();
    for s in segmente {
        let t = harmonische::ton(&aufnahme.antwort.l, fenster, s, fall.abtastrate as f64, fall.latenz_gemeldet as usize);
        // Töne mit derselben Amplitude gehören zu einem Pegel, in der Reihenfolge des Plans
        let platz = match pegel.iter().position(|(a, _)| *a == s.amplitude) {
            Some(i) => i,
            None => {
                pegel.push((s.amplitude, AliasPegel { pegel_ein_dbfs: db(s.amplitude), frequenz_hz: vec![], grundton_dbfs: vec![], thd_db: vec![], alias_db: vec![], staerkste_dbc: vec![], staerkste_hz: vec![] }));
                pegel.len() - 1
            }
        };
        let p = &mut pegel[platz].1;
        // stärkste Alias-Linie: höchster Pegel, bei Gleichstand die kleinste Ordnung
        let mut staerkste: Option<&crate::ergebnis::AliasAnteil> = None;
        for a in &t.alias {
            if staerkste.is_none_or(|b| a.pegel_dbfs > b.pegel_dbfs) {
                staerkste = Some(a);
            }
        }
        p.frequenz_hz.push(t.frequenz_hz);
        p.grundton_dbfs.push(t.grundton_dbfs);
        p.thd_db.push(t.thd_db);
        p.alias_db.push(t.alias_db);
        p.staerkste_dbc.push(staerkste.map(|a| a.pegel_dbfs - t.grundton_dbfs).unwrap_or(DB_BODEN));
        p.staerkste_hz.push(staerkste.map(|a| a.frequenz_hz).unwrap_or(0.0));
    }
    Aliasprofil { fenster, pegel: pegel.into_iter().map(|(_, p)| p).collect(), rechts_abweichung_dbfs: rechts_abweichung(&aufnahme.antwort) }
}
