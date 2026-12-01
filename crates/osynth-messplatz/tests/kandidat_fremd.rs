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

/// FabFilter Pro-Q 4 als Windows-VST3 über yabridge/Wine. Läuft nur mit `OSYNTH_MESSPLATZ_WINE=1`,
/// weil Wine starten muss (erster Start einige Sekunden). Was dabei über das Plugin gelernt
/// wurde, steht in `docs/messungen/messplatz/proq4-parameter.md`.
///
/// Mit `OSYNTH_MESSPLATZ_PROQ4_LISTE=<datei>` schreibt der Test die vollständige Parameterliste
/// (ID, Name, Stufen, Standard, Anzeige des Standardwerts) als TSV dorthin.
#[test]
fn proq4_ueber_wine() {
    if std::env::var("OSYNTH_MESSPLATZ_WINE").as_deref() != Ok("1") {
        eprintln!("ÜBERSPRUNGEN proq4_ueber_wine: läuft nur mit OSYNTH_MESSPLATZ_WINE=1");
        return;
    }
    let Some(pfad) = fremd(".vst3/yabridge/FabFilter Pro-Q 4.vst3", "proq4_ueber_wine") else { return };
    // IDs: Band n (1…24) Parameter k liegt auf 23·(n−1)+k
    const USED: u32 = 0;
    const FREQUENZ: u32 = 2;
    const GAIN: u32 = 3;
    const SHAPE: u32 = 5;
    const MODUS: u32 = 552;
    const AUFLOESUNG: u32 = 553;

    let mut k = PluginKandidat::oeffnen(&format!("vst3:{pfad}"), FS, 512).unwrap();
    eprintln!("Pro-Q 4: Start in {:?}, Name „{}“", k.start_dauer(), k.info().name);
    assert_eq!(k.latenz(), 0, "Werkseinstellung: Zero Latency");

    // Parameterliste
    let liste = k.parameter().unwrap();
    assert!(liste.len() >= 600, "{} Parameter", liste.len());
    let p = |id: u32| liste.iter().find(|p| p.id == id).unwrap_or_else(|| panic!("Parameter {id} fehlt"));
    for (id, name, stufen, text) in [(USED, "Band 1 Used", 1, "Unused"), (FREQUENZ, "Band 1 Frequency", 0, "1000.0 Hz"), (GAIN, "Band 1 Gain", 0, "0.00 dB"), (SHAPE, "Band 1 Shape", 9, "Bell"), (MODUS, "Processing Mode", 2, "Zero Latency"), (AUFLOESUNG, "Processing Resolution", 4, "Medium"), (23 + GAIN, "Band 2 Gain", 0, "0.00 dB")] {
        assert_eq!((p(id).name.as_str(), p(id).stufen, p(id).text.as_str()), (name, stufen, text), "Parameter {id}");
    }
    if let Ok(datei) = std::env::var("OSYNTH_MESSPLATZ_PROQ4_LISTE") {
        let mut s = String::from("id\tname\tstufen\tstandard\tanzeige_standard\n");
        for p in &liste {
            let anzeige = k.parameter_text(p.id, p.standard).unwrap_or_default();
            s += &format!("{}\t{}\t{}\t{}\t{anzeige}\n", p.id, p.name, p.stufen, p.standard);
        }
        std::fs::write(&datei, s).unwrap();
        eprintln!("Pro-Q 4: Parameterliste nach {datei} geschrieben");
    }

    // Impuls ohne Band: kommt unverzögert und unverändert an
    let impuls = |k: &mut PluginKandidat| {
        k.neu_starten().unwrap();
        let latenz = k.latenz() as usize;
        let mut ein = osynth_messplatz::aufnahme::Stereo::stille(latenz + 8192);
        ein.l[10] = 0.5;
        ein.r[10] = 0.5;
        let aus = k.rechnen(&ein).unwrap();
        let (ort, wert) = aus.l.iter().enumerate().fold((0, 0f32), |a, (i, v)| if v.abs() > a.1.abs() { (i, *v) } else { a });
        (latenz, ort - 10, wert)
    };
    let (latenz, ort, wert) = impuls(&mut k);
    assert_eq!((latenz, ort), (0, 0));
    assert!((wert - 0.5).abs() < 1e-6, "Impuls ohne Band: {wert}");

    // Ein Band einschalten und einstellen, Anzeige zurücklesen
    k.parameter_setzen_text(USED, "Used").unwrap();
    k.parameter_setzen_text(FREQUENZ, "1 kHz").unwrap();
    k.parameter_setzen_text(GAIN, "+6 dB").unwrap();
    k.parameter_setzen(SHAPE, 0.0).unwrap();
    let gesetzt: Vec<(u32, String)> = k.info().parameter.iter().map(|p| (p.id, p.text.clone())).collect();
    assert_eq!(gesetzt, [(USED, "Used".to_string()), (FREQUENZ, "1000.0 Hz".to_string()), (GAIN, "+6.00 dB".to_string()), (SHAPE, "Bell".to_string())]);

    // echter Neustart: neuer Prozess, das Plugin zeigt die Werte selbst, und sie wirken
    let pid = k.pid().unwrap();
    k.neu_starten().unwrap();
    assert_ne!(k.pid().unwrap(), pid);
    let jetzt = k.parameter().unwrap();
    let text = |id: u32| jetzt.iter().find(|p| p.id == id).unwrap().text.clone();
    assert_eq!((text(USED).as_str(), text(FREQUENZ).as_str(), text(GAIN).as_str()), ("Used", "1000.0 Hz", "+6.00 dB"));
    let gain_1k = |k: &mut PluginKandidat| {
        let latenz = k.latenz() as usize;
        let ein = kandidat_hilfe::sinus(1000.0, FS, 0.25, FS as usize + latenz);
        let aus = k.rechnen(&ein).unwrap();
        let h = FS as usize / 2;
        rms_db(&aus.l[h + latenz..]) - rms_db(&ein.l[h..FS as usize])
    };
    let g = gain_1k(&mut k);
    assert!((g - 6.0).abs() < 0.01, "Glocke +6 dB bei 1 kHz: {g:.4} dB");

    // Phasenmodus: Latenz ändert sich und stimmt mit der Lage der Impulsantwort überein
    for (modus, aufloesung) in [("Natural Phase", "Medium"), ("Linear Phase", "Low"), ("Linear Phase", "Medium")] {
        k.parameter_setzen_text(MODUS, modus).unwrap();
        k.parameter_setzen_text(AUFLOESUNG, aufloesung).unwrap();
        let (latenz, ort, _) = impuls(&mut k);
        eprintln!("Pro-Q 4: {modus}/{aufloesung}: Latenz {latenz} Samples, Spitze der Impulsantwort bei {ort}");
        assert!(latenz > 0, "{modus}: Latenz gemeldet");
        assert_eq!(ort, latenz, "{modus}: Spitze der Impulsantwort liegt bei der gemeldeten Latenz");
        let g = gain_1k(&mut k);
        assert!((g - 6.0).abs() < 0.01, "{modus}: Glocke +6 dB bei 1 kHz: {g:.4} dB");
    }

    // schnelle Betriebsart: derselbe Prozess, Parameter und Latenz folgen trotzdem
    k.schnell_setzen(true);
    let (pid, starts) = (k.pid().unwrap(), k.starts());
    k.parameter_setzen_text(GAIN, "-3 dB").unwrap();
    k.parameter_setzen_text(MODUS, "Zero Latency").unwrap();
    let t0 = std::time::Instant::now();
    k.neu_starten().unwrap();
    eprintln!("Pro-Q 4: neu_starten in der schnellen Betriebsart {:?}, echter Start {:?}", t0.elapsed(), k.start_dauer());
    assert_eq!((k.pid().unwrap(), k.starts()), (pid, starts));
    assert_eq!(k.latenz(), 0);
    let g = gain_1k(&mut k);
    assert!((g + 3.0).abs() < 0.01, "schnell: Glocke −3 dB: {g:.4} dB");
    let (a, b) = {
        let ein = rauschen(FS as usize, 3);
        k.neu_starten().unwrap();
        let a = k.rechnen(&ein).unwrap();
        k.schnell_setzen(false);
        k.neu_starten().unwrap();
        (a, k.rechnen(&ein).unwrap())
    };
    assert_ne!(k.pid().unwrap(), pid, "wieder ein echter Neustart");
    assert!(a == b, "Zero Latency: schnelle Betriebsart und echter Neustart liefern dieselben Samples");

    // Zustand holen und in einem zweiten Prozess setzen (der Zustand bleibt im Speicher)
    let z = k.zustand_holen().unwrap();
    let mut zweiter = PluginKandidat::oeffnen(&format!("vst3:{pfad}"), FS, 512).unwrap();
    zweiter.zustand_setzen(&z).unwrap();
    zweiter.neu_starten().unwrap();
    let dort = zweiter.parameter().unwrap();
    assert_eq!(dort.iter().find(|p| p.id == GAIN).unwrap().text, "-3.00 dB");
    assert_eq!(dort.iter().find(|p| p.id == USED).unwrap().text, "Used");
}
