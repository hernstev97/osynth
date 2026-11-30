//! Sidechain (OSY-1), offline mit dem eigenen Test-Plugin (`crates/osynth-testplugin`, CLAP)
//! in echten Plugin-Prozessen: Kick duckt den Bass, Abgriffe vor den Effekten, vor und nach dem
//! Fader, Summe mehrerer Quellen, Bus als Quelle einer Spur, Latenzausgleich über den
//! Sidechain-Weg, Schleifen werden abgelehnt, keine Reservierung im Audio-Thread.
//!
//! Nichts ist hörbar: alles rendert in Puffer.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Befehl, Ereignis, Pruefstand, sidechain_quellen};
use osynth_modell::*;
use std::path::PathBuf;
use std::time::Duration;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const DURCH: &str = "osynth.test.sidechain-durch";
const DUCKER: &str = "osynth.test.ducker";
const VERZ: &str = "osynth.test.verzoegerung";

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

fn plugin(k: &mut Kanal, id: &str, name: &str) -> String {
    let p = k.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), id, name);
    p.id.clone()
}

fn quelle(kanal: &str, abgriff: Abgriff) -> SidechainQuelle {
    SidechainQuelle { kanal: kanal.into(), abgriff }
}

fn geraet<'a>(p: &'a mut Projekt, id: &str) -> &'a mut Plugin {
    p.spuren
        .iter_mut()
        .map(|s| &mut s.kanal)
        .chain(p.busse.iter_mut().map(|b| &mut b.kanal))
        .flat_map(|k| k.geraete.iter_mut())
        .find(|g| g.id == id)
        .unwrap()
}

/// Laden (Plugins in eigenen Prozessen), abspielen, `n` Samples rendern.
fn lauf(d: &std::path::Path, p: &Projekt, n: usize) -> (Pruefstand, [Vec<f32>; 2]) {
    let mut ps = pruefstand(d);
    ps.projekt(p);
    ps.warten(Duration::from_secs(30)).unwrap();
    // Neben-Eingänge sind erst nach dem Laden bekannt: ein Abgleich baut den Graphen damit
    ps.pflegen();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let aus = ps.rendern(n, 256);
    (ps, aus)
}

/// Audioclip ohne die 2-ms-Kantenblende (Werte bleiben exakt)
fn clip(t: &mut Spur, s: SampleVerweis, laenge: f64) {
    let mut a = AudioClip::neu(s);
    a.ohne_kantenblende = true;
    t.clip_hinzufuegen("Clip", 0.0, laenge, ClipInhalt::Audio(a));
}

/// Mono-Sample (auf beiden Seiten gleich) aus Werten
fn sample(d: &std::path::Path, name: &str, v: Vec<f32>) -> SampleVerweis {
    wav(d, name, &[v.clone(), v], SR)
}

/// Kick: Impulsfolge (0,8 für 100 Samples alle 12000 Samples), sonst still
fn kick(d: &std::path::Path) -> SampleVerweis {
    let mut v = vec![0f32; SR as usize];
    for s in (0..v.len()).step_by(12000) {
        for x in v.iter_mut().skip(s).take(100) {
            *x = 0.8;
        }
    }
    sample(d, "kick.wav", v)
}

#[test]
fn neben_eingang_wird_gemeldet() {
    let d = ordner("sc-melden");
    let mut p = Projekt::neu("SC", 120.0);
    let t = p.spur_hinzufuegen("Bass", SpurArt::Audio);
    let id = plugin(&mut t.kanal, DUCKER, "Ducker");
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(30)).unwrap();
    let st = ps.status();
    let neben = st.neben_eingaenge.iter().find(|(i, _)| *i == id).map(|(_, v)| v.clone());
    assert_eq!(neben, Some(vec![2]), "Ducker hat einen Stereo-Neben-Eingang");
}

#[test]
fn kick_duckt_bass() {
    let d = ordner("sc-duck");
    let k = kick(&d);
    let bass = sample(&d, "bass.wav", vec![0.5; SR as usize]);
    let mut p = Projekt::neu("Ducking", 120.0);
    let kick_id = {
        let t = p.spur_hinzufuegen("Kick", SpurArt::Audio);
        clip(t, k, 2.0);
        // Geisterspur: stumm, der Sidechain greift vor dem Fader ab
        t.kanal.stumm = true;
        t.id.clone()
    };
    let t = p.spur_hinzufuegen("Bass", SpurArt::Audio);
    clip(t, bass, 2.0);
    let comp = plugin(&mut t.kanal, DUCKER, "Ducker");
    geraet(&mut p, &comp).sidechain.push(quelle(&kick_id, Abgriff::VorFader));
    let (_, [l, r]) = lauf(&d, &p, 40000);
    // Bass 0,5 × (1 − 0,8) = 0,1 während des Kicks, sonst 0,5; Kick selbst ist stumm
    for (i, (&a, &b)) in l.iter().zip(&r).enumerate().take(40000) {
        let im_kick = i % 12000 < 100;
        let soll = if im_kick { 0.5 * (1.0 - 0.8f32) } else { 0.5 };
        assert!((a - soll).abs() < 1e-6 && (b - soll).abs() < 1e-6, "Sample {i}: {a} statt {soll}");
    }
    // Null-Test: ohne Sidechain reicht der Ducker bitgleich durch
    geraet(&mut p, &comp).sidechain.clear();
    let (_, [l2, _]) = lauf(&d, &p, 40000);
    assert!(l2.iter().all(|&x| x == 0.5), "ohne Sidechain nicht bitgleich");
}

#[test]
fn abgriffe_und_summe() {
    let d = ordner("sc-abgriffe");
    let a = sample(&d, "a.wav", vec![0.1; SR as usize]);
    let b = sample(&d, "b.wav", vec![0.02; SR as usize]);
    let mut p = Projekt::neu("Abgriffe", 120.0);
    let qa = {
        let t = p.spur_hinzufuegen("A", SpurArt::Audio);
        clip(t, a, 2.0);
        t.kanal.lautstaerke_db = -6.0;
        // Ducker hinter dem Abgriff „vor den Effekten“: wirkt ohne eigenen Sidechain wie 1,0
        // (bitgleich), macht die Kette aber nicht leer
        plugin(&mut t.kanal, DUCKER, "A-Ducker");
        t.id.clone()
    };
    let qb = {
        let t = p.spur_hinzufuegen("B", SpurArt::Audio);
        clip(t, b, 2.0);
        t.id.clone()
    };
    let ziel = {
        let t = p.spur_hinzufuegen("Ziel", SpurArt::Audio);
        let id = plugin(&mut t.kanal, DURCH, "Durch");
        // nur das Ziel hören
        t.kanal.solo = true;
        id
    };
    let fader = db_zu_faktor(-6.0) as f32;
    let fall = |p: &mut Projekt, q: Vec<SidechainQuelle>| {
        geraet(p, &ziel).sidechain = q;
    };
    // vor dem Fader: 0,1 (Solo auf dem Ziel schaltet A stumm, vor dem Fader egal)
    fall(&mut p, vec![quelle(&qa, Abgriff::VorFader)]);
    let (_, [l, _]) = lauf(&d, &p, 4000);
    assert!(l[100..].iter().all(|&x| (x - 0.1).abs() < 1e-7), "vor dem Fader: {}", l[100]);
    // vor den Effekten: ebenfalls 0,1
    fall(&mut p, vec![quelle(&qa, Abgriff::VorEffekten)]);
    let (_, [l, _]) = lauf(&d, &p, 4000);
    assert!(l[100..].iter().all(|&x| (x - 0.1).abs() < 1e-7), "vor den Effekten: {}", l[100]);
    // nach dem Fader: A ist durch das Solo des Ziels stumm → Stille; ohne Solo 0,1 × −6 dB
    fall(&mut p, vec![quelle(&qa, Abgriff::NachFader)]);
    let (_, [l, _]) = lauf(&d, &p, 4000);
    assert!(l[100..].iter().all(|&x| x == 0.0), "nach dem Fader trotz Stumm: {}", l[100]);
    p.spuren[2].kanal.solo = false;
    p.spuren[0].kanal.ausgang = Ausgang::Master;
    p.spuren[0].kanal.stumm = false;
    p.spuren[1].kanal.stumm = true;
    p.spuren[0].kanal.pan = 0.0;
    // Ziel allein hören: A und B laufen nicht auf den Master
    let bus = p.bus_hinzufuegen("Weg").id.clone();
    p.busse[0].kanal.stumm = true;
    p.spuren[0].kanal.ausgang = Ausgang::Bus(bus.clone());
    p.spuren[1].kanal.ausgang = Ausgang::Bus(bus);
    let (_, [l, _]) = lauf(&d, &p, 4000);
    assert!(l[100..].iter().all(|&x| (x - 0.1 * fader).abs() < 1e-6), "nach dem Fader: {} statt {}", l[100], 0.1 * fader);
    // zwei Quellen werden summiert (B ist stumm, vor dem Fader trotzdem da)
    fall(&mut p, vec![quelle(&qa, Abgriff::NachFader), quelle(&qb, Abgriff::VorFader)]);
    let (_, [l, _]) = lauf(&d, &p, 4000);
    let soll = 0.1 * fader + 0.02;
    assert!(l[100..].iter().all(|&x| (x - soll).abs() < 1e-6), "Summe: {} statt {soll}", l[100]);
}

#[test]
fn bus_als_quelle_einer_spur() {
    // Bus „Drums“ wird von einer Spur gespeist und ist Quelle für ein Plugin auf einer Spur.
    // Der Rechenplan rechnet den Bus vor der Zielspur: das Signal kommt im selben Block an.
    let d = ordner("sc-bus");
    let mut v = vec![0f32; SR as usize];
    v[5000] = 0.5;
    let imp = sample(&d, "imp.wav", v);
    let mut p = Projekt::neu("Bus", 120.0);
    let drums = p.bus_hinzufuegen("Drums").id.clone();
    p.busse[0].kanal.stumm = true;
    let t = p.spur_hinzufuegen("Kick", SpurArt::Audio);
    clip(t, imp, 2.0);
    t.kanal.ausgang = Ausgang::Bus(drums.clone());
    let t = p.spur_hinzufuegen("Ziel", SpurArt::Audio);
    let ziel = plugin(&mut t.kanal, DURCH, "Durch");
    geraet(&mut p, &ziel).sidechain.push(quelle(&drums, Abgriff::VorFader));
    let (_, [l, _]) = lauf(&d, &p, 10000);
    let treffer: Vec<(usize, f32)> = l.iter().enumerate().filter(|(_, x)| x.abs() > 1e-6).map(|(i, x)| (i, *x)).collect();
    assert_eq!(treffer, vec![(5000, 0.5)]);
}

#[test]
fn latenzausgleich_ueber_den_sidechain() {
    // Quelle A hat ein Plugin mit 64 Samples Latenz; das Ziel hört nach dem Fader ab und gibt
    // den Sidechain aus. Ohne Ausgleich lägen A (verzögert) und Ziel (Sidechain) 64 Samples
    // auseinander; mit Ausgleich fallen beide Impulse auf dieselbe Stelle.
    let d = ordner("sc-latenz");
    let mut v = vec![0f32; SR as usize];
    v[3000] = 0.25;
    let imp = sample(&d, "imp.wav", v);
    for abgriff in [Abgriff::VorFader, Abgriff::VorEffekten, Abgriff::NachFader] {
        let mut p = Projekt::neu("Latenz", 120.0);
        let qa = {
            let t = p.spur_hinzufuegen("A", SpurArt::Audio);
            clip(t, imp.clone(), 2.0);
            plugin(&mut t.kanal, VERZ, "Verzögerung 64");
            t.id.clone()
        };
        let t = p.spur_hinzufuegen("Ziel", SpurArt::Audio);
        let ziel = plugin(&mut t.kanal, DURCH, "Durch");
        geraet(&mut p, &ziel).sidechain.push(quelle(&qa, abgriff));
        let (_, [l, _]) = lauf(&d, &p, 8000);
        let treffer: Vec<(usize, f32)> = l.iter().enumerate().filter(|(_, x)| x.abs() > 1e-6).map(|(i, x)| (i, *x)).collect();
        assert_eq!(treffer, vec![(3064, 0.5)], "Abgriff {abgriff:?}");
    }
}

#[test]
fn schleife_wird_abgelehnt() {
    let d = ordner("sc-schleife");
    let mut p = Projekt::neu("Schleife", 120.0);
    let bus = p.bus_hinzufuegen("Drums").id.clone();
    let (spur, comp) = {
        let t = p.spur_hinzufuegen("Kick", SpurArt::Audio);
        t.kanal.ausgang = Ausgang::Bus(bus.clone());
        let c = plugin(&mut t.kanal, DUCKER, "Ducker");
        (t.id.clone(), c)
    };
    let andere = p.spur_hinzufuegen("Snare", SpurArt::Audio).id.clone();
    // Auswahl der Oberfläche: eigener Kanal und der Bus dahinter gesperrt, die andere Spur frei
    let wahl = sidechain_quellen(&p, &comp);
    let grund = |id: &str| wahl.iter().find(|w| w.kanal == id).unwrap().gesperrt.clone();
    assert!(grund(&spur).is_some());
    assert!(grund(&bus).unwrap().contains("Schleife"), "{:?}", grund(&bus));
    assert_eq!(grund(&andere), None);
    // trotzdem eingetragen (z. B. altes Projekt): Engine lehnt mit Klartext ab, spielt weiter
    geraet(&mut p, &comp).sidechain.push(quelle(&bus, Abgriff::VorFader));
    let (mut ps, [l, _]) = lauf(&d, &p, 2000);
    assert!(l.iter().all(|x| x.is_finite()));
    let ev = ps.ereignisse();
    let meldung = ev.iter().find_map(|e| match e {
        Ereignis::Fehler(t) if t.contains("Sidechain") => Some(t.clone()),
        _ => None,
    });
    assert_eq!(meldung.as_deref(), Some("Sidechain von „Drums“ für „Ducker“ auf „Kick“ ignoriert: würde eine Schleife bilden"));
    // Sidechain von einem anderen Plugin, das in die Quelle fließt, wird ebenfalls erkannt
    let snare_comp = plugin(&mut p.spuren[1].kanal, DUCKER, "Snare-Ducker");
    geraet(&mut p, &comp).sidechain = vec![quelle(&andere, Abgriff::VorFader)];
    let wahl = sidechain_quellen(&p, &snare_comp);
    assert!(wahl.iter().find(|w| w.kanal == spur).unwrap().gesperrt.is_some(), "Kick hört auf Snare: Snare darf nicht auf Kick hören");
}

#[test]
fn sidechain_reserviert_nichts() {
    let d = ordner("sc-echtzeit");
    let k = kick(&d);
    let bass = sample(&d, "bass.wav", vec![0.3; SR as usize]);
    let mut p = Projekt::neu("Echtzeit", 120.0);
    let bus = p.bus_hinzufuegen("Drums").id.clone();
    let kick_id = {
        let t = p.spur_hinzufuegen("Kick", SpurArt::Audio);
        clip(t, k, 4.0);
        t.kanal.ausgang = Ausgang::Bus(bus.clone());
        plugin(&mut t.kanal, VERZ, "Verzögerung 64");
        t.id.clone()
    };
    let t = p.spur_hinzufuegen("Bass", SpurArt::Audio);
    clip(t, bass, 4.0);
    let comp = plugin(&mut t.kanal, DUCKER, "Ducker");
    geraet(&mut p, &comp).sidechain = vec![quelle(&kick_id, Abgriff::VorEffekten), quelle(&bus, Abgriff::NachFader)];
    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(Duration::from_secs(30)).unwrap();
    ps.pflegen();
    ps.befehl(Befehl::Abspielen);
    ps.pflegen();
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    let vorher = violation_count();
    for b in 0..1500usize {
        if b % 300 == 150 {
            // Abgriff wechseln: neuer Graph (außerhalb des Audio-Threads)
            let g = geraet(&mut p, &comp);
            g.sidechain[0].abgriff = if g.sidechain[0].abgriff == Abgriff::VorEffekten { Abgriff::NachFader } else { Abgriff::VorEffekten };
        }
        ps.projekt(&p);
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
    }
    assert_eq!(violation_count() - vorher, 0, "Reservierungen im Audio-Thread");
}
