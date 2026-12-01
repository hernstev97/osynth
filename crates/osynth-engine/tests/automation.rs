//! Automation (OSY-21), offline nachgemessen: Der Pegel folgt der Kurve ohne Zipper, Stumm und
//! Sprünge sind nach höchstens 16 Samples vollzogen, Pan und Sends folgen, der Cycle springt mit,
//! Modus „Aus“ und „Halten“ wirken, Plugin-Parameter kommen auf das Sample genau an, und mit
//! Latenz (vor dem Fader, vor dem Plugin) wirkt die Automation an der richtigen Stelle im Klang.
//! Dazu: keine Reservierung im Audio-Thread, Export gleich der Wiedergabe, Speichern und Laden
//! ändern nichts.
//!
//! Die Plugin-Tests benutzen das eigene Test-Plugin „Pegel“ (`crates/osynth-testplugin`) in
//! echten Plugin-Prozessen. Nichts ist hörbar: alles rendert in Puffer.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, Engine, Export, Pruefstand};
use osynth_modell::*;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const VERZ: &str = "osynth.test.verzoegerung";
const PEGEL: &str = "osynth.test.pegel";
const PARAM_PEGEL: u32 = 1;
/// Samples je Schlag bei 120 BPM und 48 kHz
const SPB: usize = 24000;
/// Länge eines Stücks beim Mischen mit Automation (`automation::SCHRITT`)
const SCHRITT: usize = 16;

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

fn plugin(k: &mut Kanal, id: &str, name: &str) -> String {
    k.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), id, name).id.clone()
}

/// Stereo-Sample (beide Seiten gleich) aus Werten
fn sample(d: &Path, name: &str, v: Vec<f32>) -> SampleVerweis {
    wav(d, name, &[v.clone(), v], SR)
}

/// Gleichspannung `a`, ab Sample `ab` Gleichspannung `b` (markiert eine Stelle im Klang)
fn stufe(d: &Path, name: &str, a: f32, b: f32, ab: usize) -> SampleVerweis {
    let mut v = vec![a; 4 * SPB];
    v[ab..].fill(b);
    sample(d, name, v)
}

/// Audioclip ab Schlag 0 ohne die 2-ms-Kantenblende (Werte bleiben exakt)
fn clip(t: &mut Spur, s: SampleVerweis, laenge: f64) {
    let mut a = AudioClip::neu(s);
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen("Clip", 0.0, laenge, ClipInhalt::Audio(a));
}

fn pegel(db: f64) -> f64 {
    Skala::Pegel.normiert(db)
}

/// Linearer Faktor zum normierten Pegelwert, wie die Engine ihn rechnet
fn faktor(wert: f64) -> f32 {
    db_zu_faktor(Skala::Pegel.natuerlich(wert)) as f32
}

fn kurve(k: &mut Kanal, ziel: AutomationsZiel, punkte: &[(f64, f64)]) {
    k.automation.kurve_oder_neu(&ziel).punkte = punkte.iter().map(|&(s, w)| Punkt::neu(s, w)).collect();
}

fn lauf(d: &Path, p: &Projekt, n: usize, block: usize) -> (Pruefstand, [Vec<f32>; 2]) {
    let mut ps = pruefstand(d);
    ps.projekt(p);
    ps.warten(Duration::from_secs(30)).unwrap();
    ps.pflegen();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let aus = ps.rendern(n, block);
    (ps, aus)
}

fn groesster_schritt(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

/// Eine Spur „Ton“ mit Gleichspannung 0,5 über vier Schläge
fn ton(d: &Path) -> Projekt {
    let s = sample(d, "dc.wav", vec![0.5; 4 * SPB]);
    let mut p = Projekt::neu("Automation", 120.0);
    let t = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    clip(t, s, 4.0);
    p
}

#[test]
fn lautstaerke_folgt_der_kurve_ohne_zipper() {
    let d = ordner("auto-pegel");
    let mut p = ton(&d);
    // 0 dB bis Schlag 1, Fahrt auf −12 dB bis Schlag 2, dort bleiben
    let punkte = [(0.0, pegel(0.0)), (1.0, pegel(0.0)), (2.0, pegel(-12.0))];
    kurve(&mut p.spuren[0].kanal, AutomationsZiel::Lautstaerke, &punkte);
    // der feste Fader steht woanders: die Kurve bestimmt
    p.spuren[0].kanal.lautstaerke_db = -30.0;
    let (_, [l, r]) = lauf(&d, &p, 3 * SPB, 256);
    let k = &p.spuren[0].kanal.automation.kurven[0];
    let soll = |i: usize| 0.5 * faktor(k.wert_bei(i as f64 / SPB as f64).unwrap());
    let mut max = 0f32;
    for i in 0..3 * SPB {
        let f = (l[i] - soll(i)).abs();
        max = max.max(f);
        // am Ende jedes Stücks trifft die Rampe den Kurvenwert genau
        if (i + 1) % SCHRITT == 0 {
            assert!(f < 2e-6, "Sample {i}: {} statt {}", l[i], soll(i));
        }
        assert_eq!(l[i], r[i]);
    }
    assert!(max < 1e-4, "größte Abweichung von der Kurve {max}");
    assert!((l[SPB / 2] - 0.5).abs() < 1e-6, "vor der Fahrt 0 dB");
    assert!((l[3 * SPB - 1] - 0.5 * db(-12.0)).abs() < 1e-6, "nach der Fahrt −12 dB: {}", l[3 * SPB - 1]);
    // ohne Zipper: nie ein größerer Schritt als die Steigung der Kurve hergibt
    let steigung = (SPB..2 * SPB - 1).map(|i| (soll(i + 1) - soll(i)).abs()).fold(0.0, f32::max);
    let schritt = groesster_schritt(&l);
    assert!(schritt <= steigung * 1.5 + 1e-7, "größter Schritt {schritt}, Steigung der Kurve {steigung}");
    // Gegenprobe: Modus Aus lässt die Kurve stehen, es gilt der Fader
    p.spuren[0].kanal.automation.modus = AutomationsModus::Aus;
    let (_, [l, _]) = lauf(&d, &p, 3 * SPB, 256);
    assert!(l.iter().all(|x| (x - 0.5 * db(-30.0)).abs() < 1e-6), "Modus Aus: fester Fader");
}

#[test]
fn gebogene_kurve_und_sprung_form() {
    let d = ordner("auto-formen");
    let mut p = ton(&d);
    let a = &mut p.spuren[0].kanal.automation;
    a.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![
        Punkt { schlag: 0.0, wert: pegel(0.0), form: Kurvenform::Bogen { biegung: 0.8 } },
        Punkt { schlag: 1.0, wert: pegel(-20.0), form: Kurvenform::Sprung },
        Punkt { schlag: 2.0, wert: pegel(-6.0), form: Kurvenform::SBogen { biegung: -0.5 } },
        Punkt::neu(3.0, pegel(0.0)),
    ];
    let (_, [l, _]) = lauf(&d, &p, 3 * SPB, 512);
    let k = &p.spuren[0].kanal.automation.kurven[0];
    for i in (SCHRITT - 1..3 * SPB).step_by(SCHRITT) {
        // am Sprung selbst läuft die Rampe über ein Stück
        if (2 * SPB - SCHRITT..2 * SPB + SCHRITT).contains(&i) {
            continue;
        }
        let soll = 0.5 * faktor(k.wert_bei(i as f64 / SPB as f64).unwrap());
        assert!((l[i] - soll).abs() < 2e-6, "Sample {i}: {} statt {soll}", l[i]);
    }
    // Bogen 0,8: in der Mitte der Strecke noch nah am Anfangswert
    assert!(l[SPB / 2] > 0.4, "{}", l[SPB / 2]);
    // Form Sprung: bis kurz vor Schlag 2 der alte Wert, kurz danach der neue
    assert!((l[2 * SPB - SCHRITT - 1] - 0.5 * db(-20.0)).abs() < 1e-6);
    assert!((l[2 * SPB + SCHRITT] - 0.5 * faktor(k.wert_bei(2.0 + SCHRITT as f64 / SPB as f64).unwrap())).abs() < 1e-5);
}

#[test]
fn stumm_und_sprung_ohne_knacken() {
    let d = ordner("auto-stumm");
    let mut p = ton(&d);
    let bus = p.bus_hinzufuegen("Bus").id.clone();
    let k = &mut p.spuren[0].kanal;
    // Send vor dem Fader: Stumm schaltet ihn mit (Entscheidung 12)
    k.sends.push(Send { id: "send-vf".into(), ziel: bus, pegel_db: 0.0, vor_fader: true, aus: false });
    // stumm von Schlag 1 bis 2
    kurve(k, AutomationsZiel::Stumm, &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (2.0, 1.0), (2.0, 0.0)]);
    let (_, [l, _]) = lauf(&d, &p, 3 * SPB, 256);
    // Spur 0,5 + Send 0,5 = 1,0
    assert!(l[..SPB - SCHRITT].iter().all(|x| *x == 1.0), "vor Schlag 1 hörbar");
    assert!(l[SPB + SCHRITT..2 * SPB - SCHRITT].iter().all(|x| *x == 0.0), "zwischen Schlag 1 und 2 stumm, auch der Send");
    assert!(l[2 * SPB + SCHRITT..].iter().all(|x| *x == 1.0), "nach Schlag 2 wieder hörbar");
    // samplegenau genug: der Wechsel liegt im Stück um den Sprung, als Rampe (kein Knacken)
    let erster_leiser = l.iter().position(|x| *x < 1.0).unwrap();
    assert!((SPB - SCHRITT..=SPB).contains(&erster_leiser), "Stumm beginnt bei {erster_leiser}");
    let schritt = groesster_schritt(&l);
    assert!(schritt <= 1.0 / SCHRITT as f32 + 1e-6, "größter Schritt {schritt}");
    // die Stumm-Taste selbst zählt nicht, solange die Kurve wirkt
    p.spuren[0].kanal.stumm = true;
    let (_, [l, _]) = lauf(&d, &p, SPB / 2, 256);
    assert!(l.iter().all(|x| *x == 1.0), "Kurve sagt hörbar");
}

#[test]
fn pan_und_send_folgen() {
    let d = ordner("auto-pan");
    let mut p = ton(&d);
    let bus = p.bus_hinzufuegen("Hall").id.clone();
    let k = &mut p.spuren[0].kanal;
    k.sends.push(Send { id: "send-1".into(), ziel: bus, pegel_db: -60.0, vor_fader: true, aus: false });
    // Pan: Mitte, ab Schlag 1 ganz links. Stereo-Quelle: Balance, links bleibt 0 dB
    kurve(k, AutomationsZiel::Pan, &[(0.0, 0.5), (1.0, 0.5), (1.0, 0.0)]);
    // Send: aus dem Nichts auf −6 dB bis Schlag 2
    kurve(k, AutomationsZiel::Send { send: "send-1".into() }, &[(0.0, 0.0), (2.0, pegel(-6.0))]);
    let (_, [l, r]) = lauf(&d, &p, 3 * SPB, 256);
    let send = &p.spuren[0].kanal.automation.kurven[1];
    for i in (SCHRITT - 1..3 * SPB).step_by(SCHRITT) {
        if (SPB - SCHRITT..SPB + SCHRITT).contains(&i) {
            continue;
        }
        let s = 0.5 * faktor(send.wert_bei(i as f64 / SPB as f64).unwrap());
        let (sl, sr) = if i < SPB { (0.5 + s, 0.5 + s) } else { (0.5 + s, s) };
        assert!((l[i] - sl).abs() < 2e-6 && (r[i] - sr).abs() < 2e-6, "Sample {i}: {} / {} statt {sl} / {sr}", l[i], r[i]);
    }
    assert!((r[3 * SPB - 1] - 0.5 * db(-6.0)).abs() < 1e-6, "rechts nur noch der Send mit −6 dB");
}

#[test]
fn halten_gibt_den_regler_frei() {
    let d = ordner("auto-halten");
    let mut p = ton(&d);
    p.spuren[0].kanal.sends.clear();
    let id = p.spuren[0].id.clone();
    kurve(&mut p.spuren[0].kanal, AutomationsZiel::Lautstaerke, &[(0.0, pegel(-12.0))]);
    let (mut ps, [l, _]) = lauf(&d, &p, 4096, 256);
    assert!((l[4095] - 0.5 * db(-12.0)).abs() < 1e-6, "Read: Kurve");
    // Regler angefasst: es gilt der Fader aus dem Modell, auch wenn er bewegt wird
    ps.befehl(Befehl::AutomationHalten { ziele: vec![(id.clone(), AutomationsZiel::Lautstaerke)] });
    let [l, _] = ps.rendern(4096, 256);
    assert!((l[4095] - 0.5).abs() < 1e-6, "gehalten: Fader 0 dB, war {}", l[4095]);
    assert!(groesster_schritt(&l) < 0.01, "Übergang ohne Knacken");
    p.spuren[0].kanal.lautstaerke_db = -6.0;
    ps.projekt(&p);
    let [l, _] = ps.rendern(4096, 256);
    assert!((l[4095] - 0.5 * db(-6.0)).abs() < 1e-6, "gehalten und bewegt");
    // losgelassen: zurück zur Kurve
    ps.befehl(Befehl::AutomationHalten { ziele: Vec::new() });
    let [l, _] = ps.rendern(4096, 256);
    assert!((l[4095] - 0.5 * db(-12.0)).abs() < 1e-6, "losgelassen: wieder die Kurve");
    assert!(groesster_schritt(&l) < 0.03);
    // neue Punkte ohne Neuaufbau: wirken sofort
    kurve(&mut p.spuren[0].kanal, AutomationsZiel::Lautstaerke, &[(0.0, pegel(0.0))]);
    ps.projekt(&p);
    let [l, _] = ps.rendern(4096, 256);
    assert!((l[4095] - 0.5).abs() < 1e-6);
    // Kurve geleert (leere Unterspur): wieder der Fader
    kurve(&mut p.spuren[0].kanal, AutomationsZiel::Lautstaerke, &[]);
    ps.projekt(&p);
    let [l, _] = ps.rendern(4096, 256);
    assert!((l[4095] - 0.5 * db(-6.0)).abs() < 1e-6);
}

#[test]
fn cycle_springt_mit() {
    let d = ordner("auto-cycle");
    let mut p = ton(&d);
    p.loop_bereich = LoopBereich { an: true, start: 1.0, ende: 2.0 };
    // im Cycle fällt der Pegel von 0 dB auf −12 dB, jeder Durchgang beginnt wieder oben
    kurve(&mut p.spuren[0].kanal, AutomationsZiel::Lautstaerke, &[(1.0, pegel(0.0)), (2.0, pegel(-12.0))]);
    let (_, [l, _]) = lauf(&d, &p, 4 * SPB, 256);
    let k = &p.spuren[0].kanal.automation.kurven[0];
    // Sample i gehört zu Schlag: 0…2 gerade durch, danach immer wieder 1…2
    let schlag = |i: usize| if i < 2 * SPB { i as f64 / SPB as f64 } else { 1.0 + ((i - 2 * SPB) % SPB) as f64 / SPB as f64 };
    for i in 0..4 * SPB {
        // am Sprung läuft die Rampe über ein Stück
        if i >= 2 * SPB && (i % SPB) < SCHRITT {
            continue;
        }
        let soll = 0.5 * faktor(k.wert_bei(schlag(i)).unwrap());
        assert!((l[i] - soll).abs() < 1e-4, "Sample {i} (Schlag {}): {} statt {soll}", schlag(i), l[i]);
    }
    assert!((l[2 * SPB - 1] - 0.5 * db(-12.0)).abs() < 1e-4, "Ende des ersten Durchgangs unten");
    assert!((l[2 * SPB + SCHRITT] - 0.5).abs() < 1e-3, "zweiter Durchgang beginnt wieder oben: {}", l[2 * SPB + SCHRITT]);
}

/// Gerät, das nicht geladen werden kann: wirkt mit vorgegebener Latenz als reine Verzögerung.
fn verzoegerer(k: &mut Kanal) -> String {
    k.plugin_hinzufuegen(PluginFormat::Clap, "/gibt/es/nicht.clap", "", "Verzögerer").id.clone()
}

/// Der Fader sitzt hinter einem Gerät mit 1000 Samples Latenz. Der Klang wechselt genau dort
/// (Stelle T), wo die Kurve springt. Stimmt der Ausgleich, hört man nur „leise vorher“ und
/// „laut, halbiert nachher“. Liest die Engine die Kurve an der falschen Stelle, steht 1000
/// Samples lang ein falscher Wert da.
#[test]
fn latenzausgleich_am_fader() {
    let d = ordner("auto-latenz-fader");
    let t0 = SPB + 240; // Schlag 1,01
    let halb = pegel(-6.0);
    let g = faktor(halb);
    let mut p = Projekt::neu("Latenz", 120.0);
    let s = stufe(&d, "stufe.wav", 0.2, 0.8, t0);
    // Spur A: Latenz vor dem Fader
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    clip(a, s.clone(), 4.0);
    let pa = verzoegerer(&mut a.kanal);
    kurve(&mut a.kanal, AutomationsZiel::Lautstaerke, &[(0.0, pegel(0.0)), (1.01, pegel(0.0)), (1.01, halb)]);
    // Spur B ohne Latenz, gleiche Kurve: wird hinter dem Fader ausgeglichen
    let b = p.spur_hinzufuegen("B", SpurArt::Audio);
    clip(b, s, 4.0);
    kurve(&mut b.kanal, AutomationsZiel::Lautstaerke, &[(0.0, pegel(0.0)), (1.01, pegel(0.0)), (1.01, halb)]);
    for (stumm_a, stumm_b, anteil) in [(false, true, 1.0f32), (true, false, 1.0), (false, false, 2.0)] {
        p.spuren[0].kanal.stumm = stumm_a;
        p.spuren[1].kanal.stumm = stumm_b;
        let mut ps = pruefstand(&d);
        ps.projekt(&p);
        ps.warten(Duration::from_secs(10)).unwrap();
        ps.latenz_vorgeben(&pa, Some(1000));
        ps.befehl(Befehl::Abspielen);
        ps.pflegen();
        let [l, _] = ps.rendern(2 * SPB, 256);
        // alles kommt 1000 Samples später: der Wechsel liegt bei t0 + 1000
        let w = t0 + 1000;
        assert!(l[..1000].iter().all(|x| *x == 0.0), "Vorlauf");
        for (i, x) in l.iter().enumerate().skip(1000) {
            let soll = if i < w - SCHRITT {
                0.2 * anteil
            } else if i >= w + SCHRITT {
                0.8 * g * anteil
            } else {
                continue;
            };
            assert!((x - soll).abs() < 1e-5, "A stumm {stumm_a}, B stumm {stumm_b}: Sample {i} ist {x} statt {soll} (Wechsel bei {w})");
        }
    }
}

/// Plugin-Parameter kommen auf das Sample genau an, auch hinter einem Plugin mit Latenz
/// („Verzögerung 64“ meldet 64 Samples) und vor einem Ausgleich hinter dem Fader.
#[test]
fn plugin_parameter_zeitgenau_mit_latenz() {
    let d = ordner("auto-param");
    let t0 = SPB + 240; // Schlag 1,01
    let s = stufe(&d, "stufe.wav", 0.5, 1.0, t0);
    let sprung = [(0.0, 1.0), (1.01, 1.0), (1.01, 0.25)];

    // a) [Verzögerung 64] → [Pegel]: der Parameter gehört zu dem Klang, der 64 Samples alt ist
    let mut p = Projekt::neu("Param", 120.0);
    let t = p.spur_hinzufuegen("A", SpurArt::Audio);
    clip(t, s.clone(), 4.0);
    plugin(&mut t.kanal, VERZ, "Verzögerung 64");
    let pg = plugin(&mut t.kanal, PEGEL, "Pegel");
    kurve(&mut t.kanal, AutomationsZiel::Parameter { plugin: pg.clone(), param: PARAM_PEGEL }, &sprung);
    let (_, [l, r]) = lauf(&d, &p, 2 * SPB, 256);
    let w = t0 + 64;
    assert!(l[..64].iter().all(|x| *x == 0.0));
    for i in 64..2 * SPB {
        // vorher 0,5 × 1, ab dem Wechsel 1,0 × 0,25: ein falsch gelegter Parameter ergäbe 0,125 oder 1,0
        let soll = if i < w { 0.5 } else { 0.25 };
        assert_eq!(l[i], soll, "a) Sample {i} (Wechsel bei {w})");
        assert_eq!(r[i], soll);
    }

    // b) [Pegel] auf Spur A, die Latenz liegt auf Spur B: A wird hinter dem Fader verzögert
    let mut p = Projekt::neu("Param", 120.0);
    let t = p.spur_hinzufuegen("A", SpurArt::Audio);
    clip(t, s.clone(), 4.0);
    let pg = plugin(&mut t.kanal, PEGEL, "Pegel");
    kurve(&mut t.kanal, AutomationsZiel::Parameter { plugin: pg, param: PARAM_PEGEL }, &sprung);
    let b = p.spur_hinzufuegen("B", SpurArt::Audio);
    plugin(&mut b.kanal, VERZ, "Verzögerung 64");
    let (_, [l, _]) = lauf(&d, &p, 2 * SPB, 256);
    for i in 64..2 * SPB {
        let soll = if i < w { 0.5 } else { 0.25 };
        assert_eq!(l[i], soll, "b) Sample {i} (Wechsel bei {w})");
    }

    // c) Fahrt: der Parameter folgt der Kurve im Raster von 64 Samples
    let mut p = Projekt::neu("Param", 120.0);
    let t = p.spur_hinzufuegen("A", SpurArt::Audio);
    clip(t, sample(&d, "dc.wav", vec![0.5; 4 * SPB]), 4.0);
    let pg = plugin(&mut t.kanal, PEGEL, "Pegel");
    kurve(&mut t.kanal, AutomationsZiel::Parameter { plugin: pg, param: PARAM_PEGEL }, &[(0.0, 1.0), (1.0, 1.0), (2.0, 0.0)]);
    let (_, [l, _]) = lauf(&d, &p, 3 * SPB, 256);
    let k = &p.spuren[0].kanal.automation.kurven[0];
    let stufe = 64.0 / SPB as f32 * 0.5;
    for i in 0..3 * SPB {
        let soll = 0.5 * k.wert_bei(i as f64 / SPB as f64).unwrap() as f32;
        assert!(l[i] >= soll - 1e-6 && l[i] <= soll + stufe + 1e-6, "c) Sample {i}: {} bei Kurve {soll}", l[i]);
    }
    let werte: std::collections::BTreeSet<u32> = l[SPB..2 * SPB].iter().map(|x| x.to_bits()).collect();
    assert!(werte.len() >= SPB / 64 - 1, "eine Stufe je 64 Samples, es sind {}", werte.len());
    assert_eq!(l[3 * SPB - 1], 0.0);
}

/// Wiedergabe mit Automation auf allen Zielen, dazu neue Kurven und Halten zwischen den
/// Blöcken: der Audio-Kern reserviert nichts.
#[test]
fn automation_reserviert_nichts() {
    let d = ordner("auto-echtzeit");
    let mut p = ton(&d);
    let ClipInhalt::Audio(a) = &mut p.spuren[0].clips[0].inhalt else { unreachable!() };
    a.wiederholen = true;
    p.spuren[0].clips[0].laenge = 64.0;
    p.loop_bereich = LoopBereich { an: true, start: 0.0, ende: 2.0 };
    let bus = p.bus_hinzufuegen("Hall").id.clone();
    let id = p.spuren[0].id.clone();
    let k = &mut p.spuren[0].kanal;
    k.sends.push(Send { id: "s".into(), ziel: bus, pegel_db: -6.0, vor_fader: false, aus: false });
    let pg = plugin(k, PEGEL, "Pegel");
    plugin(k, VERZ, "Verzögerung 64");
    let ziele = [
        AutomationsZiel::Lautstaerke,
        AutomationsZiel::Pan,
        AutomationsZiel::Stumm,
        AutomationsZiel::Send { send: "s".into() },
        AutomationsZiel::Parameter { plugin: pg, param: PARAM_PEGEL },
    ];
    for z in &ziele {
        kurve(k, z.clone(), &[(0.0, 0.2), (0.5, 0.3), (1.0, 0.45), (1.5, 0.1), (1.5, 0.4), (2.0, 0.2)]);
    }
    kurve(&mut p.master, AutomationsZiel::Lautstaerke, &[(0.0, pegel(-3.0)), (2.0, pegel(0.0))]);
    kurve(&mut p.busse[0].kanal, AutomationsZiel::Pan, &[(0.0, 0.3), (2.0, 0.7)]);
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(30)).unwrap();
    ps.pflegen();
    ps.befehl(Befehl::Abspielen);
    let mut l = vec![0f32; 128];
    let mut r = vec![0f32; 128];
    let vorher = violation_count();
    let mut summe = 0f64;
    for b in 0..1200usize {
        if b % 40 == 0 {
            // neue Punkte (wie beim Ziehen oder Aufzeichnen) und ein gehaltener Regler
            let w = 0.2 + (b % 7) as f64 * 0.05;
            for z in &ziele {
                p.spuren[0].kanal.automation.kurve_mut(z).unwrap().punkte[1].wert = w;
            }
            ps.projekt(&p);
            let halten = if b % 80 == 0 { vec![(id.clone(), ziele[(b / 80) % ziele.len()].clone())] } else { Vec::new() };
            ps.befehl(Befehl::AutomationHalten { ziele: halten });
        }
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
        summe += l.iter().map(|x| x.abs() as f64).sum::<f64>();
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Kern mit Automation");
    assert!(summe > 1.0, "es kam Ton");
}

fn wav_lesen(pfad: &Path) -> Vec<f32> {
    hound::WavReader::open(pfad).unwrap().samples::<f32>().map(|s| s.unwrap()).collect()
}

/// Wiedergabe (offline gerendert) und WAV-Export klingen gleich, und Speichern und Laden des
/// Projekts ändern nichts am Ergebnis.
#[test]
fn export_wie_wiedergabe_und_nach_dem_laden() {
    let d = ordner("auto-export");
    let n = 4 * SPB;
    let v: Vec<f32> = (0..n).map(|i| (std::f64::consts::TAU * 220.0 * i as f64 / SR as f64).sin() as f32 * 0.5).collect();
    let s = sample(&d, "ton.wav", v);
    let mut p = Projekt::neu("Export", 120.0);
    let bus = p.bus_hinzufuegen("Hall").id.clone();
    let t = p.spur_hinzufuegen("Ton", SpurArt::Audio);
    clip(t, s, 4.0);
    let k = &mut t.kanal;
    k.sends.push(Send { id: "s".into(), ziel: bus, pegel_db: -12.0, vor_fader: false, aus: false });
    plugin(k, VERZ, "Verzögerung 64");
    let pg = plugin(k, PEGEL, "Pegel");
    k.automation.kurve_oder_neu(&AutomationsZiel::Lautstaerke).punkte = vec![
        Punkt { schlag: 0.0, wert: pegel(-20.0), form: Kurvenform::Bogen { biegung: -0.6 } },
        Punkt::neu(2.0, pegel(0.0)),
        Punkt::neu(4.0, pegel(-9.0)),
    ];
    kurve(k, AutomationsZiel::Pan, &[(0.0, 0.2), (4.0, 0.9)]);
    kurve(k, AutomationsZiel::Stumm, &[(0.0, 0.0), (3.0, 0.0), (3.0, 1.0), (3.25, 1.0), (3.25, 0.0)]);
    kurve(k, AutomationsZiel::Send { send: "s".into() }, &[(0.0, 0.0), (1.0, pegel(0.0))]);
    kurve(k, AutomationsZiel::Parameter { plugin: pg, param: PARAM_PEGEL }, &[(0.0, 1.0), (1.5, 1.0), (1.5, 0.5), (2.5, 1.0)]);
    kurve(&mut p.master, AutomationsZiel::Lautstaerke, &[(0.0, pegel(0.0)), (4.0, pegel(-6.0))]);

    // Wiedergabe: 64 Samples Vorlauf der Plugins, dann der Song
    let (_, [l, r]) = lauf(&d, &p, n + 64, 1024);
    assert!(l[..64].iter().all(|x| *x == 0.0));
    let export = |p: &Projekt, name: &str| {
        let ziel = d.join(name);
        let e = Export { ziel: ziel.clone(), bereich: None, abtastrate: SR, bits: 32, ausklang_s: 0.0 };
        Engine::exportieren(p, &Quelle(d.clone()), &e, &mut |_| {}).unwrap();
        wav_lesen(&ziel)
    };
    let w = export(&p, "mix.wav");
    assert_eq!(w.len(), 2 * n);
    let mut max = 0f32;
    for i in 0..n {
        max = max.max((w[2 * i] - l[i + 64]).abs()).max((w[2 * i + 1] - r[i + 64]).abs());
    }
    assert!(max < 1e-6, "Export weicht von der Wiedergabe ab: {max}");
    // die Automation ist wirklich drin: ohne sie klingt es anders
    let mut ohne = p.clone();
    ohne.spuren[0].kanal.automation.modus = AutomationsModus::Aus;
    ohne.master.automation.modus = AutomationsModus::Aus;
    let o = export(&ohne, "ohne.wav");
    let unterschied = w.iter().zip(&o).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
    assert!(unterschied > 0.1, "ohne Automation müsste es anders klingen ({unterschied})");
    // Speichern und Laden: dieselbe Datei
    // (serde_json liest lange Dezimalbrüche ohne `float_roundtrip` auf ein Bit genau, darum der
    // Vergleich am Klang und nicht an den Kurvenwerten)
    let geladen = Projekt::aus_json(&p.als_json()).unwrap();
    assert_eq!(geladen.spuren[0].kanal.automation.kurven.len(), 5);
    let w2 = export(&geladen, "geladen.wav");
    let max = w.iter().zip(&w2).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
    assert!(w.len() == w2.len() && max < 1e-6, "nach Speichern und Laden klingt es anders: {max}");
}
