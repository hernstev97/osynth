//! Klartext für den Step-Sequencer (OSY-26): Änderungen an Mustern, Zeilen und am Drum-Kit
//! einer Spur, z. B. „Muster ‚Beat A‘: ‚Kick‘ geändert (5 statt 4 Steps)“.
//! Eigenes Modul; `vergleich.rs` ruft nur [`muster`], [`kit`] und [`clip`] auf.

use osynth_modell::{ClipInhalt, DrumKit, Klang, Muster, MusterClip, Projekt, Spur, Zeile};

use crate::text::{db, halbtoene, pan, zahl_kurz};
use crate::vergleich::Art;

type Liste = Vec<(Art, String)>;

fn steps(n: usize) -> String {
    if n == 1 { "1 Step".into() } else { format!("{n} Steps") }
}

/// Notenname in Logic-Zählung (60 = C3), wie in der Oberfläche.
fn ton(t: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "H"];
    let oktave = t as i32 / 12 - 2;
    let o = if oktave < 0 { format!("\u{2212}{}", -oktave) } else { oktave.to_string() };
    format!("{}{}", N[t as usize % 12], o)
}

/// Muster des Projekts: neu, gelöscht, umbenannt, Schrittweite, Länge, Swing und je Zeile,
/// was sich geändert hat.
pub fn muster(alt: &Projekt, neu: &Projekt) -> Liste {
    let mut l = Liste::new();
    for m in &neu.muster {
        match alt.muster.iter().find(|a| a.id == m.id) {
            None => l.push((Art::Neu, crate::vergleich_drummer::muster_neu(m))),
            Some(a) => eins(&mut l, a, m, neu.taktart.schlaege_pro_takt()),
        }
    }
    for a in &alt.muster {
        if !neu.muster.iter().any(|m| m.id == a.id) {
            l.push((Art::Geloescht, format!("Muster ‚{}‘ gelöscht", a.name)));
        }
    }
    l
}

fn eins(l: &mut Liste, alt: &Muster, neu: &Muster, takt: f64) {
    if alt == neu {
        return;
    }
    // OSY-27: Hat der Drummer das Muster neu geschrieben, steht dort seine Bewegung
    if crate::vergleich_drummer::muster(l, alt, neu, takt) {
        return;
    }
    let anfang = l.len();
    let wo = format!("Muster ‚{}‘", neu.name);
    if alt.name != neu.name {
        l.push((Art::Geaendert, format!("Muster ‚{}‘ umbenannt in ‚{}‘", alt.name, neu.name)));
    }
    if alt.schritt != neu.schritt {
        l.push((Art::Geaendert, format!("{wo}: Schrittweite {} → {}", alt.schritt.name(), neu.schritt.name())));
    }
    if alt.steps() != neu.steps() {
        l.push((Art::Geaendert, format!("{wo}: Länge {} → {}", alt.steps(), steps(neu.steps() as usize))));
    }
    if alt.swing != neu.swing {
        let p = |s: f64| format!("{} %", zahl_kurz((s * 100.0).round()));
        l.push((Art::Geaendert, format!("{wo}: Swing {} → {}", p(alt.swing), p(neu.swing))));
    }
    for z in &neu.zeilen {
        match alt.zeilen.iter().find(|a| a.id == z.id) {
            None => l.push((Art::Neu, format!("{wo}: Zeile ‚{}‘ neu", z.name))),
            Some(a) => zeile(l, &wo, a, z, neu.steps()),
        }
    }
    for a in &alt.zeilen {
        if !neu.zeilen.iter().any(|z| z.id == a.id) {
            l.push((Art::Geloescht, format!("{wo}: Zeile ‚{}‘ gelöscht", a.name)));
        }
    }
    let gemeinsam = |x: &Muster, y: &Muster| x.zeilen.iter().filter(|z| y.zeilen.iter().any(|w| w.id == z.id)).map(|z| z.id.clone()).collect::<Vec<_>>();
    if gemeinsam(alt, neu) != gemeinsam(neu, alt) {
        l.push((Art::Geaendert, format!("{wo}: Reihenfolge der Zeilen geändert")));
    }
    if l.len() == anfang {
        l.push((Art::Geaendert, format!("{wo}: Einstellungen geändert")));
    }
}

fn zeile(l: &mut Liste, wo: &str, alt: &Zeile, neu: &Zeile, laenge: u16) {
    if alt == neu {
        return;
    }
    let anfang = l.len();
    let name = &neu.name;
    if alt.name != neu.name {
        l.push((Art::Geaendert, format!("{wo}: Zeile ‚{}‘ umbenannt in ‚{name}‘", alt.name)));
    }
    if alt.steps != neu.steps {
        // gezählt wird, was klingt (Steps innerhalb der Länge)
        let im = |z: &Zeile| z.steps.iter().filter(|s| s.nr < laenge).map(|s| s.nr).collect::<Vec<_>>();
        let (a, n) = (im(alt), im(neu));
        let was = if a.len() != n.len() {
            format!("{} statt {}", n.len(), steps(a.len()))
        } else if a != n {
            "Steps verschoben".to_string()
        } else {
            "Anschlag".to_string()
        };
        l.push((Art::Geaendert, format!("{wo}: ‚{name}‘ geändert ({was})")));
    }
    if alt.stumm != neu.stumm {
        l.push((Art::Geaendert, format!("{wo}: ‚{name}‘ {}", if neu.stumm { "stummgeschaltet" } else { "wieder hörbar" })));
    }
    if alt.solo != neu.solo {
        l.push((Art::Geaendert, format!("{wo}: Solo von ‚{name}‘ {}", if neu.solo { "an" } else { "aus" })));
    }
    if alt.ton != neu.ton {
        l.push((Art::Geaendert, format!("{wo}: ‚{name}‘ spielt {} statt {}", ton(neu.ton), ton(alt.ton))));
    }
    if alt.lautstaerke_db != neu.lautstaerke_db {
        l.push((Art::Geaendert, format!("{wo}: Lautstärke von ‚{name}‘ {} → {}", db(alt.lautstaerke_db), db(neu.lautstaerke_db))));
    }
    if l.len() == anfang {
        // z. B. nur die Farbe
        l.push((Art::Geaendert, format!("{wo}: ‚{name}‘ geändert")));
    }
}

/// Drum-Kit einer Spur: Kit neu oder entfernt, Klänge neu, gelöscht, Sample, Lautstärke, Pan,
/// Tonhöhe, Choke-Gruppe.
pub fn kit(spur: &str, alt: Option<&DrumKit>, neu: Option<&DrumKit>) -> Liste {
    let mut l = Liste::new();
    let leer = DrumKit::default();
    // OSY-27: ein Werks-Kit geladen oder gewechselt ist ein Satz, nicht zwölf
    if crate::vergleich_drummer::kit(&mut l, spur, alt, neu) {
        return l;
    }
    match (alt, neu) {
        (None, None) => return l,
        (None, Some(_)) => l.push((Art::Neu, format!("Drum-Kit auf ‚{spur}‘ neu"))),
        (Some(_), None) => {
            l.push((Art::Geloescht, format!("Drum-Kit auf ‚{spur}‘ entfernt")));
            return l;
        }
        _ => {}
    }
    let (alt, neu) = (alt.unwrap_or(&leer), neu.unwrap_or(&leer));
    for k in &neu.klaenge {
        match alt.klaenge.iter().find(|a| a.id == k.id) {
            None => l.push((Art::Neu, format!("Klang ‚{}‘ im Drum-Kit von ‚{spur}‘ neu ({})", k.name, k.sample.datei))),
            Some(a) => klang(&mut l, spur, a, k),
        }
    }
    for a in &alt.klaenge {
        if !neu.klaenge.iter().any(|k| k.id == a.id) {
            l.push((Art::Geloescht, format!("Klang ‚{}‘ im Drum-Kit von ‚{spur}‘ gelöscht", a.name)));
        }
    }
    l
}

fn klang(l: &mut Liste, spur: &str, alt: &Klang, neu: &Klang) {
    if alt == neu {
        return;
    }
    let anfang = l.len();
    let wo = format!("Klang ‚{}‘ auf ‚{spur}‘", neu.name);
    if alt.name != neu.name {
        l.push((Art::Geaendert, format!("Klang ‚{}‘ auf ‚{spur}‘ umbenannt in ‚{}‘", alt.name, neu.name)));
    }
    if alt.sample.inhalt != neu.sample.inhalt {
        l.push((Art::Geaendert, format!("{wo}: Sample ersetzt durch ‚{}‘", neu.sample.datei)));
    }
    if alt.lautstaerke_db != neu.lautstaerke_db {
        l.push((Art::Geaendert, format!("{wo}: Lautstärke {} → {}", db(alt.lautstaerke_db), db(neu.lautstaerke_db))));
    }
    if alt.pan != neu.pan {
        l.push((Art::Geaendert, format!("{wo}: Pan {} → {}", pan(alt.pan), pan(neu.pan))));
    }
    if alt.halbtoene != neu.halbtoene {
        l.push((Art::Geaendert, format!("{wo}: Tonhöhe {} → {}", halbtoene(alt.halbtoene), halbtoene(neu.halbtoene))));
    }
    if alt.choke != neu.choke {
        let g = |c: u8| if c == 0 { "keine".to_string() } else { c.to_string() };
        l.push((Art::Geaendert, format!("{wo}: Choke-Gruppe {} → {}", g(alt.choke), g(neu.choke))));
    }
    if alt.ton != neu.ton {
        l.push((Art::Geaendert, format!("{wo}: liegt auf {} statt {}", ton(neu.ton), ton(alt.ton))));
    }
    if l.len() == anfang {
        l.push((Art::Geaendert, format!("{wo}: Einstellungen geändert")));
    }
}

/// Sind zwei Stände einer Spur gleich, wenn man das Loop-Feld der Muster-Clips weglässt? Es
/// folgt dem Muster (Länge eines Durchgangs) und ist keine Änderung an der Spur.
pub fn spur_gleich_ohne_muster_loop(alt: &Spur, neu: &Spur) -> bool {
    let ohne = |s: &Spur| {
        let mut s = s.clone();
        for c in s.clips.iter_mut().filter(|c| matches!(c.inhalt, ClipInhalt::Muster(_))) {
            c.schleife = None;
        }
        s
    };
    ohne(alt) == ohne(neu)
}

/// Muster-Clip verweist auf ein anderes Muster („Eigenständig machen“).
pub fn clip(spur: &str, clip: &str, alt: &MusterClip, neu: &MusterClip, p: &Projekt) -> Liste {
    if alt.muster == neu.muster {
        return Liste::new();
    }
    let name = p.muster(&neu.muster).map(|m| m.name.as_str()).unwrap_or("?");
    vec![(Art::Geaendert, format!("Clip ‚{clip}‘ auf ‚{spur}‘ spielt jetzt Muster ‚{name}‘"))]
}
