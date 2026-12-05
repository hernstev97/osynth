//! Echtzeit-Beleg (`assert_no_alloc`): OSYNTH Opto-2A (`OSY-231`) und OSYNTH Passiv-EQ 1A
//! (`OSY-232`) reservieren im Audio-Thread keinen Heap — inklusive aller 48 Werks-Presets,
//! Parameter-Automation, Umschaltungen (Komp/Limit, Link/Dual, EQ-Bypass, Röhre, M/S) und Reset.
use assert_no_alloc::assert_no_alloc;
use osynth_geraete::{Geteilt, Instanz};
use osynth_modell::opto2a::{OPTO2A_WERKS_PRESETS, opto2a_param, opto2a_werks_preset};
use osynth_modell::passiv_eq1a::{PASSIV_EQ1A_WERKS_PRESETS, passiv_eq1a_param, passiv_eq1a_werks_preset};
use osynth_modell::EigenGeraet;
use std::sync::atomic::Ordering;

#[global_allocator]
static A: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[test]
fn opto2a_und_alle_24_presets_ohne_heap_allokation() {
    let g = EigenGeraet::Opto2a(Box::new(Default::default()));
    let geteilt = Geteilt::neu(&g);
    let mut inst = Instanz::neu(geteilt.clone(), 48_000.0, 256);

    // Alle 24 Presets vorab bauen (außerhalb des Audio-Threads)
    let presets: Vec<_> = OPTO2A_WERKS_PRESETS
        .iter()
        .map(|p| opto2a_werks_preset(p.name).unwrap())
        .collect();
    let mut l = [0.0f32; 256];
    let mut r = [0.0f32; 256];
    let sc_l = [0.2f32; 256];
    let sc_r = [-0.2f32; 256];

    assert_no_alloc(|| {
        for (p_idx, ep) in presets.iter().enumerate() {
            // Parameter direkt über Automation-Naht setzen (0 Allokationen)
            for id in 0..opto2a_param::ANZAHL {
                if let Some(w) = ep.wert(id)
                    && let Some(b) = opto2a_param::bereich(id)
                {
                    inst.parameter_normiert(id, b.normiert(w));
                }
            }
            for b in 0..8 {
                for i in 0..256 {
                    let t = (b * 256 + i) as f32 * 0.04;
                    l[i] = t.sin() * 0.45;
                    r[i] = (t * 1.1).cos() * 0.35;
                }
                let sc = if (p_idx + b) % 4 == 0 { Some([&sc_l[..], &sc_r[..]]) } else { None };
                inst.prozess(&mut l, &mut r, sc);
                if b == 3 {
                    geteilt.umgangen.store(p_idx % 2 == 0, Ordering::Relaxed);
                } else if b == 5 {
                    geteilt.umgangen.store(false, Ordering::Relaxed);
                }
            }
            if p_idx % 6 == 0 {
                inst.zuruecksetzen();
            }
        }
    });
}

#[test]
fn passiv_eq1a_und_alle_24_presets_ohne_heap_allokation() {
    let g = EigenGeraet::PassivEq1a(Box::new(Default::default()));
    let geteilt = Geteilt::neu(&g);
    let mut inst = Instanz::neu(geteilt.clone(), 48_000.0, 256);

    let presets: Vec<_> = PASSIV_EQ1A_WERKS_PRESETS
        .iter()
        .map(|p| passiv_eq1a_werks_preset(p.name).unwrap())
        .collect();
    let mut l = [0.0f32; 256];
    let mut r = [0.0f32; 256];

    assert_no_alloc(|| {
        for (p_idx, ep) in presets.iter().enumerate() {
            for id in 0..passiv_eq1a_param::ANZAHL {
                if let Some(w) = ep.wert(id)
                    && let Some(b) = passiv_eq1a_param::bereich(id)
                {
                    inst.parameter_normiert(id, b.normiert(w));
                }
            }
            for b in 0..8 {
                for i in 0..256 {
                    let t = (b * 256 + i) as f32 * 0.035;
                    l[i] = t.sin() * 0.4;
                    r[i] = (t * 0.8).cos() * 0.3;
                }
                inst.prozess(&mut l, &mut r, None);
                if b == 3 {
                    geteilt.umgangen.store(p_idx % 2 == 0, Ordering::Relaxed);
                } else if b == 5 {
                    geteilt.umgangen.store(false, Ordering::Relaxed);
                }
            }
            if p_idx % 6 == 0 {
                inst.zuruecksetzen();
            }
        }
    });
}
