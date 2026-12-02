//! OSY-91 Eigener Mixer-Kanal je Drum-Kit-Zeile (wie Logics Drum Machine Designer):
//!
//! * Jede Drum-Kit-Zeile hat einen eigenen Mixer-Kanal mit Fader, Pan, Inserts und Sends;
//!   alle Zeilen summieren in den Kanal der Drum-Kit-Spur.
//! * Solo/Mute nach Logic-DMD-Regeln: Solo auf Zeile spielt nur diese Zeile (durch den
//!   Summenkanal); Solo auf Drum-Kit-Spur spielt das ganze Kit; Stumm auf Drum-Kit-Spur
//!   schaltet auch Zeilen-Sends stumm; Solo auf Return-Bus spielt nur den Wet-Send der Zeile.
//! * Latenzausgleich (PDC) zwischen Zeilen: Ein Gerät mit Latenz (OSYNTH Limiter, 5 ms) auf
//!   einer Zeile verzögert die übrigen Zeilen phasengenau.
//! * Keine Speicherreservierung im Audio-Thread (`assert_no_alloc`).
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Engine, Export};
use osynth_modell::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

/// Kurzer Stereo-Impuls mit Amplitude `a` auf Sample 0.
fn impuls(dir: &std::path::Path, name: &str, a: f32) -> SampleVerweis {
    let mut x = vec![0f32; 32];
    x[0] = a;
    wav(dir, name, &[x.clone(), x], SR)
}

fn wav_lesen(pfad: &std::path::Path) -> (Vec<f32>, Vec<f32>) {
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

/// Projekt mit Drum-Kit (Kick=36, Snare=38), Bass-Audiospur und Hall-Return-Bus.
/// Kick schlägt auf Step 0 (Schlag 0), Snare auf Step 4 (Schlag 1), Bass auf Schlag 0,5.
fn projekt_bauen(dir: &std::path::Path) -> (Projekt, String, String, String, String, String) {
    let kick_s = impuls(dir, "kick.wav", 0.5);
    let snare_s = impuls(dir, "snare.wav", 0.4);
    let bass_s = wav(dir, "bass.wav", &gleich(0.25, 0.25, 0.1), SR);

    let mut p = Projekt::neu("DMD", 120.0);
    let drums_id = {
        let s = p.spur_hinzufuegen("Drums", SpurArt::Midi);
        let kit = s.drumkit_mut().unwrap();
        kit.klang_setzen(Klang::neu("Kick", 36, kick_s));
        kit.klang_setzen(Klang::neu("Snare", 38, snare_s));
        s.id.clone()
    };
    let kick_id = p.spur(&drums_id).unwrap().drumkit.as_ref().unwrap().klaenge[0].id.clone();
    let snare_id = p.spur(&drums_id).unwrap().drumkit.as_ref().unwrap().klaenge[1].id.clone();

    let mut m = Muster::neu("Beat");
    let z1 = m.zeile_hinzufuegen("Kick", 36, 0);
    m.zeile_mut(&z1).unwrap().setzen(0, Some(127));
    let z2 = m.zeile_hinzufuegen("Snare", 38, 1);
    m.zeile_mut(&z2).unwrap().setzen(4, Some(127));
    let mid = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &mid, 0.0, 2.0).unwrap();

    let bass_id = {
        let s = p.spur_hinzufuegen("Bass", SpurArt::Audio);
        audio_clip(s, bass_s, 0.5, 0.5);
        s.id.clone()
    };

    let hall_id = {
        let b = p.bus_hinzufuegen("Hall");
        b.ist_return = true;
        // Phase im Return invertieren, damit wir den Return-Anteil sauber erkennen
        let g = b.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(w)) = &mut g.eigen {
            w.phase_l = true;
            w.phase_r = true;
        }
        b.id.clone()
    };

    (p, drums_id, kick_id, snare_id, bass_id, hall_id)
}

fn export_samples(p: &Projekt, dir: &std::path::Path, name: &str) -> (Vec<f32>, Vec<f32>) {
    let ziel = dir.join(name);
    Engine::exportieren(
        p,
        &Quelle(dir.to_path_buf()),
        &Export { ziel: ziel.clone(), bereich: Some((0.0, 1.5)), abtastrate: SR, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .expect("Export");
    wav_lesen(&ziel)
}

#[test]
fn zeilen_inserts_fader_sends_und_summenkanal() {
    let dir = ordner("osy91-routing");
    let (mut p, drums_id, kick_id, snare_id, _bass_id, hall_id) = projekt_bauen(&dir);
    // Bass stumm für diesen Vergleich
    p.spuren[1].kanal.stumm = true;

    let spb = (SR as f64 * 0.5).round() as usize; // 120 BPM → 24000 Samples/Schlag

    // 1. Basis ohne Änderungen: Kick +0,5 bei Sample 0, Snare +0,4 bei Sample spb
    let (l0, _r0) = export_samples(&p, &dir, "basis.wav");
    assert!((l0[0] - 0.5).abs() < 1e-4, "Kick Basis: {}", l0[0]);
    assert!((l0[spb] - 0.4).abs() < 1e-4, "Snare Basis: {}", l0[spb]);

    // 2. Zeilen-Insert (Phase umkehren) + Zeilen-Fader (−6 dB) nur auf Kick
    {
        let k = p.kit_klang_mut(&drums_id, &kick_id).unwrap();
        k.kanal.lautstaerke_db = -6.0;
        let g = k.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(w)) = &mut g.eigen {
            w.phase_l = true;
            w.phase_r = true;
        }
    }
    let (l1, _) = export_samples(&p, &dir, "kick_fx.wav");
    let erw_kick = -0.5 * db(-6.0);
    assert!((l1[0] - erw_kick).abs() < 1e-3, "Kick nach Insert+Fader: {} vs {erw_kick}", l1[0]);
    assert!((l1[spb] - 0.4).abs() < 1e-4, "Snare unberührt: {}", l1[spb]);

    // 3. Summenkanal-Fader (−6 dB auf Drums) wirkt auf Kick UND Snare
    p.spur_mut(&drums_id).unwrap().kanal.lautstaerke_db = -6.0;
    let (l2, _) = export_samples(&p, &dir, "summe.wav");
    let f6 = db(-6.0);
    assert!((l2[0] - erw_kick * f6).abs() < 1e-3, "Kick nach Summe: {}", l2[0]);
    assert!((l2[spb] - 0.4 * f6).abs() < 1e-3, "Snare nach Summe: {}", l2[spb]);

    // 4. Zeilen-Send nur auf Snare → Hall Return (−6 dB, invertiert); Return-Solo zeigt nur Snare wet
    p.spur_mut(&drums_id).unwrap().kanal.lautstaerke_db = 0.0;
    p.kit_klang_mut(&drums_id, &snare_id).unwrap().kanal.sends.push(Send {
        id: neue_id("send"),
        ziel: hall_id.clone(),
        pegel_db: -6.0,
        vor_fader: false,
        aus: false,
    });
    p.busse[0].kanal.solo = true;
    let (l_wet, _) = export_samples(&p, &dir, "hall_solo.wav");
    assert!(l_wet[0].abs() < 1e-6, "Kick darf nicht im Hall-Return sein: {}", l_wet[0]);
    assert!((l_wet[spb] - (-0.4 * f6)).abs() < 1e-3, "Snare wet im Hall-Return: {}", l_wet[spb]);
}

#[test]
fn solo_und_stumm_wie_logic_dmd() {
    let dir = ordner("osy91-solo");
    let (mut p, drums_id, kick_id, snare_id, _bass_id, hall_id) = projekt_bauen(&dir);
    let spb = (SR as f64 * 0.5).round() as usize;
    let bass_pos = spb / 2 + 512;

    // Snare sendet an Hall
    p.kit_klang_mut(&drums_id, &snare_id).unwrap().kanal.sends.push(Send {
        id: neue_id("send"),
        ziel: hall_id,
        pegel_db: -6.0,
        vor_fader: true,
        aus: false,
    });

    // A) Solo nur auf Kick-Zeile: nur Kick spielt (durch Drums-Summenkanal), Snare & Bass stumm
    p.kit_klang_mut(&drums_id, &kick_id).unwrap().kanal.solo = true;
    let (la, _) = export_samples(&p, &dir, "solo_kick.wav");
    assert!((la[0] - 0.5).abs() < 1e-4, "Solo Kick spielt Kick: {}", la[0]);
    assert!(la[bass_pos].abs() < 1e-6, "Solo Kick dämpft Bass: {}", la[bass_pos]);
    assert!(la[spb].abs() < 1e-6, "Solo Kick dämpft Snare + Send: {}", la[spb]);

    // B) Solo auf Drums-Summenspur: Kick + Snare spielen, Bass stumm
    p.kit_klang_mut(&drums_id, &kick_id).unwrap().kanal.solo = false;
    p.spur_mut(&drums_id).unwrap().kanal.solo = true;
    let (lb, _) = export_samples(&p, &dir, "solo_drums.wav");
    assert!((lb[0] - 0.5).abs() < 1e-4, "Solo Drums spielt Kick: {}", lb[0]);
    assert!(lb[bass_pos].abs() < 1e-6, "Solo Drums dämpft Bass: {}", lb[bass_pos]);
    assert!(lb[spb].abs() > 0.1, "Solo Drums spielt Snare: {}", lb[spb]);

    // C) Stumm auf Kick-Zeile (ohne Solo): nur Snare & Bass spielen
    p.spur_mut(&drums_id).unwrap().kanal.solo = false;
    p.kit_klang_mut(&drums_id, &kick_id).unwrap().kanal.stumm = true;
    let (lc, _) = export_samples(&p, &dir, "stumm_kick.wav");
    assert!(lc[0].abs() < 1e-6, "Stumm Kick ist still: {}", lc[0]);
    assert!((lc[bass_pos] - 0.25).abs() < 1e-4, "Bass spielt: {}", lc[bass_pos]);
    assert!(lc[spb].abs() > 0.1, "Snare spielt: {}", lc[spb]);

    // D) Stumm auf Drums-Summenspur: Kick, Snare UND Snare-Send sind stumm, nur Bass spielt
    p.kit_klang_mut(&drums_id, &kick_id).unwrap().kanal.stumm = false;
    p.spur_mut(&drums_id).unwrap().kanal.stumm = true;
    let (ld, _) = export_samples(&p, &dir, "stumm_drums.wav");
    assert!(ld[0].abs() < 1e-6, "Stumm Drums dämpft Kick: {}", ld[0]);
    assert!(ld[spb].abs() < 1e-6, "Stumm Drums dämpft Snare inkl. Send: {}", ld[spb]);
    assert!((ld[bass_pos] - 0.25).abs() < 1e-4, "Bass bleibt hörbar: {}", ld[bass_pos]);
}

#[test]
fn pdc_und_echtzeit_ohne_alloc() {
    let dir = ordner("osy91-pdc");
    let kick_s = impuls(&dir, "kick.wav", 0.4);
    let snare_s = impuls(&dir, "snare.wav", 0.3);

    let mut p = Projekt::neu("PDC", 120.0);
    let drums_id = {
        let s = p.spur_hinzufuegen("Drums", SpurArt::Midi);
        let kit = s.drumkit_mut().unwrap();
        kit.klang_setzen(Klang::neu("Kick", 36, kick_s));
        kit.klang_setzen(Klang::neu("Snare", 38, snare_s));
        s.id.clone()
    };
    let kick_id = p.spur(&drums_id).unwrap().drumkit.as_ref().unwrap().klaenge[0].id.clone();
    // Kick bekommt OSYNTH Limiter (feste Latenz, 380 Samples bei 48 kHz), Snare hat kein Gerät
    p.kit_klang_mut(&drums_id, &kick_id).unwrap().kanal.eigenes_geraet_hinzufuegen(EigenArt::Limiter);

    // Beide gleichzeitig auf Step 0 (Schlag 0)
    let mut m = Muster::neu("Gleich");
    let z1 = m.zeile_hinzufuegen("Kick", 36, 0);
    m.zeile_mut(&z1).unwrap().setzen(0, Some(127));
    let z2 = m.zeile_hinzufuegen("Snare", 38, 1);
    m.zeile_mut(&z2).unwrap().setzen(0, Some(127));
    let mid = m.id.clone();
    p.muster_setzen(m);
    p.muster_clip_anlegen(0, &mid, 0.0, 1.0).unwrap();

    // Export gleicht die Latenz aus: beide Impulse landen exakt auf Sample 0 (Summe ~0,7)
    let (le, _) = export_samples(&p, &dir, "pdc.wav");
    let max_idx = le.iter().enumerate().take(600).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0;
    assert!(max_idx <= 2, "beide Impulse müssen nach PDC zeitgleich am Anfang liegen, Peak bei {max_idx} (Wert {})", le[max_idx]);
    assert!(le[max_idx] > 0.65, "Kick (0,4) + Snare (0,3) müssen phasengleich addieren, erhalten {}", le[max_idx]);

    // Audio-Thread zero-alloc prüfen
    let mut ps = pruefstand(&dir);
    starten(&mut ps, &p);
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    let vor = violation_count();
    for _ in 0..20 {
        assert_no_alloc(|| ps.block(&mut l, &mut r));
    }
    assert_eq!(violation_count(), vor, "Audio-Thread darf mit Drum-Kit-Zeilenkanälen nicht allozieren");
}
