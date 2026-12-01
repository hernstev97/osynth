//! OSY-17: Eingang je Spur. MIDI-Aufnahme nach Port (zwei Keyboards, zwei Spuren), offline
//! im Prüfstand. Die Audio-Eingangswahl (Eingang 2 mono, Mithören) prüfen
//! `transport.rs::aufnahme_audio_und_midi` und `mithoeren_durch_die_spur`.
mod hilfe;
use hilfe::*;
use osynth_engine::{Befehl, Ereignis, MidiEin, PruefOptionen, Pruefstand};
use osynth_modell::*;
use std::time::{Duration, Instant};

#[test]
fn midi_aufnahme_nach_port() {
    let d = ordner("eingang-midi");
    let mut p = Projekt::neu("Ports", 120.0);
    p.metronom.einzaehler_takte = 0;
    let mut spur = |name: &str, port: &str| {
        let s = p.spur_hinzufuegen(name, SpurArt::Midi);
        s.aufnahme = true;
        s.eingang = if port.is_empty() { Eingang::Standard } else { Eingang::Midi { port: port.into(), kanal: None } };
        s.id.clone()
    };
    let keys = spur("Keys", "Midi-Bridge:KeyStep (capture)");
    let pads = spur("Pads", "BLE MIDI 1:out");
    let alle = spur("Alle", "");
    let weg = spur("Weg", "Midi-Bridge:abgezogen (capture)");
    let aus = spur("Aus", "Midi-Bridge:ausgeschaltet (capture)");
    let mut ps = Pruefstand::mit(SR, Box::new(Quelle(d.clone())), PruefOptionen { aufnahme_ordner: Some(d.clone()), metronom: false, ..Default::default() });
    ps.midi_quellen_setzen(vec![Some("Midi-Bridge:KeyStep (capture)".into()), Some("BLE MIDI 1:out".into())]);
    ps.midi_vorhanden_setzen(vec!["Midi-Bridge:KeyStep (capture)".into(), "BLE MIDI 1:out".into(), "Midi-Bridge:ausgeschaltet (capture)".into()]);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(5)).unwrap();
    ps.befehl(Befehl::Aufnahme);
    ps.pflegen();
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let ev = |o: u32, q: u8, s: u8, t: u8| MidiEin { offset: o, daten: [s, t, 100], quelle: q };
    for b in 0..200usize {
        let midi: Vec<MidiEin> = match b {
            10 => vec![ev(0, 0, 0x90, 60), ev(0, 1, 0x90, 36)],
            // dieselbe Taste auf beiden Geräten: zwei getrennte Noten
            20 => vec![ev(4, 0, 0x90, 48), ev(4, 1, 0x90, 48)],
            50 => vec![ev(0, 0, 0x80, 60), ev(0, 1, 0x80, 36), ev(8, 0, 0x80, 48)],
            60 => vec![ev(8, 1, 0x80, 48)],
            _ => vec![],
        };
        ps.block_mit(&[], &midi, &mut l, &mut r);
    }
    ps.befehl(Befehl::Stop);
    let t0 = Instant::now();
    let mut erhalten: std::collections::HashMap<String, Vec<(u8, f64)>> = Default::default();
    while erhalten.len() < 4 && t0.elapsed() < Duration::from_secs(5) {
        ps.block(&mut l, &mut r);
        for e in ps.ereignisse() {
            if let Ereignis::MidiAufgenommen { spur_id, noten, .. } = e {
                erhalten.insert(spur_id, noten.iter().map(|n| (n.tonhoehe, n.laenge)).collect());
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let toene = |id: &str| erhalten.get(id).map(|v| v.iter().map(|(t, _)| *t).collect::<Vec<_>>()).unwrap_or_default();
    assert_eq!(toene(&keys), vec![60, 48], "Keys nur vom KeyStep");
    assert_eq!(toene(&pads), vec![36, 48], "Pads nur vom BLE-Gerät");
    let mut a = toene(&alle);
    a.sort();
    assert_eq!(a, vec![36, 48, 48, 60], "Standard: alle Quellen");
    // af-32: Ein abgezogener Port fällt auf alle MIDI-Eingänge zurück und nimmt wie „Alle“ auf
    let mut w = toene(&weg);
    w.sort();
    assert_eq!(w, vec![36, 48, 48, 60], "abgezogener Port: alle Quellen");
    // am Server da, aber ausgeschaltet: nimmt weiter nichts auf
    assert!(!erhalten.contains_key(&aus), "ausgeschalteter Port nimmt nichts auf");
    // die 48 vom BLE-Gerät endet später als die vom KeyStep: getrennt gehalten
    let laenge = |id: &str| erhalten[id].iter().find(|(t, _)| *t == 48).unwrap().1;
    assert!(laenge(&pads) > laenge(&keys));
}
