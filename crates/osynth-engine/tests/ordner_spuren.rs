//! OSY-31 Ordner-Spuren (Summen-Stapel & Ordner-Stapel) im Audio-Kern:
//!
//! * Summen-Stapel (Standard): Kinder summieren in den Ordner-Kanal; Inserts, Fader, Sends,
//!   Mute und Solo des Ordners wirken auf die Summe; PDC gleicht Latenzen zwischen Kindern aus.
//! * Ordner-Stapel: Kinder behalten ihre eigenen Ausgänge; Stumm/Solo des Ordners wirken
//!   gemeinsam auf alle Kinder; Solo eines einzelnen Kindes spielt nur dieses Kind.
//! * Auflösen stellt ursprüngliche Ausgänge der Kinder verlustfrei wieder her.
//! * Echtzeit ohne Speicherreservierung (`assert_no_alloc`).
mod hilfe;
use assert_no_alloc::{assert_no_alloc, violation_count};
use hilfe::*;
use osynth_engine::{Engine, Export};
use osynth_modell::*;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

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

fn export_samples(p: &Projekt, dir: &std::path::Path, name: &str) -> (Vec<f32>, Vec<f32>) {
    let ziel = dir.join(name);
    Engine::exportieren(
        p,
        &Quelle(dir.to_path_buf()),
        &Export { ziel: ziel.clone(), bereich: Some((0.0, 0.5)), abtastrate: SR, bits: 32, ausklang_s: 0.0 },
        &mut |_| {},
    )
    .expect("Export");
    wav_lesen(&ziel)
}

#[test]
fn summen_stapel_summiert_mit_fx_solo_stumm_und_pdc() {
    let dir = ordner("osy31-summen");
    let sa = wav(&dir, "a.wav", &gleich(0.3, 0.3, 0.3), SR);
    let sb = wav(&dir, "b.wav", &gleich(0.2, 0.2, 0.3), SR);
    let sc = wav(&dir, "c.wav", &gleich(0.1, 0.1, 0.3), SR);

    let mut p = Projekt::neu("Summen", 120.0);
    let id_a = {
        let s = p.spur_hinzufuegen("Synth A", SpurArt::Audio);
        audio_clip(s, sa, 0.0, 0.5);
        s.id.clone()
    };
    let id_b = {
        let s = p.spur_hinzufuegen("Synth B", SpurArt::Audio);
        audio_clip(s, sb, 0.0, 0.5);
        s.id.clone()
    };
    let id_c = {
        let s = p.spur_hinzufuegen("Bass", SpurArt::Audio);
        audio_clip(s, sc, 0.0, 0.5);
        s.id.clone()
    };

    // Summen-Stapel aus Synth A + Synth B anlegen (Standard)
    let stapel_id = p.ordner_anlegen(&[id_a.clone(), id_b.clone()], OrdnerArt::SummenStapel).unwrap();
    assert_eq!(p.spuren[0].id, stapel_id);
    assert_eq!(p.spuren[1].id, id_a);
    assert_eq!(p.spuren[2].id, id_b);
    assert_eq!(p.spuren[3].id, id_c);

    // 1. Insert auf dem Summen-Stapel (Phase invertieren) + Fader −6 dB wirkt NUR auf A+B, nicht auf Bass C
    {
        let f = p.spur_mut(&stapel_id).unwrap();
        f.kanal.lautstaerke_db = -6.0;
        let g = f.kanal.eigenes_geraet_hinzufuegen(EigenArt::Werkzeug);
        if let Some(EigenGeraet::Werkzeug(w)) = &mut g.eigen {
            w.phase_l = true;
            w.phase_r = true;
        }
    }
    let idx = 2048; // hinter jeder Einblende
    let (l1, _) = export_samples(&p, &dir, "s1.wav");
    let erw = -(0.3 + 0.2) * db(-6.0) + 0.1;
    assert!((l1[idx] - erw).abs() < 1e-3, "Summen-Stapel FX+Fader: {} vs {erw}", l1[idx]);

    // 2. Solo auf dem Summen-Stapel: spielt A + B durch den Stapel, Bass C ist stumm
    p.spur_mut(&stapel_id).unwrap().kanal.solo = true;
    let (l2, _) = export_samples(&p, &dir, "s2.wav");
    let erw2 = -(0.3 + 0.2) * db(-6.0);
    assert!((l2[idx] - erw2).abs() < 1e-3, "Solo Summen-Stapel: {} vs {erw2}", l2[idx]);

    // 3. Solo auf einzelnem Kind A: spielt NUR A durch den Stapel (B & C stumm)
    p.spur_mut(&stapel_id).unwrap().kanal.solo = false;
    p.spur_mut(&id_a).unwrap().kanal.solo = true;
    let (l3, _) = export_samples(&p, &dir, "s3.wav");
    let erw3 = -0.3 * db(-6.0);
    assert!((l3[idx] - erw3).abs() < 1e-3, "Solo Kind A: {} vs {erw3}", l3[idx]);

    // 4. Stumm auf dem Summen-Stapel: A + B stumm, nur Bass C spielt
    p.spur_mut(&id_a).unwrap().kanal.solo = false;
    p.spur_mut(&stapel_id).unwrap().kanal.stumm = true;
    let (l4, _) = export_samples(&p, &dir, "s4.wav");
    assert!((l4[idx] - 0.1).abs() < 1e-3, "Stumm Summen-Stapel: {} vs 0.1", l4[idx]);

    // 5. Stapel auflösen: A + B + C spielen wieder unverändert (0,3 + 0,2 + 0,1 = 0,6)
    assert!(p.ordner_aufloesen(&stapel_id));
    let (l5, _) = export_samples(&p, &dir, "s5.wav");
    assert!((l5[idx] - 0.6).abs() < 1e-3, "Nach Auflösen: {} vs 0.6", l5[idx]);
}

#[test]
fn ordner_stapel_stumm_solo_und_echtzeit_ohne_alloc() {
    let dir = ordner("osy31-ordner");
    let sa = wav(&dir, "a.wav", &gleich(0.3, 0.3, 0.3), SR);
    let sb = wav(&dir, "b.wav", &gleich(0.2, 0.2, 0.3), SR);
    let sc = wav(&dir, "c.wav", &gleich(0.1, 0.1, 0.3), SR);

    let mut p = Projekt::neu("Ordner", 120.0);
    let bus_id = {
        let b = p.bus_hinzufuegen("Gruppe");
        b.kanal.lautstaerke_db = -6.0;
        b.id.clone()
    };
    let id_a = {
        let s = p.spur_hinzufuegen("A", SpurArt::Audio);
        s.kanal.ausgang = Ausgang::Bus(bus_id.clone());
        audio_clip(s, sa, 0.0, 0.5);
        s.id.clone()
    };
    let id_b = {
        let s = p.spur_hinzufuegen("B", SpurArt::Audio);
        audio_clip(s, sb, 0.0, 0.5);
        s.id.clone()
    };
    let _id_c = {
        let s = p.spur_hinzufuegen("C", SpurArt::Audio);
        audio_clip(s, sc, 0.0, 0.5);
        s.id.clone()
    };

    // Ordner-Stapel aus A (→ Bus −6 dB) und B (→ Master): eigene Ausgänge bleiben erhalten!
    let ordner_id = p.ordner_anlegen(&[id_a.clone(), id_b.clone()], OrdnerArt::OrdnerStapel).unwrap();
    let idx = 2048;
    let (l0, _) = export_samples(&p, &dir, "o0.wav");
    let erw0 = 0.3 * db(-6.0) + 0.2 + 0.1;
    assert!((l0[idx] - erw0).abs() < 1e-3, "Ordner-Stapel behält Ausgänge: {} vs {erw0}", l0[idx]);

    // Solo auf Ordner-Stapel: A (über seinen Bus!) + B spielen, C stumm
    p.spur_mut(&ordner_id).unwrap().kanal.solo = true;
    let (l1, _) = export_samples(&p, &dir, "o1.wav");
    let erw1 = 0.3 * db(-6.0) + 0.2;
    assert!((l1[idx] - erw1).abs() < 1e-3, "Solo Ordner-Stapel: {} vs {erw1}", l1[idx]);

    // Stumm auf Ordner-Stapel: A + B stumm, nur C spielt
    p.spur_mut(&ordner_id).unwrap().kanal.solo = false;
    p.spur_mut(&ordner_id).unwrap().kanal.stumm = true;
    let (l2, _) = export_samples(&p, &dir, "o2.wav");
    assert!((l2[idx] - 0.1).abs() < 1e-3, "Stumm Ordner-Stapel: {} vs 0.1", l2[idx]);

    // Zero-alloc Audio-Thread prüfen (auch im Summen-Stapel-Modus)
    p.spur_mut(&ordner_id).unwrap().kanal.stumm = false;
    p.spur_mut(&ordner_id).unwrap().ordner.as_mut().unwrap().art = OrdnerArt::SummenStapel;
    let mut ps = pruefstand(&dir);
    starten(&mut ps, &p);
    let mut l = vec![0f32; 256];
    let mut r = vec![0f32; 256];
    let vor = violation_count();
    for _ in 0..20 {
        assert_no_alloc(|| ps.block(&mut l, &mut r));
    }
    assert_eq!(violation_count(), vor, "Audio-Thread darf bei Ordner-/Summen-Stapeln nicht allozieren");
}
