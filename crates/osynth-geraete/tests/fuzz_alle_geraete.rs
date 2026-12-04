//! Fuzz- und Stresstest über ALLE 16 eingebauten OSYNTH-Geräte:
//! - Extrem-Parameter (NaN, ±Inf, ±1e9, negative Werte, volle 0..1-Sweeps)
//! - Giftige Audio-Blöcke (NaN, ±Inf, ±1e6, kurze/inkonsistente Sidechain)
//! - Alle Blockgrößen [0, 1, 7, 64, 256]
//! - Strikter Zero-Alloc-Nachweis im Audio-Pfad (`assert_no_alloc`)
//! - Selbstheilung: nach Gift-Eingang liefert sauberer Sinus wieder endliches Audio.
use assert_no_alloc::assert_no_alloc;
use osynth_geraete::{Geteilt, Instanz, SamplerAudio, SamplerDaten};
use osynth_modell::*;
use std::sync::Arc;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f64 = 48_000.0;

#[test]
fn alle_16_geraete_ueberleben_extrem_parameter_und_gift_audio_zero_alloc() {
    let fies_param = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -1.0e9, -1.0, 0.0, 0.5, 1.0, 1.0e9];
    let blockgroessen = [0usize, 1, 7, 64, 256];

    let sinus_256: Vec<f32> = (0..256)
        .map(|i| (std::f64::consts::TAU * 440.0 * i as f64 / SR).sin() as f32 * 0.35)
        .collect();
    let sc_kurz = [0.1f32; 5];

    for art in EigenArt::ALLE {
        let modell = art.standard();
        let geteilt = Geteilt::neu(&modell);
        // Sampler bekommt ein echtes kurzes Sample, damit auch Filter/ADAA/Resampler im Fuzz laufen
        if let Some(br) = &geteilt.sampler_bruecke {
            let sig: Vec<f32> = (0..4096).map(|i| (std::f64::consts::TAU * 220.0 * i as f64 / SR).sin() as f32 * 0.5).collect();
            let audio = Arc::new(SamplerAudio::neu(&sig, &sig, SR as u32));
            br.setzen(Some(SamplerDaten { audio, slices: Box::new([]), gedehnt: false }));
        }

        let mut inst = Instanz::neu(geteilt.clone(), SR, 256);
        let param_n = art.param_anzahl();

        let mut l = vec![0.0f32; 256];
        let mut r = vec![0.0f32; 256];
        let mut sc_l = vec![0.0f32; 256];
        let mut sc_r = vec![0.0f32; 256];

        // 1) Alle Parameter-IDs mit fiesen normierten Werten bombardieren + alle Blockgrößen + Gift-Audio
        let mut runde = 0usize;
        for id in 0..param_n {
            for &val in &fies_param {
                let n = blockgroessen[runde % blockgroessen.len()];
                runde += 1;

                l[..n].copy_from_slice(&sinus_256[..n]);
                r[..n].copy_from_slice(&sinus_256[..n]);
                if n > 0 {
                    match runde % 5 {
                        0 => l[0] = f32::NAN,
                        1 => r[n - 1] = f32::INFINITY,
                        2 => {
                            l[0] = f32::NEG_INFINITY;
                            r[0] = 1.0e6;
                        }
                        3 => {
                            l[..n].fill(-1.0e6);
                            r[..n].fill(1.0e6);
                        }
                        _ => {}
                    }
                }
                sc_l[..n].fill(if runde % 3 == 0 { f32::NAN } else { 0.25 });
                sc_r[..n].fill(if runde % 4 == 0 { f32::INFINITY } else { -0.25 });

                let sc_opt = match runde % 3 {
                    0 => None,
                    1 => Some([&sc_l[..n], &sc_r[..n]]),
                    _ => Some([&sc_kurz[..], &sc_kurz[..]]),
                };

                assert_no_alloc(|| {
                    if art == EigenArt::Sampler && runde % 17 == 0 {
                        inst.midi([0x90, 60, 100]);
                    }
                    inst.transport(if runde % 13 == 0 { f64::NAN } else { 128.0 }, true, runde as f64 * 0.25);
                    inst.parameter_normiert(id, val);
                    inst.prozess(&mut l[..n], &mut r[..n], sc_opt);
                });

                assert!(
                    l[..n].iter().chain(&r[..n]).all(|v| v.is_finite()),
                    "{art:?} param {id}={val} (n={n}): nicht-endliche Ausgabe!"
                );
            }
        }

        // 2) Zurücksetzen + saubere Blöcke: keine Vergiftung, keine Allokation
        assert_no_alloc(|| {
            inst.zuruecksetzen();
        });
        for _ in 0..8 {
            l.copy_from_slice(&sinus_256);
            r.copy_from_slice(&sinus_256);
            assert_no_alloc(|| {
                inst.prozess(&mut l, &mut r, None);
            });
            assert!(
                l.iter().chain(&r).all(|v| v.is_finite()),
                "{art:?}: nach Reset + sauberem Sinus nicht-endlich!"
            );
        }
    }
}

#[test]
fn sampler_alle_12_filter_ueberleben_extreme_amplitude_und_nan() {
    let mut modell = EigenArt::Sampler.standard();
    let geteilt = Geteilt::neu(&modell);
    if let Some(br) = &geteilt.sampler_bruecke {
        // Extremes Sample inkl. NaN/Inf/±1e6
        let mut sig: Vec<f32> = (0..4096).map(|i| (std::f64::consts::TAU * 330.0 * i as f64 / SR).sin() as f32 * 0.8).collect();
        sig[10] = f32::NAN;
        sig[20] = f32::INFINITY;
        sig[30] = 1.0e6;
        sig[40] = -1.0e6;
        let audio = Arc::new(SamplerAudio::neu(&sig, &sig, SR as u32));
        br.setzen(Some(SamplerDaten { audio, slices: Box::new([]), gedehnt: false }));
    }
    modell.setzen(sampler_param::FILTER_AN, 1.0);
    modell.setzen(sampler_param::FILTER_RESO, 1.0);
    modell.setzen(sampler_param::FILTER_DRIVE, 1.0);
    modell.setzen(sampler_param::LOOP_MODUS, LoopModus::Vorwaerts as u8 as f64);
    geteilt.abgleichen(&modell);

    let mut inst = Instanz::neu(geteilt.clone(), SR, 256);
    let mut l = vec![0.0f32; 256];
    let mut r = vec![0.0f32; 256];

    for (idx, typ) in SamplerFilterTyp::ALLE.iter().enumerate() {
        modell.setzen(sampler_param::FILTER_TYP, idx as f64);
        modell.setzen(sampler_param::FILTER_CUTOFF, if idx % 2 == 0 { 20.0 } else { 20_000.0 });
        geteilt.abgleichen(&modell);
        assert_no_alloc(|| {
            inst.midi([0x90, 60 + (idx as u8 % 12), 127]);
            inst.prozess(&mut l, &mut r, None);
            inst.prozess(&mut l, &mut r, None);
        });
        assert!(
            l.iter().chain(&r).all(|v| v.is_finite()),
            "Sampler Filter {typ:?}: nicht-endliche Ausgabe!"
        );
    }
}
