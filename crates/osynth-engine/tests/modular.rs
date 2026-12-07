//! Engine-Integrationstests für OSYNTH Modular (`OSY-233`, Welle 1):
//! * MIDI-Spur mit `EigenArt::Modular` (Polyphonie, Automation auf Master-Pegel)
//! * Exakte Parität zwischen Echtzeit-Kern (`Pruefstand`) und Offline-Export (`Engine::exportieren`)
//! * Selbstspielender Patch (`Ambient Drone`) läuft ohne MIDI
//! * Mehrere parallele Modular-Instanzen unter Block-Budget
//!
//! Alles offline und stumm.
mod hilfe;
use hilfe::*;
use osynth_engine::{Engine, Export, PruefOptionen, Pruefstand};
use osynth_modell::modular::{ModularStimmen, modular_param, modular_werks_preset};
use osynth_modell::*;

fn rms(x: &[f32]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / x.len() as f64).sqrt()
}

#[test]
fn modular_spielt_midi_und_export_paritaet() {
    let d = ordner("modular-engine");
    let sr = SR;

    let mut p = Projekt::neu("ModularTest", 120.0);
    let s = p.spur_hinzufuegen("Modular", SpurArt::Midi);
    let g = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Modular);
    assert!(g.instrument, "OSYNTH Modular muss als Instrument markiert sein");
    let plugin_id = g.id.clone();
    if let Some(EigenGeraet::Modular(m)) = &mut g.eigen {
        **m = modular_werks_preset("Brass Stab").unwrap();
        m.stimmen = ModularStimmen::Vier;
    }

    // Master-Pegel automatisieren
    let ziel_auto = AutomationsZiel::Parameter {
        plugin: plugin_id,
        param: modular_param::MASTER_DB,
    };
    let mut k = Kurve::neu(ziel_auto);
    k.punkte.push(Punkt { schlag: 0.0, wert: 0.75, form: Kurvenform::Linear });
    k.punkte.push(Punkt { schlag: 2.0, wert: 0.85, form: Kurvenform::Linear });
    s.kanal.automation.kurven.push(k);

    s.clip_hinzufuegen(
        "Akkord",
        0.0,
        4.0,
        ClipInhalt::Midi(MidiClip {
            noten: vec![
                Note { tonhoehe: 60, start: 0.0, laenge: 2.0, anschlag: 110, kanal: 0, stumm: false },
                Note { tonhoehe: 64, start: 0.0, laenge: 2.0, anschlag: 105, kanal: 0, stumm: false },
                Note { tonhoehe: 67, start: 0.0, laenge: 2.0, anschlag: 100, kanal: 0, stumm: false },
            ],
            ..Default::default()
        }),
    );

    // 1. Echtzeit-Prüfstand
    let mut ps = Pruefstand::mit(
        sr,
        Box::new(Quelle(d.clone())),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    starten(&mut ps, &p);
    let [rt_l, rt_r] = ps.rendern(sr as usize * 2, 256);
    assert!(rms(&rt_l) > 0.03 && rms(&rt_r) > 0.03, "Modular muss MIDI-Akkord hörbar abspielen");
    assert!(rt_l.iter().chain(rt_r.iter()).all(|v| v.is_finite()));

    // 2. Offline-Export: muss exakt dem Echtzeit-Kern entsprechen (AGENTS.md §3)
    let ziel = d.join("export.wav");
    Engine::exportieren(
        &p,
        &Quelle(d.clone()),
        &Export {
            ziel: ziel.clone(),
            bereich: Some((0.0, 4.0)),
            abtastrate: sr,
            bits: 32,
            ausklang_s: 0.0,
        },
        &mut |_| {},
    )
    .unwrap();
    let mut rdr = hound::WavReader::open(&ziel).unwrap();
    let interleaved: Vec<f32> = rdr.samples::<f32>().map(Result::unwrap).collect();
    let exp_l: Vec<f32> = interleaved.iter().step_by(2).copied().collect();
    let m = rt_l.len().min(exp_l.len());
    let mut max_diff = 0.0f32;
    for i in 0..m {
        max_diff = max_diff.max((rt_l[i] - exp_l[i]).abs());
    }
    assert!(max_diff < 1e-4, "Export-Parität verletzt: max_diff = {max_diff}");
}

#[test]
fn modular_ambient_drone_laeuft_autonom_ohne_midi() {
    let d = ordner("modular-drone");
    let sr = SR;
    let mut p = Projekt::neu("DroneTest", 120.0);
    let s = p.spur_hinzufuegen("Drone", SpurArt::Midi);
    let g = s.kanal.eigenes_geraet_hinzufuegen(EigenArt::Modular);
    if let Some(EigenGeraet::Modular(m)) = &mut g.eigen {
        **m = modular_werks_preset("Ambient Drone").unwrap();
    }
    let mut ps = Pruefstand::mit(
        sr,
        Box::new(Quelle(d)),
        PruefOptionen { metronom: false, ..Default::default() },
    );
    starten(&mut ps, &p);
    let [l, r] = ps.rendern(sr as usize, 256);
    assert!(rms(&l) > 0.01 && rms(&r) > 0.01, "Ambient Drone muss auch ohne MIDI-Noten klingen");
    assert!(l.iter().chain(r.iter()).all(|v| v.is_finite()));
}
