//! Gezielte Tests aus der unabhängigen Prüfung (Echtzeit, Ausgangsschutz).
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, PruefOptionen, Pruefstand};
use osynth_modell::*;

/// Ein sehr kurzer Loop (weniger als Blocklänge / 32) darf nicht verlassen werden:
/// der Kern merkt sich höchstens 32 Teilstücke pro Block, darf deshalb aber nicht aufhören zu springen.
#[test]
fn kurzer_loop_wird_nicht_verlassen() {
    let d = ordner("kurzer-loop");
    let mut ps = pruefstand(&d);
    let mut p = Projekt::neu("Loop", 120.0);
    // 64 Samples bei 48 kHz / 120 BPM (24000 Samples pro Schlag)
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 64.0 / 24000.0 };
    starten(&mut ps, &p);
    let mut l = vec![0f32; 4096];
    let mut r = vec![0f32; 4096];
    for _ in 0..8 {
        ps.block(&mut l, &mut r);
    }
    let pos = ps.status().position;
    assert!(pos <= p.loop_bereich.ende + 1e-9, "Wiedergabe hat den Loop verlassen: Position {pos} Schläge");
}

/// Ein Block mit größter Länge und einer mit Länge 0 dürfen nichts kaputt machen.
#[test]
fn blockgroessen_0_1_4096() {
    let d = ordner("blockgroessen");
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { metronom: true, ..Default::default() });
    let mut p = Projekt::neu("B", 999.0);
    p.metronom.an = true;
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 0.5 };
    let s = wav(&d, "x.wav", &gleich(0.1, 0.1, 0.5), SR);
    let sp = p.spur_hinzufuegen("A", SpurArt::Audio);
    audio_clip(sp, s, 0.0, 4.0);
    starten(&mut ps, &p);
    for n in [0usize, 1, 4096, 4096, 7, 4096] {
        let mut l = vec![0f32; n];
        let mut r = vec![0f32; n];
        ps.block(&mut l, &mut r);
        assert!(l.iter().chain(&r).all(|x| x.is_finite() && x.abs() <= 1.0));
    }
    ps.befehl(Befehl::Stop);
}
