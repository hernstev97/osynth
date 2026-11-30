//! Klartext für MIDI-Regler im Versionsvergleich (OSY-24): Pitchbend, Modulation, Sustain,
//! weitere CCs und Aftertouch in MIDI-Clips.
//!
//! Regler-Spuren werden über Regler und MIDI-Kanal zugeordnet. Punkte haben keine IDs: Vergleich
//! als Menge wie bei den Noten (ein weggefallener und ein neuer Punkt ergeben „geändert“).
use crate::vergleich::Art;
use osynth_modell::{MidiClip, ReglerPunkt, ReglerSpur};

fn name(r: &ReglerSpur) -> String {
    if r.kanal == 0 { r.art.name() } else { format!("{} (Kanal {})", r.art.name(), r.kanal + 1) }
}

fn punkte(n: usize) -> String {
    if n == 1 { "1 Punkt".into() } else { format!("{n} Punkte") }
}

/// Änderungen an den Reglern eines MIDI-Clips: (Art, Text), in der Reihenfolge der Regler.
pub(crate) fn aenderungen(spur: &str, clip: &str, alt: &MidiClip, neu: &MidiClip) -> Vec<(Art, String)> {
    let mut aus = Vec::new();
    if alt.regler == neu.regler {
        return aus;
    }
    let wo = format!("in ‚{clip}‘ ({spur})");
    let belegt = |m: &MidiClip| -> Vec<ReglerSpur> {
        let mut v: Vec<ReglerSpur> = m.regler.iter().filter(|r| !r.punkte.is_empty()).cloned().collect();
        v.sort_by_key(|r| (r.art, r.kanal));
        v
    };
    let (a, n) = (belegt(alt), belegt(neu));
    for r in &n {
        match a.iter().find(|x| x.art == r.art && x.kanal == r.kanal) {
            None => aus.push((Art::Neu, format!("{} neu {wo}: {}", name(r), punkte(r.punkte.len())))),
            Some(x) if x.punkte != r.punkte => {
                let mut uebrig: Vec<&ReglerPunkt> = x.punkte.iter().collect();
                let mut dazu = 0usize;
                for p in &r.punkte {
                    match uebrig.iter().position(|q| *q == p) {
                        Some(i) => {
                            uebrig.swap_remove(i);
                        }
                        None => dazu += 1,
                    }
                }
                let weg = uebrig.len();
                let geaendert = dazu.min(weg);
                let (dazu, weg) = (dazu - geaendert, weg - geaendert);
                let teile: Vec<(usize, &str)> = [(dazu, "neu"), (geaendert, "geändert"), (weg, "gelöscht")].into_iter().filter(|t| t.0 > 0).collect();
                if teile.is_empty() {
                    continue; // nur die Reihenfolge gleichzeitiger Punkte
                }
                let mut text = String::new();
                for (i, (anzahl, was)) in teile.iter().enumerate() {
                    if i > 0 {
                        text.push_str(if i + 1 == teile.len() { " und " } else { ", " });
                    }
                    text.push_str(&if i == 0 { format!("{} {was}", punkte(*anzahl)) } else { format!("{anzahl} {was}") });
                }
                let art = match (dazu > 0, geaendert > 0, weg > 0) {
                    (true, false, false) => Art::Neu,
                    (false, false, true) => Art::Geloescht,
                    _ => Art::Geaendert,
                };
                aus.push((art, format!("{}: {text} {wo}", name(r))));
            }
            Some(_) => {}
        }
    }
    for x in a.iter().filter(|x| !n.iter().any(|r| r.art == x.art && r.kanal == x.kanal)) {
        aus.push((Art::Geloescht, format!("{} gelöscht {wo}", name(x))));
    }
    aus
}
