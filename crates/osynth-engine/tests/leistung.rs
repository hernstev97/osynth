//! Leistung des Audio-Kerns mit Plugin-Prozessen (OSY-90: Knistern schon bei kleinem Projekt).
//!
//! Zwei Instrumente in eigenen Prozessen, jedes rechnet je Block [`LAST_MS`] ms
//! (`osynth.test.last`). Der Kompressor der einen Spur hört per Sidechain auf die andere, die
//! Spur liegt im Rechenplan deshalb eine Ebene später. Vor OSY-90 liefen die beiden Instrumente
//! dadurch nacheinander: Die Rechenzeiten addierten sich, und mit der Echtzeit-Frist bekam das
//! zweite Instrument seinen Block nicht mehr fertig (Stille für einen Block, hörbar als Knacken).
//!
//! Nichts ist hörbar: alles rendert in Puffer.
mod hilfe;
use hilfe::*;
use osynth_engine::{PruefOptionen, Pruefstand};
use osynth_modell::*;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const LAST: &str = "osynth.test.last";
/// Rechenzeit von `osynth.test.last` je Block (wie `osynth_testplugin::LAST_MS`)
const LAST_MS: u64 = 10;

/// Test-Plugin und Worker bauen (schnell, wenn aktuell) und den Pfad des Bundles liefern.
fn testplugin() -> String {
    static GEBAUT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    GEBAUT
        .get_or_init(|| {
            let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
            let ok = std::process::Command::new(cargo)
                .args(["build", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"])
                .current_dir(env!("CARGO_MANIFEST_DIR"))
                .status()
                .expect("cargo")
                .success();
            assert!(ok, "Test-Plugin oder Worker ließ sich nicht bauen");
            assert!(worker_bereit(), "osynth-plugin-worker fehlt");
            let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
            so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
        })
        .clone()
}

/// Spur mit dem Last-Instrument und einer langen Note.
fn instrument_spur(p: &mut Projekt, name: &str, tonhoehe: u8) -> String {
    let t = p.spur_hinzufuegen(name, SpurArt::Midi);
    let g = t.kanal.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), LAST, "Last");
    g.instrument = true;
    let noten = vec![Note { tonhoehe, start: 0.0, laenge: 60.0, anschlag: 100, kanal: 0, stumm: false }];
    t.clip_hinzufuegen(name, 0.0, 64.0, ClipInhalt::Midi(MidiClip { noten, ..Default::default() }));
    t.id.clone()
}

/// Wie Stevens Projekt: „Bass“ (Instrument, Kompressor mit Sidechain von „Kick“) und „Kick“
/// (Instrument). „Bass“ liegt wegen der Sidechain eine Ebene hinter „Kick“.
fn projekt_mit_sidechain() -> Projekt {
    let mut p = Projekt::neu("Leistung", 120.0);
    let bass = instrument_spur(&mut p, "Bass", 57);
    let kick = instrument_spur(&mut p, "Kick", 69);
    let k = &mut p.spuren.iter_mut().find(|s| s.id == bass).unwrap().kanal;
    let komp = k.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
    komp.sidechain = vec![SidechainQuelle { kanal: kick, abgriff: Abgriff::VorFader }];
    p
}

fn pruefstand_mit(dir: &std::path::Path, frist: Option<f64>) -> Pruefstand {
    Pruefstand::mit(SR, Box::new(Quelle(dir.to_path_buf())), PruefOptionen { metronom: false, echtzeit_frist: frist, ..Default::default() })
}

/// Zwei Plugin-Prozesse auf verschiedenen Ebenen rechnen gleichzeitig: Ein Block dauert so
/// lange wie das langsamste Plugin, nicht wie beide zusammen.
#[test]
fn instrumente_rechnen_gleichzeitig_trotz_sidechain() {
    let d = ordner("leistung-gleichzeitig");
    let p = projekt_mit_sidechain();
    let mut ps = pruefstand_mit(&d, None);
    starten(&mut ps, &p);
    // einschwingen (erste Blöcke: Plugin-Prozesse wachen auf)
    ps.rendern(4 * 256, 256);
    let bloecke = 30;
    let t = Instant::now();
    let [l, _] = ps.rendern(bloecke * 256, 256);
    let dauer = t.elapsed();
    let je_block = dauer.as_secs_f64() * 1000.0 / bloecke as f64;
    // beide Instrumente klingen
    assert!(l.iter().any(|x| x.abs() > 0.01), "Ausgang ist still");
    assert_eq!(ps.status().plugin_verpasst, 0);
    // gleichzeitig: etwa LAST_MS je Block; nacheinander wären es 2 × LAST_MS
    assert!(
        je_block < LAST_MS as f64 * 1.5,
        "{je_block:.1} ms je Block: Die beiden Plugin-Prozesse rechnen nacheinander (je {LAST_MS} ms), nicht gleichzeitig"
    );
    assert!(dauer > Duration::from_millis(LAST_MS * bloecke as u64 * 9 / 10), "Last-Plugin rechnet nicht ({dauer:?})");
}

/// Mit der Echtzeit-Frist: Ein Block von 1024 Samples dauert 21,3 ms, gewartet wird 85 % davon
/// (18,1 ms). Gleichzeitig brauchen die beiden Instrumente 10 ms und werden fertig. Nacheinander
/// wären es 20 ms: Das zweite Instrument verpasste jeden Block.
#[test]
fn frist_reicht_fuer_gleichzeitige_plugins() {
    let d = ordner("leistung-frist");
    let p = projekt_mit_sidechain();
    let mut ps = pruefstand_mit(&d, Some(0.85));
    starten(&mut ps, &p);
    ps.rendern(4 * 1024, 1024);
    let vorher = ps.status().plugin_verpasst;
    let bloecke = 30u32;
    ps.rendern(bloecke as usize * 1024, 1024);
    let verpasst = ps.status().plugin_verpasst - vorher;
    // ein einzelner Ausreißer (Rechner gerade ausgelastet) ist kein Fehler des Kerns
    assert!(verpasst <= bloecke / 10, "{verpasst} von {} Plugin-Blöcken verpasst: Die Plugin-Prozesse rechnen nacheinander", 2 * bloecke);
}

/// Ein Plugin, das seine Frist reißt, wird gezählt (`Status::plugin_verpasst`), und die Spur
/// ist für diesen Block still. Vorher gab es dafür keinen Zähler: Das Knistern war in der
/// Oberfläche nicht zu sehen.
#[test]
fn verpasste_plugin_bloecke_werden_gezaehlt() {
    let d = ordner("leistung-zaehler");
    let mut p = Projekt::neu("Leistung", 120.0);
    instrument_spur(&mut p, "Bass", 57);
    // 256 Samples = 5,3 ms, Frist 20 % = 1,07 ms; das Plugin braucht 10 ms
    let mut ps = pruefstand_mit(&d, Some(0.2));
    starten(&mut ps, &p);
    let bloecke = 20u32;
    let [l, _] = ps.rendern(bloecke as usize * 256, 256);
    let verpasst = ps.status().plugin_verpasst;
    assert!(verpasst >= bloecke - 1, "nur {verpasst} von {bloecke} verpassten Blöcken gezählt");
    assert!(l.iter().all(|x| x.abs() < 1e-6), "Instrument ohne Ergebnis muss still sein");
}
