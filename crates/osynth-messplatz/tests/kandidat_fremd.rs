//! Kandidaten mit fremden Plugins, wie sie auf diesem Rechner liegen. Jeder Test überspringt
//! sich selbst mit einer Meldung, wenn sein Plugin fehlt.
mod kandidat_hilfe;
use kandidat_hilfe::{fremd, rauschen, rms_db};
use osynth_messplatz::kandidat::plugin::PluginKandidat;
use osynth_messplatz::kandidat::{Kandidat, Parameter};

const FS: u32 = 48_000;

/// Laden, Parameterliste lesen, 1 s rechnen ohne Ausfall. Gibt den Kandidaten und die Liste zurück.
fn laden_und_rechnen(spec: &str) -> (PluginKandidat, Vec<Parameter>) {
    let mut k = PluginKandidat::oeffnen(spec, FS, 512).unwrap();
    assert!(!k.info().name.is_empty());
    let liste = k.parameter().unwrap();
    assert!(!liste.is_empty(), "{spec}: Parameterliste ist leer");
    assert!(liste.iter().all(|p| (0.0..=1.0).contains(&p.wert) && (0.0..=1.0).contains(&p.standard)), "Werte normiert");
    k.neu_starten().unwrap();
    let ein = rauschen(FS as usize, 1);
    let aus = k.rechnen(&ein).unwrap();
    assert_eq!(aus.l.len(), ein.l.len());
    assert_eq!(k.blockzeiten_ns().len(), (FS as usize).div_ceil(512));
    assert!(aus.l.iter().chain(&aus.r).all(|v| v.is_finite()));
    assert!(rms_db(&aus.l) > -60.0, "{spec}: Ausgang ist still");
    assert!(k.cpu_sekunden().is_some());
    (k, liste)
}

/// Einen stufenlosen Parameter suchen, dessen Anzeige eine Zahl ist und sich über den Bereich ändert.
fn stufenloser(k: &mut PluginKandidat, liste: &[Parameter]) -> Option<Parameter> {
    liste.iter().find(|p| {
        p.stufen == 0
            && match (k.parameter_text(p.id, 0.25), k.parameter_text(p.id, 0.75)) {
                (Ok(a), Ok(b)) => a != b && osynth_messplatz::kandidat::anzeige::zahl_lesen(&a).is_some(),
                _ => false,
            }
    })
    .cloned()
}

/// Parameter nach Text setzen, Zustand holen, in einem frischen Prozess wieder setzen.
fn zustand_und_parameter(spec: &str) {
    let (mut k, liste) = laden_und_rechnen(spec);
    k.einlauf_setzen(0.2);
    let p = stufenloser(&mut k, &liste).expect("ein stufenloser Parameter mit Zahl als Anzeige");
    // Ziel ist die Anzeige bei 0,3: Der Messplatz muss einen Wert finden, der genau das zeigt
    let ziel = k.parameter_text(p.id, 0.3).unwrap();
    k.parameter_setzen_text(p.id, &ziel).unwrap();
    let stand = k.info().parameter[0].clone();
    assert_eq!((stand.id, stand.text.as_str()), (p.id, ziel.as_str()), "{spec}: „{}“ nach Text gesetzt", p.name);
    eprintln!("{spec}: „{}“ = „{ziel}“ bei normiert {:.6} (0,3 zeigt dasselbe)", p.name, stand.normiert);
    k.neu_starten().unwrap();
    let nachher = k.parameter().unwrap().into_iter().find(|q| q.id == p.id).unwrap();
    assert_eq!(nachher.text, ziel, "{spec}: das Plugin zeigt den gesetzten Wert nach dem Neustart");
    assert!((nachher.wert - stand.normiert).abs() < 1e-6);

    // Zustand: holen, in einem zweiten Kandidaten setzen, dort überlebt er den Neustart
    let z = k.zustand_holen().unwrap();
    assert!(!z.is_empty());
    let mut b = PluginKandidat::oeffnen(spec, FS, 512).unwrap();
    b.einlauf_setzen(0.2);
    let vorher = b.parameter().unwrap().into_iter().find(|q| q.id == p.id).unwrap();
    assert_ne!(vorher.text, ziel, "frisch geöffnet steht der Parameter auf dem Standard");
    b.zustand_setzen(&z).unwrap();
    assert_eq!(b.info().zustand_sha256.as_deref().map(str::len), Some(64));
    for runde in 0..2 {
        let pid = b.pid().unwrap();
        b.neu_starten().unwrap();
        assert_ne!(b.pid().unwrap(), pid);
        let q = b.parameter().unwrap().into_iter().find(|q| q.id == p.id).unwrap();
        assert_eq!(q.text, ziel, "{spec}: Runde {runde}: Zustand gilt im neuen Prozess");
    }
    // Zustand plus danach gesetzter Parameter: beides gilt nach dem Neustart
    let ziel2 = b.parameter_text(p.id, 0.6).unwrap();
    b.parameter_setzen(p.id, 0.6).unwrap();
    b.neu_starten().unwrap();
    let q = b.parameter().unwrap().into_iter().find(|q| q.id == p.id).unwrap();
    assert_eq!(q.text, ziel2);
    assert!(b.info().zustand_sha256.is_some() && b.info().parameter.len() == 1);
}

#[test]
fn dragonfly_hall_clap() {
    let Some(pfad) = fremd(".clap/DragonflyHallReverb.clap", "dragonfly_hall_clap") else { return };
    zustand_und_parameter(&format!("clap:{pfad}"));
}

#[test]
fn dragonfly_hall_vst3() {
    let Some(pfad) = fremd(".vst3/DragonflyHallReverb.vst3", "dragonfly_hall_vst3") else { return };
    zustand_und_parameter(&format!("vst3:{pfad}"));
}
