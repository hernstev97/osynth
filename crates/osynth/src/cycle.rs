//! C setzt den Cycle auf die Auswahl (OSY-52, Steven 30.11.; Logic „Locators by Selection“
//! und Cycle an in einem Griff).
//!
//! * Clips gewählt: Cycle vom Anfang des ersten bis zum Ende des letzten gewählten Clips
//!   (MIDI und Audio, Loop-Clips mit ihrer ganzen Länge im Arrangement), Cycle an.
//! * Editor unten mit Fokus: auf die gewählten Noten, ohne Notenauswahl auf den Clip.
//! * Ohne Auswahl: C schaltet den Cycle an und aus wie bisher.
//!
//! Reine Funktionen auf dem Projekt; `app.rs` sucht nur aus, welcher Bereich gilt. Der Cycle
//! liegt im Projekt (`Projekt::loop_bereich`), damit landet jede Änderung im Verlauf (Strg+Z).
use crate::bearbeiten as b;
use osynth_modell::{ClipInhalt, LoopBereich, Projekt};

/// Ist der Cycle schon an und liegt genau auf dem Bereich der Auswahl, schaltet C ihn aus (so
/// bleibt C ein Schalter). Leicht änderbare Stelle, Frage an Steven im Bericht: mit `false`
/// setzt C bei Auswahl immer nur den Bereich und schaltet nie aus.
pub const C_AUF_GLEICHEM_BEREICH_SCHALTET_AUS: bool = true;

/// Bereiche, die so nah beieinander liegen, gelten als gleich (Schläge).
const GLEICH: f64 = 1e-6;

/// Bereich der gewählten Clips im Arrangement (Anfang, Ende) in Schlägen: vom Anfang des
/// ersten bis zum Ende des letzten. Ein Loop-Clip zählt mit seiner ganzen Länge im
/// Arrangement (`laenge` umfasst alle Durchgänge). `None` ohne (gültige) Clips.
pub fn bereich_clips(p: &Projekt, ids: &[String]) -> Option<(f64, f64)> {
    let mut bereich: Option<(f64, f64)> = None;
    for c in ids.iter().filter_map(|id| b::clip(p, id)) {
        let (a, e) = (c.position, c.position + c.laenge);
        bereich = Some(match bereich {
            Some((a0, e0)) => (a0.min(a), e0.max(e)),
            None => (a, e),
        });
    }
    bereich.filter(|(a, e)| e - a > GLEICH)
}

/// Bereich der gewählten Noten eines MIDI-Clips im Song: vom Anfang der ersten bis zum Ende
/// der letzten gewählten Note. Bei einem Loop-Clip liegen die Noten im ersten Durchgang (so
/// zeigt sie die Pianoroll). `None` ohne Notenauswahl oder bei einem Audioclip.
pub fn bereich_noten(p: &Projekt, clip_id: &str, auswahl: &[usize]) -> Option<(f64, f64)> {
    let c = b::clip(p, clip_id)?;
    let ClipInhalt::Midi(m) = &c.inhalt else { return None };
    let anfang = crate::clipgriffe::inhalt_bereich(c).0;
    let mut bereich: Option<(f64, f64)> = None;
    for n in auswahl.iter().filter_map(|&i| m.noten.get(i)) {
        let (a, e) = (anfang + n.start, anfang + n.start + n.laenge);
        bereich = Some(match bereich {
            Some((a0, e0)) => (a0.min(a), e0.max(e)),
            None => (a, e),
        });
    }
    bereich.filter(|(a, e)| e - a > GLEICH)
}

/// Was C mit dem Cycle tut. `bereich` = Bereich der Auswahl, `None` = keine Auswahl (dann
/// Schalter wie bisher).
pub fn taste_c(l: &mut LoopBereich, bereich: Option<(f64, f64)>) {
    let Some((a, e)) = bereich else {
        l.an = !l.an;
        return;
    };
    let gleich = (l.start - a).abs() < GLEICH && (l.ende - e).abs() < GLEICH;
    if C_AUF_GLEICHEM_BEREICH_SCHALTET_AUS && l.an && gleich {
        l.an = false;
        return;
    }
    l.start = a.max(0.0);
    l.ende = e.max(l.start + GLEICH * 2.0);
    l.an = true;
}

#[cfg(test)]
mod tests {
    use super::*;
    use osynth_modell::{AudioClip, Inhalt, MidiClip, Note, SampleVerweis, Schleife, SpurArt};

    fn note(start: f64, laenge: f64) -> Note {
        Note { tonhoehe: 60, start, laenge, anschlag: 100, kanal: 0, stumm: false }
    }

    /// Spur 0: MIDI 4..12 mit Noten, Spur 1: Audio 16..24, Spur 2: MIDI-Loop 32..48
    /// (Durchgang 4 Schläge, versetzt um 1).
    fn projekt() -> (Projekt, String, String, String) {
        let mut p = Projekt::neu("Cycle", 120.0);
        let noten = vec![note(1.0, 1.0), note(2.5, 0.5), note(6.0, 1.5)];
        let m = p.spur_hinzufuegen("Synth", SpurArt::Midi).clip_hinzufuegen("Hook", 4.0, 8.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() })).id.clone();
        let s = SampleVerweis { datei: "x.wav".into(), inhalt: Inhalt::von_bytes(b"x"), bytes: 1 };
        let a = p.spur_hinzufuegen("Loop", SpurArt::Audio).clip_hinzufuegen("Loop", 16.0, 8.0, ClipInhalt::Audio(AudioClip::neu(s))).id.clone();
        let l = p.spur_hinzufuegen("Arp", SpurArt::Midi);
        let c = l.clip_hinzufuegen("Arp", 32.0, 16.0, ClipInhalt::Midi(MidiClip { noten: vec![note(0.0, 1.0), note(2.0, 1.0)], ..Default::default() }));
        c.schleife = Some(Schleife { laenge: 4.0, versatz: 1.0 });
        let lid = c.id.clone();
        (p, m, a, lid)
    }

    #[test]
    fn bereich_der_clips() {
        let (p, m, a, l) = projekt();
        assert_eq!(bereich_clips(&p, std::slice::from_ref(&m)), Some((4.0, 12.0)));
        assert_eq!(bereich_clips(&p, std::slice::from_ref(&a)), Some((16.0, 24.0)));
        // Loop-Clip: die ganze Länge im Arrangement, nicht nur ein Durchgang
        assert_eq!(bereich_clips(&p, std::slice::from_ref(&l)), Some((32.0, 48.0)));
        // mehrere: vom ersten Anfang bis zum letzten Ende, Reihenfolge egal
        assert_eq!(bereich_clips(&p, &[a.clone(), m.clone()]), Some((4.0, 24.0)));
        assert_eq!(bereich_clips(&p, &[]), None);
        assert_eq!(bereich_clips(&p, &["gibt-es-nicht".into()]), None);
    }

    #[test]
    fn bereich_der_noten() {
        let (p, m, a, l) = projekt();
        assert_eq!(bereich_noten(&p, &m, &[0, 1]), Some((5.0, 7.0)));
        assert_eq!(bereich_noten(&p, &m, &[2]), Some((10.0, 11.5)));
        assert_eq!(bereich_noten(&p, &m, &[]), None);
        assert_eq!(bereich_noten(&p, &m, &[99]), None);
        assert_eq!(bereich_noten(&p, &a, &[0]), None, "Audioclip hat keine Noten");
        // Loop mit Versatz: Noten im ersten Durchgang, der eine Schlag vor dem Clip beginnt
        assert_eq!(bereich_noten(&p, &l, &[1]), Some((33.0, 34.0)));
    }

    #[test]
    fn c_setzt_und_schaltet() {
        let mut l = LoopBereich { an: false, start: 0.0, ende: 16.0 };
        // ohne Auswahl: Schalter
        taste_c(&mut l, None);
        assert!(l.an);
        taste_c(&mut l, None);
        assert!(!l.an);
        assert_eq!((l.start, l.ende), (0.0, 16.0), "Schalter lässt den Bereich stehen");
        // mit Auswahl: Bereich setzen, Cycle an
        taste_c(&mut l, Some((4.0, 12.0)));
        assert_eq!(l, LoopBereich { an: true, start: 4.0, ende: 12.0 });
        // noch einmal auf demselben Bereich: aus, Bereich bleibt
        taste_c(&mut l, Some((4.0, 12.0)));
        assert_eq!(l, LoopBereich { an: false, start: 4.0, ende: 12.0 });
        // aus und gleicher Bereich: wieder an
        taste_c(&mut l, Some((4.0, 12.0)));
        assert!(l.an);
        // an, aber anderer Bereich: umsetzen, bleibt an
        taste_c(&mut l, Some((16.0, 24.0)));
        assert_eq!(l, LoopBereich { an: true, start: 16.0, ende: 24.0 });
    }
}
