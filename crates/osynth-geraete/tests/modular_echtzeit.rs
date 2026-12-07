//! Echtzeit-Nachweis (`assert_no_alloc`) für OSYNTH Modular (`OSY-233`, Welle 1):
//! `Instanz::prozess`, `midi`, `transport`, `parameter_normiert`, `alle_noten_aus`,
//! `zuruecksetzen` sowie der lockfreie Topologie- & Parameter-Tausch beim Stecken/Ziehen von
//! Kabeln und Hinzufügen/Entfernen von Modulen reservieren im Audio-Thread **null Bytes**.
use assert_no_alloc::assert_no_alloc;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::modular::{ModulArt, ModularStimmen, modular_werks_preset};
use osynth_modell::{EigenGeraet, modular_param};
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

const SR: f64 = 48_000.0;

#[test]
fn modular_audio_thread_reserviert_nichts_auch_beim_hot_patching() {
    let mut modell = modular_werks_preset("East-Coast Bass").unwrap();
    modell.stimmen = ModularStimmen::Acht;
    let mut eg = EigenGeraet::Modular(Box::new(modell.clone()));
    let geteilt = Geteilt::neu(&eg);
    geteilt.anzeige.analyzer_an.store(true, Ordering::Relaxed);

    // Außerhalb des Audio-Threads anlegen
    let mut inst = Instanz::neu(geteilt.clone(), SR, 512);
    let mut l = vec![0.0f32; 512];
    let mut r = vec![0.0f32; 512];

    for blk in 0..160usize {
        // Steuerung (außerhalb des Audio-Threads): live Regler fahren & alle 20 Blöcke Topologie umbauen!
        if let EigenGeraet::Modular(ref mut m) = eg {
            if let Some(vcf) = m.module.iter_mut().find(|x| x.art == ModulArt::LadderVcf) {
                vcf.setzen(0, 300.0 + ((blk * 37) % 3000) as f64);
                vcf.setzen(1, 0.2 + ((blk % 7) as f64) * 0.1);
            }
            if blk == 20 {
                // Modul hinzufügen + verkabeln
                if let Some(lfo_id) = m.modul_hinzufuegen(ModulArt::Lfo, 1) {
                    let vcf_id = m.module.iter().find(|x| x.art == ModulArt::LadderVcf).unwrap().id;
                    m.kabel_verbinden(lfo_id, 0, vcf_id, 2);
                }
            } else if blk == 60 {
                // Auf ganz anderes Preset umschalten (kompletter Topologie-Tausch!)
                **m = modular_werks_preset("Feedback Monster").unwrap();
            } else if blk == 100 {
                **m = modular_werks_preset("Thru-Zero FM Bell").unwrap();
            } else if blk == 130 {
                **m = modular_werks_preset("Krell Self-Patch").unwrap();
            }
        }
        geteilt.abgleichen(&eg);
        let n = [512, 64, 1, 128, 256][blk % 5];
        l[..n].fill(0.0);
        r[..n].fill(0.0);

        let mut muell_out = None;
        // --- AUDIO-THREAD: STRIKT ZERO-ALLOC ---
        assert_no_alloc(|| {
            inst.transport(128.0, true, blk as f64 * 0.25);
            if blk % 8 == 0 {
                inst.midi([0x90, 48 + (blk % 24) as u8, 108]);
            }
            if blk % 8 == 5 {
                inst.midi([0x80, 48 + ((blk - 5) % 24) as u8, 0]);
            }
            if blk % 15 == 0 {
                inst.parameter_normiert(modular_param::MASTER_DB, 0.8);
            }
            inst.prozess(&mut l[..n], &mut r[..n], None);
            muell_out = inst.muell_abholen();
            if blk == 150 {
                inst.alle_noten_aus();
                inst.zuruecksetzen();
            }
        });
        // Alter Plan wird außerhalb des Audio-Threads freigegeben
        drop(muell_out);

        assert!(
            l[..n].iter().chain(r[..n].iter()).all(|v| v.is_finite()),
            "Block {blk} enthält NaN/Inf"
        );
    }
}
