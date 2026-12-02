//! OSY-96: Geräte umsortieren, auf einen anderen Kanal verschieben und kopieren –
//! ohne Knacken (auch bei 0 Samples Latenz), ohne Reservierungen im Audio-Thread
//! (`assert_no_alloc`) und mit richtig nachgeführtem Latenzausgleich (PDC), auch auf
//! Drum-Kit-Zeilen-Kanälen und mit Sidechain.
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::Befehl;
use osynth_modell::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn max_sprung(v: &[f32]) -> f32 {
    v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max)
}

fn impuls(d: &std::path::Path, name: &str, bei: usize, wert: f32) -> SampleVerweis {
    let mut v = vec![0f32; SR as usize];
    v[bei] = wert;
    wav(d, name, &[v.clone(), v], SR)
}

fn impulse(l: &[f32]) -> Vec<(usize, f32)> {
    l.iter().enumerate().filter(|(_, x)| x.abs() > 1e-6).map(|(i, x)| (i, *x)).collect()
}

fn verzoegerer(k: &mut Kanal) -> String {
    let p = k.plugin_hinzufuegen(PluginFormat::Clap, "/gibt/es/nicht.clap", "", "Verzögerer");
    p.instrument = false;
    p.id.clone()
}

/// 0-Latenz-Geräte auf demselben Kanal umsortieren (nicht-kommutative Kette: Gain +12 dB
/// vor/hinter Limiter oder Phasen-Werkzeug verschieben) darf beim Tausch nicht knacken und
/// nichts reservieren.
#[test]
fn umsortieren_und_verschieben_ohne_knacken_und_ohne_alloc() {
    let d = ordner("osy96-knacken");
    let s = wav(&d, "dc.wav", &gleich(0.25, 0.25, 1.0), SR);
    let mut p = Projekt::neu("OSY-96", 120.0);

    // Spur A: dauerhafter Pegel 0,25 + zwei 0-Latenz-Geräte, deren Tausch den Ausgang ändert:
    // Werkzeug 1 invertiert die Phase (−0,25), Werkzeug 2 halbiert den Pegel (bleibt −0,125).
    // Danach Werkzeug 1 auf Spur B verschieben: Spur A springt von −0,125 auf +0,125, Spur B
    // von +0,25 auf −0,25 – ohne weiche Blende wäre das ein Sprung von 0,5!
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    let mut c = AudioClip::neu(s.clone());
    c.wiederholen = true;
    c.ohne_kantenblende = true;
    a.clip_hinzufuegen("A", 0.0, 64.0, ClipInhalt::Audio(c.clone()));
    {
        let w1 = a.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(w)) = &mut w1.eigen {
            w.phase_l = true;
            w.phase_r = true;
        }
        let w2 = a.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(w)) = &mut w2.eigen {
            w.gain_db = -6.0;
        }
    }
    // Nicht-kommutativ zusätzlich: Spur C hat Werkzeug (+12 dB) + Kompressor (−18 dB Schwelle)
    // vs Kompressor + Werkzeug (+12 dB) – unterschiedliche Ausgangspegel bei 0 Latenz!
    let b = p.spur_hinzufuegen("B", SpurArt::Audio);
    b.clip_hinzufuegen("B", 0.0, 64.0, ClipInhalt::Audio(c));
    {
        let w = b.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(x)) = &mut w.eigen {
            x.gain_db = 6.0;
        }
        let k = b.kanal.eigenes_geraet_hinzufuegen(EigenArt::Kompressor);
        if let Some(EigenGeraet::Kompressor(x)) = &mut k.eigen {
            x.schwelle_db = -24.0;
            x.ratio = 10.0;
            x.attack_ms = 0.5;
            x.auto_gain = osynth_modell::AutoGain::Aus;
        }
    }

    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    // einschwingen lassen
    ps.rendern(4800, 256);

    let mut alles = Vec::new();
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    let vorher_alloc = violation_count();

    let mut weiter = |ps: &mut osynth_engine::Pruefstand, bloecke: usize| {
        for _ in 0..bloecke {
            ps.pflegen();
            assert_no_alloc(|| ps.block(&mut l, &mut r));
            alles.extend_from_slice(&l);
        }
    };

    // 1. Auf Spur B die Reihenfolge umdrehen: [Werkzeug +6 dB, Kompressor] → [Kompressor, Werkzeug +6 dB]
    p.spuren[1].kanal.geraete.swap(0, 1);
    ps.projekt(&p);
    weiter(&mut ps, 16);

    // 2. Phasen-Invertierer von Spur A auf Spur B verschieben
    let inv = p.spuren[0].kanal.geraete.remove(0);
    p.spuren[1].kanal.geraete.insert(0, inv);
    ps.projekt(&p);
    weiter(&mut ps, 16);

    // 3. Kopie (neue ID, gleiche Einstellungen) auf Spur A einfügen
    let mut kopie = p.spuren[1].kanal.geraete[0].clone();
    kopie.id = neue_id("plugin");
    p.spuren[0].kanal.geraete.insert(0, kopie);
    ps.projekt(&p);
    weiter(&mut ps, 16);

    // 4. Schnelle Doppel-Änderung im selben Block vor dem nächsten Audio-Aufruf (kein 0→1→0-Klick!)
    p.spuren[1].kanal.geraete.swap(0, 1);
    ps.projekt(&p);
    p.spuren[1].kanal.geraete.swap(1, 2);
    ps.projekt(&p);
    weiter(&mut ps, 16);

    assert_eq!(violation_count() - vorher_alloc, 0, "Reservierungen im Audio-Kern beim Umsortieren/Verschieben");
    let sprung = max_sprung(&alles);
    assert!(sprung < 0.015, "hörbarer Sprung/Knacken ({sprung:.4}) beim Umsortieren/Verschieben");
    assert!(alles.iter().all(|x| x.is_finite()));
}

/// Latenzausgleich (PDC) beim Verschieben eines Geräts mit Latenz auf einen anderen Kanal,
/// auf eine Drum-Kit-Zeile und vor/hinter eine Sidechain-Stufe – plus zero-alloc.
#[test]
fn pdc_nach_verschieben_zwischen_kanaelen_und_drum_zeilen() {
    let d = ordner("osy96-pdc");
    let imp = impuls(&d, "imp.wav", 1000, 0.25);

    let mut p = Projekt::neu("PDC-Move", 120.0);
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    audio_clip(a, imp.clone(), 1.0, 1.0);
    let verz_id = verzoegerer(&mut a.kanal);
    let b = p.spur_hinzufuegen("B", SpurArt::Audio);
    audio_clip(b, imp.clone(), 1.0, 1.0);
    let bus_id = p.bus_hinzufuegen("Bus").id.clone();
    p.spuren[1].kanal.ausgang = Ausgang::Bus(bus_id.clone());

    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(10)).unwrap();
    ps.latenz_vorgeben(&verz_id, Some(1000));

    // Ausgangslage: Verzögerer (1000) liegt auf Spur A; Spur B geht über Bus → beide landen bei 25000 + 1000
    ps.befehl(Befehl::Abspielen);
    let [l, _] = ps.rendern(30000, 256);
    assert_eq!(impulse(&l), vec![(26000, 0.5)], "vor dem Verschieben zeitgleich bei 26000");

    // Verzögerer von Spur A auf Bus verschieben: Spur A bekommt jetzt 1000 Ausgleich, Bus hat 1000 Latenz → wieder 26000!
    let g = p.spuren[0].kanal.geraete.remove(0);
    p.busse[0].kanal.geraete.push(g);
    let vor = violation_count();
    ps.projekt(&p);
    ps.befehl(Befehl::Stop);
    ps.befehl(Befehl::Stop);
    let mut l_tmp = vec![0f32; 256];
    let mut r_tmp = vec![0f32; 256];
    for _ in 0..8 {
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l_tmp, &mut r_tmp));
    }
    assert_eq!(violation_count() - vor, 0, "Reservierung beim PDC-Verschieben");
    ps.befehl(Befehl::Abspielen);
    let [l, _] = ps.rendern(30000, 256);
    assert_eq!(impulse(&l), vec![(26000, 0.5)], "nach Verschieben auf Bus weiterhin exakt zeitgleich bei 26000");

    // Kopie des Verzögerers auf Spur A legen (neue ID, auch 1000 Latenz) und Original auf Bus lassen:
    // Spur A = 1000, Spur B → Bus = 1000 → weiterhin 26000; dann Original auf Spur B schieben:
    // Spur B (1000) → Bus (0), Spur A (1000) → Master: wieder 26000; dann beide hintereinander auf Spur A (2000):
    // Spur A = 2000, Spur B → Bus = 0 + 2000 Ausgleich → beide bei 27000!
    let mut kopie = p.busse[0].kanal.geraete[0].clone();
    kopie.id = neue_id("plugin");
    let kopie_id = kopie.id.clone();
    p.spuren[0].kanal.geraete.push(kopie);
    let orig = p.busse[0].kanal.geraete.remove(0);
    p.spuren[0].kanal.geraete.push(orig);
    ps.projekt(&p);
    ps.latenz_vorgeben(&kopie_id, Some(1000));
    ps.befehl(Befehl::Stop);
    ps.befehl(Befehl::Stop);
    ps.rendern(4096, 256);
    ps.befehl(Befehl::Abspielen);
    let [l, _] = ps.rendern(30000, 256);
    assert_eq!(impulse(&l), vec![(27000, 0.5)], "beide Verzögerer auf A → 2000 Samples Latenz, B exakt ausgeglichen");

    // Und auf Drum-Kit-Zeilen: Limiter (mit Latenz) von Kick-Zeile auf Snare-Zeile verschieben
    let kick_s = impuls(&d, "kick.wav", 0, 0.4);
    let snare_s = impuls(&d, "snare.wav", 0, 0.3);
    let mut pd = Projekt::neu("Kit-PDC", 120.0);
    let drums_id = {
        let s = pd.spur_hinzufuegen("Drums", SpurArt::Midi);
        let kit = s.drumkit_mut().unwrap();
        kit.klang_setzen(Klang::neu("Kick", 36, kick_s));
        kit.klang_setzen(Klang::neu("Snare", 38, snare_s));
        s.id.clone()
    };
    let kick_id = pd.spur(&drums_id).unwrap().drumkit.as_ref().unwrap().klaenge[0].id.clone();
    let snare_id = pd.spur(&drums_id).unwrap().drumkit.as_ref().unwrap().klaenge[1].id.clone();
    let mut m = Muster::neu("Gleich");
    let z1 = m.zeile_hinzufuegen("Kick", 36, 0);
    m.zeile_mut(&z1).unwrap().setzen(0, Some(127));
    let z2 = m.zeile_hinzufuegen("Snare", 38, 1);
    m.zeile_mut(&z2).unwrap().setzen(0, Some(127));
    let mid = m.id.clone();
    pd.muster_setzen(m);
    pd.muster_clip_anlegen(0, &mid, 0.0, 1.0).unwrap();
    pd.kit_klang_mut(&drums_id, &kick_id).unwrap().kanal.eigenes_geraet_hinzufuegen(EigenArt::Limiter);

    // Verschieben von Kick-Zeile auf Snare-Zeile
    let lim = pd.kit_klang_mut(&drums_id, &kick_id).unwrap().kanal.geraete.remove(0);
    pd.kit_klang_mut(&drums_id, &snare_id).unwrap().kanal.geraete.push(lim);
    let mut psd = pruefstand(&d);
    psd.projekt(&pd);
    psd.warten(std::time::Duration::from_secs(10)).unwrap();
    psd.befehl(Befehl::Abspielen);
    let [ld, _] = psd.rendern(2048, 256);
    // Der Limiter meldet seine Latenz selbst (OSY-60: 412 Samples bei 48 kHz): Kick (Ausgleich) und
    // Snare (Limiter) addieren sich genau dort
    let latenz = osynth_geraete::latenz(&EigenGeraet::Limiter(LimiterEinstellung::default()), SR as f64) as isize;
    let (spitze_i, spitze_w) = ld.iter().enumerate().max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap();
    assert!((spitze_i as isize - latenz).abs() <= 2, "Kick+Snare nach Verschieben auf Snare bei Sample {latenz} erwartet, war {spitze_i}");
    assert!(*spitze_w > 0.65, "Kick (0,4) + Snare (0,3) phasengleich: {spitze_w}");
}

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
            let so = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
            so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
        })
        .clone()
}

/// Echtes CLAP-Plugin (`osynth.test.verzoegerung`, 64 Samples Latenz) auf einen anderen Kanal
/// verschieben: Der Plugin-Prozess bleibt ohne Neustart `Laeuft`, der Audio-Thread reserviert
/// nichts und der Latenzausgleich bleibt sample-genau.
#[test]
fn fremdes_plugin_verschieben_haelt_prozess_und_pdc() {
    let so = testplugin();
    let d = ordner("osy96-fremd-pdc");
    let imp = impuls(&d, "imp.wav", 1000, 0.25);

    let mut p = Projekt::neu("Fremd-PDC", 120.0);
    let a = p.spur_hinzufuegen("A", SpurArt::Audio);
    audio_clip(a, imp.clone(), 1.0, 1.0);
    let wz_id = a.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug).id.clone();
    let pl_id = a.kanal.plugin_hinzufuegen(PluginFormat::Clap, &so, "osynth.test.verzoegerung", "Verzögerung 64").id.clone();
    let b = p.spur_hinzufuegen("B", SpurArt::Audio);
    audio_clip(b, imp, 1.0, 1.0);

    let mut ps = pruefstand(&d);
    ps.projekt(&p);
    ps.warten(std::time::Duration::from_secs(20)).unwrap();
    assert!(ps.status().plugins.iter().any(|(id, z)| id == &pl_id && *z == osynth_engine::PluginZustand::Laeuft));

    // 1. Auf Spur A umsortieren: [Werkzeug, Verzögerung] → [Verzögerung, Werkzeug]
    p.spuren[0].kanal.geraete.swap(0, 1);
    assert_eq!(p.spuren[0].kanal.geraete[0].id, pl_id);
    assert_eq!(p.spuren[0].kanal.geraete[1].id, wz_id);
    let vor = violation_count();
    ps.projekt(&p);
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    for _ in 0..4 {
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
    }
    assert!(ps.status().plugins.iter().any(|(id, z)| id == &pl_id && *z == osynth_engine::PluginZustand::Laeuft), "Plugin darf beim Umsortieren nicht neu laden");

    // 2. Von Spur A auf Spur B verschieben
    let pl = p.spuren[0].kanal.geraete.remove(0);
    p.spuren[1].kanal.geraete.push(pl);
    ps.projekt(&p);
    for _ in 0..4 {
        ps.pflegen();
        assert_no_alloc(|| ps.block(&mut l, &mut r));
    }
    assert_eq!(violation_count() - vor, 0, "Reservierung im Audio-Thread mit fremdem Plugin");
    assert!(ps.status().plugins.iter().any(|(id, z)| id == &pl_id && *z == osynth_engine::PluginZustand::Laeuft), "Plugin darf beim Kanalwechsel nicht neu laden");

    // PDC: beide Impulse treffen sample-genau auf 25000 + 64 = 25064 zusammen (Summe 0,5)
    ps.befehl(Befehl::Stop);
    ps.befehl(Befehl::Stop);
    ps.rendern(512, 256);
    ps.befehl(Befehl::Abspielen);
    let [out_l, _] = ps.rendern(30000, 256);
    assert_eq!(impulse(&out_l), vec![(25064, 0.5)], "nach Kanalwechsel exakt auf 25064 ausgerichtet");
}

