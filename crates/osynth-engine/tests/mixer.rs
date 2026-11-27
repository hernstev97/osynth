//! Mixer-Rechnung: Fader, Pan, Sends, Busse, Solo, Pegel.
mod hilfe;
use hilfe::*;
use osynth_engine::{Ereignis, Pruefstand};
use osynth_modell::*;

/// Projekt übernehmen und den eingeschwungenen Wert am Ende von zwei Blöcken liefern.
fn wert(ps: &mut Pruefstand, p: &Projekt) -> (f32, f32) {
    ps.projekt(p);
    ps.warten(std::time::Duration::from_secs(10)).unwrap();
    let [l, r] = ps.rendern(512, 256);
    (l[511], r[511])
}

fn nah(a: (f32, f32), b: (f32, f32)) {
    assert!((a.0 - b.0).abs() < 1e-5 && (a.1 - b.1).abs() < 1e-5, "ist {a:?}, soll {b:?}");
}

#[test]
fn fader_und_pan() {
    let d = ordner("fader");
    let stereo = wav(&d, "stereo.wav", &gleich(0.5, 0.5, 4.0), SR);
    let mono = wav(&d, "mono.wav", &[vec![0.5; SR as usize * 4]], SR);
    let mut p = Projekt::neu("Mixer", 120.0);
    let s = p.spur_hinzufuegen("A", SpurArt::Audio);
    audio_clip(s, stereo, 0.0, 16.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    nah(wert(&mut ps, &p), (0.5, 0.5));
    p.spuren[0].kanal.lautstaerke_db = -6.0;
    nah(wert(&mut ps, &p), (0.5 * db(-6.0), 0.5 * db(-6.0)));
    // Werteänderung wirkt im nächsten Block als Rampe (kein Sprung)
    p.spuren[0].kanal.lautstaerke_db = -12.0;
    ps.projekt(&p);
    let [l, _] = ps.rendern(256, 256);
    let von = 0.5 * db(-6.0);
    let bis = 0.5 * db(-12.0);
    assert!((l[0] - (von + (bis - von) / 256.0)).abs() < 1e-5, "{}", l[0]);
    assert!((l[255] - bis).abs() < 1e-6);
    // Stereo-Quelle: Balance. Mitte 0 dB, halb rechts: links −3 dB, rechts 0 dB
    p.spuren[0].kanal.lautstaerke_db = 0.0;
    p.spuren[0].kanal.pan = 0.5;
    nah(wert(&mut ps, &p), (0.5 * db(-3.0103), 0.5));
    p.spuren[0].kanal.pan = -1.0;
    nah(wert(&mut ps, &p), (0.5, 0.0));
    // Mono-Quelle: −3 dB in der Mitte, ganz links voll
    p.spuren[0].clips.clear();
    p.spuren[0].kanal.pan = 0.0;
    audio_clip(&mut p.spuren[0], mono, 0.0, 16.0);
    nah(wert(&mut ps, &p), (0.5 * db(-3.0103), 0.5 * db(-3.0103)));
    p.spuren[0].kanal.pan = -1.0;
    nah(wert(&mut ps, &p), (0.5, 0.0));
    // Stumm
    p.spuren[0].kanal.stumm = true;
    nah(wert(&mut ps, &p), (0.0, 0.0));
    // Master-Fader
    p.spuren[0].kanal.stumm = false;
    p.spuren[0].kanal.pan = 0.0;
    p.master.lautstaerke_db = -6.0;
    let m = 0.5 * db(-3.0103) * db(-6.0);
    nah(wert(&mut ps, &p), (m, m));
}

#[test]
fn sends_und_busse() {
    let d = ordner("sends");
    let s05 = wav(&d, "s.wav", &gleich(0.5, 0.5, 4.0), SR);
    let mut p = Projekt::neu("Sends", 120.0);
    let a = p.bus_hinzufuegen("A").id.clone();
    let b = p.bus_hinzufuegen("B").id.clone();
    p.busse[0].kanal.lautstaerke_db = -6.0;
    let s = p.spur_hinzufuegen("T", SpurArt::Audio);
    audio_clip(s, s05, 0.0, 16.0);
    s.kanal.ausgang = Ausgang::Bus(a.clone());
    s.kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: b.clone(), pegel_db: -6.0, vor_fader: false, aus: false });
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let g6 = db(-6.0);
    // T → A (−6 dB) → Master, dazu Send nach dem Fader (−6 dB) → B → Master
    let m = 0.5 * g6 + 0.5 * g6;
    nah(wert(&mut ps, &p), (m, m));
    // Fader der Spur wirkt auf den Send nach dem Fader
    p.spuren[0].kanal.lautstaerke_db = -6.0;
    let m = 0.5 * g6 * g6 + 0.5 * g6 * g6;
    nah(wert(&mut ps, &p), (m, m));
    // Send vor dem Fader: unabhängig vom Spur-Fader
    p.spuren[0].kanal.sends[0].vor_fader = true;
    let m = 0.5 * g6 * g6 + 0.5 * g6;
    nah(wert(&mut ps, &p), (m, m));
    // Send aus
    p.spuren[0].kanal.sends[0].aus = true;
    let m = 0.5 * g6 * g6;
    nah(wert(&mut ps, &p), (m, m));
    // Bus in Bus: A → B → Master; B in der Reihenfolge nach A rechnen, obwohl B im Modell zuerst steht
    p.spuren[0].kanal.sends[0].aus = false;
    p.busse.swap(0, 1);
    p.busse[1].kanal.ausgang = Ausgang::Bus(b.clone());
    p.busse[0].kanal.lautstaerke_db = -6.0; // B
    p.busse[1].kanal.lautstaerke_db = 0.0; // A
    // T (−6) → A (0) → B (−6); Send vor dem Fader (0,5 · −6 dB) → B (−6)
    let m = (0.5 * g6 + 0.5 * g6) * g6;
    nah(wert(&mut ps, &p), (m, m));
    // Schleife B → A: wird abgelehnt, nichts wird unendlich
    p.busse[0].kanal.ausgang = Ausgang::Bus(a.clone());
    assert!(osynth_engine::routing_pruefen(&p).is_err());
    let (l, _) = wert(&mut ps, &p);
    assert!(l.is_finite() && l.abs() < 1.0);
    let ev = ps.ereignisse();
    assert!(ev.iter().any(|e| matches!(e, Ereignis::Fehler(t) if t.contains("Routing-Schleife"))), "{ev:?}");
}

#[test]
fn solo_wie_logic() {
    let d = ordner("solo");
    let s1 = wav(&d, "s1.wav", &gleich(0.1, 0.1, 4.0), SR);
    let s2 = wav(&d, "s2.wav", &gleich(0.2, 0.2, 4.0), SR);
    let mut p = Projekt::neu("Solo", 120.0);
    let hall = p.bus_hinzufuegen("Hall").id.clone();
    let drums = p.bus_hinzufuegen("Drums").id.clone();
    let t1 = p.spur_hinzufuegen("Keys", SpurArt::Audio);
    audio_clip(t1, s1, 0.0, 16.0);
    let t2 = p.spur_hinzufuegen("Kick", SpurArt::Audio);
    audio_clip(t2, s2, 0.0, 16.0);
    t2.kanal.ausgang = Ausgang::Bus(drums.clone());
    t2.kanal.sends.push(osynth_modell::Send { id: neue_id("send"), ziel: hall.clone(), pegel_db: 0.0, vor_fader: false, aus: false });
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    let m = |x: f32| (x, x);
    nah(wert(&mut ps, &p), m(0.5));
    p.spuren[0].kanal.solo = true;
    nah(wert(&mut ps, &p), m(0.1));
    p.spuren[0].kanal.solo = false;
    p.spuren[1].kanal.solo = true;
    // Kick über Drums und sein Hall bleiben hörbar
    nah(wert(&mut ps, &p), m(0.4));
    p.spuren[1].kanal.solo = false;
    p.busse[0].kanal.solo = true;
    // Solo auf Hall: nur der Hall-Anteil der Kick
    nah(wert(&mut ps, &p), m(0.2));
    p.busse[0].kanal.solo = false;
    p.busse[1].kanal.solo = true;
    // Solo auf Drums: Kick (geht über den Ausgang hinein) wird mit hörbar, samt Send
    nah(wert(&mut ps, &p), m(0.4));
    p.spuren[1].kanal.stumm = true;
    nah(wert(&mut ps, &p), m(0.0));
}

#[test]
fn pegel_je_kanal() {
    let d = ordner("pegel");
    let s = wav(&d, "s.wav", &gleich(0.5, 0.25, 4.0), SR);
    let mut p = Projekt::neu("Pegel", 120.0);
    let t = p.spur_hinzufuegen("T", SpurArt::Audio);
    audio_clip(t, s, 0.0, 16.0);
    let id = t.id.clone();
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    ps.rendern(4800, 256);
    let _ = ps.status();
    ps.rendern(4800, 256);
    let st = ps.status();
    let spur = st.pegel.iter().find(|(k, _)| *k == id).unwrap().1;
    let master = st.pegel.iter().find(|(k, _)| k == "master").unwrap().1;
    assert!((spur.spitze[0] - 0.5).abs() < 1e-6 && (spur.spitze[1] - 0.25).abs() < 1e-6, "{spur:?}");
    assert!((spur.rms[0] - 0.5).abs() < 1e-4, "{spur:?}");
    assert_eq!(master, spur);
    assert!(st.spielt);
    assert!(st.position > 0.0);
}

#[test]
fn lautheit_und_true_peak_am_master() {
    let d = ordner("lufs");
    let n = SR as usize * 5;
    let sinus: Vec<f32> = (0..n).map(|i| (std::f64::consts::TAU * 997.0 * i as f64 / SR as f64).sin() as f32 * 0.1).collect();
    let s = wav(&d, "sinus.wav", &[sinus.clone(), sinus], SR);
    let mut p = Projekt::neu("LUFS", 120.0);
    let t = p.spur_hinzufuegen("T", SpurArt::Audio);
    audio_clip(t, s, 0.0, 10.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    for _ in 0..40 {
        ps.rendern(SR as usize / 10, 512);
        ps.pflegen();
    }
    let st = ps.status();
    assert!((st.lufs_kurz + 20.0).abs() < 0.2, "kurz {}", st.lufs_kurz);
    assert!((st.lufs_integriert + 20.0).abs() < 0.2, "integriert {}", st.lufs_integriert);
    assert!((st.true_peak_db + 20.0).abs() < 0.2, "TP {}", st.true_peak_db);
}

#[test]
fn lautheit_zaehlt_ueber_stop_weiter() {
    let d = ordner("lufs-weiter");
    let n = SR as usize * 4;
    let laut: Vec<f32> = (0..n).map(|i| (std::f64::consts::TAU * 997.0 * i as f64 / SR as f64).sin() as f32 * 0.1).collect();
    let s = wav(&d, "sinus.wav", &[laut.clone(), laut], SR);
    let mut p = Projekt::neu("LUFS", 120.0);
    let t = p.spur_hinzufuegen("T", SpurArt::Audio);
    audio_clip(t, s, 0.0, 8.0);
    let mut ps = pruefstand(&d);
    starten(&mut ps, &p);
    for _ in 0..30 {
        ps.rendern(SR as usize / 10, 512);
        ps.pflegen();
    }
    let erst = ps.status().lufs_integriert;
    // Stop, zweimal Stop (Anfang), wieder abspielen: integriert zählt weiter, fängt nicht neu an
    ps.befehl(osynth_engine::Befehl::Stop);
    ps.befehl(osynth_engine::Befehl::Stop);
    ps.befehl(osynth_engine::Befehl::Abspielen);
    ps.rendern(4800, 512);
    let st = ps.status();
    assert!((st.lufs_integriert - erst).abs() < 0.3, "{} vs {erst}", st.lufs_integriert);
    assert!(st.lra < 1.0);
    ps.befehl(osynth_engine::Befehl::LautheitZuruecksetzen);
    assert_eq!(ps.status().lufs_integriert, f32::NEG_INFINITY);
}
