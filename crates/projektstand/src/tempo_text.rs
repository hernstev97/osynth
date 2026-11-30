//! Klartext für Tempo- und Taktartwechsel (OSY-23) und Varispeed (OSY-22) im Versionsvergleich.
//!
//! Tempopunkte und Taktartwechsel haben keine IDs. Verglichen wird nach Lage: derselbe Schlag
//! bzw. Takt mit anderem Wert gilt als geändert; ein Eintrag, der an einer Stelle fehlt und mit
//! gleichem Wert an einer anderen auftaucht, gilt als verschoben.
use osynth_modell::{Projekt, Taktwechsel, TempoPunkt, Varispeed, VarispeedAnzeige};

use crate::text::{takt, zahl_kurz};
use crate::vergleich::Art;

fn gleich(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

fn bpm(x: f64) -> String {
    format!("{} BPM", zahl_kurz(x))
}

/// „Tempowechsel“ oder „Tempo-Rampe“ je nach Art des Punkts.
fn name(p: &TempoPunkt) -> &'static str {
    if p.rampe { "Tempo-Rampe" } else { "Tempowechsel" }
}

fn wert(p: &TempoPunkt) -> String {
    if p.rampe { format!("auf {}", bpm(p.bpm)) } else { bpm(p.bpm) }
}

/// Änderungen an Tempo-Spur und Taktartwechseln als Sätze.
pub(crate) fn vergleichen(alt: &Projekt, neu: &Projekt) -> Vec<(Art, String)> {
    let mut aus = Vec::new();
    let (ka, kn) = (alt.zeitkarte(), neu.zeitkarte());
    let wo_alt = |schlag: f64| takt(schlag, &ka);
    let wo_neu = |schlag: f64| takt(schlag, &kn);

    // ---------------------------------------------------------------- Tempopunkte
    let ordnen = |v: &[TempoPunkt]| {
        let mut v: Vec<TempoPunkt> = v.to_vec();
        v.sort_by(|a, b| a.schlag.total_cmp(&b.schlag));
        v
    };
    let (pa, pn) = (ordnen(&alt.tempo_punkte), ordnen(&neu.tempo_punkte));
    let mut weg: Vec<TempoPunkt> = Vec::new();
    for a in &pa {
        match pn.iter().find(|n| gleich(n.schlag, a.schlag)) {
            Some(n) => {
                if !gleich(a.bpm, n.bpm) {
                    aus.push((Art::Geaendert, format!("{} bei {}: {} → {}", name(n), wo_neu(n.schlag), zahl_kurz(a.bpm), bpm(n.bpm))));
                }
                if a.rampe != n.rampe {
                    let wie = if n.rampe { "jetzt als Rampe vom vorigen Punkt" } else { "jetzt als Sprung" };
                    aus.push((Art::Geaendert, format!("Tempowechsel bei {}: {wie}", wo_neu(n.schlag))));
                }
            }
            None => weg.push(*a),
        }
    }
    for n in pn.iter().filter(|n| !pa.iter().any(|a| gleich(a.schlag, n.schlag))) {
        // gleicher Wert, andere Stelle: verschoben
        if let Some(i) = weg.iter().position(|a| gleich(a.bpm, n.bpm) && a.rampe == n.rampe) {
            let a = weg.remove(i);
            aus.push((Art::Geaendert, format!("{} ({}) verschoben: {} → {}", name(n), bpm(n.bpm), wo_alt(a.schlag), wo_neu(n.schlag))));
        } else {
            aus.push((Art::Neu, format!("{} bei {} neu: {}", name(n), wo_neu(n.schlag), wert(n))));
        }
    }
    for a in weg {
        aus.push((Art::Geloescht, format!("{} bei {} entfernt ({})", name(&a), wo_alt(a.schlag), bpm(a.bpm))));
    }

    // ---------------------------------------------------------------- Taktartwechsel
    let ordnen = |v: &[Taktwechsel]| {
        let mut v: Vec<Taktwechsel> = v.to_vec();
        v.sort_by_key(|w| w.takt);
        v
    };
    let (wa, wn) = (ordnen(&alt.taktwechsel), ordnen(&neu.taktwechsel));
    let art = |w: &Taktwechsel| format!("{}/{}", w.zaehler, w.nenner);
    let mut weg: Vec<Taktwechsel> = Vec::new();
    for a in &wa {
        match wn.iter().find(|n| n.takt == a.takt) {
            Some(n) if n != a => aus.push((Art::Geaendert, format!("Taktart ab Takt {}: {} → {}", n.takt, art(a), art(n)))),
            Some(_) => {}
            None => weg.push(*a),
        }
    }
    for n in wn.iter().filter(|n| !wa.iter().any(|a| a.takt == n.takt)) {
        if let Some(i) = weg.iter().position(|a| a.zaehler == n.zaehler && a.nenner == n.nenner) {
            let a = weg.remove(i);
            aus.push((Art::Geaendert, format!("Taktartwechsel auf {} verschoben: Takt {} → {}", art(n), a.takt, n.takt)));
        } else {
            aus.push((Art::Neu, format!("Taktart ab Takt {} neu: {}", n.takt, art(n))));
        }
    }
    for a in weg {
        aus.push((Art::Geloescht, format!("Taktartwechsel bei Takt {} entfernt ({})", a.takt, art(&a))));
    }

    // ---------------------------------------------------------------- Varispeed (OSY-22)
    let (va, vn) = (alt.varispeed, neu.varispeed);
    let prozent = |v: &Varispeed| {
        let p = v.faktor_eingestellt() * 100.0 - 100.0;
        format!("{}{} %", if p > 0.0 { "+" } else { "" }, zahl_kurz(p))
    };
    if va.an != vn.an {
        if vn.an {
            aus.push((Art::Geaendert, format!("Varispeed an: {} ({})", prozent(&vn), vn.modus.text())));
        } else {
            aus.push((Art::Geaendert, "Varispeed aus".into()));
        }
    } else {
        if va.prozent != vn.prozent {
            aus.push((Art::Geaendert, format!("Varispeed {} → {}{}", prozent(&va), prozent(&vn), if vn.an { "" } else { " (ausgeschaltet)" })));
        }
        if va.modus != vn.modus {
            aus.push((Art::Geaendert, format!("Varispeed-Modus: {} → {}", va.modus.text(), vn.modus.text())));
        }
    }
    if va.anzeige != vn.anzeige {
        let name = |a: VarispeedAnzeige| match a {
            VarispeedAnzeige::Prozent => "Prozent",
            VarispeedAnzeige::Tempo => "Tempo",
            VarispeedAnzeige::Verstimmung => "Verstimmung",
        };
        aus.push((Art::Geaendert, format!("Varispeed-Anzeige: {} → {}", name(va.anzeige), name(vn.anzeige))));
    }
    aus
}
