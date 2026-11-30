//! Klartext für den Drummer (OSY-27): „Drummer ‚Techno · Treibend‘: komplexer, Hats aus“.
//!
//! Bewegt jemand den Drummer, schreibt er die Steps seines Musters neu. Im Vergleich steht
//! dann die Bewegung, nicht jede Zeile, die sich dadurch geändert hat. Ebenso ein Wechsel des
//! Werks-Kits: ein Satz statt zwölf ersetzter Samples.
//! Eigenes Modul; `vergleich_muster.rs` ruft nur [`muster`], [`muster_neu`] und [`kit`] auf.

use osynth_modell::drummer::{DrummerEinstellungen, Gruppe};
use osynth_modell::{DrumKit, Muster};

use crate::text::zahl_kurz;
use crate::vergleich::Art;

type Liste = Vec<(Art, String)>;

/// Ab diesem Unterschied gilt ein Regler als bewegt.
const SCHWELLE: f32 = 0.005;

fn richtung(alt: f32, neu: f32, mehr: &str, weniger: &str) -> Option<String> {
    if neu > alt + SCHWELLE {
        Some(mehr.to_string())
    } else if neu < alt - SCHWELLE {
        Some(weniger.to_string())
    } else {
        None
    }
}

/// Was sich an den Einstellungen geändert hat, in der Reihenfolge der Oberfläche: Stil, Feld,
/// Gruppen, Drehregler, Saat.
pub fn bewegungen(alt: &DrummerEinstellungen, neu: &DrummerEinstellungen) -> Vec<String> {
    let mut l = Vec::new();
    if alt.stil != neu.stil {
        l.push(format!("Stil {} statt {}", neu.stil.name(), alt.stil.name()));
    }
    l.extend(richtung(alt.laut, neu.laut, "lauter", "leiser"));
    l.extend(richtung(alt.komplex, neu.komplex, "komplexer", "einfacher"));
    for g in Gruppe::ALLE {
        let (a, n) = (alt.gruppe(g), neu.gruppe(g));
        if a.an != n.an {
            l.push(format!("{} {}", g.name(), if n.an { "an" } else { "aus" }));
        }
        l.extend(richtung(a.menge, n.menge, &format!("mehr {}", g.name()), &format!("weniger {}", g.name())));
    }
    match richtung(alt.fills.haeufigkeit, neu.fills.haeufigkeit, "mehr Fills", "weniger Fills") {
        Some(t) => l.push(t),
        None => l.extend(richtung(alt.fills.groesse, neu.fills.groesse, "größere Fills", "kleinere Fills")),
    }
    if alt.fills.phrase != neu.fills.phrase {
        l.push(format!("Fills alle {} Takte", neu.fills.phrase.takte()));
    }
    // ein Stilwechsel bringt den Swing des Stils mit: kein eigener Satz
    if (alt.swing - neu.swing).abs() > SCHWELLE && alt.stil == neu.stil {
        let p = |s: f32| format!("{} %", zahl_kurz((s as f64 * 100.0).round()));
        l.push(format!("Swing {} → {}", p(alt.swing), p(neu.swing)));
    }
    l.extend(richtung(alt.ghosts, neu.ghosts, "mehr Ghosts", "weniger Ghosts"));
    if alt.saat != neu.saat {
        l.push("neu gewürfelt".to_string());
    } else if alt.grundmuster != neu.grundmuster && alt.stil == neu.stil {
        l.push("anderes Grundmuster".to_string());
    }
    l
}

/// Ein neues Muster: mit eingeschaltetem Drummer heißt es Drummer.
pub fn muster_neu(m: &Muster) -> String {
    match m.drummer_an() {
        Some(e) => format!("Drummer ‚{}‘ neu ({})", m.name, e.stil.name()),
        None => format!("Muster ‚{}‘ neu", m.name),
    }
}

/// Änderungen am Drummer eines Musters. Liefert `true`, wenn damit alles gesagt ist (die
/// Steps hat der Drummer geschrieben bzw. sie klingen wie vorher); bei `false` beschreibt der
/// Aufrufer zusätzlich die Zeilen. `takt` = Länge eines Takts in Schlägen.
pub fn muster(l: &mut Liste, alt: &Muster, neu: &Muster, takt: f64) -> bool {
    let name = &neu.name;
    let umbenannt = |l: &mut Liste| {
        if alt.name != neu.name {
            l.push((Art::Geaendert, format!("Muster ‚{}‘ umbenannt in ‚{name}‘", alt.name)));
        }
    };
    match (alt.drummer_an(), neu.drummer_an()) {
        (None, None) => false,
        (None, Some(e)) => {
            umbenannt(l);
            let wieder = if alt.drummer.is_some() { "wieder " } else { "" };
            l.push((Art::Geaendert, format!("Muster ‚{name}‘: Drummer {wieder}eingeschaltet ({})", e.stil.name())));
            true
        }
        (Some(_), None) => {
            l.push((Art::Geaendert, format!("Muster ‚{name}‘: Drummer abgeschaltet, von Hand weiter")));
            // danach von Hand geänderte Steps beschreibt der Aufrufer; leere Zeilen, die mit dem
            // Abschalten wegfallen, sind keine Nachricht
            if alt.noten() == neu.noten() && alt.name == neu.name {
                return true;
            }
            false
        }
        (Some(a), Some(n)) => {
            let was = bewegungen(a, n);
            let laenge = alt.steps() != neu.steps() && alt.schritt == neu.schritt;
            if was.is_empty() && !laenge {
                // dieselben Einstellungen, andere Steps: Das beschreibt der Aufrufer Zeile für Zeile
                return false;
            }
            umbenannt(l);
            if !was.is_empty() {
                l.push((Art::Geaendert, format!("Drummer ‚{name}‘: {}", was.join(", "))));
            }
            if laenge {
                let takte = |m: &Muster| zahl_kurz(m.dauer() / takt.max(0.25));
                l.push((Art::Geaendert, format!("Drummer ‚{name}‘: Länge {} → {} Takte", takte(alt), takte(neu))));
            }
            true
        }
    }
}

/// Wechsel des Werks-Kits einer Spur. Liefert `true`, wenn damit alles gesagt ist.
pub fn kit(l: &mut Liste, spur: &str, alt: Option<&DrumKit>, neu: Option<&DrumKit>) -> bool {
    let Some(werk) = neu.and_then(|k| k.werk) else { return false };
    match alt {
        None => {
            l.push((Art::Neu, format!("Drum-Kit ‚{}‘ auf ‚{spur}‘ neu", werk.name())));
            true
        }
        Some(a) if a.klaenge.is_empty() => {
            l.push((Art::Geaendert, format!("Drum-Kit auf ‚{spur}‘: Werks-Kit ‚{}‘ geladen", werk.name())));
            true
        }
        Some(a) if a.werk != Some(werk) => {
            let vorher = a.werk.map(|w| format!(" statt ‚{}‘", w.name())).unwrap_or_default();
            l.push((Art::Geaendert, format!("Drum-Kit auf ‚{spur}‘: Werks-Kit ‚{}‘{vorher}", werk.name())));
            true
        }
        _ => false,
    }
}
