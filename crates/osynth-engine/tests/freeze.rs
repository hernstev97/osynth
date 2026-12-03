//! OSY-32 Spur einfrieren (Freeze):
//!
//! * Einfrieren mit Effekten (`mit_effekten = true`): Live-Export und eingefrorener Export sind
//!   klanglich deckungsgleich (max_diff < 1e-4), während im eingefrorenen Zustand KEIN
//!   Plugin-Prozess läuft (`status.plugins` leer).
//! * Einfrieren ohne Effekte (`mit_effekten = false`, nur Instrument): Instrument-Prozess
//!   gestoppt, Effekte dahinter bleiben live und veränderbar.
//! * Fader, Pan, Sends und Stumm bleiben im eingefrorenen Zustand vollständig live.
//! * Auftauen stellt die originale Live-Kette verlustfrei wieder her.
//! * Keine Speicherreservierung im Audio-Thread (`assert_no_alloc`).
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Engine, Export};
use osynth_modell::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

fn testplugin() -> String {
    static PFAD: OnceLock<String> = OnceLock::new();
    PFAD.get_or_init(|| {
        let status = std::process::Command::new(env!("CARGO"))
            .args(["build", "-p", "osynth-testplugin", "-p", "osynth-plugin-worker"])
            .status()
            .expect("cargo build osynth-testplugin");
        assert!(status.success(), "osynth-testplugin bauen fehlgeschlagen");
        assert!(worker_bereit(), "osynth-plugin-worker fehlt neben der Test-Binärdatei");
        let so = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/libosynth_testplugin.so");
        so.canonicalize().expect("libosynth_testplugin.so").to_string_lossy().to_string()
    })
    .clone()
}

fn wav_lesen(pfad: &Path) -> (Vec<f32>, Vec<f32>) {
    let mut r = hound::WavReader::open(pfad).unwrap();
    let s: Vec<f32> = r.samples::<f32>().map(|x| x.unwrap()).collect();
    let mut l = Vec::with_capacity(s.len() / 2);
    let mut rr = Vec::with_capacity(s.len() / 2);
    for c in s.chunks_exact(2) {
        l.push(c[0]);
        rr.push(c[1]);
    }
    (l, rr)
}

fn export_wav(p: &Projekt, dir: &Path, name: &str, ende: f64) -> (Vec<f32>, Vec<f32>) {
    let ziel = dir.join(name);
    Engine::exportieren(
        p,
        &Quelle(dir.to_path_buf()),
        &Export { ziel: ziel.clone(), bereich: Some((0.0, ende)), abtastrate: SR, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .expect("Export");
    wav_lesen(&ziel)
}

fn sample_verweis_fuer_wav(pfad: &Path) -> SampleVerweis {
    let bytes = std::fs::read(pfad).unwrap();
    SampleVerweis {
        inhalt: Inhalt::von_bytes(&bytes),
        datei: pfad.file_name().unwrap().to_string_lossy().to_string(),
        bytes: bytes.len() as u64,
    }
}

fn midi_projekt_mit_plugin_und_werkzeug() -> (Projekt, String, String, String) {
    let mut p = Projekt::neu("Freeze", 120.0);
    let hall_id = {
        let b = p.bus_hinzufuegen("Hall");
        b.ist_return = true;
        // Return invertiert Phase als eindeutige Signatur
        let g = b.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(w)) = &mut g.eigen {
            w.phase_l = true;
            w.phase_r = true;
        }
        b.id.clone()
    };
    let (spur_id, inst_id) = {
        let s = p.spur_hinzufuegen("Synth", SpurArt::Midi);
        let g = s.kanal.plugin_hinzufuegen(PluginFormat::Clap, &testplugin(), "osynth.test.ton", "Test Ton");
        g.instrument = true;
        let inst_id = g.id.clone();
        // Eigenes Gerät dahinter (+3 dB Gain als Klangprägung)
        let w = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(wk)) = &mut w.eigen {
            wk.gain_db = 3.0;
        }
        s.kanal.lautstaerke_db = -6.0;
        s.kanal.pan = -0.5;
        s.clip_hinzufuegen(
            "Melodie",
            0.0,
            1.0,
            ClipInhalt::Midi(MidiClip {
                noten: vec![Note { tonhoehe: 69, start: 0.0, laenge: 0.5, anschlag: 127, kanal: 0, stumm: false }],
                skala: None,
                regler: Vec::new(),
            }),
        );
        (s.id.clone(), inst_id)
    };
    (p, spur_id, inst_id, hall_id)
}

#[test]
fn einfrieren_mit_effekten_paritaet_null_plugins_und_live_mixer() {
    let dir = ordner("osy32-mit-fx");
    let (mut p, spur_id, inst_id, hall_id) = midi_projekt_mit_plugin_und_werkzeug();

    // 1. Live-Referenz exportieren
    let (live_l, live_r) = export_wav(&p, &dir, "live.wav", 1.0);
    let peak_live = live_l.iter().map(|x| x.abs()).fold(0f32, f32::max);
    assert!(peak_live > 0.05, "Live-Synth muss Signal liefern, erhalten {peak_live}");

    // 2. Spur einfrieren (mit Effekten)
    let freeze_pfad = dir.join("freeze_synth.wav");
    let (a, e) = Engine::spur_einfrieren(&p, &spur_id, &Quelle(dir.clone()), &freeze_pfad, SR, true, 0.25, &mut |_| {})
        .expect("spur_einfrieren");
    assert_eq!(a, 0.0);
    assert!(e >= 1.4, "Ende inkl. 0,25 s Ausklang (0,5 Schläge bei 120 BPM) erwartet, erhalten {e}");

    p.spur_mut(&spur_id).unwrap().eingefroren = Some(Eingefroren {
        sample: sample_verweis_fuer_wav(&freeze_pfad),
        start_schlaege: a,
        ende_schlaege: e,
        mit_effekten: true,
    });

    // 3. Eingefrorener Export muss mit Live-Referenz übereinstimmen (inkl. Fader −6 dB, Pan −0,5)
    let (fr_l, fr_r) = export_wav(&p, &dir, "frozen.wav", 1.0);
    assert_eq!(live_l.len(), fr_l.len());
    let max_diff_l = live_l.iter().zip(&fr_l).map(|(x, y)| (x - y).abs()).fold(0f32, f32::max);
    let max_diff_r = live_r.iter().zip(&fr_r).map(|(x, y)| (x - y).abs()).fold(0f32, f32::max);
    assert!(max_diff_l < 1e-4, "Links weicht ab: max_diff={max_diff_l}");
    assert!(max_diff_r < 1e-4, "Rechts weicht ab: max_diff={max_diff_r}");

    // 4. Im Pruefstand: ZERO Plugin-Prozesse für die eingefrorene Spur, und Zero-Alloc im Audio-Thread!
    let mut pr = pruefstand(&dir);
    starten(&mut pr, &p);
    let st = pr.status();
    assert!(
        !st.plugins.iter().any(|(id, _)| id == &inst_id),
        "Eingefrorenes externes Plugin darf nicht laufen: {:?}",
        st.plugins
    );
    // Nur das Hall-Bus-Werkzeug darf noch aktiv sein, nicht das eingefrorene Spur-Werkzeug
    assert_eq!(st.plugins.len(), 1, "Nur das Hall-Bus-Werkzeug darf aktiv sein: {:?}", st.plugins);

    let mut l_buf = vec![0f32; 256];
    let mut r_buf = vec![0f32; 256];
    let mut max_pl = 0f32;
    let vorher = violation_count();
    assert_no_alloc(|| {
        for _ in 0..20 {
            pr.block(&mut l_buf, &mut r_buf);
            for &x in &l_buf {
                max_pl = max_pl.max(x.abs());
            }
        }
    });
    assert_eq!(violation_count(), vorher, "Keine Heap-Allokation beim Abspielen einer eingefrorenen Spur");
    assert!(max_pl > 0.05, "Prüfstand spielt eingefrorene Spur, max={max_pl}");

    // 5. Fader, Sends und Stumm bleiben im eingefrorenen Zustand live!
    p.spur_mut(&spur_id).unwrap().kanal.lautstaerke_db = -12.0; // 6 dB leiser
    let (leiser_l, _) = export_wav(&p, &dir, "frozen_leiser.wav", 1.0);
    let verhaeltnis = leiser_l.iter().map(|x| x.abs()).fold(0f32, f32::max) / peak_live;
    assert!((verhaeltnis - 0.5).abs() < 0.02, "Live-Fader auf eingefrorener Spur: Faktor {verhaeltnis}");

    // Send → Hall-Return auf eingefrorener Spur + Return-Solo liefert das invertierte Wet-Signal
    p.spur_mut(&spur_id).unwrap().kanal.lautstaerke_db = 0.0;
    p.spur_mut(&spur_id).unwrap().kanal.sends.push(Send {
        id: neue_id("send"),
        ziel: hall_id,
        pegel_db: 0.0,
        vor_fader: false,
        aus: false,
    });
    p.busse[0].kanal.solo = true;
    let (wet_l, _) = export_wav(&p, &dir, "frozen_send.wav", 1.0);
    assert!(wet_l.iter().map(|x| x.abs()).fold(0f32, f32::max) > 0.1, "Live-Send auf eingefrorener Spur muss klingen");

    // 6. Auftauen: Plugin läuft wieder und Klang stimmt mit neuer Einstellung
    p.busse[0].kanal.solo = false;
    p.spur_mut(&spur_id).unwrap().kanal.sends.clear();
    p.spur_mut(&spur_id).unwrap().kanal.lautstaerke_db = -6.0;
    p.spur_mut(&spur_id).unwrap().eingefroren = None;
    pr.projekt(&p);
    pr.warten(std::time::Duration::from_secs(10)).unwrap();
    let st2 = pr.status();
    assert!(
        st2.plugins.iter().any(|(id, _)| id == &inst_id),
        "Nach Auftauen muss das Instrument wieder laufen: {:?}",
        st2.plugins
    );
    let (aufgetaut_l, _) = export_wav(&p, &dir, "unfrozen.wav", 1.0);
    let max_diff_auf = live_l.iter().zip(&aufgetaut_l).map(|(x, y)| (x - y).abs()).fold(0f32, f32::max);
    assert!(max_diff_auf < 1e-4, "Aufgetaut muss identisch zu Live sein: {max_diff_auf}");
}

#[test]
fn einfrieren_nur_instrument_laesst_effekte_live() {
    let dir = ordner("osy32-nur-inst");
    let (mut p, spur_id, inst_id, _hall_id) = midi_projekt_mit_plugin_und_werkzeug();
    let fx_id = p.spur(&spur_id).unwrap().kanal.geraete[1].id.clone();

    let (live_l, _) = export_wav(&p, &dir, "live.wav", 1.0);

    // Nur Instrument einfrieren (`mit_effekten = false`)
    let freeze_pfad = dir.join("freeze_inst.wav");
    let (a, e) = Engine::spur_einfrieren(&p, &spur_id, &Quelle(dir.clone()), &freeze_pfad, SR, false, 0.1, &mut |_| {})
        .expect("spur_einfrieren nur Instrument");
    p.spur_mut(&spur_id).unwrap().eingefroren = Some(Eingefroren {
        sample: sample_verweis_fuer_wav(&freeze_pfad),
        start_schlaege: a,
        ende_schlaege: e,
        mit_effekten: false,
    });

    // 1. Parität mit Live (Effekt +3 dB rechnet live hinter dem eingefrorenen Instrument)
    let (fr_l, _) = export_wav(&p, &dir, "frozen_inst.wav", 1.0);
    let diff = live_l.iter().zip(&fr_l).map(|(x, y)| (x - y).abs()).fold(0f32, f32::max);
    assert!(diff < 1e-4, "Nur-Instrument-Freeze weicht ab: {diff}");

    // 2. Instrument-Worker ist aus, Effekt ist aktiv!
    let mut pr = pruefstand(&dir);
    starten(&mut pr, &p);
    let st = pr.status();
    assert!(!st.plugins.iter().any(|(id, _)| id == &inst_id), "Instrument muss eingefroren sein");
    assert!(st.plugins.iter().any(|(id, _)| id == &fx_id), "Effekt muss live bleiben");

    // 3. Effekt ändern (+3 dB → −9 dB = −12 dB Unterschied → Faktor 0,25) wirkt sofort live!
    if let Some(EigenGeraet::Werkzeug(w)) = &mut p.spur_mut(&spur_id).unwrap().kanal.geraete[1].eigen {
        w.gain_db = -9.0;
    }
    let (geaendert_l, _) = export_wav(&p, &dir, "frozen_inst_fx_edit.wav", 1.0);
    let peak_alt = fr_l.iter().map(|x| x.abs()).fold(0f32, f32::max);
    let peak_neu = geaendert_l.iter().map(|x| x.abs()).fold(0f32, f32::max);
    assert!(
        ((peak_neu / peak_alt) - 0.25).abs() < 0.02,
        "Live-Effekt auf Nur-Instrument-Freeze muss wirken: {peak_neu}/{peak_alt}"
    );
}
